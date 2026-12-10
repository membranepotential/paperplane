//! Why a fold step or a fold program is refused (D8), and why a program
//! cannot be built.

use paper_geom::Line2;

use crate::{Location, Packet, PaperError, ShapeError};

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
    /// The paper of a reverse fold is no flap folded onto itself along one
    /// spine that meets the line, whose two halves each hang on paper that
    /// stays (D44). `at` is a point of the flap, or the second spine, named
    /// as for [`FoldError::PassesThrough`].
    #[error("the flap has no spine at the line to reverse")]
    NoSpine { at: Location },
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

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Fold(#[from] FoldFailure),
    #[error(transparent)]
    Shape(#[from] ShapeError),
}
