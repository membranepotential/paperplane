//! The refusals a player can meet in the Fold step: each one says why in
//! words, in the hint line and beside its place on the paper, and folds
//! nothing.
//!
//! The engine has more refusals than a pointer can reach. No tool makes a
//! line that passes a corner by less than a hundredth of a millimetre
//! without going through it, except along an edge (the sliver below); the
//! choice of flaps offers only the flaps that fold, so "no such flap" and a
//! tear are met only where no choice folds; and 64 facets are more folds
//! than a sheet takes before it is too thick.

use egui::Key;
use paper_fold::FoldError;
use paper_geom::DVec2;

use super::folding::{H, HALF, W, crease_the_centre, fold_the_corners, fold_the_slanted_edges};
use super::{Device, Player};
use crate::fold_stage::bench;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::Draft;
use crate::fold_stage::{Action, FoldTool, Kind};
use crate::plane::Origin;
use crate::ui::pen::Pen;
use crate::ui::text::fold_error;
use crate::ui::theme;

impl Player {
    /// A refused line shows: its reason, beginning with `reason`, in the
    /// hint line and on the view; no button that folds; and Enter folds
    /// nothing.
    pub fn sees_a_refusal(&mut self, reason: &str) {
        let view = self.view();
        let all = || self.app.texts().iter().map(|text| text.text.clone()).collect::<Vec<_>>();
        let shown: Vec<_> = self.app.texts().iter().filter(|text| text.text.starts_with(reason)).collect();
        // On a phone the card shows only where the hint line is too short
        // for the reason; the hint line has the bottom bar to itself (D88).
        // So the reason shows beside its place, or in the hint line.
        let beside = shown.iter().any(|text| view.contains(text.pos));
        let in_hint = self.hint_line().iter().any(|text| text.starts_with(reason));
        assert!(beside || self.device == Device::Finger && in_hint, "the reason shows beside its place: {:?}", all());
        assert!(!shown.is_empty(), "the reason shows: {:?}", all());
        if self.device == Device::Mouse {
            assert!(
                shown.iter().any(|text| !view.contains(text.pos)),
                "the reason shows in the hint line: {:?}",
                all()
            );
        }
        assert!(!self.can_press("fold-commit"), "a refused line has no button that folds it");
        let before = self.program().clone();
        self.key(Key::Enter);
        assert_eq!(*self.program(), before, "Enter folds no refused line");
    }

    /// True if the view draws a line with the pen of problems.
    pub fn draws_a_problem(&self) -> bool {
        let red = theme::scene_colour(Pen::PROBLEM.colour());
        self.app.scene().expect("a frame ran").lines.iter().any(|line| line.colour == red)
    }

    pub fn sees_no_refusal(&self, reason: &str) {
        assert!(!self.app.texts().iter().any(|text| text.text.starts_with(reason)), "the reason is gone");
        assert!(!self.draws_a_problem());
    }
}

const MIRROR_REFUSED: &str = "The mirror image of this fold is refused.";

#[test]
fn a_line_along_an_edge_does_not_cross_the_paper() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(W, 0.0));
    let reason = fold_error(&FoldError::LineMissesPaper);
    player.sees_a_refusal(reason);
    assert!(player.draws_a_problem(), "the refused line is drawn in red");
    player.push("fold-cancel");
    player.sees_no_refusal(reason);
    assert!(player.program().steps.is_empty());
}

#[test]
fn two_halves_of_one_edge_have_no_fold_between_them() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    player.tool(FoldTool::EdgeToEdge);
    player.kind(Kind::Valley);
    player.drag(player.between((0.0, 0.0), (HALF, 0.0)), player.between((HALF, 0.0), (W, 0.0)));
    player.sees_a_refusal("These two edges lie on one line");
    assert_eq!(player.program().steps.len(), 1);
}

/// With "Mirror" on, a fold and its mirror image are refused together, and
/// the reason says which of the two does not fold. The same line folds
/// alone with "Mirror" off, and the sheet panel then names the fold that
/// has no partner.
#[test]
fn a_fold_whose_mirror_image_is_in_its_way_is_refused_as_a_pair_and_folds_alone() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Valley);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(HALF, H));
    player.sees_a_refusal(MIRROR_REFUSED);
    assert!(player.draws_a_problem());

    player.push("fold-mirror");
    assert!(!player.state().mirror);
    player.sees_no_refusal(MIRROR_REFUSED);
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps.len(), 1, "one fold, no partner");
    assert!(player.app.shows_text("Not symmetric: fold 1 has no partner"), "{:?}", player.app.texts());

    // On paper that is no longer symmetric, nothing has a mirror image:
    // the refusal names the fold that broke the symmetry.
    player.push("fold-mirror");
    player.tool(FoldTool::PointToPoint);
    player.drag(player.at(W, 0.0), player.at(HALF, 0.0));
    player.sees_a_refusal("Step 1 has no mirror image");
    assert!(player.draws_a_problem(), "the place is marked");
}

#[test]
fn folds_that_are_no_mirror_image_of_another_say_so() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    player.drag(player.at(0.0, 0.0), player.at(W, H));
    player.sees_a_refusal("No single fold makes the mirror image of this fold");
    player.push("fold-cancel");
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(W, H));
    player.sees_a_refusal("No flaps on the other side match this fold.");
    assert!(player.program().steps.is_empty());
}

/// On the dart with both slanted edges folded in, a fold across a flap
/// that another flap lies on is refused, and the place is marked.
#[test]
fn a_flap_under_another_layer_is_blocked() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    fold_the_corners(&mut player);
    fold_the_slanted_edges(&mut player);
    player.push("fold-mirror");
    player.tool(FoldTool::TwoPoints);
    // Where the first corner fold meets the folded edge, and the middle of
    // the centre crease.
    player.click_at(player.at(W, 0.253_507_575_950_825));
    player.click_at(player.at(HALF, H / 2.0));
    if player.can_press("fold-commit") {
        // The smaller side folds; the larger is the one that is blocked.
        player.push("fold-flip");
    }
    player.sees_a_refusal("The marked layer is in the way.");
    assert!(player.draws_a_problem());
    assert_eq!(player.program().steps.len(), 5);
}

/// A line along the folded edge of the dart passes a corner of a flap by
/// a hair.
#[test]
fn a_line_that_passes_a_corner_by_a_hair_is_a_sliver() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    fold_the_corners(&mut player);
    fold_the_slanted_edges(&mut player);
    player.push("fold-mirror");
    player.tool(FoldTool::TwoPoints);
    player.click_at(player.at(0.0, 0.0));
    player.click_at(player.at(0.0, 0.117_753_787_975_412_55));
    if player.can_press("fold-commit") {
        player.push("fold-flip");
    }
    player.sees_a_refusal("This line passes a corner by a hair.");
}

/// A sheet halved six times is 64 layers thick, and the seventh fold is
/// refused.
#[test]
fn a_packet_halved_six_times_is_too_thick_to_halve_again() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.push("fold-mirror");
    player.tool(FoldTool::PointToPoint);
    player.kind(Kind::Valley);
    let mut halvings = 0;
    for _ in 0..8 {
        let (min, max) = bench::extent(player.packet());
        let across = max.x - min.x > max.y - min.y;
        let onto = if across { (max.x, min.y) } else { (min.x, max.y) };
        player.drag(player.at_place(min), player.at_place(onto.into()));
        if !player.can_press("fold-commit") {
            break;
        }
        player.push("fold-commit");
        player.settle();
        halvings += 1;
    }
    assert_eq!(halvings, 6);
    player.sees_a_refusal("Too many layers to fold this close to the edge.");
    assert!(player.draws_a_problem(), "the stretch of the line with too many layers is marked");
}

/// The owner's session of 2026-12-11 (weakness row 13, request 110): after
/// a crease across the sheet and the two corners, 17 drags in two minutes
/// took the left edge onto the centre line and were refused with "No
/// flaps on the other side match this fold". The point aimed at lay half
/// a millimetre to two below the one where the fold runs through the tip,
/// so the fold reached over the centre line. Now the drag lands on that
/// point, where the crease meets the mirror line, and folds both sides.
#[test]
fn the_owners_drag_of_the_slanted_edge_onto_the_centre_line_folds() {
    const OWNERS: &str = "(
        paper: (size: (width: 0.21, height: 0.297), grammage: 80.0, thickness: 0.1),
        steps: [
            Crease(PointOnto(moving: ((0.0, 0.1485)), target: ((0.21, 0.1485)))),
            Fold(line: PointOnto(moving: ((0.0, 0.297)), target: ((0.105, 0.192))), direction: Valley, flaps: All),
            Fold(line: PointOnto(moving: ((0.21, 0.297)), target: ((0.105, 0.192))), direction: Valley, flaps: All),
        ],
        shape: (hinges: [], bends: [], orientation: (axis: Free(point: (0.105, 0.0), direction: 90.0), up: TowardViewer)),
    )";
    for mut player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
        player.open(ron::from_str(OWNERS).expect("a program"));
        assert!(player.state().mirror);
        player.tool(FoldTool::PointToPoint);
        // The owner's targets ran from 0.145 to 0.148 up the centre line.
        player.drag(player.at(0.0, 0.192), player.at(HALF, 0.146));
        assert!(player.can_press("fold-commit"), "the drag folds: {:?}", player.hint_line());
        let Action::Line(Gesture::Proposed { draft: Draft::PointOnto { target, .. }, .. }) = player.action() else {
            panic!("a line waits: {:?}", player.action());
        };
        assert!(target.point.0.distance(DVec2::new(HALF, H / 2.0)) < 1e-9, "{target:?}");
        player.push("fold-commit");
        player.settle();
        assert_eq!(player.program().steps.len(), 5, "the fold and its mirror image");
    }
}
