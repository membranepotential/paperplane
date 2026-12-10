//! Why a packet cannot be opened into the requested shape (D9): the one
//! error of the shaping stage, which every phase of it returns.

use crate::{FoldError, Location, PanelError};

/// Why a packet cannot be opened into the requested shape (decision D9).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ShapeError {
    #[error("step {step} does not exist or is not a fold")]
    NotAFold { step: usize },
    #[error("the fold of step {step} is opened twice")]
    DuplicateHinge { step: usize },
    #[error("the angle of the fold of step {step} must lie between 0° and 180°")]
    HingeAngleOutOfRange { step: usize },
    /// Another fold holds this fold closed: it crosses the crease of this
    /// fold, or wraps its flap, or it is opened too and would have to turn
    /// a part of the same flap in a different way.
    ///
    /// `by` is the step of that fold, which is closed in the requested
    /// shape; opening it flat first (a hinge at 0°) can free this fold.
    /// `None` if no single fold can be named.
    #[error("the fold of step {step} is locked by another fold")]
    Locked { step: usize, by: Option<usize> },
    /// A later fold along the same line folded the flap back, so there is no
    /// fold left to open.
    #[error("the fold of step {step} was laid flat again by a later fold")]
    LaidFlat { step: usize },
    /// In the requested shape, the flap of this fold or its crease passes
    /// through other paper. `at` is a place on that other paper, on the
    /// packet as folded.
    #[error("opening the fold of step {step} makes the paper collide with itself")]
    Collides { step: usize, at: Location },
    /// In the requested shape, the flap of this bend or its crease passes
    /// through other paper. `at` is a place on that other paper, on the
    /// packet as folded.
    #[error("bend {bend} makes the paper collide with itself")]
    BendCollides { bend: usize, at: Location },
    /// The bend is refused as a fold along its line would be. A place in
    /// the error lies on the packet as folded.
    #[error("bend {bend}: {error}")]
    Bend { bend: usize, error: FoldError },
    #[error("the angle of bend {bend} must lie between 0° and 180°")]
    BendAngleOutOfRange { bend: usize },
    #[error("bend {bend} crosses an opened fold or an earlier bend, so the paper would tear")]
    BendCrosses { bend: usize },
    #[error("the axis of the plane: {0}")]
    Orientation(FoldError),
    #[error("internal error, a panel came out invalid: {0}")]
    Panel(#[from] PanelError),
}
