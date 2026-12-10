#![doc = include_str!("../README.md")]

mod added_mass;
mod aero;
pub mod flex;
mod handling;
mod lattice;
mod model;
mod polar;
mod report;
mod sim;
pub mod structure;
mod surface;

pub use aero::SurfaceLoad;
pub use handling::{Balance, BalanceVerdict, BankAfterError, Glide, Handling, SpeedRange, Trim, YawStability};
pub use model::{FlightModel, ModelError};
pub use polar::{Causes, Polar, PolarPoint};
pub use report::{FlightClass, FlightEvent, FlightNumbers, FlightReport, Moment, Sideways, Tip};
pub use sim::{
    CheckedFlight, Ending, FOLD_TIME, FoldUp, GuardActivity, Landing, MAX_FLIGHT_TIME, MAX_THROW_SPEED, MAX_THROW_SPIN,
    Obstacle, Quantity, Simulation, SimulationError, Strain, Trajectory, simulate, simulate_with_structure,
};

use paper_geom::{Angle, DQuat, DVec3};

/// Length of one physics step in seconds (decision D12).
pub const PHYSICS_DT: f64 = 0.0005;

/// How the plane is thrown.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct ThrowParams {
    /// Speed at release in m/s.
    pub speed: f64,
    /// Horizontal direction of the throw: 0 along the hall (`+X`), positive
    /// toward the right (`+Z`). The velocity and the plane turn together.
    pub heading: Angle,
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
            heading: Angle::ZERO,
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
    /// Angle of attack at the middle of the change from attached to
    /// separated flow on a surface without ends. From Li et al. (2022). A
    /// surface with ends keeps its flow attached longer, by the angles that
    /// Torres and Mueller (2004) measured: 30° longer at an aspect ratio of
    /// 0.5 and less, 8° longer at 2 (see the doc, "Narrow surfaces" and
    /// D29).
    pub stall_angle: Angle,
    /// Width of the transition from attached to separated flow. From Li et
    /// al. (2022).
    pub stall_width: Angle,
    /// Added to the friction coefficient of laminar flow on both sides of the
    /// paper, no unit: the drag of a real thin plate beyond laminar friction.
    /// The measured drag coefficient of a thin flat plate at zero lift is
    /// 0.0175 at a Reynolds number of 80 000 (research note 06); the laminar
    /// friction of both sides is 0.0094 there.
    pub extra_friction: f64,
    /// How fast the centre of pressure of attached flow moves back as the
    /// angle of attack grows, in chords per radian squared, on a surface
    /// without ends. From the fit of Li et al. (2022) to their
    /// measurements. A surface with ends stalls later (see
    /// [`AeroParams::stall_angle`]), and its angle of attack counts
    /// smaller in the ratio of the two stall angles (decisions D23 and
    /// D29).
    pub pressure_centre_shift: f64,
    /// Circulation that a plate in separated flow gains from turning about
    /// its span axis, no unit: `Γ = ½ · rotational_lift · s · c² · ω`. The
    /// value fitted by Pomerenk and Ristroph (2025, as quoted in research
    /// note 06); Andersen, Pesavento and Wang (2005) found 1.0 to 1.4 (their
    /// table 4). Both fits are for plates in plane flow. `s` is the share of
    /// that circulation which a surface of finite span keeps,
    /// `AR / (2 + √(AR² + 4))` with its aspect ratio `AR` (Helmbold's lift
    /// slope over 2π): 0.24 for a square, 0.54 at `AR` 3, 1 without ends.
    pub rotational_lift: f64,
}

impl Default for AeroParams {
    /// The start values of `docs/flight/README.md`, decision D11.
    fn default() -> Self {
        AeroParams {
            stall_angle: Angle::from_degrees(14.0),
            stall_width: Angle::from_degrees(6.0),
            extra_friction: 0.008,
            pressure_centre_shift: 3.5,
            rotational_lift: 1.1,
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
