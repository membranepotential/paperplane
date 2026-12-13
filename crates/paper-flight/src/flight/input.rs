//! The numbers that go into a flight, their limits, and the check that
//! every one of them is usable before a flight starts (D12).

use std::fmt;

use super::Obstacle;
use crate::{AeroParams, Environment, ThrowParams};

/// Longest flight [`simulate`](super::simulate) records, in seconds. A trajectory holds one
/// sample per step, so the limit bounds its memory: 600 s are 1.2 million
/// samples. Indoor flights last under 30 s.
pub const MAX_FLIGHT_TIME: f64 = 600.0;

/// Fastest throw the simulation accepts, in m/s. The fixed step of D12 is
/// chosen for throws up to 35 m/s; this limit leaves a margin and keeps the
/// explicit integrator away from speeds where it diverges.
pub const MAX_THROW_SPEED: f64 = 60.0;

/// Fastest spin at release the simulation accepts, in rad/s: 16 turns per
/// second, far above what a hand gives a sheet of paper.
pub const MAX_THROW_SPIN: f64 = 100.0;

/// A number that goes into a flight and is checked before the flight starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Speed,
    Heading,
    Elevation,
    PitchOffset,
    Bank,
    YawOffset,
    Spin,
    ReleaseHeight,
    AirDensity,
    KinematicViscosity,
    Gravity,
    BackWall,
    FarWall,
    HallHalfWidth,
    WallHeight,
    RoofRise,
    Bay,
    Beam,
    StallAngle,
    StallWidth,
    ExtraFriction,
    PressureCentreShift,
    RotationalLift,
    MaxTime,
}

impl Quantity {
    /// The values the quantity may take, in words.
    pub fn expected(self) -> &'static str {
        match self {
            Quantity::Speed => "0 to 60 m/s",
            Quantity::Heading | Quantity::Elevation | Quantity::PitchOffset | Quantity::Bank | Quantity::YawOffset => {
                "a finite angle"
            }
            Quantity::Spin => "at most 100 rad/s",
            Quantity::ReleaseHeight => "a finite height",
            Quantity::AirDensity
            | Quantity::Gravity
            | Quantity::ExtraFriction
            | Quantity::PressureCentreShift
            | Quantity::RotationalLift => "a finite number, not negative",
            Quantity::KinematicViscosity | Quantity::WallHeight | Quantity::StallAngle | Quantity::StallWidth => {
                "a finite number above zero"
            }
            Quantity::BackWall => "below zero, behind the throw line",
            Quantity::FarWall => "above zero, in front of the throw line",
            Quantity::HallHalfWidth | Quantity::RoofRise => "above the depth of an arch",
            Quantity::Bay => "above the width of an arch",
            Quantity::Beam => "a size not below zero, or an angle on the roof between 0° and 180°",
            Quantity::MaxTime => "0 to 600 s",
        }
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Quantity::Speed => "the speed",
            Quantity::Heading => "the heading",
            Quantity::Elevation => "the elevation",
            Quantity::PitchOffset => "the pitch offset",
            Quantity::Bank => "the bank",
            Quantity::YawOffset => "the yaw offset",
            Quantity::Spin => "the spin",
            Quantity::ReleaseHeight => "the release height",
            Quantity::AirDensity => "the air density",
            Quantity::KinematicViscosity => "the kinematic viscosity",
            Quantity::Gravity => "gravity",
            Quantity::BackWall => "the X of the back wall",
            Quantity::FarWall => "the X of the far wall",
            Quantity::HallHalfWidth => "half the width of the hall",
            Quantity::WallHeight => "the height of the side walls",
            Quantity::RoofRise => "the rise of the roof",
            Quantity::Bay => "the distance between two arches",
            Quantity::Beam => "a size of a beam",
            Quantity::StallAngle => "the stall angle",
            Quantity::StallWidth => "the stall width",
            Quantity::ExtraFriction => "the extra friction",
            Quantity::PressureCentreShift => "the shift of the centre of pressure",
            Quantity::RotationalLift => "the rotational lift",
            Quantity::MaxTime => "the longest flight time",
        })
    }
}

/// Why a flight cannot start.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum SimulationError {
    /// A number is not finite or lies outside its range. `value` is the
    /// number in SI units and radians; for the spin it is the length of the
    /// vector.
    #[error("{quantity} is {value}; it must be {}", .quantity.expected())]
    OutOfRange { quantity: Quantity, value: f64 },
    /// At release a corner of the plane lies on or beyond a side of the hall.
    #[error("the plane does not start inside the hall: a corner lies {depth:.3} m beyond {obstacle}")]
    StartsOutsideHall { obstacle: Obstacle, depth: f64 },
}

/// Checks every number of a flight. The integrator of D12 is only defined for
/// finite input in these ranges.
pub(super) fn check_input(
    throw: &ThrowParams,
    environment: &Environment,
    params: &AeroParams,
) -> Result<(), SimulationError> {
    let hall = &environment.hall;
    let (stall_angle, stall_width) = (params.stall_angle.radians(), params.stall_width.radians());
    // Each quantity with its value and whether a finite value is in range.
    let checks = [
        (Quantity::Speed, throw.speed, (0.0..=MAX_THROW_SPEED).contains(&throw.speed)),
        (Quantity::Heading, throw.heading.radians(), true),
        (Quantity::Elevation, throw.elevation.radians(), true),
        (Quantity::PitchOffset, throw.pitch_offset.radians(), true),
        (Quantity::Bank, throw.bank.radians(), true),
        (Quantity::YawOffset, throw.yaw_offset.radians(), true),
        (Quantity::Spin, throw.spin.length(), throw.spin.length() <= MAX_THROW_SPIN),
        (Quantity::ReleaseHeight, throw.release_height, true),
        (Quantity::AirDensity, environment.air_density, environment.air_density >= 0.0),
        (Quantity::KinematicViscosity, environment.kinematic_viscosity, environment.kinematic_viscosity > 0.0),
        (Quantity::Gravity, environment.gravity, environment.gravity >= 0.0),
        (Quantity::BackWall, hall.start, hall.start < 0.0),
        (Quantity::FarWall, hall.end, hall.end > 0.0),
        (Quantity::HallHalfWidth, hall.half_width, hall.half_width > hall.arch.depth),
        (Quantity::WallHeight, hall.wall_height, hall.wall_height > 0.0),
        (Quantity::RoofRise, hall.rise, hall.rise > hall.arch.depth),
        (Quantity::Bay, hall.bay, hall.bay > hall.arch.width),
        (Quantity::StallAngle, stall_angle, stall_angle > 0.0),
        (Quantity::StallWidth, stall_width, stall_width > 0.0),
        (Quantity::ExtraFriction, params.extra_friction, params.extra_friction >= 0.0),
        (Quantity::PressureCentreShift, params.pressure_centre_shift, params.pressure_centre_shift >= 0.0),
        (Quantity::RotationalLift, params.rotational_lift, params.rotational_lift >= 0.0),
    ];
    let beams = [hall.arch.depth, hall.arch.width, hall.purlin.depth, hall.purlin.width]
        .map(|size| (Quantity::Beam, size, size >= 0.0))
        .into_iter()
        .chain(
            hall.purlin_angles.map(|angle| (Quantity::Beam, angle.radians(), (0.0..=180.0).contains(&angle.degrees()))),
        );
    match checks.into_iter().chain(beams).find(|(_, value, in_range)| !(value.is_finite() && *in_range)) {
        Some((quantity, value, _)) => Err(SimulationError::OutOfRange { quantity, value }),
        None => Ok(()),
    }
}

pub(super) fn check_max_time(max_time: f64) -> Result<(), SimulationError> {
    if (0.0..=MAX_FLIGHT_TIME).contains(&max_time) {
        Ok(())
    } else {
        Err(SimulationError::OutOfRange { quantity: Quantity::MaxTime, value: max_time })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FlightModel, Simulation, simulate};
    use paper_fold::fixtures::dart;
    use paper_geom::{Angle, DVec3, HALL, Hall};

    #[test]
    fn numbers_that_are_not_finite_or_out_of_range_are_rejected() {
        let model = FlightModel::new(&dart()).unwrap();
        let start = |throw: ThrowParams, environment: Environment, params: AeroParams| {
            Simulation::new(model.clone(), throw, environment, params).map(|_| ())
        };
        let (throw, environment, params) = (ThrowParams::default(), Environment::default(), AeroParams::default());
        assert_eq!(start(throw, environment, params), Ok(()));
        let rejected = |result: Result<(), SimulationError>, expected: Quantity| match result {
            Err(SimulationError::OutOfRange { quantity, .. }) => assert_eq!(quantity, expected),
            other => panic!("expected {expected:?} out of range, got {other:?}"),
        };
        rejected(start(ThrowParams { speed: f64::NAN, ..throw }, environment, params), Quantity::Speed);
        rejected(start(ThrowParams { speed: -1.0, ..throw }, environment, params), Quantity::Speed);
        rejected(start(ThrowParams { speed: f64::INFINITY, ..throw }, environment, params), Quantity::Speed);
        let nan_bank = ThrowParams { bank: Angle::from_radians(f64::NAN), ..throw };
        rejected(start(nan_bank, environment, params), Quantity::Bank);
        let nan_heading = ThrowParams { heading: Angle::from_radians(f64::INFINITY), ..throw };
        rejected(start(nan_heading, environment, params), Quantity::Heading);
        let nan_spin = ThrowParams { spin: DVec3::new(0.0, f64::NAN, 0.0), ..throw };
        rejected(start(nan_spin, environment, params), Quantity::Spin);
        let nan_height = ThrowParams { release_height: f64::NAN, ..throw };
        rejected(start(nan_height, environment, params), Quantity::ReleaseHeight);
        rejected(start(throw, Environment { air_density: -1.0, ..environment }, params), Quantity::AirDensity);
        let no_viscosity = Environment { kinematic_viscosity: 0.0, ..environment };
        rejected(start(throw, no_viscosity, params), Quantity::KinematicViscosity);
        let no_room = Hall { start: 0.0, ..HALL };
        rejected(start(throw, Environment { hall: no_room, ..environment }, params), Quantity::BackWall);
        let low_roof = Hall { rise: 0.5, ..HALL };
        rejected(start(throw, Environment { hall: low_roof, ..environment }, params), Quantity::RoofRise);
        rejected(start(throw, environment, AeroParams { stall_width: Angle::ZERO, ..params }), Quantity::StallWidth);
        for max_time in [f64::NAN, f64::INFINITY, -1.0] {
            let result = simulate(model.clone(), throw, environment, params, max_time).map(|_| ());
            rejected(result, Quantity::MaxTime);
        }
    }
}
