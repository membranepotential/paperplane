//! What the Fold step says in words: the hint line during a gesture and at
//! rest, why a line is refused, and why the plane does not fold.

use paper_fold::{FoldFailure, NoPartner, ViewFrom};

use crate::fold_stage::gesture::{Gesture, Grip};
use crate::fold_stage::hint::Said;
use crate::fold_stage::pick::{Anchor, Picks};
use crate::fold_stage::propose::{self, Draft, Kind, Move, Offered, Pick, Proposal, Refusal, Why};
use crate::fold_stage::reopen;
use crate::fold_stage::steps::entry_of;
use crate::fold_stage::{FoldState, text};
use crate::plane::{Plane, Source, Start};
use crate::ui::text as shell_text;
use crate::ui::widgets::Tone;

/// The step of the fold that keeps "Mirror" from finding the mirror image
/// of the line asked about, if that is why the line is refused.
pub(super) fn lone_fold(state: &mut FoldState, plane: &Plane, proposal: Option<&Proposal>) -> Option<usize> {
    let not_symmetric = |refusal: &Refusal| matches!(refusal.why, Why::NoPartner(NoPartner::PacketNotSymmetric { .. }));
    match proposal {
        Some(Err(refusal)) if not_symmetric(refusal) => state.sight.lone_fold(plane),
        _ => None,
    }
}

/// The text of a point at a measure along an edge, if `grip` is one.
fn measured(grip: Option<Grip>) -> Option<String> {
    match grip {
        Some(Grip::Point(Anchor { measure: Some(measure), .. })) => Some(text::measured(measure.length)),
        _ => None,
    }
}

/// Why the line shown is refused, and another move that works for it, if
/// one does: a tuck for a fold, the other way for a reverse fold. `how` is
/// the move of the line shown.
pub(super) fn reason(
    state: &FoldState,
    refusal: &Refusal,
    how: Move,
    moves: &[Offered],
    lone: Option<usize>,
) -> String {
    let why =
        text::refusal(&refusal.why, state.tool, how, refusal.instead.is_some(), lone, |step| state.row_of_step(step));
    let other = match how {
        Move::Fold => Some(Move::Tuck),
        Move::Reverse(way) => Some(Move::Reverse(propose::other_way(way))),
        Move::Tuck | Move::Squash => None,
    };
    let works = other.filter(|other| moves.iter().any(|(this, fits)| this == other && fits.is_ok()));
    match works {
        Some(works) => format!("{why} {}", text::instead(works, text::MOVES_BUTTON)),
        None => why,
    }
}

/// What the hint line says about the fold line in the player's hand: a
/// line that waits or is refused, a drag, a first point chosen. `None` at
/// rest. `reason` is why the line shown is refused, and `how` its move.
#[allow(clippy::too_many_arguments)]
pub(super) fn doing(
    state: &FoldState,
    picks: &Picks,
    gesture: Gesture<Pick>,
    aimed: Option<Grip>,
    proposal: Option<&Proposal>,
    reason: Option<&str>,
    how: Move,
    touch: bool,
) -> Option<Said> {
    let said = match (gesture, proposal) {
        (_, Some(Err(_))) => (reason.unwrap_or_default().to_owned(), Tone::Problem),
        (Gesture::Proposed { draft, .. }, Some(Ok(offer))) => {
            let waits = text::waiting(state.kind, how, offer.both_sides);
            // A crease from point to point runs between the two points, not
            // through them, and moves no paper a ghost could show (row 95).
            let through = matches!(draft, Draft::PointOnto { .. }) && state.kind == Kind::Crease;
            let after =
                [(!offer.hidden.is_empty()).then_some(text::DASHED_UNDER), through.then_some(text::THROUGH_INSTEAD)];
            let said = std::iter::once(waits).chain(after.into_iter().flatten()).collect::<Vec<_>>().join(" ");
            (said, Tone::Guide)
        }
        (Gesture::Dragging { grip: Grip::Spot(from), .. }, Some(Ok(_))) if matches!(aimed, Some(Grip::Spot(to)) if picks.is_square(from, to)) => {
            (text::LET_GO_SQUARE.to_owned(), Tone::Guide)
        }
        (Gesture::Dragging { .. }, Some(Ok(_))) => match measured(aimed) {
            Some(measured) => (format!("{measured} {}", text::LET_GO), Tone::Guide),
            None => (text::LET_GO.to_owned(), Tone::Guide),
        },
        (Gesture::Dragging { grip, .. }, None) => match measured(Some(grip)) {
            Some(measured) => (format!("{measured} {}", text::drag_on(state.tool)), Tone::Guide),
            None => (text::drag_on(state.tool).to_owned(), Tone::Guide),
        },
        (Gesture::Chosen(first), _) => match measured(Some(first)) {
            Some(measured) => (format!("{measured} {}", text::second(state.tool, touch)), Tone::Guide),
            None => (text::second(state.tool, touch), Tone::Guide),
        },
        _ => return None,
    };
    Some(said)
}

/// What the hint line says at rest, on a plane that folds: what the last
/// edit took from the shape, where the walk through the steps stands, or
/// what to do next.
pub(super) fn at_rest(state: &FoldState, plane: &Plane, aimed: Option<Grip>, shown: usize, touch: bool) -> Said {
    let total = plane.program().steps.len();
    let entries = &state.insight.entries;
    let last = shown.checked_sub(1).and_then(|step| entry_of(entries, step));
    let one_side = last.is_some_and(|at| entries[at].steps.end != shown);
    match state.dropped {
        // What the last edit took from the shape, until the next.
        Some(dropped) => (text::dropped(dropped), Tone::Guide),
        None if shown < total => (text::progress(last.map_or(0, |at| at + 1), entries.len(), one_side), Tone::Guide),
        None if state.side == ViewFrom::Below => (text::TURNED_OVER.to_owned(), Tone::Guide),
        None if total == 0 => (text::first_fold(state.tool, touch), Tone::Guide),
        None => match measured(aimed) {
            Some(measured) => (measured, Tone::Guide),
            None => (text::tool_hint(state.tool, touch), Tone::Guide),
        },
    }
}

/// Why the plane does not fold, in the words of the step list: a file that
/// cannot be read, a sheet that is no sheet, or a step that no longer
/// folds, named by its row, where a mirrored pair is one.
pub fn fold_problem(state: &FoldState, plane: &Plane) -> Option<String> {
    let unreadable = matches!(plane.source(), Source { start: Start::Unreadable { .. }, changed: false });
    match plane.fold_failure() {
        Some(FoldFailure::Step { step, error }) if !unreadable => {
            let entries = &state.insight.entries;
            let at = entry_of(entries, *step);
            let next = at.map_or(*step + 1, |at| entries[at].steps.end);
            let opener = reopen::opener(plane, *step, next);
            Some(text::cannot_fold(at.map_or(*step, |at| at) + 1, error, opener))
        }
        Some(_) => shell_text::plane_problem(plane, |step| state.row_of_step(step)),
        None => shell_text::plane_problem(plane, |step| state.row_of_step(step)).filter(|_| unreadable),
    }
}
