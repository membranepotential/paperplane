//! Bends: turns along new lines that were never pressed flat (D9). The
//! flat packet is cut along every bend line before any fold is opened.

use super::error::ShapeError;
use super::turn::{Turn, nested_either_way};
use crate::cut::{Cut, cut_bend};
use crate::rules::{require_a_fold, require_few_facets};
use crate::{Direction, Facet, FoldError, Location, Packet, Shape};

/// What a bend turns.
#[derive(Debug, Clone)]
pub(super) struct BendCut {
    pub(super) turn: Turn,
    /// One flag per facet.
    pub(super) members: Vec<bool>,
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
        let (Cut { line, pieces, moving, .. }, parts) = cut_bend(packet.paper(), &facets, bend).map_err(error)?;
        require_a_fold(&pieces, &moving).map_err(error)?;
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
