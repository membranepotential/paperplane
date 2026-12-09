//! The flight of a folded plane: one rigid body, air forces per strip.
//! See `docs/flight/README.md`.
//!
//! Frames: the world has `+X` down the hall in the throw direction, `+Y` up
//! and `+Z` to the thrower's right. The body frame has its origin at the
//! centre of mass and the axes of the plane frame: `+x` nose, `+y` up, `+z`
//! right wing.
//!
//! The parts, in the order of the doc:
//!
//! - [`FlightModel`]: mass properties and aerodynamic surfaces of a plane.
//! - [`SurfaceLoad`]: the air force on one surface (decisions D10 and D11).
//! - [`Simulation`] and [`simulate`]: throw, integrator (D12) and landing.

mod aero;
mod model;
mod sim;
mod surface;

pub use aero::SurfaceLoad;
pub use model::{FlightModel, ModelError};
pub use sim::{Landing, Obstacle, Quantity, Simulation, SimulationError, Trajectory, simulate};

use paper_geom::{Angle, DQuat, DVec3};

/// Length of one physics step in seconds (decision D12).
pub const PHYSICS_DT: f64 = 0.0005;

/// How the plane is thrown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThrowParams {
    /// Speed at release in m/s.
    pub speed: f64,
    /// Angle of the velocity above the horizon.
    pub elevation: Angle,
    /// Angle of the nose above the velocity: the angle of attack at release.
    pub pitch_offset: Angle,
    /// Roll to the right at release.
    pub bank: Angle,
    /// Angle of the nose to the right of the velocity at release.
    pub yaw_offset: Angle,
    /// Angular velocity at release, body frame, rad/s.
    pub spin: DVec3,
    /// Height of the centre of mass above the floor at release, in metres.
    pub release_height: f64,
}

impl Default for ThrowParams {
    /// A gentle, level throw at walking pace with a little angle of attack.
    fn default() -> Self {
        ThrowParams {
            speed: 5.0,
            elevation: Angle::ZERO,
            pitch_offset: Angle::from_degrees(5.0),
            bank: Angle::ZERO,
            yaw_offset: Angle::ZERO,
            spin: DVec3::ZERO,
            release_height: 1.8,
        }
    }
}

/// The hall. The thrower stands on the throw line at `X = 0`, in the middle of
/// the width.
///
/// The hall spans `X` from `-throw_line` to `length - throw_line`, `Y` from 0
/// (floor) to `height`, and `Z` from `-width / 2` to `width / 2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hall {
    /// From the back wall to the front wall, metres.
    pub length: f64,
    pub width: f64,
    pub height: f64,
    /// Distance in metres from the back wall to the throw line. The thrower
    /// needs some room behind the line, and a plane released at `X = 0` must
    /// not start inside the wall.
    pub throw_line: f64,
}

impl Default for Hall {
    /// The long timber hall of the game, with the throw line 2 m in front of
    /// the back wall.
    fn default() -> Self {
        Hall { length: 120.0, width: 30.0, height: 15.0, throw_line: 2.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Environment {
    /// kg/m³. Zero switches the air off.
    pub air_density: f64,
    /// m²/s.
    pub kinematic_viscosity: f64,
    /// m/s², positive.
    pub gravity: f64,
    pub hall: Hall,
}

impl Default for Environment {
    /// Air of the International Standard Atmosphere at sea level, standard
    /// gravity, and the default hall.
    fn default() -> Self {
        Environment { air_density: 1.225, kinematic_viscosity: 1.4607e-5, gravity: 9.80665, hall: Hall::default() }
    }
}

/// The tunable numbers of the force model (decisions D10 and D11). The
/// defaults are the start values from `docs/flight/README.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeroParams {
    /// Angle of attack at which the flow separates.
    pub stall_angle: Angle,
    /// Width of the transition from attached to separated flow.
    pub stall_width: Angle,
    /// Force coefficient of a plate held across the flow.
    pub c90: f64,
    /// Added to the laminar skin friction, for the blunt folded edges.
    pub extra_friction: f64,
    /// Strips per surface. Zero switches the air force off.
    pub strips: usize,
    /// Stations per strip. Zero switches the air force off.
    pub stations: usize,
}

impl Default for AeroParams {
    /// Stall angle, stall width and `c90` from Li et al. (2022). The doc names
    /// no start value for `extra_friction`, so it starts at zero and is left
    /// to tuning. 16 strips of 8 stations give 128 stations per surface.
    fn default() -> Self {
        AeroParams {
            stall_angle: Angle::from_degrees(14.0),
            stall_width: Angle::from_degrees(6.0),
            c90: 1.9,
            extra_friction: 0.0,
            strips: 16,
            stations: 8,
        }
    }
}

/// Position and motion of the plane at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RigidState {
    /// Centre of mass, world frame, metres.
    pub position: DVec3,
    /// World frame, m/s.
    pub velocity: DVec3,
    /// Rotates the body frame into the world frame.
    pub orientation: DQuat,
    /// Body frame, rad/s.
    pub angular_velocity: DVec3,
}

impl RigidState {
    /// A point given in the body frame, moved to the world frame.
    pub fn to_world(&self, body_point: DVec3) -> DVec3 {
        self.position + self.orientation * body_point
    }
}
