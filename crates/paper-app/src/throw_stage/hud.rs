//! What floats over the 3D view while a throw is charged (D18 "Aim and
//! hold"): the charge gauge beside the pointer with its three marks, and the
//! field that cancels the throw. Both are specific to throwing, so they are
//! built here from the theme's tokens; the kit's `gauge` is a row of a panel
//! with one mark.

use egui::{Align2, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};

use super::settings::{Charge, Strength};
use super::text;
use crate::ui::registry::{self, TestId};
use crate::ui::theme::{self, Metrics};
use crate::ui::widgets::Unit;

/// Height of the gauge's rail, in points.
const RAIL_HEIGHT: f32 = 120.0;
/// Width of the card: the rail, the names of the marks, the speed.
const CARD_WIDTH: f32 = 112.0;
/// How far the card stands from the pointer: beside a mouse, above a finger.
const BESIDE_POINTER: f32 = 28.0;
const ABOVE_FINGER: f32 = 56.0;
/// Size of the field that cancels a throw.
const CANCEL_WIDTH: f32 = 96.0;

/// Where the charge gauge stands for a pointer or finger at `at`: to the
/// right of a mouse pointer, above a finger, which would hide it (D18), and
/// always inside `view`.
pub fn gauge_rect(at: Pos2, touch: bool, view: Rect) -> Rect {
    let size = Vec2::new(CARD_WIDTH, RAIL_HEIGHT + theme::TEXT_BODY + 3.0 * theme::SPACE_2);
    let wanted = if touch {
        Rect::from_center_size(at - Vec2::new(0.0, ABOVE_FINGER + size.y / 2.0), size)
    } else {
        Rect::from_min_size(at + Vec2::new(BESIDE_POINTER, -size.y / 2.0), size)
    };
    let room = view.shrink(theme::SPACE_2);
    let shift = Vec2::new(
        (room.left() - wanted.left()).max(0.0) - (wanted.right() - room.right()).max(0.0),
        (room.top() - wanted.top()).max(0.0) - (wanted.bottom() - room.bottom()).max(0.0),
    );
    wanted.translate(shift)
}

/// The part of the rail that is filled at `charge`, from the bottom.
fn filled(rail: Rect, charge: Charge) -> Rect {
    let top = rail.bottom() - rail.height() * charge.fraction() as f32;
    Rect::from_min_max(Pos2::new(rail.left(), top), rail.max)
}

/// Paints the charge gauge into `rect` (from [`gauge_rect`]): the speed in
/// m/s, a rail that fills from the bottom, and the three marks with their
/// names. A mark the charge has reached is written in ink. Test names:
/// `charge-gauge` for the card and `charge-fill` for the filled part.
pub fn charge_gauge(ui: &Ui, rect: Rect, charge: Charge) {
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("throw-charge")));
    let corner = CornerRadius::same(theme::CORNER);
    painter.add(theme::PANEL_SHADOW.as_shape(rect, corner));
    painter.rect_filled(rect, corner, theme::PAPER);
    registry::record_surface(ui.ctx(), rect);
    registry::record_rect(ui, TestId::new("charge-gauge"), rect);

    let inner = rect.shrink(theme::SPACE_2);
    // It changes while the player watches: B612 Mono (D18 "Type").
    painter.text(
        inner.left_top(),
        Align2::LEFT_TOP,
        Unit::MetresPerSecond.format(charge.speed()),
        theme::live_number(),
        theme::INK,
    );
    let rail = Rect::from_min_size(
        Pos2::new(inner.left(), inner.bottom() - RAIL_HEIGHT),
        Vec2::new(theme::GAUGE_RAIL, RAIL_HEIGHT),
    );
    painter.rect_filled(rail, corner, theme::GRID);
    let fill = filled(rail, charge);
    painter.rect_filled(fill, corner, theme::VALLEY);
    registry::record_rect(ui, TestId::new("charge-fill"), fill.expand2(Vec2::new(0.0, 0.5)));

    let reached = charge.reached();
    for mark in Strength::ALL {
        let y = painter.round_to_pixel_center(filled(rail, mark.charge()).top());
        let tick = rail.left()..=(rail.right() + theme::SPACE_1);
        painter.hline(tick, y, Stroke::new(theme::ICON_STROKE, theme::INK));
        let is_reached = reached.is_some_and(|reached| mark.charge() <= reached.charge());
        // The top mark's name hangs below its tick, so it stays on the card.
        let anchor = if mark == Strength::Hard { Align2::LEFT_TOP } else { Align2::LEFT_CENTER };
        painter.text(
            Pos2::new(rail.right() + theme::SPACE_2, y),
            anchor,
            text::strength(mark),
            FontId::proportional(theme::TEXT_SMALL),
            if is_reached { theme::INK } else { theme::PENCIL },
        );
    }
}

/// Where the field that cancels a throw stands: in the lower left corner
/// of the view, where a throw would go low and far to the left, so that no
/// useful aim lies under it.
pub fn cancel_rect(view: Rect, metrics: Metrics) -> Rect {
    let size = Vec2::new(CANCEL_WIDTH, metrics.control_height);
    Rect::from_min_size(view.left_bottom() + Vec2::new(theme::SPACE_4, -theme::SPACE_4 - size.y), size)
}

/// Paints the field that cancels a throw (D18: "dragging onto the Cancel
/// field that appears while charging"). `armed` while the pointer is on it:
/// letting go there cancels. Test name: `throw-cancel`.
pub fn cancel_field(ui: &Ui, rect: Rect, armed: bool) {
    let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("throw-cancel")));
    let corner = CornerRadius::same(theme::CORNER);
    painter.add(theme::PANEL_SHADOW.as_shape(rect, corner));
    let (fill, colour) = if armed { (theme::INK, theme::PAPER) } else { (theme::PAPER, theme::INK) };
    painter.rect(rect, corner, fill, Stroke::new(theme::HAIRLINE, theme::INK), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, text::CANCEL, FontId::proportional(theme::TEXT_BODY), colour);
    registry::record_surface(ui.ctx(), rect);
    registry::record_rect(ui, TestId::new("throw-cancel"), rect);
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    const VIEW: Rect = Rect { min: pos2(280.0, 56.0), max: pos2(1000.0, 700.0) };

    #[test]
    fn the_gauge_stands_beside_a_mouse_above_a_finger_and_inside_the_view() {
        let at = VIEW.center();
        let beside = gauge_rect(at, false, VIEW);
        assert!(beside.left() > at.x && beside.y_range().contains(at.y), "{beside:?}");
        let above = gauge_rect(at, true, VIEW);
        assert!(above.bottom() < at.y - 40.0 && above.x_range().contains(at.x), "a finger does not hide it: {above:?}");
        for corner in [VIEW.left_top(), VIEW.right_top(), VIEW.left_bottom(), VIEW.right_bottom()] {
            for touch in [false, true] {
                let rect = gauge_rect(corner, touch, VIEW);
                assert!(VIEW.contains_rect(rect), "at {corner:?}, touch {touch}: {rect:?}");
            }
        }
    }

    #[test]
    fn the_rail_fills_from_the_bottom_with_the_charge() {
        let rail = Rect::from_min_size(pos2(10.0, 20.0), Vec2::new(8.0, RAIL_HEIGHT));
        assert_eq!(filled(rail, Charge::EMPTY).height(), 0.0);
        assert_eq!(filled(rail, Charge::FULL), rail);
        let half = filled(rail, Strength::Firm.charge());
        assert!((half.height() - RAIL_HEIGHT / 2.0).abs() < 0.01 && half.bottom() == rail.bottom());
    }

    #[test]
    fn the_cancel_field_is_a_full_touch_target_in_a_corner_of_the_view() {
        for touch in [false, true] {
            let metrics = Metrics::new(touch);
            let rect = cancel_rect(VIEW, metrics);
            assert!(VIEW.contains_rect(rect));
            assert_eq!(rect.height(), metrics.control_height);
            assert!(rect.right() < VIEW.center().x && rect.top() > VIEW.center().y, "out of the way: {rect:?}");
        }
    }
}
