//! "Throw again" and "Repeat the throw" (D90): the last throw is one value
//! that lasts from a throw to the next, and a repeat reads nothing else.

use std::f64::consts::SQRT_2;

use egui::Pos2;

use super::{Player, off_the_aim};
use crate::throw_stage::phase::{Phase, SetThrow, ThrowOrigin};
use crate::throw_stage::settings::{Paper, SHORT_PRESS, ThrowMode, ThrowSettings, scatter};

/// How a player of these tests presses a control and throws by aim and hold.
#[derive(Debug, Clone, Copy, PartialEq)]
enum With {
    Mouse,
    Finger,
}

impl Player {
    fn with(with: With) -> Player {
        match with {
            With::Mouse => Player::desktop(),
            With::Finger => Player::phone(),
        }
    }

    fn hit(&mut self, with: With, control: &str) {
        let hit = match with {
            With::Mouse => self.app.click(control),
            With::Finger => self.app.tap(control),
        };
        hit.unwrap_or_else(|error| panic!("{with:?}: {error}"));
    }

    /// Turns the throw arrow's shaft toward `at` (D118), then holds the
    /// plane for `seconds` and lets go (D117).
    fn aim_and_hold(&mut self, with: With, at: Pos2, seconds: f64) {
        let shaft = self.handle("throw-arrow-shaft");
        match with {
            With::Mouse => self.aim_at(at),
            With::Finger => {
                self.finger_down(shaft);
                self.finger_to(shaft.lerp(at, 0.5));
                self.finger_to(at);
                self.finger_up(at);
            }
        }
        let plane = self.plane_at();
        match with {
            With::Mouse => self.press(plane),
            With::Finger => self.finger_down(plane),
        }
        self.app.advance(seconds);
        match with {
            With::Mouse => self.release(plane),
            With::Finger => self.finger_up(plane),
        }
    }

    /// The values in the air.
    fn thrown(&self) -> ThrowSettings {
        self.flying().flight.thrown()
    }
}

/// The repeat `thrown` is the throw `set` within the scatter of one throw
/// of "Throw it 20 times".
fn assert_repeats(thrown: &ThrowSettings, set: SetThrow, player: &mut Player, case: &str) {
    let meant = set.intended(player.session().gauge());
    assert!((thrown.speed / meant.speed - 1.0).abs() <= scatter::SPEED, "{case}: {thrown:?} repeats {meant:?}");
    let off = |thrown: f64, meant: f64| (thrown - meant).abs();
    let angles = (thrown.angles, meant.angles);
    assert!(
        off(angles.0.elevation.degrees(), angles.1.elevation.degrees()) <= scatter::DIRECTION,
        "{case}: {thrown:?}"
    );
    assert!(off(angles.0.heading.degrees(), angles.1.heading.degrees()) <= scatter::DIRECTION, "{case}: {thrown:?}");
    assert!(off(angles.0.tilt.degrees(), angles.1.tilt.degrees()) <= scatter::TILT, "{case}: {thrown:?}");
    assert!(off(angles.0.bank.degrees(), angles.1.bank.degrees()) <= scatter::BANK, "{case}: {thrown:?}");
}

/// Thirty rounds of a landing and "Repeat the throw", from the result card,
/// from the hand after "Throw again", and after a replay: every repeat is
/// made from the first throw as the player set it, its aim and its strength
/// exactly, by aim and hold and with the exact values, with a mouse and
/// with a finger (review R21: by aim and hold the strength drifted to 0.9
/// of the first throw, because a repeat from the hand started from the
/// values the last repeat flew).
#[test]
fn throw_again_and_repeat_the_throw_keep_the_first_throw_for_thirty_rounds() {
    for (with, mode) in [
        (With::Mouse, ThrowMode::AimAndHold),
        (With::Finger, ThrowMode::AimAndHold),
        (With::Mouse, ThrowMode::Exact),
        (With::Finger, ThrowMode::Exact),
    ] {
        let case = format!("{with:?}, {mode:?}");
        let mut player = Player::with(with);
        match mode {
            ThrowMode::AimAndHold => {
                let at = player.in_view(0.4, 0.6);
                player.aim_and_hold(with, at, 0.5);
            }
            ThrowMode::Exact => {
                player.state().mode = ThrowMode::Exact;
                player.state().speed = 7.5;
                player.app.advance(0.5);
                player.hit(with, "throw");
            }
        }
        let Some(ThrowOrigin::Player(first)) = player.phase().origin() else { panic!("{case}: the player threw") };
        assert_eq!(first.mode(), mode, "{case}");
        let (aim, fields) = (player.state().aim(), player.state().settings());
        let mut speeds = Vec::new();
        for round in 0..30 {
            player.land();
            player.settle();
            match round % 3 {
                // Straight from the result.
                0 => {}
                // From the hand.
                1 => {
                    player.hit(with, "throw-again");
                    player.settle();
                    assert!(matches!(player.phase(), Phase::Aiming(_)), "{case}, round {round}: in the hand");
                }
                // After a replay.
                _ => {
                    player.hit(with, "replay");
                    player.app.advance(0.6);
                    player.hit(with, "replay-close");
                    player.settle();
                }
            }
            assert_eq!(player.phase().to_repeat(), Some(first), "{case}, round {round}: the throw to repeat");
            player.hit(with, "throw-repeat");
            let origin = player.flying().origin;
            assert_eq!(origin, ThrowOrigin::Repeat(first), "{case}, round {round}: a repeat of the first throw");
            let thrown = player.thrown();
            assert_repeats(&thrown, first, &mut player, &format!("{case}, round {round}"));
            assert_eq!(player.state().aim(), aim, "{case}, round {round}: no throw moves the aim");
            if mode == ThrowMode::Exact {
                assert_eq!(player.state().settings(), fields, "{case}, round {round}: the fields stay");
            }
            speeds.push(thrown.speed);
        }
        speeds.dedup();
        assert!(speeds.len() > 20, "{case}: another release each time: {speeds:?}");
    }
}

/// A pointer that crosses the hall on its way to a button aims nothing: the
/// aim moves with a drag of the throw arrow (D118). So "Repeat the throw" after "Throw
/// again" throws where the last throw went, wherever the pointer went in
/// between (review R21: the aim went from 15° up to 9.6° down on the way to
/// the tool row).
#[test]
fn a_pointer_that_crosses_the_hall_moves_neither_the_aim_nor_the_repeat() {
    let mut player = Player::desktop();
    let at = player.in_view(0.4, 0.6);
    let gauge = player.session().gauge();
    let arrow_charge = player.state().charge(gauge);
    player.aim_and_hold(With::Mouse, at, 0.5);
    let Some(ThrowOrigin::Player(first)) = player.phase().origin() else { panic!("the player threw") };
    let aim = player.state().aim();
    let SetThrow::Aimed { aim: set, charge } = first else { panic!("thrown by aim and hold: {first:?}") };
    assert_eq!(set, aim, "the last throw has the aim of the press");
    assert!(
        (charge.fraction() - arrow_charge.raised(0.5 - SHORT_PRESS).fraction()).abs() < 1e-9,
        "and the arrow's charge, raised by half a second: {charge:?}"
    );
    player.land();
    player.settle();
    player.app.click("throw-again").expect("the card offers it");
    player.settle();
    for (across, up) in [(0.9, 0.9), (0.1, 0.2), (0.5, 0.05), (0.2, 0.01)] {
        let over = player.in_view(across, up);
        player.app.mouse_move(over);
        player.app.advance(0.1);
        assert_eq!(player.state().aim(), aim, "the pointer at {over:?} aims nothing");
    }
    player.app.click("throw-repeat").expect("the tool row offers it");
    assert_eq!(player.flying().origin, ThrowOrigin::Repeat(first));
    let thrown = player.thrown();
    let off = off_the_aim(&thrown, aim);
    assert!(off <= scatter::DIRECTION * SQRT_2, "the repeat is {off}° off the aim of the last throw: {thrown:?}");
    assert_repeats(&thrown, first, &mut player, "after the pointer crossed the hall");
}

/// A repeat is told apart from the throw it repeats: it flies other values
/// than the fields show, so it is no throw "with the exact values, as the
/// fields stood". Right after the switch "Paper bends" was flipped, "Repeat
/// the throw" from the result flies the very values of the flight on the
/// card, made as that flight was (D73).
#[test]
fn a_repeat_is_not_an_exact_throw_and_the_same_throw_the_other_way_is() {
    let mut player = Player::desktop();
    player.throw_exact();
    let fields = player.state().settings();
    assert_eq!(player.flying().origin, ThrowOrigin::Player(SetThrow::Exact(fields)));
    assert_eq!(player.thrown(), fields, "the exact values fly as they are");
    player.land();
    player.settle();
    player.app.click("throw-repeat").expect("the tool row offers it");
    let repeat = player.flying().origin;
    assert_eq!(repeat, ThrowOrigin::Repeat(SetThrow::Exact(fields)));
    let scattered = player.thrown();
    assert_ne!(scattered, fields, "a repeat is changed a little");
    assert_eq!(player.state().settings(), fields, "and leaves the fields as the player set them");
    player.land();
    player.settle();

    player.state().paper = Paper::Bending;
    player.app.advance(0.1);
    player.app.click("throw-repeat").expect("the tool row offers it");
    assert_eq!(player.thrown(), scattered, "the same values the other way");
    assert_eq!(player.flying().origin, repeat, "made as the flight on the card was");
    assert_eq!(player.flying().flight.paper(), Paper::Bending);
    player.land();
    player.settle();
    // The next one is an ordinary repeat again.
    player.app.click("throw-repeat").expect("the tool row offers it");
    assert_ne!(player.thrown(), scattered);
    assert_eq!(player.flying().origin, repeat);
}

/// "Repeat the throw" is on exactly while there is a throw to repeat and
/// the plane is in the open hand or a result shows: off before the first
/// throw, in the air and while a throw is charged.
#[test]
fn repeat_the_throw_is_on_while_there_is_a_throw_to_repeat() {
    let mut player = Player::desktop();
    let on = |player: &Player| player.app.control("throw-repeat").expect("it is there in every phase").enabled;
    assert!(!on(&player) && player.phase().to_repeat().is_none(), "no throw yet");
    let at = player.plane_at();
    player.press(at);
    player.app.advance(0.3);
    assert!(!on(&player), "while a throw is charged");
    player.release(at);
    player.app.advance(0.1);
    assert!(!on(&player), "in the air");
    player.land();
    player.settle();
    assert!(on(&player), "with a result");
    player.app.click("throw-again").expect("the card offers it");
    player.settle();
    assert!(on(&player), "back in the hand");
    // A result put on the screen without a throw, as the reference
    // pictures do, has its throw to repeat too.
    let mut player = Player::desktop();
    let flown = player.glide(3.0);
    player.show_landed(flown);
    assert!(on(&player), "a landed flight can be repeated");
}
