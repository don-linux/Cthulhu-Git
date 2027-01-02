//! The keyboard shortcuts that work anywhere in the window. Settings →
//! Shortcuts lists [`SHORTCUTS`] and changes their keys; the settings file
//! holds, as text, only the ones changed there. What each one does, and when it
//! waits, is in `CthulhuApp::shortcut_action`.

use std::collections::BTreeMap;

use eframe::egui::{Context, Event, Key, KeyboardShortcut, ModifierNames, Modifiers};

const MAC: bool = cfg!(target_os = "macos");

/// What a shortcut asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    ToggleBranches,
    ToggleDetail,
    ToggleTerminal,
    ToggleFullTerminal,
    OpenSettings,
    Home,
    Browse,
}

pub struct Shortcut {
    command: Command,
    /// Its name in the settings file.
    pub id: &'static str,
    /// Its name in Settings.
    pub label: &'static str,
    default: KeyboardShortcut,
}

/// Every shortcut, in the order Settings lists them. With the same keys on
/// two, the first one answers: a file edited by hand can have that, or one
/// saved before a later version took those keys for a new shortcut.
pub static SHORTCUTS: [Shortcut; 7] = [
    Shortcut {
        command: Command::ToggleBranches,
        id: "toggle_branches",
        label: "Show or hide branches",
        default: keys(Modifiers::COMMAND, Key::B),
    },
    Shortcut {
        command: Command::ToggleDetail,
        id: "toggle_commit_details",
        label: "Show or hide commit details",
        default: keys(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::B),
    },
    Shortcut {
        command: Command::ToggleTerminal,
        id: "toggle_terminal",
        label: "Show or hide the terminal",
        default: keys(Modifiers::COMMAND, Key::J),
    },
    Shortcut {
        command: Command::ToggleFullTerminal,
        id: "toggle_full_terminal",
        label: "Swap the history for the terminal",
        default: keys(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::J),
    },
    Shortcut {
        command: Command::OpenSettings,
        id: "open_settings",
        label: "Open Settings",
        default: keys(Modifiers::COMMAND, Key::S),
    },
    Shortcut {
        command: Command::Home,
        id: "go_home",
        label: "Go to the home screen",
        default: home_keys(MAC),
    },
    Shortcut {
        command: Command::Browse,
        id: "open_folder",
        label: "Open a folder",
        default: keys(Modifiers::COMMAND, Key::O),
    },
];

/// macOS keeps Cmd+Space for Spotlight and Ctrl+Space to change the input
/// source, so there it is Cmd+Shift+H, which goes Home in Finder too.
const fn home_keys(mac: bool) -> KeyboardShortcut {
    if mac {
        keys(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::H)
    } else {
        keys(Modifiers::CTRL, Key::Space)
    }
}

/// `key` and the modifiers held with it, written one way, so that two of them
/// can be compared. Ctrl arrives as `ctrl` and `command`, and Cmd on macOS as
/// `mac_cmd` and `command`.
const fn keys(held: Modifiers, key: Key) -> KeyboardShortcut {
    let modifiers = Modifiers {
        alt: held.alt,
        shift: held.shift,
        ctrl: MAC && held.ctrl,
        mac_cmd: false,
        command: held.command || held.mac_cmd || (!MAC && held.ctrl),
    };
    KeyboardShortcut::new(modifiers, key)
}

/// Pressed as the new keys of a shortcut, leaves it without any.
pub const DISABLE: KeyboardShortcut = keys(Modifiers::NONE, Key::Backspace);

impl Shortcut {
    /// The saved keys, `None` when it is disabled, or the default ones when
    /// nothing usable is saved.
    pub fn keys(&self, saved: &BTreeMap<String, String>) -> Option<KeyboardShortcut> {
        let text = saved.get(self.id);
        if text.is_some_and(|text| text.trim().is_empty()) {
            return None;
        }
        let keys = text.and_then(|text| parse(text));
        let usable = keys.filter(|keys| unusable(*keys).is_none());
        Some(usable.unwrap_or(self.default))
    }

    /// What the settings file keeps for `keys`: nothing for the default ones,
    /// and an empty text for none.
    pub fn stored(&self, keys: Option<KeyboardShortcut>) -> Option<String> {
        (keys != Some(self.default))
            .then(|| keys.map_or_default(|keys| keys.format(&ModifierNames::NAMES, MAC)))
    }

    /// Why `keys` cannot be this shortcut.
    pub fn refusal(
        &self,
        keys: KeyboardShortcut,
        saved: &BTreeMap<String, String>,
    ) -> Option<String> {
        if let Some(why) = unusable(keys) {
            return Some(why.to_owned());
        }
        let taken = SHORTCUTS
            .iter()
            .find(|other| other.id != self.id && other.keys(saved) == Some(keys))?;
        Some(format!("{} is taken: {}.", shown(Some(keys)), taken.label))
    }
}

/// `keys` as Settings writes them, such as `Ctrl + Shift + B`.
pub fn shown(keys: Option<KeyboardShortcut>) -> String {
    let Some(keys) = keys else {
        return "Disabled".to_owned();
    };
    let names = ModifierNames {
        concat: " + ",
        ..ModifierNames::NAMES
    };
    keys.format(&names, MAC)
}

fn parse(text: &str) -> Option<KeyboardShortcut> {
    let mut names = text.rsplit('+').map(str::trim);
    let key = Key::from_name(names.next()?)?;
    let mut held = Modifiers::NONE;
    for name in names {
        held |= match name.to_ascii_lowercase().as_str() {
            "ctrl" => Modifiers::CTRL,
            "shift" => Modifiers::SHIFT,
            "alt" | "option" => Modifiers::ALT,
            "cmd" => Modifiers::COMMAND,
            _ => return None,
        };
    }
    Some(keys(held, key))
}

/// Why `keys` cannot be a shortcut at all. The rest is up to the user, who may
/// want the keys of the zoom or of the shell for something else.
fn unusable(keys: KeyboardShortcut) -> Option<&'static str> {
    let KeyboardShortcut {
        modifiers,
        logical_key,
    } = keys;
    if types(modifiers) && !(Key::F1..=Key::F35).contains(&logical_key) {
        return Some(if MAC {
            "Hold Cmd, Ctrl or Option with it, or use a function key."
        } else {
            "Hold Ctrl or Alt with it, or use a function key."
        });
    }
    // egui turns them into events of their own, so they never arrive as keys.
    if modifiers.command_only() && matches!(logical_key, Key::C | Key::X | Key::V) {
        return Some("These keys copy, cut and paste.");
    }
    None
}

/// Whether a key held with `modifiers` still types, or moves the focus.
fn types(modifiers: Modifiers) -> bool {
    !(modifiers.command || modifiers.ctrl || modifiers.alt)
}

/// Takes the shortcuts pressed in this frame out of its input, so neither a
/// field nor the shell gets them too. A key held down asks once.
pub fn take(ctx: &Context, saved: &BTreeMap<String, String>) -> Vec<Command> {
    let mut asked = Vec::new();
    let mut taken = false;
    ctx.input_mut(|input| {
        // With Alt, egui puts the key's text right after it.
        let mut its_text = false;
        input.events.retain(|event| {
            let after_shortcut = std::mem::take(&mut its_text);
            match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    let pressed = keys(*modifiers, *key);
                    let found = SHORTCUTS
                        .iter()
                        .find(|shortcut| shortcut.keys(saved) == Some(pressed));
                    let Some(shortcut) = found else {
                        return true;
                    };
                    if !repeat {
                        asked.push(shortcut.command);
                    }
                    its_text = true;
                    taken = true;
                    false
                }
                Event::Text(_) => !after_shortcut,
                _ => true,
            }
        });
    });
    // egui draws again after an event, but not after one it no longer sees.
    if taken {
        ctx.request_repaint();
    }
    asked
}

/// Takes the keys pressed in this frame, for the shortcut being changed, and
/// returns the last ones. Those that work the dialog stay: Escape, Enter, Space
/// and Tab, which cannot be a shortcut without Ctrl or Alt.
pub fn capture(ctx: &Context) -> Option<KeyboardShortcut> {
    let mut last = None;
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let pressed = match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !is_modifier(*key) => keys(*modifiers, *key),
                Event::Copy => keys(Modifiers::COMMAND, Key::C),
                Event::Cut => keys(Modifiers::COMMAND, Key::X),
                Event::Paste(_) | Event::PasteImage(_) => keys(Modifiers::COMMAND, Key::V),
                _ => return true,
            };
            let works_the_dialog = matches!(
                pressed.logical_key,
                Key::Escape | Key::Enter | Key::Space | Key::Tab
            );
            if works_the_dialog && types(pressed.modifiers) {
                return true;
            }
            last = Some(pressed);
            false
        });
    });
    if last.is_some() {
        ctx.request_repaint();
    }
    last
}

/// A key that is only held for another one, or that changes what the next ones
/// type.
fn is_modifier(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
            | Key::CapsLock
            | Key::NumLock
            | Key::ScrollLock
            | Key::Fn
    )
}

#[cfg(test)]
mod tests {
    use eframe::egui::RawInput;

    use super::*;

    fn saved(id: &str, text: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(id.to_owned(), text.to_owned())])
    }

    /// A file edited by hand, or by a later version, only disables a shortcut
    /// on purpose, and never gives it keys that take what the user types.
    #[test]
    fn saved_keys_are_used_only_when_they_can_be_a_shortcut() {
        let [branches, ..] = &SHORTCUTS;
        let ctrl = Modifiers::CTRL;
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;
        let default = Some(branches.default);
        // (saved, the keys in use)
        let cases = [
            ("Ctrl+Shift+E", Some(keys(ctrl_shift, Key::E))),
            ("Shift+Ctrl+E", Some(keys(ctrl_shift, Key::E))),
            (" ctrl + e ", Some(keys(ctrl, Key::E))),
            ("F5", Some(keys(Modifiers::NONE, Key::F5))),
            ("", None),
            (" ", None),
            ("Ctrl", default),
            ("Ctrl+", default),
            ("Ctrl+Nope", default),
            ("Hyper+E", default),
            ("E", default),
            ("Shift+E", default),
            ("Cmd+C", default),
        ];
        for case @ (text, expected) in cases {
            assert_eq!(
                branches.keys(&saved(branches.id, text)),
                expected,
                "{case:?}"
            );
        }
    }

    /// Keys that macOS takes for itself never reach the window.
    #[test]
    fn no_default_on_macos_is_one_the_system_keeps() {
        let command = Modifiers::COMMAND;
        // (case, the keys macOS keeps)
        let kept = [
            ("Spotlight", keys(command, Key::Space)),
            (
                "the previous input source",
                keys(Modifiers::CTRL, Key::Space),
            ),
            ("hide the app", keys(command, Key::H)),
            ("minimize", keys(command, Key::M)),
            ("quit", keys(command, Key::Q)),
            ("close the window", keys(command, Key::W)),
        ];
        let defaults = SHORTCUTS.iter().map(|shortcut| match shortcut.command {
            Command::Home => home_keys(true),
            _ => shortcut.default,
        });
        for default in defaults {
            for (case, system) in kept {
                assert_ne!(default, system, "{case:?}");
            }
        }
        assert_eq!(home_keys(false), keys(Modifiers::CTRL, Key::Space));
    }

    /// Whatever Settings accepts is there again on the next launch.
    #[test]
    fn every_shortcut_that_can_be_chosen_is_read_back() {
        let [branches, ..] = &SHORTCUTS;
        let (alt, ctrl, shift) = (Modifiers::ALT, Modifiers::CTRL, Modifiers::SHIFT);
        let mut choices = vec![None];
        for held in [alt, ctrl, Modifiers::COMMAND, ctrl | alt | shift] {
            let pressed = Key::ALL.iter().map(|key| keys(held, *key));
            choices.extend(pressed.filter(|keys| unusable(*keys).is_none()).map(Some));
        }
        for chosen in choices {
            let file = branches
                .stored(chosen)
                .map_or_default(|text| saved(branches.id, &text));
            assert_eq!(branches.keys(&file), chosen, "{file:?}");
        }
    }

    /// Only the shortcut leaves the input, with the text its key would type,
    /// and one held down is asked for once.
    #[test]
    fn a_shortcut_is_taken_out_of_the_input() {
        let press = |modifiers, key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let text = |text: &str| Event::Text(text.to_owned());
        let command = Modifiers::COMMAND;
        let shift = command | Modifiers::SHIFT;
        let details = Command::ToggleDetail;
        // (case, the events of each frame, what is asked for, events left)
        let cases = [
            (
                "with Shift, another one",
                vec![vec![press(shift, Key::B)]],
                vec![details],
                0,
            ),
            (
                "held down",
                vec![vec![press(shift, Key::B)]; 3],
                vec![details],
                0,
            ),
            (
                "with Alt, and typing right after it",
                vec![vec![press(Modifiers::ALT, Key::H), text("h"), text("i")]],
                vec![Command::Home],
                1,
            ),
            (
                "with Alt too, not one",
                vec![vec![press(command | Modifiers::ALT, Key::B)]],
                vec![],
                1,
            ),
            (
                "the default keys of one that was changed",
                vec![vec![press(
                    home_keys(MAC).modifiers,
                    home_keys(MAC).logical_key,
                )]],
                vec![],
                1,
            ),
            (
                "a disabled one",
                vec![vec![press(command, Key::J)]],
                vec![],
                1,
            ),
        ];
        let mut changed = saved("go_home", "Alt+H");
        changed.extend(saved("toggle_terminal", ""));
        for (case, frames, expected, left) in cases {
            let ctx = Context::default();
            let mut asked = Vec::new();
            let mut remaining = 0;
            for events in frames {
                ctx.begin_pass(RawInput {
                    events,
                    ..RawInput::default()
                });
                asked.extend(take(&ctx, &changed));
                remaining += ctx.input(|input| input.events.len());
                ctx.end_pass().drop_without_applying_deltas();
            }
            assert_eq!(asked, expected, "{case:?}");
            assert_eq!(remaining, left, "{case:?}: events left");
        }
    }
}
