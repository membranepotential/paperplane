//! The magnifier above a finger: the lens, and how lines and polygons are
//! cut at its rim.

use egui::{CornerRadius, Id, LayerId, Order, Painter, Pos2, Rect, Stroke, Ui, Vec2};

use super::drawings::{paint_ghost, paint_mark};
use crate::screen::{GhostTone, MarkKind};
use crate::ui::pen::Pen;
use crate::ui::theme;

/// The round magnified view above a finger (D18): while a finger drags a
/// landmark, the finger hides the point, so the screen draws the sheet
/// around the point again, enlarged, in this lens.
///
/// `focus` is the point under the finger and `within` the rectangle the
/// lens must stay in, usually `frame.view.rect`. The lens is empty paper
/// with a cross on the focus; the screen draws into it with the methods of
/// [`Lens`], giving positions as they are in the view.
pub fn magnifier(ui: &Ui, name: &'static str, focus: Pos2, within: Rect) -> Lens {
    let radius = theme::MAGNIFIER_RADIUS;
    let centre = lens_centre(focus, within);
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique(name)));
    let bounds = Rect::from_center_size(centre, Vec2::splat(2.0 * radius));
    painter.add(theme::PANEL_SHADOW.as_shape(bounds, CornerRadius::same(radius as u8)));
    painter.circle_filled(centre, radius, theme::PAPER);
    let lens = Lens { painter, centre, focus };
    let arm = Vec2::splat(theme::LANDMARK_RADIUS * 2.0);
    for arm in [Vec2::new(arm.x, 0.0), Vec2::new(0.0, arm.y)] {
        lens.painter.line_segment([centre - arm, centre + arm], Pen::PENCIL.stroke());
    }
    lens.painter.circle_stroke(centre, radius, Stroke::new(theme::ICON_STROKE, theme::INK));
    lens
}

/// Where the lens stands: above the finger, or beside it where the view
/// leaves no room above.
pub(super) fn lens_centre(focus: Pos2, within: Rect) -> Pos2 {
    let (radius, lift) = (theme::MAGNIFIER_RADIUS, theme::MAGNIFIER_LIFT);
    let room = within.shrink(radius);
    let above = focus - Vec2::new(0.0, lift);
    if above.y >= room.top() {
        return Pos2::new(above.x.clamp(room.left(), room.right().max(room.left())), above.y);
    }
    let side = if focus.x - lift >= room.left() { -lift } else { lift };
    Pos2::new(focus.x + side, focus.y.max(room.top()))
}

/// The inside of a [`magnifier`]. Positions are given as they are in the
/// view; the lens enlarges them around its focus and cuts everything at its
/// rim.
pub struct Lens {
    painter: Painter,
    centre: Pos2,
    focus: Pos2,
}

impl std::fmt::Debug for Lens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lens").field("centre", &self.centre).field("focus", &self.focus).finish_non_exhaustive()
    }
}

impl Lens {
    /// The middle of the lens on screen.
    pub fn centre(&self) -> Pos2 {
        self.centre
    }

    pub(super) fn enlarge(&self, at: Pos2) -> Pos2 {
        self.centre + (at - self.focus) * theme::MAGNIFIER_ZOOM
    }

    /// A line of the sheet: an edge, a crease, the fold line being made.
    pub fn line(&self, from: Pos2, to: Pos2, pen: Pen) {
        let rim = theme::MAGNIFIER_RADIUS - theme::ICON_STROKE;
        if let Some((from, to)) = clip_to_circle(self.enlarge(from), self.enlarge(to), self.centre, rim) {
            pen.paint(&self.painter, &[from, to]);
        }
    }

    /// A landmark or the snap target.
    pub fn mark(&self, at: Pos2, kind: MarkKind) {
        let at = self.enlarge(at);
        if at.distance(self.centre) <= theme::MAGNIFIER_RADIUS - theme::SNAP_MARK_RADIUS {
            paint_mark(&self.painter, at, kind);
        }
    }

    /// A piece of a flap's ghost. `outline` must be convex.
    pub fn ghost(&self, outline: &[Pos2], tone: GhostTone) {
        let rim = theme::MAGNIFIER_RADIUS - theme::ICON_STROKE;
        let enlarged: Vec<Pos2> = outline.iter().map(|&at| self.enlarge(at)).collect();
        let cut = clip_polygon_to_circle(enlarged, self.centre, rim);
        if cut.len() >= 3 {
            paint_ghost(&self.painter, cut, tone);
        }
    }
}

/// The part of the segment from `from` to `to` inside the circle.
pub(super) fn clip_to_circle(from: Pos2, to: Pos2, centre: Pos2, radius: f32) -> Option<(Pos2, Pos2)> {
    let (along, offset) = (to - from, from - centre);
    let a = along.length_sq();
    if a <= f32::EPSILON {
        return (offset.length() <= radius).then_some((from, to));
    }
    let b = 2.0 * offset.dot(along);
    let c = offset.length_sq() - radius * radius;
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        // The whole line passes beside the circle.
        return None;
    }
    let root = discriminant.sqrt();
    let (enter, leave) = (((-b - root) / (2.0 * a)).max(0.0), ((-b + root) / (2.0 * a)).min(1.0));
    (enter < leave).then(|| (from + along * enter, from + along * leave))
}

/// How many corners stand in for the rim when a polygon is cut at it.
pub(super) const RIM_CORNERS: usize = 32;

/// The part of a polygon inside the circle, the rim taken as a polygon of
/// [`RIM_CORNERS`] corners (Sutherland–Hodgman clipping).
pub(super) fn clip_polygon_to_circle(polygon: Vec<Pos2>, centre: Pos2, radius: f32) -> Vec<Pos2> {
    let corner = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / RIM_CORNERS as f32;
        centre + radius * Vec2::angled(angle)
    };
    (0..RIM_CORNERS).fold(polygon, |polygon, i| {
        let (a, b) = (corner(i), corner(i + 1));
        // Positive on the inner side of the rim's edge from a to b.
        let side = |p: Pos2| (b - a).x * (p - a).y - (b - a).y * (p - a).x;
        let mut kept = Vec::with_capacity(polygon.len() + 1);
        for (index, &current) in polygon.iter().enumerate() {
            let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
            let (inside, was_inside) = (side(current) >= 0.0, side(previous) >= 0.0);
            if inside != was_inside {
                let t = side(previous) / (side(previous) - side(current));
                kept.push(previous + (current - previous) * t);
            }
            if inside {
                kept.push(current);
            }
        }
        kept
    })
}
