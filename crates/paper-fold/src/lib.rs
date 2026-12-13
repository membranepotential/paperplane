#![doc = include_str!("../README.md")]

mod aligned;
mod construction;
mod crease_pattern;
mod cut;
mod detail;
mod error;
pub mod fixtures;
mod fold_file;
mod geometry;
mod guide;
mod joined;
mod layers;
mod mirror;
mod motion;
mod moves;
mod overlap;
mod packet;
mod paper;
mod piece;
mod pile;
mod place;
mod preset;
pub mod probe;
mod program;
mod rules;
mod shape;
mod squash;
mod step;
#[cfg(test)]
mod tests;

pub use aligned::{Candidate, LANDING_TOLERANCE, Pick, candidate_lines, readings};
pub use crease_pattern::{Crease, CreaseKind, Landmark, LandmarkKind};
pub use cut::Flap;
pub use error::{FoldError, FoldFailure, Unaligned, WhyNoSpine};
pub use geometry::{EdgeKind, Panel, PanelError, PaperSide, PlaneGeometry};
pub use mirror::{Asymmetry, NoPartner, PairError, PairFold, Symmetry, fold_pair, partner, partner_bend, symmetry};
pub use moves::{
    Move, MoveError, MoveFailure, MoveFold, RefusedMove, Run, Squash, SquashStep, Unit, fold_move, fold_moves, move_of,
    regrouped, run, steps_of, total_steps, ungrouped, with_mirror,
};
pub use packet::{Facet, Layer, Packet, ViewFrom};
pub use paper::{Paper, PaperError, SheetSize};
pub use pile::ThickestPlace;
pub use place::{Location, Mark};
pub use preset::{ParseError, PlaneKind, Preset, parse_program};
pub use program::{
    Alignment, Alignments, AlignmentsError, Bend, Direction, FlapChoice, FoldProgram, HingeAngle, LineError, LineSpec,
    MAX_FREE_DISTANCE, MirrorLine, NoSuchStep, Orientation, PaperPoint, ProgramError, ReverseWay, SamePoint, Segment,
    Shape, Step, Up,
};
pub use shape::{ShapeError, shape};
pub use squash::{SquashError, SquashFold, StepRefused, squash};
pub use step::{
    BuildError, MovingPiece, Preview, ResolvedLine, build, flaps, fold, fold_step, preview_step, resolve_line,
};
