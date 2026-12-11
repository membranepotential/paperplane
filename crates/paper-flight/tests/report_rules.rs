//! The rules that name a flight (decision D20), on made-up flights: one per
//! class, and one on each side of every bound. A made-up flight prescribes
//! the direction of flight and the attitude at every moment; no force acts
//! in it. `tests/report.rs` applies the same rules to simulated flights.

use paper_flight::structure::Member;
use paper_flight::{
    AeroParams, Balance, BalanceVerdict, BankAfterError, Ending, FlightClass, FlightEvent, FlightReport, FoldUp, Glide,
    Handling, Landing, Obstacle, PHYSICS_DT, Sideways, SpeedRange, Strain, ThrowParams, Tip, Trajectory, Trim,
};
use paper_geom::{Angle, DVec3};
use proptest::prelude::*;

/// A glider that stalls at 25°, balances at 5° and glides at 4 m/s on a
/// path 14° below the horizon. It keeps its angle of attack and its drag
/// coefficient whatever its path does. For the speeds it takes see
/// [`speeds`]. Both sides are alike, and a small error of the release dies
/// down.
fn glider() -> Handling {
    let glide = Glide { speed: 4.0, descent: Angle::from_degrees(14.0) };
    let trim = Trim { angle_of_attack: Angle::from_degrees(5.0), glide: Some(glide), neutral_point: Some(0.10) };
    Handling {
        balance: Balance {
            nose: 0.20,
            tail: 0.0,
            center_of_mass: 0.12,
            neutral_point: Some(0.10),
            stall_angle: Some(Angle::from_degrees(25.0)),
            trim: Some(trim),
        },
        stall_speed: Some(2.5),
        yaw_stiffness: 1e-4,
        sideslip_stiffness: 1e-4,
        roll_offset: 0.0,
        yaw_offset: 0.0,
        lift_offset: 0.0,
        bank_after_error: BankAfterError::Flown(Angle::from_degrees(3.0)),
        pull_up: 1.0,
        drag_from_lift: 0.0,
        gravity: GRAVITY,
    }
}

/// m/s².
const GRAVITY: f64 = 9.80665;

/// The height of the hand at release, metres.
const HAND: f64 = 1.8;

/// The speeds the glider takes.
fn speeds() -> SpeedRange {
    glider().throw_speeds().expect("the glider takes some speeds")
}

/// The glider with a glide of 25°: balanced, but the dip that leads into
/// that glide is steeper than 30° from every level throw.
fn swinging() -> Handling {
    let glider = glider();
    let glide = Glide { speed: 4.0, descent: Angle::from_degrees(25.0) };
    let trim = Trim { glide: Some(glide), ..glider.balance.trim.expect("the glider balances") };
    Handling { balance: Balance { trim: Some(trim), ..glider.balance }, ..glider }
}

/// The glider with its weight too far back: it balances nowhere.
fn tail_heavy() -> Handling {
    let glider = glider();
    Handling { balance: Balance { trim: None, ..glider.balance }, ..glider }
}

/// The glider balanced so far back that it balances at 30° and comes down
/// at 40°, above the angle of its flattest glide.
fn trimmed_near_its_stall() -> Handling {
    let glider = glider();
    let glide = Glide { speed: 3.0, descent: Angle::from_degrees(40.0) };
    let trim = Trim { angle_of_attack: Angle::from_degrees(24.0), glide: Some(glide), neutral_point: Some(0.10) };
    Handling { balance: Balance { trim: Some(trim), ..glider.balance }, ..glider }
}

/// The glider with nothing that lifts it.
fn without_lift() -> Handling {
    let glider = glider();
    let balance = Balance { neutral_point: None, stall_angle: None, trim: None, ..glider.balance };
    Handling { balance, stall_speed: None, ..glider }
}

/// The glider balanced so far forward that it comes down at 60°.
fn nose_heavy() -> Handling {
    let glider = glider();
    let glide = Glide { speed: 9.0, descent: Angle::from_degrees(60.0) };
    let trim = Trim { angle_of_attack: Angle::from_degrees(0.5), glide: Some(glide), neutral_point: Some(0.10) };
    Handling { balance: Balance { trim: Some(trim), ..glider.balance }, ..glider }
}

/// The direction of flight and the attitude of a made-up flight at one
/// moment, in degrees, and the speed in m/s.
#[derive(Debug, Clone, Copy)]
struct Pose {
    speed: f64,
    /// Course to the right of the hall's axis.
    heading: f64,
    /// Path above the horizon.
    climb: f64,
    /// Nose above the path.
    attack: f64,
    /// Roll to the right.
    bank: f64,
}

/// The glider in its glide.
const GLIDING: Pose = Pose { speed: 4.0, heading: 0.0, climb: -14.0, attack: 5.0, bank: 0.0 };

/// 0 before `from`, 1 after `to`, a straight ramp between.
fn ramp(time: f64, from: f64, to: f64) -> f64 {
    ((time - from) / (to - from)).clamp(0.0, 1.0)
}

/// 0 outside `from..to`, 1 in the middle, straight ramps between.
fn bump(time: f64, from: f64, to: f64) -> f64 {
    let middle = (from + to) / 2.0;
    ramp(time, from, middle) - ramp(time, middle, to)
}

/// A flight of `duration` seconds that follows `pose`, recorded at every
/// physics step, released 100 m up and not ended.
fn flight(duration: f64, pose: impl Fn(f64) -> Pose) -> Trajectory {
    flight_from(100.0, duration, pose)
}

/// The same, released `height` metres up.
fn flight_from(height: f64, duration: f64, pose: impl Fn(f64) -> Pose) -> Trajectory {
    let steps = (duration / PHYSICS_DT).round() as usize;
    let mut position = DVec3::new(0.0, height, 0.0);
    let samples = (0..=steps)
        .map(|step| {
            let pose = pose(step as f64 * PHYSICS_DT);
            let throw = ThrowParams {
                speed: pose.speed,
                heading: Angle::from_degrees(pose.heading),
                elevation: Angle::from_degrees(pose.climb),
                pitch_offset: Angle::from_degrees(pose.attack),
                bank: Angle::from_degrees(pose.bank),
                yaw_offset: Angle::from_degrees(0.0),
                spin: DVec3::ZERO,
                release_height: 0.0,
            };
            let mut state = throw.release();
            state.position = position;
            position += state.velocity * PHYSICS_DT;
            state
        })
        .collect();
    Trajectory { sample_interval: PHYSICS_DT, samples, ending: None, strains: Vec::new() }
}

/// The flight ended where it is, by touching `obstacle`.
fn touched(mut flight: Trajectory, obstacle: Obstacle) -> Trajectory {
    let point = flight.samples.last().expect("a release").position;
    let landing = Landing { time: flight.duration(), point, distance: point.x, obstacle };
    flight.ending = Some(Ending::Landed(landing));
    flight
}

fn landed(flight: Trajectory) -> Trajectory {
    touched(flight, Obstacle::Floor)
}

fn report(flight: &Trajectory, handling: &Handling) -> FlightReport {
    FlightReport::new(flight, handling, &AeroParams::default()).expect("a flight with samples")
}

fn class(flight: &Trajectory) -> FlightClass {
    report(flight, &glider()).class
}

/// Every `step`-th sample and the last one.
fn thinned(flight: &Trajectory, step: usize) -> Trajectory {
    let mut samples: Vec<_> = flight.samples.iter().copied().step_by(step).collect();
    if !(flight.samples.len() - 1).is_multiple_of(step) {
        samples.extend(flight.samples.last());
    }
    Trajectory { sample_interval: flight.sample_interval * step as f64, samples, ..flight.clone() }
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn a_steady_glide_is_a_glide_and_needs_no_tip() {
    let report = report(&landed(flight(3.0, |_| GLIDING)), &glider());
    assert_eq!(report.class, FlightClass::Glide);
    assert_eq!(report.tip, None);
    assert_eq!(report.events, [FlightEvent::Touched { time: 3.0, obstacle: Obstacle::Floor }]);
}

#[test]
fn the_numbers_of_a_straight_glide_are_those_of_its_path() {
    let numbers = report(&landed(flight(3.0, |_| GLIDING)), &glider()).numbers;
    let (along, down) = (12.0 * 14f64.to_radians().cos(), 12.0 * 14f64.to_radians().sin());
    assert!(close(numbers.time_aloft, 3.0, 1e-12));
    assert!(close(numbers.distance, along, 1e-9) && close(numbers.flown, along, 1e-9), "{numbers:?}");
    assert!(close(numbers.beside, 0.0, 1e-9));
    assert!(close(numbers.greatest_height, 100.0, 1e-12));
    assert!(close(numbers.glide_ratio.expect("it came down"), along / down, 1e-9));
    for moment in [numbers.release, numbers.end] {
        assert!(close(moment.speed, 4.0, 1e-12));
        assert!(close(moment.angle_of_attack.degrees(), 5.0, 1e-9));
        assert!(close(moment.climb.degrees(), -14.0, 1e-9));
    }
}

#[test]
fn a_flight_that_ends_to_the_right_of_the_line_of_the_throw_has_a_positive_beside() {
    // Thrown 20° to the right of the hall's axis, then turning 10° further.
    let turning = |time: f64| Pose { heading: 20.0 + 10.0 * ramp(time, 0.0, 1.0), ..GLIDING };
    let numbers = report(&landed(flight(3.0, turning)), &glider()).numbers;
    assert!(numbers.beside > 0.5, "{numbers:?}");
    let straight = report(&landed(flight(3.0, |_| Pose { heading: 20.0, ..GLIDING })), &glider()).numbers;
    assert!(close(straight.beside, 0.0, 1e-9), "the line of the throw follows the throw: {straight:?}");
}

/// A made-up flight that falls: from `speed` the plane speeds up by 6 m/s
/// while its path turns from `from` to `to` degrees, in `duration`
/// seconds, released from the hand.
fn falling(speed: f64, from: f64, to: f64, duration: f64) -> Trajectory {
    landed(flight_from(HAND, duration, move |time| Pose {
        speed: speed + 6.0 * ramp(time, 0.0, duration),
        climb: from + (to - from) * ramp(time, 0.0, duration),
        ..GLIDING
    }))
}

/// Released level from the hand at `speed`, the path turns 70° down in
/// 0.6 s.
fn nose_over_level(speed: f64) -> Trajectory {
    nose_over(speed, 0.0)
}

/// Released from the hand at `speed` on a path `from` degrees up, the path
/// turns to 70° down in 0.6 s.
fn nose_over(speed: f64, from: f64) -> Trajectory {
    landed(flight_from(HAND, 0.6, move |time| Pose {
        speed,
        climb: from - (70.0 + from) * ramp(time, 0.0, 0.6),
        ..GLIDING
    }))
}

/// The share of its weight the air carried in a made-up flight, worked out
/// here as D36 defines it: one less the steady downward acceleration that
/// takes a stone thrown the same way to the same height in the same time,
/// over gravity.
fn carried(flight: &Trajectory) -> f64 {
    let (first, last) = (flight.samples[0], *flight.samples.last().expect("a release"));
    let time = flight.duration();
    1.0 - 2.0 * (first.position.y - last.position.y + first.velocity.y * time) / (time * time * GRAVITY)
}

/// D36: a dive comes down steeply and fast. A path that ends steep after a
/// flight in which the air carried the plane is the end of an arc.
#[test]
fn a_flight_that_ends_steeply_and_fell_more_than_it_flew_is_a_dive() {
    // Falls for a second and ends 50° down: the air carried little.
    let fell = falling(4.0, 0.0, -50.0, 1.0);
    assert!(carried(&fell) < 0.4, "{}", carried(&fell));
    assert_eq!(class(&fell), FlightClass::Dive);
    // The same fall that ends 25° down is no dive: it is not steep.
    assert_eq!(class(&falling(4.0, 0.0, -25.0, 1.0)), FlightClass::Glide);
    // Glides for two and a half seconds, then turns down to 50°: carried.
    let arc = landed(flight_from(HAND, 3.0, |time| Pose { climb: -14.0 - 36.0 * ramp(time, 2.5, 3.0), ..GLIDING }));
    assert!(carried(&arc) > 0.9, "{}", carried(&arc));
    assert_eq!(class(&arc), FlightClass::Glide);
    // Into the floor at 65°: a dive whatever came before.
    let steep = landed(flight_from(HAND, 3.0, |time| Pose { climb: -14.0 - 51.0 * ramp(time, 2.5, 3.0), ..GLIDING }));
    assert_eq!(class(&steep), FlightClass::Dive);
}

/// D36: the class reads the path alone. Before, a path that ended between
/// 30° and 45° down was a glide or a dive by whether the release speed lay
/// inside the speeds the plane takes.
#[test]
fn the_class_of_a_path_does_not_depend_on_the_speeds_the_plane_takes() {
    let speeds = speeds();
    let ending_at_35 =
        |speed: f64| landed(flight(2.0, move |time| Pose { speed, climb: -35.0 * ramp(time, 0.0, 1.0), ..GLIDING }));
    for speed in [speeds.slowest - 0.05, speeds.slowest + 0.05, speeds.fastest - 0.05, speeds.fastest + 0.05, 8.0] {
        for handling in [glider(), nose_heavy(), swinging(), tail_heavy()] {
            assert_eq!(report(&ending_at_35(speed), &handling).class, FlightClass::Glide, "{speed} m/s");
        }
        let fell = falling(speed, 0.0, -50.0, 1.0);
        assert_eq!(report(&fell, &glider()).class, report(&fell, &swinging()).class, "{speed} m/s");
    }
}

/// A throw that was too slow began with a fall, even if the plane then
/// found its glide. A throw outside the speeds the plane takes gets a speed
/// tip only where the plane's own numbers carry a throw at that speed
/// further than this one went (D36).
#[test]
fn a_glide_gets_a_speed_tip_only_where_the_named_speed_carries_further() {
    let (glider, speeds) = (glider(), speeds());
    let glide = |speed: f64, duration: f64| landed(flight_from(HAND, duration, move |_| Pose { speed, ..GLIDING }));
    // Thrown too slowly and down soon.
    let slow = report(&glide(2.0, 1.5), &glider);
    assert_eq!((slow.class, slow.tip), (FlightClass::Glide, Some(Tip::ThrowFaster { above: speeds.slowest })));
    // A plane without speeds has no speed to name.
    assert_eq!(report(&glide(2.0, 1.5), &swinging()).tip, None);
    // Thrown so fast that the glider's own numbers send it over the top,
    // and down soon: a throw at the fastest speed it takes carries further.
    let fast = 14.0;
    assert_eq!(glider.reach(fast, Angle::from_degrees(GLIDING.climb), HAND), None);
    let short = report(&glide(fast, 0.5), &glider);
    assert_eq!((short.class, short.tip), (FlightClass::Glide, Some(Tip::ThrowSlower { below: Some(speeds.fastest) })));
    // The same throw down late: further than a throw at the fastest speed.
    // No tip sends the player to fly shorter.
    let far = report(&glide(fast, 3.0), &glider);
    let at_fastest = glider.reach(speeds.fastest, far.numbers.release.climb, HAND);
    assert!(at_fastest.is_some_and(|reach| reach < far.numbers.flown), "{at_fastest:?} {}", far.numbers.flown);
    assert_eq!((far.class, far.tip), (FlightClass::Glide, None));
}

#[test]
fn the_tip_for_a_dive_looks_at_the_plane_first_and_then_at_the_throw() {
    let speeds = speeds();
    // The plane: it glides no flatter, or it swings too far around its glide.
    assert_eq!(report(&nose_over_level(2.0), &nose_heavy()).tip, Some(Tip::BendTrailingEdgeUp));
    assert_eq!(report(&nose_over_level(2.0), &swinging()).tip, Some(Tip::MoveWeightForward));
    // The throw: its speed before its direction.
    assert_eq!(report(&nose_over_level(2.0), &glider()).tip, Some(Tip::ThrowFaster { above: speeds.slowest }));
    // Too fast: by the glider's own numbers, a level throw at 12 m/s goes
    // over the top. One a little too fast would carry further than one at
    // the fastest speed it takes, and gets the tip for a plain dive.
    assert_eq!(report(&nose_over_level(12.0), &glider()).tip, Some(Tip::ThrowSlower { below: Some(speeds.fastest) }));
    assert_eq!(report(&nose_over_level(6.5), &glider()).tip, Some(Tip::BendTrailingEdgeUp));
    assert_eq!(report(&nose_over(4.0, 40.0), &glider()).tip, Some(Tip::ThrowFlatter));
    // Nothing wrong with the plane's balance or the throw: it needs more lift.
    assert_eq!(report(&nose_over_level(4.0), &glider()).tip, Some(Tip::BendTrailingEdgeUp));
    // A plane that uses little of its lift and is thrown too slowly is told
    // to throw faster all the same: it is balanced, so it glides once it
    // has its speed.
    let little_lift = Handling { stall_speed: Some(1.5), ..glider() };
    assert!(matches!(report(&nose_over_level(2.0), &little_lift).tip, Some(Tip::ThrowFaster { .. })));
}

/// D26 and D36: the balance verdict decides for every class. A tail-heavy
/// plane that dives is not told to bend its trailing edge up, a nose-heavy
/// one that stalls or tumbles is not told to move weight forward: the
/// verdict's own mend comes first.
#[test]
fn no_tip_moves_the_balance_against_the_verdict() {
    let dive = nose_over_level(4.0);
    for handling in [tail_heavy(), trimmed_near_its_stall()] {
        assert_eq!(handling.balance.verdict(), BalanceVerdict::TailHeavy);
        let report = report(&dive, &handling);
        assert_eq!((report.class, report.tip), (FlightClass::Dive, Some(Tip::MoveWeightForward)));
    }
    let nose_heavy = nose_heavy();
    let stalled = report(&landed(flight(3.0, pitching_up(45.0))), &nose_heavy);
    assert_eq!((stalled.class, stalled.tip), (FlightClass::StallAndRecovery, Some(Tip::BendTrailingEdgeUp)));
    let tumbled = report(&landed(flight(3.0, tumbling(1.0))), &nose_heavy);
    assert_eq!(tumbled.tip, Some(Tip::BendTrailingEdgeUp), "{tumbled:?}");
    // The two tips that move the balance, and the verdicts they contradict.
    assert!(Tip::MoveWeightForward.contradicts(BalanceVerdict::NoseHeavy));
    assert!(Tip::BendTrailingEdgeUp.contradicts(BalanceVerdict::TailHeavy));
    assert!(!Tip::MoveWeightForward.contradicts(BalanceVerdict::TailHeavy));
    assert!(!Tip::BendTrailingEdgeUp.contradicts(BalanceVerdict::Balanced));
    assert!(!Tip::ThrowFlatter.contradicts(BalanceVerdict::NoseHeavy));
}

/// A plane without lift has no balance to mend: no tip about its weight or
/// its trailing edge, whatever it did.
#[test]
fn a_plane_without_lift_gets_no_tip_about_its_balance() {
    let without_lift = without_lift();
    assert_eq!(without_lift.balance.verdict(), BalanceVerdict::NoseHeavy);
    for flown in [nose_over_level(4.0), landed(flight(3.0, tumbling(1.0))), landed(flight(3.0, pitching_up(45.0)))] {
        let report = report(&flown, &without_lift);
        assert!(!matches!(report.tip, Some(Tip::MoveWeightForward | Tip::BendTrailingEdgeUp)), "{report:?}");
    }
}

/// The angle of attack rises from 5° to `peak` and falls back, between the
/// first and the second second.
fn pitching_up(peak: f64) -> impl Fn(f64) -> Pose {
    move |time| Pose { attack: 5.0 + (peak - 5.0) * bump(time, 1.0, 2.0), ..GLIDING }
}

#[test]
fn a_stall_begins_at_the_stall_angle_and_ends_six_degrees_below_it() {
    assert_eq!(class(&landed(flight(3.0, pitching_up(24.0)))), FlightClass::Glide);
    let report = report(&landed(flight(3.0, pitching_up(45.0))), &glider());
    assert_eq!(report.class, FlightClass::StallAndRecovery);
    // 5° to 45° in half a second: 25° after a quarter of a second, and back
    // down at 19° after 0.825 s.
    let [FlightEvent::Stalled { time: stalled }, FlightEvent::Recovered { time: recovered }, _] = report.events[..]
    else {
        panic!("{:?}", report.events)
    };
    assert!(close(stalled, 1.25, 0.0051) && close(recovered, 1.825, 0.0051), "{stalled} {recovered}");
}

#[test]
fn a_plane_that_hovers_around_its_stall_angle_stalls_once() {
    // Up to 30°, then between 21° and 29° four times a second.
    let hovering = |time: f64| {
        let swing = if time > 1.0 { 4.0 * (std::f64::consts::TAU * 4.0 * time).sin() } else { 0.0 };
        Pose { attack: 5.0 + 20.0 * ramp(time, 0.5, 1.0) + swing, ..GLIDING }
    };
    assert_eq!(class(&landed(flight(3.0, hovering))), FlightClass::StallAndDrop);
}

#[test]
fn stalls_are_counted() {
    let twice = |time: f64| Pose { attack: 5.0 + 40.0 * (bump(time, 0.5, 1.5) + bump(time, 2.0, 3.0)), ..GLIDING };
    assert_eq!(class(&landed(flight(3.5, twice))), FlightClass::RepeatedStalls { stalls: 2 });
    let stays_up = |time: f64| Pose { attack: 5.0 + 40.0 * ramp(time, 0.5, 1.0), ..GLIDING };
    assert_eq!(class(&landed(flight(3.0, stays_up))), FlightClass::StallAndDrop);
}

#[test]
fn the_tip_for_a_stall_looks_at_the_plane_first_and_then_at_the_throw() {
    let stalling =
        |speed: f64, climb: f64| landed(flight(3.0, move |time| Pose { speed, climb, ..pitching_up(45.0)(time) }));
    assert_eq!(report(&stalling(8.0, 40.0), &tail_heavy()).tip, Some(Tip::MoveWeightForward));
    let Some(Tip::ThrowSlower { below: Some(below) }) = report(&stalling(8.0, 40.0), &glider()).tip else {
        panic!("thrown too fast")
    };
    assert!(close(below, speeds().fastest, 1e-12));
    assert_eq!(report(&stalling(4.0, 40.0), &glider()).tip, Some(Tip::ThrowFlatter));
    assert!(matches!(report(&stalling(2.0, 0.0), &glider()).tip, Some(Tip::ThrowFaster { .. })));
    // Nothing wrong with the throw: the plane balances too close to its stall.
    assert_eq!(report(&stalling(4.0, 0.0), &glider()).tip, Some(Tip::MoveWeightForward));
}

/// The path turns upward and over by `turns` turns in two seconds; the nose
/// leads all the way.
fn looping(turns: f64) -> impl Fn(f64) -> Pose {
    move |time| Pose { climb: 360.0 * turns * ramp(time, 0.5, 2.5), ..GLIDING }
}

/// The plane turns nose over tail by `turns` turns in two seconds while it
/// keeps moving along a straight path.
fn tumbling(turns: f64) -> impl Fn(f64) -> Pose {
    move |time| Pose { attack: 5.0 + 360.0 * turns * ramp(time, 0.5, 2.5), ..GLIDING }
}

#[test]
fn a_plane_that_goes_over_the_top_nose_first_has_looped() {
    let report = report(&landed(flight(3.0, looping(1.0))), &glider());
    assert_eq!(report.class, FlightClass::Loop { loops: 1 });
    // Three quarters of the way round after 1.5 of the 2 seconds.
    let [FlightEvent::Looped { time }, _] = report.events[..] else { panic!("{:?}", report.events) };
    assert!(close(time, 2.0, 0.0051), "{time}");
    assert_eq!(class(&landed(flight(3.0, looping(0.7)))), FlightClass::Dive, "it never came over the top");
    assert_eq!(class(&landed(flight(3.0, looping(-1.0)))), FlightClass::Loop { loops: 1 }, "an outside loop");
    assert_eq!(class(&landed(flight(3.0, looping(3.0)))), FlightClass::Loop { loops: 3 });
    assert_eq!(class(&landed(flight(3.0, looping(2.7)))), FlightClass::Loop { loops: 2 });
}

#[test]
fn a_plane_that_turns_over_and_flies_tail_first_on_the_way_has_tumbled() {
    let report = report(&landed(flight(3.0, tumbling(1.0))), &glider());
    assert_eq!(report.class, FlightClass::Tumble { turns: 1 });
    // Three quarters of the way round after 1.5 of the 2 seconds.
    let tumbled = report.events.iter().find(|event| matches!(event, FlightEvent::TumbledOver { .. }));
    assert!(tumbled.is_some_and(|event| close(event.time(), 2.0, 0.0051)), "{:?}", report.events);
    assert_eq!(report.tip, Some(Tip::MoveWeightForward));
    assert_eq!(class(&landed(flight(3.0, tumbling(4.0)))), FlightClass::Tumble { turns: 4 });
    assert_eq!(class(&landed(flight(3.0, tumbling(-1.0)))), FlightClass::Tumble { turns: 1 });
    // Not far enough round: the nose went up, over, and the plane fell
    // back. It stalled and stayed so.
    assert_eq!(class(&landed(flight(3.0, tumbling(0.7)))), FlightClass::StallAndDrop);
}

#[test]
fn rocking_back_and_forth_is_no_turn_over() {
    // The nose swings 100° up and 100° down, four times.
    let rocking = |time: f64| Pose { attack: 100.0 * (std::f64::consts::TAU * time).sin(), ..GLIDING };
    assert!(matches!(class(&landed(flight(4.0, rocking))), FlightClass::RepeatedStalls { .. }));
}

#[test]
fn a_plane_that_loops_and_tumbles_is_named_after_what_it_did_more_often() {
    let both =
        |time: f64| Pose { climb: 720.0 * ramp(time, 0.5, 2.5), attack: 5.0 + 360.0 * ramp(time, 3.0, 4.0), ..GLIDING };
    assert_eq!(class(&landed(flight(4.5, both))), FlightClass::Loop { loops: 2 });
    let more_tumbles =
        |time: f64| Pose { climb: 360.0 * ramp(time, 0.5, 1.5), attack: 5.0 + 720.0 * ramp(time, 2.0, 4.0), ..GLIDING };
    assert_eq!(class(&landed(flight(4.5, more_tumbles))), FlightClass::Tumble { turns: 2 });
}

/// The plane rolls to `bank` degrees between the first and the second second.
fn rolling(bank: f64) -> impl Fn(f64) -> Pose {
    move |time| Pose { bank: bank * ramp(time, 1.0, 2.0), ..GLIDING }
}

#[test]
fn a_plane_that_rolls_onto_a_wing_tip_has_rolled_over() {
    let report = report(&landed(flight(3.0, rolling(120.0))), &glider());
    assert_eq!(report.class, FlightClass::RolledOver { direction: Sideways::Right });
    // 90° of the 120° after three quarters of the second. The plane rolls
    // about its path, which lies 5° off its own axis, so "up" needs a
    // little longer around that axis.
    let [FlightEvent::RolledOver { time, direction: Sideways::Right }, _] = report.events[..] else {
        panic!("{:?}", report.events)
    };
    assert!(close(time, 1.75, 0.02), "{time}");
    assert_eq!(class(&landed(flight(3.0, rolling(-120.0)))), FlightClass::RolledOver { direction: Sideways::Left });
    assert_eq!(class(&landed(flight(3.0, rolling(85.0)))), FlightClass::Glide);
    assert_eq!(class(&landed(flight(3.0, rolling(400.0)))), FlightClass::RolledOver { direction: Sideways::Right });
}

/// The course turns by `turn` degrees in the last quarter second of a
/// flight of three seconds: too late to carry the plane far from the line.
fn turning_late(turn: f64) -> impl Fn(f64) -> Pose {
    move |time| Pose { heading: turn * ramp(time, 2.75, 3.0), ..GLIDING }
}

#[test]
fn a_course_that_turns_45_degrees_has_turned_away() {
    let report = report(&landed(flight(3.0, turning_late(50.0))), &glider());
    let FlightClass::TurnedAway { direction: Sideways::Right, turn } = report.class else {
        panic!("{:?}", report.class)
    };
    assert!(close(turn.degrees(), 50.0, 1e-6));
    assert!(matches!(report.events[..], [FlightEvent::TurnedAway { direction: Sideways::Right, .. }, _]));
    let left = class(&landed(flight(3.0, turning_late(-50.0))));
    assert!(matches!(left, FlightClass::TurnedAway { direction: Sideways::Left, .. }), "{left:?}");
    assert_eq!(class(&landed(flight(3.0, turning_late(40.0)))), FlightClass::Glide);
    // A spiral: two full circles.
    let spiral = class(&landed(flight(3.0, |time| Pose { heading: 240.0 * time, ..GLIDING })));
    let FlightClass::TurnedAway { turn, .. } = spiral else { panic!("{spiral:?}") };
    assert!(close(turn.degrees(), 720.0, 1e-6));
}

#[test]
fn a_flight_that_ends_far_beside_the_line_of_the_throw_has_turned_away() {
    // The course turns by a few degrees right after the release and stays.
    let drifting = |turn: f64, duration: f64| {
        landed(flight(duration, move |time| Pose { heading: turn * ramp(time, 0.0, 0.1), ..GLIDING }))
    };
    // 12° off: 21 % of the distance.
    let far = class(&drifting(12.0, 5.0));
    let FlightClass::TurnedAway { direction: Sideways::Right, turn } = far else { panic!("{far:?}") };
    assert!(close(turn.degrees(), 12.0, 1e-6));
    assert!(matches!(class(&drifting(-12.0, 5.0)), FlightClass::TurnedAway { direction: Sideways::Left, .. }));
    // 6° off: 10 % of the distance.
    assert_eq!(class(&drifting(6.0, 5.0)), FlightClass::Glide);
    // 12° off, and the flight ends 0.8 m beside the line: less than an arm's length.
    assert_eq!(class(&drifting(12.0, 1.0)), FlightClass::Glide);
}

#[test]
fn the_tip_for_a_swerve_looks_at_the_plane_first_and_then_at_the_throw() {
    let rolled = |speed: f64| landed(flight(3.0, move |time| Pose { speed, ..rolling(120.0)(time) }));
    let glider = glider();
    let lopsided = Handling { roll_offset: 0.01, sideslip_stiffness: -1e-4, ..glider };
    let diverging = Handling { sideslip_stiffness: -1e-4, ..glider };
    assert_eq!(report(&rolled(8.0), &lopsided).tip, Some(Tip::EvenOutTheSides));
    assert_eq!(report(&rolled(8.0), &diverging).tip, Some(Tip::AddFinAtTail));
    assert!(matches!(report(&rolled(8.0), &glider).tip, Some(Tip::ThrowSlower { below: Some(_) })));
    assert_eq!(report(&rolled(4.0), &glider).tip, Some(Tip::ThrowStraighter));
}

#[test]
fn a_stall_long_before_a_roll_over_names_the_flight_and_one_in_the_same_moment_does_not() {
    let stall_at = |stall: f64| {
        landed(flight(3.0, move |time| Pose {
            attack: 5.0 + 40.0 * ramp(time, stall, stall + 0.01),
            bank: 120.0 * ramp(time, 1.99, 2.0),
            ..GLIDING
        }))
    };
    // The roll passes 90° at about 1.9975 s; the stall begins 5 ms after
    // the given time.
    assert_eq!(class(&stall_at(1.0)), FlightClass::StallAndDrop);
    assert_eq!(class(&stall_at(1.85)), FlightClass::StallAndDrop);
    assert_eq!(class(&stall_at(1.95)), FlightClass::RolledOver { direction: Sideways::Right });
    assert_eq!(class(&stall_at(2.5)), FlightClass::RolledOver { direction: Sideways::Right });
}

#[test]
fn a_clean_flight_that_ends_at_a_wall_or_any_that_ends_at_the_roof_is_named_after_that() {
    let glider = glider();
    let far_wall = report(&touched(flight(3.0, |_| GLIDING), Obstacle::FarWall), &glider);
    assert_eq!((far_wall.class, far_wall.tip), (FlightClass::HitWall, None));
    // Up and back over the thrower's head, short of a loop.
    let back = |time: f64| Pose { speed: 8.0, climb: 170.0 * ramp(time, 0.2, 1.0), ..GLIDING };
    let back_wall = report(&touched(flight(3.0, back), Obstacle::BackWall), &glider);
    assert_eq!(back_wall.class, FlightClass::HitWall);
    assert!(matches!(back_wall.tip, Some(Tip::ThrowSlower { below: Some(_) })), "{:?}", back_wall.tip);
    let up = |_| Pose { climb: 50.0, ..GLIDING };
    let roof = report(&touched(flight(1.0, up), Obstacle::Roof), &glider);
    assert_eq!((roof.class, roof.tip), (FlightClass::HitCeiling, Some(Tip::ThrowFlatter)));
    // The roof stops a climb before it becomes anything else, and so does
    // a beam under it.
    assert_eq!(class(&touched(flight(3.0, tumbling(3.0)), Obstacle::Roof)), FlightClass::HitCeiling);
    assert_eq!(class(&touched(flight(3.0, tumbling(3.0)), Obstacle::RoofBeam)), FlightClass::HitCeiling);
}

/// The wall is where the loop, the swerve or the stall took the plane: the
/// class names the cause, and the wall stays in the events.
#[test]
fn a_flight_that_meets_a_wall_after_the_plane_did_something_is_named_after_what_it_did() {
    let glider = glider();
    let looped = report(&touched(flight(3.0, looping(1.0)), Obstacle::FarWall), &glider);
    assert_eq!(looped.class, FlightClass::Loop { loops: 1 });
    assert_eq!(looped.events.last(), Some(&FlightEvent::Touched { time: 3.0, obstacle: Obstacle::FarWall }));
    assert_eq!(class(&touched(flight(3.0, tumbling(3.0)), Obstacle::BackWall)), FlightClass::Tumble { turns: 3 });
    let side_wall = report(&touched(flight(3.0, turning_late(90.0)), Obstacle::SideWall), &glider);
    assert!(matches!(side_wall.class, FlightClass::TurnedAway { direction: Sideways::Right, .. }), "{side_wall:?}");
    assert_eq!(side_wall.tip, Some(Tip::ThrowStraighter));
    let stalled = touched(flight(3.0, pitching_up(45.0)), Obstacle::FarWall);
    assert_eq!(class(&stalled), FlightClass::StallAndRecovery);
}

#[test]
fn a_plane_that_folds_up_gets_that_class_and_the_tip_to_throw_slower() {
    let folded = |speed: f64| {
        let mut flight = flight(0.5, move |_| Pose { speed, ..GLIDING });
        let position = flight.samples.last().expect("a release").position;
        flight.strains = vec![Strain { time: 0.1, member: Member::Part(1), load_factor: 3.0 }];
        flight.ending =
            Some(Ending::FoldedUp(FoldUp { time: 0.5, position, member: Member::Part(2), load_factor: 6.0 }));
        flight
    };
    let report = report(&folded(8.0), &glider());
    assert_eq!(report.class, FlightClass::FoldedUp { member: Member::Part(2) });
    assert!(matches!(report.tip, Some(Tip::ThrowSlower { below: Some(_) })));
    assert_eq!(
        report.events,
        [
            FlightEvent::Strained { time: 0.1, member: Member::Part(1), load_factor: 3.0 },
            FlightEvent::FoldedUp { time: 0.5, member: Member::Part(2), load_factor: 6.0 },
        ]
    );
    assert_eq!(self::report(&folded(4.0), &glider()).tip, Some(Tip::ThrowSlower { below: None }));
}

#[test]
fn a_flight_that_was_cut_off_has_the_class_of_what_it_did_so_far() {
    let report = report(&flight(3.0, pitching_up(45.0)), &glider());
    assert_eq!(report.class, FlightClass::StallAndRecovery);
    assert!(close(report.numbers.time_aloft, 3.0, 1e-9));
    assert!(matches!(report.events.last(), Some(FlightEvent::Recovered { .. })));
}

#[test]
fn a_trajectory_without_samples_has_no_report() {
    let empty = Trajectory { sample_interval: PHYSICS_DT, samples: Vec::new(), ending: None, strains: Vec::new() };
    assert_eq!(FlightReport::new(&empty, &glider(), &AeroParams::default()), None);
}

#[test]
fn a_plane_without_a_stall_angle_of_its_own_stalls_like_a_flat_plate() {
    let glider = glider();
    let no_lift = Handling { balance: Balance { stall_angle: None, ..glider.balance }, ..glider };
    let stall = AeroParams::default().stall_angle.degrees();
    let class = |peak: f64| report(&landed(flight(3.0, pitching_up(peak))), &no_lift).class;
    assert_eq!(class(stall - 1.0), FlightClass::Glide);
    assert_eq!(class(stall + 1.0), FlightClass::StallAndRecovery);
}

/// A made-up flight in which the pitch, the roll, the course and the path
/// all move, each by its own amount.
fn mixed(attack: f64, bank: f64, heading: f64, climb: f64) -> impl Fn(f64) -> Pose {
    move |time| Pose {
        speed: 4.0,
        attack: 5.0 + attack * bump(time, 0.3, 1.7),
        bank: bank * ramp(time, 0.4, 1.1),
        heading: heading * ramp(time, 0.2, 1.9),
        climb: -14.0 + climb * ramp(time, 0.1, 1.5),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The game keeps one state in ten and the last one. The report must
    /// not depend on that: not its class, not its tip, and its events only
    /// in the last digits of their times. One exception: a flight that was
    /// cut off has no ending that states its last moment, so the time of
    /// its last kept state is known only to within one interval.
    #[test]
    fn the_report_does_not_change_with_the_sampling(
        attack in -400.0..400.0f64,
        bank in -200.0..200.0f64,
        heading in -120.0..120.0f64,
        climb in -60.0..400.0f64,
        duration in 0.5..2.0f64,
        end in 0..3usize,
    ) {
        let flown = flight(duration, mixed(attack, bank, heading, climb));
        let flown = match end {
            0 => flown,
            1 => landed(flown),
            _ => touched(flown, Obstacle::SideWall),
        };
        let handling = glider();
        let fine = report(&flown, &handling);
        for step in [2, 10] {
            let thin = thinned(&flown, step);
            let coarse = report(&thin, &handling);
            let tolerance = if flown.ending.is_some() { 1e-9 } else { thin.sample_interval };
            prop_assert_eq!(fine.class, coarse.class, "every {}th sample", step);
            prop_assert_eq!(fine.tip, coarse.tip);
            prop_assert_eq!(fine.events.len(), coarse.events.len());
            for (a, b) in fine.events.iter().zip(&coarse.events) {
                prop_assert_eq!(std::mem::discriminant(a), std::mem::discriminant(b));
                prop_assert!(close(a.time(), b.time(), tolerance), "{:?} {:?}", a, b);
            }
        }
    }

    /// Every flight has a class, whatever it does and whatever the plane,
    /// and the events come in the order of their times. No tip moves the
    /// balance against the verdict (D26), and a speed tip for a glide
    /// names a speed that the plane's own numbers carry further (D36).
    #[test]
    fn every_flight_has_a_report(
        attack in -400.0..400.0f64,
        bank in -200.0..200.0f64,
        heading in -120.0..120.0f64,
        climb in -60.0..400.0f64,
        speed in 0.0..20.0f64,
        height in prop_oneof![Just(HAND), Just(100.0)],
        plane in 0..6usize,
    ) {
        let handling = [glider, swinging, tail_heavy, nose_heavy, trimmed_near_its_stall, without_lift][plane]();
        let pose = mixed(attack, bank, heading, climb);
        let flown = landed(flight_from(height, 2.0, move |time| Pose { speed, ..pose(time) }));
        let report = report(&flown, &handling);
        prop_assert!(report.events.is_sorted_by(|a, b| a.time() <= b.time()));
        prop_assert!(report.numbers.flown.is_finite() && report.numbers.beside.is_finite());
        let verdict = handling.balance.verdict();
        prop_assert!(report.tip.is_none_or(|tip| !tip.contradicts(verdict)), "{:?} {:?}", verdict, report);
        let release = report.numbers.release;
        let reach = |speed: f64| handling.reach(speed, release.climb, height);
        let reached = reach(release.speed).map_or(report.numbers.flown, |reach| reach.max(report.numbers.flown));
        let further = |speed: f64| reach(speed).is_some_and(|reach| reach > reached);
        let lifts = handling.balance.stall_angle.is_some();
        // Only a glide needs no tip, or a plane without lift whose fault
        // no throw mends.
        let fits = match (report.class, report.tip) {
            (FlightClass::Glide, Some(Tip::ThrowFaster { above })) => further(above),
            (FlightClass::Glide, Some(Tip::ThrowSlower { below: Some(below) })) => further(below),
            (FlightClass::Glide, Some(Tip::MoveWeightForward | Tip::BendTrailingEdgeUp)) => {
                verdict != BalanceVerdict::Balanced
            }
            (FlightClass::Glide, tip) => tip.is_none(),
            (_, tip) => tip.is_some() || !lifts,
        };
        prop_assert!(fits, "{:?}", report);
    }
}
