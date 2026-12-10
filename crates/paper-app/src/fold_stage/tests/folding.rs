//! Folding a plane from a blank sheet with the screen's own controls, and
//! comparing it with the preset of the same plane.

use paper_fold::{Direction, FlapChoice, LineSpec, Orientation, Preset, Shape, Step, Up, build, fold};
use paper_geom::DVec3;

use super::{Player, frame_shift, same_panels};
use crate::fold_stage::steps::{Made, What};
use crate::fold_stage::{FoldTool, Kind};
use crate::plane::Origin;

/// The A4 sheet: its width, its height and half its width, in metres.
pub const W: f64 = 0.21;
pub const H: f64 = 0.297;
pub const HALF: f64 = 0.105;
/// Where the second corner fold of the dart meets the side of the sheet:
/// `H - HALF / tan(22.5°)` above the bottom.
pub fn second_fold_end() -> f64 {
    H - HALF / 22.5_f64.to_radians().tan()
}

/// Step 0 of the dart: crease the sheet in half lengthwise.
pub fn crease_the_centre(player: &mut Player) {
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.click_at(player.at(HALF, 0.0));
    player.click_at(player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
}

/// Drags the left half of the top edge onto the centre crease: the line of
/// the first corner fold, not yet folded.
pub fn aim_the_corner_fold(player: &mut Player) {
    player.tool(FoldTool::EdgeToEdge);
    player.kind(Kind::Valley);
    player.drag(player.between((HALF, H), (0.0, H)), player.between((HALF, 0.0), (HALF, 0.1)));
}

/// Steps 1 and 2: both top corners to the centre line, as one mirrored fold.
pub fn fold_the_corners(player: &mut Player) {
    aim_the_corner_fold(player);
    player.push("fold-commit");
    player.settle();
}

/// Steps 3 and 4: both slanted edges to the centre line.
pub fn fold_the_slanted_edges(player: &mut Player) {
    player.tool(FoldTool::EdgeToEdge);
    player.drag(player.between((HALF, H), (0.0, 0.192)), player.between((HALF, 0.0), (HALF, 0.1)));
    player.push("fold-commit");
    player.settle();
}

/// Step 5: fold in half along the centre crease.
pub fn fold_in_half(player: &mut Player) {
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at(HALF, 0.0));
    player.click_at(player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
}

/// Drags the slanted edge of the upper wing onto the centre fold: the line
/// of the wing folds, not yet folded.
pub fn aim_the_wing_fold(player: &mut Player) {
    player.tool(FoldTool::EdgeToEdge);
    player.drag(player.between((HALF, H), (0.0, second_fold_end())), player.between((HALF, 0.0), (HALF, 0.1)));
}

/// Steps 6 and 7: both wings down, one to each side.
pub fn fold_the_wings(player: &mut Player) {
    aim_the_wing_fold(player);
    player.push("fold-commit");
    player.settle();
}

/// The whole dart, flat.
pub fn fold_the_dart(player: &mut Player) {
    crease_the_centre(player);
    fold_the_corners(player);
    fold_the_slanted_edges(player);
    fold_in_half(player);
    fold_the_wings(player);
}

/// Opens the wings level and bends both rear corners up by 4°, as the
/// preset has them.
pub fn shape_the_dart(player: &mut Player) {
    player.push("step-shape");
    player.show_shape_controls();
    player.slide("hinge-6", 90.0, 0.0..=180.0);
    player.close_the_sheet();
    player.push("bend-add");
    player.app.advance(0.5);
    player.click_at(player.at(0.04, 0.0));
    player.click_at(player.at(0.0, 0.015));
    player.push("bend-commit");
    player.app.advance(0.5);
    player.show_shape_controls();
    player.slide("bend-0", 4.0, -45.0..=45.0);
    player.close_the_sheet();
}

fn kinds(player: &Player) -> Vec<What> {
    player.state().insight.entries.iter().map(|entry| entry.what).collect()
}

/// The dart of Fold'N Fly from a blank sheet, with pointer events on the
/// paper and presses on the screen's buttons only. "Mirror" stays on, so
/// the corner folds, the slanted edges and the wings are one fold each.
#[test]
fn a_player_folds_and_shapes_the_classic_dart_from_a_blank_sheet() {
    let preset = super::dart_with_bent_corners();
    let mut player = Player::desktop(Origin::BlankSheet);
    assert!(player.program().steps.is_empty());
    assert!(player.state().mirror, "Mirror is on from the start");

    crease_the_centre(&mut player);
    assert_eq!(player.program().steps, preset.steps[..1], "the centre crease is its own mirror image: one step");
    assert!(player.app.shows_text("Crease"), "the list names the step");
    fold_the_corners(&mut player);
    assert_eq!(player.program().steps.len(), 3, "one press folds both corners");
    fold_the_slanted_edges(&mut player);
    fold_in_half(&mut player);
    assert_eq!(player.program().steps.len(), 6);
    assert_eq!(player.program().steps[5], preset.steps[5], "the left half folds over the right");
    fold_the_wings(&mut player);

    let steps = &player.program().steps;
    assert_eq!(steps.len(), 8);
    let folds: Vec<(Direction, &FlapChoice)> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Fold { direction, flaps, .. } | Step::Tuck { direction, flaps, .. } => Some((*direction, flaps)),
            Step::Crease(_) | Step::Reverse { .. } => None,
        })
        .collect();
    let theirs: Vec<(Direction, &FlapChoice)> = preset
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Fold { direction, flaps, .. } | Step::Tuck { direction, flaps, .. } => Some((*direction, flaps)),
            Step::Crease(_) | Step::Reverse { .. } => None,
        })
        .collect();
    assert_eq!(folds, theirs, "the same directions and flaps as the preset, the wing fold through both flaps");
    assert_eq!(
        kinds(&player),
        [
            What::Crease,
            What::Pair(Made::Fold(Direction::Valley)),
            What::Pair(Made::Fold(Direction::Valley)),
            What::One(Made::Fold(Direction::Valley)),
            What::Pair(Made::Fold(Direction::Valley))
        ],
        "the list shows five steps for eight folds"
    );
    assert!(player.app.shows_text("Symmetric"));

    // The flat packet is the preset's, layer by layer.
    let mine = player.plane().flat().expect("the dart lies flat");
    let theirs = crate::plane::Plane::new(Origin::Preset(Preset::ClassicDart));
    same_panels(mine, theirs.flat().expect("lies flat"), DVec3::ZERO, 1e-9).expect("the same packet");
    assert_eq!(fold(player.program()).expect("folds").facets().len(), fold(&preset).expect("folds").facets().len());

    shape_the_dart(&mut player);
    let program = player.program().clone();
    let hinges: Vec<(usize, f64)> =
        program.shape.hinges.iter().map(|hinge| (hinge.step, hinge.angle.degrees())).collect();
    assert_eq!(hinges.len(), 2, "one slider opens both wings: {hinges:?}");
    assert!(hinges.iter().zip([6, 7]).all(|((step, angle), wanted)| *step == wanted && (angle - 90.0).abs() < 1e-9));
    assert_eq!(program.shape.bends.len(), 2, "one line bends a corner of each wing");
    for (mine, theirs) in program.shape.bends.iter().zip(&preset.shape.bends) {
        assert_eq!((mine.direction, &mine.flaps), (theirs.direction, &theirs.flaps));
        assert!((mine.angle.degrees() - 4.0).abs() < 1e-9, "{:?}", mine.angle);
    }

    // The nose and the upper side, which the screen found by itself: the
    // axis runs along the wing fold, from the tail to the point of the dart.
    let Orientation { axis: LineSpec::Free { point: tail, direction }, up } = program.shape.orientation else {
        panic!("the screen gives a plane an axis on its packet: {:?}", program.shape.orientation)
    };
    assert_eq!(up, Up::RightOfAxis, "as the preset");
    let wing_fold = paper_geom::DVec2::new(0.13454 - HALF, 0.1485 - H).normalize();
    let along = paper_geom::DVec2::from_angle(direction.radians());
    assert!(along.dot(-wing_fold) > 1.0 - 1e-9, "toward the point of the dart, along the wing fold: {along}");
    assert!(tail.y < 0.01, "the axis starts at the tail: {tail:?}");

    // The shaped plane is the preset's within a micrometre, panel by panel,
    // when both are built in the preset's frame.
    let theirs = build(&preset).expect("the preset shapes");
    let in_their_frame = paper_fold::FoldProgram {
        shape: Shape { orientation: preset.shape.orientation, ..program.shape.clone() },
        ..program.clone()
    };
    same_panels(&build(&in_their_frame).expect("shapes"), &theirs, DVec3::ZERO, 1e-6).expect("the same plane");

    // In the frame the screen found, the plane lies within 4 µm of the
    // preset's, moved along the axis: the preset's origin is the middle of
    // the wing fold, the screen's the tail end of the plane. The screen's
    // axis lies some layers of paper higher than the fold, at the height
    // where the faces of the wings meet the middle of the plane. The 4 µm
    // come from the preset, which writes its axis with five digits: its
    // first point, (0.13454, 0.1485), lies 1.6 µm beside the wing fold, in
    // the keel, so its axis points 0.0006° down from the fold.
    let mine = build(&program).expect("the dart of the player shapes");
    let shift = frame_shift(&mine, &theirs);
    assert!(shift.x > 0.1 && shift.y.abs() < 5e-4 && shift.z.abs() < 1e-9, "along the axis: {shift}");
    same_panels(&mine, &theirs, shift, 4e-6).expect("the same plane, in the screen's frame");
    assert!((mine.mass() - theirs.mass()).abs() < 1e-12);

    // And it can be thrown.
    player.push("step-throw");
    assert_eq!(player.app.step(), Some(crate::state::Step::Throw));
}

/// The Basic of Fold'N Fly, a second plane: wing folds parallel to the
/// centre fold, on a Letter sheet. The screen has no control for the paper,
/// so the test lays the sheet; everything after it is the player's.
#[test]
fn a_player_folds_and_shapes_the_basic_from_a_letter_sheet() {
    let preset = Preset::TheBasic.program();
    let (width, height) = (preset.paper.size.width, preset.paper.size.height);
    let half = width / 2.0;
    let mut player = Player::desktop(Origin::BlankSheet);
    player.open(paper_fold::FoldProgram { steps: Vec::new(), shape: Shape::default(), ..preset.clone() });

    // The centre crease.
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.click_at(player.at(half, 0.0));
    player.click_at(player.at(half, height));
    player.push("fold-commit");
    player.settle();
    // Both top corners to the centre line.
    player.tool(FoldTool::EdgeToEdge);
    player.kind(Kind::Valley);
    player.drag(player.between((half, height), (0.0, height)), player.between((half, 0.0), (half, 0.1)));
    player.push("fold-commit");
    player.settle();
    // In half.
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at(half, 0.0));
    player.click_at(player.at(half, height));
    player.push("fold-commit");
    player.settle();
    // The long outer edge of each wing onto the centre fold.
    player.tool(FoldTool::EdgeToEdge);
    player.drag(player.between((0.0, 0.0), (0.0, 0.1)), player.between((half, 0.0), (half, 0.1)));
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps.len(), preset.steps.len());
    let theirs = crate::plane::Plane::new(Origin::Preset(Preset::TheBasic));
    same_panels(player.plane().flat().expect("lies flat"), theirs.flat().expect("lies flat"), DVec3::ZERO, 1e-9)
        .expect("the same packet");

    // 5° of dihedral.
    player.push("step-shape");
    player.slide("hinge-4", 85.0, 0.0..=180.0);
    let program = player.program().clone();
    assert_eq!(program.shape.orientation.up, preset.shape.orientation.up);
    // The preset also has a trim bend at each wing tip; the player made none.
    let unbent =
        paper_fold::FoldProgram { shape: Shape { bends: Vec::new(), ..preset.shape.clone() }, ..preset.clone() };
    let (mine, theirs) = (build(&program).expect("shapes"), build(&unbent).expect("shapes"));
    let shift = frame_shift(&mine, &theirs);
    assert!(shift.y.abs() < 5e-4 && shift.z.abs() < 1e-6, "both frames have the same axis: {shift}");
    same_panels(&mine, &theirs, shift, 1e-6).expect("the same plane");
}
