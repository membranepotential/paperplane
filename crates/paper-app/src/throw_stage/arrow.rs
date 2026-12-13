//! The throw arrow (D118) and what a press with the plane in the hand
//! takes hold of (D117).
//!
//! The arrow starts at the plane in the hand, points where the throw goes
//! and is as long as the throw is fast. A drag of its shaft turns it, a
//! drag of its head makes it longer or shorter, a press on the plane
//! throws. This module is the geometry of that: where the arrow lies, which
//! part a press hits, and which values put the dragged part under the
//! pointer. The values live in `ThrowState` (`ThrowState::arrow`), which
//! the panel shows too: one source of truth.

use std::ops::RangeInclusive;

use egui::{Pos2, Rect, Vec2};
use paper_geom::{Angle, DVec3};

use super::settings::ThrowSettings;

/// Metres of arrow per metre per second of the throw. A throw at the
/// usual 6 m/s draws an arrow a little longer than a dart; the fastest
/// throw one of 1.5 m. The view of the hand looks along the throw, so the
/// arrow shows shortened, and a shorter one was hard to take by its shaft.
pub(super) const LENGTH_PER_SPEED: f64 = 0.06;

/// What the arrow sets: the direction and the speed of the throw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Arrow {
    pub(super) elevation: Angle,
    pub(super) heading: Angle,
    /// Metres per second.
    pub(super) speed: f64,
}

/// What the arrow may be set to in the way of throwing it stands for:
/// the ranges of its values, the speed in steps of `speed_step`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Limits {
    /// Degrees.
    pub(super) elevation: RangeInclusive<f64>,
    /// Degrees.
    pub(super) heading: RangeInclusive<f64>,
    /// Metres per second.
    pub(super) speed: RangeInclusive<f64>,
    pub(super) speed_step: f64,
}

/// The arrow of the throw `thrown` from a plane of `radius` metres: its
/// start, where the direction leaves the plane's sphere, and its tip.
pub(super) fn ends(thrown: &ThrowSettings, radius: f64) -> (DVec3, DVec3) {
    let release = thrown.params().release();
    let direction = release.velocity.normalize_or_zero();
    let start = release.position + direction * radius;
    (start, start + direction * LENGTH_PER_SPEED * thrown.speed)
}

/// The part of the arrow or the plane a press takes hold of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grip {
    /// The plane: the press throws (D117).
    Plane,
    /// The head: a drag sets the speed.
    Head,
    /// The shaft: a drag sets the direction.
    Shaft,
}

/// Where the plane and its arrow appear in the window, in points: what a
/// press on the view can take hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Targets {
    /// The centre of the plane.
    pub(super) plane: Pos2,
    /// How far from `plane` a press still hits it: the plane's size on
    /// screen, and at least half a finger.
    pub(super) plane_reach: f32,
    /// The start and the tip of the arrow, while the plane is in the hand.
    pub(super) arrow: Option<(Pos2, Pos2)>,
    /// How far from the head or the shaft a press still hits it: half a
    /// control of the screen, half a finger on a touch screen.
    pub(super) reach: f32,
}

impl Targets {
    /// The part a press at `at` takes hold of. The places overlap where
    /// the arrow leaves the plane and on a short arrow: the head wins
    /// within its place unless the plane is nearer, and between the plane
    /// and the shaft, measured to its line, the nearer wins.
    pub(super) fn grip_at(&self, at: Pos2) -> Option<Grip> {
        let to_plane = at.distance(self.plane);
        let plane = (to_plane <= self.plane_reach).then_some((Grip::Plane, to_plane));
        let Some((start, tip)) = self.arrow else { return plane.map(|(grip, _)| grip) };
        let to_head = at.distance(tip);
        if to_head <= self.reach && plane.is_none_or(|_| to_head < to_plane) {
            return Some(Grip::Head);
        }
        let to_shaft = distance_to_segment(at, start, tip);
        let shaft = (to_shaft <= self.reach).then_some((Grip::Shaft, to_shaft));
        [plane, shaft].into_iter().flatten().min_by(|(_, a), (_, b)| a.total_cmp(b)).map(|(grip, _)| grip)
    }

    /// Where a press on `grip` hits it, for tests and the browser's test
    /// interface: a square around the plane, the head, or the middle of the
    /// shaft. `None` for a part that is not there.
    pub(super) fn target(&self, grip: Grip) -> Option<Rect> {
        let square = |centre: Pos2, reach: f32| Rect::from_center_size(centre, Vec2::splat(2.0 * reach));
        match (grip, self.arrow) {
            (Grip::Plane, _) => Some(square(self.plane, self.plane_reach)),
            (Grip::Head, Some((_, tip))) => Some(square(tip, self.reach)),
            (Grip::Shaft, Some((start, tip))) => Some(square(start.lerp(tip, 0.5), self.reach)),
            (Grip::Head | Grip::Shaft, None) => None,
        }
    }

    /// How a press at `at` holds `grip`: the point of the arrow it took
    /// hold of, from its start (0) to its tip (1), and how far that point
    /// lies from the pointer. `from` is the arrow at the press.
    pub(super) fn hold(&self, grip: Grip, at: Pos2, from: Arrow) -> Hold {
        let (start, tip) = self.arrow.unwrap_or((self.plane, self.plane));
        let along = match grip {
            Grip::Plane => 0.0,
            Grip::Head => 1.0,
            Grip::Shaft => {
                let shaft = tip - start;
                let length = shaft.length_sq();
                if length <= f32::EPSILON { 1.0 } else { ((at - start).dot(shaft) / length).clamp(0.0, 1.0) }
            }
        };
        Hold { grip, along: f64::from(along), offset: start.lerp(tip, along) - at, from }
    }
}

fn distance_to_segment(at: Pos2, from: Pos2, to: Pos2) -> f32 {
    let line = to - from;
    let length = line.length_sq();
    let t = if length <= f32::EPSILON { 0.0 } else { ((at - from).dot(line) / length).clamp(0.0, 1.0) };
    at.distance(from + line * t)
}

/// A press that holds the plane or the arrow ([`Targets::hold`]): the
/// part, the point of the arrow it took hold of, from its start (0) to its
/// tip (1), how far that point lay from the pointer, so that the arrow does
/// not jump when the drag starts, and the arrow as it was at the press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hold {
    pub(super) grip: Grip,
    pub(super) along: f64,
    pub(super) offset: Vec2,
    pub(super) from: Arrow,
}

/// The arrow a drag of `hold` to `at` sets, from `now`: the one whose held
/// point lies nearest the pointer on screen, within `limits`. The shaft
/// turns the arrow at whole degrees; the head changes the speed in steps
/// of the limits. A tie keeps the values nearest `now`, so the arrow does
/// not flip between two directions that look the same.
///
/// `thrown` makes a throw of an arrow, `to_screen` projects a point of the
/// world into the window, `radius` is the plane's.
pub(super) fn dragged(
    hold: Hold,
    at: Pos2,
    now: Arrow,
    limits: &Limits,
    thrown: impl Fn(Arrow) -> ThrowSettings,
    to_screen: impl Fn(DVec3) -> Option<Pos2>,
    radius: f64,
) -> Arrow {
    let wanted = at + hold.offset;
    let miss = |arrow: Arrow| {
        let (start, tip) = ends(&thrown(arrow), radius);
        to_screen(start.lerp(tip, hold.along)).map_or(f32::INFINITY, |shown| shown.distance(wanted))
    };
    // A point on screen per degree or per step weighs as much as this
    // many points: enough to break a tie, too little to matter otherwise.
    const TIE: f32 = 0.01;
    let candidates: Vec<Arrow> = match hold.grip {
        Grip::Shaft => whole_degrees(&limits.elevation)
            .flat_map(|elevation| whole_degrees(&limits.heading).map(move |heading| (elevation, heading)))
            .map(|(elevation, heading)| Arrow {
                elevation: Angle::from_degrees(elevation),
                heading: Angle::from_degrees(heading),
                ..now
            })
            .collect(),
        Grip::Head => steps(&limits.speed, limits.speed_step).map(|speed| Arrow { speed, ..now }).collect(),
        Grip::Plane => return now,
    };
    let away = |arrow: &Arrow| {
        let degrees = (arrow.elevation.degrees() - now.elevation.degrees()).abs()
            + (arrow.heading.degrees() - now.heading.degrees()).abs();
        (degrees + (arrow.speed - now.speed).abs() / limits.speed_step) as f32
    };
    candidates
        .into_iter()
        .map(|arrow| (miss(arrow) + TIE * away(&arrow), arrow))
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
        .map_or(now, |(_, arrow)| arrow)
}

/// The whole degrees of `range`.
fn whole_degrees(range: &RangeInclusive<f64>) -> impl Iterator<Item = f64> + Clone + use<> {
    let (low, high) = (range.start().ceil() as i32, range.end().floor() as i32);
    (low..=high).map(f64::from)
}

/// The values of `range` in steps of `step` from its start, its end too.
fn steps(range: &RangeInclusive<f64>, step: f64) -> impl Iterator<Item = f64> + use<> {
    let (low, high) = (*range.start(), *range.end());
    let count = ((high - low) / step).floor() as usize;
    (0..=count).map(move |at| round_to(low + at as f64 * step, step)).chain(std::iter::once(high))
}

/// `value` rounded to a multiple of `step`, as a number field shows it.
fn round_to(value: f64, step: f64) -> f64 {
    (value / step).round() * step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::throw_stage::settings::ReleaseAngles;

    fn targets() -> Targets {
        // The arrow starts at the edge of the plane's sphere.
        let plane = Pos2::new(100.0, 100.0);
        Targets {
            plane,
            plane_reach: 30.0,
            arrow: Some((Pos2::new(130.0, 100.0), Pos2::new(200.0, 100.0))),
            reach: 22.0,
        }
    }

    #[test]
    fn a_press_takes_the_plane_the_head_or_the_shaft_and_nothing_beside_them() {
        let arrow = targets();
        assert_eq!(arrow.grip_at(Pos2::new(105.0, 95.0)), Some(Grip::Plane));
        assert_eq!(arrow.grip_at(Pos2::new(195.0, 110.0)), Some(Grip::Head));
        assert_eq!(arrow.grip_at(Pos2::new(150.0, 115.0)), Some(Grip::Shaft));
        assert_eq!(arrow.grip_at(Pos2::new(150.0, 130.0)), None, "beside the shaft");
        assert_eq!(arrow.grip_at(Pos2::new(230.0, 100.0)), None, "beyond the head");
        // Where the places overlap, the nearest part wins: the shaft where
        // it leaves the plane, the head of a short arrow.
        assert_eq!(arrow.grip_at(Pos2::new(125.0, 103.0)), Some(Grip::Shaft));
        let short = Targets { arrow: Some((Pos2::new(115.0, 100.0), Pos2::new(130.0, 100.0))), ..arrow };
        assert_eq!(short.grip_at(Pos2::new(129.0, 100.0)), Some(Grip::Head));
        assert_eq!(short.grip_at(Pos2::new(103.0, 100.0)), Some(Grip::Plane));
        // Without the arrow, in flight or at rest, only the plane takes a press.
        let alone = Targets { arrow: None, ..arrow };
        assert_eq!(alone.grip_at(Pos2::new(195.0, 100.0)), None);
        assert_eq!(alone.grip_at(Pos2::new(110.0, 100.0)), Some(Grip::Plane));
    }

    /// A side view: x of the world to the right, y up, 100 points a metre.
    fn side_view(point: DVec3) -> Option<Pos2> {
        Some(Pos2::new((point.x * 100.0) as f32, (-point.y * 100.0) as f32))
    }

    fn thrown(arrow: Arrow) -> ThrowSettings {
        let angles = ReleaseAngles { elevation: arrow.elevation, heading: arrow.heading, ..ReleaseAngles::default() };
        ThrowSettings { speed: arrow.speed, angles }
    }

    fn limits() -> Limits {
        Limits { elevation: -10.0..=60.0, heading: -30.0..=30.0, speed: 2.0..=25.0, speed_step: 0.1 }
    }

    #[test]
    fn the_held_point_follows_the_pointer_in_whole_degrees_and_steps_of_speed() {
        let now = Arrow { elevation: Angle::ZERO, heading: Angle::ZERO, speed: 10.0 };
        let (start, tip) = ends(&thrown(now), 0.1);
        let shown = |point| side_view(point).expect("in sight");
        // The head, dragged a quarter of the arrow further along it.
        let hold = Hold { grip: Grip::Head, along: 1.0, offset: Vec2::ZERO, from: now };
        let longer = shown(tip) + (shown(tip) - shown(start)) * 0.25;
        let set = dragged(hold, longer, now, &limits(), thrown, side_view, 0.1);
        assert_eq!(set.speed, 12.5, "{set:?}");
        assert_eq!((set.elevation, set.heading), (now.elevation, now.heading), "the head keeps the direction");
        // The shaft, held in its middle, turned 20 degrees up about the start.
        let hold = Hold { grip: Grip::Shaft, along: 0.5, offset: Vec2::ZERO, from: now };
        let up = thrown(Arrow { elevation: Angle::from_degrees(20.0), ..now });
        let (start_up, tip_up) = ends(&up, 0.1);
        let set = dragged(hold, shown(start_up.lerp(tip_up, 0.5)), now, &limits(), thrown, side_view, 0.1);
        assert_eq!(set.elevation.degrees().round(), 20.0, "{set:?}");
        assert_eq!(set.speed, now.speed, "the shaft keeps the speed");
        // Beyond the limits the arrow stops at them.
        let hold = Hold { grip: Grip::Head, along: 1.0, offset: Vec2::ZERO, from: now };
        let set = dragged(hold, shown(tip) + Vec2::new(5000.0, 0.0), now, &limits(), thrown, side_view, 0.1);
        assert_eq!(set.speed, 25.0);
    }
}
