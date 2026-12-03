//! Stop a git process or the terminal's shell together with descendants that
//! have left its group. Every Unix kill that picks its victims lives here, so
//! one glob in `.cargo/mutants.toml` keeps them all out of mutation testing.
//!
//! `exec::command` starts git with `process_group(0)`. A grandchild that calls
//! `setsid` leaves that group, so a later `killpg` cannot see it. The descendant
//! list has to be taken while the parent is still alive: after it exits, the
//! child is reparented to init and walking `PPid` no longer reaches the git
//! process.

use std::collections::HashMap;
use std::thread;
use std::time::Duration;

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, waitid};

/// How far to walk `PPid` before giving up. A cycle must not spin.
const MAX_PPID_STEPS: usize = 64;

/// Kill `pid`'s descendants, then its process group, while `pid` has not been
/// reaped yet, so the number still names that process.
///
/// Descendants are signaled first, and twice: a child can fork in between the
/// two snapshots. The parent is still alive for both, so a `setsid` grandchild
/// is not reparented to init before its pid is recorded.
pub(crate) fn reap_process_tree(pid: u32) {
    let Some(leader) = signalable(pid) else {
        return;
    };
    kill_descendants(pid);
    kill_descendants(pid);
    kill_group_of(leader);
}

/// Kill the process group that `pid` led, after `pid` has exited and before
/// it is reaped: until then no other process can get the number, as a pid or
/// as a group id. Its descendants were reparented when it exited, so walking
/// `PPid` would no longer find them; only the group is signaled.
pub(crate) fn kill_group(pid: u32) {
    if let Some(leader) = signalable(pid) {
        kill_group_of(leader);
    }
}

fn kill_group_of(leader: Pid) {
    // `signalable` already rejected our group. Check again at the signal:
    // this call must not kill the caller's group.
    if leader == rustix::process::getpgrp() {
        return;
    }
    // `getpgid` succeeds when this pid has been recycled and returns the new
    // process's group. That id is no longer the git group, so do not signal it.
    // ESRCH is not that case: the leader may have exited while grandchildren
    // are still in the group. A free pid makes `getpgid` return ESRCH; a
    // recycled one makes it succeed.
    if let Ok(pgid) = rustix::process::getpgid(Some(leader))
        && pgid != leader
    {
        return;
    }
    let _ = rustix::process::kill_process_group(leader, Signal::KILL);
}

/// `pid` when this process may signal it: never 0, init, this process, or
/// this process's group.
fn signalable(pid: u32) -> Option<Pid> {
    if pid <= 1 {
        return None;
    }
    let parsed = Pid::from_raw(i32::try_from(pid).ok()?)?;
    (parsed != rustix::process::getpid() && parsed != rustix::process::getpgrp()).then_some(parsed)
}

fn kill_descendants(root: u32) {
    let ppids = snapshot_ppids();
    for &pid in ppids.keys() {
        if is_descendant(pid, root, &ppids)
            && let Some(pid) = signalable(pid)
        {
            let _ = rustix::process::kill_process(pid, Signal::KILL);
        }
    }
}

/// `start` is a descendant of `root` when following `PPid` reaches `root` in
/// at most [`MAX_PPID_STEPS`] hops, which also ends a cycle.
fn is_descendant(start: u32, root: u32, ppids: &HashMap<u32, u32>) -> bool {
    if start == root {
        return false;
    }
    let mut current = start;
    for _ in 0..MAX_PPID_STEPS {
        let Some(&parent) = ppids.get(&current) else {
            return false;
        };
        if parent == root {
            return true;
        }
        current = parent;
    }
    false
}

#[cfg(target_os = "linux")]
fn snapshot_ppids() -> HashMap<u32, u32> {
    proc_pids()
        .filter_map(|pid| Some((pid, proc_stat(pid)?.0)))
        .collect()
}

/// Every pid listed in `/proc`.
#[cfg(target_os = "linux")]
fn proc_pids() -> impl Iterator<Item = u32> {
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    entries.filter_map(|entry| entry.file_name().to_str()?.parse().ok())
}

/// `(parent pid, session)` of `pid`.
#[cfg(target_os = "linux")]
fn proc_stat(pid: u32) -> Option<(u32, i32)> {
    parse_stat(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// `(parent pid, session)` from a `/proc/<pid>/stat` line. `comm` may contain
/// spaces and parentheses, so the fields are counted from the last `)`.
#[cfg(target_os = "linux")]
fn parse_stat(text: &str) -> Option<(u32, i32)> {
    let mut fields = text.rsplit_once(')')?.1.split_whitespace();
    let ppid = fields.nth(1)?.parse().ok()?;
    let session = fields.nth(1)?.parse().ok()?;
    Some((ppid, session))
}

/// `proc_bsdinfo`'s layout is not stable across OS releases, and this crate
/// cannot take a new dependency to decode it. `/bin/ps` is absolute so `PATH`
/// cannot select a different binary.
#[cfg(target_os = "macos")]
#[expect(
    clippy::disallowed_methods,
    reason = "`/bin/ps` by absolute path, not git"
)]
fn snapshot_ppids() -> HashMap<u32, u32> {
    let mut ppids = HashMap::new();
    let Ok(output) = std::process::Command::new("/bin/ps")
        .args(["-ax", "-o", "pid=,ppid="])
        .output()
    else {
        return ppids;
    };
    if !output.status.success() {
        return ppids;
    }
    let Ok(text) = String::from_utf8(output.stdout) else {
        return ppids;
    };
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(pid) = parts.next().and_then(|part| part.parse::<u32>().ok()) else {
            continue;
        };
        let Some(parent) = parts.next().and_then(|part| part.parse::<u32>().ok()) else {
            continue;
        };
        ppids.insert(pid, parent);
    }
    ppids
}

/// No portable snapshot. [`reap_process_tree`] still signals the process group.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn snapshot_ppids() -> HashMap<u32, u32> {
    HashMap::new()
}

/// `pid` when it is [`signalable`] and still names a live process. A reaped
/// pid does not.
pub fn should_signal(pid: u32) -> Option<Pid> {
    signalable(pid).filter(|&pid| rustix::process::test_kill_process(pid).is_ok())
}

/// Stop a terminal's shell `leader`, its descendants and its session, while
/// the leader is a child of this process that has not exited. Its owner may
/// reap it at any time (alacritty does, on its own thread, before it reports
/// the exit), and after that its pid may name an unrelated process, so any
/// other leader is left alone. The caller's own session is never signaled,
/// nor a session that cannot be read. Descendants are still reaped when the
/// leader shares that session, including a child that called `setsid`.
pub fn stop_session(leader: u32) {
    if !signalable(leader).is_some_and(running_child) {
        return;
    }
    // Snapshot before anyone is killed. A `setsid` child is absent here
    // and is reaped from the process tree instead.
    let members = session_to_sweep(session_of(std::process::id()), session_of(leader))
        .map(processes_in_session);
    reap_process_tree(leader);
    if let Some(members) = members {
        for pid in &members {
            signal_pid(*pid, Signal::HUP);
        }
        thread::sleep(Duration::from_millis(50));
        for pid in members {
            signal_pid(pid, Signal::KILL);
        }
    }
}

/// `pid` is a child of this process that has not exited. `WNOWAIT` leaves an
/// exited child for its owner to reap, and one already reaped is no child:
/// `ECHILD`, whatever process has its number now.
fn running_child(pid: Pid) -> bool {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    matches!(waitid(WaitId::Pid(pid), options), Ok(None))
}

/// The leader's session, when both sessions are known and differ. If ours
/// cannot be read, the leader's may be ours, so nothing is swept.
fn session_to_sweep(mine: Option<i32>, leader: Option<i32>) -> Option<i32> {
    let (mine, leader) = (mine?, leader?);
    (leader != mine).then_some(leader)
}

fn signal_pid(pid: u32, signal: Signal) {
    if let Some(pid) = should_signal(pid) {
        let _ = rustix::process::kill_process(pid, signal);
    }
}

fn session_of(pid: u32) -> Option<i32> {
    #[cfg(target_os = "linux")]
    {
        proc_stat(pid).map(|(_, session)| session)
    }
    // No session sweep off Linux. On macOS `ps -o sess` prints a kernel
    // pointer that XNU leaves at 0 for every process, so it tells no session
    // apart.
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        None
    }
}

#[cfg(target_os = "linux")]
fn processes_in_session(session: i32) -> Vec<u32> {
    proc_pids()
        .filter(|&pid| session_of(pid) == Some(session))
        .collect()
}

#[cfg(not(target_os = "linux"))]
fn processes_in_session(_session: i32) -> Vec<u32> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    use rustix::process::kill_process;

    use super::*;

    /// (stat line, parent pid and session). `comm` may hold `)` and whole
    /// fields; a line cut short reads as nothing.
    #[cfg(target_os = "linux")]
    #[test]
    fn parse_stat_uses_the_last_paren() {
        for (line, fields) in [
            ("12 (bash) S 1 12 99 0", Some((1, 99))),
            ("12 (weir)d) S 7 12 42 0", Some((7, 42))),
            ("12 (a) S 9 8 7 x) S 5 12 42 0", Some((5, 42))),
            ("12 (bash) S 1 12", None),
        ] {
            assert_eq!(parse_stat(line), fields, "{line}");
        }
    }

    /// (our session, the leader's, the session swept). A session that cannot
    /// be read is never swept.
    #[test]
    fn a_session_that_cannot_be_read_is_never_swept() {
        for (mine, leader, swept) in [
            (Some(7), Some(9), Some(9)),
            (Some(7), Some(7), None),
            (None, Some(9), None),
            (Some(7), None, None),
        ] {
            assert_eq!(session_to_sweep(mine, leader), swept, "{mine:?} {leader:?}");
        }
    }

    #[test]
    fn should_signal_refuses_init_and_this_process() {
        for pid in [0, 1, std::process::id()] {
            assert_eq!(should_signal(pid), None, "{pid}");
        }
    }

    /// A process left in the group of a leader that has exited, and is not
    /// reaped yet, is stopped: what `capture` does with git's helpers.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a short-lived process group to stop, not git"
    )]
    fn killing_the_group_after_the_leader_has_exited_stops_what_is_left() {
        let sleep = |group: u32| {
            let pgid = i32::try_from(group).expect("pgid");
            std::process::Command::new("sleep")
                .arg("600")
                .process_group(pgid)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("sleep")
        };
        // A group leader, as `exec::command` starts git, and a helper in its group.
        let mut leader = sleep(0);
        let mut helper = sleep(leader.id());
        let pid = Pid::from_child(&leader);
        kill_process(pid, Signal::KILL).expect("stop the leader");
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
        let exited = waitid(WaitId::Pid(pid), options).expect("waitid");
        assert!(exited.is_some(), "the leader has exited");

        super::kill_group(leader.id());

        let started = std::time::Instant::now();
        let status = loop {
            if let Some(status) = helper.try_wait().expect("try_wait") {
                break Some(status);
            }
            if started.elapsed() > Duration::from_secs(2) {
                let _ = helper.kill();
                let _ = helper.wait();
                break None;
            }
            thread::sleep(Duration::from_millis(10));
        };
        leader.wait().expect("reap the leader");
        let signal = status.and_then(|status| status.signal());
        assert_eq!(signal, Some(9), "the helper was left running: {status:?}");
    }
}
