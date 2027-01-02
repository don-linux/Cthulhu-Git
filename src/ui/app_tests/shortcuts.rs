//! The keyboard shortcuts in the whole window: from the terminal, under a
//! modal, and changed in Settings. Which ones wait, and where, is tested in
//! `state_tests.rs`. None here opens the folder dialog, which is the system's.

use eframe::egui::{Key, Modifiers};

use super::*;

/// How the keys of the platform are written: Cmd takes Ctrl's place on macOS.
const COMMAND: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// The default keys that go Home, and how Settings writes them.
const HOME: (Modifiers, Key, &str) = if cfg!(target_os = "macos") {
    (
        Modifiers::COMMAND.plus(Modifiers::SHIFT),
        Key::H,
        "Shift + Cmd + H",
    )
} else {
    (Modifiers::CTRL, Key::Space, "Ctrl + Space")
};

fn press(harness: &mut Harness<'_, CthulhuApp>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(3);
}

/// The window on a new repository, with `/bin/sh` as its shell. Whether the
/// terminal and the right sidebar are hidden comes from the settings file.
#[cfg(unix)]
struct WithShell {
    config: AppSettings,
    harness: Harness<'static, CthulhuApp>,
    /// What has the keyboard while the terminal does.
    typing: eframe::egui::Id,
    _repo: GitRepo,
}

#[cfg(unix)]
impl WithShell {
    fn new(terminal_hidden: bool, sidebar_hidden: bool) -> Self {
        use eframe::egui;

        let config = AppSettings::new();
        let repo = GitRepo::init("shortcut-repo");
        repo.empty_commit("Awaken");
        let settings = Settings {
            terminal_hidden,
            detail_sidebar_hidden: sidebar_hidden,
            ..Settings::default()
        };
        settings.save_to(&config.path).expect("seed");
        let mut harness = config.harness(Some(repo.root.clone()));
        // Room for both sidebars.
        harness.set_size(egui::vec2(1000.0, 600.0));
        settle_open(&mut harness);
        let ui = egui::Ui::new(
            harness.ctx.clone(),
            egui::Id::unique("shell"),
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW_SIZE)),
        );
        let shell = begin_test_shell(&ui, &repo.root, "$ ");
        let Screen::Repo(opened) = &mut harness.state_mut().screen else {
            panic!("the repository closed");
        };
        opened.terminal = Some(shell);
        let typing = super::super::terminal::focus_id(opened.view_id);
        Self {
            config,
            harness,
            typing,
            _repo: repo,
        }
    }

    /// Whether the settings file shows the terminal, and the right sidebar.
    fn saved(&self) -> [bool; 2] {
        let saved = self.config.json();
        ["terminal_hidden", "detail_sidebar_hidden"].map(|key| saved[key] == false)
    }

    fn typing(&self) -> bool {
        self.harness
            .ctx
            .memory(|memory| memory.has_focus(self.typing))
    }

    fn wait_for_the_keyboard(&mut self) {
        let typing = self.typing;
        step_until(
            &mut self.harness,
            "the terminal with the keyboard",
            |harness| harness.ctx.memory(|memory| memory.has_focus(typing)),
        );
    }
}

/// The shortcut that shows the terminal gives it the keyboard. The shell does
/// not get the ones pressed there: they still work, and the same one hides it.
#[cfg(unix)]
#[test]
fn the_terminal_takes_the_keyboard_and_leaves_the_shortcuts() {
    // (the terminal was hidden, and its sidebar)
    for case @ (terminal_hidden, sidebar_hidden) in [(true, false), (true, true), (false, true)] {
        let mut window = WithShell::new(terminal_hidden, sidebar_hidden);
        press(&mut window.harness, Modifiers::COMMAND, Key::J);
        assert_eq!(window.saved(), [true, true], "{case:?}: not shown");
        window.wait_for_the_keyboard();

        press(&mut window.harness, Modifiers::COMMAND, Key::B);
        assert_eq!(
            window.config.json()["history_sidebar_hidden"],
            true,
            "{case:?}: the branches are still there"
        );
        press(&mut window.harness, Modifiers::COMMAND, Key::J);
        assert_eq!(window.saved(), [false, true], "{case:?}: not hidden");
    }
}

/// The full terminal leaves only the branches beside it, and has the keyboard.
/// Every way out brings the history back with what was asked for: the sidebar
/// as it was, the terminal in its strip, or the commit details.
#[cfg(unix)]
#[test]
fn the_full_terminal_covers_the_history_and_the_details() {
    type Leave = fn(&mut Harness<'_, CthulhuApp>);
    const SHIFTED: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    fn click(harness: &mut Harness<'_, CthulhuApp>, label: &str) {
        harness.get_by_label(label).click();
        harness.run_steps(3);
    }
    // (how the user leaves, whether the terminal and its sidebar are shown
    // afterwards, `None` for as they were)
    let ways: [(&str, Leave, [Option<bool>; 2]); 5] = [
        (
            "the same shortcut",
            |harness| press(harness, SHIFTED, Key::J),
            [None, None],
        ),
        (
            "the shortcut of the strip",
            |harness| press(harness, Modifiers::COMMAND, Key::J),
            [Some(true), Some(true)],
        ),
        (
            "the shortcut of the details",
            |harness| press(harness, SHIFTED, Key::B),
            [None, Some(true)],
        ),
        (
            "the terminal button",
            |harness| click(harness, "Hide terminal"),
            [Some(false), None],
        ),
        (
            "the details button",
            |harness| click(harness, "Show commit details"),
            [None, Some(true)],
        ),
    ];
    for (way, leave, after) in ways {
        for before in [[false, false], [false, true], [true, false], [true, true]] {
            let case = (way, before);
            let mut window = WithShell::new(!before[0], !before[1]);
            // (the history, the commit details, the branches)
            let on_screen = |window: &WithShell| {
                ["Commit history (", "Latest commit", "Branches ("]
                    .map(|text| count_text(&window.harness, text) > 0)
            };
            press(&mut window.harness, SHIFTED, Key::J);
            window.wait_for_the_keyboard();
            assert_eq!(on_screen(&window), [false, false, true], "{case:?}: full");
            assert_eq!(window.saved(), before, "{case:?}: full, and saved");

            leave(&mut window.harness);
            let [terminal, sidebar] = [0, 1].map(|at| after[at].unwrap_or(before[at]));
            assert_eq!(window.saved(), [terminal, sidebar], "{case:?}: saved");
            assert_eq!(on_screen(&window), [true, sidebar, true], "{case:?}: left");
            if way == "the shortcut of the strip" {
                window.wait_for_the_keyboard();
            } else if !(terminal && sidebar) {
                assert!(!window.typing(), "{case:?}: a hidden terminal is typed in");
            }
        }
    }
}

/// Where one sidebar fits, the shortcuts do what the buttons do: they choose
/// which one shows and save nothing.
#[test]
fn shortcuts_choose_the_one_sidebar_a_narrow_window_shows() {
    const SHIFTED: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    const BRANCHES: (Modifiers, Key) = (Modifiers::COMMAND, Key::B);
    const DETAIL: (Modifiers, Key) = (SHIFTED, Key::B);
    const STRIP: (Modifiers, Key) = (Modifiers::COMMAND, Key::J);
    const FULL: (Modifiers, Key) = (SHIFTED, Key::J);
    type Keys = (Modifiers, Key);
    let config = AppSettings::new();
    let repo = GitRepo::init("narrow-repo");
    repo.empty_commit("Awaken");
    let mut harness = config.harness(Some(repo.root.clone()));
    settle_open(&mut harness);
    harness.state_mut().settings.terminal_hidden = false;
    let Screen::Repo(opened) = &mut harness.state_mut().screen else {
        panic!("the repository closed");
    };
    // A shell that has exited keeps the strip up without starting another.
    opened.terminal = Some(super::super::terminal::Terminal::Exited {
        message: "exit 0".to_owned(),
    });
    let before = config.bytes();
    // Each row goes on from the one before. (case, keys, the button of the
    // sidebar on screen afterwards)
    let cases: [(&str, &[Keys], &str); 7] = [
        ("as it opens", &[], "Hide commit details"),
        ("the branches", &[BRANCHES], "Hide branches"),
        ("the details", &[DETAIL], "Hide commit details"),
        ("the strip", &[BRANCHES, STRIP], "Hide terminal"),
        (
            "back from the full terminal",
            &[BRANCHES, FULL, FULL],
            "Hide branches",
        ),
        ("the strip from there", &[FULL, STRIP], "Hide terminal"),
        (
            "the details from there",
            &[BRANCHES, FULL, DETAIL],
            "Hide commit details",
        ),
    ];
    for case @ (_, keys, button) in cases {
        for &(modifiers, key) in keys {
            press(&mut harness, modifiers, key);
        }
        harness.run_steps(3);
        assert_button(&harness, button, &case);
        let shown = ["Hide branches", "Hide commit details"]
            .iter()
            .filter(|label| !buttons_labeled(&harness, label).is_empty())
            .count();
        assert_eq!(shown, 1, "{case:?}: sidebars on screen");
        assert!(!harness.state().settings.terminal_hidden, "{case:?}");
        assert_eq!(config.bytes(), before, "{case:?}: saved");
    }
}

/// Settings asks for the new keys in a dialog, and shows them there. Nothing
/// changes until they are saved, and keys that something else has, or that
/// type, cannot be. The new ones work in this window and in the next one.
#[test]
fn a_shortcut_is_changed_in_settings_and_reset() {
    const NONE: Modifiers = Modifiers::NONE;
    let config = AppSettings::new();
    let launch = || {
        let mut harness = config.harness(None);
        // Room for the whole page: a click does not reach a row out of view.
        harness.set_size(eframe::egui::vec2(1100.0, 900.0));
        harness.run_steps(2);
        harness
    };
    let mut harness = launch();
    let click = |harness: &mut Harness<'_, CthulhuApp>, label: &str| {
        click_labeled(harness, label);
        // The click, the pass that measures a dialog, and the one that shows it.
        harness.run_steps(3);
    };
    let enabled = |harness: &Harness<'_, CthulhuApp>, label: &str| {
        !buttons_labeled(harness, label)[0]
            .accesskit_node()
            .is_disabled()
    };
    let settings = |keys: &str| format!("Open Settings: {keys}");
    let default = settings(&format!("{COMMAND} + S"));

    press(&mut harness, Modifiers::COMMAND, Key::S);
    click(&mut harness, "Shortcuts");
    assert!(
        !enabled(&harness, "Reset all shortcuts"),
        "nothing to reset, and it is offered"
    );

    // (keys, what the dialog shows for them, why they cannot be saved)
    let taken = format!("{COMMAND} + O is taken: Open a folder.");
    let home_taken = format!("{} is taken: Go to the home screen.", HOME.2);
    let command_o = format!("{COMMAND} + O");
    let command_e = format!("{COMMAND} + E");
    let command_enter = format!("{COMMAND} + Enter");
    let cases = [
        (
            Modifiers::COMMAND,
            Key::O,
            command_o.as_str(),
            Some(&*taken),
        ),
        (HOME.0, HOME.1, HOME.2, Some(&*home_taken)),
        (NONE, Key::F5, "F5", None),
        (
            Modifiers::SHIFT,
            Key::E,
            "Shift + E",
            Some("or use a function key."),
        ),
        (NONE, Key::Backspace, "Disabled", None),
        // Save has the focus by now, and Enter alone would press it.
        (Modifiers::COMMAND, Key::Enter, command_enter.as_str(), None),
        (Modifiers::COMMAND, Key::E, command_e.as_str(), None),
    ];
    for leave in ["Escape", "Cancel"] {
        click(&mut harness, &default);
        assert!(!enabled(&harness, "Save"), "{leave}: nothing to save yet");
        for case @ (modifiers, key, shown, refused) in cases {
            press(&mut harness, modifiers, key);
            assert!(
                harness.query_by_label(shown).is_some(),
                "{case:?}: not shown\n{}",
                visible_text(&harness)
            );
            if let Some(why) = refused {
                assert_text(&harness, why);
            }
            assert_eq!(enabled(&harness, "Save"), refused.is_none(), "{case:?}");
            assert!(harness.state().settings_open, "{case:?}: left Settings");
            assert!(harness.state().picker.is_none(), "{case:?}: asked a folder");
        }
        if leave == "Escape" {
            press(&mut harness, NONE, Key::Escape);
        } else {
            click(&mut harness, "Cancel");
        }
        assert_eq!(count_text(&harness, "Save"), 0, "{leave}: still asking");
        assert_button(&harness, &default, &leave);
        assert!(!config.path.exists(), "{leave}: saved");
    }

    // The keys just pressed are saved with Enter alone, or with the button.
    click(&mut harness, &default);
    press(&mut harness, Modifiers::COMMAND, Key::E);
    press(&mut harness, NONE, Key::Enter);
    assert_button(&harness, &settings(&command_e), &"changed");
    click(&mut harness, &format!("Open a folder: {command_o}"));
    press(&mut harness, NONE, Key::Backspace);
    click(&mut harness, "Save");
    assert_button(&harness, "Open a folder: Disabled", &"disabled");
    let file = serde_json::json!({
        "open_folder": "",
        "open_settings": format!("{COMMAND}+E"),
    });
    assert_eq!(config.json()["shortcuts"], file);

    // The next launch.
    drop(harness);
    let mut harness = launch();
    press(&mut harness, Modifiers::COMMAND, Key::O);
    assert!(harness.state().picker.is_none(), "the disabled one works");
    press(&mut harness, Modifiers::COMMAND, Key::S);
    assert!(!harness.state().settings_open, "the old keys still work");
    press(&mut harness, Modifiers::COMMAND, Key::E);
    assert!(harness.state().settings_open, "the new keys do not work");

    click(&mut harness, "Shortcuts");
    click(&mut harness, "Reset all shortcuts");
    assert_button(&harness, &default, &"reset");
    assert_eq!(config.json()["shortcuts"], serde_json::json!({}));

    // Going Home would leave the list of typefaces open behind it.
    click(&mut harness, "Appearance");
    open_typefaces(&mut harness);
    press(&mut harness, HOME.0, HOME.1);
    assert!(harness.state().settings_open, "went Home under a modal");
    press(&mut harness, NONE, Key::Escape);
    press(&mut harness, HOME.0, HOME.1);
    assert!(!harness.state().settings_open, "did not go Home");
}

/// One button named `name`.
fn assert_button(harness: &Harness<'_, CthulhuApp>, name: &str, case: &dyn std::fmt::Debug) {
    assert_eq!(
        buttons_labeled(harness, name).len(),
        1,
        "{case:?}: no button {name:?}\n{}",
        button_dump(harness)
    );
}
