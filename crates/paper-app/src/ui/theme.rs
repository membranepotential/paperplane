//! Every colour, size and spacing of the interface (D18), and the one place
//! that applies them to egui. No other file holds a colour or a size.

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Theme,
    Vec2, Visuals,
};

// Colours of D18. The 3D view uses `VALLEY`, `MOUNTAIN` and `MARKER` too,
// through `scene_colour`, so drawing and sheet agree.

/// Panel background: pale green-white graph paper.
pub const PAPER: Color32 = Color32::from_rgb(0xED, 0xF1, 0xE7);
/// Grid lines in the drawings, panel separators.
pub const GRID: Color32 = Color32::from_rgb(0xC9, 0xD6, 0xC2);
/// Text, icons, filled primary buttons.
pub const INK: Color32 = Color32::from_rgb(0x1F, 0x2A, 0x2E);
/// Secondary text, guide creases, earlier flights, disabled controls.
pub const PENCIL: Color32 = Color32::from_rgb(0x5E, 0x6A, 0x6B);
/// Valley folds; also sliders and links.
pub const VALLEY: Color32 = Color32::from_rgb(0x2B, 0x6C, 0xB0);
/// Mountain folds; also errors.
pub const MOUNTAIN: Color32 = Color32::from_rgb(0xB2, 0x3A, 0x27);
/// Highlighter yellow: the snap target, the selected step, keyboard focus.
/// A fill behind ink, never a text colour.
pub const MARKER: Color32 = Color32::from_rgb(0xF2, 0xD6, 0x4B);

/// Ink a little lighter: a filled button under the pointer.
pub const INK_HOVER: Color32 = Color32::from_rgb(0x36, 0x45, 0x4A);
/// The soft shadow panels cast onto the scene: ink, mostly transparent.
pub const SHADOW: Color32 = Color32::from_rgba_unmultiplied_const(0x1F, 0x2A, 0x2E, 0x40);
/// Behind the canvas before the first frame, and the page of the web build
/// (`index.html` repeats it). The scene's timber is close to it.
pub const BACKDROP: Color32 = Color32::from_rgb(0x3A, 0x31, 0x29);
/// Minor grid lines are drawn at this fraction of `GRID`'s opacity.
pub const GRID_MINOR_OPACITY: f32 = 0.45;

// Type (D18). Sizes in points.

pub const TEXT_BODY: f32 = 13.0;
pub const TEXT_SMALL: f32 = 11.0;
pub const TEXT_TITLE: f32 = 16.0;
/// The result of a flight.
pub const TEXT_RESULT: f32 = 28.0;

/// B612 Bold, for panel titles and the current step.
pub fn bold() -> FontFamily {
    FontFamily::Name(BOLD_FAMILY.into())
}

/// Text style of a flight result: large B612 Mono.
pub fn result_style() -> TextStyle {
    TextStyle::Name(RESULT_STYLE.into())
}

const BOLD_FAMILY: &str = "B612 Bold";
const RESULT_STYLE: &str = "result";
const REGULAR_FILE: &str = "B612-Regular";
const BOLD_FILE: &str = "B612-Bold";
const MONO_FILE: &str = "B612Mono-Regular";

// Spacing on a 4-point grid.

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;

/// Square corners with a hint of cut paper.
pub const CORNER: u8 = 2;
/// Borders of controls and panel separators.
pub const HAIRLINE: f32 = 1.0;
/// Width of the `MARKER` ring around the control with keyboard focus.
pub const FOCUS_RING: f32 = 3.0;
pub const PANEL_SHADOW: Shadow = Shadow { offset: [0, 2], blur: 14, spread: 0, color: SHADOW };

// Layout (D18 "Layout").

/// Below this window width the phone layout is used.
pub const NARROW_BELOW: f32 = 720.0;
/// Below this window height a wide layout packs tool row and hint line into one row.
pub const SIDE_PANEL_WIDTH: f32 = 272.0;
pub const SIDE_PANEL_MIN_WIDTH: f32 = 208.0;
/// The side panels shrink toward their minimum so the 3D view keeps this much.
pub const VIEW_MIN_WIDTH: f32 = 360.0;
/// Width of the three-step control in a wide layout.
pub const STEPS_WIDTH: f32 = 288.0;
/// Height of the hint line.
pub const HINT_HEIGHT: f32 = 24.0;
/// The open sheet of the phone layout covers this fraction of the window.
pub const SHEET_OPEN_FRACTION: f32 = 0.56;
/// The grab bar on top of the sheet.
pub const SHEET_GRIP: Vec2 = Vec2::new(36.0, 4.0);
/// Height of the grip strip above the tabs.
pub const SHEET_GRIP_STRIP: f32 = 16.0;
/// Seconds the sheet takes to open or close.
pub const SHEET_ANIMATION: f32 = 0.18;
/// A drag on the sheet's handle further than this opens or closes it.
pub const SHEET_DRAG_THRESHOLD: f32 = 24.0;
/// Size of a painted icon (menu, chevron).
pub const ICON: f32 = 14.0;
pub const ICON_STROKE: f32 = 1.5;
/// Width of a slider in the tool row, and of the value beside it.
pub const INLINE_SLIDER_WIDTH: f32 = 112.0;
pub const READOUT_WIDTH: f32 = 40.0;
/// Width of the plane menu.
pub const MENU_WIDTH: f32 = 220.0;

/// Height of a drawing (crease pattern, flight record) in a side panel.
pub const DRAWING_HEIGHT: f32 = 168.0;
/// Side of one cell of graph paper, and how many cells a major line spans.
pub const GRID_CELL: f32 = 8.0;
pub const GRID_MAJOR_EVERY: usize = 5;

/// Crease lines in drawings: width, and the dash patterns of origami
/// diagrams. Valley is dashed, mountain dash-dot.
pub const CREASE_WIDTH: f32 = 1.5;
pub const NEWEST_CREASE_WIDTH: f32 = 2.25;
pub const GUIDE_WIDTH: f32 = 1.0;
pub const VALLEY_DASH: (f32, f32) = (6.0, 3.0);
pub const MOUNTAIN_DASHES: [f32; 2] = [6.0, 1.5];
pub const MOUNTAIN_GAPS: [f32; 2] = [2.5, 2.5];

/// Sizes that depend on the kind of pointer: touch needs 44-point targets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub touch: bool,
    /// Height of buttons, tabs and list rows.
    pub control_height: f32,
    /// Horizontal padding inside buttons.
    pub button_padding: f32,
}

impl Metrics {
    pub fn new(touch: bool) -> Self {
        if touch {
            Metrics { touch, control_height: 44.0, button_padding: SPACE_4 }
        } else {
            Metrics { touch, control_height: 32.0, button_padding: SPACE_3 }
        }
    }

    /// Height of the top bar and of the tool row.
    pub fn bar_height(&self) -> f32 {
        self.control_height + 2.0 * SPACE_2
    }
}

/// A colour of this theme for the 3D renderer, which works in linear light.
pub fn scene_colour(colour: Color32) -> paper_render::Colour {
    paper_render::Colour::from_srgb8(colour.r(), colour.g(), colour.b())
}

/// Applies the theme to `ctx`. Called once, when the context is made.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(Theme::Light);
    ctx.style_mut_of(Theme::Light, |style| {
        style.text_styles = [
            (TextStyle::Small, FontId::proportional(TEXT_SMALL)),
            (TextStyle::Body, FontId::proportional(TEXT_BODY)),
            (TextStyle::Button, FontId::proportional(TEXT_BODY)),
            (TextStyle::Heading, FontId::new(TEXT_TITLE, bold())),
            (TextStyle::Monospace, FontId::monospace(TEXT_BODY)),
            (result_style(), FontId::monospace(TEXT_RESULT)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(SPACE_2, SPACE_2);
        style.spacing.button_padding = Vec2::new(SPACE_3, SPACE_1);
        style.spacing.window_margin = Margin::same(SPACE_3 as i8);
        style.spacing.menu_margin = Margin::same(SPACE_1 as i8);
        style.spacing.interact_size = Vec2::new(SPACE_6, Metrics::new(false).control_height);
        style.spacing.slider_rail_height = SPACE_1;
        style.spacing.menu_width = MENU_WIDTH;
        style.interaction.selectable_labels = false;
        style.visuals = visuals();
    });
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let data = [
        (REGULAR_FILE, &include_bytes!("../../assets/fonts/B612-Regular.ttf")[..]),
        (BOLD_FILE, &include_bytes!("../../assets/fonts/B612-Bold.ttf")[..]),
        (MONO_FILE, &include_bytes!("../../assets/fonts/B612Mono-Regular.ttf")[..]),
    ];
    for (name, bytes) in data {
        fonts.font_data.insert(name.into(), FontData::from_static(bytes).into());
    }
    // Each family falls back to the regular face for a glyph it lacks.
    fonts.families.insert(FontFamily::Proportional, vec![REGULAR_FILE.into()]);
    fonts.families.insert(bold(), vec![BOLD_FILE.into(), REGULAR_FILE.into()]);
    fonts.families.insert(FontFamily::Monospace, vec![MONO_FILE.into(), REGULAR_FILE.into()]);
    fonts
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::light();
    let corner = CornerRadius::same(CORNER);
    visuals.override_text_color = Some(INK);
    visuals.weak_text_color = Some(PENCIL);
    visuals.hyperlink_color = VALLEY;
    visuals.error_fg_color = MOUNTAIN;
    visuals.warn_fg_color = MOUNTAIN;
    visuals.panel_fill = PAPER;
    visuals.window_fill = PAPER;
    visuals.faint_bg_color = PAPER;
    visuals.extreme_bg_color = PAPER;
    visuals.window_stroke = Stroke::new(HAIRLINE, GRID);
    visuals.window_corner_radius = corner;
    visuals.menu_corner_radius = corner;
    visuals.window_shadow = PANEL_SHADOW;
    visuals.popup_shadow = PANEL_SHADOW;
    // Sliders: a grid-coloured rail filled with valley blue up to the handle.
    visuals.slider_trailing_fill = true;
    visuals.selection.bg_fill = VALLEY;
    visuals.selection.stroke = Stroke::new(HAIRLINE, PAPER);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = PAPER;
    widgets.noninteractive.weak_bg_fill = PAPER;
    widgets.noninteractive.bg_stroke = Stroke::new(HAIRLINE, GRID);
    widgets.noninteractive.fg_stroke = Stroke::new(HAIRLINE, INK);
    widgets.inactive.bg_fill = GRID;
    widgets.inactive.weak_bg_fill = PAPER;
    widgets.inactive.bg_stroke = Stroke::new(HAIRLINE, INK);
    widgets.inactive.fg_stroke = Stroke::new(ICON_STROKE, INK);
    widgets.hovered.bg_fill = PAPER;
    widgets.hovered.weak_bg_fill = GRID;
    widgets.hovered.bg_stroke = Stroke::new(HAIRLINE, INK);
    widgets.hovered.fg_stroke = Stroke::new(ICON_STROKE, INK);
    // Egui shows keyboard focus with the active look: marker yellow.
    widgets.active.bg_fill = MARKER;
    widgets.active.weak_bg_fill = MARKER;
    widgets.active.bg_stroke = Stroke::new(HAIRLINE, INK);
    widgets.active.fg_stroke = Stroke::new(ICON_STROKE, INK);
    widgets.open = widgets.hovered;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = corner;
        state.expansion = 0.0;
    }
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relative luminance of WCAG 2.
    fn luminance(colour: Color32) -> f64 {
        let linear = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * linear(colour.r()) + 0.7152 * linear(colour.g()) + 0.0722 * linear(colour.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// D18: every text colour on its background reaches 4.5 to 1.
    #[test]
    fn every_text_pair_has_enough_contrast() {
        let pairs = [
            ("ink on paper", INK, PAPER),
            ("pencil on paper", PENCIL, PAPER),
            ("valley on paper", VALLEY, PAPER),
            ("mountain on paper", MOUNTAIN, PAPER),
            ("paper on ink", PAPER, INK),
            ("paper on ink under the pointer", PAPER, INK_HOVER),
            ("ink on marker", INK, MARKER),
            ("ink on grid", INK, GRID),
        ];
        for (name, text, background) in pairs {
            let ratio = contrast(text, background);
            assert!(ratio >= 4.5, "{name}: contrast {ratio:.2} is below 4.5 to 1");
        }
    }

    #[test]
    fn touch_targets_are_at_least_44_points_high() {
        assert!(Metrics::new(true).control_height >= 44.0);
    }

    #[test]
    fn spacing_sits_on_a_four_point_grid() {
        let sizes = [SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_6, HINT_HEIGHT, GRID_CELL, SIDE_PANEL_WIDTH];
        let metrics = [Metrics::new(false), Metrics::new(true)];
        let all = sizes.into_iter().chain(metrics.iter().flat_map(|m| [m.control_height, m.button_padding]));
        for size in all {
            assert_eq!(size % 4.0, 0.0, "{size} is off the 4-point grid");
        }
    }
}
