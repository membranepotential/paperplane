//! The smallest size of D111 rests on the Fold and Shape steps: at it
//! every control of theirs shows, and a size 4 points smaller leaves one
//! out. Behind the message their state waits as it was.

use paper_fold::Preset;

use super::Player;
use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre};
use crate::core::too_small_tests::comes_back_as_it_was;
use crate::fold_stage::{FoldTool, Kind};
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
