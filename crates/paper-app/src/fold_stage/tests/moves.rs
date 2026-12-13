//! The moves of a fold line beyond a plain fold, the tuck and the reverse
//! fold (D56, D57), as a player meets them on the Zip Dart: chosen from the
//! list of the line, previewed, refused at their place, named in the step
//! list, edited there, and shaped.

use paper_fold::{Direction, FlapChoice, LineSpec, PaperPoint, ReverseWay, Step};
use paper_geom::DVec2;

use super::presets::zip_dart;
use super::{Device, Player};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::propose::Move;
use crate::fold_stage::{Action, text};
use crate::plane::Origin;
use crate::ui::pen::Pen;
use crate::ui::room::FOR_A_FINGER;
use crate::ui::theme;

fn through(from: (f64, f64), to: (f64, f64)) -> LineSpec {
    LineSpec::Through(PaperPoint(DVec2::new(from.0, from.1)), PaperPoint(DVec2::new(to.0, to.1)))
}

pub(super) const INSIDE: Move = Move::Reverse(ReverseWay::Inside);
pub(super) const OUTSIDE: Move = Move::Reverse(ReverseWay::Outside);

/// The Zip Dart folded as far as its first `steps` steps, in the Fold
/// step, with "Mirror" on.
pub(super) fn zip_dart_after(player: Player, steps: usize) -> Player {
    let mut player = player;
    let mut program = zip_dart();
    program.truncate_steps(steps);
    player.open(program);
    player.mirror(true);
    player
}

/// The Zip Dart with the line of its step `at` drawn and waiting, with
/// "Mirror" on.
pub(super) fn the_line_of_step(player: Player, at: usize) -> Player {
    let mut player = zip_dart_after(player, at);
    player.draw_the_line_of(&zip_dart().steps[at]).expect("the line draws");
    player
}

impl Player {
    /// The entry of the list of moves for `how`: whether it can be chosen,
    /// with the list open.
    fn offers(&mut self, how: Move) -> bool {
        if self.app.control("move-choice-0").is_none() {
            self.push("fold-move");
        }
        assert!(self.app.shows_text(text::MOVES_TITLE), "the list of moves is open");
        let index = Move::ALL.iter().position(|&this| this == how).expect("every move is listed");
        self.app.control(&format!("move-choice-{index}")).expect("every move has its entry").enabled
    }

    /// Makes the line that waits make `how`, as a line drawn with another
    /// move and then moved would: the list offers no move that is refused.
    pub(super) fn force_move(&mut self, how: Move) {
        let state = &mut self.app.core_mut().app_mut().fold;
        let Action::Line(Gesture::Proposed { pick, .. }) = &mut state.action else {
            panic!("a line waits: {:?}", state.action);
        };
        pick.how = how;
        // A card shows from its second frame on.
        self.app.advance(0.0);
        self.app.advance(0.0);
    }

    /// The pieces of line the view draws in pencil: guide lines, and the
    /// dashed outline of paper under paper.
    fn pencil_lines(&self) -> usize {
        let pencil = theme::scene_colour(Pen::PENCIL.colour());
        self.app.scene().expect("a frame ran").lines.iter().filter(|line| line.colour == pencil).count()
    }

    /// The moves of the steps of the program, from `from` on.
    fn moves_from(&self, from: usize) -> Vec<Option<Move>> {
        self.program().steps[from..].iter().map(Move::of).collect()
    }
}

/// The side edges tucked under the diamond, as the Zip Dart does: chosen
/// from the list, made as a pair, and then undone, redone, seen turned
/// over, turned and deleted in the step list. The edges meet the diamond
/// only along its lower edge, so no part of them lies under paper and the
/// preview draws nothing dashed.
#[test]
fn a_tuck_is_chosen_and_made_as_a_pair() {
    let mut player = the_line_of_step(Player::desktop(Origin::BlankSheet), 7);
    assert!(player.offers(Move::Tuck), "the edges go under the diamond");
    assert!(player.app.shows_text(text::move_note(Move::Tuck, crate::fold_stage::Kind::Valley)));
    player.choose_move(Move::Tuck).expect("the list offers a tuck");
    assert_eq!(player.hint_line(), ["Tucks on both sides. Not folded yet."]);
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.moves_from(7), [Some(Move::Tuck); 2], "a tuck and its mirror image");
    assert!(player.app.shows_text("Tucks, both sides"));

    player.push("undo");
    assert_eq!(player.program().steps.len(), 7);
    assert!(!player.app.shows_text("Tucks, both sides"));
    player.push("redo");
    player.settle();
    assert_eq!(player.moves_from(7), [Some(Move::Tuck); 2]);

    // Seen from behind, a tuck to the front goes behind.
    player.push("fold-turn-over");
    player.settle();
    assert!(player.app.shows_text("Mountain tucks, both sides"), "{:?}", player.app.texts());
    player.push("fold-turn-over");
    player.settle();

    assert!(player.app.shows_text("Make it a mountain tuck"));
    player.push("step-turn");
    player.settle();
    let directions: Vec<Direction> = player.program().steps[7..]
        .iter()
        .map(|step| match step {
            Step::Tuck { direction, .. } => *direction,
            other => panic!("still a tuck: {other:?}"),
        })
        .collect();
    assert_eq!(directions, [Direction::Mountain; 2]);
    assert!(player.plane().fold_failure().is_none(), "the edges tuck behind as well");
    assert!(player.app.shows_text("Mountain tucks, both sides"));
    player.push("undo");
    player.settle();

    player.push("step-delete");
    player.settle();
    assert_eq!(player.program().steps.len(), 7, "both tucks go");
}

/// The sides of the waterbomb base pushed in: an inside reverse fold and
/// its mirror image. The line makes no outside one, and the list says so;
/// the step list cannot turn the pair and says why.
#[test]
fn a_reverse_fold_is_made_as_a_pair_and_says_why_it_does_not_turn() {
    let mut player = the_line_of_step(Player::desktop(Origin::BlankSheet), 3);
    assert!(player.offers(INSIDE));
    assert!(!player.offers(OUTSIDE), "the angle of the line allows only the inside one");
    assert!(player.app.shows_text("This line makes only the inside one."));
    let plain = player.pencil_lines();
    player.choose_move(INSIDE).expect("the list offers an inside reverse fold");
    let hint = player.hint_line();
    let waits = format!("Inside reverse folds, both sides. Not folded yet. {}", text::DASHED_UNDER);
    assert_eq!(hint, [waits], "the tips go between the layers");
    assert!(player.pencil_lines() > plain, "the tips are outlined dashed");
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.moves_from(3), [Some(INSIDE); 2]);
    assert!(player.app.shows_text("Inside reverse folds, both sides"));
    assert!(player.app.shows_text(text::TURN_REFUSED), "the outside way does not fold");
    assert!(player.app.control("step-turn").is_none());

    // Inside and outside are the same seen from either side.
    player.push("fold-turn-over");
    player.settle();
    assert!(player.app.shows_text("Inside reverse folds, both sides"));
    player.push("fold-turn-over");
    player.settle();

    player.push("undo");
    assert_eq!(player.program().steps.len(), 3);
    player.push("redo");
    player.settle();
    assert_eq!(player.moves_from(3), [Some(INSIDE); 2]);
    player.push("step-delete");
    player.settle();
    assert_eq!(player.program().steps.len(), 3);
}

/// A reverse fold the wrong way for its line puts the tip through paper:
/// refused at the place the engine names, with the way that works.
#[test]
fn a_reverse_fold_the_wrong_way_is_refused_at_its_place() {
    for device in [Device::Mouse, Device::Finger] {
        let player = match device {
            Device::Mouse => Player::desktop(Origin::BlankSheet),
            Device::Finger => {
                Player::phone_of(Origin::BlankSheet, FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y)
            }
        };
        let mut player = zip_dart_after(player, 3);
        player.draw_the_line_of(&zip_dart().steps[3]).expect("the line draws");
        player.force_move(OUTSIDE);
        assert!(player.draws_a_problem(), "{device:?}: the place is marked");
        player.sees_a_refusal("The tip would pass through the marked paper.");
        let instead = text::instead(INSIDE, text::MOVES_BUTTON);
        assert!(
            player.app.texts().iter().any(|shown| shown.text.contains(&instead)),
            "{device:?}: the way that works is named: {:?}",
            player.hint_line()
        );
        assert_eq!(player.program().steps.len(), 3);
    }
}

/// Request 160: "Other folds" is never a dead end. On the Zip Dart before
/// its reverse fold, with no line drawn, the button is on and opens the list:
/// every move is greyed out with what it needs. A line across the folded
/// tip then makes the inside reverse fold available in the same list. For a
/// crease the list says to choose Valley or Mountain.
#[test]
fn other_folds_opens_without_a_line_and_says_what_each_needs() {
    let mut player = zip_dart_after(Player::desktop(Origin::BlankSheet), 3);
    assert!(player.can_press("fold-move"), "on while no line waits");
    player.push("fold-move");
    assert!(player.app.shows_text(text::MOVES_TITLE_NO_LINE), "the list opens");
    for (index, how) in Move::ALL.iter().enumerate() {
        let entry = player.app.control(&format!("move-choice-{index}")).expect("every move has its entry");
        assert!(!entry.enabled, "{how:?} waits for a line");
    }
    assert!(player.app.shows_text("Draw a line across a folded tip first."));
    player.key(egui::Key::Escape);
    assert!(player.app.control("move-choice-0").is_none(), "Escape closes it");

    player.draw_the_line_of(&zip_dart().steps[3]).expect("the line draws");
    assert!(player.offers(INSIDE), "a line across the folded tip makes it");
    assert!(player.app.shows_text(text::MOVES_TITLE));
    player.key(egui::Key::Escape);

    player.push("direction-crease");
    player.push("fold-move");
    assert!(player.app.shows_text("A crease moves no paper. Choose Valley or Mountain."));
}

/// Review R36 finding 3: "Other folds", opened by its button or by T and
/// closed again, leaves a line half made as it was: the first point of
/// "Point to point" and the first alignment of "Align".
#[test]
fn other_folds_leaves_a_half_made_line_as_it_was() {
    use crate::fold_stage::FoldTool;
    use crate::fold_stage::align::Aligning;
    for tool in [FoldTool::PointToPoint, FoldTool::Align] {
        let mut player = Player::desktop(Origin::BlankSheet);
        player.tool(tool);
        player.click_at(player.at(0.0, 0.0));
        let before = player.action().clone();
        let half = match &before {
            Action::Line(Gesture::Chosen(_)) => tool == FoldTool::PointToPoint,
            Action::Aligning(Aligning::Half { .. }) => tool == FoldTool::Align,
            _ => false,
        };
        assert!(half, "{tool:?}: half a line: {before:?}");
        player.push("fold-move");
        assert!(matches!(player.action(), Action::Choosing(_)), "the list opens");
        player.key(egui::Key::Escape);
        assert_eq!(player.action(), &before, "{tool:?}: closed by Escape");
        player.key(egui::Key::T);
        assert!(matches!(player.action(), Action::Choosing(_)), "T opens the list");
        player.push("fold-move");
        assert_eq!(player.action(), &before, "{tool:?}: closed by its button");
    }
}

/// The owner's case of request 160: the Classic Dart opened, no line
/// chosen. "Other folds" is on and its list says that the folds act on a
/// line and what each needs; with a line that allows none of them, each
/// says why it is not possible there (see the test below on the flat
/// sheet), never "choose a line first".
#[test]
fn other_folds_on_the_opened_dart_says_the_folds_act_on_a_line() {
    let mut player = Player::desktop(Origin::Preset(paper_fold::Preset::ClassicDart));
    assert!(player.can_press("fold-move"), "on while no line waits");
    player.push("fold-move");
    assert!(player.app.shows_text(text::MOVES_TITLE_NO_LINE));
    assert!(player.app.shows_text("Every fold line makes it: draw one on the paper."));
    assert!(player.app.shows_text("Draw a line across a folded tip first."));
}

/// On the flat sheet no paper lies above a flap and no flap is folded in
/// two: the list greys out the tuck and the reverse folds with the reason,
/// and a reverse fold that is asked for anyway is refused at its place.
#[test]
fn a_flat_sheet_has_nothing_to_tuck_under_and_nothing_to_reverse() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    player.draw_the_line_of(&zip_dart().steps[2]).expect("the line draws");
    assert!(player.offers(Move::Fold));
    assert!(!player.offers(Move::Tuck));
    assert!(player.app.shows_text("No layers lie above this flap here."));
    assert!(!player.offers(INSIDE) && !player.offers(OUTSIDE));
    assert!(player.app.shows_text("Needs a flap folded in two, the line across its fold."));
    player.push("fold-move");
    player.force_move(INSIDE);
    assert!(player.draws_a_problem(), "the place is marked");
    player.sees_a_refusal("A reverse fold needs a flap folded in two, with the line across its fold.");
}

/// A mountain tuck goes behind its paper: its words name the back, not the
/// layers above (review R8). On the flat sheet nothing lies behind the
/// paper, so the tuck is greyed out with that reason.
#[test]
fn a_mountain_tuck_speaks_of_the_paper_behind() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    let Step::Fold { line, flaps, .. } = zip_dart().steps[2].clone() else { panic!("step 3 is a plain fold") };
    player.draw_the_line_of(&Step::Fold { line, direction: Direction::Mountain, flaps }).expect("the line draws");
    assert!(!player.offers(Move::Tuck));
    assert!(player.app.shows_text("No layers lie behind the paper of this flap here."));
    assert!(!player.app.shows_text("No layers lie above this flap here."));
}

/// The Shape step: the reverse folds and the fold of their spine stay shut,
/// with the reason; the tucks open with their slider.
#[test]
fn reverse_folds_stay_shut_and_tucks_open_in_the_shape_step() {
    let mut player = zip_dart_after(Player::desktop(Origin::BlankSheet), 9);
    player.push("step-shape");
    player.settle();
    assert!(player.app.shows_text(
        "Step 4 of the Fold step is an inside reverse fold: its tip is caught between the layers, so it stays shut."
    ));
    assert!(player.app.shows_text("In the Fold step, the reverse fold of step 4 holds the fold of step 3 shut."));
    for step in 2..=4 {
        assert!(player.app.control(&format!("hinge-{step}")).is_none(), "no slider for step {step}");
    }
    player.slide("hinge-7", 150.0, 0.0..=180.0);
    let hinge = player.program().shape.hinges.iter().find(|hinge| hinge.step == 7).expect("the tuck opens");
    assert!((hinge.angle.degrees() - 150.0).abs() < 1.0, "{hinge:?}");
    assert!(player.state().refused.is_none(), "{:?}", player.state().refused);
}

/// A pocket: the left strip of the sheet folded over, and the right strip
/// tucked under it. The tucked strip ends under the folded one, short of
/// its crease, and the preview draws that part dashed.
#[test]
fn a_tuck_into_a_pocket_is_previewed_dashed() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.mirror(false);
    let mut program = player.program().clone();
    let left = through((0.06, 0.0), (0.06, 0.297));
    program.steps.push(Step::Fold { line: left, direction: Direction::Valley, flaps: FlapChoice::All });
    player.open(program);
    let right = through((0.14, 0.297), (0.14, 0.0));
    let tuck = Step::Tuck { line: right, direction: Direction::Valley, flaps: FlapChoice::All };
    player.draw_the_line_of(&tuck).expect("the line draws");
    let plain = player.pencil_lines();
    player.choose_move(Move::Tuck).expect("the list offers a tuck");
    let waits = format!("A tuck. Not folded yet. {}", text::DASHED_UNDER);
    assert_eq!(player.hint_line(), [waits]);
    assert!(player.pencil_lines() > plain, "the part under the folded strip is outlined dashed");
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.moves_from(1), [Some(Move::Tuck)]);
    assert!(player.app.shows_text("Tuck"));
}

/// Found by the random player (seed 158 of a hunt): on a phone held
/// sideways, 568 by 320 points, the list of moves is higher than the view,
/// and its first entry was cut by the top bar. The entries now scroll
/// under the title of the list.
#[test]
fn the_list_of_moves_fits_a_phone_on_its_side() {
    use crate::random_play::{
        Action as Played, Device as Hand, Drag, Gesture as Touch, Held, Middle, Place, Setup, Window, control, replay,
    };
    let setup =
        Setup { window: Window { size: [844.0, 390.0], scale: 2.0, touch: true }, plane: Some(Origin::BlankSheet) };
    let actions = [
        Played::Resize([600.0, 800.0]),
        Played::Point(control("fold-mirror", [0.5, 0.5]), Touch::Click(Hand::Finger)),
        Played::Point(control("tab-balance", [0.5, 0.5]), Touch::Click(Hand::Mouse)),
        Played::Rest,
        Played::Point(
            Place::Window([350.5063, 215.97699]),
            Touch::Drag(Drag {
                device: Hand::Finger,
                by: [-76.95, -102.1],
                frames: 2,
                held: Held::Nothing,
                middle: Middle::Time(0.3),
                cancelled: false,
            }),
        ),
        Played::Point(control("fold-move", [0.5, 0.5]), Touch::Click(Hand::Finger)),
        Played::Resize([844.0, 390.0]),
        Played::Point(
            Place::Window([91.0, 70.2]),
            Touch::Drag(Drag {
                device: Hand::Finger,
                by: [218.1, 23.200005],
                frames: 30,
                held: Held::Nothing,
                middle: Middle::Nothing,
                cancelled: false,
            }),
        ),
    ];
    let found = replay(setup, &actions, false);
    assert!(found.is_none(), "{found:?}");
}
