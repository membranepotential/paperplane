//! Pressed creases: where the flat packet is folded onto itself, two
//! facets joined on the sheet that lie on each other. A set of facets
//! wrapped inside such a crease cannot turn away from the rest (D9).

use paper_geom::{ConvexPolygon, DVec2, LENGTH_EPS, Line2, Side};

use super::ShapeError;
use super::joint::{Joint, JointId};
use crate::joined::{may_share_edge, shared_edge, sheet_bounds};
use crate::overlap::Bounds;
use crate::{Facet, Location, Mark, Packet};

/// A stretch of a pressed crease as a place on the packet as folded.
pub(super) fn crease_in_packet(packet: &Packet, facets: &[Facet], crease: &PressedCrease) -> Location {
    let to_paper = facets[crease.facets.0].placement.inverse();
    let (from, to) = (to_paper.apply(crease.line.at(crease.from)), to_paper.apply(crease.line.at(crease.to)));
    Location::of(packet, Mark::Segment(from, to))
}

/// The step that folded a pressed crease: the latest one that moved one of
/// its two facets and not the other.
pub(super) fn folded_by(facets: &[Facet], crease: &PressedCrease) -> Option<usize> {
    let (lower, upper) = (&facets[crease.facets.0].moved_by, &facets[crease.facets.1].moved_by);
    let only = |a: &[usize], b: &[usize]| a.iter().filter(|step| !b.contains(step)).max().copied();
    only(lower, upper).max(only(upper, lower))
}

/// A stretch of a crease on the flat packet where the paper is folded onto
/// itself: two facets that are joined on the sheet and lie on each other.
#[derive(Debug, Clone, Copy)]
pub(super) struct PressedCrease {
    /// The two facets, the lower one first.
    pub(super) facets: (usize, usize),
    pub(super) line: Line2,
    /// The stretch, as positions along `line`.
    pub(super) from: f64,
    pub(super) to: f64,
    /// True if the two facets lie on the left of `line`.
    pub(super) left: bool,
}

pub(super) fn pressed_creases(facets: &[Facet], outlines: &[ConvexPolygon]) -> Vec<PressedCrease> {
    let bounds: Vec<Bounds> = outlines.iter().map(Bounds::of).collect();
    let on_sheet = sheet_bounds(facets);
    let mut creases = Vec::new();
    for lower in 0..facets.len() {
        for upper in lower + 1..facets.len() {
            // The two parts of a facet that a bend cut are not folded.
            if !bounds[lower].touches(&bounds[upper])
                || facets[lower].moved_by == facets[upper].moved_by
                || !may_share_edge(&on_sheet[lower], &on_sheet[upper])
            {
                continue;
            }
            let placement = &facets[lower].placement;
            let Some((a, b)) = shared_edge(&facets[lower].outline, &facets[upper].outline) else { continue };
            let Some(line) = Line2::through(placement.apply(a), placement.apply(b)) else { continue };
            let left = |facet: usize| line.signed_distance(outlines[facet].centroid()) > 0.0;
            if left(lower) == left(upper) {
                let (at_a, at_b) = (line.param(placement.apply(a)), line.param(placement.apply(b)));
                let (from, to) = (at_a.min(at_b), at_a.max(at_b));
                creases.push(PressedCrease { facets: (lower, upper), line, from, to, left: left(lower) });
            }
        }
    }
    creases
}

/// The crease outside the set of `members` that a crease inside it is
/// folded into, if there is one: they lie on the same stretch of the packet, and
/// the two facets of one lie between the two facets of the other. The inner
/// paper cannot leave the outer fold, so the set cannot turn away from the
/// rest of the paper.
pub(super) fn wrapped_by<'a>(creases: &'a [PressedCrease], members: &[bool]) -> Option<&'a PressedCrease> {
    let all = |crease: &&PressedCrease, member: bool| {
        members[crease.facets.0] == member && members[crease.facets.1] == member
    };
    let inside = |outer: &PressedCrease, inner: &PressedCrease| {
        outer.facets.0 < inner.facets.0 && inner.facets.1 < outer.facets.1
    };
    creases.iter().filter(|crease| all(crease, true)).find_map(|own| {
        creases.iter().filter(|crease| all(crease, false)).find(|other| {
            let same_stretch = own.left
                == (own.line.signed_distance(other.line.at(other.from) + other_side(other)) > 0.0)
                && own.line.side(other.line.at(other.from)) == Side::On
                && own.line.side(other.line.at(other.to)) == Side::On
                && {
                    let (a, b) = (own.line.param(other.line.at(other.from)), own.line.param(other.line.at(other.to)));
                    a.max(b).min(own.to) - a.min(b).max(own.from) > LENGTH_EPS
                };
            same_stretch && (inside(own, other) || inside(other, own))
        })
    })
}

/// A step from the line of a pressed crease toward its two facets.
fn other_side(crease: &PressedCrease) -> DVec2 {
    crease.line.left_normal() * if crease.left { 1.0 } else { -1.0 }
}

/// Refuses a joint whose facets are wrapped inside a pressed crease that
/// the joint does not turn: a fold is locked by the fold around it, a bend
/// would collide with it.
pub(super) fn refuse_wrapped(
    packet: &Packet,
    facets: &[Facet],
    outlines: &[ConvexPolygon],
    joints: &[Joint],
) -> Result<(), ShapeError> {
    if joints.is_empty() {
        return Ok(());
    }
    let pressed = pressed_creases(facets, outlines);
    let wrapped = joints.iter().find_map(|joint| Some((joint, wrapped_by(&pressed, &joint.members)?)));
    match wrapped {
        Some((joint, outer)) => Err(match joint.id {
            JointId::Hinge { step } => ShapeError::Locked { step, by: folded_by(facets, outer) },
            JointId::Bend { index } => {
                ShapeError::BendCollides { bend: index, at: crease_in_packet(packet, facets, outer) }
            }
        }),
        None => Ok(()),
    }
}
