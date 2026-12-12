//! Flies every folded plane of the fold program corpus and checks what must
//! hold for anything a player can fold: the flight ends with finite numbers,
//! no plane comes down more slowly than paper can, a plane that tumbles does
//! not glide far, and the designs that are known to fly do so nose first.
//! Two more rules say what a preset plane does when the hand lets go a
//! little off: it keeps its wings near level, and it lands near the line of
//! the throw. The flights that break one of them are listed below; all but
//! those of two planes are throws faster than the plane takes.
//!
//! The hand-made fixtures of the other tests are flat parts. These planes
//! come out of the fold engine: many panels, layers on layers, small flaps.
//!
//! A flight that breaks a rule today is listed as a known failure with a
//! bound on the rule's measure: what was measured, rounded away from the
//! rule's limit with about a tenth to spare. The test fails for a new
//! failure, for a listed one that passes again, and for a listed one whose
//! measure passes its bound, so the lists stay true and a known failure
//! cannot grow unseen.

mod common;

use std::collections::BTreeMap;

use common::{corpus_planes, energy};
use paper_flight::{
    AeroParams, EnergyGuardActivity, Environment, FlightModel, GuardActivity, Obstacle, PHYSICS_DT, Simulation,
    ThrowParams, simulate,
};
use paper_geom::{Angle, DVec3};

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
/// The record for time aloft is 29.2 s (Takuo Toda, 2010, a glider built
/// for nothing else), which from a launch to about 15 m is a mean sink of
/// 0.5 m/s. A sheet of paper that falls freely sinks at about 1 m/s.
/// Unverified: the launch height.
///
/// The sink is measured from the highest point of the flight: the energy
/// the plane gives up from there to the end, as the speed at which a steady
/// glider of its weight would have to sink to give up as much. The energy
/// includes that of the air that moves with the plane (the added mass). The
/// climb does not count, because a hard throw loses most of its energy
/// there and would hide a glide that is too good.
const SLOWEST_SINK: f64 = 0.5;
/// The sink is judged if the flight lasts at least this long after its
/// highest point, in seconds. A flight that ends at a wall or the ceiling
/// right after its top has no descent to judge.
const SHORTEST_DESCENT: f64 = 0.25;

/// A plane that turns over in pitch more often than this after release
/// tumbles.
const TUMBLING_TURNS: f64 = 1.0;
/// A tumbling plane travels at most this many times the height it loses
/// after its highest point. Tumbling plates come down on paths 24° to 37°
/// below the horizon (Andersen, Pesavento and Wang 2005; see the doc, D13,
/// known limit 7), which is 1.3 to 2.2 times the height.
const TUMBLING_GLIDE: f64 = 2.5;

/// A plane flies nose first while its nose stays within this angle of its
/// direction of flight, degrees. A plane that glides at a large angle of
/// attack with a little sideslip stays below 20°; one that swings out
/// passes 60° within a second.
const NOSE_FIRST: f64 = 30.0;
/// The nose rule holds while the plane is faster than this, m/s. At the top
/// of a stall a plane has no direction of flight to speak of.
const FLYING_SPEED: f64 = 3.0;

/// A preset plane released [`SLOPPY`] degrees off lands at most this share
/// of its distance beside the line of the throw. The distance is the
/// straight line over the floor from the release to the landing.
///
/// The rule judges where the plane lands and not how far its heading turns:
/// the landing point is what the player aims at, and the heading at the end
/// of a flight swings with every stall. A plane that holds its bank of 3°
/// drifts by a few per cent; one that spirals lands beside the thrower.
const STRAIGHT: f64 = 0.15;

/// A preset plane released [`SLOPPY`] degrees off banks by at most this
/// angle while it is faster than [`FLYING_SPEED`], degrees.
///
/// The rule sees a plane that rolls off: it starts with 3° of bank, the bank
/// grows, the plane turns and dives. Fold'N Fly describes it for planes with
/// drooping wings ("flip over or spin",
/// https://www.foldnfly.com/lounge/steer-aim.php), Blackburn as "roll over
/// on its back and crash, or enter into an ever tightening spiral". The
/// landing rule below does not see it: a plane that rolls over within a
/// second comes down short, but not far beside the line.
///
/// The bank itself is judged and not the distance against a clean throw,
/// because the clean throw of some planes ends in a loop or at a wall and is
/// no measure. At 30° half as much lift pulls sideways as carries the
/// plane, and a turn at 10 m/s has a radius of 18 m. For what was measured
/// see [`KNOWN_ROLLED_OFF`].
const ROLLED_OFF: f64 = 30.0;

/// Flights that come down more slowly than [`SLOWEST_SINK`], as
/// `plane@speed` and, for a sloppy throw, `plane@speed sloppy`.
///
/// None since the force of the turning air (D103). Before it
/// `flying_wing_dihedral` at 5 and 10 m/s, a single sheet with one rolled
/// edge and a third of the wing loading of a folded plane, tumbled and sank
/// at 0.46 and 0.48 m/s; with it the sheet sinks at 0.65 and 0.72 m/s.
///
/// Until 2026-12 the lift from turning carried rocking sheets with the full
/// value of plane flow, and `two_parallel_strips@5` was still in the air
/// after 15 s.
///
/// The measure: the sink, m/s; lower is worse.
const KNOWN_TOO_EFFICIENT: &[Known] = &[];

/// Flights that tumble and glide further than a tumbling plate can. The
/// measure: the glide after the highest point; higher is worse.
const KNOWN_TUMBLING_GLIDES: &[Known] = &[];

/// Preset flights that do not stay nose first today, in the same notation.
///
/// None since the force of the turning air (D103). Before it
/// `heavy_nosed@15`, a throw at nearly twice the speed the plane takes
/// (4.4 to 8.2 m/s), climbed almost straight up to a stop, slid back tail
/// first and passed [`FLYING_SPEED`] with the nose 136° off its path; with
/// it the climb ends lower and the nose stays within 8°. A stall at the top
/// of a climb depends on as little.
///
/// Until 2026-12 the planes with a narrow wing swung out within a second
/// when released 3° off, because the model let their wings stall at 14°
/// like a wide wing (see the doc, "Narrow surfaces").
///
/// The measure: the largest angle of the nose off the path, degrees;
/// higher is worse.
const KNOWN_NOT_NOSE_FIRST: &[Known] = &[];

/// Preset flights that roll off when released 3° off, measured 2026-12-11
/// with the force of the turning air (D103) and the presets trimmed as
/// their sources describe (largest bank at 5, 10 and 15 m/s; the speeds the
/// plane takes by its handling values):
///
/// | Plane | Bank | Takes | Handling says |
/// |---|---|---|---|
/// | `classic_dart` | 7°, 6°, 6° | 6.0 to 8.7 m/s | dies down |
/// | `front_four` | 12°, 41°, 36° | 2.2 to 2.7 m/s | dies down |
/// | `heavy_nosed` | 22°, 43°, 70° | 4.4 to 8.2 m/s | grows |
/// | `nakamura_lock` | 11°, 16°, 19° | 3.8 to 7.8 m/s | dies down |
/// | `suzanne` | 4°, 4°, 6° | 5.4 to 10.2 m/s | dies down |
/// | `the_basic` | 33°, 69°, 53° | no speed gently | dies down (grew before D103) |
/// | `the_champ` | 13°, 29°, 69° | 2.9 to 6.3 m/s | dies down |
/// | `the_stable` | 43°, 90°, 87° | 4.1 to 7.8 m/s | grows |
///
/// `the_champ@10 sloppy` banked by 31° before that force and left the list.
///
/// Every listed flight but those of `the_basic` and `the_stable@5` is a
/// throw faster than the plane takes: it rears up, stalls and falls off to
/// one side. Within the speeds they take, the planes of which handling
/// says that a small error dies down stay below 30° (`tests/handling.rs`
/// holds that as a rule; `the_basic` takes no speed gently and is held at
/// its glide speed only). `the_stable` rolls off at every speed, and
/// handling says so; `the_basic` rolls off from 5 m/s on, although since
/// D103 handling says that a small error dies down. See the doc, D28 and
/// D13, known limit 8, for what the model computes for these two and what
/// is known about the real ones.
///
/// The measure: the largest bank, degrees; higher is worse. A bank cannot
/// pass 90° as measured, so a flight at 87° or more has the bound 90°.
const KNOWN_ROLLED_OFF: &[Known] = &[
    ("front_four@10 sloppy", 50.0),
    ("front_four@15 sloppy", 40.0),
    ("heavy_nosed@10 sloppy", 50.0),
    ("heavy_nosed@15 sloppy", 80.0),
    ("the_basic@5 sloppy", 40.0),
    ("the_basic@10 sloppy", 75.0),
    ("the_basic@15 sloppy", 55.0),
    ("the_champ@15 sloppy", 80.0),
    ("the_stable@5 sloppy", 48.0),
    ("the_stable@10 sloppy", 90.0),
    ("the_stable@15 sloppy", 90.0),
];

/// Preset flights that land too far beside the line of the throw when
/// released 3° off, measured 2026-12-11 with the force of the turning air
/// (D103; metres beside the line, and where along it the flight ended):
/// `front_four` 2.84 at 6.03, 7.66 at 4.82 and 4.64 at 18.22; `heavy_nosed`
/// 3.03 at 11.23 and 13.64 at 11.88; `the_basic` 1.68 at 4.20, 1.04 at 3.48
/// and 0.96 at 2.80; `the_champ` 14.92 at 13.66, at a side wall;
/// `the_stable` 0.95 at 5.32 and 1.18 at 6.24. All but those of `the_basic`
/// and `the_stable` are throws faster than the plane takes, see
/// [`KNOWN_ROLLED_OFF`]. `the_champ` at 10 m/s banks by 29° and lands 1.60 m
/// beside the line after 12.56 m, inside this rule. `the_stable` rolls off
/// at 5 m/s too and passes this rule there: it comes down short, 0.35 m
/// beside the line after 3.89 m. `zero_fighter`, measured 2026-12-12 when
/// it became a preset, lands 0.311 and 0.187 of the distance beside the
/// line at 10 and 15 m/s, both faster than the 2.9 to 5.9 m/s it takes; it
/// banks by less than 30° and passes at 5 m/s.
///
/// The measure: the distance beside the line as a share of the distance
/// flown; higher is worse.
const KNOWN_NOT_STRAIGHT: &[Known] = &[
    ("front_four@5 sloppy", 0.62),
    ("front_four@10 sloppy", 0.90),
    ("front_four@15 sloppy", 0.67),
    ("heavy_nosed@10 sloppy", 0.30),
    ("heavy_nosed@15 sloppy", 0.86),
    ("the_basic@5 sloppy", 0.42),
    ("the_basic@10 sloppy", 0.31),
    ("the_basic@15 sloppy", 0.37),
    ("the_champ@15 sloppy", 0.85),
    ("the_stable@10 sloppy", 0.19),
    ("the_stable@15 sloppy", 0.20),
    ("zero_fighter@10 sloppy", 0.35),
    ("zero_fighter@15 sloppy", 0.21),
];

/// The guard on the power of the air loads (the doc, D11) scales them down
/// in a step where together they would put energy into the plane. It is a
/// repair of the force model, not physics, so it must act rarely: in these
/// flights only, measured 2026-12-10, all of a plane that turns over in
/// pitch (1.1 to 1.5 turns) and flies tail first. The measure: the share of the steps in which it
/// acts; higher is worse. Measured 0.92 %, 1.26 % and 0.35 %; since the
/// force of the turning air (D103) 0.69 %, 1.56 % and none, and the third
/// left the list.
const KNOWN_GUARDED: &[Known] =
    &[("guides_and_folds_along_creases@15", 0.012), ("guides_and_folds_along_creases@10 sloppy", 0.017)];

/// Where the guard acts it keeps at least this share of a group of loads.
/// Measured 2026-12-10: at least 0.26, and 0.32 since the force of the
/// turning air (`guides_and_folds_along_creases@10 sloppy`). A guard that removes most of a load hides a model that is
/// wrong there.
const LEAST_KEPT: f64 = 0.2;

/// The guard on the force of the turning air (the doc, "Added mass") acts
/// in these flights, of three sheets that tumble or turn edge-on to their
/// path. The measure is the share of the steps in which it acts; higher is
/// worse. Measured 2026-12-12 (in the order of the list): 2.24 %, 1.78 %,
/// 1.78 %, 13.35 %, 8.05 %, 2.26 %, 2.26 %, 0.48 %, 0.24 %, 0.10 %. The
/// bounds are 1.2 times these. In these flights the model's force is
/// larger than its losses can pay for, so these flights are not validated.
const KNOWN_TURNING_GUARDED: &[Known] = &[
    ("half_diagonal_opened_slightly@10 sloppy", 0.027),
    ("half_horizontal_kept_folded@5", 0.022),
    ("half_horizontal_kept_folded@5 sloppy", 0.022),
    ("half_horizontal_kept_folded@10", 0.16),
    ("half_horizontal_kept_folded@10 sloppy", 0.097),
    ("half_horizontal_kept_folded@15", 0.027),
    ("half_horizontal_kept_folded@15 sloppy", 0.027),
    ("line_beside_corners@5", 0.006),
    ("line_beside_corners@5 sloppy", 0.003),
    ("line_beside_corners@15", 0.0012),
];

/// Where the guard acts on the force of the turning air it keeps at least
/// this share of it. Measured 2026-12-12: 0.071, in
/// `half_diagonal_opened_slightly@10 sloppy` (0.88 to 1.0 in the others);
/// the bound is that over 1.2. It lies far below [`LEAST_KEPT`], and this
/// is deliberate: there the guard removes most of the force, which says that
/// the model is wrong in that flight (too large a force or too small
/// losses), not that the guard repairs it.
const LEAST_TURNING_KEPT: f64 = 0.06;

/// A flight known to break a rule, by its key, and the bound on the rule's
/// measure that it may not pass.
type Known = (&'static str, f64);

/// The direction in which the measure of a rule gets worse.
#[derive(Debug, Clone, Copy)]
enum Worse {
    Higher,
    Lower,
}

impl Worse {
    /// Whether `measure` lies beyond `bound`.
    fn beyond(self, measure: f64, bound: f64) -> bool {
        match self {
            Worse::Higher => measure > bound,
            Worse::Lower => measure < bound,
        }
    }
}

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
    /// to give up energy as fast as this flight did after its highest
    /// point, m/s. `None` if the flight ends within [`SHORTEST_DESCENT`]
    /// of its highest point.
    sink: Option<f64>,
    /// How far the plane travelled over the floor after its highest point,
    /// as a multiple of the height it lost.
    glide: f64,
    /// How often the plane turned over in pitch.
    pitch_turns: f64,
    /// The distance over the floor from the release to the end, in metres,
    /// and how far the end lies beside the line of the throw.
    flown: f64,
    beside: f64,
    /// The largest angle between the nose and the direction of flight while
    /// the plane was faster than [`FLYING_SPEED`], degrees.
    nose_off: f64,
    /// The largest angle of the wings against the horizon while the plane
    /// was faster than [`FLYING_SPEED`], degrees.
    bank: f64,
    /// How often and how strongly the guard on the power of the air loads
    /// acted, on the strip loads and on the force of the turning air.
    guard: EnergyGuardActivity,
}

impl Flight {
    /// The share of the steps of the flight in which the guard acted as
    /// `activity` counts.
    fn share_of_steps(&self, activity: GuardActivity) -> f64 {
        f64::from(activity.steps) * PHYSICS_DT / self.time
    }
}

impl Flight {
    fn key(&self) -> String {
        match self.release {
            Release::Clean => format!("{}@{}", self.plane, self.speed),
            Release::Sloppy => format!("{}@{} sloppy", self.plane, self.speed),
        }
    }
}

/// The flight model of every corpus plane.
fn planes() -> Vec<Plane> {
    corpus_planes()
        .into_iter()
        .map(|plane| {
            let model = FlightModel::new(&plane.geometry)
                .unwrap_or_else(|error| panic!("{}: no flight model: {error}", plane.name));
            Plane { name: plane.name, preset: plane.preset, model }
        })
        .collect()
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
    // What `simulate` does, with the simulation kept to read its guard.
    let mut simulation = Simulation::new(plane.model.clone(), throw, environment, AeroParams::default())
        .unwrap_or_else(|error| panic!("{} at {speed} m/s: {error}", plane.name));
    let mut samples = vec![*simulation.state()];
    for _ in 0..(MAX_TIME / PHYSICS_DT).round() as usize {
        let landed = simulation.step().is_some();
        samples.push(*simulation.state());
        if landed {
            break;
        }
    }
    let (landing, guard, sample_interval) = (simulation.landing(), simulation.energy_guard(), PHYSICS_DT);

    let time = (samples.len() - 1) as f64 * sample_interval;
    let (first, last) = (samples.first().expect("the release"), samples.last().expect("the release"));
    let (top_index, top) =
        samples.iter().enumerate().max_by(|a, b| a.1.position.y.total_cmp(&b.1.position.y)).expect("the release");
    let descent = (samples.len() - 1 - top_index) as f64 * sample_interval;
    let lost = energy(&plane.model, &environment, top) - energy(&plane.model, &environment, last);
    let over_floor = |from: DVec3, to: DVec3| (to - from).with_y(0.0).length();
    let flying = || samples.iter().filter(|state| state.velocity.length() > FLYING_SPEED);
    let nose_off = flying()
        .map(|state| (state.orientation * DVec3::X).angle_between(state.velocity).to_degrees())
        .fold(0.0, f64::max);
    let bank = flying().map(|state| (state.orientation * DVec3::Z).y.asin().to_degrees().abs()).fold(0.0, f64::max);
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
        sink: (descent >= SHORTEST_DESCENT).then(|| lost / (plane.model.mass() * environment.gravity * descent)),
        glide: over_floor(top.position, last.position) / (top.position.y - last.position.y).max(1e-9),
        pitch_turns: samples.iter().map(|state| state.angular_velocity.z).sum::<f64>().abs() * sample_interval
            / std::f64::consts::TAU,
        flown: over_floor(first.position, last.position),
        beside: last.position.z.abs(),
        nose_off,
        bank,
        guard,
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
        "{:<34} {:>5} {:<6} {:>8} {:>7}  {:<10} {:>8} {:>6} {:>6} {:>8} {:>6} {:>6} {:>8} {:>6} {:>8} {:>6}",
        "plane",
        "m/s",
        "throw",
        "lands m",
        "time s",
        "on",
        "sink m/s",
        "glide",
        "turns",
        "beside m",
        "nose °",
        "bank °",
        "guard %",
        "kept",
        "force %",
        "kept"
    );
    for flight in flights {
        let (distance, on) = match &flight.landing {
            Some((distance, obstacle)) => (format!("{distance:.2}"), obstacle.to_string()),
            None => ("-".to_owned(), "in the air".to_owned()),
        };
        println!(
            "{:<34} {:>5} {:<6} {:>8} {:>7.2}  {:<10} {:>8} {:>6.2} {:>6.1} {:>8.2} {:>6.0} {:>6.0} {:>8.2} {:>6.3} {:>8.2} {:>6.3}",
            flight.plane,
            flight.speed,
            flight.release.label(),
            distance,
            flight.time,
            on,
            flight.sink.map_or("-".to_owned(), |sink| format!("{sink:.2}")),
            flight.glide,
            flight.pitch_turns,
            flight.beside,
            flight.nose_off,
            flight.bank,
            100.0 * flight.share_of_steps(flight.guard.strips),
            flight.guard.strips.least_kept,
            100.0 * flight.share_of_steps(flight.guard.turning),
            flight.guard.turning.least_kept
        );
    }
}

/// Compares the flights that break a rule, each with the rule's measure,
/// with the list of known failures and their bounds.
fn assert_known(rule: &str, worse: Worse, failing: impl Iterator<Item = (String, f64)>, known: &[Known]) {
    let failing: BTreeMap<String, f64> = failing.collect();
    let known: BTreeMap<&str, f64> = known.iter().copied().collect();
    let new: Vec<String> = failing
        .iter()
        .filter(|(key, _)| !known.contains_key(key.as_str()))
        .map(|(key, measure)| format!("{key} ({measure:.3})"))
        .collect();
    let fixed: Vec<&str> = known.keys().copied().filter(|key| !failing.contains_key(*key)).collect();
    let grown: Vec<String> = failing
        .iter()
        .filter_map(|(key, &measure)| {
            let bound = *known.get(key.as_str())?;
            worse.beyond(measure, bound).then(|| format!("{key} ({measure:.3}, bound {bound})"))
        })
        .collect();
    assert!(
        new.is_empty() && fixed.is_empty() && grown.is_empty(),
        "{rule}\n  new failures: {new:?}\n  listed as known, but passing now (remove them from the list): \
         {fixed:?}\n  listed as known, but past their bound: {grown:?}"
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
fn no_plane_comes_down_more_slowly_than_paper_can() {
    let failing = flights().iter().filter_map(|flight| {
        let sink = flight.sink.filter(|&sink| sink < SLOWEST_SINK)?;
        Some((flight.key(), sink))
    });
    assert_known(
        &format!(
            "after its highest point a flight gave up energy more slowly than a glider that sinks at {SLOWEST_SINK} m/s"
        ),
        Worse::Lower,
        failing,
        KNOWN_TOO_EFFICIENT,
    );
}

#[test]
fn a_plane_that_tumbles_does_not_glide_far() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.pitch_turns > TUMBLING_TURNS && flight.glide > TUMBLING_GLIDE)
        .map(|flight| (flight.key(), flight.glide));
    assert_known(
        &format!(
            "a flight with more than {TUMBLING_TURNS} pitch turn travelled more than {TUMBLING_GLIDE} times the height it lost"
        ),
        Worse::Higher,
        failing,
        KNOWN_TUMBLING_GLIDES,
    );
}

#[test]
fn the_preset_planes_keep_their_wings_near_level_when_released_a_little_off() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.preset && flight.release == Release::Sloppy && flight.bank > ROLLED_OFF)
        .map(|flight| (flight.key(), flight.bank));
    assert_known(
        &format!("a preset plane released {SLOPPY}° off banked by more than {ROLLED_OFF}°"),
        Worse::Higher,
        failing,
        KNOWN_ROLLED_OFF,
    );
}

#[test]
fn the_preset_planes_land_near_the_line_of_the_throw_when_released_a_little_off() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.preset && flight.release == Release::Sloppy && flight.beside > STRAIGHT * flight.flown)
        .map(|flight| (flight.key(), flight.beside / flight.flown));
    assert_known(
        &format!("a preset plane released {SLOPPY}° off landed more than {STRAIGHT} of its distance beside the line"),
        Worse::Higher,
        failing,
        KNOWN_NOT_STRAIGHT,
    );
}

/// D11: the guard acts rarely and keeps most of a load where it acts.
#[test]
fn the_guard_on_the_power_of_the_air_loads_acts_rarely_and_lightly() {
    let flights = flights();
    let guarded = flights
        .iter()
        .filter(|flight| flight.guard.strips.steps > 0)
        .map(|flight| (flight.key(), flight.share_of_steps(flight.guard.strips)));
    assert_known("the guard on the power of the air loads acted", Worse::Higher, guarded, KNOWN_GUARDED);
    let lightest = flights.iter().map(|flight| flight.guard.strips.least_kept).fold(1.0, f64::min);
    assert!(lightest >= LEAST_KEPT, "the guard kept only {lightest:.3} of a group of loads");
    let acted = flights.iter().filter(|flight| flight.guard.strips.steps > 0).count();
    eprintln!("the guard acted in {acted} of {} flights, keeping at least {lightest:.3}", flights.len());
}

/// The guard on the power of the air loads judges the force of the turning
/// air (D103) as one more group of loads (the doc, "Added mass"). Where it
/// acts, the force alone would put in more than the strip loads take out.
#[test]
fn the_guard_on_the_force_of_the_turning_air_acts_in_the_known_flights() {
    let flights = flights();
    let guarded = flights
        .iter()
        .filter(|flight| flight.guard.turning.steps > 0)
        .map(|flight| (flight.key(), flight.share_of_steps(flight.guard.turning)));
    assert_known("the guard on the force of the turning air acted", Worse::Higher, guarded, KNOWN_TURNING_GUARDED);
    let lightest = flights.iter().map(|flight| flight.guard.turning.least_kept).fold(1.0, f64::min);
    assert!(lightest >= LEAST_TURNING_KEPT, "the guard kept only {lightest:.3} of the force of the turning air");
    let acted = flights.iter().filter(|flight| flight.guard.turning.steps > 0).count();
    eprintln!("the guard on the force acted in {acted} of {} flights, keeping at least {lightest:.3}", flights.len());
}

/// The classic dart as Fold'N Fly publishes it ("Basic Dart",
/// https://www.foldnfly.com/1.html): the page gives 12.5 m for a throw by a
/// ten-year-old, without a speed. A firm throw of 9 m/s at 10° above the
/// horizon has to reach the same order: 8 to 13 m. A dart is also the plane
/// that forgives a sloppy hand: with the nose 3° beside the velocity it
/// lands less than a tenth of its distance beside the line, from a gentle
/// throw to one at 15 m/s, twice its glide speed. Until 2026-12 the rule
/// went up to 35 m/s: the dart had a bend of 1 mm then and dived from
/// every throw. With a bend that lets it glide (2.1 mm) a throw at 25 m/s
/// carries 13 times its weight in lift, and it rears up and falls off to
/// one side as every trimmed plane does.
#[test]
fn the_classic_dart_flies_as_far_and_as_straight_as_the_published_one() {
    let planes = planes();
    let dart = planes.iter().find(|plane| plane.name == "classic_dart").expect("the classic dart is a preset");
    let throw = |speed: f64, yaw: f64| {
        let throw = ThrowParams {
            speed,
            elevation: Angle::from_degrees(ELEVATION),
            yaw_offset: Angle::from_degrees(yaw),
            ..ThrowParams::default()
        };
        let trajectory = simulate(dart.model.clone(), throw, Environment::default(), AeroParams::default(), MAX_TIME);
        trajectory.unwrap().landing().expect("the dart lands")
    };
    let firm = throw(9.0, 0.0);
    eprintln!("classic dart, 9 m/s at 10°: lands after {:.2} m", firm.distance);
    assert!((8.0..=13.0).contains(&firm.distance), "{:.2} m", firm.distance);
    for speed in [5.0, 9.0, 15.0] {
        let landing = throw(speed, SLOPPY);
        eprintln!(
            "classic dart, {speed} m/s, nose 3° off: {:+.2} m beside after {:.2} m",
            landing.point.z, landing.distance
        );
        assert!(landing.point.z.abs() < 0.1 * landing.distance, "{speed} m/s");
    }
}

#[test]
fn the_preset_planes_fly_nose_first() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.preset && flight.nose_off > NOSE_FIRST)
        .map(|flight| (flight.key(), flight.nose_off));
    assert_known(
        &format!("a preset plane turned its nose more than {NOSE_FIRST}° away from its direction of flight"),
        Worse::Higher,
        failing,
        KNOWN_NOT_NOSE_FIRST,
    );
}
