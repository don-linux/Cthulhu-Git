# Settings

Map of the settings logic. Update this file when you change it.

## How it works

```text
startup   Settings::default_path() -> Settings::load_from(path)
          no home folder -> defaults, never saved, and the window says so
          missing file -> defaults; unreadable/invalid -> defaults, and nothing is saved
          that session, so the file is left as it is; Home and every Settings page
          say why on a line nothing clears (CthulhuApp::settings_unread)
decide    command-line folder > settings.last_repository > home screen
change    CthulhuApp::update_settings(change): update_at(path, change) -> adopt
          the change lands on the file as it is now, so what another window saved is kept,
          also when both save at once;
          this window adopts the result, avatars switch included
token     github_token_in_keyring -> GitHubAuth::load reads the keychain on a worker thread
columns   history_columns is read every frame; a divider release or Reset all column widths
          (Settings → History) saves it
shortcuts read every frame; only the ones changed in Settings → Shortcuts are saved, so
          Reset all shortcuts empties the list and a new default reaches everyone else
font      ui_font and terminal_font are ids of faces compiled into the app
          a missing or unknown ui_font uses Ubuntu Sans
          a missing or unknown terminal_font uses OpenMono Nerd
          terminal_font "builtin" keeps the monospace shipped with the app
          while a repository is open, the Terminal page shows the prompt block (up to 8 lines)
          of a 32-row preview shell started there; it ignores input and is not saved
          catalog and licenses: docs/FONTS.md
```

Saved right away on every change (no timer, no save-on-exit). The write is
atomic: a temp file next to `settings.json` is renamed over it
(`std::fs::rename` replaces the file on Linux, macOS and Windows).

`Settings::update_at` holds a lock of the operating system on the empty file
`settings.json.lock` from the read to the save, so two windows take turns.
The lock goes with the process that held it; the file stays. A window waits
up to 2 seconds for its turn, then reports that the change was not saved and
keeps it for the next save. Without a lock to take, on a disk that has none
or with something other than a plain file in its place, the save goes ahead.

## Where things are

| File | Symbol | What it controls |
| ---- | ------ | ---------------- |
| `src/settings.rs` | `Settings` | The saved fields (serde, `#[serde(default)]`) |
| `src/settings.rs` | `Settings::default_path` | Per-OS location (via `directories::ProjectDirs`) |
| `src/settings.rs` | `Settings::load_from` | Read + parse; dedupes and caps recents |
| `src/settings.rs` | `Settings::save_to` | Atomic write, one save at a time per process |
| `src/settings/update.rs` | `Settings::update_at` | Read, change and write as one step across processes |
| `src/settings.rs` | `write_atomically` | The temp-file-and-rename write (`{name}.{pid}.tmp`), shared with the avatar cache: a planted temp symlink is removed, the temp file is created with `create_new` and synced before the rename |
| `src/settings.rs` | `remember_repository`, `forget_last_repository`, `forget_recent` | Last and recent repositories. `forget_recent` is the × on a Home card; it also stops reopening that repository on launch |
| `src/settings.rs` | `set_ui_font` | Stores the sanitized interface face id (trimmed, hidden characters stripped, at most 128 bytes); a blank name or one with an interior newline clears it |
| `src/settings.rs` | `set_terminal_font` | The same for the terminal face id |
| `src/ui/settings.rs` | `show` | Settings sidebar and the Appearance, Terminal, History, Shortcuts, GitHub Auth and About pages |
| `src/ui/mod.rs` | `CthulhuApp::page_state` | Whether the list of typefaces is open, the shortcut being changed with the keys pressed for it, and a 32-row preview shell on the Terminal page, started in the open repository; the page draws its prompt block, up to 8 lines. That shell ignores pointer and keyboard. All of it is dropped when settings closes. Not saved |
| `src/ui/fonts.rs` | `FontService` | Registers the bundled interface and terminal faces |
| `src/ui/mod.rs` | `Action::SetUiFont` | Stores the interface face id and saves |
| `src/ui/mod.rs` | `Action::SetTerminalFont` | Stores the terminal face id and saves |
| `src/settings.rs` | `MAX_RECENT_REPOSITORIES` | Recent list size (10) |
| `src/settings.rs` | `SettingsError` | Read / parse / write errors shown to the user |
| `src/ui/mod.rs` | `CthulhuApp::new` | Loads settings, applies the theme, picks the startup screen |
| `src/ui/mod.rs` | `CthulhuApp::poll_opening`, `finish_open` | Remembers a repository on success; forgets `last_repository` only when the folder is gone or no longer holds a repository (`git::still_holds_a_repository`) |
| `src/ui/mod.rs` | `CthulhuApp::ui`, `Action::ToggleBranchesSidebar`, `Action::ToggleDetailSidebar` | Flips `history_sidebar_hidden` or `detail_sidebar_hidden` when the repository view asks |
| `src/ui/mod.rs` | `CthulhuApp::ui`, `Action::ToggleTerminal` | Flips `terminal_hidden` when the repository view asks. Showing the terminal also opens the right sidebar |
| `src/settings.rs` | `HistoryColumns`, `HistoryColumns::normalized` | Width of each history column, validated field by field |
| `src/ui/history.rs` | `show`, `header` | Dragging a column divider; releasing it or double-clicking it returns the new widths |
| `src/ui/mod.rs` | `Action::SetHistoryColumns` | Stores `history_columns` (normalized) and saves, only when it changed |
| `src/ui/shortcuts.rs` | `SHORTCUTS`, `Shortcut::keys` | Every shortcut with its id and default keys, and the keys in use for what is saved: none when it is disabled |
| `src/ui/mod.rs` | `Action::SetShortcut`, `Action::ResetShortcuts` | Stores the new keys of one shortcut, or removes them when they are the default ones; and removes all of them |
| `src/ui/mod.rs` | `Action::SetAuthorAvatars` | Stores `author_avatars`, switches the avatar service, saves |
| `src/ui/mod.rs` | `Action::SetStartupAnimation` | Stores `startup_animation` and saves. `CthulhuApp::new` reads it on the next launch |
| `src/ui/github_auth.rs` | `GitHubAuth`, `Change::InKeychain` | Reads, saves and removes the GitHub token in the system keychain on a worker thread; reports `InKeychain` so the app stores `github_token_in_keyring`. A failed save leaves the flag alone, so a token saved earlier is still read next launch |
| `src/ui/mod.rs` | `CthulhuApp::poll_github` | Applies `InKeychain`, saving even when this window's copy already agrees, since another window may have changed the file, and hands the token to the avatar service |
| `src/github/token.rs` | `Keychain::load`, `Keychain::save`, `Keychain::delete`, `SystemKeychain` | The keychain entry, on one worker thread. A stored value that is not a token is an error, not "nothing stored" |
| `src/settings.rs` | `lenient_columns`, `lenient_per_mille` | Per-field validation of `history_columns`; `180.0` reads as 180 |
| `src/ui/settings.rs` | `history_page`, `shortcuts_page`, `github_page` | The History, Shortcuts and GitHub Auth pages |
| `src/ui/settings.rs` | `shortcut_modal` | The dialog that reads the new keys of a shortcut and saves them |
| `src/ui/mod.rs` | `CthulhuApp::update_settings` | The only caller of `save_to`. Rereads the file, applies the change, saves and adopts the result |

## File location

| OS | Path |
| -- | ---- |
| Linux | `$XDG_CONFIG_HOME/cthulhu-git/settings.json` (default `~/.config/cthulhu-git/`) |
| macOS | `~/Library/Application Support/io.github.don-linux.cthulhu-git/settings.json` |
| Windows | `%APPDATA%\don-linux\cthulhu-git\config\settings.json` |

For manual tests on Linux, point `XDG_CONFIG_HOME` at a temp folder.

eframe keeps a second file, `app.ron`, with the window's position, size and
zoom, the sidebar widths and the rest of egui's memory. It is in
`$XDG_DATA_HOME/cthulhu-git/` (default `~/.local/share/cthulhu-git/`) on
Linux, `~/Library/Application Support/cthulhu-git/` on macOS and
`%APPDATA%\cthulhu-git\data\` on Windows. Deleting it while the app is
closed resets the zoom and the layout, and leaves `settings.json` alone.

```json
{
  "theme": null,
  "last_repository": "/home/me/src/rlyeh",
  "recent_repositories": ["/home/me/src/rlyeh", "/home/me/src/necronomicon"],
  "history_sidebar_hidden": false,
  "detail_sidebar_hidden": false,
  "terminal_hidden": true,
  "ui_font": null,
  "terminal_font": null,
  "history_columns": {
    "branch": 180,
    "graph": 140,
    "hash": 110,
    "message": 370,
    "author": 200
  },
  "shortcuts": {
    "open_settings": "Ctrl+Shift+E"
  },
  "author_avatars": true,
  "startup_animation": true,
  "github_token_in_keyring": false
}
```

## Fields

| Field | Meaning | Default |
| ----- | ------- | ------- |
| `theme` | Theme id (`docs/THEMES.md`); `null` or unknown means the default theme | `null` |
| `last_repository` | Repository root reopened on launch | `null` |
| `recent_repositories` | Repository roots, newest first, no duplicates, at most 10 | `[]` |
| `history_sidebar_hidden` | The branches sidebar is hidden (toggled with the left panel button in the top bar). The JSON name is historical: this flag used to hide the commit list, which is now the center of the window. Negated so a missing field shows the sidebar | `false` |
| `detail_sidebar_hidden` | The latest-commit sidebar on the right is hidden (toggled with the right panel button). Negated so a missing field shows the sidebar | `false` |
| `terminal_hidden` | The terminal strip at the bottom of the right sidebar is hidden (toggled with the terminal button in the bottom bar). A missing field keeps it hidden. Showing it also opens the right sidebar. Its height is not saved | `true` |
| `ui_font` | Interface typeface. `null`, blank, or an unknown id keeps Ubuntu Sans. An id from the bundled catalog (`docs/FONTS.md`), not a file path or a system family. A missing field keeps the default | `null` |
| `terminal_font` | Font drawn in the terminal. `null`, blank, or an unknown id keeps OpenMono Nerd. `builtin` keeps the monospace shipped with the app. Any other value is an id from the bundled catalog, not a file path. A name saved by an older version that scanned the system is unknown and falls back to OpenMono Nerd. A missing field keeps the default | `null` |
| `history_columns` | Width of each commit history column (Branch, Graph, Commit Hash, Commit Message, Author), in thousandths of the history panel, so it follows the window and the open sidebars. Each column is independent: no width is derived from another and the sum need not be 1000. A column never gets narrower than its own content needs, and one dragged down to its minimum is stored as 20, so it keeps its minimum on a wider window; when the columns add up to more than the panel, the history scrolls sideways. Each field outside `20..=1000`, or not a number, falls back to its own default; a value that is not an object keeps every default | `{ "branch": 180, "graph": 140, "hash": 110, "message": 370, "author": 200 }` |
| `shortcuts` | Keys of the shortcuts that were changed (Settings → Shortcuts), by id: `toggle_branches`, `toggle_commit_details`, `toggle_terminal`, `toggle_full_terminal`, `open_settings`, `go_home`, `open_folder`. Written as `Ctrl+Shift+E`, with `Cmd` and `Option` on macOS; the key comes last, by its English name (`Space`, `F5`, `Comma`). An empty text disables one. One that is missing, or whose keys cannot be a shortcut, keeps its default (`docs/UI.md`). With the same keys on two, the first of that list answers | `{}` |
| `author_avatars` | Download author pictures from GitHub and Gravatar (Settings → History). Off draws initials and sends nothing | `true` |
| `startup_animation` | The logo draws itself when the app opens (Settings → Appearance). Off goes straight to the repository or the home screen | `true` |
| `github_token_in_keyring` | A GitHub token was saved in the system keychain (Settings → GitHub Auth), so it is read at startup. The token itself is never written to this file. `false` means the keychain is never asked, so a user without a token never sees a keychain prompt | `false` |

A font field that is not a string counts as `null`, `recent_repositories: null`
as `[]`, and `history_columns` and `shortcuts` fall back as the table says;
keys that are not a string are dropped. Any other field of the wrong type makes
the file invalid: the app runs on the defaults, says so, and does not write the
file that session. Font ids are matched without regard to case.

Only repository roots are stored, never subfolders. Paths that are not valid
Unicode are not stored (JSON strings are UTF-8).

## GitHub token

Optional and read-only. It is stored with the `keyring` crate under the
service `io.github.don-linux.cthulhu-git` and the user `github.com`: Keychain
on macOS, Credential Manager on Windows, the Secret Service (GNOME Keyring,
KWallet) on Linux. When no keychain answers, the token is used for that
session only and the page says so. It is sent only to `api.github.com`.

When **Remove token** clears `github_token_in_keyring` in one window, the
other windows drop the token too: when the user comes back to them, when they
save a setting, and before **Verify** sends it. They read only that flag, not
the keychain. A token kept for one session stays in its window.

On Windows the entry is `github.com.io.github.don-linux.cthulhu-git`. The
uninstaller deletes it (`packaging/windows/cthulhu-git.iss`); an update keeps
it. `settings.json`, `app.ron` and the avatar cache
(`%LOCALAPPDATA%\don-linux\cthulhu-git\cache\avatars`) remain. If
`github_token_in_keyring` was `true`, the next launch finds no token, sets it
to `false` and says on the GitHub Auth page that the saved token is no longer
in the keychain.

## Avatar cache

Pictures are cached in the per-user cache folder (`directories::ProjectDirs`
`cache_dir()/avatars`, for example `~/.cache/cthulhu-git/avatars` on Linux),
one file per address named by the SHA-256 of the trimmed, lowercased
address: `.img` for a picture (kept 7 days) and `.miss` when none was found
(kept 1 day, and cleared when the token changes). Only PNG and JPEG are kept
as `.img`; any other format, GIF included, is a `.miss` and the row shows
initials. A wait for GitHub's rate limit, a server error or a dropped
connection is never written as a `.miss`, and neither is a miss the API could
not settle: outside a GitHub repository, in one it does not show (a private
one without a token), or for someone with no pushed commit to ask about.
Those are asked again in another repository, or once there is such a commit.
Deleting the folder is safe.

## Add a setting

1. Add the field to `Settings` in `src/settings.rs`, with a doc comment. Its
   type needs a `Default` (older files lack the field and must still load).
2. Read it where needed (usually `CthulhuApp::new` in `src/ui/mod.rs`).
3. Where it changes: `self.update_settings(|settings| settings.field = value)`.
4. Add a row to the round-trip and older-file tests in `src/settings.rs`.
5. Add it to the Fields table above.

## Rules

- Write only through `CthulhuApp::update_settings` / `Settings::save_to`.
- Never rename or retype a field without `#[serde(alias = "old_name")]` (or a
  migration): users would silently lose that value.
- Unknown fields are ignored, so a newer file still loads in an older version.
- Secrets are never fields. The GitHub token lives in the system keychain;
  this file only says whether to look there.
