use std::sync::Arc;

use paper_flight::flex::ReleaseShape;
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Ending, Environment, FlightClass, FlightReport, Obstacle, PHYSICS_DT, RigidState, Simulation,
    SimulationError, Trajectory,
};
use paper_fold::Paper as Sheet;
use paper_fold::PlaneGeometry;
use paper_fold::fixtures::dart;
use paper_geom::{Angle, DVec3};

use super::airframe::{KEPT_PLANES, Stiffness};
use super::flown::angle_of_attack;
use super::in_flight::{End, steps_due};
use super::*;
use crate::throw_stage::settings::{Paper, PaperStiffness, ReleaseAngles, ThrowSettings};

const COPY: PaperStiffness = PaperStiffness::COPY_PAPER;

fn airframe() -> Airframe {
    Airframe::new(&Arc::new(dart()), &Environment::default()).expect("the dart flies")
}

/// The dart of paper far too soft to keep its shape.
fn soft_dart() -> Airframe {
    let airframe = airframe();
    let soft = StiffnessParams {
        modulus_machine: 1e4,
        modulus_cross: 1e4,
        crease_stiffness: 1e-7,
        ..StiffnessParams::default()
    };
    let structure = Structure::new(&dart(), &airframe.model, soft).expect("numbers in their ranges");
    Airframe { stiffness: Stiffness::Known(Some(Arc::new(structure))), ..airframe }
}

fn throw(speed: f64, elevation: f64, heading: f64) -> ThrowSettings {
    let angles = ReleaseAngles {
        elevation: Angle::from_degrees(elevation),
        heading: Angle::from_degrees(heading),
        ..ReleaseAngles::default()
    };
    ThrowSettings { speed, angles }
}

/// A flight of stiff paper, once the bending model it needs (D68) is
/// worked out. A test may wait for the model; a frame never does (D77).
fn start(airframe: &mut Airframe, thrown: ThrowSettings, environment: Environment) -> Result<Flight, SimulationError> {
    airframe.bend_now();
    Flight::start(airframe, thrown, environment, Paper::Stiff, Measure::Bend).expect("the bending model is worked out")
}

fn fly_with(airframe: &mut Airframe, thrown: ThrowSettings) -> Flown {
    let mut flight = start(airframe, thrown, Environment::default()).expect("a throw inside the hall");
    loop {
        if let Some(end) = flight.advance(1.0 / 60.0, Pace::RealTime) {
            return flight.flown(end);
        }
    }
}

fn fly(thrown: ThrowSettings) -> Flown {
    fly_with(&mut airframe(), thrown)
}

fn landing(flown: &Flown) -> paper_flight::Landing {
    flown.ending().and_then(|ending| ending.landing()).unwrap_or_else(|| panic!("it lands: {:?}", flown.ending()))
}

/// A stiff flight is the watched flight of `paper-flight` (D68): its
/// plane is where the rigid plane of `Simulation::new` is, bit for bit,
/// at every kept state, and its report is the one `paper-flight` writes
/// on the whole watched flight.
#[test]
fn a_stiff_flight_flies_as_the_rigid_plane_bit_for_bit_and_has_its_report() {
    let mut airframe = airframe();
    let thrown = throw(9.0, 10.0, 0.0);
    let flown = fly_with(&mut airframe, thrown);
    assert_eq!(flown.release_shape(), Some(ReleaseShape::Balanced), "the bending is watched");
    let (environment, params) = (Environment::default(), AeroParams::default());
    // The whole flight of `simulation`, with the states a flight keeps.
    let whole = |mut simulation: Simulation| {
        let mut samples = vec![*simulation.state()];
        let ending = (1..)
            .find_map(|step: usize| {
                let ending = simulation.advance();
                if ending.is_none() && step.is_multiple_of(KEEP_EVERY) {
                    samples.push(*simulation.state());
                }
                ending
            })
            .expect("it ends");
        samples.push(*simulation.state());
        Trajectory {
            sample_interval: interval(),
            samples,
            ending: Some(ending),
            strains: simulation.strains().to_vec(),
        }
    };
    let rigid = whole(Simulation::new(airframe.model().clone(), thrown.params(), environment, params).expect("in"));
    assert_eq!(flown.trajectory().samples, rigid.samples, "every kept state, bit for bit");
    assert_eq!(flown.ending(), rigid.ending, "the same landing");

    let flex = airframe.bend_now().expect("the dart bends");
    let whole = whole(Simulation::stiff_watched(flex, thrown.params(), environment, params).expect("inside"));
    let report = FlightReport::new(&whole, airframe.handling(), &params).expect("it has samples");
    assert_eq!(flown.report().class, report.class);
    assert_eq!(flown.report().tip, report.tip);
    assert_eq!(flown.report().events, report.events, "the kept states tell the same story as all of them");
    assert_eq!(flown.report().numbers.distance, report.numbers.distance);
    assert_eq!(flown.duration(), report.numbers.time_aloft);
}

/// Stiff paper folds up by the rule of the bending model (D68): soft
/// paper in a hard throw, while copy paper holds in a toss.
#[test]
fn paper_that_folds_up_ends_the_flight_in_the_air_and_the_report_says_so() {
    let flown = fly_with(&mut soft_dart(), throw(20.0, 10.0, 0.0));
    assert_eq!(flown.paper(), Paper::Stiff);
    assert!(matches!(flown.ending(), Some(Ending::FoldedUp(_))), "soft paper folds in a hard throw");
    assert!(flown.last().position.y > 1.0, "in the air: {}", flown.last().position);
    assert!(matches!(flown.report().class, FlightClass::FoldedUp { .. }), "{:?}", flown.report().class);
    assert!(flown.duration() >= paper_flight::FOLD_TIME, "paper needs time to fold: {} s", flown.duration());

    let toss = fly(throw(5.0, 10.0, 0.0));
    assert_eq!(landing(&toss).obstacle, Obstacle::Floor, "copy paper holds in a toss");
}

#[test]
fn the_stiffness_is_worked_out_once_and_at_the_latest_for_the_first_flight() {
    let mut airframe = airframe();
    assert!(!airframe.is_stiffened(), "opening the step does not wait for it");
    // The first frame of the bending work: it needs the stiffness.
    airframe.prepare_bending(0.0);
    assert!(airframe.is_stiffened());
    let known = airframe.structure().expect("the dart's stiffness can be worked out");
    airframe.stiffen();
    assert!(Arc::ptr_eq(&known, &airframe.structure().expect("still known")), "and not again");
}

/// The store of airframes: a plane is its shaped geometry, it is worked
/// out in three pieces and never again, and the store has an end. The
/// third, the bending model, runs on a thread of its own.
#[test]
fn each_plane_has_one_airframe_that_is_worked_out_in_three_pieces_and_once() {
    use crate::plane::{Origin, Plane};
    let ready = |origin: Origin| Plane::new(origin).flight_ready().expect("the plane flies").clone();
    let dart_of_the_gallery = Origin::Preset(paper_fold::Preset::ClassicDart);
    // The same plane folded twice: two geometries that are equal.
    let (one, other) = (ready(dart_of_the_gallery), ready(dart_of_the_gallery));
    assert!(!Arc::ptr_eq(one.geometry(), other.geometry()));
    let air = Environment::default();
    let mut airframes = Airframes::default();
    let before = builds();
    let built = || {
        let now = builds();
        (now.models - before.models, now.stiffnesses - before.stiffnesses, now.bendings - before.bendings)
    };

    assert_eq!(airframes.missing(&one, COPY), Some(Missing::Model));
    airframes.prepare(&one, &air, COPY);
    assert_eq!((airframes.missing(&other, COPY), built()), (Some(Missing::Stiffness), (1, 0, 0)), "one piece a call");
    airframes.prepare(&other, &air, COPY);
    assert_eq!((airframes.missing(&one, COPY), built()), (Some(Missing::Bending), (1, 1, 0)));
    airframes.prepare(&one, &air, COPY);
    assert_eq!((airframes.missing(&one, COPY), built()), (None, (1, 1, 1)), "the bending model is under way");
    airframes.prepare(&one, &air, COPY);
    let opened = airframes.open(&other, &air).expect("the dart flies");
    assert!(opened.is_stiffened() && Arc::ptr_eq(opened.geometry(), one.geometry()));
    assert_eq!(built(), (1, 1, 1), "nothing is worked out twice");

    // A plane nobody prepared: opening works out the model alone, and
    // the visit hands back the airframe it stiffened.
    let sheet = ready(Origin::BlankSheet);
    let mut opened = airframes.open(&sheet, &air).expect("a sheet flies");
    assert_eq!((airframes.missing(&sheet, COPY), built()), (Some(Missing::Stiffness), (2, 1, 1)));
    opened.stiffen();
    opened.start_bending();
    airframes.keep(&opened);
    assert_eq!((airframes.missing(&sheet, COPY), built()), (None, (2, 2, 2)));

    // More planes than are kept: the one used longest ago goes.
    airframes.open(&one, &air).expect("the dart flies");
    for extra in 1..KEPT_PLANES {
        let grammage = paper_geom::Grammage::try_from_gsm(80.0 + extra as f64).expect("a paper weight");
        let heavier = PlaneGeometry::new(Sheet { grammage, ..*dart().paper() }, dart().panels().to_vec());
        airframes.keep(&Airframe::new(&Arc::new(heavier), &air).expect("it flies"));
    }
    assert_eq!(airframes.kept.len(), KEPT_PLANES);
    assert_eq!(airframes.missing(&sheet, COPY), Some(Missing::Model), "the sheet was used before the dart");
    assert_eq!(airframes.missing(&one, COPY), None, "the dart is the oldest that stays");
}

/// Review finding L5: while the slider "Stiffness" is away from copy paper,
/// a plane is prepared on another screen for that paper, so that a visit
/// finds its work done; moving the slider asks for the stiffness again.
#[test]
fn a_plane_is_prepared_for_the_paper_of_the_slider() {
    use crate::plane::{Origin, Plane};
    let plane = Plane::new(Origin::BlankSheet).flight_ready().expect("a sheet flies").clone();
    let (air, soft) = (Environment::default(), PaperStiffness::from_doublings(-2.0));
    let mut airframes = Airframes::default();
    airframes.prepare(&plane, &air, soft);
    airframes.prepare(&plane, &air, soft);
    assert_eq!(airframes.missing(&plane, soft), Some(Missing::Bending), "stiffened for the soft paper");
    assert_eq!(airframes.missing(&plane, COPY), Some(Missing::Stiffness), "another paper");
    let opened = airframes.open(&plane, &air).expect("a sheet flies");
    assert_eq!(opened.paper(), soft);
    assert!(opened.is_stiffened());
}

#[test]
fn a_sheet_without_folds_is_flat_and_a_folded_plane_is_not() {
    use crate::plane::{Origin, Plane};
    let shaped = |origin: Origin| Arc::clone(Plane::new(origin).flight_ready().expect("it flies").geometry());
    assert!(is_flat_sheet(&shaped(Origin::BlankSheet)));
    for origin in Origin::all().filter(|origin| *origin != Origin::BlankSheet) {
        assert!(!is_flat_sheet(&shaped(origin)), "{}", origin.id());
    }
}

#[test]
fn a_frame_runs_the_steps_its_time_asks_for_and_never_more_than_the_budget() {
    let mut owed = 0.0;
    let sixty: usize = (0..600).map(|_| steps_due(&mut owed, 1.0 / 60.0)).sum();
    let ten_seconds = (10.0 / PHYSICS_DT) as usize;
    assert!(sixty.abs_diff(ten_seconds) <= 1, "ten seconds of frames fly ten seconds: {sixty} steps");
    let mut owed = 0.0;
    assert_eq!(steps_due(&mut owed, 0.1), STEPS_PER_FRAME, "a slow frame gets the budget");
    assert_eq!(owed, 0.0, "and what it missed is dropped, not caught up later");
    assert_eq!(steps_due(&mut owed, 0.0), 0);
    assert_eq!(steps_due(&mut owed, -1.0), 0);
    assert_eq!(steps_due(&mut owed, STEPS_PER_FRAME as f64 * PHYSICS_DT / 2.0), STEPS_PER_FRAME / 2);
}

#[test]
fn the_release_is_shown_slowly_and_the_rest_in_real_time() {
    assert_eq!(release_pace(0.0), RELEASE_PACE);
    assert_eq!(release_pace(SLOW_UNTIL), RELEASE_PACE);
    assert_eq!(release_pace(REAL_FROM), 1.0);
    assert_eq!(release_pace(30.0), 1.0);
    let paces: Vec<f64> = (0..=40).map(|step| release_pace(f64::from(step) * 0.01)).collect();
    assert!(paces.windows(2).all(|pair| pair[1] >= pair[0]), "the pace only rises: {paces:?}");
    assert!(paces.windows(2).all(|pair| pair[1] - pair[0] < 0.06), "and without a jump");

    // The same flight, however it is shown.
    let dt = 1.0 / 60.0;
    let mut flight = start(&mut airframe(), throw(9.0, 10.0, 0.0), Environment::default()).expect("inside");
    flight.advance(dt, Pace::RealTime);
    assert!((flight.time() - dt * RELEASE_PACE).abs() <= PHYSICS_DT, "the first frame flies {} s", flight.time());
    let mut frames = 1;
    while flight.time() < REAL_FROM {
        flight.advance(dt, Pace::RealTime);
        frames += 1;
    }
    let shown = f64::from(frames) * dt;
    assert!(shown > 1.5 * REAL_FROM && shown < 3.0 * REAL_FROM, "the release takes {shown} s to watch");
    let before = flight.time();
    flight.advance(dt, Pace::RealTime);
    assert!((flight.time() - before - dt).abs() <= PHYSICS_DT, "then a frame flies its own time");
}

#[test]
fn a_slow_device_sees_slow_motion_and_the_same_flight() {
    let thrown = throw(9.0, 10.0, 0.0);
    let smooth = fly(thrown);
    // Ten frames a second: after the release every frame gets the budget.
    let mut flight = start(&mut airframe(), thrown, Environment::default()).expect("inside the hall");
    let mut frames = 0;
    let end = loop {
        frames += 1;
        let before = flight.time();
        if let Some(end) = flight.advance(0.1, Pace::RealTime) {
            break end;
        }
        let flown = flight.time() - before;
        assert!(flown <= STEPS_PER_FRAME as f64 * PHYSICS_DT + 1e-9, "a frame flies {flown} s");
    };
    let slow = flight.flown(end);
    assert_eq!(slow.ending(), smooth.ending(), "the flight does not depend on the frame rate");
    assert_eq!(slow.report(), smooth.report(), "nor does what is said about it");
    assert!(frames as f64 * 0.1 > 2.0 * slow.duration(), "it takes longer than the flight: slow motion");
}

#[test]
fn a_flight_keeps_its_states_and_can_be_read_at_any_time() {
    let flown = fly(throw(9.0, 10.0, 0.0));
    let landing = landing(&flown);
    assert_eq!(flown.duration(), landing.time);
    assert!(landing.distance > 2.0 && landing.distance < 60.0, "{landing:?}");
    let release = flown.state_at(0.0);
    assert_eq!(release.position, DVec3::new(0.0, 1.8, 0.0));
    assert_eq!(flown.state_at(-5.0), release);
    assert_eq!(flown.state_at(1e9), *flown.last());
    let times: Vec<f64> = flown.states().map(|(time, _)| time).collect();
    assert!(times.windows(2).all(|pair| pair[1] > pair[0] - 1e-12), "the states are in order");
    assert_eq!(times.last(), Some(&flown.duration()));
    // Between two kept states the plane lies between them.
    let middle = flown.state_at(1.5 * interval());
    let (before, after) = (flown.state_at(interval()), flown.state_at(2.0 * interval()));
    assert!((middle.position - (before.position + after.position) / 2.0).length() < 1e-9);
    let path = flown.path(50);
    assert!(path.points().len() <= 51 && path.points().len() > 10, "{}", path.points().len());
    assert_eq!(path.points().last(), Some(&flown.last().position), "the path ends where the flight did");
    let half = flown.path_until(flown.duration() / 2.0, 50);
    assert_eq!(half.points().first(), Some(&release.position));
    assert_eq!(half.points().last(), Some(&flown.state_at(flown.duration() / 2.0).position));
    assert_eq!(flown.path_until(0.0, 50).points(), [release.position]);
}

/// The panel, the replay and the card state one distance at the end:
/// the one of the flight report, to the point of first contact.
#[test]
fn the_reading_at_the_end_is_the_report_s() {
    let flown = fly(throw(9.0, 10.0, 0.0));
    let numbers = flown.report().numbers;
    let end = flown.reading_at(flown.duration());
    assert_eq!((end.distance, end.time, end.speed), (numbers.distance, numbers.time_aloft, numbers.end.speed));
    assert_eq!(end.distance, landing(&flown).distance, "the distance the flight model measured");
    assert_eq!(flown.reading_at(1e9), end);
    let before = flown.reading_at(flown.duration() - 0.2);
    assert_eq!(before, Reading::of(&flown.state_at(flown.duration() - 0.2), flown.duration() - 0.2));
    assert!((before.distance - end.distance).abs() < 3.0, "{before:?} {end:?}");
}

#[test]
fn skipping_computes_the_same_flight_in_fewer_frames() {
    let thrown = throw(9.0, 10.0, 0.0);
    let watched = fly(thrown);
    let mut flight = start(&mut airframe(), thrown, Environment::default()).expect("inside the hall");
    let mut frames = 0;
    let end = loop {
        frames += 1;
        if let Some(end) = flight.advance(1.0 / 60.0, Pace::Fast) {
            break end;
        }
    };
    assert_eq!(flight.flown(end), watched);
    assert!(frames <= (watched.duration() / (FAST_STEPS_PER_FRAME as f64 * PHYSICS_DT)).ceil() as usize + 1);
}

#[test]
fn a_flight_that_does_not_land_is_cut_off() {
    let floating = Environment { gravity: 0.0, air_density: 0.0, ..Environment::default() };
    let mut flight = start(&mut airframe(), throw(0.0, 0.0, 0.0), floating).expect("inside the hall");
    let mut frames = 0;
    let end = loop {
        frames += 1;
        if let Some(end) = flight.advance(1.0 / 60.0, Pace::Fast) {
            break end;
        }
    };
    assert_eq!(end, End::CutOff);
    assert!((flight.time() - CUT_OFF).abs() < 1e-6, "{}", flight.time());
    assert_eq!(frames, (CUT_OFF / PHYSICS_DT) as usize / FAST_STEPS_PER_FRAME, "no frame ran more than its budget");
    assert_eq!(flight.run(10), (0, Some(End::CutOff)), "and it stays cut off");
    let flown = flight.flown(end);
    assert_eq!(flown.ending(), None);
    assert!((flown.duration() - CUT_OFF).abs() < 1e-6, "{}", flown.duration());
    assert_eq!(flown.duration(), flown.states().last().map(|(time, _)| time).unwrap_or_default());
}

#[test]
fn a_throw_to_the_side_flies_the_same_flight_turned() {
    let straight = fly(throw(9.0, 10.0, 0.0));
    let right = fly(throw(9.0, 10.0, 20.0));
    let (ahead, aside) = (landing(&straight), landing(&right));
    assert!(aside.point.z > 1.0, "a throw to the right lands on the right: {}", aside.point);
    assert!(aside.distance < ahead.distance, "and less far down the hall");
    assert!((aside.point.length() - ahead.point.length()).abs() < 1e-6, "as far from the thrower");
    assert_eq!(aside.distance, aside.point.x);
    let attack = |flown: &Flown| angle_of_attack(&flown.state_at(0.3)).radians();
    assert!((attack(&right) - attack(&straight)).abs() < 1e-6);
    // What the card can say about it: flown over the floor, and along the hall.
    let numbers = right.report().numbers;
    assert!(numbers.flown > numbers.distance + 0.2, "{numbers:?}");
}

#[test]
fn the_readings_of_a_release_are_the_throw() {
    let thrown = throw(12.0, 30.0, 0.0);
    let flight = start(&mut airframe(), thrown, Environment::default()).expect("inside the hall");
    let reading = Reading::of(&flight.state(), flight.time());
    assert_eq!((reading.distance, reading.time), (0.0, 0.0));
    assert!((reading.speed - 12.0).abs() < 1e-9);
    assert!((reading.angle_of_attack.degrees() - thrown.angles.tilt.degrees()).abs() < 1e-9);
    assert_eq!(flight.state(), thrown.params().release(), "the release of the flight crate, without a flight");
    assert_eq!(angle_of_attack(&RigidState { velocity: DVec3::ZERO, ..flight.state() }), Angle::ZERO);
}

#[test]
fn the_pose_puts_the_centre_of_mass_where_the_flight_has_it() {
    let mut airframe = airframe();
    let flight = start(&mut airframe, throw(9.0, 10.0, 15.0), Environment::default()).expect("inside");
    let state = flight.state();
    let pose = pose(&state, airframe.model());
    assert!((pose.transform_point(airframe.model().center_of_mass()) - state.position).length() < 1e-12);
}

#[test]
fn a_throw_the_flight_model_refuses_gives_its_error() {
    let hall = paper_geom::Hall { wall_height: 0.4, rise: 0.6, ..paper_geom::HALL };
    let low = Environment { hall, ..Default::default() };
    let refused = start(&mut airframe(), throw(9.0, 10.0, 0.0), low).map(|_| ());
    assert!(matches!(refused, Err(SimulationError::StartsOutsideHall { .. })), "{refused:?}");
    let too_fast = start(&mut airframe(), throw(500.0, 10.0, 0.0), Environment::default()).map(|_| ());
    assert!(matches!(too_fast, Err(SimulationError::OutOfRange { .. })), "{too_fast:?}");
}

/// Prints what the budget costs. Not a check: the machine that runs the
/// tests may be busy.
#[test]
fn the_step_budget_is_measured() {
    let mut flight = start(&mut airframe(), throw(6.0, 40.0, 0.0), Environment::default()).expect("inside");
    let start = std::time::Instant::now();
    let (ran, _) = flight.run(2000);
    let each = start.elapsed().as_secs_f64() / ran.max(1) as f64;
    println!(
        "one step: {:.1} µs; a frame in real time: {:.2} ms; a fast frame: {:.1} ms",
        each * 1e6,
        each * STEPS_PER_FRAME as f64 * 1e3,
        each * FAST_STEPS_PER_FRAME as f64 * 1e3
    );
}

/// A flight of bending paper of `plane` thrown by `thrown`, to its end.
fn bending_flight(plane: PlaneGeometry, thrown: ThrowSettings) -> Flown {
    let mut airframe = Airframe::new(&Arc::new(plane), &Environment::default()).expect("it flies");
    airframe.bend_now();
    let flight = Flight::start(&airframe, thrown, Environment::default(), Paper::Bending, Measure::Bend)
        .expect("the model is there");
    let mut flight = flight.expect("a throw inside the hall");
    loop {
        if let Some(end) = flight.advance(1.0, Pace::Fast) {
            return flight.flown(end);
        }
    }
}

/// Weakness 161: the card reads how far the paper bent between the folds,
/// so a blank sheet, which has no fold, no longer reads "bent up to 0.0°".
/// A dart reads both numbers. A hard throw of each.
#[test]
fn the_card_says_how_far_the_paper_bent_between_its_folds() {
    let hard = throw(14.0, 3.0, 0.0);
    let sheet = bending_flight(paper_fold::fixtures::flat_sheet(), hard).bend().expect("bending paper");
    let program = paper_fold::Preset::ClassicDart.program();
    let classic = paper_fold::shape(&paper_fold::fold(&program).unwrap(), &program.shape).unwrap();
    let dart = bending_flight(classic, hard).bend().unwrap();
    use crate::throw_stage::text;
    println!("sheet: {}", text::paper_of(Some(sheet)));
    println!("classic dart: {}", text::paper_of(Some(dart)));
    assert_eq!(sheet.at_fold(), None, "a sheet has no fold");
    assert!(sheet.between_folds().degrees() > 20.0, "{sheet:?}");
    assert!(dart.at_fold().is_some() && dart.between_folds().degrees() > 0.1, "{dart:?}");
    assert!(!text::paper_of(Some(sheet)).contains("fold"), "the sheet's card names no fold");
}

/// Request 186: the slider "Stiffness" works the plane out anew for the
/// new paper, and stiffer paper bends less in the same throw.
#[test]
fn stiffer_paper_bends_less() {
    let mut soft = airframe();
    soft.set_paper(PaperStiffness::from_doublings(-2.0));
    let mut stiff = airframe();
    soft.bend_now();
    assert!(soft.readiness() == Readiness::Ready);
    stiff.set_paper(PaperStiffness::from_doublings(2.0));
    assert!(!stiff.is_stiffened(), "a new paper is worked out anew");
    stiff.bend_now();
    let most = |airframe: &Airframe| {
        let flight =
            Flight::start(airframe, throw(12.0, 5.0, 0.0), Environment::default(), Paper::Bending, Measure::Bend);
        let mut flight = flight.expect("the model is there").expect("in the hall");
        let end = loop {
            if let Some(end) = flight.advance(1.0, Pace::Fast) {
                break end;
            }
        };
        let bend = flight.flown(end).bend().expect("bending paper");
        bend.largest().degrees()
    };
    let (soft, stiff) = (most(&soft), most(&stiff));
    println!("a quarter of copy paper bends up to {soft:?}, four times copy paper {stiff:?}");
    assert!(soft > 2.0 * stiff);
}
