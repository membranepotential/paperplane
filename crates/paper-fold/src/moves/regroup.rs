//! Grouping a flat list of steps into moves, and back (D130, "Reading
//! versions 0 and 1"). A group is made only where the move derives exactly
//! the steps that are there, value for value, so grouping never changes
//! what a program folds. Nothing is recognised by geometry.

use super::{Move, MoveFailure, RefusedMove, Squash, Unit, fold_move, run};
use crate::{FlapChoice, LineSpec, MirrorLine, Packet, Paper, ReverseWay, Step, flaps, fold_step};

/// The moves of a flat list of steps: runs of steps grouped where the
/// grouped move derives exactly these steps, every other step a single
/// move. Steps from the first that is refused on stay single moves.
///
/// At each position it tries, in this order: a mirrored squash (four
/// steps), a squash (two), a mirrored step (two). A squash is read off an
/// inside reverse fold along a free line that names its spine, followed by
/// a fold: the hinge is the fold's line, the direction the fold's.
pub fn regrouped(paper: Paper, mirror: &MirrorLine, steps: &[Step]) -> Vec<Move> {
    let single = |step: &Step| Move::Single(Unit::Step(step.clone()));
    let Ok(mut packet) = Packet::unfolded(paper) else {
        return steps.iter().map(single).collect();
    };
    let mut moves = Vec::new();
    let mut at = 0;
    while at < steps.len() {
        let rest = &steps[at..];
        let grouped = candidates(&packet, rest).find_map(|mv| {
            let expected = rest.get(..mv.step_count())?;
            let made = fold_move(&packet, mirror, &mv).ok()?;
            made.steps().eq(expected).then_some((mv, made))
        });
        match grouped {
            Some((mv, made)) => {
                at += mv.step_count();
                packet = made.after().clone();
                moves.push(mv);
            }
            None => match fold_step(&packet, &rest[0]) {
                Ok(after) => {
                    packet = after;
                    moves.push(single(&rest[0]));
                    at += 1;
                }
                Err(_) => {
                    moves.extend(rest.iter().map(single));
                    break;
                }
            },
        }
    }
    moves
}

/// The groups that could start with the first of `steps`, most steps first.
/// Each is folded only when it is tried.
fn candidates<'a>(packet: &'a Packet, steps: &'a [Step]) -> impl Iterator<Item = Move> + 'a {
    let mirrored_squashes = match steps {
        [open, Step::Reverse { .. }, over, _, ..] if opens_a_squash(open) => squashes(packet, open, over),
        _ => Vec::new(),
    };
    let squashes = match steps {
        [open, over, ..] if opens_a_squash(open) => squashes(packet, open, over),
        _ => Vec::new(),
    };
    let pair = (steps.len() >= 2).then(|| Move::Mirrored(Unit::Step(steps[0].clone())));
    mirrored_squashes.into_iter().map(Move::Mirrored).chain(squashes.into_iter().map(Move::Single)).chain(pair)
}

/// True for a step that `squash` makes as the first of its two: an inside
/// reverse fold along a free line that names its spine.
fn opens_a_squash(step: &Step) -> bool {
    matches!(step, Step::Reverse { line: LineSpec::Free { .. }, way: ReverseWay::Inside, spine: Some(_), .. })
}

/// The squashes whose steps could be `open` and `over`: the hinge and the
/// direction of the fold over it, with all flaps and with each run of flaps
/// from the top, with the spine that the reverse fold names and without one.
fn squashes(packet: &Packet, open: &Step, over: &Step) -> Vec<Unit> {
    let Step::Fold { line: hinge, direction, .. } = over else {
        return Vec::new();
    };
    let count = flaps(packet, hinge).map_or(0, |flaps| flaps.len());
    let choices = std::iter::once(FlapChoice::All).chain((1..=count).map(|top| FlapChoice::Only((0..top).collect())));
    choices
        .flat_map(|flaps| {
            [open.spine(), None].map(|spine| Squash {
                hinge: *hinge,
                direction: *direction,
                flaps: flaps.clone(),
                spine,
            })
        })
        .map(Unit::Squash)
        .collect()
}

/// The same moves with the move at `at` replaced by its derived steps, each
/// as a single move. The derived steps of the list, and so its paper and
/// its step numbers, stay the same. Refused if a move up to `at` does not
/// fold, or if there is no move at `at`.
pub fn ungrouped(paper: Paper, mirror: &MirrorLine, moves: &[Move], at: usize) -> Result<Vec<Move>, MoveFailure> {
    let Some(mv) = moves.get(at) else {
        return Err(MoveFailure::NoSuchMove { at, count: moves.len() });
    };
    let before = run(paper, mirror, &moves[..at])?;
    if let Some(refused) = before.stopped() {
        return Err(refused.clone().into());
    }
    let made = fold_move(before.last(), mirror, mv).map_err(|error| RefusedMove { at, error })?;
    let singles = made.steps().map(|step| Move::Single(Unit::Step(step.clone())));
    Ok(moves[..at].iter().cloned().chain(singles).chain(moves[at + 1..].iter().cloned()).collect())
}
