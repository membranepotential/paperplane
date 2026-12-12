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
/// it, hinge at 162.55 mm), as the plane file the "Try it" list opens: its
/// nose opens at three folds.
const SKY_KING: &str = include_str!("../../../tests/programs/sky-king-nose.paperplane");

/// The program of [`SKY_KING`], read as "Open a file" reads it.
pub(super) fn sky_king() -> FoldProgram {
    crate::storage::format::PlaneFile::read(SKY_KING, "sky-king-nose.paperplane").expect("the file opens").program
}

/// Where the hinge of the Sky King's squash runs on the packet: along its
/// last crease, at this distance from the tail.
pub(super) const SKY_KING_HINGE: f64 = 0.16255;

/// The Sky King of [`SKY_KING`] open, its hinge drawn and waiting.
pub(super) fn sky_king_hinge(player: Player) -> Player {
    let program = sky_king();
    let mut player = opened(player, program.paper, program.steps);
    let hinge = LineSpec::Free { point: DVec2::new(SKY_KING_HINGE, 0.0), direction: Angle::from_degrees(90.0) };
    player.draw_the_line_of(&fold(hinge, Direction::Valley)).expect("the hinge draws");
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

/// A squash whose spine is gone after an edit says what happened, names
/// its first step as part of a squash, and opens again at a place chosen
/// on the paper: "Choose the place again" puts its line back on the paper
/// before it, with the spines marked, and the squash folded there takes the
/// place of the old one. The step after it stays.
#[test]
fn a_squash_whose_spine_is_gone_opens_again_at_a_place_chosen() {
    let mut player = sky_king_hinge(Player::desktop(Origin::BlankSheet));
    let before = player.packet().clone();
    player.choose_move(Move::Squash).expect("squash listed");
    let spines = player.state().sight.spines.value().cloned().expect("spines");
    let Action::Line(Gesture::Proposed { draft, .. }) = player.action().clone() else { panic!() };
    let made = squash(&before, &draft.spec(), &FlapChoice::All, Direction::Valley, Some(spines[0].0)).expect("squash");
    // The stored spine off every fold, as an edit of an earlier step that
    // moved the fold it named leaves it; then one more step.
    let mut steps = sky_king().steps;
    let Step::Reverse { line, way, flaps, .. } = made.steps[0].clone() else { panic!("{:?}", made.steps[0]) };
    steps.push(Step::Reverse { line, way, flaps, spine: Some(mm(1.0, 1.0)) });
    steps.push(made.steps[1].clone());
    let last = fold(free_mm(0.0, 20.0, 0.0), Direction::Valley);
    steps.push(last.clone());
    let mut player = opened(Player::desktop(Origin::BlankSheet), sky_king().paper, steps);
    let said = "This step opens the flap of a squash, at a fold that is no longer where it was: an earlier step \
                changed. Choose the place again, or delete the step.";
    assert!(player.hint_line().join(" ").contains(said), "{:?}", player.hint_line());
    assert!(player.app.shows_text(said), "the step list says it too");
    player.push("step-choose-place");
    let shown = player.state().sight.spines.value().cloned().expect("the spines are marked");
    assert_eq!(shown.len(), 3, "the nose opens at three folds");
    let near = |a: DVec2, b: DVec2| a.distance(b) < 1e-9;
    assert!(spines.iter().all(|then| shown.iter().any(|now| near(now.0.0, then.0.0))), "the same three places");
    let Action::Line(Gesture::Proposed { draft, .. }) = player.action().clone() else { panic!() };
    let again = squash(&before, &draft.spec(), &FlapChoice::All, Direction::Valley, Some(shown[0].0)).expect("squash");
    player.key(Key::ArrowRight);
    assert_eq!(spine_of(&player), Some(shown[0].0));
    player.push("fold-commit");
    player.settle();
    let steps = &player.program().steps;
    assert_eq!(steps.len(), 15, "the squash takes the place of the old one: {:?}", player.hint_line());
    assert_eq!(steps[12..14], again.steps, "the squash at the spine chosen");
    assert!(near(steps[12].spine().expect("a spine").0, made.steps[0].spine().expect("a spine").0));
    assert_eq!(steps[14], last, "the step after it stays");
}

/// Review R32: a plain reverse fold whose place is gone says so in the
/// words of a reverse fold, offers "Choose the place again", and its line
/// waits again as the step stores it; "Fold" puts the new step in place of
/// the old one, and the step after it stays. A4 folded in half, and the
/// tip at the top of its keel reversed inside along a line built through
/// two points of the paper, at a spine that names no fold (the numbers of
/// `paper_fold`'s test of such a name).
#[test]
fn a_reverse_fold_whose_spine_is_gone_opens_again_at_a_place_chosen() {
    let in_half = fold(free_mm(105.0, 0.0, 270.0), Direction::Valley);
    let line = LineSpec::Through(mm(55.0, 250.0), mm(105.0, 200.0));
    let way = paper_fold::ReverseWay::Inside;
    let stale = Step::Reverse { line, way, flaps: FlapChoice::All, spine: Some(mm(50.0, 290.0)) };
    let last = fold(free_mm(0.0, 20.0, 0.0), Direction::Valley);
    let mut player = opened(Player::desktop(Origin::BlankSheet), Paper::A4_80, vec![in_half, stale, last.clone()]);
    let said = "This reverse fold opened its tip at a fold that is no longer where it was: an earlier step changed. \
                Choose the place again, or delete the step.";
    assert!(player.hint_line().join(" ").contains(said), "{:?}", player.hint_line());
    assert!(player.app.shows_text(said), "the step list says it too");
    player.push("step-choose-place");
    let Action::Line(Gesture::Proposed { draft, pick }) = player.action().clone() else { panic!() };
    assert_eq!(draft.spec(), line, "the line waits as the step stores it");
    assert_eq!(pick.how, Move::Reverse(paper_fold::ReverseWay::Inside));
    player.push("fold-commit");
    player.settle();
    let steps = &player.program().steps;
    assert_eq!(steps.len(), 3, "the reverse fold takes the place of the old one: {:?}", player.hint_line());
    assert!(matches!(&steps[1], Step::Reverse { line: kept, .. } if *kept == line), "{:?}", steps[1]);
    assert_eq!(steps[2], last, "the step after it stays");
    assert!(player.plane().fold_failure().is_none(), "{:?}", player.plane().fold_failure());
}

/// Review R32: what a stale reverse fold opens is found by folding its
/// mirror image. The screen finds it once for the steps, as it finds their
/// pairs: frames without a change, which still show the stale step's text,
/// do not look for it again.
#[test]
fn a_frame_without_a_change_does_not_look_again_at_what_a_stale_step_opens() {
    use crate::fold_stage::reopen::OPENERS_FOUND;
    let in_half = fold(free_mm(105.0, 0.0, 270.0), Direction::Valley);
    let line = LineSpec::Through(mm(55.0, 250.0), mm(105.0, 200.0));
    let way = paper_fold::ReverseWay::Inside;
    let stale = Step::Reverse { line, way, flaps: FlapChoice::All, spine: Some(mm(50.0, 290.0)) };
    let mut player = opened(Player::desktop(Origin::BlankSheet), Paper::A4_80, vec![in_half, stale]);
    let said = "This reverse fold opened its tip at a fold that is no longer where it was: an earlier step changed. \
                Choose the place again, or delete the step.";
    assert!(player.app.shows_text(said), "the step list names the reverse fold");
    let before = OPENERS_FOUND.get();
    player.settle();
    assert!(player.app.shows_text(said), "and still does");
    assert_eq!(OPENERS_FOUND.get(), before, "frames without a change look again");
}

/// Review R32: a reverse fold whose tip opens nowhere after an edit says
/// to undo the change or delete the step, and offers no place to choose
/// (the paper of `paper_fold`'s test of two flaps that no fold joins).
#[test]
fn a_reverse_fold_whose_tip_opens_nowhere_says_to_undo_or_delete() {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let first = |line: LineSpec| Step::Fold { line, direction: Direction::Mountain, flaps: FlapChoice::Only(vec![0]) };
    let onto = |moving: PaperPoint, target: PaperPoint| LineSpec::PointOnto { moving, target };
    let steps = vec![
        first(LineSpec::Through(at(0.105, 0.297), at(0.0, 0.1485))),
        first(onto(at(0.0, 0.22275), at(0.0525, 0.297))),
        fold(onto(at(0.0, 0.278435606060606), at(0.21, 0.06497537878787871)), Direction::Mountain),
        Step::Reverse {
            line: LineSpec::Through(at(0.1575, 0.297), at(0.0, 0.28771780303030303)),
            way: paper_fold::ReverseWay::Outside,
            flaps: FlapChoice::All,
            spine: None,
        },
    ];
    let player = opened(Player::desktop(Origin::BlankSheet), Paper::A4_80, steps);
    let said = "This reverse fold opened its tip at a fold that is no longer where it was: an earlier step changed. \
                Undo that change, or delete the step.";
    assert!(player.hint_line().join(" ").contains(said), "{:?}", player.hint_line());
    assert!(player.app.shows_text(said), "the step list says it too");
    assert!(player.app.control("step-choose-place").is_none(), "no place to choose");
    assert!(player.app.control("step-delete-failed").is_some(), "the step can be deleted");
}

/// Review R32: an inside reverse fold drawn freely from a point of the
/// next fold's line, at a chosen spine, is no squash where it does not run
/// halfway between that line and a fold of the paper. The Sky King's
/// squash with the line of its reverse fold turned by 15 degrees about the
/// corner, its spine off every fold: the step list names a reverse fold.
#[test]
fn a_reverse_fold_from_the_next_line_that_is_not_halfway_is_no_squash() {
    let mut player = sky_king_hinge(Player::desktop(Origin::BlankSheet));
    let before = player.packet().clone();
    player.choose_move(Move::Squash).expect("squash listed");
    let spines = player.state().sight.spines.value().cloned().expect("spines");
    let Action::Line(Gesture::Proposed { draft, .. }) = player.action().clone() else { panic!() };
    let made = squash(&before, &draft.spec(), &FlapChoice::All, Direction::Valley, Some(spines[0].0)).expect("squash");
    let Step::Reverse { line: LineSpec::Free { point, direction }, way, flaps, .. } = made.steps[0].clone() else {
        panic!("{:?}", made.steps[0])
    };
    let turned = LineSpec::Free { point, direction: Angle::from_degrees(direction.degrees() + 15.0) };
    let mut steps = sky_king().steps;
    steps.push(Step::Reverse { line: turned, way, flaps, spine: Some(mm(1.0, 1.0)) });
    steps.push(made.steps[1].clone());
    let player = opened(Player::desktop(Origin::BlankSheet), sky_king().paper, steps);
    let said = player.hint_line().join(" ");
    assert!(said.contains("This reverse fold opened its tip at a fold that is no longer where it was"), "{said}");
}

/// The squash of the Sky King on a hinge built through two points of the
/// paper, not drawn freely, folded at `spine`, with its stored spine then
/// off every fold, as an edit of an earlier step leaves it; and the plane
/// opened with it and one more step. Returns the hinge.
fn sky_king_with_a_stale_constructed_squash(spine: PaperPoint) -> (Player, LineSpec) {
    let before = paper_fold::fold(&sky_king()).expect("the Sky King folds");
    // Two points of the top layer on the line of the hinge, the paper on
    // the left of the way from the first to the second moving, as on the
    // free hinge drawn upwards.
    let paper_at = |y: f64| {
        let layers = before.layers_at(DVec2::new(SKY_KING_HINGE, y), paper_fold::ViewFrom::Above);
        layers.first().expect("paper there").point
    };
    let hinge = LineSpec::Through(paper_at(0.11), paper_at(0.125));
    let made = squash(&before, &hinge, &FlapChoice::All, Direction::Valley, Some(spine)).expect("squash");
    assert_eq!(made.steps[1].line(), &hinge, "the squash keeps the hinge as built");
    let mut steps = sky_king().steps;
    let Step::Reverse { line, way, flaps, .. } = made.steps[0].clone() else { panic!("{:?}", made.steps[0]) };
    steps.push(Step::Reverse { line, way, flaps, spine: Some(mm(1.0, 1.0)) });
    steps.push(made.steps[1].clone());
    steps.push(fold(free_mm(0.0, 20.0, 0.0), Direction::Valley));
    let player = opened(Player::desktop(Origin::BlankSheet), sky_king().paper, steps);
    (player, hinge)
}

/// Review R32: "Choose the place again" keeps the construction of the
/// stored hinge, and changes only the place where the squash opens. An edit
/// of an earlier step afterwards treats the hinge as any built line: the
/// program is the one that the same edit makes of the squash never chosen
/// again.
#[test]
fn a_squash_chosen_again_keeps_its_built_hinge() {
    let mut player = sky_king_hinge(Player::desktop(Origin::BlankSheet));
    player.choose_move(Move::Squash).expect("squash listed");
    let spines = player.state().sight.spines.value().cloned().expect("spines");
    let (mut player, hinge) = sky_king_with_a_stale_constructed_squash(spines[0].0);
    player.push("step-choose-place");
    let Action::Line(Gesture::Proposed { draft, .. }) = player.action().clone() else { panic!() };
    assert_eq!(draft.spec(), hinge, "the hinge waits as it is built");
    let shown = player.state().sight.spines.value().cloned().expect("the spines are marked");
    let before = paper_fold::fold(&sky_king()).expect("the Sky King folds");
    let made = squash(&before, &hinge, &FlapChoice::All, Direction::Valley, Some(shown[0].0)).expect("squash").steps;
    player.key(Key::ArrowRight);
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps[12..14], made, "the squash on the built hinge, at the spine chosen");
    assert_eq!(player.program().steps[13].line(), &hinge);
    // The crease of step 11, an earlier step, deleted.
    player.push("fold-step-11");
    player.push("step-delete");
    let mut expected = player.program().clone();
    expected.steps = sky_king().steps;
    expected.steps.remove(10);
    expected.steps.extend(made);
    expected.steps.push(fold(free_mm(0.0, 20.0, 0.0), Direction::Valley));
    assert_eq!(*player.program(), expected, "the edit leaves the built hinge as it is");
}

/// Review R32, not checked there: with "Mirror" on, the boomerang's
/// squash is made with its mirror image, four steps. With the spines of
/// both reverse folds then off every fold, as an edit of an earlier step
/// leaves them, "Choose the place again" puts the four steps in place of
/// the old ones, as the squash made anew with Mirror on makes them, and
/// the step after them stays.
#[test]
fn a_mirrored_squash_whose_spine_is_gone_is_chosen_again_with_its_mirror_image() {
    let mut player = boomerang_hinge(Player::desktop(Origin::BlankSheet));
    player.mirror(true);
    player.choose_move(Move::Squash).expect("squash listed");
    player.push("fold-commit");
    player.settle();
    let made = player.program().steps.clone();
    assert_eq!(made.len(), 5, "the fold in half, and the squash with its mirror image: {:?}", player.hint_line());
    let stale = |step: &Step, x: f64| match step.clone() {
        Step::Reverse { line, way, flaps, .. } => Step::Reverse { line, way, flaps, spine: Some(mm(x, 1.0)) },
        other => panic!("{other:?}"),
    };
    let width = made_paper(&player).size.width * 1000.0;
    let last = fold(free_mm(0.0, 20.0, 0.0), Direction::Valley);
    let mut steps = made.clone();
    steps[1] = stale(&made[1], 1.0);
    steps[2] = stale(&made[2], width - 1.0);
    steps.push(last.clone());
    let paper = made_paper(&player);
    let mut player = opened(Player::desktop(Origin::BlankSheet), paper, steps);
    player.mirror(true);
    let said = "This step opens the flap of a squash, at a fold that is no longer where it was: an earlier step \
                changed. Choose the place again, or delete the step.";
    assert!(player.hint_line().join(" ").contains(said), "{:?}", player.hint_line());
    player.push("step-choose-place");
    player.push("fold-commit");
    player.settle();
    let steps = &player.program().steps;
    assert_eq!(steps[..5], made[..], "the squash and its mirror image, as made anew: {:?}", player.hint_line());
    assert_eq!(steps[5..], [last], "the step after them stays");
}

/// The paper of the program open.
fn made_paper(player: &Player) -> Paper {
    player.program().paper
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
