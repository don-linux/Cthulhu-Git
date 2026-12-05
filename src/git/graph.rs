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
use super::log::{Person, UTF8_OUTPUT, author_and_co_authors};

/// Between the subject and the trailer block: a different byte from the
/// field separator, so a unit separator in either one stays put.
const TRAILERS_START: u8 = 0x1e;

/// Oid, parents, author after and before `.mailmap`, subject, then the
/// trailer block. `%(trailers)` with `only` and `unfold` exists since Git
/// 2.15, the minimum this app accepts.
const GRAPH_FORMAT: &str =
    "--format=%H%x1f%P%x1f%aN%x1f%aE%x1f%an%x1f%ae%x1f%s%x1e%(trailers:only,unfold)";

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
    pub truncated: bool,
    /// Widest row, so the hash column lines up down the list.
    pub columns: usize,
    /// Checked tips past [`MAX_TIPS`], whose history was not asked for.
    pub tips_left_out: usize,
}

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
    pub commit_color: usize,
    pub traces: Vec<GraphTrace>,
}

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
/// Both at once used to be representable.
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

struct BottomLane {
    next: Option<String>,
    color: usize,
    from: Option<usize>,
    continues_commit: bool,
    placeholder: bool,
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
    parse_oid(&output.stdout).ok_or_else(|| {
        super::exec::rejected(
            &format!("git {}", args.join(" ")),
            "unrecognized rev-parse output",
        )
    })
}

fn parse_oid(stdout: &[u8]) -> Option<String> {
    let mut bytes = stdout.to_vec();
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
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

/// Painted slot for a sidebar row. Principal is always 0. Other rows use
/// slots 1 through 7, and the eighth non-principal row repeats slot 1.
/// `sidebar_index.max(1)` made index 0 and index 1 the same slot.
fn lane_color(sidebar_index: usize, principal: bool) -> usize {
    if principal {
        0
    } else {
        1 + sidebar_index % (LANE_COLORS - 1)
    }
}

/// The palette slot a stored color paints. Kept next to [`lane_color`] so the
/// theme's modulo cannot drift from the assignment.
pub fn painted_lane_color(color: usize) -> usize {
    color % LANE_COLORS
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
    for oid in oids_to_follow(tips) {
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
    graph.tips_left_out = tips.len().saturating_sub(MAX_TIPS);
    Ok(graph)
}

/// Oids `git log` is asked for: the principal and the current tip first,
/// then the rest, at most [`MAX_TIPS`], with a repeated oid kept once.
fn oids_to_follow(tips: &[GraphTip]) -> Vec<&str> {
    let (first, rest): (Vec<_>, Vec<_>) = tips.iter().partition(|tip| tip.principal || tip.current);
    let mut seen = HashSet::new();
    first
        .into_iter()
        .chain(rest)
        .take(MAX_TIPS)
        .filter_map(|tip| seen.insert(tip.oid.as_str()).then_some(tip.oid.as_str()))
        .collect()
}

fn is_oid(oid: &str) -> bool {
    !oid.is_empty() && oid.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Parses `git log -z` records written with [`GRAPH_FORMAT`].
///
/// Parents are space-separated. The first six unit separators split the
/// fixed fields and the last record separator starts the trailer block, so a
/// unit separator inside the summary stays in the summary.
pub(crate) fn parse_graph_log(stdout: &[u8]) -> Option<Vec<GraphCommit>> {
    stdout
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(parse_graph_record)
        .collect()
}

fn parse_graph_record(record: &[u8]) -> Option<GraphCommit> {
    let parts = super::log::split_fields(record, 7)?;
    let oid = parts[0];
    let parents = parts[1];
    let identity = [parts[2], parts[3], parts[4], parts[5]];
    let rest = parts[6];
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
    let trunk = trunk_oids(commits, tips);
    let spine_color = tips
        .iter()
        .find(|tip| tip.principal)
        .map_or(0, |tip| tip.color);
    let colors = commit_colors(commits, tips, &trunk, spine_color);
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

fn trunk_oids(commits: &[GraphCommit], tips: &[GraphTip]) -> HashSet<String> {
    let Some(start) = tips
        .iter()
        .find(|tip| tip.principal)
        .map(|tip| tip.oid.as_str())
    else {
        return HashSet::new();
    };
    let mut by_oid: HashMap<&str, &GraphCommit> = HashMap::new();
    for commit in commits {
        by_oid.insert(commit.oid.as_str(), commit);
    }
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

    let mut seen = HashSet::new();
    if let Some(parent) = first {
        seen.insert(parent.clone());
    }
    let mut extras = Vec::new();
    for parent in parents.iter().skip(1) {
        if !seen.insert(parent.clone()) {
            continue;
        }
        let into_top = lane_waiting_for(&top, parent, ctx.trunk);
        if into_top.is_some() && into_top == merges_into {
            continue;
        }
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
                    placeholder: false,
                });
            }
            for extra in &extras {
                if extra.into_top.is_none() {
                    bottom.push(BottomLane {
                        next: Some(extra.parent.clone()),
                        color: extra.color,
                        from: None,
                        continues_commit: false,
                        placeholder: false,
                    });
                }
            }
        } else if lane.is_placeholder() {
            bottom.push(BottomLane {
                next: None,
                color: lane.color(),
                from: None,
                continues_commit: false,
                placeholder: true,
            });
        } else if lane.next() == Some(commit.oid.as_str()) {
            merging_from.push(index);
        } else {
            bottom.push(BottomLane {
                next: lane.next().map(str::to_owned),
                color: lane.color(),
                from: Some(index),
                continues_commit: false,
                placeholder: false,
            });
        }
    }

    let mut traces = Vec::new();
    let mut top_to_bottom = vec![None; top.len()];
    for (index, lane) in bottom.iter().enumerate() {
        if lane.placeholder {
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
            Some(next) if !lane.placeholder => Lane::Waiting {
                next,
                color: lane.color,
            },
            _ => Lane::Placeholder { color: lane.color },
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
    tips: &[GraphTip],
    trunk: &HashSet<String>,
    spine_color: usize,
) -> HashMap<String, usize> {
    let mut by_oid: HashMap<&str, &GraphCommit> = HashMap::new();
    for commit in commits {
        by_oid.insert(commit.oid.as_str(), commit);
    }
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

    use super::super::log::FIELD_SEPARATOR;
    use super::*;

    const OID_A: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
    const OID_B: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

    #[test]
    fn only_three_hundred_tips_are_asked_for_and_the_principal_is_first() {
        let mut tips: Vec<GraphTip> = (0..MAX_TIPS)
            .map(|index| GraphTip {
                name: format!("b{index}"),
                oid: format!("{index:040x}"),
                color: 1,
                principal: false,
                current: false,
            })
            .collect();
        tips.push(GraphTip {
            name: "main".to_owned(),
            oid: "f".repeat(40),
            color: 0,
            principal: true,
            current: true,
        });
        let asked = oids_to_follow(&tips);
        assert_eq!(asked.len(), MAX_TIPS);
        assert_eq!(asked[0], "f".repeat(40));
        assert_eq!(tips.len().saturating_sub(MAX_TIPS), 1);
    }
    const OID_C: &str = "8b137891791fe96927ad78e64b0aad7bded08eec";

    fn record_with(
        oid: &str,
        parents: &str,
        author: (&str, &str),
        summary: &[u8],
        trailers: &[u8],
    ) -> Vec<u8> {
        let mut out = oid.as_bytes().to_vec();
        for field in [
            parents.as_bytes(),
            author.0.as_bytes(),
            author.1.as_bytes(),
            author.0.as_bytes(),
            author.1.as_bytes(),
        ] {
            out.push(FIELD_SEPARATOR);
            out.extend_from_slice(field);
        }
        out.push(FIELD_SEPARATOR);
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

    fn spine(name: &str, oid: &str, color: usize) -> GraphTip {
        let mut tip = tip(name, oid, color);
        tip.principal = true;
        tip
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
    fn parses_parents_and_keeps_a_separator_in_the_summary() {
        let mut stdout = record(OID_A, &format!("{OID_B} {OID_C}"), b"merge\x1f topic");
        stdout.extend(record(OID_B, "", b"root"));
        let commits = parse_graph_log(&stdout).expect("parsable");
        assert_eq!(
            commits,
            vec![
                GraphCommit {
                    oid: OID_A.to_owned(),
                    summary: "merge\u{1f} topic".to_owned(),
                    parents: vec![OID_B.to_owned(), OID_C.to_owned()],
                    author: Person::new("cthulhu", "cthulhu@example.invalid"),
                    co_authors: Vec::new(),
                },
                GraphCommit {
                    oid: OID_B.to_owned(),
                    summary: "root".to_owned(),
                    parents: Vec::new(),
                    author: Person::new("cthulhu", "cthulhu@example.invalid"),
                    co_authors: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn parses_the_author_and_co_author_trailers() {
        let stdout = record_with(
            OID_A,
            "",
            ("Fernando Diaz", "fernando@example.invalid"),
            b"Improved graph",
            b"Co-authored-by: Cursor Agent <cursoragent@cursor.com>\n\
              Co-authored-by: Fernando Diaz <don-linux@users.noreply.github.com>\n",
        );
        let commits = parse_graph_log(&stdout).expect("parsable");
        let commit = &commits[0];
        assert_eq!(commit.summary, "Improved graph");
        assert_eq!(commit.author.name, "Fernando Diaz");
        assert_eq!(commit.author.email, "fernando@example.invalid");
        assert_eq!(
            commit.author.aliases,
            ["don-linux@users.noreply.github.com"]
        );
        assert_eq!(
            commit.co_authors,
            [Person::new("Cursor Agent", "cursoragent@cursor.com")]
        );

        let graph = layout_graph(&commits, &[spine("main", OID_A, 0)]);
        assert_eq!(graph.rows[0].author, commit.author);
        assert_eq!(graph.rows[0].co_authors, commit.co_authors);
    }

    #[test]
    fn malformed_graph_records_are_rejected() {
        assert_eq!(parse_graph_log(b""), Some(Vec::new()));
        assert_eq!(parse_graph_log(b"no separator\0"), None);
        assert_eq!(parse_graph_log(&record("not-hex", "", b"x")), None);
        assert_eq!(parse_graph_log(&record(OID_A, "not-a-hash", b"x")), None);
        // The old three-field format has no author or trailer block.
        let old = format!("{OID_A}\x1f\x1fsummary\0");
        assert_eq!(parse_graph_log(old.as_bytes()), None);
    }

    #[test]
    fn a_mailmapped_author_named_again_in_a_trailer_is_not_a_co_author() {
        let mut out = OID_A.as_bytes().to_vec();
        for field in [
            "",
            "Great Old One",
            "great@rlyeh.test",
            "cthulhu",
            "cthulhu@example.invalid",
        ] {
            out.push(FIELD_SEPARATOR);
            out.extend_from_slice(field.as_bytes());
        }
        out.push(FIELD_SEPARATOR);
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
    fn every_small_linear_history_keeps_the_principal_on_lane_zero() {
        for length in 1..=8 {
            let commits: Vec<GraphCommit> = (0..length)
                .map(|index| {
                    let oid = format!("{:040x}", length - index);
                    let parents = if index + 1 == length {
                        Vec::new()
                    } else {
                        vec![format!("{:040x}", length - index - 1)]
                    };
                    commit(
                        &oid,
                        "step",
                        &parents.iter().map(String::as_str).collect::<Vec<_>>(),
                    )
                })
                .collect();
            let graph = layout_graph(&commits, &[spine("main", &commits[0].oid, 0)]);
            assert!(connected(&graph.rows), "length {length}");
            assert!(graph.columns >= 1, "length {length}");
            assert!(
                graph.rows.iter().all(|row| {
                    row.commit_lane < graph.columns
                        && row.traces.iter().all(|trace| {
                            trace.from_lane.is_none_or(|lane| lane < graph.columns)
                                && trace.to_lane.is_none_or(|lane| lane < graph.columns)
                        })
                }),
                "length {length}"
            );
            assert!(
                graph.rows.iter().all(|row| row.commit_lane == 0),
                "length {length}"
            );
        }
    }

    #[test]
    fn linear_history_is_one_lane() {
        let commits = vec![
            commit("a", "third", &["b"]),
            commit("b", "second", &["c"]),
            commit("c", "first", &[]),
        ];
        let graph = layout_graph(&commits, &[spine("main", "a", 0)]);
        assert!(connected(&graph.rows));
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

    #[test]
    fn diverging_branches_meet_at_their_parent() {
        // main is newer, so it is drawn first and keeps the left lane.
        let commits = vec![
            commit("main", "on main", &["base"]),
            commit("feature", "on feature", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[spine("main", "main", 0), tip("feature", "feature", 3)],
        );
        assert!(connected(&graph.rows));
        assert_eq!(graph.columns, 2);

        let main = &graph.rows[0];
        assert_eq!(main.commit_lane, 0);
        assert_eq!(main.commit_color, 0);
        assert_eq!(main.branches[0].name, "main");

        let feature = &graph.rows[1];
        assert_eq!(feature.commit_lane, 1);
        assert_eq!(feature.commit_color, 3);
        assert!(feature.traces.iter().any(|trace| {
            trace.from_lane.is_none() && trace.to_lane == Some(0) && trace.color == 3
        }));

        let base = &graph.rows[2];
        assert_eq!(base.summary, "base");
        assert_eq!(base.commit_lane, 0);
        assert_eq!(base.branches, []);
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
        let graph = layout_graph(&commits, &[spine("main", "m", 0)]);
        assert!(connected(&graph.rows));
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
    fn two_branches_on_one_commit_share_the_dot() {
        let graph = layout_graph(
            &[commit("a", "shared", &[])],
            &[spine("main", "a", 0), tip("feature", "a", 4)],
        );
        assert_eq!(graph.columns, 1);
        assert_eq!(graph.rows[0].commit_color, 0);
        assert_eq!(
            graph.rows[0]
                .branches
                .iter()
                .map(|branch| branch.name.as_str())
                .collect::<Vec<_>>(),
            ["main", "feature"]
        );
        assert_eq!(graph.rows[0].branches[1].color, 4);
    }

    #[test]
    fn a_parent_outside_the_list_does_not_leave_a_dangling_lane() {
        let graph = layout_graph(
            &[commit("a", "tip", &["missing"])],
            &[spine("main", "a", 0)],
        );
        assert_eq!(graph.columns, 1);
        assert_eq!(graph.rows[0].traces, []);
    }

    #[test]
    fn a_newer_branch_stays_beside_the_principal_spine() {
        // feature is newer, so it is listed first. main still owns lane 0.
        let commits = vec![
            commit("feature", "on feature", &["base"]),
            commit("main", "on main", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[spine("main", "main", 0), tip("feature", "feature", 1)],
        );
        assert!(connected(&graph.rows));
        assert_eq!(graph.columns, 2);
        assert_eq!(graph.rows[0].commit_lane, 1);
        assert_eq!(graph.rows[0].commit_color, 1);
        assert_eq!(graph.rows[1].commit_lane, 0);
        assert_eq!(graph.rows[1].commit_color, 0);

        let base = &graph.rows[2];
        assert_eq!(base.commit_lane, 0);
        assert_eq!(base.commit_color, 0);
        assert!(base.traces.iter().any(|trace| {
            trace.from_lane == Some(1) && trace.to_lane.is_none() && trace.color == 1
        }));
    }

    #[test]
    fn a_merged_branch_returns_to_the_principal_lane() {
        let commits = vec![
            commit("merge", "merge", &["mainline", "feature"]),
            commit("mainline", "on main", &["base"]),
            commit("feature", "on feature", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[spine("main", "merge", 0), tip("feature", "feature", 1)],
        );
        assert!(connected(&graph.rows));
        assert_eq!(graph.rows[0].commit_lane, 0);
        assert_eq!(graph.rows[0].commit_color, 0);

        let feature = graph
            .rows
            .iter()
            .find(|row| row.summary == "on feature")
            .expect("feature");
        assert_eq!(feature.commit_lane, 1);
        assert_eq!(feature.commit_color, 1);
        assert!(feature.traces.iter().any(|trace| {
            trace.from_lane.is_none() && trace.to_lane == Some(0) && trace.color == 1
        }));

        let base = graph
            .rows
            .iter()
            .find(|row| row.summary == "base")
            .expect("base");
        assert_eq!(base.commit_lane, 0);
        assert_eq!(base.commit_color, 0);
    }

    #[test]
    fn two_side_branches_join_the_same_principal_commit() {
        let commits = vec![
            commit("feature", "feature", &["base"]),
            commit("topic", "topic", &["base"]),
            commit("main", "main", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[
                spine("main", "main", 0),
                tip("feature", "feature", 1),
                tip("topic", "topic", 2),
            ],
        );
        assert!(connected(&graph.rows));
        assert_eq!(row_named(&graph, "main").commit_lane, 0);
        assert_eq!(row_named(&graph, "feature").commit_lane, 1);
        assert_eq!(row_named(&graph, "topic").commit_lane, 2);
        let base = row_named(&graph, "base");
        assert_eq!(base.commit_color, 0);
        assert!(
            base.traces
                .iter()
                .any(|trace| trace.from_lane == Some(1) && trace.to_lane.is_none())
        );
        assert!(
            base.traces
                .iter()
                .any(|trace| trace.from_lane == Some(2) && trace.to_lane.is_none())
        );
    }

    #[test]
    fn a_branch_already_on_the_spine_only_adds_its_label() {
        let commits = vec![
            commit("main", "tip", &["old"]),
            commit("old", "old", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(&commits, &[spine("main", "main", 0), tip("old", "old", 2)]);
        assert!(connected(&graph.rows));
        assert_eq!(graph.columns, 1);
        let old = row_named(&graph, "old");
        assert_eq!(old.commit_lane, 0);
        assert_eq!(old.commit_color, 0);
        assert_eq!(old.branches[0].name, "old");
        assert_eq!(old.branches[0].color, 2);
    }

    #[test]
    fn unrelated_histories_do_not_meet() {
        let commits = vec![
            commit("other", "other tip", &["other-base"]),
            commit("main", "main tip", &["main-base"]),
            commit("other-base", "other base", &[]),
            commit("main-base", "main base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[spine("main", "main", 0), tip("other", "other", 1)],
        );
        assert!(connected(&graph.rows));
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
    fn merged_history_is_one_color_when_only_the_principal_is_selected() {
        let commits = vec![
            commit("m", "merge", &["a", "b"]),
            commit("a", "left", &["c"]),
            commit("b", "right", &["c"]),
            commit("c", "base", &[]),
        ];
        let graph = layout_graph(&commits, &[spine("main", "m", 0)]);
        assert!(connected(&graph.rows));
        assert!(graph.rows.iter().all(|row| row.commit_color == 0));
        assert!(
            graph
                .rows
                .iter()
                .all(|row| row.traces.iter().all(|trace| trace.color == 0))
        );
    }

    #[test]
    fn a_selected_branch_keeps_its_color_through_two_merges() {
        let commits = vec![
            commit("m2", "merge again", &["m1", "f2"]),
            commit("f2", "feature again", &["f1"]),
            commit("m1", "merge", &["base", "f1"]),
            commit("f1", "feature", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(&commits, &[spine("main", "m2", 0), tip("feature", "f2", 1)]);
        assert!(connected(&graph.rows));
        assert_eq!(row_named(&graph, "merge again").commit_color, 0);
        assert_eq!(row_named(&graph, "merge").commit_color, 0);
        assert_eq!(row_named(&graph, "base").commit_color, 0);
        assert_eq!(row_named(&graph, "feature again").commit_color, 1);
        assert_eq!(row_named(&graph, "feature").commit_color, 1);
        for summary in ["merge again", "merge"] {
            let row = row_named(&graph, summary);
            assert!(
                row.traces.iter().any(|trace| trace.color == 1),
                "{summary} lost the feature color: {:?}",
                row.traces
            );
        }
    }

    #[test]
    fn an_unselected_branch_merged_into_a_selected_one_inherits_its_color() {
        let commits = vec![
            commit("feature", "feature", &["merge"]),
            commit("main", "main", &["base"]),
            commit("merge", "merge side", &["fline", "side"]),
            commit("side", "side", &["base"]),
            commit("fline", "feature line", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[spine("main", "main", 0), tip("feature", "feature", 1)],
        );
        assert!(connected(&graph.rows));
        assert_eq!(row_named(&graph, "feature").commit_color, 1);
        assert_eq!(row_named(&graph, "merge side").commit_color, 1);
        assert_eq!(row_named(&graph, "side").commit_color, 1);
        assert_eq!(row_named(&graph, "main").commit_color, 0);
        assert_eq!(row_named(&graph, "base").commit_color, 0);
        let side = row_named(&graph, "side");
        assert!(
            side.traces.iter().any(|trace| trace.color == 1),
            "side branch lost the feature color: {:?}",
            side.traces
        );
        // main's lane still crosses this row, in the principal color.
        assert!(side.traces.iter().any(|trace| trace.color == 0));
    }

    #[test]
    fn a_branch_based_on_another_selected_branch_only_colors_its_own_commits() {
        let commits = vec![
            commit("feature", "feature", &["topic"]),
            commit("topic", "topic", &["base"]),
            commit("main", "main", &["base"]),
            commit("base", "base", &[]),
        ];
        let graph = layout_graph(
            &commits,
            &[
                spine("main", "main", 0),
                tip("feature", "feature", 1),
                tip("topic", "topic", 2),
            ],
        );
        assert!(connected(&graph.rows));
        assert_eq!(row_named(&graph, "feature").commit_color, 1);
        assert_eq!(row_named(&graph, "topic").commit_color, 2);
        assert_eq!(row_named(&graph, "main").commit_color, 0);
        assert_eq!(row_named(&graph, "base").commit_color, 0);
    }

    #[test]
    fn the_checked_out_tip_is_marked_current_on_its_row() {
        let mut feature = tip("feature", "a", 1);
        feature.current = true;
        let graph = layout_graph(
            &[commit("a", "shared", &[])],
            &[spine("main", "a", 0), feature],
        );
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
    fn a_checked_main_is_principal_even_when_another_branch_is_checked_out() {
        let branches = [
            choice("feature", OID_A, true, Some(1), true),
            choice("main", OID_B, false, Some(50), true),
            choice("topic", OID_C, false, Some(40), true),
        ];
        let tips = graph_tips(&branches, None);
        let principal = tips.iter().find(|tip| tip.principal).expect("principal");
        assert_eq!(principal.name, "main");
        assert_eq!(principal.color, 0);
        assert!(!principal.current);
        let feature = tips.iter().find(|tip| tip.name == "feature").unwrap();
        assert!(feature.current);
        assert!(!feature.principal);
        assert_eq!(feature.color, 1);
        assert_eq!(
            tips.iter().find(|tip| tip.name == "topic").unwrap().color,
            3
        );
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
        let shown = [
            choice("feature", OID_A, true, Some(1), true),
            choice("main", OID_B, false, Some(50), true),
            choice("topic", OID_C, false, Some(40), true),
        ];
        let hidden = [
            choice("feature", OID_A, true, Some(1), true),
            choice("main", OID_B, false, Some(50), true),
            choice("topic", OID_C, false, Some(40), false),
        ];
        let before = graph_tips(&shown, None);
        let after = graph_tips(&hidden, None);
        assert_eq!(
            before
                .iter()
                .find(|tip| tip.name == "feature")
                .unwrap()
                .color,
            after
                .iter()
                .find(|tip| tip.name == "feature")
                .unwrap()
                .color
        );
        assert_eq!(
            after
                .iter()
                .find(|tip| tip.name == "feature")
                .unwrap()
                .color,
            1
        );
        assert!(
            after
                .iter()
                .any(|tip| tip.name == "main" && tip.principal && tip.color == 0)
        );
        assert!(after.iter().all(|tip| tip.name != "topic"));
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
    }

    #[test]
    fn without_a_default_name_the_newest_tip_is_principal() {
        let branches = [
            choice("old", OID_A, false, Some(10), true),
            choice("new", OID_B, false, Some(40), true),
            choice("mid", OID_C, false, None, true),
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
        let painted = |name: &str| {
            painted_lane_color(tips.iter().find(|tip| tip.name == name).unwrap().color)
        };
        assert_eq!(painted("main"), 0);
        assert_eq!(painted("b0"), painted("b7"));
        assert_ne!(painted("b0"), painted("b1"));
        assert_ne!(painted("b0"), 0);
    }

    #[test]
    fn neighboring_sidebar_rows_paint_different_slots_from_the_principal() {
        let branches = [
            choice("feature", OID_A, true, Some(5), true),
            choice("bugfix", OID_B, false, Some(4), true),
            choice("main", OID_C, false, Some(1), true),
        ];
        let tips = graph_tips(&branches, None);
        let painted = |name: &str| {
            painted_lane_color(tips.iter().find(|tip| tip.name == name).unwrap().color)
        };
        assert_eq!(painted("main"), 0);
        assert_ne!(painted("feature"), painted("bugfix"));
        assert_ne!(painted("feature"), 0);
        assert_ne!(painted("bugfix"), 0);

        let with_head = graph_tips(&branches, Some("7777777777777777777777777777777777777777"));
        let head = painted_lane_color(
            with_head
                .iter()
                .find(|tip| tip.name == "HEAD")
                .unwrap()
                .color,
        );
        assert_ne!(head, 0);
        assert_ne!(head, painted("feature"));
        assert_ne!(head, painted("bugfix"));
    }

    fn principal_name(tips: &[GraphTip]) -> &str {
        tips.iter()
            .find(|tip| tip.principal)
            .map(|tip| tip.name.as_str())
            .expect("principal")
    }
}
