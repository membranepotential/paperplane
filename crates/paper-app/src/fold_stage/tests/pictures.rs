//! Pictures of the fold screen for a person to look at: the dart folded
//! from a blank sheet and shaped, on a desktop and on a phone.
//!
//! ```text
//! PAPERPLANE_FOLD_PICTURES=/some/folder cargo test -p paper-app --lib fold_stage::tests::pictures -- --ignored
//! ```

use std::path::PathBuf;

use super::folding::{
    H, HALF, aim_the_corner_fold, aim_the_wing_fold, crease_the_centre, fold_in_half, fold_the_slanted_edges,
    shape_the_dart,
};
use super::{Device, Player};
use crate::fold_stage::folding::TURN_SECONDS;
use crate::fold_stage::{FoldTool, Kind};
use crate::plane::Origin;

/// The folder the pictures go to.
const FOLDER: &str = "PAPERPLANE_FOLD_PICTURES";

fn save(player: &mut Player, name: &str) {
    let folder = PathBuf::from(std::env::var_os(FOLDER).expect("the folder for the pictures is set"));
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let picture = player.app.snapshot().expect("a graphics adapter");
    picture.save_png(&folder.join(format!("{name}.png"))).expect("the folder is writable");
}

/// The dart from the blank sheet to the shaped plane.
fn one_session(mut player: Player, device: &str) {
    if player.device == Device::Mouse {
        let corner = player.at(0.0, H);
        player.to(corner);
    }
    player.app.advance(0.3);
    save(&mut player, &format!("{device}-1-blank-sheet"));

    // A corner dragged toward the middle of the top edge, not yet let go.
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
    player.down(corner);
    player.to(corner + (middle - corner) * 0.6);
    player.to(middle);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-2-line-with-preview"));
    player.up(middle);
    player.push("fold-cancel");

    // A fold whose mirror image is in its way.
    player.tool(FoldTool::TwoPoints);
    let (from, to) = (player.at(0.0, 0.0), player.at(HALF, H));
    player.click_at(from);
    player.click_at(to);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-3-refused-line"));
    player.push("fold-cancel");

    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-4-mirrored-pair"));
    player.push("fold-commit");
    player.app.advance(TURN_SECONDS / 2.0 - 2.0 / 60.0);
    save(&mut player, &format!("{device}-5-folding-halfway"));
    player.settle();
    fold_the_slanted_edges(&mut player);
    fold_in_half(&mut player);
    aim_the_wing_fold(&mut player);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-6-wing-fold-flaps"));
    player.push("fold-commit");
    player.app.advance(TURN_SECONDS / 2.0 - 2.0 / 60.0);
    save(&mut player, &format!("{device}-7-wings-halfway"));
    player.settle();
    if player.device == Device::Finger {
        player.push("tab-steps");
        player.app.advance(0.5);
    }
    save(&mut player, &format!("{device}-8-step-list"));
    player.close_the_sheet();

    player.push("step-shape");
    player.app.advance(0.5);
    save(&mut player, &format!("{device}-9-shape-flat"));
    player.push("bend-add");
    player.app.advance(0.5);
    let (first, second) = (player.at(0.04, 0.0), player.at(0.0, 0.015));
    player.click_at(first);
    player.click_at(second);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-10-bend-line"));
    player.push("fold-cancel");
    player.push("step-fold");
    shape_the_dart(&mut player);
    player.app.advance(0.5);
    save(&mut player, &format!("{device}-11-shaped"));
    player.show_shape_controls();
    player.app.advance(0.3);
    save(&mut player, &format!("{device}-12-shape-controls"));
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_desktop() {
    one_session(Player::desktop(Origin::BlankSheet), "desktop");
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_a_phone() {
    one_session(Player::phone(Origin::BlankSheet), "phone");
}
