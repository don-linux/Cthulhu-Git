# Fonts

Map of the bundled faces. Update this file when you change them.

Each face below is compiled into the binary from `assets/fonts/`, and so are
egui's own fonts (see the last table). A license file sits next to every face
and has to stay there: the licenses require the notice to travel with the
font.

The operating system's fonts are used only for a character no bundled face
has, such as Chinese, Japanese or Korean text. eframe looks them up through
its default `system_fonts` feature. egui's monochrome emoji fonts sit at the
end of every chain, so most emoji look the same on every system. An emoji
newer than those fonts, such as 🧪, 🩹 or 🏗, comes from the system's emoji
font instead: in color when that font is, such as Noto Color Emoji on most
Linux desktops, and as a box on a system with no emoji font.

## How it works

```text
settings.json "ui_font": "inter"
  -> fonts::resolve_ui            unknown or missing id -> ubuntu
  -> FontService::sync            egui proportional family

settings.json "terminal_font": null
  -> fonts::resolve_terminal      unknown or missing id -> meslo-lgs-nf
                                  "builtin" -> built-in monospace
  -> FontService::sync            egui family "terminal", measured once egui has it
```

Hashes and diffs stay on the built-in monospace. Choosing Obel Mono for the
interface or the terminal does not change them. Choosing it for the terminal
does not change the interface, and the other way around.

egui treats strong text as a brighter color, not a heavier weight, so only
the Regular cut of each family is bundled.

## Where things are

| File | Symbol | What it controls |
| ---- | ------ | ---------------- |
| `src/ui/fonts.rs` | `UI_FACES` | Interface catalog, in page order |
| `src/ui/fonts.rs` | `TERMINAL_FACES` | Terminal catalog, in page order |
| `src/ui/fonts.rs` | `DEFAULT_UI_ID` | Ubuntu |
| `src/ui/fonts.rs` | `DEFAULT_TERMINAL_ID` | Meslo LGS NF |
| `src/ui/fonts.rs` | `BUILTIN_TERMINAL_ID` | `builtin`, the monospace shipped with egui |
| `src/ui/fonts.rs` | `FontService::sync` | Installs both choices with one `set_fonts`, only when either changed |
| `src/ui/fonts.rs` | `terminal_font_id`, `preview_font` | Read the faces egui has loaded, so the terminal grid and the specimens never draw a family that is not there yet |
| `src/ui/settings.rs` | Appearance page | Interface choice |
| `src/ui/settings.rs` | Terminal page | Terminal choice, plus a preview of the shell prompt in that face |
| `src/settings.rs` | `ui_font`, `terminal_font` | Saved ids |

## Interface

| Id | Name | File | License |
| -- | ---- | ---- | ------- |
| `ubuntu` | Ubuntu | `assets/fonts/ubuntu/Ubuntu-Regular.ttf` | Ubuntu Font Licence 1.0 |
| `ubuntu-mono` | Ubuntu Mono | `assets/fonts/ubuntu-mono/UbuntuMono-Regular.ttf` | Ubuntu Font Licence 1.0 |
| `ubuntu-sans` | Ubuntu Sans | `assets/fonts/ubuntu-sans/UbuntuSans-Regular.ttf` | Ubuntu Font Licence 1.0 |
| `ibm-plex-sans` | IBM Plex Sans | `assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf` | SIL OFL 1.1 |
| `obel-mono` | Obel Mono | `assets/fonts/obel-mono/ObelMono-Regular.ttf` | SIL OFL 1.1 |
| `aspekta` | Aspekta | `assets/fonts/aspekta/Aspekta-400.ttf` | SIL OFL 1.1 |
| `inter` | Inter | `assets/fonts/inter/Inter-Regular.ttf` | SIL OFL 1.1 |

`null` uses `ubuntu`.

## Terminal

| Id | Name | File | License |
| -- | ---- | ---- | ------- |
| `meslo-lgs-nf` | Meslo LGS NF | `assets/fonts/meslo-lgs-nf/MesloLGS-NF-Regular.ttf` | Apache 2.0 |
| `obel-mono` | Obel Mono | same file as the interface face | SIL OFL 1.1 |
| `departure-mono` | Departure Mono | `assets/fonts/departure-mono/DepartureMono-Regular.otf` | SIL OFL 1.1 |

`null` uses `meslo-lgs-nf`. `builtin` keeps the monospace shipped with the
app. Departure Mono is drawn at 11 pt so its pixels sit on the grid. Meslo
LGS NF is the face that includes prompt icons.

## Faces egui ships

egui's default fonts (crate `epaint_default_fonts`) are compiled in as well.
eframe enables `default_fonts`; the emoji fonts need egui's
`monochrome_emoji_fonts` feature, which eframe does not forward, so
`Cargo.toml` turns it on with a direct `egui` dependency. Their license texts
are copied unchanged into `assets/fonts/egui/`; update them when egui is
upgraded.

| Face | Used for | License file |
| ---- | -------- | ------------ |
| Hack | hashes, diffs, the `builtin` terminal face | `Hack-Regular.txt` (MIT, Bitstream Vera) |
| Noto Emoji | emoji fallback | `OFL.txt` (SIL OFL 1.1) |
| emoji-icon-font | symbol fallback | `emoji-icon-font-mit-license.txt` (MIT) |
| egui-icons | the logos in `egui::special_emojis`, a subset of emoji-icon-font | `emoji-icon-font-mit-license.txt` (MIT) |
| Ubuntu Light | fallback after Hack for symbols such as `√` | `UFL.txt` (Ubuntu Font Licence 1.0) |

The interface icons in `assets/icons/` (Lucide, ISC; some derived from
Feather, MIT) are compiled in too; `assets/icons/LICENSE` ships beside the
font notices.

## Add a face

1. Put the unmodified Regular file and its license text in a new directory
   under `assets/fonts/<id>/`. Do not rename the font inside the file. Name
   the license text `*.txt`: every package ships `assets/fonts/*/*.txt`, the
   deb and rpm through `Cargo.toml`, the others through
   `packaging/stage-notices.sh`.
2. Add a `Face` to `UI_FACES` or `TERMINAL_FACES` in `src/ui/fonts.rs`.
   The `id` is what settings store. A monospaced face that is already bundled
   may use that same id in the other catalog; share one `include_bytes!`.
3. Add a row to the table above.
