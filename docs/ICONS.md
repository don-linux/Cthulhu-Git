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

To change the icon, edit `assets/icon.svg` and rebuild.

## Interface icons

The interface icons (`panel-left`, `house`, `folder`, `git-branch`,
`git-commit-horizontal`, `github`,
`info`, `key-round`, …) are unmodified [Lucide](https://lucide.dev) SVGs in
[`assets/icons/`](../assets/icons), under the license in
[`assets/icons/LICENSE`](../assets/icons/LICENSE). `build.rs` renders them
white at 64 px and the app tints them with the theme's colors
(`src/ui/icons.rs`).

To add one, put the SVG in `assets/icons/`, then list it in `UI_ICONS` in
`build.rs` and in `Icon` in `src/ui/icons.rs`.
