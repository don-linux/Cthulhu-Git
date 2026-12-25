//! Commit from the bottom bar, in the whole window and with the system git:
//! when the button is there, what a box stages, and what is left when the
//! modal closes with and without a commit.

use eframe::egui::{Event, Key};

use super::*;

/// A repository with an identity of its own: the window's git reads the
/// `~/.gitconfig` of whoever runs the tests.
fn repo_with(name: &str, files: &[(&str, &str)]) -> GitRepo {
    let repo = GitRepo::init(name);
    for (key, value) in [
        ("user.name", "cthulhu"),
        ("user.email", "cthulhu@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        run_git(&repo.root, &["config", key, value]);
    }
    for (path, contents) in files {
        fs::write(repo.root.join(path), contents).expect("write");
    }
    run_git(&repo.root, &["add", "--all"]);
    run_git(&repo.root, &["commit", "--allow-empty", "-m", "Awaken"]);
    repo
}

fn ask_git(repo: &GitRepo, args: &[&str]) -> String {
    let scratch = repo.root.parent().expect("the folder above");
    let mut command = harness::git_command(&git_program(), scratch, &repo.root);
    harness::trimmed_stdout(harness::git_output(command.args(args), args))
}

/// The index, and how it differs from the commit and from the files.
fn index(repo: &GitRepo) -> (String, String) {
    (
        ask_git(repo, &["ls-files", "--stage"]),
        ask_git(repo, &["status", "--porcelain", "--untracked-files=all"]),
    )
}

fn has_button(harness: &Harness<'_, CthulhuApp>) -> bool {
    !buttons_labeled(harness, "Commit").is_empty()
}

fn come_back(harness: &mut Harness<'_, CthulhuApp>) {
    harness.event(Event::WindowFocused(true));
    harness.step();
}

fn window(config: &AppSettings, repo: &GitRepo) -> Harness<'static, CthulhuApp> {
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    harness.set_size(eframe::egui::vec2(1280.0, 900.0));
    harness
}

fn open_modal(harness: &mut Harness<'_, CthulhuApp>) {
    step_until(harness, "the Commit button", has_button);
    click_labeled(harness, "Commit");
    step_until_text(harness, "Commit to main");
}

fn modal_is_open(harness: &Harness<'_, CthulhuApp>) -> bool {
    count_text(harness, "Commit to main") > 0
}

fn click_box(harness: &mut Harness<'_, CthulhuApp>, name: &str) {
    harness.get_by_role_and_label(Role::CheckBox, name).click();
    harness.step();
}

fn write_message(harness: &mut Harness<'_, CthulhuApp>, message: &str) {
    harness
        .get_by(|node| {
            node.role() == Role::TextInput && node.placeholder() == Some("Commit message")
        })
        .focus();
    harness.step();
    harness.event(Event::Text(message.to_owned()));
    harness.step();
}

/// Steps until nothing the modal asked of git is left to run.
fn settle_work(harness: &mut Harness<'_, CthulhuApp>) {
    step_until(harness, "git to finish", |harness| {
        let Screen::Repo(repo) = &harness.state().screen else {
            panic!("left the repository screen");
        };
        harness.state().sync_job.is_none() && repo.work.is_idle()
    });
}

#[test]
fn the_button_is_there_only_while_something_changed() {
    type Change<'a> = (&'a str, &'a dyn Fn(), bool);
    let config = AppSettings::new();
    let repo = repo_with("changes", &[("kept.txt", "1\n")]);
    let mut harness = window(&config, &repo);
    settle_work(&mut harness);
    assert!(!has_button(&harness), "a clean repository offers a commit");
    let new = repo.root.join("new.txt");
    let steps: [Change<'_>; 4] = [
        (
            "a new file",
            &|| fs::write(&new, "1\n").expect("write"),
            true,
        ),
        (
            "it is gone",
            &|| fs::remove_file(&new).expect("remove"),
            false,
        ),
        (
            "a deleted file",
            &|| fs::remove_file(repo.root.join("kept.txt")).expect("remove"),
            true,
        ),
        (
            "staged in a terminal",
            &|| run_git(&repo.root, &["add", "--all"]),
            true,
        ),
    ];
    for (case, change, offered) in steps {
        change();
        come_back(&mut harness);
        settle_work(&mut harness);
        harness.step();
        assert_eq!(has_button(&harness), offered, "{case:?}");
    }
}

/// Boxes are staged as they are clicked, faster than git answers. Leaving
/// puts back what was staged, a file staged in part included.
#[test]
fn leaving_the_modal_puts_back_what_was_staged() {
    type Leave<'a> = (&'a str, &'a dyn Fn(&mut Harness<'_, CthulhuApp>));
    let press_escape = |harness: &mut Harness<'_, CthulhuApp>| {
        harness.key_press(Key::Escape);
        harness.step();
        assert!(!modal_is_open(harness), "Escape left it open");
        settle_work(harness);
    };
    let close_window = |harness: &mut Harness<'_, CthulhuApp>| {
        eframe::App::on_exit(harness.state_mut());
    };
    let leaves: [Leave<'_>; 2] = [("Escape", &press_escape), ("the window", &close_window)];
    for (case, leave) in leaves {
        for waits in [true, false] {
            let config = AppSettings::new();
            let repo = repo_with("leaving", &[("partial.txt", "1\n"), ("edited.txt", "1\n")]);
            fs::write(repo.root.join("partial.txt"), "2\n").expect("write");
            run_git(&repo.root, &["add", "partial.txt"]);
            fs::write(repo.root.join("partial.txt"), "3\n").expect("write");
            fs::write(repo.root.join("edited.txt"), "2\n").expect("write");
            fs::write(repo.root.join("new.txt"), "1\n").expect("write");
            let before = index(&repo);

            let mut harness = window(&config, &repo);
            open_modal(&mut harness);
            for name in ["Stage new.txt", "Stage partial.txt", "Stage edited.txt"] {
                click_box(&mut harness, name);
            }
            if waits {
                settle_work(&mut harness);
                let staged = ask_git(&repo, &["diff", "--name-only"]);
                assert_eq!(staged, "", "{case:?}: a box did not stage its file");
            }
            leave(&mut harness);
            assert_eq!(index(&repo), before, "{case:?}, waits {waits}");
        }
    }
}

/// The button takes what is checked, with the message typed beside it.
#[test]
fn a_commit_takes_the_checked_files_and_closes_the_modal() {
    for by_key in [false, true] {
        let config = AppSettings::new();
        let repo = repo_with("commit", &[("kept.txt", "1\n")]);
        fs::write(repo.root.join("in.txt"), "1\n").expect("write");
        fs::write(repo.root.join("out.txt"), "1\n").expect("write");
        let mut harness = window(&config, &repo);
        open_modal(&mut harness);
        click_box(&mut harness, "Stage in.txt");
        settle_work(&mut harness);
        write_message(&mut harness, "Open the gate");
        if by_key {
            harness.key_press(Key::Enter);
        } else {
            // The other one is in the bar, under the modal.
            let button = buttons_labeled(&harness, "Commit")
                .into_iter()
                .min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
                .expect("the modal's button");
            button.click();
        }
        harness.step();
        settle_work(&mut harness);
        harness.step();
        assert!(!modal_is_open(&harness), "by key {by_key}: still open");
        assert_eq!(harness.state().error, None, "by key {by_key}");
        assert_eq!(
            ask_git(&repo, &["log", "-1", "--format=%s"]),
            "Open the gate"
        );
        assert_eq!(
            ask_git(&repo, &["show", "--format=", "--name-only"]),
            "in.txt",
            "by key {by_key}"
        );
        step_until_text(&mut harness, "Commit history (2)");

        // `out.txt` is still there, and the message is not.
        open_modal(&mut harness);
        assert_eq!(count_text(&harness, "Open the gate in the field"), 0);
        assert!(harness.query_by_label("Stage out.txt").is_some());
        let Screen::Repo(opened) = &harness.state().screen else {
            panic!("left the repository screen");
        };
        assert_eq!(opened.work.message(), "", "by key {by_key}");
    }
}

/// The reason is inside the modal, over the files it is about. They stay
/// checked and the message stays written, to try again.
#[test]
fn a_refused_commit_stays_in_the_modal() {
    let config = AppSettings::new();
    let repo = repo_with("refused", &[("kept.txt", "1\n")]);
    harness::write_executable(
        &repo.root.join(".git/hooks/pre-commit"),
        "#!/bin/sh\necho 'the hook says no' >&2\nexit 1\n",
    );
    fs::write(repo.root.join("new.txt"), "1\n").expect("write");
    let before = index(&repo);
    let mut harness = window(&config, &repo);
    open_modal(&mut harness);
    click_box(&mut harness, "Stage new.txt");
    settle_work(&mut harness);
    write_message(&mut harness, "Open the gate");
    harness.key_press(Key::Enter);
    harness.step();
    settle_work(&mut harness);
    harness.step();
    assert!(modal_is_open(&harness), "a refused commit closed the modal");
    assert_text(&harness, "the hook says no");
    assert_eq!(harness.state().error, None, "said on the banner underneath");
    assert_eq!(
        ask_git(&repo, &["diff", "--cached", "--name-only"]),
        "new.txt"
    );
    assert_eq!(ask_git(&repo, &["log", "-1", "--format=%s"]), "Awaken");
    harness.key_press(Key::Escape);
    harness.step();
    settle_work(&mut harness);
    assert_eq!(index(&repo), before);
}
