//! Fold lines fixed by two alignments of one equation each (D108): the
//! Huzita–Justin axioms O4 to O7, spelled as pairs from Lang's list of
//! alignments (*Origami and Geometric Constructions*, pp. 43–45, tables 9
//! to 12).
//!
//! A fold line has two degrees of freedom. "A point on the fold", "a point
//! onto a line", "a line onto a point" and "a line onto itself" each use
//! one, so two of them fix the line, up to a few solutions. [`Alignments`]
//! holds such a pair and refuses, when it is built, every pair that cannot
//! fix a line or that another [`LineSpec`](crate::LineSpec) variant already spells. A pair
//! can still fail on a given packet (parallel or degenerate features); that
//! is found when the line is resolved and refused as
//! [`FoldError::Unaligned`].
//!
//! Of several lines, a step takes the one whose moving feature lands
//! nearest to the place its spec stores ([`LineSpec::Aligned`](crate::LineSpec::Aligned)), never the
//! n-th of a list: a candidate that comes or goes leaves the others' specs
//! as they were.

mod roots;
mod solve;
#[cfg(test)]
mod tests;

use std::cmp::Ordering;

use paper_geom::Line2;
use serde::{Deserialize, Serialize};

use crate::construction::place;
use crate::detail::FINEST_DETAIL;
use crate::{Facet, FoldError, Packet, PaperPoint};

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
enum Mover {
    Point,
    Line,
}

/// "A point onto a line" or "a line onto a point". Both state the same
/// equation: the fold's image of the point lies on the line (Lang, p. 43,
/// equation 53). They differ in which side of the fold moves.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Incidence {
    point: PaperPoint,
    line: Segment,
    moves: Mover,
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
enum Pair {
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

/// What the player picked on the packet, for [`readings`]: a point (a
/// landmark or a point of an edge), or a line (an edge or a crease).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    Point(PaperPoint),
    Line(Segment),
}

/// The pairs of alignments that these picks can mean, each pick used
/// exactly once: a point and a line give O4; two points and a line O5;
/// a point and two lines O7; two points and two lines O6. Each reading of
/// a point and a line as an incidence comes twice, with the point moving
/// and with the line moving. Other picks, and pairs that
/// [`Alignments::new`] refuses (two equal picks), give none. The order of
/// the picks does not matter.
pub fn readings(picks: &[Pick]) -> Vec<Alignments> {
    let points: Vec<PaperPoint> = picks
        .iter()
        .filter_map(|pick| match pick {
            Pick::Point(point) => Some(*point),
            Pick::Line(_) => None,
        })
        .collect();
    let lines: Vec<Segment> = picks
        .iter()
        .filter_map(|pick| match pick {
            Pick::Line(line) => Some(*line),
            Pick::Point(_) => None,
        })
        .collect();
    let incidences = |point, line| [Alignment::PointOntoLine { point, line }, Alignment::LineOntoPoint { line, point }];
    let pairs: Vec<(Alignment, Alignment)> = match (points.as_slice(), lines.as_slice()) {
        (&[point], &[line]) => vec![(Alignment::OnFold(point), Alignment::LineOntoItself(line))],
        (&[p, q], &[line]) => [(p, q), (q, p)]
            .into_iter()
            .flat_map(|(on_fold, moving)| incidences(moving, line).map(|it| (Alignment::OnFold(on_fold), it)))
            .collect(),
        (&[point], &[l, m]) => [(l, m), (m, l)]
            .into_iter()
            .flat_map(|(itself, target)| incidences(point, target).map(|it| (Alignment::LineOntoItself(itself), it)))
            .collect(),
        (&[p, q], &[l, m]) => [((p, l), (q, m)), ((p, m), (q, l))]
            .into_iter()
            .flat_map(|((p1, l1), (p2, l2))| {
                incidences(p1, l1).into_iter().flat_map(move |a| incidences(p2, l2).map(move |b| (a, b)))
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut readings: Vec<Alignments> = Vec::new();
    for pair in pairs.into_iter().filter_map(|(a, b)| Alignments::new(a, b).ok()) {
        if !readings.contains(&pair) {
            readings.push(pair);
        }
    }
    readings
}

/// One line of a pair of alignments on a packet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// The line exactly as the alignments give it. The paper on its left
    /// moves: a moving point or line lies there.
    pub line: Line2,
    /// Where the moving feature lands, as a point of the paper: the value
    /// that [`LineSpec::Aligned`](crate::LineSpec::Aligned) stores to choose this line.
    ///
    /// For a point onto a line (or a line onto a point), the place on the
    /// segment where the point lands (or that lands on the point), written
    /// as the point at the same fraction of the way between the segment's
    /// two points of the paper. For an edge or a crease of one layer that is
    /// the point of the paper there. For a line onto itself without such an
    /// alignment (O4, O7), the end of the segment that stays: the moving
    /// part of the segment lands on the part that ends there.
    pub lands: PaperPoint,
}

/// Every line that the pair gives on the packet, each with the place where
/// its moving feature lands, ordered along the segment the landing lies
/// on. The fold screen shows them and stores the chosen one as
/// `LineSpec::Aligned { pair, lands: candidate.lands }`.
///
/// An empty list: no line meets both alignments on the paper. An error: the
/// features cannot be placed ([`FoldError::LineUndefined`]), or they lie so
/// that the pair fixes no line here ([`Unaligned::Parallel`],
/// [`Unaligned::Dependent`]).
pub fn candidate_lines(packet: &Packet, pair: &Alignments) -> Result<Vec<Candidate>, FoldError> {
    crate::probe::count();
    candidates(packet.facets(), pair)
}

/// [`candidate_lines`] on a list of facets.
fn candidates(facets: &[Facet], pair: &Alignments) -> Result<Vec<Candidate>, FoldError> {
    solve::candidates(&pair.pair, |point| place(facets, point))
}

/// How far from the stored landing a candidate's moving feature may land,
/// in metres: a millimetre. Earlier steps can be edited and move the
/// features of a later step; a landing that moves by more than this is a
/// different fold, and the step is refused rather than folded elsewhere.
/// The solutions of one pair lie centimetres apart on a sheet of A4 except
/// near a double root, so the nearest within a millimetre is the same
/// solution.
pub const LANDING_TOLERANCE: f64 = 1e-3;

/// Why a pair of alignments gives no fold line on this packet (D108).
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum Unaligned {
    /// "A point onto a line" with "a line onto itself" whose two segments
    /// run parallel: the point moves along its target line and never meets
    /// it, or meets it on every such fold.
    #[error("the line that folds onto itself runs parallel to the line the point must reach")]
    Parallel,
    /// The two alignments are one condition on this packet, so every line
    /// of a family meets both: their features lie on each other.
    #[error("the two alignments are one condition here")]
    Dependent,
    /// No line meets both alignments with the moving features on one side
    /// and every landing on its segment.
    #[error("no fold line meets both alignments on the paper")]
    NoLine,
    /// Lines exist, but none lands within [`LANDING_TOLERANCE`] of the
    /// stored place. `nearest` is the nearest landing.
    #[error("no fold line lands within a millimetre of the stored place")]
    NoneNear { nearest: PaperPoint },
    /// Two lines land equally near the stored place, within
    /// [`FINEST_DETAIL`].
    #[error("two fold lines land equally near the stored place")]
    TwoNear,
}

/// The line of `LineSpec::Aligned { pair, lands }` on these facets: the
/// candidate whose moving feature lands nearest to `lands`.
pub(crate) fn aligned_line(facets: &[Facet], pair: &Alignments, lands: PaperPoint) -> Result<Line2, FoldError> {
    let candidates = candidates(facets, pair)?;
    nearest(&candidates, lands).map(|candidate| candidate.line).map_err(FoldError::Unaligned)
}

/// The candidate that lands nearest to `lands`, if it is within
/// [`LANDING_TOLERANCE`] and no other is as near.
fn nearest(candidates: &[Candidate], lands: PaperPoint) -> Result<Candidate, Unaligned> {
    let mut by_distance: Vec<(f64, &Candidate)> =
        candidates.iter().map(|candidate| (candidate.lands.0.distance(lands.0), candidate)).collect();
    by_distance.sort_by(|a, b| a.0.total_cmp(&b.0));
    match by_distance.as_slice() {
        [] => Err(Unaligned::NoLine),
        [(distance, nearest), ..] if *distance > LANDING_TOLERANCE => {
            Err(Unaligned::NoneNear { nearest: nearest.lands })
        }
        [(first, _), (second, _), ..] if second - first < FINEST_DETAIL => Err(Unaligned::TwoNear),
        [(_, nearest), ..] => Ok(**nearest),
    }
}
