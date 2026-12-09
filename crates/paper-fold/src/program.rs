//! The fold program: everything the player decided. It is the only stored
//! state of a plane (decision D6); everything else is computed from it.

use paper_geom::{Angle, DVec2};
use serde::{Deserialize, Serialize};

use crate::Paper;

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
    /// The fold that puts the edge through the `moving` points onto the edge
    /// through the `target` points.
    EdgeOnto { moving: (PaperPoint, PaperPoint), target: (PaperPoint, PaperPoint) },
    /// A line drawn freely, in packet coordinates.
    Free { point: DVec2, direction: Angle },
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
