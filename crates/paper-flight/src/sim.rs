//! Throw, integrator and landing. See `docs/flight/README.md`, sections
//! "Equations of motion", "D12: Fixed-step integration" and "Throw, wind and
//! landing".

use paper_geom::{DQuat, DVec3};

use crate::aero::{Station, SurfaceLoad, chord_stations, surface_load};
use crate::{AeroParams, Environment, FlightModel, Hall, PHYSICS_DT, RigidState, ThrowParams};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    Floor,
    Wall,
    Ceiling,
}

/// The end of a flight.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// A flight in progress.
#[derive(Debug, Clone)]
pub struct Simulation {
    model: FlightModel,
    environment: Environment,
    params: AeroParams,
    stations: Vec<Station>,
    state: RigidState,
    time: f64,
    landing: Option<Landing>,
}

impl Simulation {
    pub fn new(model: FlightModel, throw: ThrowParams, environment: Environment, params: AeroParams) -> Self {
        let stations = chord_stations(params.stations);
        Simulation { model, environment, params, stations, state: release(&throw), time: 0.0, landing: None }
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns the landing once the
    /// plane has touched something; further calls change nothing.
    pub fn step(&mut self) -> Option<Landing> {
        self.step_by(PHYSICS_DT)
    }

    fn step_by(&mut self, dt: f64) -> Option<Landing> {
        if self.landing.is_some() {
            return self.landing;
        }
        let next = rk4_step(&self.state, dt, |state| self.rate(state));
        self.landing = first_contact(&self.model, &self.environment.hall, &self.state, &next)
            .map(|contact| contact.at(self.time, dt));
        self.state = next;
        self.time += dt;
        self.landing
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// After the landing: the state at the end of the step in which the plane
    /// touched, so a corner may lie up to one step inside the obstacle.
    pub fn state(&self) -> &RigidState {
        &self.state
    }

    pub fn landing(&self) -> Option<Landing> {
        self.landing
    }

    pub fn model(&self) -> &FlightModel {
        &self.model
    }

    /// The air load on each aerodynamic surface in the current state.
    pub fn surface_loads(&self) -> Vec<SurfaceLoad> {
        let (air, omega) = self.body_air(&self.state);
        self.model
            .surfaces()
            .iter()
            .map(|surface| surface_load(surface, &self.stations, air, omega, &self.environment, &self.params))
            .collect()
    }

    /// Air velocity relative to the centre of mass and angular velocity, both
    /// in the body frame. There is no wind yet.
    fn body_air(&self, state: &RigidState) -> (DVec3, DVec3) {
        // Inside a Runge–Kutta step the quaternion drifts from unit length;
        // the rotation must not scale.
        let orientation = state.orientation.normalize();
        (orientation.inverse() * -state.velocity, state.angular_velocity)
    }

    /// The right-hand side of the equations of motion.
    fn rate(&self, state: &RigidState) -> Rate {
        let (air, omega) = self.body_air(state);
        let (force, torque) = self
            .model
            .surfaces()
            .iter()
            .map(|surface| surface_load(surface, &self.stations, air, omega, &self.environment, &self.params))
            .fold((DVec3::ZERO, DVec3::ZERO), |(f, t), load| (f + load.force, t + load.torque));
        let inertia = self.model.inertia();
        let gravity = DVec3::new(0.0, -self.environment.gravity, 0.0);
        Rate {
            velocity: state.velocity,
            acceleration: gravity + state.orientation.normalize() * force / self.model.mass(),
            orientation: state.orientation * DQuat::from_xyzw(omega.x, omega.y, omega.z, 0.0) * 0.5,
            angular_acceleration: self.model.inertia_inverse() * (torque - omega.cross(inertia * omega)),
        }
    }
}

/// A recorded flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajectory {
    /// Seconds between two samples.
    pub sample_interval: f64,
    /// The state at release and after every step.
    pub samples: Vec<RigidState>,
    /// `None` if the flight was cut off before the plane touched anything.
    pub landing: Option<Landing>,
}

/// Flies the plane until it lands or `max_time` seconds have passed.
pub fn simulate(
    model: FlightModel,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Trajectory {
    let mut simulation = Simulation::new(model, throw, environment, params);
    let mut samples = vec![*simulation.state()];
    // Counting steps instead of comparing times avoids one step too many or
    // too few from rounding.
    let steps = (max_time / PHYSICS_DT).round() as usize;
    for _ in 0..steps {
        let landing = simulation.step();
        samples.push(*simulation.state());
        if landing.is_some() {
            break;
        }
    }
    Trajectory { sample_interval: PHYSICS_DT, samples, landing: simulation.landing() }
}

/// The state at release. The velocity points `elevation` above the horizon
/// along `+X`. The nose is pitched up from it by `pitch_offset`, turned to the
/// right about the vertical by `yaw_offset`, and rolled to the right by `bank`.
fn release(throw: &ThrowParams) -> RigidState {
    let velocity = DQuat::from_rotation_z(throw.elevation.radians()) * DVec3::X * throw.speed;
    let orientation = DQuat::from_rotation_y(-throw.yaw_offset.radians())
        * DQuat::from_rotation_z(throw.elevation.radians() + throw.pitch_offset.radians())
        * DQuat::from_rotation_x(throw.bank.radians());
    RigidState {
        position: DVec3::new(0.0, throw.release_height, 0.0),
        velocity,
        orientation,
        angular_velocity: throw.spin,
    }
}

/// Time derivative of a [`RigidState`].
#[derive(Debug, Clone, Copy)]
struct Rate {
    velocity: DVec3,
    acceleration: DVec3,
    orientation: DQuat,
    angular_acceleration: DVec3,
}

impl Rate {
    fn weighted(rates: [(f64, Rate); 4]) -> Rate {
        rates.iter().fold(
            Rate {
                velocity: DVec3::ZERO,
                acceleration: DVec3::ZERO,
                orientation: DQuat::from_xyzw(0.0, 0.0, 0.0, 0.0),
                angular_acceleration: DVec3::ZERO,
            },
            |sum, &(w, r)| Rate {
                velocity: sum.velocity + r.velocity * w,
                acceleration: sum.acceleration + r.acceleration * w,
                orientation: sum.orientation + r.orientation * w,
                angular_acceleration: sum.angular_acceleration + r.angular_acceleration * w,
            },
        )
    }
}

fn advance(state: &RigidState, rate: &Rate, h: f64) -> RigidState {
    RigidState {
        position: state.position + rate.velocity * h,
        velocity: state.velocity + rate.acceleration * h,
        orientation: state.orientation + rate.orientation * h,
        angular_velocity: state.angular_velocity + rate.angular_acceleration * h,
    }
}

/// Classic fourth-order Runge–Kutta, then the quaternion back to unit length
/// (D12).
fn rk4_step(state: &RigidState, h: f64, rate: impl Fn(&RigidState) -> Rate) -> RigidState {
    let k1 = rate(state);
    let k2 = rate(&advance(state, &k1, h / 2.0));
    let k3 = rate(&advance(state, &k2, h / 2.0));
    let k4 = rate(&advance(state, &k3, h));
    let sum = Rate::weighted([(1.0, k1), (2.0, k2), (2.0, k3), (1.0, k4)]);
    let next = advance(state, &sum, h / 6.0);
    RigidState { orientation: next.orientation.normalize(), ..next }
}

/// Where in a step a corner first reached an obstacle.
#[derive(Debug, Clone, Copy)]
struct Contact {
    /// Fraction of the step, 0 to 1.
    fraction: f64,
    point: DVec3,
    obstacle: Obstacle,
}

impl Contact {
    fn at(self, step_start: f64, dt: f64) -> Landing {
        Landing {
            time: step_start + self.fraction * dt,
            point: self.point,
            distance: self.point.x,
            obstacle: self.obstacle,
        }
    }
}

/// The earliest contact of any corner during the step from `before` to
/// `after`. Each corner is taken to move on a straight line within the step.
fn first_contact(model: &FlightModel, hall: &Hall, before: &RigidState, after: &RigidState) -> Option<Contact> {
    let boundaries = boundaries(hall);
    model
        .corners()
        .iter()
        .flat_map(|&corner| {
            let (from, to) = (before.to_world(corner), after.to_world(corner));
            boundaries.iter().filter_map(move |boundary| {
                let (depth_from, depth_to) = (boundary.depth(from), boundary.depth(to));
                (depth_to >= 0.0).then(|| {
                    let fraction = if depth_from >= 0.0 { 0.0 } else { depth_from / (depth_from - depth_to) };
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
        side(Obstacle::Wall, DVec3::X, hall.length - Hall::SPACE_BEHIND),
        side(Obstacle::Wall, DVec3::NEG_X, Hall::SPACE_BEHIND),
        side(Obstacle::Wall, DVec3::Z, hall.width / 2.0),
        side(Obstacle::Wall, DVec3::NEG_Z, hall.width / 2.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use paper_fold::fixtures::{dart, weighted_plate};
    use paper_geom::Angle;

    fn simulation(plane: &paper_fold::PlaneGeometry, throw: ThrowParams) -> Simulation {
        let model = FlightModel::new(plane).unwrap();
        Simulation::new(model, throw, Environment::default(), AeroParams::default())
    }

    fn fly_for(mut simulation: Simulation, dt: f64, time: f64) -> RigidState {
        for _ in 0..(time / dt).round() as usize {
            simulation.step_by(dt);
        }
        *simulation.state()
    }

    /// D13: halving the time step changes the result by less than 1 mm after
    /// 1.5 s of flight. That is far below anything the player can see.
    #[test]
    fn halving_the_time_step_changes_the_flight_by_less_than_a_millimetre() {
        let throws = [
            (weighted_plate(6), ThrowParams { speed: 4.0, release_height: 10.0, ..ThrowParams::default() }),
            (
                dart(),
                ThrowParams {
                    speed: 15.0,
                    elevation: Angle::from_degrees(20.0),
                    bank: Angle::from_degrees(15.0),
                    release_height: 10.0,
                    ..ThrowParams::default()
                },
            ),
        ];
        for (plane, throw) in throws {
            let coarse = fly_for(simulation(&plane, throw), PHYSICS_DT, 1.5);
            let fine = fly_for(simulation(&plane, throw), PHYSICS_DT / 2.0, 1.5);
            let difference = coarse.position.distance(fine.position);
            eprintln!("time step halved: positions differ by {difference:.1e} m");
            assert!(difference < 1e-3);
        }
    }

    #[test]
    fn a_flight_ends_at_the_first_contact_and_stays_there() {
        let steep = ThrowParams { speed: 25.0, elevation: Angle::from_degrees(80.0), ..ThrowParams::default() };
        let mut simulation = simulation(&dart(), steep);
        let landing = (0..20_000).find_map(|_| simulation.step()).expect("the throw reaches the ceiling");
        assert_eq!(landing.obstacle, Obstacle::Ceiling);
        assert!((landing.point.y - Hall::default().height).abs() < 1e-9);
        assert!(landing.time <= simulation.time() && landing.time > simulation.time() - PHYSICS_DT);
        assert_eq!(landing.distance, landing.point.x);
        let (state, time) = (*simulation.state(), simulation.time());
        assert_eq!(simulation.step(), Some(landing));
        assert_eq!((*simulation.state(), simulation.time()), (state, time));
    }

    #[test]
    fn the_release_sets_angle_of_attack_bank_and_yaw() {
        let throw = ThrowParams {
            speed: 10.0,
            elevation: Angle::from_degrees(20.0),
            pitch_offset: Angle::from_degrees(5.0),
            bank: Angle::from_degrees(30.0),
            yaw_offset: Angle::from_degrees(10.0),
            ..ThrowParams::default()
        };
        let state = release(&throw);
        let nose = state.orientation * DVec3::X;
        let right_wing = state.orientation * DVec3::Z;
        assert!((state.velocity.angle_between(DVec3::X) - 20f64.to_radians()).abs() < 1e-12);
        // Without yaw the nose would be 25° up; yawed, it turns right (+Z).
        assert!((nose.y.asin() - 25f64.to_radians()).abs() < 1e-12);
        assert!(nose.z > 0.0);
        // Banked to the right: the right wing points down.
        assert!(right_wing.y < -0.4);
        assert_eq!(state.position, DVec3::new(0.0, 1.8, 0.0));
    }
}
