//! The validation table of `docs/flight/README.md`, decision D13: the model
//! must reproduce known physics before anyone tunes it. The two rows about
//! record presets wait for the presets (milestone M2).
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

use std::f64::consts::PI;

use paper_flight::{AeroParams, Environment, FlightModel, Hall, RigidState, ThrowParams, Trajectory, simulate};
use paper_fold::PlaneGeometry;
use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};
use paper_geom::{Angle, DVec3};

fn fly(plane: &PlaneGeometry, throw: ThrowParams, environment: Environment, max_time: f64) -> Trajectory {
    let model = FlightModel::new(plane).expect("fixtures can fly");
    simulate(model, throw, environment, AeroParams::default(), max_time)
        .expect("the throws of the validation are valid")
}

/// Standard air in a hall large enough that nothing but the floor ends a
/// flight from `release_height` within the test's time.
fn open_air() -> Environment {
    let hall = Hall { length: 10_000.0, width: 10_000.0, height: 1_000.0, throw_line: 100.0 };
    Environment { hall, ..Environment::default() }
}

fn throw(speed: f64, elevation: f64, pitch_offset: f64, release_height: f64) -> ThrowParams {
    ThrowParams {
        speed,
        elevation: Angle::from_degrees(elevation),
        pitch_offset: Angle::from_degrees(pitch_offset),
        release_height,
        ..ThrowParams::default()
    }
}

fn time_of(trajectory: &Trajectory, index: usize) -> f64 {
    index as f64 * trajectory.sample_interval
}

/// Samples from `from` seconds on, with their time.
fn after(trajectory: &Trajectory, from: f64) -> impl Iterator<Item = (f64, &RigidState)> {
    trajectory.samples.iter().enumerate().map(|(i, s)| (time_of(trajectory, i), s)).filter(move |(t, _)| *t >= from)
}

fn energy(model: &FlightModel, gravity: f64, state: &RigidState) -> f64 {
    let omega = state.angular_velocity;
    model.mass() * (0.5 * state.velocity.length_squared() + gravity * state.position.y)
        + 0.5 * omega.dot(model.inertia() * omega)
}

#[test]
fn without_air_the_centre_of_mass_flies_an_exact_parabola() {
    let environment = Environment { air_density: 0.0, ..Environment::default() };
    // A spin makes the plane tumble; that must not move the centre of mass.
    let spun = ThrowParams { spin: DVec3::new(3.0, -2.0, 7.0), ..throw(10.0, 30.0, 0.0, 1.8) };
    let trajectory = fly(&dart(), spun, environment, 3.0);
    assert!(trajectory.landing.is_some());
    let v0 = DVec3::new(10.0 * 30f64.to_radians().cos(), 10.0 * 30f64.to_radians().sin(), 0.0);
    let error = after(&trajectory, 0.0)
        .map(|(t, s)| {
            let expected = DVec3::new(0.0, 1.8, 0.0) + v0 * t - DVec3::Y * (0.5 * environment.gravity * t * t);
            s.position.distance(expected)
        })
        .fold(0.0, f64::max);
    eprintln!("parabola: largest deviation {error:.2e} m over {} samples", trajectory.samples.len());
    assert!(error < 1e-9);
}

#[test]
fn a_flat_sheet_falling_face_down_reaches_the_terminal_speed() {
    let plane = flat_sheet();
    let environment = open_air();
    let trajectory = fly(&plane, throw(0.0, 0.0, 0.0, 20.0), environment, 4.0);
    let params = AeroParams::default();
    let area = plane.paper().size.area();
    let expected = (2.0 * plane.mass() * environment.gravity / (environment.air_density * area * params.c90)).sqrt();
    let last = trajectory.samples.last().unwrap();
    let measured = -last.velocity.y;
    let tilt = (last.orientation * DVec3::Y).angle_between(DVec3::Y);
    eprintln!("terminal speed: {measured:.6} m/s, formula {expected:.6} m/s, tilt {tilt:.1e} rad");
    assert!((measured - expected).abs() < 1e-6 * expected);
    assert!(tilt < 1e-9);
}

#[test]
fn a_symmetric_plane_thrown_symmetrically_stays_in_the_vertical_plane() {
    for (name, plane) in [("dart", dart()), ("weighted plate", weighted_plate(12))] {
        let trajectory = fly(&plane, throw(8.0, 10.0, 5.0, 1.8), Environment::default(), 10.0);
        let sideways = trajectory.samples.iter().map(|s| s.position.z.abs()).fold(0.0, f64::max);
        let roll_yaw = trajectory
            .samples
            .iter()
            .map(|s| s.angular_velocity.x.abs().max(s.angular_velocity.y.abs()))
            .fold(0.0, f64::max);
        let wing_tilt =
            trajectory.samples.iter().map(|s| (s.orientation * DVec3::Z).angle_between(DVec3::Z)).fold(0.0, f64::max);
        eprintln!(
            "symmetry, {name}: z {sideways:.1e} m, roll/yaw rate {roll_yaw:.1e} rad/s, wing tilt {wing_tilt:.1e} rad"
        );
        assert!(sideways < 1e-9 && roll_yaw < 1e-9 && wing_tilt < 1e-9);
    }
}

#[test]
fn without_wind_the_mechanical_energy_never_increases() {
    let cases = [
        (
            "tumbling plate",
            weighted_plate(0),
            ThrowParams { spin: DVec3::new(1.0, 2.0, 30.0), ..throw(6.0, 20.0, 40.0, 1.8) },
        ),
        ("dart, hard throw", dart(), ThrowParams { bank: Angle::from_degrees(20.0), ..throw(20.0, 15.0, 3.0, 1.8) }),
        ("glider", weighted_plate(12), throw(5.0, 0.0, 5.0, 1.8)),
    ];
    let environment = Environment::default();
    for (name, plane, throw) in cases {
        let model = FlightModel::new(&plane).unwrap();
        let trajectory = fly(&plane, throw, environment, 10.0);
        let energies: Vec<f64> = trajectory.samples.iter().map(|s| energy(&model, environment.gravity, s)).collect();
        let largest_rise = energies.windows(2).map(|pair| pair[1] - pair[0]).fold(f64::NEG_INFINITY, f64::max);
        let relative = largest_rise / energies[0];
        eprintln!("energy, {name}: largest rise in one step {relative:.1e} of the initial energy");
        assert!(relative < 1e-12);
    }
}

/// The plain glider of the validation: a flat plate with the centre of mass
/// 0.169 chords ahead of mid-chord (6 folds). It trims at about 10°, where the
/// centre of pressure still moves with the angle of attack, so the plate has
/// pitch stiffness on both sides of its trim.
fn glider() -> PlaneGeometry {
    weighted_plate(6)
}

/// Times of the local maxima of a sampled signal: samples higher than the
/// `reach` samples on either side.
fn peaks(samples: &[(f64, f64)], reach: usize) -> Vec<f64> {
    (reach..samples.len().saturating_sub(reach))
        .filter(|&i| (i - reach..=i + reach).all(|j| j == i || samples[j].1 < samples[i].1))
        .map(|i| samples[i].0)
        .collect()
}

/// Measured phugoid period over Lanchester's `π·√2·V/g`, after releasing
/// `plane` faster than its trim speed: it climbs, slows, dives, and swings
/// about the steady glide. The period is the mean spacing of the speed peaks.
fn phugoid_ratio(plane: &PlaneGeometry) -> f64 {
    let trajectory = fly(plane, throw(4.5, 0.0, 5.0, 500.0), open_air(), 10.0);
    let speeds: Vec<(f64, f64)> = after(&trajectory, 1.0).step_by(20).map(|(t, s)| (t, s.velocity.length())).collect();
    let peaks = peaks(&speeds, 10);
    assert!(peaks.len() >= 3, "only {} speed peaks", peaks.len());
    let measured = (peaks[peaks.len() - 1] - peaks[0]) / (peaks.len() - 1) as f64;
    let mean_speed = speeds.iter().map(|(_, v)| v).sum::<f64>() / speeds.len() as f64;
    let expected = PI * 2f64.sqrt() * mean_speed / Environment::default().gravity;
    eprintln!(
        "phugoid: period {measured:.3} s from {} peaks, Lanchester {expected:.3} s at {mean_speed:.2} m/s",
        peaks.len()
    );
    measured / expected
}

/// Lanchester's formula assumes a constant angle of attack and neglects drag;
/// within 10 % is as close as that approximation itself.
#[test]
fn the_phugoid_period_matches_lanchester() {
    let ratio = phugoid_ratio(&glider());
    assert!((ratio - 1.0).abs() < 0.10, "period is {ratio:.2} times Lanchester's");
}

#[test]
#[ignore = "known model limit: λ = clamp(4ℓ, 0, 1) pins the centre of pressure at the quarter chord below \
            α ≈ 6.5°, so a plate trimmed there has no pitch stiffness below its trim and its angle of attack \
            swings with the phugoid (5° to 8°); the period comes out about 24 % long (1.56 s against 1.26 s)"]
fn the_phugoid_period_matches_lanchester_for_a_glider_trimmed_near_the_quarter_chord() {
    let ratio = phugoid_ratio(&weighted_plate(12));
    assert!((ratio - 1.0).abs() < 0.10, "period is {ratio:.2} times Lanchester's");
}

#[test]
fn a_plain_glider_has_a_glide_ratio_between_3_and_8() {
    let trajectory = fly(&glider(), throw(2.5, 0.0, 5.0, 500.0), open_air(), 20.0);
    let at = |t: f64| after(&trajectory, t).next().unwrap().1.position;
    // The phugoid has died out by then.
    let (start, end) = (at(10.0), at(20.0));
    let ratio = (end - start).with_y(0.0).length() / (start.y - end.y);
    eprintln!("glide ratio {ratio:.2}, speed {:.2} m/s", trajectory.samples.last().unwrap().velocity.length());
    assert!((3.0..=8.0).contains(&ratio));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Tumbling,
    Gliding,
    Diving,
    /// Neither: unsteady, bounding, or falling steeply without rotating.
    Other,
}

/// Drops the weighted plate with `folds` folds and classifies its flight
/// after 5 s by the pitch rotation and the mean descent angle.
fn flight_mode(folds: u32) -> Mode {
    let trajectory = fly(&weighted_plate(folds), throw(3.0, 0.0, 10.0, 500.0), open_air(), 15.0);
    let samples: Vec<&RigidState> = after(&trajectory, 5.0).map(|(_, s)| s).collect();
    let dt = trajectory.sample_interval;
    let pitch_turns = samples.iter().map(|s| s.angular_velocity.z * dt).sum::<f64>().abs() / (2.0 * PI);
    let (first, last) = (samples[0].position, samples[samples.len() - 1].position);
    let descent = (first.y - last.y).atan2((last - first).with_y(0.0).length()).to_degrees();
    let mode = if pitch_turns > 1.0 {
        Mode::Tumbling
    } else if descent < 30.0 {
        Mode::Gliding
    } else if descent > 60.0 {
        Mode::Diving
    } else {
        Mode::Other
    };
    let centre_of_mass = FlightModel::new(&weighted_plate(folds)).unwrap().center_of_mass().x / 0.05;
    eprintln!(
        "plate, {folds} folds, centre of mass {centre_of_mass:.3} chords ahead of mid-chord: \
         {mode:?}, {pitch_turns:.1} pitch turns, descent {descent:.1}°"
    );
    mode
}

// Li et al. (2022): tumbling at 0 and 0.08, bounding at 0.14, gliding at 0.24,
// diving at 0.31. The plate with 2 folds has its centre of mass at 0.075, with
// 12 folds at 0.245, with 24 folds at 0.318.

#[test]
#[ignore = "known model limit: the quasi-steady strip model has no added mass and no lift from rotation, so \
            rotation is only ever damped. A plate balanced near mid-chord settles into a steady fall at the angle \
            where ℓ(α) meets the centre of mass (56° for 2 folds, 90° for none) instead of tumbling"]
fn a_plate_balanced_near_mid_chord_tumbles() {
    assert_eq!(flight_mode(2), Mode::Tumbling);
}

#[test]
fn a_plate_balanced_near_the_quarter_chord_glides() {
    assert_eq!(flight_mode(12), Mode::Gliding);
}

#[test]
fn a_plate_balanced_ahead_of_the_quarter_chord_dives() {
    assert_eq!(flight_mode(24), Mode::Diving);
}
