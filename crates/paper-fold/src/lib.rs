#![doc = include_str!("../README.md")]

mod collide;
mod crease_pattern;
mod cut;
mod detail;
pub mod fixtures;
mod fold_file;
mod geometry;
mod joined;
mod layers;
mod mirror;
mod motion;
mod overlap;
mod packet;
mod paper;
mod pile;
mod place;
mod preset;
pub mod probe;
mod program;
mod shape;
mod stack;
#[cfg(test)]
mod tests;

pub use geometry::{EdgeKind, Panel, PanelError, PaperSide, PlaneGeometry};
pub use mirror::{Asymmetry, NoPartner, PairError, PairFold, Symmetry, fold_pair, partner, partner_bend, symmetry};
pub use packet::{
    BuildError, Crease, CreaseKind, Facet, Flap, FoldError, FoldFailure, Landmark, LandmarkKind, Layer, MovingPiece,
    Packet, Preview, ResolvedLine, ViewFrom, build, flaps, fold, fold_step, preview_step, resolve_line,
};
pub use paper::{Paper, PaperError, SheetSize};
pub use pile::ThickestPlace;
pub use place::{Location, Mark};
pub use preset::{ParseError, PlaneKind, Preset, parse_program};
pub use program::{
    Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineError, LineSpec, MAX_FREE_DISTANCE, MirrorLine,
    NoSuchStep, Orientation, PaperPoint, ProgramError, ReverseWay, Shape, Step, Up,
};
pub use shape::{ShapeError, shape};
