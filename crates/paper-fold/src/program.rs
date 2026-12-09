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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlapChoice {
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bend {
    pub line: LineSpec,
    pub direction: Direction,
    pub angle: Angle,
}

/// How the flat packet is opened into a 3D plane (decision D9).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Shape {
    pub hinges: Vec<HingeAngle>,
    pub bends: Vec<Bend>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoldProgram {
    pub paper: Paper,
    pub steps: Vec<Step>,
    pub shape: Shape,
}
