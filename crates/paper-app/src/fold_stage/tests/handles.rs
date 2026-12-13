//! The handles on the shaped plane (D128, request 162): a dot by each fold
//! that opens and by each bend, dragged to set the angle its slider sets.

use egui::Pos2;
use paper_fold::Preset;

use super::{Device, Player};
use crate::fold_stage::handles::{Handle, Sets};
use crate::fold_stage::shaping::{SHAPE_SPOT, angle_of, signed_angle};
use crate::fold_stage::{Action, text};
use crate::plane::Origin;
use crate::screen::MarkKind;

/// The dart in the Shape step.
fn dart(player: fn(Origin) -> Player) -> Player {
    let mut player = player(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.app.advance(0.5);
    player
}

impl Player {
    /// The handles the screen found for the plane as it is, with a frame
    /// of the pointer over the view first, so that a mouse brings them out.
    fn handles(&mut self) -> Vec<Handle> {
        if self.device == Device::Mouse {
            self.to(self.view().center());
        }
        let handles = self.state().sight.handles.value().map(|handles| handles.as_ref().clone());
        handles.unwrap_or_default()
    }

    /// The first handle that sets `sets`.
    fn handle(&mut self, sets: &Sets) -> Handle {
        let handles = self.handles();
        handles.into_iter().find(|handle| handle.sets == *sets).unwrap_or_else(|| panic!("a handle for {sets:?}"))
    }

    /// Where `handle` shows the value `degrees` in the window.
    fn on_swing(&self, handle: &Handle, degrees: f64) -> Pos2 {
        self.window(SHAPE_SPOT + handle.swing.at(degrees))
    }

    /// The dots on the plane, of handles and of nothing else at rest.
    fn dots(&self) -> Vec<MarkKind> {
        self.app.core().controls().marks().iter().map(|(_, kind)| *kind).collect()
    }

    /// The texts beside the view on its left, where the sliders are.
    fn in_the_left_panel(&self, text: &str) -> bool {
        let left = self.view().left();
        self.app.texts().iter().any(|shown| shown.text == text && shown.pos.x < left)
    }
}

fn wings(player: &Player) -> (f64, f64) {
    (angle_of(player.program(), 6).round(), angle_of(player.program(), 7).round())
}

/// With a mouse, a handle shows only near its fold. Dragged around its
/// line, it opens both wings of the pair, the slider shows the same value,
/// the view stays where it is, and one undo takes the drag back.
#[test]
fn a_handle_by_a_fold_opens_it_as_its_slider_does() {
    let mut player = dart(Player::desktop);
    let wing = player.handle(&Sets::Hinge(vec![6, 7]));
    let corner = player.view().left_top() + egui::vec2(20.0, 200.0);
    player.to(corner);
    assert!(player.dots().is_empty(), "far from every fold no handle shows");
    let dot = player.on_swing(&wing, 90.0);
    player.to(dot);
    assert_eq!(player.dots(), [MarkKind::SnapTarget], "the dot under the pointer is lit");
    let labels = player.app.texts().iter().filter(|shown| shown.text == "90°").count();
    assert_eq!(labels, 2, "the slider and the handle say 90°");

    let camera = player.app.scene().expect("a frame ran").camera;
    player.down(dot);
    for degrees in [85.0, 75.0, 65.0, 60.0] {
        player.to(player.on_swing(&wing, degrees));
        assert_eq!(player.app.scene().expect("a frame ran").camera, camera, "nothing moves but the paper (D92)");
    }
    assert!(matches!(player.action(), Action::Holding(_)));
    assert_eq!(wings(&player), (60.0, 60.0), "the pair opens together");
    player.up(player.on_swing(&wing, 60.0));
    assert_eq!(*player.action(), Action::default());
    assert!(player.in_the_left_panel("60°"), "the slider shows the value: {:?}", player.app.texts());
    player.push("undo");
    assert_eq!(wings(&player), (90.0, 90.0), "the drag is one edit");
}

/// A press beside the handle turns the view and changes no angle; a press
/// on the handle turns no view (request 162).
#[test]
fn a_press_beside_a_handle_turns_the_view() {
    let mut player = dart(Player::desktop);
    let keel = player.handle(&Sets::Hinge(vec![5]));
    let dot = player.on_swing(&keel, 180.0);
    let program = player.program().clone();
    let camera = player.app.scene().expect("a frame ran").camera;
    let beside = dot + egui::vec2(60.0, 60.0);
    player.drag(beside, beside + egui::vec2(80.0, 0.0));
    assert_eq!(*player.program(), program, "beside the handle no angle changes");
    assert_ne!(player.app.scene().expect("a frame ran").camera, camera, "the view turns");
}

/// With a finger the dots show all the time, one per fold of a slider and
/// per bend; a bend's dot bends both corners of the pair.
#[test]
fn on_a_phone_every_dot_shows_and_a_bend_turns_by_its_dot() {
    let mut player = dart(Player::phone);
    let handles = player.handles();
    // The keel, the two wings, the two bent corners.
    assert_eq!(handles.len(), 5, "{:?}", handles.iter().map(|handle| &handle.sets).collect::<Vec<_>>());
    assert_eq!(player.dots().len(), 5, "every dot shows without a hover");
    assert!(text::shape_action(true).starts_with("Drag a dot on the plane"));

    let corner = player.handle(&Sets::Bend(vec![0, 1]));
    let before = signed_angle(&player.program().shape.bends[0]);
    let to = if before > 0.0 { before - 15.0 } else { before + 15.0 };
    player.drag(player.on_swing(&corner, before), player.on_swing(&corner, to));
    let bends: Vec<f64> = player.program().shape.bends.iter().map(|bend| signed_angle(bend).round()).collect();
    assert_eq!(bends, [to.round(), -to.round()], "each corner of the pair bends its own way");
}
