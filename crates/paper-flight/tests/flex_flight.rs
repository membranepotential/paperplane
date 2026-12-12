//! The flexible flight through its public interface (D46 to D49): the
//! flight, guard and cost rows of the table "Checks" in
//! `docs/flight/flexible-plane.md`. The row of the plucked mode, the halved
//! step and the hard throws with one mode need the inside of the crate and
//! are unit tests in `src/flex/run.rs` and `src/sim.rs`.
//!
//! Print the table of the presets, stiff against flexible, with
//! `cargo test -p paper-flight --release --test flex_flight -- --ignored --nocapture`.

mod common;

use std::sync::Arc;
use std::time::Instant;

use common::{flex_model, preset, presets};
use paper_flight::flex::{FOLD_LIMIT, FlexModel, Layers, ReleaseShape};
use paper_flight::structure::StiffnessParams;
use paper_flight::{
    AeroParams, CheckedFlight, Ending, Environment, FOLD_TIME, FlightModel, FlightReport, MAX_FLIGHT_TIME, PHYSICS_DT,
    RigidState, Simulation, ThrowParams, Trajectory,
};
use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DVec3};

fn dart() -> PlaneGeometry {
    preset("classic_dart")
}

/// The flexible model of `plane` with the stiffness of `params`.
fn flex(plane: &PlaneGeometry, params: StiffnessParams) -> Arc<FlexModel> {
    Arc::new(flex_model(plane, params, Layers::Loose).expect("a flexible model"))
}

/// Paper and creases `factor` times as stiff as the default.
fn stiffer(factor: f64) -> StiffnessParams {
    let base = StiffnessParams::default();
    StiffnessParams {
        modulus_machine: base.modulus_machine * factor,
        modulus_cross: base.modulus_cross * factor,
        crease_stiffness: base.crease_stiffness * factor,
        ..base
    }
}

fn throw(speed: f64, sloppy: f64) -> ThrowParams {
    ThrowParams {
        speed,
        elevation: Angle::from_degrees(10.0),
        yaw_offset: Angle::from_degrees(sloppy),
        bank: Angle::from_degrees(sloppy),
        ..ThrowParams::default()
    }
}

/// A flight to its end, with the largest turn of a part against its fold
/// line, radians, and the steps in which the guard acted.
struct Flown {
    trajectory: Trajectory,
    largest_turn: f64,
    guarded: u32,
}

fn fly(mut simulation: Simulation, flex: Option<&FlexModel>) -> Flown {
    let mut samples = vec![*simulation.state()];
    let mut largest_turn: f64 = 0.0;
    let mut ending = None;
    for _ in 0..(MAX_FLIGHT_TIME / PHYSICS_DT).round() as usize {
        ending = simulation.advance();
        samples.push(*simulation.state());
        if let (Some(flex), Some(shape)) = (flex, simulation.shape()) {
            largest_turn = flex.part_turns(shape).iter().map(|t| t.length()).fold(largest_turn, f64::max);
        }
        if ending.is_some() {
            break;
        }
    }
    let trajectory = Trajectory { sample_interval: PHYSICS_DT, samples, ending, strains: Vec::new() };
    Flown { trajectory, largest_turn, guarded: simulation.energy_guard().strips.steps }
}

fn stiff(model: &FlightModel, throw: ThrowParams) -> Flown {
    fly(Simulation::new(model.clone(), throw, Environment::default(), AeroParams::default()).unwrap(), None)
}

fn flexible(flex: &Arc<FlexModel>, throw: ThrowParams) -> Flown {
    let simulation = Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
    fly(simulation, Some(flex))
}

fn distance(flown: &Flown) -> f64 {
    match flown.trajectory.ending {
        Some(Ending::Landed(landing)) => landing.distance,
        Some(Ending::FoldedUp(fold_up)) => fold_up.position.x,
        None => panic!("the flight did not end"),
    }
}

/// D46, "Checks": paper so stiff that no mode lies below the cap flies as
/// the stiff plane, through the same code, bit for bit.
#[test]
fn a_plane_without_shape_coordinates_flies_as_the_stiff_plane_bit_for_bit() {
    let plane = dart();
    let flex = flex(&plane, stiffer(1e4));
    assert_eq!(flex.coordinates(), 0);
    let model = flex.structure().model().clone();
    let throw = throw(10.0, 3.0);
    let mut bent = Simulation::flexible(flex, throw, Environment::default(), AeroParams::default()).unwrap();
    assert!(bent.shape().is_none());
    let stiff = stiff(&model, throw);
    let mut steps = 0;
    while bent.advance().is_none() {
        steps += 1;
        assert_eq!(bent.state(), &stiff.trajectory.samples[steps], "after {steps} steps");
    }
    assert_eq!(bent.ending(), stiff.trajectory.ending);
}

/// D46, "Checks": paper 25 times as stiff as copy paper throws the dart at
/// 10 m/s within 1 % of the stiff dart's distance.
#[test]
fn paper_twenty_five_times_stiffer_flies_as_far_as_the_stiff_plane() {
    let plane = dart();
    let flex = flex(&plane, stiffer(25.0));
    assert!(flex.coordinates() > 0);
    let model = flex.structure().model().clone();
    let (stiff, bent) = (stiff(&model, throw(10.0, 0.0)), flexible(&flex, throw(10.0, 0.0)));
    let (a, b) = (distance(&stiff), distance(&bent));
    println!("stiff {a:.3} m, 25 times stiffer paper {b:.3} m, largest turn {:.2}°", bent.largest_turn.to_degrees());
    assert!((b / a - 1.0).abs() < 0.01);
}

/// D46, "Checks": counting the energy of the shape, the guard on the power
/// of the air loads acts on the flexible dart no more often than on the
/// stiff one, at the throws of the corpus.
#[test]
fn the_energy_guard_acts_no_more_often_on_the_flexible_dart() {
    let plane = dart();
    let flex = flex(&plane, StiffnessParams::default());
    let model = flex.structure().model().clone();
    for speed in [5.0, 10.0, 15.0] {
        for sloppy in [0.0, 3.0] {
            let (stiff, bent) = (stiff(&model, throw(speed, sloppy)), flexible(&flex, throw(speed, sloppy)));
            println!(
                "{speed} m/s, {sloppy}° off: guard acted in {} stiff, {} flexible steps",
                stiff.guarded, bent.guarded
            );
            assert!(bent.guarded <= stiff.guarded);
        }
    }
}

/// D49: a part that turns beyond the fold limit for longer than
/// `FOLD_TIME` ends the flight. `the_basic`, which its instructions ask to
/// toss gently, folds up when thrown at 15 m/s; the stiffness check of step
/// 1 folds it from 13.5 m/s (D21). The classic dart thrown at 30 m/s turns
/// its wings by 29° and lands: since D60 and D61 no throw of it folds up.
#[test]
fn the_basic_thrown_at_fifteen_metres_per_second_folds_up() {
    let plane = preset("the_basic");
    let basic = flex(&plane, StiffnessParams::default());
    let flown = flexible(&basic, throw(15.0, 0.0));
    let Some(Ending::FoldedUp(fold_up)) = flown.trajectory.ending else {
        panic!("it ended as {:?}", flown.trajectory.ending);
    };
    println!("{fold_up:?}");
    assert!(fold_up.time >= paper_flight::FOLD_TIME);
    assert!(flown.largest_turn > paper_flight::flex::FOLD_LIMIT.radians());
    let dart = flexible(&flex(&dart(), StiffnessParams::default()), throw(30.0, 0.0));
    println!("dart at 30 m/s: {:?}, largest turn {:.1}°", dart.trajectory.ending, dart.largest_turn.to_degrees());
    assert!(matches!(dart.trajectory.ending, Some(Ending::Landed(_))));
}

/// D61: the hand lets go of a plane whose paper the air has already bent,
/// so the flight starts in the shape that balances the air load of the
/// release, at rest, and the wings do not swing past it. The dart thrown at
/// 20 m/s with its nose 5° above the path carries the largest load at the
/// release; its wings then turn back as it falls. Released in its stiff
/// shape instead, they sprang up and overshot to 28° while the balance with
/// the load of the moment lay near 13°.
#[test]
fn the_wings_start_bent_and_do_not_swing_past_their_bend_at_release() {
    let plane = dart();
    let flex = flex(&plane, StiffnessParams::default());
    let throw = throw(20.0, 0.0);
    let mut simulation =
        Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
    let largest = |simulation: &Simulation| {
        flex.part_turns(simulation.shape().expect("a flexible flight")).iter().map(|t| t.length()).fold(0.0, f64::max)
    };
    let at_release = largest(&simulation);
    let mut most: f64 = at_release;
    while simulation.time() < 0.3 && simulation.advance().is_none() {
        most = most.max(largest(&simulation));
    }
    println!(
        "largest part turn at release {:.1}°, in the first 0.3 s {:.1}°",
        at_release.to_degrees(),
        most.to_degrees()
    );
    assert!(at_release > 0.1);
    assert!(most < 1.05 * at_release);
}

/// `step` keeps its meaning on a flexible flight: the landing, once there
/// is one.
#[test]
fn step_returns_the_landing_of_a_flexible_flight() {
    let plane = dart();
    let flex = flex(&plane, StiffnessParams::default());
    let mut simulation =
        Simulation::flexible(flex, throw(5.0, 0.0), Environment::default(), AeroParams::default()).unwrap();
    let landing = loop {
        if let Some(landing) = simulation.step() {
            break landing;
        }
        assert!(simulation.time() < MAX_FLIGHT_TIME);
    };
    assert_eq!(simulation.ending(), Some(Ending::Landed(landing)));
    assert!(landing.distance > 1.0);
    assert!(simulation.shape().is_some() && simulation.watched_shape().is_none());
}

fn the_basic() -> PlaneGeometry {
    preset("the_basic")
}

fn watched(flex: &Arc<FlexModel>, throw: ThrowParams) -> Simulation {
    Simulation::stiff_watched(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap()
}

/// D68: a stiff flight whose bending is watched flies the rigid body of
/// `Simulation::new` bit for bit, step by step, and ends as it does unless
/// a part folds up first. The dart at 10 m/s lands; `the_basic` at 15 m/s
/// folds up on the way, by the rule of the flexible flight (D49), after a
/// part has turned beyond the limit for `FOLD_TIME`. The watched shape is
/// the one the rule reads: at the fold-up a part of it has turned beyond the
/// limit (W5, weakness 24).
#[test]
fn a_watched_stiff_flight_flies_as_the_stiff_flight_bit_for_bit() {
    for (plane, speed, folds) in [(dart(), 10.0, false), (the_basic(), 15.0, true)] {
        let flex = flex(&plane, StiffnessParams::default());
        let model = flex.structure().model().clone();
        let stiff = stiff(&model, throw(speed, 3.0));
        let mut watched = watched(&flex, throw(speed, 3.0));
        assert!(watched.shape().is_none(), "a watched flight draws the stiff plane");
        assert!(watched.watched_shape().is_some());
        assert_eq!(watched.release_shape(), Some(ReleaseShape::Balanced));
        let mut steps = 0;
        let ending = loop {
            let ending = watched.advance();
            steps += 1;
            assert_eq!(watched.state(), &stiff.trajectory.samples[steps], "after {steps} steps");
            if let Some(ending) = ending {
                break ending;
            }
        };
        println!("{speed} m/s: {ending:?}, strains {:?}", watched.strains());
        match ending {
            Ending::FoldedUp(fold_up) => {
                assert!(folds);
                let shape = watched.watched_shape().expect("a watched flight has a watched shape");
                let turn = flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max);
                assert!(turn > FOLD_LIMIT.radians(), "{:.1}°", turn.to_degrees());
                assert!(fold_up.time < stiff.trajectory.ending.expect("an ending").time());
                let first = watched.strains().first().expect("a part turned beyond the limit first");
                assert!(first.time <= fold_up.time - FOLD_TIME + PHYSICS_DT / 2.0);
            }
            Ending::Landed(_) => {
                assert!(!folds);
                assert_eq!(Some(ending), stiff.trajectory.ending);
                assert_eq!(watched.energy_guard().strips.steps, stiff.guarded);
            }
        }
    }
}

/// D61: a failed search for the balance at the release is a typed result,
/// not a shape of zeros the caller has to recognise. `the_basic` at 30 m/s,
/// 3° off, is the one throw of the presets where it fails; the dart at the
/// same throw settles.
#[test]
fn the_release_shape_says_whether_the_balance_settled() {
    let release = |plane: &PlaneGeometry| {
        let flex = flex(plane, StiffnessParams::default());
        Simulation::flexible(flex, throw(30.0, 3.0), Environment::default(), AeroParams::default())
            .unwrap()
            .release_shape()
    };
    assert_eq!(release(&the_basic()), Some(ReleaseShape::Unsettled));
    assert_eq!(release(&dart()), Some(ReleaseShape::Balanced));
    let model = FlightModel::new(&dart()).unwrap();
    let stiff = Simulation::new(model, throw(30.0, 3.0), Environment::default(), AeroParams::default()).unwrap();
    assert_eq!(stiff.release_shape(), None);
    assert!(stiff.shape().is_none() && stiff.watched_shape().is_none());
}

/// The corners of the bent panels, world frame, of a flexible flight in
/// `state` with `shape`, and those of the stiff plane.
fn corners(flex: &FlexModel, state: &RigidState, shape: &paper_flight::flex::Shape) -> [Vec<DVec3>; 2] {
    let centre = flex.structure().model().center_of_mass();
    let world = |plane: &PlaneGeometry| -> Vec<DVec3> {
        plane.panels().iter().flat_map(|p| p.outline().iter().map(|&c| state.to_world(c - centre))).collect()
    };
    [world(&flex.bent(shape)), world(&flex.bent(&flex.at_rest()))]
}

/// FX4: a flexible flight lands when a corner of the bent plane, not of
/// the stiff one, reaches the floor. The dart thrown hard at the floor,
/// banked 60°, comes down where the bending has moved the corners: no bent
/// corner lies below the floor before the landing step, and one does after
/// it, while no stiff corner has reached the floor yet. With the stiff
/// corners, as before FX4, the flight went on through the landing step.
#[test]
fn a_flexible_flight_lands_with_the_corners_of_the_bent_plane() {
    let plane = dart();
    let flex = flex(&plane, StiffnessParams::default());
    let throw = ThrowParams {
        bank: Angle::from_degrees(60.0),
        elevation: Angle::from_degrees(-20.0),
        release_height: 0.6,
        ..throw(20.0, 0.0)
    };
    let mut simulation =
        Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
    let lowest = |points: &[DVec3]| points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let mut stiff_reached = None;
    let landing = loop {
        let ending = simulation.advance();
        let [bent, stiff] = corners(&flex, simulation.state(), simulation.shape().expect("a flexible flight"));
        if lowest(&stiff) <= 0.0 && stiff_reached.is_none() {
            stiff_reached = Some(simulation.time());
        }
        match ending {
            Some(Ending::Landed(landing)) => {
                assert!(lowest(&bent) <= 0.0, "a bent corner reached the floor");
                break landing;
            }
            Some(other) => panic!("ended as {other:?}"),
            None => assert!(lowest(&bent) > 0.0, "no bent corner below the floor at {:.4} s", simulation.time()),
        }
    };
    println!("landed at {:.4} s; a stiff corner reached the floor at {stiff_reached:?}", landing.time);
    assert_eq!(stiff_reached, None);
    assert!(landing.point.y.abs() < 1e-9);
}

/// D46, "Checks": the flexible dart costs at most 0.2 s of computing per
/// second of flight on top of the stiff one, on one thread, native. Timing:
/// run in release.
#[test]
#[ignore = "timing; run with --release"]
fn the_flexible_flight_costs_at_most_a_fifth_of_its_flight_time() {
    let plane = dart();
    let flex = flex(&plane, StiffnessParams::default());
    let model = flex.structure().model().clone();
    let mut costs = Vec::new();
    for speed in [5.0, 10.0, 15.0, 20.0] {
        let started = Instant::now();
        let stiff = stiff(&model, throw(speed, 0.0));
        let stiff_cost = started.elapsed().as_secs_f64();
        let started = Instant::now();
        let bent = flexible(&flex, throw(speed, 0.0));
        let bent_cost = started.elapsed().as_secs_f64();
        let seconds = |f: &Flown| (f.trajectory.samples.len() - 1) as f64 * PHYSICS_DT;
        let extra = bent_cost / seconds(&bent) - stiff_cost / seconds(&stiff);
        println!(
            "{speed} m/s: stiff {:.4} s per flight second, flexible {:.4}, extra {extra:.4}",
            stiff_cost / seconds(&stiff),
            bent_cost / seconds(&bent)
        );
        costs.push(extra);
    }
    assert!(costs.iter().all(|&c| c <= 0.2));
}

/// The table of the presets for the design page: stiff against flexible
/// (loose layers), thrown as the corpus throws them and hard.
#[test]
#[ignore = "prints the table of the presets"]
fn table_of_the_presets() {
    let handling_params = AeroParams::default();
    println!("preset | throw | stiff: distance, time, class | flexible: distance, time, class, largest turn, ending");
    for preset in presets() {
        let flex = flex(&preset.geometry, StiffnessParams::default());
        let model = flex.structure().model().clone();
        let handling = model.handling(&Environment::default(), &handling_params);
        let class =
            |f: &Flown| FlightReport::new(&f.trajectory, &handling, &handling_params).map(|r| format!("{:?}", r.class));
        let time = |f: &Flown| (f.trajectory.samples.len() - 1) as f64 * PHYSICS_DT;
        // The hard throw is clean, at 20 m/s; every throw has the nose 5°
        // above the path, as the corpus throws.
        let throws = [5.0, 10.0, 15.0].into_iter().flat_map(|speed| [(speed, 0.0), (speed, 3.0)]).chain([(20.0, 0.0)]);
        for (speed, sloppy) in throws {
            let throw = throw(speed, sloppy);
            let (a, b) = (stiff(&model, throw), flexible(&flex, throw));
            let folded = matches!(b.trajectory.ending, Some(Ending::FoldedUp(_)));
            println!(
                "{} | {speed} m/s {} | {:.1} m, {:.2} s, {:?} | {:.1} m, {:.2} s, {:?}, {:.1}°, {}",
                preset.name,
                if sloppy > 0.0 { "sloppy" } else { "clean" },
                distance(&a),
                time(&a),
                class(&a),
                distance(&b),
                time(&b),
                class(&b),
                b.largest_turn.to_degrees(),
                if folded { "folds up" } else { "lands" },
            );
        }
    }
}

/// The table of D68: how each preset's throws end under the step-1 check
/// of D21 (`CheckedFlight`, what the app flies today), as a watched stiff
/// flight and as a flexible flight, the last two by the fold rule of D49.
#[test]
#[ignore = "prints the table of D68"]
fn table_of_folding_up() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let ended = |ending: Option<Ending>| match ending {
        Some(Ending::FoldedUp(f)) => format!("folds at {:.2} s", f.time),
        Some(Ending::Landed(l)) => format!("lands at {:.1} m", l.distance),
        None => "in the air".to_string(),
    };
    let to_end = |mut simulation: Simulation| {
        while simulation.advance().is_none() && simulation.time() < MAX_FLIGHT_TIME {}
        simulation.ending()
    };
    println!("preset | throw | step-1 check (D21) | watched stiff (D68) | flexible");
    for preset in presets() {
        let flex = flex(&preset.geometry, StiffnessParams::default());
        let structure = Arc::new(flex.structure().clone());
        for speed in [10.0, 15.0, 20.0, 25.0, 30.0] {
            for sloppy in [0.0, 3.0] {
                let throw = throw(speed, sloppy);
                let mut checked = CheckedFlight::new(structure.clone(), throw, environment, params).unwrap();
                while checked.step().is_none() && checked.simulation().time() < MAX_FLIGHT_TIME {}
                let watched = to_end(Simulation::stiff_watched(flex.clone(), throw, environment, params).unwrap());
                let flown = to_end(Simulation::flexible(flex.clone(), throw, environment, params).unwrap());
                println!(
                    "{} | {speed} m/s {} | {} | {} | {}",
                    preset.name,
                    if sloppy > 0.0 { "3° off" } else { "clean" },
                    ended(checked.ending()),
                    ended(watched),
                    ended(flown)
                );
            }
        }
    }
}

/// FX4, review R11 "would mislead him", point 4: turned normals make the
/// roll per sideslip of a turned-up wing 13 % to 21 % too large (D48). How
/// far a sloppy throw goes sideways, stiff and flexible: the bending's share
/// of the difference bounds what that error can move.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn how_far_a_sloppy_throw_goes_sideways() {
    for name in ["classic_dart", "heavy_nosed", "suzanne", "the_stable"] {
        let plane = preset(name);
        let flex = flex(&plane, StiffnessParams::default());
        let model = flex.structure().model().clone();
        for speed in [5.0, 10.0, 15.0] {
            let throw = throw(speed, 3.0);
            let (a, b) = (stiff(&model, throw), flexible(&flex, throw));
            let sideways = |f: &Flown| f.trajectory.ending.expect("an ending").point().z;
            println!(
                "{name} {speed} m/s 3° off: sideways stiff {:+.2} m, flexible {:+.2} m, largest turn {:.1}°",
                sideways(&a),
                sideways(&b),
                b.largest_turn.to_degrees()
            );
        }
    }
}
