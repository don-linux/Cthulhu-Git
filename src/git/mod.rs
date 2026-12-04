//! Access to repositories through the system `git` executable.
//!
//! Reads do not write. Fetch updates the remote-tracking ref of the current
//! branch, pull fast-forwards that branch, and switch checks out another local
//! branch. No libgit2 or gitoxide: the app uses whatever git the user already
//! has, so behavior (config, credentials, hooks) matches their terminal.

mod branches;
mod discover;
mod exec;
mod glance;
mod graph;
mod log;
#[cfg(unix)]
mod reap;
mod remotes;
mod repo;
mod sync;

pub use branches::{Branch, Upstream, branches};
pub use discover::{DiscoverInputs, OVERRIDE_VAR, discover_with};
pub(crate) use discover::{HOMEBREW_DIRS, is_executable, path_candidates};
#[cfg(windows)]
pub use exec::CREATE_NO_WINDOW;
pub(crate) use exec::has_exited;
pub use exec::{Git, GitError, GitVersion, env_names_match, inherited_git_var_is_cleared};
pub use glance::{CommitGlance, Divergence, RepoGlance, glance};
pub use graph::{
    GraphBranch, GraphCandidate, GraphCommit, GraphRow, GraphTip, GraphTrace, HistoryGraph,
    LANE_COLORS, MAX_TIPS, branch_graph, graph_tips, layout_graph,
};
pub(crate) use log::is_oid;
pub use log::{
    CommitDetail, CommitFile, CommitHover, CommitStats, DiffKind, DiffLine, FileDiff, Person,
    SHORT_OID_LEN, commit_hover, email_key, file_diff, latest_commit, short_oid,
};
#[cfg(unix)]
pub use reap::{should_signal, stop_session};
pub use remotes::{Remote, remotes};
pub use repo::{Head, RepoInfo, inspect, repo_name};
pub use sync::{fetch, pull_ff_only, switch_branch};
