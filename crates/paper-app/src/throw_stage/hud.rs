//! What floats over the 3D view: the handles of the throw arrow (D118),
//! and while a throw is charged (D18 "Aim and hold") the charge gauge
//! beside the pointer and the field that cancels the throw. The gauge shows the three marked strengths and the speeds
//! this plane takes (D20). All of it is specific to throwing, so it is
//! built here from the theme's tokens; the kit's `gauge` is a row of a
//! panel with one mark. The speed slider of the exact fields shows the
//! same speeds with the kit's `number_slider`.

use egui::{
    Align2, Color32, CornerRadius, FontId, Id, LayerId, Order, Pos2, Rangef, Rect, Stroke, StrokeKind, Ui, Vec2,
};
use paper_flight::SpeedRange;

use super::arrow::{Grip, Targets};
use super::settings::{Charge, Gauge, Strength};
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
/// Width of the column left of the rail, for the names of the band and the
/// ticks: "glides", "rears up" and "can fold up".
const SPEEDS_COLUMN: f32 = 64.0;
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

/// What charges a throw, as far as the gauge's place goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// The space key: the gauge stands at the hand.
    Key,
    /// The mouse button: the gauge stands beside the pointer.
    Mouse,
    /// A finger: the gauge stands above it.
    Finger,
}

/// Where the charge gauge stands for a throw charged `by` at `at`: to the
/// right of a mouse pointer, above a finger, which would hide it (D18), and
/// always inside `view`. It never covers the pointer or the finger.
///
/// `avoid` is the plane in the hand and its arrow (D118). If the gauge
/// would cover some of them, it stands on another side of the pointer, or
/// beside the plane. Where every place covers some, as in the view of a
/// phone on its side, it takes the place that covers least and leaves the
/// middle of the plane free.
pub fn gauge_rect(at: Pos2, by: By, view: Rect, avoid: Option<Avoid>) -> Rect {
    let rail = if view.height() < LOW_VIEW { SHORT_RAIL } else { RAIL_HEIGHT };
    let size = Vec2::new(CARD_WIDTH, rail + theme::TEXT_BODY + 3.0 * theme::SPACE_2);
    let right = Rect::from_min_size(at + Vec2::new(BESIDE_POINTER, -size.y / 2.0), size);
    let left = Rect::from_min_size(at + Vec2::new(-BESIDE_POINTER - size.x, -size.y / 2.0), size);
    let above = Rect::from_center_size(at - Vec2::new(0.0, ABOVE_FINGER + size.y / 2.0), size);
    let below = Rect::from_center_size(at + Vec2::new(0.0, ABOVE_FINGER + size.y / 2.0), size);
    // A finger hides what is to its right, for most people, and the hand
    // hides what is below it.
    let by_pointer: &[Rect] = if by == By::Finger { &[above, left, right] } else { &[right, left, above, below] };
    let by_plane = avoid.into_iter().flat_map(|avoid| {
        let (middle, top) = (avoid.plane.center().x, at.y - size.y / 2.0);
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
    // Neither a finger nor the pointer hides the gauge, wherever it stands:
    // it keeps a margin from it, and in a view too small for that, as a
    // phone's on its side with the press on the plane, it only leaves the
    // point itself free.
    let pointer = by != By::Key;
    let clear = |margin: f32| {
        move |place: &Rect| !(pointer && place.expand(margin).contains(at))
    };
    let overlap = |place: &Rect, other: Rect| place.intersect(other).area().max(0.0);
    let covered = |place: &Rect| {
        avoid.map_or(0.0, |avoid| overlap(place, avoid.plane) + avoid.arrow.map_or(0.0, |arrow| overlap(place, arrow)))
    };
    let over_the_plane = |place: &Rect| avoid.is_some_and(|avoid| place.contains(avoid.plane.center()));
    let least = |places: &mut dyn Iterator<Item = Rect>| places.min_by(|a, b| covered(a).total_cmp(&covered(b)));
    let usable = |margin: f32| places.iter().copied().filter(clear(margin));
    usable(theme::SPACE_2)
        .find(|place| covered(place) == 0.0)
        .or_else(|| least(&mut usable(theme::SPACE_2).filter(|place| !over_the_plane(place))))
        .or_else(|| least(&mut usable(0.0).filter(|place| !over_the_plane(place))))
        .or_else(|| least(&mut usable(theme::SPACE_2)))
        .unwrap_or(places[0])
}

/// What the charge gauge keeps clear of ([`gauge_rect`]): the plane in the
/// hand, and the arrow at it, if it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Avoid {
    pub plane: Rect,
    pub arrow: Option<Rect>,
}

impl Avoid {
    /// The plane alone.
    pub fn plane(plane: Rect) -> Avoid {
        Avoid { plane, arrow: None }
    }
}

/// The part of the rail that is filled at `charge`, from the bottom.
fn filled(rail: Rect, charge: Charge) -> Rect {
    let top = rail.bottom() - rail.height() * charge.fraction() as f32;
    Rect::from_min_max(Pos2::new(rail.left(), top), rail.max)
}

/// The height on the rail of `gauge` of a throw at `speed`.
fn level(rail: Rect, gauge: Gauge, speed: f64) -> f32 {
    filled(rail, gauge.charge(speed)).top()
}

/// The part of the rail's height that stands for the speeds from `slowest`
/// to `fastest`. `None` if the gauge does not reach them: a plane so light
/// that even the gentlest toss is too fast for it.
fn band(rail: Rect, gauge: Gauge, speeds: &SpeedRange) -> Option<Rangef> {
    let (top, bottom) = (level(rail, gauge, speeds.fastest), level(rail, gauge, speeds.slowest));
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
/// `folds` is the speed above which a throw can fold the plane up: a red
/// tick named "may fold", if the gauge reaches it. Of two ticks closer
/// than a line of text, the lower one has its name below its tick.
///
/// Test names: `charge-gauge` for the card, `charge-fill` for the filled
/// part, `charge-range` for the band, `charge-loops` and `charge-folds` for
/// the ticks.
pub fn charge_gauge(ui: &Ui, rect: Rect, charge: Charge, gauge: Gauge, speeds: Option<SpeedRange>, folds: Option<f64>) {
    let speed = gauge.speed(charge);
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
        Unit::MetresPerSecond.format(speed),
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

    let beside = rail.left() - BAND_BEYOND - theme::SPACE_1;
    if let Some((speeds, band)) = speeds.and_then(|speeds| Some((speeds, band(rail, gauge, &speeds)?))) {
        let band = Rect::from_x_y_ranges(rail.x_range().expand(BAND_BEYOND), band);
        painter.rect_filled(band, corner, theme::MARKER);
        registry::record_rect(ui, TestId::new("charge-range"), band);
        let colour = ink_if(speeds.contains(speed));
        painter.text(Pos2::new(beside, band.center().y), Align2::RIGHT_CENTER, text::GLIDES, small.clone(), colour);
    }
    // The ticks the gauge reaches, from the top down: (test name, speed,
    // name, colour).
    let mut ticks: Vec<(&str, f64, &str, Color32)> = [
        speeds.map(|speeds| ("charge-loops", speeds.loops_above, text::LOOPS, theme::INK)),
        folds.map(|folds| ("charge-folds", folds, text::MAY_FOLD, theme::MOUNTAIN)),
    ]
    .into_iter()
    .flatten()
    .filter(|(_, at, ..)| gauge.charge(*at) < Charge::FULL)
    .collect();
    ticks.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut above: Option<f32> = None;
    for (name, at, label, colour) in ticks {
        let y = painter.round_to_pixel_center(level(rail, gauge, at));
        let tick = (rail.left() - BAND_BEYOND)..=rail.right();
        painter.hline(tick.clone(), y, Stroke::new(theme::ICON_STROKE, colour));
        let mark = Rect::from_x_y_ranges(tick, (y - 0.5)..=(y + 0.5));
        registry::record_rect(ui, TestId::new(name), mark);
        let crowded = above.is_some_and(|above| y - above < theme::TEXT_SMALL);
        let anchor = if crowded { Align2::RIGHT_TOP } else { Align2::RIGHT_BOTTOM };
        let colour = if speed > at { colour } else { theme::PENCIL };
        painter.text(Pos2::new(beside, y), anchor, label, small.clone(), colour);
        above = Some(y);
    }

    painter.rect_filled(rail, corner, theme::GRID);
    let fill = filled(rail, charge);
    painter.rect_filled(fill, corner, theme::VALLEY);
    registry::record_rect(ui, TestId::new("charge-fill"), fill.expand2(Vec2::new(0.0, 0.5)));

    let reached = gauge.reached(charge);
    for mark in Strength::ALL {
        let y = painter.round_to_pixel_center(filled(rail, gauge.mark(mark)).top());
        let tick = rail.right()..=(rail.right() + theme::SPACE_1);
        painter.hline(tick, y, Stroke::new(theme::ICON_STROKE, theme::INK));
        let is_reached = reached.is_some_and(|reached| gauge.mark(mark) <= gauge.mark(reached));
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

/// The throw arrow and the handles of the plane and the arrow (D117,
/// D118), in `view`. The arrow is drawn on the view, a shaft and a filled
/// head in ink with a paper edge, so that it reads as an arrow on the floor
/// and the walls at any length. A ring marks the head of the arrow, where
/// it can be taken (`arrow_free`), while the pointer is `near` it or a
/// press `holds` it, and always on a touch screen, which has no pointer
/// that comes near; a ring on the shaft while the pointer is near it. The
/// pointer turns into a hand over what a press takes. Drawn on the view,
/// under the panels and cards; a handle under the `card` takes no press and
/// is not recorded. Test names: `throw-plane`, `throw-arrow-head`,
/// `throw-arrow-shaft`.
pub fn handles(
    ui: &Ui,
    view: Rect,
    card: Option<Rect>,
    targets: &Targets,
    arrow_free: bool,
    near: Option<Grip>,
    holds: Option<Grip>,
    touch: bool,
) {
    let painter = ui.painter().with_clip_rect(view);
    let free = |at: Pos2| view.contains(at) && !card.is_some_and(|card| card.contains(at));
    let shown = |grip: Grip| targets.target(grip).filter(|target| free(target.center()));
    let grips: &[Grip] = if arrow_free { &[Grip::Plane, Grip::Head, Grip::Shaft] } else { &[Grip::Plane] };
    for &grip in grips {
        let Some(target) = shown(grip) else { continue };
        registry::record_rect(ui, TestId::new(handle_name(grip)), target);
        let ring = match grip {
            Grip::Plane => false,
            Grip::Head => touch || near == Some(grip) || holds == Some(grip),
            Grip::Shaft => near == Some(grip) || holds == Some(grip),
        };
        if ring {
            let fill = if holds == Some(grip) { theme::MARKER } else { Color32::TRANSPARENT };
            painter.circle(target.center(), HANDLE_RING, fill, Stroke::new(theme::CREASE_WIDTH, theme::INK));
        }
    }
    // Over the rings, so that a held head shows on its marker.
    if let Some((start, tip)) = targets.arrow {
        arrow(&painter, start, tip);
    }
    let cursor = match (holds, near) {
        (Some(Grip::Head | Grip::Shaft), _) if arrow_free => Some(egui::CursorIcon::Grabbing),
        (None, Some(Grip::Head | Grip::Shaft)) if arrow_free => Some(egui::CursorIcon::Grab),
        (None, Some(Grip::Plane)) => Some(egui::CursorIcon::PointingHand),
        _ => None,
    };
    if let Some(cursor) = cursor {
        ui.ctx().set_cursor_icon(cursor);
    }
}

/// The test name of a handle.
fn handle_name(grip: Grip) -> &'static str {
    match grip {
        Grip::Plane => "throw-plane",
        Grip::Head => "throw-arrow-head",
        Grip::Shaft => "throw-arrow-shaft",
    }
}

/// The radius of the ring that marks a handle of the arrow, in points: a
/// fingertip's size, smaller than the place a press takes.
const HANDLE_RING: f32 = 14.0;
/// The width of the arrow's shaft, and of the paper edge around the arrow,
/// in points.
const ARROW_WIDTH: f32 = 3.0;
const ARROW_EDGE: f32 = 1.5;
/// The length of the arrow's head, in points; at most this share of the
/// arrow on screen.
const ARROW_HEAD: f32 = 18.0;
const ARROW_HEAD_SHARE: f32 = 0.6;

/// The arrow from `start` to `tip`.
fn arrow(painter: &egui::Painter, start: Pos2, tip: Pos2) {
    let length = start.distance(tip);
    if length < 1.0 {
        return;
    }
    let along = (tip - start) / length;
    let head = ARROW_HEAD.min(length * ARROW_HEAD_SHARE);
    let base = tip - along * head;
    let side = along.rot90() * head * 0.45;
    let corners = vec![tip, base + side, base - side];
    let edge = Stroke::new(ARROW_WIDTH + 2.0 * ARROW_EDGE, theme::PAPER);
    painter.line_segment([start, base], edge);
    painter.add(egui::Shape::convex_polygon(
        corners.clone(),
        theme::PAPER,
        Stroke::new(2.0 * ARROW_EDGE, theme::PAPER),
    ));
    painter.line_segment([start, base], Stroke::new(ARROW_WIDTH, theme::INK));
    painter.add(egui::Shape::convex_polygon(corners, theme::INK, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;

    const VIEW: Rect = Rect { min: pos2(280.0, 56.0), max: pos2(1000.0, 700.0) };

    fn by(touch: bool) -> By {
        if touch { By::Finger } else { By::Mouse }
    }

    #[test]
    fn the_gauge_stands_beside_a_mouse_above_a_finger_and_inside_the_view() {
        let at = VIEW.center();
        let beside = gauge_rect(at, By::Mouse, VIEW, None);
        assert!(beside.left() > at.x && beside.y_range().contains(at.y), "{beside:?}");
        let above = gauge_rect(at, By::Finger, VIEW, None);
        assert!(above.bottom() < at.y - 40.0 && above.x_range().contains(at.x), "a finger does not hide it: {above:?}");
        for corner in [VIEW.left_top(), VIEW.right_top(), VIEW.left_bottom(), VIEW.right_bottom()] {
            for touch in [false, true] {
                let rect = gauge_rect(corner, by(touch), VIEW, None);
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
        let tall = gauge_rect(VIEW.center(), By::Finger, VIEW, None);
        let short = gauge_rect(low.center(), By::Finger, low, None);
        assert!(low.contains_rect(short), "{short:?}");
        assert!(short.height() < tall.height() - 40.0 && short.height() < 0.5 * low.height(), "{short:?}");
        assert!(short.height() > SHORT_RAIL, "the rail and the speed above it fit");
    }

    /// A pointer just left of the plane in the hand: the gauge would cover
    /// the plane and its arrow. It stands on the other side.
    #[test]
    fn the_gauge_leaves_the_plane_in_the_hand_and_its_arrow_free() {
        let plane = Rect::from_center_size(VIEW.center(), Vec2::new(160.0, 110.0));
        for touch in [false, true] {
            for at in [plane.left_center() - Vec2::X * 20.0, plane.center(), plane.center_top(), plane.right_bottom()] {
                let rect = gauge_rect(at, by(touch), VIEW, Some(Avoid::plane(plane)));
                assert!(!rect.intersects(plane), "pointer at {at:?}, touch {touch}: {rect:?}");
                assert!(VIEW.contains_rect(rect));
            }
        }
        // The arrow at the plane is kept free too (D118): where it lies on
        // the gauge's first place, beside the pointer or above the finger,
        // the gauge takes the next.
        let (at, small) = (pos2(500.0, 400.0), Rect::from_center_size(pos2(850.0, 400.0), Vec2::new(60.0, 40.0)));
        for (touch, arrow) in [
            (false, Rect::from_min_max(pos2(520.0, 300.0), pos2(720.0, 500.0))),
            (true, Rect::from_min_max(pos2(440.0, 150.0), pos2(580.0, 315.0))),
        ] {
            assert!(gauge_rect(at, by(touch), VIEW, Some(Avoid::plane(small))).intersects(arrow), "touch {touch}");
            let rect = gauge_rect(at, by(touch), VIEW, Some(Avoid { plane: small, arrow: Some(arrow) }));
            assert!(!rect.intersects(small) && !rect.intersects(arrow), "touch {touch}: {rect:?}");
        }
        // Where it must cover some of the plane, it leaves the middle free.
        let wide = Rect::from_center_size(VIEW.center(), Vec2::new(520.0, 500.0));
        for touch in [false, true] {
            let at = wide.center() - Vec2::X * 40.0;
            let rect = gauge_rect(at, by(touch), VIEW, Some(Avoid::plane(wide)));
            assert!(!rect.contains(wide.center()), "touch {touch}: {rect:?}");
            assert!(touch || rect != gauge_rect(at, by(touch), VIEW, None), "it moved off the middle of the plane");
        }
        // In a view too small to stand anywhere else it stands where it would.
        let tiny = Rect::from_center_size(VIEW.center(), Vec2::new(200.0, 200.0));
        assert_eq!(
            gauge_rect(tiny.center(), By::Mouse, tiny, Some(Avoid::plane(tiny))),
            gauge_rect(tiny.center(), By::Mouse, tiny, None)
        );
    }

    #[test]
    fn the_rail_fills_from_the_bottom_with_the_charge() {
        let rail = Rect::from_min_size(pos2(10.0, 20.0), Vec2::new(8.0, RAIL_HEIGHT));
        assert_eq!(filled(rail, Charge::EMPTY).height(), 0.0);
        assert_eq!(filled(rail, Charge::FULL), rail);
        let firm = Gauge::default().mark(Strength::Firm);
        let part = filled(rail, firm);
        let share = firm.fraction() as f32;
        assert!((part.height() - RAIL_HEIGHT * share).abs() < 0.01 && part.bottom() == rail.bottom());
    }

    #[test]
    fn the_band_of_a_plane_s_speeds_stands_at_those_speeds_on_the_rail() {
        let rail = Rect::from_min_size(pos2(10.0, 20.0), Vec2::new(8.0, RAIL_HEIGHT));
        let dart = SpeedRange { slowest: 5.0, fastest: 9.0, loops_above: 12.0 };
        let gauge = Gauge::for_plane(Some(&dart));
        let band = band(rail, gauge, &dart).expect("the gauge reaches these speeds");
        assert_eq!(band.max, filled(rail, gauge.mark(Strength::Toss)).top());
        assert_eq!(band.min, filled(rail, gauge.mark(Strength::Firm)).top());
        assert!(level(rail, gauge, dart.loops_above) < band.min, "it loops further up the rail");
        // A plane that glides slower than the ordinary gentlest toss: its
        // gauge starts at its slowest speed, and so does the band. The
        // slowest of all starts where no hand throws slower.
        for glider in [
            SpeedRange { slowest: 2.3, fastest: 4.9, loops_above: 6.4 },
            SpeedRange { slowest: 1.1, fastest: 4.9, loops_above: 6.4 },
        ] {
            let gauge = Gauge::for_plane(Some(&glider));
            let low = self::band(rail, gauge, &glider).expect("the gauge reaches its speeds");
            assert_eq!(low.max, rail.bottom(), "{glider:?}");
            assert!(low.min < rail.bottom() - 10.0);
        }
        let feather = SpeedRange { slowest: 0.9, fastest: 1.8, loops_above: 2.6 };
        let gauge = Gauge::for_plane(Some(&feather));
        assert_eq!(self::band(rail, gauge, &feather), None, "every throw of the gauge is too fast for it");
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
