//! The owner's remarks of 2026-12-11 on the fold screen (rows 95 to 104 of
//! the requests), each as a player meets it.

use egui::{Key, Rect};
use paper_fold::Preset;

use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre};
use super::{Device, Player};
use crate::fold_stage::pattern_view::PatternView;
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

/// Owner rule (row 87) and D88: the free rows lie inside the view, no two
/// of their buttons overlap, and none moves when a line comes.
#[test]
fn the_free_rows_stay_inside_the_view_and_still_when_a_line_comes() {
    for mut player in players() {
        let top: Vec<&str> = if player.app.control("tool-menu").is_some() {
            vec!["tool-menu", "kind-menu", "fold-move", "fold-mirror"]
        } else {
            vec![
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
        };
        let rects = |player: &Player, names: &[&str]| -> Vec<Rect> {
            names.iter().map(|name| player.app.control(name).unwrap_or_else(|| panic!("{name} shows")).rect).collect()
        };
        crease_the_centre(&mut player);
        // The tool and kind of the next line come first: their names stand
        // on the buttons of a phone.
        player.tool(FoldTool::EdgeToEdge);
        player.kind(Kind::Valley);
        let at_rest = rects(&player, &top);
        aim_the_corner_fold(&mut player);
        assert_eq!(rects(&player, &top), at_rest, "nothing moves when a line comes");
        let all =
            rects(&player, &[top.as_slice(), &["fold-commit", "fold-cancel", "fold-flip", "fold-flaps"]].concat());
        let view = player.view();
        for (at, rect) in all.iter().enumerate() {
            assert!(view.contains_rect(*rect), "{rect:?} in {view:?}");
            assert!(all[at + 1..].iter().all(|other| !rect.intersects(*other)), "{rect:?} overlaps");
        }
    }
}
