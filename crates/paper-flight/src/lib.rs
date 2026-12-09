//! The flight of a folded plane: one rigid body, air forces per strip.
//! See `docs/flight/README.md`.
//!
//! NOT IMPLEMENTED YET. The types and signatures are the target for
//! workstream B, see `docs/ROADMAP.md`. Private fields are for that
//! workstream to design.
//!
//! Frames: the world has `+X` down the hall in the throw direction, `+Y` up
//! and `+Z` to the thrower's right. The body frame has its origin at the
//! centre of mass and the axes of the plane frame: `+x` nose, `+y` up, `+z`
//! right wing.

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DMat3, DQuat, DVec3};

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

/// The hall. The thrower stands at `X = 0`, in the middle of the width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hall {
    pub length: f64,
    pub width: f64,
    pub height: f64,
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
    /// Strips per surface.
    pub strips: usize,
    /// Stations per strip.
    pub stations: usize,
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

/// Why a geometry cannot fly.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ModelError {
    #[error("the plane has no panels")]
    Empty,
}

/// Everything about a plane that the simulation needs and that does not change
/// during a flight: mass properties and aerodynamic surfaces.
#[derive(Debug, Clone)]
pub struct FlightModel {
    _private: (),
}

impl FlightModel {
    pub fn new(_plane: &PlaneGeometry) -> Result<Self, ModelError> {
        todo!("workstream B")
    }

    /// Kilograms.
    pub fn mass(&self) -> f64 {
        todo!("workstream B")
    }

    /// In the plane frame of the [`PlaneGeometry`] the model was built from.
    pub fn center_of_mass(&self) -> DVec3 {
        todo!("workstream B")
    }

    /// About the centre of mass, body frame, kg·m².
    pub fn inertia(&self) -> DMat3 {
        todo!("workstream B")
    }
}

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
    /// Horizontal distance from the throw line (`X = 0`) to the point of contact.
    pub distance: f64,
    pub obstacle: Obstacle,
}

/// A flight in progress.
#[derive(Debug, Clone)]
pub struct Simulation {
    _private: (),
}

impl Simulation {
    pub fn new(_model: FlightModel, _throw: ThrowParams, _environment: Environment, _params: AeroParams) -> Self {
        todo!("workstream B")
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns the landing once the
    /// plane has touched something; further calls change nothing.
    pub fn step(&mut self) -> Option<Landing> {
        todo!("workstream B")
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        todo!("workstream B")
    }

    pub fn state(&self) -> &RigidState {
        todo!("workstream B")
    }
}

/// A recorded flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajectory {
    /// Seconds between two samples.
    pub sample_interval: f64,
    pub samples: Vec<RigidState>,
    /// `None` if the flight was cut off before the plane touched anything.
    pub landing: Option<Landing>,
}

/// Flies the plane until it lands or `max_time` seconds have passed.
pub fn simulate(
    _model: FlightModel,
    _throw: ThrowParams,
    _environment: Environment,
    _params: AeroParams,
    _max_time: f64,
) -> Trajectory {
    todo!("workstream B")
}
