//! Access to repositories through the system `git` executable.
//!
//! Reads do not write. Fetch updates the remote-tracking ref of the current
//! branch, pull fast-forwards that branch, switch checks out another local
//! branch, `delete_branch` deletes one, and `stage` prepares and records a
//! commit. No libgit2 or gitoxide: the app uses whatever git the user already
//! has, so behavior (config, credentials, hooks) matches their terminal.
//! How git is found, run and read: `docs/GIT.md`.

mod branches;
mod diff;
mod discover;
mod exec;
mod glance;
mod graph;
mod log;
mod reap;
mod remotes;
mod repo;
mod stage;
mod sync;
mod twins;
mod watch;
mod windows_names;
mod windows_paths;

#[cfg(test)]
mod author_tests;
#[cfg(test)]
mod proptest_tests;
#[cfg(test)]
#[path = "../../tests/common/executable.rs"]
pub(crate) mod test_executable;

pub use branches::{Branch, Deletion, Upstream, branches, count_commits, delete_branch};
pub use diff::FileView;
pub(crate) use discover::is_executable;
pub use discover::{DiscoverInputs, OVERRIDE_VAR, discover_with, leave_start_directory};
pub(crate) use exec::has_exited;
pub use exec::{Git, GitError, GitVersion, env_names_match, inherited_git_var_is_cleared};
pub use glance::{CommitGlance, Divergence, RepoGlance, glance};
pub use graph::{
    GraphBranch, GraphCandidate, GraphCommit, GraphRow, GraphTip, GraphTrace, HistoryGraph,
    LANE_COLORS, MAX_TIPS, PathCommit, PathRow, branch_graph, branch_path, graph_tips,
    head_commit_oid, layout_graph, main_branch,
};
pub use log::{
    CommitDetail, CommitFile, CommitHover, CommitStats, Person, SHORT_OID_LEN, commit_hover,
    email_key, file_diff, latest_commit, parse_co_authors, short_oid,
};
#[cfg(target_os = "linux")]
pub use reap::proc_pids;
pub use reap::reap_process_tree;
pub use remotes::{Remote, is_on_remote, remotes};
pub use repo::{Head, RepoInfo, inspect, inspect_root, still_holds_a_repository};
pub use stage::{
    Change, ChangeKind, Snapshot, StageState, Touched, WorkSide, commit, stage, stage_all,
    stage_all_but, unstage, unstage_all, unstage_all_but, work_diff, work_status,
};
pub use sync::{fetch, pull_ff_only, switch_branch};
pub use twins::twin_warning;
pub use watch::{Moved, Watch, WatchError};
