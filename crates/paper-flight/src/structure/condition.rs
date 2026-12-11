//! The steady flight in which the stiffness check loads a plane, and the
//! air loads of that flight.

use paper_geom::{Angle, DVec3};

use super::StiffnessError;
#[cfg(doc)]
use super::StiffnessReport;
use crate::{AeroParams, Environment, FlightModel, Hall, Simulation, SurfaceLoad, ThrowParams};

/// The air loads of a [`StiffnessReport`] are computed at this speed, m/s,
/// and scaled with the square of the speed. The force along each surface
/// normal grows exactly so without rotation; only the friction along the
/// paper does not, and it does not bend the paper.
pub(super) const REFERENCE_SPEED: f64 = 10.0;

/// A steady flight: the plane moves straight at constant speed, without
/// rotation, sideslip or bank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightCondition {
    /// Air speed, m/s.
    pub speed: f64,
    /// Angle of the nose above the flight path.
    pub angle_of_attack: Angle,
    /// Angle of the flight path above the horizon; negative in a glide.
    pub flight_path: Angle,
}

impl FlightCondition {
    /// The steady glide at `angle_of_attack`: the speed and the flight path
    /// at which the air force balances the weight. Only the forces balance;
    /// the plane need not be trimmed at this angle of attack.
    pub fn glide(
        model: &FlightModel,
        angle_of_attack: Angle,
        environment: &Environment,
        aero: &AeroParams,
    ) -> Result<FlightCondition, StiffnessError> {
        let level = FlightCondition { speed: REFERENCE_SPEED, angle_of_attack, flight_path: Angle::ZERO };
        let loads = air_loads(model, &level, environment, aero)?;
        let force: DVec3 = loads.iter().map(|load| load.force).sum();
        // In the body frame the air comes from ahead and below the nose, so
        // it flows backwards and up.
        let air = DVec3::new(-angle_of_attack.cos(), angle_of_attack.sin(), 0.0);
        let (drag, lift) = (force.dot(air), force.dot(air.cross(DVec3::Z)));
        let weight = model.mass() * environment.gravity;
        if lift <= 0.0 || !lift.is_finite() {
            return Err(StiffnessError::NoLift { angle_of_attack });
        }
        let speed = REFERENCE_SPEED * (weight / lift.hypot(drag)).sqrt();
        Ok(FlightCondition { speed, angle_of_attack, flight_path: Angle::from_radians(-drag.atan2(lift)) })
    }
}

/// The air load on every surface in a steady flight, from the force model.
pub(super) fn air_loads(
    model: &FlightModel,
    condition: &FlightCondition,
    environment: &Environment,
    aero: &AeroParams,
) -> Result<Vec<SurfaceLoad>, StiffnessError> {
    let throw = ThrowParams {
        speed: condition.speed,
        elevation: condition.flight_path,
        pitch_offset: condition.angle_of_attack,
        ..ThrowParams::default()
    };
    // The hall plays no part; the default one has room for any plane.
    let environment = Environment { hall: Hall::default(), ..*environment };
    Ok(Simulation::new(model.clone(), throw, environment, *aero)?.surface_loads())
}
