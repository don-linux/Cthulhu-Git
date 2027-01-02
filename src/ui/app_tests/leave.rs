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
#[cfg(unix)]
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
