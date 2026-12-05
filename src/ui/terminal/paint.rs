//! The terminal grid painted cell by cell, the cursor on top, and the
//! colors the shell asks for answered from the same palette.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{RenderableCursor, Term, color};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use eframe::egui::{self, Align2, Color32, Painter, Pos2, Rect, Stroke, Vec2};

use super::{Metrics, screen_cells};
use crate::ui::theme::Palette;

/// The strength alacritty gives a dim color it derives from a normal one
/// (`DIM_FACTOR` in its `display/color.rs`).
const DIM_FACTOR: f32 = 0.66;

/// The screen, its top-left cell at `origin`.
pub(super) fn paint<T: EventListener>(
    painter: &Painter,
    term: &Term<T>,
    origin: Pos2,
    metrics: &Metrics,
    palette: &Palette,
) {
    let content = term.renderable_content();
    let offset = content.display_offset;
    let cursor = content.cursor;
    let selection = content.selection;
    let colors = content.colors;
    // The grid has the strip's size, and the painter clips to the strip.
    for (point, indexed) in screen_cells(content.display_iter, offset) {
        let selected = selection
            .is_some_and(|range| range.contains_cell(&indexed, cursor.point, cursor.shape));
        let mut fg = resolve_color(indexed.fg, colors, palette);
        let mut bg = resolve_color(indexed.bg, colors, palette);
        if indexed.flags.contains(Flags::DIM) {
            fg = dim(fg);
        }
        if indexed.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        // Selected text takes the theme's text color: black and bright
        // black would vanish on the selection.
        if selected {
            bg = palette.selection;
            fg = palette.text;
        }
        let on_cursor = cursor.point == indexed.point && cursor.shape != CursorShape::Hidden;
        if on_cursor && cursor.shape == CursorShape::Block {
            std::mem::swap(&mut fg, &mut bg);
        }
        let wide = indexed.flags.contains(Flags::WIDE_CHAR);
        let cell = cell_rect(origin, metrics, point.column.0, point.line, wide);
        // The strip is already filled with the background.
        if bg != palette.background {
            painter.rect_filled(cell, 0.0, bg);
        }
        if !indexed.flags.contains(Flags::HIDDEN) {
            if indexed.c != ' ' {
                let mut text = String::new();
                text.push(indexed.c);
                if let Some(extra) = indexed.zerowidth() {
                    text.extend(extra);
                }
                painter.text(cell.min, Align2::LEFT_TOP, text, metrics.font.clone(), fg);
            }
            for line in text_lines(indexed.flags, cell) {
                painter.rect_filled(line, 0.0, fg);
            }
        }
        if on_cursor && cursor.shape != CursorShape::Block {
            paint_cursor(painter, cell, cursor, fg);
        }
    }
}

fn paint_cursor(painter: &Painter, cell: Rect, cursor: RenderableCursor, color: Color32) {
    let rect = match cursor.shape {
        CursorShape::Underline => {
            Rect::from_min_max(Pos2::new(cell.min.x, cell.max.y - 2.0), cell.max)
        }
        CursorShape::Beam => Rect::from_min_max(cell.min, Pos2::new(cell.min.x + 2.0, cell.max.y)),
        CursorShape::HollowBlock => {
            painter.rect_stroke(cell, 0.0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
            return;
        }
        CursorShape::Block | CursorShape::Hidden => return,
    };
    painter.rect_filled(rect, 0.0, color);
}

/// The lines SGR draws across a cell, one point thick: one under it for SGR 4
/// (its double, curly, dotted and dashed styles look the same here), and one
/// through its middle for SGR 9.
fn text_lines(flags: Flags, cell: Rect) -> impl Iterator<Item = Rect> {
    let under = flags
        .intersects(Flags::ALL_UNDERLINES)
        .then(|| Rect::from_min_max(Pos2::new(cell.min.x, cell.max.y - 1.0), cell.max));
    let through = flags.contains(Flags::STRIKEOUT).then(|| {
        let y = cell.center().y;
        Rect::from_x_y_ranges(cell.x_range(), y - 0.5..=y + 0.5)
    });
    under.into_iter().chain(through)
}

/// SGR 2: the color at alacritty's [`DIM_FACTOR`] of its strength.
fn dim(color: Color32) -> Color32 {
    let scale = |channel: u8| (f32::from(channel) * DIM_FACTOR) as u8;
    Color32::from_rgb(scale(color.r()), scale(color.g()), scale(color.b()))
}

fn cell_rect(origin: Pos2, metrics: &Metrics, col: usize, row: usize, wide: bool) -> Rect {
    let span = if wide { 2.0 } else { 1.0 };
    let min = Pos2::new(
        origin.x + col as f32 * metrics.cell_w,
        origin.y + row as f32 * metrics.cell_h,
    );
    Rect::from_min_size(min, Vec2::new(metrics.cell_w * span, metrics.cell_h))
}

/// What `color` paints with: the color the program set, else this widget's.
/// Text, bright text and the cursor are the palette's text; the ANSI colors
/// and the 256-color cube are [`ansi_color`], the dim ones at normal strength.
fn resolve_color(color: Color, colors: &color::Colors, palette: &Palette) -> Color32 {
    let index = match color {
        Color::Spec(rgb) => return Color32::from_rgb(rgb.r, rgb.g, rgb.b),
        Color::Indexed(index) => usize::from(index),
        Color::Named(named) => named as usize,
    };
    if let Some(rgb) = colors[index] {
        return Color32::from_rgb(rgb.r, rgb.g, rgb.b);
    }
    let dim = NamedColor::DimBlack as usize;
    match color {
        Color::Named(NamedColor::Background) => palette.background,
        Color::Named(NamedColor::DimForeground) => palette.text_muted,
        // Past the 256 colors: read as a color number, the cursor would be
        // green and the bright text yellow.
        Color::Named(
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor,
        ) => palette.text,
        Color::Named(_) if index >= dim => ansi_color((index - dim) as u8),
        // A color number: below 256.
        _ => ansi_color(index as u8),
    }
}

/// The answer to a color query (OSC 4, 10, 11, 12): the color the program set,
/// or else the one this widget paints.
pub(super) fn reported_color(colors: &color::Colors, index: usize, palette: &Palette) -> Rgb {
    let color = match u8::try_from(index) {
        Ok(ansi) => Color::Indexed(ansi),
        Err(_) if index == NamedColor::Background as usize => Color::Named(NamedColor::Background),
        Err(_) if index == NamedColor::Cursor as usize => Color::Named(NamedColor::Cursor),
        Err(_) => Color::Named(NamedColor::Foreground),
    };
    let painted = resolve_color(color, colors, palette);
    Rgb {
        r: painted.r(),
        g: painted.g(),
        b: painted.b(),
    }
}

/// The sixteen ANSI colors, the 6×6×6 cube and the gray ramp, as xterm
/// numbers them.
fn ansi_color(index: u8) -> Color32 {
    const ANSI: [[u8; 3]; 16] = [
        [0x1a, 0x1b, 0x26],
        [0xf7, 0x76, 0x8e],
        [0x9e, 0xce, 0x6a],
        [0xe0, 0xaf, 0x68],
        [0x7a, 0xa2, 0xf7],
        [0xbb, 0x9a, 0xf7],
        [0x7d, 0xcf, 0xff],
        [0xc0, 0xca, 0xf5],
        // Light enough for 4.5:1 on the background: zsh-autosuggestions
        // draws its suggestions in bright black.
        [0x73, 0x7c, 0xa8],
        [0xff, 0x9e, 0x64],
        [0x73, 0xda, 0xca],
        [0xfa, 0xba, 0x4a],
        [0x2a, 0xc3, 0xde],
        [0xc7, 0xa9, 0xff],
        [0xb4, 0xf9, 0xf8],
        [0xd5, 0xdb, 0xe6],
    ];
    if index < 16 {
        let [r, g, b] = ANSI[usize::from(index)];
        return Color32::from_rgb(r, g, b);
    }
    if index < 232 {
        let cube = index - 16;
        let level = |step: u8| {
            if step == 0 { 0 } else { 55 + step * 40 }
        };
        return Color32::from_rgb(level(cube / 36), level((cube / 6) % 6), level(cube % 6));
    }
    let gray = 8 + 10 * (index - 232);
    Color32::from_gray(gray)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::terminal::tests::grid_metrics;

    /// Colors the program did not set are this widget's. Programs such as vim
    /// ask for the background (OSC 11) to pick light or dark colors, so an
    /// unset color is answered with what is painted. Each of the sixteen ANSI
    /// colors is its own, so bright text stands out from normal text, and dim
    /// text (SGR 2) keeps two thirds of each channel, as in alacritty.
    #[test]
    fn unset_colors_paint_and_report_the_widgets_own() {
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let unset = color::Colors::default();
        for (color, expected) in [
            (Color::Named(NamedColor::Foreground), palette.text),
            (Color::Named(NamedColor::BrightForeground), palette.text),
            (Color::Named(NamedColor::Cursor), palette.text),
            (Color::Named(NamedColor::DimForeground), palette.text_muted),
            (Color::Named(NamedColor::Background), palette.background),
            (Color::Named(NamedColor::BrightWhite), ansi_color(15)),
            (Color::Named(NamedColor::DimWhite), ansi_color(7)),
            // The table, the corners of the 6x6x6 cube, one inner step on
            // each axis (xterm's #5f87af), and the ends of the gray ramp.
            (Color::Indexed(1), Color32::from_rgb(0xf7, 0x76, 0x8e)),
            (Color::Indexed(16), Color32::from_rgb(0, 0, 0)),
            (Color::Indexed(67), Color32::from_rgb(95, 135, 175)),
            (Color::Indexed(231), Color32::from_rgb(255, 255, 255)),
            (Color::Indexed(232), Color32::from_gray(8)),
            (Color::Indexed(255), Color32::from_gray(238)),
            (
                Color::Spec(Rgb { r: 1, g: 2, b: 3 }),
                Color32::from_rgb(1, 2, 3),
            ),
        ] {
            assert_eq!(
                resolve_color(color, &unset, &palette),
                expected,
                "{color:?}"
            );
        }
        let ansi: Vec<Color32> = (0..16).map(ansi_color).collect();
        for (index, color) in ansi.iter().enumerate() {
            assert!(!ansi[..index].contains(color), "ANSI {index} repeats");
        }
        let dimmed = dim(Color32::from_rgb(200, 100, 3));
        assert_eq!(dimmed, Color32::from_rgb(132, 66, 1));

        let rgb = |color: Color32| Rgb {
            r: color.r(),
            g: color.g(),
            b: color.b(),
        };
        let set = Rgb { r: 1, g: 2, b: 3 };
        let mut colors = color::Colors::default();
        colors[NamedColor::Cursor] = Some(set);
        colors[5] = Some(set);
        for (index, expected) in [
            (NamedColor::Foreground as usize, rgb(palette.text)),
            (NamedColor::Background as usize, rgb(palette.background)),
            (NamedColor::Cursor as usize, set),
            (1, rgb(ansi_color(1))),
            (5, set),
        ] {
            assert_eq!(
                reported_color(&colors, index, &palette),
                expected,
                "{index}"
            );
        }
    }

    /// (case, bytes, painted texts, painted rectangles). The cursor is hidden
    /// until a row shows it. Hidden text (SGR 8) paints nothing. Every
    /// underline and SGR 9 draw a line across each cell, a space too. A block
    /// cursor fills its cell and a bar draws its line; no other cell paints.
    #[test]
    fn paint_draws_the_text_and_the_lines_of_visible_cells() {
        use alacritty_terminal::vte::ansi::Processor;

        use crate::ui::terminal::{GridSize, term_config};

        #[rustfmt::skip]
        let cases: [(&str, &[u8], &[&str], usize); 10] = [
            ("hidden", b"\x1b[8msecret\x1b[0m visible", &["v", "i", "s", "i", "b", "l", "e"], 0),
            ("underlined", b"\x1b[4mab", &["a", "b"], 2),
            ("double underline", b"\x1b[4:2mab", &["a", "b"], 2),
            ("curly underline", b"\x1b[4:3mab", &["a", "b"], 2),
            ("struck", b"\x1b[9mab", &["a", "b"], 2),
            ("underlined and struck", b"\x1b[4;9mab", &["a", "b"], 4),
            ("underlined space", b"\x1b[4m a", &["a"], 2),
            ("hidden and underlined", b"\x1b[8;4mab", &[], 0),
            ("block cursor", b"ab\x1b[?25h", &["a", "b"], 1),
            ("bar cursor", b"ab\x1b[6 q\x1b[?25h", &["a", "b"], 1),
        ];
        let palette = crate::ui::theme::DEFAULT_THEME.palette;
        let metrics = grid_metrics(20, 2, 8.0, 16.0);
        for (case, bytes, texts, rects) in cases {
            let grid = GridSize {
                columns: 20,
                screen_lines: 2,
            };
            let listener = alacritty_terminal::event::VoidListener;
            let mut term = Term::new(term_config(), &grid, listener);
            <Processor>::new().advance(&mut term, &[b"\x1b[?25l", bytes].concat());
            let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
                paint(ui.painter(), &term, Pos2::ZERO, &metrics, &palette);
            });
            output.textures_delta.clear();
            let mut painted = Vec::new();
            let mut lines = 0_usize;
            for clipped in &output.shapes {
                match &clipped.shape {
                    egui::Shape::Text(text) => painted.push(text.galley.text()),
                    egui::Shape::Rect(_) => lines += 1,
                    _ => {}
                }
            }
            assert_eq!((painted.as_slice(), lines), (texts, rects), "{case}");
        }
    }

    /// (column, row, wide, cell) for 8x16 cells from (100, 50). A wide
    /// character takes two columns.
    #[test]
    fn cells_are_laid_out_from_the_origin() {
        let metrics = grid_metrics(80, 24, 8.0, 16.0);
        for (col, row, wide, [left, top, right]) in [
            (0, 0, false, [100.0, 50.0, 108.0]),
            (3, 2, false, [124.0, 82.0, 132.0]),
            (3, 2, true, [124.0, 82.0, 140.0]),
        ] {
            let cell = cell_rect(Pos2::new(100.0, 50.0), &metrics, col, row, wide);
            let expected = Rect::from_x_y_ranges(left..=right, top..=top + 16.0);
            assert_eq!(cell, expected, "{col},{row} wide {wide}");
        }
    }
}
