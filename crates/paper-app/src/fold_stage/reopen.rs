//! A reverse fold or a squash whose place to open is gone after an edit
//! of an earlier step (D113): the fold of the tip that the step opened at
//! is no longer where it was, or the tip now opens at several. The step
//! list says so and offers to choose the place again: the step's line
//! waits again on the paper before it, with its move, and the spine dots
//! mark the places where the tip opens now. "Fold" puts the new steps in
//! place of the old ones; the later steps stay.

use paper_fold::{
    Direction, FoldError, FoldFailure, LineSpec, Packet, PaperPoint, ReverseWay, Step, WhyNoSpine, partner,
    resolve_line,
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

#[cfg(test)]
thread_local! {
    /// How often this thread called [`opener`], for the test that a frame
    /// without a change does not look for it again.
    pub static OPENERS_FOUND: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Points this close to a line lie on it, in metres.
const ON_THE_LINE: f64 = 1e-6;

/// Two directions are parallel if the sine of their angle is below this.
const PARALLEL: f64 = 1e-6;

/// What the step at `step` opens, if it opens a tip. It folds the step's
/// mirror image to find it, so the screen keeps it with the steps
/// (`Insight::stopper`).
pub fn opener(plane: &Plane, step: usize) -> Option<Opener> {
    #[cfg(test)]
    OPENERS_FOUND.set(OPENERS_FOUND.get() + 1);
    let Step::Reverse { .. } = plane.program().steps.get(step)? else { return None };
    Some(if squash_hinge(plane, step).is_some() { Opener::Squash } else { Opener::Reverse })
}

/// The position of the fold over the hinge, if the reverse fold at `step`
/// opens the flap of a squash: the squash drew its line freely from the
/// corner where the spine meets the hinge, halfway between the two
/// (`paper_fold::squash`), and the fold over the hinge comes next, or after
/// the reverse fold's mirror image where "Mirror" made one.
///
/// The program stores a squash as these two steps (weakness row 129), so
/// this is a recognition, not a record. It cannot tell a squash from an
/// inside reverse fold drawn freely by hand at a chosen spine that happens
/// to run so, from a point of the next fold's line, halfway between that
/// line and a fold of the paper (review R32). Nor does it know a squash
/// whose spine an earlier edit moved: no fold of the paper runs where the
/// spine ran, and the step is named a reverse fold.
fn squash_hinge(plane: &Plane, step: usize) -> Option<usize> {
    let steps = &plane.program().steps;
    let Step::Reverse { line: LineSpec::Free { point, direction }, way: ReverseWay::Inside, spine: Some(_), .. } =
        steps.get(step)?
    else {
        return None;
    };
    let packet = plane.packet_after(step);
    if packet.step_count() != step {
        return None;
    }
    let at = step + 1 + usize::from(mirror_image_follows(plane, step));
    let Step::Fold { line: hinge, .. } = steps.get(at)? else { return None };
    let hinge = resolve_line(packet, hinge).ok()?.line;
    let along = DVec2::from_angle(direction.radians());
    (hinge.signed_distance(*point).abs() < ON_THE_LINE && halfway(packet, *point, along, hinge.dir())).then_some(at)
}

/// True if the line from `corner` along `along` runs halfway between the
/// hinge, along `hinge`, and an edge or fold of `packet` through the
/// corner, as the line of a squash's reverse fold runs between the hinge
/// and the spine: that edge runs along the mirror image of the hinge
/// across the line.
fn halfway(packet: &Packet, corner: DVec2, along: DVec2, hinge: DVec2) -> bool {
    let spine = 2.0 * along.dot(hinge) * along - hinge;
    let through_the_corner = |(from, to): (DVec2, DVec2)| {
        let Some(edge) = (to - from).try_normalize() else { return false };
        let at = (corner - from).dot(edge).clamp(0.0, (to - from).length());
        edge.perp_dot(spine).abs() < PARALLEL && corner.distance(from + edge * at) < ON_THE_LINE
    };
    packet.facets().iter().any(|facet| facet.packet_outline().edges().any(through_the_corner))
}

/// True if the step after the reverse fold at `step` is its mirror image,
/// made with it while "Mirror" was on (D19). The program does not fold
/// past a step whose place is gone, so the step list has no pairs there;
/// the engine's partner of the step at a spine where its tip opens now, or
/// at its own, says it instead. The spine of the image is not compared: it
/// is the mirror image of the step's own, which may be gone.
fn mirror_image_follows(plane: &Plane, step: usize) -> bool {
    let program = plane.program();
    let (Some(Step::Reverse { line, way, flaps, spine }), Some(Step::Reverse { line: next, way: its_way, .. })) =
        (program.steps.get(step), program.steps.get(step + 1))
    else {
        return false;
    };
    let packet = plane.packet_after(step);
    if packet.step_count() != step || way != its_way {
        return false;
    }
    let now = match plane.fold_failure() {
        Some(FoldFailure::Step { step: failed, error: FoldError::NoSpine { candidates, .. } }) if *failed == step => {
            candidates.as_slice()
        }
        _ => &[],
    };
    spine.iter().chain(now).any(|&spine| {
        let at = Step::Reverse { line: *line, way: *way, flaps: flaps.clone(), spine: Some(spine) };
        partner(packet, &program.mirror, &at).is_ok_and(|image| image.line() == next)
    })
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

/// The line of the reverse fold at `step`, or the hinge of the squash it
/// opens, as it waits again on the paper before it, to be folded in place
/// of the steps it made: the reverse fold, and for a squash the fold over
/// the hinge. With `mirror` on, the line is folded with its mirror image,
/// so it takes the place of the mirror images that follow those steps too.
/// `None` if the step opens no tip or its line is not on the paper.
pub fn waiting_again(plane: &Plane, step: usize, mirror: bool) -> Option<Again> {
    let steps = &plane.program().steps;
    let Step::Reverse { line, way, .. } = steps.get(step)? else { return None };
    let packet = plane.packet_after(step);
    if packet.step_count() != step {
        return None;
    }
    let images = usize::from(mirror && mirror_image_follows(plane, step));
    // A squash is drawn on its hinge, the line of the fold after it.
    let (how, line, end, hinge) = match squash_hinge(plane, step) {
        Some(at) => match steps.get(at)? {
            Step::Fold { line, direction, .. } => (Move::Squash, line, at + 1 + images, Some(*direction)),
            _ => return None,
        },
        None => (Move::Reverse(*way), line, step + 1 + images, None),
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
