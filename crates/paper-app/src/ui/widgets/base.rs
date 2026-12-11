//! What every widget shares: the sizes of this frame, the keyboard focus
//! ring, and a label centred in its place.

use std::sync::Arc;

use egui::{Color32, CornerRadius, Galley, Id, Painter, Rect, Response, Stroke, StrokeKind, Ui};

use crate::ui::theme::{self, Metrics};

/// The sizes for the current pointer, set by the shell each frame.
pub fn metrics(ui: &Ui) -> Metrics {
    ui.ctx().data(|data| data.get_temp::<Metrics>(metrics_storage())).unwrap_or_else(|| Metrics::new(false))
}

/// Stores the sizes the widgets of this frame use.
pub fn set_metrics(ctx: &egui::Context, metrics: Metrics) {
    ctx.data_mut(|data| data.insert_temp(metrics_storage(), metrics));
}

fn metrics_storage() -> Id {
    Id::unique("paperplane metrics")
}

pub(super) fn paint_centred(painter: &Painter, rect: Rect, galley: Arc<Galley>, colour: Color32) {
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, colour);
}

/// Keyboard focus: a `MARKER` ring with an ink outline, so it shows on
/// paper and on ink alike.
pub(super) fn paint_focus(ui: &Ui, response: &Response) {
    if response.has_focus() {
        let ring = response.rect.expand(theme::FOCUS_RING / 2.0);
        let painter = ui.painter();
        painter.rect_stroke(
            ring,
            CornerRadius::same(theme::CORNER),
            Stroke::new(theme::FOCUS_RING, theme::MARKER),
            StrokeKind::Middle,
        );
        painter.rect_stroke(
            ring.expand(theme::FOCUS_RING / 2.0),
            CornerRadius::same(theme::CORNER),
            Stroke::new(theme::HAIRLINE, theme::INK),
            StrokeKind::Outside,
        );
    }
}
