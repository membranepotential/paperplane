//! What ends a charge, what counts as a press, and what stays the player's:
//! the aim, and the value the gauge showed at the release.

use egui::{Event, Key, PointerButton};

use super::{FRAME, Player};
use crate::state::Step;
use crate::throw_stage::flight::Pace;
use crate::throw_stage::settings::{Charge, ThrowMode};
use crate::throw_stage::{Aiming, Charging, Hand, Phase, Trigger};
use crate::ui::widgets::Unit;

/// The charge in progress.
fn charging(player: &Player) -> Option<Charging> {
    match player.phase() {
        Phase::Aiming(Aiming { hand: Hand::Charging(charging), .. }) => Some(*charging),
        _ => None,
    }
}

fn in_the_hand(player: &Player) -> bool {
    matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. }))
}

/// The shell keeps a turn of its own camera until the step changes. The
/// screen places every camera itself, so a view turned during one flight
/// leaves the next aim as it was.
#[test]
fn a_view_turned_during_a_flight_does_not_spoil_the_next_aim() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let aiming = player.app.camera().expect("a frame was drawn");

    player.state().speed = 9.0;
    player.throw_exact();
    player.app.advance(0.5);
    let (from, to) = (player.in_view(0.5, 0.5), player.in_view(0.8, 0.2));
    player.app.drag(from, to);
    player.app.scroll(from, 240.0);
    assert!(player.app.is_visible("camera-follow"), "the view is the player's");
    player.land();
    player.app.advance(0.5);
    assert!(player.app.is_visible("camera-follow"), "and stays theirs while the result shows");

    player.app.click("view").expect("the view is there");
    assert!(in_the_hand(&player));
    player.app.advance(FRAME);
    assert_eq!(player.app.camera(), Some(aiming), "the plane in the hand shows as before the flight");
    assert!(!player.app.is_visible("camera-follow"));

    // The next flight is followed again.
    player.app.click("throw").expect("the exact values have their button");
    player.app.advance(0.5);
    assert!(!player.app.is_visible("camera-follow"), "a new flight is followed by the screen's camera");
    assert!(player.sees(player.flying().flight.state().position));

    // Leaving the step and coming back changes nothing of that.
    player.land();
    player.app.click("step-shape").expect("the steps are in the top bar");
    player.app.click("step-throw").expect("the dart can be thrown");
    player.app.advance(FRAME);
    assert_eq!(player.app.step(), Some(Step::Throw));
    assert_eq!(player.app.camera(), Some(aiming));
}

#[test]
fn a_charge_ends_without_a_throw_when_the_pointer_leaves_or_the_window_loses_the_focus() {
    for lost in [Event::PointerGone, Event::WindowFocused(false)] {
        let mut player = Player::desktop();
        let aim = player.in_view(0.6, 0.5);
        player.press(aim);
        player.app.advance(0.5);
        assert!(charging(&player).is_some());
        player.send([lost.clone()]);
        assert!(in_the_hand(&player), "{lost:?} calls the throw off");
        assert!(!player.app.is_visible("charge-gauge"));
        // The button comes up somewhere outside: still no throw.
        player.send([Player::button(aim, PointerButton::Primary, false)]);
        player.app.advance(0.2);
        assert!(in_the_hand(&player) && player.state().throws == 0, "{lost:?}: nothing was thrown");
    }

    // The same with the space key held.
    let mut player = Player::desktop();
    player.key_down(Key::Space);
    player.app.advance(0.5);
    assert_eq!(charging(&player).map(|charging| charging.by), Some(Trigger::Key));
    // The pointer has no part in this charge.
    player.send([Event::PointerGone]);
    assert!(charging(&player).is_some(), "a pointer that leaves does not end a charge by the key");
    player.send([Event::WindowFocused(false)]);
    assert!(in_the_hand(&player), "a window without the focus gets no key up: the throw is called off");
    player.key_up(Key::Space);
    assert!(in_the_hand(&player) && player.state().throws == 0);
}

/// A key that is held down repeats. The repeats are no presses: they
/// neither restart the charge nor skip the flight nor throw again.
#[test]
fn the_repeats_of_a_held_key_are_no_presses() {
    let mut player = Player::desktop();
    player.key_down(Key::Space);
    for frame in 1..=30 {
        player.key_repeats(Key::Space);
        let held = charging(&player).expect("the key is held").held;
        assert!((held - f64::from(frame) * FRAME).abs() < 1e-9, "the charge goes on through repeat {frame}: {held}");
    }
    player.key_up(Key::Space);
    assert_eq!(player.flying().pace, Pace::RealTime, "let go: thrown");
    player.land();
    player.app.advance(0.5);

    // With the exact values the key throws when it goes down. Held on, it
    // neither skips that flight nor throws the next one.
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 9.0;
    player.key_down(Key::Space);
    let throws = player.state().throws;
    for _ in 0..20 {
        player.key_repeats(Key::Space);
    }
    assert_eq!(player.flying().pace, Pace::RealTime, "a repeat does not skip the flight");
    player.land();
    player.app.advance(0.5);
    for _ in 0..20 {
        player.key_repeats(Key::Space);
    }
    assert!(matches!(player.phase(), Phase::Landed(_)), "a repeat does not throw again");
    assert_eq!(player.state().throws, throws);
    player.key_up(Key::Space);
    player.key_down(Key::Space);
    assert!(matches!(player.phase(), Phase::Flying(_)), "a new press does");
}

/// The exact fields hold what was thrown, with the error of the arm. The
/// aim is another thing: it stays what the player set, throw after throw.
#[test]
fn the_aim_set_with_the_keys_stays_through_every_throw() {
    let mut player = Player::desktop();
    for key in [Key::ArrowUp, Key::ArrowUp, Key::ArrowRight] {
        player.app.key(key);
    }
    let aimed = player.state().aim;
    for throw in 1..=4 {
        player.key_down(Key::Space);
        player.app.advance(0.6);
        player.key_up(Key::Space);
        let thrown = player.flying().flight.thrown();
        assert_ne!(thrown.angles.elevation, aimed.elevation, "throw {throw} has the error of an arm");
        assert_eq!(player.state().angles, thrown.angles, "the exact fields hold what was thrown");
        player.land();
        player.app.advance(0.5);
        assert_eq!(player.state().aim, aimed, "the aim is as the player set it after throw {throw}");
    }
    // One press of an arrow key moves the aim by one step from there.
    player.key_down(Key::Space);
    player.app.key(Key::ArrowUp);
    let nudged = player.state().aim;
    assert!((nudged.elevation.degrees() - aimed.elevation.degrees() - 1.0).abs() < 1e-9, "{nudged:?}");
    assert_eq!(nudged.heading, aimed.heading);
}

/// What the gauge shows when the player lets go is what is thrown, however
/// long the frame of the release took. The panel reads the same value in
/// the same frame.
#[test]
fn the_speed_on_the_gauge_at_the_release_is_the_speed_thrown() {
    for frame in [FRAME, 0.04, 0.1] {
        let mut player = Player::desktop();
        let aim = player.in_view(0.7, 0.6);
        player.press(aim);
        for _ in 0..5 {
            player.app.pause(frame);
        }
        let held = charging(&player).expect("the button is down").held;
        let shown = Unit::MetresPerSecond.format(Charge::after(held).speed());
        let on_screen = player.app.texts().iter().filter(|text| text.text == shown).count();
        assert_eq!(on_screen, 2, "the gauge and the flight panel show {shown} in the same frame");

        player
            .queue
            .0
            .lock()
            .expect("no test panics while it holds the queue")
            .extend([Event::PointerMoved(aim), Player::button(aim, PointerButton::Primary, false)]);
        player.app.pause(frame);
        let thrown = player.flying().flight.thrown();
        assert_eq!(thrown.speed, Charge::after(held).speed(), "a frame of {frame} s: thrown as shown");
    }
}

/// Letting go beside the hall, over a panel, calls the throw off: the aim
/// there would be the one of the view's edge, which the player did not set.
#[test]
fn letting_go_beside_the_hall_calls_the_throw_off() {
    let mut player = Player::desktop();
    let aim = player.in_view(0.7, 0.6);
    player.press(aim);
    player.app.advance(0.3);
    let aimed = player.state().aim;
    let beside = player.app.control("throw-exact").expect("the throw panel has the switch").rect.center();
    player.send([Event::PointerMoved(beside)]);
    assert!(charging(&player).is_some(), "the charge goes on while the button is down");
    assert_eq!(player.state().aim, aimed, "the aim stays the last one over the hall");
    player.release(beside);
    assert!(in_the_hand(&player), "no throw");
    assert_eq!((player.state().throws, player.state().mode), (0, ThrowMode::AimAndHold), "and no control was pressed");

    // Back over the hall the same press throws.
    player.press(aim);
    player.app.advance(0.3);
    player.send([Event::PointerMoved(beside)]);
    player.send([Event::PointerMoved(aim)]);
    player.release(aim);
    assert!(matches!(player.phase(), Phase::Flying(_)));
}

/// The first throw of a session does not always err the same way: the
/// error depends on what is thrown.
#[test]
fn the_first_throws_of_two_sessions_err_differently_if_they_differ() {
    let first_throw = |across: f32, held: f64| {
        let mut player = Player::desktop();
        let aim = player.in_view(across, 0.5);
        player.press(aim);
        player.app.advance(held);
        let aimed = player.state().aim;
        player.release(aim);
        let thrown = player.flying().flight.thrown();
        (thrown.angles.elevation.degrees() - aimed.elevation.degrees(), thrown.angles.bank.degrees())
    };
    let (one, same, other) = (first_throw(0.6, 0.5), first_throw(0.6, 0.5), first_throw(0.4, 0.8));
    assert_eq!(one, same, "the same throw of the same session is the same flight");
    assert_ne!(one, other, "another aim and strength errs another way");
}
