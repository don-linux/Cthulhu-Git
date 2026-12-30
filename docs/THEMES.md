# Themes

Map of the theme logic. Update this file when you change it.

## How it works

```text
settings.json "theme": "dark"
  -> theme::resolve(id)          unknown or missing id -> DEFAULT_THEME
  -> theme::apply(ctx, theme)    palette -> egui Visuals; theme stored in the egui context
  -> views: theme::current(ui.ctx()).palette.<role>
```

A theme is only data: a `Palette` of named color roles. `apply` is the only
code that touches `egui::Visuals`. Views do not pick theme colors with
`Color32` literals; `Color32::PLACEHOLDER`, `Color32::TRANSPARENT`, the white
tint of an avatar texture, the white or black of the Git and GitHub marks, the
white in the light of a lit branch (`branch_glow.wgsl`, which adds light and so
needs a dark background), the backdrop behind **View changes** and
the commit window, and the terminal's ANSI colors are the exceptions. The code
in a diff has the colors of a scheme that comes with `rustext-syntax`, dark or
light as the theme's `dark` says.

## Where things are

| File | Symbol | What it controls |
| ---- | ------ | ---------------- |
| `src/ui/theme/mod.rs` | `Palette` | The color roles every theme must fill in |
| `src/ui/theme/mod.rs` | `Theme` | `id` (saved in settings, never rename), `name`, `dark` (egui base style), `palette` |
| `src/ui/theme/mod.rs` | `THEMES` | Registry of every theme |
| `src/ui/theme/mod.rs` | `DEFAULT_THEME` | Used when settings have no theme or an unknown id |
| `src/ui/theme/mod.rs` | `by_id`, `resolve` | Id lookup, with fallback to the default |
| `src/ui/theme/mod.rs` | `apply` | Activates a theme; pins egui to the theme's dark/light base (ignores the OS preference); sets the text sizes, the same in every theme (`docs/FONTS.md`) |
| `src/ui/theme/mod.rs` | `visuals` | The palette-to-egui mapping (widgets, panels, selection, strokes), and letters drawn on whole pixels |
| `src/ui/theme/mod.rs` | `current` | The active theme, for views |
| `src/ui/branch_glow.rs`, `branch_glow.wgsl` | `Glow` | The light of a lit branch, in its `graph` color: how wide and strong it is, its pulse and its rings |
| `src/ui/theme/dark.rs` | `THEME` | The dark theme (the only one today) |
| `src/ui/mod.rs` | `CthulhuApp::new` | Applies the saved theme at startup |
| `src/ui/widgets.rs`, `home.rs`, `repo_view.rs`, `settings.rs`, `terminal.rs` | `theme::current(..).palette` | Where views read colors |
| `src/ui/history.rs`, `hover.rs`, `avatars.rs`, `changes.rs`, `commit.rs`, `diff_view.rs`, `terminal.rs` | `&Palette` | Read the palette their callers pass |

## Palette roles

| Role | Paints |
| ---- | ------ |
| `background` | Window and panels |
| `surface` | Cards, list rows, buttons at rest, top and bottom bars |
| `surface_hover` | Hovered buttons and rows |
| `surface_active` | Pressed buttons, open headers, the selected row of the Settings pages, the fonts and the changed files |
| `input_background` | Text fields, scroll wells |
| `border` | Card and widget outlines, separators |
| `text` | Main text |
| `text_muted` | Field labels, paths, hints, history column titles |
| `accent` | Primary button, hover and focus outlines, links |
| `on_accent` | Text on `accent` |
| `selection` | Selected text background, the selected history row |
| `hash` | Commit hashes |
| `graph` | Commit-graph lanes. Index 0 is the principal branch (`#3794FF` in the dark theme); the rest cycle when there are more lanes than colors. The same hues, faded over `background`, fill the branch-name labels, so a label reads the same on a selected row, and a translucent stroke of the same hue joins a label to its commit. Author initials (when there is no avatar) use one of these hues, chosen from the address |
| `warning` | Detached HEAD, a rejected GitHub token, the rate-limit pause on GitHub Auth, tag chips on a commit, and conflicts in the commit window |
| `error` | Error banners, and the error line on a Home card, in the sidebar, the commit card, the changes window and GitHub Auth |
| `diff_added` | Insertions in the commit hover's short stat, the changed words of an added line in a diff, the "new" beside a file in the commit window, and the "Connected as …" line on GitHub Auth |
| `diff_removed` | Deletions in the commit hover's short stat, the changed words of a removed line in a diff, and the "deleted" beside a file in the commit window |
| `diff_added_fill` | Background of an added line in a diff |
| `diff_removed_fill` | Background of a removed line in a diff |

## Add a theme

1. Copy `src/ui/theme/dark.rs` to `src/ui/theme/<name>.rs` and change `id`, `name`, `dark` and the colors.
2. Declare it in `src/ui/theme/mod.rs` (`mod <name>;`) and add `<name>::THEME` to `THEMES`.
3. Keep ids unique by hand. `cargo test` checks that an unknown id falls back to
   the default and that `apply` installs the palette.

To make it the default, point `DEFAULT_THEME` at it. To switch at run time
(future picker): `theme::apply(ctx, theme)`, then save `settings.theme =
Some(theme.id.to_owned())` (see `docs/SETTINGS.md`).

## Add a color role

1. Add the field to `Palette` with a doc comment saying what it paints.
2. Give it a value in every theme file.
3. Use it in `visuals` (if egui should use it) or in a view via `theme::current(..).palette`.
4. Add it to the table above.

## Rules

- No theme colors as `Color32` literals outside `src/ui/theme/` (the
  exceptions are listed above).
- Only `apply` / `visuals` modify `egui::Visuals`.
- A published theme `id` is never renamed: it is stored in users' settings.
