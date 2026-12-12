//! The smallest size of D111 rests on the Fold and Shape steps: at it
//! every control of theirs shows, and a size 4 points smaller leaves one
//! out. Behind the message their state waits as it was.

use paper_fold::Preset;

use super::Player;
use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre};
use crate::core::too_small_tests::comes_back_as_it_was;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::{Action, FoldTool, Kind};
use crate::plane::Origin;
use crate::ui::layout::Panels;
use crate::ui::room::SMALLEST;

const TOP_ROW_MENUS: [&str; 4] = ["tool-menu", "kind-menu", "fold-move", "fold-mirror"];
const TOP_ROW_TOOLS: [&str; 9] = [
    "tool-point-to-point",
    "tool-edge-to-edge",
    "tool-two-points",
    "tool-free",
    "direction-valley",
    "direction-mountain",
    "direction-crease",
    "fold-move",
    "fold-mirror",
];
const LINE_ROW: [&str; 5] = ["fold-commit", "fold-cancel", "fold-flip", "fold-flaps", "fold-nearest"];
const BEND_ROW: [&str; 4] = ["bend-commit", "fold-cancel", "fold-flip", "fold-flaps"];

fn lacking(player: &Player, state: &str, names: &[&str], missing: &mut Vec<String>) {
    for name in names {
        if player.app.control(name).is_none() {
            missing.push(format!("{state}: {name}"));
        }
    }
}

/// The top row as it shows: with the lists of tools and kinds where the
/// buttons do not fit in one line.
fn top_row(player: &Player) -> &'static [&'static str] {
    if player.app.control("tool-menu").is_some() || player.app.control("tool-free").is_none() {
        &TOP_ROW_MENUS
    } else {
        &TOP_ROW_TOOLS
    }
}

/// Adds to `missing` the controls of the rows and of `names` that do not
/// show in `state`, with the sheet closed and, where it is pulled up over
/// the view, open: then its body must also keep a control's height.
fn both_ways(player: &mut Player, state: &str, names: &[&str], missing: &mut Vec<String>) {
    let row = top_row(player);
    lacking(player, state, row, missing);
    lacking(player, state, names, missing);
    let upright = player.app.control("tab-steps").is_some_and(|tab| tab.rect.top() > player.view().top() + 50.0);
    if upright {
        player.push("tab-steps");
        player.app.advance(0.5);
        let open = format!("{state}, sheet open");
        lacking(player, &open, row, missing);
        lacking(player, &open, names, missing);
        let body = match player.app.core().layout().map(|layout| layout.panels) {
            Some(Panels::Sheet(sheet)) => sheet.body.map_or(0.0, |body| body.height()),
            _ => 0.0,
        };
        if body < 44.0 {
            missing.push(format!("{open}: sheet-body is {body:.0} high"));
        }
        player.app.core_mut().set_sheet_open(false);
        player.app.advance(0.5);
    }
}

/// The controls of the Fold and Shape steps that a phone of `width` by
/// `height` points leaves out, in the states that need the most room: a
/// line that waits, the card of a line with two points at a measure, a
/// bend line.
fn left_out(width: f32, height: f32) -> Vec<String> {
    let mut missing = Vec::new();
    let mut player = Player::phone_of(Origin::BlankSheet, width, height);
    both_ways(&mut player, "a blank sheet", &[], &mut missing);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    both_ways(&mut player, "a line that waits", &LINE_ROW, &mut missing);
    player.push("fold-cancel");

    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.click_at(player.at(0.0, 0.05));
    player.click_at(player.at(W, 0.05));
    player.app.advance(0.0);
    both_ways(
        &mut player,
        "a line through two measured points",
        &["measure-0-number", "measure-1-number"],
        &mut missing,
    );
    player.push("fold-cancel");
    player.click_at(player.at(0.0, 0.05));
    player.click_at(player.at(HALF, H));
    player.app.advance(0.0);
    both_ways(&mut player, "a line through one measured point", &["measure-0-number"], &mut missing);

    let mut player = Player::phone_of(Origin::Preset(Preset::ClassicDart), width, height);
    player.push("step-shape");
    player.app.advance(0.5);
    lacking(&player, "the Shape step", &["bend-add", "fold-mirror"], &mut missing);
    player.push("bend-add");
    player.app.advance(0.5);
    player.click_at(player.at(0.08, 0.0));
    player.click_at(player.at(0.0, 0.03));
    lacking(&player, "a bend line", &BEND_ROW, &mut missing);
    missing
}

#[test]
fn every_control_shows_at_the_smallest_size() {
    let sizes = [
        (SMALLEST.upright.x, SMALLEST.upright.y),
        (SMALLEST.beside.x, SMALLEST.beside.y),
        (SMALLEST.panels.x, SMALLEST.panels.y),
        (390.0, 844.0),
        (844.0, 390.0),
        (402.0, 874.0),
        (874.0, 402.0),
    ];
    for (width, height) in sizes {
        assert_eq!(left_out(width, height), Vec::<String>::new(), "{width} by {height}");
    }
}

/// The smallest size is no larger than it must be: 4 points less in
/// either side leaves out a control, or one the survey reaches for.
#[test]
fn a_smaller_size_leaves_a_control_out() {
    for least in [SMALLEST.upright, SMALLEST.beside, SMALLEST.panels] {
        for (width, height) in [(least.x - 4.0, least.y), (least.x, least.y - 4.0)] {
            let whole = match std::panic::catch_unwind(|| left_out(width, height)) {
                Ok(missing) => missing.is_empty(),
                Err(_) => false,
            };
            assert!(!whole, "{width} by {height} shows every control");
        }
    }
}

#[test]
fn a_line_that_waits_comes_back_as_it_was() {
    let aimed = || {
        let mut player = Player::phone(Origin::BlankSheet);
        player.app.core_mut().record_texts();
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        player
    };
    let mut player = aimed();
    assert!(player.app.is_visible("fold-commit"), "the line waits");
    comes_back_as_it_was(&mut player.app, [390.0, 844.0], [320.0, 568.0]);
}

#[test]
fn a_bend_line_in_the_shape_step_comes_back_as_it_was() {
    let bending = || {
        let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
        player.app.core_mut().record_texts();
        player.push("step-shape");
        player.app.advance(0.5);
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(0.08, 0.0));
        player.click_at(player.at(0.0, 0.03));
        player
    };
    let mut player = bending();
    assert!(player.app.is_visible("bend-commit"), "the bend line waits");
    comes_back_as_it_was(&mut player.app, [1280.0, 800.0], [700.0, 360.0]);
}

/// The view turns with a drag beside the paper, as no gesture holds the
/// pointer.
fn the_view_turns(player: &mut Player) -> bool {
    let before = player.app.camera();
    let empty = player.view().left_top() + egui::vec2(20.0, 20.0);
    player.drag(empty, empty + egui::vec2(60.0, 0.0));
    player.app.camera() != before
}

/// After the message the screens hold nothing of a press that went on
/// behind it: no drag, no line that waits, and the view turns again.
fn nothing_held(player: &mut Player, what: &str) {
    assert_eq!(*player.action(), Action::default(), "{what}");
    assert!(!player.can_press("fold-commit"), "{what}: no line waits");
    assert!(the_view_turns(player), "{what}: the view turns again");
    assert_eq!(*player.action(), Action::default(), "{what}: and the turn chooses nothing");
}

/// A drag whose button comes up behind the message ends as a lost pointer
/// ends it: it chooses no line (D111).
#[test]
fn a_drag_let_go_behind_the_message_chooses_no_line() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    player.tool(FoldTool::EdgeToEdge);
    let (from, to) = (player.between((HALF, H), (0.0, H)), player.between((HALF, 0.0), (HALF, 0.1)));
    player.down(from);
    player.to(from + (to - from) / 2.0);
    player.to(to);
    assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
    player.app.resize(700.0, 360.0);
    player.up(to);
    player.app.resize(1280.0, 800.0);
    nothing_held(&mut player, "let go behind the message");
}

/// A press that begins behind the message reaches no screen, whether it
/// ends there or after the window grew back.
#[test]
fn a_press_behind_the_message_reaches_no_screen() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::PointToPoint);
    let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
    let program = player.program().clone();
    for ends_behind in [true, false] {
        player.app.resize(700.0, 360.0);
        player.down(corner);
        player.to(middle);
        if ends_behind {
            player.up(middle);
        }
        player.app.resize(1280.0, 800.0);
        player.to(corner);
        player.to(middle);
        player.up(middle);
        assert_eq!(*player.program(), program, "nothing folds");
        nothing_held(&mut player, &format!("a press that ends behind the message: {ends_behind}"));
    }
}

/// A phone turned on its side while a finger drags a point, and back: the
/// system takes the touch away behind the message, or the finger is still
/// down when the screens come back and lifts there.
#[test]
fn a_phone_turned_with_a_finger_down_folds_nothing() {
    for taken_away in [true, false] {
        let mut player = Player::phone(Origin::BlankSheet);
        player.tool(FoldTool::PointToPoint);
        let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
        player.down(corner);
        player.to(corner + (middle - corner) / 2.0);
        assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
        // An iPhone 17 on its side, inside its notch and home bar.
        player.app.resize(756.0, 381.0);
        assert!(player.app.core().too_small().is_some());
        if taken_away {
            player.app.finger_cancelled(0, middle);
        }
        player.app.resize(390.0, 844.0);
        if !taken_away {
            player.to(middle);
            player.up(middle);
        }
        nothing_held(&mut player, &format!("the touch taken away: {taken_away}"));
    }
}
