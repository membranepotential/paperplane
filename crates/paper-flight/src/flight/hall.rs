//! The hall as an obstacle (D93): the drawn hall of [`paper_geom::Hall`],
//! with its floor, end walls, side walls, the roof's ellipse, and the arches
//! and purlins under the roof. Whether the plane starts clear of all of
//! them, and where in a step a corner first reaches one of them, the
//! landing. See `docs/flight/README.md`, "Throw, wind and landing" and D93.
//!
//! A corner moves on a straight line within a step. Every crossing is found
//! on that line in closed form: with a plane by one division, with the
//! roof's ellipse by the roots of a quadratic. The only error is rounding.

use std::fmt;

use paper_geom::{Angle, DVec2, DVec3, Hall, LENGTH_EPS};
use serde::Serialize;

use super::SimulationError;
use crate::{FlightModel, RigidState};

/// What a plane can meet in the hall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Obstacle {
    Floor,
    /// The end wall behind the thrower.
    BackWall,
    /// The end wall down the hall.
    FarWall,
    /// One of the two long walls, up to where the roof begins, and the
    /// arches where they stand along it.
    SideWall,
    /// The roof above the side walls.
    Roof,
    /// An arch or a purlin, where it hangs under the roof.
    RoofBeam,
}

impl fmt::Display for Obstacle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Obstacle::Floor => "the floor",
            Obstacle::BackWall => "the back wall",
            Obstacle::FarWall => "the far wall",
            Obstacle::SideWall => "a side wall",
            Obstacle::Roof => "the roof",
            Obstacle::RoofBeam => "a beam under the roof",
        })
    }
}

/// Checks that every corner of the plane lies clear of the hall at release.
/// Reports the corner that lies deepest inside an obstacle.
pub(super) fn check_start(model: &FlightModel, hall: &Hall, start: &RigidState) -> Result<(), SimulationError> {
    let deepest = model
        .corners()
        .iter()
        .filter_map(|&corner| inside(hall, start.to_world(corner)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match deepest {
        Some((obstacle, depth)) => Err(SimulationError::StartsOutsideHall { obstacle, depth }),
        None => Ok(()),
    }
}

/// The first contact with the hall.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Landing {
    /// Seconds since release.
    pub time: f64,
    /// First point of contact, world frame.
    pub point: DVec3,
    /// Horizontal distance from the throw line (`X = 0`) to the point of
    /// contact, along the hall. Negative behind the throw line.
    pub distance: f64,
    pub obstacle: Obstacle,
}

/// Where in a step a corner first reached an obstacle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Contact {
    /// Fraction of the step, 0 to 1.
    fraction: f64,
    point: DVec3,
    obstacle: Obstacle,
}

impl Contact {
    pub(super) fn at(self, step_start: f64, dt: f64) -> Landing {
        Landing {
            time: step_start + self.fraction * dt,
            point: self.point,
            distance: self.point.x,
            obstacle: self.obstacle,
        }
    }
}

/// Whether a point within `reach` of the centre of mass in `after` can lie
/// on or beyond a side of the hall or in a beam. Far from every side, no
/// corner can have reached one: most steps of a flight end here.
pub(super) fn near_hall(hall: &Hall, after: &RigidState, reach: f64) -> bool {
    let p = after.position;
    // Every beam lies within this distance of the side walls and the roof.
    let beams = hall.arch.depth.max(hall.purlin.depth + hall.purlin.width / 2.0);
    let clear = [p.y, p.x - hall.start, hall.end - p.x, Outline::of(hall).clearance(across(p)) - beams];
    clear.into_iter().any(|clear| clear <= reach)
}

/// The earliest contact of any corner during the step from `before` to
/// `after`, each a state with the corners of the plane in it, body frame,
/// in the same order. Each corner is taken to move on a straight line within
/// the step. Every corner lies clear of the hall in `before`:
/// [`Simulation::new`](super::Simulation::new) checks the release, and a flight ends with the first
/// step that reaches the hall.
pub(super) fn first_contact(
    hall: &Hall,
    before: (&RigidState, impl IntoIterator<Item = DVec3>),
    after: (&RigidState, impl IntoIterator<Item = DVec3>),
) -> Option<Contact> {
    let ((before, from_corners), (after, to_corners)) = (before, after);
    from_corners
        .into_iter()
        .zip(to_corners)
        .filter_map(|(from, to)| {
            let path = Path { from: before.to_world(from), to: after.to_world(to) };
            let (fraction, obstacle) = contact(hall, &path)?;
            Some(Contact { fraction, point: path.at(fraction), obstacle })
        })
        .min_by(|a, b| a.fraction.total_cmp(&b.fraction))
}

/// The straight line on which a corner moves within a step, world frame:
/// `from` at the fraction 0 of the step, `to` at 1.
#[derive(Debug, Clone, Copy)]
struct Path {
    from: DVec3,
    to: DVec3,
}

impl Path {
    fn at(&self, fraction: f64) -> DVec3 {
        self.from.lerp(self.to, fraction)
    }
}

/// A stretch of a path, from one fraction of the step to another; either
/// end may lie outside 0 to 1, or at infinity.
type Span = (f64, f64);

fn overlap(a: Span, b: Span) -> Option<Span> {
    let span = (a.0.max(b.0), a.1.min(b.1));
    (span.0 <= span.1).then_some(span)
}

/// The part of the path within the step.
const STEP: Span = (0.0, 1.0);

/// The first fraction of the step at which a corner that starts clear of
/// the hall reaches an obstacle on `path`, and the obstacle.
fn contact(hall: &Hall, path: &Path) -> Option<(f64, Obstacle)> {
    let flat = flat_sides(hall).into_iter().filter_map(|side| Some((side.crossing(path)?, side.obstacle)));
    let walls_and_roof = shell(hall, path);
    let (low, high) = (path.from.x.min(path.to.x), path.from.x.max(path.to.x));
    let half = hall.arch.width / 2.0;
    let arches = hall.arches_between(low - half, high + half).filter_map(|x| {
        let fraction = arch(hall, x, path)?;
        Some((fraction, under_roof(hall, path.at(fraction))))
    });
    let purlins =
        hall.purlin_angles.into_iter().filter_map(|angle| Some((purlin(hall, angle, path)?, Obstacle::RoofBeam)));
    flat.chain(walls_and_roof).chain(arches).chain(purlins).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Which obstacle a beam is part of where it is met at `point`: the side
/// wall it stands along, or the roof it hangs from.
fn under_roof(hall: &Hall, point: DVec3) -> Obstacle {
    if point.y > hall.wall_height { Obstacle::RoofBeam } else { Obstacle::SideWall }
}

/// The deepest obstacle that `p` lies in, and a lower bound of how deep, in
/// metres; `None` if `p` is clear of the hall.
fn inside(hall: &Hall, p: DVec3) -> Option<(Obstacle, f64)> {
    let flat = flat_sides(hall).map(|side| (side.obstacle, side.depth(p)));
    let shell = Outline::of(hall).excess(across(p)).map(|depth| (side_or_roof(hall, p), depth));
    let half = hall.arch.width / 2.0;
    let arches = hall.arches_between(p.x - half, p.x + half).filter_map(|x| {
        let beyond = Outline::inside_arches(hall).excess(across(p))?;
        Some((under_roof(hall, p), beyond.min(half - (p.x - x).abs())))
    });
    let purlins = hall.purlin_angles.into_iter().filter_map(|angle| {
        let q = across(p);
        let depth =
            purlin_sides(hall, angle).map(|(normal, offset)| offset - normal.dot(q)).into_iter().reduce(f64::min)?;
        Some((Obstacle::RoofBeam, depth))
    });
    flat.into_iter()
        .chain(shell)
        .chain(arches)
        .chain(purlins)
        .filter(|(_, depth)| *depth >= 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn side_or_roof(hall: &Hall, p: DVec3) -> Obstacle {
    if p.y > hall.wall_height { Obstacle::Roof } else { Obstacle::SideWall }
}

/// A point in the cross-section of the hall: (`Z`, `Y`).
fn across(p: DVec3) -> DVec2 {
    DVec2::new(p.z, p.y)
}

/// One flat side of the hall: the points `p` with `outward · p = offset`.
#[derive(Debug, Clone, Copy)]
struct Boundary {
    obstacle: Obstacle,
    /// Unit vector out of the hall.
    outward: DVec3,
    offset: f64,
}

impl Boundary {
    /// How far `p` lies beyond the boundary: negative inside the hall.
    fn depth(&self, p: DVec3) -> f64 {
        self.outward.dot(p) - self.offset
    }

    /// The fraction of the step at which `path` passes from inside the
    /// boundary to on or beyond it.
    fn crossing(&self, path: &Path) -> Option<f64> {
        let (depth_from, depth_to) = (self.depth(path.from), self.depth(path.to));
        (depth_from < 0.0 && depth_to >= 0.0).then(|| depth_from / (depth_from - depth_to))
    }
}

/// The floor and the two end walls.
fn flat_sides(hall: &Hall) -> [Boundary; 3] {
    let side = |obstacle, outward, offset| Boundary { obstacle, outward, offset };
    [
        side(Obstacle::Floor, DVec3::NEG_Y, 0.0),
        side(Obstacle::FarWall, DVec3::X, hall.end),
        side(Obstacle::BackWall, DVec3::NEG_X, -hall.start),
    ]
}

/// The first crossing of the side walls or the roof on `path`. The path
/// leaves the outline of the cross-section exactly once if it ends outside
/// it, through the wall below the top of the walls or through the roof
/// above; the two candidates are checked by the height of their point.
/// `LENGTH_EPS` keeps a crossing at the top of a wall, where the two meet,
/// from falling between them by rounding.
fn shell(hall: &Hall, path: &Path) -> Option<(f64, Obstacle)> {
    let side = |outward| Boundary { obstacle: Obstacle::SideWall, outward, offset: hall.half_width };
    let walls = [side(DVec3::Z), side(DVec3::NEG_Z)]
        .into_iter()
        .filter_map(|wall| wall.crossing(path))
        .filter(|&fraction| path.at(fraction).y <= hall.wall_height + LENGTH_EPS)
        .map(|fraction| (fraction, Obstacle::SideWall));
    let roof = Outline::of(hall)
        .leaves_roof(path)
        .filter(|&fraction| (0.0..=1.0).contains(&fraction) && path.at(fraction).y >= hall.wall_height - LENGTH_EPS)
        .map(|fraction| (fraction, Obstacle::Roof));
    walls.chain(roof).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Where `path` first enters the arch at `x`: the part of the slab of the
/// arch's width that lies outside [`Outline::inside_arches`].
fn arch(hall: &Hall, x: f64, path: &Path) -> Option<f64> {
    let half = hall.arch.width / 2.0;
    let (from, along) = (path.from.x, path.to.x - path.from.x);
    let slab = if along == 0.0 {
        ((from - x).abs() <= half).then_some((f64::NEG_INFINITY, f64::INFINITY))?
    } else {
        let (a, b) = ((x - half - from) / along, (x + half - from) / along);
        (a.min(b), a.max(b))
    };
    let (first, last) = overlap(slab, STEP)?;
    match Outline::inside_arches(hall).span(path) {
        // Inside the outline the corner passes under the arch.
        Some((enters, leaves)) if enters < first && first < leaves => (leaves <= last).then_some(leaves),
        _ => Some(first),
    }
}

/// The purlin at `angle` in the cross-section, as the half-planes
/// `normal · q <= offset` whose common part it is: its two sides, its lower
/// face, and its upper face on the roof's tangent.
fn purlin_sides(hall: &Hall, angle: Angle) -> [(DVec2, f64); 4] {
    let (at, inward) = (hall.roof_point(angle), hall.roof_inward(angle));
    let along = inward.perp();
    let half = hall.purlin.width / 2.0;
    [
        (along, along.dot(at) + half),
        (-along, -along.dot(at) + half),
        (inward, inward.dot(at) + hall.purlin.depth),
        (-inward, -inward.dot(at)),
    ]
}

/// Where `path` first enters the purlin at `angle`.
fn purlin(hall: &Hall, angle: Angle, path: &Path) -> Option<f64> {
    let (from, along) = (across(path.from), across(path.to) - across(path.from));
    let mut span = (f64::NEG_INFINITY, f64::INFINITY);
    for (normal, offset) in purlin_sides(hall, angle) {
        let (start, rate) = (normal.dot(from), normal.dot(along));
        if rate == 0.0 {
            if start > offset {
                return None;
            }
            continue;
        }
        let fraction = (offset - start) / rate;
        span = if rate > 0.0 { (span.0, span.1.min(fraction)) } else { (span.0.max(fraction), span.1) };
    }
    overlap(span, STEP).map(|(first, _)| first)
}

/// The outline of the cross-section made by the side walls and the roof:
/// vertical walls `half_width` from the middle up to `eaves`, then half an
/// ellipse with the half axes `half_width` and `rise`. It reaches down
/// without end; the floor is a side of its own. The outline is convex.
#[derive(Debug, Clone, Copy)]
struct Outline {
    half_width: f64,
    eaves: f64,
    rise: f64,
}

impl Outline {
    /// The inner surface of the side walls and the roof.
    fn of(hall: &Hall) -> Outline {
        Outline { half_width: hall.half_width, eaves: hall.wall_height, rise: hall.rise }
    }

    /// The inner face of the arches: the outline moved in by the arch's
    /// depth at the walls and at the ridge. In between, the arches as drawn
    /// lie within 2 cm of it (D93).
    fn inside_arches(hall: &Hall) -> Outline {
        let depth = hall.arch.depth;
        Outline { half_width: hall.half_width - depth, eaves: hall.wall_height, rise: hall.rise - depth }
    }

    /// A point of the cross-section with the ellipse turned into the unit
    /// circle about the middle of the eaves.
    fn round(&self, q: DVec2) -> DVec2 {
        DVec2::new(q.x / self.half_width, (q.y - self.eaves) / self.rise)
    }

    /// Below 1 inside the outline, 1 on it, above 1 outside: the squared
    /// size of the outline scaled about the middle of the eaves that passes
    /// through `q`. Below the eaves only the distance to the walls counts.
    fn level(&self, q: DVec2) -> f64 {
        self.round(DVec2::new(q.x, q.y.max(self.eaves))).length_squared()
    }

    /// A lower bound of the distance from `q` to the outline; negative or
    /// zero outside. The outline scaled about the middle of the eaves by
    /// `s = √level` passes through `q`, and it lies at least
    /// `(1 − s) · min(half_width, rise)` inside the outline in every
    /// direction.
    fn clearance(&self, q: DVec2) -> f64 {
        (1.0 - self.level(q).sqrt()) * self.half_width.min(self.rise)
    }

    /// For a point outside the outline, a lower bound of how far outside:
    /// the distance beyond the wall below the eaves, the scaled bound of
    /// [`Outline::clearance`] above them. `None` inside.
    fn excess(&self, q: DVec2) -> Option<f64> {
        (self.level(q) >= 1.0).then(|| if q.y <= self.eaves { q.x.abs() - self.half_width } else { -self.clearance(q) })
    }

    /// The fraction at which the line of `path` leaves the full ellipse,
    /// if it meets it: the larger root of a quadratic, written so that
    /// neither root loses its digits to cancellation.
    fn leaves_roof(&self, path: &Path) -> Option<f64> {
        let from = self.round(across(path.from));
        let along = self.round(across(path.to)) - from;
        let (a, half_b, c) = (along.length_squared(), from.dot(along), from.length_squared() - 1.0);
        let discriminant = half_b * half_b - a * c;
        if a == 0.0 || discriminant < 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        Some(if half_b <= 0.0 { (root - half_b) / a } else { c / (-half_b - root) })
    }

    /// The stretch of the line of `path` that lies inside the outline: the
    /// part between the walls and below the eaves, joined with the part
    /// inside the ellipse. The outline is convex, so the two touch or
    /// overlap.
    fn span(&self, path: &Path) -> Option<Span> {
        let all = (f64::NEG_INFINITY, f64::INFINITY);
        // Where `start + fraction · rate <= limit`.
        let below = |start: f64, rate: f64, limit: f64| -> Option<Span> {
            if rate == 0.0 {
                (start <= limit).then_some(all)
            } else if rate > 0.0 {
                Some((f64::NEG_INFINITY, (limit - start) / rate))
            } else {
                Some(((limit - start) / rate, f64::INFINITY))
            }
        };
        let (from, along) = (across(path.from), across(path.to) - across(path.from));
        let walls = below(from.x, along.x, self.half_width)
            .and_then(|span| overlap(span, below(-from.x, -along.x, self.half_width)?))
            .and_then(|span| overlap(span, below(from.y, along.y, self.eaves)?));
        let round = (self.round(from), self.round(from + along) - self.round(from));
        let (a, half_b, c) = (round.1.length_squared(), round.0.dot(round.1), round.0.length_squared() - 1.0);
        let ellipse = if a == 0.0 {
            (c <= 0.0).then_some(all)
        } else {
            let discriminant = half_b * half_b - a * c;
            (discriminant >= 0.0).then(|| {
                let root = discriminant.sqrt();
                ((-half_b - root) / a, (-half_b + root) / a)
            })
        };
        match (walls, ellipse) {
            (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
            (one, other) => one.or(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AeroParams, Environment, Simulation, ThrowParams};
    use paper_fold::fixtures::dart;
    use paper_geom::{DQuat, HALL};

    /// The contact of one corner that moves from `from` to `to` in a step.
    fn contact_on(from: DVec3, to: DVec3) -> Option<Contact> {
        let state = |position| RigidState {
            position,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            angular_velocity: DVec3::ZERO,
        };
        first_contact(&HALL, (&state(from), [DVec3::ZERO]), (&state(to), [DVec3::ZERO]))
    }

    #[test]
    fn a_plane_that_does_not_start_inside_the_hall_is_rejected() {
        let model = FlightModel::new(&dart()).unwrap();
        let start = |throw: ThrowParams, hall: Hall| {
            let environment = Environment { hall, ..Environment::default() };
            Simulation::new(model.clone(), throw, environment, AeroParams::default()).map(|_| ())
        };
        let outside = |result: Result<(), SimulationError>, expected: Obstacle| match result {
            Err(SimulationError::StartsOutsideHall { obstacle, depth }) => {
                assert_eq!(obstacle, expected);
                assert!(depth >= 0.0);
            }
            other => panic!("expected a start beyond {expected:?}, got {other:?}"),
        };
        let throw = ThrowParams::default();
        outside(start(ThrowParams { release_height: -1.0, ..throw }, HALL), Obstacle::Floor);
        // The centre of mass is above the floor, but the keel is not.
        outside(start(ThrowParams { release_height: 0.01, ..throw }, HALL), Obstacle::Floor);
        outside(start(ThrowParams { release_height: 20.0, ..throw }, HALL), Obstacle::Roof);
        // The tail of the dart reaches 16 cm behind the centre of mass.
        outside(start(throw, Hall { start: -0.1, ..HALL }), Obstacle::BackWall);
        assert_eq!(start(throw, Hall { start: -0.5, ..HALL }), Ok(()));
        // An arch stands 0.1 m behind the throw line, 0.55 m deep: the
        // plane at 1.8 m is clear of it; at 4.8 m, half a metre below the
        // ridge of a hall 5 m high, it is not.
        let low = Hall { start: -6.1, wall_height: 1.0, rise: 4.0, ..HALL };
        assert_eq!(start(throw, low), Ok(()));
        outside(start(ThrowParams { release_height: 4.8, ..throw }, low), Obstacle::RoofBeam);
    }

    /// A corner that crosses the roof's ellipse ends the flight where it
    /// crosses: at three places across the hall, each corner moving
    /// through a point of the roof chosen first.
    #[test]
    fn a_corner_that_crosses_the_roof_stops_on_the_ellipse() {
        // Mid-bay, away from the arches; between the purlins.
        let x = 6.0;
        for degrees in [90.0, 54.0, 155.0] {
            let angle = Angle::from_degrees(degrees);
            let on_roof = HALL.roof_point(angle);
            let at = DVec3::new(x, on_roof.y, on_roof.x);
            let inward = HALL.roof_inward(angle);
            // A path through the roof, slanted along the hall and across.
            let direction = DVec3::new(0.3, -inward.y, -inward.x + 0.2).normalize();
            let (before, after) = (0.012, 0.007);
            let contact = contact_on(at - direction * before, at + direction * after).expect("it reaches the roof");
            assert_eq!(contact.obstacle, Obstacle::Roof, "at {degrees}°");
            assert!((contact.fraction - before / (before + after)).abs() < 1e-9, "at {degrees}°: {contact:?}");
            assert!(contact.point.distance(at) < 1e-12, "at {degrees}°: {contact:?} against {at}");
        }
        // A corner that stays under the roof does not touch it.
        let ridge = DVec3::new(x, HALL.ridge_height(), 0.0);
        assert!(contact_on(ridge - DVec3::Y * 0.02, ridge - DVec3::Y * 0.001).is_none());
    }

    #[test]
    fn the_side_walls_reach_to_the_eaves_and_the_end_walls_stand_where_they_are_drawn() {
        let wall = contact_on(DVec3::new(1.0, 2.0, 14.99), DVec3::new(1.0, 2.0, 15.01)).unwrap();
        assert_eq!(wall.obstacle, Obstacle::SideWall);
        assert!(wall.point.distance(DVec3::new(1.0, 2.0, 15.0)) < 1e-12, "{wall:?}");
        // At 10 m across the hall the roof is 12.2 m high, not 15 m.
        let roof_height = HALL.wall_height + HALL.rise * (1.0 - (10.0f64 / 15.0).powi(2)).sqrt();
        let roof = contact_on(DVec3::new(1.0, 12.0, 10.0), DVec3::new(1.0, 12.3, 10.0)).unwrap();
        assert_eq!(roof.obstacle, Obstacle::Roof);
        assert!((roof.point.y - roof_height).abs() < 1e-12, "{roof:?}");
        let back = contact_on(DVec3::new(-8.99, 6.0, 0.0), DVec3::new(-9.01, 6.0, 0.0)).unwrap();
        assert_eq!(back.obstacle, Obstacle::BackWall);
        assert!((back.point.x - HALL.start).abs() < 1e-12);
        let far = contact_on(DVec3::new(110.99, 6.0, 0.0), DVec3::new(111.01, 6.0, 0.0)).unwrap();
        assert_eq!(far.obstacle, Obstacle::FarWall);
        assert!((far.point.x - HALL.end).abs() < 1e-12);
    }

    #[test]
    fn a_corner_meets_the_arches_and_purlins_where_they_hang() {
        // An arch stands at 3 m; its inner face along the wall is 0.55 m
        // from the wall, and its side faces 0.12 m from its middle.
        let column = contact_on(DVec3::new(3.0, 2.0, 14.4), DVec3::new(3.0, 2.0, 14.5)).unwrap();
        assert_eq!(column.obstacle, Obstacle::SideWall);
        assert!((column.point.z - 14.45).abs() < 1e-12, "{column:?}");
        let side = contact_on(DVec3::new(2.8, 2.0, 14.7), DVec3::new(2.9, 2.0, 14.7)).unwrap();
        assert!((side.point.x - 2.88).abs() < 1e-12, "{side:?}");
        // Under the ridge the arch hangs 0.55 m down.
        let under = contact_on(DVec3::new(3.0, 14.4, 0.0), DVec3::new(3.0, 14.5, 0.0)).unwrap();
        assert_eq!(under.obstacle, Obstacle::RoofBeam);
        assert!((under.point.y - (HALL.ridge_height() - 0.55)).abs() < 1e-12, "{under:?}");
        // Mid-bay a corner passes under the arch's face and reaches the
        // roof.
        let ridge = contact_on(DVec3::new(6.0, 14.4, 0.0), DVec3::new(6.0, 15.1, 0.0)).unwrap();
        assert_eq!(ridge.obstacle, Obstacle::Roof);
        // The purlin at 40° hangs 0.3 m below the roof, mid-bay too.
        let angle = Angle::from_degrees(40.0);
        let (at, inward) = (HALL.roof_point(angle), HALL.roof_inward(angle));
        let face = at + inward * HALL.purlin.depth;
        let point = |depth: f64| DVec3::new(6.0, face.y, face.x) + DVec3::new(0.0, inward.y, inward.x) * depth;
        let purlin = contact_on(point(0.01), point(-0.01)).unwrap();
        assert_eq!(purlin.obstacle, Obstacle::RoofBeam);
        assert!(purlin.point.distance(point(0.0)) < 1e-12, "{purlin:?}");
    }

    #[test]
    fn the_quick_check_never_misses_a_contact() {
        // Corners on the hall's surfaces and beams, and the centre of mass
        // just inside the reach away: the quick check must call them near.
        let reach = 0.3;
        let away = 0.999 * reach;
        let state = |position| RigidState {
            position,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            angular_velocity: DVec3::ZERO,
        };
        let angle = Angle::from_degrees(68.0);
        let (at, inward) = (HALL.roof_point(angle), HALL.roof_inward(angle));
        let purlin = at + inward * HALL.purlin.depth;
        let arch_face = HALL.roof_point(Angle::from_degrees(45.0)) + HALL.roof_inward(Angle::from_degrees(45.0)) * 0.55;
        let corners = [
            DVec3::new(3.0, purlin.y, purlin.x),
            DVec3::new(3.0, arch_face.y, arch_face.x),
            DVec3::new(50.0, 0.0, 0.0),
            DVec3::new(-9.0, 2.0, 0.0),
            DVec3::new(50.0, 2.0, -15.0),
            DVec3::new(50.0, HALL.ridge_height(), 0.0),
        ];
        for corner in corners {
            for offset in [DVec3::X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z, DVec3::ONE.normalize()] {
                assert!(near_hall(&HALL, &state(corner + offset * away), reach), "{corner} {offset}");
            }
        }
        assert!(!near_hall(&HALL, &state(DVec3::new(20.0, 2.0, 0.0)), reach));
    }

    // Gap 12 of `docs/architecture/test-quality.md`: paths at known
    // distances from an arch, a purlin and the sides, and where they meet
    // them. The arch at 3 m is 0.24 m wide, its side faces at 2.88 m and
    // 3.12 m, and its inner face along the wall 0.55 m from it, at
    // `z = 14.45`. The purlin at 40° is 0.18 m wide and hangs 0.3 m down.

    #[test]
    fn a_path_that_grazes_an_arch_meets_it_only_where_it_enters_the_beam() {
        // Toward the wall, 5 mm inside the arch's side face: it meets the
        // inner face at `z = 14.45`, 0.45 of 0.6 along. 5 mm and 5 cm
        // outside the side face it passes the arch and stops short of the
        // wall.
        let toward_wall = |x: f64| contact_on(DVec3::new(x, 2.0, 14.0), DVec3::new(x, 2.0, 14.6));
        let inside = toward_wall(2.885).expect("5 mm into the beam");
        assert_eq!(inside.obstacle, Obstacle::SideWall);
        assert!((inside.fraction - 0.75).abs() < 1e-12, "{inside:?}");
        assert!(toward_wall(2.875).is_none());
        assert!(toward_wall(2.83).is_none());
        // Along the hall from the far side: the side face at 3.12 m is
        // reached 0.18 of 0.2 along.
        let back = contact_on(DVec3::new(3.3, 2.0, 14.7), DVec3::new(3.1, 2.0, 14.7)).expect("into the arch");
        assert!((back.fraction - 0.9).abs() < 1e-12 && (back.point.x - 3.12).abs() < 1e-12, "{back:?}");
        // Slanted: the path leaves the inner outline at `z = 14.45`, a third
        // of the way, beside the arch, and enters the beam through its side
        // face at 2.88 m, 0.38 of 0.45 along, at `z = 14.68`. The first
        // contact is the side face, not the place where it left the outline.
        let slant = contact_on(DVec3::new(2.5, 2.0, 14.3), DVec3::new(2.95, 2.0, 14.75)).expect("into the arch");
        assert!((slant.fraction - 0.38 / 0.45).abs() < 1e-12, "{slant:?}");
        assert!(slant.point.distance(DVec3::new(2.88, 2.0, 14.68)) < 1e-12, "{slant:?}");
    }

    #[test]
    fn a_path_that_grazes_a_purlin_meets_it_only_where_it_enters_the_beam() {
        let angle = Angle::from_degrees(40.0);
        let (at, inward) = (HALL.roof_point(angle), HALL.roof_inward(angle));
        let along = inward.perp();
        // A point of the cross-section `depth` in from the roof and `side`
        // along it from the purlin's middle, mid-bay.
        let point = |depth: f64, side: f64| {
            let q = at + inward * depth + along * side;
            DVec3::new(6.0, q.y, q.x)
        };
        // Up toward the roof from 0.5 m to 0.1 m below it, beside the
        // purlin's middle: 5 mm inside its side it meets the lower face
        // 0.3 m down, half way; 5 mm and 5 cm outside it passes.
        let up = |side: f64| contact_on(point(0.5, side), point(0.1, side));
        for side in [0.085, -0.085] {
            let contact = up(side).expect("5 mm into the purlin");
            assert_eq!(contact.obstacle, Obstacle::RoofBeam);
            assert!((contact.fraction - 0.5).abs() < 1e-9, "{side}: {contact:?}");
        }
        for side in [0.095, -0.095, 0.14, -0.14] {
            assert!(up(side).is_none(), "{side}: {:?}", up(side));
        }
        // Along the roof 0.15 m below it, from either side: the side face
        // 0.09 m from the middle is reached 0.21 of 0.25 along.
        for sign in [1.0, -1.0] {
            let contact = contact_on(point(0.15, 0.3 * sign), point(0.15, 0.05 * sign)).expect("into the purlin");
            assert!((contact.fraction - 0.84).abs() < 1e-9, "{sign}: {contact:?}");
            assert!(contact.point.distance(point(0.15, 0.09 * sign)) < 1e-9, "{sign}: {contact:?}");
        }
    }

    /// How deep a point lies in what it lies in: beyond a flat side by its
    /// distance; in a beam by its distance to the nearest face; beyond the
    /// roof at the ridge by its height above it.
    #[test]
    fn a_point_inside_an_obstacle_lies_as_deep_as_its_nearest_face() {
        let depth = |x: f64, y: f64, z: f64| inside(&HALL, DVec3::new(x, y, z));
        let near = |got: Option<(Obstacle, f64)>, obstacle: Obstacle, expected: f64| {
            let (found, depth) = got.unwrap_or_else(|| panic!("inside {obstacle:?}"));
            assert_eq!(found, obstacle);
            assert!((depth - expected).abs() < 1e-9, "{obstacle:?}: {depth} against {expected}");
        };
        near(depth(6.0, -0.05, 0.0), Obstacle::Floor, 0.05);
        near(depth(6.0, 2.0, 15.2), Obstacle::SideWall, 0.2);
        near(depth(6.0, 2.0, -15.2), Obstacle::SideWall, 0.2);
        near(depth(-9.3, 2.0, 0.0), Obstacle::BackWall, 0.3);
        near(depth(111.4, 2.0, 0.0), Obstacle::FarWall, 0.4);
        // In the arch at 3 m: 0.15 beyond its inner face, 0.12 from either
        // side face; 0.03 from a side; then 0.05 beyond the inner face,
        // 0.07 from a side.
        near(depth(3.0, 2.0, 14.6), Obstacle::SideWall, 0.12);
        near(depth(3.09, 2.0, 14.6), Obstacle::SideWall, 0.03);
        near(depth(3.05, 2.0, 14.5), Obstacle::SideWall, 0.05);
        // Under the ridge the arch is a roof beam: 0.1 into it from below.
        near(depth(2.99, HALL.ridge_height() - 0.45, 0.0), Obstacle::RoofBeam, 0.1);
        assert_eq!(depth(2.85, 2.0, 14.6), None, "beside the arch");
        // In the purlin at 40°: 0.03 off its middle, 0.2 in from the roof,
        // so 0.06 from one side face.
        let angle = Angle::from_degrees(40.0);
        let q = HALL.roof_point(angle) + HALL.roof_inward(angle) * 0.2 + HALL.roof_inward(angle).perp() * 0.03;
        near(depth(6.0, q.y, q.x), Obstacle::RoofBeam, 0.06);
        // Above the ridge by 0.1 m: the bound of `Outline::excess` is exact
        // there, the ellipse's half axis upward being the smaller one.
        near(depth(6.0, HALL.ridge_height() + 0.1, 0.0), Obstacle::Roof, 0.1);
        assert_eq!(depth(6.0, 2.0, 0.0), None);
    }

    /// The quick check calls a state far when every side lies further than
    /// the reach, and near when one lies closer: 1 cm on either side of
    /// the reach at the floor, the end walls and the ridge, where every beam
    /// hangs at most the arch's depth, 0.55 m, down.
    #[test]
    fn the_quick_check_calls_a_state_near_from_the_reach_on() {
        let reach = 0.3;
        let state = |position| RigidState {
            position,
            velocity: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            angular_velocity: DVec3::ZERO,
        };
        let below_ridge = HALL.ridge_height() - HALL.arch.depth - reach;
        let places = [
            (DVec3::new(20.0, reach, 0.0), DVec3::NEG_Y),
            (DVec3::new(HALL.start + reach, 2.0, 0.0), DVec3::NEG_X),
            (DVec3::new(HALL.end - reach, 2.0, 0.0), DVec3::X),
            (DVec3::new(20.0, below_ridge, 0.0), DVec3::Y),
        ];
        for (at, outward) in places {
            assert!(!near_hall(&HALL, &state(at - outward * 0.01), reach), "{at} clear");
            assert!(near_hall(&HALL, &state(at + outward * 0.01), reach), "{at} near");
        }
    }

    #[test]
    fn a_throw_straight_back_ends_at_the_drawn_back_wall() {
        let model = FlightModel::new(&dart()).unwrap();
        let throw = ThrowParams { speed: 30.0, heading: Angle::from_degrees(180.0), ..ThrowParams::default() };
        let mut simulation = Simulation::new(model, throw, Environment::default(), AeroParams::default()).unwrap();
        let landing = (0..20_000).find_map(|_| simulation.step()).expect("the throw reaches the back wall");
        assert_eq!(landing.obstacle, Obstacle::BackWall);
        assert!((landing.point.x - -9.0).abs() < 1e-12, "{landing:?}");
        assert_eq!(landing.distance, landing.point.x);
    }
}
