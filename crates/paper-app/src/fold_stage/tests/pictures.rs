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
use paper_fold::Preset;
use paper_geom::DVec2;

use super::{Device, Player};
use crate::fold_stage::folding::TURN_SECONDS;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{Draft, Pick};
use crate::fold_stage::{Action, FoldTool, Kind};
use crate::plane::Origin;

/// The folder the pictures go to.
const FOLDER: &str = "PAPERPLANE_FOLD_PICTURES";

pub(super) fn save(player: &mut Player, name: &str) {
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

/// The states the review of the fold screen added or changed.
fn the_review_states(make: impl Fn(Origin) -> Player, device: &str) {
    let panels = |player: &mut Player, tab: &str| {
        if player.app.control(tab).is_some() {
            player.push(tab);
            player.app.advance(0.5);
        }
    };

    // A crease through two points at typed measures: step 4 of the
    // Nakamura lock.
    let mut lock = Preset::NakamuraLock.program();
    lock.truncate_steps(4);
    lock.shape.bends.clear();
    let mut player = make(Origin::BlankSheet);
    player.open(lock);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    let (from, to) = (player.at_place(DVec2::new(0.0, 0.14)), player.at_place(DVec2::new(0.21, 0.14)));
    player.click_at(from);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-20-measure-first-point"));
    player.click_at(to);
    player.app.advance(0.1);
    if player.app.control("measure-0-number").is_some() {
        player.type_into("measure-0-number", "75");
        player.type_into("measure-1-number", "75");
    }
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-21-measure-typed"));

    // The lock: one flap inside the stack, chosen from the list.
    let mut lock = Preset::NakamuraLock.program();
    lock.truncate_steps(7);
    lock.shape.bends.clear();
    let mut player = make(Origin::BlankSheet);
    player.open(lock);
    if player.state().mirror {
        player.push("fold-mirror");
    }
    player.kind(Kind::Valley);
    let draft = Draft::Free { from: DVec2::new(0.15, 0.1093), to: DVec2::new(0.06, 0.1093) };
    player.app.core_mut().app_mut().fold.action = Action::Line(Gesture::Proposed { draft, pick: Pick::default() });
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-22-lock-line"));
    player.push("fold-flaps");
    player.app.advance(0.1);
    if let Some(choice) = player.app.control("flap-choice-1") {
        player.to(choice.rect.center());
        player.app.advance(0.1);
    }
    save(&mut player, &format!("{device}-23-flap-list"));

    // The paper turned over, halfway and done.
    let mut corners = Preset::ClassicDart.program();
    corners.truncate_steps(3);
    corners.shape.bends.clear();
    let mut player = make(Origin::BlankSheet);
    player.open(corners);
    panels(&mut player, "tab-steps");
    player.push("fold-turn-over");
    player.app.advance(TURN_SECONDS / 2.0 - 2.0 / 60.0);
    save(&mut player, &format!("{device}-24-turning-over"));
    player.settle();
    player.close_the_sheet();
    player.tool(FoldTool::PointToPoint);
    let (corner, middle) = (player.at_place(DVec2::new(0.0, 0.0)), player.at_place(DVec2::new(0.105, 0.0)));
    player.down(corner);
    player.to(corner + (middle - corner) * 0.5);
    player.to(middle);
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-25-turned-over-fold"));
    player.up(middle);

    // A free line that snapped square to the edges.
    let mut player = make(Origin::BlankSheet);
    player.tool(FoldTool::Free);
    player.kind(Kind::Valley);
    let (from, to) = (DVec2::new(0.03, 0.2), DVec2::new(0.18, 0.2 + 0.15 * 3.0_f64.to_radians().tan()));
    player.down(player.at_place(from));
    player.to(player.at_place(from.lerp(to, 0.5)));
    player.to(player.at_place(to));
    player.app.advance(0.1);
    save(&mut player, &format!("{device}-26-free-line-square"));
    player.up(player.at_place(to));

    // A step deleted: the line that says what went. And the question
    // about later steps.
    let mut player = make(Origin::Preset(Preset::ClassicDart));
    panels(&mut player, "tab-steps");
    // The wing folds are the last row; a short window scrolls to it.
    if player.app.control("fold-step-8").is_some() {
        player.push("fold-step-8");
        player.push("step-delete");
    }
    player.app.advance(0.3);
    save(&mut player, &format!("{device}-27-step-deleted"));
    let mut player = make(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    player.push("fold-commit");
    player.settle();
    panels(&mut player, "tab-steps");
    player.push("fold-step-1");
    player.close_the_sheet();
    aim_the_corner_fold(&mut player);
    player.push("fold-commit");
    player.app.advance(0.2);
    assert!(matches!(player.action(), Action::Confirming { .. }));
    save(&mut player, &format!("{device}-28-question"));

    // The Shape step of the dart: the folds that stay shut, the balance.
    let mut player = make(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    player.app.advance(0.5);
    panels(&mut player, "tab-steps");
    save(&mut player, &format!("{device}-29-shape-stay-shut"));
    panels(&mut player, "tab-balance");
    save(&mut player, &format!("{device}-30-balance"));

    // The Champ: many points close together.
    let mut player = make(Origin::Preset(Preset::TheChamp));
    player.settle();
    player.tool(FoldTool::PointToPoint);
    let near_the_nose = player.at_place(DVec2::new(0.108, 0.17));
    player.down(near_the_nose);
    player.to(near_the_nose + egui::vec2(6.0, 4.0));
    player.app.advance(0.2);
    save(&mut player, &format!("{device}-31-champ-points"));
    player.up(near_the_nose);
}

#[test]
#[ignore = "writes pictures for a person to look at"]
fn of_the_review_states() {
    the_review_states(Player::desktop, "desktop");
    the_review_states(Player::phone, "phone");
    the_review_states(|origin| Player::phone_of(origin, 844.0, 390.0), "sideways");
    the_review_states(|origin| Player::phone_of(origin, 320.0, 568.0), "small");
}

/// Pictures of the free tool rows (D88) for a reviewer: a line that waits
/// on a desktop and on a phone, its list of moves, the crease pattern
/// opened large, and the Shape step with the fold of the slider under the
/// pointer.
#[test]
#[ignore]
fn the_free_tool_rows() {
    for (mut player, device) in
        [(Player::desktop(Origin::BlankSheet), "desktop"), (Player::phone(Origin::BlankSheet), "phone")]
    {
        crease_the_centre(&mut player);
        aim_the_corner_fold(&mut player);
        save(&mut player, &format!("{device}-line-waits"));
        player.push("fold-move");
        save(&mut player, &format!("{device}-tuck-reverse"));
        player.push("fold-move");
        player.push("fold-commit");
        player.settle();
        if player.device == Device::Finger {
            player.push("tab-pattern");
            player.app.advance(0.5);
        }
        player.push("pattern-open");
        save(&mut player, &format!("{device}-crease-pattern-large"));
    }
    let mut player = Player::desktop(Origin::Preset(Preset::ClassicDart));
    player.push("step-shape");
    let slider = player.app.control("hinge-6").expect("the wing slider").rect.center();
    player.to(slider);
    player.app.advance(0.0);
    save(&mut player, "desktop-shape-slider-pointed");
}
