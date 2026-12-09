//! The look of the panels (D14): paper-coloured, one accent colour.

use egui::Color32;

const PAPER: Color32 = Color32::from_rgb(240, 235, 224);
const INK: Color32 = Color32::from_rgb(52, 46, 40);
/// The same rust red as the throw line on the floor.
const ACCENT: Color32 = Color32::from_rgb(176, 74, 38);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.window_fill = PAPER;
    visuals.panel_fill = PAPER;
    visuals.override_text_color = Some(INK);
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke.color = ACCENT;
    visuals.slider_trailing_fill = true;
    ctx.set_visuals(visuals);
}
