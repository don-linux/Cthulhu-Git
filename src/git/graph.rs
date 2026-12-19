//! Commit graph for the branches the user has switched on.
//!
//! `git log --date-order` lists children before their parents. [`layout_graph`]
//! turns that list into lanes. The principal branch keeps the left lane for its
//! whole first-parent chain, including the history it shares with everyone
//! else. Another branch opens a lane to the right and runs there only while
//! its commits are not on that chain. The lanes meet on the commit where they
//! join.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::exec::{Git, GitError};
use super::log::{Person, UTF8_OUTPUT, author_and_co_authors, single_value};

/// Between the subject and the trailer block: a different byte from the
/// field separator, so a unit separator in either one stays put.
const TRAILERS_START: u8 = 0x1e;

/// Oid, parents, author after and before `.mailmap`, subject, then the
/// trailer block. `%(trailers)` with `only` and `unfold` exists since Git
/// 2.15, the minimum this app accepts.
const GRAPH_FORMAT: &str = "--format=%H%x1f%P%x1f%aN<%aE>%an<%ae>%x1f%s%x1e%(trailers:only,unfold)";

/// How many lane colors the history view cycles. Principal is always `0`.
/// The theme paints `color % LANE_COLORS`, so this is the palette length too.
pub const LANE_COLORS: usize = 8;

/// A branch tip to include in the graph. `color` comes from the sidebar index
/// so a branch keeps its color when a different one is switched off. The
/// principal tip is the exception: it is always color `0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphTip {
    pub name: String,
    pub oid: String,
    pub color: usize,
    /// This tip owns the left lane and the color of the shared history.
    pub principal: bool,
    /// Checked out. Detached `HEAD` counts. Its label is drawn first.
    pub current: bool,
}

/// One sidebar row [`graph_tips`] can turn into a [`GraphTip`].
pub struct GraphCandidate<'a> {
    pub name: &'a str,
    pub oid: Option<&'a str>,
    pub current: bool,
    /// Picks the principal tip when no `main`, `master` or `trunk` is checked
    /// (see [`graph_tips`]).
    pub committer_time: Option<i64>,
    pub checked: bool,
}

/// One commit, parents first-parent first, as `git log` prints them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphCommit {
    pub oid: String,
    pub summary: String,
    pub parents: Vec<String>,
    /// `%aN <%aE>`, so `.mailmap` applies.
    pub author: Person,
    /// From the commit's `Co-authored-by` trailers, without the author.
    pub co_authors: Vec<Person>,
}

/// The rows the history view paints, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HistoryGraph {
    pub rows: Vec<GraphRow>,
    /// There are more commits than the limit asked for; the view says so.
    pub truncated: bool,
    /// Widest row, so the hash column lines up down the list.
    pub columns: usize,
    /// Checked tips past [`MAX_TIPS`], whose history was not asked for.
    pub tips_left_out: usize,
}

/// One commit of the history, with what the graph column draws on its row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphRow {
    pub oid: String,
    pub summary: String,
    pub author: Person,
    pub co_authors: Vec<Person>,
    /// Branch tips that point at this commit, in sidebar order.
    pub branches: Vec<GraphBranch>,
    /// Lane of the dot, in this row's top index space.
    pub commit_lane: usize,
    /// Color of the dot, as in [`GraphTip::color`].
    pub commit_color: usize,
    /// The lines drawn on this row.
    pub traces: Vec<GraphTrace>,
}

/// A branch label on a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphBranch {
    pub name: String,
    pub color: usize,
    /// Checked out. The history draws this label first and a little stronger.
    pub current: bool,
}

/// A stroke on one row.
///
/// `from_lane` is where the line enters at the top (`None` starts at the
/// commit dot). `to_lane` is where it leaves at the bottom (`None` ends at
/// the dot). Both index spaces share x positions: a line that leaves at lane
/// 2 meets the next row's lane 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphTrace {
    pub from_lane: Option<usize>,
    pub to_lane: Option<usize>,
    pub color: usize,
}

/// A lane is either holding the principal column open, or waiting for one commit.
#[derive(Clone)]
enum Lane {
    Placeholder { color: usize },
    Waiting { next: String, color: usize },
}

impl Lane {
    fn color(&self) -> usize {
        match self {
            Self::Placeholder { color } | Self::Waiting { color, .. } => *color,
        }
    }

    fn next(&self) -> Option<&str> {
        match self {
            Self::Waiting { next, .. } => Some(next.as_str()),
            Self::Placeholder { .. } => None,
        }
    }

    fn is_placeholder(&self) -> bool {
        matches!(self, Self::Placeholder { .. })
    }
}

/// `next` is `None` for a [`Lane::Placeholder`], which holds its column open.
struct BottomLane {
    next: Option<String>,
    color: usize,
    from: Option<usize>,
    continues_commit: bool,
}

struct ExtraParent {
    parent: String,
    color: usize,
    into_top: Option<usize>,
}

/// Full hash of `HEAD`. Used when HEAD is detached, so that commit stays in
/// the graph with no branch checkbox of its own.
pub fn head_commit_oid(git: &Git, root: &Path) -> Result<String, GitError> {
    let args = ["rev-parse", "--verify", "HEAD"];
    let output = git.require_ok(root, &args)?;
    single_value(&output.stdout)
        .filter(|oid| is_oid(oid))
        .map(str::to_owned)
        .ok_or_else(|| {
            super::exec::rejected(
                &format!("git {}", args.join(" ")),
                "unrecognized rev-parse output",
            )
        })
}

/// Checked branches, in sidebar order, plus detached `HEAD`.
///
/// The principal tip is `main`, then `master`, then `trunk`, when that branch
/// is checked. Otherwise detached `HEAD`. Otherwise the newest committer time,
/// and a tie keeps the earlier sidebar row. Being checked out does not win a
/// lane. That tip is color `0`. Every other checked branch keeps a color tied
/// to its sidebar index. Detached `HEAD`, when it is not principal, is colored
/// as a row after the last branch.
pub fn graph_tips(branches: &[GraphCandidate<'_>], detached_oid: Option<&str>) -> Vec<GraphTip> {
    let detached = detached_oid.filter(|oid| is_oid(oid));
    let named = named_principal(branches);
    let head_is_principal = named.is_none() && detached.is_some();
    let principal = if head_is_principal {
        None
    } else {
        named.or_else(|| newest_principal(branches))
    };

    let mut tips = Vec::new();
    for (index, branch) in branches.iter().enumerate() {
        if !branch.checked {
            continue;
        }
        let Some(oid) = branch.oid.filter(|oid| is_oid(oid)) else {
            continue;
        };
        let is_principal = principal == Some(index);
        tips.push(GraphTip {
            name: branch.name.to_owned(),
            oid: oid.to_owned(),
            color: lane_color(index, is_principal),
            principal: is_principal,
            current: branch.current,
        });
    }
    if let Some(oid) = detached {
        tips.push(GraphTip {
            name: "HEAD".to_owned(),
            oid: oid.to_owned(),
            color: if head_is_principal {
                0
            } else {
                lane_color(branches.len(), false)
            },
            principal: head_is_principal,
            current: true,
        });
    }
    tips
}

/// `main`, then `master`, then `trunk`, when that branch is checked and has a commit.
fn named_principal(branches: &[GraphCandidate<'_>]) -> Option<usize> {
    const NAMES: [&str; 3] = ["main", "master", "trunk"];
    for name in NAMES {
        if let Some(index) = branches.iter().position(|branch| {
            branch.checked && branch.oid.is_some_and(is_oid) && branch.name == name
        }) {
            return Some(index);
        }
    }
    None
}

/// The newest checked tip. The earlier sidebar row wins a tie. A missing time
/// sorts as oldest.
fn newest_principal(branches: &[GraphCandidate<'_>]) -> Option<usize> {
    branches
        .iter()
        .enumerate()
        .filter(|(_, branch)| branch.checked && branch.oid.is_some_and(is_oid))
        .max_by(|left, right| {
            left.1
                .committer_time
                .cmp(&right.1.committer_time)
                .then_with(|| right.0.cmp(&left.0))
        })
        .map(|(index, _)| index)
}

/// Painted slot for a sidebar row. Principal is always 0. Any other row
/// takes `1 + index % 7` by its sidebar index, so a row keeps its color when
/// another is unchecked, and rows 0 and 7 share slot 1.
fn lane_color(sidebar_index: usize, principal: bool) -> usize {
    if principal {
        0
    } else {
        1 + sidebar_index % (LANE_COLORS - 1)
    }
}

/// The most tips one `git log` names. Windows caps a command line at 32 767
/// characters, and a SHA-256 tip takes 65 with its space.
pub const MAX_TIPS: usize = 300;

/// Commits reachable from `tips`, newest first, laid out into lanes.
///
/// An empty tip list or a limit of zero does not run git. Passing the same
/// commit twice (two branches on one tip) keeps both labels and asks git once.
pub fn branch_graph(
    git: &Git,
    root: &Path,
    tips: &[GraphTip],
    limit: usize,
) -> Result<HistoryGraph, GitError> {
    if tips.is_empty() || limit == 0 {
        return Ok(HistoryGraph::default());
    }

    for tip in tips {
        if !is_oid(&tip.oid) {
            return Err(super::exec::rejected(
                "git log",
                format!("{} does not point at a commit hash", tip.name),
            ));
        }
    }

    // Git 2.55 parses --max-count as a 32-bit signed integer.
    let max_count = format!(
        "--max-count={}",
        limit.saturating_add(1).min(i32::MAX as usize)
    );
    let mut owned = vec![
        "log".to_owned(),
        "--date-order".to_owned(),
        "-z".to_owned(),
        UTF8_OUTPUT.to_owned(),
        GRAPH_FORMAT.to_owned(),
        "--no-color".to_owned(),
        max_count,
    ];
    let (oids, tips_left_out) = oids_to_follow(tips);
    for oid in oids {
        owned.push(oid.to_owned());
    }
    owned.push("--".to_owned());
    let args: Vec<&str> = owned.iter().map(String::as_str).collect();

    let output = git.require_ok(root, &args)?;
    let mut commits = parse_graph_log(&output.stdout).ok_or_else(|| {
        super::exec::rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized log output",
        )
    })?;
    let truncated = commits.len() > limit;
    commits.truncate(limit);

    let mut graph = layout_graph(&commits, tips);
    graph.truncated = truncated;
    graph.tips_left_out = tips_left_out;
    Ok(graph)
}

/// Oids `git log` is asked for, the principal and the current tip first, and
/// how many tips point past them. The cap is on distinct oids: branches on
/// one commit add one argument, so they do not use up the room of others.
fn oids_to_follow(tips: &[GraphTip]) -> (Vec<&str>, usize) {
    let (first, rest): (Vec<_>, Vec<_>) = tips.iter().partition(|tip| tip.principal || tip.current);
    let mut asked = Vec::new();
    let mut seen = HashSet::new();
    let mut left_out = 0;
    for oid in first.into_iter().chain(rest).map(|tip| tip.oid.as_str()) {
        if seen.contains(oid) {
            continue;
        }
        if asked.len() < MAX_TIPS {
            seen.insert(oid);
            asked.push(oid);
        } else {
            left_out += 1;
        }
    }
    (asked, left_out)
}

fn is_oid(oid: &str) -> bool {
    !oid.is_empty() && oid.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Parses `git log -z` records written with [`GRAPH_FORMAT`].
///
/// Parents are space-separated. The oid, the parents and the author block
/// ([`super::log::split_idents`]) come first, and the last record separator
/// starts the trailer block, so a unit separator inside the summary stays in
/// the summary.
pub(crate) fn parse_graph_log(stdout: &[u8]) -> Option<Vec<GraphCommit>> {
    stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(parse_graph_record)
        .collect()
}

fn parse_graph_record(record: &[u8]) -> Option<GraphCommit> {
    let parts = super::log::split_fields(record, 3)?;
    let oid = parts[0];
    let parents = parts[1];
    let (identity, rest) = super::log::split_idents(parts[2])?;
    let split = rest.iter().rposition(|byte| *byte == TRAILERS_START)?;
    let (summary, trailers) = (&rest[..split], &rest[split + 1..]);
    if !is_oid(&String::from_utf8_lossy(oid)) {
        return None;
    }
    let (author, co_authors) = author_and_co_authors(identity, &String::from_utf8_lossy(trailers));
    Some(GraphCommit {
        oid: String::from_utf8_lossy(oid).into_owned(),
        summary: super::log::cut_message(String::from_utf8_lossy(summary).into_owned()),
        parents: parse_parents(parents)?,
        author,
        co_authors,
    })
}

fn parse_parents(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    let mut parents = Vec::new();
    for parent in bytes.split(|byte| *byte == b' ') {
        if !is_oid(&String::from_utf8_lossy(parent)) {
            return None;
        }
        parents.push(String::from_utf8_lossy(parent).into_owned());
    }
    Some(parents)
}

/// Assigns a lane to every commit. `commits` must already be newest first,
/// with every parent after its children. Parents that are not in the list
/// (the history was cut off) end their lane instead of drawing a line to
/// nowhere.
///
/// When a tip is [`GraphTip::principal`], its first-parent chain stays in
/// lane 0, even if some other branch was committed more recently. Those other
/// branches use lanes to the right until they reach a commit on the chain.
///
/// Color is not the lane. The principal chain, and every commit reachable
/// from it that no selected branch claimed, uses the principal color. Each
/// other selected branch keeps the color of its own first-parent chain.
pub fn layout_graph(commits: &[GraphCommit], tips: &[GraphTip]) -> HistoryGraph {
    let mut by_oid: HashMap<&str, &GraphCommit> = HashMap::new();
    for commit in commits {
        by_oid.insert(commit.oid.as_str(), commit);
    }
    let trunk = trunk_oids(&by_oid, tips);
    let spine_color = tips
        .iter()
        .find(|tip| tip.principal)
        .map_or(0, |tip| tip.color);
    let colors = commit_colors(commits, &by_oid, tips, &trunk, spine_color);
    let mut remaining: HashSet<String> = commits.iter().map(|commit| commit.oid.clone()).collect();
    let mut lanes: Vec<Lane> = Vec::new();
    let mut rows = Vec::with_capacity(commits.len());

    for commit in commits {
        remaining.remove(&commit.oid);
        let on_trunk = trunk.contains(&commit.oid);
        if !on_trunk && !trunk.is_empty() && lanes.is_empty() {
            lanes.push(Lane::Placeholder { color: spine_color });
        }
        rows.push(layout_row(
            commit,
            &mut lanes,
            &RowCtx {
                tips,
                remaining: &remaining,
                trunk: &trunk,
                spine_color,
                colors: &colors,
            },
        ));
    }

    let columns = rows.iter().map(row_span).max().unwrap_or(0);
    HistoryGraph {
        rows,
        truncated: false,
        columns,
        tips_left_out: 0,
    }
}

fn row_span(row: &GraphRow) -> usize {
    let mut max = row.commit_lane;
    for trace in &row.traces {
        if let Some(lane) = trace.from_lane {
            max = max.max(lane);
        }
        if let Some(lane) = trace.to_lane {
            max = max.max(lane);
        }
    }
    max.saturating_add(1)
}

fn trunk_oids(by_oid: &HashMap<&str, &GraphCommit>, tips: &[GraphTip]) -> HashSet<String> {
    let Some(start) = tips
        .iter()
        .find(|tip| tip.principal)
        .map(|tip| tip.oid.as_str())
    else {
        return HashSet::new();
    };
    if !by_oid.contains_key(start) {
        return HashSet::new();
    }
    let mut trunk = HashSet::new();
    let mut cursor = Some(start.to_owned());
    while let Some(oid) = cursor {
        if !trunk.insert(oid.clone()) {
            break;
        }
        cursor = by_oid.get(oid.as_str()).and_then(|commit| {
            commit
                .parents
                .first()
                .filter(|parent| by_oid.contains_key(parent.as_str()))
                .cloned()
        });
    }
    trunk
}

/// Lane of `commit_oid`, and whether no line enters that lane from the row above.
fn occupy(
    lanes: &mut Vec<Lane>,
    commit_oid: &str,
    on_trunk: bool,
    spine_color: usize,
    commit_color: usize,
) -> (usize, bool) {
    if on_trunk {
        if let Some(lane) = lanes.first_mut() {
            if lane.is_placeholder() || lane.next() == Some(commit_oid) {
                let spawned = lane.next() != Some(commit_oid);
                *lane = Lane::Waiting {
                    next: commit_oid.to_owned(),
                    color: spine_color,
                };
                return (0, spawned);
            }
        } else {
            lanes.push(Lane::Waiting {
                next: commit_oid.to_owned(),
                color: spine_color,
            });
            return (0, true);
        }
    }

    if let Some(index) = lanes
        .iter()
        .position(|lane| lane.next() == Some(commit_oid))
    {
        return (index, false);
    }

    lanes.push(Lane::Waiting {
        next: commit_oid.to_owned(),
        color: commit_color,
    });
    (lanes.len() - 1, true)
}

struct RowCtx<'a> {
    tips: &'a [GraphTip],
    remaining: &'a HashSet<String>,
    trunk: &'a HashSet<String>,
    spine_color: usize,
    colors: &'a HashMap<String, usize>,
}

/// Lane already expecting `oid`, if joining it would not hide a second branch
/// behind another side branch that is only waiting for the principal history.
fn lane_waiting_for(lanes: &[Lane], oid: &str, trunk: &HashSet<String>) -> Option<usize> {
    let index = lanes
        .iter()
        .position(|lane| !lane.is_placeholder() && lane.next() == Some(oid))?;
    if trunk.contains(oid) && index != 0 {
        None
    } else {
        Some(index)
    }
}

fn layout_row(commit: &GraphCommit, lanes: &mut Vec<Lane>, ctx: &RowCtx<'_>) -> GraphRow {
    let on_trunk = ctx.trunk.contains(&commit.oid);
    let commit_color = ctx
        .colors
        .get(&commit.oid)
        .copied()
        .unwrap_or(ctx.spine_color);
    let (lane_idx, spawned) = occupy(lanes, &commit.oid, on_trunk, ctx.spine_color, commit_color);
    let top = lanes.clone();

    let parents = kept_parents(&commit.parents, ctx.remaining);
    let first = parents.first();
    // The principal chain keeps its parent. A side branch joins a lane that
    // already expects its parent, except when that lane is another side branch
    // waiting for the same principal commit: both stay open until they meet it.
    let merges_into = if on_trunk {
        None
    } else {
        first.and_then(|parent| {
            lane_waiting_for(&top, parent, ctx.trunk).filter(|index| *index != lane_idx)
        })
    };

    let mut extras = Vec::new();
    for parent in parents.iter().skip(1) {
        let into_top = lane_waiting_for(&top, parent, ctx.trunk);
        // A merge stroke takes the color of the parent it is joining, so a
        // selected branch stays visible up to the merge commit.
        let color = ctx.colors.get(parent).copied().unwrap_or(ctx.spine_color);
        extras.push(ExtraParent {
            parent: parent.clone(),
            color,
            into_top,
        });
    }

    let mut merging_from = Vec::new();
    let mut bottom = Vec::new();
    for (index, lane) in top.iter().enumerate() {
        if index == lane_idx {
            if merges_into.is_none()
                && let Some(parent) = first
            {
                bottom.push(BottomLane {
                    next: Some(parent.clone()),
                    color: commit_color,
                    from: Some(index),
                    continues_commit: true,
                });
            }
            for extra in &extras {
                if extra.into_top.is_none() {
                    bottom.push(BottomLane {
                        next: Some(extra.parent.clone()),
                        color: extra.color,
                        from: None,
                        continues_commit: false,
                    });
                }
            }
        } else if lane.is_placeholder() {
            bottom.push(BottomLane {
                next: None,
                color: lane.color(),
                from: None,
                continues_commit: false,
            });
        } else if lane.next() == Some(commit.oid.as_str()) {
            merging_from.push(index);
        } else {
            bottom.push(BottomLane {
                next: lane.next().map(str::to_owned),
                color: lane.color(),
                from: Some(index),
                continues_commit: false,
            });
        }
    }

    let mut traces = Vec::new();
    let mut top_to_bottom = vec![None; top.len()];
    for (index, lane) in bottom.iter().enumerate() {
        if lane.next.is_none() {
            continue;
        }
        if let Some(from) = lane.from {
            top_to_bottom[from] = Some(index);
        }
        let from_lane = if lane.continues_commit && spawned {
            None
        } else {
            lane.from
        };
        traces.push(GraphTrace {
            from_lane,
            to_lane: Some(index),
            color: lane.color,
        });
    }

    if let Some(target) = merges_into {
        if let Some(index) = top_to_bottom[target] {
            traces.push(GraphTrace {
                from_lane: None,
                to_lane: Some(index),
                color: commit_color,
            });
        }
        if !spawned {
            traces.push(GraphTrace {
                from_lane: Some(lane_idx),
                to_lane: None,
                color: commit_color,
            });
        }
    } else if first.is_none() && !spawned {
        traces.push(GraphTrace {
            from_lane: Some(lane_idx),
            to_lane: None,
            color: commit_color,
        });
    }

    for extra in &extras {
        let Some(target) = extra.into_top else {
            continue;
        };
        if let Some(index) = top_to_bottom[target] {
            traces.push(GraphTrace {
                from_lane: None,
                to_lane: Some(index),
                color: extra.color,
            });
        }
    }

    for from_index in merging_from {
        traces.push(GraphTrace {
            from_lane: Some(from_index),
            to_lane: None,
            color: top[from_index].color(),
        });
    }

    *lanes = bottom
        .into_iter()
        .map(|lane| match lane.next {
            Some(next) => Lane::Waiting {
                next,
                color: lane.color,
            },
            None => Lane::Placeholder { color: lane.color },
        })
        .collect();

    GraphRow {
        oid: commit.oid.clone(),
        summary: commit.summary.clone(),
        author: commit.author.clone(),
        co_authors: commit.co_authors.clone(),
        branches: tip_labels(ctx.tips, &commit.oid),
        commit_lane: lane_idx,
        commit_color,
        traces,
    }
}

fn kept_parents(parents: &[String], remaining: &HashSet<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut kept = Vec::new();
    for parent in parents {
        if !remaining.contains(parent) || !seen.insert(parent.clone()) {
            continue;
        }
        kept.push(parent.clone());
    }
    kept
}

fn tip_labels(tips: &[GraphTip], oid: &str) -> Vec<GraphBranch> {
    tips.iter()
        .filter(|tip| tip.oid == oid)
        .map(|tip| GraphBranch {
            name: tip.name.clone(),
            color: tip.color,
            current: tip.current,
        })
        .collect()
}

/// Color of every commit in `commits`.
///
/// The principal first-parent chain is the spine color. Other selected
/// branches then claim their own first-parent chain, oldest tip first, and
/// stop where a commit is already colored: a branch grown from another keeps
/// only the commits that are its alone. Anything still uncolored but reachable
/// from the principal (a merged branch that is not selected) takes the spine
/// color too. A commit that only a side branch brought in inherits the color
/// of the newest child that names it as a parent.
fn commit_colors(
    commits: &[GraphCommit],
    by_oid: &HashMap<&str, &GraphCommit>,
    tips: &[GraphTip],
    trunk: &HashSet<String>,
    spine_color: usize,
) -> HashMap<String, usize> {
    let mut colors: HashMap<String, usize> = HashMap::new();
    for oid in trunk {
        colors.insert(oid.clone(), spine_color);
    }

    let mut claim: Vec<&GraphTip> = tips.iter().filter(|tip| !tip.principal).collect();
    claim.sort_by_key(|tip| {
        let at = commits
            .iter()
            .position(|commit| commit.oid == tip.oid)
            .unwrap_or(0);
        std::cmp::Reverse(at)
    });
    for tip in claim {
        let mut cursor = Some(tip.oid.as_str());
        while let Some(oid) = cursor {
            if colors.contains_key(oid) || !by_oid.contains_key(oid) {
                break;
            }
            colors.insert(oid.to_owned(), tip.color);
            cursor = by_oid
                .get(oid)
                .and_then(|commit| commit.parents.first().map(String::as_str));
        }
    }

    if let Some(start) = tips.iter().find(|tip| tip.principal) {
        let mut stack = vec![start.oid.as_str()];
        let mut seen = HashSet::new();
        while let Some(oid) = stack.pop() {
            if !seen.insert(oid) {
                continue;
            }
            let Some(commit) = by_oid.get(oid) else {
                continue;
            };
            colors.entry(oid.to_owned()).or_insert(spine_color);
            for parent in &commit.parents {
                if by_oid.contains_key(parent.as_str()) {
                    stack.push(parent.as_str());
                }
            }
        }
    }

    for commit in commits {
        let Some(&color) = colors.get(&commit.oid) else {
            continue;
        };
        for parent in &commit.parents {
            if by_oid.contains_key(parent.as_str()) {
                colors.entry(parent.clone()).or_insert(color);
            }
        }
    }
    colors
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const OID_A: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    const OID_B: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

    #[test]
    fn only_three_hundred_tips_are_asked_for_the_principal_and_checkout_first() {
        // (case, distinct side tips, side tips on the first one's commit,
        // checked out apart from main, oids asked, tips left out). `main`,
        // then the checked-out `topic` when it is apart, are added last.
        let cases = [
            ("one past the cap", MAX_TIPS, 0, false, MAX_TIPS, 1),
            ("repeats use no room", MAX_TIPS, 100, false, MAX_TIPS, 1),
            ("repeats under the cap", 150, 200, false, 151, 0),
            (
                "checked out apart from main",
                MAX_TIPS,
                0,
                true,
                MAX_TIPS,
                2,
            ),
        ];
        for case @ (_, distinct, repeats, apart, asked_len, left_out) in cases {
            let side = |index: usize| GraphTip {
                name: format!("b{index}"),
                oid: format!("{index:040x}"),
                color: 1,
                principal: false,
                current: false,
            };
            let mut tips: Vec<GraphTip> = (0..distinct).map(side).collect();
            tips.extend((0..repeats).map(|_| side(0)));
            tips.push(GraphTip {
                name: "main".to_owned(),
                oid: "f".repeat(40),
                color: 0,
                principal: true,
                current: !apart,
            });
            let mut first = vec!["f".repeat(40)];
            if apart {
                tips.push(GraphTip {
                    name: "topic".to_owned(),
                    oid: "e".repeat(40),
                    color: 2,
                    principal: false,
                    current: true,
                });
                first.push("e".repeat(40));
            }
            let (asked, dropped) = oids_to_follow(&tips);
            assert_eq!(asked.len(), asked_len, "{case:?}");
            assert_eq!(dropped, left_out, "{case:?}");
            assert_eq!(asked[..first.len()], first[..], "{case:?}");
            let unique: HashSet<_> = asked.iter().collect();
            assert_eq!(unique.len(), asked.len(), "{case:?}: an oid asked twice");
        }
    }
    const OID_C: &str = "8b137891791fe96927ad78e64b0aad7bded08eec";

    fn record_with(
        oid: &str,
        parents: &str,
        author: (&str, &str),
        summary: &[u8],
        trailers: &[u8],
    ) -> Vec<u8> {
        let mut out = format!(
            "{oid}\x1f{parents}\x1f{}<{}>{}<{}>\x1f",
            author.0, author.1, author.0, author.1
        )
        .into_bytes();
        out.extend_from_slice(summary);
        out.push(TRAILERS_START);
        out.extend_from_slice(trailers);
        out.push(0);
        out
    }

    fn record(oid: &str, parents: &str, summary: &[u8]) -> Vec<u8> {
        record_with(
            oid,
            parents,
            ("cthulhu", "cthulhu@example.invalid"),
            summary,
            b"",
        )
    }

    fn commit(oid: &str, summary: &str, parents: &[&str]) -> GraphCommit {
        GraphCommit {
            oid: oid.to_owned(),
            summary: summary.to_owned(),
            parents: parents.iter().map(|parent| (*parent).to_owned()).collect(),
            author: Person::new("cthulhu", "cthulhu@example.invalid"),
            co_authors: Vec::new(),
        }
    }

    fn tip(name: &str, oid: &str, color: usize) -> GraphTip {
        GraphTip {
            name: name.to_owned(),
            oid: oid.to_owned(),
            color,
            principal: false,
            current: false,
        }
    }

    /// `commits` laid out with `main` at `main_oid` as the principal tip,
    /// in color 0, ahead of `others`. No layout may break a lane between
    /// one row and the next.
    #[track_caller]
    fn on_main(commits: &[GraphCommit], main_oid: &str, others: &[GraphTip]) -> HistoryGraph {
        let mut tips = vec![tip("main", main_oid, 0)];
        tips[0].principal = true;
        tips.extend_from_slice(others);
        let graph = layout_graph(commits, &tips);
        assert!(connected(&graph.rows));
        graph
    }

    fn connected(rows: &[GraphRow]) -> bool {
        rows.windows(2).all(|pair| {
            let bottom: BTreeSet<_> = pair[0]
                .traces
                .iter()
                .filter_map(|trace| trace.to_lane)
                .collect();
            let top: BTreeSet<_> = pair[1]
                .traces
                .iter()
                .filter_map(|trace| trace.from_lane)
                .collect();
            bottom == top
        })
    }

    #[test]
    fn malformed_graph_records_are_rejected() {
        assert_eq!(parse_graph_log(b""), Some(Vec::new()));
        assert_eq!(parse_graph_log(b"\0\0"), Some(Vec::new()));
        assert_eq!(parse_graph_log(b"no separator\0"), None);
        assert_eq!(parse_graph_log(&record("not-hex", "", b"x")), None);
        assert_eq!(parse_graph_log(&record(OID_A, "not-a-hash", b"x")), None);
        // The old three-field format has no author or trailer block.
        let old = format!("{OID_A}\x1f\x1fsummary\0");
        assert_eq!(parse_graph_log(old.as_bytes()), None);
    }

    #[test]
    fn a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author() {
        let mut out = format!(
            "{OID_A}\x1f\x1fGreat Old One<great@rlyeh.test>cthulhu<cthulhu@example.invalid>\x1f"
        )
        .into_bytes();
        out.extend_from_slice(b"Rise\x1fagain");
        out.push(TRAILERS_START);
        out.extend_from_slice(
            b"Co-authored-by: cthulhu <cthulhu@example.invalid>\n\
              Co-authored-by: cthulhu <second@example.invalid>\n\
              Co-authored-by: Tag\x1fged <tag@example.invalid>\n",
        );
        out.push(0);
        let commits = parse_graph_log(&out).expect("parsable");
        let commit = &commits[0];
        assert_eq!(commit.summary, "Rise\u{1f}again");
        assert_eq!(commit.author.name, "Great Old One");
        assert_eq!(
            commit.author.aliases,
            ["cthulhu@example.invalid", "second@example.invalid"]
        );
        assert_eq!(
            commit.co_authors,
            [Person::new("Tag\u{1f}ged", "tag@example.invalid")]
        );
    }

    #[test]
    fn a_record_separator_inside_the_subject_stays_in_the_summary() {
        let stdout = record_with(
            OID_A,
            "",
            ("Ada", "ada@example.invalid"),
            b"subject\x1ewith a separator",
            b"",
        );
        let commits = parse_graph_log(&stdout).expect("parsable");
        assert_eq!(commits[0].summary, "subject\u{1e}with a separator");
    }

    #[test]
    fn linear_history_is_one_lane() {
        let commits = vec![
            commit("a", "third", &["b"]),
            commit("b", "second", &["c"]),
            commit("c", "first", &[]),
        ];
        let graph = on_main(&commits, "a", &[]);
        assert_eq!(graph.columns, 1);
        assert!(graph.rows.iter().all(|row| row.commit_lane == 0));
        assert_eq!(graph.rows[0].branches[0].name, "main");
        assert_eq!(graph.rows[0].commit_color, 0);
        assert_eq!(graph.rows[1].branches, []);
        assert_eq!(
            graph.rows[0].traces,
            vec![GraphTrace {
                from_lane: None,
                to_lane: Some(0),
                color: 0,
            }]
        );
        assert_eq!(
            graph.rows[1].traces,
            vec![GraphTrace {
                from_lane: Some(0),
                to_lane: Some(0),
                color: 0,
            }]
        );
        assert_eq!(
            graph.rows[2].traces,
            vec![GraphTrace {
                from_lane: Some(0),
                to_lane: None,
                color: 0,
            }]
        );
    }

    /// One history laid out with `main` at `main` and `tips` selected.
    struct Layout {
        what: &'static str,
        main: &'static str,
        /// Selected besides `main`: (branch name, tip oid, color).
        tips: &'static [(&'static str, &'static str, usize)],
        /// Newest first: (oid, also the summary, parents, lane, color).
        rows: &'static [(&'static str, &'static [&'static str], usize, usize)],
        columns: usize,
        /// Traces the layout must draw: (row oid, from lane, to lane, color).
        traces: &'static [(&'static str, Option<usize>, Option<usize>, usize)],
    }

    /// Every selected branch runs in its own lane and color beside the
    /// principal spine, meets it where the histories meet, and labels the
    /// row of its tip. Only selected branches lend a color.
    #[test]
    fn selected_branches_keep_their_lanes_and_colors() {
        let cases = [
            Layout {
                what: "main is newer, so it is drawn first and keeps the left lane",
                main: "main",
                tips: &[("feature", "feature", 3)],
                rows: &[
                    ("main", &["base"], 0, 0),
                    ("feature", &["base"], 1, 3),
                    ("base", &[], 0, 0),
                ],
                columns: 2,
                traces: &[("feature", None, Some(0), 3)],
            },
            Layout {
                what: "feature is newer, so it is listed first; main still owns lane 0",
                main: "main",
                tips: &[("feature", "feature", 1)],
                rows: &[
                    ("feature", &["base"], 1, 1),
                    ("main", &["base"], 0, 0),
                    ("base", &[], 0, 0),
                ],
                columns: 2,
                traces: &[("base", Some(1), None, 1)],
            },
            Layout {
                what: "a merged branch returns to the principal lane",
                main: "merge",
                tips: &[("feature", "feature", 1)],
                rows: &[
                    ("merge", &["mainline", "feature"], 0, 0),
                    ("mainline", &["base"], 0, 0),
                    ("feature", &["base"], 1, 1),
                    ("base", &[], 0, 0),
                ],
                columns: 2,
                traces: &[("feature", None, Some(0), 1)],
            },
            Layout {
                what: "two side branches join the same principal commit",
                main: "main",
                tips: &[("feature", "feature", 1), ("topic", "topic", 2)],
                rows: &[
                    ("feature", &["base"], 1, 1),
                    ("topic", &["base"], 2, 2),
                    ("main", &["base"], 0, 0),
                    ("base", &[], 0, 0),
                ],
                columns: 3,
                traces: &[("base", Some(1), None, 1), ("base", Some(2), None, 2)],
            },
            Layout {
                what: "a branch grown from another selected one colors only its own commits",
                main: "main",
                tips: &[("feature", "feature", 1), ("topic", "topic", 2)],
                rows: &[
                    ("feature", &["topic"], 1, 1),
                    ("topic", &["base"], 1, 2),
                    ("main", &["base"], 0, 0),
                    ("base", &[], 0, 0),
                ],
                columns: 2,
                traces: &[],
            },
            Layout {
                what: "a branch already on the spine only adds its label",
                main: "main",
                tips: &[("old", "old", 2)],
                rows: &[
                    ("main", &["old"], 0, 0),
                    ("old", &["base"], 0, 0),
                    ("base", &[], 0, 0),
                ],
                columns: 1,
                traces: &[],
            },
            Layout {
                what: "two branches on one commit share the dot",
                main: "a",
                tips: &[("feature", "a", 4)],
                rows: &[("a", &[], 0, 0)],
                columns: 1,
                traces: &[],
            },
            Layout {
                what: "merged history is one color when only the principal is selected",
                main: "m",
                tips: &[],
                rows: &[
                    ("m", &["a", "b"], 0, 0),
                    ("a", &["c"], 0, 0),
                    ("b", &["c"], 1, 0),
                    ("c", &[], 0, 0),
                ],
                columns: 2,
                traces: &[],
            },
            Layout {
                what: "a selected branch keeps its color through two merges",
                main: "m2",
                tips: &[("feature", "f2", 1)],
                rows: &[
                    ("m2", &["m1", "f2"], 0, 0),
                    ("f2", &["f1"], 1, 1),
                    ("m1", &["base", "f1"], 0, 0),
                    ("f1", &["base"], 1, 1),
                    ("base", &[], 0, 0),
                ],
                columns: 2,
                traces: &[("m2", None, Some(1), 1), ("m1", None, Some(1), 1)],
            },
            Layout {
                what: "an unselected branch merged into a selected one inherits its color",
                main: "main",
                tips: &[("feature", "feature", 1)],
                rows: &[
                    ("feature", &["merge"], 1, 1),
                    ("main", &["base"], 0, 0),
                    ("merge", &["fline", "side"], 1, 1),
                    ("side", &["base"], 2, 1),
                    ("fline", &["base"], 1, 1),
                    ("base", &[], 0, 0),
                ],
                columns: 3,
                // main's lane still crosses the side row, in the principal color.
                traces: &[("side", None, Some(0), 1), ("side", Some(0), Some(0), 0)],
            },
            Layout {
                what: "a branch merged into main and into a newer selected one keeps the principal color",
                main: "m",
                tips: &[("feature", "fm", 1)],
                rows: &[
                    ("fm", &["f1", "u"], 1, 1),
                    ("m", &["a", "u"], 0, 0),
                    ("u", &["base"], 2, 0),
                    ("f1", &["base"], 1, 1),
                    ("a", &["base"], 0, 0),
                    ("base", &[], 0, 0),
                ],
                columns: 3,
                traces: &[("fm", None, Some(2), 0), ("m", None, Some(2), 0)],
            },
            Layout {
                what: "main older than every commit listed leaves the left lane to the branch",
                main: "m",
                tips: &[("feature", "f2", 1)],
                rows: &[("f2", &["f1"], 0, 1), ("f1", &["m"], 0, 1)],
                columns: 1,
                traces: &[("f2", None, Some(0), 1), ("f1", Some(0), None, 1)],
            },
        ];
        for case in cases {
            let what = case.what;
            let commits: Vec<GraphCommit> = case
                .rows
                .iter()
                .map(|(oid, parents, ..)| commit(oid, oid, parents))
                .collect();
            let others: Vec<GraphTip> = case
                .tips
                .iter()
                .map(|(name, oid, color)| tip(name, oid, *color))
                .collect();
            let graph = on_main(&commits, case.main, &others);
            assert_eq!(graph.columns, case.columns, "{what}");
            assert_eq!(graph.rows.len(), case.rows.len(), "{what}");
            let selected: Vec<(&str, &str, usize)> = std::iter::once(("main", case.main, 0))
                .chain(case.tips.iter().copied())
                .collect();
            for (row, &(oid, _, lane, color)) in graph.rows.iter().zip(case.rows) {
                let shown = (row.summary.as_str(), row.commit_lane, row.commit_color);
                assert_eq!(shown, (oid, lane, color), "{what}");
                let labels: Vec<(&str, usize)> = row
                    .branches
                    .iter()
                    .map(|branch| (branch.name.as_str(), branch.color))
                    .collect();
                let tipped: Vec<(&str, usize)> = selected
                    .iter()
                    .filter(|(_, tip, _)| *tip == oid)
                    .map(|&(name, _, color)| (name, color))
                    .collect();
                assert_eq!(labels, tipped, "{what}: labels of {oid}");
                assert!(
                    row.traces
                        .iter()
                        .all(|trace| selected.iter().any(|tip| tip.2 == trace.color)),
                    "{what}: {oid} draws a color no selected branch has: {:?}",
                    row.traces
                );
            }
            for &(oid, from_lane, to_lane, color) in case.traces {
                let trace = GraphTrace {
                    from_lane,
                    to_lane,
                    color,
                };
                let row = row_named(&graph, oid);
                assert!(
                    row.traces.contains(&trace),
                    "{what}: {oid} lacks {trace:?} in {:?}",
                    row.traces
                );
            }
        }
    }

    #[test]
    fn a_merge_opens_a_lane_and_shifts_the_ones_to_its_right() {
        let commits = vec![
            commit("m", "merge", &["a", "b"]),
            commit("a", "left", &["c", "d"]),
            commit("b", "right", &["c"]),
            commit("d", "side", &["c"]),
            commit("c", "base", &[]),
        ];
        let graph = on_main(&commits, "m", &[]);
        assert!(graph.columns >= 3);

        let merge = &graph.rows[0];
        assert_eq!(merge.commit_lane, 0);
        assert!(merge.traces.iter().any(|trace| trace.to_lane == Some(0)));
        assert!(merge.traces.iter().any(|trace| trace.to_lane == Some(1)));

        let left = &graph.rows[1];
        assert!(
            left.traces
                .iter()
                .any(|trace| { trace.from_lane == Some(1) && trace.to_lane == Some(2) })
        );

        let right = &graph.rows[2];
        assert_eq!(right.summary, "right");
        assert_eq!(right.commit_lane, 2);
        assert!(
            right
                .traces
                .iter()
                .any(|trace| { trace.from_lane.is_none() && trace.to_lane == Some(0) })
        );
    }

    #[test]
    fn a_parent_outside_the_list_does_not_leave_a_dangling_lane() {
        let graph = on_main(&[commit("a", "tip", &["missing"])], "a", &[]);
        assert_eq!(graph.columns, 1);
        assert_eq!(graph.rows[0].traces, []);
    }

    /// Git never prints a parent cycle; a fake git can. The principal's
    /// first-parent walk stops where it has been, so the layout returns.
    #[test]
    fn a_parent_cycle_is_laid_out_once() {
        /// Newest first: (oid, parents).
        type Listed = &'static [(&'static str, &'static [&'static str])];
        // (case, the commits git lists)
        let cases: [(&str, Listed); 3] = [
            ("a commit its own parent", &[("a", &["a"])]),
            ("two commits", &[("a", &["b"]), ("b", &["a"])]),
            (
                "a loop below the tip",
                &[("a", &["b"]), ("b", &["c"]), ("c", &["b"])],
            ),
        ];
        for case @ (_, listed) in cases {
            let commits: Vec<GraphCommit> = listed
                .iter()
                .map(|(oid, parents)| commit(oid, oid, parents))
                .collect();
            let mut main = tip("main", "a", 0);
            main.principal = true;
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(layout_graph(&commits, &[main]).rows.len());
            });
            let rows = rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap_or_else(|error| panic!("{case:?}: layout_graph did not return: {error}"));
            assert_eq!(rows, listed.len(), "{case:?}");
        }
    }

    #[test]
    fn unrelated_histories_do_not_meet() {
        let commits = vec![
            commit("other", "other tip", &["other-base"]),
            commit("main", "main tip", &["main-base"]),
            commit("other-base", "other base", &[]),
            commit("main-base", "main base", &[]),
        ];
        let graph = on_main(&commits, "main", &[tip("other", "other", 1)]);
        assert_eq!(row_named(&graph, "main tip").commit_lane, 0);
        assert_eq!(row_named(&graph, "other tip").commit_lane, 1);
        assert!(graph.rows.iter().all(|row| {
            row.traces
                .iter()
                .all(|trace| match (trace.from_lane, trace.to_lane) {
                    (Some(from), Some(to)) => from == to,
                    (Some(from), None) => from == row.commit_lane,
                    _ => true,
                })
        }));
    }

    #[test]
    fn the_checked_out_tip_is_marked_current_on_its_row() {
        let mut feature = tip("feature", "a", 1);
        feature.current = true;
        let graph = on_main(&[commit("a", "shared", &[])], "a", &[feature]);
        let labels = &graph.rows[0].branches;
        assert!(!labels[0].current);
        assert!(labels[1].current);
        assert_eq!(labels[1].name, "feature");
    }

    fn row_named<'a>(graph: &'a HistoryGraph, summary: &str) -> &'a GraphRow {
        graph
            .rows
            .iter()
            .find(|row| row.summary == summary)
            .unwrap_or_else(|| panic!("missing {summary}"))
    }

    fn choice<'a>(
        name: &'a str,
        oid: &'a str,
        current: bool,
        when: Option<i64>,
        checked: bool,
    ) -> GraphCandidate<'a> {
        GraphCandidate {
            name,
            oid: Some(oid),
            current,
            committer_time: when,
            checked,
        }
    }

    #[test]
    fn the_checked_out_branch_is_not_principal_just_for_being_current() {
        let branches = [
            choice("feature", OID_A, true, Some(1), true),
            choice("topic", OID_B, false, Some(40), true),
        ];
        let tips = graph_tips(&branches, None);
        assert_eq!(principal_name(&tips), "topic");
        let feature = tips.iter().find(|tip| tip.name == "feature").unwrap();
        assert!(feature.current);
        assert!(!feature.principal);
    }

    #[test]
    fn unchecking_a_branch_does_not_recolor_the_ones_still_shown() {
        // (name, color, principal, current) of each tip shown with one row
        // unchecked. `feature` is checked out; a checked `main` is principal.
        let tips = |unchecked: &str| -> Vec<(String, usize, bool, bool)> {
            let branches = ["feature", "main", "topic"].map(|name| {
                let (oid, when) = match name {
                    "feature" => (OID_A, 1),
                    "main" => (OID_B, 50),
                    _ => (OID_C, 40),
                };
                choice(name, oid, name == "feature", Some(when), name != unchecked)
            });
            graph_tips(&branches, None)
                .into_iter()
                .map(|tip| (tip.name, tip.color, tip.principal, tip.current))
                .collect()
        };
        let row =
            |name: &str, color, principal, current| (name.to_owned(), color, principal, current);
        let feature = row("feature", 1, false, true);
        let main = row("main", 0, true, false);
        let topic = row("topic", 3, false, false);
        assert_eq!(tips(""), [feature.clone(), main.clone(), topic.clone()]);
        assert_eq!(tips("feature"), [main.clone(), topic]);
        assert_eq!(tips("topic"), [feature, main]);
    }

    #[test]
    fn an_unchecked_checkout_falls_back_to_main_then_master_then_trunk() {
        let on_feature = [
            choice("feature", OID_A, true, Some(90), false),
            choice("topic", OID_B, false, Some(80), true),
            choice("main", OID_C, false, Some(1), true),
        ];
        assert_eq!(principal_name(&graph_tips(&on_feature, None)), "main");

        let master = [
            choice("feature", OID_A, false, Some(90), true),
            choice("master", OID_B, false, Some(1), true),
        ];
        assert_eq!(principal_name(&graph_tips(&master, None)), "master");

        let trunk = [
            choice("feature", OID_A, false, Some(90), true),
            choice("trunk", OID_B, false, Some(1), true),
        ];
        assert_eq!(principal_name(&graph_tips(&trunk, None)), "trunk");

        // With more than one checked, the order of the names decides, not the dates.
        let all_three = [
            choice("feature", OID_A, false, Some(90), true),
            choice("trunk", OID_B, false, Some(3), true),
            choice("master", OID_C, false, Some(2), true),
            choice("main", OID_A, false, Some(1), true),
        ];
        assert_eq!(principal_name(&graph_tips(&all_three, None)), "main");
        assert_eq!(principal_name(&graph_tips(&all_three[..3], None)), "master");
    }

    #[test]
    fn without_a_default_name_the_newest_tip_is_principal() {
        // A newer row that is unchecked, or has no commit, is not drawn, so
        // it cannot hold the principal lane.
        let branches = [
            choice("old", OID_A, false, Some(10), true),
            choice("new", OID_B, false, Some(40), true),
            choice("mid", OID_C, false, None, true),
            choice("hidden", OID_A, false, Some(99), false),
            GraphCandidate {
                name: "unborn",
                oid: None,
                current: false,
                committer_time: Some(98),
                checked: true,
            },
        ];
        let tips = graph_tips(&branches, None);
        assert_eq!(principal_name(&tips), "new");
        assert_eq!(tips.iter().find(|tip| tip.principal).unwrap().color, 0);
    }

    #[test]
    fn equal_committer_times_keep_the_earlier_sidebar_row() {
        let branches = [
            choice("beta", OID_A, false, Some(10), true),
            choice("alpha", OID_B, false, Some(10), true),
        ];
        assert_eq!(principal_name(&graph_tips(&branches, None)), "beta");
    }

    #[test]
    fn a_checked_main_is_principal_ahead_of_detached_head() {
        let branches = [choice("main", OID_A, false, Some(10), true)];
        let tips = graph_tips(&branches, Some(OID_B));
        let main = tips.iter().find(|tip| tip.name == "main").unwrap();
        assert!(main.principal);
        assert_eq!(main.color, 0);
        assert!(!main.current);
        let head = tips.iter().find(|tip| tip.name == "HEAD").expect("head");
        assert!(!head.principal);
        assert!(head.current);
        assert_eq!(head.color, 2);
        assert_eq!(head.oid, OID_B);
    }

    #[test]
    fn detached_head_is_principal_when_no_default_branch_is_checked() {
        let branches = [choice("feature", OID_A, false, Some(10), true)];
        let tips = graph_tips(&branches, Some(OID_B));
        let head = tips.iter().find(|tip| tip.name == "HEAD").expect("head");
        assert!(head.principal);
        assert!(head.current);
        assert_eq!(head.color, 0);
        assert_eq!(head.oid, OID_B);
        let feature = tips.iter().find(|tip| tip.name == "feature").unwrap();
        assert!(!feature.principal);
        assert_eq!(feature.color, 1);
    }

    #[test]
    fn unchecked_branches_and_branches_without_commits_are_left_out() {
        let branches = [
            GraphCandidate {
                name: "main",
                oid: None,
                current: true,
                committer_time: None,
                checked: true,
            },
            choice("feature", OID_A, false, Some(10), false),
        ];
        assert_eq!(graph_tips(&branches, None), []);
    }

    #[test]
    fn a_late_sidebar_row_repeats_a_slot_without_taking_the_principal_color() {
        let mut branches = Vec::new();
        for index in 0..8 {
            branches.push(choice(
                match index {
                    0 => "b0",
                    1 => "b1",
                    2 => "b2",
                    3 => "b3",
                    4 => "b4",
                    5 => "b5",
                    6 => "b6",
                    _ => "b7",
                },
                match index {
                    0 => OID_A,
                    1 => OID_B,
                    _ => OID_C,
                },
                false,
                Some(1),
                true,
            ));
        }
        branches.push(choice("main", OID_A, true, Some(9), true));
        let tips = graph_tips(&branches, None);
        let color = |name: &str| tips.iter().find(|tip| tip.name == name).unwrap().color;
        assert_eq!(color("main"), 0);
        assert_eq!(color("b0"), color("b7"));
        assert_ne!(color("b0"), color("b1"));
        assert_ne!(color("b0"), 0);
    }

    fn principal_name(tips: &[GraphTip]) -> &str {
        tips.iter()
            .find(|tip| tip.principal)
            .map(|tip| tip.name.as_str())
            .expect("principal")
    }
}
