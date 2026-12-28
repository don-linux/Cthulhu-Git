//! Color themes. A theme is only data (a [`Palette`]); [`apply`] is the one
//! place that turns it into egui visuals. The map for changing this module
//! is `docs/THEMES.md`.

mod dark;

use eframe::egui::{self, Color32, Context, Id, Stroke, TextStyle, Visuals};

/// How many distinct lane colors a theme provides. Extra lanes cycle through them.
/// This is the git layer's count, so the palette and the assignment cannot diverge.
pub const GRAPH_LANE_COUNT: usize = cthulhu_git::git::LANE_COLORS;

/// Semantic colors. Views ask for a role (`text_muted`, `hash`), never for a
/// literal color, so a new theme only has to fill in this struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Window and panel background.
    pub background: Color32,
    /// Cards, list rows, buttons at rest.
    pub surface: Color32,
    /// Hovered buttons and list rows.
    pub surface_hover: Color32,
    /// Pressed buttons, open menus and headers.
    pub surface_active: Color32,
    /// Text fields and scroll-area wells, darker (or lighter) than `surface`.
    pub input_background: Color32,
    /// Card outlines, separators, widget borders.
    pub border: Color32,
    pub text: Color32,
    /// Secondary text: field labels, paths, hints.
    pub text_muted: Color32,
    /// Primary buttons, focus rings, links.
    pub accent: Color32,
    /// Text drawn on top of `accent`.
    pub on_accent: Color32,
    /// Background of selected text, the terminal's selection and the chosen
    /// history row.
    pub selection: Color32,
    /// Commit hashes.
    pub hash: Color32,
    /// Commit-graph lanes. Index 0 is the principal branch. [`Palette::graph_color`]
    /// cycles the rest when a graph has more lanes than colors.
    pub graph: [Color32; GRAPH_LANE_COUNT],
    /// Detached HEAD and other cautions.
    pub warning: Color32,
    pub error: Color32,
    /// Insertions in a commit's short stat, and the `+` on an added diff line.
    pub diff_added: Color32,
    /// Deletions in a commit's short stat, and the `-` on a removed diff line.
    pub diff_removed: Color32,
    /// Background of an added line in the commit diff.
    pub diff_added_fill: Color32,
    /// Background of a removed line in the commit diff.
    pub diff_removed_fill: Color32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Theme {
    /// Stable key stored in `settings.json`; never rename a published id.
    pub id: &'static str,
    /// Human-readable name for a future theme picker.
    pub name: &'static str,
    /// Selects egui's dark or light base style under the palette.
    pub dark: bool,
    pub palette: Palette,
}

/// Every theme the app knows. Add new themes here.
pub const THEMES: &[Theme] = &[dark::THEME];

pub const DEFAULT_THEME: &Theme = &dark::THEME;

pub fn by_id(id: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|theme| theme.id == id)
}

/// The theme saved in the settings, or the default when none or unknown.
pub fn resolve(id: Option<&str>) -> &'static Theme {
    id.and_then(by_id).unwrap_or(DEFAULT_THEME)
}

/// The text styles that differ from egui's, in points. Its 13 for text and 9
/// for the small one are hard to read at 100 %. Monospace stays at 13, where
/// its letters are as tall as the interface's at 14.
const TEXT_SIZES: [(TextStyle, f32); 3] = [
    (TextStyle::Small, 11.0),
    (TextStyle::Body, 14.0),
    (TextStyle::Button, 14.0),
];

fn storage_id() -> Id {
    Id::unique("cthulhu-git-theme")
}

/// Makes `theme` the active one. The OS light/dark preference is ignored:
/// the theme decides.
pub fn apply(ctx: &Context, theme: &'static Theme) {
    let base = if theme.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(base);
    ctx.set_visuals_of(base, visuals(theme));
    // egui would hide a tooltip until the pointer's velocity is exactly zero,
    // and a hand resting on the mouse still moves it a little.
    ctx.global_style_mut(|style| {
        style.interaction.show_tooltips_only_when_still = false;
        for (text, size) in TEXT_SIZES {
            if let Some(font) = style.text_styles.get_mut(&text) {
                font.size = size;
            }
        }
    });
    ctx.data_mut(|data| data.insert_temp(storage_id(), theme));
}

/// The theme set by the last [`apply`].
pub fn current(ctx: &Context) -> &'static Theme {
    ctx.data(|data| data.get_temp::<&'static Theme>(storage_id()))
        .unwrap_or(DEFAULT_THEME)
}

/// An opaque `color` made translucent.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn visuals(theme: &Theme) -> Visuals {
    let palette = &theme.palette;
    let mut visuals = if theme.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    let text = Stroke::new(1.0, palette.text);
    let widgets = &mut visuals.widgets;

    widgets.noninteractive.bg_fill = palette.background;
    widgets.noninteractive.weak_bg_fill = palette.surface;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.noninteractive.fg_stroke = text;

    widgets.inactive.bg_fill = palette.surface;
    widgets.inactive.weak_bg_fill = palette.surface;
    widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.inactive.fg_stroke = text;

    widgets.hovered.bg_fill = palette.surface_hover;
    widgets.hovered.weak_bg_fill = palette.surface_hover;
    widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    widgets.hovered.fg_stroke = text;

    widgets.active.bg_fill = palette.surface_active;
    widgets.active.weak_bg_fill = palette.surface_active;
    widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    widgets.active.fg_stroke = text;

    widgets.open.bg_fill = palette.surface_active;
    widgets.open.weak_bg_fill = palette.surface_active;
    widgets.open.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.open.fg_stroke = text;

    visuals.selection.bg_fill = palette.selection;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);

    visuals.override_text_color = None;
    visuals.weak_text_color = Some(palette.text_muted);
    visuals.hyperlink_color = palette.accent;
    visuals.faint_bg_color = palette.surface;
    visuals.extreme_bg_color = palette.input_background;
    visuals.text_edit_bg_color = Some(palette.input_background);
    visuals.code_bg_color = palette.surface;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.error;

    // egui would draw each letter at one of four fractions of a pixel, for more
    // even gaps. At 100 % that blurs a stem in one place and not in the next.
    visuals.text_options.subpixel_binning = false;

    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.surface;
    visuals.window_stroke = Stroke::new(1.0, palette.border);

    visuals
}

impl Palette {
    /// Lane color `index`, cycling when a graph has more lanes than colors.
    pub fn graph_color(self, index: usize) -> Color32 {
        self.graph[index % GRAPH_LANE_COUNT]
    }

    /// Faded lane color drawn behind a branch name, over `background`. The
    /// checked-out branch is a shade stronger: any more and the lane-colored
    /// name on it falls below 4.5:1 for some lanes.
    pub fn graph_chip(self, index: usize, current: bool) -> Color32 {
        with_alpha(self.graph_color(index), if current { 52 } else { 48 })
    }

    /// Translucent lane color for the stroke that joins a branch label to its commit.
    pub fn graph_connector(self, index: usize) -> Color32 {
        with_alpha(self.graph_color(index), 160)
    }

    /// Faded `warning` fill behind a tag name.
    pub fn tag_chip(self) -> Color32 {
        with_alpha(self.warning, 48)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_or_missing_id_falls_back_to_default() {
        assert_eq!(resolve(None), DEFAULT_THEME);
        assert_eq!(resolve(Some("no-such-theme")), DEFAULT_THEME);
    }

    /// The theme decides, not the system's light or dark preference.
    #[test]
    fn apply_sets_visuals_and_current() {
        let ctx = Context::default();
        let theme = DEFAULT_THEME;
        let input = egui::RawInput {
            system_theme: Some(egui::Theme::Light),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| apply(ui.ctx(), theme))
            .textures_delta
            .clear();
        assert_eq!(current(&ctx), theme);
        let style = ctx.global_style();
        assert_eq!(style.visuals.dark_mode, theme.dark);
        assert_eq!(style.visuals.panel_fill, theme.palette.background);
        assert_eq!(style.visuals.error_fg_color, theme.palette.error);
    }

    /// Two copies of a letter that differ look like a blurry one and a sharp one.
    #[test]
    fn every_copy_of_a_letter_is_drawn_alike() {
        let ctx = Context::default();
        // The options of a pass are those set in the one before.
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                apply(ui.ctx(), DEFAULT_THEME);
            })
            .textures_delta
            .clear();
        }
        for (style, font) in &ctx.global_style().text_styles {
            let galley = ctx.fonts_mut(|fonts| {
                fonts.layout_no_wrap("illicit filling".into(), font.clone(), Color32::WHITE)
            });
            let drawn: std::collections::BTreeSet<_> = galley.rows[0]
                .glyphs
                .iter()
                .filter(|glyph| glyph.chr == 'l')
                .map(|glyph| glyph.uv_rect.min)
                .collect();
            assert_eq!(drawn.len(), 1, "{style:?}: the l of {font:?}");
        }
    }
}
