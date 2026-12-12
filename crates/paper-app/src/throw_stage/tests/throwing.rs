//! The two ways to throw (D18 "Throwing"): aim and hold with the mouse, a
//! finger and the keys, and the exact values.

use egui::Key;
use paper_geom::{Angle, DVec3};

use super::{FRAME, Player, off_the_aim};
use crate::throw_stage::phase::{Aiming, Hand, Phase};
use crate::throw_stage::settings::{GENTLEST, ReleaseAngles, Strength, ThrowMode, range, release_error};
use crate::ui::widgets::Unit;

/// The direction the plane's nose points in, and where the drawn arc ends.
fn hand_and_arc(player: &Player) -> (DVec3, DVec3) {
    let scene = player.app.scene().expect("a frame was drawn");
    let nose = scene.paper.as_ref().expect("the plane is in the hand").pose.rotation * DVec3::X;
    (nose, scene.lines.last().expect("the arc is drawn").to)
}

fn charging(player: &Player) -> bool {
    matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }))
}

fn fill(player: &Player) -> f32 {
    player.app.control("charge-fill").expect("the gauge shows while a throw is charged").rect.height()
}

/// A press on the hall aims there, and the aim follows the pointer while
/// the button is down. A pointer that only passes over the hall aims
/// nothing (review R21).
#[test]
fn the_plane_in_the_hand_and_the_arc_follow_the_pressed_pointer() {
    let mut player = Player::desktop();
    let resting = player.state().aim;
    let high_right = player.in_view(0.85, 0.8);
    player.app.mouse_move(high_right);
    assert_eq!(player.state().aim, resting, "a pointer over the hall aims nothing");
    player.press(high_right);
    let aim = player.state().aim;
    assert!(aim.elevation.degrees() > 30.0 && aim.heading.degrees() > 15.0, "{aim:?}");
    let (nose, arc_end) = hand_and_arc(&player);
    assert!(nose.y > 0.4 && nose.z > 0.1, "the plane points up and to the right, as it will fly: {nose}");
    assert!(arc_end.x > 0.5 && arc_end.z > 0.2, "and the arc leads there: {arc_end}");
    assert!(player.sees(DVec3::new(0.0, 1.8, 0.0)), "the hand is in the picture");

    let low_left = player.in_view(0.15, 0.1);
    player.app.mouse_move(low_left);
    player.app.advance(FRAME);
    let aim = player.state().aim;
    assert!(aim.elevation.degrees() < 0.0 && aim.heading.degrees() < -15.0, "{aim:?}");
    let (nose, arc_end) = hand_and_arc(&player);
    assert!(nose.y < 0.1 && nose.z < -0.1, "{nose}");
    assert!(arc_end.z < -0.2 && arc_end.y < 0.1, "a flat throw's arc ends on the floor: {arc_end}");
    // Called off, the aim stays where the player left it.
    player.key_down(Key::Escape);
    player.key_up(Key::Escape);
    player.release(low_left);
    player.app.mouse_move(high_right);
    assert!(!charging(&player) && player.state().aim == aim, "the aim stays: {:?}", player.state().aim);

    assert!(player.app.shows_text(&Unit::Degrees.format(aim.elevation.degrees())), "the panel names the angle");
    // The arc is the path of a heavy ball thrown so: it reaches the floor,
    // also from a throw up the hall (request 81).
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 10.0;
    player.state().angles.elevation = Angle::from_degrees(20.0);
    player.app.advance(FRAME);
    let (_, arc_end) = hand_and_arc(&player);
    assert!(arc_end.y < 0.2 && arc_end.x > 8.0, "it ends at the floor, far beyond 4 m: {arc_end}");
}

#[test]
fn holding_fills_the_gauge_and_letting_go_throws_what_it_showed() {
    let mut player = Player::desktop();
    let aim = player.in_view(0.7, 0.6);
    let camera = player.app.camera();
    player.press(aim);
    assert!(player.app.is_visible("charge-gauge") && player.app.is_visible("throw-cancel"));
    let gauge = player.app.control("charge-gauge").expect("it shows").rect;
    assert!(gauge.left() > aim.x && gauge.y_range().contains(aim.y), "beside the pointer: {gauge:?}");
    let start = fill(&player);
    player.app.advance(0.3);
    let a_third = fill(&player);
    let (_, slow_arc) = hand_and_arc(&player);
    player.app.advance(0.3);
    let half = fill(&player);
    let (_, fast_arc) = hand_and_arc(&player);
    assert!(start < a_third && a_third < half, "the gauge fills: {start} {a_third} {half}");
    assert!(fast_arc.x > slow_arc.x, "and the arc reaches farther with it: {slow_arc} {fast_arc}");
    for mark in Strength::ALL {
        assert!(player.app.shows_text(crate::throw_stage::text::strength(mark)), "{mark:?} is named");
    }

    // The pointer wanders while the button is down: that aims, and the
    // view stays as it is.
    player.app.mouse_move(aim + egui::vec2(30.0, -20.0));
    player.app.mouse_move(aim);
    assert_eq!(player.app.camera(), camera, "a held press is no drag on the view");
    player.app.advance(1.0);
    let full = fill(&player);
    player.app.advance(0.5);
    assert_eq!(fill(&player), full, "a full gauge stays full");
    assert!(player.app.shows_text(&Unit::MetresPerSecond.format(Strength::Hard.speed())), "it shows the speed");

    player.release(aim);
    let thrown = player.flying().flight.thrown();
    assert_eq!(thrown.speed, Strength::Hard.speed());
    assert!(!player.app.is_visible("charge-gauge") && !player.app.is_visible("throw-cancel"));
    assert_eq!(player.state().settings(), thrown, "the exact fields hold the throw");
}

/// The release of a hard throw is off by a little, the same way every time
/// the same throws are made, and the result card says what was thrown.
#[test]
fn a_hard_throw_is_released_a_little_off_and_the_card_says_how() {
    let throw = || {
        let mut player = Player::desktop();
        let aim = player.in_view(0.5, 0.5);
        player.press(aim);
        let aimed = player.state().aim;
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
    assert_eq!(player.state().aim, aimed, "the aim stays the player's");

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
    let aim = player.state().aim;
    let bound = release_error::DIRECTION.1;
    let mut widest: f64 = 0.0;
    for throw in 0..30 {
        player.app.key_down(Key::Space);
        player.app.advance(1.3);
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
        assert_eq!(player.state().angles, thrown.angles, "the exact fields hold the throw");
        player.session().phase = Phase::default();
    }
    // The fields show it as it was: opening them changes nothing.
    let held = player.state().settings();
    player.app.click("throw-exact").expect("the throw panel has the switch");
    player.app.advance(FRAME);
    assert_eq!(player.state().settings(), held, "the exact fields keep the throw");
}

#[test]
fn a_tap_within_one_frame_is_the_gentlest_toss() {
    let mut player = Player::desktop();
    player.app.tap_lasting("view", 0.0).expect("the view is there");
    let thrown = player.flying().flight.thrown();
    assert!(thrown.speed >= GENTLEST && thrown.speed < Strength::Toss.speed(), "{} m/s", thrown.speed);
}

/// No hand throws without an error, and none makes the same error twice:
/// two of the gentlest tosses at the same aim leave the hand a little
/// differently, neither with its wings exactly level. With the exact
/// values, exact means exact: the same throw again is the same flight.
#[test]
fn two_gentle_throws_at_the_same_aim_differ_slightly_and_exact_throws_do_not() {
    let mut player = Player::desktop();
    player.app.tap_lasting("view", 0.0).expect("the view is there");
    let first = player.flying().flight.thrown();
    player.land();
    // "Throw again" puts the plane back into the hand, and the same tap
    // throws the same aim with the same strength once more.
    player.app.click("throw-again").expect("the card offers it");
    player.settle();
    player.app.tap_lasting("view", 0.0).expect("the view is there");
    let second = player.flying().flight.thrown();
    assert_eq!(first.speed, second.speed);
    assert_ne!(first.angles, second.angles, "another error each time");
    for thrown in [first, second] {
        let bank = thrown.angles.bank.degrees().abs();
        assert!((0.25..=1.0).contains(&bank), "a small bank, never none: {bank}°");
    }
    let apart = (first.angles.heading.degrees() - second.angles.heading.degrees()).abs();
    assert!(apart <= 1.0, "slightly: {apart}° apart");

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
    let aim = player.in_view(0.5, 0.5);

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

#[test]
fn a_finger_aims_by_dragging_and_throws_by_lifting_with_the_gauge_above_it() {
    let mut player = Player::phone();
    let start = player.in_view(0.5, 0.3);
    player.finger_down(start);
    player.app.advance(0.2);
    let gauge = player.app.control("charge-gauge").expect("the gauge shows").rect;
    // Above the finger, or beside it where the plane in the hand is above.
    assert!(gauge.center().y <= start.y + 1.0 && !gauge.expand(8.0).contains(start), "not under the hand: {gauge:?}");
    let before = player.state().aim;
    let camera = player.app.camera();

    let to = player.in_view(0.8, 0.7);
    player.finger_to(to);
    let after = player.state().aim;
    assert!(after.elevation.degrees() > before.elevation.degrees(), "dragging up aims higher");
    assert!(after.heading.degrees() > before.heading.degrees() + 10.0, "dragging right aims right");
    let gauge = player.app.control("charge-gauge").expect("the gauge shows").rect;
    assert!(gauge.bottom() < to.y && player.view().contains_rect(gauge), "the gauge follows the finger: {gauge:?}");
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
    let before = player.state().aim;
    for key in [Key::ArrowRight, Key::ArrowRight, Key::ArrowRight, Key::ArrowUp, Key::ArrowUp, Key::ArrowLeft] {
        player.app.key(key);
    }
    let aimed = player.state().aim;
    assert!((aimed.heading.degrees() - before.heading.degrees() - 2.0).abs() < 1e-9, "{aimed:?}");
    assert!((aimed.elevation.degrees() - before.elevation.degrees() - 2.0).abs() < 1e-9, "{aimed:?}");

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
    assert!((charge.fraction() - 0.55).abs() < 0.1, "about 0.65 s of hold: {} m/s", thrown.speed);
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
    let aim = player.in_view(0.7, 0.6);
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
    assert_eq!(player.state().settings(), by_hand, "the fields hold the throw made by hand");
    // The field shows the number, and its unit beside it.
    assert!(player.app.shows_text(&format!("{:.1}", by_hand.speed)));

    // One value changed with its slider, the rest as thrown.
    let slider = player.app.control("throw-angle").expect("it shows").rect;
    player.app.drag(slider.center(), slider.right_center() - egui::vec2(4.0, 0.0));
    let changed = player.state().settings();
    assert!(changed.angles.elevation.degrees() > by_hand.angles.elevation.degrees() + 5.0, "{changed:?}");
    assert_eq!((changed.speed, changed.angles.bank), (by_hand.speed, by_hand.angles.bank));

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

    // Back to aim and hold: a click on the hall puts the plane back into
    // the hand, and a press there charges.
    player.land();
    player.app.click("throw-exact").expect("the switch is there");
    assert_eq!(player.state().mode, ThrowMode::AimAndHold);
    // A click in the first moment after a landing is still the click that
    // skipped the flight. The click goes where the press will go: the
    // middle of the view can lie under the card of a long result.
    player.app.advance(0.5);
    player.press(aim);
    player.release(aim);
    assert!(matches!(player.phase(), Phase::Aiming(Aiming { hand: Hand::Open, .. })), "the plane is in the hand");
    // A moment later: the second click of a double click charges nothing (D92).
    player.settle();
    player.press(aim);
    player.app.advance(FRAME);
    assert!(charging(&player), "a press on the hall charges the next throw");
}
