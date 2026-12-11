//! Which floating parts of the fold screen are dialogs. The question about
//! later steps is one: nothing behind it takes input, also not in its first
//! frames. The lists of the tool rows are not: a press beside one closes
//! it; while one is open, the other free buttons are off (D88). The measure
//! card is not either: it belongs to the line that waits, and what lies
//! around it stays live.

use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use paper_fold::Preset;
use paper_geom::DVec2;

use super::Player;
use super::folding::{W, aim_the_corner_fold};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{Draft, Pick};
use crate::fold_stage::{Action, FoldTool, Kind, Menu, Progress};
use crate::plane::Origin;

/// The dart shown after its first step, with the corner fold aimed: "Fold"
/// asks whether the later steps may go.
fn about_to_ask(phone: bool) -> Player {
    let dart = Origin::Preset(Preset::ClassicDart);
    let mut player = if phone { Player::phone(dart) } else { Player::desktop(dart) };
    player.show_shape_controls();
    player.push("fold-step-1");
    player.close_the_sheet();
    aim_the_corner_fold(&mut player);
    assert!(player.can_press("fold-commit"), "the corner fold waits");
    player
}

/// How a press reaches a control in the first frame after the question.
#[derive(Debug, Clone, Copy)]
enum Press {
    /// Down in the first frame, up in the second.
    OverTwoFrames,
    /// Down and up within the first frame, as on a device that draws slowly.
    InOneFrame,
}

impl Player {
    /// Presses "Fold" and returns at once: the frame of the release is the
    /// last one run, so the next press falls into the first frame after it.
    fn ask(&mut self) {
        let at = self.app.control("fold-commit").expect("the line waits").rect.center();
        self.down(at);
        self.up(at);
        assert!(matches!(self.action(), Action::Confirming { .. }), "{:?}", self.action());
    }

    fn press(&mut self, at: Pos2, press: Press) {
        match press {
            Press::OverTwoFrames => {
                self.down(at);
                self.up(at);
            }
            Press::InOneFrame => {
                let button = |pressed| Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                self.send([Event::PointerMoved(at), button(true), button(false)]);
            }
        }
        self.app.advance(0.1);
    }

    /// What a press behind the question could change: the program, the
    /// paper shown, the step, what the player is doing, the tool, "Mirror"
    /// and the camera.
    fn behind(&self) -> String {
        let (program, progress, step) = (self.program(), self.state().progress, self.app.step());
        let (action, tool, mirror, camera) = (self.action(), self.state().tool, self.state().mirror, self.app.camera());
        format!("{program:?}\n{progress:?} {step:?}\n{action:?}\n{tool:?} {mirror}\n{camera:?}")
    }
}

/// Each control of the fold screen and of the top bar that can lie under
/// the question, pressed in the first frame after the press that asked it,
/// and a drag on the view in those frames: nothing behind the question
/// changes. The grip and the tabs of a phone's sheet are the shell's and
/// are not pressed here: `Core::covered` does not withhold them behind a
/// dialog of a screen.
#[test]
fn nothing_behind_the_question_about_later_steps_takes_input_in_its_first_frames() {
    for phone in [false, true] {
        let names: &[&str] = if phone {
            &["fold-cancel", "fold-flip", "undo", "redo", "step-shape", "step-throw"]
        } else {
            &["fold-cancel", "fold-flip", "fold-mirror", "fold-step-0", "step-delete", "undo", "step-shape"]
        };
        for &name in names {
            for press in [Press::OverTwoFrames, Press::InOneFrame] {
                let mut player = about_to_ask(phone);
                let at = player.app.control(name).unwrap_or_else(|| panic!("{name} shows")).rect.center();
                player.ask();
                let before = player.behind();
                player.press(at, press);
                assert_eq!(player.behind(), before, "phone: {phone}, {name} took a press {press:?}");
            }
        }

        let mut player = about_to_ask(phone);
        let view = player.view();
        player.ask();
        let before = player.behind();
        let from = view.center() + egui::vec2(view.width() / 4.0, 0.0);
        player.down(from);
        for step in 1..=4 {
            player.to(from + egui::vec2(-20.0, 10.0) * step as f32);
        }
        player.up(from + egui::vec2(-80.0, 40.0));
        player.app.advance(0.1);
        assert_eq!(player.behind(), before, "phone: {phone}, a drag on the view behind the question");

        // The question answers, and the line waits again.
        player.push("fold-discard-cancel");
        assert!(player.waiting().is_some(), "{:?}", player.action());
    }
}

/// Draws the lock line of the Nakamura lock after its 7th step, a valley
/// fold over several flaps, with the free tool and Mirror off.
fn draw_the_lock_line(player: &mut Player) {
    player.mirror(false);
    player.tool(FoldTool::Free);
    player.kind(Kind::Valley);
    // The lock line lies level, 109.3 mm above the bottom edge.
    player.drag(player.at_place(DVec2::new(0.15, 0.1093)), player.at_place(DVec2::new(0.06, 0.1093)));
    assert!(player.can_press("fold-flaps"), "several flaps lie there: {:?}", player.action());
}

/// The Nakamura lock shown after its 7th step, with its lock line that
/// waits there, and later steps after it.
fn a_line_over_flaps_at_an_earlier_step() -> Player {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(Preset::NakamuraLock.program());
    while player.state().progress != Progress::After(7) {
        player.key(Key::ArrowLeft);
    }
    assert!(player.program().steps.len() > 7, "later steps follow");
    draw_the_lock_line(&mut player);
    player
}

/// Presses the control called `name` though it is off, as a player can.
fn press_off(player: &mut Player, name: &str) {
    let control = player.app.control(name).unwrap_or_else(|| panic!("{name} shows"));
    assert!(!control.enabled, "{name} is off");
    player.click_at(control.rect.center());
}

/// Item 1 of the review R19: while a list of the rows is open, every
/// other free button is off (D88). "Fold" pressed beside the open list of
/// flaps or of moves folds nothing and keeps the later steps: it skips no
/// question. The press closes the list, the line waits, and "Fold" then
/// asks about the later steps.
#[test]
fn fold_beside_an_open_list_folds_nothing_and_asks_after() {
    for list in ["fold-flaps", "fold-move"] {
        let mut player = a_line_over_flaps_at_an_earlier_step();
        let lock = player.program().clone();
        player.push(list);
        assert!(matches!(player.action(), Action::Choosing(Menu::Flaps(_) | Menu::Moves(_))), "{list}");
        for other in ["fold-commit", "fold-cancel", "fold-flip", "fold-mirror"] {
            assert!(!player.can_press(other), "{list}: {other} is off beside the list");
        }
        press_off(&mut player, "fold-commit");
        player.settle();
        assert_eq!(*player.program(), lock, "{list}: nothing folds, the later steps stay");
        assert!(matches!(player.action(), Action::Line(Gesture::Proposed { .. })), "{list}: {:?}", player.action());
        player.push("fold-commit");
        assert!(matches!(player.action(), Action::Confirming { keep: 7, .. }), "{list}: {:?}", player.action());
    }
}

/// Item 1 of the review R19: a list never stays open without what it
/// chose from. Undo and a step shown elsewhere close it; so does a frame
/// in which its button is off, whatever turned it off.
#[test]
fn a_list_of_flaps_closes_when_its_line_goes() {
    // The lock folded, then its line drawn again at the step before.
    let mut player = Player::preset_after(Preset::NakamuraLock, 7);
    draw_the_lock_line(&mut player);
    player.push("fold-commit");
    player.settle();
    player.key(Key::ArrowLeft);
    draw_the_lock_line(&mut player);
    player.push("fold-flaps");
    player.key_with(Modifiers::COMMAND, Key::Z);
    assert_eq!(player.program().steps.len(), 7, "the lock is undone");
    assert!(!matches!(player.action(), Action::Choosing(_)), "undo: {:?}", player.action());

    let mut player = a_line_over_flaps_at_an_earlier_step();
    player.push("fold-flaps");
    player.push("fold-step-3");
    assert!(!matches!(player.action(), Action::Choosing(_)), "another step: {:?}", player.action());

    // A line over one flap only: "Flaps" is off, and its list closes.
    let mut player = a_line_over_flaps_at_an_earlier_step();
    let draft = Draft::Free { from: DVec2::new(0.0, 0.01), to: DVec2::new(0.01, 0.0) };
    let waiting = crate::fold_stage::Waiting { draft, pick: Pick::default() };
    player.app.core_mut().app_mut().fold.action = Action::Choosing(Menu::Flaps(waiting));
    player.app.advance(0.0);
    assert!(!player.can_press("fold-flaps"), "one flap: {:?}", player.hint_line());
    assert_eq!(*player.action(), Action::Line(Gesture::Proposed { draft, pick: Pick::default() }), "the list closed");
}

/// The measure card is no dialog: while it shows, the tool row and the
/// view take input. It belongs to the line that waits and only sets its
/// points.
#[test]
fn the_measure_card_leaves_the_line_and_the_view_live() {
    let mut player = Player::preset_after(Preset::NakamuraLock, 4);
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at_place(DVec2::new(0.0, 0.13)));
    player.click_at(player.at_place(DVec2::new(W, 0.13)));
    player.app.advance(0.0);
    let card = player.app.control("measure-0-number").expect("the card shows").rect;

    let camera = player.app.camera();
    let view = player.view();
    let from = Pos2::new(
        if card.center().x < view.center().x { view.right() - 40.0 } else { view.left() + 40.0 },
        view.center().y,
    );
    player.drag(from, from + egui::vec2(0.0, 60.0));
    assert_ne!(player.app.camera(), camera, "a drag beside the card turns the view");
    assert!(player.app.control("measure-0-number").is_some(), "and the line still waits");

    player.push("fold-cancel");
    assert_eq!(*player.action(), Action::default(), "Cancel beside the card drops the line");
}
