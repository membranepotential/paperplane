//! The values that the force model gives for a plane before it is thrown
//! (decision D20): balance, trim, glide, stall, yaw. Print the table of all
//! corpus planes with
//! `cargo test -p paper-flight --test handling -- --nocapture corpus`.

mod common;

use common::{Part, attitude, corpus_planes, dart_with, glider_with, mirrored, open_air, part, plane, plane_with_tail};
use paper_flight::{
    AeroParams, Balance, BalanceVerdict, BankAfterError, Environment, FlightClass, FlightModel, FlightReport, Handling,
    MAX_THROW_SPEED, Simulation, ThrowParams, Tip, Trajectory, YawStability, simulate,
};
use paper_fold::fixtures::{dart, weighted_plate};
use paper_fold::{Paper, PlaneGeometry};
use paper_geom::{Angle, DVec3};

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
        println!(
            "{:<32} bank after a release 3° off: {:?}, {:?}; pull-up {}, drag from lift {}",
            "",
            handling.bank_after_error,
            handling.yaw_stability(),
            number(trim.map(|_| handling.pull_up), 2),
            number(trim.map(|_| handling.drag_from_lift), 2),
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
            // Balanced close to its stall, on the slow side of its flattest
            // glide: steep and slow.
            (BalanceVerdict::TailHeavy, Some(trim), Some(glide)) => {
                assert!(glide.descent.degrees() >= 30.0, "{name}");
                assert!(trim.angle_of_attack.radians().tan() > glide.descent.radians().tan() / 2.0, "{name}");
            }
            (BalanceVerdict::NoseHeavy, Some(_), _) => {
                assert!(speeds.is_none(), "{name}");
            }
            (BalanceVerdict::Balanced, Some(trim), Some(glide)) => {
                let stall = balance.stall_angle.expect("a plane that glides has lift");
                assert!(trim.angle_of_attack.radians() <= stall.radians() + 1e-9, "{name}");
                // The glide of a balanced plane is flatter than 30°, and it
                // gives way to a pull-up by some share between none and all.
                assert!(glide.descent.degrees() < 30.0 && glide.sink() > 0.0, "{name}");
                assert!(handling.pull_up > 0.0 && handling.pull_up <= 1.0, "{name}: {}", handling.pull_up);
                // A balanced plane may take no speed: see `throw_speeds`.
                if let Some(speeds) = speeds {
                    assert!(speeds.slowest < glide.level_speed() && glide.level_speed() < speeds.fastest, "{name}");
                    assert!(speeds.fastest < speeds.loops_above && speeds.contains(glide.level_speed()), "{name}");
                    assert!(speeds.loops_above <= 8.0 * glide.level_speed() + 1e-9, "{name}");
                }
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

/// Two flaps that overlap lie on each other, so one side of a folded plane
/// can sit one paper thickness beside its mirror image, as with real paper
/// (`suzanne`: its two nose flaps). Such a plane has two sides that are
/// alike: the step moves the air force by a tenth to a fifth of its own
/// share of the width, 1e-4 on a dart of 28 cm and 6e-4 on one of 5.6 cm,
/// against the 2e-3 from which a plane counts as lopsided.
#[test]
fn a_side_that_lies_one_paper_thickness_off_does_not_make_a_plane_lopsided() {
    let thickness = Paper::A4_80.thickness.metres();
    let largest = |handling: &Handling| {
        [handling.roll_offset, handling.yaw_offset, handling.lift_offset].map(f64::abs).into_iter().fold(0.0, f64::max)
    };
    // A dart of 28 cm with its wings raised by 10°, and the same shape a
    // fifth as large: the step is then five times as large against the plane.
    for scale in [1.0, 0.2] {
        let tilt = 10f64.to_radians();
        let on_wing = |x: f64, z: f64| [x * scale, z * scale * tilt.sin(), z * scale * tilt.cos()];
        let wing = part(&[on_wing(0.28, 0.0), on_wing(0.0, 0.0), on_wing(0.0, 0.08)], 1);
        let ballast = part(&[on_wing(0.28, 0.0), on_wing(0.14, 0.0), on_wing(0.14, 0.04)], 4);
        let deep = -0.025 * scale;
        let keel = part(&[[0.28 * scale, 0.0, 0.0], [0.22 * scale, deep, 0.0], [0.0, deep, 0.0], [0.0, 0.0, 0.0]], 2);
        // The left half is the mirror image of the right half as folded.
        let with_right = |right_wing: Part, right_ballast: Part| {
            handling(&plane(&[mirrored(&wing), right_wing, mirrored(&ballast), right_ballast, keel.clone()]))
        };
        let even = with_right(wing.clone(), ballast.clone());
        assert!(largest(&even) < 1e-9, "scale {scale}: {:e}", largest(&even));
        // The right half one thickness higher, further out, and both.
        for step in [DVec3::Y, DVec3::Z, DVec3::Y + DVec3::Z] {
            let moved = |part: &Part| Part {
                corners: part.corners.iter().map(|&corner| corner + step * thickness).collect(),
                ..part.clone()
            };
            let stepped = with_right(moved(&wing), moved(&ballast));
            eprintln!("scale {scale}, step {step}: largest offset {:.1e}", largest(&stepped));
            // Not rounding, and less than half of what counts as lopsided.
            assert!(largest(&stepped) > 1e-6, "the step changes nothing: {:e}", largest(&stepped));
            assert!(largest(&stepped) < 1e-3, "scale {scale}, step {step}: {:e}", largest(&stepped));
            assert!(!stepped.lopsided());
            assert_eq!(stepped.yaw_stability(), even.yaw_stability());
        }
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

/// The preset planes with their handling values.
fn presets() -> Vec<(String, FlightModel, Handling)> {
    let presets = corpus_planes().into_iter().filter(|plane| plane.preset);
    presets
        .map(|plane| {
            let model = FlightModel::new(&plane.geometry).expect("the presets fly");
            let handling = model.handling(&Environment::default(), &AeroParams::default());
            (plane.name, model, handling)
        })
        .collect()
}

/// A level throw with the plane at its trim angle, as the speed range of
/// the handling values assumes it.
fn level_throw(handling: &Handling, speed: f64) -> ThrowParams {
    let trim = handling.balance.trim.expect("the plane balances");
    ThrowParams { speed, elevation: Angle::ZERO, pitch_offset: trim.angle_of_attack, ..ThrowParams::default() }
}

/// The steepest climb and the steepest descent of a flight, degrees.
fn swing(trajectory: &Trajectory) -> (f64, f64) {
    let paths = trajectory.samples.iter().map(|state| (state.velocity.y / state.velocity.length()).asin().to_degrees());
    paths.fold((0.0, 0.0), |(up, down): (f64, f64), path| (up.max(path), down.max(-path)))
}

/// The speed range promises what the flight does (D24). In open air and
/// from high up, where no floor cuts the swing short: at both ends of the
/// range the path stays within the 30° of a gentle throw, give or take the
/// 5° by which the point of the range may miss the flight, and well outside
/// the range it does not. A balanced plane that takes no speed dips by more
/// than a gentle throw allows even from its level speed.
#[test]
fn the_path_of_a_preset_swings_by_30_degrees_at_the_ends_of_its_speed_range() {
    let flown = |model: &FlightModel, handling: &Handling, speed: f64| {
        let throw = ThrowParams { release_height: 500.0, ..level_throw(handling, speed) };
        let level = handling.balance.trim.and_then(|trim| trim.glide).expect("it glides").level_speed();
        // One and a half swings of the phugoid.
        let time = 1.5 * std::f64::consts::PI * 2f64.sqrt() * level / 9.80665;
        swing(&simulate(model.clone(), throw, open_air(), AeroParams::default(), time).expect("a valid throw"))
    };
    let mut with_speeds = 0;
    for (name, model, handling) in presets() {
        let Some(glide) = handling.balance.trim.and_then(|trim| trim.glide) else { continue };
        let Some(speeds) = handling.throw_speeds() else {
            if handling.balance.verdict() == BalanceVerdict::Balanced {
                let (_, down) = flown(&model, &handling, glide.level_speed());
                assert!(down > 28.0, "{name} takes no speed, but dips by only {down:.0}° from its level speed");
            }
            continue;
        };
        with_speeds += 1;
        for speed in [speeds.slowest, speeds.fastest] {
            let (up, down) = flown(&model, &handling, speed);
            assert!(up < 35.0 && down < 35.0, "{name} at {speed:.1} m/s: climbs {up:.0}°, dips {down:.0}°");
        }
        let (_, dip) = flown(&model, &handling, 0.8 * speeds.slowest);
        assert!(dip > 30.0, "{name} at 0.8 of its slowest speed dips by only {dip:.0}°");
        let (up, down) = flown(&model, &handling, 1.25 * speeds.fastest);
        assert!(up.max(down) > 30.0, "{name} at 1.25 of its fastest speed: climbs {up:.0}°, dips {down:.0}°");
        let (up, _) = flown(&model, &handling, 1.15 * speeds.loops_above);
        assert!(up > 60.0, "{name} above its looping speed climbs by only {up:.0}°");
    }
    assert!(with_speeds >= 5, "only {with_speeds} presets take a speed");
}

/// The same in the hall, where the player throws: thrown level at a speed
/// the plane takes, a preset glides and gets no tip. Thrown too slowly it
/// is told to throw faster, whether it then dives into the floor, stalls
/// as it falls or finds its glide. Thrown above its looping speed it does
/// not glide.
#[test]
fn a_preset_thrown_at_a_speed_it_takes_glides_and_gets_no_tip() {
    let report = |model: &FlightModel, handling: &Handling, speed: f64, environment: Environment| {
        let trajectory =
            simulate(model.clone(), level_throw(handling, speed), environment, AeroParams::default(), 15.0).unwrap();
        FlightReport::new(&trajectory, handling, &AeroParams::default()).expect("a flight has its release")
    };
    for (name, model, handling) in presets() {
        let Some(speeds) = handling.throw_speeds() else { continue };
        let level = handling.balance.trim.and_then(|trim| trim.glide).expect("it glides").level_speed();
        for speed in [speeds.slowest, level, speeds.fastest] {
            let report = report(&model, &handling, speed, Environment::default());
            assert_eq!((report.class, report.tip), (FlightClass::Glide, None), "{name} at {speed:.1} m/s");
        }
        let slow = report(&model, &handling, 0.8 * speeds.slowest, Environment::default());
        assert_eq!(slow.tip, Some(Tip::ThrowFaster { above: speeds.slowest }), "{name}");
        let fast = report(&model, &handling, 1.15 * speeds.loops_above, open_air());
        assert!(!matches!(fast.class, FlightClass::Glide | FlightClass::Dive), "{name}: {:?}", fast.class);
        assert!(matches!(fast.tip, Some(Tip::ThrowSlower { .. } | Tip::AddFinAtTail)), "{name}: {:?}", fast.tip);
    }
}

/// Handling may say that a small error of the release dies down only for a
/// plane that a release 3° off does not roll off: at no speed the plane
/// takes, and a plane without such speeds at its glide speed.
#[test]
fn a_preset_whose_release_error_dies_down_keeps_its_wings_near_level_at_the_speeds_it_takes() {
    let mut restoring = Vec::new();
    for (name, model, handling) in presets() {
        if handling.yaw_stability() != YawStability::Restoring {
            continue;
        }
        let glide = handling.balance.trim.and_then(|trim| trim.glide).expect("the presets glide");
        let speeds = match handling.throw_speeds() {
            Some(speeds) => vec![speeds.slowest, glide.level_speed(), speeds.fastest],
            None => vec![glide.speed],
        };
        for speed in speeds {
            let off = Angle::from_degrees(3.0);
            let throw = ThrowParams { yaw_offset: off, bank: off, ..level_throw(&handling, speed) };
            let trajectory =
                simulate(model.clone(), throw, Environment::default(), AeroParams::default(), 15.0).unwrap();
            let bank = trajectory.samples.iter().map(|state| attitude(state).2.abs()).fold(0.0, f64::max);
            let report = FlightReport::new(&trajectory, &handling, &AeroParams::default()).unwrap();
            assert!(bank < 30.0, "{name} at {speed:.1} m/s banks by {bank:.0}°");
            let swerved = matches!(report.class, FlightClass::RolledOver { .. } | FlightClass::TurnedAway { .. });
            assert!(!swerved, "{name} at {speed:.1} m/s: {:?}", report.class);
        }
        restoring.push(name);
    }
    assert!(restoring.len() >= 3, "only {restoring:?} are restoring");
}

/// A plane with two equal sides that is thrown without any error flies in
/// the plane of its throw; nothing in the model pushes it out. Rounding
/// does: the sides of a folded plane are equal to about 1e-17 m, and a
/// plane on which a small error grows multiplies that, The Stable by ten
/// every tenth of a second. So the first half second of a clean throw
/// shows side motion of the size of rounding, and what comes later in the
/// flight of such a plane depends on the last digit of a sum (D25: the
/// game must not throw without an error).
///
/// One preset, Suzanne, has sides that differ by more than rounding: two
/// of its flaps overlap, so one layer lies a paper thickness beside its
/// mirror image, as with real paper. Its offsets are about 1e-5 where the
/// others have 1e-13, far from lopsided, and it leaves the plane of its
/// throw by a third of a millimetre in the half second.
#[test]
fn a_clean_throw_of_a_preset_stays_in_its_plane_to_rounding_for_half_a_second() {
    let mut equal_sided = 0;
    for (name, model, handling) in presets() {
        let throw = ThrowParams { speed: 15.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let flight = simulate(model, throw, open_air(), AeroParams::default(), 0.5).expect("a valid throw");
        let beside = flight.samples.iter().map(|state| state.position.z.abs()).fold(0.0, f64::max);
        let bank = flight.samples.iter().map(|state| attitude(state).2.abs()).fold(0.0, f64::max);
        let offset = [handling.roll_offset, handling.yaw_offset, handling.lift_offset].map(f64::abs);
        let offset = offset.into_iter().fold(0.0, f64::max);
        eprintln!("{name}: largest offset {offset:.1e}, {beside:.1e} m beside, banked by {bank:.1e}°");
        if offset < 1e-9 {
            equal_sided += 1;
            assert!(beside < 1e-9 && bank < 1e-6, "{name}: {beside:e} m beside, banked by {bank:e}°");
        } else {
            assert!(!handling.lopsided() && beside < 1e-3 && bank < 0.1, "{name}: {beside:e} m, {bank:e}°");
        }
    }
    assert!(equal_sided >= 7, "only {equal_sided} presets have sides that are equal to rounding");
}

/// D36: the verdict follows the side of the flattest glide on which the
/// plane balances, not the steepness of its glide alone. A plane balanced
/// close to its stall glides steeply too, but slowly, and weight in front
/// mends it. Checked against the polar of every corpus plane; trims within
/// 1° of the flattest glide are too close to call at the 0.5° steps of the
/// polar.
#[test]
fn a_plane_balanced_on_the_slow_side_of_its_flattest_glide_is_tail_heavy() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let mut checked = 0;
    for plane in corpus_planes() {
        let model = FlightModel::new(&plane.geometry).expect("the corpus planes can fly");
        let balance = model.handling(&environment, &params).balance;
        let (Some(trim), Some(stall)) = (balance.trim, balance.stall_angle) else { continue };
        let Some(glide) = trim.glide else { continue };
        let angles: Vec<Angle> =
            (0..=(4.0 * stall.degrees()) as i32).map(|k| Angle::from_degrees(0.5 * k as f64)).collect();
        let polar = model.polar(&environment, &params, glide.speed, &angles);
        let best = polar.best_glide().expect("a polar with points").angle_of_attack.degrees();
        let trimmed = trim.angle_of_attack.degrees();
        let name = &plane.name;
        match balance.verdict() {
            BalanceVerdict::Balanced => assert!(glide.descent.degrees() < 30.0, "{name}"),
            BalanceVerdict::TailHeavy => assert!(trimmed > best - 1.0, "{name}: {trimmed}° against {best}°"),
            BalanceVerdict::NoseHeavy => assert!(trimmed < best + 1.0, "{name}: {trimmed}° against {best}°"),
        }
        checked += 1;
    }
    assert!(checked > 20, "{checked}");
    let layered =
        corpus_planes().into_iter().find(|plane| plane.name == "glider_layered_leading_edge").expect("in the corpus");
    assert_eq!(handling(&layered.geometry).balance.verdict(), BalanceVerdict::TailHeavy);
}

/// An upright panel of 20 cm by 5 cm: nothing lifts it, whatever its angle
/// of attack. Rounding must not make lift of it.
fn upright_panel() -> PlaneGeometry {
    plane(&[part(&[[0.2, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.05, 0.0], [0.2, 0.05, 0.0]], 2)])
}

/// A plane without lift has no stall, no trim, no glide and no speeds, and
/// the verdict names its fault the way a plane that glides no flatter than
/// it falls has it: nose-heavy. Its flight gets a report with finite
/// numbers, and no tip about a balance it does not have.
#[test]
fn a_plane_without_lift_has_no_glide_and_no_tip_about_its_balance() {
    let plane = upright_panel();
    let handling = handling(&plane);
    let balance = handling.balance;
    assert_eq!((balance.stall_angle, balance.neutral_point, balance.trim), (None, None, None));
    assert_eq!(balance.verdict(), BalanceVerdict::NoseHeavy);
    assert_eq!((handling.stall_speed, handling.throw_speeds(), handling.lift_in_use()), (None, None, None));
    let numbers = [handling.yaw_stiffness, handling.sideslip_stiffness, handling.pull_up, handling.drag_from_lift];
    assert!(numbers.iter().all(|number| number.is_finite()), "{handling:?}");
    let throw = ThrowParams { speed: 5.0, ..ThrowParams::default() };
    let model = FlightModel::new(&plane).expect("a panel can fly");
    let trajectory =
        simulate(model, throw, Environment::default(), AeroParams::default(), 10.0).expect("a valid throw");
    let report = FlightReport::new(&trajectory, &handling, &AeroParams::default()).expect("a flight");
    let flown = report.numbers;
    assert!([flown.distance, flown.flown, flown.beside, flown.time_aloft].iter().all(|n| n.is_finite()), "{report:?}");
    assert!(flown.flown < 20.0 && flown.time_aloft < 10.0, "{report:?}");
    assert!(!matches!(report.tip, Some(Tip::MoveWeightForward | Tip::BendTrailingEdgeUp)), "{report:?}");
}

/// Where the simulation refuses the release that asks how a plane answers a
/// small error, no flight says so: `NotFlown`, and nothing kept the plane
/// level. Gravity ten thousand times the standard makes the glide of the
/// plate a hundred times as fast, beyond the fastest throw.
#[test]
fn a_plane_whose_release_the_simulation_refuses_has_no_bank_after_an_error() {
    let model = FlightModel::new(&weighted_plate(4)).expect("the plate can fly");
    let heavy = Environment { gravity: 1e4 * Environment::default().gravity, ..Environment::default() };
    let handling = model.handling(&heavy, &AeroParams::default());
    let glide = handling.balance.trim.and_then(|trim| trim.glide).expect("the plate glides");
    assert!(glide.speed > MAX_THROW_SPEED, "{glide:?}");
    assert_eq!(handling.bank_after_error, BankAfterError::NotFlown);
    assert_eq!(handling.yaw_stability(), YawStability::Diverging);
    assert!(matches!(self::handling(&weighted_plate(4)).bank_after_error, BankAfterError::Flown(_)));
}

/// A plane with no length has no static margin: the margin is a share of
/// the length.
#[test]
fn a_plane_without_length_has_no_static_margin() {
    let balance = Balance {
        nose: 0.1,
        tail: 0.1,
        center_of_mass: 0.1,
        neutral_point: Some(0.05),
        stall_angle: Some(Angle::from_degrees(20.0)),
        trim: None,
    };
    assert_eq!(balance.static_margin(), None);
    assert!(Balance { nose: 0.2, ..balance }.static_margin().is_some_and(f64::is_finite));
}

/// The glide of the trim is the glide at the trim's own angle of attack:
/// lift over drag at that angle, from the polar at the speed of the glide.
/// The friction differs a little between the speed of the last pass and the
/// speed of the glide; 0.01° covers that.
#[test]
fn the_glide_of_the_trim_belongs_to_its_angle() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    for plane in corpus_planes() {
        let model = FlightModel::new(&plane.geometry).expect("the corpus planes can fly");
        let Some(trim) = model.handling(&environment, &params).balance.trim else { continue };
        let Some(glide) = trim.glide else { continue };
        let polar = model.polar(&environment, &params, glide.speed, &[trim.angle_of_attack]);
        let point = &polar.points[0];
        let descent = point.drag.total().atan2(point.lift.total()).to_degrees();
        let name = &plane.name;
        assert!((descent - glide.descent.degrees()).abs() < 0.01, "{name}: {descent}° against {glide:?}");
    }
}
