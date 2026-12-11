//! A whole flight, recorded: the state after every step until the flight
//! ends or the time runs out.

use std::sync::Arc;

use paper_geom::Angle;

use super::input::check_max_time;
use super::{CheckedFlight, Ending, Landing, PaperFlight, PaperMode, Plane, Simulation, SimulationError, Strain};
use crate::structure::Structure;
use crate::{AeroParams, Environment, FlightModel, PHYSICS_DT, RigidState, ThrowParams};

/// A recorded flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajectory {
    /// Seconds between two samples. A caller that keeps only every nth
    /// state and the last one may end with one sample off this grid: with
    /// an [`Ending`] its time is the ending's; without one it is known only
    /// to within one interval.
    pub sample_interval: f64,
    /// The state at release and after every step.
    pub samples: Vec<RigidState>,
    /// `None` if the flight was cut off before it ended.
    pub ending: Option<Ending>,
    /// See [`Strain`]. Empty for a flight without a stiffness check.
    pub strains: Vec<Strain>,
}

impl Trajectory {
    /// The landing, if the flight ended with one.
    pub fn landing(&self) -> Option<Landing> {
        self.ending.and_then(|ending| ending.landing())
    }

    /// Seconds from release to the last sample.
    pub fn duration(&self) -> f64 {
        self.samples.len().saturating_sub(1) as f64 * self.sample_interval
    }
}

/// Flies the plane until it lands or `max_time` seconds have passed.
/// `max_time` is at most [`MAX_FLIGHT_TIME`](super::MAX_FLIGHT_TIME). The plane is taken as
/// perfectly stiff; see [`simulate_with_structure`].
pub fn simulate(
    model: FlightModel,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<Trajectory, SimulationError> {
    check_max_time(max_time)?;
    let mut simulation = Simulation::new(model, throw, environment, params)?;
    let samples = record(*simulation.state(), max_time, || (simulation.step().is_some(), *simulation.state()));
    let ending = simulation.landing().map(Ending::Landed);
    Ok(Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains: Vec::new() })
}

/// Flies the plane of `structure` until it lands, folds up
/// ([`CheckedFlight`]) or `max_time` seconds have passed.
pub fn simulate_with_structure(
    structure: Arc<Structure>,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<Trajectory, SimulationError> {
    check_max_time(max_time)?;
    let mut flight = CheckedFlight::new(structure, throw, environment, params)?;
    let samples =
        record(*flight.simulation().state(), max_time, || (flight.step().is_some(), *flight.simulation().state()));
    Ok(Trajectory { sample_interval: PHYSICS_DT, samples, ending: flight.ending(), strains: flight.strains().to_vec() })
}

/// Flies `plane` with `paper` as the throw screen flies it
/// ([`PaperFlight::new`], D68, D73) until it lands, folds up or `max_time`
/// seconds have passed, as [`simulate`] flies a stiff plane. Also returns,
/// for a flight of bending paper, the largest turn of a part against its
/// fold line over the flight; `None` for a plane that flies stiff.
pub fn simulate_paper(
    plane: Plane,
    paper: PaperMode,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<(Trajectory, Option<Angle>), SimulationError> {
    check_max_time(max_time)?;
    let (mut simulation, flex) = match PaperFlight::new(plane, paper, throw, environment, params)? {
        PaperFlight::Stiff(simulation) => (simulation, None),
        PaperFlight::Bending { simulation, flex } => (simulation, Some(flex)),
    };
    // The largest turn now, radians. A plane too stiff for any mode below
    // the cap has no shape: it stays unbent.
    let turn = |simulation: &Simulation| {
        flex.as_deref().map(|flex| {
            simulation
                .shape()
                .map_or(0.0, |shape| flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max))
        })
    };
    let mut most = turn(&simulation);
    let samples = record(*simulation.state(), max_time, || {
        let ended = simulation.advance().is_some();
        most = most.zip(turn(&simulation)).map(|(most, now)| most.max(now));
        (ended, *simulation.state())
    });
    let (ending, strains) = (simulation.ending(), simulation.strains().to_vec());
    Ok((Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains }, most.map(Angle::from_radians)))
}

/// The state at release and after every step of a flight. `step` advances
/// the flight and returns whether it has ended, and the new state.
fn record(release: RigidState, max_time: f64, mut step: impl FnMut() -> (bool, RigidState)) -> Vec<RigidState> {
    let mut samples = vec![release];
    // Counting steps instead of comparing times avoids one step too many or
    // too few from rounding.
    let steps = (max_time / PHYSICS_DT).round() as usize;
    for _ in 0..steps {
        let (ended, state) = step();
        samples.push(state);
        if ended {
            break;
        }
    }
    samples
}
