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

use rustix::process::{Pid, Signal};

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
    // A fork that lands after the first snapshot is still a child of `pid`.
    // Record it before the parent is killed, or that child is reparented to init.
    kill_descendants(pid);
    kill_group_of(leader);
}

/// Kill the process group that `pid` led, after `pid` has exited and been
/// reaped. Walking `PPid` would no longer find its descendants, and could
/// find those of an unrelated process that got the number, so only the group
/// is signaled.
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

/// `comm` in `/proc/<pid>/stat` can contain parentheses, so the parent pid is
/// the `PPid:` line of `status` instead.
#[cfg(target_os = "linux")]
fn snapshot_ppids() -> HashMap<u32, u32> {
    let mut ppids = HashMap::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return ppids;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        let Some(parent) = ppid_from_status(pid) else {
            continue;
        };
        ppids.insert(pid, parent);
    }
    ppids
}

#[cfg(target_os = "linux")]
fn ppid_from_status(pid: u32) -> Option<u32> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    text.lines().find_map(|line| {
        line.strip_prefix("PPid:")
            .and_then(|rest| rest.trim().parse().ok())
    })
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

/// `true` when `pid` is a live process we are allowed to signal.
/// A reaped pid, pid 1, and this process are not.
#[cfg(unix)]
pub fn should_signal(pid: u32) -> bool {
    if pid <= 1 {
        return false;
    }
    let Some(parsed) = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return false;
    };
    if parsed == rustix::process::getpid() || parsed == rustix::process::getpgrp() {
        return false;
    }
    rustix::process::test_kill_process(parsed).is_ok()
}

/// Stop the shell and its descendants. A reaped leader is left alone so the
/// pid cannot be recycled into an unrelated process. The caller's own session
/// is never signaled, nor a session that cannot be read. Descendants are
/// still reaped when the leader shares that session, including a child that
/// called `setsid`.
pub fn stop_session(leader: u32) {
    if !should_signal(leader) {
        return;
    }
    // Snapshot before anyone is killed. A `setsid` child is absent here
    // and is reaped from the process tree instead.
    let members = session_to_sweep(session_of(std::process::id()), session_of(leader))
        .map(processes_in_session);
    reap_process_tree(leader);
    if let Some(members) = members {
        for pid in &members {
            signal_pid(*pid, rustix::process::Signal::HUP);
        }
        thread::sleep(Duration::from_millis(50));
        for pid in members {
            signal_pid(pid, rustix::process::Signal::KILL);
        }
    }
}

/// The leader's session, when both sessions are known and differ. If ours
/// cannot be read, the leader's may be ours, so nothing is swept.
#[cfg(unix)]
fn session_to_sweep(mine: Option<i32>, leader: Option<i32>) -> Option<i32> {
    let (mine, leader) = (mine?, leader?);
    (leader != mine).then_some(leader)
}

#[cfg(unix)]
fn signal_pid(pid: u32, signal: rustix::process::Signal) {
    if !should_signal(pid) {
        return;
    }
    let Some(pid) = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return;
    };
    let _ = rustix::process::kill_process(pid, signal);
}

/// Session id from a `/proc/<pid>/stat` line. `comm` may contain spaces and
/// parentheses, so the split is the last `)`.
#[cfg(target_os = "linux")]
fn session_from_stat(text: &str) -> Option<i32> {
    let rest = text.rsplit_once(')')?.1;
    let mut fields = rest.split_whitespace();
    let _state = fields.next()?;
    let _ppid = fields.next()?;
    let _pgrp = fields.next()?;
    fields.next()?.parse().ok()
}

#[cfg(unix)]
fn session_of(pid: u32) -> Option<i32> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        session_from_stat(&text)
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
    let mut pids = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return pids;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        if session_of(pid) == Some(session) {
            pids.push(pid);
        }
    }
    pids
}

#[cfg(all(unix, not(target_os = "linux")))]
fn processes_in_session(_session: i32) -> Vec<u32> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn session_from_stat_uses_the_last_paren() {
        assert_eq!(session_from_stat("12 (bash) S 1 12 99 0"), Some(99));
        assert_eq!(session_from_stat("12 (weir)d) S 1 12 42 0"), Some(42));
    }

    /// (our session, the leader's, the session swept). A session that cannot
    /// be read is never swept.
    #[cfg(unix)]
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

    #[cfg(unix)]
    #[test]
    fn should_signal_refuses_init_and_this_process() {
        assert!(!should_signal(0));
        assert!(!should_signal(1));
        assert!(!should_signal(std::process::id()));
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a short-lived process to reap, not git"
    )]
    fn killing_the_group_after_the_leader_has_exited_returns() {
        let mut child = std::process::Command::new("true")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("true");
        let pid = child.id();
        child.wait().expect("reap true");

        let raw = i32::try_from(pid).expect("pid fits in i32");
        let parsed = rustix::process::Pid::from_raw(raw).expect("nonzero pid");
        assert_eq!(
            rustix::process::getpgid(Some(parsed)).expect_err("pid is gone"),
            rustix::io::Errno::SRCH
        );
        // ESRCH must not skip the group signal: an exited leader can still
        // have grandchildren. `kill_process_group` is a no-op when the group
        // is already empty, which is this `true` process.
        super::kill_group(pid);
    }
}
