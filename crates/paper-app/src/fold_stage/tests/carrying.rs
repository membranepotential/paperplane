//! Folding by carrying a point onto a line (D121, request 173): the drag
//! of "Point to point" let go over an edge or a crease lays the point onto
//! it where the pointer is, or at a yellow dot where the fold runs through
//! a corner or a crease end, and folds at once.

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

/// The first steps of the classic dart from a blank sheet: the centre
/// crease by a drag of "Two points", then both top corners carried onto it.
fn crease_and_carry_the_corners(player: &mut Player) {
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.drag(player.at(HALF, 0.0), player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    player.drag(player.at(0.0, H), player.at(HALF, H - HALF));
    player.settle();
}

/// Request 173: the classic dart folds from a blank sheet with drags
/// alone, no measure typed. The corners and the slanted edges are carried
/// onto the centre crease; each such drag folds when it is let go, both
/// sides at once with "Mirror". The packet is the preset's after every
/// step.
#[test]
fn the_classic_dart_folds_from_a_blank_sheet_with_drags_alone() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_and_carry_the_corners(&mut player);
    assert_eq!(player.program().steps.len(), 3, "the corners folded when the drag let go, both sides");
    assert!(matches!(player.program().steps[1].line(), LineSpec::Aligned { .. }), "stored as an aligned line");
    same_packet(player.packet(), &dart_after(3), FOLDED_ALIKE).expect("the corners lie as the preset's");

    // The end of the slanted edge onto the crease, at the yellow dot where
    // the fold through the nose lays it. On A4 that dot is the middle
    // of the crease, a marked point, which would take the pointer: the drag
    // ends 7 points beside it along the crease, away from the nose, and
    // snaps to the dot (D121 "Limits").
    let end = DVec2::new(0.0, H - HALF);
    let nose = DVec2::new(HALF, H);
    let lands = DVec2::new(HALF, H - end.distance(nose));
    player.drag(player.at_place(end), player.beside(lands, DVec2::new(HALF, 0.0), 7.0));
    player.settle();
    assert_eq!(player.program().steps.len(), 5, "the slanted edges folded, both sides");
    same_packet(player.packet(), &dart_after(5), FOLDED_ALIKE).expect("the slanted edges lie as the preset's");

    player.tool(FoldTool::TwoPoints);
    player.drag(player.at(HALF, 0.0), player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
    aim_the_wing_fold(&mut player);
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps.len(), 8);
    same_packet(player.packet(), &dart_after(8), FOLDED_ALIKE).expect("the dart lies as the preset's");
    assert_eq!(player.state().insight.entries.len(), 5, "five rows, as the preset's");
}

/// While the corner is held over the crease, the preview shows the fold
/// through the crease's end, the crease is marked, and the hint line says
/// how to reach the other landings. Let go beside every line, nothing
/// folds. With "Mirror" off only one corner folds.
#[test]
fn a_held_corner_previews_its_fold_and_mirror_off_folds_one_side() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.drag(player.at(HALF, 0.0), player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    player.hold_over(player.at(0.0, H), player.at(HALF, H - HALF));
    assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })), "{:?}", player.action());
    assert!(
        player
            .hint_line()
            .iter()
            .any(|line| *line
                == crate::fold_stage::text::carry_lands(true, true, Some(paper_fold::LandmarkKind::CreaseEnd))),
        "{:?}",
        player.hint_line()
    );
    let previewed = player.state().sight.proposal.value();
    assert!(matches!(previewed, Some(Ok(offer)) if offer.both_sides), "the fold and its mirror image are previewed");
    player.up(player.at(HALF, H - HALF));
    player.settle();
    assert_eq!(player.program().steps.len(), 3);
    player.push("undo");
    assert_eq!(player.program().steps.len(), 1, "one undo takes both corners back");

    player.mirror(false);
    player.drag(player.at(0.0, H), player.at(HALF, H - HALF));
    player.settle();
    assert_eq!(player.program().steps.len(), 2, "one corner with Mirror off");
    let Step::Fold { line: LineSpec::Aligned { lands, .. }, .. } = &player.program().steps[1] else {
        panic!("an aligned fold: {:?}", player.program().steps[1])
    };
    assert!(lands.0.distance(DVec2::new(HALF, H - HALF)) < 1e-9, "{lands:?}");
}

/// Away from the yellow dots, the corner lands on the crease where the
/// pointer is, at a whole millimetre, and folds there.
#[test]
fn a_corner_lands_on_the_crease_where_the_pointer_lets_go() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.drag(player.at(HALF, 0.0), player.at(HALF, H));
    player.push("fold-commit");
    player.settle();
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    player.mirror(false);
    player.hold_over(player.at(0.0, H), player.at(HALF, 0.2304));
    assert!(
        player.hint_line().iter().any(|line| *line == crate::fold_stage::text::carry_lands(true, true, None)),
        "{:?}",
        player.hint_line()
    );
    player.up(player.at(HALF, 0.2304));
    player.settle();
    assert_eq!(player.program().steps.len(), 2, "the drag folded");
    let Step::Fold { line: LineSpec::PointOnto { moving, target }, .. } = &player.program().steps[1] else {
        panic!("the corner onto a point of the crease: {:?}", player.program().steps[1])
    };
    assert!(moving.0.distance(DVec2::new(0.0, H)) < 1e-9, "{moving:?}");
    let from_end = (H - target.0.y) * 1000.0;
    assert!((target.0.x - HALF).abs() < 1e-9, "on the crease: {target:?}");
    assert!((from_end - from_end.round()).abs() < 1e-6, "a whole millimetre from the crease's end: {from_end}");
    assert!((target.0.y - 0.2304).abs() < 0.003, "where the pointer let go: {target:?}");
}
