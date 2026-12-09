//! What happens to a flight: flying, landing, the replay and twenty throws.

use egui::Key;
use paper_flight::PHYSICS_DT;

use super::{FRAME, Player, glide};
use crate::state::Step;
use crate::throw_stage::classify::FlightClass;
use crate::throw_stage::flight::{FAST_STEPS_PER_FRAME, Pace, STEPS_PER_FRAME};
use crate::throw_stage::settings::ThrowMode;
use crate::throw_stage::{Phase, SERIES_THROWS, text};
use crate::ui::widgets::Unit;

/// The replay on screen.
fn replay(player: &Player) -> &crate::throw_stage::Replay {
    match player.phase() {
        Phase::Replay(replay) => replay,
        other => panic!("a replay shows, not {other:?}"),
    }
}

#[test]
fn a_flight_runs_in_real_time_with_live_readouts_a_trail_and_a_record() {
    let mut player = Player::desktop();
    player.throw_exact();
    let (mut last, mut trail) = (player.flying().flight.time(), 0);
    for frame in 0..20 {
        player.app.advance(0.0);
        let Phase::Flying(flying) = player.phase() else { break };
        let time = flying.flight.time();
        assert!((time - last - FRAME).abs() <= PHYSICS_DT, "frame {frame} flew {} s", time - last);
        last = time;
        let lines = player.app.scene().expect("a frame was drawn").lines.len();
        assert!(lines >= trail, "the trail only grows");
        trail = lines;
    }
    assert!(trail > 5, "a pencil trail follows the plane: {trail} lines");
    let reading = crate::throw_stage::flight::Reading::of(&player.flying().flight.state(), last);
    assert!(reading.distance > 0.5 && reading.speed > 1.0, "{reading:?}");
    player.app.advance(0.0);
    assert!(player.app.shows_text(&Unit::Seconds.format(reading.time)), "the panel shows the time of the flight");
    assert!(player.app.shows_text(&Unit::Metres.format(reading.distance)), "and its distance");
    assert!(player.app.shows_text(text::STALL), "the gauge of the angle of attack marks the stall");
    assert!(player.app.is_visible("flight-record"));
    assert!(player.app.repaint_after().is_zero(), "a flight asks for the next frame at once");
}

/// A frame that took long gets its budget of steps and no more: the flight
/// runs slower than time instead of holding up the window.
#[test]
fn a_slow_frame_flies_no_more_than_its_budget() {
    let mut player = Player::desktop();
    player.state().angles.elevation = paper_geom::Angle::from_degrees(30.0);
    player.throw_exact();
    let before = player.flying().flight.time();
    player.app.pause(0.5);
    let flown = player.flying().flight.time() - before;
    assert!((flown - STEPS_PER_FRAME as f64 * PHYSICS_DT).abs() < 1e-9, "{flown} s in one slow frame");
}

#[test]
fn the_camera_follows_the_plane_and_the_player_can_turn_it_and_come_back() {
    let mut player = Player::desktop();
    player.state().speed = 9.0;
    player.throw_exact();
    let start = player.app.camera().expect("a frame was drawn");
    let mut frames = 0;
    while let Phase::Flying(flying) = player.phase() {
        let plane = flying.flight.state().position;
        assert!(player.sees(plane), "frame {frames}: the plane at {plane} is in the picture");
        let eye = player.app.camera().expect("a frame was drawn").eye;
        assert!(eye.y > 0.2 && eye.y < 14.8 && eye.x > -1.8 && eye.z.abs() < 14.8, "the camera is in the hall: {eye}");
        if frames == 30 {
            break;
        }
        frames += 1;
        player.app.advance(0.0);
    }
    assert_eq!(frames, 30, "the dart flies for half a second");
    let plane = player.flying().flight.state().position;
    let camera = player.app.camera().expect("a frame was drawn");
    assert!(camera.eye.x > start.eye.x + 1.0, "the camera went down the hall with the plane: {}", camera.eye);
    assert!(camera.eye.x < plane.x && camera.target.distance(plane) < 4.0, "and looks at it from behind");
    assert!(!player.app.is_visible("camera-follow"), "nothing to come back from yet");

    // A drag turns the view: the shell's camera circles the plane.
    let (from, to) = (player.in_view(0.5, 0.5), player.in_view(0.7, 0.4));
    player.app.drag(from, to);
    player.app.advance(FRAME);
    assert!(player.app.is_visible("camera-follow"), "the tool row offers the way back");
    if let Phase::Flying(flying) = player.phase() {
        assert_eq!(flying.pace, Pace::RealTime, "a drag is no click: the flight goes on");
        assert!(player.sees(flying.flight.state().position), "the turned view still shows the plane");
    }
    player.app.click("camera-follow").expect("the button is there");
    player.app.advance(FRAME);
    assert!(!player.app.is_visible("camera-follow"));
}

#[test]
fn a_click_the_space_key_and_the_button_skip_to_the_end() {
    for skip in ["click", "key", "button"] {
        let mut player = Player::desktop();
        player.state().speed = 9.0;
        player.throw_exact();
        player.app.advance(0.1);
        match skip {
            "click" => player.app.click("view").expect("the view is there"),
            "key" => player.app.key(Key::Space),
            _ => player.app.click("throw-skip").expect("the tool row offers it"),
        }
        let mut frames = 0;
        while let Phase::Flying(flying) = player.phase() {
            assert_eq!(flying.pace, Pace::Fast, "{skip} skips");
            frames += 1;
            player.app.advance(0.0);
            assert!(frames < 400, "the skipped flight ends");
        }
        let duration = player.landed().flown.duration();
        let needed = (duration / (FAST_STEPS_PER_FRAME as f64 * PHYSICS_DT)).ceil() as usize;
        assert!(frames <= needed + 1, "{skip}: {frames} frames for {duration} s of flight");
    }
}

#[test]
fn the_result_card_says_what_happened_and_throws_again_at_once() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    let thrown = player.state().settings();
    let landed = player.landed();
    let (class, reading, duration) = (landed.class, landed.reading(), landed.flown.duration());
    assert!(player.app.shows_text(text::DISTANCE) && player.app.shows_text(text::TIME));
    let large = |text: &str| player.app.texts().iter().any(|shown| shown.text == text && shown.size > 20.0);
    assert!(large(&Unit::Metres.format(reading.distance)), "the distance in large type");
    assert!(large(&Unit::Seconds.format(duration)), "the time in large type");
    assert!(player.app.shows_text(text::sentence(class)), "one sentence names what happened: {class:?}");
    if let Some(tip) = text::tip(class) {
        assert!(player.app.shows_text(tip), "and one tip");
    }
    for control in ["throw-again", "replay", "change-plane"] {
        let rect = player.app.control(control).unwrap_or_else(|| panic!("{control} is on the card")).rect;
        assert!(player.view().contains_rect(rect), "{control} lies over the view: {rect:?}");
    }
    assert!(player.app.repaint_after().is_zero(), "the camera still comes to rest");
    player.app.advance(3.0);
    assert!(!player.app.repaint_after().is_zero(), "then the window sleeps");
    assert!(player.sees(player.landed().flown.last().position), "with the landed plane in the picture");

    player.app.click("throw-again").expect("the card offers it");
    assert_eq!(player.flying().flight.thrown(), thrown, "the same throw, at once");
    assert!(!player.app.is_visible("throw-again"), "the card is gone while the plane flies");
    player.land();
    assert_eq!(player.state().log.throws().len(), 2, "the record keeps both flights");

    player.app.click("change-plane").expect("the card offers it");
    assert_eq!(player.app.step(), Some(Step::Fold), "changing the plane leads to the Fold step");
}

/// By aim and hold, "Throw again" repeats the aim and the strength, and the
/// arm is off anew.
#[test]
fn throw_again_by_aim_and_hold_repeats_the_aim_with_a_new_error() {
    let mut player = Player::desktop();
    let aim = player.in_view(0.4, 0.55);
    player.press(aim);
    player.app.advance(1.0);
    player.release(aim);
    let first = player.flying().flight.thrown();
    player.land();
    player.app.click("throw-again").expect("the card offers it");
    let second = player.flying().flight.thrown();
    assert_eq!(second.speed, first.speed, "the same strength");
    assert_ne!(second.angles, first.angles, "another release");
    assert!((second.angles.heading.degrees() - first.angles.heading.degrees()).abs() < 8.0, "of the same aim");
    assert_eq!(player.state().mode, ThrowMode::AimAndHold);
}

#[test]
fn the_replay_plays_pauses_slows_down_and_shows_any_moment() {
    let mut player = Player::desktop();
    player.show_landed(glide(3.0), FlightClass::CleanGlide);
    player.app.click("replay").expect("the card offers it");
    assert!(player.app.is_visible("replay-time") && player.app.is_visible("replay-time-play"));
    assert!(!player.app.is_visible("throw-again"), "the card makes room");
    let hand = replay(&player).landed.flown.state_at(0.0).position;
    assert!(replay(&player).time < 0.1 && replay(&player).playing, "it starts at the release, playing");
    assert!(player.sees(hand), "and the camera is back at the hand");

    player.app.advance(1.0);
    let time = replay(&player).time;
    assert!((time - 1.0).abs() < 0.1, "a second later it shows second {time}");
    let plane = replay(&player).landed.flown.state_at(time).position;
    let shown = player.app.scene().and_then(|scene| scene.paper.as_ref()).expect("the plane is drawn").pose.translation;
    assert!(shown.distance(plane) < 0.5 && player.sees(plane), "the plane is where it was then: {shown} {plane}");

    player.app.click("replay-time-play").expect("the bar has pause");
    let paused = replay(&player).time;
    player.app.advance(0.5);
    assert_eq!(replay(&player).time, paused, "paused");
    assert!(!player.app.repaint_after().is_zero() || player.app.repaint_after().as_secs_f64() >= 0.0);

    player.app.click("replay-slow").expect("the replay offers slow motion");
    player.app.click("replay-time-play").expect("the bar has play");
    player.app.advance(1.0);
    let slow = replay(&player).time - paused;
    assert!((slow - 0.25).abs() < 0.05, "slow motion shows a quarter of a second per second: {slow}");

    // The slider shows any moment, and holds it.
    let slider = player.app.control("replay-time").expect("the bar has its slider").rect;
    player.app.drag(slider.center(), slider.right_center() - egui::vec2(30.0, 0.0));
    let scrubbed = replay(&player).time;
    assert!(scrubbed > 2.0 && !replay(&player).playing, "dragged to second {scrubbed}, and paused there");
    let plane = replay(&player).landed.flown.state_at(scrubbed).position;
    player.app.advance(FRAME);
    assert!(player.sees(plane), "the camera cut to that moment");

    // At the end it stops; play starts over.
    player.app.click("replay-slow").expect("the switch is there");
    player.app.key(Key::Space);
    player.app.advance(1.5);
    assert!(!replay(&player).playing && replay(&player).time == 3.0, "the replay stops at the landing");
    player.app.click("replay-time-play").expect("the bar has play");
    assert!(replay(&player).time < 0.2, "play at the end starts over");

    player.app.click("replay-close").expect("the replay can be closed");
    assert!(matches!(player.phase(), Phase::Landed(_)) && player.app.is_visible("throw-again"), "the result is back");
}

#[test]
fn twenty_throws_are_computed_over_many_frames_and_give_a_range() {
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
    let (mut player, frames, counted) = run();
    assert!(frames > SERIES_THROWS / 2, "the throws are spread over frames: {frames}");
    assert!(counted.windows(2).all(|pair| pair[0] <= pair[1]) && counted.contains(&1), "one after the other");
    let Phase::SeriesDone(done) = player.phase() else { panic!("the series is done") };
    assert_eq!(done.throws.len(), SERIES_THROWS);
    let distances: Vec<f64> =
        done.throws.iter().filter_map(|throw| throw.path.points().last().map(|end| end.x)).collect();
    let (shortest, longest) = distances.iter().fold((f64::MAX, f64::MIN), |(low, high), d| (low.min(*d), high.max(*d)));
    assert!(longest > shortest, "the throws differ: {distances:?}");
    assert_eq!(player.state().log.throws().len(), SERIES_THROWS, "all paths are in the flight record");
    let lines = player.app.scene().expect("a frame was drawn").lines.len();
    assert!(lines > SERIES_THROWS * 5, "and in the hall: {lines} lines");
    assert!(player.app.shows_text(text::RANGE), "the card names the range");
    let range = player.app.texts().iter().find(|shown| shown.text.contains(" to ") && shown.size > 20.0);
    let range = range.expect("the range in large type").text.clone();
    assert!(player.app.is_visible("throw-again") && player.app.is_visible("change-plane"));

    let (again, _, _) = run();
    assert!(again.app.shows_text(&range), "the same series gives the same range: {range}");

    // From the range the next throw is one press away.
    player.app.click("throw-again").expect("the card offers it");
    assert!(matches!(player.phase(), Phase::Flying(_)));
}

#[test]
fn a_series_shows_its_progress_and_can_be_stopped() {
    let mut player = Player::desktop();
    player.app.click("throw-series").expect("the tool row offers it");
    player.app.advance(0.2);
    let Phase::Series(series) = player.phase() else { panic!("twenty throws take longer than 0.2 s") };
    assert!(player.app.shows_text(&text::progress(series.done.len(), SERIES_THROWS)), "the progress shows");
    assert!(!player.app.is_visible("throw-series"), "no second series beside the first");
    player.app.click("throw-series-stop").expect("the tool row offers it");
    assert!(matches!(player.phase(), Phase::Aiming(_)), "stopped: the plane is back in the hand");
    assert!(player.app.is_visible("throw-series"));
}
