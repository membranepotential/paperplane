//! The owner's remarks of 2026-12-11 on the fold screen (rows 95 to 104 of
//! the requests), each as a player meets it.

use egui::{Key, Modifiers, Pos2, Rect};
use paper_fold::Preset;

use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre, fold_the_corners, fold_the_slanted_edges};
use super::{Device, Player};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::pattern_view::PatternView;
use crate::fold_stage::pick::{Picks, Ticks};
use crate::fold_stage::propose::{Draft, FlapPick};
use crate::fold_stage::{Action, FoldTool, Kind, sliders, text};
use crate::plane::Origin;
use crate::ui::pen::Pen;
use crate::ui::theme;

fn players() -> [Player; 2] {
    [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)]
}

fn lines_in(player: &Player, pen: Pen) -> usize {
    let colour = theme::scene_colour(pen.colour());
    player.app.scene().expect("a frame ran").lines.iter().filter(|line| line.colour == colour).count()
}

/// Row 95: with "Point to point" and Crease, the midpoints of the two short
/// edges made a crease across the sheet, not along it. The note under the
/// tools says what the tool does with a crease, the crease shows an arrow
/// from the first point to the second, and the hint names the tool for a
/// line through both.
#[test]
fn a_point_to_point_crease_says_that_it_runs_between_the_points() {
    for mut player in players() {
        player.tool(FoldTool::PointToPoint);
        player.kind(Kind::Crease);
        let action = text::tool_action(FoldTool::PointToPoint, Kind::Crease);
        assert!(player.app.shows_text(action), "the note says what the tool does: {:?}", player.hint_line());
        let at_rest = lines_in(&player, Pen::PENCIL);
        player.click_at(player.at(HALF, H));
        player.click_at(player.at(HALF, 0.0));
        assert!(player.waiting().is_some(), "the crease waits: {:?}", player.action());
        assert!(player.hint_line().iter().any(|line| line.contains(text::THROUGH_INSTEAD)), "{:?}", player.hint_line());
        assert!(lines_in(&player, Pen::PENCIL) >= at_rest + 3, "an arrow from the first point to the second");
    }
}

/// Row 96: Enter folds the line that waits also after a press on a tool
/// button, and Escape cancels it; the tools and kinds have keys.
#[test]
fn enter_folds_after_a_press_on_a_tool_and_escape_cancels() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.kind(Kind::Crease);
    player.push(FoldTool::TwoPoints.test_id().as_str());
    player.click_at(player.at(0.0, H / 2.0));
    player.click_at(player.at(W, H / 2.0));
    assert!(player.waiting().is_some(), "{:?}", player.action());
    player.key(Key::Escape);
    assert_eq!(*player.action(), Action::default(), "Escape cancels");
    player.click_at(player.at(0.0, H / 2.0));
    player.click_at(player.at(W, H / 2.0));
    player.key(Key::Enter);
    assert_eq!(player.program().steps.len(), 1, "Enter folds");

    player.key(Key::Num1);
    assert_eq!(player.state().tool, FoldTool::PointToPoint);
    player.key(Key::M);
    assert_eq!(player.state().kind, Kind::Mountain);
}

/// Rows 97 and 98: the tuck and the reverse folds are in sight from the
/// start: "Tuck, reverse" stands in the top row, off until a line waits.
#[test]
fn tuck_and_reverse_show_before_a_line_waits() {
    for mut player in players() {
        let moves = player.app.control("fold-move").expect("“Tuck, reverse” shows on a blank sheet");
        assert!(!moves.enabled, "it waits for a line");
        assert!(player.app.shows_text(text::MOVES_BUTTON));
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        assert!(player.can_press("fold-move"), "a line waits: the list opens");
        player.push("fold-move");
        assert!(player.app.shows_text(text::MOVES_TITLE));
    }
}

/// Row 100: a click on the small crease pattern opens it large; Escape or
/// "Close" goes back, and it changes nothing.
#[test]
fn the_crease_pattern_opens_large_and_closes_again() {
    for mut player in players() {
        crease_the_centre(&mut player);
        if player.device == Device::Finger {
            player.push("tab-pattern");
            player.app.advance(0.5);
        }
        let program = player.program().clone();
        player.push("pattern-open");
        assert!(matches!(player.state().pattern, PatternView::Large { .. }), "it opens large");
        let close = player.app.control("pattern-close").expect("“Close” shows").rect;
        assert!(player.view().contains_rect(close));
        let middle = player.view().center();
        player.drag(middle, middle + egui::vec2(30.0, 10.0));
        assert!(matches!(player.state().pattern, PatternView::Large { pan, .. } if pan.x > 0.0), "a drag moves it");
        player.key(Key::Escape);
        assert_eq!(player.state().pattern, PatternView::InPanel, "Escape closes it");
        player.push("pattern-open");
        player.push("pattern-close");
        assert_eq!(player.state().pattern, PatternView::InPanel, "“Close” closes it");
        assert_eq!(*player.program(), program, "it changed nothing");
    }
}

/// Row 102: pointing at a slider of the Shape step shows its fold in
/// yellow on the plane.
#[test]
fn pointing_at_a_slider_shows_its_fold_on_the_plane() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    assert_eq!(lines_in(&player, Pen::MARKER), 0);
    let slider = player.app.control("hinge-6").expect("the wing slider").rect.center();
    player.to(slider);
    player.app.advance(0.0);
    assert!(lines_in(&player, Pen::MARKER) > 0, "the wing folds show in yellow");
}

/// The session log names a moved slider by the step list of the plane as
/// it is, not as the Shape step saw it at the start of the frame.
#[test]
fn the_sliders_of_the_log_read_the_plane_as_it_is_now() {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    let stale = player.state().clone();
    player.open(Preset::FrontFour.program());
    let plane = &player.app.core().app().plane;
    let shape = plane.program().shape.clone();
    let from_stale = sliders(&stale, plane, &shape);
    player.app.advance(0.0);
    let plane = &player.app.core().app().plane;
    let fresh = sliders(player.state(), plane, &shape);
    assert!(!fresh.is_empty());
    assert_eq!(from_stale, fresh);
}

/// The buttons of the Fold step's top row: every tool and kind side by
/// side where they fit, a button for the list of each on a phone.
fn fold_top_row(player: &Player) -> &'static [&'static str] {
    if player.app.control("tool-menu").is_some() {
        &["tool-menu", "kind-menu", "fold-move", "fold-mirror"]
    } else {
        &[
            "tool-point-to-point",
            "tool-edge-to-edge",
            "tool-two-points",
            "tool-free",
            "direction-valley",
            "direction-mountain",
            "direction-crease",
            "fold-move",
            "fold-mirror",
        ]
    }
}

const FOLD_LINE_ROW: [&str; 5] = ["fold-commit", "fold-cancel", "fold-flip", "fold-flaps", "fold-nearest"];
const SHAPE_TOP_ROW: [&str; 2] = ["bend-add", "fold-mirror"];
const SHAPE_LINE_ROW: [&str; 4] = ["bend-commit", "fold-cancel", "fold-flip", "fold-flaps"];

/// Where each button of the free rows stood when it was first seen, by
/// test name: every later frame must show it in the same place.
#[derive(Default)]
struct Places(std::collections::HashMap<&'static str, Rect>);

impl Places {
    /// Checks that each of `names` shows, in the place it had in every
    /// frame before, inside the view and over no other of them, and that
    /// no card or panel lies over it: the measure card, the card with the
    /// reason of a refusal (finding 1 of the review R19). The note under
    /// the top row is drawn in a place of its own between the rows.
    fn check(&mut self, player: &Player, state: &str, names: &[&'static str]) {
        let view = player.view();
        let rects: Vec<Rect> = names
            .iter()
            .map(|name| player.app.control(name).unwrap_or_else(|| panic!("{name} shows in the state {state}")).rect)
            .collect();
        let surfaces = player.app.core().controls().surfaces();
        for (at, (name, rect)) in names.iter().zip(&rects).enumerate() {
            let first = *self.0.entry(name).or_insert(*rect);
            assert_eq!(*rect, first, "{name} moved in the state {state}");
            assert!(view.contains_rect(*rect), "{name} at {rect:?} lies outside the view {view:?}");
            assert!(rects[at + 1..].iter().all(|other| !rect.intersects(*other)), "{name} overlaps another");
            let over = surfaces.iter().find(|surface| surface.intersect(*rect).is_positive());
            assert!(over.is_none(), "{name} at {rect:?} lies under {over:?} in the state {state}");
        }
    }
}

/// Owner rule (row 87) and D88: while the player points at a free row,
/// nothing in it moves. Every button of each row has one place in every
/// state the row can take, compared between frames: the tool and kind
/// chosen before and after, a line that waits, turned to its other side,
/// made a crease, refused with the nearest line offered; in the Shape step
/// with and without a bend line. The buttons lie inside the view and over
/// no other.
#[test]
fn every_button_of_the_free_rows_keeps_its_place_in_every_state() {
    let small_phone = Player::phone_of(Origin::BlankSheet, 320.0, 568.0);
    for mut player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet), small_phone] {
        let top = fold_top_row(&player);
        let mut places = Places::default();
        places.check(&player, "at rest", top);
        player.tool(FoldTool::Free);
        player.kind(Kind::Mountain);
        places.check(&player, "another tool and kind", top);
        crease_the_centre(&mut player);
        places.check(&player, "after a crease", top);
        aim_the_corner_fold(&mut player);
        let both = [top, FOLD_LINE_ROW.as_slice()].concat();
        assert!(player.can_press("fold-commit"), "the line folds");
        assert!(!player.can_press("fold-nearest"), "a line that folds needs no other");
        places.check(&player, "a line that waits", &both);
        player.push("fold-flip");
        places.check(&player, "the line turned", &both);
        player.kind(Kind::Crease);
        places.check(&player, "the line made a crease", &both);
        player.key(Key::Escape);
        places.check(&player, "the line let go", top);
        // A line along the folded edge of the dart passes a corner by a
        // hair, and the engine offers the nearest line that works.
        fold_the_corners(&mut player);
        fold_the_slanted_edges(&mut player);
        player.push("fold-mirror");
        player.tool(FoldTool::TwoPoints);
        player.click_at(player.at(0.0, 0.0));
        player.click_at(player.at(0.0, 0.117_753_787_975_412_55));
        if player.can_press("fold-commit") {
            player.push("fold-flip");
        }
        assert!(player.can_press("fold-nearest"), "the nearest line is offered: {:?}", player.hint_line());
        places.check(&player, "a refused line", &both);
    }

    let small_phone = Player::phone_of(Origin::Preset(Preset::ClassicDart), 320.0, 568.0);
    for mut player in [
        Player::desktop(Origin::Preset(Preset::ClassicDart)),
        Player::phone(Origin::Preset(Preset::ClassicDart)),
        small_phone,
    ] {
        player.push("step-shape");
        let mut places = Places::default();
        places.check(&player, "the shaped plane", &SHAPE_TOP_ROW);
        player.push("bend-add");
        player.app.advance(0.5);
        places.check(&player, "a bend line drawn", &SHAPE_TOP_ROW);
        player.click_at(player.at(0.04, 0.0));
        player.click_at(player.at(0.0, 0.015));
        assert!(player.can_press("bend-commit"), "the bend line waits");
        let both = [SHAPE_TOP_ROW.as_slice(), SHAPE_LINE_ROW.as_slice()].concat();
        places.check(&player, "a bend line that waits", &both);
        player.push("fold-mirror");
        places.check(&player, "the bend line without Mirror", &both);
        player.push("fold-flip");
        places.check(&player, "the bend line turned", &both);
    }
}

/// The dart in the Shape step, Mirror off, with a bend line that waits
/// from the wing's folded edge to the nose, where the wing and the flap
/// folded under it can each bend.
///
/// The line is laid down as two clicks on its points would: they lie
/// under other layers in the view, and a click takes the point on top. A
/// search over the 606 points of the dart found no pair of clicks whose
/// bend line can move several flaps (the review R19 asked for one).
fn a_bend_line_over_two_flaps() -> Player {
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.push("bend-add");
    player.app.advance(0.5);
    player.push("fold-mirror");
    let packet = paper_fold::fold(player.program()).expect("the dart folds");
    let picks = Picks::of(&packet, Ticks::On, paper_fold::ViewFrom::Above);
    let anchor = |x: f64, y: f64| {
        let place = packet.locate(paper_fold::PaperPoint(paper_geom::DVec2::new(x, y))).expect("on the sheet");
        *picks.anchors().iter().find(|anchor| anchor.on_packet.distance(place) < 1e-9).expect("a point lies there")
    };
    let draft = Draft::Through { from: anchor(0.0, 0.139_856_394_920_123_7), to: anchor(HALF, H) };
    player.app.core_mut().app_mut().fold.action =
        Action::Bending(Gesture::Proposed { draft, pick: FlapPick::Suggested });
    player.app.advance(0.1);
    assert!(player.can_press("fold-flaps"), "two flaps lie on each other there: {:?}", player.hint_line());
    player
}

fn bend_line(player: &Player) -> Option<(Draft, FlapPick)> {
    match player.action() {
        Action::Bending(Gesture::Proposed { draft, pick }) => Some((*draft, *pick)),
        _ => None,
    }
}

/// D88: the flaps a bend line can move are a list under "Flaps", one
/// place in the row however many there are; a choice closes the list and
/// the line waits with it, and Escape closes the list and keeps the line.
#[test]
fn the_flaps_of_a_bend_line_are_a_list_under_one_button() {
    let mut player = a_bend_line_over_two_flaps();
    let before = bend_line(&player).expect("the bend line waits");
    player.push("fold-flaps");
    assert!(player.app.shows_text(text::BEND_FLAPS_TITLE), "the list opens");
    player.key(Key::Escape);
    assert_eq!(bend_line(&player), Some(before), "Escape closes the list, and the line still waits");
    player.push("fold-flaps");
    player.push("flap-choice-1");
    assert!(!player.app.shows_text(text::BEND_FLAPS_TITLE), "a choice closes the list");
    let after = bend_line(&player).expect("the bend line still waits");
    assert_ne!(after, before, "with the flaps chosen");
    player.push("bend-commit");
    assert_eq!(player.program().shape.bends.len(), 3, "the dart's two bends and the new one");
}

/// Item 1 of the review R19: behind the open list of a bend's flaps,
/// "Mirror" and "Other side" are off. A press on either changes neither
/// the line nor Mirror, and closes the list; the line still waits. The
/// Fold step closes the list too: it never stays open without its line.
#[test]
fn behind_the_list_of_a_bend_mirror_and_other_side_do_nothing() {
    let mut player = a_bend_line_over_two_flaps();
    let line = bend_line(&player).expect("the bend line waits");
    for other in ["fold-mirror", "fold-flip"] {
        player.push("fold-flaps");
        assert!(matches!(player.action(), Action::Choosing(_)), "the list opens");
        let off = player.app.control(other).expect("it shows");
        assert!(!off.enabled, "{other} is off behind the list");
        player.click_at(off.rect.center());
        assert!(!player.state().mirror, "{other}: Mirror stays off");
        assert_eq!(bend_line(&player), Some(line), "{other}: the list closed, the line waits as it was");
    }

    player.push("fold-flaps");
    player.push("step-fold");
    player.push("step-shape");
    assert!(!matches!(player.action(), Action::Choosing(_)), "another step: {:?}", player.action());
}

/// D88: a button that is off takes the press and does nothing; the view
/// under it gets no press and no drag. On a small phone the line's row lies
/// over the paper: a tap there on a button that is off keeps the line that
/// waits, though an edge of the paper, which the tool picks, lies under it,
/// and a drag from it turns nothing.
#[test]
fn a_button_that_is_off_takes_the_press_from_the_view() {
    let mut player = Player::phone_of(Origin::BlankSheet, 320.0, 568.0);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    let waiting = player.waiting().expect("the corner fold waits");
    // A place on an edge of the sheet under a button of the line's row
    // that is off.
    let shares = (1..40).map(|step| f64::from(step) / 40.0);
    let edges: Vec<Pos2> = shares
        .flat_map(|share| [player.at(0.0, H * share), player.at(W, H * share), player.at(W * share, H)])
        .collect();
    let under = edges.into_iter().find_map(|at| {
        FOLD_LINE_ROW
            .iter()
            .find(|name| {
                player
                    .app
                    .control(name)
                    .is_some_and(|control| !control.enabled && control.rect.shrink(4.0).contains(at))
            })
            .map(|name| (*name, at))
    });
    let (name, at) = under.expect("the far edge passes under a button that is off");
    let camera = player.app.core().camera();
    player.click_at(at);
    assert_eq!(player.waiting(), Some(waiting), "a tap on {name}, which is off, keeps the line");
    player.drag(at, at + egui::vec2(-60.0, 40.0));
    assert_eq!(player.waiting(), Some(waiting), "and so does a drag from it");
    assert_eq!(player.app.core().camera(), camera, "the view does not turn");
}

/// Row 100: while the crease pattern lies large over the view, the keys of
/// the step do nothing but Escape, which closes it: Enter folds no line
/// that the pattern hides, in the Fold and in the Shape step.
#[test]
fn the_large_crease_pattern_takes_the_keys_of_the_step() {
    // As a click on the small pattern does; the step list, longer while a
    // line waits, may have scrolled it out of the panel.
    let open_the_pattern = |player: &mut Player| {
        player.app.core_mut().app_mut().fold.pattern = PatternView::opened();
        player.app.advance(0.0);
    };
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    let program = player.program().clone();
    open_the_pattern(&mut player);
    for key in [Key::Enter, Key::Num1, Key::M, Key::T, Key::ArrowLeft] {
        player.key(key);
    }
    assert_eq!(*player.program(), program, "nothing folds behind the pattern");
    assert!(player.waiting().is_some(), "the line still waits");
    assert_eq!((player.state().tool, player.state().kind), (FoldTool::EdgeToEdge, Kind::Valley));
    // Undo and redo act behind the pattern, which shows the steps they
    // change; undo drops the line that waits (D88).
    player.key_with(Modifiers::COMMAND, Key::Z);
    assert_eq!(player.program().steps.len(), program.steps.len() - 1, "Ctrl+Z undoes the crease");
    assert!(player.waiting().is_none(), "and drops the line that waited");
    assert!(matches!(player.state().pattern, PatternView::Large { .. }), "the pattern stays");
    player.key_with(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(*player.program(), program, "Ctrl+Shift+Z brings the crease back");
    player.key(Key::Escape);
    assert_eq!(player.state().pattern, PatternView::InPanel, "Escape closes it");
    aim_the_corner_fold(&mut player);
    player.key(Key::Enter);
    assert_eq!(player.program().steps.len(), program.steps.len() + 2, "then Enter folds the line");

    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.push("bend-add");
    player.app.advance(0.5);
    player.click_at(player.at(0.04, 0.0));
    player.click_at(player.at(0.0, 0.015));
    let bends = player.program().shape.bends.len();
    open_the_pattern(&mut player);
    player.key(Key::Enter);
    assert_eq!(player.program().shape.bends.len(), bends, "no bend behind the pattern");
}
