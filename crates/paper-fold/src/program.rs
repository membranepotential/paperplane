//! The fold program: everything the player decided. It is the only stored
//! state of a plane (decision D6); everything else is computed from it.
//! Also [`Motion`], the kind of move of a step that moves paper, which the
//! engine keeps apart from the step's line and flaps.

use paper_geom::{Angle, DVec2, Line2};
use serde::{Deserialize, Serialize};

use crate::{Paper, PaperError, SheetSize};

mod alignments;

pub use alignments::{Alignment, Alignments, AlignmentsError, SamePoint, Segment};
pub(crate) use alignments::{Incidence, Mover, Pair};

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
    /// The fold that meets two alignments of one equation each (D108):
    /// Huzita–Justin axioms O4 to O7. A pair can give several lines; the
    /// step takes the one whose moving feature lands nearest to `lands`
    /// (see [`crate::Candidate::lands`]), within
    /// [`crate::LANDING_TOLERANCE`].
    Aligned { pair: Alignments, lands: PaperPoint },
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
            LineSpec::Aligned { pair, lands } => pair.points().into_iter().chain([lands]).try_for_each(on_sheet),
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

/// Which way the tip of a reverse fold goes (D44).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReverseWay {
    /// The tip is pushed in between the two layers of the flap.
    Inside,
    /// The tip is opened and wrapped around the outside of the two layers.
    Outside,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// Fold and unfold again. Leaves a guide line and changes nothing else.
    Crease(LineSpec),
    /// Fold flaps by 180° and press them flat. They land outside all paper:
    /// on top of it (valley) or under it (mountain).
    Fold { line: LineSpec, direction: Direction, flaps: FlapChoice },
    /// Fold flaps by 180° into a pocket (D43). They land right on the paper
    /// they hang on (valley) or right under it (mountain); the layers that
    /// lie on that paper stay on top of them.
    Tuck { line: LineSpec, direction: Direction, flaps: FlapChoice },
    /// Reverse the tip of a flap that is folded onto itself along a spine
    /// (D44). The two layers of the tip turn opposite ways, each against its
    /// own layer, so the tip goes between the layers or around them.
    ///
    /// `spine` names the spine by a point of the paper on it (D110). It is
    /// needed only where the tip can open at more than one place between
    /// its layers; without it such a tip is refused, and the refusal lists
    /// the places. A file may leave it out.
    Reverse {
        line: LineSpec,
        way: ReverseWay,
        flaps: FlapChoice,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spine: Option<PaperPoint>,
    },
}

impl Step {
    /// The line of the step.
    pub fn line(&self) -> &LineSpec {
        match self {
            Step::Crease(line) | Step::Fold { line, .. } | Step::Tuck { line, .. } | Step::Reverse { line, .. } => line,
        }
    }

    /// The point that names the spine of a reverse fold, if the step has one.
    pub fn spine(&self) -> Option<PaperPoint> {
        match self {
            Step::Reverse { spine, .. } => *spine,
            Step::Crease(_) | Step::Fold { .. } | Step::Tuck { .. } => None,
        }
    }

    /// True for every step that moves paper: all but a crease.
    pub fn is_fold(&self) -> bool {
        !matches!(self, Step::Crease(_))
    }
}

/// How a fold step moves its paper: the three kinds of step that move
/// paper, without their line and flaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    Fold(Direction),
    Tuck(Direction),
    Reverse(ReverseWay),
}

impl Motion {
    /// The motion of a step and its choice of flaps. `None` for a crease
    /// step, which moves nothing.
    pub fn of(step: &Step) -> Option<(Motion, &FlapChoice)> {
        match step {
            Step::Crease(_) => None,
            Step::Fold { direction, flaps, .. } => Some((Motion::Fold(*direction), flaps)),
            Step::Tuck { direction, flaps, .. } => Some((Motion::Tuck(*direction), flaps)),
            Step::Reverse { way, flaps, .. } => Some((Motion::Reverse(*way), flaps)),
        }
    }

    /// The step that moves paper this way. A reverse fold names no spine.
    pub fn step(self, line: LineSpec, flaps: FlapChoice) -> Step {
        match self {
            Motion::Fold(direction) => Step::Fold { line, direction, flaps },
            Motion::Tuck(direction) => Step::Tuck { line, direction, flaps },
            Motion::Reverse(way) => Step::Reverse { line, way, flaps, spine: None },
        }
    }

    /// True if both are the same kind of move, folded either way: a tuck is
    /// no partner of a fold, which lies elsewhere in the layers (D45).
    pub fn same_kind(self, other: Motion) -> bool {
        match (self, other) {
            (Motion::Fold(_), Motion::Fold(_)) | (Motion::Tuck(_), Motion::Tuck(_)) => true,
            (Motion::Reverse(a), Motion::Reverse(b)) => a == b,
            _ => false,
        }
    }

    /// The same move seen from the other side of the paper: a fold or tuck
    /// turns the other way. Inside and outside look the same from either
    /// side, so a reverse fold stays as it is.
    pub fn turned_over(self) -> Motion {
        let other = |direction| match direction {
            Direction::Valley => Direction::Mountain,
            Direction::Mountain => Direction::Valley,
        };
        match self {
            Motion::Fold(direction) => Motion::Fold(other(direction)),
            Motion::Tuck(direction) => Motion::Tuck(other(direction)),
            Motion::Reverse(way) => Motion::Reverse(way),
        }
    }
}

/// Opens the fold made by one step to an angle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HingeAngle {
    /// Position of the step in [`FoldProgram::steps`]. It must be a step
    /// that moves paper ([`Step::is_fold`]); a reverse fold is accepted and
    /// refused as locked when opened (D45).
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
    /// Any other direction, for a plane whose two halves mirror across no
    /// plane of the packet, such as one whose centre fold stands open.
    ///
    /// Start from [`Up::TowardViewer`]. `pitch` lifts the nose out of the
    /// packet toward the viewer. `roll` then turns the plane about its
    /// nose, so that up leans to the left of the axis. Without pitch, a
    /// roll of 90° is [`Up::LeftOfAxis`], of -90° [`Up::RightOfAxis`] and
    /// of 180° [`Up::AwayFromViewer`].
    Turned {
        pitch: Angle,
        roll: Angle,
    },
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

/// The line on the paper that the two halves of a plane mirror across
/// (decision D19).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum MirrorLine {
    /// The centre line of the sheet that runs along its longer side.
    #[default]
    LongCentreLine,
    /// The line through two points of the paper: a crease that the player
    /// chose.
    Through(PaperPoint, PaperPoint),
}

impl MirrorLine {
    fn is_long_centre_line(&self) -> bool {
        *self == MirrorLine::LongCentreLine
    }

    /// The line on the unfolded sheet. `None` if its two points coincide.
    pub fn on_paper(&self, paper: &Paper) -> Option<Line2> {
        let SheetSize { width, height } = paper.size;
        match *self {
            MirrorLine::LongCentreLine if width > height => Line2::new(DVec2::new(0.0, height / 2.0), DVec2::X),
            MirrorLine::LongCentreLine => Line2::new(DVec2::new(width / 2.0, 0.0), DVec2::Y),
            MirrorLine::Through(PaperPoint(from), PaperPoint(to)) => Line2::through(from, to),
        }
    }
}

/// A fold program. A file without `mirror` has the long centre line of the
/// sheet as its mirror line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoldProgram {
    pub paper: Paper,
    pub steps: Vec<Step>,
    pub shape: Shape,
    #[serde(default, skip_serializing_if = "MirrorLine::is_long_centre_line")]
    pub mirror: MirrorLine,
}

/// An edit names a step that the program does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("there is no step {step}: the program has {steps} steps")]
pub struct NoSuchStep {
    pub step: usize,
    pub steps: usize,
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
    #[error("the mirror line: {0}")]
    MirrorLine(LineError),
    #[error("the two points of the mirror line coincide")]
    NoMirrorLine,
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
            item.line().validate(&self.paper).map_err(|error| ProgramError::Step { step, error })?;
            if let Some(PaperPoint(spine)) = item.spine().filter(|spine| !self.paper.contains(spine.0)) {
                return Err(ProgramError::Step { step, error: LineError::PointOffSheet { x: spine.x, y: spine.y } });
            }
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
        self.shape.orientation.axis.validate(&self.paper).map_err(ProgramError::Orientation)?;
        if let Up::Turned { pitch, roll } = self.shape.orientation.up
            && !(pitch.radians().is_finite() && roll.radians().is_finite())
        {
            return Err(ProgramError::Orientation(LineError::DirectionNotFinite));
        }
        if let MirrorLine::Through(from, to) = self.mirror {
            LineSpec::Through(from, to).validate(&self.paper).map_err(ProgramError::MirrorLine)?;
        }
        self.mirror.on_paper(&self.paper).map(|_| ()).ok_or(ProgramError::NoMirrorLine)
    }

    /// Puts `step` at position `at` and moves the later steps one position
    /// on. The hinges of the shape go with their folds: a hinge of a moved
    /// step names its new position.
    ///
    /// The bends and the axis of the shape are constructions on the paper
    /// and stay as they are. Whether the later steps, the hinges and the
    /// bends still work on the changed packet is found by folding and
    /// shaping the program again.
    pub fn insert_step(&mut self, at: usize, step: Step) -> Result<(), NoSuchStep> {
        if at > self.steps.len() {
            return Err(NoSuchStep { step: at, steps: self.steps.len() });
        }
        self.steps.insert(at, step);
        self.move_hinges(|hinge| Some(if hinge >= at { hinge + 1 } else { hinge }));
        Ok(())
    }

    /// Takes out the step at position `at` and moves the later steps one
    /// position back. Returns the hinge of the removed step, if the shape
    /// opened it: it is dropped. The other hinges go with their folds.
    pub fn remove_step(&mut self, at: usize) -> Result<Vec<HingeAngle>, NoSuchStep> {
        self.step_exists(at)?;
        self.steps.remove(at);
        Ok(self.move_hinges(|hinge| match hinge.cmp(&at) {
            std::cmp::Ordering::Less => Some(hinge),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(hinge - 1),
        }))
    }

    /// Puts `step` in the place of the step at position `at`. A hinge of
    /// that step stays if the new step moves paper too (a fold, tuck or
    /// reverse fold): the player moved the line of the fold. Returns the
    /// hinge if it is dropped, because the new step is a crease.
    pub fn replace_step(&mut self, at: usize, step: Step) -> Result<Vec<HingeAngle>, NoSuchStep> {
        self.step_exists(at)?;
        let is_fold = step.is_fold();
        self.steps[at] = step;
        Ok(self.move_hinges(|hinge| if hinge == at && !is_fold { None } else { Some(hinge) }))
    }

    /// Keeps the first `len` steps, for undo. Returns the hinges of the
    /// steps that are gone: they are dropped.
    pub fn truncate_steps(&mut self, len: usize) -> Vec<HingeAngle> {
        self.steps.truncate(len);
        self.move_hinges(|hinge| if hinge < len { Some(hinge) } else { None })
    }

    fn step_exists(&self, step: usize) -> Result<(), NoSuchStep> {
        if step < self.steps.len() { Ok(()) } else { Err(NoSuchStep { step, steps: self.steps.len() }) }
    }

    /// Gives every hinge the new position of its step, and takes out and
    /// returns the hinges whose step has none.
    fn move_hinges(&mut self, new_position: impl Fn(usize) -> Option<usize>) -> Vec<HingeAngle> {
        let (kept, dropped): (Vec<HingeAngle>, Vec<HingeAngle>) =
            self.shape.hinges.iter().partition(|hinge| new_position(hinge.step).is_some());
        self.shape.hinges = kept
            .into_iter()
            .filter_map(|hinge| Some(HingeAngle { step: new_position(hinge.step)?, ..hinge }))
            .collect();
        dropped
    }
}
