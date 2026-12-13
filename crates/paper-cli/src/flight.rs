//! The work of the tool: get the plane of a [`FlightRequest`], then fly it in the
//! default hall and air of `paper-flight` with the paper the request asks
//! for. No printing here; `main` prints the results.
//!
//! A paper of the throw screen flies through `simulate_paper`, which
//! records the flight of `PaperFlight::new`, the one place in
//! `paper-flight` that chooses how a throw flies (D68, D73), with the
//! bending model the screen builds. So a throw of the tool lands where
//! the same throw on the screen lands, and the `paper-cli` line of the
//! session log reproduces the result card.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use paper_flight::flex::{FlexError, FlexModel, Layers, PaperBend};
use paper_flight::structure::{StiffnessError, StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Environment, FlightModel, FlightReport, Handling, Plane, Trajectory, simulate, simulate_paper,
};
use paper_fold::{FoldProgram, Packet, PlaneGeometry, fixtures, fold, parse_program, shape};

use crate::error::{Error, ProgramProblem};
use crate::request::{Fixture, FlightRequest, FoldSource, Paper, PlaneSource};

/// A flown plane: what happened, and what its shape says about it.
#[derive(Debug)]
pub struct Flight {
    pub trajectory: Trajectory,
    /// Bending paper: how far it bent at most over the flight, at a fold and
    /// between the folds. `None` for a plane that flew stiff.
    pub bent: Option<PaperBend>,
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

/// The plane that `source` names: a fixture, or folded and shaped from a
/// fold program.
pub fn geometry(source: &PlaneSource) -> Result<PlaneGeometry, Error> {
    let source = match source {
        PlaneSource::Fixture(Fixture::FlatSheet) => return Ok(fixtures::flat_sheet()),
        PlaneSource::Fixture(Fixture::WeightedPlate { folds }) => return Ok(fixtures::weighted_plate(*folds)),
        PlaneSource::Fixture(Fixture::Dart) => return Ok(fixtures::dart()),
        PlaneSource::Folded(source) => source,
    };
    let (program, packet) = folded(source)?;
    match source {
        FoldSource::Program(path) => {
            shape(&packet, &program.shape).map_err(|e| refused(path, ProgramProblem::Shape(e)))
        }
        // A test of `paper-fold` shapes every preset.
        FoldSource::Preset(_) => Ok(shape(&packet, &program.shape).expect("a preset has a shape")),
    }
}

/// The crease pattern of the folded plane as the text of a FOLD file,
/// exactly as `paper-fold` writes it.
pub fn crease_pattern(source: &FoldSource) -> Result<String, Error> {
    folded(source).map(|(_, packet)| packet.to_fold_json())
}

/// The fold program of `source` and the packet it folds.
fn folded(source: &FoldSource) -> Result<(FoldProgram, Packet), Error> {
    let (program, path) = match source {
        FoldSource::Preset(preset) => {
            // A test of `paper-fold` folds every preset.
            let program = preset.program();
            let packet = fold(&program).expect("a preset folds");
            return Ok((program, packet));
        }
        FoldSource::Program(path) => {
            let text = fs::read_to_string(path).map_err(|e| refused(path, ProgramProblem::Read(e)))?;
            (parse_program(&text).map_err(|e| refused(path, ProgramProblem::Parse(e)))?, path)
        }
    };
    let packet = fold(&program).map_err(|e| refused(path, ProgramProblem::Fold(e)))?;
    Ok((program, packet))
}

fn refused(path: &Path, problem: ProgramProblem) -> Error {
    Error::Program { path: path.to_owned(), problem: Box::new(problem) }
}

/// Throws the plane of `geometry`, whose flight model is `model`, as
/// `request` says.
pub fn fly(geometry: &PlaneGeometry, model: FlightModel, request: &FlightRequest) -> Result<Flight, Error> {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let (throw, max_time) = (request.throw, request.max_time);
    let handling = model.handling(&environment, &params);
    let (trajectory, bent, unbendable) = match request.paper {
        Paper::Rigid => (simulate(model, throw, environment, params, max_time).map_err(Error::Flight)?, None, None),
        Paper::Screen { mode: paper, stiffness } => {
            let (plane, unbendable) = match bending_model(geometry, &model, stiffness) {
                Ok(flex) => (Plane::Bendable(Arc::new(flex)), None),
                Err(why) => (Plane::Unbendable(model), Some(why)),
            };
            let (trajectory, bent) =
                simulate_paper(plane, paper, throw, environment, params, max_time).map_err(Error::Flight)?;
            (trajectory, bent, unbendable)
        }
    };
    let report = FlightReport::new(&trajectory, &handling, &params).expect("a trajectory starts with the release");
    Ok(Flight { trajectory, bent, unbendable, handling, report })
}

/// The bending model of the plane of `geometry` and `model`, built as the
/// throw screen builds it: copy paper `stiffness` times as stiff, loose
/// layers.
fn bending_model(geometry: &PlaneGeometry, model: &FlightModel, stiffness: f64) -> Result<FlexModel, Unbendable> {
    let params = StiffnessParams::default().times(stiffness);
    let structure = Structure::new(geometry, model, params).map_err(Unbendable::Stiffness)?;
    FlexModel::new(geometry, structure, Layers::Loose).map_err(Unbendable::Model)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use paper_flight::{Ending, Obstacle, PaperMode, Simulation, ThrowParams};
    use paper_geom::Angle;

    use super::*;

    fn presets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../paper-fold/presets")
    }

    /// A throw of a preset, 10° upward with the nose 5° above the path, as
    /// review R13 threw them.
    fn request(name: &str, speed: f64, paper: PaperMode) -> FlightRequest {
        FlightRequest {
            plane: PlaneSource::Folded(FoldSource::Program(presets().join(format!("{name}.ron")))),
            throw: ThrowParams { speed, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() },
            paper: Paper::Screen { mode: paper, stiffness: 1.0 },
            max_time: 60.0,
            csv: None,
            report: None,
        }
    }

    /// The tool's flight of `request`, and the bending model the throw
    /// screen builds for its plane, made here from `paper-flight` alone.
    fn flown(request: &FlightRequest) -> (Flight, Arc<FlexModel>) {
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
    /// showed, and every gallery plane at 10 and 20 m/s. Since D93 The
    /// Stable at 25 m/s no longer stops at a wall 2 m behind the line, which
    /// the hall did not have: it completes its loop and lands on the floor.
    /// Since the force of the turning air (D103) it lands after 2.29 s at
    /// −1.66 m (2.27 s, −2.08 m before), and The Basic at 15 m/s after
    /// 0.43 s at 3.24 m (0.42 s, 3.25 m).
    #[test]
    fn the_default_paper_flies_as_the_screens_stiff_paper() {
        let reviewed: [(&str, f64, AsOnTheScreen); 3] = [
            ("the_stable", 25.0, |ending| {
                matches!(ending, Ending::Landed(at) if at.obstacle == Obstacle::Floor && near(at.time, 2.29)
                        && near(at.distance, -1.66))
            }),
            ("the_basic", 15.0, |ending| {
                matches!(ending, Ending::Landed(at) if at.obstacle == Obstacle::Floor && near(at.time, 0.43)
                    && near(at.distance, 3.24))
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
        assert!(flight.bent.is_some_and(|bent| bent.largest().degrees() > 1.0), "{:?}", flight.bent);
    }
}
