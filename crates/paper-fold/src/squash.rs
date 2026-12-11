//! The squash fold (D109): no motion of its own, but two steps that the
//! engine already has. See `docs/folding/fold-moves.md`.
//!
//! A flap that is folded onto itself along a spine is squashed on a hinge
//! line through a point of the spine: it is opened between its two sides
//! and pressed flat, so that the spine comes to lie on the hinge. The same
//! paper comes from a reverse fold and a fold:
//!
//! 1. An inside reverse fold of the flap on the line that halves the angle
//!    between the spine and the hinge. It lays the spine onto the hinge and
//!    puts the tip between the two sides.
//! 2. A fold of one side over the hinge.
//!
//! [`squash`] builds the two steps from the hinge and folds them, so every
//! rule of the engine holds for each of them. It adds no rule and no way
//! of landing paper in the layers.

use paper_geom::{Angle, ConvexPolygon, DVec2, Line2};

use crate::construction::constructed_line;
use crate::cut::{Cut, Part, cut_for, flaps_holding, settle};
use crate::guide::GuideLine;
use crate::joined::{Joined, joined_pairs};
use crate::motion::{Opening, Tip, same_line};
use crate::rules::require_a_fold;
use crate::step::no_spine;
use crate::{Direction, Facet, FlapChoice, FoldError, LineSpec, Packet, PaperPoint, ReverseWay, Step, fold_step};

/// A squash fold as the two steps that make it, see [`squash`].
#[derive(Debug, Clone, PartialEq)]
pub struct SquashFold {
    /// The inside reverse fold that opens the flap, then the fold that lays
    /// one side of it over the hinge.
    pub steps: [Step; 2],
    /// The packet after both steps.
    pub after: Packet,
}

/// Why one of the two steps of a squash fold cannot be made.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StepRefused {
    /// No choice of flaps on the line of the step moves the paper that the
    /// squash fold must move there, and nothing else: other paper is joined
    /// to it.
    #[error("no flaps on its line hold the paper that it must move and nothing else")]
    NoSuchFlaps,
    /// The engine refuses the step.
    #[error("{error}")]
    Refused { step: Box<Step>, error: FoldError },
}

/// Why a flap cannot be squashed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SquashError {
    /// The paper chosen at the hinge is no flap to squash: the hinge line
    /// cannot be built, the flaps are not there, or the flap does not open
    /// at one spine that runs to the hinge ([`FoldError::NoSpine`], with
    /// the spines to choose from). Places are named on the packet that was
    /// passed in.
    #[error("the flap at the hinge: {0}")]
    Flap(FoldError),
    /// The reverse fold that opens the flap. Places are named on the packet
    /// that was passed in.
    #[error("the reverse fold that opens the flap: {0}")]
    Open(StepRefused),
    /// The reverse fold moves paper that the construction of the hinge
    /// stands on, so the fold over the hinge would lie elsewhere.
    #[error("the reverse fold that opens the flap moves the hinge")]
    HingeMoved { open: Box<Step> },
    /// The fold that lays one side over the hinge. Places are named on the
    /// packet after `open`.
    #[error("the fold over the hinge: {refused}")]
    Flatten { open: Box<Step>, refused: StepRefused },
}

/// The packet cut for a fold of the chosen flaps along a line, as the rules
/// of a step see it.
pub(crate) struct FoldCut {
    /// The line as its construction gives it.
    pub constructed: Line2,
    /// The line that the fold uses, on the packet.
    pub line: Line2,
    pub parts: Vec<Part>,
    /// The pairs of parts that share an edge on the sheet.
    pub joined: Vec<Joined>,
}

impl FoldCut {
    pub fn of(packet: &Packet, line: &LineSpec, flaps: &FlapChoice) -> Result<Self, FoldError> {
        let constructed = constructed_line(packet.paper(), packet.facets(), line)?;
        let Cut { line, pieces, moving, .. } = cut_for(packet.facets(), &GuideLine::all(packet), constructed, flaps)?;
        require_a_fold(&pieces, &moving)?;
        let parts = settle(packet.facets(), pieces, &moving);
        let joined = joined_pairs(parts.iter().map(|part| &part.facet.outline));
        Ok(FoldCut { constructed, line, parts, joined })
    }

    /// The parts, each with true if it moves, and the positions of those
    /// that move.
    pub fn pieces(&self) -> (Vec<(&Facet, bool)>, Vec<usize>) {
        let pieces = self.parts.iter().map(|part| (&part.facet, part.moving)).collect();
        (pieces, (0..self.parts.len()).filter(|&part| self.parts[part].moving).collect())
    }
}

/// The flap of a squash fold as the rule of D110 reads it at the hinge.
struct FlapAtHinge {
    /// The hinge on the packet as its construction gives it. The flap lies
    /// on its left.
    hinge: Line2,
    /// The point of the hinge where the spine ends.
    corner: DVec2,
    /// From the corner along the spine, into the flap.
    along_spine: DVec2,
    /// From the corner along the hinge, on the side of the spine where the
    /// paper of the flap lies.
    along_hinge: DVec2,
    /// A point of the sheet on the spine. It names the spine in a step.
    spine: PaperPoint,
    /// The paper of the flap, on the sheet.
    flap: Vec<ConvexPolygon>,
    /// The paper of the side that folds over the hinge, on the sheet.
    side: Vec<ConvexPolygon>,
}

impl FlapAtHinge {
    fn read(
        packet: &Packet,
        hinge: &LineSpec,
        flaps: &FlapChoice,
        direction: Direction,
        spine: Option<PaperPoint>,
    ) -> Result<Self, FoldError> {
        let cut = FoldCut::of(packet, hinge, flaps)?;
        let (FoldCut { constructed, line, parts, joined }, (pieces, moving)) = (&cut, cut.pieces());
        let opening = Tip::of(&pieces, joined, line, &moving)
            .opening(spine.map(|PaperPoint(point)| point))
            .map_err(|none| no_spine(parts, none))?;
        let named = spine.unwrap_or(PaperPoint(opening.name()));
        let Opening { lower, upper, spine } = opening;
        let under = &parts[spine.lower].facet;
        let ends = [spine.edge.0, spine.edge.1].map(|end| under.placement.apply(end));
        let [corner, far] = if line.signed_distance(ends[0]).abs() <= line.signed_distance(ends[1]).abs() {
            ends
        } else {
            [ends[1], ends[0]]
        };
        let along_spine = (far - corner).normalize();
        let paper_side = along_spine.perp_dot(under.packet_outline().centroid() - corner);
        let along_hinge = if along_spine.perp_dot(line.dir()) * paper_side > 0.0 { line.dir() } else { -line.dir() };
        let outlines = |members: &[usize]| members.iter().map(|&part| parts[part].facet.outline.clone()).collect();
        let side = match direction {
            Direction::Valley => &upper,
            Direction::Mountain => &lower,
        };
        Ok(FlapAtHinge {
            hinge: *constructed,
            corner,
            along_spine,
            along_hinge,
            spine: named,
            flap: outlines(&moving),
            side: outlines(side),
        })
    }

    /// The line of the reverse fold: through the corner, halfway between
    /// the spine and the hinge, with the end of the spine on its left.
    fn halfway(&self) -> LineSpec {
        let between = (self.along_spine + self.along_hinge).normalize();
        let direction = if between.perp_dot(self.along_spine) > 0.0 { between } else { -between };
        let degrees = direction.y.atan2(direction.x).to_degrees().rem_euclid(360.0);
        LineSpec::Free { point: self.corner, direction: Angle::from_degrees(degrees) }
    }
}

/// True if a piece with this outline on the sheet is part of the paper.
fn holds(paper: &[ConvexPolygon], outline: &ConvexPolygon) -> bool {
    paper.iter().any(|part| part.contains(outline.centroid()))
}

/// Builds one step of a squash fold and folds it. `paper` is what it must
/// move, on the sheet.
fn make(
    packet: &Packet,
    line: &LineSpec,
    paper: &[ConvexPolygon],
    step: impl FnOnce(FlapChoice) -> Step,
) -> Result<(Step, Packet), StepRefused> {
    let refused = |step: &Step, error| StepRefused::Refused { step: Box::new(step.clone()), error };
    let constructed = constructed_line(packet.paper(), packet.facets(), line);
    // A line that cannot be built is refused by the step itself.
    let flaps = match constructed {
        Ok(constructed) => flaps_holding(packet.facets(), constructed, |outline| holds(paper, outline))
            .ok_or(StepRefused::NoSuchFlaps)?,
        Err(_) => FlapChoice::All,
    };
    let step = step(flaps);
    let after = fold_step(packet, &step).map_err(|error| refused(&step, error))?;
    Ok((step, after))
}

/// Squashes a flap: the two steps that do it, and the packet after them.
///
/// `hinge` and `flaps` choose the flap as a fold does: the paper of the
/// chosen flaps on the left of the hinge line. It must open at one spine
/// that runs to the hinge, by the rule of the reverse fold (D110); `spine`
/// names the spine by a point of the paper on it where the flap could open
/// at several. `direction` says which side of the flap is laid over the
/// hinge: with [`Direction::Valley`] the upper side, onto the packet; with
/// [`Direction::Mountain`] the lower side, under it.
///
/// Nothing is folded unless both steps fold. The steps can be put into a
/// program as they are.
pub fn squash(
    packet: &Packet,
    hinge: &LineSpec,
    flaps: &FlapChoice,
    direction: Direction,
    spine: Option<PaperPoint>,
) -> Result<SquashFold, SquashError> {
    let flap = FlapAtHinge::read(packet, hinge, flaps, direction, spine).map_err(SquashError::Flap)?;
    let reverse =
        |flaps| Step::Reverse { line: flap.halfway(), way: ReverseWay::Inside, flaps, spine: Some(flap.spine) };
    let (open, opened) = make(packet, &flap.halfway(), &flap.flap, reverse).map_err(SquashError::Open)?;
    let still_there = constructed_line(opened.paper(), opened.facets(), hinge);
    if !still_there.is_ok_and(|line| same_line(&line, &flap.hinge)) {
        return Err(SquashError::HingeMoved { open: Box::new(open) });
    }
    let over = |flaps| Step::Fold { line: *hinge, direction, flaps };
    match make(&opened, hinge, &flap.side, over) {
        Ok((flatten, after)) => Ok(SquashFold { steps: [open, flatten], after }),
        Err(refused) => Err(SquashError::Flatten { open: Box::new(open), refused }),
    }
}
