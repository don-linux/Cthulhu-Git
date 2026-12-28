//! Tells when another program changes a repository's `.git`.

use std::fs;
use std::path::{Path, PathBuf};

use notify::{Config, Event, EventKindMask, PathOp, RecommendedWatcher, Watcher};

use super::exec::{Git, GitError, rejected};
use super::repo::git_path;

/// What a change to `.git` asks to read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    /// Only what is staged, which [`work_status`](super::work_status) reads.
    Index,
    /// `HEAD`, a ref or the config: any of what opening a repository reads.
    Refs,
}

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error(transparent)]
    Git(#[from] GitError),
    /// The system does not watch the folder, or has no watch left to give.
    #[error(transparent)]
    System(#[from] notify::Error),
}

/// Watches a repository until it is dropped.
pub struct Watch {
    _watcher: RecommendedWatcher,
}

impl Watch {
    /// Calls `moved` from a thread of its own when something changes in the
    /// `.git` of the repository that holds `dir`. The work tree is not
    /// watched: a build writes thousands of files there, and Linux takes a
    /// watch for each of its folders.
    pub fn start(
        git: &Git,
        dir: &Path,
        moved: impl Fn(Moved) + Send + 'static,
    ) -> Result<Self, WatchError> {
        let folders = GitFolders::of(git, dir)?;
        let paths = folders.to_watch();
        // By default notify also tells that a file was opened. Git opens HEAD
        // and the refs to read them, so each read would ask for the next one.
        // It also follows links, and a `refs` that holds one to `/` would have
        // the whole disk watched.
        let config = Config::default()
            .with_event_kinds(EventKindMask::CORE)
            .with_follow_symlinks(false);
        let mut watcher = RecommendedWatcher::new(
            move |event: notify::Result<Event>| {
                if let Ok(event) = event
                    && let Some(what) = folders.moved(&event)
                {
                    moved(what);
                }
            },
            config,
        )?;
        watcher.update_paths(paths).map_err(|error| error.source)?;
        Ok(Self { _watcher: watcher })
    }
}

/// Where a repository keeps what the window shows. Both are the same folder,
/// except in a linked worktree.
struct GitFolders {
    /// `HEAD` and the index of this work tree.
    own: PathBuf,
    /// The packed refs and the config, which every worktree shares.
    common: PathBuf,
    /// The folders that hold the refs, in either format. Not all exist.
    refs: Vec<PathBuf>,
}

impl GitFolders {
    fn of(git: &Git, dir: &Path) -> Result<Self, GitError> {
        let args = ["rev-parse", "--absolute-git-dir", "--git-common-dir"];
        let mut own = git.require_ok(dir, &args)?.stdout;
        // One line each.
        let end = own
            .trim_suffix(b"\n")
            .iter()
            .rposition(|&byte| byte == b'\n')
            .ok_or_else(|| rejected("git rev-parse --git-common-dir", "one line"))?;
        let common = git_path(dir, own.split_off(end + 1))?;
        let own = git_path(dir, own)?;
        let mut refs = vec![common.join("refs"), common.join("reftable")];
        if common != own {
            // A worktree of a repository in the reftable format has its `HEAD`
            // in a table of its own.
            refs.push(own.join("reftable"));
        }
        Ok(Self { own, common, refs })
    }

    /// Git replaces a file by renaming another one over it, which a watch on
    /// the file itself does not survive: the folders are watched instead.
    fn to_watch(&self) -> Vec<PathOp> {
        let mut folders = vec![&self.own];
        if self.common != self.own {
            folders.push(&self.common);
        }
        folders
            .into_iter()
            .map(PathOp::watch_non_recursive)
            .chain(
                self.refs
                    .iter()
                    // A link is not followed here either.
                    .filter(|path| fs::symlink_metadata(path).is_ok_and(|found| found.is_dir()))
                    .map(PathOp::watch_recursive),
            )
            .collect()
    }

    fn moved(&self, event: &Event) -> Option<Moved> {
        // Events were lost, and it does not say which.
        if event.need_rescan() {
            return Some(Moved::Refs);
        }
        let mut found = None;
        for path in &event.paths {
            match self.moved_by(path) {
                Some(Moved::Refs) => return Some(Moved::Refs),
                Some(Moved::Index) => found = Some(Moved::Index),
                None => {}
            }
        }
        found
    }

    fn moved_by(&self, path: &Path) -> Option<Moved> {
        // Git writes `HEAD.lock` and renames it to `HEAD`. A command that
        // fails removes the lock and changes nothing.
        if path
            .extension()
            .is_some_and(|extension| extension == "lock")
        {
            return None;
        }
        let is = |folder: &Path, names: &[&str]| {
            path.parent() == Some(folder)
                && path
                    .file_name()
                    .is_some_and(|name| names.iter().any(|known| name == *known))
        };
        if is(&self.own, &["index"]) {
            Some(Moved::Index)
        } else if is(&self.own, &["HEAD"])
            || is(&self.common, &["packed-refs", "config"])
            || self.refs.iter().any(|folder| path.starts_with(folder))
        {
            Some(Moved::Refs)
        } else {
            None
        }
    }
}
