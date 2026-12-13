//! The handles on the shaped plane (D128, request 162): a dot by each fold
//! that opens and by each bend, dragged to set the angle its slider sets.

use std::sync::Arc;

use egui::Pos2;
use paper_fold::Preset;

use super::{Device, Player};
use crate::fold_stage::handles::{Handle, Sets};
use crate::fold_stage::shaping::{SHAPE_SPOT, angle_of, bend_sliders, opening_sliders, signed_angle};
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

/// Review of the handles, finding 3: with a mouse a press takes the handle
/// that shows under the pointer and no other (D128). Around each dot, the
/// dot drawn before a press is the dot held after it, and where none is
/// drawn the press holds none.
#[test]
fn with_a_mouse_a_press_takes_only_the_handle_that_shows() {
    let mut player = dart(Player::desktop);
    let dots: Vec<Pos2> = player.handles().iter().map(|handle| player.window(SHAPE_SPOT + handle.dot())).collect();
    let mut held = 0;
    for dot in dots {
        for turn in 0..16 {
            let angle = turn as f32 / 16.0 * std::f32::consts::TAU;
            let at = dot + egui::vec2(angle.cos(), angle.sin()) * 14.0;
            player.to(at);
            let shown: Vec<Pos2> = player.app.core().controls().marks().iter().map(|(at, _)| *at).collect();
            player.down(at);
            let holds = match player.action() {
                Action::Holding(holding) => Some(player.window(SHAPE_SPOT + holding.handle.dot())),
                _ => None,
            };
            player.up(at);
            match (shown.as_slice(), holds) {
                ([], None) => {}
                ([shown], Some(holds)) if shown.distance(holds) < 1.0 => held += 1,
                (shown, holds) => panic!("at {at:?} the dots {shown:?} show, and the press holds {holds:?}"),
            }
        }
    }
    assert!(held >= 16, "only {held} presses held a dot");
}

/// Hold the wing dot, drag it, then the rest of the drag after `ending`
/// (Escape, undo): the view stays still and the angle does not move.
/// Returns the player after the button is up.
fn hold_and_end(ending: impl FnOnce(&mut Player)) -> Player {
    let mut player = dart(Player::desktop);
    let wing = player.handle(&Sets::Hinge(vec![6, 7]));
    let dot = player.on_swing(&wing, 90.0);
    player.to(dot);
    let camera = player.app.scene().expect("a frame ran").camera;
    player.down(dot);
    player.to(player.on_swing(&wing, 80.0));
    player.to(player.on_swing(&wing, 70.0));
    assert_eq!(wings(&player), (70.0, 70.0));
    ending(&mut player);
    assert!(!matches!(player.action(), Action::Holding(_)), "the hold is over");
    assert_eq!(wings(&player), (90.0, 90.0), "the angle of the press is back, on both sides");
    for degrees in [60.0, 45.0, 30.0] {
        player.to(player.on_swing(&wing, degrees));
        assert_eq!(player.app.scene().expect("a frame ran").camera, camera, "the rest of the drag turns no view");
        assert_eq!(wings(&player), (90.0, 90.0), "and sets no angle");
    }
    player.up(player.on_swing(&wing, 30.0));
    assert_eq!(*player.action(), Action::default());
    player
}

/// Review of the handles, finding 4: Escape during a hold gives back the
/// angle of the press and leaves nothing to undo (D128).
#[test]
fn escape_during_a_hold_gives_the_angle_back_and_keeps_the_view_still() {
    let mut player = hold_and_end(|player| player.key(egui::Key::Escape));
    assert!(!player.can_press("undo"), "an Escape leaves no edit behind");
    // The next drag beside the dots is the view's again.
    let camera = player.app.scene().expect("a frame ran").camera;
    let corner = player.view().left_top() + egui::vec2(20.0, 200.0);
    player.drag(corner, corner + egui::vec2(80.0, 0.0));
    assert_ne!(player.app.scene().expect("a frame ran").camera, camera);
}

/// Undo during a hold takes back the drag so far, which is the last edit,
/// and ends the hold; redo brings the drag again (D128).
#[test]
fn undo_during_a_hold_takes_the_drag_back_and_ends_the_hold() {
    let mut player = hold_and_end(|player| player.key_with(egui::Modifiers::COMMAND, egui::Key::Z));
    assert!(!player.can_press("undo"), "the drag was the only edit");
    player.push("redo");
    assert_eq!(wings(&player), (70.0, 70.0), "redo brings the drag as far as it went");
}

/// Review of the screens fix rounds, finding 5: Escape after an undo
/// during a hold leaves the rest of the drag to nobody, as the undo did.
#[test]
fn escape_after_an_undo_during_a_hold_keeps_the_view_still() {
    hold_and_end(|player| {
        player.key_with(egui::Modifiers::COMMAND, egui::Key::Z);
        player.key(egui::Key::Escape);
        assert_eq!(*player.action(), Action::HoldEnded, "the rest of the drag is still nobody's");
    });
}

/// A hold that Escape ends leaves the redo list as it was before the
/// press: the drag's first frame cleared it (review of the screens fix
/// rounds, a weakness of the first rounds).
#[test]
fn escape_during_a_hold_keeps_the_redo_list() {
    let mut player = dart(Player::desktop);
    let wing = player.handle(&Sets::Hinge(vec![6, 7]));
    let hold = |player: &mut Player, to: f64| {
        player.to(player.on_swing(&wing, 90.0));
        player.down(player.on_swing(&wing, 90.0));
        player.to(player.on_swing(&wing, to));
    };
    hold(&mut player, 80.0);
    player.up(player.on_swing(&wing, 80.0));
    player.push("undo");
    assert_eq!(wings(&player), (90.0, 90.0));
    hold(&mut player, 70.0);
    player.key(egui::Key::Escape);
    player.up(player.on_swing(&wing, 70.0));
    assert!(player.can_press("redo"), "the redo list is back");
    player.push("redo");
    assert_eq!(wings(&player), (80.0, 80.0), "and redo brings the drag undone before");
}

/// Review of the handles, finding 6: while a dot is held the balance panel
/// asks to let go, not to let go of a slider.
#[test]
fn while_a_dot_is_held_the_balance_waits_for_it() {
    let mut player = dart(Player::desktop);
    let wing = player.handle(&Sets::Hinge(vec![6, 7]));
    player.down(player.on_swing(&wing, 90.0));
    player.to(player.on_swing(&wing, 70.0));
    // The panels show the plane of the frame before.
    player.to(player.on_swing(&wing, 70.0));
    assert!(player.app.shows_text(text::BALANCE_WAITS_FOR_THE_DOT), "{:?}", player.app.texts());
    assert!(!player.app.shows_text(text::BALANCE_WAITS));
}

/// Review of the handles, finding 7: the Shape step lists no steps, so a
/// step number it names says that it is the Fold step's.
#[test]
fn the_shape_step_names_steps_as_the_fold_step_numbers_them() {
    let player = dart(Player::desktop);
    let shut = "The folds of steps 2 and 3 of the Fold step stay shut: later folds hold them.";
    assert!(player.app.shows_text(shut), "{:?}", player.app.texts());

    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    super::broken::break_the_dart(&mut player);
    player.push("step-shape");
    player.app.advance(0.5);
    let texts = player.app.texts();
    let hint = "Step 5 of the Fold step cannot be folded. The line of this step is not on the paper.";
    assert!(texts.iter().any(|shown| shown.text == hint), "{texts:?}");
}

/// Review of the handles, finding 5: while a slider is dragged, its
/// handles are not found again in every frame, which would shape the
/// plane once more per slider; once it is let go they are.
#[test]
fn a_slider_drag_finds_the_handles_once() {
    let mut player = dart(Player::desktop);
    let rail = player.app.control("hinge-6").expect("the wing slider shows").rect;
    let at = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    player.to(at(0.5));
    player.down(at(0.5));
    let pressed = player_handles(&player);
    for share in [0.45, 0.4, 0.35] {
        player.to(at(share));
        assert!(Arc::ptr_eq(&player_handles(&player), &pressed), "the handles stay while the slider is held");
    }
    assert_ne!(wings(&player), (90.0, 90.0), "the slider moved the wings");
    player.up(at(0.35));
    player.app.advance(0.0);
    assert!(!Arc::ptr_eq(&player_handles(&player), &pressed), "let go, they are found for the new shape");
}

fn player_handles(player: &Player) -> Arc<Vec<Handle>> {
    Arc::clone(player.state().sight.handles.value().expect("the handles were found"))
}

/// On a phone every dot stands a finger's target (44 points) from the
/// next, where the lines of their folds allow it, and on the paper: so on
/// the dart, whose keel and wing dots stood 30 points apart.
#[test]
fn on_a_phone_the_dots_stand_a_target_apart() {
    let player = dart(Player::phone);
    let dots: Vec<Pos2> = player.app.core().controls().marks().iter().map(|(at, _)| *at).collect();
    assert_eq!(dots.len(), 5);
    for (index, dot) in dots.iter().enumerate() {
        for other in &dots[index + 1..] {
            assert!(dot.distance(*other) >= 44.0 - 0.5, "{dot:?} and {other:?} stand {} apart", dot.distance(*other));
        }
    }
}

/// The preset planes on a phone whose dots cannot all stand 44 points
/// apart: there their lines are too short or their flaps too narrow, and
/// a press takes the nearest dot (D128). Any other preset keeps them apart.
#[test]
fn the_presets_whose_dots_cannot_stand_a_target_apart() {
    let mut crowded = Vec::new();
    for preset in Preset::ALL {
        let player = dart_like(preset);
        let dots: Vec<Pos2> = player.app.core().controls().marks().iter().map(|(at, _)| *at).collect();
        let nearest = dots
            .iter()
            .enumerate()
            .flat_map(|(index, dot)| dots[index + 1..].iter().map(|other| dot.distance(*other)))
            .fold(f32::INFINITY, f32::min);
        if nearest < 44.0 - 0.5 {
            crowded.push(preset.id());
        }
    }
    // The Nakamura lock's keel and wing dots stand 34 points apart; on the
    // heavy-nosed dart and The Champ the second wing dot stands on a flap
    // too narrow to move it farther (review of the screens fix rounds,
    // finding 3).
    assert_eq!(crowded, ["nakamura_lock", "heavy_nosed", "the_champ"]);
}

/// `preset` in the Shape step of a phone.
fn dart_like(preset: Preset) -> Player {
    let mut player = Player::phone(Origin::Preset(preset));
    player.push("step-shape");
    player.app.advance(0.5);
    player
}

/// Review of the screens fix rounds, finding 3: every fold and bend that
/// the Shape panel has a slider for has a dot on each preset plane, also
/// where its flap is narrow: one per fold of a slider, two for a pair.
#[test]
fn no_fold_with_a_slider_loses_its_dot() {
    let mut lost = Vec::new();
    for preset in Preset::ALL {
        let mut player = dart_like(preset);
        let (state, program) = (player.state(), player.program());
        let folds = state.insight.openings.iter().flat_map(|opening| opening_sliders(state, program, opening).1);
        let bends = bend_sliders(state, program);
        let wanted: usize = folds.chain(bends).map(|(_, moved)| moved.len()).sum();
        let found = player.handles().len();
        if found != wanted {
            lost.push((preset.id(), found, wanted));
        }
    }
    assert!(lost.is_empty(), "planes with fewer dots than folds and bends with a slider (found, wanted): {lost:?}");
}

/// Review of the screens fix rounds, finding 4: on a phone, where every
/// dot shows, a drag of the wing slider moves the paper of the other
/// folds; in every frame each dot stands on the paper as drawn.
#[test]
fn while_a_slider_is_dragged_every_dot_stays_on_the_paper() {
    let mut player = dart_like(Preset::ClassicDart);
    // The sliders are in the sheet.
    player.push("tab-steps");
    player.app.advance(0.5);
    let rail = player.app.control("hinge-6").expect("the wing slider shows").rect;
    let at = |share: f32| egui::pos2(rail.left() + rail.width() * share, rail.center().y);
    player.down(at(0.5));
    for share in [0.45, 0.35, 0.25, 0.15] {
        player.to(at(share));
        let paper = player.app.scene().and_then(|scene| scene.paper.clone()).expect("the plane is drawn");
        let dots: Vec<Pos2> = player.app.core().controls().marks().iter().map(|(at, _)| *at).collect();
        assert_eq!(dots.len(), 5, "every dot shows");
        let outlines: Vec<Vec<Pos2>> = paper
            .geometry
            .panels()
            .iter()
            .map(|panel| panel.outline().iter().map(|&at| player.window(paper.pose.transform_point(at))).collect())
            .collect();
        for dot in dots {
            assert!(
                outlines.iter().any(|outline| covers(outline, dot)),
                "at {share} of the rail the dot at {dot:?} stands off the paper"
            );
        }
    }
    assert_ne!(wings(&player), (90.0, 90.0), "the slider moved the wings");
    player.up(at(0.15));
}

/// Whether the convex polygon `outline` in the window covers `point`, to
/// within a point.
fn covers(outline: &[Pos2], point: Pos2) -> bool {
    let sides: Vec<f32> = outline
        .iter()
        .zip(outline.iter().cycle().skip(1))
        .map(|(&from, &to)| {
            let along = to - from;
            (along.x * (point.y - from.y) - along.y * (point.x - from.x)) / along.length().max(f32::MIN_POSITIVE)
        })
        .collect();
    sides.iter().all(|&side| side >= -1.0) || sides.iter().all(|&side| side <= 1.0)
}
