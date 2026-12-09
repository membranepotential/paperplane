//! The force model on shapes it was not written for: hand-built planes and
//! random ones. Nothing may become infinite, energy may not appear from
//! nowhere, and symmetric planes must fly symmetrically.
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

mod common;

use std::time::Instant;

use common::{
    Part, canard, corpus_planes, dart_with, dart_with_open_keel, energy, glider_with, high_throw, lopsided, open_air,
    part, plane, plane_with_tail, start,
};
use paper_flight::{AeroParams, FlightModel, PHYSICS_DT, Simulation, ThrowParams, simulate};
use paper_fold::PlaneGeometry;
use paper_fold::fixtures::{dart, weighted_plate};
use paper_geom::{Angle, DVec3};
use proptest::prelude::*;

/// A rise of the energy in one step below this fraction of the kinetic energy
/// at release counts as rounding. The energy contains the height of 500 m.
const ENERGY_NOISE: f64 = 1e-9;

/// Bounds for random planes and random throws, as fractions of the kinetic
/// energy at release: the largest rise of the energy in one step, and the
/// largest amount by which the energy may exceed its value at release. Every
/// air load takes energy out or does no work (see the doc, "Added mass"), so
/// only the error of the time step can raise the energy.
const RANDOM_STEP_RISE: f64 = ENERGY_NOISE;
const RANDOM_GAIN: f64 = ENERGY_NOISE;

fn symmetric_planes() -> Vec<(&'static str, PlaneGeometry)> {
    vec![
        ("dart", dart()),
        ("weighted plate", weighted_plate(6)),
        ("delta dart with keel", dart_with(0.0, false)),
        ("delta dart with dihedral and fins", dart_with(5.0, true)),
        ("glider with winglets", glider_with(0.0, true)),
        ("flying wing with dihedral", glider_with(8.0, false)),
        ("canard", canard()),
        ("plane with a tail", plane_with_tail(0.0)),
        ("keel open by 20°", dart_with_open_keel(20.0)),
        ("keel open by half a degree", dart_with_open_keel(0.5)),
    ]
}

fn all_planes() -> Vec<(&'static str, PlaneGeometry)> {
    let mut planes = symmetric_planes();
    planes.push(("lopsided dart", lopsided()));
    planes
}

/// Flies for `time` seconds. Returns the largest rise of the energy in one
/// step and the largest amount by which the energy exceeded its value at
/// release, both as fractions of the kinetic energy at release, or `None` if
/// a number of the state stopped being finite.
fn largest_energy_rise(mut simulation: Simulation, time: f64) -> Option<(f64, f64)> {
    let environment = open_air();
    let model = simulation.model().clone();
    let initial = energy(&model, &environment, simulation.state());
    // The kinetic energy at release, or that of a fall through one chord if
    // the plane is released almost at rest.
    let potential = model.mass() * environment.gravity * simulation.state().position.y;
    let scale = (initial - potential).max(model.mass() * environment.gravity * 0.05);
    let mut previous = initial;
    let (mut largest, mut gain) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for _ in 0..(time / PHYSICS_DT).round() as usize {
        simulation.step();
        let state = simulation.state();
        let numbers = [state.position, state.velocity, state.angular_velocity];
        if !numbers.iter().all(|v| v.is_finite()) || !state.orientation.is_finite() {
            return None;
        }
        let now = energy(&model, &environment, state);
        largest = largest.max((now - previous) / scale);
        gain = gain.max((now - initial) / scale);
        previous = now;
    }
    Some((largest, gain))
}

fn wild_throws() -> Vec<ThrowParams> {
    vec![
        high_throw(5.0, 5.0, 0.0, 0.0),
        high_throw(15.0, 2.0, 3.0, 10.0),
        ThrowParams { spin: DVec3::new(5.0, -8.0, 12.0), ..high_throw(3.0, 40.0, 20.0, 60.0) },
        // Tail first, and flat with a spin.
        high_throw(8.0, 175.0, -5.0, 0.0),
        ThrowParams { spin: DVec3::new(0.0, 30.0, 40.0), ..high_throw(0.5, 90.0, 0.0, 0.0) },
    ]
}

#[test]
fn every_test_plane_flies_with_finite_numbers_and_without_gaining_energy() {
    for (name, plane) in all_planes() {
        let rises: Vec<f64> = wild_throws()
            .into_iter()
            .map(|throw| largest_energy_rise(start(&plane, throw), 2.0).expect("every number stays finite").0)
            .collect();
        let shown: Vec<String> = rises.iter().map(|rise| format!("{rise:.1e}")).collect();
        eprintln!("{name}: largest rise of the energy in one step, per throw: {}", shown.join(", "));
        assert!(rises.iter().all(|&rise| rise < ENERGY_NOISE), "{name} gains energy");
    }
}

#[test]
fn a_mirror_symmetric_plane_feels_no_side_force_in_symmetric_flow() {
    for (name, plane) in symmetric_planes() {
        let mut worst: f64 = 0.0;
        for pitch in [-170.0, -60.0, -8.0, 0.0, 3.0, 12.0, 25.0, 50.0, 90.0, 135.0] {
            let throw = ThrowParams { spin: DVec3::Z * 4.0, ..high_throw(6.0, pitch, 0.0, 0.0) };
            let loads = start(&plane, throw).surface_loads();
            let force: DVec3 = loads.iter().map(|load| load.force).sum();
            let torque: DVec3 = loads.iter().map(|load| load.torque).sum();
            assert!(force.is_finite() && torque.is_finite());
            let size = force.length().max(1e-6);
            // Torques compared over the length of the plane, about 0.2 m.
            worst = worst.max(force.z.abs() / size).max(torque.x.abs().max(torque.y.abs()) / (0.2 * size));
        }
        eprintln!("{name}: largest side force or roll and yaw torque, as a fraction of the air force: {worst:.1e}");
        assert!(worst < 1e-9, "{name}");
    }
}

#[test]
fn the_air_force_changes_continuously_with_the_direction_of_the_flow() {
    for (name, plane) in all_planes() {
        let model = FlightModel::new(&plane).unwrap();
        let force = |pitch: f64, yaw: f64| {
            let throw = ThrowParams { spin: DVec3::new(1.0, -2.0, 3.0), ..high_throw(6.0, pitch, yaw, 0.0) };
            let simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default()).unwrap();
            simulation.surface_loads().iter().map(|load| load.force).sum::<DVec3>()
        };
        // Once around in pitch and once around in yaw, in steps of 0.1°.
        let around = |along: &dyn Fn(f64) -> DVec3| {
            let forces: Vec<DVec3> = (0..=3600).map(|i| along(i as f64 * 0.1)).collect();
            let largest = forces.iter().map(|f| f.length()).fold(0.0, f64::max);
            forces.windows(2).map(|pair| (pair[1] - pair[0]).length()).fold(0.0, f64::max) / largest
        };
        let (in_pitch, in_yaw) = (around(&|angle| force(angle, 7.0)), around(&|angle| force(4.0, angle)));
        eprintln!("{name}: largest change over 0.1°, as a fraction of the largest force: {in_pitch:.3}, {in_yaw:.3}");
        assert!(in_pitch < 0.05 && in_yaw < 0.05, "{name}");
    }
}

#[test]
fn the_dart_flies_much_faster_than_real_time() {
    let model = FlightModel::new(&dart()).unwrap();
    let throw = ThrowParams { speed: 35.0, elevation: Angle::from_degrees(10.0), ..high_throw(35.0, 5.0, 0.0, 0.0) };
    let flight_time = 5.0;
    // The best of five runs: other work on the machine can only slow a run
    // down.
    let ratio = (0..5)
        .map(|_| {
            let started = Instant::now();
            let trajectory = simulate(model.clone(), throw, open_air(), AeroParams::default(), flight_time).unwrap();
            assert_eq!(trajectory.samples.len() - 1, (flight_time / PHYSICS_DT).round() as usize);
            flight_time / started.elapsed().as_secs_f64()
        })
        .fold(0.0, f64::max);
    eprintln!("dart, {flight_time} s of flight: {ratio:.0} times faster than real time");
    // The target of 40 holds for an optimised build on one core of a desktop
    // machine. A debug build is checked against a loose bound only, so that
    // the test does not depend on the machine.
    let required = if cfg!(debug_assertions) { 0.5 } else { 40.0 };
    assert!(ratio > required);
}

/// A rectangle of the given size whose first edge lies on the `x` axis and
/// which is turned about that edge by `tilt` degrees out of the plane `y = 0`,
/// then moved by `offset`.
fn tilted_rectangle(length: f64, width: f64, tilt: f64, offset: [f64; 3], layers: u32) -> Part {
    let (sin, cos) = tilt.to_radians().sin_cos();
    let at = |x: f64, w: f64| [offset[0] + x, offset[1] + w * sin, offset[2] + w * cos];
    part(&[at(0.0, 0.0), at(0.0, width), at(length, width), at(length, 0.0)], layers)
}

prop_compose! {
    /// A wing, a second surface hinged to it at any angle, and a third one
    /// that lies close to the wing without touching it.
    fn random_plane()(
        length in 0.03..0.3f64,
        width in 0.005..0.15f64,
        hinge_tilt in -179.0..179.0f64,
        hinge_width in 0.001..0.1f64,
        gap in 0.0002..0.02f64,
        shift in -0.1..0.1f64,
        near_width in 0.002..0.1f64,
        near_tilt in -10.0..10.0f64,
        layers in 1u32..4,
    ) -> PlaneGeometry {
        plane(&[
            tilted_rectangle(length, width, 0.0, [0.0, 0.0, 0.0], 1),
            tilted_rectangle(length, hinge_width, hinge_tilt, [0.0, 0.0, 0.0], layers),
            tilted_rectangle(length * 0.7, near_width, near_tilt, [shift, gap, 0.3 * width], 1),
        ])
    }
}

prop_compose! {
    fn random_throw()(
        speed in 0.0..30.0f64,
        pitch in -180.0..180.0f64,
        yaw in -180.0..180.0f64,
        bank in -180.0..180.0f64,
        spin in prop::array::uniform3(-40.0..40.0f64),
    ) -> ThrowParams {
        ThrowParams { spin: DVec3::from_array(spin), ..high_throw(speed, pitch, yaw, bank) }
    }
}

/// The flight models of the corpus planes, built once.
fn corpus_models() -> &'static [(String, FlightModel)] {
    static MODELS: std::sync::OnceLock<Vec<(String, FlightModel)>> = std::sync::OnceLock::new();
    MODELS.get_or_init(|| {
        let planes = corpus_planes();
        assert!(planes.len() >= 30, "only {} corpus planes fold and shape", planes.len());
        planes
            .into_iter()
            .map(|plane| {
                let model = FlightModel::new(&plane.geometry).unwrap_or_else(|error| panic!("{}: {error}", plane.name));
                (plane.name, model)
            })
            .collect()
    })
}

#[test]
fn a_folded_sheet_that_spins_about_its_normal_gains_no_energy() {
    // An A4 sheet folded along its diagonal and opened by 10°, thrown tail
    // first with a fast spin about its normal. With this throw it gained
    // 2.8 % of its kinetic energy within 30 ms, before the power of the
    // attached loads was limited (see the doc, "The blend").
    let (_, model) = corpus_models()
        .iter()
        .find(|(name, _)| name == "half_diagonal_opened_slightly")
        .expect("the corpus holds the sheet folded along its diagonal");
    let throw =
        ThrowParams { spin: DVec3::new(-5.9478, 31.4837, -6.1124), ..high_throw(3.95, -0.2322, -172.759, -54.2398) };
    let simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default()).unwrap();
    let (rise, gain) = largest_energy_rise(simulation, 3.0).expect("every number stays finite");
    eprintln!(
        "sheet folded along its diagonal: largest rise in one step {rise:.1e}, above the release value {gain:.1e}"
    );
    assert!(rise < ENERGY_NOISE && gain < ENERGY_NOISE);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn random_planes_fly_with_finite_numbers_and_gain_no_energy_to_speak_of(
        plane in random_plane(),
        throw in random_throw(),
    ) {
        let energy = largest_energy_rise(start(&plane, throw), 0.3);
        prop_assert!(energy.is_some(), "a number stopped being finite");
        let (rise, gain) = energy.unwrap();
        prop_assert!(rise < RANDOM_STEP_RISE, "the energy rose by {rise:.1e} of the kinetic energy in one step");
        prop_assert!(gain < RANDOM_GAIN, "the energy exceeded its value at release by {gain:.1e}");
    }

    #[test]
    fn folded_planes_fly_with_finite_numbers_and_gain_no_energy_to_speak_of(
        index in 0..corpus_models().len(),
        throw in random_throw(),
    ) {
        let (name, model) = &corpus_models()[index];
        let simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default()).unwrap();
        let energy = largest_energy_rise(simulation, 0.3);
        prop_assert!(energy.is_some(), "{}: a number stopped being finite", name);
        let (rise, gain) = energy.unwrap();
        prop_assert!(rise < RANDOM_STEP_RISE, "{}: the energy rose by {rise:.1e} of the kinetic energy in one step", name);
        prop_assert!(gain < RANDOM_GAIN, "{}: the energy exceeded its value at release by {gain:.1e}", name);
    }
}
