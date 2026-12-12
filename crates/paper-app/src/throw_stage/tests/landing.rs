//! After the flight: the plane comes to rest, and what a press, a drag and
//! the keys do on a result.

use egui::Key;
use paper_geom::{Angle, DVec3};

use super::{FRAME, Player};
use crate::throw_stage::SWAP_GUARD;
use crate::throw_stage::phase::{Aiming, Hand, Phase, Trigger};
use crate::throw_stage::settings::ThrowMode;
use crate::ui::widgets::Unit;

/// The corners of the plane as the last frame drew it, in the hall.
fn corners(player: &Player) -> Vec<DVec3> {
    let paper = player.app.scene().and_then(|scene| scene.paper.as_ref()).expect("the plane is drawn");
    let pose = paper.pose;
    let outlines = paper.geometry.panels().iter().flat_map(|panel| panel.outline().iter());
    outlines.map(|corner| pose.rotation * *corner + pose.translation).collect()
}

fn lowest(player: &Player) -> f64 {
    corners(player).iter().map(|corner| corner.y).fold(f64::MAX, f64::min)
}

fn highest(player: &Player) -> f64 {
    corners(player).iter().map(|corner| corner.y).fold(f64::MIN, f64::max)
}

fn in_the_hand(player: &Player) -> bool {
    matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. }))
}

/// The flight model ends a flight at the first contact, with the plane on
/// its nose. The screen lets it tip over and lie flat. That is shown, not
/// measured: the numbers of the flight stay.
#[test]
fn a_landed_plane_comes_to_rest_on_the_floor_and_the_measured_flight_stays() {
    let mut player = Player::desktop();
    player.state().speed = 7.0;
    player.state().angles.elevation = Angle::from_degrees(20.0);
    player.throw_exact();
    if let Phase::Flying(flying) = &mut player.session().phase {
        flying.pace = crate::throw_stage::flight::Pace::Fast;
    }
    while matches!(player.phase(), Phase::Flying(_)) {
        player.app.advance(0.0);
    }
    let landed = player.landed();
    let (numbers, last) = (landed.flown.report().numbers, *landed.flown.last());
    let takes = landed.comes_to_rest_in();
    assert!((0.2..3.0).contains(&takes), "it takes a moment, not a long time: {takes} s");
    let at_contact = player.paper();
    assert!(at_contact.translation.distance(last.position) < 0.5, "the first picture is the end of the flight");
    let stands = highest(&player);

    let mut poses = vec![at_contact];
    for _ in 0..((takes / FRAME).ceil() as usize + 2) {
        player.app.advance(0.0);
        poses.push(player.paper());
        assert!(lowest(&player) > -0.02, "the paper never sinks into the floor: {}", lowest(&player));
    }
    let steps: Vec<f64> = poses.windows(2).map(|pair| pair[0].translation.distance(pair[1].translation)).collect();
    assert!(steps.iter().all(|step| *step < 0.12), "it moves without a jump: {steps:?}");
    assert!(steps[0] > 0.0 || poses[0].rotation != poses[1].rotation, "it moves after the contact");
    let lies = player.paper();
    player.app.advance(0.5);
    assert_eq!(player.paper(), lies, "then it lies still");
    assert!(lowest(&player).abs() < 0.005, "on the floor: {}", lowest(&player));
    assert!(highest(&player) < stands.max(0.1), "flatter than it came down: {} m high", highest(&player));
    let slid = lies.translation.with_y(0.0).distance(at_contact.translation.with_y(0.0));
    assert!(slid < 0.6, "it slides a hand's width, not across the hall: {slid} m");

    // The numbers are the flight model's, from the first contact.
    let landed = player.landed();
    assert_eq!(landed.flown.report().numbers, numbers);
    let landing = landed.flown.ending().and_then(|ending| ending.landing()).expect("it landed");
    assert_eq!(numbers.distance, landing.distance, "the distance is the one of the first contact");
    assert!(player.app.shows_text(&Unit::Metres.format(numbers.distance)), "and that is on the card");
    assert!(player.sees(lies.translation) && player.sees(landing.point), "the picture holds the plane and the spot");
    player.app.advance(2.0);
    assert!(!player.app.repaint_after().is_zero(), "a plane at rest lets the window sleep");
}

/// The rule after a landing, the same for a mouse and a finger: a drag
/// turns the view, a press that does not move puts the plane back into the
/// hand, and neither throws.
#[test]
fn after_a_landing_a_drag_turns_the_view_and_a_press_brings_the_plane_back_to_the_hand() {
    for (mut player, finger) in [(Player::desktop(), false), (Player::phone(), true)] {
        for mode in [ThrowMode::AimAndHold, ThrowMode::Exact] {
            player.state().mode = mode;
            let flown = player.glide(3.0);
            player.show_landed(flown);
            let throws = player.state().throws;
            let before = player.app.camera().expect("a frame was drawn");
            let plane = player.paper().translation;

            let (from, to) = (player.in_view(0.4, 0.7), player.in_view(0.7, 0.8));
            if finger {
                player.app.touch_drag(from, to)
            } else {
                player.app.drag(from, to)
            };
            player.app.advance(0.3);
            assert!(matches!(player.phase(), Phase::Landed(_)), "finger {finger}, {mode:?}: a drag is no throw");
            assert_eq!(player.state().throws, throws);
            let turned = player.app.camera().expect("a frame was drawn");
            let side = |eye: DVec3| (eye - plane).normalize();
            assert!(side(turned.eye).dot(side(before.eye)) < 0.99, "the view turned around the plane");
            assert!(player.sees(plane), "and still shows it");
            assert!(player.offers_the_way_back(), "the way back is offered");
            assert!(player.app.is_visible("throw-again"), "the result stays");

            // A press that stays where it is, however long: back to the hand.
            // Above the middle of the view, for a finger too: since D116 the
            // card of a phone reaches up over the view's middle, so a tap
            // there lands on the card (D116 "Limits").
            let at = player.in_view(0.4, 0.7);
            if finger {
                player.finger_down(at);
                player.app.advance(0.4);
                player.finger_up(at);
            } else {
                player.press(at);
                player.app.advance(0.4);
                player.release(at);
            }
            player.app.advance(FRAME);
            assert!(in_the_hand(&player), "finger {finger}, {mode:?}: the plane is back in the hand");
            assert_eq!(player.state().throws, throws, "nothing was thrown");
            assert!(!player.app.is_visible("throw-again"), "the card went");
            let back = player.app.control("camera-follow").expect("it has its place in every phase");
            assert!(!back.enabled, "the view is the screen's again");
        }
    }
}

/// A click in the first moment after a landing is still the click that
/// skipped the flight, or the second of a double click.
#[test]
fn a_click_right_after_the_landing_keeps_the_result() {
    let mut player = Player::desktop();
    let flown = player.glide(3.0);
    player.show_landed(flown);
    player.session().changed_for = 0.0;
    player.app.click("view").expect("the view is there");
    assert!(matches!(player.phase(), Phase::Landed(_)), "the result stays for {SWAP_GUARD} s");
    player.app.advance(SWAP_GUARD);
    player.app.click("view").expect("the view is there");
    assert!(in_the_hand(&player));
}

/// From a result the space key throws, at once with the exact values and
/// by charging with aim and hold, and "Throw again" puts the plane back
/// into the hand (D90).
#[test]
fn from_a_result_the_space_key_throws_and_throw_again_puts_the_plane_back_into_the_hand() {
    let mut player = Player::desktop();
    player.state().mode = ThrowMode::Exact;
    let flown = player.glide(3.0);
    player.show_landed(flown);
    player.key_down(Key::Space);
    assert!(matches!(player.phase(), Phase::Flying(_)), "with exact values the key throws at once");
    assert_eq!(player.flying().flight.thrown(), player.state().settings());
    player.key_up(Key::Space);
    player.land();

    // By aim and hold the key charges, as it does with the plane in the hand.
    player.state().mode = ThrowMode::AimAndHold;
    player.app.advance(0.5);
    player.key_down(Key::Space);
    let Phase::Aiming(Aiming { hand: Hand::Charging(charging), .. }) = player.phase() else {
        panic!("the key charges a throw, not {:?}", player.phase())
    };
    assert_eq!(charging.by, Trigger::Key);
    player.app.advance(0.4);
    player.key_up(Key::Space);
    assert!(matches!(player.phase(), Phase::Flying(_)));
    player.land();
    let throws = player.state().throws;

    player.settle();
    player.app.click("throw-again").expect("the card offers it");
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })), "back in the hand");
    assert_eq!(player.state().throws, throws, "and nothing was thrown");
}

/// The camera at the end stands on the side the light comes from, near the
/// plane, and shows it beside the card.
#[test]
fn the_camera_at_the_end_shows_the_plane_large_beside_the_card() {
    for mut player in [Player::desktop(), Player::phone(), Player::phone_sideways()] {
        let flown = player.glide(3.0);
        player.show_landed(flown);
        player.app.advance(1.0);
        let plane = player.paper().translation;
        let camera = player.app.camera().expect("a frame was drawn");
        let away = camera.eye.distance(plane);
        assert!((0.5..4.0).contains(&away), "the camera stands {away} m from the plane");
        assert!(camera.eye.z < plane.z, "on the left of the flight, where the light comes from");
        let on_screen = player.on_screen(plane).expect("in front of the camera");
        let card = player.app.control("throw-result").expect("the card shows").rect;
        assert!(player.view().contains(on_screen) && !card.contains(on_screen), "{on_screen:?} is beside {card:?}");
    }
}
