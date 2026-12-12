//! The squash fold and the choice of a spine (D113), as a player meets
//! them: Collins' Boomerang squashed from the list of moves, undone and
//! redone, and the Sky King's nose, which opens at three folds.

use egui::{Key, Modifiers};
use paper_fold::{
    Direction, FlapChoice, FoldError, FoldProgram, LineSpec, Paper, PaperPoint, SheetSize, Step, WhyNoSpine, squash,
};
use paper_geom::{Angle, DVec2};

use super::Player;
use crate::fold_stage::Action;
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::{Move, Why};
use crate::plane::Origin;

fn mm(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x / 1000.0, y / 1000.0))
}

fn free_mm(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: mm(x, y).0, direction: Angle::from_degrees(degrees) }
}

fn fold(line: LineSpec, direction: Direction) -> Step {
    Step::Fold { line, direction, flaps: FlapChoice::All }
}

/// The program of `steps` on `paper`, open in the Fold step, with
/// "Mirror" off: the squash is of one side.
fn opened(mut player: Player, paper: Paper, steps: Vec<Step>) -> Player {
    let program = FoldProgram { paper, steps, ..player.program().clone() };
    player.open(program);
    player.mirror(false);
    player
}

/// Collins' Boomerang folded in half, its hinge drawn and waiting (the
/// numbers of `paper_fold`'s test of it).
pub(super) fn boomerang_hinge(player: Player) -> Player {
    let letter = Paper { size: SheetSize { width: 0.2159, height: 0.2794 }, ..Paper::A4_80 };
    let mut player = opened(player, letter, vec![fold(free_mm(0.0, 139.7, 180.0), Direction::Valley)]);
    let hinge = fold(LineSpec::Through(mm(53.98, 139.7), mm(0.0, 279.4)), Direction::Valley);
    player.draw_the_line_of(&hinge).expect("the hinge draws");
    player
}

/// The squash chosen from the list makes the two steps that `squash`
/// gives for the line that waits, as one edit: one undo takes both back,
/// one redo makes both again.
#[test]
fn the_boomerang_squashes_from_the_list_and_undoes_in_one() {
    for player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
        let mut player = boomerang_hinge(player);
        let before = player.packet().clone();
        player.choose_move(Move::Squash).expect("the list offers the squash");
        let Action::Line(Gesture::Proposed { draft, .. }) = player.action() else { panic!("{:?}", player.action()) };
        let made = squash(&before, &draft.spec(), &FlapChoice::All, Direction::Valley, None).expect("it squashes");
        player.push("fold-commit");
        player.settle();
        assert_eq!(player.program().steps[1..], made.steps, "the screen makes what the engine makes");
        let undo = |player: &mut Player, modifiers| player.key_with(modifiers, Key::Z);
        undo(&mut player, Modifiers::COMMAND);
        assert_eq!(player.program().steps.len(), 1, "one undo takes both steps back");
        undo(&mut player, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(player.program().steps[1..], made.steps, "one redo makes both again");
    }
}

/// The Sky King before its squash (the numbers of `paper_fold`'s test of
/// it, hinge at 162.55 mm): its nose opens at three folds.
pub(super) fn sky_king_hinge(player: Player) -> Player {
    let landscape = Paper { size: SheetSize { width: 0.297, height: 0.21 }, ..Paper::A4_80 };
    let through = |a: (f64, f64), b: (f64, f64)| LineSpec::Through(mm(a.0, a.1), mm(b.0, b.1));
    let kx = 162.55;
    let steps = vec![
        Step::Crease(free_mm(0.0, 105.0, 0.0)),
        fold(through((0.0, 105.0), (105.0, 210.0)), Direction::Valley),
        fold(through((105.0, 0.0), (0.0, 105.0)), Direction::Valley),
        fold(free_mm(135.8, 0.0, 90.0), Direction::Valley),
        Step::Crease(free_mm(135.8, 105.0, 45.0)),
        Step::Crease(free_mm(135.8, 105.0, 315.0)),
        fold(free_mm(135.8, 166.5, 22.5), Direction::Valley),
        fold(free_mm(240.8, 0.0, 180.0 - 22.5), Direction::Valley),
        fold(free_mm(135.8, 105.0, 45.0), Direction::Valley),
        fold(free_mm(135.8, 105.0, 135.0), Direction::Valley),
        Step::Crease(free_mm(kx, 0.0, 90.0)),
        fold(free_mm(0.0, 105.0, 180.0), Direction::Mountain),
    ];
    let mut player = opened(player, landscape, steps);
    player.draw_the_line_of(&fold(free_mm(kx, 0.0, 90.0), Direction::Valley)).expect("the hinge draws");
    player
}

/// The spine the line that waits opens at.
fn spine_of(player: &Player) -> Option<PaperPoint> {
    match player.action() {
        Action::Line(Gesture::Proposed { pick, .. }) => pick.spine(),
        other => panic!("{other:?}"),
    }
}

/// A squash whose tip opens at several folds asks which: the dots mark
/// the spines, the arrow keys go through them, a press on a dot selects
/// its spine, and a press on the selected spine of a dot that holds it
/// alone folds it. The step stores the spine chosen.
#[test]
fn a_tip_that_opens_at_several_folds_asks_for_its_spine() {
    for player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
        let mut player = sky_king_hinge(player);
        player.choose_move(Move::Squash).expect("a squash at one of several spines can be chosen");
        let spines = player.state().sight.spines.value().cloned().expect("the spines are asked for");
        assert_eq!(spines.len(), 3, "the nose opens at three folds");
        let refused = |player: &Player| player.state().sight.proposal.value().cloned();
        assert!(matches!(
            refused(&player),
            Some(Err(refusal)) if matches!(refusal.why, Why::Fold(FoldError::NoSpine { why: WhyNoSpine::Several, .. }))
        ));
        assert!(player.hint_line().join(" ").contains("The yellow dots mark them"), "{:?}", player.hint_line());
        player.key(Key::ArrowRight);
        assert_eq!(spine_of(&player), Some(spines[0].0), "the arrow key takes the first spine");
        player.key(Key::ArrowRight);
        player.key(Key::ArrowLeft);
        assert_eq!(spine_of(&player), Some(spines[0].0), "and goes back and forth");
        // Spine 0 has a dot of its own: a press on it, selected, folds it.
        let at = player.at_place(spines[0].1);
        player.click_at(at);
        player.settle();
        let steps = &player.program().steps;
        assert_eq!(steps.len(), 14, "the squash folds at the spine selected: {:?}", player.hint_line());
        assert_eq!(steps[12].spine(), Some(spines[0].0), "the step stores the spine");
    }
}

/// Each of the three spines of the Sky King, two of which share a dot, is
/// reached by presses on its dot, with a mouse and with a finger, and
/// "Fold" then makes what `squash` makes for that spine. No press folds a
/// spine of a dot that holds two.
#[test]
fn each_spine_of_the_sky_king_folds_as_the_engine_says() {
    for index in 0..3 {
        for player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
            let mut player = sky_king_hinge(player);
            let before = player.packet().clone();
            player.choose_move(Move::Squash).expect("squash listed");
            let spines = player.state().sight.spines.value().cloned().expect("spines");
            let Action::Line(Gesture::Proposed { draft, .. }) = player.action().clone() else { panic!() };
            let spine = spines[index].0;
            let made = squash(&before, &draft.spec(), &FlapChoice::All, Direction::Valley, Some(spine))
                .expect("the engine squashes at each spine");
            let at = player.at_place(spines[index].1);
            for _ in 0..spines.len() {
                if spine_of(&player) == Some(spine) {
                    break;
                }
                player.click_at(at);
                assert_eq!(player.program().steps.len(), 12, "{:?} spine {index}: a press folded", player.device);
            }
            assert_eq!(spine_of(&player), Some(spine), "{:?}: presses on its dot reach spine {index}", player.device);
            // The next frame shows the preview of the spine selected.
            player.app.advance(0.0);
            assert!(!player.hint_line().join(" ").contains("yellow dots"), "{:?}", player.hint_line());
            player.push("fold-commit");
            player.settle();
            assert_eq!(player.program().steps[12..], made.steps, "{:?} spine {index}", player.device);
        }
    }
}

/// A sentence of a refused spine that says "marked" has its mark (D113):
/// a sheet folded in half with the free corner of both layers folded
/// over, whose tip the corner holds shut (the paper of `paper_fold`'s
/// test of it), on a desktop and a phone.
#[test]
fn the_paper_that_holds_a_tip_shut_is_marked() {
    for player in [Player::desktop(Origin::BlankSheet), Player::phone(Origin::BlankSheet)] {
        let (w, h) = (Paper::A4_80.size.width, Paper::A4_80.size.height);
        let through = |a: (f64, f64), b: (f64, f64)| {
            LineSpec::Through(PaperPoint(DVec2::new(a.0, a.1)), PaperPoint(DVec2::new(b.0, b.1)))
        };
        let in_half = fold(
            LineSpec::Free { point: DVec2::new(w / 2.0, 0.0), direction: Angle::from_degrees(270.0) },
            Direction::Valley,
        );
        let corner = fold(through((0.0, 0.27), (0.027, h)), Direction::Valley);
        let mut player = opened(player, Paper::A4_80, vec![in_half, corner]);
        // The line drawn as a plain fold, which folds, then made a reverse fold.
        let line = fold(through((0.0, 0.25), (w / 2.0, 0.15)), Direction::Valley);
        player.draw_the_line_of(&line).expect("the line of the tip draws");
        player.force_move(Move::Reverse(paper_fold::ReverseWay::Inside));
        player.sees_a_refusal("The marked flap holds the tip shut.");
        assert!(player.draws_a_problem(), "the flap is marked");
    }
}
