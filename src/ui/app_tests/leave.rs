//! Leaving a repository, or closing the window, while something runs there.

use eframe::egui::{ViewportCommand, ViewportEvent, ViewportId};

use super::*;

/// Asks to close the window as its close button does. Whether the app held
/// the request back.
fn close_is_held(harness: &mut Harness<'_, CthulhuApp>) -> bool {
    let events = |harness: &mut Harness<'_, CthulhuApp>, events: Vec<ViewportEvent>| {
        let viewports = &mut harness.input_mut().viewports;
        viewports.entry(ViewportId::ROOT).or_default().events = events;
    };
    events(harness, vec![ViewportEvent::Close]);
    harness.step();
    events(harness, Vec::new());
    sent(harness, &ViewportCommand::CancelClose)
}

fn sent(harness: &Harness<'_, CthulhuApp>, command: &ViewportCommand) -> bool {
    harness.output().viewport_output[&ViewportId::ROOT]
        .commands
        .contains(command)
}

/// Clicks `label` and says whether that asked to close the window.
fn click_closes(harness: &mut Harness<'_, CthulhuApp>, label: &str) -> bool {
    click_labeled(harness, label);
    let mut closes = false;
    for _ in 0..3 {
        harness.step();
        closes |= sent(harness, &ViewportCommand::Close);
    }
    closes
}

#[cfg(unix)]
fn at_home(harness: &Harness<'_, CthulhuApp>) -> bool {
    matches!(harness.state().screen, Screen::Home)
}

#[test]
fn with_nothing_running_the_window_closes_unasked() {
    let config = AppSettings::new();
    let repo = GitRepo::init("idle");
    repo.empty_commit("Awaken");
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    assert!(!close_is_held(&mut harness), "held with nothing running");
}

#[cfg(unix)]
#[test]
fn leaving_a_busy_terminal_asks_first() {
    use crate::ui::leave::Leave;
    use crate::ui::terminal::{begin_busy_test_shell, is_busy};

    let config = AppSettings::new();
    let repo = GitRepo::init("busy");
    repo.empty_commit("Awaken");
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    let shell = begin_busy_test_shell(&harness.ctx, &repo.root);
    let Screen::Repo(opened) = &mut harness.state_mut().screen else {
        panic!("the repository closed");
    };
    opened.terminal = Some(shell);
    step_until(
        &mut harness,
        "a busy terminal",
        |harness| matches!(&harness.state().screen, Screen::Repo(repo) if is_busy(repo.terminal.as_ref())),
    );
    let ctx = harness.ctx.clone();

    // Staying keeps the repository and its terminal.
    for way in ["home", "open", "quit"] {
        match way {
            "home" => click_labeled(&harness, "Open another repository"),
            "open" => harness
                .state_mut()
                .leave(&ctx, Leave::Open(repo.root.clone())),
            _ => assert!(close_is_held(&mut harness), "{way:?}: not held"),
        }
        step_until_text(&mut harness, "still running in the terminal");
        assert!(!click_closes(&mut harness, "Stay"), "{way:?}: closed");
        assert!(!at_home(&harness), "{way:?}: left");
        assert!(harness.state().opening.is_none(), "{way:?}: opened");
        assert_eq!(count_text(&harness, "still running"), 0, "{way:?}");
    }

    assert!(close_is_held(&mut harness), "asked again");
    step_until_text(&mut harness, "Quit Cthulhu Git?");
    assert!(click_closes(&mut harness, "Quit anyway"), "did not quit");
    assert!(!close_is_held(&mut harness), "held after agreeing");

    click_labeled(&harness, "Open another repository");
    step_until_text(&mut harness, "Leave this repository?");
    click_closes(&mut harness, "Leave anyway");
    assert!(at_home(&harness), "did not leave");
}

/// A repository whose fetch waits until the returned file is removed, or
/// half a minute. The second file appears once it waits.
fn slow_fetch(name: &str) -> (GitRepo, PathBuf, PathBuf) {
    let repo = commit::repo_with(name, &[]);
    let scratch = repo.root.parent().expect("scratch").to_path_buf();
    let (hold, waiting) = (scratch.join("hold"), scratch.join("waiting"));
    fs::write(&hold, "").expect("hold");
    let script = scratch.join("slow.sh");
    fs::write(
        &script,
        format!(
            "cd '{}' || exit 1\n: > ../waiting\ni=0\nwhile [ -e ../hold ] && [ $i -lt 300 ]; do sleep 0.1; i=$((i+1)); done\nexit 1\n",
            slashes(&repo.root)
        ),
    )
    .expect("script");
    let root = slashes(&repo.root);
    run_git(&repo.root, &["remote", "add", "origin", &root]);
    let upload = format!("sh '{}'", slashes(&script));
    for (key, value) in [
        ("remote.origin.uploadpack", upload.as_str()),
        ("branch.main.remote", "origin"),
        ("branch.main.merge", "refs/heads/main"),
    ] {
        run_git(&repo.root, &["config", key, value]);
    }
    run_git(
        &repo.root,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    (repo, hold, waiting)
}

fn slashes(path: &Path) -> String {
    path.to_str().expect("UTF-8 path").replace('\\', "/")
}

fn start_fetch(
    config: &AppSettings,
    repo: &GitRepo,
    waiting: &Path,
) -> Harness<'static, CthulhuApp> {
    let mut harness = commit::window(config, repo);
    let _ = fs::remove_file(waiting);
    harness.run_steps(2);
    click_labeled(&harness, "Fetch");
    step_until(&mut harness, "the fetch", |_| waiting.exists());
    harness
}

#[test]
fn cancel_stops_a_fetch_and_a_commit() {
    let config = AppSettings::new();
    let (repo, _hold, waiting) = slow_fetch("cancel");
    let mut harness = start_fetch(&config, &repo, &waiting);
    click_labeled(&harness, "Cancel");
    commit::settle_work(&mut harness);
    let said = harness.state().error.clone().unwrap_or_default();
    assert!(said.contains("was cancelled"), "fetch: {said:?}");
    assert!(
        buttons_labeled(&harness, "Cancel").is_empty(),
        "still offered"
    );

    harness::write_executable(
        &repo.root.join(".git/hooks/pre-commit"),
        "#!/bin/sh\n: > .git/hooked\nsleep 30\n",
    );
    fs::write(repo.root.join("new.txt"), "1\n").expect("write");
    run_git(&repo.root, &["add", "new.txt"]);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .start_sync(&ctx, crate::ui::SyncCommand::Reload);
    commit::open_modal(&mut harness);
    commit::settle_work(&mut harness);
    harness
        .state_mut()
        .start_sync(&ctx, crate::ui::SyncCommand::Commit("Open".to_owned()));
    step_until(&mut harness, "the hook", |_| {
        repo.root.join(".git/hooked").exists()
    });
    harness.run_steps(2);
    click_labeled(&harness, "Cancel");
    step_until_text(&mut harness, "git commit was cancelled");
    assert_eq!(
        commit::ask_git(&repo, &["log", "-1", "--format=%s"]),
        "Awaken"
    );
}

#[test]
fn quitting_during_a_fetch_asks_and_stops_it() {
    let config = AppSettings::new();
    let (repo, hold, waiting) = slow_fetch("quit");
    let mut harness = start_fetch(&config, &repo, &waiting);

    assert!(close_is_held(&mut harness), "not held");
    step_until_text(&mut harness, "A fetch is still running.");
    assert!(!click_closes(&mut harness, "Wait"), "closed");
    assert!(harness.state().sync_job.is_some(), "stopped");

    // It ends while the question is up: the window stays to show how.
    assert!(close_is_held(&mut harness), "not held again");
    step_until_text(&mut harness, "A fetch is still running.");
    fs::remove_file(&hold).expect("release");
    commit::settle_work(&mut harness);
    harness.run_steps(2);
    assert_eq!(count_text(&harness, "is still running"), 0, "still asking");

    fs::write(&hold, "").expect("hold");
    fs::remove_file(&waiting).expect("reset");
    click_labeled(&harness, "Fetch");
    step_until(&mut harness, "the fetch", |_| waiting.exists());
    let cancel = harness
        .state()
        .sync_job
        .as_ref()
        .expect("a fetch")
        .cancel
        .clone();
    assert!(close_is_held(&mut harness), "not held a third time");
    step_until_text(&mut harness, "A fetch is still running.");
    assert!(click_closes(&mut harness, "Stop and quit"), "did not quit");
    assert!(cancel.is_cancelled(), "the fetch goes on");
    assert!(!close_is_held(&mut harness), "held after agreeing");
    eframe::App::on_exit(harness.state_mut());
}

/// Cmd+Q on macOS closes without a request the window could hold back.
#[test]
fn a_command_that_outlasts_the_exit_is_stopped() {
    let config = AppSettings::new();
    let (repo, _hold, waiting) = slow_fetch("exit");
    let mut harness = start_fetch(&config, &repo, &waiting);
    let cancel = harness
        .state()
        .sync_job
        .as_ref()
        .expect("a fetch")
        .cancel
        .clone();
    harness
        .state_mut()
        .leave_commit_within(Duration::from_millis(100));
    assert!(cancel.is_cancelled(), "the fetch outlives the window");
}

#[test]
fn staging_that_outlasts_the_exit_is_stopped() {
    let config = AppSettings::new();
    let repo = commit::repo_with("slow-add", &[]);
    run_git(
        &repo.root,
        &[
            "config",
            "filter.slow.clean",
            ": > .git/adding; sleep 60; cat",
        ],
    );
    fs::create_dir_all(repo.root.join(".git/info")).expect("info");
    fs::write(
        repo.root.join(".git/info/attributes"),
        "new.txt filter=slow\n",
    )
    .expect("write");
    fs::write(repo.root.join("new.txt"), "1\n").expect("write");
    let mut harness = commit::window(&config, &repo);
    commit::open_modal(&mut harness);
    commit::settle_work(&mut harness);
    commit::click_box(&mut harness, "Stage new.txt");
    step_until(&mut harness, "the filter", |_| {
        repo.root.join(".git/adding").exists()
    });
    let Screen::Repo(opened) = &mut harness.state_mut().screen else {
        panic!("the repository closed");
    };
    opened.work.leave_now(
        &repo.root,
        &opened.watched.unread,
        Duration::from_millis(100),
    );
    assert!(
        opened.work.stopped_within(Duration::from_secs(20)),
        "git add outlives the window"
    );
}
