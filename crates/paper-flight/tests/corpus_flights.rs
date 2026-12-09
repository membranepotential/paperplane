//! Flies every folded plane of the fold program corpus and checks what must
//! hold for anything a player can fold: the flight ends with finite numbers,
//! no plane glides better than paper can, and the designs that are known to
//! fly do so nose first.
//!
//! The hand-made fixtures of the other tests are flat parts. These planes
//! come out of the fold engine: many panels, layers on layers, small flaps.
//!
//! A flight that breaks a rule today is listed as a known failure with what
//! was measured. The test fails for a new failure and for a listed one that
//! passes again, so the lists stay true.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use paper_flight::{AeroParams, Environment, FlightModel, Obstacle, RigidState, ThrowParams, Trajectory, simulate};
use paper_fold::{PlaneGeometry, fold, parse_program, shape};
use paper_geom::{Angle, DVec3};

/// The folders with fold programs, relative to this crate.
const PROGRAM_DIRS: [&str; 2] = ["../paper-fold/presets", "../paper-fold/tests/corpus"];
/// The folder with the designs from published instructions, which fly well
/// in reality.
const PRESET_DIR: &str = "../paper-fold/presets";

/// Release speeds, m/s: a gentle throw, a firm one and a hard one.
const SPEEDS: [f64; 3] = [5.0, 10.0, 15.0];
/// Every throw goes this far above the horizon, degrees.
const ELEVATION: f64 = 10.0;
/// A hand does not release a plane exactly straight. A sloppy throw has the
/// nose this far to the right of the velocity and the plane rolled this far
/// to the right, degrees.
const SLOPPY: f64 = 3.0;
/// A flight is cut off after this many seconds.
const MAX_TIME: f64 = 15.0;

/// No paper plane loses height more slowly than this in still air, m/s.
///
/// A generous bound, not a measurement: the record for time aloft is 29.2 s
/// (Takuo Toda, 2010, a glider built for nothing else), which from a launch
/// to about 15 m is a mean sink of 0.5 m/s. A sheet of paper that falls
/// freely sinks at about 1 m/s. Unverified: the launch height.
const SLOWEST_SINK: f64 = 0.4;

/// A plane flies nose first while its nose stays within this angle of its
/// direction of flight, degrees. Beyond it, it flies sideways or tail first.
const NOSE_FIRST: f64 = 60.0;
/// The nose rule holds while the plane is faster than this, m/s. At the top
/// of a stall a plane has no direction of flight to speak of.
const FLYING_SPEED: f64 = 3.0;

/// Flights that glide better than paper can today, as `plane@speed` and,
/// for a sloppy throw, `plane@speed sloppy`.
/// Cause, as far as known (2026-12): in a rocking descent the lift from
/// rotation carries the sheet.
const KNOWN_TOO_EFFICIENT: &[&str] = &[
    // Rocks at about 5 rad/s and 1 m/s and is still in the air at the cut-off.
    "two_parallel_strips@5",
    "two_parallel_strips@5 sloppy",
];

/// Preset flights that do not stay nose first today, in the same notation.
///
/// Thrown cleanly, every preset flies straight. Released 3° off, the planes
/// with flat wings and no fins swing out within a second (the classic dart
/// lands after 2.4 m instead of 8.9 m). Cause, as far as known (2026-12): a
/// plane that flies without an angle of attack has nothing that turns its
/// nose back into the air, and the side force on its keel acts ahead of the
/// centre of mass and turns it further away.
const KNOWN_NOT_NOSE_FIRST: &[&str] = &[
    "classic_dart@10 sloppy",
    "classic_dart@15 sloppy",
    "nakamura_lock@10 sloppy",
    "nakamura_lock@15 sloppy",
    "the_basic@10 sloppy",
    "the_basic@15 sloppy",
];

/// How the hand lets go of the plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Release {
    /// The nose along the velocity (but for the default pitch), wings level.
    Clean,
    /// Yawed and rolled by [`SLOPPY`].
    Sloppy,
}

impl Release {
    const ALL: [Release; 2] = [Release::Clean, Release::Sloppy];

    fn label(self) -> &'static str {
        match self {
            Release::Clean => "clean",
            Release::Sloppy => "sloppy",
        }
    }
}

struct Plane {
    name: String,
    preset: bool,
    model: FlightModel,
}

struct Flight {
    plane: String,
    preset: bool,
    speed: f64,
    release: Release,
    finite: bool,
    /// Seconds flown, to the landing or to the cut-off.
    time: f64,
    /// `None`: still in the air at the cut-off.
    landing: Option<(f64, Obstacle)>,
    /// The speed at which a steady glider of this weight would lose height
    /// to give up energy as fast as this flight did on average, m/s.
    equivalent_sink: f64,
    /// The largest angle between the nose and the direction of flight while
    /// the plane was faster than [`FLYING_SPEED`], degrees.
    nose_off: f64,
}

impl Flight {
    fn key(&self) -> String {
        match self.release {
            Release::Clean => format!("{}@{}", self.plane, self.speed),
            Release::Sloppy => format!("{}@{} sloppy", self.plane, self.speed),
        }
    }
}

/// Every program in the corpus that folds and shapes. The corpus test of
/// `paper-fold` checks which ones must; a program that is refused has no
/// plane to fly.
fn planes() -> Vec<Plane> {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<(PathBuf, bool)> = PROGRAM_DIRS
        .iter()
        .flat_map(|dir| {
            let folder = crate_root.join(dir);
            let entries = fs::read_dir(&folder).unwrap_or_else(|error| panic!("{}: {error}", folder.display()));
            entries.map(move |entry| (entry.expect("a readable folder entry").path(), *dir == PRESET_DIR))
        })
        .filter(|(path, _)| path.extension().is_some_and(|extension| extension == "ron"))
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|(path, preset)| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            let geometry = folded(&path)?;
            let model = FlightModel::new(&geometry).unwrap_or_else(|error| panic!("{name}: no flight model: {error}"));
            Some(Plane { name, preset, model })
        })
        .collect()
}

fn folded(path: &Path) -> Option<PlaneGeometry> {
    let program = parse_program(&fs::read_to_string(path).ok()?).ok()?;
    shape(&fold(&program).ok()?, &program.shape).ok()
}

/// Kinetic energy of the centre of mass, of the rotation, and height energy.
fn energy(model: &FlightModel, state: &RigidState, gravity: f64) -> f64 {
    let spin = state.angular_velocity;
    0.5 * model.mass() * state.velocity.length_squared()
        + 0.5 * spin.dot(model.inertia() * spin)
        + model.mass() * gravity * state.position.y
}

fn fly(plane: &Plane, speed: f64, release: Release) -> Flight {
    let environment = Environment::default();
    let off = Angle::from_degrees(match release {
        Release::Clean => 0.0,
        Release::Sloppy => SLOPPY,
    });
    let throw = ThrowParams {
        speed,
        elevation: Angle::from_degrees(ELEVATION),
        yaw_offset: off,
        bank: off,
        ..ThrowParams::default()
    };
    let Trajectory { sample_interval, samples, landing } =
        simulate(plane.model.clone(), throw, environment, AeroParams::default(), MAX_TIME)
            .unwrap_or_else(|error| panic!("{} at {speed} m/s: {error}", plane.name));

    let time = (samples.len() - 1) as f64 * sample_interval;
    let (first, last) = (samples.first().expect("the release"), samples.last().expect("the release"));
    let lost = energy(&plane.model, first, environment.gravity) - energy(&plane.model, last, environment.gravity);
    let nose_off = samples
        .iter()
        .filter(|state| state.velocity.length() > FLYING_SPEED)
        .map(|state| (state.orientation * DVec3::X).angle_between(state.velocity).to_degrees())
        .fold(0.0, f64::max);
    Flight {
        plane: plane.name.clone(),
        preset: plane.preset,
        speed,
        release,
        finite: samples.iter().all(|state| {
            state.position.is_finite()
                && state.velocity.is_finite()
                && state.orientation.is_finite()
                && state.angular_velocity.is_finite()
        }),
        time,
        landing: landing.map(|landing| (landing.distance, landing.obstacle)),
        equivalent_sink: lost / (plane.model.mass() * environment.gravity * time),
        nose_off,
    }
}

/// The plane thrown at every speed, cleanly and sloppily.
fn all_throws(plane: &Plane) -> Vec<Flight> {
    Release::ALL.into_iter().flat_map(|release| SPEEDS.map(|speed| fly(plane, speed, release))).collect()
}

/// All flights, computed once for the three tests and in parallel.
fn flights() -> &'static [Flight] {
    static FLIGHTS: std::sync::OnceLock<Vec<Flight>> = std::sync::OnceLock::new();
    FLIGHTS.get_or_init(|| {
        let planes = planes();
        assert!(planes.len() >= 30, "only {} corpus planes fold and shape", planes.len());
        let flights: Vec<Flight> = std::thread::scope(|scope| {
            let handles: Vec<_> = planes.iter().map(|plane| scope.spawn(move || all_throws(plane))).collect();
            handles.into_iter().flat_map(|handle| handle.join().expect("a flight panicked")).collect()
        });
        print_table(&flights);
        flights
    })
}

/// Shown with `cargo test -p paper-flight --test corpus_flights -- --nocapture`.
fn print_table(flights: &[Flight]) {
    println!(
        "{:<34} {:>5} {:<6} {:>8} {:>7}  {:<10} {:>9} {:>7}",
        "plane", "m/s", "throw", "lands m", "time s", "on", "sink m/s", "nose °"
    );
    for flight in flights {
        let (distance, on) = match &flight.landing {
            Some((distance, obstacle)) => (format!("{distance:.2}"), obstacle.to_string()),
            None => ("-".to_owned(), "in the air".to_owned()),
        };
        println!(
            "{:<34} {:>5} {:<6} {:>8} {:>7.2}  {:<10} {:>9.2} {:>7.0}",
            flight.plane,
            flight.speed,
            flight.release.label(),
            distance,
            flight.time,
            on,
            flight.equivalent_sink,
            flight.nose_off
        );
    }
}

/// Compares the flights that break a rule with the list of known failures.
fn assert_known(rule: &str, failing: impl Iterator<Item = (String, String)>, known: &[&str]) {
    let failing: Vec<(String, String)> = failing.collect();
    let known: BTreeSet<&str> = known.iter().copied().collect();
    let new: Vec<String> = failing
        .iter()
        .filter(|(key, _)| !known.contains(key.as_str()))
        .map(|(key, measured)| format!("{key} ({measured})"))
        .collect();
    let fixed: Vec<&str> =
        known.iter().copied().filter(|key| !failing.iter().any(|(failed, _)| failed == key)).collect();
    assert!(
        new.is_empty() && fixed.is_empty(),
        "{rule}\n  new failures: {new:?}\n  listed as known, but passing now (remove them from the list): {fixed:?}"
    );
}

#[test]
fn every_corpus_plane_flies_to_a_finite_end() {
    for flight in flights() {
        assert!(flight.finite, "{}: a state is not finite", flight.key());
        assert!(flight.time > 0.0, "{}: the flight has no duration", flight.key());
    }
}

#[test]
fn no_plane_glides_better_than_paper_can() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.equivalent_sink < SLOWEST_SINK)
        .map(|flight| (flight.key(), format!("{:.2} m/s over {:.1} s", flight.equivalent_sink, flight.time)));
    assert_known(
        &format!("a flight gave up energy more slowly than a glider that sinks at {SLOWEST_SINK} m/s"),
        failing,
        KNOWN_TOO_EFFICIENT,
    );
}

#[test]
fn the_preset_planes_fly_nose_first() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.preset && flight.nose_off > NOSE_FIRST)
        .map(|flight| (flight.key(), format!("nose {:.0}° off", flight.nose_off)));
    assert_known(
        &format!("a preset plane turned its nose more than {NOSE_FIRST}° away from its direction of flight"),
        failing,
        KNOWN_NOT_NOSE_FIRST,
    );
}
