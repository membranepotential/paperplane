//! Drawings on graph paper: the canvas, names of its axes, marks on
//! points, and the ghost of a flap.

use egui::{Align2, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

use crate::screen::{GhostTone, MarkKind};
use crate::ui::pen::Pen;
use crate::ui::theme;

/// A drawing surface of graph paper (D18): the crease pattern, the balance
/// drawing and the flight record are drawn on it, with the pens of
/// `ui::pen` and [`paint_mark`].
pub struct Canvas {
    pub rect: Rect,
    /// Clipped to `rect`.
    pub painter: Painter,
    /// Clicks and hover on the drawing, for example to select the step of
    /// the crease under the pointer.
    pub response: Response,
}

impl std::fmt::Debug for Canvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Canvas").field("rect", &self.rect).finish_non_exhaustive()
    }
}

impl Canvas {
    /// A small label on the drawing, such as the name of a mark. `anchor`
    /// says which corner of the text sits at `at`.
    pub fn label(&self, at: Pos2, anchor: Align2, text: &str) {
        self.painter.text(at, anchor, text, FontId::proportional(theme::TEXT_SMALL), theme::PENCIL);
    }
}

pub fn graph_paper(ui: &mut Ui, height: f32) -> Canvas {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, CornerRadius::ZERO, theme::PAPER);
    let minor = Stroke::new(theme::HAIRLINE, theme::GRID.gamma_multiply(theme::GRID_MINOR_OPACITY));
    let major = Stroke::new(theme::HAIRLINE, theme::GRID);
    let columns = (rect.width() / theme::GRID_CELL).ceil() as usize;
    let rows = (rect.height() / theme::GRID_CELL).ceil() as usize;
    for i in 0..=columns {
        let x = painter.round_to_pixel_center(rect.left() + i as f32 * theme::GRID_CELL);
        let stroke = if i % theme::GRID_MAJOR_EVERY == 0 { major } else { minor };
        painter.vline(x, rect.y_range(), stroke);
    }
    for i in 0..=rows {
        let y = painter.round_to_pixel_center(rect.top() + i as f32 * theme::GRID_CELL);
        let stroke = if i % theme::GRID_MAJOR_EVERY == 0 { major } else { minor };
        painter.hline(rect.x_range(), y, stroke);
    }
    painter.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(theme::HAIRLINE, theme::GRID), StrokeKind::Inside);
    Canvas { rect, painter, response }
}

/// Names of the axes of a drawing: across along the bottom, up at the top left.
pub fn axis_labels(canvas: &Canvas, across: &str, up: &str) {
    let inset = Vec2::splat(theme::SPACE_1);
    canvas.label(canvas.rect.right_bottom() - inset, Align2::RIGHT_BOTTOM, across);
    canvas.label(canvas.rect.left_top() + inset, Align2::LEFT_TOP, up);
}

/// A dot on a point of a drawing or of the sheet in the 3D view: a small ink
/// dot on a landmark, a `marker` dot ringed in ink on the snap target (D18).
pub fn paint_mark(painter: &Painter, at: Pos2, kind: MarkKind) {
    match kind {
        MarkKind::Landmark => {
            painter.circle(at, theme::LANDMARK_RADIUS, theme::PAPER, Stroke::new(theme::ICON_STROKE, theme::INK));
        }
        MarkKind::SnapTarget => {
            painter.circle(at, theme::SNAP_MARK_RADIUS, theme::MARKER, Stroke::new(theme::ICON_STROKE, theme::INK));
            painter.circle_filled(at, theme::LANDMARK_RADIUS / 2.0, theme::INK);
        }
    }
}

/// A value on a small paper tag over the 3D view, such as the angle of a
/// handle of the Shape step (D128): ink on `paper`, so it reads over the
/// scene. `at` is its lower left corner.
pub fn paint_tag(painter: &Painter, at: Pos2, text: &str) {
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(theme::TEXT_BODY), theme::INK);
    let size = galley.size();
    let rect = Rect::from_min_size(at - Vec2::new(0.0, size.y), size).expand(theme::SPACE_1);
    painter.rect(
        rect,
        CornerRadius::same(2),
        theme::PAPER,
        Stroke::new(theme::HAIRLINE, theme::GRID),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + Vec2::splat(theme::SPACE_1), galley, theme::INK);
}

/// One piece of a flap's ghost: a see-through sheet with an outline.
/// `outline` must be convex.
pub fn paint_ghost(painter: &Painter, outline: Vec<Pos2>, tone: GhostTone) {
    let (fill, pen) = match tone {
        GhostTone::Allowed => (theme::PAPER, Pen::INK),
        GhostTone::Refused => (theme::MOUNTAIN, Pen::PROBLEM),
    };
    painter.add(Shape::convex_polygon(outline, fill.gamma_multiply(theme::GHOST_OPACITY), pen.stroke()));
}
