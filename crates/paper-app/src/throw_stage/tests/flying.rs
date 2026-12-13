//! What happens to a flight: flying, landing, the replay and twenty throws.

use std::f64::consts::SQRT_2;

use egui::Key;
use paper_flight::{PHYSICS_DT, Tip};
use paper_geom::Angle;

use super::{FRAME, Player, off_the_aim};
use crate::headless::Headless;
use crate::state::Step;
use crate::throw_stage::camera::lag_after_a_start;
use crate::throw_stage::flight::{FAST_STEPS_PER_FRAME, Pace, REAL_FROM, RELEASE_PACE, STEPS_PER_FRAME};
use crate::throw_stage::panels::step_to_change_in;
use crate::throw_stage::phase::{Aiming, Hand, Phase, SetThrow};
use crate::throw_stage::settings::{ThrowMode, scatter};
use crate::throw_stage::{MOST_SERIES_STEPS, SERIES_THROWS, SLOW_MOTION, SWAP_GUARD, ToldPhase, series_budget, text};
use crate::ui::widgets::Unit;

/// The replay on screen.
fn replay(player: &Player) -> &crate::throw_stage::phase::Replay {
    match player.phase() {
        Phase::Replay(replay) => replay,
        other => panic!("a replay shows, not {other:?}"),
    }
}

/// A throw of the dart that stays in the air for some seconds.
fn long_throw(player: &mut Player) {
    player.state().speed = 9.0;
    player.state().angles.elevation = Angle::from_degrees(25.0);
    player.throw_exact();
}

/// The release shows in slow motion, the rest in real time, and the panel
/// reads the flight as it goes.
#[test]
fn a_flight_shows_its_release_slowly_then_runs_in_real_time_with_live_readouts() {
    let mut player = Player::desktop();
    long_throw(&mut player);
    let (mut last, mut trail) = (player.flying().flight.time(), 0);
    let mut frames_of_the_release = 0;
    for frame in 0..90 {
        player.app.advance(0.0);
        let Phase::Flying(flying) = player.phase() else { panic!("the throw flies for a second and more") };
        let flown = flying.flight.time() - last;
        if last < REAL_FROM {
            frames_of_the_release += 1;
            assert!(flown <= FRAME + PHYSICS_DT, "frame {frame} flew {flown} s");
            assert!(flown >= RELEASE_PACE * FRAME - PHYSICS_DT, "frame {frame} flew {flown} s");
        } else {
            assert!((flown - FRAME).abs() <= PHYSICS_DT, "frame {frame} flew {flown} s, not its own time");
        }
        last = flying.flight.time();
        let lines = player.app.scene().expect("a frame was drawn").lines.len();
        assert!(lines >= trail, "the trail only grows");
        trail = lines;
    }
    let shown = f64::from(frames_of_the_release) * FRAME;
    assert!(shown > 1.5 * REAL_FROM, "the first {REAL_FROM} s of the flight take {shown} s to watch");
    assert!(trail > 5, "a pencil trail follows the plane: {trail} lines");
    let reading = crate::throw_stage::flight::Reading::of(&player.flying().flight.state(), last);
    assert!(reading.distance > 0.5 && reading.speed > 1.0, "{reading:?}");
    assert!(player.app.shows_text(&Unit::Seconds.format(reading.time)), "the panel shows the time of the flight");
    assert!(player.app.shows_text(&Unit::Metres.format(reading.distance)), "and its distance, in the same frame");
    assert!(player.app.shows_text(text::STALL), "the gauge of the angle of attack marks the stall");
    assert!(player.app.is_visible("flight-record"));
    assert!(player.app.repaint_after().is_zero(), "a flight asks for the next frame at once");
}

/// A frame that took long gets its budget of steps and no more: the flight
/// runs slower than time instead of holding up the window.
#[test]
fn a_slow_frame_flies_no_more_than_its_budget() {
    let mut player = Player::desktop();
    long_throw(&mut player);
    while player.flying().flight.time() < REAL_FROM {
        player.app.advance(0.0);
    }
    let before = player.flying().flight.time();
    player.app.pause(0.5);
    let flown = player.flying().flight.time() - before;
    assert!((flown - STEPS_PER_FRAME as f64 * PHYSICS_DT).abs() < 1e-9, "{flown} s in one slow frame");
}

#[test]
fn the_player_can_turn_the_view_of_a_flight_and_come_back() {
    let mut player = Player::desktop();
    long_throw(&mut player);
    player.app.advance(0.8);
    assert!(!player.offers_the_way_back(), "nothing to come back from yet");
    let followed = player.app.camera().expect("a frame was drawn");

    // A drag turns the view around the plane.
    let (from, to) = (player.in_view(0.5, 0.5), player.in_view(0.7, 0.4));
    player.app.drag(from, to);
    player.app.advance(FRAME);
    assert!(player.offers_the_way_back(), "the tool row offers the way back");
    let flying = player.flying();
    assert_eq!(flying.pace, Pace::RealTime, "a drag is no click: the flight goes on");
    let plane = flying.flight.state().position;
    assert!(player.sees(plane), "the turned view still shows the plane");
    let turned = player.app.camera().expect("a frame was drawn");
    let side = |camera: &paper_render::Camera, plane: paper_geom::DVec3| (camera.eye - plane).normalize();
    assert!(side(&turned, plane).dot(side(&followed, plane)) < 0.99, "from another side");
    // The view goes with the plane.
    player.app.advance(0.2);
    let later = player.flying().flight.state().position;
    let moved = player.app.camera().expect("a frame was drawn");
    assert!(((moved.eye - turned.eye) - (later - plane)).length() < 1e-6, "the view goes with the plane");

    player.app.click("camera-follow").expect("the button is there");
    player.app.advance(FRAME);
    assert!(!player.offers_the_way_back());
    let back = player.app.camera().expect("a frame was drawn");
    assert!(back.eye.distance(moved.eye) < 1.5, "the camera flies back from the player's view, without a cut");
}

#[test]
fn a_click_the_space_key_and_the_button_skip_to_the_end() {
    for skip in ["click", "key", "button"] {
        let mut player = Player::desktop();
        long_throw(&mut player);
        player.app.advance(0.5);
        match skip {
            "click" => player.app.click("throw-plane").expect("the flying plane takes presses"),
            "key" => player.app.key(Key::Space),
            _ => player.app.click("throw-skip").expect("the tool row offers it"),
        }
        let mut frames = 0;
        while let Phase::Flying(flying) = player.phase() {
            assert_eq!(flying.pace, Pace::Fast, "{skip} skips");
            assert!(player.sees(flying.flight.state().position), "{skip}: the plane stays in the picture");
            frames += 1;
            player.app.advance(0.0);
            assert!(frames < 400, "the skipped flight ends");
        }
        let duration = player.landed().flown.duration();
        let needed = (duration / (FAST_STEPS_PER_FRAME as f64 * PHYSICS_DT)).ceil() as usize;
        assert!(frames <= needed + 1, "{skip}: {frames} frames for {duration} s of flight");
    }
}

/// The second click of a double click on the plane that threw does not
/// skip the flight.
#[test]
fn a_click_right_after_the_release_does_not_skip() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    player.app.click("throw-plane").expect("the flying plane takes presses");
    assert_eq!(player.flying().pace, Pace::RealTime, "the flight is shown");
    player.app.advance(0.4);
    player.app.click("throw-plane").expect("the flying plane takes presses");
    assert!(!matches!(player.phase(), Phase::Flying(flying) if flying.pace == Pace::RealTime), "a later click skips");
}

/// "Throw again" puts the plane back into the hand, set up as the throw on
/// the card (D90, request 84): one press, and the next "Throw" throws the
/// same values.
#[test]
fn the_result_card_puts_the_plane_back_into_the_hand_and_leads_to_the_step_of_its_tip() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    let thrown = player.state().settings();
    for control in ["throw-again", "replay", "change-plane"] {
        let rect = player.app.control(control).unwrap_or_else(|| panic!("{control} is on the card")).rect;
        assert!(player.view().contains_rect(rect), "{control} lies over the view: {rect:?}");
    }
    assert!(player.app.repaint_after().is_zero(), "the plane and the camera still come to rest");
    player.app.advance(3.0);
    assert!(!player.app.repaint_after().is_zero(), "then the window sleeps");

    player.app.click("throw-again").expect("the card offers it");
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, refused: None, .. })), "in the hand");
    assert!(!player.app.is_visible("throw-again"), "the card is gone");
    assert_eq!(player.state().settings(), thrown, "set up as before");
    player.throw_exact();
    assert_eq!(player.flying().flight.thrown(), thrown, "the same throw");
    player.land();
    assert_eq!(player.state().log.throws().len(), 2, "the record keeps both flights");

    // The card's tip says what to change, and "Change the plane" opens
    // the step where that is done: a bend in Shape, anything else in Fold.
    let tip = player.landed().flown.report().tip;
    player.app.click("change-plane").expect("the card offers it");
    assert_eq!(player.app.step(), Some(step_to_change_in(tip.as_ref(), false)), "the tip was {tip:?}");
}

/// The rule of "Change the plane": a bend is made in the Shape step and
/// everything else in the Fold step. A flat sheet has nothing to bend yet.
#[test]
fn change_the_plane_opens_the_step_in_which_the_tip_is_followed() {
    assert_eq!(step_to_change_in(Some(&Tip::BendTrailingEdgeUp), false), Step::Shape);
    assert_eq!(step_to_change_in(Some(&Tip::BendTrailingEdgeUp), true), Step::Fold, "a sheet is folded first");
    assert_eq!(step_to_change_in(Some(&Tip::MoveWeightForward), false), Step::Fold);
    assert_eq!(step_to_change_in(Some(&Tip::ThrowFlatter), false), Step::Fold);
    assert_eq!(step_to_change_in(None, false), Step::Fold);
}

/// By aim and hold, "Repeat the throw" repeats the aim and the strength as
/// a hand repeats a throw (D90, request 83): each repeat is off the aim and
/// the strength by the scatter of "Throw it 20 times" at most, however
/// often the player repeats.
#[test]
fn repeat_the_throw_by_aim_and_hold_repeats_the_aim_with_the_scatter_of_a_series() {
    let mut player = Player::desktop();
    let at = player.plane_at();
    player.press(at);
    player.app.advance(1.0);
    player.release(at);
    let aim = player.state().aim();
    let strength = player.flying().flight.thrown().speed;
    let mut throws = Vec::new();
    for _ in 0..6 {
        player.land();
        player.app.click("throw-repeat").expect("the tool row offers it");
        throws.push(player.flying().flight.thrown());
    }
    for thrown in &throws {
        let speed = thrown.speed / strength - 1.0;
        assert!(speed.abs() <= scatter::SPEED, "about the same strength: {thrown:?}");
        let off = off_the_aim(thrown, aim);
        assert!(off <= scatter::DIRECTION * SQRT_2, "of the same aim: {off}° off {aim:?} in {thrown:?}");
        assert!(thrown.angles.bank.degrees().abs() <= scatter::BANK, "{thrown:?}");
    }
    assert!(throws.windows(2).all(|pair| pair[0].angles != pair[1].angles), "another release each time");
    assert_eq!(player.state().aim(), aim, "no throw moves the aim");
    assert_eq!(player.state().mode, ThrowMode::AimAndHold);
}

/// By aim and hold, "Throw it 20 times" repeats what the player aimed, not
/// what the arm made of it, round after round.
#[test]
fn twenty_throws_by_aim_and_hold_repeat_the_aim() {
    let mut player = Player::desktop();
    let at = player.plane_at();
    player.press(at);
    player.app.advance(1.0);
    player.release(at);
    let aim = player.state().aim();
    let speed = player.flying().flight.thrown().speed;
    player.land();
    player.app.click("throw-series").expect("the tool row offers it");
    let gauge = player.session().gauge();
    let mut seeds = Vec::new();
    for round in 1..=3 {
        player.until_done(120.0);
        let Phase::SeriesDone(done) = player.phase() else { panic!("round {round}: the series is done") };
        let base = done.set.intended(gauge);
        assert_eq!(base, aim.with(speed), "round {round}: the twenty repeat the aim at the same strength");
        seeds.push(done.seed);
        // "Throw it 20 times" stays where it was: twenty again, with a
        // new scatter.
        player.app.click("throw-series").expect("the tool row offers it");
        assert!(matches!(player.phase(), Phase::Series(_)), "round {round}: twenty again");
    }
    seeds.dedup();
    assert_eq!(seeds.len(), 3, "each series its own scatter: {seeds:?}");
}

/// "Throw" while a plane flies does what the space key does then: it skips
/// to the end of that flight, which lands in the record like any other.
/// The next press throws. The same in the wide layout, where the button
/// stands in the throw panel, and in the narrow ones, where it stands in
/// the tool row. During a replay it is off: the replay owns the tool row.
#[test]
fn throw_during_a_flight_skips_it_to_the_record_in_every_layout() {
    let windows = [
        ("desktop", Player::desktop()),
        ("narrow desktop", Player::at(Headless::new(600.0, 800.0))),
        ("phone", Player::phone()),
    ];
    for (name, mut player) in windows {
        player.state().mode = ThrowMode::Exact;
        player.app.advance(FRAME);
        player
            .app
            .click("throw")
            .unwrap_or_else(|error| panic!("{name}: the exact values have their button: {error:?}"));
        // A moment later: right after the throw the button takes no press,
        // so that a double click on it does not skip the flight (D92).
        player.settle();
        assert_eq!(player.flying().pace, Pace::RealTime, "{name}: the flight is shown");
        let button = player.app.control("throw").unwrap_or_else(|| panic!("{name}: Throw is in reach in a flight"));
        assert!(button.enabled, "{name}: and can be pressed");
        player.app.click("throw").expect("just seen");
        assert_eq!(player.flying().pace, Pace::Fast, "{name}: it skips the flight in the air");
        player.until_done(20.0);
        assert_eq!(player.state().log.throws().len(), 1, "{name}: that flight is in the record");
        player.app.click("throw").expect("the next throw");
        assert!(matches!(player.phase(), Phase::Flying(_)), "{name}: the next press throws");
        player.land();
        assert_eq!(player.state().log.throws().len(), 2, "{name}: both flights are in the record");

        player.app.click("replay").expect("the card offers the replay");
        let off = player.app.control("throw").is_none_or(|button| !button.enabled);
        assert!(off, "{name}: no throw from a replay");
    }
}

#[test]
fn the_replay_starts_in_slow_motion_plays_pauses_and_shows_any_moment() {
    let mut player = Player::desktop();
    let flown = player.glide(3.0);
    player.show_landed(flown);
    assert!(player.app.shows_text(text::REPLAY), "the card names the replay by its slow motion");
    player.app.click("replay").expect("the card offers it");
    assert!(player.app.is_visible("replay-time") && player.app.is_visible("replay-time-play"));
    assert!(!player.app.is_visible("throw-again"), "the card makes room");
    let hand = replay(&player).landed.flown.state_at(0.0).position;
    assert!(replay(&player).time < 0.1 && replay(&player).playing, "it starts at the release, playing");
    assert!(replay(&player).slow, "in slow motion");
    assert!(player.sees(hand), "and the camera is back at the hand");

    let start = replay(&player).time;
    player.app.advance(1.0);
    let slow = replay(&player).time - start;
    assert!((slow - 0.25).abs() < 0.05, "slow motion shows a quarter of a second per second: {slow}");

    player.app.click("replay-slow").expect("the replay offers real time");
    let start = replay(&player).time;
    player.app.advance(1.0);
    let time = replay(&player).time;
    assert!((time - start - 1.0).abs() < 0.1, "a second later it shows second {time}");
    let plane = replay(&player).landed.flown.state_at(time).position;
    assert!(player.paper().translation.distance(plane) < 0.5 && player.sees(plane), "the plane is where it was then");

    player.app.click("replay-time-play").expect("the bar has pause");
    let paused = replay(&player).time;
    player.app.advance(2.5);
    assert_eq!(replay(&player).time, paused, "paused");
    assert!(!player.app.repaint_after().is_zero(), "a paused replay lets the window sleep");

    // The slider shows any moment, and holds it.
    let slider = player.app.control("replay-time").expect("the bar has its slider").rect;
    player.app.drag(slider.center(), slider.right_center() - egui::vec2(30.0, 0.0));
    let scrubbed = replay(&player).time;
    assert!(scrubbed > 2.0 && !replay(&player).playing, "dragged to second {scrubbed}, and paused there");
    let plane = replay(&player).landed.flown.state_at(scrubbed).position;
    player.app.advance(FRAME);
    assert!(player.sees(plane), "the camera cut to that moment");

    // At the end it stops; play starts over.
    player.app.key(Key::Space);
    player.app.advance(1.5);
    assert!(!replay(&player).playing && replay(&player).time == 3.0, "the replay stops at the landing");
    player.app.click("replay-time-play").expect("the bar has play");
    assert!(replay(&player).time < 0.2, "play at the end starts over");

    player.app.click("replay-close").expect("the replay can be closed");
    assert!(matches!(player.phase(), Phase::Landed(_)) && player.app.is_visible("throw-again"), "the result is back");
}

/// A device that draws slowly sees the replay in slow motion, as it saw
/// the flight: no frame shows more than a full budget of steps.
#[test]
fn a_slow_frame_of_a_replay_shows_no_more_than_a_slow_frame_of_a_flight() {
    let mut player = Player::desktop();
    let flown = player.glide(3.0);
    player.show_landed(flown);
    player.app.click("replay").expect("the card offers it");
    player.settle();
    player.app.click("replay-slow").expect("real time");
    let before = replay(&player).time;
    player.app.pause(0.5);
    let shown = replay(&player).time - before;
    assert!((shown - STEPS_PER_FRAME as f64 * PHYSICS_DT).abs() < 1e-9, "{shown} s in one slow frame");
}

/// The speed of the owner's hard throw (request 78): the Classic dart at
/// 20.3 m/s, 28.7° up. It climbs and slows down for its first 0.7 s.
const HARD_THROW: f64 = 20.3;

/// The replay of that throw, just started.
fn replay_of_a_hard_throw() -> Player {
    let mut player = Player::desktop();
    player.state().speed = HARD_THROW;
    player.state().angles.elevation = Angle::from_degrees(28.7);
    player.throw_exact();
    player.land();
    player.app.advance(1.0);
    player.app.click("replay").expect("the card offers it");
    player
}

/// Closes the replay and starts it again.
fn replay_again(player: &mut Player) {
    player.app.click("replay-close").expect("the replay can be closed");
    player.app.advance(1.0);
    player.app.click("replay").expect("the card offers it");
}

/// Watches the replay until it shows second `until` of the flight: how
/// near the eye came to the plane on the way, and how far from it.
fn watched(player: &mut Player, until: f64) -> (f64, f64) {
    let (mut nearest, mut farthest) = (f64::MAX, f64::MIN);
    while replay(player).time < until {
        assert!(replay(player).playing, "the replay runs");
        player.app.advance(0.0);
        let plane = replay(player).landed.flown.state_at(replay(player).time).position;
        let away = player.app.camera().expect("a frame was drawn").eye.distance(plane);
        (nearest, farthest) = (nearest.min(away), farthest.max(away));
    }
    (nearest, farthest)
}

/// The replay's camera stays with a plane that slows down, also when the
/// replay starts to move again from a standstill or changes its pace: after
/// a pause, with the slow motion switched off, and after the timeline was
/// dragged (review R21: a limit on the eye's speed left the eye 10 m behind
/// after pause and play).
///
/// The eye stays as near as in a replay that runs through, give or take
/// what its spring falls behind when the plane takes up speed beside it
/// (`camera::lag_after_a_start`).
#[test]
fn the_replay_s_camera_stays_with_the_plane_after_a_pause_a_change_of_pace_and_a_scrub() {
    let mut player = replay_of_a_hard_throw();
    // While the dart climbs and slows down.
    let until = 0.9;
    assert!(replay(&player).landed.flown.duration() > until + 0.1, "the flight lasts longer than what is watched");
    let (nearest, farthest) = watched(&mut player, until);
    assert!((1.5..4.0).contains(&nearest) && farthest - nearest < 0.5, "run through: {nearest} to {farthest} m");
    let stays_near = |(near, far): (f64, f64), speed_taken_up: f64, case: &str| {
        let band = lag_after_a_start(speed_taken_up);
        assert!(
            near > nearest - band && far < farthest + band,
            "{case}: the eye is {near} to {far} m from the plane, run through {nearest} to {farthest} m, band {band} m"
        );
    };

    replay_again(&mut player);
    player.app.advance(0.1);
    player.app.key(Key::Space);
    assert!(!replay(&player).playing, "Space pauses");
    player.app.advance(1.0);
    player.app.key(Key::Space);
    stays_near(watched(&mut player, until), SLOW_MOTION * HARD_THROW, "paused and played again");

    // As early as the switch takes a press (D92).
    replay_again(&mut player);
    player.app.advance(SWAP_GUARD + FRAME);
    player.app.click("replay-slow").expect("the replay offers real time");
    assert!(!replay(&player).slow && replay(&player).time < 0.15, "real time from the start");
    stays_near(watched(&mut player, until), (1.0 - SLOW_MOTION) * HARD_THROW, "slow motion off at the start");

    replay_again(&mut player);
    player.app.advance(SWAP_GUARD + FRAME);
    let slider = player.app.control("replay-time").expect("the timeline has its slider").rect;
    player.app.drag(slider.center(), slider.left_center() + egui::vec2(0.08 * slider.width(), 0.0));
    let moment = replay(&player).time;
    assert!(!replay(&player).playing && (0.02..0.5).contains(&moment), "dragged to second {moment}, while it climbs");
    player.app.advance(0.5);
    player.app.key(Key::Space);
    stays_near(watched(&mut player, until), SLOW_MOTION * HARD_THROW, "scrubbed and played");
}

#[test]
fn twenty_throws_are_computed_over_many_frames_and_give_a_range_and_their_throw() {
    let run = || {
        let mut player = Player::desktop();
        player.state().mode = ThrowMode::Exact;
        player.app.click("throw-series").expect("the tool row offers it");
        let mut frames = 0;
        let mut counted = Vec::new();
        while let Phase::Series(series) = player.phase() {
            counted.push(series.done.len());
            frames += 1;
            player.app.advance(0.0);
            assert!(frames < 6000, "the series ends");
        }
        player.until_done(1.0);
        (player, frames, counted)
    };
    let (mut player, frames, mut counted) = run();
    assert!(counted.windows(2).all(|pair| pair[0] <= pair[1]), "one after the other");
    counted.dedup();
    assert!(frames > 3 && counted.len() > 2, "the throws are spread over frames: {frames} frames, {counted:?}");
    let base = player.state().settings();
    let Phase::SeriesDone(done) = player.phase() else { panic!("the series is done") };
    assert_eq!(done.throws.len(), SERIES_THROWS);
    assert_eq!(done.set, SetThrow::Exact(base));
    let distances: Vec<f64> = done.throws.iter().map(|throw| throw.report.numbers.distance).collect();
    let (shortest, longest) = distances.iter().fold((f64::MAX, f64::MIN), |(low, high), d| (low.min(*d), high.max(*d)));
    assert!(longest > shortest, "the throws differ: {distances:?}");
    assert_eq!(player.state().log.throws().len(), SERIES_THROWS, "all paths are in the flight record");
    let lines = player.app.scene().expect("a frame was drawn").lines.len();
    assert!(lines > SERIES_THROWS * 5, "and in the hall: {lines} lines");
    assert!(player.app.shows_text(text::RANGE), "the card names the range");
    assert!(player.app.shows_text(&text::range(shortest, longest)), "from the reports of the throws");
    let which = text::series_of(&base);
    assert!(player.tells(&which), "the card says which throw the twenty repeat: {which}");
    assert!(player.app.is_visible("throw-again") && player.app.is_visible("change-plane"));

    let (again, _, _) = run();
    assert!(again.app.shows_text(&text::range(shortest, longest)), "the same series gives the same range");

    // From the range the next twenty are one press away (D77), and the
    // card puts the plane back into the hand (D90).
    player.app.click("throw-series").expect("the tool row offers it");
    assert!(matches!(player.phase(), Phase::Series(_)));
    player.until_done(120.0);
    player.app.click("throw-again").expect("the card offers it");
    assert!(matches!(player.phase(), Phase::Aiming(_)));
}

#[test]
fn a_series_shows_its_progress_and_can_be_stopped() {
    let mut player = Player::desktop();
    player.app.click("throw-series").expect("the tool row offers it");
    // Slow frames: each computes the least a frame of a series does.
    // "Stop" takes a press once the series has run for a moment (D92).
    for _ in 0..8 {
        player.app.pause(0.05);
    }
    let Phase::Series(series) = player.phase() else { panic!("twenty throws take longer than nine slow frames") };
    assert!(player.app.shows_text(&text::progress(series.done.len(), SERIES_THROWS)), "the progress shows");
    assert!(!player.app.is_visible("throw-series"), "no second series beside the first");
    player.app.click("throw-series-stop").expect("the tool row offers it");
    assert!(matches!(player.phase(), Phase::Aiming(_)), "stopped: the plane is back in the hand");
    assert!(player.app.is_visible("throw-series"));
}

/// The wait for a series is bounded: frames that come quickly compute more
/// and more, frames that come slowly the least.
#[test]
fn a_series_computes_more_per_frame_while_the_frames_come_quickly() {
    let quick = std::iter::successors(Some(FAST_STEPS_PER_FRAME), |steps| Some(series_budget(*steps, FRAME)));
    let quick: Vec<usize> = quick.take(12).collect();
    assert!(quick.windows(2).all(|pair| pair[1] >= pair[0]), "{quick:?}");
    assert_eq!(quick.last(), Some(&MOST_SERIES_STEPS), "up to a limit");
    assert_eq!(series_budget(MOST_SERIES_STEPS, 0.03), MOST_SERIES_STEPS, "frames that still come in time keep it");
    assert_eq!(series_budget(MOST_SERIES_STEPS, 0.05), MOST_SERIES_STEPS / 2, "a slow frame halves it");
    assert_eq!(series_budget(FAST_STEPS_PER_FRAME, 0.1), FAST_STEPS_PER_FRAME, "never below a skipped flight's");

    // On the screen: at 60 frames a second the budget grows, at 10 it does not.
    let steps_after = |slow: bool| {
        let mut player = Player::desktop();
        player.app.click("throw-series").expect("the tool row offers it");
        for _ in 0..4 {
            if slow { player.app.pause(0.09) } else { player.app.advance(0.0) }
        }
        player.session().series_steps
    };
    assert_eq!(steps_after(true), FAST_STEPS_PER_FRAME);
    assert!(steps_after(false) > 3 * FAST_STEPS_PER_FRAME);
}

/// What a test from outside reads of the stage: the phase, and after a
/// landing what the card says.
#[test]
fn the_stage_tells_its_phase_and_the_landed_flight_as_the_card_does() {
    let mut player = Player::desktop();
    let told = |player: &Player| match player.app.core().app().stage() {
        crate::state::Stage::Throw(stage) => stage.told().expect("the dart flies"),
        other => panic!("the Throw step is open, not {other:?}"),
    };
    assert_eq!((told(&player).phase, told(&player).flight), (ToldPhase::Aiming, None));
    player.throw_exact();
    assert_eq!(told(&player).phase, ToldPhase::Flying);
    player.land();
    let landed = told(&player);
    let flight = landed.flight.expect("a flight landed");
    assert_eq!(landed.phase, ToldPhase::Landed);
    assert!(player.app.shows_text(&flight.sentence), "the card's sentence: {}", flight.sentence);
    assert!(player.tells(&crate::ui::widgets::Unit::Metres.format(flight.distance)), "the card's distance");
    assert_eq!(flight.speed, player.landed().flown.thrown.speed);
    player.app.click("throw-series").expect("the tool row offers twenty throws");
    player.until_done(60.0);
    assert_eq!((told(&player).phase, told(&player).series), (ToldPhase::SeriesDone, Some(SERIES_THROWS)));
}
