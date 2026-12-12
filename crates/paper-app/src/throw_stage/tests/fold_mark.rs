//! The mark "can fold up" and the card of a fold-up against the plane's
//! own throws (R13, D77): no throw folds a plane up below the mark of its
//! angles, a card of a fold-up says what happened and cites only a mark at
//! or below the speed thrown, and the bending model is taken at a moment
//! the frames set.

use paper_flight::{Ending, Environment, FlightClass};
use paper_fold::Preset;
use paper_geom::Angle;

use super::{FRAME, Player};
use crate::core::Core;
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::state::App;
use crate::throw_stage::flight::{Airframe, Flight, Flown, READY_AFTER};
use crate::throw_stage::flight::{SCAN_PLACES, SCAN_STEP};
use crate::throw_stage::phase::{Aiming, Hand, Phase};
use crate::throw_stage::settings::{
    Aim, Gauge, Paper, ReleaseAngles, ThrowMode, ThrowSettings, range, released, scattered,
};
use crate::throw_stage::{SERIES_THROWS, panels, text};

/// The airframe of a plane of the gallery with its bending model, if it
/// can be thrown.
fn airframe(preset: Preset) -> Option<Airframe> {
    let plane = Plane::new(Origin::Preset(preset));
    let ready = plane.flight_ready().ok()?;
    let mut airframe = Airframe::new(ready.geometry(), &Environment::default()).ok()?;
    airframe.bend_now();
    Some(airframe)
}

/// The whole flight of `thrown` as the screen flies it.
fn fly(airframe: &Airframe, thrown: ThrowSettings, paper: Paper) -> Flown {
    let mut flight = Flight::start(airframe, thrown, Environment::default(), paper)
        .expect("the bending model is worked out")
        .expect("inside the hall");
    loop {
        if let (_, Some(end)) = flight.run(10_000) {
            return flight.flown(end);
        }
    }
}

fn folded(flown: &Flown) -> bool {
    matches!(flown.ending(), Some(Ending::FoldedUp(_)))
}

/// The mark of `angles` and `paper`, once the scan is done.
fn mark(airframe: &mut Airframe, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
    while airframe.search_folds(angles, paper, &Environment::default()) {}
    airframe.can_fold_from(angles, paper)
}

/// R13: twenty throws of the stiff Basic at 13 m/s, 10° up, folded it up
/// 17 times while the mark stood at 17.2 m/s. Neither the series nor twenty
/// throws by hand at that speed fold it up below its mark now.
#[test]
fn the_stiff_basic_at_13_m_s_folds_up_no_slower_than_its_mark() {
    let mut basic = airframe(Preset::TheBasic).expect("The Basic flies");
    let angles = ReleaseAngles::default();
    let mark = mark(&mut basic, angles, Paper::Stiff).expect("stiff paper can fold it up");
    assert!(mark < 13.0, "the mark stands below the throws that fold it up: {mark} m/s");

    let base = ThrowSettings { speed: 13.0, angles };
    let series: Vec<ThrowSettings> = (0..SERIES_THROWS).map(|index| scattered(base, 0, index)).collect();
    let gauge = Gauge::for_plane(basic.handling().throw_speeds().as_ref());
    let charge = gauge.charge(13.0);
    let by_hand: Vec<ThrowSettings> = (0..20).map(|seed| released(Aim::default(), charge, gauge, seed)).collect();
    for (name, throws) in [("the series", series), ("by hand", by_hand)] {
        let folds: Vec<f64> = throws
            .into_iter()
            .map(|thrown| fly(&basic, thrown, Paper::Stiff))
            .filter(folded)
            .map(|flown| flown.thrown.speed)
            .collect();
        assert!(folds.iter().all(|speed| *speed >= mark), "{name}: {folds:?} against {mark}");
        println!("{name}: {} of 20 folded up, the mark stands at {mark} m/s", folds.len());
    }
}

/// R13: the bending Basic tossed at 5 m/s, 45° up, folded up after 1.51 s
/// while its card said "Thrown too hard for this plane" and "Thrown faster
/// than 14.1 m/s, it can fold up". Its card now says when and how fast it
/// folded up, and cites a mark no faster than the throw.
///
/// Since the air pushes a turning plate sideways (D103) and its loads on
/// the bending shapes are renewed every step (D104), that toss stalls and
/// recovers: 45° up the bending Basic holds up to 16.5 m/s, and the
/// slowest throw that folds it, 17 m/s, folds it 0.28 s after the release,
/// in the air. The test throws that one.
#[test]
fn the_bending_basic_tossed_45_degrees_up_says_what_happened() {
    let core = Core::new(App::with_plane(Plane::new(Origin::Preset(Preset::TheBasic))));
    let mut player = Player::at(Headless::with_core(core, 1280.0, 800.0));
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 17.0;
    player.state().angles.elevation = Angle::from_degrees(45.0);
    player.app.advance(FRAME);
    player.app.click("throw-bends").expect("the switch is there");
    player.until_bent();
    player.until_marked(Paper::Bending);
    let angles = player.state().angles;
    let mark = player.session().can_fold_from(angles, Paper::Bending).expect("the scan found a mark");
    assert!(mark <= 17.0, "17 m/s can fold it up 45° up: {mark} m/s");
    player.throw_exact();
    player.land();
    let flown = player.landed().flown.clone();
    assert!(matches!(flown.report().class, FlightClass::FoldedUp { .. }), "{:?}", flown.report().class);
    let Some(Ending::FoldedUp(fold)) = flown.ending() else { panic!("it folded up") };
    assert!((0.25..0.32).contains(&fold.time), "in the air, after the release: {} s", fold.time);
    let told = panels::told(&flown);
    assert_eq!(told, text::folded_up(false, fold.time, flown.state_at(fold.time).velocity.length()));
    assert!(player.tells(&told), "the card says it: {told}");
    assert!(player.tells(&text::can_fold_from(mark)), "and cites the mark");
    for untrue in ["too hard", "14.1", "Throw it slower", "Throw it faster"] {
        assert!(!player.tells(untrue), "no {untrue:?} on the card");
    }
}

/// The acceptance sweep of R13 (D77): every plane of the gallery, both
/// papers, 10°, 30° and 45° up, every 0.5 m/s from 2 to 35 m/s, thrown with
/// the exact values as the screen flies them. No throw folds a plane up
/// below the mark of its angles, so at every throw that folds up the mark
/// is known and no faster than the throw, and the card cites it as true.
/// Prints what each mark costs; the cases run one after another, so the
/// times are those of one core. Takes some minutes:
///
/// ```sh
/// cargo test --release -p paper-app --lib the_mark_holds_over_the_sweep -- --ignored --nocapture
/// ```
#[test]
#[ignore = "sweeps the gallery for minutes; run by hand"]
fn the_mark_holds_over_the_sweep() {
    // Every speed of the slider the scan can try, up to its top.
    let speeds: Vec<f64> = (0..SCAN_PLACES).map(|place| range::SPEED.start() + SCAN_STEP * place as f64).collect();
    let mut failures = Vec::new();
    for preset in Preset::ALL {
        for paper in [Paper::Stiff, Paper::Bending] {
            let Some(mut airframe) = airframe(preset) else { continue };
            for elevation in [10.0, 30.0, 45.0] {
                let angles = ReleaseAngles { elevation: Angle::from_degrees(elevation), ..Default::default() };
                let start = std::time::Instant::now();
                let (mut frames, mut slowest) = (0, 0.0_f64);
                loop {
                    let frame = std::time::Instant::now();
                    frames += 1;
                    let goes_on = airframe.search_folds(angles, paper, &Environment::default());
                    slowest = slowest.max(frame.elapsed().as_secs_f64());
                    if !goes_on {
                        break;
                    }
                }
                let cost = start.elapsed().as_secs_f64();
                let mark = airframe.can_fold_from(angles, paper);
                let folds: Vec<f64> = speeds
                    .iter()
                    .map(|speed| ThrowSettings { speed: *speed, angles })
                    .map(|thrown| fly(&airframe, thrown, paper))
                    .filter(folded)
                    .map(|flown| flown.thrown.speed)
                    .collect();
                let case = format!("{} {paper:?} {elevation}°", preset.id());
                println!(
                    "{case:<28} mark {mark:?}, {} exact throws fold up from {:?}; scan {frames} frames, {cost:.1} s, \
                     {:.0} ms a frame, slowest {:.0} ms",
                    folds.len(),
                    folds.first(),
                    cost / f64::from(frames) * 1e3,
                    slowest * 1e3
                );
                for speed in folds {
                    if !mark.is_some_and(|mark| mark <= speed) {
                        failures.push(format!("{case}: folds up at {speed} m/s, the mark is {mark:?}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The bending model is taken after a second of frames, never earlier
/// and never when its thread happens to finish (D77, D64). A throw asked
/// for before then waits in the hand, the hint line says why, and the throw
/// flies as one thrown with the model there from the start. With the work
/// done in time, no frame waits for it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_throw_before_the_bending_model_waits_visibly_and_flies_the_same() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    let expected = player.landed().flown.clone();
    let (slowest, flown) = early_throw(|airframe| {
        airframe.finish_bending_work();
        None
    });
    assert_eq!(flown, expected, "the same flight");
    assert!(slowest < 0.2, "no frame waits for a work done in time: the slowest took {:.0} ms", slowest * 1e3);
}

/// A model whose work is not done after a second of frames makes that one
/// frame wait for it, and the throw still flies the same flight. Here the
/// thread is held until 0.3 s after the frames came close to the moment.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_late_bending_model_makes_one_frame_wait_and_the_throw_flies_the_same() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    let expected = player.landed().flown.clone();
    let (slowest, flown) = early_throw(|airframe| {
        let gate = airframe.bend_late();
        Some(Box::new(move || gate.open()))
    });
    assert_eq!(flown, expected, "the same flight, though the model came late");
    assert!(slowest >= 0.2, "the frame that takes it waits for it: the slowest took {:.0} ms", slowest * 1e3);
}

/// What lets a held bending work begin.
type Opener = Box<dyn FnOnce() + Send>;

/// A Classic dart thrown with the exact values in its second frame, after
/// `prepare` did what it does to its airframe, flown to its landing. If
/// `prepare` held the work back, a timer lets it go 0.3 s after the frames
/// came within two frames of [`READY_AFTER`]; a frame then waits for it. Returns the slowest frame
/// until it flew, and the flight.
fn early_throw(prepare: impl FnOnce(&mut Airframe) -> Option<Opener>) -> (f64, Flown) {
    let mut player = Player::at_first_sight(Headless::new(1280.0, 800.0));
    player.app.advance(FRAME);
    let opener = prepare(&mut player.session().airframe);
    player.throw_exact();
    let mut slowest = 0.0_f64;
    let mut frame = |player: &mut Player| {
        let start = std::time::Instant::now();
        player.app.advance(FRAME);
        slowest = slowest.max(start.elapsed().as_secs_f64());
    };
    while player.session().airframe.bending_waited().is_some_and(|waited| waited + 2.0 * FRAME < READY_AFTER) {
        frame(&mut player);
        assert!(
            matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Waiting(_), .. })),
            "the throw waits in the hand: {:?}",
            player.phase()
        );
        assert!(player.app.shows_text(text::HINT_WAITING), "and the hint line says why nothing flies yet");
        assert!(player.app.repaint_after().is_zero(), "the frames go on");
    }
    if let Some(open) = opener {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            open();
        });
    }
    for _ in 0..4 {
        if matches!(player.phase(), Phase::Flying(_)) {
            break;
        }
        frame(&mut player);
    }
    assert!(matches!(player.phase(), Phase::Flying(_)), "it flies once the second is over");
    player.land();
    (slowest, player.landed().flown.clone())
}
