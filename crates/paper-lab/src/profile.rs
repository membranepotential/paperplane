//! Where the time of a flight goes (`docs/research/20-flight-profile.md`):
//! the wall time of the builds and flights of three planes of the gallery,
//! each case alone and repeated, with the number of physics steps so that
//! the time per step follows. It times and changes nothing.
//!
//! Run all cases:
//!
//! ```text
//! cargo test --release -p paper-lab profile -- --ignored --nocapture --test-threads 1
//! ```
//!
//! For a profiler, pick one plane and one case and repeat it:
//! `PROFILE_PLANE=the_champ PROFILE_CASE=bending_flight PROFILE_RUNS=20`.
//! The cases are `rigid_model`, `bending_model`, `rigid_flight`,
//! `stiff_flight`, `bending_flight` and `scan`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use paper_flight::flex::targets::preset;
use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Environment, FlightModel, PHYSICS_DT, Simulation, ThrowParams};
use paper_fold::PlaneGeometry;
use paper_geom::Angle;

/// The cheapest and the dearest bending models of the gallery, and the
/// classic dart between them.
const PLANES: [&str; 3] = ["classic_dart", "the_stable", "nakamura_lock"];

/// Seconds of one flight: a usual throw lands or folds up before.
const FLIGHT_TIME: f64 = 3.0;

/// The scan's test throws watch this long (`WATCH` in the app's
/// `fold_search.rs`).
const WATCH: f64 = 2.5;

/// A usual throw: the throw screen's default angles, 10 m/s.
fn usual_throw() -> ThrowParams {
    ThrowParams { speed: 10.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() }
}

/// The three test throws of the scan at the top of the slider, 25 m/s:
/// exact, and with the arm's usual error to the right and to the left. The
/// app takes half the error bound at the charge of that speed; at the top
/// the charge is full, so the path turns by 2° and the wings bank by 3°
/// (`settings.rs`, `usually_off` and `release_error`).
fn scan_throws() -> [ThrowParams; 3] {
    let exact = ThrowParams { speed: 25.0, ..usual_throw() };
    let off = |sign: f64| ThrowParams {
        heading: Angle::from_degrees(2.0 * sign),
        bank: Angle::from_degrees(3.0 * sign),
        ..exact
    };
    [exact, off(1.0), off(-1.0)]
}

/// One timed run: the wall time and the physics steps it ran.
struct Timed {
    time: Duration,
    steps: usize,
}

fn timed(run: impl FnOnce() -> usize) -> Timed {
    let start = Instant::now();
    let steps = std::hint::black_box(run());
    Timed { time: start.elapsed(), steps }
}

/// Flies `simulation` for at most `seconds` or until it ends; the steps.
fn fly(mut simulation: Simulation, seconds: f64) -> usize {
    let most = (seconds / PHYSICS_DT).round() as usize;
    for step in 1..=most {
        if simulation.advance().is_some() {
            return step;
        }
    }
    std::hint::black_box(simulation.state());
    most
}

/// A plane and the models its flights need, built once.
struct Built {
    plane: PlaneGeometry,
    model: FlightModel,
    flex: Arc<FlexModel>,
}

impl Built {
    fn new(name: &str) -> Built {
        let plane = preset(name);
        let model = FlightModel::new(&plane).expect("a flight model");
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).expect("a structure");
        let flex = Arc::new(FlexModel::new(&plane, structure, Layers::Loose).expect("a bending model"));
        Built { plane, model, flex }
    }

    /// The case `case` once: its time and steps, and the time of the
    /// construction of its flights alone (zero for a build).
    fn run(&self, case: &str) -> (Timed, Duration) {
        let (environment, params) = (Environment::default(), AeroParams::default());
        let mut started = Duration::ZERO;
        let mut start = |make: &dyn Fn() -> Simulation| {
            let begin = Instant::now();
            let simulation = make();
            started += begin.elapsed();
            simulation
        };
        let timed = match case {
            "rigid_model" => timed(|| {
                std::hint::black_box(FlightModel::new(&self.plane).expect("a flight model"));
                0
            }),
            "bending_model" => timed(|| {
                let structure = Structure::new(&self.plane, &self.model, StiffnessParams::default()).unwrap();
                std::hint::black_box(FlexModel::new(&self.plane, structure, Layers::Loose).unwrap());
                0
            }),
            "rigid_flight" => timed(|| {
                let made = || Simulation::new(self.model.clone(), usual_throw(), environment, params).unwrap();
                fly(start(&made), FLIGHT_TIME)
            }),
            "stiff_flight" => timed(|| {
                let made =
                    || Simulation::stiff_watched(Arc::clone(&self.flex), usual_throw(), environment, params).unwrap();
                fly(start(&made), FLIGHT_TIME)
            }),
            "bending_flight" => timed(|| {
                let made = || Simulation::flexible(Arc::clone(&self.flex), usual_throw(), environment, params).unwrap();
                fly(start(&made), FLIGHT_TIME)
            }),
            "scan" => timed(|| {
                scan_throws()
                    .into_iter()
                    .map(|throw| {
                        let made =
                            || Simulation::stiff_watched(Arc::clone(&self.flex), throw, environment, params).unwrap();
                        fly(start(&made), WATCH)
                    })
                    .sum()
            }),
            other => panic!("no case {other}"),
        };
        (timed, started)
    }
}

const CASES: [&str; 6] = ["rigid_model", "bending_model", "rigid_flight", "stiff_flight", "bending_flight", "scan"];

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn chosen<'a>(all: &[&'a str], variable: &str) -> Vec<&'a str> {
    match std::env::var(variable) {
        Ok(one) => all.iter().copied().filter(|name| *name == one).collect(),
        Err(_) => all.to_vec(),
    }
}

/// The table of the numbers before: per plane and case the median wall
/// time of `PROFILE_RUNS` runs (default 5), the physics steps, the time per
/// step, and the share of the time that the construction of the flights
/// took (the balance at release, D61).
#[test]
#[ignore = "a measurement; prints and asserts nothing"]
fn the_time_of_builds_and_flights() {
    let runs: usize = std::env::var("PROFILE_RUNS").ok().and_then(|r| r.parse().ok()).unwrap_or(5);
    println!("{runs} runs each, median");
    println!(
        "{:<15} {:<15} {:>10} {:>7} {:>10} {:>10} {:>7}",
        "plane", "case", "wall ms", "steps", "µs/step", "start ms", "modes"
    );
    for name in chosen(&PLANES, "PROFILE_PLANE") {
        let built = Built::new(name);
        for case in chosen(&CASES, "PROFILE_CASE") {
            let results: Vec<(Timed, Duration)> = (0..runs).map(|_| built.run(case)).collect();
            let steps = results[0].0.steps;
            let wall = median(results.iter().map(|(t, _)| t.time).collect());
            let start = median(results.iter().map(|(_, s)| *s).collect());
            let per_step = if steps > 0 {
                format!("{:.1}", (wall - start).as_secs_f64() * 1e6 / steps as f64)
            } else {
                "-".to_owned()
            };
            println!(
                "{name:<15} {case:<15} {:>10.2} {steps:>7} {per_step:>10} {:>10.2} {:>7}",
                wall.as_secs_f64() * 1e3,
                start.as_secs_f64() * 1e3,
                built.flex.coordinates()
            );
        }
    }
}

/// Bytes of the heap arrays of a slice of `T` of length `len`.
fn bytes_of<T>(len: usize) -> usize {
    len * std::mem::size_of::<T>()
}

/// What would cross between threads (`docs/architecture/threads.md`), per
/// preset: the bytes of the arrays of the bending model, by field, and of
/// the parts of its `Structure` that the lab can reach (the flight model's
/// lattices and the plane), counted as the sum of the lengths of the
/// arrays times the size of their elements; the size of one kept state;
/// and the time to clone the bending model of The Champ, a lower bound for
/// copying it once. The lattices' vortices sit behind an `Arc` and are not
/// copied by a clone; a message that serialized the model would copy them.
#[test]
#[ignore = "a measurement; prints and asserts nothing"]
fn the_sizes_that_would_cross_between_threads() {
    use paper_flight::flex::Shape;
    use paper_flight::flex::targets::PRESETS;
    use paper_flight::lab::{
        FlexModelLab, FlightModelLab, KeptVortex, Lattice, Mode, ModeMotion, PieceVortices, RigidMotion,
    };
    use paper_flight::{RigidState, SurfaceLoad};
    use paper_geom::{DVec2, DVec3};

    let kb = |bytes: usize| bytes as f64 / 1024.0;
    println!(
        "{:<14} {:>6} {:>5} | {:>8} {:>8} {:>8} {:>8} {:>8} {:>8} | {:>9} {:>9} {:>9} | {:>6} {:>9}",
        "preset",
        "points",
        "modes",
        "modes kB",
        "foot kB",
        "panel kB",
        "turns kB",
        "airm kB",
        "flex kB",
        "strips kB",
        "vort kB",
        "plane kB",
        "pieces",
        "largest n"
    );
    for name in PRESETS {
        let built = Built::new(name);
        let flex = &built.flex;
        let modes = flex.modes();
        let points = modes.first().map_or(0, |m| m.pattern.len());
        let modes_bytes =
            bytes_of::<Mode>(modes.len()) + modes.iter().map(|m| bytes_of::<DVec3>(m.pattern.len())).sum::<usize>();
        let footprints: usize = flex
            .air()
            .footprints
            .iter()
            .map(|f| {
                bytes_of::<Vec<ModeMotion>>(f.len()) + f.iter().map(|s| bytes_of::<ModeMotion>(s.len())).sum::<usize>()
            })
            .sum();
        let panels: usize = flex
            .panel_motions()
            .iter()
            .map(|p| bytes_of::<Vec<RigidMotion>>(1) + bytes_of::<RigidMotion>(p.len()))
            .sum();
        let turns = flex.structure().parts().len() * (bytes_of::<Vec<DVec3>>(1) + bytes_of::<DVec3>(modes.len()));
        let air_mass = bytes_of::<f64>(flex.air_mass().len());
        let lattices: &[Lattice; 6] = flex.structure().model().lattices();
        let strips: usize = lattices.iter().map(|l| std::mem::size_of_val(&l.strips[..])).sum();
        let pieces: Vec<&PieceVortices> = lattices.iter().flat_map(|l| l.vortices.iter()).collect();
        let vortices: usize = pieces
            .iter()
            .map(|p| {
                let n = p.vortices.len();
                bytes_of::<PieceVortices>(1)
                    + bytes_of::<KeptVortex>(n)
                    + p.vortices.iter().map(|v| std::mem::size_of_val(&v.arms[..])).sum::<usize>()
                    + bytes_of::<f64>(n * n)
                    + bytes_of::<usize>(n)
            })
            .sum();
        let counts: Vec<(usize, usize)> =
            lattices.iter().map(|l| (l.strips.len(), l.vortices.iter().map(|p| p.vortices.len()).sum())).collect();
        println!("{name}: strips and vortices per lattice {counts:?}");
        let largest = pieces.iter().map(|p| p.vortices.len()).max().unwrap_or(0);
        let plane: usize = built
            .plane
            .panels()
            .iter()
            .map(|p| {
                bytes_of::<paper_fold::Panel>(1)
                    + bytes_of::<DVec3>(p.outline().len())
                    + bytes_of::<DVec2>(p.paper_points().len())
            })
            .sum();
        let flex_total = modes_bytes + footprints + panels + turns + air_mass + plane;
        println!(
            "{name:<14} {points:>6} {:>5} | {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} {:>8.1} | {:>9.1} {:>9.1} {:>9.1} | {:>6} {:>9}",
            modes.len(),
            kb(modes_bytes),
            kb(footprints),
            kb(panels),
            kb(turns),
            kb(air_mass),
            kb(flex_total),
            kb(strips),
            kb(vortices),
            kb(plane),
            pieces.len(),
            largest
        );
    }
    let champ = Built::new("the_champ");
    println!("flex kB: the bending model's own arrays (modes, footprints, panel motions, part turns, air mass, plane)");
    println!("strips kB and vort kB: the lattices of its flight model, inside its Structure; vort is behind an Arc");
    println!(
        "size of: RigidState {} B, Shape {} B (room for {} coordinates), SurfaceLoad {} B, Strip {} B, \
         ModeMotion {} B, Arm {} B",
        std::mem::size_of::<RigidState>(),
        std::mem::size_of::<Shape>(),
        paper_flight::flex::MAX_SHAPE_COORDINATES,
        std::mem::size_of::<SurfaceLoad>(),
        std::mem::size_of_val(&champ.flex.structure().model().lattices()[0].strips[0]),
        std::mem::size_of::<ModeMotion>(),
        std::mem::size_of_val(&champ.flex.structure().model().lattices()[0].vortices[0].vortices[0].arms[0])
    );
    println!("kept states of a flight of {FLIGHT_TIME} s: {}", (FLIGHT_TIME / PHYSICS_DT).round() as usize + 1);

    let clones: Vec<Duration> = (0..21)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box((*champ.flex).clone());
            start.elapsed()
        })
        .collect();
    println!("clone of The Champ's FlexModel: median {:.3} ms of 21", median(clones).as_secs_f64() * 1e3);
}
