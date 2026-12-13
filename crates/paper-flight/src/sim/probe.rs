//! Experiment E4 (`docs/flight/next-model.md`): the plates of Andersen,
//! Pesavento and Wang (2005) and the presets, flown with the moment that
//! `aero/probe.rs` switches. The probes print and assert nothing. Run them
//! once with the program's moment and once with the paper's:
//!
//! ```text
//! cargo test -p paper-flight --lib sim::probe -- --ignored --nocapture --test-threads 1
//! E4_MOMENT=paper cargo test -p paper-flight --lib sim::probe -- --ignored --nocapture --test-threads 1
//! ```
//!
//! **The test, fixed before any run.** Measured values from the paper
//! "Unsteady aerodynamics of fluttering and tumbling plates", tables 1 and
//! 3 and section 4.1; speeds in cm/s, rates in rad/s:
//!
//! | Plate | Kind | Sideways | Descent | Turning rate | Other |
//! |---|---|---|---|---|---|
//! | 1/14 | flutters, does not turn over | 19.8 | 9.0 | 6.8 | frequency 9.8 |
//! | 1/5 | tumbles one way | 14.2 | 8.1 | 25.5 | descent angle 29.7° |
//! | 1/8 | tumbles one way | 15.9 | 11.5 | 14.5 | descent angle 35.8° |
//!
//! For the 1/14 plate the paper averages the sizes of the sideways speed and
//! of the turning rate; for the tumbling plates the values themselves. The
//! 29.7° are `atan(8.1 / 14.2)`; the paper states an angle for the 1/8 plate
//! only. Pass: the kind of motion is right for every start angle of all
//! three plates, and the mean over the start angles of every number is
//! within 15 % of the measurement.
//!
//! **The plates.** Aluminium, 2.7 times as dense as the water; chord =
//! thickness × the plate's number, 19 cm long; water of 1000 kg/m³ and a
//! viscosity of 0.0089 cm²/s. The model has no buoyancy: the plate's weight
//! in water is its weight times `1 − 1/2.7`, so gravity is scaled by that.
//! Each plate is let go at rest with its nose 10°, 30°, 45° and 60° up (the
//! paper let the 1/5 plate go at 60° and the 1/8 plate at 45°).
//!
//! **The averages.** A flight lasts 30 s. The first 5 s are left out. What
//! remains is cut to whole swings (from one reversal of the sideways speed
//! to the last one an even number later) for a plate that flutters, and to
//! whole turns for one that tumbles. The kinds, in that window:
//!
//! - tumbles one way: at least 3 turns, and the net turn is at least 0.9 of
//!   all the turning (`|∫ω dt| / ∫|ω| dt`);
//! - flutters: the upper face never points down, and the sideways speed
//!   reverses at least 4 times;
//! - anything else is `Other`.
//!
//! **Beside the test, not part of it:** the fourth plate (1/6, which the
//! paper calls apparently chaotic); every plate again with a span of 50
//! chords, which the model takes as a plate without ends (plate coefficient
//! 2.0, the paper's own value, where the 19 cm plates get 1.45 to 1.70); and
//! one flight per plate at half the time step.
//!
//! **The two further variants,** named after the first run of the paper's
//! moment (it failed: no plate tumbles) and before their own runs:
//!
//! 1. `E4_MOMENT=centred,munk`: the paper's moment with the model's own
//!    turning drag in place of the paper's braking torque. Reason: the two
//!    constants of that torque are the paper's fit, so this run says whether
//!    the failure comes from them or from the moment's form.
//! 2. `E4_MOMENT=paper-damping`: the model's own moment with the paper's
//!    braking torque for the turning drag, nothing else changed. Reason: of
//!    the three parts it is the only one that leaves a glide its moment, so
//!    it is the only one the model could take without a rule for when the
//!    lift's arm applies.
//!
//! A third combination needs no run: with every force at mid-chord and
//! without Munk's moment, no torque but a braking one acts about the span of
//! a flat plate, so it keeps the angle it was let go at.
//!
//! **D103's own plate** flies in the same harness, also beside the test: a
//! sheet of paper 50 mm by 1 m in air whose moment of inertia without
//! dimension is 0.30 (`plate_without_ends` in `tests/turning_air.rs`). The
//! 13° of D103 are that plate's, not the aluminium plate's. A second sheet
//! of paper with the 1/8 plate's proportions says whether the difference
//! comes from the water or from the proportions.
//!
//! The results are in `docs/flight/next-model.md`, section E4.

use std::f64::consts::{PI, TAU};

use paper_fold::{Panel, Paper, PlaneGeometry, SheetSize};
use paper_geom::{Angle, DVec2, DVec3, Grammage, HALL, Hall, Thickness};

use super::*;
use crate::aero::probe::moment;
use crate::aero::{Terms, air_load};
use crate::flex::checks::preset;
use crate::{FlightReport, PHYSICS_DT};

/// Aluminium over water (the paper's table 2).
const DENSITY_RATIO: f64 = 2.7;
/// Water, kg/m³ and m²/s (the paper's tables 1 and 2).
const WATER: (f64, f64) = (1000.0, 0.0089e-4);
/// The length of every plate, m (the paper's section 2.1).
const LENGTH: f64 = 0.19;
/// Standard gravity, m/s².
const GRAVITY: f64 = 9.80665;

/// The nose above the horizon at the start, degrees.
const STARTS: [f64; 4] = [10.0, 30.0, 45.0, 60.0];
/// How long a plate falls, and from when it is measured, seconds.
const FALL: f64 = 30.0;
const SETTLED: f64 = 5.0;
/// The share of the measurement that a number may be off.
const TOLERANCE: f64 = 0.15;

/// How a plate falls in the measured window.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Flutters,
    Tumbles,
    Other,
}

/// What the paper measured on one plate: speeds in cm/s, rates in rad/s,
/// the angle in degrees.
struct Plate {
    /// The chord over the thickness.
    number: f64,
    /// Metres.
    thickness: f64,
    /// The kind the test asks for; `None` for the plate outside the test.
    kind: Option<Kind>,
    sideways: f64,
    descent: f64,
    rate: f64,
    frequency: Option<f64>,
    angle: Option<f64>,
}

const PLATES: [Plate; 4] = [
    Plate {
        number: 14.0,
        thickness: 0.81e-3,
        kind: Some(Kind::Flutters),
        sideways: 19.8,
        descent: 9.0,
        rate: 6.8,
        frequency: Some(9.8),
        angle: None,
    },
    Plate {
        number: 5.0,
        thickness: 1.62e-3,
        kind: Some(Kind::Tumbles),
        sideways: 14.2,
        descent: 8.1,
        rate: 25.5,
        frequency: None,
        angle: Some(29.7),
    },
    Plate {
        number: 8.0,
        thickness: 0.81e-3,
        kind: Some(Kind::Tumbles),
        sideways: 15.9,
        descent: 11.5,
        rate: 14.5,
        frequency: None,
        angle: Some(35.8),
    },
    Plate {
        number: 6.0,
        thickness: 1.62e-3,
        kind: None,
        sideways: 15.2,
        descent: 16.2,
        rate: 16.1,
        frequency: None,
        angle: None,
    },
];

impl Plate {
    fn chord(&self) -> f64 {
        self.thickness * self.number
    }

    /// The plate as a flat sheet of aluminium, `span` metres long.
    fn sheet(&self, span: f64) -> PlaneGeometry {
        flat(Paper {
            size: SheetSize { width: span, height: self.chord() },
            grammage: Grammage::from_gsm(DENSITY_RATIO * WATER.0 * self.thickness * 1e3),
            thickness: Thickness::from_mm(self.thickness * 1e3),
        })
    }
}

/// A flat sheet of `paper`, laid as the fold engine lays a blank sheet: its
/// height along the flight, its width across. Built by hand: a fold program
/// takes no sheet as small or as heavy as the aluminium plates.
fn flat(paper: Paper) -> PlaneGeometry {
    let (span, chord) = (paper.size.width, paper.size.height);
    let corners = [(0.0, 0.0), (span, 0.0), (span, chord), (0.0, chord)];
    let outline = corners.iter().map(|&(u, v)| DVec3::new(v - chord / 2.0, 0.0, u - span / 2.0)).collect();
    let paper_points = corners.iter().map(|&(u, v)| DVec2::new(u, v)).collect();
    PlaneGeometry::new(paper, vec![Panel::new(outline, paper_points, 0).expect("a flat plate is a valid panel")])
}

/// Water in a tank without walls. Gravity is the plate's weight in water
/// per mass.
fn water() -> Environment {
    let hall = Hall { start: -5_000.0, end: 5_000.0, half_width: 5_000.0, wall_height: 1_000.0, ..HALL };
    Environment {
        air_density: WATER.0,
        kinematic_viscosity: WATER.1,
        gravity: GRAVITY * (1.0 - 1.0 / DENSITY_RATIO),
        hall,
    }
}

/// A fall, sampled at every step: the sideways and the upward speed, m/s,
/// the turning rate about the span, rad/s, the angle turned since the
/// start, rad, and the height of the tip of the upper face's normal.
#[derive(Default)]
struct Fall {
    time: Vec<f64>,
    sideways: Vec<f64>,
    upward: Vec<f64>,
    rate: Vec<f64>,
    turned: Vec<f64>,
    up: Vec<f64>,
    /// The largest speed along the span and the largest turning rate about
    /// the two other axes: zero for a fall that stays in its plane.
    out_of_plane: (f64, f64),
}

fn fall(model: &FlightModel, environment: Environment, start: f64, dt: f64) -> Fall {
    let throw = ThrowParams {
        speed: 0.0,
        pitch_offset: Angle::from_degrees(start),
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let mut simulation =
        Simulation::new(model.clone(), throw, environment, AeroParams::default()).expect("a valid drop");
    let mut fall = Fall::default();
    let mut turned = 0.0;
    let mut last_rate = simulation.state().angular_velocity.z;
    for step in 0..=(FALL / dt).round() as usize {
        let state = *simulation.state();
        if step > 0 {
            turned += 0.5 * (last_rate + state.angular_velocity.z) * dt;
        }
        last_rate = state.angular_velocity.z;
        fall.time.push(step as f64 * dt);
        fall.sideways.push(state.velocity.x);
        fall.upward.push(state.velocity.y);
        fall.rate.push(state.angular_velocity.z);
        fall.turned.push(turned);
        fall.up.push((state.orientation * DVec3::Y).y);
        let (across, other) = (state.velocity.z.abs(), state.angular_velocity.with_z(0.0).length());
        fall.out_of_plane = (fall.out_of_plane.0.max(across), fall.out_of_plane.1.max(other));
        simulation.step_by(dt);
        assert!(simulation.ending().is_none(), "the plate reached the floor");
    }
    fall
}

/// The times at which `values` changes its sign, each counted once the value
/// has passed `band` on the new side, so that a value that trembles about
/// zero reverses once.
fn reversals(time: &[f64], values: &[f64], band: f64) -> Vec<f64> {
    let (mut side, mut crossed, mut found) = (0.0, time[0], Vec::new());
    for i in 1..values.len() {
        if values[i - 1] * values[i] <= 0.0 && values[i - 1] != values[i] {
            crossed = time[i - 1] + (time[i] - time[i - 1]) * values[i - 1] / (values[i - 1] - values[i]);
        }
        if values[i].abs() > band {
            if side != 0.0 && values[i].signum() != side {
                found.push(crossed);
            }
            side = values[i].signum();
        }
    }
    found
}

/// What a fall did in its window: speeds in cm/s, rates in rad/s.
#[derive(Debug, Clone, Copy)]
struct Measure {
    kind: Kind,
    /// The window, seconds.
    window: (f64, f64),
    /// The mean size of the sideways speed, and the size of its mean.
    sideways_size: f64,
    sideways: f64,
    /// The mean speed downward, and the same in the two halves of the window.
    descent: f64,
    halves: (f64, f64),
    rate_size: f64,
    rate: f64,
    /// The angular frequency of the swings, from the reversals of the
    /// sideways speed. `None` with fewer than three.
    frequency: Option<f64>,
    /// The path below the horizon, degrees.
    angle: f64,
    turns: f64,
    one_way: f64,
    swings: usize,
    upright: bool,
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn measure(fall: &Fall) -> Measure {
    let first = fall.time.iter().position(|&t| t >= SETTLED).expect("the fall outlasts its start");
    let last = fall.time.len() - 1;
    let dt = fall.time[1] - fall.time[0];
    let net = |from: usize, to: usize| fall.turned[to] - fall.turned[from];
    let all = |from: usize, to: usize| fall.rate[from..=to].iter().map(|rate| rate.abs() * dt).sum::<f64>();
    let turns = net(first, last).abs() / TAU;
    let one_way = net(first, last).abs() / all(first, last).max(f64::MIN_POSITIVE);
    let upright = fall.up[first..].iter().all(|&up| up > 0.0);
    let swung = reversals(&fall.time[first..], &fall.sideways[first..], 0.01);
    let kind = if turns >= 3.0 && one_way >= 0.9 {
        Kind::Tumbles
    } else if upright && swung.len() >= 4 {
        Kind::Flutters
    } else {
        Kind::Other
    };
    let index = |time: f64| ((time / dt).round() as usize).min(last);
    let (from, to) = match kind {
        // Whole turns since the start of the window.
        Kind::Tumbles => {
            let whole = |i: usize| (net(first, i).abs() / TAU).floor();
            (first, (first + 1..=last).rev().find(|&i| whole(i) > whole(i - 1)).unwrap_or(last))
        }
        // Whole swings: an even number of reversals after the first.
        Kind::Flutters => (index(swung[0]), index(swung[(swung.len() - 1) & !1])),
        Kind::Other => (first, last),
    };
    let cm = 100.0;
    let middle = (from + to) / 2;
    let (sideways, descent) = (mean(&fall.sideways[from..=to]), -mean(&fall.upward[from..=to]));
    let within: Vec<f64> = swung.iter().copied().filter(|&t| t >= fall.time[from] && t <= fall.time[to]).collect();
    Measure {
        kind,
        window: (fall.time[from], fall.time[to]),
        sideways_size: cm * mean(&fall.sideways[from..=to].iter().map(|v| v.abs()).collect::<Vec<f64>>()),
        sideways: cm * sideways.abs(),
        descent: cm * descent,
        halves: (-cm * mean(&fall.upward[from..=middle]), -cm * mean(&fall.upward[middle..=to])),
        rate_size: all(from, to) / (fall.time[to] - fall.time[from]),
        rate: net(from, to).abs() / (fall.time[to] - fall.time[from]),
        frequency: (within.len() >= 3).then(|| PI * (within.len() - 1) as f64 / (within[within.len() - 1] - within[0])),
        angle: descent.atan2(sideways.abs()).to_degrees(),
        turns,
        one_way,
        swings: swung.len(),
        upright,
    }
}

/// The numbers of a plate that the test compares, with their names: those
/// the paper gives for its kind.
fn compared(plate: &Plate, measure: &Measure) -> Vec<(&'static str, f64, f64)> {
    let sizes = plate.kind != Some(Kind::Tumbles);
    let mut rows = vec![
        ("sideways", plate.sideways, if sizes { measure.sideways_size } else { measure.sideways }),
        ("descent", plate.descent, measure.descent),
        ("turning rate", plate.rate, if sizes { measure.rate_size } else { measure.rate }),
    ];
    if let Some(frequency) = plate.frequency {
        rows.push(("frequency", frequency, measure.frequency.unwrap_or(f64::NAN)));
    }
    if let Some(angle) = plate.angle {
        rows.push(("descent angle", angle, measure.angle));
    }
    rows
}

/// Lets `model` fall in `environment` from every start angle and once at
/// half the time step, and prints each fall.
fn falls(model: &FlightModel, environment: Environment) -> Vec<Measure> {
    println!(
        "  start | kind | window s | |sideways| | sideways | descent (halves) | |rate| | rate | frequency | angle | \
         turns | one way | swings | upright"
    );
    let measures: Vec<Measure> = STARTS
        .iter()
        .map(|&start| {
            let fall = fall(model, environment, start, PHYSICS_DT);
            let m = measure(&fall);
            println!(
                "  {start:>4}° | {:?} | {:.2} to {:.2} | {:.1} | {:.1} | {:.1} ({:.1}, {:.1}) | {:.1} | {:.1} | {} | \
                 {:.1}° | {:.1} | {:.2} | {} | {} | out of plane {:.0e} m/s, {:.0e} rad/s",
                m.kind,
                m.window.0,
                m.window.1,
                m.sideways_size,
                m.sideways,
                m.descent,
                m.halves.0,
                m.halves.1,
                m.rate_size,
                m.rate,
                m.frequency.map_or("-".to_owned(), |f| format!("{f:.1}")),
                m.angle,
                m.turns,
                m.one_way,
                m.swings,
                m.upright,
                fall.out_of_plane.0,
                fall.out_of_plane.1
            );
            m
        })
        .collect();
    let half = measure(&fall(model, environment, STARTS[2], PHYSICS_DT / 2.0));
    println!(
        "  {}° at half the step: {:?}, |sideways| {:.1}, sideways {:.1}, descent {:.1}, |rate| {:.1}, rate {:.1}, \
         angle {:.1}°",
        STARTS[2], half.kind, half.sideways_size, half.sideways, half.descent, half.rate_size, half.rate, half.angle
    );
    measures
}

/// Flies one plate of the given span from every start angle, prints each
/// fall and the comparison, and returns whether the plate passes.
fn fly_plate(plate: &Plate, span: f64) -> bool {
    let model = FlightModel::new(&plate.sheet(span)).expect("a plate can fly");
    let chord = plate.chord();
    let strip = &model.lattices()[0].strips[0];
    let inertia = 32.0 * model.inertia().z_axis.z / span / (PI * WATER.0 * chord.powi(4));
    let added = model.added_mass()[1][1] / (PI / 4.0 * chord * chord * span);
    println!(
        "\nplate 1/{}: chord {:.2} mm, span {:.0} mm, I* {inertia:.3}, plate coefficient {:.2}, share of the \
         circulation {:.2}, added mass {added:.2} of a plate without ends",
        plate.number,
        chord * 1e3,
        span * 1e3,
        strip.plate_coefficient,
        strip.span.circulation_share
    );
    let measures = falls(&model, water());
    let kinds: Vec<Kind> = measures.iter().map(|m| m.kind).collect();
    let right_kind = plate.kind.is_none_or(|kind| kinds.iter().all(|&k| k == kind));
    println!("  kind asked: {:?}; flown: {kinds:?}", plate.kind);
    let mut passes = right_kind;
    for row in 0..compared(plate, &measures[0]).len() {
        let (name, measured, _) = compared(plate, &measures[0])[row];
        let flown: Vec<f64> = measures.iter().map(|m| compared(plate, m)[row].2).collect();
        // A fall without the number (no frequency without swings) fails
        // the row; the mean is of the falls that have it.
        let with: Vec<f64> = flown.iter().copied().filter(|v| v.is_finite()).collect();
        let (low, high) = with.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &v| (l.min(v), h.max(v)));
        let off = mean(&with) / measured - 1.0;
        let within = with.len() == flown.len() && off.abs() <= TOLERANCE;
        passes &= within;
        println!(
            "  {name}: measured {measured}, model {:.1} ({low:.1} to {high:.1}, {} of {} falls), {:+.0} %{}",
            mean(&with),
            with.len(),
            flown.len(),
            100.0 * off,
            if within { "" } else { "  <- fails" }
        );
    }
    passes
}

/// The fixed test of E4 on the plates as the paper built them.
#[test]
#[ignore = "experiment E4: prints the plates of Andersen and others with the moment of E4_MOMENT; about a minute"]
fn the_plates_of_andersen_and_others() {
    println!("moment: {}", moment().label());
    let results: Vec<(f64, Option<Kind>, bool)> =
        PLATES.iter().map(|plate| (plate.number, plate.kind, fly_plate(plate, LENGTH))).collect();
    for (number, kind, passes) in &results {
        match kind {
            Some(_) => println!("plate 1/{number}: {}", if *passes { "passes" } else { "fails" }),
            None => println!("plate 1/{number}: not part of the test"),
        }
    }
    let passed = results.iter().filter(|(_, kind, _)| kind.is_some()).all(|(_, _, passes)| *passes);
    println!("the fixed test of E4 with {}: {}", moment().label(), if passed { "PASS" } else { "FAIL" });
}

/// Beside the test: the same sections 50 chords long, which the model takes
/// as plates without ends.
#[test]
#[ignore = "experiment E4: the plates of Andersen and others 50 chords long; about a minute"]
fn the_plates_of_andersen_and_others_without_ends() {
    println!("moment: {}", moment().label());
    for plate in &PLATES {
        let passes = fly_plate(plate, 50.0 * plate.chord());
        println!("plate 1/{} without ends: {}", plate.number, if passes { "within 15 %" } else { "not within 15 %" });
    }
}

/// Beside the test: the plate of D103's own test, a sheet of paper 50 mm
/// by 1 m in air with the moment of inertia without dimension 0.30
/// (`plate_without_ends` in `tests/turning_air.rs`), through the same
/// measure. Andersen's 1/8 plate has that moment of inertia and descends at
/// 35.8°. A second sheet of paper has the 1/8 plate's own proportions (its
/// span 29.3 chords, its moment of inertia 0.286): if the two sheets fall
/// alike, the difference to the aluminium plate comes from the water.
#[test]
#[ignore = "experiment E4: the paper plate of D103's test through the measure of the aluminium plates"]
fn the_plate_of_d103s_test() {
    println!("moment: {}", moment().label());
    let environment = Environment { hall: water().hall, ..Environment::default() };
    let chord = 0.05;
    for (span, inertia) in [(1.0, 0.30), (chord * LENGTH / PLATES[2].chord(), 0.286)] {
        let grammage = inertia * 3.0 * PI * environment.air_density * chord / 8.0;
        let paper = Paper {
            size: SheetSize { width: span, height: chord },
            grammage: Grammage::from_gsm(grammage * 1000.0),
            thickness: Thickness::from_mm(0.1),
        };
        let model = FlightModel::new(&flat(paper)).expect("a plate can fly");
        let strip = &model.lattices()[0].strips[0];
        println!(
            "\npaper, {chord} m by {span:.3} m, I* {inertia}, in air: plate coefficient {:.2}, share of the \
             circulation {:.2}; speeds in cm/s, the speed scale (weight over density and chord) is {:.1} cm/s",
            strip.plate_coefficient,
            strip.span.circulation_share,
            100.0 * (grammage * environment.gravity / environment.air_density).sqrt()
        );
        falls(&model, environment);
    }
}

const PRESETS: [&str; 8] =
    ["classic_dart", "front_four", "heavy_nosed", "nakamura_lock", "suzanne", "the_basic", "the_champ", "the_stable"];

/// The presets with the moment of `E4_MOMENT`: where each balances, and how
/// it flies thrown 10° up with its nose 5° above the path from 1.8 m at 6, 8
/// and 10 m/s (the throws of D103's table). The last number of a throw is
/// the median over the flight of turning rate × length / speed.
#[test]
#[ignore = "experiment E4: prints the presets' balance, class and distance with the moment of E4_MOMENT"]
fn the_presets_with_this_moment() {
    println!("moment: {}", moment().label());
    let (environment, params) = (Environment::default(), AeroParams::default());
    for name in PRESETS {
        let model = FlightModel::new(&preset(name)).expect("a preset can fly");
        let handling = model.handling(&environment, &params);
        let balance = &handling.balance;
        let trim = balance.trim.map_or("balances nowhere".to_owned(), |trim| {
            let glide = trim.glide.map_or("no glide".to_owned(), |glide| {
                format!("glides at {:.2} m/s, {:.1}° down", glide.speed, glide.descent.degrees())
            });
            format!("balances at {:.1}°, {glide}", trim.angle_of_attack.degrees())
        });
        println!("{name}: {trim}");
        for speed in [6.0, 8.0, 10.0] {
            let throw = ThrowParams { speed, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
            let trajectory = simulate(model.clone(), throw, environment, params, 60.0).expect("a valid throw");
            let class = FlightReport::new(&trajectory, &handling, &params).expect("a report").class;
            let distance = trajectory.landing().map_or(f64::NAN, |landing| landing.distance);
            let mut turning: Vec<f64> = trajectory
                .samples
                .iter()
                .map(|state| state.angular_velocity.z.abs() * balance.length() / state.velocity.length())
                .collect();
            turning.sort_by(f64::total_cmp);
            println!(
                "  {speed} m/s: {class:?}, {distance:+.2} m in {:.2} s; turning {:.3}",
                trajectory.duration(),
                turning[turning.len() / 2]
            );
        }
    }
}

/// The pitching moment of three presets about the centre of mass, held in
/// air of 7 m/s at each angle of attack, with the moment of `E4_MOMENT`:
/// the force through the paper, the torque that lifts the nose, and how far
/// ahead of the centre of mass the force would have to act to give it, as a
/// share of the plane's length. A plane balances where the torque passes
/// zero, and the balance holds if the torque falls as the angle grows.
#[test]
#[ignore = "experiment E4: prints the pitching moment of three presets by the angle of attack"]
fn the_pitching_moment_by_the_angle_of_attack() {
    println!("moment: {}", moment().label());
    let (environment, params) = (Environment::default(), AeroParams::default());
    for name in ["classic_dart", "suzanne", "the_stable"] {
        let model = FlightModel::new(&preset(name)).expect("a preset can fly");
        let balance = model.handling(&environment, &params).balance;
        println!(
            "{name}: length {:.0} mm, centre of mass {:.1} % behind the nose",
            balance.length() * 1e3,
            100.0 * (balance.nose - balance.center_of_mass) / balance.length()
        );
        println!("  angle | normal force mN | torque mN·mm | acts ahead of the centre of mass, % of the length");
        for degrees in [-2.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 20.0, 30.0] {
            let alpha = f64::to_radians(degrees);
            let flow = crate::aero::Flow {
                air: DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * 7.0,
                omega: DVec3::ZERO,
                density: environment.air_density,
                viscosity: environment.kinematic_viscosity,
                params: &params,
                terms: Terms::ALL,
            };
            let (force, torque) = air_load(model.lattices(), &flow);
            let added = moment().plane_torque(&model, &flow, environment.gravity).unwrap_or(DVec3::ZERO);
            let torque = (torque + added).z;
            println!(
                "  {degrees:>5}° | {:.1} | {:.2} | {:.1}",
                force.y * 1e3,
                torque * 1e6,
                100.0 * torque / force.y / balance.length()
            );
        }
    }
}
