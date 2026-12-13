//! Handles on the shaped plane (D128): in the Shape step, a dot by a fold
//! that opens or by a bend, dragged around the line to set its angle.
//!
//! A handle is a second hold on the value of a slider, never a value of its
//! own (request 181): it is derived from the plane and the program, and a
//! drag of it gives the command the slider gives.
//!
//! Where a handle sits and how it turns is asked of the engine, not worked
//! out from its rules: the plane is shaped once more with the slider's
//! value 10° away. The side of the line whose paper moves between the two
//! shapes is the side the handle sits on, and the two places of the handle
//! give the circle it moves on and how far it turns per degree.

use std::ops::RangeInclusive;

use egui::Pos2;
use paper_fold::PlaneGeometry;
use paper_geom::{DVec2, DVec3};

use super::orient::on_plane;
use crate::view::Bounds;

/// How far the value is changed for the second shape, in degrees: far
/// enough that the paper beside the line moves by much more than the
/// paper's thickness, by which stacked layers stand apart.
pub const PROBE: f64 = 10.0;

/// How far from its line the paper is probed for the side that moves, on
/// the sheet, in metres: the first of these that lies on paper. Near, so
/// that the point lies on the panel next to the line.
const OFFSETS: [f64; 3] = [0.005, 0.0025, 0.001];

/// How far the dot stands from its line, in metres, on the plane of the
/// paper that moves: on the dart about 55 points on a desktop and 30 on a
/// phone, so that the dots of the keel and the two wings, whose lines meet
/// at the nose, stand apart and their circles show large enough to aim
/// along. A dot may stand beyond the edge of a narrow flap.
const RADIUS: f64 = 0.04;

/// A point of another layer lies on the line where it is nearer to it than
/// this, in metres: a few thicknesses of paper.
const ON_LINE: f64 = 1e-3;

/// The share of a line kept off at each end: a point at the very end of a
/// crease may lie on no panel.
const INSET: f64 = 0.05;

/// A line shorter than this on the sheet carries no handle, in metres.
const SHORTEST: f64 = 0.002;

/// A side of the line moves where the point beside it moves farther than
/// this share of its distance from the line: the probe's 10° move it by 17 %.
const MOVES: f64 = 0.05;

/// The line counts as staying where its ends move by less than this
/// between the two shapes, in metres: a few thicknesses of paper.
const STAYS: f64 = 5e-4;

/// The arc that shows the angle is drawn in pieces of this many degrees.
const ARC_STEP: f64 = 3.0;

/// What a handle sets: the value of one slider of the Shape step.
#[derive(Debug, Clone, PartialEq)]
pub enum Sets {
    /// The angle of the folds at these steps: one, or a pair shaped alike.
    Hinge(Vec<usize>),
    /// The signed angle of these bends: one, or a mirrored pair.
    Bend(Vec<usize>),
}

/// The circle a handle moves on as the value it sets changes, in the
/// plane's frame: about the line of its fold or bend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swing {
    centre: DVec3,
    /// Along the line, of length 1.
    axis: DVec3,
    /// From the centre toward the handle at `value`, of length 1, square
    /// to `axis`.
    out: DVec3,
    radius: f64,
    /// The value the plane had when the circle was found, in degrees.
    value: f64,
    /// How far the handle turns about `axis` per degree of the value, in
    /// radians, with its sign.
    turn: f64,
}

impl Swing {
    /// Where the handle is with the value at `value`.
    pub fn at(&self, value: f64) -> DVec3 {
        let angle = (value - self.value) * self.turn;
        self.centre + (self.out * angle.cos() + self.axis.cross(self.out) * angle.sin()) * self.radius
    }

    /// The value the plane had when the circle was found, in degrees.
    pub fn value(&self) -> f64 {
        self.value
    }

    /// The centre of the circle, on the line.
    pub fn centre(&self) -> DVec3 {
        self.centre
    }

    /// The arc from the handle's place at `from` to its place at `to`.
    pub fn arc(&self, from: f64, to: f64) -> Vec<DVec3> {
        let pieces = ((to - from).abs() / ARC_STEP).ceil().max(1.0) as usize;
        (0..=pieces).map(|piece| self.at(from + (to - from) * piece as f64 / pieces as f64)).collect()
    }
}

/// A handle of the plane as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    pub sets: Sets,
    /// The line it turns about, on the plane: its two ends.
    pub line: [DVec3; 2],
    pub swing: Swing,
}

impl Handle {
    /// Where the dot is, with the value the plane had when it was found.
    pub fn dot(&self) -> DVec3 {
        self.swing.at(self.swing.value)
    }
}

/// A handle in the pointer's hold, as it was when pressed: its circle stays,
/// and so does what the camera frames, so that only the paper moves under
/// the pointer (D92).
#[derive(Debug, Clone, PartialEq)]
pub struct Holding {
    pub handle: Handle,
    pub framed: Bounds,
}

/// The circle of the handle on the line of a fold or a bend, whose
/// `segments` of the sheet are one per layer: found on the longest whose
/// paper on one side moves between `now`, the plane with the value at
/// `value`, and `tried`, the plane with the value at `probe`. Also the ends
/// of the line on the plane, over every layer that lies on it: the dot
/// stands at its middle. `None` where no side moves, as for a fold whose
/// layers turn as one body with the rest.
pub fn swing(
    now: &PlaneGeometry,
    tried: &PlaneGeometry,
    segments: &[(DVec2, DVec2)],
    value: f64,
    probe: f64,
) -> Option<(Swing, [DVec3; 2])> {
    if value == probe {
        return None;
    }
    let inset = |(from, to): (DVec2, DVec2)| [from + (to - from) * INSET, to - (to - from) * INSET];
    let mut longest = segments.to_vec();
    longest.sort_by(|a, b| (b.1 - b.0).length().total_cmp(&(a.1 - a.0).length()));
    let (start, axis, out, turned) = longest.into_iter().find_map(|segment| moving_side(now, tried, segment))?;
    let foot = |point: DVec3| start + axis * (point - start).dot(axis);
    // The span of the line over every layer that lies on it.
    let ends = segments.iter().flat_map(|&segment| inset(segment)).filter_map(|end| on_plane(now.panels(), end));
    let along = ends.filter(|&end| end.distance(foot(end)) < ON_LINE).map(|end| (end - start).dot(axis));
    let (low, high) = along.fold((0.0, 0.0), |(low, high): (f64, f64), at| (low.min(at), high.max(at)));
    let angle = axis.dot(out.cross(turned)).atan2(out.dot(turned));
    let centre = start + axis * ((low + high) / 2.0);
    let swing = Swing { centre, axis, out, radius: RADIUS, value, turn: angle / (probe - value) };
    Some((swing, [start + axis * low, start + axis * high]))
}

/// On one segment of the sheet, the line on the plane, as a point of it and
/// its direction, if it stays where it is between `now` and `tried`; and of
/// the side that moves, the direction from the line to its paper in each.
fn moving_side(
    now: &PlaneGeometry,
    tried: &PlaneGeometry,
    (from, to): (DVec2, DVec2),
) -> Option<(DVec3, DVec3, DVec3, DVec3)> {
    let along = to - from;
    let length = along.length();
    if length < SHORTEST {
        return None;
    }
    let ends = [from + along * INSET, to - along * INSET];
    let [start, end] = ends.map(|end| on_plane(now.panels(), end));
    let (start, end) = (start?, end?);
    // The line must stay where it is: the handle turns about it.
    let stays = ends
        .iter()
        .zip([start, end])
        .all(|(&end, here)| on_plane(tried.panels(), end).is_some_and(|there| there.distance(here) < STAYS));
    let axis = (end - start).try_normalize().filter(|_| stays)?;
    let from_line = |point: DVec3| point - (start + axis * (point - start).dot(axis));
    let (middle, across) = ((from + to) / 2.0, along.perp() / length);
    OFFSETS.iter().find_map(|&offset| {
        let side = |sign: f64| {
            let at = middle + across * (sign * offset);
            Some((on_plane(now.panels(), at)?, on_plane(tried.panels(), at)?))
        };
        let moved = |(here, there): &(DVec3, DVec3)| here.distance(*there);
        let (here, there) = [side(1.0), side(-1.0)]
            .into_iter()
            .flatten()
            .filter(|ends| moved(ends) > offset * MOVES)
            .max_by(|a, b| moved(a).total_cmp(&moved(b)))?;
        Some((start, axis, from_line(here).try_normalize()?, from_line(there).try_normalize()?))
    })
}

/// The value of `range`, in whole degrees, whose place on `swing` shows
/// nearest to `pointer` in the window; of two as near, the one nearer to
/// the value the circle was found at. `to_window` places a point of the
/// plane's frame in the window.
pub fn value_at(
    swing: &Swing,
    range: RangeInclusive<f64>,
    to_window: impl Fn(DVec3) -> Option<Pos2>,
    pointer: Pos2,
) -> Option<f64> {
    let (low, high) = (range.start().ceil() as i32, range.end().floor() as i32);
    let shown =
        (low..=high).map(f64::from).filter_map(|value| Some((value, to_window(swing.at(value))?.distance(pointer))));
    let off = |value: f64| (value - swing.value).abs();
    shown.min_by(|a, b| a.1.total_cmp(&b.1).then(off(a.0).total_cmp(&off(b.0)))).map(|(value, _)| value)
}

/// How far `pointer` is from `handle` in the window: from its dot or from
/// its line, whichever is nearer.
pub fn distance(handle: &Handle, to_window: impl Fn(DVec3) -> Option<Pos2>, pointer: Pos2) -> Option<f32> {
    let dot = to_window(handle.dot())?.distance(pointer);
    let [start, end] = handle.line.map(&to_window);
    let line = start.zip(end).map_or(f32::INFINITY, |(start, end)| {
        let along = end - start;
        let share = ((pointer - start).dot(along) / along.length_sq().max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
        pointer.distance(start + along * share)
    });
    Some(dot.min(line))
}

#[cfg(test)]
mod tests {
    use paper_fold::{Preset, build};

    use super::*;

    /// A plane turned by `angle` radians about the line through `point`
    /// along `axis` on the paper on one side: here a sheet laid flat,
    /// folded along the line `x = 0.1` of the sheet.
    fn sheet_folded(angle: f64) -> PlaneGeometry {
        let paper = paper_fold::Paper::A4_80;
        let flat = |x0: f64, x1: f64, turn: f64| {
            let place = |x: f64, y: f64| {
                let from_line = x - 0.1;
                DVec3::new(0.1 + from_line * turn.cos(), from_line * turn.sin(), y)
            };
            let corners = [(x0, 0.0), (x1, 0.0), (x1, 0.2), (x0, 0.2)];
            let outline = corners.iter().map(|&(x, y)| place(x, y)).collect();
            let paper_points = corners.iter().map(|&(x, y)| DVec2::new(x, y)).collect();
            paper_fold::Panel::new(outline, paper_points, 0).expect("a panel")
        };
        PlaneGeometry::new(paper, vec![flat(0.0, 0.1, 0.0), flat(0.1, 0.21, angle)])
    }

    /// The handle sits on the side that moves, turns as much as the paper
    /// does per degree, and comes back to its place at the value it has.
    #[test]
    fn a_handle_turns_with_the_paper_beside_its_line() {
        let degree = 1f64.to_radians();
        let (now, tried) = (sheet_folded(30.0 * degree), sheet_folded(40.0 * degree));
        let line = [(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2))];
        let (swing, ends) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
        assert!(ends[0].distance(DVec3::new(0.1, 0.0, 0.01)) < 1e-9, "{ends:?}");
        let handle = Handle { sets: Sets::Hinge(vec![0]), line: ends, swing };
        assert!(handle.dot().x > 0.1, "on the side that moves: {}", handle.dot());
        for value in [0.0, 30.0, 90.0, 180.0] {
            let wanted = sheet_folded(value * degree);
            let wanted = on_plane(wanted.panels(), DVec2::new(0.1 + RADIUS, 0.1)).expect("on it");
            let at = swing.at(value);
            assert!(at.distance(wanted) < 1e-9, "at {value}°: {at} against {wanted}");
        }
    }

    /// The pointer is followed to the value whose place shows nearest, in
    /// whole degrees and inside the range.
    #[test]
    fn the_value_follows_the_pointer_around_the_circle() {
        let degree = 1f64.to_radians();
        let (now, tried) = (sheet_folded(30.0 * degree), sheet_folded(40.0 * degree));
        let line = [(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2))];
        let (swing, _) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
        // Seen along the line: x across, y up, a metre a thousand points.
        let to_window = |at: DVec3| Some(Pos2::new((at.x * 1000.0) as f32, (-at.y * 1000.0) as f32));
        let pointer = |value: f64| to_window(swing.at(value)).expect("shows");
        assert_eq!(value_at(&swing, 0.0..=180.0, to_window, pointer(72.4)), Some(72.0));
        let beyond = to_window(swing.at(200.0)).expect("shows");
        assert_eq!(value_at(&swing, 0.0..=180.0, to_window, beyond), Some(180.0));
        assert_eq!(value_at(&swing, -45.0..=45.0, to_window, pointer(120.0)), Some(45.0));
    }

    /// Paper that turns with the rest gives no handle: no side moves.
    #[test]
    fn a_line_whose_sides_stay_has_no_handle() {
        let plane = build(&Preset::ClassicDart.program()).expect("the dart shapes");
        let line = [(DVec2::new(0.105, 0.0), DVec2::new(0.105, 0.297))];
        assert_eq!(swing(&plane, &plane, &line, 90.0, 80.0), None);
    }
}
