//! Folding a sheet of paper into a plane.
//!
//! The pipeline, see `docs/folding/README.md`:
//!
//! ```text
//! FoldProgram ──fold()──▶ Packet ──shape()──▶ PlaneGeometry
//! ```
//!
//! [`Paper`], [`PlaneGeometry`] and the [`fixtures`] are the contract with the
//! flight and rendering crates.

pub mod fixtures;
mod geometry;
mod packet;
mod paper;
mod program;

pub use geometry::{EdgeKind, Panel, PanelError, PaperSide, PlaneGeometry};
pub use packet::{
    BuildError, Crease, CreaseKind, Facet, Flap, FoldError, FoldFailure, Packet, ShapeError, build, flaps, fold,
    fold_step, resolve_line, shape,
};
pub use paper::{Paper, SheetSize};
pub use program::{Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineSpec, PaperPoint, Shape, Step};
