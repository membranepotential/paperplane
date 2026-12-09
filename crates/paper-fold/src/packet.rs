//! The flat-folded packet and the operations on it.
//!
//! NOT IMPLEMENTED YET. The signatures are the target for workstream A, see
//! `docs/ROADMAP.md` and `docs/folding/README.md`. The private fields of
//! [`Packet`] are for that workstream to design.

use paper_geom::{ConvexPolygon, DVec2, Isometry2, Line2};

use crate::{FoldProgram, LineSpec, Paper, PaperPoint, PlaneGeometry, Shape, Step};

/// A region of the sheet that is never bent.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    /// In paper coordinates.
    pub outline: ConvexPolygon,
    /// Maps paper coordinates to packet coordinates. Mirrored if the facet
    /// lies face down.
    pub placement: Isometry2,
}

/// A set of facets that can only move together in a fold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flap {
    /// Positions in [`Packet::facets`].
    pub facets: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreaseKind {
    Mountain,
    Valley,
    /// Folded and unfolded again.
    Guide,
}

/// A crease as a segment on the unfolded sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    pub from: DVec2,
    pub to: DVec2,
    pub kind: CreaseKind,
}

/// Why a fold step is impossible (decision D8).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FoldError {
    #[error("the fold line is not defined: its points coincide or lie off the paper")]
    LineUndefined,
    #[error("the fold line does not cross the paper")]
    LineMissesPaper,
    #[error("there is no flap number {index} on the moving side")]
    NoSuchFlap { index: usize },
    #[error("the paper would tear")]
    WouldTear,
    #[error("facet {by} lies in the way of the flap")]
    Blocked { by: usize },
    #[error("{layers} layers are too thick to fold here")]
    TooThick { layers: usize },
}

/// A fold program failed at one of its steps.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("step {step}: {error}")]
pub struct FoldFailure {
    pub step: usize,
    pub error: FoldError,
}

/// Why a packet cannot be opened into the requested shape (decision D9).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ShapeError {
    #[error("step {step} does not exist or is not a fold")]
    NotAFold { step: usize },
    #[error("the fold of step {step} is locked by a later fold")]
    Locked { step: usize },
    #[error("opening the fold of step {step} makes the paper collide with itself")]
    Collides { step: usize },
    #[error("bend {bend}: {error}")]
    Bend { bend: usize, error: FoldError },
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BuildError {
    #[error(transparent)]
    Fold(#[from] FoldFailure),
    #[error(transparent)]
    Shape(#[from] ShapeError),
}

/// The paper after some fold steps, pressed flat.
#[derive(Debug, Clone, PartialEq)]
pub struct Packet {
    paper: Paper,
    /// Bottom to top.
    facets: Vec<Facet>,
}

impl Packet {
    /// The unfolded sheet.
    pub fn unfolded(paper: Paper) -> Self {
        let facets = vec![Facet { outline: paper.outline(), placement: Isometry2::IDENTITY }];
        Packet { paper, facets }
    }

    pub fn paper(&self) -> &Paper {
        &self.paper
    }

    /// The facets from bottom to top. If two facets overlap, the later one
    /// lies on top.
    pub fn facets(&self) -> &[Facet] {
        &self.facets
    }

    /// Where a point of the paper lies on the packet. `None` if it is off the sheet.
    pub fn locate(&self, _point: PaperPoint) -> Option<DVec2> {
        todo!("workstream A")
    }

    /// Points a fold line can snap to: corners of facets, in paper coordinates.
    pub fn landmarks(&self) -> Vec<PaperPoint> {
        todo!("workstream A")
    }

    /// All creases on the unfolded sheet: the crease pattern.
    pub fn creases(&self) -> Vec<Crease> {
        todo!("workstream A")
    }
}

/// Turns a line construction into a directed line on the packet. The paper on
/// its left is the part that moves.
pub fn resolve_line(_packet: &Packet, _line: &LineSpec) -> Result<Line2, FoldError> {
    todo!("workstream A")
}

/// The flaps on the left of `line`, ordered from the top of the packet down.
pub fn flaps(_packet: &Packet, _line: &Line2) -> Vec<Flap> {
    todo!("workstream A")
}

/// Applies one step. Returns the new packet or the reason the step is impossible.
pub fn fold_step(_packet: &Packet, _step: &Step) -> Result<Packet, FoldError> {
    todo!("workstream A")
}

/// Applies all steps of a program to the unfolded sheet.
pub fn fold(_program: &FoldProgram) -> Result<Packet, FoldFailure> {
    todo!("workstream A")
}

/// Opens the flat packet into a 3D plane.
pub fn shape(_packet: &Packet, _shape: &Shape) -> Result<PlaneGeometry, ShapeError> {
    todo!("workstream A")
}

/// [`fold`] followed by [`shape`].
pub fn build(program: &FoldProgram) -> Result<PlaneGeometry, BuildError> {
    Ok(shape(&fold(program)?, &program.shape)?)
}
