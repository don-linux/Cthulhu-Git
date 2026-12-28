# Icons

Map of the application icon and the interface icons. Update this file when
you change them.

## Application icon

Every icon comes from one file, [`assets/icon.svg`](../assets/icon.svg),
rendered with [resvg](https://github.com/linebender/resvg) at each size a
platform asks for, so nothing is scaled from a bitmap:

- **Window icon** (title bar and taskbar on Linux and Windows): `build.rs`
  renders a 256 px PNG that is embedded in the binary.
- **Windows `.exe`** (Explorer, Start menu, taskbar): `build.rs` builds an
  `.ico` with 16, 20, 24, 32, 40, 48, 64 and 256 px images and embeds it,
  together with the version information shown in the file's properties, with
  [`embed-resource`](https://crates.io/crates/embed-resource).
- **macOS** (Dock, Finder): CI renders
  [`assets/icon-macos.svg`](../assets/icon-macos.svg), which places the same
  drawing on Apple's icon grid, into `AppIcon.icns` inside the app bundle.
- **Linux** (application menus): CI renders PNGs from 16 to 512 px into the
  `hicolor` theme, used by the `.deb`, `.rpm`, AppImage and archive together
  with [`packaging/linux/cthulhu-git.desktop`](../packaging/linux/cthulhu-git.desktop).
  PNGs are used instead of the SVG because some desktops draw SVG icons
  without the filters the drawing relies on.

- **Startup animation** (`src/ui/intro.rs`): `build.rs` renders a 512 px PNG
  as well, and writes the shapes and colors of the figure to `logo_shapes.rs`,
  which `vello_cpu` draws as they grow. It finds them by the ids
  `cthulhu-git-mark`, `beard`, `eyes`, `brows` and `commits`, and the
  tentacles by their `limb` gradient. The build fails when one is missing, or
  when a tentacle does not have as many curves on one side as on the other.

To change the icon, edit `assets/icon.svg` and rebuild.

## Interface icons

The interface icons (`panel-left`, `house`, `folder`, `git-branch`, `info`, …)
are SVGs in [`assets/icons/`](../assets/icons), from the `normal` style of
[Rune Icons](https://github.com/Runeicons/runeicons). `git` and `github` are
the real marks, which Rune Icons distributes with its brand logos. Every file
is unmodified except `panel-right`: Rune Icons only has it with an arrow, and
the app's has none.

`build.rs` keeps the shape of each one, in white at 64 px, and the app tints it
with the theme's colors (`src/ui/icons.rs`). The two marks are the exception:
they are white on a dark theme and black on a light one, because GitHub does
not allow its mark in other colors (`Icon::color`).

[`ICON-LICENSES.md`](../assets/icons/ICON-LICENSES.md) says where the icons come
from and under which licenses. The binary embeds them, so every package carries
that file.

To add one, put the SVG in `assets/icons/`, then list it in `UI_ICONS` in
`build.rs` and in `Icon` in `src/ui/icons.rs`. One with several tones comes out
flat, since only its shape is kept. A brand mark also goes in `Icon::color` and
in `ICON-LICENSES.md`, with its own license.
