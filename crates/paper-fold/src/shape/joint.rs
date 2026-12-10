//! Joints: each opened fold and each bend turns a set of facets about a
//! line of the flat packet (D9). Here is how a fold's crease is found on
//! the packet and how its flap turns, where a flap hangs on the paper that
//! stays, the height of its axis, and the rigid motion of the turn.

use std::collections::BTreeSet;

use glam::{DAffine3, DQuat};
use paper_geom::{ConvexPolygon, DVec2, Line2, Side};

use super::ShapeError;
use super::stack::Level;
use crate::joined::shared_edge;
use crate::overlap::Bounds;
use crate::{Facet, Location};

/// Something that turns a set of facets about a line of the flat packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum JointId {
    Hinge { step: usize },
    Bend { index: usize },
}

impl JointId {
    pub(super) fn collides(self, at: Location) -> ShapeError {
        match self {
            JointId::Hinge { step } => ShapeError::Collides { step, at },
            JointId::Bend { index } => ShapeError::BendCollides { bend: index, at },
        }
    }
}

/// How the flap of a joint turns about its line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Turn {
    /// On the flat packet.
    pub(super) line: Line2,
    /// True if the flap lies on the left of the line.
    pub(super) left: bool,
    /// True if the flap moves toward the viewer, `+z` in the packet frame.
    pub(super) rises: bool,
    /// In radians. Zero leaves the flap as it lies in the flat packet.
    pub(super) angle: f64,
}

#[derive(Debug, Clone)]
pub(super) struct Joint {
    pub(super) id: JointId,
    /// One flag per facet.
    pub(super) members: Vec<bool>,
    pub(super) turn: Turn,
}

/// Finds the crease of a fold step on the flat packet and how its flap opens.
///
/// The crease is every edge on the sheet where paper the step moved meets
/// paper it did not move. Later folds carry these edges along. The fold can
/// open as a hinge if all of them still lie on one line of the packet, with
/// the flap on one side of it and folded the same way, either on top of the
/// paper it hangs on or below it (decision D9).
pub(super) fn hinge_turn(facets: &[Facet], step: usize, angle: f64) -> Result<Turn, ShapeError> {
    let bounds: Vec<Bounds> = facets.iter().map(|facet| Bounds::of(&facet.outline)).collect();
    // Each crease edge as a segment on the packet, with its two facets.
    let mut crease: Vec<(usize, usize, DVec2, DVec2)> = Vec::new();
    for (flap, facet) in facets.iter().enumerate().filter(|(_, facet)| facet.moved_by.contains(&step)) {
        for (rest, other) in facets.iter().enumerate().filter(|(_, other)| !other.moved_by.contains(&step)) {
            if bounds[flap].touches(&bounds[rest])
                && let Some((a, b)) = shared_edge(&facet.outline, &other.outline)
            {
                crease.push((flap, rest, facet.placement.apply(a), facet.placement.apply(b)));
            }
        }
    }
    // The earliest later fold that moved a part of the paper at the crease
    // and not all of it.
    let at_crease = || crease.iter().flat_map(|&(flap, rest, ..)| [flap, rest]);
    let moved = |facet: usize, by: usize| facets[facet].moved_by.contains(&by);
    let later: BTreeSet<usize> =
        at_crease().flat_map(|facet| facets[facet].moved_by.iter().copied()).filter(|&by| by > step).collect();
    let by = later.into_iter().find(|&by| at_crease().any(|facet| moved(facet, by) != moved(crease[0].0, by)));
    let locked = ShapeError::Locked { step, by };
    // The longest edge gives the most exact line.
    let longest = crease.iter().max_by(|a, b| a.2.distance(a.3).total_cmp(&b.2.distance(b.3)));
    let line = longest.and_then(|&(_, _, a, b)| Line2::through(a, b)).ok_or(locked.clone())?;
    if crease.iter().any(|&(_, _, a, b)| line.side(a) != Side::On || line.side(b) != Side::On) {
        // A later fold crossed the crease and bent it.
        return Err(locked);
    }
    let side_of = |facet: usize| line.signed_distance(facets[facet].packet_outline().centroid()) > 0.0;
    let mut turn: Option<(bool, bool)> = None;
    for &(flap, rest, _, _) in &crease {
        let left = side_of(flap);
        if left != side_of(rest) {
            // The two facets lie side by side: the paper is flat here.
            return Err(ShapeError::LaidFlat { step });
        }
        let here = (left, flap > rest);
        if *turn.get_or_insert(here) != here {
            // A later fold folded the crease onto itself.
            return Err(locked);
        }
    }
    let (left, rises) = turn.ok_or(locked)?;
    Ok(Turn { line, left, rises, angle })
}

/// True if the set `inner` lies inside `outer` or shares nothing with it.
fn nested_or_apart(inner: &[bool], outer: &[bool]) -> bool {
    let pairs = || inner.iter().zip(outer).filter(|(i, _)| **i);
    pairs().all(|(_, o)| *o) || pairs().all(|(_, o)| !*o)
}

/// True if one set lies inside the other or they share nothing. Joints
/// whose sets relate like this can be applied one after the other, inner
/// first; any other overlap would tear the paper along a joint.
pub(super) fn nested_either_way(a: &[bool], b: &[bool]) -> bool {
    nested_or_apart(a, b) || nested_or_apart(b, a)
}

/// A place where the flap of a joint hangs on paper that does not turn with
/// it: two facets that meet on the sheet along the joint's line.
#[derive(Debug, Clone, Copy)]
pub(super) struct Root {
    /// The facet of the flap.
    pub(super) flap: usize,
    /// The facet of the staying paper.
    pub(super) rest: usize,
    /// Where the two facets meet, as positions along the joint's line.
    pub(super) from: f64,
    pub(super) to: f64,
}

pub(super) fn roots(facets: &[Facet], outlines: &[ConvexPolygon], members: &[bool], line: &Line2) -> Vec<Root> {
    let touching = |member: bool| {
        let on_line = move |i: &usize| members[*i] == member && edge_on(&outlines[*i], line).is_some();
        (0..facets.len()).filter(on_line).collect::<Vec<_>>()
    };
    let (flaps, rests) = (touching(true), touching(false));
    let mut roots = Vec::new();
    for &flap in &flaps {
        for &rest in &rests {
            let placement = &facets[flap].placement;
            let shared = shared_edge(&facets[flap].outline, &facets[rest].outline)
                .map(|(a, b)| (placement.apply(a), placement.apply(b)))
                .filter(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On);
            if let Some((a, b)) = shared {
                let (at_a, at_b) = (line.param(a), line.param(b));
                roots.push(Root { flap, rest, from: at_a.min(at_b), to: at_a.max(at_b) });
            }
        }
    }
    roots
}

/// The part of `line` that an edge of the polygon lies on, as a range of
/// positions along the line.
fn edge_on(outline: &ConvexPolygon, line: &Line2) -> Option<(f64, f64)> {
    let (a, b) = outline.edges().find(|&(a, b)| line.side(a) == Side::On && line.side(b) == Side::On)?;
    let (at_a, at_b) = (line.param(a), line.param(b));
    Some((at_a.min(at_b), at_a.max(at_b)))
}

/// The height of a joint's axis above the middle plane of the flat packet.
///
/// The axis lies on the face of the staying paper that the flap turns away
/// from or closes over: on its upper face for a flap that rises, on its
/// lower face for one that drops. Where the flap hangs on several facets at
/// different heights, the axis takes the outermost one, so the flap never
/// starts inside the paper it hangs on.
pub(super) fn axis_height(rises: bool, roots: &[Root], levels: &[Level], thickness: f64) -> f64 {
    let rests = roots.iter().map(|root| levels[root.rest]);
    if rises {
        rests.map(|level| level.top(thickness)).reduce(f64::max).unwrap_or(0.0)
    } else {
        rests.map(|level| level.bottom(thickness)).reduce(f64::min).unwrap_or(0.0)
    }
}

/// The rigid motion of a joint: a turn about its line at `height`.
pub(super) fn motion(turn: &Turn, height: f64) -> DAffine3 {
    // Turning about the line's direction moves points on its left toward +z.
    let sign = if turn.left == turn.rises { 1.0 } else { -1.0 };
    let axis = turn.line.dir().extend(0.0) * sign;
    let pivot = turn.line.point().extend(height);
    DAffine3::from_translation(pivot)
        * DAffine3::from_quat(DQuat::from_axis_angle(axis, turn.angle))
        * DAffine3::from_translation(-pivot)
}
