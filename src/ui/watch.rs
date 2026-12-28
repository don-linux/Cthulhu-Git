//! When the repository on screen is read again because its `.git` changed.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use cthulhu_git::git::{Git, Moved, Watch};
use eframe::egui::Context;

/// A command writes several files, one after another: it is read once they
/// stop.
const QUIET: Duration = Duration::from_millis(200);
/// A rebase does not stop until it ends. It is read this often meanwhile.
const LONGEST: Duration = Duration::from_secs(1);

/// The watch of an open repository, which ends when the repository leaves the
/// screen.
#[derive(Default)]
pub struct Watched {
    pub unread: Unread,
    /// `None` when the system cannot watch the folder. The repository is then
    /// read only when the user comes back to it.
    _watch: Option<Watch>,
}

/// What changed and no worker has read yet. The watch adds to it, a worker
/// about to read takes from it, and the window asks when to read.
#[derive(Clone, Default)]
pub struct Unread(Arc<Mutex<Option<Burst>>>);

struct Burst {
    what: Moved,
    first: Instant,
    last: Instant,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Due {
    Now(Moved),
    In(Duration),
}

impl Watched {
    /// Start it before the repository is read: a change made in between is
    /// then either in what was read or still unread.
    pub fn start(ctx: &Context, git: &Git, dir: &Path) -> Self {
        let unread = Unread::default();
        let (ctx, changes) = (ctx.clone(), unread.clone());
        let watch = Watch::start(git, dir, move |what| {
            changes.add(what, Instant::now());
            ctx.request_repaint_after(QUIET);
        });
        Self {
            unread,
            _watch: watch.ok(),
        }
    }
}

impl Unread {
    fn burst(&self) -> MutexGuard<'_, Option<Burst>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, what: Moved, now: Instant) {
        let mut burst = self.burst();
        let burst = burst.get_or_insert(Burst {
            what,
            first: now,
            last: now,
        });
        burst.last = now;
        if what == Moved::Refs {
            burst.what = what;
        }
    }

    /// The caller is about to read the repository, and with it everything that
    /// changed until now, its own command included.
    pub fn read_all(&self) {
        *self.burst() = None;
    }

    /// Like [`read_all`](Self::read_all), for a caller that reads only what is
    /// staged.
    pub fn read_index(&self) {
        self.burst().take_if(|burst| burst.what == Moved::Index);
    }

    /// What to read, which is then no longer unread, or when to ask again.
    pub fn due(&self, now: Instant) -> Option<Due> {
        let mut unread = self.burst();
        let burst = unread.as_ref()?;
        let at = (burst.last + QUIET).min(burst.first + LONGEST);
        let wait = at.saturating_duration_since(now);
        if !wait.is_zero() {
            return Some(Due::In(wait));
        }
        unread.take().map(|burst| Due::Now(burst.what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command is read once, when it stops writing, and a long one every
    /// second. A worker that reads only the index leaves the rest unread.
    #[test]
    fn a_burst_is_read_once_when_it_stops_or_every_second() {
        const INDEX: Moved = Moved::Index;
        const REFS: Moved = Moved::Refs;
        type Read = fn(&Unread);
        type Case<'a> = (&'a str, &'a [(u64, Moved)], Read, u64, Option<Due>);
        let nothing: Read = |_| {};
        let now = |what| Some(Due::Now(what));
        let wait = |millis| Some(Due::In(Duration::from_millis(millis)));
        let rebase: Vec<_> = (0..10).map(|step| (step * 100, REFS)).collect();
        // (case, what moved and when, what a worker reads then, when the
        // window asks, the answer), in milliseconds.
        let cases: [Case<'_>; 9] = [
            ("nothing", &[], nothing, 5000, None),
            ("still writing", &[(0, REFS)], nothing, 50, wait(150)),
            ("it stopped", &[(0, REFS)], nothing, 200, now(REFS)),
            (
                "written again",
                &[(0, REFS), (150, REFS)],
                nothing,
                200,
                wait(150),
            ),
            ("it goes on", &rebase, nothing, 950, wait(50)),
            ("for a second", &rebase, nothing, 1000, now(REFS)),
            ("both", &[(0, REFS), (10, INDEX)], nothing, 500, now(REFS)),
            (
                "a commit of its own",
                &[(0, INDEX), (9, REFS)],
                Unread::read_all,
                500,
                None,
            ),
            (
                "a box checked",
                &[(0, INDEX)],
                Unread::read_index,
                500,
                None,
            ),
        ];
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        for (case, moves, read, asked, expected) in cases {
            let unread = Unread::default();
            for &(when, what) in moves {
                unread.add(what, at(when));
            }
            read(&unread);
            assert_eq!(unread.due(at(asked)), expected, "{case:?}");
            if let Some(Due::Now(_)) = expected {
                assert_eq!(unread.due(at(asked + 5000)), None, "{case:?}: twice");
            }
        }

        let unread = Unread::default();
        unread.add(REFS, start);
        unread.add(INDEX, start);
        unread.read_index();
        assert_eq!(
            unread.due(at(500)),
            now(REFS),
            "a commit under a checked box"
        );
    }
}
