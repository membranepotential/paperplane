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

mod collide;
mod crease_pattern;
pub mod fixtures;
mod fold_file;
mod geometry;
mod packet;
mod paper;
mod preset;
mod program;
mod shape;
mod split;
mod stack;
#[cfg(test)]
mod tests;

pub use geometry::{EdgeKind, Panel, PanelError, PaperSide, PlaneGeometry};
pub use packet::{
    BuildError, Crease, CreaseKind, Facet, Flap, FoldError, FoldFailure, Packet, build, flaps, fold, fold_step,
    resolve_line,
};
pub use paper::{Paper, PaperError, SheetSize};
pub use preset::{ParseError, PlaneKind, Preset, parse_program};
pub use program::{
    Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineError, LineSpec, MAX_FREE_DISTANCE, Orientation,
    PaperPoint, ProgramError, Shape, Step, Up,
};
pub use shape::{ShapeError, shape};
