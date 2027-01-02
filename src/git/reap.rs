//! Stop a process (a git child, or the terminal's shell) together with
//! grandchildren that have left its group.
//!
//! `exec::command` starts git with `process_group(0)`. A grandchild that calls
//! `setsid` leaves that group, so a later `killpg` cannot see it. The descendant
//! list has to be taken while the parent is still alive: after it exits, the
//! child is reparented to init and walking `PPid` no longer reaches the git
//! process.

#[cfg(unix)]
use std::collections::HashMap;
#[cfg(windows)]
use std::path::{Path, PathBuf};

/// How far to walk `PPid` before giving up, so a cycle does not spin.
#[cfg(unix)]
const MAX_PPID_STEPS: usize = 64;

/// Kill `pid`'s descendants, then its process group, while `pid` has not been
/// reaped yet, so the number still names that process.
///
/// Descendants are signaled first, and twice: a child can fork in between the
/// two snapshots. The parent is still alive for both, so a `setsid` grandchild
/// is not reparented to init before its pid is recorded.
///
/// Windows has no process group here. `taskkill /T` follows each process to
/// the ones it started, so one whose parent has exited is missed. A Job
/// Object assigned at spawn still holds that process; `taskkill` stays the
/// fallback when the job cannot be created or assigned.
pub fn reap_process_tree(pid: u32) {
    #[cfg(unix)]
    {
        reap_unix(pid);
    }
    #[cfg(windows)]
    {
        taskkill_tree(pid);
    }
}

/// How long `taskkill` may take. It runs because a process did not end in
/// time, so it must not be what the caller waits for.
#[cfg(windows)]
const TASKKILL_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(windows)]
fn taskkill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot");
    let Some(program) = taskkill_path(root, Path::is_file).filter(|_| pid > 1) else {
        return;
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
    let started = std::process::Command::new(program)
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    if let Ok(mut taskkill) = started {
        super::exec::reap(&mut taskkill, TASKKILL_LIMIT);
        let _ = taskkill.kill();
    }
}

/// A bare `taskkill`, or a `SystemRoot` relative to the current drive or
/// folder, could run one planted in a repository.
#[cfg(windows)]
fn taskkill_path(
    system_root: Option<std::ffi::OsString>,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let path = PathBuf::from(system_root?).join(r"System32\taskkill.exe");
    (path.is_absolute() && exists(&path)).then_some(path)
}

/// Kill the process group that `pid` led, after `pid` has exited and before
/// it is reaped: until then no other process can get the number, as a pid or
/// as a group id. Descendants were reparented when it exited, so walking
/// `PPid` would no longer find them.
///
/// Nothing here is called after a wait on the process failed. Other than
/// EINTR, which the caller retries, that failure is ECHILD, and the pid may
/// already name another process.
#[cfg(unix)]
pub(super) fn kill_group(pid: u32) {
    if let Some(leader) = group_leader(pid) {
        kill_group_of(leader);
    }
}

/// Job for one git child. Dropping it without [`Self::kill`] leaves every
/// process in the job running, so a hook that closed git's output survives.
#[cfg(windows)]
pub(super) struct GitJob {
    job: Option<win32job::Job>,
}

#[cfg(windows)]
impl GitJob {
    /// Assign `child` right after spawn. Create or assign failure leaves the
    /// job empty, and a later kill falls back to `taskkill`.
    pub(super) fn assign(child: &std::process::Child) -> Self {
        use std::os::windows::io::AsRawHandle;
        let Ok(job) = win32job::Job::create() else {
            return Self { job: None };
        };
        match job.assign_process(child.as_raw_handle() as isize) {
            Ok(()) => Self { job: Some(job) },
            Err(_) => Self { job: None },
        }
    }

    /// End every process still in the job, including one whose parent already
    /// exited. `false` when there is no job, so the caller uses `taskkill`.
    pub(super) fn kill(&mut self) -> bool {
        let Some(job) = self.job.take() else {
            return false;
        };
        let armed = job.query_extended_limit_info().and_then(|mut info| {
            info.limit_kill_on_job_close();
            job.set_extended_limit_info(&info)
        });
        drop(job);
        armed.is_ok()
    }
}

#[cfg(unix)]
fn reap_unix(pid: u32) {
    // pid 0, init, this process, and this process's group are never signaled.
    let Some(leader) = group_leader(pid) else {
        return;
    };

    kill_descendants(pid);
    // A fork that lands after the first snapshot is still a child of `pid`.
    // Record it before the parent is killed, or that child is reparented to init.
    kill_descendants(pid);
    kill_group_of(leader);
}

/// Hangs up on the shell `pid`, its descendants and the other `members` of
/// its session, as closing a terminal does, and kills what still runs after
/// `grace`. `idle` runs meanwhile.
#[cfg(unix)]
pub fn hang_up_tree(pid: u32, members: Vec<u32>, grace: std::time::Duration, idle: impl FnMut()) {
    end_tree(pid, members, Ending::HangUp, grace, idle);
}

/// How [`end_tree`] asks.
#[cfg(unix)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ending {
    /// SIGTERM to all at once.
    Terminate,
    /// SIGHUP to the shell first, which passes it on to its jobs as when a
    /// terminal closes, and then to what it did not reach. Signaled before
    /// its shell, vim drops its recovery file.
    HangUp,
}

/// How long a shell has to pass SIGHUP on.
#[cfg(unix)]
const PASS_ON: std::time::Duration = std::time::Duration::from_millis(100);

/// Asks `pid`'s descendants, its process group and `others` to end with
/// `signal`, gives them up to `grace` to clean up, and then kills what is
/// left as [`reap_process_tree`] does. `pid` is a child of this process that
/// has not been reaped.
///
/// The descendants are listed before the first signal: once `pid` ends they
/// belong to init, and one outside its group would be out of reach. `idle`
/// runs while waiting.
#[cfg(unix)]
pub(super) fn end_tree(
    pid: u32,
    others: Vec<u32>,
    ending: Ending,
    grace: std::time::Duration,
    mut idle: impl FnMut(),
) {
    use rustix::process::{Signal, getpgid, kill_process};
    use std::time::{Duration, Instant};

    let Some(leader) = group_leader(pid) else {
        return;
    };
    let mut members: Vec<(u32, rustix::process::Pid)> = descendant_pids(pid)
        .into_iter()
        .chain(others)
        .filter(|&member| member != pid)
        .filter_map(|member| Some((member, group_leader(member)?)))
        .collect();
    members.sort_unstable_by_key(|&(member, _)| member);
    members.dedup_by_key(|&mut (member, _)| member);

    let signal = match ending {
        Ending::Terminate => Signal::TERM,
        Ending::HangUp => Signal::HUP,
    };
    let started = Instant::now();
    let mut wait = |members: &mut Vec<(u32, rustix::process::Pid)>, until: Duration| loop {
        idle();
        members.retain(|&(member, parsed)| is_running(member, parsed));
        if (members.is_empty() && child_has_ended(leader)) || started.elapsed() >= until {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    // SIGCONT lets a stopped process take the signal.
    let ask_group = || {
        signal_group_of(leader, signal);
        signal_group_of(leader, Signal::CONT);
    };
    if ending == Ending::HangUp {
        ask_group();
        wait(&mut members, PASS_ON);
    }
    for &(_, member) in &members {
        if getpgid(Some(member)).is_ok_and(|group| group != leader) {
            let _ = kill_process(member, signal);
            let _ = kill_process(member, Signal::CONT);
        }
    }
    if ending == Ending::Terminate {
        ask_group();
    }
    wait(&mut members, grace);

    if !members.is_empty() {
        let ppids = snapshot_ppids();
        for &(member, parsed) in &members {
            for (&late, _) in ppids
                .iter()
                .filter(|&(&late, _)| is_descendant(late, member, &ppids))
            {
                if let Some(late) = group_leader(late) {
                    let _ = kill_process(late, Signal::KILL);
                }
            }
            let _ = kill_process(parsed, Signal::KILL);
        }
    }
    reap_unix(pid);
}

/// Whether `child`, a child of this process, has exited. It stays unreaped.
#[cfg(unix)]
fn child_has_ended(child: rustix::process::Pid) -> bool {
    use rustix::process::{WaitId, WaitIdOptions, waitid};
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    !matches!(
        rustix::io::retry_on_intr(|| waitid(WaitId::Pid(child), options)),
        Ok(None)
    )
}

/// Whether a process that is not our child still runs. A zombie still takes
/// signals, so `kill(pid, 0)` does not tell.
#[cfg(unix)]
fn is_running(pid: u32, parsed: rustix::process::Pid) -> bool {
    if rustix::process::test_kill_process(parsed).is_err() {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(stat) = std::fs::read(format!("/proc/{pid}/stat")) else {
            return false;
        };
        // `comm` may hold any byte, so the state is after the last `)`.
        let state = stat
            .rsplit(|&byte| byte == b')')
            .next()
            .and_then(|rest| rest.get(1));
        !matches!(state, Some(b'Z' | b'X'))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        // macOS finds no group for a zombie.
        rustix::process::getpgid(Some(parsed)).is_ok()
    }
}

#[cfg(unix)]
fn kill_group_of(leader: rustix::process::Pid) {
    signal_group_of(leader, rustix::process::Signal::KILL);
}

#[cfg(unix)]
fn signal_group_of(leader: rustix::process::Pid, signal: rustix::process::Signal) {
    // `group_leader` already rejected our group. Check again at the signal:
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
    let _ = rustix::process::kill_process_group(leader, signal);
}

#[cfg(unix)]
fn group_leader(pid: u32) -> Option<rustix::process::Pid> {
    if pid == 0 || pid == 1 {
        return None;
    }
    let raw = i32::try_from(pid).ok()?;
    let parsed = rustix::process::Pid::from_raw(raw)?;
    if parsed == rustix::process::getpid() || parsed == rustix::process::getpgrp() {
        return None;
    }
    Some(parsed)
}

#[cfg(unix)]
fn kill_descendants(root: u32) {
    let self_pid = rustix::process::getpid();
    for pid in descendant_pids(root) {
        if pid <= 1 {
            continue;
        }
        let Ok(raw) = i32::try_from(pid) else {
            continue;
        };
        let Some(parsed) = rustix::process::Pid::from_raw(raw) else {
            continue;
        };
        if parsed == self_pid {
            continue;
        }
        let _ = rustix::process::kill_process(parsed, rustix::process::Signal::KILL);
    }
}

#[cfg(unix)]
fn descendant_pids(root: u32) -> Vec<u32> {
    let ppids = snapshot_ppids();
    ppids
        .keys()
        .copied()
        .filter(|&pid| is_descendant(pid, root, &ppids))
        .collect()
}

/// `start` is a descendant of `root` when following `PPid` reaches `root` in
/// at most [`MAX_PPID_STEPS`] hops, which also end a cycle.
#[cfg(unix)]
fn is_descendant(start: u32, root: u32, ppids: &HashMap<u32, u32>) -> bool {
    let parent = |pid: &u32| ppids.get(pid).copied();
    start != root
        && std::iter::successors(parent(&start), parent)
            .take(MAX_PPID_STEPS)
            .any(|ancestor| ancestor == root)
}

/// The pids listed in `/proc`. Lazy, so a caller reads each process right
/// after its entry is listed, not after the whole directory.
#[cfg(target_os = "linux")]
pub fn proc_pids() -> impl Iterator<Item = u32> {
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok()?.parse().ok())
}

/// The pids `/bin/ps` lists.
#[cfg(target_os = "macos")]
pub fn proc_pids() -> impl Iterator<Item = u32> {
    snapshot_ppids().into_keys()
}

/// `comm` in `/proc/<pid>/stat` can contain parentheses, so the parent pid is
/// the `PPid:` line of `status` instead.
#[cfg(target_os = "linux")]
fn snapshot_ppids() -> HashMap<u32, u32> {
    proc_pids()
        .filter_map(|pid| Some((pid, ppid_from_status(pid)?)))
        .collect()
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
fn snapshot_ppids() -> HashMap<u32, u32> {
    let mut ppids = HashMap::new();
    #[expect(
        clippy::disallowed_methods,
        reason = "this program is not git; repository commands are built in git::exec"
    )]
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
        let Some(ppid) = parts.next().and_then(|part| part.parse::<u32>().ok()) else {
            continue;
        };
        ppids.insert(pid, ppid);
    }
    ppids
}

/// No portable snapshot. [`reap_unix`] still signals the process group.
#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn snapshot_ppids() -> HashMap<u32, u32> {
    HashMap::new()
}

// Two attributes, not `all(test, unix)`: clippy allows `expect` in helpers
// only under a bare `cfg(test)`.
#[cfg(test)]
#[cfg(unix)]
#[path = "../../tests/common/spawn.rs"]
mod spawn;

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::os::unix::process::CommandExt;
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Child, ExitStatus};
    use std::time::{Duration, Instant};

    /// `sleep 600` in process group `group`; 0 makes it the leader of a new one.
    fn sleep_in_group(group: u32) -> Child {
        #[expect(
            clippy::disallowed_methods,
            reason = "this program is not git; repository commands are built in git::exec"
        )]
        super::spawn::spawn_silent(
            std::process::Command::new("sleep")
                .arg("600")
                .process_group(i32::try_from(group).expect("pgid")),
        )
    }

    /// `None` when `child` is still running after two seconds. It is then
    /// killed, so a failing test does not leave a sleep behind.
    fn wait_within_two_seconds(child: &mut Child) -> Option<ExitStatus> {
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("try_wait") {
                break Some(status);
            }
            if started.elapsed() > Duration::from_secs(2) {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A process left in the group of a leader that has exited is stopped:
    /// what `capture` does with a helper that holds git's output. Unreaped,
    /// the leader still owns its pid. Reaped, the pid is free and `getpgid`
    /// answers ESRCH while the group still has a member, which must not skip
    /// the signal.
    #[test]
    fn killing_the_group_after_the_leader_has_exited_stops_what_is_left() {
        use rustix::process::{Signal, WaitId, WaitIdOptions, kill_process, waitid};

        for reaped in [false, true] {
            let mut leader = sleep_in_group(0);
            let mut helper = sleep_in_group(leader.id());
            let pid = rustix::process::Pid::from_child(&leader);
            kill_process(pid, Signal::KILL).expect("stop the leader");
            let options = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
            let exited = waitid(WaitId::Pid(pid), options).expect("waitid");
            assert!(exited.is_some(), "reaped {reaped}: the leader has exited");
            if reaped {
                leader.wait().expect("reap the leader");
            }

            super::kill_group(leader.id());

            let status = wait_within_two_seconds(&mut helper);
            leader.wait().expect("reap the leader");
            let signal = status.and_then(|status| status.signal());
            assert_eq!(
                signal,
                Some(9),
                "reaped {reaped}: the helper was left running: {status:?}"
            );
        }
    }

    /// The `PPid` walk over a snapshot, with no process and no signal: it
    /// finds a descendant as deep as the step limit, none deeper, and a
    /// cycle ends it.
    #[test]
    fn a_descendant_is_found_within_the_step_limit_and_a_cycle_ends() {
        use std::collections::HashMap;

        const ROOT: u32 = 1000;
        // A chain of `hops` parents from the pid it returns down to ROOT.
        let chain = |hops: usize| -> (u32, HashMap<u32, u32>) {
            let start = ROOT + u32::try_from(hops).expect("hops");
            (
                start,
                (ROOT + 1..=start).map(|pid| (pid, pid - 1)).collect(),
            )
        };
        let (deepest, within) = chain(super::MAX_PPID_STEPS);
        let (too_deep, beyond) = chain(super::MAX_PPID_STEPS + 1);
        let cycle = HashMap::from([(10, 11), (11, 10)]);
        // (case, the pid walked from, its snapshot, a descendant of ROOT)
        let cases = [
            ("as deep as the limit", deepest, &within, true),
            ("one step past the limit", too_deep, &beyond, false),
            ("a cycle that never reaches the root", 10, &cycle, false),
        ];
        for (case, start, ppids, descendant) in cases {
            assert_eq!(
                super::is_descendant(start, ROOT, ppids),
                descendant,
                "{case:?}"
            );
        }
    }

    /// A live leader is stopped with its group: a process that is in the
    /// group but is not one of its descendants (here, a child of the test)
    /// is only reached by the group signal.
    #[test]
    fn reaping_a_live_leader_stops_the_group_members_that_are_not_its_children() {
        let mut leader = sleep_in_group(0);
        let mut member = sleep_in_group(leader.id());

        super::reap_process_tree(leader.id());

        let member_status = wait_within_two_seconds(&mut member);
        let leader_status = wait_within_two_seconds(&mut leader);
        assert_eq!(
            member_status.and_then(|status| status.signal()),
            Some(9),
            "the group member was left running: {member_status:?}"
        );
        assert_eq!(
            leader_status.and_then(|status| status.signal()),
            Some(9),
            "the leader was left running: {leader_status:?}"
        );
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use std::path::Path;

    use super::taskkill_path;

    /// A relative root is refused even where its `taskkill.exe` exists.
    #[test]
    fn taskkill_is_run_only_from_an_absolute_system_root() {
        let real = std::env::var_os("SystemRoot").expect("SystemRoot");
        assert!(
            taskkill_path(Some(real), Path::is_file).is_some(),
            "the real SystemRoot"
        );
        for root in [
            None,
            Some(""),
            Some("Windows"),
            Some(r"\Windows"),
            Some("C:Windows"),
        ] {
            let found = taskkill_path(root.map(Into::into), |_| true);
            assert_eq!(found, None, "{root:?}");
        }
    }
}
