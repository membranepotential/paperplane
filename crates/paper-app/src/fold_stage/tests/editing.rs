//! The step list and the history: undo and redo, the walk through the
//! steps, and changes to an earlier step.

use egui::{Event, Key, Modifiers};
use paper_fold::{Direction, FoldError, FoldFailure, MirrorLine, Preset, Step};

use super::Player;
use super::folding::{H, HALF, W, aim_the_corner_fold, crease_the_centre, fold_the_corners};
use crate::fold_stage::gesture::Gesture;
use crate::fold_stage::{Action, FoldTool, Kind, Progress};
use crate::plane::Origin;

fn dart() -> Player {
    Player::desktop(Origin::Preset(Preset::ClassicDart))
}

fn enabled(player: &Player, name: &str) -> bool {
    player.app.control(name).unwrap_or_else(|| panic!("{name} shows")).enabled
}

/// A key goes down, or comes up. A key that goes down while it is down is
/// a repeat: egui counts the keys that are down itself.
fn key_event(key: Key, modifiers: Modifiers, pressed: bool) -> Event {
    Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
}

impl Player {
    /// A key with modifiers is pressed and let go.
    fn shortcut(&mut self, key: Key, modifiers: Modifiers) {
        self.send([key_event(key, modifiers, true)]);
        self.send([key_event(key, modifiers, false)]);
    }

    /// A key goes down and stays down for five repeats.
    fn hold(&mut self, key: Key, modifiers: Modifiers) {
        for _ in 0..6 {
            self.send([key_event(key, modifiers, true)]);
        }
    }
}

/// One press on undo takes both folds of a mirrored pair away, and one on
/// redo brings both back.
#[test]
fn undo_and_redo_take_a_mirrored_pair_as_one() {
    let mut player = Player::desktop(Origin::BlankSheet);
    assert!(!enabled(&player, "undo") && !enabled(&player, "redo"), "a blank sheet has nothing to undo");
    crease_the_centre(&mut player);
    fold_the_corners(&mut player);
    let folded = player.program().clone();
    assert_eq!(folded.steps.len(), 3);

    player.push("undo");
    assert_eq!(player.program().steps.len(), 1, "both corner folds are gone, the crease stays");
    assert!(enabled(&player, "redo"));
    player.push("redo");
    assert_eq!(*player.program(), folded);
    assert!(!enabled(&player, "redo"));

    player.push("undo");
    player.push("undo");
    assert!(player.program().steps.is_empty());
    assert!(!enabled(&player, "undo"));
    player.push("redo");
    player.push("redo");
    assert_eq!(*player.program(), folded);

    // A new fold after an undo ends the way forward.
    player.push("undo");
    fold_the_corners(&mut player);
    assert!(!enabled(&player, "redo"));
    assert_eq!(player.program().steps, folded.steps);
}

/// Ctrl+Z and Ctrl+Shift+Z do the same. A key that is held down repeats,
/// and a repeat undoes nothing more.
#[test]
fn the_keys_undo_once_per_press() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    fold_the_corners(&mut player);
    player.hold(Key::Z, Modifiers::COMMAND);
    assert_eq!(player.program().steps.len(), 1, "a held key undoes one edit, its repeats nothing more");
    player.send([key_event(Key::Z, Modifiers::COMMAND, false)]);
    player.shortcut(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
    assert_eq!(player.program().steps.len(), 3);
    player.shortcut(Key::Z, Modifiers::COMMAND);
    player.shortcut(Key::Y, Modifiers::COMMAND);
    assert_eq!(player.program().steps.len(), 3);
}

/// Undo takes back an edit of the player. A plane from the gallery has
/// none behind it: the button is off and the key does nothing.
#[test]
fn undo_on_a_plane_just_opened_does_nothing() {
    let mut player = dart();
    assert!(!enabled(&player, "undo") && !enabled(&player, "redo"));
    player.shortcut(Key::Z, Modifiers::COMMAND);
    assert_eq!(*player.program(), Preset::ClassicDart.program());
}

/// Undo and redo show the paper where the edit was: after the step that
/// came back, or where a step went. An edit of the shape leaves the view.
#[test]
fn undo_shows_the_paper_where_the_edit_was() {
    let mut player = dart();
    player.push("fold-step-3");
    player.push("step-delete");
    assert_eq!(player.program().steps.len(), 6);
    player.push("fold-step-1");
    assert_eq!(player.shown(), 1);
    player.push("undo");
    assert_eq!(player.program().steps, Preset::ClassicDart.program().steps);
    assert_eq!(player.shown(), 3, "the corner folds are back, and shown");
    player.push("redo");
    assert_eq!(player.shown(), 1, "where they went: after the step before them");
}

/// The arrow keys walk one row of the step list per press, the last row of
/// the dart being the pair of wing folds (request 159); a held key does not
/// run through the list.
#[test]
fn a_held_arrow_key_walks_one_step() {
    let mut player = dart();
    player.hold(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(player.state().progress, Progress::After(6));
    assert!(player.state().turning.is_some(), "the fold turns back");
    player.settle();
    assert_eq!(*player.action(), Action::default());
}

/// Request 159, for every plane of the gallery folded step by step: "Next"
/// shows one row of the step list per press, a mirrored pair as one, and
/// the walk back takes as many presses. Run with `--nocapture` to read the
/// presses each plane took before (one per step) and takes now.
#[test]
fn every_preset_walks_one_row_per_press() {
    for preset in Preset::ALL {
        let mut player = Player::desktop(Origin::Preset(preset));
        let state = &mut player.app.core_mut().app_mut().fold;
        state.plane_replaced();
        state.start_at_the_sheet();
        player.app.advance(0.0);
        let rows = player.state().list_rows(player.plane(), true);
        let folded = player.plane().folded_steps();
        let mut presses = 0;
        while player.shown() < folded {
            player.push("fold-next");
            player.settle();
            presses += 1;
            assert!(presses <= rows.len(), "{preset:?}: more presses than rows");
        }
        assert_eq!(presses, rows.len(), "{preset:?}: one press per row");
        let mut back = 0;
        while player.shown() > 0 {
            player.key(Key::ArrowLeft);
            player.settle();
            back += 1;
            assert!(back <= rows.len(), "{preset:?}: more presses back than rows");
        }
        assert_eq!(back, rows.len(), "{preset:?}: as many presses back");
        println!("{}: {folded} presses before, {presses} now", preset.name());
    }
}

/// A plane opened to be folded step by step starts at the unfolded sheet.
#[test]
fn a_walk_can_start_at_the_unfolded_sheet() {
    let mut player = dart();
    let state = &mut player.app.core_mut().app_mut().fold;
    state.plane_replaced();
    state.start_at_the_sheet();
    player.app.advance(0.0);
    assert_eq!(player.shown(), 0);
    assert_eq!(player.packet().facets().len(), 1, "the view shows the sheet");
    assert!(player.app.shows_text("Unfolded sheet, before step 1 of 5. A fold made here replaces the later steps."));
    player.push("fold-next");
    player.settle();
    assert_eq!(player.state().progress, Progress::After(1));
}

/// The row shown last can be folded the other way: both folds of a pair
/// turn together, and one undo turns them back.
#[test]
fn a_step_is_turned_from_valley_to_mountain_with_its_partner() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    fold_the_corners(&mut player);
    let directions = |player: &Player| -> Vec<Direction> {
        let folds = player.program().steps.iter().filter_map(|step| match step {
            Step::Fold { direction, .. } | Step::Tuck { direction, .. } => Some(*direction),
            Step::Crease(_) | Step::Reverse { .. } => None,
        });
        folds.collect()
    };
    assert_eq!(directions(&player), [Direction::Valley; 2]);
    assert!(player.app.shows_text("Make it a mountain fold"));
    player.push("step-turn");
    assert_eq!(directions(&player), [Direction::Mountain; 2]);
    assert!(player.plane().fold_failure().is_none(), "the corners fold behind the sheet as well");
    assert!(player.app.shows_text("Mountain folds, both sides"));
    player.push("undo");
    assert_eq!(directions(&player), [Direction::Valley; 2]);
}

/// Deleting a step folds the later steps again without it. The dart still
/// folds without its first corner folds, as another plane.
#[test]
fn deleting_an_earlier_step_folds_the_later_steps_again() {
    let mut player = dart();
    // After the first pair of corner folds.
    player.push("fold-step-3");
    assert_eq!(player.state().progress, Progress::After(3));
    player.push("step-delete");
    assert_eq!(player.program().steps.len(), 6, "both corner folds are gone");
    assert_eq!(player.program().steps[1..], Preset::ClassicDart.program().steps[3..]);
    assert!(player.plane().fold_failure().is_none(), "the later steps fold without them");
    assert_eq!(player.state().progress, Progress::Finished);
    player.push("undo");
    assert_eq!(*player.program(), Preset::ClassicDart.program());
}

/// Where a later step no longer folds, the list marks it with the reason,
/// the steps after it wait, and the paper shows the last step that works.
/// Without its slanted edges folded in, the dart has no edge for the
/// second wing to fold along.
#[test]
fn a_later_step_that_no_longer_folds_is_marked_with_the_reason() {
    let mut player = dart();
    player.push("fold-step-5");
    player.push("step-delete");
    assert_eq!(player.program().steps.len(), 6);
    assert!(
        matches!(player.plane().fold_failure(), Some(FoldFailure::Step { step: 5, error: FoldError::LineUndefined })),
        "{:?}",
        player.plane().fold_failure()
    );
    let texts = || player.app.texts().iter().map(|text| text.text.clone()).collect::<Vec<_>>();
    assert!(player.app.shows_text("Valley folds, both sides"), "the corner folds keep their row: {:?}", texts());
    assert!(player.app.shows_text("Mountain fold: cannot be folded"), "the row is marked: {:?}", texts());
    assert!(player.app.shows_text("The line of this step is not on the paper."), "under the row: {:?}", texts());
    let hint = "Step 5 cannot be folded. The line of this step is not on the paper.";
    assert!(player.app.shows_text(hint), "in the hint line, numbered as the list numbers it: {:?}", texts());
    assert_eq!(player.shown(), 5, "the paper shows the last fold that works");
    assert!(player.plane().flight_ready().is_err(), "and the plane cannot be thrown");

    // The step that fails can be taken out, or the delete undone.
    player.push("step-delete-failed");
    assert_eq!(player.program().steps.len(), 5);
    assert!(player.plane().fold_failure().is_none());
    player.push("undo");
    player.push("undo");
    assert_eq!(*player.program(), Preset::ClassicDart.program());
}

/// A fold made while an earlier step is shown replaces the later steps,
/// after the player has said yes.
#[test]
fn a_fold_at_an_earlier_step_asks_before_it_replaces_the_later_steps() {
    let mut player = dart();
    let dart = player.program().clone();
    player.push("fold-step-1");
    assert_eq!(player.state().progress, Progress::After(1));
    aim_the_corner_fold(&mut player);
    player.push("fold-commit");
    assert!(matches!(player.action(), Action::Confirming { keep: 1, .. }));
    assert_eq!(*player.program(), dart, "nothing is folded before the answer");
    assert!(player.app.shows_text("A fold here replaces the 7 steps that come after it. Undo brings them back."));

    player.push("fold-discard-cancel");
    assert_eq!(*player.program(), dart);
    assert!(matches!(player.action(), Action::Line(Gesture::Proposed { .. })), "the line still waits");

    player.push("fold-commit");
    player.push("fold-discard-confirm");
    player.settle();
    assert_eq!(player.program().steps.len(), 3, "the crease and the two corner folds");
    let preset = crate::plane::Plane::new(Origin::Preset(Preset::ClassicDart));
    let wanted = preset.flat_after(3).expect("lies flat");
    super::same_panels(player.plane().flat().expect("lies flat"), wanted, paper_geom::DVec3::ZERO, 1e-9)
        .expect("the dart after its corner folds");
    assert!(player.program().shape.hinges.is_empty());
    assert_eq!(player.state().progress, Progress::Finished);
    player.push("undo");
    assert_eq!(*player.program(), dart, "undo brings the later steps back");
}

/// A crease across the sheet becomes the mirror line, and folds are then
/// mirrored across it.
#[test]
fn a_crease_becomes_the_mirror_line() {
    let mut player = Player::desktop(Origin::BlankSheet);
    player.tool(FoldTool::TwoPoints);
    player.kind(Kind::Crease);
    player.click_at(player.at(0.0, H / 2.0));
    player.click_at(player.at(W, H / 2.0));
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps.len(), 1, "a line across the mirror line is its own mirror image");
    assert_eq!(player.program().mirror, MirrorLine::LongCentreLine);

    player.push("mirror-set");
    let MirrorLine::Through(from, to) = player.program().mirror else { panic!("the crease is the mirror line") };
    assert!((from.0.y - H / 2.0).abs() < 1e-9 && (to.0.y - H / 2.0).abs() < 1e-9, "{from:?} {to:?}");
    assert!(player.app.shows_text("Mirror line: a line you chose."));

    // The bottom edge onto the crease: the top edge folds with it.
    player.tool(FoldTool::EdgeToEdge);
    player.kind(Kind::Valley);
    player.drag(player.between((0.0, 0.0), (W, 0.0)), player.between((0.0, H / 2.0), (W, H / 2.0)));
    player.push("fold-commit");
    player.settle();
    assert_eq!(player.program().steps.len(), 3, "a fold and its image across the new mirror line");
    assert!(player.app.shows_text("Symmetric"));

    player.push("undo");
    player.push("undo");
    assert_eq!(player.program().mirror, MirrorLine::LongCentreLine, "the mirror line is undone like a fold");
    let _ = HALF;
}

/// A drag that the player does not end is no choice: the pointer leaves
/// the window, or the window loses the keyboard.
#[test]
fn a_drag_that_is_taken_away_chooses_no_line() {
    for lost in [Event::PointerGone, Event::WindowFocused(false)] {
        let mut player = Player::desktop(Origin::BlankSheet);
        player.tool(FoldTool::PointToPoint);
        let (corner, middle) = (player.at(0.0, H), player.at(HALF, H));
        player.down(corner);
        player.to(middle);
        assert!(matches!(player.action(), Action::Line(Gesture::Dragging { .. })));
        player.send([lost.clone()]);
        // The rest of a press that is still down belongs to nobody: it
        // folds nothing and does not turn the view.
        let rest = Action::Line(Gesture::Lost);
        assert!([Action::default(), rest].contains(player.action()), "{lost:?} ends the drag: {:?}", player.action());
        player.up(middle);
        assert_eq!(*player.action(), Action::default(), "letting go afterwards chooses nothing");
        assert!(!player.can_press("fold-commit"));
    }
}

/// Escape drops a line that waits, and Enter folds it.
#[test]
fn escape_drops_a_line_and_enter_folds_it() {
    let mut player = Player::desktop(Origin::BlankSheet);
    crease_the_centre(&mut player);
    aim_the_corner_fold(&mut player);
    assert!(player.can_press("fold-commit"));
    player.key(Key::Escape);
    assert_eq!(*player.action(), Action::default());
    assert_eq!(player.program().steps.len(), 1);
    aim_the_corner_fold(&mut player);
    player.key(Key::Enter);
    player.settle();
    assert_eq!(player.program().steps.len(), 3);
}
