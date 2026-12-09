//! The fold program: everything the player decided. It is the only stored
//! state of a plane (decision D6); everything else is computed from it.

use paper_geom::{Angle, DVec2};
use serde::{Deserialize, Serialize};

use crate::{Paper, PaperError};

/// A point on the unfolded sheet, in paper coordinates (metres).
///
/// Fold lines are defined by points on the paper, not by coordinates on the
/// folded packet (decision D7). "The top left corner" stays the same point
/// however the paper was folded before.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PaperPoint(pub DVec2);

/// How a fold line is constructed.
///
/// Every variant yields a directed line on the folded packet. The paper on the
/// **left** of that line is the part that moves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum LineSpec {
    /// The line from the first point to the second, as they lie on the packet.
    Through(PaperPoint, PaperPoint),
    /// The fold that puts `moving` onto `target`.
    PointOnto { moving: PaperPoint, target: PaperPoint },
    /// The fold that puts the edge between the `moving` points onto the line
    /// of the edge between the `target` points, on the part of that line
    /// where the target edge lies. The order of the two points of an edge
    /// does not matter.
    EdgeOnto { moving: (PaperPoint, PaperPoint), target: (PaperPoint, PaperPoint) },
    /// A line drawn freely, in packet coordinates.
    Free { point: DVec2, direction: Angle },
}

/// A [`LineSpec::Free`] line passes through a point at most this far from
/// the origin of the packet, in metres. A packet stays within a few sheet
/// sizes of the origin; far beyond that, coordinates lose the precision that
/// the tolerances of the fold engine assume.
pub const MAX_FREE_DISTANCE: f64 = 1e4;

/// Why a [`LineSpec`] can never give a line, whatever the packet looks like.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum LineError {
    #[error("the point ({x}, {y}) does not lie on the sheet")]
    PointOffSheet { x: f64, y: f64 },
    #[error("the point ({x}, {y}) of a free line lies more than {MAX_FREE_DISTANCE} m from the origin")]
    FreePointTooFar { x: f64, y: f64 },
    #[error("the direction of a free line is not a number")]
    DirectionNotFinite,
}

impl LineSpec {
    /// Checks the numbers of the construction: points of the paper lie on
    /// the sheet, and a free line has a finite point and direction. Whether
    /// the construction gives a line on a given packet is found by
    /// [`crate::resolve_line`].
    pub fn validate(&self, paper: &Paper) -> Result<(), LineError> {
        let on_sheet = |PaperPoint(point): PaperPoint| {
            if paper.contains(point) { Ok(()) } else { Err(LineError::PointOffSheet { x: point.x, y: point.y }) }
        };
        match *self {
            LineSpec::Through(a, b) => on_sheet(a).and(on_sheet(b)),
            LineSpec::PointOnto { moving, target } => on_sheet(moving).and(on_sheet(target)),
            LineSpec::EdgeOnto { moving, target } => {
                [moving.0, moving.1, target.0, target.1].into_iter().try_for_each(on_sheet)
            }
            LineSpec::Free { point, direction } => {
                // A point that is not a number is not near the origin either.
                let near = point.length() <= MAX_FREE_DISTANCE;
                if !near {
                    Err(LineError::FreePointTooFar { x: point.x, y: point.y })
                } else if !direction.radians().is_finite() {
                    Err(LineError::DirectionNotFinite)
                } else {
                    Ok(())
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    /// The flap comes up toward the viewer and lands on top.
    Valley,
    /// The flap goes down away from the viewer and lands underneath.
    Mountain,
}

/// Which flaps on the moving side take part in a fold.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FlapChoice {
    #[default]
    All,
    /// Positions in the list that [`crate::flaps`] returns for the fold line.
    Only(Vec<usize>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// Fold and unfold again. Leaves a guide line and changes nothing else.
    Crease(LineSpec),
    /// Fold flaps by 180° and press them flat.
    Fold { line: LineSpec, direction: Direction, flaps: FlapChoice },
}

/// Opens the fold made by one step to an angle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HingeAngle {
    /// Position of the step in [`FoldProgram::steps`]. It must be a [`Step::Fold`].
    pub step: usize,
    /// 180° is pressed flat, as folded. 0° is fully opened again.
    pub angle: Angle,
}

/// A slight bend along a new line that is never pressed flat, for example the
/// trailing edge of a wing bent up as an elevator.
///
/// The bend is made on the flat packet, before any fold is opened. Its
/// direction refers to the packet: a valley bend lifts the flap toward the
/// viewer. Because the two wings of a plane usually open in opposite
/// directions, an elevator needs one bend per wing, each with its own flap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bend {
    pub line: LineSpec,
    pub direction: Direction,
    /// Between 0° (not bent) and 180°.
    pub angle: Angle,
    /// The flaps on the left of the line that bend, as for a fold step.
    #[serde(default)]
    pub flaps: FlapChoice,
}

/// Which way is up in the finished plane, relative to the flat packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Up {
    /// The side of the packet that faces the viewer while folding, where
    /// valley folds put their flaps. Right for planes whose wings stay in the
    /// plane of the packet.
    TowardViewer,
    AwayFromViewer,
    /// In the plane of the packet, to the left of the axis. Right for planes
    /// with a keel, whose wings are opened out of the packet.
    LeftOfAxis,
    RightOfAxis,
}

/// How the shaped plane sits in the plane frame of [`crate::PlaneGeometry`]:
/// `+x` to the nose, `+y` up, `+z` to the right wing.
///
/// The packet alone does not say where the nose is, so the program states it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Orientation {
    /// A line on the flat packet that points from the tail toward the nose.
    /// The point it is constructed from (the first point of
    /// [`LineSpec::Through`]) becomes the origin of the plane frame.
    pub axis: LineSpec,
    pub up: Up,
}

impl Default for Orientation {
    /// The nose toward `+y` of the unfolded sheet, the front of the sheet up.
    fn default() -> Self {
        Orientation {
            axis: LineSpec::Free { point: DVec2::ZERO, direction: Angle::from_degrees(90.0) },
            up: Up::TowardViewer,
        }
    }
}

/// How the flat packet is opened into a 3D plane (decision D9).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Shape {
    pub hinges: Vec<HingeAngle>,
    pub bends: Vec<Bend>,
    #[serde(default)]
    pub orientation: Orientation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoldProgram {
    pub paper: Paper,
    pub steps: Vec<Step>,
    pub shape: Shape,
}

/// Why a fold program is refused before any step is folded.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ProgramError {
    #[error("the paper: {0}")]
    Paper(#[from] PaperError),
    #[error("{count} steps, hinges and bends are more than the {} allowed", FoldProgram::MAX_ITEMS)]
    TooLong { count: usize },
    #[error("step {step}: {error}")]
    Step { step: usize, error: LineError },
    #[error("the angle of the hinge of step {step} is not a number")]
    HingeAngle { step: usize },
    #[error("bend {bend}: {error}")]
    Bend { bend: usize, error: LineError },
    #[error("the angle of bend {bend} is not a number")]
    BendAngle { bend: usize },
    #[error("the axis of the plane: {0}")]
    Orientation(LineError),
}

impl FoldProgram {
    /// The most steps, hinges and bends together that a program may have.
    /// Real planes need a few dozen; the limit keeps a damaged file from
    /// keeping the engine busy for minutes. The number of facets that the
    /// steps may cut the paper into has its own limit,
    /// [`crate::Packet::MAX_FACETS`].
    pub const MAX_ITEMS: usize = 1000;

    /// Checks every number of the program: the paper is in range, every
    /// point of the paper lies on the sheet, and every free point and every
    /// angle is finite. [`crate::parse_program`] does this for a program
    /// read from text.
    ///
    /// A valid program can still fail to fold or to shape: whether a step is
    /// possible depends on the steps before it, see [`crate::fold`].
    pub fn validate(&self) -> Result<(), ProgramError> {
        self.paper.validate()?;
        let count = self.steps.len() + self.shape.hinges.len() + self.shape.bends.len();
        if count > FoldProgram::MAX_ITEMS {
            return Err(ProgramError::TooLong { count });
        }
        for (step, item) in self.steps.iter().enumerate() {
            let (Step::Crease(line) | Step::Fold { line, .. }) = item;
            line.validate(&self.paper).map_err(|error| ProgramError::Step { step, error })?;
        }
        if let Some(hinge) = self.shape.hinges.iter().find(|hinge| !hinge.angle.radians().is_finite()) {
            return Err(ProgramError::HingeAngle { step: hinge.step });
        }
        for (bend, item) in self.shape.bends.iter().enumerate() {
            item.line.validate(&self.paper).map_err(|error| ProgramError::Bend { bend, error })?;
            if !item.angle.radians().is_finite() {
                return Err(ProgramError::BendAngle { bend });
            }
        }
        self.shape.orientation.axis.validate(&self.paper).map_err(ProgramError::Orientation)
    }
}
