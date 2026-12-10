//! The class, the events and the tip of a flight (decision D20) over the
//! whole corpus: every plane at three speeds, released cleanly and a little
//! off. Every throw is flown twice: as a perfectly stiff plane, which shows
//! what the rules make of the motion, and with the stiffness check the game
//! flies with (D21), which may end the flight early.
//!
//! Print the table with
//! `cargo test -p paper-flight --test report -- --nocapture corpus_table`.
//! The rules themselves are tested with made-up flights in
//! `tests/report_rules.rs`.

mod common;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use common::{CorpusPlane, corpus_planes};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, BalanceVerdict, Ending, Environment, FlightClass, FlightEvent, FlightModel, FlightReport, Handling,
    ThrowParams, Tip, Trajectory, YawStability, simulate, simulate_with_structure,
};
use paper_geom::Angle;

/// The throws of `tests/corpus_flights.rs`.
const SPEEDS: [f64; 3] = [5.0, 10.0, 15.0];
const ELEVATION: f64 = 10.0;
const SLOPPY: f64 = 3.0;
const MAX_TIME: f64 = 15.0;

struct Flight {
    plane: String,
    preset: bool,
    speed: f64,
    sloppy: bool,
    handling: Handling,
    /// The flight of the plane taken as perfectly stiff.
    trajectory: Trajectory,
    report: FlightReport,
    /// The same throw with the stiffness check, if it ended differently.
    checked: Option<FlightReport>,
}

impl Flight {
    fn throw(&self) -> String {
        format!("{} at {} m/s {}", self.plane, self.speed, if self.sloppy { "sloppy" } else { "clean" })
    }

    /// The reports of the flight as the stiff plane and as the game flies it.
    fn reports(&self) -> impl Iterator<Item = &FlightReport> {
        [&self.report].into_iter().chain(&self.checked)
    }
}

/// Every `step`-th sample of a trajectory, and its last one, as the game
/// keeps a flight.
fn thinned(trajectory: &Trajectory, step: usize) -> Trajectory {
    let mut samples: Vec<_> = trajectory.samples.iter().copied().step_by(step).collect();
    if !(trajectory.samples.len() - 1).is_multiple_of(step) {
        samples.extend(trajectory.samples.last());
    }
    Trajectory { sample_interval: trajectory.sample_interval * step as f64, samples, ..trajectory.clone() }
}

fn report(trajectory: &Trajectory, handling: &Handling) -> FlightReport {
    FlightReport::new(trajectory, handling, &AeroParams::default()).expect("a flight has its release")
}

/// The plane thrown at every speed, cleanly and sloppily.
fn all_throws(plane: &CorpusPlane) -> Vec<Flight> {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let Ok(model) = FlightModel::new(&plane.geometry) else { return Vec::new() };
    let handling = model.handling(&environment, &params);
    let structure = Structure::new(&plane.geometry, &model, StiffnessParams::default()).ok().map(Arc::new);
    let fly = |sloppy: bool, speed: f64| {
        let off = Angle::from_degrees(if sloppy { SLOPPY } else { 0.0 });
        let throw = ThrowParams {
            speed,
            elevation: Angle::from_degrees(ELEVATION),
            yaw_offset: off,
            bank: off,
            ..ThrowParams::default()
        };
        let flown = |trajectory: Result<Trajectory, _>| {
            trajectory.unwrap_or_else(|error| panic!("{} at {speed} m/s: {error}", plane.name))
        };
        let checked = structure
            .clone()
            .map(|structure| flown(simulate_with_structure(structure, throw, environment, params, MAX_TIME)));
        // Until the check ends a flight, the plane flies as a stiff one
        // (`tests/fold_up.rs`): only a flight that folded up has to be
        // flown again.
        let trajectory = match &checked {
            Some(checked) if !matches!(checked.ending, Some(Ending::FoldedUp(_))) => {
                Trajectory { strains: Vec::new(), ..checked.clone() }
            }
            _ => flown(simulate(model.clone(), throw, environment, params, MAX_TIME)),
        };
        let checked = checked
            .filter(|checked| checked.ending != trajectory.ending || !checked.strains.is_empty())
            .map(|checked| report(&checked, &handling));
        let report = report(&trajectory, &handling);
        Flight { plane: plane.name.clone(), preset: plane.preset, speed, sloppy, handling, trajectory, report, checked }
    };
    [false, true].into_iter().flat_map(|sloppy| SPEEDS.map(|speed| fly(sloppy, speed))).collect()
}

/// All flights, computed once for all tests and in parallel.
fn flights() -> &'static [Flight] {
    static FLIGHTS: OnceLock<Vec<Flight>> = OnceLock::new();
    FLIGHTS.get_or_init(|| {
        let planes = corpus_planes();
        std::thread::scope(|scope| {
            let handles: Vec<_> = planes.iter().map(|plane| scope.spawn(move || all_throws(plane))).collect();
            handles.into_iter().flat_map(|handle| handle.join().expect("a flight panicked")).collect()
        })
    })
}

/// A class without its numbers.
fn name(class: FlightClass) -> &'static str {
    match class {
        FlightClass::FoldedUp { .. } => "FoldedUp",
        FlightClass::HitCeiling => "HitCeiling",
        FlightClass::HitWall => "HitWall",
        FlightClass::Tumble { .. } => "Tumble",
        FlightClass::Loop { .. } => "Loop",
        FlightClass::RolledOver { .. } => "RolledOver",
        FlightClass::TurnedAway { .. } => "TurnedAway",
        FlightClass::RepeatedStalls { .. } => "RepeatedStalls",
        FlightClass::StallAndRecovery => "StallAndRecovery",
        FlightClass::StallAndDrop => "StallAndDrop",
        FlightClass::Dive => "Dive",
        FlightClass::Glide => "Glide",
    }
}

fn tip(tip: Option<Tip>) -> String {
    match tip {
        None => "-".to_owned(),
        Some(Tip::ThrowFaster { above }) => format!("ThrowFaster>{above:.1}"),
        Some(Tip::ThrowSlower { below: Some(below) }) => format!("ThrowSlower<{below:.1}"),
        Some(Tip::ThrowSlower { below: None }) => "ThrowSlower".to_owned(),
        Some(other) => format!("{other:?}"),
    }
}

/// The events of a flight in short: a letter and the time of each.
fn events(report: &FlightReport) -> String {
    let short = |event: &FlightEvent| {
        let letter = match event {
            FlightEvent::Stalled { .. } => 'S',
            FlightEvent::Recovered { .. } => 'R',
            FlightEvent::Looped { .. } => 'L',
            FlightEvent::TumbledOver { .. } => 'T',
            FlightEvent::RolledOver { .. } => 'O',
            FlightEvent::TurnedAway { .. } => 'A',
            FlightEvent::Strained { .. } => '!',
            FlightEvent::Touched { .. } => 'X',
            FlightEvent::FoldedUp { .. } => 'F',
        };
        format!("{letter}{:.2}", event.time())
    };
    let all: Vec<String> = report.events.iter().map(short).collect();
    if all.len() > 10 { format!("{} … ({} events)", all[..10].join(" "), all.len()) } else { all.join(" ") }
}

/// What the stiffness check made of a flight, in short.
fn stiffness(checked: Option<&FlightReport>) -> String {
    let Some(checked) = checked else { return "holds".to_owned() };
    let strained = checked.events.iter().find(|event| matches!(event, FlightEvent::Strained { .. }));
    match (checked.events.last(), strained) {
        (Some(FlightEvent::FoldedUp { time, load_factor, .. }), _) => format!("folds {time:.2} s {load_factor:.0} g"),
        (_, Some(strained)) => format!("strained {:.2} s", strained.time()),
        _ => "holds".to_owned(),
    }
}

#[test]
fn corpus_table_of_classes() {
    println!(
        "{:<32} {:>3} {:<6} {:>6} {:>6} {:>6} {:>5} {:>5} {:>5} {:>6} {:>5}  {:<16} {:<18} {:<17} events of the stiff plane",
        "plane",
        "m/s",
        "throw",
        "dist",
        "beside",
        "time",
        "top",
        "v end",
        "climb",
        "glide",
        "turn",
        "class if stiff",
        "tip",
        "stiffness check"
    );
    let mut counts: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
    for flight in flights() {
        let (report, numbers) = (&flight.report, &flight.report.numbers);
        let turn = match report.class {
            FlightClass::TurnedAway { turn, .. } => format!("{:.0}", turn.degrees()),
            _ => "-".to_owned(),
        };
        println!(
            "{:<32} {:>3} {:<6} {:>6.2} {:>6.2} {:>6.2} {:>5.2} {:>5.1} {:>5.0} {:>6} {:>5}  {:<16} {:<18} {:<17} {}",
            flight.plane,
            flight.speed,
            if flight.sloppy { "sloppy" } else { "clean" },
            numbers.distance,
            numbers.beside,
            numbers.time_aloft,
            numbers.greatest_height,
            numbers.end.speed,
            numbers.end.climb.degrees(),
            numbers.glide_ratio.map_or("-".to_owned(), |ratio| format!("{ratio:.2}")),
            turn,
            name(report.class),
            tip(report.tip),
            stiffness(flight.checked.as_ref()),
            events(report),
        );
        let column = usize::from(!flight.preset);
        counts.entry(name(report.class)).or_default()[column] += 1;
        let played = flight.checked.as_ref().unwrap_or(report);
        counts.entry(name(played.class)).or_default()[2 + column] += 1;
    }
    println!("\nevents: S stalled, R recovered, L looped, T tumbled over, O rolled over, A turned away, X touched");
    println!("\nflights per class         stiff plane        with the stiffness check");
    println!("{:<18} {:>8} {:>8} {:>10} {:>8}", "", "presets", "others", "presets", "others");
    for (class, [presets, others, played_presets, played_others]) in counts {
        println!("{class:<18} {presets:>8} {others:>8} {played_presets:>10} {played_others:>8}");
    }
}

/// The class must not hang on how finely the flight was recorded: the game
/// keeps one state in ten.
#[test]
fn the_class_of_a_corpus_flight_does_not_change_with_the_sampling() {
    let mut changed = Vec::new();
    for flight in flights() {
        for step in [2, 10] {
            let coarse = report(&thinned(&flight.trajectory, step), &flight.handling);
            if name(coarse.class) != name(flight.report.class) || coarse.tip != flight.report.tip {
                changed.push(format!(
                    "{}: {:?} ({}) at every sample, {:?} ({}) at every {step}th",
                    flight.throw(),
                    flight.report.class,
                    events(&flight.report),
                    coarse.class,
                    events(&coarse),
                ));
            }
        }
    }
    assert!(changed.is_empty(), "{}", changed.join("\n"));
}

#[test]
fn the_tip_of_a_corpus_flight_fits_its_plane() {
    for flight in flights() {
        let (handling, at) = (&flight.handling, flight.throw());
        for report in flight.reports() {
            let verdict = handling.balance.verdict();
            assert!(report.tip.is_none_or(|tip| !tip.contradicts(verdict)), "{at}: {:?} for {verdict:?}", report.tip);
            match report.tip {
                None => assert!(
                    matches!(report.class, FlightClass::Glide | FlightClass::HitWall),
                    "{at}: no tip for {:?}",
                    report.class
                ),
                Some(Tip::ThrowFaster { above }) => assert!(flight.speed < above, "{at}"),
                Some(Tip::ThrowSlower { below }) => assert!(below.is_none_or(|below| flight.speed > below), "{at}"),
                Some(Tip::MoveWeightForward) => {
                    let pitched = matches!(
                        report.class,
                        FlightClass::Tumble { .. }
                            | FlightClass::RepeatedStalls { .. }
                            | FlightClass::StallAndRecovery
                            | FlightClass::StallAndDrop
                    );
                    // Or the plane dived, and it is balanced but takes
                    // no speed gently.
                    let swings = report.class == FlightClass::Dive
                        && handling.balance.verdict() == BalanceVerdict::Balanced
                        && handling.throw_speeds().is_none();
                    assert!(pitched || swings || handling.balance.verdict() == BalanceVerdict::TailHeavy, "{at}");
                }
                Some(Tip::AddFinAtTail) => assert_eq!(handling.yaw_stability(), YawStability::Diverging, "{at}"),
                Some(Tip::EvenOutTheSides) => assert!(handling.lopsided(), "{at}"),
                Some(Tip::ThrowStraighter) => {
                    assert!(!handling.lopsided() && handling.yaw_stability() == YawStability::Restoring, "{at}");
                }
                Some(Tip::ThrowFlatter | Tip::BendTrailingEdgeUp) => {}
            }
        }
    }
}

#[test]
fn the_events_of_a_corpus_flight_come_in_the_order_of_their_times() {
    for flight in flights() {
        for report in flight.reports() {
            let times: Vec<f64> = report.events.iter().map(FlightEvent::time).collect();
            assert!(times.is_sorted(), "{}: {times:?}", flight.throw());
        }
        let ended = flight.trajectory.ending.is_some();
        let last_is_the_end = matches!(flight.report.events.last(), Some(FlightEvent::Touched { .. }));
        assert_eq!(ended, last_is_the_end, "{}", flight.throw());
    }
}

/// D21: the stiffness check may end a flight, and it must not end the
/// ordinary hard throw of a plane that flies.
#[test]
fn the_stiffness_check_ends_no_flight_of_a_preset_that_is_thrown_within_its_speeds() {
    for flight in flights().iter().filter(|flight| flight.preset) {
        let Some(checked) = &flight.checked else { continue };
        let FlightClass::FoldedUp { .. } = checked.class else { continue };
        // A plane that takes no speed gently is carried at its level speed
        // all the same; it must not fold up there.
        let glide = flight.handling.balance.trim.and_then(|trim| trim.glide);
        let fastest = flight.handling.throw_speeds().map(|speeds| speeds.fastest);
        let limit = fastest.or(glide.map(|glide| glide.level_speed()));
        assert!(
            limit.is_some_and(|limit| flight.speed > limit),
            "{} folds up, but the plane takes up to {limit:?} m/s",
            flight.throw()
        );
        assert_eq!(checked.tip, Some(Tip::ThrowSlower { below: fastest }), "{}", flight.throw());
    }
    let folded =
        |flight: &&Flight| flight.checked.as_ref().is_some_and(|c| matches!(c.class, FlightClass::FoldedUp { .. }));
    assert!(flights().iter().any(|flight| flight.preset && folded(&flight)), "no preset folds up at any speed");
    // A stiff plane and a checked one fly the same until the check ends
    // the flight.
    for flight in flights() {
        let rigid_end = flight.trajectory.ending.map(|ending| ending.time());
        if let Some(Ending::Landed(landing)) = flight.trajectory.ending {
            let checked_end = flight.checked.as_ref().map(|checked| checked.numbers.time_aloft);
            assert!(checked_end.is_none_or(|end| end <= landing.time), "{}: {rigid_end:?}", flight.throw());
        }
    }
}
