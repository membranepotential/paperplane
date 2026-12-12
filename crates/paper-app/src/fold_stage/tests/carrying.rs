//! Folding by carrying a point onto a line (D121, request 173): the drag
//! of "Point to point" over an edge or a crease lands the point on it
//! where the pointer is, or at a yellow dot where the fold runs through a
//! corner or a crease end. Letting go leaves the line waiting; "Fold"
//! makes it.

use egui::Pos2;
use paper_fold::{LineSpec, Packet, Preset, Shape, Step, fold};
use paper_geom::DVec2;

use super::folding::{H, HALF, aim_the_wing_fold};
use super::{Player, same_packet};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::{Action, FoldTool, Kind};
use crate::plane::Origin;

/// Two packets are folded alike if their facets lie this near, in metres.
const FOLDED_ALIKE: f64 = 2e-6;

/// The classic dart's packet after its first `steps` steps.
fn dart_after(steps: usize) -> Packet {
    let mut dart = Preset::ClassicDart.program();
    dart.shape = Shape::default();
    dart.truncate_steps(steps);
    fold(&dart).expect("the dart folds")
}

impl Player {
    /// A drag from `from` to `to` that stops before it lets go: the pointer
    /// is still down.
    fn hold_over(&mut self, from: Pos2, to: Pos2) {
        self.down(from);
        for share in [0.25, 0.5, 0.75, 1.0] {
            self.to(from + (to - from) * share);
        }
    }

    /// The place `points` points on screen from the place `at` of the
    /// packet, toward the place `toward`.
    fn beside(&self, at: DVec2, toward: DVec2, points: f32) -> Pos2 {
        let (from, to) = (self.at_place(at), self.at_place(toward));
        from + (to - from).normalized() * points
    }
}

/// The centre crease of the dart by a drag of "Two points", then
/// "Point to point" and "Valley" chosen.
fn crease_the_centre_and_choose_point_to_point(player: &mut Player) {
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.drag(player.at(HALF, 0.0), player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
}

/// Makes the line that waits, as the button "Fold" does.
fn press_fold(player: &mut Player) {
    player.push("fold-commit");
    player.settle();
}

/// The places of the dart's second fold: the end of the slanted edge, and
/// where the fold through the nose lays it on the crease. On A4 that is
/// 8 µm beside the middle of the crease, a marked point, because the
/// sheet's height is its width times the square root of two to 0.01 %.
fn slanted_edge() -> (DVec2, DVec2) {
    let end = DVec2::new(0.0, H - HALF);
    let nose = DVec2::new(HALF, H);
    (end, DVec2::new(HALF, H - end.distance(nose)))
}

/// Request 173: the classic dart folds from a blank sheet with drags and
/// presses of "Fold" alone, no measure typed. The corners and the slanted
/// edges are carried onto the centre crease; each drag leaves its line
/// waiting, and one press of "Fold" makes both sides with "Mirror". The
/// packet is the preset's after every step.
#[test]
fn the_classic_dart_folds_from_a_blank_sheet_with_drags_alone() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre_and_choose_point_to_point(&mut player);
    player.drag(player.at(0.0, H), player.at(HALF, H - HALF));
    press_fold(&mut player);
    assert_eq!(player.program().steps.len(), 3, "one press folded both corners");
    assert!(matches!(player.program().steps[1].line(), LineSpec::Aligned { .. }), "stored as an aligned line");
    same_packet(player.packet(), &dart_after(3), FOLDED_ALIKE).expect("the corners lie as the preset's");

    // The end of the slanted edge onto the crease, 7 points below its
    // middle, where the drag snaps to the dart's yellow dot.
    let (end, lands) = slanted_edge();
    player.drag(player.at_place(end), player.beside(lands, DVec2::new(HALF, 0.0), 7.0));
    press_fold(&mut player);
    assert_eq!(player.program().steps.len(), 5, "the slanted edges folded, both sides");
    same_packet(player.packet(), &dart_after(5), FOLDED_ALIKE).expect("the slanted edges lie as the preset's");

    player.tool(FoldTool::TwoPoints);
    player.drag(player.at(HALF, 0.0), player.at(HALF, H));
    press_fold(&mut player);
    aim_the_wing_fold(&mut player);
    press_fold(&mut player);
    assert_eq!(player.program().steps.len(), 8);
    same_packet(player.packet(), &dart_after(8), FOLDED_ALIKE).expect("the dart lies as the preset's");
    assert_eq!(player.state().insight.entries.len(), 5, "five rows, as the preset's");
}

/// D121 as changed on 2026-12-13: a drag that ends on a line folds nothing.
/// The line waits with its preview until "Fold"; Escape and "Cancel" let
/// it go. Letting go on the marked point in the middle of the crease, and
/// 7 points beside it where the drag snaps to the yellow dot 8 µm away,
/// both leave the dart's fold waiting, to 0.1 mm: the marked point is no
/// special case.
#[test]
fn a_drag_that_ends_on_a_line_folds_nothing_until_fold() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre_and_choose_point_to_point(&mut player);
    for leave in ["escape", "fold-cancel"] {
        player.drag(player.at(0.0, H), player.at(HALF, H - HALF));
        assert_eq!(player.program().steps.len(), 1, "letting go folded nothing");
        assert!(matches!(player.action(), Action::Line(Gesture::Proposed { .. })), "{:?}", player.action());
        match leave {
            "escape" => player.key(egui::Key::Escape),
            button => player.push(button),
        }
        assert_eq!(player.action(), &Action::Line(Gesture::Idle), "{leave} lets the line go");
        assert_eq!(player.program().steps.len(), 1);
    }
    player.drag(player.at(0.0, H), player.at(HALF, H - HALF));
    press_fold(&mut player);
    let (end, lands) = slanted_edge();
    let mut made = Vec::new();
    for to in [player.at_place(lands), player.beside(lands, DVec2::new(HALF, 0.0), 7.0)] {
        player.drag(player.at_place(end), to);
        assert_eq!(player.program().steps.len(), 3, "letting go folded nothing");
        press_fold(&mut player);
        made.push(player.packet().clone());
        player.push("undo");
    }
    same_packet(&made[0], &made[1], 1e-4).expect("on the marked point or beside it, the same fold");
    same_packet(&made[1], &dart_after(5), FOLDED_ALIKE).expect("the dart's fold");
}

/// While the corner is held over the crease, the preview shows the fold
/// through the crease's end and the help line says what lands where; let
/// go, the line waits for "Fold". With "Mirror" off only one corner
/// folds. With "Crease" the help line speaks of a crease.
#[test]
fn a_held_corner_previews_its_fold_and_mirror_off_folds_one_side() {
    use crate::fold_stage::text::carry_lands;
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre_and_choose_point_to_point(&mut player);
    player.hold_over(player.at(0.0, H), player.at(HALF, H - HALF));
    assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
    let said = carry_lands(true, true, Some(paper_fold::LandmarkKind::CreaseEnd), Kind::Valley, "Fold both sides");
    assert!(player.hint_line().contains(&said), "{:?}", player.hint_line());
    let previewed = player.state().sight.proposal.value();
    assert!(matches!(previewed, Some(Ok(offer)) if offer.both_sides), "the fold and its mirror image are previewed");
    player.up(player.at(HALF, H - HALF));
    player.settle();
    assert_eq!(player.program().steps.len(), 1, "the line waits");
    press_fold(&mut player);
    assert_eq!(player.program().steps.len(), 3);
    player.push("undo");
    assert_eq!(player.program().steps.len(), 1, "one undo takes both corners back");

    player.kind(Kind::Crease);
    player.hold_over(player.at(0.0, H), player.at(HALF, H - HALF));
    let said = carry_lands(true, true, Some(paper_fold::LandmarkKind::CreaseEnd), Kind::Crease, "Crease both sides");
    assert!(player.hint_line().contains(&said), "{:?}", player.hint_line());
    assert!(said.contains("The crease runs through") && !said.to_lowercase().contains("fold"), "{said}");
    player.up(player.at(HALF, H - HALF));
    player.key(egui::Key::Escape);
    player.kind(Kind::Valley);

    player.mirror(false);
    player.drag(player.at(0.0, H), player.at(HALF, H - HALF));
    press_fold(&mut player);
    assert_eq!(player.program().steps.len(), 2, "one corner with Mirror off");
    let Step::Fold { line: LineSpec::Aligned { lands, .. }, .. } = &player.program().steps[1] else {
        panic!("an aligned fold: {:?}", player.program().steps[1])
    };
    assert!(lands.0.distance(DVec2::new(HALF, H - HALF)) < 1e-9, "{lands:?}");
}

/// Away from the yellow dots, the corner lands on the crease where the
/// pointer is, at a whole millimetre; "Fold" makes it.
#[test]
fn a_corner_lands_on_the_crease_where_the_pointer_lets_go() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre_and_choose_point_to_point(&mut player);
    player.mirror(false);
    player.hold_over(player.at(0.0, H), player.at(HALF, 0.2304));
    let said = crate::fold_stage::text::carry_lands(true, true, None, Kind::Valley, "Fold");
    assert!(player.hint_line().contains(&said), "{:?}", player.hint_line());
    player.up(player.at(HALF, 0.2304));
    player.settle();
    press_fold(&mut player);
    assert_eq!(player.program().steps.len(), 2, "the line folded");
    let Step::Fold { line: LineSpec::PointOnto { moving, target }, .. } = &player.program().steps[1] else {
        panic!("the corner onto a point of the crease: {:?}", player.program().steps[1])
    };
    assert!(moving.0.distance(DVec2::new(0.0, H)) < 1e-9, "{moving:?}");
    let from_end = (H - target.0.y) * 1000.0;
    assert!((target.0.x - HALF).abs() < 1e-9, "on the crease: {target:?}");
    assert!((from_end - from_end.round()).abs() < 1e-6, "a whole millimetre from the crease's end: {from_end}");
    assert!((target.0.y - 0.2304).abs() < 0.003, "where the pointer let go: {target:?}");
}
