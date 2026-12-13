//! The main states of the Fold and Shape steps, compared with the
//! references in `src/fold_stage/snapshots`: on a desktop of 1280×800 and
//! on a phone of 390×844 at scale 2.
//!
//! ```text
//! PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app --lib fold_stage::tests::snapshots
//! ```

use paper_fold::Preset;

use super::aligning::several_lines;
use super::folding::{H, HALF, aim_the_corner_fold, crease_the_centre};
use super::moves::{INSIDE, the_line_of_step};
use super::squash::{boomerang_hinge, sky_king_hinge};
use super::{Device, Player};
use crate::core::Core;
use crate::fold_stage::propose::Move;
use crate::fold_stage::{FoldTool, Kind};
use crate::golden;
use crate::headless::Headless;
use crate::plane::Origin;
use crate::state::App;
use crate::ui::room::FOR_A_MOUSE;

const FOLDER: &str = "src/fold_stage/snapshots";

fn players(origin: Origin) -> [(Player, &'static str); 2] {
    [(Player::desktop(origin), "desktop"), (Player::phone(origin), "phone")]
}

fn check(player: &mut Player, state: &str, device: &str) {
    player.app.advance(0.5);
    // The hint keeps out of the reach of the sheet's grip, so that a tap
    // on it does not pull the sheet (D116). The overlap check of the
    // random player sees only controls that take a press, and the hint
    // takes none.
    let rect = |name| player.app.control(name).map(|control| control.rect);
    if let (Some(hint), Some(grip)) = (rect("fold-hint"), rect("sheet-grip")) {
        assert!(!hint.intersects(grip.shrink(0.5)), "{state}-{device}: the hint {hint:?} lies on the grip {grip:?}");
    }
    golden::check(FOLDER, &format!("{state}-{device}"), &mut player.app);
}

#[test]
fn a_blank_sheet_waits_for_its_first_fold() {
    for (mut player, device) in players(Origin::BlankSheet) {
        check(&mut player, "blank", device);
    }
}

/// Both top corners wait to be folded: the two lines, the paper that will
/// move, and the button that folds both.
#[test]
fn a_mirrored_fold_waits_for_its_press() {
    for (mut player, device) in players(Origin::BlankSheet) {
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        check(&mut player, "proposal", device);
    }
}

/// A corner dragged by a finger, with the lens above it.
#[test]
fn a_finger_drags_a_corner_under_the_lens() {
    let mut player = Player::phone(Origin::BlankSheet);
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
    player.down(corner);
    player.to(corner + (middle - corner) * 0.6);
    player.to(middle);
    check(&mut player, "dragging", "phone");
}

/// A corner dragged onto the centre crease and held there (D121): the
/// crease in yellow, the dots where the corner can land, the fold through
/// the crease's end previewed with its mirror image, the hint line.
#[test]
fn a_corner_held_over_the_crease_previews_its_fold() {
    for (mut player, device) in players(Origin::BlankSheet) {
        crease_the_centre(&mut player);
        player.tool(FoldTool::PointToPoint);
        player.kind(Kind::Valley);
        let (corner, onto) = (player.at(0.0, H), player.at(HALF, H - HALF));
        player.down(corner);
        player.to(corner + (onto - corner) * 0.5);
        player.to(onto);
        check(&mut player, "carry", device);
    }
}

/// A fold whose mirror image is in its way: the line in red, the reason in
/// its card and in the hint line.
#[test]
fn a_refused_line_says_why() {
    for (mut player, device) in players(Origin::BlankSheet) {
        player.tool(FoldTool::TwoPoints);
        player.kind(Kind::Valley);
        player.click_at(player.at(0.0, 0.0));
        player.click_at(player.at(HALF, H));
        check(&mut player, "refused", device);
    }
}

/// The dart with its step list: on a phone the list is in the sheet.
#[test]
fn the_folded_dart_shows_its_steps() {
    for (mut player, device) in players(Origin::Preset(Preset::ClassicDart)) {
        if player.device == Device::Finger {
            player.push("tab-steps");
            player.app.advance(0.5);
        }
        player.push("fold-step-5");
        check(&mut player, "steps", device);
    }
}

/// The Shape step: the dart with its wings open, the sliders of its folds
/// and bends. On a phone the sliders are in the sheet.
#[test]
fn the_shape_step_shows_the_plane_and_its_sliders() {
    for (mut player, device) in players(Origin::Preset(Preset::ClassicDart)) {
        player.push("step-shape");
        check(&mut player, "shape", device);
        if player.device == Device::Finger {
            player.show_shape_controls();
            check(&mut player, "shape-controls", device);
        }
    }
}

/// The handles of the Shape step (D128): on a desktop the one of the wings
/// under the mouse, on a phone every dot; then the wings dragged open by it,
/// held at 60°.
#[test]
fn a_handle_opens_the_wings_of_the_dart() {
    use crate::fold_stage::handles::Sets;
    use crate::fold_stage::shaping::SHAPE_SPOT;
    for (mut player, device) in players(Origin::Preset(Preset::ClassicDart)) {
        player.push("step-shape");
        player.app.advance(0.5);
        if player.device == Device::Mouse {
            player.to(player.view().center());
        }
        let handles = player.state().sight.handles.value().map(|handles| handles.as_ref().clone());
        let wings = Sets::Hinge(vec![6, 7]);
        let wing = handles.unwrap_or_default().into_iter().find(|handle| handle.sets == wings).expect("a handle");
        let at = |player: &Player, degrees: f64| player.window(SHAPE_SPOT + wing.swing.at(degrees));
        player.to(at(&player, 90.0));
        check(&mut player, "shape-handle", device);
        player.down(at(&player, 90.0));
        for degrees in [80.0, 70.0, 60.0] {
            player.to(at(&player, degrees));
        }
        check(&mut player, "shape-handle-held", device);
    }
}

/// A bend line marked across a rear corner of the dart in its shape (D114).
#[test]
fn a_bend_line_waits_on_the_shaped_plane() {
    for (mut player, device) in players(Origin::Preset(Preset::ClassicDart)) {
        player.push("step-shape");
        if player.device == Device::Finger {
            player.show_shape_controls();
        }
        player.push("bend-remove-0");
        if player.device == Device::Finger {
            player.close_the_sheet();
        }
        player.push("bend-add");
        player.app.advance(0.5);
        player.click_at(player.at(0.04, 0.0));
        player.click_at(player.at(0.0, 0.015));
        check(&mut player, "bend", device);
    }
}

/// The line of a reverse fold on the waterbomb base of the Zip Dart, with
/// the list of what it can do open: each move with a few words, the outside
/// reverse fold greyed out with its reason.
#[test]
fn the_list_of_moves_says_what_each_move_does() {
    for (player, device) in players(Origin::BlankSheet) {
        let mut player = the_line_of_step(player, 3);
        player.push("fold-move");
        check(&mut player, "moves", device);
    }
}

/// The same list on a phone on its side, and for a mouse at its lowest
/// size, too low for its five entries in one column: they stand in
/// columns of one line each, and the hint line says the second line of the
/// move the line makes.
#[test]
fn a_list_of_moves_too_low_for_one_column_stands_in_columns() {
    let player = Player::phone_of(Origin::BlankSheet, 844.0, 390.0);
    let mut player = the_line_of_step(player, 3);
    player.push("fold-move");
    check(&mut player, "moves-on-its-side", "phone");
    let lowest = FOR_A_MOUSE.sizes[0];
    let app = Headless::with_core(Core::new(App::new(Origin::BlankSheet)), lowest.x, lowest.y);
    let player = Player::with(app, Device::Mouse);
    let mut player = the_line_of_step(player, 3);
    player.push("fold-move");
    check(&mut player, "moves-lowest", "desktop");
}

/// The two inside reverse folds of the waterbomb base wait for their
/// press: the tips that go between the layers are outlined dashed.
#[test]
fn a_reverse_fold_waits_with_its_hidden_tips_dashed() {
    for (player, device) in players(Origin::BlankSheet) {
        let mut player = the_line_of_step(player, 3);
        player.choose_move(INSIDE).expect("the list offers an inside reverse fold");
        check(&mut player, "reverse", device);
    }
}

/// "Align" after two actions that give several lines: the lines in
/// pencil, the strong one with its ghost, the keys on the buttons (D112).
#[test]
fn the_lines_of_a_pair_wait_to_be_taken() {
    for (mut player, device) in players(Origin::BlankSheet) {
        player.mirror(false);
        player.tool(FoldTool::Align);
        let (acts, _) = several_lines(&mut player);
        acts.into_iter().for_each(|act| player.act(act));
        check(&mut player, "align-choosing", device);
    }
}

/// The list of the advanced tools, open right under its button (D112,
/// request 161), and on a phone the list of the tools under its button.
#[test]
fn the_advanced_tools_open_in_a_list() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.push("tool-advanced");
    check(&mut player, "advanced-open", "desktop");
    let mut player = Player::phone(Origin::BlankSheet);
    player.push("tool-menu");
    check(&mut player, "tools-open", "phone");
}

/// "Other folds" on a fresh sheet: the list opens without a line, and each
/// move says what it needs (D120).
#[test]
fn other_folds_open_on_a_fresh_sheet() {
    for (mut player, device) in players(Origin::BlankSheet) {
        player.push("fold-move");
        check(&mut player, "other-folds-blank", device);
    }
}

/// The Boomerang's squash previewed on its hinge (D113).
#[test]
fn a_squash_waits_with_its_preview() {
    for (player, device) in players(Origin::BlankSheet) {
        let mut player = boomerang_hinge(player);
        player.choose_move(Move::Squash).expect("the list offers the squash");
        check(&mut player, "squash", device);
    }
}

/// The Sky King's nose, which opens at three folds: their dots and the
/// question (D113).
#[test]
fn the_spines_of_a_tip_are_marked() {
    for (player, device) in players(Origin::BlankSheet) {
        let mut player = sky_king_hinge(player);
        player.choose_move(Move::Squash).expect("the squash can be chosen");
        check(&mut player, "spines", device);
    }
}
