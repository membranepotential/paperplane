//! The alignments of a fold line (D108): what a line of two alignments
//! stores in a fold program. Lang's list of alignments (*Origami and
//! Geometric Constructions*, pp. 43–45, tables 9 to 12) gives four that use
//! one of the line's two degrees of freedom each; [`Alignments`] holds a
//! pair of them and refuses, when it is built, every pair that cannot fix a
//! line or that another [`LineSpec`](crate::LineSpec) variant already
//! spells. Where the lines of a pair lie on a packet is the job of the
//! module `aligned`.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use super::PaperPoint;

/// A straight line of the paper between two of its points: an edge, a
/// crease, or any two points the player picked. An alignment uses it as a
/// segment, not as an infinite line: a point lands on it only between its
/// ends, and a fold folds it onto itself only where it crosses it.
///
/// The order of the two points does not matter: `Segment::new(a, b)` and
/// `Segment::new(b, a)` are equal, and a file may write them either way.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "(PaperPoint, PaperPoint)", into = "(PaperPoint, PaperPoint)")]
pub struct Segment {
    /// In the order of [`by_coordinates`].
    ends: (PaperPoint, PaperPoint),
}

/// The two points of a [`Segment`] are the same point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the two points of a line are the same point")]
pub struct SamePoint;

impl Segment {
    /// The segment between two points of the paper. Refuses two equal points.
    pub fn new(a: PaperPoint, b: PaperPoint) -> Result<Segment, SamePoint> {
        if a == b {
            return Err(SamePoint);
        }
        Ok(Segment { ends: if by_coordinates(&a, &b) == Ordering::Greater { (b, a) } else { (a, b) } })
    }

    /// The two ends, in an order that does not depend on how the segment
    /// was written.
    pub fn ends(&self) -> (PaperPoint, PaperPoint) {
        self.ends
    }
}

impl TryFrom<(PaperPoint, PaperPoint)> for Segment {
    type Error = SamePoint;

    fn try_from((a, b): (PaperPoint, PaperPoint)) -> Result<Self, SamePoint> {
        Segment::new(a, b)
    }
}

impl From<Segment> for (PaperPoint, PaperPoint) {
    fn from(segment: Segment) -> Self {
        segment.ends
    }
}

/// One condition on a fold line that uses one of its two degrees of
/// freedom (Lang, tables 9 and 10). "Onto" alignments name the feature that
/// moves: it lies on the moving side of the line, the left one (D7).
///
/// The two that use both degrees of freedom are line constructions of their
/// own: a point onto a point is [`LineSpec::PointOnto`](crate::LineSpec::PointOnto), a line onto a line
/// [`LineSpec::EdgeOnto`](crate::LineSpec::EdgeOnto).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Alignment {
    /// The fold passes through the point.
    OnFold(PaperPoint),
    /// The fold lays the segment onto its own line: it crosses the segment
    /// at a right angle.
    LineOntoItself(Segment),
    /// The point moves and lands on the segment, which stays.
    PointOntoLine { point: PaperPoint, line: Segment },
    /// The segment moves and passes through the point, which stays.
    LineOntoPoint { line: Segment, point: PaperPoint },
}

/// Which feature of a point-and-line alignment moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mover {
    Point,
    Line,
}

/// "A point onto a line" or "a line onto a point". Both state the same
/// equation: the fold's image of the point lies on the line (Lang, p. 43,
/// equation 53). They differ in which side of the fold moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Incidence {
    pub point: PaperPoint,
    pub line: Segment,
    pub moves: Mover,
}

impl Incidence {
    fn alignment(self) -> Alignment {
        let Incidence { point, line, moves } = self;
        match moves {
            Mover::Point => Alignment::PointOntoLine { point, line },
            Mover::Line => Alignment::LineOntoPoint { line, point },
        }
    }
}

/// The four pairs of Lang's table 12 that fix a line and have no other
/// spelling. Each variant names the axiom it gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pair {
    /// A point on the fold and a line onto itself: the line through the
    /// point at a right angle to the segment.
    O4 { on_fold: PaperPoint, onto_itself: Segment },
    /// A point on the fold and a point onto a line (or a line onto a
    /// point): up to two lines.
    O5 { on_fold: PaperPoint, incidence: Incidence },
    /// Two incidences: up to three lines, the roots of a cubic. The first
    /// is the smaller in the order of [`Alignments::new`].
    O6(Incidence, Incidence),
    /// A line onto itself and an incidence: one line, or none if the two
    /// segments are parallel.
    O7 { onto_itself: Segment, incidence: Incidence },
}

/// Two alignments that fix a fold line (D108). Built only by
/// [`Alignments::new`], which refuses every pair that cannot, so a file
/// cannot hold one either.
///
/// One pair has one value: the two alignments are kept in a fixed order,
/// and each segment's points too, so equal constructions compare equal
/// however they were written.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "(Alignment, Alignment)", into = "(Alignment, Alignment)")]
pub struct Alignments {
    pair: Pair,
}

/// Why two alignments fix no line, whatever the packet. A pair that could
/// fix a line can still fail on a packet; that is a
/// [`FoldError::Unaligned`].
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum AlignmentsError {
    /// The line through two points is [`LineSpec::Through`](crate::LineSpec::Through) (axiom O1).
    #[error("two points on the fold: that is the line through two points")]
    TwoPointsOnFold,
    /// Two lines each onto itself: no fold does both unless the lines are
    /// parallel, and then every fold at a right angle to them does (Lang,
    /// p. 45).
    #[error("two lines each onto itself fix no fold line")]
    TwoLinesOntoThemselves,
    /// Both alignments use this point. The pair is then one condition (the
    /// same alignment twice, or a point and a line written once as "point
    /// onto line" and once as "line onto point"), a contradiction (a point
    /// on the fold does not move, so it cannot land anywhere), or another
    /// spelling of "point onto point" (one point onto two lines lands where
    /// they cross).
    #[error("both alignments use the point ({}, {})", .0.0.x, .0.0.y)]
    SharedPoint(PaperPoint),
    /// Both alignments use this segment. Two points onto one line is
    /// another spelling of "line onto line", and a point onto a line that
    /// the fold lays onto itself lands there only if it lay there already.
    #[error("both alignments use the same line")]
    SharedLine(Segment),
}

impl Alignments {
    /// The pair of `a` and `b`, in either order.
    pub fn new(a: Alignment, b: Alignment) -> Result<Alignments, AlignmentsError> {
        use Feature::{OnFold, OntoItself, Touches};
        let pair = match (Feature::of(a), Feature::of(b)) {
            (OnFold(_), OnFold(_)) => return Err(AlignmentsError::TwoPointsOnFold),
            (OntoItself(_), OntoItself(_)) => return Err(AlignmentsError::TwoLinesOntoThemselves),
            (OnFold(on_fold), OntoItself(onto_itself)) | (OntoItself(onto_itself), OnFold(on_fold)) => {
                Pair::O4 { on_fold, onto_itself }
            }
            (OnFold(on_fold), Touches(incidence)) | (Touches(incidence), OnFold(on_fold)) => {
                Pair::O5 { on_fold, incidence }
            }
            (OntoItself(onto_itself), Touches(incidence)) | (Touches(incidence), OntoItself(onto_itself)) => {
                Pair::O7 { onto_itself, incidence }
            }
            (Touches(first), Touches(second)) if by_alignment(&first, &second) == Ordering::Greater => {
                Pair::O6(second, first)
            }
            (Touches(first), Touches(second)) => Pair::O6(first, second),
        };
        let (points, lines) = pair.features();
        if let [a, b] = points.as_slice()
            && a == b
        {
            return Err(AlignmentsError::SharedPoint(*a));
        }
        if let [a, b] = lines.as_slice()
            && a == b
        {
            return Err(AlignmentsError::SharedLine(*a));
        }
        Ok(Alignments { pair })
    }

    /// The pair sorted by the axiom it gives, for the solver.
    pub(crate) fn pair(&self) -> &Pair {
        &self.pair
    }

    /// The two alignments, in the fixed order.
    pub fn alignments(&self) -> (Alignment, Alignment) {
        match self.pair {
            Pair::O4 { on_fold, onto_itself } => (Alignment::OnFold(on_fold), Alignment::LineOntoItself(onto_itself)),
            Pair::O5 { on_fold, incidence } => (Alignment::OnFold(on_fold), incidence.alignment()),
            Pair::O6(first, second) => (first.alignment(), second.alignment()),
            Pair::O7 { onto_itself, incidence } => (Alignment::LineOntoItself(onto_itself), incidence.alignment()),
        }
    }

    /// Every point of the paper that the pair names, the ends of its
    /// segments included.
    pub fn points(&self) -> Vec<PaperPoint> {
        let (points, lines) = self.pair.features();
        points.into_iter().chain(lines.iter().flat_map(|line| [line.ends.0, line.ends.1])).collect()
    }

    /// The same pair with every point moved by `image`, for the mirror
    /// image of a construction. `None` if two points it keeps apart become
    /// one.
    pub(crate) fn mapped(&self, image: impl Fn(PaperPoint) -> PaperPoint) -> Option<Alignments> {
        let line = |segment: Segment| Segment::new(image(segment.ends.0), image(segment.ends.1)).ok();
        let map = |alignment: Alignment| {
            Some(match alignment {
                Alignment::OnFold(point) => Alignment::OnFold(image(point)),
                Alignment::LineOntoItself(segment) => Alignment::LineOntoItself(line(segment)?),
                Alignment::PointOntoLine { point, line: segment } => {
                    Alignment::PointOntoLine { point: image(point), line: line(segment)? }
                }
                Alignment::LineOntoPoint { line: segment, point } => {
                    Alignment::LineOntoPoint { line: line(segment)?, point: image(point) }
                }
            })
        };
        let (a, b) = self.alignments();
        Alignments::new(map(a)?, map(b)?).ok()
    }
}

impl TryFrom<(Alignment, Alignment)> for Alignments {
    type Error = AlignmentsError;

    fn try_from((a, b): (Alignment, Alignment)) -> Result<Self, AlignmentsError> {
        Alignments::new(a, b)
    }
}

impl From<Alignments> for (Alignment, Alignment) {
    fn from(pair: Alignments) -> Self {
        pair.alignments()
    }
}

/// An alignment sorted by what it asks of the line.
enum Feature {
    OnFold(PaperPoint),
    OntoItself(Segment),
    Touches(Incidence),
}

impl Feature {
    fn of(alignment: Alignment) -> Feature {
        match alignment {
            Alignment::OnFold(point) => Feature::OnFold(point),
            Alignment::LineOntoItself(line) => Feature::OntoItself(line),
            Alignment::PointOntoLine { point, line } => {
                Feature::Touches(Incidence { point, line, moves: Mover::Point })
            }
            Alignment::LineOntoPoint { line, point } => Feature::Touches(Incidence { point, line, moves: Mover::Line }),
        }
    }
}

impl Pair {
    /// The points and the segments that the alignments use as features.
    fn features(&self) -> (Vec<PaperPoint>, Vec<Segment>) {
        match *self {
            Pair::O4 { on_fold, onto_itself } => (vec![on_fold], vec![onto_itself]),
            Pair::O5 { on_fold, incidence } => (vec![on_fold, incidence.point], vec![incidence.line]),
            Pair::O6(first, second) => (vec![first.point, second.point], vec![first.line, second.line]),
            Pair::O7 { onto_itself, incidence } => (vec![incidence.point], vec![onto_itself, incidence.line]),
        }
    }
}

/// A total order of points: by `x`, then by `y`.
fn by_coordinates(a: &PaperPoint, b: &PaperPoint) -> Ordering {
    a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y))
}

/// A total order of incidences: "point onto line" first, then by point,
/// then by segment.
fn by_alignment(a: &Incidence, b: &Incidence) -> Ordering {
    let rank = |moves: Mover| match moves {
        Mover::Point => 0,
        Mover::Line => 1,
    };
    rank(a.moves)
        .cmp(&rank(b.moves))
        .then(by_coordinates(&a.point, &b.point))
        .then(by_coordinates(&a.line.ends.0, &b.line.ends.0))
        .then(by_coordinates(&a.line.ends.1, &b.line.ends.1))
}
