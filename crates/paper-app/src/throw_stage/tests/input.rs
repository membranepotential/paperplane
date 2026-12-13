//! What ends a charge, what counts as a press, and what stays the player's:
//! the aim, and the value the gauge showed at the release.

use egui::{Event, ImeEvent, Key, PointerButton, Pos2, Vec2};

use super::{FRAME, Player};
use crate::state::Step;
use crate::throw_stage::flight::Pace;
use crate::throw_stage::phase::{Aiming, Charging, Hand, Phase, Trigger};
use crate::throw_stage::settings::{CHARGE_TIME, SHORT_PRESS, ThrowMode, range};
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

/// A view turned during one flight leaves the next aim as it was: the
/// player's view lasts as long as what it looks at.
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
    assert!(player.offers_the_way_back(), "the view is the player's");
    player.land();
    player.app.advance(0.5);
    assert!(player.offers_the_way_back(), "and stays theirs while the result shows");

    player.app.click("throw-plane").expect("the landed plane takes presses");
    assert!(in_the_hand(&player));
    player.app.advance(FRAME);
    assert_eq!(player.app.camera(), Some(aiming), "the plane in the hand shows as before the flight");
    assert!(!player.offers_the_way_back());

    // The next flight is followed again.
    player.settle();
    player.app.click("throw").expect("the exact values have their button");
    player.app.advance(0.5);
    assert!(!player.offers_the_way_back(), "a new flight is followed by the screen's camera");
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
        let aim = player.plane_at();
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
    let aimed = player.state().aim();
    for throw in 1..=4 {
        player.key_down(Key::Space);
        player.app.advance(0.6);
        player.key_up(Key::Space);
        let thrown = player.flying().flight.thrown();
        assert_ne!(thrown.angles.elevation, aimed.elevation, "throw {throw} has the error of an arm");
        assert_ne!(player.state().angles, thrown.angles, "the error of the arm moves no field (D118)");
        player.land();
        player.app.advance(0.5);
        assert_eq!(player.state().aim(), aimed, "the aim is as the player set it after throw {throw}");
    }
    // One press of an arrow key moves the aim by one step from there.
    player.key_down(Key::Space);
    player.app.key(Key::ArrowUp);
    let nudged = player.state().aim();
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
        let aim = player.plane_at();
        player.press(aim);
        player.app.advance(SHORT_PRESS);
        for _ in 0..5 {
            player.app.pause(frame);
        }
        let gauge = player.session().gauge();
        let charge = charging(&player).expect("the button is down");
        let charge = charge.charge(player.state().charge(gauge));
        let shown = Unit::MetresPerSecond.format(gauge.speed(charge));
        // A number field draws its number apart from its unit.
        let number = format!("{:.1}", gauge.speed(charge));
        let on_screen = player.app.texts().iter().filter(|text| text.text == shown || text.text == number).count();
        assert_eq!(
            on_screen, 3,
            "the gauge, the throw panel's strength and the flight panel show {shown} in the same frame"
        );

        player
            .queue
            .0
            .lock()
            .expect("no test panics while it holds the queue")
            .extend([Event::PointerMoved(aim), Player::button(aim, PointerButton::Primary, false)]);
        player.app.pause(frame);
        let thrown = player.flying().flight.thrown();
        assert_eq!(
            thrown.speed,
            gauge.speed(charge),
            "a frame of {frame} s: thrown as shown"
        );
    }
}

/// Letting go beside the hall, over a panel, calls the throw off: the aim
/// there would be the one of the view's edge, which the player did not set.
#[test]
fn letting_go_beside_the_hall_calls_the_throw_off() {
    let mut player = Player::desktop();
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(0.3);
    let aimed = player.state().aim();
    let beside = player.app.control("throw-exact").expect("the throw panel has the switch").rect.center();
    player.send([Event::PointerMoved(beside)]);
    assert!(charging(&player).is_some(), "the charge goes on while the button is down");
    assert_eq!(player.state().aim(), aimed, "the aim stays the last one over the hall");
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
    let first_throw = |held: f64| {
        let mut player = Player::desktop();
        let aim = player.plane_at();
        player.press(aim);
        player.app.advance(held);
        let aimed = player.state().aim();
        player.release(aim);
        let thrown = player.flying().flight.thrown();
        (thrown.angles.elevation.degrees() - aimed.elevation.degrees(), thrown.angles.bank.degrees())
    };
    let (one, same, other) = (first_throw(0.5), first_throw(0.5), first_throw(0.8));
    assert_eq!(one, same, "the same throw of the same session is the same flight");
    assert_ne!(one, other, "another strength errs another way");
}

/// A view the player took over once is not the start of the next one: after
/// "Follow the plane" a second turn goes on from the picture on screen, as
/// the first did.
#[test]
fn each_time_the_player_takes_the_view_over_it_starts_from_the_picture_on_screen() {
    let mut player = Player::desktop();
    player.state().speed = 9.0;
    player.throw_exact();
    player.land();
    player.app.advance(2.5);
    let staged = player.app.camera().expect("a frame was drawn");

    let (from, to) = (player.in_view(0.5, 0.5), player.in_view(0.8, 0.2));
    player.app.drag(from, to);
    player.app.scroll(from, 240.0);
    let own = player.app.camera().expect("a frame was drawn");
    assert!(own.eye.distance(staged.eye) > 0.3, "the drag and the wheel changed the view: {own:?}");

    player.app.click("camera-follow").expect("the tool row offers the way back");
    player.app.advance(2.5);
    let back = player.app.camera().expect("a frame was drawn");
    assert!(back.eye.distance(staged.eye) < 0.01, "the screen's camera is back at the plane: {back:?}");

    // The smallest turn of the wheel hands the view over again.
    player.app.scroll(from, 1.0);
    assert!(player.offers_the_way_back(), "the view is the player's again");
    let again = player.app.camera().expect("a frame was drawn");
    assert!(again.eye.distance(back.eye) < 0.02, "it goes on from the picture on screen, not from the old turn");
}

/// Types `text` on a keyboard with keys.
fn type_on_keys(player: &mut Player, text: &str) {
    player.send([Event::Text(text.to_owned())]);
}

/// Types `text` on the keyboard of a touch screen, which composes its text.
fn type_on_glass(player: &mut Player, text: &str) {
    player.send([Event::Ime(ImeEvent::Preedit { text: text.to_owned(), active_range_chars: None })]);
    player.send([Event::Ime(ImeEvent::Commit(text.to_owned()))]);
}

/// Empties the field that has the focus: its text is selected when the
/// field opens, so one press of Backspace does it.
fn empty_the_field(player: &mut Player) {
    player.key_down(Key::Backspace);
    player.key_up(Key::Backspace);
}

/// The exact values have a field each, and a number typed there is thrown:
/// with a mouse and keys, where Enter ends the typing, and on a touch
/// screen, where the keyboard composes the text and a tap beside the field
/// ends it. A number beyond the range becomes the end of the range; text
/// that is no number, and an emptied field, leave the value as it was.
#[test]
fn a_number_typed_into_a_field_of_the_exact_values_is_the_value_thrown() {
    for touch in [false, true] {
        let mut player = if touch { Player::phone() } else { Player::desktop() };
        if touch {
            player.app.core_mut().set_sheet_open(true);
        }
        player.state().mode = ThrowMode::Exact;
        player.app.advance(0.5);
        let open = |player: &mut Player, field: &str| {
            let done = if touch { player.app.tap(field) } else { player.app.click(field) };
            done.unwrap_or_else(|error| panic!("touch {touch}: {field} shows: {error:?}"));
        };
        let typed = |player: &mut Player, text: &str| {
            if touch { type_on_glass(player, text) } else { type_on_keys(player, text) }
        };
        // Enter ends the typing with keys; a tap on the panel's own paper
        // does on a touch screen, where many keyboards have no such key.
        let close = |player: &mut Player| {
            if touch {
                let paper = player.app.control("sheet-body").expect("the sheet is open").rect;
                let beside = paper.left_bottom() + egui::vec2(4.0, -4.0);
                player.finger_down(beside);
                player.finger_up(beside);
            } else {
                player.key_down(Key::Enter);
                player.key_up(Key::Enter);
            }
            player.app.advance(FRAME);
        };

        // A number in the range.
        open(&mut player, "throw-speed-number");
        typed(&mut player, "12.5");
        // While the field has the focus, the space key belongs to it.
        player.key_down(Key::Space);
        player.key_up(Key::Space);
        assert!(in_the_hand(&player), "touch {touch}: a key pressed in the field throws nothing");
        close(&mut player);
        assert_eq!(player.state().speed, 12.5, "touch {touch}: the typed speed");
        assert!(player.app.shows_text("12.5"), "touch {touch}: the field shows it");

        // Beyond the range: the end of the range.
        open(&mut player, "throw-speed-number");
        typed(&mut player, "400");
        close(&mut player);
        assert_eq!(player.state().speed, *range::SPEED.end(), "touch {touch}: no faster than the slider goes");
        open(&mut player, "throw-angle-number");
        typed(&mut player, "-80");
        close(&mut player);
        assert_eq!(player.state().angles.elevation.degrees(), *range::ELEVATION.start(), "touch {touch}");

        // No number, and nothing at all: the value stays.
        open(&mut player, "throw-angle-number");
        typed(&mut player, "steep");
        close(&mut player);
        assert_eq!(player.state().angles.elevation.degrees(), *range::ELEVATION.start(), "touch {touch}: no number");
        open(&mut player, "throw-speed-number");
        empty_the_field(&mut player);
        close(&mut player);
        assert_eq!(player.state().speed, *range::SPEED.end(), "touch {touch}: an emptied field");
        assert!(player.state().speed.is_finite() && in_the_hand(&player), "touch {touch}");

        // What the fields say is what is thrown.
        open(&mut player, "throw-speed-number");
        typed(&mut player, "7");
        close(&mut player);
        let wanted = player.state().settings();
        assert_eq!(wanted.speed, 7.0);
        if touch {
            player.app.tap("throw").expect("the tool row has the button");
        } else {
            player.app.click("throw").expect("the panel has the button");
        }
        assert_eq!(player.flying().flight.thrown(), wanted, "touch {touch}: exactly the typed values");
    }
}

/// The mouse goes down with the right button at `from`, moves to `to` over
/// some frames and comes up there.
fn right_drag(player: &mut Player, from: Pos2, to: Pos2) {
    player.send([Event::PointerMoved(from), Player::button(from, PointerButton::Secondary, true)]);
    for step in 1..=10 {
        player.send([Event::PointerMoved(from.lerp(to, step as f32 / 10.0))]);
        player.app.advance(FRAME);
    }
    player.send([Player::button(to, PointerButton::Secondary, false)]);
}

/// How far the camera stands from the point it looks at.
fn distance(camera: paper_render::Camera) -> f64 {
    camera.eye.distance(camera.target)
}

/// The right button turns the view in every phase, also while the main
/// button aims, and throws nothing; the wheel and two fingers zoom
/// (request 86). "Reset the view" brings the screen's camera back.
#[test]
fn the_right_button_turns_and_the_wheel_and_two_fingers_zoom_in_every_phase() {
    let mut player = Player::desktop();
    player.state().mode = ThrowMode::AimAndHold;
    player.app.advance(FRAME);
    let staged = player.app.camera().expect("a frame was drawn");
    let (from, to) = (player.in_view(0.5, 0.5), player.in_view(0.7, 0.45));
    right_drag(&mut player, from, to);
    player.app.advance(FRAME);
    assert!(in_the_hand(&player) && player.state().throws == 0, "a turn throws nothing");
    let turned = player.app.camera().expect("a frame was drawn");
    assert!(turned.eye.distance(staged.eye) > 0.05, "the view turned: {turned:?}");
    assert!(player.offers_the_way_back(), "and offers the way back");

    player.app.scroll(from, 240.0);
    let zoomed = player.app.camera().expect("a frame was drawn");
    assert!(distance(zoomed) < 0.9 * distance(turned), "the wheel moves closer: {zoomed:?}");

    player.app.click("camera-follow").expect("the tool row offers it");
    player.app.advance(FRAME);
    assert_eq!(player.app.camera(), Some(staged), "back to the screen's camera");

    // In the replay too.
    player.press(from);
    player.app.advance(0.5);
    player.release(from);
    player.land();
    player.app.click("replay").expect("the card offers it");
    player.app.advance(0.2);
    let replayed = player.app.camera().expect("a frame was drawn");
    right_drag(&mut player, from, to);
    assert!(matches!(player.phase(), Phase::Replay(_)), "the replay stays");
    let turned = player.app.camera().expect("a frame was drawn");
    assert!(turned.eye.distance(replayed.eye) > 0.05, "the replay's view turned");

    // Two fingers on a phone, with the plane in the hand.
    let mut player = Player::phone();
    player.state().mode = ThrowMode::AimAndHold;
    player.app.advance(FRAME);
    let staged = player.app.camera().expect("a frame was drawn");
    player.app.pinch(player.in_view(0.5, 0.4), 60.0, 160.0, Vec2::ZERO);
    player.app.advance(0.3);
    assert!(in_the_hand(&player) && player.state().throws == 0, "a pinch throws nothing");
    let zoomed = player.app.camera().expect("a frame was drawn");
    assert!(distance(zoomed) < 0.9 * distance(staged), "the fingers apart move closer: {zoomed:?}");
}

/// No way to set the strength goes beyond the top speed, 25 m/s, up to
/// which bending paper flies the same flight at every step size (request
/// 80, `settings::FASTEST`): the gauge held long after it is full, the
/// speed slider dragged past its end, and a larger number typed into its
/// field. One constant sets all three; raised to the 27 m/s the gauge went
/// to before, this test fails.
#[test]
fn no_way_to_set_the_strength_goes_beyond_the_top_speed() {
    /// What the bending model converges up to, in m/s.
    const CONVERGES_UP_TO: f64 = 25.0;

    let mut player = Player::desktop();
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(2.0 * CHARGE_TIME);
    player.release(aim);
    let gauge = player.session().gauge();
    let flying = player.flying();
    assert_eq!(flying.origin.set().intended(gauge).speed, CONVERGES_UP_TO, "the full gauge");
    assert!(flying.flight.thrown().speed <= CONVERGES_UP_TO, "and what the hand threw");
    player.land();

    player.state().mode = ThrowMode::Exact;
    player.settle();
    let slider = player.app.control("throw-speed").expect("the speed has its slider").rect;
    player.app.drag(slider.center(), slider.right_center() + Vec2::new(200.0, 0.0));
    assert_eq!(player.state().speed, CONVERGES_UP_TO, "the slider at its end");

    player.state().speed = 6.0;
    player.app.advance(FRAME);
    player.app.click("throw-speed-number").expect("the speed has its field");
    type_on_keys(&mut player, "27");
    player.key_down(Key::Enter);
    player.key_up(Key::Enter);
    player.app.advance(FRAME);
    assert_eq!(player.state().speed, CONVERGES_UP_TO, "a faster speed typed into the field");
    player.app.click("throw").expect("the exact values have their button");
    assert_eq!(player.flying().flight.thrown().speed, CONVERGES_UP_TO, "and thrown");
}
