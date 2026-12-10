//! The work of the tool: get the plane of a [`Request`], then fly it in the
//! default hall and air of `paper-flight` with the paper the request asks
//! for. No printing here; `main` prints the results.

use std::fs;
use std::sync::Arc;

use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Environment, FlightModel, FlightReport, Handling, MAX_FLIGHT_TIME, PHYSICS_DT, Quantity, Simulation,
    SimulationError, ThrowParams, Trajectory, simulate, simulate_with_structure,
};
use paper_fold::{PlaneGeometry, fixtures, fold, parse_program, shape};
use paper_geom::Angle;

use crate::error::{Error, ProgramProblem};
use crate::request::{Fixture, Paper, PlaneSource, Request};

/// A flown plane: what happened, and what its shape says about it.
#[derive(Debug)]
pub struct Flight {
    pub trajectory: Trajectory,
    /// Bending paper: the largest turn of a part against its fold line over
    /// the flight. `None` for stiff paper.
    pub bent: Option<Angle>,
    pub handling: Handling,
    pub report: FlightReport,
}

/// The plane that `source` names: a fixture, or folded and shaped from the
/// program file.
pub fn geometry(source: &PlaneSource) -> Result<PlaneGeometry, Error> {
    let path = match source {
        PlaneSource::Fixture(Fixture::FlatSheet) => return Ok(fixtures::flat_sheet()),
        PlaneSource::Fixture(Fixture::WeightedPlate { folds }) => return Ok(fixtures::weighted_plate(*folds)),
        PlaneSource::Fixture(Fixture::Dart) => return Ok(fixtures::dart()),
        PlaneSource::Program(path) => path,
    };
    let refused = |problem| Error::Program { path: path.clone(), problem: Box::new(problem) };
    let text = fs::read_to_string(path).map_err(|e| refused(ProgramProblem::Read(e)))?;
    let program = parse_program(&text).map_err(|e| refused(ProgramProblem::Parse(e)))?;
    let packet = fold(&program).map_err(|e| refused(ProgramProblem::Fold(e)))?;
    shape(&packet, &program.shape).map_err(|e| refused(ProgramProblem::Shape(e)))
}

/// Throws the plane of `geometry`, whose flight model is `model`, as
/// `request` says.
pub fn fly(geometry: &PlaneGeometry, model: FlightModel, request: &Request) -> Result<Flight, Error> {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let (throw, max_time) = (request.throw, request.max_time);
    let handling = model.handling(&environment, &params);
    // How stiff the plane is, for the stiffness check and for bending paper.
    let structure = || Structure::new(geometry, &model, StiffnessParams::default());
    let (trajectory, bent) = match request.paper {
        Paper::Stiff => (simulate(model, throw, environment, params, max_time).map_err(Error::Flight)?, None),
        Paper::Checked => {
            let structure = Arc::new(structure().map_err(Error::Stiffness)?);
            (simulate_with_structure(structure, throw, environment, params, max_time).map_err(Error::Flight)?, None)
        }
        Paper::Bending => {
            let structure = structure().map_err(Error::BendingStiffness)?;
            let flex = FlexModel::new(geometry, structure, Layers::Loose).map_err(Error::Bending)?;
            let (trajectory, bent) = simulate_bending(flex, throw, environment, params, max_time)?;
            (trajectory, Some(bent))
        }
    };
    let report = FlightReport::new(&trajectory, &handling, &params).expect("a trajectory starts with the release");
    Ok(Flight { trajectory, bent, handling, report })
}

/// Flies the bending plane `flex` until it lands, folds up or `max_time`
/// seconds have passed, as `simulate` does a stiff one. Also returns the
/// largest turn of a part against its fold line over the flight.
fn simulate_bending(
    flex: FlexModel,
    throw: ThrowParams,
    environment: Environment,
    params: AeroParams,
    max_time: f64,
) -> Result<(Trajectory, Angle), Error> {
    if !(0.0..=MAX_FLIGHT_TIME).contains(&max_time) {
        return Err(Error::Flight(SimulationError::OutOfRange { quantity: Quantity::MaxTime, value: max_time }));
    }
    let flex = Arc::new(flex);
    let mut simulation = Simulation::flexible(Arc::clone(&flex), throw, environment, params).map_err(Error::Flight)?;
    let turn = |simulation: &Simulation| {
        simulation
            .shape()
            .map_or(0.0, |shape| flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max))
    };
    let mut samples = vec![*simulation.state()];
    let mut most = turn(&simulation);
    let mut ending = None;
    // Counting steps, as `simulate` does: no step too many or too few.
    for _ in 0..(max_time / PHYSICS_DT).round() as usize {
        ending = simulation.advance();
        samples.push(*simulation.state());
        most = most.max(turn(&simulation));
        if ending.is_some() {
            break;
        }
    }
    let trajectory = Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains: Vec::new() };
    Ok((trajectory, Angle::from_radians(most)))
}
