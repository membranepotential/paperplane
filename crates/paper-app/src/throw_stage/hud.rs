//! What floats over the 3D view while a throw is charged (D18 "Aim and
//! hold"): the charge gauge beside the pointer, and the field that cancels
//! the throw. The gauge shows the three marked strengths and the speeds
//! this plane takes (D20). All of it is specific to throwing, so it is
//! built here from the theme's tokens; the kit's `gauge` is a row of a
//! panel with one mark.

use egui::style::HandleShape;
use egui::{Align2, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rangef, Rect, Stroke, StrokeKind, Ui, Vec2};
use paper_flight::SpeedRange;

use super::settings::{Charge, Strength};
use super::text;
use crate::ui::registry::{self, TestId};
use crate::ui::theme::{self, Metrics};
use crate::ui::widgets::Unit;

/// Height of the gauge's rail, in points, and in a view lower than
/// [`LOW_VIEW`] points, such as a phone on its side: there the long rail
/// would cover half of the hall.
const RAIL_HEIGHT: f32 = 120.0;
const SHORT_RAIL: f32 = 72.0;
const LOW_VIEW: f32 = 320.0;
/// Width of the column left of the rail, for "glides" and "loops".
const SPEEDS_COLUMN: f32 = 40.0;
/// Width of the card: the speeds of the plane, the rail, the names of the
/// marks.
const CARD_WIDTH: f32 = 112.0 + SPEEDS_COLUMN;
/// How far the band of the plane's speeds reaches beyond the rail on each
/// side, so it shows behind the rail and its fill.
const BAND_BEYOND: f32 = 4.0;
/// How far the card stands from the pointer: beside a mouse, above a finger.
const BESIDE_POINTER: f32 = 28.0;
const ABOVE_FINGER: f32 = 56.0;
/// Size of the field that cancels a throw.
const CANCEL_WIDTH: f32 = 96.0;

/// Where the charge gauge stands for a pointer or finger at `at`: to the
/// right of a mouse pointer, above a finger, which would hide it (D18), and
/// always inside `view`.
///
/// `avoid` is the plane in the hand with the start of its arc. If the gauge
/// would cover some of it, it stands on another side of the pointer, or
/// beside the plane. Where every place covers some of it, as in the view of
/// a phone on its side, it takes the place that covers least and leaves the
/// middle of the plane free.
pub fn gauge_rect(at: Pos2, touch: bool, view: Rect, avoid: Option<Rect>) -> Rect {
    let rail = if view.height() < LOW_VIEW { SHORT_RAIL } else { RAIL_HEIGHT };
    let size = Vec2::new(CARD_WIDTH, rail + theme::TEXT_BODY + 3.0 * theme::SPACE_2);
    let right = Rect::from_min_size(at + Vec2::new(BESIDE_POINTER, -size.y / 2.0), size);
    let left = Rect::from_min_size(at + Vec2::new(-BESIDE_POINTER - size.x, -size.y / 2.0), size);
    let above = Rect::from_center_size(at - Vec2::new(0.0, ABOVE_FINGER + size.y / 2.0), size);
    let below = Rect::from_center_size(at + Vec2::new(0.0, ABOVE_FINGER + size.y / 2.0), size);
    // A finger hides what is to its right, for most people, and the hand
    // hides what is below it.
    let by_pointer: &[Rect] = if touch { &[above, left, right] } else { &[right, left, above, below] };
    let by_plane = avoid.into_iter().flat_map(|avoid| {
        let (middle, top) = (avoid.center().x, at.y - size.y / 2.0);
        [
            Rect::from_min_size(Pos2::new(middle + theme::SPACE_4, top), size),
            Rect::from_min_size(Pos2::new(middle - theme::SPACE_4 - size.x, top), size),
        ]
    });
    let room = view.shrink(theme::SPACE_2);
    let inside = |wanted: Rect| {
        let shift = Vec2::new(
            (room.left() - wanted.left()).max(0.0) - (wanted.right() - room.right()).max(0.0),
            (room.top() - wanted.top()).max(0.0) - (wanted.bottom() - room.bottom()).max(0.0),
        );
        wanted.translate(shift)
    };
    let places: Vec<Rect> = by_pointer.iter().copied().chain(by_plane).map(inside).collect();
    // A finger must not hide the gauge, wherever it stands.
    let usable = || places.iter().copied().filter(|place| !(touch && place.expand(theme::SPACE_2).contains(at)));
    let covered = |place: &Rect| avoid.map_or(0.0, |avoid| place.intersect(avoid).area().max(0.0));
    let over_the_plane = |place: &Rect| avoid.is_some_and(|avoid| place.contains(avoid.center()));
    let least = |places: &mut dyn Iterator<Item = Rect>| places.min_by(|a, b| covered(a).total_cmp(&covered(b)));
    usable()
        .find(|place| covered(place) == 0.0)
        .or_else(|| least(&mut usable().filter(|place| !over_the_plane(place))))
        .or_else(|| least(&mut usable()))
        .unwrap_or(places[0])
}

/// The part of the rail that is filled at `charge`, from the bottom.
fn filled(rail: Rect, charge: Charge) -> Rect {
    let top = rail.bottom() - rail.height() * charge.fraction() as f32;
    Rect::from_min_max(Pos2::new(rail.left(), top), rail.max)
}

/// The height on the rail of a throw at `speed`.
fn level(rail: Rect, speed: f64) -> f32 {
    filled(rail, Charge::for_speed(speed)).top()
}

/// The part of the rail's height that stands for the speeds from `slowest`
/// to `fastest`. `None` if the gauge does not reach them: a plane so light
/// that even the gentlest toss is too fast for it.
fn band(rail: Rect, speeds: &SpeedRange) -> Option<Rangef> {
    let (top, bottom) = (level(rail, speeds.fastest), level(rail, speeds.slowest));
    (bottom > top).then_some(Rangef::new(top, bottom))
}

/// Paints the charge gauge into `rect` (from [`gauge_rect`]): the speed in
/// m/s, a rail that fills from the bottom, and the three marks with their
/// names. A mark the charge has reached is written in ink.
///
/// `speeds` are the release speeds the plane takes: a yellow band behind
/// the rail from the slowest to the fastest, named "glides", and a tick
/// where it starts to loop, named "loops". The name is in ink while the
/// charge is there. A plane without such speeds has neither.
///
/// Test names: `charge-gauge` for the card, `charge-fill` for the filled
/// part, `charge-range` for the band and `charge-loops` for the tick.
pub fn charge_gauge(ui: &Ui, rect: Rect, charge: Charge, speeds: Option<SpeedRange>) {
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
    // The card is as high as [`gauge_rect`] made it for its rail.
    let rail_height = inner.height() - theme::TEXT_BODY - theme::SPACE_2;
    let rail = Rect::from_min_size(
        Pos2::new(inner.left() + SPEEDS_COLUMN, inner.bottom() - rail_height),
        Vec2::new(theme::GAUGE_RAIL, rail_height),
    );
    let small = FontId::proportional(theme::TEXT_SMALL);
    let ink_if = |there: bool| if there { theme::INK } else { theme::PENCIL };

    if let Some(speeds) = speeds {
        let beside = rail.left() - BAND_BEYOND - theme::SPACE_1;
        if let Some(band) = band(rail, &speeds) {
            let band = Rect::from_x_y_ranges(rail.x_range().expand(BAND_BEYOND), band);
            painter.rect_filled(band, corner, theme::MARKER);
            registry::record_rect(ui, TestId::new("charge-range"), band);
            let colour = ink_if(speeds.contains(charge.speed()));
            painter.text(Pos2::new(beside, band.center().y), Align2::RIGHT_CENTER, text::GLIDES, small.clone(), colour);
        }
        if Charge::for_speed(speeds.loops_above) < Charge::FULL {
            let y = painter.round_to_pixel_center(level(rail, speeds.loops_above));
            let tick = (rail.left() - BAND_BEYOND)..=rail.right();
            painter.hline(tick.clone(), y, Stroke::new(theme::ICON_STROKE, theme::INK));
            let mark = Rect::from_x_y_ranges(tick, (y - 0.5)..=(y + 0.5));
            registry::record_rect(ui, TestId::new("charge-loops"), mark);
            let colour = ink_if(charge.speed() > speeds.loops_above);
            painter.text(Pos2::new(beside, y), Align2::RIGHT_BOTTOM, text::LOOPS, small.clone(), colour);
        }
    }

    painter.rect_filled(rail, corner, theme::GRID);
    let fill = filled(rail, charge);
    painter.rect_filled(fill, corner, theme::VALLEY);
    registry::record_rect(ui, TestId::new("charge-fill"), fill.expand2(Vec2::new(0.0, 0.5)));

    let reached = charge.reached();
    for mark in Strength::ALL {
        let y = painter.round_to_pixel_center(filled(rail, mark.charge()).top());
        let tick = rail.right()..=(rail.right() + theme::SPACE_1);
        painter.hline(tick, y, Stroke::new(theme::ICON_STROKE, theme::INK));
        let is_reached = reached.is_some_and(|reached| mark.charge() <= reached.charge());
        // The top mark's name hangs below its tick, so it stays on the card.
        let anchor = if mark == Strength::Hard { Align2::LEFT_TOP } else { Align2::LEFT_CENTER };
        painter.text(
            Pos2::new(rail.right() + theme::SPACE_2, y),
            anchor,
            text::strength(mark),
            small.clone(),
            ink_if(is_reached),
        );
    }
}

/// How far from each end of a slider of the kit its handle stops. The
/// handle of an egui slider travels between the two ends less its own half
/// width: the slider's height over 2.5, times the aspect ratio of a handle
/// that is a rectangle (`SliderGeometry::position_range` of egui 0.38). A
/// slider of the kit is as high as a control.
pub fn handle_inset(ui: &Ui) -> f32 {
    let radius = crate::ui::widgets::metrics(ui).control_height / 2.5;
    match ui.style().visuals.handle_shape {
        HandleShape::Circle => radius,
        HandleShape::Rect { aspect_ratio } => radius * aspect_ratio,
    }
}

/// Where the handle of a slider stands for a value at `share` of its range,
/// from 0 to 1: `across` is the slider's width on screen and `inset` is
/// [`handle_inset`]. The tests of the speed strip and of the replay's marks
/// click where this says a value is, so a kit that changes its slider
/// fails them.
pub fn slider_position(across: Rangef, inset: f32, share: f64) -> f32 {
    egui::lerp(across.shrink(inset), share.clamp(0.0, 1.0) as f32)
}

/// A strip under the speed slider of the exact fields: the speeds the plane
/// takes as a yellow band and a tick where it starts to loop, at the places
/// the slider's handle has for those speeds. `slider` is the slider's
/// place on screen and `range` its range of speeds. Test names:
/// `speed-range` for the band and `speed-loops` for the tick.
pub fn speed_strip(ui: &mut Ui, slider: Rangef, range: &std::ops::RangeInclusive<f64>, speeds: &SpeedRange) {
    let inset = handle_inset(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), theme::GAUGE_RAIL), egui::Sense::hover());
    let share = |speed: f64| (speed - range.start()) / (range.end() - range.start());
    let at = |speed: f64| slider_position(slider, inset, share(speed));
    let painter = ui.painter();
    let band = Rect::from_x_y_ranges(at(speeds.slowest)..=at(speeds.fastest), rect.y_range());
    painter.rect_filled(band, CornerRadius::same(theme::CORNER), theme::MARKER);
    registry::record_rect(ui, TestId::new("speed-range"), band);
    if range.contains(&speeds.loops_above) {
        let x = painter.round_to_pixel_center(at(speeds.loops_above));
        painter.vline(x, rect.y_range(), Stroke::new(theme::ICON_STROKE, theme::INK));
        registry::record_rect(
            ui,
            TestId::new("speed-loops"),
            Rect::from_x_y_ranges((x - 0.5)..=(x + 0.5), rect.y_range()),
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
/// field that appears while charging"). `armed` while letting go would
/// cancel: the pointer is on the field, or beside the view. Test name:
/// `throw-cancel`.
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
        let beside = gauge_rect(at, false, VIEW, None);
        assert!(beside.left() > at.x && beside.y_range().contains(at.y), "{beside:?}");
        let above = gauge_rect(at, true, VIEW, None);
        assert!(above.bottom() < at.y - 40.0 && above.x_range().contains(at.x), "a finger does not hide it: {above:?}");
        for corner in [VIEW.left_top(), VIEW.right_top(), VIEW.left_bottom(), VIEW.right_bottom()] {
            for touch in [false, true] {
                let rect = gauge_rect(corner, touch, VIEW, None);
                assert!(VIEW.contains_rect(rect), "at {corner:?}, touch {touch}: {rect:?}");
                assert!(!touch || !rect.contains(corner), "the finger at {corner:?} is not on it: {rect:?}");
            }
        }
    }

    /// In the low view of a phone held sideways the gauge is shorter, so
    /// that the hall and the plane stay in sight beside it.
    #[test]
    fn a_low_view_gets_a_shorter_gauge() {
        let low = Rect::from_min_max(pos2(258.0, 68.0), pos2(586.0, 298.0));
        let tall = gauge_rect(VIEW.center(), true, VIEW, None);
        let short = gauge_rect(low.center(), true, low, None);
        assert!(low.contains_rect(short), "{short:?}");
        assert!(short.height() < tall.height() - 40.0 && short.height() < 0.5 * low.height(), "{short:?}");
        assert!(short.height() > SHORT_RAIL, "the rail and the speed above it fit");
    }

    /// A pointer just left of the plane in the hand: the gauge would cover
    /// the plane and the start of the arc. It stands on the other side.
    #[test]
    fn the_gauge_leaves_the_plane_in_the_hand_and_its_arc_free() {
        let plane = Rect::from_center_size(VIEW.center(), Vec2::new(160.0, 110.0));
        for touch in [false, true] {
            for at in [plane.left_center() - Vec2::X * 20.0, plane.center(), plane.center_top(), plane.right_bottom()] {
                let rect = gauge_rect(at, touch, VIEW, Some(plane));
                assert!(!rect.intersects(plane), "pointer at {at:?}, touch {touch}: {rect:?}");
                assert!(VIEW.contains_rect(rect));
            }
        }
        // Where it must cover some of the plane, it leaves the middle free.
        let wide = Rect::from_center_size(VIEW.center(), Vec2::new(520.0, 500.0));
        for touch in [false, true] {
            let at = wide.center() - Vec2::X * 40.0;
            let rect = gauge_rect(at, touch, VIEW, Some(wide));
            assert!(!rect.contains(wide.center()), "touch {touch}: {rect:?}");
            assert!(touch || rect != gauge_rect(at, touch, VIEW, None), "it moved off the middle of the plane");
        }
        // In a view too small to stand anywhere else it stands where it would.
        let tiny = Rect::from_center_size(VIEW.center(), Vec2::new(200.0, 200.0));
        assert_eq!(gauge_rect(tiny.center(), false, tiny, Some(tiny)), gauge_rect(tiny.center(), false, tiny, None));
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
    fn the_band_of_a_plane_s_speeds_stands_at_those_speeds_on_the_rail() {
        let rail = Rect::from_min_size(pos2(10.0, 20.0), Vec2::new(8.0, RAIL_HEIGHT));
        let dart = SpeedRange { slowest: 5.0, fastest: 9.0, loops_above: 12.0 };
        let band = band(rail, &dart).expect("the gauge reaches these speeds");
        assert_eq!(band.max, filled(rail, Strength::Toss.charge()).top());
        assert_eq!(band.min, filled(rail, Strength::Firm.charge()).top());
        assert!(level(rail, dart.loops_above) < band.min, "it loops further up the rail");
        // A plane that takes slower throws than the gauge has: the band
        // starts at the bottom of the rail.
        let glider = SpeedRange { slowest: 2.3, fastest: 4.9, loops_above: 6.4 };
        let low = self::band(rail, &glider).expect("the gauge reaches its faster speeds");
        assert_eq!(low.max, rail.bottom());
        assert!(low.min < rail.bottom() - 10.0);
        let feather = SpeedRange { slowest: 0.9, fastest: 2.0, loops_above: 2.6 };
        assert_eq!(self::band(rail, &feather), None, "every throw of the gauge is too fast for it");
    }

    #[test]
    fn a_slider_s_handle_travels_between_its_ends_less_its_half_width() {
        let across = Rangef::new(100.0, 300.0);
        assert_eq!(slider_position(across, 10.0, 0.0), 110.0);
        assert_eq!(slider_position(across, 10.0, 1.0), 290.0);
        assert_eq!(slider_position(across, 10.0, 0.5), 200.0);
        assert_eq!(slider_position(across, 10.0, 7.0), 290.0);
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
