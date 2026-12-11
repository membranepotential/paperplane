//! The hall as an obstacle: its six flat sides, whether the plane starts
//! inside them, and where in a step a corner first reaches one of them, the
//! landing. See `docs/flight/README.md`, "Throw, wind and landing".

use std::fmt;

use paper_geom::DVec3;
use serde::Serialize;

use super::SimulationError;
use crate::{FlightModel, Hall, RigidState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Obstacle {
    Floor,
    Wall,
    Ceiling,
}

impl fmt::Display for Obstacle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Obstacle::Floor => "the floor",
            Obstacle::Wall => "a wall",
            Obstacle::Ceiling => "the ceiling",
        })
    }
}

/// Checks that every corner of the plane lies inside the hall at release.
/// Reports the corner that lies furthest out.
pub(super) fn check_start(model: &FlightModel, hall: &Hall, start: &RigidState) -> Result<(), SimulationError> {
    let boundaries = boundaries(hall);
    let deepest = model
        .corners()
        .iter()
        .flat_map(|&corner| boundaries.iter().map(move |b| (b.obstacle, b.depth(start.to_world(corner)))))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match deepest {
        Some((obstacle, depth)) if depth >= 0.0 => Err(SimulationError::StartsOutsideHall { obstacle, depth }),
        _ => Ok(()),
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
/// on or beyond a side of the hall. Far from every side, no corner can have
/// reached one: most steps of a flight end here.
pub(super) fn near_hall(hall: &Hall, after: &RigidState, reach: f64) -> bool {
    !boundaries(hall).iter().all(|boundary| boundary.depth(after.position) < -reach)
}

/// The earliest contact of any corner during the step from `before` to
/// `after`, each a state with the corners of the plane in it, body frame,
/// in the same order. Each corner is taken to move on a straight line within
/// the step. Every corner lies inside the hall in `before`:
/// [`Simulation::new`](super::Simulation::new) checks the release, and a flight ends with the first
/// step that leaves the hall.
pub(super) fn first_contact(
    hall: &Hall,
    before: (&RigidState, impl IntoIterator<Item = DVec3>),
    after: (&RigidState, impl IntoIterator<Item = DVec3>),
) -> Option<Contact> {
    let boundaries = boundaries(hall);
    let ((before, from_corners), (after, to_corners)) = (before, after);
    from_corners
        .into_iter()
        .zip(to_corners)
        .flat_map(|(from, to)| {
            let (from, to) = (before.to_world(from), after.to_world(to));
            boundaries.iter().filter_map(move |boundary| {
                let (depth_from, depth_to) = (boundary.depth(from), boundary.depth(to));
                (depth_from < 0.0 && depth_to >= 0.0).then(|| {
                    let fraction = depth_from / (depth_from - depth_to);
                    Contact { fraction, point: from.lerp(to, fraction), obstacle: boundary.obstacle }
                })
            })
        })
        .min_by(|a, b| a.fraction.total_cmp(&b.fraction))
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
}

fn boundaries(hall: &Hall) -> [Boundary; 6] {
    let side = |obstacle, outward, offset| Boundary { obstacle, outward, offset };
    [
        side(Obstacle::Floor, DVec3::NEG_Y, 0.0),
        side(Obstacle::Ceiling, DVec3::Y, hall.height),
        side(Obstacle::Wall, DVec3::X, hall.length - hall.throw_line),
        side(Obstacle::Wall, DVec3::NEG_X, hall.throw_line),
        side(Obstacle::Wall, DVec3::Z, hall.width / 2.0),
        side(Obstacle::Wall, DVec3::NEG_Z, hall.width / 2.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AeroParams, Environment, Simulation, ThrowParams};
    use paper_fold::fixtures::dart;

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
        outside(start(ThrowParams { release_height: -1.0, ..throw }, Hall::default()), Obstacle::Floor);
        // The centre of mass is above the floor, but the keel is not.
        outside(start(ThrowParams { release_height: 0.01, ..throw }, Hall::default()), Obstacle::Floor);
        outside(start(ThrowParams { release_height: 20.0, ..throw }, Hall::default()), Obstacle::Ceiling);
        // The tail of the dart reaches 16 cm behind the centre of mass.
        outside(start(throw, Hall { throw_line: 0.1, ..Hall::default() }), Obstacle::Wall);
        assert_eq!(start(throw, Hall { throw_line: 0.5, ..Hall::default() }), Ok(()));
    }

    #[test]
    fn the_throw_line_sets_where_the_walls_stand() {
        let hall = Hall { length: 10.0, width: 4.0, height: 3.0, throw_line: 1.5 };
        let walls = boundaries(&hall);
        let inside = |p: DVec3| walls.iter().all(|wall| wall.depth(p) < 0.0);
        assert!(inside(DVec3::new(-1.49, 1.0, 0.0)) && !inside(DVec3::new(-1.51, 1.0, 0.0)));
        assert!(inside(DVec3::new(8.49, 1.0, 0.0)) && !inside(DVec3::new(8.51, 1.0, 0.0)));
        assert!(inside(DVec3::new(0.0, 1.0, 1.99)) && !inside(DVec3::new(0.0, 1.0, -2.01)));
    }
}
