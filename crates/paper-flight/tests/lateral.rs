//! Sideways motion: the rows of the validation table of
//! `docs/flight/README.md` (decision D13) about yaw and roll.
//!
//! Every test prints what it measured; run with `--nocapture` to see it.

mod common;

use common::{attitude, dart_with, glider_with, high_throw, plane_with_tail, start};
use paper_flight::{AeroParams, Environment, FlightModel, PHYSICS_DT, Simulation, ThrowParams, simulate};
use paper_fold::PlaneGeometry;
use paper_fold::fixtures::dart;
use paper_geom::Angle;

/// Largest sideslip angle and bank, in degrees, in each of `count` windows of
/// `window` seconds.
fn envelope(mut simulation: Simulation, window: f64, count: usize) -> Vec<(f64, f64)> {
    let steps = (window / PHYSICS_DT).round() as usize;
    (0..count)
        .map(|_| {
            (0..steps).fold((0.0, 0.0), |(slip, bank): (f64, f64), _| {
                simulation.step();
                let (_, beta, phi) = attitude(simulation.state());
                (slip.max(beta.abs()), bank.max(phi.abs()))
            })
        })
        .collect()
}

fn sideways_at_landing(plane: &PlaneGeometry, speed: f64) -> f64 {
    let throw = ThrowParams { speed, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
    let model = FlightModel::new(plane).unwrap();
    let trajectory = simulate(model, throw, Environment::default(), AeroParams::default(), 60.0).unwrap();
    let landing = trajectory.landing.expect("the plane lands within a minute");
    eprintln!("  {speed} m/s: lands after {:.2} s, {:+.4} m beside the centre line", landing.time, landing.point.z);
    landing.point.z.abs()
}

#[test]
fn the_dart_thrown_symmetrically_at_5_and_15_metres_per_second_lands_on_the_centre_line() {
    assert!(sideways_at_landing(&dart(), 5.0) < 0.10);
    assert!(sideways_at_landing(&dart(), 15.0) < 0.10);
}

#[test]
#[ignore = "known limit of the plane, not of the model: the flat dart is unstable in yaw at small angles of attack \
            (see `the_side_force_on_the_keel_of_the_flat_dart_acts_ahead_of_the_centre_of_mass`). Thrown at 35 m/s \
            it flies for 3.2 s, most of it at an angle of attack below 1°, and rounding errors of 1e-16 grow by e \
            in about 0.07 s: it lands 0.22 m beside the centre line"]
fn the_dart_thrown_symmetrically_at_35_metres_per_second_lands_on_the_centre_line() {
    assert!(sideways_at_landing(&dart(), 35.0) < 0.10);
}

#[test]
fn the_side_force_on_the_keel_of_the_flat_dart_acts_ahead_of_the_centre_of_mass() {
    // Air from the left at 3°, no angle of attack: the keel is pushed to the
    // right (+z) at a point ahead of the centre of mass. That turns the nose
    // to the right, further away from the wind (a torque about −y). The flat
    // wing feels no force that could turn it back.
    let simulation = start(&dart(), high_throw(15.0, 0.0, 3.0, 0.0));
    let loads = simulation.surface_loads();
    let keel = loads.iter().max_by(|a, b| a.force.z.abs().total_cmp(&b.force.z.abs())).unwrap();
    let yaw: f64 = loads.iter().map(|load| load.torque.y).sum();
    eprintln!(
        "keel: side force {:.4} N, {:.1} cm ahead of the centre of mass; yaw torque of the plane {:.2e} N·m",
        keel.force.z,
        keel.centre_of_pressure.x * 100.0,
        yaw
    );
    assert!(keel.force.z > 0.0 && keel.centre_of_pressure.x > 0.05);
    assert!(yaw < 0.0);
}

#[test]
fn the_flat_dart_released_with_a_yaw_offset_swings_further_out() {
    let windows = envelope(start(&dart(), high_throw(15.0, 5.0, 3.0, 0.0)), 0.25, 2);
    eprintln!("flat dart, 15 m/s, 3° yaw offset: largest sideslip per quarter second {windows:.1?}");
    assert!(windows[1].0 > 2.0 * 3.0);
}

#[test]
fn a_dart_with_fins_released_with_a_yaw_offset_turns_into_the_wind() {
    for speed in [5.0, 15.0, 35.0] {
        let windows = envelope(start(&dart_with(0.0, true), high_throw(speed, 3.0, 3.0, 0.0)), 0.5, 4);
        eprintln!(
            "dart with fins, {speed} m/s, 3° yaw offset: largest sideslip and bank per half second {windows:.2?}"
        );
        assert!(windows[3].0 < 1.0, "the sideslip decays");
    }
}

#[test]
fn dihedral_alone_does_not_keep_the_dart_straight() {
    // 8° of dihedral, no fins. The roll that the dihedral gives turns the
    // lift against the sideslip only in proportion to the angle of attack,
    // which is small in a fast throw; the keel still pushes the nose away.
    let windows = envelope(start(&dart_with(8.0, false), high_throw(15.0, 3.0, 3.0, 0.0)), 0.25, 4);
    eprintln!(
        "dart with 8° dihedral, no fins, 15 m/s, 3° yaw offset: largest sideslip and bank per quarter second {windows:.1?}"
    );
    assert!(windows[3].0 > 2.0 * 3.0);
}

#[test]
fn a_dart_with_fins_thrown_symmetrically_lands_on_the_centre_line() {
    for speed in [5.0, 15.0, 35.0] {
        assert!(sideways_at_landing(&dart_with(0.0, true), speed) < 0.10);
    }
}

#[test]
fn a_plane_with_dihedral_and_a_fin_released_with_a_bank_rolls_back_toward_level() {
    for (name, plane, level) in [
        ("dart with fins and 8° dihedral", dart_with(8.0, true), 0.5),
        ("plane with a tail and 8° dihedral", plane_with_tail(8.0), 2.0),
    ] {
        let windows = envelope(start(&plane, high_throw(4.0, 5.0, 0.0, 5.0)), 0.5, 8);
        eprintln!("{name}, 5° bank: largest sideslip and bank per half second {windows:.1?}");
        assert!(windows[7].1 < level, "the bank decays");
    }
}

#[test]
fn a_wing_with_dihedral_but_without_a_fin_swings_from_side_to_side() {
    // Dihedral without a fin: the roll answers a sideslip, but nothing turns
    // the nose into the wind. The swinging grows.
    let windows = envelope(start(&glider_with(8.0, false), high_throw(4.0, 5.0, 0.0, 5.0)), 0.5, 8);
    eprintln!("glider with 8° dihedral, no fin, 5° bank: largest sideslip and bank per half second {windows:.1?}");
    assert!(windows[7].1 > 2.0 * 5.0);
}
