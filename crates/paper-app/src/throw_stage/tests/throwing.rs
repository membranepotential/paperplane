//! The two ways to throw (D18 "Throwing"): aim and hold with the mouse, a
//! finger and the keys, and the exact values; the throw arrow (D118), the
//! press on the plane (D117) and Shift and a drag to scrub (D119).

use egui::{Event, Key, Modifiers};
use paper_geom::DVec3;

use super::{FRAME, Player, off_the_aim};
use crate::journal::event::ArrowPart;
use crate::journal::event::Event as Logged;
use crate::throw_stage::arrow::{self, LENGTH_PER_SPEED};
use crate::throw_stage::flight::Pace;
use crate::throw_stage::phase::{Aiming, Hand, Phase};
use crate::throw_stage::session::Look;
use crate::throw_stage::session::pending;
use crate::throw_stage::settings::{
    Aim, GENTLEST, ReleaseAngles, SHORT_PRESS, Strength, ThrowMode, range, release_error,
};
use crate::ui::theme;
use crate::ui::widgets::Unit;

fn charging(player: &Player) -> bool {
    matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }))
}

fn fill(player: &Player) -> f32 {
    player.app.control("charge-fill").expect("the gauge shows while a throw is charged").rect.height()
}

/// The arrow at the plane (D118) in the hall: its start and its tip, of
/// the throw a release now would make.
fn arrow_line(player: &mut Player) -> (DVec3, DVec3) {
    let gauge = player.session().gauge();
    let radius = player.session().radius;
    let Phase::Aiming(aiming) = player.phase().clone() else { panic!("the plane is in the hand") };
    arrow::ends(&pending(player.state(), &aiming.hand, gauge), radius)
}

/// The arrow at the plane (D118): a drag of its shaft turns it, in whole
/// degrees, and keeps its strength; a drag of its head makes the throw
/// stronger and keeps its angle. The plane, the arrow and the panel show
/// the same values, the view stays put, and a short press on the plane
/// throws exactly them. A pointer that only passes over the hall sets
/// nothing.
#[test]
fn a_drag_of_the_arrow_sets_the_throw_the_panel_shows_and_the_plane_throws() {
    for mode in [ThrowMode::AimAndHold, ThrowMode::Exact] {
        let mut player = Player::desktop();
        player.state().mode = mode;
        player.app.advance(FRAME);
        let gauge = player.session().gauge();
        let resting = player.state().arrow(gauge);
        player.app.mouse_move(player.in_view(0.85, 0.8));
        assert_eq!(player.state().arrow(gauge), resting, "{mode:?}: a pointer over the hall sets nothing");
        let camera = player.app.camera();

        let shaft = player.handle("throw-arrow-shaft");
        player.drag_by_mouse(shaft, shaft + egui::vec2(60.0, -60.0));
        let turned = player.state().arrow(gauge);
        assert!(turned.elevation.degrees() > resting.elevation.degrees() + 3.0, "{mode:?}: higher: {turned:?}");
        assert!(turned.heading.degrees() > resting.heading.degrees() + 3.0, "{mode:?}: to the right: {turned:?}");
        for degrees in [turned.elevation.degrees(), turned.heading.degrees()] {
            assert!((degrees - degrees.round()).abs() < 1e-9, "{mode:?}: whole degrees: {degrees}");
        }
        assert_eq!(turned.speed, resting.speed, "{mode:?}: the shaft keeps the strength");

        let (head, plane) = (player.handle("throw-arrow-head"), player.plane_at());
        player.drag_by_mouse(head, head + (head - plane) * 0.8);
        let set = player.state().arrow(gauge);
        assert!(set.speed > turned.speed + 0.5, "{mode:?}: stronger: {} after {}", set.speed, turned.speed);
        assert_eq!(
            (set.elevation, set.heading),
            (turned.elevation, turned.heading),
            "{mode:?}: the head keeps the angle"
        );
        assert_eq!(player.app.camera(), camera, "{mode:?}: a drag of the arrow turns no view");

        // The arrow points along the throw, is as long as it is fast, and
        // its head is drawn where the tip is.
        let throw = player.state().arrow_throw(set);
        let (from, tip) = arrow_line(&mut player);
        let along = throw.params().release().velocity.normalize();
        assert!((tip - from).normalize().dot(along) > 0.9999, "{mode:?}: the arrow points along the throw");
        assert!(((tip - from).length() - set.speed * LENGTH_PER_SPEED).abs() < 1e-9, "{mode:?}: as long as it is fast");
        let drawn = player.on_screen(tip).expect("the tip is in sight");
        assert!(player.handle("throw-arrow-head").distance(drawn) < 1.0, "{mode:?}: the head is at the tip");
        // The panel says the same.
        // A number field draws its number apart from its unit.
        let angle = format!("{:.0}", set.elevation.degrees());
        assert!(player.app.shows_text(&angle), "{mode:?}: the panel shows the angle {angle}");
        let speed = format!("{:.1}", set.speed);
        assert!(player.app.shows_text(&speed), "{mode:?}: the panel shows {speed}");

        let plane = player.plane_at();
        player.press(plane);
        player.release(plane);
        let thrown = player.flying().flight.thrown();
        match mode {
            ThrowMode::Exact => assert_eq!(thrown, throw, "exactly the arrow's throw"),
            ThrowMode::AimAndHold => {
                assert_eq!(thrown.speed, set.speed, "a short press throws with the arrow's strength");
                let aim = Aim { elevation: set.elevation, heading: set.heading };
                let bound = release_error::bound(release_error::DIRECTION, gauge.charge(set.speed).fraction());
                assert!(off_the_aim(&thrown, aim) <= bound + 1e-9, "and the arrow's angle, with the arm's error");
            }
        }
    }
}

/// A finger drags the arrow as the mouse does (D118): its shaft turns it,
/// its head makes it longer, and a tap on the plane throws that strength.
#[test]
fn a_finger_drags_the_arrow_and_a_tap_on_the_plane_throws_it() {
    let mut player = Player::phone();
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    let resting = player.state().arrow(gauge);
    let drag = |player: &mut Player, from: egui::Pos2, to: egui::Pos2| {
        player.finger_down(from);
        for step in 1..=4 {
            player.finger_to(from.lerp(to, step as f32 / 4.0));
        }
        player.finger_up(to);
    };
    let shaft = player.handle("throw-arrow-shaft");
    drag(&mut player, shaft, shaft + egui::vec2(40.0, -40.0));
    let turned = player.state().arrow(gauge);
    assert!(turned.heading.degrees() > resting.heading.degrees() + 2.0, "to the right: {turned:?}");
    let (head, plane) = (player.handle("throw-arrow-head"), player.plane_at());
    drag(&mut player, head, head + (head - plane) * 0.8);
    let set = player.state().arrow(gauge);
    assert!(set.speed > turned.speed + 0.5, "stronger: {} after {}", set.speed, turned.speed);
    assert_eq!(player.state().throws, 0, "a drag of the arrow throws nothing");
    player.settle();
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    assert_eq!(player.flying().flight.thrown().speed, set.speed, "a tap throws the arrow's strength");
}

/// A press on the arrow's head takes the head also when the frame of the
/// press already holds the first moves of the drag, as a slow frame does
/// (D118): the press counts where it happened. The browser tests showed the
/// fault on 2026-12-13: the drag turned the view instead.
#[test]
fn a_press_and_its_first_moves_in_one_frame_still_take_the_arrows_head() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    let before = player.state().arrow(gauge);
    let camera = player.app.camera();
    let (head, plane) = (player.handle("throw-arrow-head"), player.plane_at());
    let to = head + (head - plane) * 0.5;
    let press = egui::Event::PointerButton {
        pos: head,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    player.send([
        egui::Event::PointerMoved(head),
        press,
        egui::Event::PointerMoved(head.lerp(to, 0.25)),
        egui::Event::PointerMoved(head.lerp(to, 0.5)),
    ]);
    player.send([egui::Event::PointerMoved(head.lerp(to, 0.75)), egui::Event::PointerMoved(to)]);
    player.release(to);
    let after = player.state().arrow(gauge);
    assert!(after.speed > before.speed + 0.5, "the head follows the drag: {} after {}", after.speed, before.speed);
    assert_eq!(player.app.camera(), camera, "the view does not turn");
    assert_eq!(player.state().throws, 0, "a drag of the arrow throws nothing");
}

/// A press on the plane throws, and a press beside it turns the view and
/// throws nothing (D117), with the mouse and with a finger. In flight a
/// click on the plane skips to the landing; after it a click on the plane
/// puts it back into the hand; a click beside it does neither.
#[test]
fn a_press_on_the_plane_throws_and_a_press_beside_it_turns_the_view() {
    for finger in [false, true] {
        let mut player = if finger { Player::phone() } else { Player::desktop() };
        player.app.advance(FRAME);
        let click = |player: &mut Player, at: egui::Pos2| {
            if finger {
                player.finger_down(at);
                player.finger_up(at);
            } else {
                player.press(at);
                player.release(at);
            }
        };
        let beside = player.beside_the_plane();
        let camera = player.app.camera();
        if finger {
            player.app.touch_drag(beside, beside + egui::vec2(-80.0, -20.0));
        } else {
            player.app.drag(beside, beside + egui::vec2(-80.0, -20.0));
        }
        player.settle();
        assert_ne!(player.app.camera(), camera, "finger {finger}: a drag beside the plane turns the view");
        click(&mut player, beside);
        player.app.advance(0.4);
        assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })), "finger {finger}");
        assert_eq!(player.state().throws, 0, "finger {finger}: a press beside the plane throws nothing");

        let plane = player.plane_at();
        click(&mut player, plane);
        assert!(matches!(player.phase(), Phase::Flying(_)), "finger {finger}: a press on the plane throws");
        // The screen takes presses again a moment after it changed (D92).
        player.settle();
        click(&mut player, beside);
        let Phase::Flying(flying) = player.phase() else { panic!("finger {finger}: still in the air") };
        assert_eq!(flying.pace, Pace::RealTime, "finger {finger}: a click beside the plane skips nothing");
        let plane = player.plane_at();
        click(&mut player, plane);
        let Phase::Flying(flying) = player.phase() else { panic!("finger {finger}: still in the air") };
        assert_eq!(flying.pace, Pace::Fast, "finger {finger}: a click on the plane skips to the landing");

        player.until_done(20.0);
        player.settle();
        click(&mut player, beside);
        assert!(matches!(player.phase(), Phase::Landed(_)), "finger {finger}: a click beside it keeps the result");
        let plane = player.plane_at();
        click(&mut player, plane);
        assert!(
            matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })),
            "finger {finger}: a click on the plane puts it back into the hand"
        );
    }
}

/// The end of a drag of the arrow is written to the session log, with the
/// part dragged and the throw the arrow then shows (D118). A press on the
/// arrow that does not move writes nothing.
#[test]
fn a_drag_of_the_arrow_is_written_to_the_session_log() {
    let (mut player, log) = super::bending::journaled();
    player.app.advance(FRAME);
    player.settle();
    let head = player.handle("throw-arrow-head");
    player.press(head);
    player.release(head);
    let plane = player.plane_at();
    player.drag_by_mouse(head, head + (head - plane) * 0.5);
    let gauge = player.session().gauge();
    let set = player.state().arrow(gauge);
    let logged: Vec<_> = log
        .entries()
        .iter()
        .filter_map(|entry| match entry.event() {
            Logged::ArrowSet { part, speed, elevation, heading } => Some((*part, *speed, *elevation, *heading)),
            _ => None,
        })
        .collect();
    assert_eq!(logged, vec![(ArrowPart::Head, set.speed, set.elevation.degrees(), set.heading.degrees())]);
}

/// Shift and a drag sideways anywhere in the view move the moment of the
/// flight shown (D119): the width of the view is the whole flight, and the
/// view does not turn. A drag without Shift turns the view and moves no
/// moment.
#[test]
fn shift_and_a_drag_sideways_scrub_the_flight() {
    let mut player = Player::desktop();
    player.throw_exact();
    player.land();
    player.settle();
    let duration = player.landed().flown.duration();
    assert!(player.app.shows_text(crate::throw_stage::text::SCRUB_HINT), "the timeline says how");
    let view = player.view();
    let from = player.in_view(0.8, 0.8);
    let shift = |player: &mut Player, modifiers: Modifiers| player.app.send([Event::ModifiersChanged(modifiers)]);
    shift(&mut player, Modifiers::SHIFT);
    player.app.drag(from, from - egui::vec2(view.width() / 2.0, 0.0));
    shift(&mut player, Modifiers::NONE);
    let Phase::Replay(replay) = player.phase() else { panic!("the scrub opens the replay: {:?}", player.phase()) };
    let time = replay.time;
    assert!(
        (time - duration / 2.0).abs() < 1e-6 * duration.max(1.0),
        "half the view is half the flight: {time} of {duration}"
    );
    assert!(matches!(player.session().look, Look::Staged), "the view did not turn");

    player.app.drag(from, from - egui::vec2(view.width() / 4.0, 0.0));
    let Phase::Replay(replay) = player.phase() else { panic!("still the replay") };
    assert_eq!(replay.time, time, "without Shift a drag moves no moment");
    assert!(matches!(player.session().look, Look::Own { .. }), "and turns the view");
}

/// A press on the plane that lasts longer than a short press charges
/// (D117): the gauge shows from then on and fills, the arrow grows with it,
/// and letting go throws what the gauge showed. The pointer that wanders
/// while the button is down neither aims nor turns the view.
#[test]
fn holding_fills_the_gauge_and_letting_go_throws_what_it_showed() {
    let mut player = Player::desktop();
    let aim = player.plane_at();
    let camera = player.app.camera();
    let aimed = player.state().aim();
    player.press(aim);
    assert!(charging(&player), "a press on the plane takes the throw");
    assert!(!player.app.is_visible("charge-gauge"), "within a short press nothing charges yet");
    player.app.advance(SHORT_PRESS + 2.0 * FRAME);
    assert!(player.app.is_visible("charge-gauge") && player.app.is_visible("throw-cancel"));
    let gauge = player.app.control("charge-gauge").expect("it shows").rect;
    assert!(!gauge.expand(theme::SPACE_2).contains(aim), "the gauge is not under the pointer: {gauge:?}");
    let start = fill(&player);
    player.app.advance(0.3);
    let a_third = fill(&player);
    let (from, tip) = arrow_line(&mut player);
    let slow = (tip - from).length();
    player.app.advance(0.3);
    let half = fill(&player);
    let (from, tip) = arrow_line(&mut player);
    assert!(start < a_third && a_third < half, "the gauge fills: {start} {a_third} {half}");
    assert!((tip - from).length() > slow, "and the arrow grows with it");
    for mark in Strength::ALL {
        assert!(player.app.shows_text(crate::throw_stage::text::strength(mark)), "{mark:?} is named");
    }

    player.app.mouse_move(aim + egui::vec2(30.0, -20.0));
    player.app.mouse_move(aim);
    assert_eq!(player.app.camera(), camera, "a held press is no drag on the view");
    assert_eq!(player.state().aim(), aimed, "and aims nothing");
    player.app.advance(1.0);
    let full = fill(&player);
    player.app.advance(0.5);
    assert_eq!(fill(&player), full, "a full gauge stays full");
    assert!(player.app.shows_text(&Unit::MetresPerSecond.format(Strength::Hard.speed())), "it shows the speed");

    player.release(aim);
    let thrown = player.flying().flight.thrown();
    assert_eq!(thrown.speed, Strength::Hard.speed());
    assert!(!player.app.is_visible("charge-gauge") && !player.app.is_visible("throw-cancel"));
    assert!((player.state().speed - thrown.speed).abs() < 1e-9, "the arrow keeps the strength thrown (D118)");
}

/// The release of a hard throw is off by a little, the same way every time
/// the same throws are made, and the result card says what was thrown.
#[test]
fn a_hard_throw_is_released_a_little_off_and_the_card_says_how() {
    let throw = || {
        let mut player = Player::desktop();
        let aim = player.plane_at();
        player.press(aim);
        let aimed = player.state().aim();
        player.app.advance(1.5);
        player.release(aim);
        (player, aimed)
    };
    let (mut player, aimed) = throw();
    let thrown = player.flying().flight.thrown();
    let off = |thrown: f64, aimed: f64| (thrown - aimed).abs();
    let direction = off(thrown.angles.elevation.degrees(), aimed.elevation.degrees())
        .max(off(thrown.angles.heading.degrees(), aimed.heading.degrees()));
    assert!(direction > 0.0 && direction <= release_error::DIRECTION.1, "{direction}° off");
    assert!(thrown.angles.bank.degrees().abs() <= release_error::BANK.1);
    assert_eq!(thrown.angles.tilt, ReleaseAngles::default().tilt, "the tilt is the flight model's own");
    assert_eq!(player.state().aim(), aimed, "the aim stays the player's");

    player.land();
    let card = crate::throw_stage::text::thrown(&thrown);
    assert!(player.app.texts().iter().any(|shown| card.starts_with(shown.text.trim_end())), "the card says {card:?}");

    let (again, _) = throw();
    assert_eq!(again.flying().flight.thrown(), thrown, "the same actions give the same throw");
}

/// The error of the direction is one error of the stated size, whichever
/// way it points: a hard throw leaves the hand no more than the bound off
/// the path the player aimed, and the errors use that room.
#[test]
fn a_hard_throw_is_off_its_aim_by_no_more_than_the_bound_in_all() {
    let mut player = Player::desktop();
    let aim = player.state().aim();
    let bound = release_error::DIRECTION.1;
    let mut widest: f64 = 0.0;
    for throw in 0..30 {
        player.app.key_down(Key::Space);
        player.app.advance(SHORT_PRESS + 1.3);
        player.app.key_up(Key::Space);
        let thrown = player.flying().flight.thrown();
        assert_eq!(thrown.speed, Strength::Hard.speed(), "a full charge");
        let off = off_the_aim(&thrown, aim);
        assert!(off <= bound + 1e-6, "throw {throw}: {off}° off the aim, more than {bound}°: {thrown:?}");
        widest = widest.max(off);
        player.session().phase = Phase::default();
    }
    assert!(widest > 0.5 * bound, "the errors use their room: {widest}° of {bound}°");
}

/// A throw aimed at the edge of what the pointer reaches can be thrown a
/// little beyond it by the hand, but never beyond what the exact fields
/// hold: the card, the fields and the flight state one throw.
#[test]
fn a_throw_aimed_at_the_edge_stays_inside_the_ranges_of_the_exact_fields() {
    let mut player = Player::desktop();
    for _ in 0..40 {
        player.app.key(Key::ArrowRight);
    }
    for _ in 0..30 {
        player.app.key(Key::ArrowDown);
    }
    let within = |degrees: f64, range: std::ops::RangeInclusive<f64>| range.contains(&degrees);
    for throw in 0..12 {
        player.app.key_down(Key::Space);
        player.app.advance(1.3);
        player.app.key_up(Key::Space);
        let thrown = player.flying().flight.thrown();
        let (heading, elevation) = (thrown.angles.heading.degrees(), thrown.angles.elevation.degrees());
        assert!(within(heading, range::HEADING), "throw {throw}: {heading}° across");
        assert!(within(elevation, range::ELEVATION), "throw {throw}: {elevation}° up");
        player.session().phase = Phase::default();
    }
    // The fields show it as it was: opening them changes nothing.
    let held = player.state().settings();
    player.app.click("throw-exact").expect("the throw panel has the switch");
    player.app.advance(FRAME);
    assert_eq!(player.state().settings(), held, "the exact fields keep the throw");
}

/// A tap on the plane within one frame is a short press: it throws with
/// the arrow's strength (D117).
#[test]
fn a_tap_on_the_plane_within_one_frame_throws_with_the_arrows_strength() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    let set = player.state().arrow(gauge);
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    assert_eq!(player.flying().flight.thrown().speed, set.speed);
}

/// No hand throws without an error, and none makes the same error twice:
/// two throws with the arrow's strength at the same aim leave the hand a
/// little differently, neither with its wings exactly level, within the
/// bounds of that strength. With the exact
/// values, exact means exact: the same throw again is the same flight.
#[test]
fn two_gentle_throws_at_the_same_aim_differ_slightly_and_exact_throws_do_not() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    let charge = player.state().charge(gauge).fraction();
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    let first = player.flying().flight.thrown();
    player.land();
    // "Throw again" puts the plane back into the hand, and the same tap
    // throws the same aim with the same strength once more.
    player.app.click("throw-again").expect("the card offers it");
    player.settle();
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    let second = player.flying().flight.thrown();
    assert_eq!(first.speed, second.speed);
    assert_ne!(first.angles, second.angles, "another error each time");
    for thrown in [first, second] {
        let bank = thrown.angles.bank.degrees().abs();
        let most = release_error::bound(release_error::BANK, charge);
        assert!((release_error::LEAST * most..=most).contains(&bank), "a small bank, never none: {bank}°");
    }
    let apart = (first.angles.heading.degrees() - second.angles.heading.degrees()).abs();
    assert!(apart <= 2.0 * release_error::bound(release_error::DIRECTION, charge), "slightly: {apart}° apart");

    let mut player = Player::desktop();
    let wanted = player.state().settings();
    player.throw_exact();
    assert_eq!(player.flying().flight.thrown(), wanted);
    player.land();
    let first = *player.landed().flown.last();
    player.app.click("throw-again").expect("the card offers it");
    player.throw_exact();
    assert_eq!(player.flying().flight.thrown(), wanted);
    player.land();
    assert_eq!(*player.landed().flown.last(), first, "the same throw is the same flight");
}

#[test]
fn escape_the_right_button_and_the_cancel_field_call_a_throw_off() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let aim = player.plane_at();

    player.press(aim);
    player.app.advance(0.4);
    player.app.key(Key::Escape);
    assert!(!charging(&player) && !player.app.is_visible("charge-gauge"), "Escape cancels");
    player.release(aim);
    player.app.advance(0.1);
    assert!(matches!(player.phase(), Phase::Aiming(_)), "and letting go afterwards throws nothing");

    player.press(aim);
    player.app.advance(0.4);
    player.right_click(aim);
    assert!(!charging(&player), "the right button cancels");
    player.release(aim);

    player.press(aim);
    player.app.advance(0.4);
    let cancel = player.app.control("throw-cancel").expect("the field shows while charging").rect;
    assert!(player.view().contains_rect(cancel), "{cancel:?}");
    player.app.mouse_move(cancel.center());
    assert!(charging(&player), "over the field the throw is still held");
    player.release(cancel.center());
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })), "letting go there cancels");
    assert_eq!(player.state().throws, 0, "nothing was thrown");

    player.press(aim);
    player.app.advance(0.2);
    player.release(aim);
    assert!(matches!(player.phase(), Phase::Flying(_)), "letting go anywhere else throws");
}

/// A finger on the plane that stays charges, with the gauge above it or
/// beside it, never under it; one that moves a little neither aims nor
/// turns the view, and lifting throws.
#[test]
fn a_finger_held_on_the_plane_charges_and_lifting_throws_with_the_gauge_above_it() {
    let mut player = Player::phone();
    player.app.advance(FRAME);
    let start = player.plane_at();
    player.finger_down(start);
    player.app.advance(SHORT_PRESS + 0.2);
    let gauge = player.app.control("charge-gauge").expect("the gauge shows").rect;
    assert!(!gauge.expand(8.0).contains(start), "not under the hand: {gauge:?}");
    let before = player.state().aim();
    let camera = player.app.camera();

    let to = start + egui::vec2(20.0, -10.0);
    player.finger_to(to);
    assert_eq!(player.state().aim(), before, "the finger on the plane aims nothing");
    assert!(charging(&player), "the drag belongs to the throw");
    assert_eq!(player.app.camera(), camera, "and does not turn the view");

    player.finger_up(to);
    let thrown = player.flying().flight.thrown();
    assert!(thrown.speed > GENTLEST, "lifting throws with the charge of the hold: {} m/s", thrown.speed);
}

#[test]
fn a_touch_the_system_takes_away_and_a_second_finger_throw_nothing() {
    let mut player = Player::phone();
    let (from, to) = (player.in_view(0.5, 0.3), player.in_view(0.6, 0.5));
    player.app.touch_cancelled(from, to);
    player.app.advance(0.1);
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })));

    // Two fingers are for the camera.
    player.app.pinch(from, 60.0, 160.0, egui::Vec2::ZERO);
    player.app.advance(0.1);
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })));
    assert_eq!(player.state().throws, 0, "nothing was thrown");
}

#[test]
fn space_charges_with_the_last_aim_and_the_arrow_keys_move_it() {
    let mut player = Player::desktop();
    let before = player.state().aim();
    for key in [Key::ArrowRight, Key::ArrowRight, Key::ArrowRight, Key::ArrowUp, Key::ArrowUp, Key::ArrowLeft] {
        player.app.key(key);
    }
    let aimed = player.state().aim();
    assert!((aimed.heading.degrees() - before.heading.degrees() - 2.0).abs() < 1e-9, "{aimed:?}");
    assert!((aimed.elevation.degrees() - before.elevation.degrees() - 2.0).abs() < 1e-9, "{aimed:?}");

    let gauge = player.session().gauge();
    let set = player.state().charge(gauge);
    player.key_down(Key::Space);
    player.app.advance(0.3);
    let a_quarter = fill(&player);
    assert!(!player.app.is_visible("throw-cancel"), "the Cancel field is for a pointer");
    let gauge = player.app.control("charge-gauge").expect("the gauge shows").rect;
    let hand = player.on_screen(DVec3::new(0.0, 1.8, 0.0)).expect("the hand is in the picture");
    assert!(gauge.expand(60.0).contains(hand), "the gauge stands at the hand: {gauge:?} {hand:?}");
    player.app.advance(0.3);
    assert!(fill(&player) > a_quarter, "the gauge fills while the key is down");
    player.app.key(Key::ArrowUp);
    player.key_up(Key::Space);

    let thrown = player.flying().flight.thrown();
    let charge = player.session().gauge().charge(thrown.speed);
    // 0.65 s of hold, of which the first quarter second is a short press:
    // the arrow's strength raised by about 0.4 s (D117).
    let expected = set.raised(0.4).fraction();
    assert!((charge.fraction() - expected).abs() < 0.1, "about 0.4 s of charge: {} m/s", thrown.speed);
    let bound = release_error::bound(release_error::DIRECTION, charge.fraction());
    assert!((thrown.angles.heading.degrees() - aimed.heading.degrees()).abs() <= bound, "the aim of the keys");
    assert!((thrown.angles.elevation.degrees() - aimed.elevation.degrees() - 1.0).abs() <= bound, "moved while held");

    // Escape cancels a throw the key charges, too.
    player.land();
    let throws = player.state().throws;
    player.key_down(Key::Space);
    player.app.advance(0.3);
    assert!(charging(&player), "from the result the key charges the next throw at once");
    player.app.key(Key::Escape);
    player.key_up(Key::Space);
    assert_eq!(player.state().throws, throws);
}

#[test]
fn the_exact_values_throw_exactly_and_hold_the_last_throw() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(0.8);
    player.release(aim);
    let by_hand = player.flying().flight.thrown();
    player.land();

    player.app.click("throw-exact").expect("the throw panel has the switch");
    assert_eq!(player.state().mode, ThrowMode::Exact);
    for control in ["throw-speed", "throw-speed-number", "throw-angle", "throw-angle-number", "throw"] {
        assert!(player.app.is_visible(control), "{control}");
    }
    // One set of values for both ways (D118): the strength thrown by
    // hand, and the aim without the error of the arm.
    assert_eq!(player.state().speed, by_hand.speed, "the fields hold the strength thrown by hand");
    // The field shows the number, and its unit beside it.
    assert!(player.app.shows_text(&format!("{:.1}", by_hand.speed)));

    // One value changed with its slider, the rest as thrown.
    let slider = player.app.control("throw-angle").expect("it shows").rect;
    player.app.drag(slider.center(), slider.right_center() - egui::vec2(4.0, 0.0));
    let changed = player.state().settings();
    assert!(changed.angles.elevation.degrees() > by_hand.angles.elevation.degrees() + 5.0, "{changed:?}");
    // The bank stays the field's: the error of the arm moved no field (D118).
    assert_eq!((changed.speed, changed.angles.bank), (by_hand.speed, ReleaseAngles::default().bank));

    player.app.click("throw").expect("the button is there");
    assert_eq!(player.flying().flight.thrown(), changed, "exactly the fields, without the error of an arm");
    player.land();
    player.app.click("throw-again").expect("the card offers it");
    assert_eq!(player.state().settings(), changed, "the fields stay as they were");
    player.throw_exact();
    assert_eq!(player.flying().flight.thrown(), changed, "and again the same");
    player.land();
    player.app.key(Key::Space);
    assert_eq!(player.flying().flight.thrown(), changed, "the space key throws them too");

    // Back to aim and hold: a click on the plane puts it back into the
    // hand, and a press on it charges.
    player.land();
    player.app.click("throw-exact").expect("the switch is there");
    assert_eq!(player.state().mode, ThrowMode::AimAndHold);
    // A click in the first moment after a landing is still the click that
    // skipped the flight. The click goes where the press will go: the
    // middle of the view can lie under the card of a long result.
    player.app.advance(0.5);
    let landed = player.plane_at();
    player.press(landed);
    player.release(landed);
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })), "the plane is in the hand");
    // A moment later: the second click of a double click charges nothing (D92).
    player.settle();
    let aim = player.plane_at();
    player.press(aim);
    player.app.advance(FRAME);
    assert!(charging(&player), "a press on the plane charges the next throw");
}

/// A hold on the plane starts at the arrow's strength and rises from there
/// (D117, review of step A1, finding 1): no press throws weaker than the
/// arrow says, a slow click included, and a longer hold never throws
/// weaker than a shorter one. At the hardest throw a hold changes nothing.
#[test]
fn a_hold_on_the_plane_never_throws_below_the_arrows_strength() {
    for (start, hardest) in [(None, false), (Some(Strength::Hard.speed()), true)] {
        let mut speeds = Vec::new();
        for held in [0.1, 0.2, 0.3, 0.4, 2.0] {
            let mut player = Player::desktop();
            player.app.advance(FRAME);
            let gauge = player.session().gauge();
            if let Some(speed) = start {
                let arrow = player.state().arrow(gauge);
                player.state().set_arrow(arrow::Arrow { speed, ..arrow }, gauge);
            }
            let set = player.state().arrow(gauge).speed;
            player.app.tap_lasting("throw-plane", held).expect("the plane takes presses");
            let thrown = player.flying().flight.thrown().speed;
            assert!(thrown >= set - 1e-9, "a hold of {held} s threw {thrown} m/s below the arrow's {set} m/s");
            if hardest {
                assert!((thrown - set).abs() < 1e-9, "at the hardest throw a hold of {held} s changes nothing");
            }
            speeds.push(thrown);
        }
        assert!(speeds.windows(2).all(|pair| pair[0] <= pair[1] + 1e-9), "it rises with the hold: {speeds:?}");
        assert!(hardest || speeds[4] > speeds[3], "a long hold throws harder: {speeds:?}");
    }
}

/// One arrow, one set of values (D118, review of step A1, finding 5): the
/// switch "Set the throw by numbers" changes neither the angle, nor the
/// direction, nor the strength, in either direction, and the arrow, the
/// panel and the throw read them alike.
#[test]
fn the_switch_of_the_way_to_throw_moves_neither_the_arrow_nor_the_panel() {
    let mut player = Player::desktop();
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    let set = arrow::Arrow {
        elevation: paper_geom::Angle::from_degrees(20.0),
        heading: paper_geom::Angle::from_degrees(5.0),
        speed: 12.0,
    };
    player.state().set_arrow(set, gauge);
    player.settle();
    for switch in ["to numbers", "back to aim and hold"] {
        let before = player.state().arrow(gauge);
        player.app.click("throw-exact").expect("the switch is there");
        player.settle();
        let after = player.state().arrow(gauge);
        assert!((after.speed - before.speed).abs() < 1e-9, "{switch}: the strength stays: {before:?} {after:?}");
        assert_eq!((after.elevation, after.heading), (before.elevation, before.heading), "{switch}: the angles stay");
        assert!((after.speed - 12.0).abs() < 1e-9, "{switch}: the strength set: {after:?}");
        // A number field draws its number and its unit apart.
        let texts: Vec<String> = player.app.texts().iter().map(|text| text.text.clone()).collect();
        for (number, unit) in [("20", Unit::Degrees), ("5", Unit::Degrees), ("12.0", Unit::MetresPerSecond)] {
            let whole = format!("{number}{}", unit.suffix());
            assert!(texts.iter().any(|text| *text == number || *text == whole), "{switch}: the panel shows {whole}");
        }
    }
    player.app.tap_lasting("throw-plane", 0.0).expect("the plane takes presses");
    let thrown = player.flying().flight.thrown();
    assert!((thrown.speed - 12.0).abs() < 1e-9, "the throw reads them too: {thrown:?}");
}

/// The store keeps what the player set (D118; review of the screens fix
/// rounds, finding 1): values set by numbers beyond the aim's range show
/// and throw held to it by aim and hold, and are all there again by
/// numbers. A clamp of a slider is not an input; every row with a range
/// keeps its value: speed, angle, direction, tilt and bank.
#[test]
fn the_switch_to_aim_and_hold_cuts_no_value_set_by_numbers() {
    use crate::throw_stage::settings::{Charge, aim};
    // High enough that the direction, under the balance, needs no scrolling.
    let mut player = Player::at(crate::headless::Headless::new(1280.0, 1000.0));
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    player.app.click("throw-exact").expect("the switch is there");
    player.settle();
    assert_eq!(player.state().mode, ThrowMode::Exact);
    let degrees = paper_geom::Angle::from_degrees;
    let set =
        ReleaseAngles { elevation: degrees(80.0), heading: degrees(-25.0), tilt: degrees(15.0), bank: degrees(-20.0) };
    (player.state().speed, player.state().angles) = (2.5, set);
    player.settle();
    player.app.click("throw-exact").expect("the switch is there");
    player.settle();
    assert_eq!(player.state().mode, ThrowMode::AimAndHold);
    let gentlest = gauge.speed(Charge::EMPTY);
    let shown = player.state().arrow(gauge);
    assert_eq!((shown.elevation.degrees(), shown.heading.degrees()), (aim::HIGHEST, -25.0), "{shown:?}");
    assert!((shown.speed - gentlest).abs() < 1e-9, "the gentlest toss: {shown:?}");
    let texts: Vec<String> = player.app.texts().iter().map(|text| text.text.clone()).collect();
    for number in ["60", "-25"] {
        let whole = format!("{number}{}", Unit::Degrees.suffix());
        assert!(texts.iter().any(|text| *text == number || *text == whole), "the panel shows {whole}: {texts:?}");
    }
    let Phase::Aiming(aiming) = player.phase().clone() else { panic!("the plane is in the hand") };
    let thrown = pending(player.state(), &aiming.hand, gauge);
    assert_eq!((thrown.angles.elevation.degrees(), thrown.angles.heading.degrees()), (aim::HIGHEST, -25.0));
    assert!((thrown.speed - gentlest).abs() < 1e-9, "a short press throws the gentlest toss: {thrown:?}");
    assert_eq!((player.state().speed, player.state().angles), (2.5, set), "the store keeps what was set");
    player.app.click("throw-exact").expect("the switch is there");
    player.settle();
    assert_eq!((player.state().speed, player.state().angles), (2.5, set), "by numbers again: all as set");
    let texts: Vec<String> = player.app.texts().iter().map(|text| text.text.clone()).collect();
    for (number, unit) in [
        ("80", Unit::Degrees),
        ("-25", Unit::Degrees),
        ("15", Unit::Degrees),
        ("-20", Unit::Degrees),
        ("2.5", Unit::MetresPerSecond),
    ] {
        let whole = format!("{number}{}", unit.suffix());
        assert!(texts.iter().any(|text| *text == number || *text == whole), "the panel shows {whole}: {texts:?}");
    }
}

/// The panel stays the complete way to set the throw (D118, review of step
/// A1, finding 5): by aim and hold its rows of the strength, the angle and
/// the direction take input, and set the arrow.
#[test]
fn by_aim_and_hold_the_panel_sets_what_the_arrow_shows() {
    // High enough that the direction, under the balance, needs no scrolling.
    let mut player = Player::at(crate::headless::Headless::new(1280.0, 1000.0));
    player.app.advance(FRAME);
    let gauge = player.session().gauge();
    let before = player.state().arrow(gauge);
    for (row, end) in [("throw-speed", 1.0), ("throw-angle", 0.0), ("throw-direction", 1.0)] {
        let slider = player.app.control(row).unwrap_or_else(|| panic!("{row} is a slider by aim and hold")).rect;
        let to = if end > 0.5 {
            slider.right_center() + egui::Vec2::new(200.0, 0.0)
        } else {
            slider.left_center() - egui::Vec2::new(200.0, 0.0)
        };
        player.app.drag(slider.center(), to);
        player.settle();
    }
    let after = player.state().arrow(gauge);
    assert!(
        after.speed > before.speed && after.elevation < before.elevation && after.heading > before.heading,
        "{before:?} {after:?}"
    );
    assert!(
        (after.speed - gauge.speed(crate::throw_stage::settings::Charge::FULL)).abs() < 1e-6,
        "the top of the gauge: {after:?}"
    );
}
