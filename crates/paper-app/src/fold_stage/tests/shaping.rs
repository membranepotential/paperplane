//! The Shape step: the sliders of the folds that open, the bends, and what
//! the engine refuses.

use std::sync::Arc;

use egui::Key;
use paper_fold::{FlapChoice, FoldProgram, Preset, build};
use paper_geom::{DVec2, DVec3};

use super::folding::{H, HALF, W, fold_the_dart};
use super::{Device, Player};
use crate::fold_stage::folding::MIRROR_PEN;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::shaping::{SHAPE_SPOT, angle_of, signed_angle};
use crate::fold_stage::steps::Role;
use crate::fold_stage::{Action, Bending, ShapeControl, orient, text};
use crate::plane::Origin;
use crate::ui::pen::Pen;
use crate::ui::theme;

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
    let reason = "This pushes a bent corner through paper. Remove the bend first.";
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
    assert!(matches!(player.action(), Action::Bending(Bending { gesture: Gesture::Idle, beside: false })));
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

/// D114: "Bend a corner" leaves the plane in its shape and the view where
/// it is. The two points of the line are marked on the plane, a click or
/// tap beside it says so, and the preview shows the bend made on the plane.
/// With a mouse and with a finger.
#[test]
fn a_bend_line_is_marked_on_the_plane_in_its_shape() {
    for mut player in
        [Player::desktop(Origin::Preset(Preset::ClassicDart)), Player::phone(Origin::Preset(Preset::ClassicDart))]
    {
        let finger = player.device == Device::Finger;
        player.push("step-shape");
        player.show_shape_controls();
        player.push("bend-remove-0");
        player.close_the_sheet();
        player.app.advance(0.5);
        let camera = |player: &Player| player.app.scene().expect("a frame ran").camera;
        let shown = |player: &Player| {
            let paper = player.app.scene().and_then(|scene| scene.paper.clone());
            paper.expect("the view shows paper").geometry
        };
        let shaped = Arc::clone(player.plane().flight_ready().expect("the dart shapes").geometry());
        let before = camera(&player);

        player.push("bend-add");
        player.app.advance(0.5);
        assert_eq!(camera(&player), before, "{finger}: nothing in the view moves (D92)");
        assert_eq!(*shown(&player), *shaped, "{finger}: the plane keeps its shape");
        player.click_at(player.view().left_bottom() + egui::vec2(10.0, -10.0));
        let beside = text::bend_beside(finger);
        assert!(player.hint_line().contains(&beside), "{finger}: {:?}", player.hint_line());

        // While the second point is dragged, the plane shows as the pointer
        // meets it, so the dots lie on the paper they stand for (R34 7).
        player.down(player.at(0.04, 0.0));
        player.to(player.at(0.02, 0.008));
        player.to(player.at(0.0, 0.015));
        assert!(matches!(player.action(), Action::Bending(Bending { gesture: Gesture::Dragging { .. }, .. })));
        assert_eq!(*shown(&player), *shaped, "{finger}: unbent while the point is dragged");
        player.up(player.at(0.0, 0.015));
        let waits = "The corner bends on both wings. Not bent yet.";
        assert!(player.hint_line().iter().any(|line| line == waits), "{finger}: {:?}", player.hint_line());
        assert!(shown(&player).panels().len() > shaped.panels().len(), "{finger}: the preview shows the bend made");
        assert_eq!(camera(&player), before, "{finger}");
        player.push("bend-commit");
        assert_eq!(player.program().shape.bends.len(), 2, "{finger}");
    }
}

/// Row 26: while a bend line is laid with "Mirror" on, the mirror line
/// shows on the plane, drawn as in the Fold step; with "Mirror" off it does
/// not.
#[test]
fn the_mirror_line_shows_on_the_plane_while_a_bend_line_is_laid() {
    let mut player = dart();
    let pencil = theme::scene_colour(MIRROR_PEN.colour());
    let mirror_line = |player: &Player| {
        let lines = &player.app.scene().expect("a frame ran").lines;
        lines.iter().filter(|line| line.colour == pencil).map(|line| line.from.distance(line.to)).sum::<f64>()
    };
    assert_eq!(mirror_line(&player), 0.0, "at rest the plane shows no mirror line");
    player.push("bend-add");
    player.app.advance(0.5);
    assert!(player.state().mirror);
    // The long centre line of the A4 sheet is 297 mm long; dashes leave gaps.
    let shown = mirror_line(&player);
    assert!(shown > 0.1 && shown < 0.3, "{shown} m of the mirror line");
    player.push("fold-mirror");
    assert!(!player.state().mirror);
    assert_eq!(mirror_line(&player), 0.0, "with Mirror off it goes");
}

/// With "Mirror" off a bend line crosses both wings of the packet, and a
/// bend takes one of them (D114): first the wing the player marked the
/// line on, `Only([0])` for the left wing, the upper one in the packet,
/// and `Only([1])` for the right. The green line shows only on the wing
/// that bends, and "Flaps" offers the other wing.
#[test]
fn with_mirror_off_the_wing_the_line_is_marked_on_bends() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    let mut unbent = player.program().clone();
    unbent.shape.bends.clear();
    player.open(unbent);
    player.push("step-shape");
    player.push("fold-mirror");
    let shaped = Arc::clone(player.plane().flight_ready().expect("shapes").geometry());
    let tip = |x: f64| SHAPE_SPOT + orient::on_plane(shaped.panels(), DVec2::new(x, 0.001)).expect("on the plane");
    let (left, right) = (tip(0.001), tip(W - 0.001));
    let green = theme::scene_colour(Pen::VALLEY.colour());
    let wings = |player: &Player| {
        let lines = &player.app.scene().expect("a frame ran").lines;
        let near = |tip: DVec3| {
            let green = lines.iter().filter(|line| line.colour == green);
            green.filter(|line| ((line.from + line.to) / 2.0).distance(tip) < 0.05).count()
        };
        (near(left) > 0, near(right) > 0)
    };
    // The entries of "Flaps": the upper wing, then the lower one.
    let left_wing = ((0.04, 0.0), (0.0, 0.015), (true, false), FlapChoice::Only(vec![0]), "flap-choice-1");
    let right_wing = ((W - 0.04, 0.0), (W, 0.015), (false, true), FlapChoice::Only(vec![1]), "flap-choice-0");
    for (first, second, shows, flaps, other) in [left_wing, right_wing] {
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(first.0, first.1));
        player.click_at(player.at(second.0, second.1));
        assert!(player.can_press("bend-commit"), "the line bends: {:?}", player.hint_line());
        assert_eq!(wings(&player), shows, "the green line lies on the wing pointed at");
        player.push("fold-flaps");
        player.push(other);
        assert_eq!(wings(&player), (!shows.0, !shows.1), "\"Flaps\" offers the other wing");
        player.key(Key::Escape);
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(first.0, first.1));
        player.click_at(player.at(second.0, second.1));
        player.push("bend-commit");
        assert_eq!(player.program().shape.bends.last().map(|bend| bend.flaps.clone()), Some(flaps));
        player.push("undo");
    }
}

/// What is wrong with the way a hand-folded dart stands in its frame, if
/// anything: the nose in front, the two halves of the sheet mirror images
/// left and right, and with `wings_up` the wing tips above the keel.
fn stands_wrong(program: &FoldProgram, wings_up: bool) -> Option<String> {
    let plane = build(program).expect("the dart shapes");
    let place = |x: f64, y: f64| orient::on_plane(plane.panels(), DVec2::new(x, y)).expect("on the sheet");
    let nose = place(HALF, H - 0.001);
    let front = plane.panels().iter().flat_map(|panel| panel.outline()).map(|corner| corner.x).fold(0.0, f64::max);
    if front - nose.x > 0.002 {
        return Some(format!("the point of the dart at {nose} is not in front, which is at {front}"));
    }
    // The engine turns each flap about one line at one height, and the two
    // wings hang on the two sides of a keel some layers thick: an opened
    // keel puts the wing tips up to a millimetre out of true.
    let (left, right) = (place(0.001, 0.001), place(W - 0.001, 0.001));
    let out_of_true = (left.x - right.x).abs().max((left.y - right.y).abs()).max((left.z + right.z).abs());
    if out_of_true > 1.5e-3 {
        return Some(format!("the wing tips at {left} and {right} are not mirror images"));
    }
    let keel = place(HALF + 0.0005, 0.001);
    (wings_up && left.y < keel.y + 0.001).then(|| format!("the wing tip at {left} is not above the keel at {keel}"))
}

/// The nose and the upper side of a hand-folded dart do not depend on the
/// order in which the player sets its angles: keel first or wings first,
/// the plane stands the same way, and upright.
#[test]
fn a_hand_folded_dart_stands_upright_in_every_order_of_its_sliders() {
    let shaped = |order: [(&str, f64); 2]| {
        let mut player = Player::desktop(Origin::BlankSheet);
        fold_the_dart(&mut player);
        player.push("step-shape");
        for (slider, degrees) in order {
            player.slide(slider, degrees, WHOLE);
        }
        assert_eq!((angle_of(player.program(), 5), wings(player.program())), (90.0, (60.0, 60.0)));
        player.program().clone()
    };
    let keel_first = shaped([("hinge-5", 90.0), ("hinge-6", 60.0)]);
    let wings_first = shaped([("hinge-6", 60.0), ("hinge-5", 90.0)]);
    assert_eq!(stands_wrong(&keel_first, true), None, "keel first");
    assert_eq!(stands_wrong(&wings_first, true), None, "wings first");
    assert_eq!(keel_first.shape.orientation, wings_first.shape.orientation);

    // The finding of the review: the keel opened first left the dart on
    // its side. Its wings, level until then, now hang down like a roof.
    let mut player = Player::desktop(Origin::BlankSheet);
    fold_the_dart(&mut player);
    assert_eq!(wings(player.program()), (90.0, 90.0), "a plane just folded has its wings level");
    player.push("step-shape");
    assert_eq!(stands_wrong(player.program(), true), None, "as folded");
    player.slide("hinge-5", 90.0, WHOLE);
    assert_eq!(stands_wrong(player.program(), false), None, "the keel alone");
    assert!(player.plane().flight_ready().is_ok());
}

/// Weakness row 25: the keel of the Nakamura lock and of Suzanne, opened
/// and set back, leaves the plane as it started. On the way the nose the
/// screen finds turns by more than 0.1°, which stored another axis, and the
/// name said ", changed".
#[test]
fn a_keel_opened_and_set_back_leaves_the_plane_unchanged() {
    for preset in [Preset::NakamuraLock, Preset::Suzanne] {
        let mut player = Player::desktop(Origin::Preset(preset));
        player.push("step-shape");
        // The screen names Suzanne's keel by its step only: the fold that
        // opens alone.
        let openings = &player.state().insight.openings;
        let keel = openings.iter().find(|opening| opening.role == Role::Keel);
        let keel = keel.or_else(|| openings.iter().find(|opening| opening.steps.len() == 1));
        let step = keel.unwrap_or_else(|| panic!("{preset:?}: {openings:?}")).steps[0];
        let (name, degrees) = (format!("hinge-{step}"), angle_of(player.program(), step));
        let away = if degrees > 90.0 { degrees - 10.0 } else { degrees + 10.0 };
        player.slide(&name, away, WHOLE);
        assert_eq!(angle_of(player.program(), step), away, "{preset:?}: the keel opened");
        player.slide(&name, degrees, WHOLE);
        assert_eq!(angle_of(player.program(), step), degrees, "{preset:?}: the keel is back");
        assert_eq!(player.program(), &preset.program(), "{preset:?}");
        assert!(!player.plane().source().changed, "{preset:?}");
        let named = format!("{}, changed", preset.name());
        assert!(!player.app.texts().iter().any(|text| text.text.contains(&named)), "{preset:?}");
    }
}

/// Request 164: the left panel of the Shape step holds the sliders and no
/// list of the fold steps; on a phone neither does its tab of the sheet.
#[test]
fn the_shape_step_lists_no_fold_steps() {
    for mut player in
        [Player::desktop(Origin::Preset(Preset::ClassicDart)), Player::phone(Origin::Preset(Preset::ClassicDart))]
    {
        let finger = player.device == Device::Finger;
        player.show_shape_controls();
        assert!(player.app.control("fold-step-1").is_some(), "{finger}: the Fold step lists its steps");
        player.push("step-shape");
        player.show_shape_controls();
        assert!(player.app.control("hinge-6").is_some(), "{finger}: the sliders show");
        assert!(player.app.control("fold-step-1").is_none(), "{finger}: no step list");
        assert!(!player.app.shows_text(text::STEPS), "{finger}: no title of a step list");
    }
}

/// Request 163: B is the key of "Bend a corner", as the fold tools have
/// theirs: it starts a bend line and, pressed again, stops it. The button
/// shows the key with a mouse, and its tip names it.
#[test]
fn b_is_the_key_of_bend_a_corner() {
    let mut player = dart();
    assert!(player.app.shows_text("B"), "the button shows its key: {:?}", player.app.texts());
    assert!(text::ADD_BEND_TIP.ends_with("Key: B."));
    player.key(Key::B);
    assert!(matches!(player.action(), Action::Bending(_)), "B starts a bend line");
    player.key(Key::B);
    assert_eq!(*player.action(), Action::default(), "B again stops it");
}
