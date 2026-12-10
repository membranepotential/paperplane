//! Flies every folded plane of the fold program corpus and checks what must
//! hold for anything a player can fold: the flight ends with finite numbers,
//! no plane comes down more slowly than paper can, a plane that tumbles does
//! not glide far, and the designs that are known to fly do so nose first.
//! Two more rules say what a preset plane does when the hand lets go a
//! little off: it keeps its wings near level, and it lands near the line of
//! the throw. Half of the preset flights break one of them today and are
//! listed below.
//!
//! The hand-made fixtures of the other tests are flat parts. These planes
//! come out of the fold engine: many panels, layers on layers, small flaps.
//!
//! A flight that breaks a rule today is listed as a known failure with what
//! was measured. The test fails for a new failure and for a listed one that
//! passes again, so the lists stay true.

mod common;

use std::collections::BTreeSet;

use common::{corpus_planes, energy};
use paper_flight::{AeroParams, Environment, FlightModel, Obstacle, ThrowParams, Trajectory, simulate};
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
/// plane, and a turn at 10 m/s has a radius of 18 m. Measured 2026-12: the
/// three presets that hold their bank stay below 8° at every speed; the
/// flights that roll off reach 31° to 89°; four slower flights of planes
/// that roll off when thrown harder reach 14° to 24°.
const ROLLED_OFF: f64 = 30.0;

/// Flights that come down more slowly than paper can today, as
/// `plane@speed` and, for a sloppy throw, `plane@speed sloppy`. None since
/// 2026-12: before, the lift from turning carried rocking sheets with the
/// full value of plane flow, and `two_parallel_strips@5` was still in the
/// air after 15 s.
const KNOWN_TOO_EFFICIENT: &[&str] = &[];

/// Flights that tumble and glide further than a tumbling plate can.
const KNOWN_TUMBLING_GLIDES: &[&str] = &[];

/// Preset flights that do not stay nose first today, in the same notation.
/// None since 2026-12: before, the planes with a narrow wing swung out
/// within a second when released 3° off, because the model let their wings
/// stall at 14° like a wide wing (see the doc, "Narrow surfaces").
const KNOWN_NOT_NOSE_FIRST: &[&str] = &[];

/// Preset flights that roll off when released 3° off, measured 2026-12-10
/// (largest bank, metres over the floor; the clean throw for comparison):
/// `front_four` 31° after 12.35 m and 46° after 17.42 m (clean 16.33 m and
/// 22.79 m), `heavy_nosed` 40° after 4.17 m, 84° after 6.84 m and 89° after
/// 10.32 m (clean 4.59 m, 12.03 m and 20.55 m), `nakamura_lock` 83° after
/// 10.83 m and 85° after 14.37 m (clean 14.22 m and 20.79 m), `the_basic`
/// 34° after 5.17 m, 76° after 7.23 m and 86° after 10.94 m (clean 6.14 m,
/// then a loop), `the_champ` 53° after 23.76 m (clean 20.80 m).
/// `classic_dart`, `suzanne` and `the_stable` stay below 8° at all three
/// speeds. See the doc, D13, known limit 8, for what the model computes for
/// these planes and what is known about the real ones.
const KNOWN_ROLLED_OFF: &[&str] = &[
    "front_four@10 sloppy",
    "front_four@15 sloppy",
    "heavy_nosed@5 sloppy",
    "heavy_nosed@10 sloppy",
    "heavy_nosed@15 sloppy",
    "nakamura_lock@10 sloppy",
    "nakamura_lock@15 sloppy",
    "the_basic@5 sloppy",
    "the_basic@10 sloppy",
    "the_basic@15 sloppy",
    "the_champ@15 sloppy",
];

/// Preset flights that land too far beside the line of the throw when
/// released 3° off, measured 2026-12-10 (metres beside after metres over
/// the floor): `front_four` 11.44 after 12.35 and 14.94 after 17.42,
/// `nakamura_lock` 3.61 after 10.83 and 2.66 after 14.37, `the_basic` 1.57
/// after 5.17, 3.83 after 7.23 and 7.19 after 10.94, `the_champ` 7.70
/// after 23.76, `the_stable` 3.39 after 17.79. All but the last also roll
/// off, see [`KNOWN_ROLLED_OFF`]. `the_stable` keeps its bank of 7° and
/// drifts with it for 3.3 s. `heavy_nosed` rolls off and passes this rule:
/// it comes down short, close to the line.
const KNOWN_NOT_STRAIGHT: &[&str] = &[
    "front_four@10 sloppy",
    "front_four@15 sloppy",
    "nakamura_lock@10 sloppy",
    "nakamura_lock@15 sloppy",
    "the_basic@5 sloppy",
    "the_basic@10 sloppy",
    "the_basic@15 sloppy",
    "the_champ@15 sloppy",
    "the_stable@15 sloppy",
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
    let trajectory = simulate(plane.model.clone(), throw, environment, AeroParams::default(), MAX_TIME)
        .unwrap_or_else(|error| panic!("{} at {speed} m/s: {error}", plane.name));
    let landing = trajectory.landing();
    let Trajectory { sample_interval, samples, .. } = trajectory;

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
        "{:<34} {:>5} {:<6} {:>8} {:>7}  {:<10} {:>8} {:>6} {:>6} {:>8} {:>6} {:>6}",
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
        "bank °"
    );
    for flight in flights {
        let (distance, on) = match &flight.landing {
            Some((distance, obstacle)) => (format!("{distance:.2}"), obstacle.to_string()),
            None => ("-".to_owned(), "in the air".to_owned()),
        };
        println!(
            "{:<34} {:>5} {:<6} {:>8} {:>7.2}  {:<10} {:>8} {:>6.2} {:>6.1} {:>8.2} {:>6.0} {:>6.0}",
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
            flight.bank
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
fn no_plane_comes_down_more_slowly_than_paper_can() {
    let failing = flights().iter().filter_map(|flight| {
        let sink = flight.sink.filter(|&sink| sink < SLOWEST_SINK)?;
        Some((flight.key(), format!("{sink:.2} m/s over {:.1} s", flight.time)))
    });
    assert_known(
        &format!(
            "after its highest point a flight gave up energy more slowly than a glider that sinks at {SLOWEST_SINK} m/s"
        ),
        failing,
        KNOWN_TOO_EFFICIENT,
    );
}

#[test]
fn a_plane_that_tumbles_does_not_glide_far() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.pitch_turns > TUMBLING_TURNS && flight.glide > TUMBLING_GLIDE)
        .map(|flight| (flight.key(), format!("{:.1} pitch turns, glide {:.2}", flight.pitch_turns, flight.glide)));
    assert_known(
        &format!(
            "a flight with more than {TUMBLING_TURNS} pitch turn travelled more than {TUMBLING_GLIDE} times the height it lost"
        ),
        failing,
        KNOWN_TUMBLING_GLIDES,
    );
}

#[test]
fn the_preset_planes_keep_their_wings_near_level_when_released_a_little_off() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.preset && flight.release == Release::Sloppy && flight.bank > ROLLED_OFF)
        .map(|flight| (flight.key(), format!("banked by {:.0}°, landed after {:.2} m", flight.bank, flight.flown)));
    assert_known(
        &format!("a preset plane released {SLOPPY}° off banked by more than {ROLLED_OFF}°"),
        failing,
        KNOWN_ROLLED_OFF,
    );
}

#[test]
fn the_preset_planes_land_near_the_line_of_the_throw_when_released_a_little_off() {
    let failing = flights()
        .iter()
        .filter(|flight| flight.preset && flight.release == Release::Sloppy && flight.beside > STRAIGHT * flight.flown)
        .map(|flight| (flight.key(), format!("{:.2} m beside after {:.2} m", flight.beside, flight.flown)));
    assert_known(
        &format!("a preset plane released {SLOPPY}° off landed more than {STRAIGHT} of its distance beside the line"),
        failing,
        KNOWN_NOT_STRAIGHT,
    );
}

/// The classic dart as Fold'N Fly publishes it ("Basic Dart",
/// https://www.foldnfly.com/1.html): the page gives 12.5 m for a throw by a
/// ten-year-old, without a speed. A firm throw of 9 m/s at 10° above the
/// horizon has to reach the same order: 8 to 13 m. A dart is also the plane
/// that forgives a sloppy hand: with the nose 3° beside the velocity it
/// lands less than a tenth of its distance beside the line, from a gentle
/// throw to the hardest one.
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
    for speed in [5.0, 9.0, 15.0, 25.0, 35.0] {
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
        .map(|flight| (flight.key(), format!("nose {:.0}° off", flight.nose_off)));
    assert_known(
        &format!("a preset plane turned its nose more than {NOSE_FIRST}° away from its direction of flight"),
        failing,
        KNOWN_NOT_NOSE_FIRST,
    );
}
