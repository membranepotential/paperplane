//! Why a fold step or a fold program is refused (D8).

use paper_geom::Line2;

use crate::{Location, Packet, PaperError, PaperPoint};

/// Why a fold step is impossible (decision D8).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FoldError {
    /// The construction of the line gives no line: two points of it
    /// coincide or lie off the sheet, the two edges of an `EdgeOnto` are the
    /// same line, or a free line has a point or direction out of range.
    #[error("the fold line is not defined: its points coincide or lie off the paper")]
    LineUndefined,
    #[error("the fold line does not cross the paper")]
    LineMissesPaper,
    /// The line would cut a piece narrower than a hundredth of a millimetre
    /// off a facet that the step creases: it runs along an edge at a very
    /// small angle, or passes several corners that closely, and no line
    /// within a hundredth of a millimetre of it goes through all of them.
    ///
    /// `at` is the corner that the line passes too closely, or the longest
    /// edge of the narrow piece. `instead` is the nearest line that the same
    /// step can take, on the packet: the constructed line moved, without
    /// turning, onto that corner or past the narrow piece. `None` if that
    /// line cuts off a sliver too.
    #[error("the fold would cut off a sliver narrower than a hundredth of a millimetre")]
    Sliver { at: Location, instead: Option<Line2> },
    /// The line runs within a hundredth of a millimetre of the guide line
    /// that the crease step at position `guide` left, across a facet that
    /// the step creases: it crosses the guide line at a very small angle, or
    /// passes its end that closely (D71). The crease pattern could not tell
    /// the two lines apart there.
    ///
    /// `at` is the end of the guide line that the line passes too closely,
    /// or the longest edge of the narrow piece between the two lines.
    /// `instead` is the nearest line that the same step can take, on the
    /// packet: the guide line itself, or else the constructed line moved,
    /// without turning, onto that end or past the narrow piece. `None` if
    /// neither works.
    #[error("the fold line runs a hair beside the guide line of step {guide}")]
    NearGuide { guide: usize, at: Location, instead: Option<Line2> },
    #[error("there is no flap number {index} on the moving side")]
    NoSuchFlap { index: usize },
    #[error("no flap was chosen")]
    NoFlapChosen,
    /// A facet that moves is joined to a facet that stays, away from the
    /// fold line. `at` is the edge that joins them, on the moving facet;
    /// `held_by` is the position of the staying facet.
    #[error("the paper would tear")]
    WouldTear { at: Location, held_by: usize },
    /// The facet at position `by` lies in the way of the flap. `at` is a
    /// point of the flap that it covers.
    #[error("facet {by} lies in the way of the flap")]
    Blocked { by: usize, at: Location },
    /// `layers` layers of the flap lie on each other at the fold line, too
    /// many for a flap this narrow. `at` is the stretch of the line where
    /// they do.
    #[error("{layers} layers are too thick to fold here")]
    TooThick { layers: usize, at: Location },
    /// The fold or bend would cut the paper into more than
    /// [`Packet::MAX_FACETS`] facets.
    #[error("{facets} facets are more than the {} that a packet can hold", Packet::MAX_FACETS)]
    TooManyFacets { facets: usize },
    /// A tuck or reverse fold would put paper through paper (D43): the
    /// paper of facet `by` would lie between the two layers of a fold and
    /// run across its crease, or two folds would pass through each other.
    /// `at` is a stretch of that crease. If the two halves of a reverse fold
    /// would have to lie on both sides of facet `by`, `at` is a point of it.
    ///
    /// `by` and `at.facet` are positions in the packet before the step: the
    /// facet the paper comes from. The fold line may cut that facet into a
    /// part that moves and a part that stays, so `by` alone does not tell
    /// the moved tip from the paper beside it. `at.on_sheet` does: it is a
    /// place of the paper itself, and [`Location::on_packet`] on the packet
    /// before the step shows it where that paper lies while the step is
    /// refused. A screen points at `at`.
    #[error("facet {by} would pass through a fold")]
    PassesThrough { by: usize, at: Location },
    /// The paper does not decide where the tip of a reverse fold opens
    /// between its layers (D110): it opens nowhere, in more than one way,
    /// or not at the spine that the step names.
    ///
    /// `why` is the reason, and says what `at` names: a place on the moved
    /// paper, named as for [`FoldError::PassesThrough`].
    ///
    /// `candidates` has a point of the paper on the spine of each place at
    /// which the rule of the spine lets the tip open, ordered by x, then by
    /// y. It is empty if the tip opens nowhere. A step that names one of
    /// them as its `spine` opens the tip there, and is then a step like
    /// any other: the other rules can still refuse it, and so can a layer
    /// in that opening ([`WhyNoSpine::LooseLayer`]). A screen that offers
    /// the candidates previews each of them.
    #[error("the flap does not open at one spine at the line ({why:?}): it opens at {} places", candidates.len())]
    NoSpine { at: Location, why: WhyNoSpine, candidates: Vec<PaperPoint> },
    /// The two alignments of a [`crate::LineSpec::Aligned`] line give no
    /// line here (D108).
    #[error("{0}")]
    Unaligned(#[from] Unaligned),
}

/// Why the tip of a reverse fold does not open at one spine (D110), and
/// what the place of the refusal names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhyNoSpine {
    /// No fold of the tip runs to the line and opens it, or the point
    /// that the step names lies on no such fold. The place is a point of
    /// the tip.
    NoFold,
    /// The tip can open at several places, the step names none, and the
    /// other rules of a step do not decide: no place folds, or two places
    /// fold to different paper. The place is the spine of the second
    /// candidate.
    Several,
    /// Paper holds the tip shut: it would have to go with both sides. It
    /// is a flap of one side that is folded over the other side, or a
    /// side that wraps the other. The place is a point of that paper.
    /// With it unfolded, the tip opens.
    HeldShut,
    /// A layer lies in the opening, joined to neither side, and the paper
    /// does not say with which side it goes: the step folds with it on
    /// either side or on neither, or more than three such layers lie there
    /// and their sides are not tried. No step can name the side. The place
    /// is a point of that layer.
    LooseLayer,
    /// One side of the opening is not joined to paper that stays along
    /// the line, so nothing turns it. The place is a point of that side.
    SideNotHeld,
}

/// Why a fold program cannot be folded.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FoldFailure {
    /// The sheet itself is out of range, so no step was tried.
    #[error("the paper: {0}")]
    Paper(#[from] PaperError),
    /// The step at this position in [`crate::FoldProgram::steps`] is impossible.
    #[error("step {step}: {error}")]
    Step { step: usize, error: FoldError },
}

/// Why a pair of alignments gives no fold line on this packet (D108).
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Unaligned {
    /// "A point onto a line" with "a line onto itself" whose two segments
    /// run parallel: the point moves along its target line and never meets
    /// it, or meets it on every such fold.
    #[error("the line that folds onto itself runs parallel to the line the point must reach")]
    Parallel,
    /// The two alignments are one condition on this packet, so every line
    /// of a family meets both: their features lie on each other.
    #[error("the two alignments are one condition here")]
    Dependent,
    /// No line meets both alignments with the moving features on one side
    /// and every landing on its segment.
    #[error("no fold line meets both alignments on the paper")]
    NoLine,
    /// Lines exist, but none lands within [`crate::LANDING_TOLERANCE`] of the
    /// stored place. `nearest` is the nearest landing.
    #[error("no fold line lands within a millimetre of the stored place")]
    NoneNear { nearest: PaperPoint },
    /// Two lines land equally near the stored place, within
    /// the finest detail, a hundredth of a millimetre.
    #[error("two fold lines land equally near the stored place")]
    TwoNear,
}
