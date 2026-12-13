//! A press after the screen became another (D92, review R21): for a moment
//! the screen takes none, so the second click of a double click never lands
//! on the tool that took the place of the one it was meant for.

use egui::Pos2;

use super::{FRAME, Player};
use crate::headless::Headless;
use crate::state::Step;
use crate::throw_stage::phase::Phase;
use crate::throw_stage::session::Look;
use crate::throw_stage::settings::ThrowMode;
use crate::throw_stage::{SWAP_GUARD, ThrowState};
use crate::ui::room::FOR_A_FINGER;

/// The windows of these tests: their size in points, and whether a finger
/// presses in them.
const WINDOWS: [(&str, [f32; 2], bool); 4] = [
    ("desktop 1280×800", [1280.0, 800.0], false),
    ("phone 390×844", [390.0, 844.0], true),
    ("the smallest phone upright (D111)", [FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y], true),
    ("phone 844×390", [844.0, 390.0], true),
];

/// A player at a window of `size`, a phone's if a finger presses.
fn player_at([width, height]: [f32; 2], finger: bool) -> Player {
    let app = Headless::new(width, height);
    Player::at(if finger { app.scale(2.0).touch(true) } else { app })
}

impl Player {
    /// A click, or a tap of a finger, at `at`: down in one frame, up in
    /// the next.
    fn hit_at(&mut self, finger: bool, at: Pos2) {
        if finger {
            self.finger_down(at);
            self.finger_up(at);
        } else {
            self.press(at);
            self.release(at);
        }
    }

    /// The plane in the open hand before any throw, with the screen's
    /// camera, and the screen settled.
    fn back_to_the_start(&mut self) {
        let session = self.session();
        session.back_to_hand();
        session.phase = Phase::in_hand(None);
        let fresh = ThrowState::default();
        let state = self.state();
        (state.mode, state.speed) = (fresh.mode, fresh.speed);
        self.settle();
    }

    /// A result on the screen.
    fn with_a_result(&mut self) {
        let flown = self.glide(3.0);
        self.put_landed(flown);
        // egui measures a new card for one frame before it shows it.
        self.app.advance(2.0 * FRAME);
    }

    /// Everything a press can change, in words.
    fn state_in_words(&mut self) -> String {
        let step = self.app.step();
        if step != Some(Step::Throw) {
            return format!("left the Throw step for {step:?}");
        }
        let phase = match self.phase() {
            Phase::Aiming(aiming) => format!("in the hand, {:?}", aiming.hand),
            Phase::Flying(flying) => format!("flying, {:?}", flying.pace),
            Phase::Landed(landed) => format!("landed, card {:?}", landed.card),
            Phase::Replay(replay) => format!("replay, playing {}, slow {}", replay.playing, replay.slow),
            Phase::Series(_) => "throwing twenty".to_owned(),
            Phase::SeriesDone(_) => "twenty thrown".to_owned(),
        };
        let own_view = matches!(self.session().look, Look::Own { .. });
        let (throws, aim) = (self.state().throws, self.state().aim());
        format!("{phase}; {throws} throws; aim {aim:?}; own view {own_view}")
    }
}

/// A control that changes what stands on the screen, and how to get the
/// screen from the start to where it shows.
struct Case {
    control: &'static str,
    stage: fn(&mut Player, bool),
}

/// Where the pointer presses for `control`: its middle.
fn target(player: &Player, control: &str) -> Option<Pos2> {
    player.app.control(control).filter(|control| control.enabled).map(|control| control.rect.center())
}

/// Flights long enough to be in the air when the tools are on again.
fn throw_far(player: &mut Player) {
    player.state().mode = ThrowMode::Exact;
    player.state().speed = 9.0;
    player.app.advance(FRAME);
}

const CASES: [Case; 12] = [
    Case { control: "throw", stage: |player, _| player.state().mode = ThrowMode::Exact },
    Case {
        control: "throw-skip",
        stage: |player, finger| {
            throw_far(player);
            let at = target(player, "throw").expect("the exact values have their button");
            player.hit_at(finger, at);
        },
    },
    Case { control: "throw-series", stage: |_, _| {} },
    Case {
        control: "throw-series-stop",
        stage: |player, finger| {
            throw_far(player);
            let at = target(player, "throw-series").expect("the tool row offers it");
            player.hit_at(finger, at);
        },
    },
    Case { control: "throw-repeat", stage: |player, _| player.with_a_result() },
    Case { control: "throw-again", stage: |player, _| player.with_a_result() },
    Case { control: "throw-plane", stage: |player, _| player.with_a_result() },
    Case { control: "replay", stage: |player, _| player.with_a_result() },
    Case {
        control: "replay-close",
        stage: |player, finger| {
            player.with_a_result();
            let at = target(player, "replay").expect("the card offers it");
            player.hit_at(finger, at);
        },
    },
    // The timeline that floats at the bottom of the view (D116).
    Case { control: "replay-time-play", stage: |player, _| player.with_a_result() },
    // Where the result's card is the short one.
    Case { control: "card-hide", stage: |player, _| player.with_a_result() },
    Case {
        control: "card-show",
        stage: |player, finger| {
            player.with_a_result();
            if let Some(at) = target(player, "card-hide") {
                player.hit_at(finger, at);
            }
        },
    },
];

/// A double click, or a double tap, on each control that makes the screen
/// another does what one click does, in every window: the second press
/// lands on what took the place of the control and is not taken. Review
/// R21 found a series started by a double click on "Skip to the end", the
/// Throw step left by one on "Back to the result", and a throw by one on
/// "Throw again".
///
/// Two players do each case: one presses once, the other twice, and both
/// see the same frames. They must end in the same state.
#[test]
fn a_double_click_does_what_one_click_does() {
    for (window, size, finger) in WINDOWS {
        let mut twins = [player_at(size, finger), player_at(size, finger)];
        let mut ran = Vec::new();
        for case in &CASES {
            // The second press at once, and at the end of a slow double click.
            for gap in [0.0, 0.3] {
                let mut ends = Vec::new();
                for (presses, player) in [1, 2].into_iter().zip(&mut twins) {
                    player.back_to_the_start();
                    (case.stage)(player, finger);
                    // Until the screen takes presses again, in the frames
                    // of a slow machine: a series gets little done in
                    // them, so "Stop" is still there.
                    for _ in 0..10 {
                        player.app.pause(0.05);
                    }
                    assert!(player.session().takes_presses(), "{window}: 0.5 s after the last change");
                    let before = player.state_in_words();
                    let Some(at) = target(player, case.control) else { continue };
                    player.hit_at(finger, at);
                    player.app.advance(gap);
                    if presses == 2 {
                        player.hit_at(finger, at);
                    } else {
                        // The two frames of the second press.
                        player.app.advance(0.0);
                        player.app.advance(0.0);
                    }
                    player.app.advance(2.0 * FRAME);
                    ends.push((before, player.state_in_words()));
                }
                let name = format!("{window}, {}, the second press {gap} s later", case.control);
                let [(before, once), (_, twice)] = &ends[..] else {
                    assert!(ends.is_empty(), "{name}: the twins see the same screen");
                    continue;
                };
                assert_ne!(once, before, "{name}: one press changes the screen");
                assert_eq!(twice, once, "{name}: the second press changes nothing");
                ran.push(case.control);
            }
        }
        ran.dedup();
        let everywhere = ["throw", "throw-skip", "throw-series", "throw-series-stop", "throw-repeat", "throw-again"];
        let wide = window.starts_with("desktop");
        let short_card = !wide && window != "phone 390×844";
        // The timeline floats over the view in every window (D116). In a
        // low window the result card covers the landed plane, which then
        // takes no press (D118).
        let plane = (!short_card).then_some("throw-plane");
        for control in everywhere.into_iter().chain(plane).chain(["replay", "replay-close", "replay-time-play"]) {
            assert!(ran.contains(&control), "{window}: {control} was pressed: {ran:?}");
        }
        assert_eq!(ran.contains(&"card-hide"), short_card, "{window}: {ran:?}");
        assert_eq!(ran.contains(&"card-show"), short_card, "{window}: {ran:?}");
    }
}

/// While the screen takes no press, the controls of the phase are drawn
/// off: for [`SWAP_GUARD`] seconds after the screen became another, and for
/// as long as a button that was down in that time stays down. They turn on
/// again without any input, and the keys are taken all the time.
#[test]
fn the_controls_of_a_phase_are_off_for_a_moment_after_the_screen_changed() {
    let on = |player: &Player, control: &str| {
        player.app.control(control).unwrap_or_else(|| panic!("{control} is on the screen")).enabled
    };
    let mut player = Player::desktop();
    let flown = player.glide(3.0);
    player.show_landed(flown);
    assert!(on(&player, "replay") && on(&player, "throw-series") && on(&player, "throw-again"));
    player.app.click("replay-time-play").expect("the timeline has it");
    assert!(matches!(player.phase(), Phase::Replay(replay) if replay.playing));
    player.app.key(egui::Key::Space);
    assert!(matches!(player.phase(), Phase::Replay(replay) if !replay.playing), "the key pauses the replay");
    // The timeline is drawn off too; the kit does not tell the tests so.
    for control in ["replay-close", "throw-series", "throw-repeat"] {
        assert!(!on(&player, control), "{control} is off right after the replay began");
    }
    player.app.advance(SWAP_GUARD);
    for control in ["replay-close", "throw-series", "throw-repeat"] {
        assert!(on(&player, control), "{control} is on again");
    }

    // The plane lands while the button is down: no press is taken before
    // the button is up, however long that takes, and the release is none.
    let mut player = Player::desktop();
    player.throw_exact();
    player.app.advance(SWAP_GUARD + FRAME);
    let at = player.plane_at();
    player.press(at);
    player.land();
    player.app.advance(1.0);
    assert!(matches!(player.phase(), Phase::Landed(_)));
    assert!(!on(&player, "throw-again") && !on(&player, "throw"), "off while the button is down");
    player.release(at);
    assert!(matches!(player.phase(), Phase::Landed(_)), "the release brings no next throw");
    assert!(!on(&player, "throw-again"), "off in the frame of the release");
    player.app.advance(FRAME);
    assert!(on(&player, "throw-again") && on(&player, "throw"), "on once the button is up");

    // A press that goes down in the moment without presses and comes up
    // after it is no click on the view.
    let mut player = Player::desktop();
    let flown = player.glide(3.0);
    player.show_landed(flown);
    // The stage asks for frames until the controls are on again: on a
    // result at rest nothing else does.
    assert!(!player.session().animating(), "a result at rest asks for no frame");
    player.session().changed_for = SWAP_GUARD - 1.5 * FRAME;
    assert!(player.session().animating(), "the moment without presses asks for one");
    let at = player.plane_at();
    player.press(at);
    player.app.advance(4.0 * FRAME);
    player.release(at);
    player.app.advance(2.0 * FRAME);
    assert!(matches!(player.phase(), Phase::Landed(_)), "the result stays: {:?}", player.phase());
    player.app.click("throw-plane").expect("the plane takes presses");
    assert!(matches!(player.phase(), Phase::Aiming(_)), "a press on it after it puts the plane back");
}

/// Where the tools on the view of a phone flow into two lines, the place
/// beside the shorter line is hall: a finger that drags there turns the
/// view, and the tools do not swallow the press (D116). By aim and hold
/// they flow into two lines on the narrowest phone, the second shorter;
/// with the exact values, "Throw" makes the two lines equally long.
#[test]
fn the_hall_beside_the_shorter_line_of_tools_takes_a_finger() {
    let mut player = player_at([FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y], true);
    player.settle();
    let tools = ["throw", "throw-series", "throw-repeat", "throw-forces", "card-show", "camera-follow"];
    let rects: Vec<egui::Rect> =
        tools.into_iter().filter_map(|name| player.app.control(name)).map(|c| c.whole).collect();
    let first_top = rects.iter().map(|rect| rect.top()).fold(f32::INFINITY, f32::min);
    let (first, second): (Vec<_>, Vec<_>) = rects.iter().partition(|rect| rect.top() < first_top + 1.0);
    assert!(!second.is_empty(), "the tools flow into two lines: {rects:?}");
    let right = |line: &[&egui::Rect]| line.iter().map(|rect| rect.right()).fold(f32::NEG_INFINITY, f32::max);
    let (first_right, second_right) = (right(&first), right(&second));
    assert!(second_right + 40.0 < first_right, "the second line is the shorter: {first_right} and {second_right}");
    let from = Pos2::new((first_right + second_right) / 2.0, second[0].center().y);
    assert!(!player.offers_the_way_back(), "the view is the screen's own before the drag");
    let view = player.view();
    let to = from + (view.center() - from).normalized() * 0.25 * view.width();
    player.app.touch_drag(from, to);
    player.app.advance(0.3);
    assert!(player.offers_the_way_back(), "a drag from {from:?} beside the tools turns the view");
}
