//! The Shape step: the sliders of the folds that open, the bends, and what
//! the engine refuses.

use paper_fold::{FoldProgram, Preset};

use super::Player;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::shaping::{angle_of, signed_angle};
use crate::fold_stage::{Action, ShapeControl};
use crate::plane::Origin;

fn dart() -> Player {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player
}

fn wings(program: &FoldProgram) -> (f64, f64) {
    (angle_of(program, 6).round(), angle_of(program, 7).round())
}

const WHOLE: std::ops::RangeInclusive<f64> = 0.0..=180.0;

/// The two wing folds of the dart share one slider. With "Both sides
/// alike" off, each has its own, and the sheet panel says that the plane
/// is no longer symmetric.
#[test]
fn a_pair_of_folds_opens_with_one_slider_until_it_is_taken_apart() {
    let mut player = dart();
    assert!(player.app.shows_text("Wing angle") && player.app.shows_text("Keel"), "the folds have names");
    assert!(player.app.control("hinge-7").is_none(), "one slider for both wings");
    player.slide("hinge-6", 60.0, WHOLE);
    assert_eq!(wings(player.program()), (60.0, 60.0));
    assert!(player.app.shows_text("Symmetric"));

    player.push("link-6");
    assert!(player.app.control("hinge-7").is_some(), "each side has its slider");
    assert_eq!(wings(player.program()), (60.0, 60.0), "taking them apart changes nothing yet");
    player.slide("hinge-7", 120.0, WHOLE);
    assert_eq!(wings(player.program()), (60.0, 120.0));
    assert!(
        player.app.shows_text("Not symmetric: the two sides of fold 5 open differently"),
        "{:?}",
        player.app.texts()
    );

    player.push("link-6");
    assert_eq!(wings(player.program()), (60.0, 60.0), "together again, at the angle of the first side");
    assert!(player.app.control("hinge-7").is_none());
    assert!(player.app.shows_text("Symmetric"));
}

/// A slider dragged over many frames is one edit: one undo brings back
/// the angle from before the drag.
#[test]
fn a_drag_of_a_slider_is_undone_as_one() {
    let mut player = dart();
    let rail = player.app.control("hinge-6").expect("the slider shows").rect;
    let (from, to) = (rail.center(), rail.center() - egui::vec2(60.0, 0.0));
    player.down(from);
    for share in [0.2, 0.4, 0.6, 0.8, 1.0] {
        player.to(from + (to - from) * share);
    }
    player.up(to);
    let (first, second) = wings(player.program());
    assert!(first < 60.0 && first == second, "the wings opened as the slider went: {first}");
    player.push("undo");
    assert_eq!(wings(player.program()), (90.0, 90.0));
    player.push("redo");
    assert_eq!(wings(player.program()), (first, second));
}

/// At 180° a fold is pressed flat again and has no hinge. Opened again,
/// the plane has the nose it had.
#[test]
fn a_fold_at_180_degrees_is_shut() {
    let mut player = dart();
    player.slide("hinge-6", 180.0, WHOLE);
    assert!(player.program().shape.hinges.is_empty());
    player.slide("hinge-6", 90.0, WHOLE);
    assert_eq!(wings(player.program()), (90.0, 90.0));
    assert_eq!(player.program().shape.orientation.up, Preset::ClassicDart.program().shape.orientation.up);
    assert!(player.plane().flight_ready().is_ok());
}

/// The wings of the dart cannot open all the way: their bent corners
/// would go through the keel. The slider keeps its angle, and the reason
/// shows under it, in the hint line, and as a cross on the plane.
#[test]
fn a_shape_the_engine_refuses_is_not_made_and_says_why() {
    let mut player = dart();
    let reason = "This pushes a bent corner through paper.";
    player.slide("hinge-6", 0.0, WHOLE);
    assert_eq!(wings(player.program()), (90.0, 90.0), "the wings stay where they were");
    assert_eq!(player.state().refused.as_ref().map(|refusal| refusal.control), Some(ShapeControl::Hinge(6)));
    let shown = player.app.texts().iter().filter(|text| text.text == reason).count();
    assert_eq!(shown, 2, "under the slider and in the hint line: {:?}", player.app.texts());
    assert!(player.draws_a_problem(), "the place is marked on the plane");
    assert!(player.plane().flight_ready().is_ok(), "the plane is as good as before");

    player.slide("hinge-6", 70.0, WHOLE);
    assert_eq!(wings(player.program()), (70.0, 70.0));
    assert!(!player.app.shows_text(reason), "a change that works takes the reason away");
    assert!(!player.draws_a_problem());
}

/// A bend line drawn across one corner bends both wings with "Mirror" on;
/// its slider turns both, each its own way; "Remove" takes both.
#[test]
fn a_bend_is_drawn_turned_and_removed_as_a_pair() {
    let mut player = dart();
    player.push("bend-remove-0");
    assert!(player.program().shape.bends.is_empty(), "both bends of the pair go");
    assert!(player.app.control("bend-0").is_none());

    player.push("bend-add");
    assert!(matches!(player.action(), Action::Bending(Gesture::Idle)));
    player.app.advance(0.5);
    player.click_at(player.at(0.04, 0.0));
    player.click_at(player.at(0.0, 0.015));
    assert!(player.app.shows_text("The corner bends on both wings. Not bent yet."), "{:?}", player.app.texts());
    player.push("bend-commit");
    assert_eq!(*player.action(), Action::default());
    let bends = |player: &Player| {
        player.program().shape.bends.iter().map(|bend| signed_angle(bend).round()).collect::<Vec<_>>()
    };
    assert_eq!(bends(&player), [5.0, -5.0], "a new bend is small, and each wing bends its own way");
    assert!(player.app.shows_text("Bend 1, both sides"));

    player.slide("bend-0", -10.0, -45.0..=45.0);
    assert_eq!(bends(&player), [-10.0, 10.0], "below zero the corners bend down");
    assert!(player.app.shows_text("Symmetric"));
    player.push("undo");
    assert_eq!(bends(&player), [5.0, -5.0]);
    player.push("undo");
    assert!(player.program().shape.bends.is_empty());
}

/// With "Mirror" off a bend line bends one corner, and the plane is no
/// longer symmetric. Escape leaves the drawing of a bend line.
#[test]
fn a_bend_without_mirror_bends_one_side() {
    let mut player = dart();
    player.push("bend-remove-0");
    player.push("bend-add");
    player.app.advance(0.5);
    player.key(egui::Key::Escape);
    assert_eq!(*player.action(), Action::default(), "Escape leaves the flat view");
    player.push("bend-add");
    player.app.advance(0.5);
    player.push("fold-mirror");
    player.click_at(player.at(0.04, 0.0));
    player.click_at(player.at(0.0, 0.015));
    player.push("bend-commit");
    assert_eq!(player.program().shape.bends.len(), 1);
    assert!(player.app.shows_text("Not symmetric: bend 1 has no partner"), "{:?}", player.app.texts());
}
