//! A reverse fold or a squash whose place to open is gone after an edit
//! of an earlier step (D113): the fold of the tip that the step opened at
//! is no longer where it was, or the tip now opens at several. The step
//! list says so and offers to choose the place again: the step's line
//! waits again on the paper before it, with its move, and the spine dots
//! mark the places where the tip opens now. "Fold" puts the new steps in
//! place of the old ones; the later steps stay.

use paper_fold::{
    Direction, FoldError, FoldFailure, LineSpec, Packet, PaperPoint, ReverseWay, Step, WhyNoSpine, resolve_line,
};
use paper_geom::{DVec2, Line2};

use super::pick::{Anchor, Edge};
use super::propose::{Draft, Move, Pick, Replacing};
use super::steps::Entry;
use crate::plane::Plane;

/// What a step that opens a tip is, for the words of the step list. The
/// list shows the first step of a squash as an inside reverse fold of its
/// own (weakness row 129); its sentence names it as part of the squash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opener {
    Reverse,
    /// The inside reverse fold that opens the flap of a squash.
    Squash,
}

/// Points this close to a line lie on it, in metres.
const ON_THE_LINE: f64 = 1e-6;

/// What the step at `step` opens, if it opens a tip. `next` is the first
/// step after its row: a squash's first step is followed by the fold over
/// its hinge, and the squash drew its line freely from the corner where
/// the spine meets the hinge (`paper_fold::squash`).
pub fn opener(plane: &Plane, step: usize, next: usize) -> Option<Opener> {
    let steps = &plane.program().steps;
    let Step::Reverse { line, way, spine, .. } = steps.get(step)? else { return None };
    let packet = plane.packet_after(step);
    let squash = match (line, way, spine, steps.get(next)) {
        (LineSpec::Free { point, .. }, ReverseWay::Inside, Some(_), Some(Step::Fold { line: hinge, .. }))
            if packet.step_count() == step =>
        {
            resolve_line(packet, hinge).is_ok_and(|hinge| hinge.line.signed_distance(*point).abs() < ON_THE_LINE)
        }
        _ => false,
    };
    Some(if squash { Opener::Squash } else { Opener::Reverse })
}

/// The number of places where the tip of a step of `entry` opens now, if
/// the plane stops there because the place it opened at is gone: the tip
/// opens at no fold that the step names, or at several where it names none.
pub fn places_now(plane: &Plane, entry: &Entry) -> Option<usize> {
    match plane.fold_failure()? {
        FoldFailure::Step {
            step,
            error: FoldError::NoSpine { why: WhyNoSpine::NoFold | WhyNoSpine::Several, candidates, .. },
        } if entry.steps.contains(step) => Some(candidates.len()),
        _ => None,
    }
}

/// The line of a reverse fold or squash that waits again.
pub struct Again {
    pub draft: Draft,
    pub pick: Pick,
    /// The stored direction of the fold over the hinge, for a squash.
    pub hinge: Option<Direction>,
}

/// The line of the reverse fold, or the hinge of the squash, at the start
/// of `entry` as it waits again on the paper before it, to be folded in
/// place of the steps it made: those of `entry`, and for a squash also
/// those of the row of the fold over the hinge, `next`. `None` if the step
/// opens no tip or its line is not on the paper.
pub fn waiting_again(plane: &Plane, entry: &Entry, next: Option<&Entry>) -> Option<Again> {
    let step = entry.steps.start;
    let steps = &plane.program().steps;
    let Step::Reverse { line, way, .. } = steps.get(step)? else { return None };
    let packet = plane.packet_after(step);
    if packet.step_count() != step {
        return None;
    }
    // A squash is drawn on its hinge, the line of the fold after it.
    let (how, line, end, hinge) = match (opener(plane, step, entry.steps.end)?, next) {
        (Opener::Squash, Some(next)) => match steps.get(next.steps.start)? {
            Step::Fold { line, direction, .. } => (Move::Squash, line, next.steps.end, Some(*direction)),
            _ => return None,
        },
        _ => (Move::Reverse(*way), line, entry.steps.end, None),
    };
    let resolved = resolve_line(packet, line).ok()?.line;
    let draft = stored(packet, *line, resolved)?;
    let pick = Pick::replacing(how, Replacing { at: step, count: end - step });
    Some(Again { draft, pick, hinge })
}

/// The line `line` that a step stores, as a line that waits on `packet`,
/// where it runs along `resolved`: a draft whose [`Draft::spec`] is `line`
/// again, so that the step folded from it keeps its construction, and an
/// edit of an earlier step moves it as before (review R32). `None` if a
/// point it names is off the sheet.
fn stored(packet: &Packet, line: LineSpec, resolved: Line2) -> Option<Draft> {
    let anchor = |point: PaperPoint| Some(Anchor { point, on_packet: packet.locate(point)?, measure: None });
    let edge = |ends: (PaperPoint, PaperPoint)| {
        Some(Edge { ends, on_packet: (packet.locate(ends.0)?, packet.locate(ends.1)?) })
    };
    Some(match line {
        LineSpec::PointOnto { moving, target } => Draft::PointOnto { moving: anchor(moving)?, target: anchor(target)? },
        LineSpec::EdgeOnto { moving, target } => Draft::EdgeOnto { moving: edge(moving)?, target: edge(target)? },
        LineSpec::Through(from, to) => Draft::Through { from: anchor(from)?, to: anchor(to)? },
        LineSpec::Free { point, direction } => {
            Draft::Free { from: point, to: point + DVec2::from_angle(direction.radians()) * 0.05 }
        }
        LineSpec::Aligned { pair, lands } => Draft::Aligned { pair, line: resolved, lands },
    })
}
