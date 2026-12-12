//! The force model on shapes it was not written for: hand-built planes and
//! random ones. Nothing may become infinite, energy may not appear from
//! nowhere, and symmetric planes must fly symmetrically.
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

mod common;

use std::time::Instant;

use common::{
    Part, canard, corpus_planes, dart_with, dart_with_open_keel, energy, glider_with, high_throw, lopsided, mirrored,
    open_air, part, plane, plane_with_tail, power_of_the_turning_air, start,
};
use paper_flight::{AeroParams, FlightModel, PHYSICS_DT, Simulation, ThrowParams, simulate};
use paper_fold::PlaneGeometry;
use paper_fold::fixtures::{dart, weighted_plate};
use paper_geom::{Angle, DQuat, DVec3};
use proptest::prelude::*;

/// A rise of the energy in one step below this fraction of the kinetic energy
/// at release counts as rounding. The energy contains the height of 500 m.
const ENERGY_NOISE: f64 = 1e-9;

/// Bounds for random planes and random throws, as fractions of the kinetic
/// energy at release: the largest rise of the energy in one step less the
/// work of the force of D103 in that step, and the largest amount by which
/// the energy itself may exceed its value at release. Every air load takes
/// energy out or does no work (see the doc, "Added mass"); that force is the
/// one term that can put energy in, so a single step may gain by its work,
/// but over a flight the energy never rises above its value at release.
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
        ("dart as the fold engine makes it", dart_as_folded()),
    ]
}

/// A delta dart with what the fold engine adds to the hand-built ones: the
/// wing halves are raised by 8° and lie 1 mm apart, as the keel between them
/// is thick; three layers of ballast lie 0.3 mm above the front of each
/// half, so that the surface of the wing lies between its layers; and the
/// rear 4 cm of each half are bent up by 6°.
fn dart_as_folded() -> PlaneGeometry {
    let (dihedral, bend) = (8f64.to_radians(), 6f64.to_radians());
    let along = DVec3::new(0.0, dihedral.sin(), dihedral.cos());
    let up = DVec3::new(0.0, dihedral.cos(), -dihedral.sin());
    // A point of the right half: `x` from the tail, `w` from the root.
    let at = |x: f64, w: f64| DVec3::new(x, 0.0, 0.0005) + along * w;
    // The leading edge runs from the nose to the tip at the tail.
    let edge = |x: f64| 0.08 * (1.0 - x / 0.28);
    let bent = |x: f64, w: f64| at(0.04, w) + (DVec3::X * bend.cos() - up * bend.sin()) * (x - 0.04);
    let of = |corners: &[DVec3], layers: u32| Part { corners: corners.to_vec(), layers };
    let wing = of(&[at(0.28, 0.0), at(0.04, 0.0), at(0.04, edge(0.04))], 1);
    let ballast = of(&[at(0.28, 0.0), at(0.14, 0.0), at(0.14, edge(0.14))].map(|corner| corner + up * 0.0003), 3);
    let elevator = of(&[bent(0.04, 0.0), bent(0.0, 0.0), bent(0.0, edge(0.0)), bent(0.04, edge(0.04))], 1);
    let keel = part(&[[0.28, 0.0, 0.0], [0.22, -0.025, 0.0], [0.0, -0.025, 0.0], [0.0, 0.0, 0.0]], 2);
    let halves = [wing, ballast, elevator].into_iter().flat_map(|half| [mirrored(&half), half]);
    plane(&halves.chain([keel]).collect::<Vec<Part>>())
}

fn all_planes() -> Vec<(&'static str, PlaneGeometry)> {
    let mut planes = symmetric_planes();
    planes.push(("lopsided dart", lopsided()));
    planes
}

/// How the energy of a flight rose, as fractions of the kinetic energy at
/// release.
struct EnergyRise {
    /// The largest rise in one step, less the work of the force of D103 in
    /// that step: what the time step and the other air loads added.
    step: f64,
    /// The largest rise of the energy itself in one step.
    raw_step: f64,
    /// The largest amount by which the energy itself exceeded its value at
    /// release.
    gain: f64,
}

/// Flies for `time` seconds. `None` if a number of the state stopped being
/// finite. The work of the force of D103 over a step is the mean of its
/// power at both ends times the step.
fn largest_energy_rise(mut simulation: Simulation, time: f64) -> Option<EnergyRise> {
    let environment = open_air();
    let model = simulation.model().clone();
    let initial = energy(&model, &environment, simulation.state());
    // The kinetic energy at release, or that of a fall through one chord if
    // the plane is released almost at rest.
    let potential = model.mass() * environment.gravity * simulation.state().position.y;
    let scale = (initial - potential).max(model.mass() * environment.gravity * 0.05);
    let mut previous = initial;
    let mut previous_power = power_of_the_turning_air(&model, &environment, simulation.state());
    let mut rise = EnergyRise { step: f64::NEG_INFINITY, raw_step: f64::NEG_INFINITY, gain: f64::NEG_INFINITY };
    for _ in 0..(time / PHYSICS_DT).round() as usize {
        simulation.step();
        let state = simulation.state();
        let numbers = [state.position, state.velocity, state.angular_velocity];
        if !numbers.iter().all(|v| v.is_finite()) || !state.orientation.is_finite() {
            return None;
        }
        let now = energy(&model, &environment, state);
        let power = power_of_the_turning_air(&model, &environment, state);
        let step_work = 0.5 * (previous_power + power) * PHYSICS_DT;
        rise = EnergyRise {
            step: rise.step.max((now - previous - step_work) / scale),
            raw_step: rise.raw_step.max((now - previous) / scale),
            gain: rise.gain.max((now - initial) / scale),
        };
        (previous, previous_power) = (now, power);
    }
    Some(rise)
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
        let rises: Vec<EnergyRise> = wild_throws()
            .into_iter()
            .map(|throw| largest_energy_rise(start(&plane, throw), 2.0).expect("every number stays finite"))
            .collect();
        let shown: Vec<String> = rises
            .iter()
            .map(|rise| format!("{:.1e} / {:.1e} / {:+.1e}", rise.step, rise.raw_step, rise.gain))
            .collect();
        eprintln!(
            "{name}, per throw: largest rise in one step less the work of the turning air / the same with it / \
             largest energy above its release value: {}",
            shown.join(", ")
        );
        assert!(rises.iter().all(|rise| rise.step < ENERGY_NOISE && rise.gain < ENERGY_NOISE), "{name} gains energy");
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

/// A second of flight may cost at most this many strip loads
/// ([`FlightModel::strips_per_load`]).
///
/// The count stands in for the time, which a test cannot measure without
/// depending on what else the machine does. Measured 2026-12-10 on one core
/// of a desktop machine with an optimised build (the ignored test below):
/// the dart costs 520 000 strip loads per second of flight and flies 46
/// times faster than real time, which is 42 ns per strip load. The planes
/// of the corpus cost 208 000 (a sheet folded like an accordion) to 912 000
/// (`front_four`), or 1 208 000 for `dart_elevators_unequal`: since D55 a
/// joint that turns, or a surface that is tilted, by 20° to 40° adds a
/// lattice to the mean, and one elevator of that plane is bent up 30°.
/// 1.25 million strip loads take 53 ms at that rate, so the bound keeps
/// every plane more than 18 times faster than real time there.
const STRIP_LOADS_PER_SECOND: f64 = 1.25e6;

#[test]
fn a_second_of_flight_costs_a_bounded_number_of_strip_loads() {
    let per_second = |plane: &PlaneGeometry| {
        let model = FlightModel::new(plane).expect("the plane flies");
        4.0 * model.strips_per_load() as f64 / PHYSICS_DT
    };
    let dart = per_second(&dart());
    eprintln!("dart: {dart:.0} strip loads per second of flight");
    assert!(dart > 0.0 && dart <= STRIP_LOADS_PER_SECOND, "{dart}");
    for plane in corpus_planes() {
        let cost = per_second(&plane.geometry);
        eprintln!("{}: {cost:.0} strip loads per second of flight", plane.name);
        assert!(cost <= STRIP_LOADS_PER_SECOND, "{}: {cost}", plane.name);
    }
}

/// The time itself, for a look at a quiet machine:
/// `cargo test --release -p paper-flight --test robustness -- --ignored --nocapture real_time`.
#[test]
#[ignore = "measures wall-clock time, which depends on the load of the machine"]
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
    let loads = flight_time * 4.0 * model.strips_per_load() as f64 / PHYSICS_DT;
    eprintln!(
        "dart, {flight_time} s of flight: {ratio:.0} times faster than real time, at most {:.0} ns per strip load",
        1e9 * flight_time / ratio / loads
    );
    // The target of 40 holds for an optimised build on one core of a desktop
    // machine.
    assert!(cfg!(debug_assertions) || ratio > 40.0);
}

/// A flat sheet of the given size in the plane `y = 0`, cut along the
/// straight line between two points of its rim, with the part on one side
/// turned about that line by `bend` degrees. `from` and `to` say where the
/// line starts and ends: the whole number is the edge, the fraction the
/// position along it.
fn bent_sheet(length: f64, width: f64, from: f64, to: f64, bend: f64) -> PlaneGeometry {
    let corners = [DVec3::ZERO, DVec3::X * length, DVec3::new(length, 0.0, width), DVec3::Z * width];
    let on_rim = |position: f64| {
        let edge = position.floor() as usize;
        corners[edge % 4].lerp(corners[(edge + 1) % 4], position.fract())
    };
    let (start, end) = (on_rim(from), on_rim(to));
    // The corners of the sheet between two positions on its rim.
    let between =
        |from: f64, to: f64| (from.floor() as usize + 1..=to.floor() as usize).map(|corner| corners[corner % 4]);
    let turn = DQuat::from_axis_angle((end - start).normalize(), bend.to_radians());
    let kept: Vec<DVec3> = [end].into_iter().chain(between(to, from + 4.0)).chain([start]).collect();
    let turned: Vec<DVec3> = [start].into_iter().chain(between(from, to)).chain([end]).collect();
    let turned = turned.into_iter().map(|corner| start + turn * (corner - start)).collect();
    plane(&[Part { corners: kept, layers: 1 }, Part { corners: turned, layers: 1 }])
}

/// The air force in newtons and the air torque over 10 cm, as one vector,
/// on a plane that moves at 6 m/s with the nose `pitch` degrees above and
/// `yaw` degrees beside its velocity.
fn air_load(plane: &PlaneGeometry, pitch: f64, yaw: f64) -> [f64; 6] {
    let loads = start(plane, high_throw(6.0, pitch, yaw, 0.0)).surface_loads();
    let force: DVec3 = loads.iter().map(|load| load.force).sum();
    let torque: DVec3 = loads.iter().map(|load| load.torque).sum::<DVec3>() / 0.1;
    [force.x, force.y, force.z, torque.x, torque.y, torque.z]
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

fn corpus_model(name: &str) -> &'static FlightModel {
    let found = corpus_models().iter().find(|(found, _)| found == name);
    &found.unwrap_or_else(|| panic!("the corpus holds no plane {name}")).1
}

#[test]
fn a_folded_sheet_that_spins_about_its_normal_gains_no_energy() {
    // An A4 sheet folded along its diagonal and opened by 10°, thrown tail
    // first with a fast spin about its normal. With this throw it gains
    // energy within 30 ms unless the power of all air loads together is
    // held at a loss (see the doc, "The blend").
    let model = corpus_model("half_diagonal_opened_slightly");
    let throw =
        ThrowParams { spin: DVec3::new(-5.9478, 31.4837, -6.1124), ..high_throw(3.95, -0.2322, -172.759, -54.2398) };
    let simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default()).unwrap();
    let rise = largest_energy_rise(simulation, 3.0).expect("every number stays finite");
    eprintln!(
        "sheet folded along its diagonal: largest rise in one step {:.1e} less the work of the turning air, \
         {:.1e} with it; largest energy above the release value {:.1e}",
        rise.step, rise.raw_step, rise.gain
    );
    assert!(rise.step < ENERGY_NOISE && rise.gain < ENERGY_NOISE);
}

#[test]
fn flaps_that_open_together_gain_no_energy_in_an_ordinary_throw() {
    // A sheet with two flaps that open to the same side, thrown as a player
    // throws: 5 m/s, 10° above the horizon, nose and wings 3° off. It turns
    // over in pitch several times. The lattice then pushes its turn along
    // on some steps, by more than all other loads take out. Without the
    // guard on the power of all air loads together (see the doc, "The
    // blend") the energy rises in single steps, and this test fails.
    let model = corpus_model("paired_flaps_open_together");
    let off = Angle::from_degrees(3.0);
    let throw = ThrowParams {
        speed: 5.0,
        elevation: Angle::from_degrees(10.0),
        yaw_offset: off,
        bank: off,
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let simulation = Simulation::new(model.clone(), throw, open_air(), AeroParams::default()).unwrap();
    let rise = largest_energy_rise(simulation, 3.0).expect("every number stays finite");
    eprintln!(
        "flaps that open together: largest rise in one step {:.1e} less the work of the turning air, \
         {:.1e} with it; largest energy above the release value {:.1e}",
        rise.step, rise.raw_step, rise.gain
    );
    assert!(rise.step < ENERGY_NOISE && rise.gain < ENERGY_NOISE);
}

/// A blank sheet `length` metres along `x` and `width` along `z`, in the
/// plane `y = 0`, of A4 paper at 80 g/m².
fn blank_sheet(length: f64, width: f64) -> PlaneGeometry {
    plane(&[part(&[[0.0, 0.0, 0.0], [0.0, 0.0, width], [length, 0.0, width], [length, 0.0, 0.0]], 1)])
}

/// The work of the force of the turning air (D103) up to each step, as a
/// fraction of the kinetic energy at release: the largest it reaches.
fn largest_work_of_the_turning_air(mut simulation: Simulation, time: f64) -> f64 {
    let environment = open_air();
    let model = simulation.model().clone();
    let potential = model.mass() * environment.gravity * simulation.state().position.y;
    let scale = energy(&model, &environment, simulation.state()) - potential;
    let mut previous = power_of_the_turning_air(&model, &environment, simulation.state());
    let (mut work, mut largest) = (0.0, 0.0_f64);
    for _ in 0..(time / PHYSICS_DT).round() as usize {
        simulation.step();
        let power = power_of_the_turning_air(&model, &environment, simulation.state());
        work += 0.5 * (previous + power) * PHYSICS_DT;
        largest = largest.max(work / scale);
        previous = power;
    }
    largest
}

#[test]
fn a_sheet_that_tumbles_fast_pays_the_push_of_the_turning_air_out_of_its_spin() {
    // An A4 sheet, nearly edge-on to its path and spun at 33 rad/s about its
    // long axis: the throw of `fold_and_unfold_back` that proptest found,
    // which flies as the blank sheet. Its normal speed and its spin give
    // the force of the turning air (D103) a push along the path of 6 times
    // the sheet's weight. In ideal flow Munk's moment would take that work
    // out of the spin. The model leaves that moment to the torques of the
    // strips, and at this spin they take out less than the force puts in:
    // without the share of Munk's moment that pays the rest
    // (`unpaid_share`), the energy rises to 9.4e-3 of the kinetic energy at
    // release within 12 ms.
    let throw = ThrowParams { spin: DVec3::new(-33.13, 0.0, 0.0), ..high_throw(4.91, 126.24, 72.04, 0.0) };
    let sheet = blank_sheet(0.297, 0.21);
    let pushed = largest_work_of_the_turning_air(start(&sheet, throw), 0.1);
    let rise = largest_energy_rise(start(&sheet, throw), 1.0).expect("every number stays finite");
    eprintln!(
        "A4 sheet spun at 33 rad/s: the turning air does up to {pushed:.2} of the kinetic energy at release in work; \
         largest rise in one step {:.1e} less that work, {:.1e} with it; largest energy above the release value \
         {:+.1e}",
        rise.step, rise.raw_step, rise.gain
    );
    // The force still pushes, by much more than the energy could hide.
    assert!(pushed > 0.1, "{pushed}");
    assert!(rise.gain < ENERGY_NOISE, "the push of the turning air was not paid out of the spin: {:.1e}", rise.gain);
    assert!(rise.step < ENERGY_NOISE);
}

prop_compose! {
    /// A throw of a blank sheet (chord along `x`) as in
    /// `a_sheet_that_tumbles_fast_pays_the_push_of_the_turning_air_out_of_its_spin`:
    /// slow, along its chord at a small angle, with a fast spin about an
    /// axis in its plane across the chord. Then the spin holds much of the
    /// energy, and the force of the turning air pushes the sheet along its
    /// path from the release on, before the air has taken anything out.
    fn fast_tumble()(
        speed in 2.0..8.0f64,
        pitch in -30.0..30.0f64,
        yaw in -20.0..20.0f64,
        bank in -20.0..20.0f64,
        rate in prop_oneof![-40.0..-25.0f64, 25.0..40.0f64],
        axis in -20.0..20.0f64,
        about_normal in -5.0..5.0f64,
    ) -> ThrowParams {
        let (sin, cos) = axis.to_radians().sin_cos();
        ThrowParams { spin: DVec3::new(rate * sin, about_normal, rate * cos), ..high_throw(speed, pitch, yaw, bank) }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Blank sheets of any size spun fast and flown for a second, about
    /// four times as long as the other random throws: the force of the
    /// turning air must not raise the energy (see
    /// `a_sheet_that_tumbles_fast_pays_the_push_of_the_turning_air_out_of_its_spin`).
    #[test]
    fn sheets_that_tumble_fast_gain_no_energy(
        length in 0.05..0.3f64,
        width in 0.05..0.3f64,
        throw in fast_tumble(),
    ) {
        let energy = largest_energy_rise(start(&blank_sheet(length, width), throw), 1.0);
        prop_assert!(energy.is_some(), "a number stopped being finite");
        let EnergyRise { step, gain, .. } = energy.unwrap();
        prop_assert!(step < RANDOM_STEP_RISE, "the energy rose by {step:.1e} of the kinetic energy in one step");
        prop_assert!(gain < RANDOM_GAIN, "the energy exceeded its value at release by {gain:.1e}");
    }

    #[test]
    fn random_planes_fly_with_finite_numbers_and_gain_no_energy_to_speak_of(
        plane in random_plane(),
        throw in random_throw(),
    ) {
        let energy = largest_energy_rise(start(&plane, throw), 0.3);
        prop_assert!(energy.is_some(), "a number stopped being finite");
        let EnergyRise { step, gain, .. } = energy.unwrap();
        prop_assert!(step < RANDOM_STEP_RISE, "the energy rose by {step:.1e} of the kinetic energy in one step");
        prop_assert!(gain < RANDOM_GAIN, "the energy exceeded its value at release by {gain:.1e}");
    }

    /// A sheet bent along any line is the flat sheet with a kink: the air
    /// load changes in proportion to the bend, from the flat sheet on and to
    /// both sides. A bend that made a second wing out of the bent part, with
    /// an aspect ratio, a stall angle and strips of its own, would change
    /// the load by a step.
    #[test]
    fn a_bend_along_any_line_changes_the_air_load_in_proportion_to_its_angle(
        length in 0.1..0.3f64,
        width in 0.05..0.2f64,
        edge in 0usize..4,
        across in 1usize..4,
        (from, to) in (0.2..0.8f64, 0.2..0.8f64),
        pitch in 3.0..12.0f64,
        yaw in -8.0..8.0f64,
    ) {
        let load = |bend: f64| air_load(&bent_sheet(length, width, edge as f64 + from, (edge + across) as f64 + to, bend), pitch, yaw);
        let flat = load(0.0);
        let size = |load: [f64; 6]| load.iter().map(|x| x * x).sum::<f64>().sqrt();
        let change = |bend: f64| -> [f64; 6] {
            let bent = load(bend);
            std::array::from_fn(|i| bent[i] - flat[i])
        };
        // What a bend of 2° changes, and the share of it that a bend of
        // `bend` degrees should change.
        let whole = change(2.0);
        let off = |bend: f64| {
            let part = change(bend);
            size(std::array::from_fn(|i| part[i] - whole[i] * bend / 2.0))
        };
        // Rounding and the second order: a hundredth of what 2° change, and
        // a thousandth of the load. A step would be far larger: before the
        // sheet lattice, a bent corner of the classic dart changed its lift
        // by 8 % at any angle.
        let allowed = 0.1 * size(whole) + 0.003 * size(flat);
        for bend in [0.6, 1.0, -0.6, -1.0] {
            prop_assert!(off(bend) < allowed, "bend {bend}°: off by {:.2e}, allowed {allowed:.2e}", off(bend));
        }
        // Below half a degree the model takes the two parts as one flat
        // sheet. The change is no larger than that of half a degree.
        for bend in [0.01, 0.3, -0.3] {
            let most = 0.25 * size(whole) + allowed;
            prop_assert!(size(change(bend)) < most, "bend {bend}°: {:.2e}, allowed {most:.2e}", size(change(bend)));
        }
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
        let EnergyRise { step, gain, .. } = energy.unwrap();
        prop_assert!(step < RANDOM_STEP_RISE, "{}: the energy rose by {step:.1e} of the kinetic energy in one step", name);
        prop_assert!(gain < RANDOM_GAIN, "{}: the energy exceeded its value at release by {gain:.1e}", name);
    }
}
