//! What another program does to the repository on screen shows by itself: no
//! test here gives the window the focus or asks for a reload.

use std::time::Instant;

use cthulhu_git::git::Moved;

use super::commit::{click_box, has_button, open_modal, repo_with, settle_work, window};
use super::*;
use crate::ui::watch::{Due, Unread, Watched};
use crate::ui::{SyncCommand, run_sync};

fn opened<'a>(harness: &'a Harness<'_, CthulhuApp>) -> &'a crate::ui::OpenedRepo {
    match &harness.state().screen {
        Screen::Repo(opened) => opened,
        Screen::Home => panic!("no repository on screen"),
    }
}

/// Steps until nothing is running nor unread, and returns whether the
/// repository was read again meanwhile.
fn settle_watch(harness: &mut Harness<'_, CthulhuApp>) -> bool {
    let mut read = false;
    let mut calm = 0;
    // Longer than a burst is waited for, so a read that causes the next one
    // is seen, and never ends.
    step_until(harness, "the window at rest", |harness| {
        let running = harness.state().sync_job.is_some();
        read |= running;
        calm = if running || !opened(harness).work.is_idle() {
            0
        } else {
            calm + 1
        };
        calm == 8
    });
    read
}

#[test]
fn what_another_program_does_to_git_shows_by_itself() {
    type Step<'a> = (
        &'a str,
        &'a [&'a str],
        &'a dyn Fn(&Harness<'_, CthulhuApp>) -> bool,
    );
    let config = AppSettings::new();
    let repo = repo_with("elsewhere", &[("kept.txt", "1\n")]);
    let mut harness = window(&config, &repo);
    settle_watch(&mut harness);
    assert!(
        !settle_watch(&mut harness),
        "a repository nobody touches is read again"
    );
    let steps: [Step<'_>; 4] = [
        (
            "a commit",
            &["commit", "--allow-empty", "-m", "Seal"],
            &|harness| {
                opened(harness)
                    .latest
                    .as_ref()
                    .is_some_and(|latest| latest.message.trim() == "Seal")
            },
        ),
        ("a new branch", &["branch", "deep/below"], &|harness| {
            opened(harness)
                .branches
                .iter()
                .any(|listed| listed.branch.name == "deep/below")
        }),
        ("a switch", &["checkout", "deep/below"], &|harness| {
            opened(harness).info.head == Head::Branch("deep/below".to_owned())
        }),
        (
            "a commit there",
            &["commit", "--allow-empty", "-m", "Open"],
            &|harness| {
                opened(harness)
                    .latest
                    .as_ref()
                    .is_some_and(|latest| latest.message.trim() == "Open")
            },
        ),
    ];
    for (case, args, shown) in steps {
        run_git(&repo.root, args);
        step_until(&mut harness, case, shown);
    }

    // Only the index: the files are compared again, not the whole repository.
    settle_watch(&mut harness);
    assert!(!has_button(&harness), "there is nothing to commit");
    fs::write(repo.root.join("kept.txt"), "2\n").expect("write");
    run_git(&repo.root, &["add", "--all"]);
    let mut read = false;
    step_until(&mut harness, "the staged file", |harness| {
        read |= harness.state().sync_job.is_some();
        has_button(harness)
    });
    assert!(!read, "the whole repository was read for the index alone");
}

/// The other tests draw frames all the time. A window at rest draws none until
/// it is asked to: by the watch, and again while the burst is not over.
#[test]
fn a_window_at_rest_wakes_for_a_change() {
    let ctx = eframe::egui::Context::default();
    let (woke, wakes) = std::sync::mpsc::channel();
    ctx.set_request_repaint_callback(move |_| {
        let _ = woke.send(());
    });
    let repo = repo_with("asleep", &[]);
    let git = cthulhu_git::git::Git::discover().expect("system git");
    let _watched = Watched::start(&ctx, &git, &repo.root);
    run_git(&repo.root, &["commit", "--allow-empty", "-m", "Seal"]);
    wakes
        .recv_timeout(Duration::from_secs(10))
        .expect("a repaint for the commit");

    let config = AppSettings::new();
    let mut harness = window(&config, &repo);
    stop_watching(&mut harness);
    let ctx = eframe::egui::Context::default();
    let (woke, wakes) = std::sync::mpsc::channel();
    ctx.set_request_repaint_callback(move |_| {
        let _ = woke.send(());
    });
    let unread = opened(&harness).watched.unread.clone();
    unread.add(Moved::Refs, Instant::now() + Duration::from_hours(1));
    harness.state_mut().poll_watch(&ctx);
    assert!(wakes.try_recv().is_ok(), "nothing asks for the next frame");
}

/// The window reads the repository after what it does itself. That read is
/// enough: what the watch saw of the command asks for no other.
#[test]
fn a_command_of_the_window_is_not_read_twice() {
    let repo = repo_with("own", &[("kept.txt", "1\n")]);
    fs::write(repo.root.join("kept.txt"), "2\n").expect("write");
    let commands = [
        ("a reload", SyncCommand::Reload),
        ("a switch", SyncCommand::Checkout("main".to_owned())),
    ];
    for (case, command) in commands {
        let unread = Unread::default();
        unread.add(Moved::Index, Instant::now());
        unread.add(Moved::Refs, Instant::now());
        let outcome = run_sync(&repo.root, &command, &unread);
        assert!(outcome.command.is_ok(), "{case:?}");
        assert_eq!(
            unread.due(Instant::now() + Duration::from_secs(5)),
            None,
            "{case:?}"
        );
    }

    // A box checked in the modal reads what is staged and nothing else. The
    // burst is dated tomorrow, so the window itself does not take it.
    let day = Duration::from_hours(24);
    let config = AppSettings::new();
    let mut harness = window(&config, &repo);
    stop_watching(&mut harness);
    open_modal(&mut harness);
    settle_work(&mut harness);
    for (moved, left) in [
        (Moved::Index, None),
        (Moved::Refs, Some(Due::Now(Moved::Refs))),
    ] {
        let unread = opened(&harness).watched.unread.clone();
        unread.add(moved, Instant::now() + day);
        click_box(&mut harness, "Stage kept.txt");
        settle_work(&mut harness);
        assert_eq!(unread.due(Instant::now() + 2 * day), left, "{moved:?}");
    }
    let unread = opened(&harness).watched.unread.clone();
    unread.add(Moved::Index, Instant::now() + day);
    harness.state_mut().leave_commit();
    assert_eq!(
        unread.due(Instant::now() + 2 * day),
        None,
        "putting it back"
    );
}
