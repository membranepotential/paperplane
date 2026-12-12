//! What the session journal hears of the fold screen (D63, "Part 2"): the
//! moves of a line once per line, the move chosen, and a refusal with a
//! kept program that the engine refuses again, so that a reader can take a
//! refused line from a player's journal to the engine.

use paper_fold::FoldProgram;

use super::moves::{OUTSIDE, zip_dart_after};
use super::presets::zip_dart;
use super::{Device, Player};
use crate::headless::Headless;
use crate::journal::event::{Event, MoveName, Screen};
use crate::journal::feed::{OpeningPlane, Start};
use crate::journal::time::Wall;
use crate::journal::{About, Journal, MemoryLog, MemorySink, Mode, Opening, Recorder};

/// A player at a desktop window with the blank sheet, journaled.
fn journaled() -> (Player, MemoryLog) {
    let (sink, log) = MemorySink::new();
    let journal = Journal::new(sink, About::now(Mode::Events, "test".into(), Wall::UTC));
    let plane = OpeningPlane::Gallery { id: "blank_sheet".into() };
    let opening = Opening { start: Start::Plane { plane, step: Screen::Fold }, ..Opening::classic_dart() };
    let core = opening.core().expect("the blank sheet opens");
    let mut recorder = Recorder::new(journal);
    recorder.open(&opening, &core);
    (Player::with(Headless::recorded(core, recorder, 1280.0, 800.0), Device::Mouse), log)
}

#[test]
fn a_refused_move_is_journaled_with_a_program_the_engine_refuses_again() {
    let (player, log) = journaled();
    let mut player = zip_dart_after(player, 3);
    player.draw_the_line_of(&zip_dart().steps[3]).expect("the line draws");
    player.force_move(OUTSIDE);
    player.app.advance(0.5);
    let entries = log.entries();
    let events: Vec<&Event> = entries.iter().map(|entry| entry.event()).collect();

    let offered: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::LineOffered { at_step, after_row, steps, moves } => Some((*at_step, *after_row, steps, moves)),
            _ => None,
        })
        .collect();
    let [(at_step, after_row, steps, moves)] = offered[..] else { panic!("one line, offered once: {offered:#?}") };
    assert_eq!(at_step, 3);
    // Finding 2 of the review R10: the line follows the row the step list
    // shows, not a step of the program.
    let row = player.app.core().app().fold.row_of_step(2);
    assert_eq!(after_row, Some(row), "the row of the program's third step");
    assert_eq!(steps.len(), 2, "a fold and its mirror image");
    let outside = moves.iter().find(|answer| answer.how == MoveName::OutsideReverse).expect("every move is listed");
    assert_eq!(outside.grey.as_deref(), Some("This line makes only the inside one."));
    assert!(moves.iter().any(|answer| answer.how == MoveName::InsideReverse && answer.grey.is_none()));
    assert!(events.contains(&&Event::MoveChosen { how: MoveName::OutsideReverse }), "{events:#?}");

    let refused: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::FoldRefused { at_step, after_row, part, steps, reason, error, at, file } => {
                Some((at_step, after_row, part, steps, reason, error, at, file))
            }
            _ => None,
        })
        .collect();
    let [(at_step, after_row, part, steps, reason, error, at, file)] = refused[..] else {
        panic!("refused once: {refused:#?}")
    };
    assert_eq!(*at_step, 3);
    assert_eq!(*after_row, Some(row));
    assert!(part.is_some(), "what of the line was refused");
    assert!(reason.starts_with("The tip would pass through the marked paper."), "{reason}");
    assert!(error.contains("PassesThrough"), "{error}");
    assert!(at.is_some(), "the place the engine names");
    let file = file.as_ref().expect("the refused line is kept");
    let text = log.text(file).expect("the kept state is written");
    let program: FoldProgram = ron::from_str(&text).expect("the kept state reads as a fold program");
    assert_eq!(program.steps.len(), 3 + steps.len(), "the steps before the line, then the line's");
    let again = paper_fold::fold(&program).expect_err("the engine refuses the kept program again");
    assert!(format!("{again:?}").contains("PassesThrough"), "{again:?}");
}

/// A squash chosen from the list is journaled by its name, and its two
/// steps reach the program (D113).
#[test]
fn a_squash_is_journaled_by_its_name() {
    let (player, log) = journaled();
    let mut player = super::squash::boomerang_hinge(player);
    player.choose_move(crate::fold_stage::propose::Move::Squash).expect("the list offers the squash");
    player.push("fold-commit");
    player.app.advance(0.5);
    let entries = log.entries();
    let events: Vec<&Event> = entries.iter().map(|entry| entry.event()).collect();
    assert!(events.contains(&&Event::MoveChosen { how: MoveName::Squash }), "{events:#?}");
    assert_eq!(player.program().steps.len(), 3, "the fold in half and the two steps of the squash");
}
