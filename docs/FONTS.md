# Fonts

Map of the bundled faces. Update this file when you change them.

Each face below is compiled into the binary from `assets/fonts/`. A character
none of them has, such as Chinese, Japanese or Arabic, is drawn with a font of
the operating system, which eframe looks up. A license file sits next to every
face and has to stay there: the licenses require the notice to travel with the
font. Linux packages install those notices under `/usr/share/doc/cthulhu-git/fonts/`
and again under `/usr/share/cthulhu-git/fonts/`, because some dpkg
configurations drop `/usr/share/doc` except `copyright`.

Having the letters is not enough for Arabic and Hebrew: their words can come
out in the wrong order. See [Right-to-left text](#right-to-left-text).

Emoji are drawn from Noto Color Emoji (`assets/fonts/noto-color-emoji/`,
SIL OFL 1.1). An emoji newer than that font may come from the system.

## How it works

```text
settings.json "ui_font": "inter"   (ids are trimmed and matched without regard to case)
  -> fonts::resolve_ui            unknown or missing id -> ubuntu-sans
  -> FontService::sync            egui proportional family

settings.json "terminal_font": null
  -> fonts::resolve_terminal      unknown or missing id -> openmono-nerd
                                  "builtin" -> built-in monospace
  -> FontService::sync            egui family "terminal", measured one pass later
```

The Appearance and Terminal pages each show the face in use on a button. It
opens the list of all of them in the middle of the window, each drawn in
itself, scrolled to the one in use. Choosing a face closes the list.

Hashes and diffs stay on the built-in monospace. Choosing Obel Mono for the
interface or the terminal does not change them. Choosing it for the terminal
does not change the interface, and the other way around.

egui treats strong text as a brighter color, not a heavier weight, so only
the Regular cut of each family is bundled.

## Size and sharpness

Text is 14 points and the small labels are 11; egui's own 13 and 9 are hard to
read on a screen at 100 %. The built-in monospace stays at 13, where its letters
are as tall as the interface's at 14. The history table is larger, 17 points in
both faces, and Settings has sizes of its own.

Each letter starts on a whole pixel. egui would place it on a quarter of one
(`subpixel_binning`): the gaps between letters come out more even, but at 100 %
the same letter is sharp in one place and blurred in the next. The price is a
gap up to half a pixel wider or narrower.

## Right-to-left text

egui does not lay out text that reads from right to left, such as Arabic and
Hebrew ([why that waits](UPGRADES-LOCKED.md#right-to-left-text)). It splits a
line wherever the face changes, and draws each piece in the direction of its
first letter.

- With most faces the letters come from a font of the system and the spaces
  from the bundled face. Each word reads correctly, and the first word is on
  the left.
- Cascadia Code NF has those letters itself, so the whole line is one piece. A
  line that starts in Arabic or Hebrew is drawn backwards as a whole, its
  Latin words and numbers included. After a Latin word, the Arabic or Hebrew
  letters run from left to right.
- Selecting and copying part of such a line can give other letters than the
  ones selected.
- The terminal draws one character per cell, from left to right, so Arabic
  letters are not joined there.

## Where things are

| File | Symbol | What it controls |
| ---- | ------ | ---------------- |
| `src/ui/fonts.rs` | `UI_FACES` | Interface catalog, in the order of its list |
| `src/ui/fonts.rs` | `TERMINAL_FACES` | Terminal catalog, in the order of its list |
| `src/ui/fonts.rs` | `DEFAULT_UI_ID` | Ubuntu Sans |
| `src/ui/fonts.rs` | `DEFAULT_TERMINAL_ID` | OpenMono Nerd |
| `src/ui/fonts.rs` | `BUILTIN_TERMINAL_ID` | `builtin`, the monospace shipped with egui: Hack |
| `src/ui/fonts.rs` | `FontService::sync` | Installs both choices with one `set_fonts` |
| `src/ui/theme/mod.rs` | `TEXT_SIZES`, `visuals` | Text sizes, and letters on whole pixels |
| `src/ui/history.rs` | `TEXT_SIZE` | Text size of the history table |
| `src/ui/settings.rs` | `INTERFACE`, on the Appearance page | Interface choice |
| `src/ui/settings.rs` | `TERMINAL`, on the Terminal page | Terminal choice. The page also has the live prompt preview while a repository is open |
| `src/ui/settings.rs` | `typeface`, `typeface_modal` | The button with the face in use, and the list it opens |
| `src/settings.rs` | `ui_font`, `terminal_font` | Saved ids |

## Interface

| Id | Name | File | License |
| -- | ---- | ---- | ------- |
| `ubuntu-sans` | Ubuntu Sans | `assets/fonts/ubuntu-sans/UbuntuSans-Regular.ttf` | Ubuntu Font Licence 1.0 |
| `cascadia-code-nf` | Cascadia Code NF | `assets/fonts/cascadia-code-nf/CascadiaCodeNF-Regular.ttf` | SIL OFL 1.1 |
| `ubuntu` | Ubuntu | `assets/fonts/ubuntu/Ubuntu-Regular.ttf` | Ubuntu Font Licence 1.0 |
| `ubuntu-mono` | Ubuntu Mono | `assets/fonts/ubuntu-mono/UbuntuMono-Regular.ttf` | Ubuntu Font Licence 1.0 |
| `ibm-plex-sans` | IBM Plex Sans | `assets/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf` | SIL OFL 1.1 |
| `obel-mono` | Obel Mono | `assets/fonts/obel-mono/ObelMono-Regular.ttf` | SIL OFL 1.1 |
| `aspekta` | Aspekta | `assets/fonts/aspekta/Aspekta-400.ttf` | SIL OFL 1.1 |
| `inter` | Inter | `assets/fonts/inter/Inter-Regular.ttf` | SIL OFL 1.1 |

`null` uses `ubuntu-sans`.

Cascadia Code NF is release 2407.24 of
[microsoft/cascadia-code](https://github.com/microsoft/cascadia-code), the
static Regular. It is the standard Cascadia Code plus the Nerd Fonts icons:
every character of the standard file has the same outline here, so that file
is not bundled too.

Ligatures are on. In Inter and Cascadia Code NF, `->` in a commit message is
drawn as an arrow; copying the text still gives `->`. The terminal lays out one
character per cell, so it has none.

## Terminal

| Id | Name | File | License |
| -- | ---- | ---- | ------- |
| `openmono-nerd` | OpenMono Nerd | `assets/fonts/openmono-nerd/OpenMonoNerd-Regular.ttf` | SIL OFL 1.1 |
| `meslo-lgs-nf` | Meslo LGS NF | `assets/fonts/meslo-lgs-nf/MesloLGS-NF-Regular.ttf` | Apache 2.0 |
| `obel-mono` | Obel Mono | same file as the interface face | SIL OFL 1.1 |
| `departure-mono` | Departure Mono | `assets/fonts/departure-mono/DepartureMono-Regular.otf` | SIL OFL 1.1 |

`null` uses `openmono-nerd`. `builtin` keeps the monospace shipped with egui,
which the list calls by its name, Hack. Departure Mono is drawn at 11 pt so its
pixels sit on the grid. OpenMono Nerd and Meslo LGS NF are the faces that
include prompt icons.

OpenMono Nerd is release 1.002 of
[anomalyco/openmono](https://github.com/anomalyco/openmono), the font of
<https://openmono.com>. It is OpenMono plus the Nerd Fonts icons, with every
character one cell wide; plain OpenMono draws the dash, the ellipsis and the
arrows wider than a terminal cell.

## Nerd Fonts icons

The icons come from several projects, each with its own license.
`assets/fonts/openmono-nerd/NERD-FONTS.md` lists them and `licenses/`, next to
it, has their texts. Cascadia Code NF has icons of those same sets, and its
release carries no notice for them: keep that folder while either face is
bundled.

## Add a face

1. Put the unmodified Regular file and its license text in a new directory
   under `assets/fonts/<id>/`. Do not rename the font inside the file. List
   the notices in both package sections of `Cargo.toml`.
2. Add a `Face` to `UI_FACES` or `TERMINAL_FACES` in `src/ui/fonts.rs`.
   The `id` is what settings store. A monospaced face that is already bundled
   may use that same id in the other catalog; share one `include_bytes!`.
3. Add a row to the table above.
