//! The flights of the held-out planes: every entry of `expectations.rs`,
//! decided by the flying program, one row per entry, and held to the
//! verdicts of the flights of 2026-12-12 (`docs/flight/corpus.md`). Print
//! the table with
//!
//! ```sh
//! cargo test -p paper-flight --test generalisation -- --nocapture the_corpus_flies_as_recorded
//! ```

use std::fmt::Write as _;
use std::sync::Arc;

use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Environment, FlightReport, PaperMode, ThrowParams, simulate_paper};
use paper_fold::{FoldProgram, Preset};
use paper_geom::Angle;

use crate::expectation::{Claim, Class, Expectation, Quantity, Relation, Subject, Throw, Trim};
use crate::expectations::EXPECTATIONS;
use crate::flight::{Airframe, Asked, Decision, Fleet, Prepared, Verdict, claim_words};
use crate::planes::{Plane, rises};

fn name(subject: Subject) -> &'static str {
    match subject {
        Subject::Corpus(plane) => plane.file(),
        Subject::Preset(preset) => preset.id(),
    }
}

/// One row of the table: number, plane, firmness code, trim, claim, what
/// the model gave or why not, verdict.
fn row(number: usize, entry: &Expectation, trim: &str, decision: &Decision) -> String {
    format!(
        "| {number} | `{}` | {} | {trim} | {} | {} | {:?} |",
        name(entry.about),
        entry.source.code(),
        claim_words(&entry.claim),
        decision.words(),
        decision.verdict(),
    )
}

/// Every entry of the corpus, flown and decided.
fn flights() -> Vec<(String, Decision)> {
    let asked: Vec<Asked> =
        EXPECTATIONS.iter().map(|entry| Asked { about: entry.about, trim: entry.trim, claim: entry.claim }).collect();
    let fleet = Fleet::for_statements(&asked);
    let decisions = fleet.decide_all(&asked);
    EXPECTATIONS
        .iter()
        .zip(decisions)
        .enumerate()
        .map(|(index, (entry, decision))| {
            let trim = fleet.get(entry.about, entry.trim).trim_words();
            (row(index + 1, entry, &trim, &decision), decision)
        })
        .collect()
}

/// A tool for the page: the numbers behind the decisions, for every plane
/// of the corpus. Each book plane at every rise of the trim rule; each
/// construction and the dart as folded; the throws of the class entries
/// with the numbers and events of their reports. It decides nothing.
///
/// ```sh
/// cargo test -p paper-flight --test generalisation -- --ignored --nocapture print_the_numbers
/// ```
#[test]
#[ignore = "a tool: prints the numbers behind the decisions of the corpus"]
fn print_the_numbers_behind_the_decisions() {
    let mut rows: Vec<(String, FoldProgram)> = Vec::new();
    for &plane in Plane::ALL {
        match plane.elevator_lever() {
            Some(_) => rows.extend(rises().map(|rise| {
                (format!("{} up {:.1} mm", plane.file(), rise * 1e3), plane.with_elevator(rise).expect("an elevator"))
            })),
            None => rows.push((plane.file().to_owned(), plane.program())),
        }
    }
    for preset in [Preset::ClassicDart, Preset::NakamuraLock, Preset::Suzanne, Preset::TheBasic] {
        rows.push((preset.id().to_owned(), preset.program()));
    }
    let lines = std::thread::scope(|scope| {
        let handles: Vec<_> = rows.iter().map(|(name, program)| scope.spawn(move || numbers(name, program))).collect();
        handles.into_iter().map(|handle| handle.join().expect("a plane panicked")).collect::<Vec<_>>()
    });
    for line in lines {
        println!("{line}");
    }
}

/// The handling values of one plane in one line, then the best point of
/// its polar with the drag by cause, then a toss, a firm and a strong
/// throw released as `flight::class` releases them.
fn numbers(name: &str, program: &FoldProgram) -> String {
    let airframe = Airframe::new(program, name);
    let (handling, balance) = (&airframe.handling, &airframe.handling.balance);
    let along = |x: f64| (balance.nose - x) * 1e3;
    let trim = balance.trim;
    let glide = trim.and_then(|trim| trim.glide);
    let mut text = format!(
        "{name}: {:?}; length {:.1} mm, cm {:.1} mm from the nose, np {}, margin {}, stall {}, trim {}, glide {}, \
         level {}, speeds {}, pull-up {:.2}, drag from lift {:.2}, stall speed {}, bank {:?}, yaw {:.3e}, sideslip {:.3e}",
        balance.verdict(),
        balance.length() * 1e3,
        along(balance.center_of_mass),
        balance.neutral_point.map_or("-".to_owned(), |point| format!("{:.1} mm", along(point))),
        balance.static_margin().map_or("-".to_owned(), |margin| format!("{:.2} %", margin * 100.0)),
        balance.stall_angle.map_or("-".to_owned(), |angle| format!("{:.1}°", angle.degrees())),
        trim.map_or("-".to_owned(), |trim| format!(
            "{:.2}° (np at trim {})",
            trim.angle_of_attack.degrees(),
            trim.neutral_point.map_or("-".to_owned(), |point| format!("{:.1} mm", along(point)))
        )),
        glide.map_or("-".to_owned(), |glide| format!("{:.2} m/s, {:.1}° down", glide.speed, glide.descent.degrees())),
        glide.map_or("-".to_owned(), |glide| format!("{:.2} m/s", glide.level_speed())),
        handling.throw_speeds().map_or("-".to_owned(), |speeds| format!(
            "{:.1} to {:.1}, over the top above {:.1}",
            speeds.slowest, speeds.fastest, speeds.loops_above
        )),
        handling.pull_up,
        handling.drag_from_lift,
        handling.stall_speed.map_or("-".to_owned(), |speed| format!("{speed:.2} m/s")),
        handling.bank_after_error,
        handling.yaw_stiffness,
        handling.sideslip_stiffness,
    );
    if let Some(stall) = balance.stall_angle {
        let angles: Vec<Angle> =
            (0..=(2.0 * stall.degrees()) as u32).map(|step| Angle::from_degrees(0.5 * f64::from(step))).collect();
        let polar = airframe.model.polar(&Environment::default(), &AeroParams::default(), 5.0, &angles);
        if let Some(best) = polar.best_glide() {
            let c = |force: f64| polar.coefficient(force);
            let drag = best.drag;
            let _ = write!(
                text,
                "\n    best L/D {:.2} at {:.1}°, CL {:.3}; CD {:.4} = lattice {:.4} + edge {:.4} + separated {:.4} + \
                 friction {:.4} + upright {:.4}; plan area {:.1} cm²",
                best.lift_to_drag(),
                best.angle_of_attack.degrees(),
                c(best.lift.total()),
                c(drag.total()),
                c(drag.lattice),
                c(drag.edge_vortices),
                c(drag.separated),
                c(drag.friction),
                c(drag.upright),
                polar.reference_area * 1e4,
            );
        }
    }
    for throw in [Throw::TOSS, Throw::FIRM, Throw::STRONG] {
        let _ = write!(text, "\n    {} m/s, {}° up: {}", throw.speed, throw.elevation, flown(&airframe, throw));
    }
    text
}

/// The report of a throw in short. The release is that of `flight::class`,
/// written out again here because that function gives only the class.
fn flown(airframe: &Airframe, throw: Throw) -> String {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let release = ThrowParams {
        speed: throw.speed,
        elevation: Angle::from_degrees(throw.elevation),
        pitch_offset: airframe
            .handling
            .balance
            .trim
            .map_or(ThrowParams::default().pitch_offset, |trim| trim.angle_of_attack),
        release_height: throw.height,
        ..ThrowParams::default()
    };
    let structure = Structure::new(&airframe.geometry, &airframe.model, StiffnessParams::default());
    let plane =
        match structure.ok().and_then(|structure| FlexModel::new(&airframe.geometry, structure, Layers::Loose).ok()) {
            Some(flex) => paper_flight::Plane::Bendable(Arc::new(flex)),
            None => paper_flight::Plane::Unbendable(airframe.model.clone()),
        };
    let Ok((trajectory, _)) = simulate_paper(plane, PaperMode::Stiff, release, environment, params, 60.0) else {
        return "refused".to_owned();
    };
    let report = FlightReport::new(&trajectory, &airframe.handling, &params).expect("a release");
    let numbers = &report.numbers;
    let events: Vec<String> = report.events.iter().map(|event| format!("{event:?}")).collect();
    format!(
        "{:?}, {:.2} m in {:.2} s, top {:.2} m, end {:.1} m/s at {:.0}°, tip {:?}; {}",
        Class::of(&report.class),
        numbers.distance,
        numbers.time_aloft,
        numbers.greatest_height,
        numbers.end.speed,
        numbers.end.climb.degrees(),
        report.tip,
        events.join(", ")
    )
}

/// The plane that an entry compares with takes the entry's trim only where
/// the trim rule can set it (`flight::yardstick_trim`). Only book planes of
/// the corpus have the rule's elevator, so no seen plane can take this
/// path: this test was added on 2026-12-12, after the corpus flew (review
/// R29). Entry 8 compares Javelin with Very Easy, both by the rule; a
/// statement by the rule about Icarus compared with a preset takes the
/// preset as folded. `Fleet::get` panics for a plane that was not built.
#[test]
fn a_plane_compared_with_takes_the_rule_only_where_the_rule_can_set_it() {
    let entry_8 = Asked { about: EXPECTATIONS[7].about, trim: EXPECTATIONS[7].trim, claim: EXPECTATIONS[7].claim };
    assert_eq!(entry_8.about, Subject::Corpus(Plane::Javelin));
    let with_a_preset = Asked {
        about: Subject::Corpus(Plane::Icarus),
        trim: Trim::ByRule,
        claim: Claim::Compared {
            quantity: Quantity::GlideSpeed,
            relation: Relation::More,
            than: Subject::Preset(Preset::Suzanne),
        },
    };
    let fleet = Fleet::for_statements(&[entry_8, with_a_preset]);
    match fleet.get(Subject::Corpus(Plane::VeryEasy), Trim::ByRule) {
        Prepared::Built { rise, .. } => assert_eq!(*rise, Some(0.001), "the rise of entries 1 and 2"),
        Prepared::NoTrim { tried } => panic!("no trim: {tried:?}"),
    }
    assert!(matches!(fleet.get(Subject::Preset(Preset::Suzanne), Trim::AsFolded), Prepared::Built { rise: None, .. }));
}

/// The verdict of every entry as the flights of 2026-12-12 gave it, in the
/// order of `EXPECTATIONS`, with the plane's file name for the reader. A
/// miss stays here as a miss (`docs/flight/corpus.md`, rule 4); a change of
/// the model that moves a verdict fails the test below; what to do then is
/// rule 8 of `docs/flight/corpus.md`, "The rule for the test": the old table
/// stays, a new dated table goes beside it, and this list changes in the
/// same commit as the model.
const RECORDED: [(&str, Verdict); 32] = [
    ("very_easy", Verdict::Hit),
    ("very_easy", Verdict::Miss),
    ("very_easy", Verdict::Miss),
    ("javelin", Verdict::Hit),
    ("javelin", Verdict::NotDecided),
    ("javelin", Verdict::Hit),
    ("javelin", Verdict::Hit),
    ("javelin", Verdict::Miss),
    ("flying_leaf", Verdict::Hit),
    ("flying_leaf", Verdict::Hit),
    ("icarus", Verdict::Miss),
    ("icarus", Verdict::Miss),
    ("icarus", Verdict::Miss),
    ("icarus", Verdict::NotDecided),
    ("dart_nose_folded_20", Verdict::Hit),
    ("dart_nose_folded_40", Verdict::Miss),
    ("dart_nose_folded_20", Verdict::Hit),
    ("dart_nose_folded_40", Verdict::Miss),
    ("dart_dihedral_10", Verdict::Hit),
    ("dart_dihedral_20", Verdict::Hit),
    ("dart_anhedral_10", Verdict::Hit),
    ("dart_dihedral_20", Verdict::Hit),
    ("dart_wing_wide", Verdict::Hit),
    ("dart_wing_narrow", Verdict::Hit),
    ("dart_wing_wide", Verdict::Hit),
    ("dart_wing_narrow", Verdict::Hit),
    ("dart_keel_corner_10", Verdict::Hit),
    ("dart_keel_corner_20", Verdict::Hit),
    ("dart_keel_corner_30", Verdict::Hit),
    ("dart_keel_corner_10", Verdict::Hit),
    ("dart_keel_corner_20", Verdict::Hit),
    ("dart_keel_corner_30", Verdict::Hit),
];

/// Flies every entry of the corpus, prints the table of the page and holds
/// each verdict to the one recorded on 2026-12-12.
#[test]
fn the_corpus_flies_as_recorded() {
    let flown = flights();
    println!("| # | Plane | Code | Trim | The claim | The model gave | Verdict |");
    println!("|---|---|---|---|---|---|---|");
    for (row, _) in &flown {
        println!("{row}");
    }
    let count = |verdict: Verdict| flown.iter().filter(|(_, decision)| decision.verdict() == verdict).count();
    println!(
        "\n{} hits, {} misses, {} not decided",
        count(Verdict::Hit),
        count(Verdict::Miss),
        count(Verdict::NotDecided)
    );
    assert_eq!(flown.len(), RECORDED.len());
    let mut moved = Vec::new();
    for ((entry, (row, decision)), (file, recorded)) in EXPECTATIONS.iter().zip(&flown).zip(RECORDED) {
        assert_eq!(name(entry.about), file, "RECORDED follows the order of EXPECTATIONS");
        if decision.verdict() != recorded {
            moved.push(format!("{row} (recorded: {recorded:?})"));
        }
    }
    assert!(moved.is_empty(), "verdicts moved since 2026-12-12:\n{}", moved.join("\n"));
}
