//! The work of the tool: get the plane of a [`Request`], then fly it in the
//! default hall and air of `paper-flight` with the paper the request asks
//! for. No printing here; `main` prints the results.
//!
//! A paper of the throw screen flies through `PaperFlight::new`, the one
//! place in `paper-flight` that chooses how a throw flies (D68, D73), with
//! the bending model the screen builds. So a throw of the tool lands where
//! the same throw on the screen lands, and the `paper-cli` line of the
//! session log reproduces the result card.

use std::fs;
use std::sync::Arc;

use paper_flight::flex::{FlexError, FlexModel, Layers};
use paper_flight::structure::{StiffnessError, StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Environment, FlightModel, FlightReport, Handling, MAX_FLIGHT_TIME, PHYSICS_DT, PaperFlight, Plane,
    Quantity, Simulation, SimulationError, Trajectory, simulate,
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
    /// the flight. `None` for a plane that flew stiff.
    pub bent: Option<Angle>,
    /// Why a plane flew rigid although a paper of the throw screen was
    /// asked for: its bending cannot be worked out.
    pub unbendable: Option<Unbendable>,
    pub handling: Handling,
    pub report: FlightReport,
}

/// Why a plane has no bending model. It then flies rigid with either paper
/// of the throw screen and never folds up, as on the screen.
#[derive(Debug)]
pub enum Unbendable {
    /// The stiffness, on which the bending model builds, cannot be worked
    /// out.
    Stiffness(StiffnessError),
    /// `FlexModel::new` refused the plane.
    Model(FlexError),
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
    let (trajectory, bent, unbendable) = match request.paper {
        Paper::Rigid => (simulate(model, throw, environment, params, max_time).map_err(Error::Flight)?, None, None),
        Paper::Screen(paper) => {
            check_max_time(max_time)?;
            let (plane, unbendable) = match bending_model(geometry, &model) {
                Ok(flex) => (Plane::Bendable(Arc::new(flex)), None),
                Err(why) => (Plane::Unbendable(model), Some(why)),
            };
            let flight = PaperFlight::new(plane, paper, throw, environment, params).map_err(Error::Flight)?;
            let (trajectory, bent) = record(flight, max_time);
            (trajectory, bent, unbendable)
        }
    };
    let report = FlightReport::new(&trajectory, &handling, &params).expect("a trajectory starts with the release");
    Ok(Flight { trajectory, bent, unbendable, handling, report })
}

/// The bending model of the plane of `geometry` and `model`, built as the
/// throw screen builds it: the default stiffness, loose layers.
fn bending_model(geometry: &PlaneGeometry, model: &FlightModel) -> Result<FlexModel, Unbendable> {
    let structure = Structure::new(geometry, model, StiffnessParams::default()).map_err(Unbendable::Stiffness)?;
    FlexModel::new(geometry, structure, Layers::Loose).map_err(Unbendable::Model)
}

/// `simulate` refuses a flight time out of range before it flies; so does a
/// paper of the throw screen.
fn check_max_time(max_time: f64) -> Result<(), Error> {
    if (0.0..=MAX_FLIGHT_TIME).contains(&max_time) {
        Ok(())
    } else {
        Err(Error::Flight(SimulationError::OutOfRange { quantity: Quantity::MaxTime, value: max_time }))
    }
}

/// Flies `flight` until it lands, folds up or `max_time` seconds have
/// passed, as `simulate` does a stiff one. For bending paper also returns
/// the largest turn of a part against its fold line over the flight.
fn record(flight: PaperFlight, max_time: f64) -> (Trajectory, Option<Angle>) {
    let (mut simulation, flex) = match flight {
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
    let mut samples = vec![*simulation.state()];
    let mut most = turn(&simulation);
    let mut ending = None;
    // Counting steps, as `simulate` does: no step too many or too few.
    for _ in 0..(max_time / PHYSICS_DT).round() as usize {
        ending = simulation.advance();
        samples.push(*simulation.state());
        most = most.zip(turn(&simulation)).map(|(most, now)| most.max(now));
        if ending.is_some() {
            break;
        }
    }
    let strains = simulation.strains().to_vec();
    let trajectory = Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains };
    (trajectory, most.map(Angle::from_radians))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use paper_flight::{Ending, Obstacle, PaperMode, ThrowParams};

    use super::*;

    fn presets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/presets")
    }

    /// A throw of a preset, 10° upward with the nose 5° above the path, as
    /// review R13 threw them.
    fn request(name: &str, speed: f64, paper: PaperMode) -> Request {
        Request {
            plane: PlaneSource::Program(presets().join(format!("{name}.ron"))),
            throw: ThrowParams { speed, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() },
            paper: Paper::Screen(paper),
            max_time: 60.0,
            csv: None,
            report: None,
        }
    }

    /// The tool's flight of `request`, and the bending model the throw
    /// screen builds for its plane, made here from `paper-flight` alone.
    fn flown(request: &Request) -> (Flight, Arc<FlexModel>) {
        let plane = geometry(&request.plane).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let flight = fly(&plane, model.clone(), request).unwrap();
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
        (flight, Arc::new(FlexModel::new(&plane, structure, Layers::Loose).unwrap()))
    }

    /// The ending of `simulation`, flown for at most 60 s.
    fn ending(simulation: &mut Simulation) -> Ending {
        (0..120_000).find_map(|_| simulation.advance()).expect("the flight ends within 60 s")
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.005
    }

    /// Whether an ending is the one the throw screen showed, to the
    /// hundredth printed on its card.
    type AsOnTheScreen = fn(Ending) -> bool;

    /// Review R13, finding 2: without options the tool flies the throw
    /// screen's stiff paper (D68). Each throw ends as
    /// `Simulation::stiff_watched` with the screen's bending model ends it,
    /// to the bit: the review's three throws, which end as the screen
    /// showed, and every gallery plane at 10 and 20 m/s.
    #[test]
    fn the_default_paper_flies_as_the_screens_stiff_paper() {
        let reviewed: [(&str, f64, AsOnTheScreen); 3] = [
            (
                "the_stable",
                25.0,
                |ending| matches!(ending, Ending::Landed(at) if at.obstacle == Obstacle::Wall && near(at.time, 1.19)),
            ),
            ("the_basic", 15.0, |ending| {
                matches!(ending, Ending::Landed(at) if at.obstacle == Obstacle::Floor && near(at.time, 0.42)
                    && near(at.distance, 3.25))
            }),
            ("the_basic", 25.0, |ending| matches!(ending, Ending::FoldedUp(at) if near(at.time, 0.12))),
        ];
        let gallery: Vec<String> = fs::read_dir(presets())
            .unwrap()
            .map(|entry| entry.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(gallery.len(), 8, "{gallery:?}");
        let any: AsOnTheScreen = |_| true;
        let throws = gallery.iter().flat_map(|name| [(name.as_str(), 10.0, any), (name.as_str(), 20.0, any)]);
        // Each throw builds two bending models; side by side the test takes
        // seconds instead of most of a minute.
        std::thread::scope(|scope| {
            for (name, speed, as_on_the_screen) in reviewed.into_iter().chain(throws) {
                scope.spawn(move || {
                    let request = request(name, speed, PaperMode::Stiff);
                    let (flight, flex) = flown(&request);
                    let (environment, params) = (Environment::default(), AeroParams::default());
                    let mut watched = Simulation::stiff_watched(flex, request.throw, environment, params).unwrap();
                    let ending = ending(&mut watched);
                    println!("{name} at {speed} m/s: {ending:?}");
                    assert_eq!(flight.trajectory.ending, Some(ending), "{name} at {speed} m/s");
                    assert_eq!(flight.trajectory.samples.last(), Some(watched.state()), "{name} at {speed} m/s");
                    assert_eq!(flight.trajectory.strains, watched.strains(), "{name} at {speed} m/s");
                    assert!(flight.unbendable.is_none() && flight.bent.is_none());
                    assert!(as_on_the_screen(ending), "{name} at {speed} m/s: {ending:?}");
                });
            }
        });
    }

    /// `--bending` flies the throw screen's bending paper: the flight of
    /// `Simulation::flexible` with the screen's bending model, and the
    /// largest turn of a part over it.
    #[test]
    fn bending_paper_flies_as_the_screens_bending_paper() {
        let request = request("the_basic", 12.0, PaperMode::Bending);
        let (flight, flex) = flown(&request);
        let (environment, params) = (Environment::default(), AeroParams::default());
        let mut flexible = Simulation::flexible(flex, request.throw, environment, params).unwrap();
        assert_eq!(flight.trajectory.ending, Some(ending(&mut flexible)));
        assert_eq!(flight.trajectory.strains, flexible.strains());
        assert!(flight.bent.is_some_and(|bent| bent.degrees() > 1.0), "{:?}", flight.bent);
    }
}
