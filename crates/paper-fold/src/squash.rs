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
use crate::moves::Folded;
use crate::rules::require_a_fold;
use crate::step::no_spine;
use crate::{Direction, Facet, FlapChoice, FoldError, LineSpec, Packet, PaperPoint, ReverseWay, Step};

/// A squash fold as the two steps that make it, see [`squash`].
#[derive(Debug, Clone, PartialEq)]
pub struct SquashFold {
    /// The inside reverse fold that opens the flap, then the fold that lays
    /// one side of it over the hinge.
    pub steps: [Step; 2],
    /// The packet after both steps.
    pub after: Packet,
}

/// Why one of the two steps of a squash fold cannot be made. `E` is the
/// refusal of a step: a [`FoldError`] for a squash made once, a
/// [`crate::PairError`] for a squash made with its mirror image (D130).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StepRefused<E = FoldError> {
    /// No choice of flaps on the line of the step moves the paper that the
    /// squash fold must move there, and nothing else: other paper is joined
    /// to it.
    #[error("no flaps on its line hold the paper that it must move and nothing else")]
    NoSuchFlaps,
    /// The engine refuses the step.
    #[error("{error}")]
    Refused { step: Box<Step>, error: E },
}

/// Why a flap cannot be squashed. `E` as for [`StepRefused`].
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SquashError<E = FoldError> {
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
    Open(StepRefused<E>),
    /// The fold that lays one side over the hinge. Places are named on the
    /// packet after `open`.
    #[error("the fold over the hinge: {refused}")]
    Flatten { open: Box<Step>, refused: StepRefused<E> },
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
    /// The flap of `cut`, the packet cut along the hinge, as it opens at
    /// `opening`. `spine` is the name that the caller gave to the spine.
    fn of(cut: &FoldCut, opening: Opening, direction: Direction, spine: Option<PaperPoint>) -> Self {
        let FoldCut { constructed, line, parts, .. } = cut;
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
        let outline = |part: &Part| part.facet.outline.clone();
        let side = match direction {
            Direction::Valley => &upper,
            Direction::Mountain => &lower,
        };
        FlapAtHinge {
            hinge: *constructed,
            corner,
            along_spine,
            along_hinge,
            spine: named,
            flap: parts.iter().filter(|part| part.moving).map(outline).collect(),
            side: side.iter().map(|&part| outline(&parts[part])).collect(),
        }
    }

    /// The line of the reverse fold: through the corner, halfway between
    /// the spine and the hinge, with the end of the spine on its left.
    fn halfway(&self) -> LineSpec {
        let between = (self.along_spine + self.along_hinge).normalize();
        let direction = if between.perp_dot(self.along_spine) > 0.0 { between } else { -between };
        LineSpec::Free { point: self.corner, direction: degrees_of(direction) }
    }

    /// The hinge as a line that stands on nothing: where its construction
    /// put it before the reverse fold, through the point next to the corner.
    fn hinge_as_it_lay(&self) -> LineSpec {
        let along = self.hinge.dir();
        let point = self.hinge.point() + along * (self.corner - self.hinge.point()).dot(along);
        LineSpec::Free { point, direction: degrees_of(along) }
    }

    /// The two steps, folded.
    ///
    /// The fold over the hinge is read on the packet after the reverse
    /// fold. If that fold moved paper that the construction of the hinge
    /// stands on, the construction gives another line there, or none. The
    /// fold then states the hinge as a free line where it lay.
    fn squash<E>(
        &self,
        packet: &Packet,
        hinge: &LineSpec,
        direction: Direction,
        fold: &impl Fn(&Packet, &Step) -> Result<Folded, E>,
    ) -> Result<[Folded; 2], SquashError<E>> {
        let reverse =
            |flaps| Step::Reverse { line: self.halfway(), way: ReverseWay::Inside, flaps, spine: Some(self.spine) };
        let open = make(packet, &self.halfway(), &self.flap, reverse, fold).map_err(SquashError::Open)?;
        let opened = open.after();
        let still_there = constructed_line(opened.paper(), opened.facets(), hinge);
        let hinge =
            if still_there.is_ok_and(|line| same_line(&line, &self.hinge)) { *hinge } else { self.hinge_as_it_lay() };
        let over = |flaps| Step::Fold { line: hinge, direction, flaps };
        match make(opened, &hinge, &self.side, over, fold) {
            Ok(flatten) => Ok([open, flatten]),
            Err(refused) => Err(SquashError::Flatten { open: Box::new(open.first.0), refused }),
        }
    }
}

/// The direction as the angle of a free line.
fn degrees_of(direction: DVec2) -> Angle {
    Angle::from_degrees(direction.y.atan2(direction.x).to_degrees().rem_euclid(360.0))
}

/// True if a piece with this outline on the sheet is part of the paper.
fn holds(paper: &[ConvexPolygon], outline: &ConvexPolygon) -> bool {
    paper.iter().any(|part| part.contains(outline.centroid()))
}

/// Builds one step of a squash fold and folds it with `fold`. `paper` is
/// what it must move, on the sheet.
fn make<E>(
    packet: &Packet,
    line: &LineSpec,
    paper: &[ConvexPolygon],
    step: impl FnOnce(FlapChoice) -> Step,
    fold: &impl Fn(&Packet, &Step) -> Result<Folded, E>,
) -> Result<Folded, StepRefused<E>> {
    let constructed = constructed_line(packet.paper(), packet.facets(), line);
    // A line that cannot be built is refused by the step itself.
    let flaps = match constructed {
        Ok(constructed) => flaps_holding(packet.facets(), constructed, |outline| holds(paper, outline))
            .ok_or(StepRefused::NoSuchFlaps)?,
        Err(_) => FlapChoice::All,
    };
    let step = step(flaps);
    fold(packet, &step).map_err(|error| StepRefused::Refused { step: Box::new(step), error })
}

/// Squashes a flap: the two steps that do it, and the packet after them.
///
/// `hinge` and `flaps` choose the flap as a fold does: the paper of the
/// chosen flaps on the left of the hinge line. It must open at a spine
/// that runs to the hinge, by the rule of the reverse fold (D110).
/// `direction` says which side of the flap is laid over the hinge: with
/// [`Direction::Valley`] the upper side, onto the packet; with
/// [`Direction::Mountain`] the lower side, under it.
///
/// Where the flap can open in several ways, the two steps decide as the
/// rules of a step do for a reverse fold (D110): a spine squashes if both
/// steps fold in exactly one of its ways, and the flap is squashed if the
/// spines that squash all give the same two steps. If not, the squash is
/// refused with the spines to choose from, and `spine` names one by a
/// point of the paper on it.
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
    let alone = |packet: &Packet, step: &Step| Folded::alone(packet, step);
    let [open, flatten] = squash_with(packet, hinge, flaps, direction, spine, &alone)?;
    let after = flatten.after().clone();
    Ok(SquashFold { steps: [open.first.0, flatten.first.0], after })
}

/// [`squash`], with each of its two steps folded by `fold`: alone, or
/// together with its partner for a mirrored squash (D130). Where the flap
/// opens in several ways, a way counts if every step that `fold` makes
/// folds.
pub(crate) fn squash_with<E>(
    packet: &Packet,
    hinge: &LineSpec,
    flaps: &FlapChoice,
    direction: Direction,
    spine: Option<PaperPoint>,
    fold: &impl Fn(&Packet, &Step) -> Result<Folded, E>,
) -> Result<[Folded; 2], SquashError<E>> {
    let cut = FoldCut::of(packet, hinge, flaps).map_err(SquashError::Flap)?;
    let (pieces, moving) = cut.pieces();
    let no_flap = |none| SquashError::Flap(no_spine(&cut.parts, none));
    let named = spine.map(|PaperPoint(point)| point);
    let ways = Tip::of(&pieces, &cut.joined, &cut.line, &moving).opening(named).map_err(no_flap)?;
    ways.fold(
        |opening| FlapAtHinge::of(&cut, opening, direction, spine).squash(packet, hinge, direction, fold),
        no_flap,
    )
}
