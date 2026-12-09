//! The values that the force model gives for a plane before it is thrown
//! (decision D20): balance, trim, glide, stall, yaw. Print the table of all
//! corpus planes with
//! `cargo test -p paper-flight --test handling -- --nocapture corpus`.

mod common;

use common::{attitude, corpus_planes, dart_with, glider_with, mirrored, open_air, part, plane, plane_with_tail};
use paper_flight::{
    AeroParams, BalanceVerdict, Environment, FlightClass, FlightModel, FlightReport, Handling, Simulation, ThrowParams,
    YawStability, simulate,
};
use paper_fold::PlaneGeometry;
use paper_fold::fixtures::{dart, weighted_plate};
use paper_geom::Angle;

fn handling(plane: &PlaneGeometry) -> Handling {
    let model = FlightModel::new(plane).expect("the test planes can fly");
    model.handling(&Environment::default(), &AeroParams::default())
}

/// The plane released in the steady glide that `handling` gives, far above
/// the floor, with its nose `yaw` degrees beside the path.
fn in_its_glide(plane: &PlaneGeometry, handling: &Handling, yaw: f64) -> Simulation {
    let trim = handling.balance.trim.expect("the plane balances");
    let glide = trim.glide.expect("the plane glides");
    let throw = ThrowParams {
        speed: glide.speed,
        elevation: Angle::from_radians(-glide.descent.radians()),
        pitch_offset: trim.angle_of_attack,
        yaw_offset: Angle::from_degrees(yaw),
        release_height: 500.0,
        ..ThrowParams::default()
    };
    let model = FlightModel::new(plane).expect("the test planes can fly");
    Simulation::new(model, throw, open_air(), AeroParams::default()).expect("a valid throw")
}

#[test]
fn every_corpus_plane_has_usable_handling_values() {
    println!(
        "{:<32} {:>5} {:>5} {:>6} {:>5} {:>7} {:>5} {:>6} {:>7} {:>7} {:>5} {:>9} {:>9} {:>7} {:>7} {:>7}  {:<9} speeds m/s",
        "plane",
        "cm %",
        "np %",
        "margin",
        "stall",
        "v stall",
        "trim",
        "glide",
        "descent",
        "np@trim",
        "lift",
        "yaw",
        "sideslip",
        "roll o.",
        "yaw o.",
        "lift o.",
        "verdict"
    );
    for plane in corpus_planes() {
        let handling = handling(&plane.geometry);
        let balance = handling.balance;
        // Positions from the nose, as a share of the length.
        let along = |x: f64| 100.0 * (balance.nose - x) / balance.length();
        let number = |value: Option<f64>, digits: usize| value.map_or("-".to_owned(), |v| format!("{v:.digits$}"));
        let trim = balance.trim;
        let glide = trim.and_then(|trim| trim.glide);
        let speeds = handling.throw_speeds();
        println!(
            "{:<32} {:>5.1} {:>5} {:>6} {:>5} {:>7} {:>5} {:>6} {:>7} {:>7} {:>5} {:>9.2e} {:>9.2e} {:>7.3} {:>7.3} {:>7.3}  {:<9} {}",
            plane.name,
            along(balance.center_of_mass),
            number(balance.neutral_point.map(along), 1),
            number(balance.static_margin().map(|margin| 100.0 * margin), 1),
            number(balance.stall_angle.map(|angle| angle.degrees()), 1),
            number(handling.stall_speed, 2),
            number(trim.map(|trim| trim.angle_of_attack.degrees()), 2),
            number(glide.map(|glide| glide.speed), 2),
            number(glide.map(|glide| glide.descent.degrees()), 1),
            number(trim.and_then(|trim| trim.neutral_point).map(along), 1),
            number(handling.lift_in_use(), 2),
            handling.yaw_stiffness,
            handling.sideslip_stiffness,
            handling.roll_offset,
            handling.yaw_offset,
            handling.lift_offset,
            format!("{:?}", balance.verdict()),
            speeds.map_or("-".to_owned(), |s| format!(
                "{:.1} to {:.1}, loops above {:.1}",
                s.slowest, s.fastest, s.loops_above
            )),
        );

        let name = &plane.name;
        assert!(balance.tail < balance.center_of_mass && balance.center_of_mass < balance.nose, "{name}");
        let values = [handling.yaw_stiffness, handling.sideslip_stiffness];
        let offsets = [handling.roll_offset, handling.yaw_offset, handling.lift_offset];
        assert!(values.iter().chain(&offsets).all(|value| value.is_finite()), "{name}");
        // A plane cannot use more lift than it has.
        assert!(handling.lift_in_use().is_none_or(|share| share > 0.0 && share < 1.0 + 1e-6), "{name}");
        match (balance.verdict(), trim, glide) {
            (BalanceVerdict::TailHeavy, None, _) => assert!(speeds.is_none(), "{name}"),
            (BalanceVerdict::NoseHeavy, Some(_), glide) => {
                assert!(speeds.is_none() && glide.is_none_or(|glide| glide.ratio() < 1.0), "{name}");
            }
            (BalanceVerdict::Balanced, Some(trim), Some(glide)) => {
                let stall = balance.stall_angle.expect("a plane that glides has lift");
                assert!(trim.angle_of_attack.radians() <= stall.radians() + 1e-9, "{name}");
                assert!(glide.ratio() >= 1.0 && glide.sink() > 0.0, "{name}");
                let speeds = speeds.expect("a balanced plane takes some speeds");
                assert!(speeds.slowest < glide.level_speed() && glide.level_speed() < speeds.fastest, "{name}");
                assert!(speeds.fastest < speeds.loops_above && speeds.contains(glide.level_speed()), "{name}");
                // Where the extra lift acts at the trim lies behind the
                // centre of mass, or the plane would not balance there.
                assert!(trim.neutral_point.is_some_and(|point| point < balance.center_of_mass), "{name}");
            }
            other => panic!("{name}: {other:?}"),
        }
    }
}

/// The plate of Li et al. (2022): a rectangular wing of 5 cm chord whose
/// leading edge is folded over. Thin-wing theory puts the neutral point of
/// a wide wing at a quarter of the chord; a wing three times as wide as
/// deep has it a little further forward.
#[test]
fn the_neutral_point_of_a_rectangular_wing_lies_near_its_quarter_chord_wherever_the_weight_is() {
    let plates: Vec<Handling> = [0, 3, 6].map(|folds| handling(&weighted_plate(folds))).to_vec();
    for plate in &plates {
        let balance = plate.balance;
        let from_the_leading_edge = (balance.nose - balance.neutral_point.expect("a wing lifts")) / balance.length();
        assert!((0.20..0.26).contains(&from_the_leading_edge), "{from_the_leading_edge}");
        assert!((balance.neutral_point.unwrap() - plates[0].balance.neutral_point.unwrap()).abs() < 1e-9);
    }
    assert!(plates[0].balance.center_of_mass.abs() < 1e-9, "the bare plate balances at mid-chord");
    assert!(plates[1].balance.center_of_mass > 0.004 && plates[2].balance.center_of_mass > 0.008);
    assert!(plates[0].balance.static_margin().unwrap() < plates[2].balance.static_margin().unwrap());
}

/// The same plate: with its centre of mass at mid-chord it tumbles, with
/// weight in front it glides (`docs/research/02-aerodynamics.md`).
#[test]
fn a_plate_balances_only_with_weight_in_front() {
    let (bare, weighted, more) =
        (handling(&weighted_plate(0)), handling(&weighted_plate(4)), handling(&weighted_plate(8)));
    assert_eq!(bare.balance.verdict(), BalanceVerdict::TailHeavy);
    assert_eq!(bare.balance.trim, None);
    assert_eq!(weighted.balance.verdict(), BalanceVerdict::Balanced);
    // More weight in front: a smaller angle of attack and a faster glide.
    let (trim, further) = (weighted.balance.trim.unwrap(), more.balance.trim.unwrap());
    assert!(further.angle_of_attack.radians() < trim.angle_of_attack.radians());
    assert!(further.glide.unwrap().speed > trim.glide.unwrap().speed);
    assert!(more.lift_in_use().unwrap() < weighted.lift_in_use().unwrap());
    // A flat dart without any upward bend balances where nothing lifts it.
    assert_eq!(handling(&dart()).balance.verdict(), BalanceVerdict::NoseHeavy);
}

#[test]
fn a_plane_released_in_its_glide_stays_in_it() {
    for plane in [weighted_plate(4), weighted_plate(8), glider_with(0.0, false), plane_with_tail(5.0)] {
        let handling = handling(&plane);
        let trim = handling.balance.trim.expect("the plane balances");
        let glide = trim.glide.expect("the plane glides");
        let mut simulation = in_its_glide(&plane, &handling, 0.0);
        for _ in 0..6000 {
            simulation.step();
            let state = simulation.state();
            let (angle_of_attack, _, _) = attitude(state);
            assert!((state.velocity.length() / glide.speed - 1.0).abs() < 0.01, "{}", state.velocity.length());
            assert!((angle_of_attack - trim.angle_of_attack.degrees()).abs() < 0.2, "{angle_of_attack}");
            let descent = (-state.velocity.y / state.velocity.length()).asin();
            assert!((descent - glide.descent.radians()).abs() < 0.01, "{descent}");
        }
    }
}

#[test]
fn the_stall_speed_is_the_slowest_speed_of_level_flight() {
    // In its glide a plane flies at or above its stall speed, and the less
    // of its lift it uses the further above.
    for plane in [weighted_plate(4), glider_with(0.0, false), plane_with_tail(5.0)] {
        let handling = handling(&plane);
        let glide = handling.balance.trim.unwrap().glide.unwrap();
        let stall_speed = handling.stall_speed.expect("a wing has a stall speed");
        assert!(stall_speed < glide.level_speed(), "{stall_speed} {}", glide.level_speed());
        let share = handling.lift_in_use().unwrap();
        assert!((share - (stall_speed / glide.level_speed()).powi(2)).abs() < 1e-12);
    }
    // A heavier plate of the same wing stalls faster: the speed grows with
    // the root of the weight.
    let (light, heavy) = (weighted_plate(0), weighted_plate(8));
    let mass = |plane: &PlaneGeometry| FlightModel::new(plane).unwrap().mass();
    let expected = (mass(&heavy) / mass(&light)).sqrt();
    let measured = handling(&heavy).stall_speed.unwrap() / handling(&light).stall_speed.unwrap();
    assert!((measured / expected - 1.0).abs() < 1e-6, "{measured} {expected}");
}

/// Released in its glide with the nose 3° beside the path, the sideslip of
/// a plane whose sideslip stiffness is positive dies down, and that of a
/// plane whose stiffness is negative grows.
#[test]
fn the_sign_of_the_sideslip_stiffness_says_whether_a_sideslip_grows() {
    let sideslip_after = |plane: &PlaneGeometry, handling: &Handling, seconds: f64| {
        let mut simulation = in_its_glide(plane, handling, 3.0);
        while simulation.time() < seconds {
            simulation.step();
        }
        attitude(simulation.state()).1.abs()
    };
    // A delta with a keel in front of its centre of mass and nothing
    // upright behind it.
    let bare = dart_with(0.0, false);
    let handling_bare = handling(&bare);
    assert_eq!(handling_bare.yaw_stability(), YawStability::Diverging);
    assert!(handling_bare.yaw_stiffness < 0.0);
    assert!(sideslip_after(&bare, &handling_bare, 0.2) > 10.0);
    // The same delta with two fins at the tail, and the folded dart with
    // its keel that deepens toward the tail.
    for stable in [dart_with(0.0, true), dart()] {
        let handling = handling(&stable);
        assert_eq!(handling.yaw_stability(), YawStability::Restoring);
        assert!(handling.yaw_stiffness > 0.0);
        assert!(sideslip_after(&stable, &handling, 0.4) < 0.5);
    }
}

#[test]
fn a_plane_with_unequal_sides_is_lopsided() {
    // A delta whose right wing half is larger than its left one.
    let large = part(&[[0.28, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.08]], 1);
    let small = part(&[[0.28, 0.0, 0.0], [0.0, 0.0, -0.05], [0.06, 0.0, 0.0]], 1);
    let nose = part(&[[0.28, 0.0, 0.0], [0.14, 0.0, -0.02], [0.14, 0.0, 0.02]], 5);
    let larger_on_the_right = handling(&plane(&[large.clone(), small.clone(), nose.clone()]));
    let larger_on_the_left = handling(&plane(&[mirrored(&large), mirrored(&small), nose]));
    assert!(larger_on_the_right.lopsided() && larger_on_the_left.lopsided());
    // More lift on the right raises the right wing: a roll to the left.
    assert!(larger_on_the_right.lift_offset < -0.01, "{}", larger_on_the_right.lift_offset);
    assert!((larger_on_the_right.lift_offset + larger_on_the_left.lift_offset).abs() < 1e-6);
    for even in [dart_with(0.0, true), glider_with(5.0, true), dart()] {
        assert!(!handling(&even).lopsided());
    }
}

/// Lanchester's phugoid gives the speeds a plane takes (D20). The plate with
/// eight folds balances at 7°, well below its stall at 15°, so it keeps its
/// angle of attack through the swing as the theory assumes.
#[test]
fn a_level_throw_inside_the_speed_range_glides_and_one_far_above_it_rears_up() {
    let plate = weighted_plate(8);
    let handling = handling(&plate);
    let speeds = handling.throw_speeds().expect("the plate glides");
    let level_throw = |speed: f64| {
        let throw = ThrowParams {
            speed,
            elevation: Angle::from_degrees(0.0),
            pitch_offset: handling.balance.trim.unwrap().angle_of_attack,
            release_height: 500.0,
            ..ThrowParams::default()
        };
        let model = FlightModel::new(&plate).unwrap();
        let trajectory = simulate(model, throw, open_air(), AeroParams::default(), 6.0).unwrap();
        let steepest_climb = trajectory
            .samples
            .iter()
            .map(|state| (state.velocity.y / state.velocity.length()).asin().to_degrees())
            .fold(f64::MIN, f64::max);
        let report = FlightReport::new(&trajectory, &handling, &AeroParams::default()).unwrap();
        (report, steepest_climb)
    };
    for speed in [speeds.slowest, speeds.fastest] {
        let (report, steepest_climb) = level_throw(speed);
        assert_eq!(report.class, FlightClass::Glide, "{speed} m/s");
        assert_eq!(report.tip, None);
        assert!(steepest_climb < 30.0, "{speed} m/s: {steepest_climb}°");
    }
    let (report, steepest_climb) = level_throw(1.2 * speeds.loops_above);
    assert!(steepest_climb > 45.0, "{steepest_climb}°");
    assert_ne!(report.class, FlightClass::Glide);
    assert!(matches!(report.tip, Some(paper_flight::Tip::ThrowSlower { below: Some(_) })), "{:?}", report.tip);
}
