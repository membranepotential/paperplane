//! Bends: turns along new lines that were never pressed flat (D9). The
//! flat packet is cut along every bend line before any fold is opened.

use paper_geom::{ConvexPolygon, Line2};

use super::ShapeError;
use super::joint::{Turn, nested_either_way, roots};
use super::unfold::Lay;
use crate::construction::constructed_line;
use crate::cut::{Cut, cut_for, settle};
use crate::rules::{require_a_fold, require_few_facets};
use crate::{Direction, Facet, FoldError, Location, Packet, Shape};

/// What a bend turns.
#[derive(Debug, Clone)]
pub(super) struct BendCut {
    pub(super) turn: Turn,
    /// One flag per facet.
    pub(super) members: Vec<bool>,
}

impl BendCut {
    /// The bend after the folds that are opened flat were unfolded: its
    /// flags follow the facets to their new places, and its line goes with
    /// the paper it lies on. Paper that was turned over bends the other way
    /// round, seen from above.
    ///
    /// `cut` are the facets as the bends cut them, `lay` the same facets
    /// after the unfolding.
    pub(super) fn carried(&self, cut: &[Facet], lay: &Lay) -> BendCut {
        let members: Vec<bool> = lay.origins.iter().map(|&origin| self.members[origin]).collect();
        // The line lies where the flap of the bend hangs on the other paper.
        // All these places went the same way: an unfolded fold holds the
        // whole bend or none of its line, see `Lay::unfolded`.
        let outlines: Vec<ConvexPolygon> = cut.iter().map(Facet::packet_outline).collect();
        let at_the_line = roots(cut, &outlines, &self.members, &self.turn.line).first().map(|root| root.flap);
        let now = at_the_line.and_then(|origin| lay.origins.iter().position(|&o| o == origin).map(|at| (origin, at)));
        let Some((origin, at)) = now else { return BendCut { turn: self.turn, members } };
        let moved = cut[origin].placement.inverse().then(&lay.facets[at].placement);
        let line = Line2::new(moved.apply(self.turn.line.point()), moved.apply_dir(self.turn.line.dir()));
        let turn = Turn {
            line: line.unwrap_or(self.turn.line),
            left: self.turn.left != moved.is_mirrored(),
            rises: self.turn.rises != moved.is_mirrored(),
            angle: self.turn.angle,
        };
        BendCut { turn, members }
    }
}

/// The flat packet, cut along every bend line.
pub(super) struct CutPacket {
    /// The cut facets, bottom to top.
    pub(super) facets: Vec<Facet>,
    /// What each bend turns.
    pub(super) bends: Vec<BendCut>,
    /// For each cut facet, the facet of the packet it is a part of.
    pub(super) wholes: Vec<usize>,
}

/// Cuts the flat packet along every bend line.
pub(super) fn cut_bends(packet: &Packet, shape: &Shape) -> Result<CutPacket, ShapeError> {
    let mut facets = packet.facets().to_vec();
    let mut wholes: Vec<usize> = (0..facets.len()).collect();
    // Rebuilt whenever a later bend cuts the facets again.
    let mut cuts: Vec<BendCut> = Vec::new();
    for (index, bend) in shape.bends.iter().enumerate() {
        // A refusal names a facet as cut by the bends before this one.
        let error = |error| {
            let error = match error {
                FoldError::Sliver { at, instead } => {
                    FoldError::Sliver { at: Location::of(packet, at.on_sheet), instead }
                }
                other => other,
            };
            ShapeError::Bend { bend: index, error }
        };
        if !(0.0..=180.0).contains(&bend.angle.degrees()) {
            return Err(ShapeError::BendAngleOutOfRange { bend: index });
        }
        let constructed = constructed_line(&packet.with_facets(facets.clone()), &bend.line).map_err(error)?;
        let Cut { line, pieces, moving, .. } = cut_for(&facets, &[], constructed, &bend.flaps).map_err(error)?;
        require_a_fold(&pieces, &moving).map_err(error)?;
        let parts = settle(&facets, pieces, &moving);
        require_few_facets(&parts).map_err(error)?;
        for earlier in &mut cuts {
            earlier.members = parts.iter().map(|part| earlier.members[part.origin]).collect();
        }
        wholes = parts.iter().map(|part| wholes[part.origin]).collect();
        let members: Vec<bool> = parts.iter().map(|part| part.moving).collect();
        if cuts.iter().any(|earlier| !nested_either_way(&members, &earlier.members)) {
            return Err(ShapeError::BendCrosses { bend: index });
        }
        // The flap of a bend lies on the left of its line, flat on the packet.
        let turn = Turn { line, left: true, rises: bend.direction == Direction::Valley, angle: bend.angle.radians() };
        cuts.push(BendCut { turn, members });
        facets = parts.into_iter().map(|part| part.facet).collect();
    }
    Ok(CutPacket { facets, bends: cuts, wholes })
}
