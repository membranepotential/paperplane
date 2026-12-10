//! Which floating parts of the fold screen are dialogs. The question about
//! later steps is one: nothing behind it takes input, also not in its first
//! frames. The lists of the tool row and the measure card are not: they
//! belong to the line that waits, and what lies around them stays live.

use egui::{Event, Modifiers, PointerButton, Pos2};
use paper_fold::Preset;
use paper_geom::DVec2;

use super::Player;
use super::folding::{W, aim_the_corner_fold};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{Draft, FlapPick};
use crate::fold_stage::{Action, FoldTool, Kind, Menu};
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
    assert!(player.app.control("fold-commit").is_some(), "the corner fold waits");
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

/// The list of flaps is no dialog: "Fold" beside it folds with the choice
/// in force. A list chooses a detail of the line that waits; it asks
/// nothing that must be answered first.
#[test]
fn the_list_of_flaps_leaves_the_fold_button_live() {
    let mut lock = Preset::NakamuraLock.program();
    lock.truncate_steps(7);
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(lock);
    player.mirror(false);
    player.kind(Kind::Valley);
    let draft = Draft::Free { from: DVec2::new(0.15, 0.1093), to: DVec2::new(0.06, 0.1093) };
    player.app.core_mut().app_mut().fold.action = Action::Line(Gesture::Proposed { draft, flaps: FlapPick::Suggested });
    player.app.advance(0.0);
    player.push("fold-flaps");
    assert!(matches!(player.action(), Action::Choosing(Menu::Flaps(_))), "{:?}", player.action());
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps.len(), 8, "the fold is made");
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
