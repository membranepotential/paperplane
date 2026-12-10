//! The balance drawing (D18 "The three drawings"): the plane's length as a
//! bar from tail to nose, with its centre of mass and the points where the
//! lift acts, the verdict in words, and the trim angle and the glide speed
//! as readouts. Every value is `paper_flight::Balance`'s.
//!
//! The drawing respects the limits of validity that `Balance` states. It
//! shows two points of lift, because one would mislead: the neutral point
//! of small angles, where linear theory puts it, and the one at the angle
//! the plane glides at, which lies behind the centre of mass or the plane
//! would not balance. The verdict comes from the trim
//! (`Balance::verdict`), never from which side of a neutral point the
//! centre of mass lies on.

use egui::{Align2, Pos2, Rect, Stroke, Ui};
use paper_flight::{Balance, BalanceVerdict};

use super::text;
use crate::screen::MarkKind;
use crate::ui::pen::Pen;
use crate::ui::registry::{self, TestId};
use crate::ui::theme;
use crate::ui::widgets::{self, Canvas, Tone, Unit};

/// Height of the drawing, in points: a row of text above the bar and two
/// below it.
const HEIGHT: f32 = 96.0;
/// The bar stands this far below the top of the drawing.
const BAR: f32 = 38.0;
/// How long the ticks of the two points of lift are: the lower one's name
/// stands a row further down.
const TICKS: (f32, f32) = (10.0, 26.0);

/// Where the points of `balance` stand on a bar across `bar`: the tail at
/// its left end, the nose at its right, as the plane flies to the right in
/// the flight record.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Places {
    centre_of_mass: f32,
    /// The neutral point at small angles of attack.
    small_angles: Option<f32>,
    /// The neutral point at the trim angle.
    glide: Option<f32>,
}

impl Places {
    fn of(balance: &Balance, bar: egui::Rangef) -> Places {
        let length = balance.length().max(f64::EPSILON);
        let at = |x: f64| egui::lerp(bar, ((x - balance.tail) / length).clamp(0.0, 1.0) as f32);
        Places {
            centre_of_mass: at(balance.center_of_mass),
            small_angles: balance.neutral_point.map(at),
            glide: balance.trim.and_then(|trim| trim.neutral_point).map(at),
        }
    }
}

/// Draws the balance of a plane. Test names: `balance` for the drawing,
/// `balance-mass`, `balance-lift` and `balance-glide-lift` for its points.
pub fn show(ui: &mut Ui, balance: &Balance) {
    widgets::panel_title(ui, text::BALANCE);
    let canvas = widgets::graph_paper(ui, HEIGHT);
    registry::record(ui, TestId::new("balance"), &canvas.response, true);
    let bar = canvas.rect.x_range().shrink(theme::SPACE_6);
    let y = canvas.painter.round_to_pixel_center(canvas.rect.top() + BAR);
    let places = Places::of(balance, bar);
    Pen::INK_BOLD.paint(&canvas.painter, &[Pos2::new(bar.min, y), Pos2::new(bar.max, y)]);
    canvas.label(Pos2::new(bar.min, y - theme::SPACE_1), Align2::CENTER_BOTTOM, text::TAIL);
    canvas.label(Pos2::new(bar.max, y - theme::SPACE_1), Align2::CENTER_BOTTOM, text::NOSE);

    let below = |x: f32, length: f32, anchor: Align2, name: &'static str, id: &'static str, stroke: Stroke| {
        let x = canvas.painter.round_to_pixel_center(x);
        canvas.painter.vline(x, y..=(y + length), stroke);
        named(&canvas, Pos2::new(x, y + length + theme::SPACE_1 / 2.0), anchor, name);
        registry::record_rect(ui, TestId::new(id), Rect::from_x_y_ranges((x - 0.5)..=(x + 0.5), y..=(y + length)));
    };
    if let Some(x) = places.glide {
        // Its name stands on the side away from the other tick, which
        // reaches down past it.
        let anchor = match places.small_angles {
            Some(other) if other < x => Align2::LEFT_TOP,
            Some(_) => Align2::RIGHT_TOP,
            None => Align2::CENTER_TOP,
        };
        let stroke = Stroke::new(theme::ICON_STROKE, theme::INK);
        below(x, TICKS.0, anchor, text::LIFT_IN_THE_GLIDE, "balance-glide-lift", stroke);
    }
    if let Some(x) = places.small_angles {
        let stroke = Stroke::new(theme::ICON_STROKE, theme::PENCIL);
        below(x, TICKS.1, Align2::CENTER_TOP, text::LIFT_AT_SMALL_ANGLES, "balance-lift", stroke);
    }
    let mass = Pos2::new(places.centre_of_mass, y);
    widgets::paint_mark(&canvas.painter, mass, MarkKind::SnapTarget);
    registry::record_rect(ui, TestId::new("balance-mass"), Rect::from_center_size(mass, egui::Vec2::splat(2.0)));
    let above = Pos2::new(mass.x, y - theme::SNAP_MARK_RADIUS - theme::SPACE_1 - theme::TEXT_SMALL);
    named(&canvas, above, Align2::CENTER_BOTTOM, text::CENTRE_OF_MASS);

    let verdict = balance.verdict();
    let tone = match verdict {
        BalanceVerdict::Balanced => Tone::Guide,
        BalanceVerdict::NoseHeavy | BalanceVerdict::TailHeavy => Tone::Problem,
    };
    widgets::verdict(ui, text::verdict(verdict), tone);
    let or_none = |value: Option<String>| value.unwrap_or_else(|| text::NO_VALUE.to_owned());
    let trim = balance.trim;
    let glide = trim.and_then(|trim| trim.glide);
    widgets::number_readout(
        ui,
        text::TRIM_ANGLE,
        &or_none(trim.map(|trim| Unit::Degrees.format(trim.angle_of_attack.degrees()))),
    );
    let steady = or_none(glide.map(|glide| text::glide(glide.speed, glide.descent)));
    widgets::number_readout(ui, text::steady_flight(verdict), &steady);
}

/// A name on the drawing at `at`, moved sideways until all of it is on the
/// paper.
fn named(canvas: &Canvas, at: Pos2, anchor: Align2, name: &str) {
    let font = egui::FontId::proportional(theme::TEXT_SMALL);
    let width = canvas.painter.layout_no_wrap(name.to_owned(), font, theme::PENCIL).size().x;
    let left = match anchor.x() {
        egui::Align::Min => at.x,
        egui::Align::Center => at.x - width / 2.0,
        egui::Align::Max => at.x - width,
    };
    let room = canvas.rect.x_range().shrink(theme::SPACE_1);
    let shift = (room.min - left).max(0.0) - (left + width - room.max).max(0.0);
    canvas.label(Pos2::new(at.x + shift, at.y), anchor, name);
}

#[cfg(test)]
mod tests {
    use paper_flight::{Glide, Trim};
    use paper_geom::Angle;

    use super::*;

    fn dart() -> Balance {
        let glide = Glide { speed: 8.0, descent: Angle::from_degrees(15.0) };
        let trim = Trim { angle_of_attack: Angle::from_degrees(4.0), glide: Some(glide), neutral_point: Some(-0.02) };
        Balance {
            nose: 0.10,
            tail: -0.18,
            center_of_mass: 0.0,
            neutral_point: Some(0.01),
            stall_angle: Some(Angle::from_degrees(12.0)),
            trim: Some(trim),
        }
    }

    #[test]
    fn the_points_stand_on_the_bar_by_their_place_along_the_plane() {
        let bar = egui::Rangef::new(20.0, 300.0);
        let places = Places::of(&dart(), bar);
        // 28 cm from 20 to 300 points: a centimetre is 10 points.
        assert!((places.centre_of_mass - 200.0).abs() < 1e-3, "{places:?}");
        assert!((places.small_angles.expect("it lifts") - 210.0).abs() < 1e-3);
        assert!((places.glide.expect("it glides") - 180.0).abs() < 1e-3);
        // The plane's own limits: the nose is the right end, the tail the left.
        let ends = Balance { center_of_mass: 0.10, neutral_point: Some(-0.18), ..dart() };
        let places = Places::of(&ends, bar);
        assert_eq!((places.centre_of_mass, places.small_angles), (300.0, Some(20.0)));
    }

    #[test]
    fn a_plane_without_lift_or_trim_shows_only_what_it_has() {
        let bar = egui::Rangef::new(0.0, 100.0);
        let flat = Balance { neutral_point: None, trim: None, ..dart() };
        let places = Places::of(&flat, bar);
        assert_eq!((places.small_angles, places.glide), (None, None));
        assert_eq!(flat.verdict(), BalanceVerdict::TailHeavy);
        // A plane of no length: nothing divides by zero.
        let point = Balance { nose: 0.0, tail: 0.0, ..dart() };
        assert!(Places::of(&point, bar).centre_of_mass.is_finite());
    }
}
