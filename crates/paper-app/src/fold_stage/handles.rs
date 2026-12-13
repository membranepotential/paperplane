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
//!
//! Between two findings, as while a slider is dragged, a handle follows the
//! paper as drawn ([`Handle::moved`]): its line and its dot are points of
//! the sheet, placed again on the shape of the frame, which costs no
//! shaping.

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

/// How far the dot stands from its line at most, in metres, on the plane
/// of the paper that moves: on the dart about 55 points on a desktop, so
/// that the circles show large enough to aim along. Where the flat paper
/// beside the line is narrower, the dot stands nearer: at the largest of
/// these shares of it that still lies on that paper, down to 2 mm. Where
/// none does, the dot stands on the paper that showed the side that moves,
/// by the middle of the line: a fold never loses its dot (review of the
/// screens fix rounds, finding 3). A dot never stands off the paper.
const RADIUS: f64 = 0.04;
const RADII: [f64; 8] = [1.0, 0.75, 0.5, 0.35, 0.25, 0.15, 0.1, 0.05];

/// The places along its line a dot may take, on the sheet: so many steps
/// between the ends of the line, kept off by `INSET`.
const PLACES: usize = 10;

/// A point of another layer lies on the line where it is nearer to it than
/// this, in metres: a few thicknesses of paper.
pub const ON_LINE: f64 = 1e-3;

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

/// A place a dot may take beside its line: the foot of its circle on the
/// line, how far the dot stands from it, and the point of the sheet under
/// the dot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    centre: DVec3,
    radius: f64,
    on_sheet: DVec2,
}

/// Where a handle is fastened to the paper: its line by two points of the
/// sheet, and the span of the line drawn, along it from the first point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fastened {
    line: [DVec2; 2],
    span: [f64; 2],
}

/// A handle of the plane as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    pub sets: Sets,
    /// The line it turns about, on the plane: its two ends.
    pub line: [DVec3; 2],
    /// Its circle, about the place it takes.
    pub swing: Swing,
    /// The places its dot may take, each on the paper beside the line,
    /// nearest to the middle of the line first. Never empty.
    pub places: Vec<Place>,
    pub fastened: Fastened,
}

impl Handle {
    /// Where the dot is, with the value the plane had when it was found.
    pub fn dot(&self) -> DVec3 {
        self.swing.at(self.swing.value)
    }

    /// The handle as found, placed again on `now`, the plane as drawn,
    /// with the value at `value` (D128): its line and its dots stand where
    /// their points of the sheet lie now, so they stay on the paper while a
    /// slider moves it, and nothing is shaped for it. The circle turns as
    /// much per degree as when it was found. A place whose point lies on no
    /// paper now is left out; the handle stays as it was where none is
    /// left.
    pub fn moved(&self, now: &PlaneGeometry, value: f64) -> Handle {
        let at = |sheet: DVec2| on_plane(now.panels(), sheet);
        let [start, end] = self.fastened.line.map(at);
        let Some((start, axis)) = start.zip(end).and_then(|(start, end)| Some((start, (end - start).try_normalize()?)))
        else {
            return self.clone();
        };
        let foot = |point: DVec3| start + axis * (point - start).dot(axis);
        let mut out = None;
        let places: Vec<Place> = self
            .places
            .iter()
            .filter_map(|place| {
                let dot = at(place.on_sheet)?;
                out = out.or_else(|| (dot - foot(dot)).try_normalize());
                Some(Place { centre: foot(dot), ..*place })
            })
            .collect();
        let (Some(first), Some(out)) = (places.first(), out) else { return self.clone() };
        let swing = Swing { centre: first.centre, axis, out, radius: first.radius, value, ..self.swing };
        let line = self.fastened.span.map(|along| start + axis * along);
        Handle { sets: self.sets.clone(), line, swing, places, fastened: self.fastened }
    }

    /// The handle with its dot at `place`.
    fn placed(&self, place: Place) -> Handle {
        let swing = Swing { centre: place.centre, radius: place.radius, ..self.swing };
        Handle { swing, ..self.clone() }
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

/// What [`swing`] finds: the circle, the ends of the line, the places of
/// the dot, where it is fastened to the paper, and the segment of the
/// sheet it stands on.
pub type Found = (Swing, [DVec3; 2], Vec<Place>, Fastened, (DVec2, DVec2));

/// The circle of the handle on the line of a fold or a bend, whose
/// `segments` of the sheet are one per layer: found on the longest whose
/// paper on one side moves between `now`, the plane with the value at
/// `value`, and `tried`, the plane with the value at `probe`. Also the ends
/// of the line on the plane, over every layer that lies on it, and the
/// places the dot may take, the one nearest the middle of that span first:
/// the swing stands there; and the segment it was found on. `None` where
/// no side moves, as for a fold whose layers turn as one body with the
/// rest, or where no paper beside the line can carry the dot.
pub fn swing(
    now: &PlaneGeometry,
    tried: &PlaneGeometry,
    segments: &[(DVec2, DVec2)],
    value: f64,
    probe: f64,
) -> Option<Found> {
    if value == probe {
        return None;
    }
    let inset = |(from, to): (DVec2, DVec2)| [from + (to - from) * INSET, to - (to - from) * INSET];
    let mut longest = segments.to_vec();
    longest.sort_by(|a, b| (b.1 - b.0).length().total_cmp(&(a.1 - a.0).length()));
    let side = longest.into_iter().find_map(|segment| moving_side(now, tried, segment))?;
    let Side { start, axis, out, turned, .. } = side;
    let foot = |point: DVec3| start + axis * (point - start).dot(axis);
    // The span of the line over every layer that lies on it.
    let ends = segments.iter().flat_map(|&segment| inset(segment)).filter_map(|end| on_plane(now.panels(), end));
    let along = ends.filter(|&end| end.distance(foot(end)) < ON_LINE).map(|end| (end - start).dot(axis));
    let (low, high) = along.fold((0.0, 0.0), |(low, high): (f64, f64), at| (low.min(at), high.max(at)));
    let angle = axis.dot(out.cross(turned)).atan2(out.dot(turned));
    let places = places(now, &side, start + axis * ((low + high) / 2.0));
    let first = places.first()?;
    let swing = Swing { centre: first.centre, axis, out, radius: first.radius, value, turn: angle / (probe - value) };
    let fastened = Fastened { line: side.ends, span: [low, high] };
    Some((swing, [start + axis * low, start + axis * high], places, fastened, side.segment))
}

/// The places a dot may take beside the line of `side`: one per step along
/// its segment of the sheet, each as far from the line as the flat paper
/// of the side that moves allows, up to `RADIUS`; nearest to `middle`
/// first. A place is on that paper: its point of the sheet lies where the
/// dot stands. Where no step has room for the nearest of these, the one
/// place is where the paper beside the line was seen to move.
fn places(now: &PlaneGeometry, side: &Side, middle: DVec3) -> Vec<Place> {
    let (from, to) = side.segment;
    let mut places: Vec<Place> = (0..=PLACES)
        .filter_map(|step| {
            let on_sheet = from + (to - from) * (INSET + (1.0 - 2.0 * INSET) * step as f64 / PLACES as f64);
            let centre = on_plane(now.panels(), on_sheet)?;
            let centre = side.start + side.axis * (centre - side.start).dot(side.axis);
            let flat = |radius: f64| {
                let dot = on_plane(now.panels(), on_sheet + side.across * radius);
                dot.is_some_and(|dot| dot.distance(centre + side.out * radius) < ON_LINE)
            };
            let radius = RADII.iter().map(|share| share * RADIUS).find(|&radius| flat(radius))?;
            Some(Place { centre, radius, on_sheet: on_sheet + side.across * radius })
        })
        .collect();
    if places.is_empty() {
        let foot = side.start + side.axis * (side.here - side.start).dot(side.axis);
        let radius = (side.here - foot).length();
        places.push(Place { centre: foot, radius, on_sheet: side.seen });
    }
    places.sort_by(|a, b| a.centre.distance(middle).total_cmp(&b.centre.distance(middle)));
    places
}

/// The line of a fold or bend on one segment of the sheet, and its side
/// that moves.
struct Side {
    /// A point of the line on the plane.
    start: DVec3,
    /// The direction of the line on the plane, of length 1.
    axis: DVec3,
    /// From the line toward the paper that moves, square to `axis`, of
    /// length 1: on the plane as it is, and on the plane tried.
    out: DVec3,
    turned: DVec3,
    /// The segment on the sheet.
    segment: (DVec2, DVec2),
    /// On the sheet, square to the segment toward the paper that moves, of
    /// length 1.
    across: DVec2,
    /// The points of the sheet `start` and the other end of the line lie on.
    ends: [DVec2; 2],
    /// The point of the sheet beside the middle of the line that was seen
    /// to move, and where it lies on the plane.
    seen: DVec2,
    here: DVec3,
}

/// On one segment of the sheet, the line on the plane, if it stays where it
/// is between `now` and `tried`, and its side that moves.
fn moving_side(now: &PlaneGeometry, tried: &PlaneGeometry, (from, to): (DVec2, DVec2)) -> Option<Side> {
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
        let (sign, (here, there)) = [1.0, -1.0]
            .into_iter()
            .filter_map(|sign| Some((sign, side(sign)?)))
            .filter(|(_, ends)| moved(ends) > offset * MOVES)
            .max_by(|a, b| moved(&a.1).total_cmp(&moved(&b.1)))?;
        Some(Side {
            start,
            axis,
            out: from_line(here).try_normalize()?,
            turned: from_line(there).try_normalize()?,
            segment: (from, to),
            across: across * sign,
            ends,
            seen: middle + across * (sign * offset),
            here,
        })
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

/// How near a mouse pointer brings a handle out, in points: to its line or
/// its dot (request 162).
const NEAR: f32 = 40.0;

/// The one handle a mouse pointer at `pointer` brings out (D128): the one
/// with the nearest dot within `grab` points, where a press takes it; else
/// the nearest by its dot or its line within `NEAR` points.
pub fn shown_at(
    handles: &[Handle],
    to_window: impl Fn(DVec3) -> Option<Pos2> + Copy,
    pointer: Pos2,
    grab: f32,
) -> Option<&Handle> {
    let nearest = |apart: &dyn Fn(&Handle) -> Option<f32>, within: f32| {
        let near = handles.iter().filter_map(|handle| Some((handle, apart(handle)?)));
        near.filter(|(_, apart)| *apart <= within).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(handle, _)| handle)
    };
    nearest(&|handle| dot_distance(handle, to_window, pointer), grab)
        .or_else(|| nearest(&|handle| distance(handle, to_window, pointer), NEAR))
}

/// The handle a press at `pointer` takes, if any (D128): the one that
/// shows there, if its dot lies within `grab` points. So a press never
/// takes a dot that is not drawn, and on touch, where every dot shows, it
/// takes the nearest.
pub fn taken_at(
    handles: &[Handle],
    to_window: impl Fn(DVec3) -> Option<Pos2> + Copy,
    pointer: Pos2,
    grab: f32,
) -> Option<&Handle> {
    let shown = shown_at(handles, to_window, pointer, grab);
    shown.filter(|handle| dot_distance(handle, to_window, pointer).is_some_and(|apart| apart <= grab))
}

/// How far `pointer` is from the dot of `handle` in the window.
fn dot_distance(handle: &Handle, to_window: impl Fn(DVec3) -> Option<Pos2>, pointer: Pos2) -> Option<f32> {
    to_window(handle.dot()).map(|dot| dot.distance(pointer))
}

/// The handles with their dots placed so that neighbours stand at least
/// `apart` points from each other in the window, where their lines allow
/// it (D128): each in turn takes the first of its places that stands far
/// enough from the dots placed before it, and where none does, the place
/// farthest from them. Every place lies on the paper.
pub fn spread(handles: &[Handle], to_window: impl Fn(DVec3) -> Option<Pos2>, apart: f32) -> Vec<Handle> {
    let mut dots: Vec<Pos2> = Vec::with_capacity(handles.len());
    let mut spread = Vec::with_capacity(handles.len());
    for handle in handles {
        let room = |at: Pos2| dots.iter().map(|dot| dot.distance(at)).fold(f32::INFINITY, f32::min);
        let seen: Vec<(Place, f32)> = handle
            .places
            .iter()
            .filter_map(|&place| Some((place, room(to_window(handle.placed(place).dot())?))))
            .collect();
        let chosen = seen
            .iter()
            .find(|(_, room)| *room >= apart)
            .or_else(|| seen.iter().max_by(|a, b| a.1.total_cmp(&b.1)))
            .map(|&(place, _)| handle.placed(place));
        let handle = chosen.unwrap_or_else(|| handle.clone());
        dots.extend(to_window(handle.dot()));
        spread.push(handle);
    }
    spread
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
        flap_folded(angle, 0.21)
    }

    /// As [`sheet_folded`], with the paper that turns ending at `x = edge`.
    fn flap_folded(angle: f64, edge: f64) -> PlaneGeometry {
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
        PlaneGeometry::new(paper, vec![flat(0.0, 0.1, 0.0), flat(0.1, edge, angle)])
    }

    /// The handle sits on the side that moves, turns as much as the paper
    /// does per degree, and comes back to its place at the value it has.
    #[test]
    fn a_handle_turns_with_the_paper_beside_its_line() {
        let degree = 1f64.to_radians();
        let (now, tried) = (sheet_folded(30.0 * degree), sheet_folded(40.0 * degree));
        let line = [(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2))];
        let (swing, ends, places, fastened, _) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
        assert!(ends[0].distance(DVec3::new(0.1, 0.0, 0.01)) < 1e-9, "{ends:?}");
        let handle = Handle { sets: Sets::Hinge(vec![0]), line: ends, swing, places, fastened };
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
        let (swing, ..) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
        // Seen along the line: x across, y up, a metre a thousand points.
        let to_window = |at: DVec3| Some(Pos2::new((at.x * 1000.0) as f32, (-at.y * 1000.0) as f32));
        let pointer = |value: f64| to_window(swing.at(value)).expect("shows");
        assert_eq!(value_at(&swing, 0.0..=180.0, to_window, pointer(72.4)), Some(72.0));
        let beyond = to_window(swing.at(200.0)).expect("shows");
        assert_eq!(value_at(&swing, 0.0..=180.0, to_window, beyond), Some(180.0));
        assert_eq!(value_at(&swing, -45.0..=45.0, to_window, pointer(120.0)), Some(45.0));
    }

    /// On a flap narrower than the dot's distance, the dot stands nearer to
    /// the line, on the paper; on one narrower than the nearest of those
    /// distances it stands where the flap was seen to move, still on it:
    /// no fold loses its dot (review of the screens fix rounds, finding 3).
    #[test]
    fn a_dot_never_stands_off_the_paper() {
        let degree = 1f64.to_radians();
        let line = [(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2))];
        let cases = [(0.11, RADIUS), (0.035, 0.75 * RADIUS), (0.015, 0.35 * RADIUS), (0.005, 0.1 * RADIUS)];
        for (width, radius) in cases {
            let (now, tried) = (flap_folded(30.0 * degree, 0.1 + width), flap_folded(40.0 * degree, 0.1 + width));
            let (swing, _, places, _, _) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
            assert!(places.iter().all(|place| place.radius == radius), "on a flap {width} m wide: {places:?}");
            assert!((swing.at(30.0) - swing.centre()).length() < width, "the dot is on the flap");
        }
        let (now, tried) = (flap_folded(30.0 * degree, 0.1015), flap_folded(40.0 * degree, 0.1015));
        let (swing, _, places, _, _) = swing(&now, &tried, &line, 30.0, 40.0).expect("a flap 1.5 mm wide keeps a dot");
        assert_eq!(places.len(), 1, "{places:?}");
        let on_flap = on_plane(now.panels(), places[0].on_sheet).expect("on the paper");
        assert!(swing.at(30.0).distance(on_flap) < 1e-9, "the dot is on the flap: {places:?}");
    }

    /// A handle found on one shape and placed again on another, as while
    /// a slider moves the paper, has its dot where its point of the sheet
    /// lies now and its line where the fold is now (review of the screens
    /// fix rounds, finding 4).
    #[test]
    fn a_handle_moved_onto_a_new_shape_stays_on_its_paper() {
        let degree = 1f64.to_radians();
        let (now, tried) = (sheet_folded(30.0 * degree), sheet_folded(40.0 * degree));
        let line = [(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2))];
        let (swing, line, places, fastened, _) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
        let handle = Handle { sets: Sets::Hinge(vec![0]), line, swing, places, fastened };
        // The whole plane turned a quarter about the y axis and moved.
        let turned = |plane: &PlaneGeometry| {
            let panels = plane.panels().iter().map(|panel| {
                let outline = panel.outline().iter().map(|at| DVec3::new(at.z, at.y + 0.05, -at.x)).collect();
                paper_fold::Panel::new(outline, panel.paper_points().to_vec(), 0).expect("a panel")
            });
            PlaneGeometry::new(paper_fold::Paper::A4_80, panels.collect())
        };
        let later = turned(&sheet_folded(55.0 * degree));
        let moved = handle.moved(&later, 55.0);
        for place in &moved.places {
            let dot = on_plane(later.panels(), place.on_sheet).expect("on the paper");
            let shown = moved.placed(*place).dot();
            assert!(shown.distance(dot) < 1e-9, "the dot {shown} lies on its paper at {dot}");
        }
        let end = on_plane(later.panels(), DVec2::new(0.1, 0.01)).expect("on the line");
        assert!(moved.line[0].distance(end) < 1e-9, "{:?} against {end}", moved.line);
    }

    /// Two handles whose dots would stand on each other move apart along
    /// their lines, as far as `apart`; the first keeps its place.
    #[test]
    fn dots_too_near_each_other_move_apart_along_their_lines() {
        let degree = 1f64.to_radians();
        let (now, tried) = (sheet_folded(30.0 * degree), sheet_folded(40.0 * degree));
        let line = [(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2))];
        let (swing, line, places, fastened, _) = swing(&now, &tried, &line, 30.0, 40.0).expect("one side moves");
        let handle = Handle { sets: Sets::Hinge(vec![0]), line, swing, places, fastened };
        let to_window = |at: DVec3| Some(Pos2::new((at.x * 1000.0) as f32, (at.z * 1000.0) as f32));
        let window = |handle: &Handle| to_window(handle.dot()).expect("shows");
        let spread = spread(&[handle.clone(), handle.clone()], to_window, 44.0);
        assert_eq!(spread[0], handle, "the first keeps the middle of its line");
        let apart = window(&spread[0]).distance(window(&spread[1]));
        assert!(apart >= 44.0, "{apart} points apart");
        assert!((apart - 44.0).abs() < 20.0, "no farther than needed: {apart}");
    }

    /// Paper that turns with the rest gives no handle: no side moves.
    #[test]
    fn a_line_whose_sides_stay_has_no_handle() {
        let plane = build(&Preset::ClassicDart.program()).expect("the dart shapes");
        let line = [(DVec2::new(0.105, 0.0), DVec2::new(0.105, 0.297))];
        assert_eq!(swing(&plane, &plane, &line, 90.0, 80.0), None);
    }
}
