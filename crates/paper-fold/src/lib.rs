#![doc = include_str!("../README.md")]

mod collide;
mod construction;
mod crease_pattern;
mod cut;
mod detail;
mod error;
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
mod rules;
mod shape;
mod stack;
mod step;
#[cfg(test)]
mod tests;

pub use construction::{ResolvedLine, resolve_line};
pub use cut::Flap;
pub use error::{BuildError, FoldError, FoldFailure};
pub use geometry::{EdgeKind, Panel, PanelError, PaperSide, PlaneGeometry};
pub use mirror::{Asymmetry, NoPartner, PairError, PairFold, Symmetry, fold_pair, partner, partner_bend, symmetry};
pub use packet::{Crease, CreaseKind, Facet, Landmark, LandmarkKind, Layer, Packet, ViewFrom};
pub use paper::{Paper, PaperError, SheetSize};
pub use pile::ThickestPlace;
pub use place::{Location, Mark};
pub use preset::{ParseError, PlaneKind, Preset, parse_program};
pub use program::{
    Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineError, LineSpec, MAX_FREE_DISTANCE, MirrorLine,
    NoSuchStep, Orientation, PaperPoint, ProgramError, ReverseWay, Shape, Step, Up,
};
pub use shape::{ShapeError, shape};
pub use step::{MovingPiece, Preview, build, flaps, fold, fold_step, preview_step};
