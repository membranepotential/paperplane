//! The hinges a shape opens, and the folds opened flat (a hinge at 0°):
//! these are unfolded on the flat packet first, the latest first, as a hand
//! would do it (D9). Each bend goes along with the paper it lies on.

use paper_geom::{Angle, ConvexPolygon, Isometry2};

use super::bend::BendCut;
use super::error::ShapeError;
use super::pressed::{folded_by, pressed_creases, wrapped_by};
use super::turn::{Turn, hinge_turn, nested_either_way, roots};
use crate::cut::Part;
use crate::packet::StepRecord;
use crate::rules::check_blocked;
use crate::{Direction, Facet, Location, Packet, Shape};

/// A fold that the shape opens.
#[derive(Debug, Clone, Copy)]
pub(super) struct Opened {
    pub(super) step: usize,
    /// The hinge angle (D9): 180° is pressed flat, as folded, 0° opened
    /// flat again. An opened fold has less than 180°.
    pub(super) angle: Angle,
}

impl Opened {
    /// True if the fold is opened all the way: the paper lies flat there.
    pub(super) fn is_flat(&self) -> bool {
        self.angle.radians() == 0.0
    }

    /// How far the flap turns back from where it lies in the flat packet,
    /// in radians.
    pub(super) fn turn_angle(&self) -> f64 {
        Angle::HALF_TURN.radians() - self.angle.radians()
    }
}

/// The hinges that open, after checking the list. A hinge at 180° stays as
/// folded and is left out.
pub(super) fn opened_hinges(packet: &Packet, shape: &Shape) -> Result<Vec<Opened>, ShapeError> {
    let mut opened = Vec::new();
    for hinge in &shape.hinges {
        let step = hinge.step;
        let Some(StepRecord::Fold { .. }) = packet.steps().get(step) else {
            return Err(ShapeError::NotAFold { step });
        };
        if shape.hinges.iter().filter(|h| h.step == step).count() > 1 {
            return Err(ShapeError::DuplicateHinge { step });
        }
        if !(0.0..=180.0).contains(&hinge.angle.degrees()) {
            return Err(ShapeError::HingeAngleOutOfRange { step });
        }
        if hinge.angle.degrees() < 180.0 {
            opened.push(Opened { step, angle: hinge.angle });
        }
    }
    Ok(opened)
}

/// The facets of the packet, cut by the bends, while the folds that are
/// opened flat are unfolded one after the other.
#[derive(Debug, Clone)]
pub(super) struct Lay {
    /// Bottom to top.
    pub(super) facets: Vec<Facet>,
    /// For each facet, its position in the list before any fold was unfolded.
    pub(super) origins: Vec<usize>,
}

impl Lay {
    /// Unfolds the fold of `step`: its flap turns over about its crease and
    /// comes to lie on the other side of it, on top of the paper there if it
    /// was folded on top, else below it. The flap must be free to open, by
    /// the rules for any opened fold, and no paper that stays may lie on it.
    pub(super) fn unfolded(self, packet: &Packet, step: usize, bends: &[BendCut]) -> Result<Lay, ShapeError> {
        let turn = hinge_turn(&self.facets, step, Angle::HALF_TURN.radians())?;
        let members: Vec<bool> = self.facets.iter().map(|facet| facet.moved_by.contains(&step)).collect();
        let outlines: Vec<ConvexPolygon> = self.facets.iter().map(Facet::packet_outline).collect();
        let pressed = pressed_creases(&self.facets, &outlines);
        if let Some(outer) = wrapped_by(&pressed, &members) {
            return Err(ShapeError::Locked { step, by: folded_by(&self.facets, outer) });
        }
        // A bend line that runs across the crease would be torn in two.
        let turns_with = |bend: &BendCut| self.origins.iter().map(|&origin| bend.members[origin]).collect::<Vec<_>>();
        if let Some(bend) = bends.iter().position(|bend| !nested_either_way(&turns_with(bend), &members)) {
            return Err(ShapeError::BendCrosses { bend });
        }
        let parts: Vec<Part> = (self.facets.into_iter().zip(&members).enumerate())
            .map(|(origin, (facet, &moving))| Part { facet, origin, moving })
            .collect();
        // Unfolding is a fold of the flap about the same line, the other
        // way round: toward the viewer if the flap lies on top.
        let line = if turn.left { turn.line } else { turn.line.reversed() };
        let direction = if turn.rises { Direction::Valley } else { Direction::Mountain };
        let flap: Vec<usize> = (0..parts.len()).filter(|&part| parts[part].moving).collect();
        check_blocked(&parts, &outlines, &line, direction, &flap, |_| false)
            .map_err(|in_the_way| ShapeError::Collides { step, at: Location::of(packet, in_the_way.at.on_sheet) })?;

        let mirror = Isometry2::reflection(&line);
        let (flap, rest): (Vec<Part>, Vec<Part>) = parts.into_iter().partition(|part| part.moving);
        let flap = flap.into_iter().rev().map(|mut part| {
            part.facet.placement = part.facet.placement.then(&mirror);
            part.facet.moved_by.retain(|&moved_by| moved_by != step);
            part
        });
        let parts: Vec<Part> =
            if turn.rises { rest.into_iter().chain(flap).collect() } else { flap.chain(rest).collect() };
        let origins = parts.iter().map(|part| self.origins[part.origin]).collect();
        Ok(Lay { facets: parts.into_iter().map(|part| part.facet).collect(), origins })
    }

    /// The bend after the folds that are opened flat were unfolded: its
    /// flags follow the facets to their new places, and its line goes with
    /// the paper it lies on. Paper that was turned over bends the other way
    /// round, seen from above.
    ///
    /// `cut` are the facets as the bends cut them, `self` the same facets
    /// after the unfolding.
    pub(super) fn carried(&self, bend: &BendCut, cut: &[Facet]) -> BendCut {
        let members: Vec<bool> = self.origins.iter().map(|&origin| bend.members[origin]).collect();
        // The line lies where the flap of the bend hangs on the other paper.
        // All these places went the same way: an unfolded fold holds the
        // whole bend or none of its line, see `Lay::unfolded`.
        let outlines: Vec<ConvexPolygon> = cut.iter().map(Facet::packet_outline).collect();
        let at_the_line = roots(cut, &outlines, &bend.members, &bend.turn.line).first().map(|root| root.flap);
        let now = at_the_line.and_then(|origin| self.origins.iter().position(|&o| o == origin).map(|at| (origin, at)));
        let Some((origin, at)) = now else { return BendCut { turn: bend.turn, members } };
        let moved = cut[origin].placement.inverse().then(&self.facets[at].placement);
        let line = bend.turn.line.transformed(&moved);
        let turn = Turn {
            line: line.unwrap_or(bend.turn.line),
            left: bend.turn.left != moved.is_mirrored(),
            rises: bend.turn.rises != moved.is_mirrored(),
            angle: bend.turn.angle,
        };
        BendCut { turn, members }
    }
}

/// The cut packet with every fold that the shape opens flat unfolded, the
/// latest first, as a hand would do it. The other folds and the bends then
/// open on the packet as it lies after that: a crease is locked by a later
/// fold only while that fold is closed.
pub(super) fn lay_flat(
    packet: &Packet,
    opened: &[Opened],
    cut: &[Facet],
    bends: &[BendCut],
) -> Result<Lay, ShapeError> {
    let mut flat: Vec<usize> = opened.iter().filter(|hinge| hinge.is_flat()).map(|hinge| hinge.step).collect();
    flat.sort_unstable_by(|a, b| b.cmp(a));
    let start = Lay { origins: (0..cut.len()).collect(), facets: cut.to_vec() };
    flat.into_iter().try_fold(start, |lay, step| lay.unfolded(packet, step, bends))
}
