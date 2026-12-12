//! What the Fold step notes in the session journal about the line that
//! waits.

use super::wording::{lone_fold, reason};
use crate::fold_stage::FoldState;
use crate::fold_stage::propose::{Move, Offered, Proposal, Why};
use crate::fold_stage::sight::Asked;
use crate::fold_stage::text;
use crate::plane::Plane;

/// Notes for the journal what the line that waits comes to: the moves of
/// the list once per line, the move the player chose, and a refusal with
/// the steps the engine was asked for (see `journal::note`). A line that
/// changes under a held pointer, such as by the measure card, is noted
/// when the pointer lets go.
#[allow(clippy::too_many_arguments)]
pub(super) fn note_line(
    ctx: &egui::Context,
    state: &mut FoldState,
    plane: &Plane,
    asked: Option<Asked>,
    proposal: Option<&Proposal>,
    moves: &[Offered],
    shown: usize,
) {
    use crate::journal::event::{MoveAnswer, RefusedPart};
    use crate::journal::{Noted, Refused, note};
    let Some(asked) = asked else {
        state.journaled = None;
        return;
    };
    if state.journaled == Some(asked) || ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let before = state.journaled.replace(asked);
    let new_line = before
        .is_none_or(|before| (before.draft, before.kind, before.mirror) != (asked.draft, asked.kind, asked.mirror));
    if new_line {
        let steps = match proposal {
            Some(Ok(offer)) => offer.steps.clone(),
            _ => Vec::new(),
        };
        let moves = moves
            .iter()
            .map(|(how, offered)| MoveAnswer {
                how: move_name(*how),
                grey: offered.as_ref().err().map(|not| text::not_here(not, *how, asked.kind).to_owned()),
                error: offered.as_ref().err().map(|not| format!("{not:?}")),
            })
            .collect();
        note::note(ctx, Noted::LineOffered { at_step: shown, steps, moves });
    } else if before.is_some_and(|before| before.pick.how != asked.pick.how) {
        note::note(ctx, Noted::MoveChosen { how: move_name(asked.pick.how) });
    }
    if let Some(Err(refusal)) = proposal {
        let lone = lone_fold(state, plane, proposal).map(|step| state.row_of_step(step));
        let reason = reason(state, refusal, asked.pick.how, moves, lone);
        let at = refusal.at.map(|mark| match mark {
            paper_fold::Mark::Point(at) => [at.x, at.y],
            paper_fold::Mark::Segment(from, to) => [(from.x + to.x) / 2.0, (from.y + to.y) / 2.0],
        });
        let part = match refusal.why {
            Why::Fold(_) => RefusedPart::Fold,
            Why::Partner(_) => RefusedPart::MirrorImage,
            Why::NoPartner(_) => RefusedPart::NoMirrorImage,
            Why::JoinedFlaps => RefusedPart::Fold,
        };
        let (steps, error) = (refusal.asked.clone(), format!("{:?}", refusal.why));
        let refused = Refused { at_step: shown, part, steps, reason, error, at };
        note::note(ctx, Noted::FoldRefused(refused));
    }
}

/// A move as the journal names it.
fn move_name(how: Move) -> crate::journal::event::MoveName {
    use crate::journal::event::MoveName;
    match how {
        Move::Fold => MoveName::Fold,
        Move::Tuck => MoveName::Tuck,
        Move::Reverse(paper_fold::ReverseWay::Inside) => MoveName::InsideReverse,
        Move::Reverse(paper_fold::ReverseWay::Outside) => MoveName::OutsideReverse,
        Move::Squash => MoveName::Squash,
    }
}
