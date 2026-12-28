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

fn press(harness: &mut Harness<'_, CthulhuApp>, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(3);
}

/// The shortcut that shows the terminal gives it the keyboard. The shell does
/// not get the ones pressed there: they still work, and the same one hides it.
#[cfg(unix)]
#[test]
fn the_terminal_takes_the_keyboard_and_leaves_the_shortcuts() {
    use eframe::egui;

    // (the terminal was hidden, and its sidebar)
    for case @ (terminal_hidden, sidebar_hidden) in [(true, false), (true, true), (false, true)] {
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
        settle_open(&mut harness);
        let ui = egui::Ui::new(
            harness.ctx.clone(),
            egui::Id::unique("shell"),
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, WINDOW_SIZE)),
        );
        let shell = begin_test_shell(&ui, &repo.root, "$ ");
        let Screen::Repo(opened) = &mut harness.state_mut().screen else {
            panic!("{case:?}: the repository closed");
        };
        opened.terminal = Some(shell);
        let typing = super::super::terminal::focus_id(opened.view_id);
        let shown = |config: &AppSettings| {
            let saved = config.json();
            ["terminal_hidden", "detail_sidebar_hidden"].map(|key| saved[key] == false)
        };

        press(&mut harness, Modifiers::COMMAND, Key::J);
        assert_eq!(shown(&config), [true, true], "{case:?}: not shown");
        step_until(&mut harness, "the terminal with the keyboard", |harness| {
            harness.ctx.memory(|memory| memory.has_focus(typing))
        });

        press(&mut harness, Modifiers::COMMAND, Key::B);
        assert_eq!(
            config.json()["history_sidebar_hidden"],
            true,
            "{case:?}: the branches are still there"
        );
        press(&mut harness, Modifiers::COMMAND, Key::J);
        assert_eq!(shown(&config), [false, true], "{case:?}: not hidden");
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
        (
            Modifiers::CTRL,
            Key::Space,
            "Ctrl + Space",
            Some("Ctrl + Space is taken: Go to the home screen."),
        ),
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
    press(&mut harness, Modifiers::CTRL, Key::Space);
    assert!(harness.state().settings_open, "went Home under a modal");
    press(&mut harness, NONE, Key::Escape);
    press(&mut harness, Modifiers::CTRL, Key::Space);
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
