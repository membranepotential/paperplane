//! Where the lines of a pair of alignments lie on a packet (D108), and
//! which of them a step takes. Also what the fold screen asks:
//! [`readings`] of the player's picks, and the [`candidate_lines`] of a
//! pair.
//!
//! Of several lines, a step takes the one whose moving feature lands
//! nearest to the place its spec stores
//! ([`LineSpec::Aligned`](crate::LineSpec::Aligned)), never the n-th of a
//! list: a candidate that comes or goes leaves the others' specs as they
//! were.

mod roots;
mod solve;
#[cfg(test)]
mod tests;

use paper_geom::Line2;

use crate::detail::{FINEST_DETAIL, place};
use crate::{Alignment, Alignments, Facet, FoldError, Packet, PaperPoint, Segment, Unaligned};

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
    ///
    /// For two incidences (O6), the landing on the first segment of the
    /// pair's fixed order.
    pub lands: PaperPoint,
    /// For two incidences (O6), the landing on the second segment, written
    /// the same way. A stored landing may name either: the mirror image of
    /// a pair can swap which incidence comes first in the fixed order, and
    /// the image of a landing then lies on the second segment (R25).
    also_lands: Option<PaperPoint>,
}

impl Candidate {
    /// How far the nearest landing of this line lies from `lands`, on the
    /// sheet.
    fn distance(&self, lands: PaperPoint) -> f64 {
        let to = |landing: PaperPoint| landing.0.distance(lands.0);
        self.also_lands.map_or(to(self.lands), |also| to(self.lands).min(to(also)))
    }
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
    solve::candidates(pair.pair(), |point| place(facets, point), |segment| solve::pieces(facets, segment))
}

/// How far from the stored landing a candidate's moving feature may land,
/// in metres: a millimetre. Earlier steps can be edited and move the
/// features of a later step; a landing that moves by more than this is a
/// different fold, and the step is refused rather than folded elsewhere.
/// The solutions of one pair usually land centimetres apart on a sheet of
/// A4. Near a double root they do not: there an edit can move a step to
/// the neighbouring solution without an error, since both land within a
/// millimetre (R25). Landings can also move about five times as far as the
/// features that an edit moves.
pub const LANDING_TOLERANCE: f64 = 1e-3;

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
        candidates.iter().map(|candidate| (candidate.distance(lands), candidate)).collect();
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
