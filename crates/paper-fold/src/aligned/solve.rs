//! The candidate lines of a pair of alignments, with the features placed on
//! the packet.
//!
//! O4 is a formula. O5, O6 and O7 contain an incidence ("a point onto a
//! line" or "a line onto a point"), and all three are solved the same way
//! along its segment: where the point lands, at position `s` along the
//! segment, fixes the fold line (the perpendicular bisector of the point and
//! its landing), and the other alignment holds at the roots of a polynomial
//! in `s`. Each root is checked against the alignments as a fold line, so
//! that every candidate meets both within [`FINEST_DETAIL`] by
//! construction, whatever the numbers did.
//!
//! A segment is a straight line of the paper between two of its points. An
//! earlier fold may have bent it: then it lies on the packet in several
//! pieces ([`pieces`]), and a landing on any of them meets its alignment
//! (D112, "Mirror"). The lines of all pieces together are the candidates.

use paper_geom::{DVec2, LENGTH_EPS, Line2};

use super::Candidate;
use super::roots::{Cubic, roots_in};
use crate::detail::{FINEST_DETAIL, PARALLEL_SINE, place, snapped};
use crate::program::{Incidence, Mover, Pair};
use crate::{Facet, FoldError, PaperPoint, Segment, Unaligned};

/// The candidate lines of `pair`, with `place` giving where a point of the
/// paper lies on the packet and `lay` the pieces in which a segment of the
/// paper lies there ([`pieces`]).
pub(super) fn candidates(
    pair: &Pair,
    place: impl Fn(PaperPoint) -> Result<DVec2, FoldError>,
    lay: impl Fn(Segment) -> Result<Vec<Track>, FoldError>,
) -> Result<Vec<Candidate>, FoldError> {
    let hits = |incidence: Incidence| -> Result<Vec<Hit>, FoldError> {
        let point = place(incidence.point)?;
        Ok(lay(incidence.line)?.into_iter().map(|track| Hit { point, track, moves: incidence.moves }).collect())
    };
    match *pair {
        Pair::O4 { on_fold, onto_itself } => {
            let pivot = place(on_fold)?;
            union(lay(onto_itself)?.iter().map(|track| {
                let line = Line2::new(pivot, track.normal()).ok_or(FoldError::LineUndefined)?;
                // No feature moves, so both sides are candidates: each lays
                // one part of the segment onto the other.
                Ok([line, line.reversed()]
                    .into_iter()
                    .filter_map(|line| Some(Candidate { lands: track.staying_end(&line)?, line, also_lands: None }))
                    .collect())
            }))
        }
        Pair::O5 { on_fold, incidence } => {
            let pivot = place(on_fold)?;
            union(hits(incidence)?.iter().map(|hit| {
                // The pivot lies on the bisector of the point and its landing
                // `c(s)` where it is as far from both: |pivot − c(s)|² − |pivot − point|².
                let to_pivot = pivot - hit.track.from;
                let poly = Cubic([
                    to_pivot.length_squared() - pivot.distance_squared(hit.point),
                    -2.0 * to_pivot.dot(hit.track.along),
                    1.0,
                    0.0,
                ]);
                let miss = |line: &Line2| line.signed_distance(pivot);
                hit.solve(poly, miss, |line, s| {
                    Some(Candidate { line, lands: hit.track.on_paper(s), also_lands: None })
                })
            }))
        }
        Pair::O6(first, second) => {
            let (hits, others) = (hits(first)?, hits(second)?);
            union(hits.iter().flat_map(|hit| {
                others.iter().map(move |other| {
                    let miss = |line: &Line2| other.track.offset(line.reflect(other.point));
                    hit.solve(hit.cubic_onto(other), miss, |line, s| {
                        let also_lands = other.landing(&line)?;
                        Some(Candidate { line, lands: hit.track.on_paper(s), also_lands: Some(also_lands) })
                    })
                })
            }))
        }
        Pair::O7 { onto_itself, incidence } => {
            let (tracks, hits) = (lay(onto_itself)?, hits(incidence)?);
            union(tracks.iter().flat_map(|track| {
                hits.iter().map(move |hit| {
                    let (along, toward) = (hit.track.along, track.along);
                    if along.perp_dot(toward).abs() < PARALLEL_SINE {
                        return Err(FoldError::Unaligned(Unaligned::Parallel));
                    }
                    // The fold lies at a right angle to the segment where the
                    // point moves along it: where `c(s) − point` is parallel to it.
                    let poly = Cubic([(hit.track.from - hit.point).perp_dot(toward), along.perp_dot(toward), 0.0, 0.0]);
                    // How far the far end of the segment would leave its line.
                    let miss = |line: &Line2| track.length * line.dir().dot(toward);
                    hit.solve(poly, miss, |line, _| {
                        Some(Candidate { lands: track.staying_end(&line)?, line, also_lands: None })
                    })
                })
            }))
        }
    }
}

/// The candidates of all pieces together, each line once: where two pieces
/// of a bent segment meet, both find the line that lands there. The error
/// of the first piece if no piece gives an answer.
fn union(found: impl Iterator<Item = Result<Vec<Candidate>, FoldError>>) -> Result<Vec<Candidate>, FoldError> {
    let mut first_error = None;
    let mut all: Option<Vec<Candidate>> = None;
    for result in found {
        match result {
            Ok(candidates) => {
                let all = all.get_or_insert_with(Vec::new);
                for candidate in candidates {
                    if !all.iter().any(|known| same_line(&known.line, &candidate.line)) {
                        all.push(candidate);
                    }
                }
            }
            Err(error) => {
                first_error.get_or_insert(error);
            }
        }
    }
    match (all, first_error) {
        (Some(all), _) => Ok(all),
        (None, Some(error)) => Err(error),
        (None, None) => Ok(Vec::new()),
    }
}

/// Two lines that lie within the finest detail of each other over a metre,
/// with the same side on the left.
fn same_line(a: &Line2, b: &Line2) -> bool {
    a.dir().dot(b.dir()) > 0.0
        && a.signed_distance(b.point()).abs() < FINEST_DETAIL
        && a.signed_distance(b.at(1.0)).abs() < FINEST_DETAIL
}

/// The pieces in which `segment` lies on the packet that `facets` make, in
/// order along it: each a part of the paper line between the segment's two
/// points that lies straight on the packet. Parts of neighbouring facets
/// that lie on one line, end to end, are one piece, so a segment that no
/// fold bent is one piece from end to end. Its points must lie on the
/// paper; a point a hair beside a corner means the corner, as for
/// [`place`].
pub(super) fn pieces(facets: &[Facet], segment: Segment) -> Result<Vec<Track>, FoldError> {
    let (a, b) = segment.ends();
    let (a, b) = (snapped(facets, a), snapped(facets, b));
    place(facets, a)?;
    place(facets, b)?;
    let line = Line2::through(a.0, b.0).ok_or(FoldError::LineUndefined)?;
    let length = line.param(b.0);
    let mut runs: Vec<(f64, f64, &Facet)> = facets
        .iter()
        .filter_map(|facet| {
            let (enter, exit) = facet.outline.line_interval(&line)?;
            let (enter, exit) = (enter.max(0.0), exit.min(length));
            (exit - enter > LENGTH_EPS).then_some((enter, exit, facet))
        })
        .collect();
    runs.sort_by(|x, y| x.0.total_cmp(&y.0));
    // Each piece with the position on the paper line where it starts.
    let mut laid: Vec<(f64, Track)> = Vec::new();
    for (enter, exit, facet) in runs {
        let from = facet.placement.apply(line.at(enter));
        let along = facet.placement.apply_dir(line.dir());
        match laid.last_mut() {
            Some((start, piece))
                if piece.along.dot(along) > 0.0
                    && piece.along.perp_dot(along).abs() < PARALLEL_SINE
                    && piece.at(enter - *start).distance(from) < FINEST_DETAIL =>
            {
                if exit - *start > piece.length {
                    piece.length = exit - *start;
                    piece.ends.1 = PaperPoint(line.at(exit));
                }
            }
            _ => laid.push((
                enter,
                Track {
                    ends: (PaperPoint(line.at(enter)), PaperPoint(line.at(exit))),
                    segment: (a, b),
                    from,
                    along,
                    length: exit - enter,
                },
            )),
        }
    }
    Ok(laid.into_iter().map(|(_, piece)| piece).collect())
}

/// A straight piece of a segment as it lies on the packet. Positions `s`
/// along it are measured from its first end, in metres.
pub(super) struct Track {
    /// Its ends, as points of the paper.
    ends: (PaperPoint, PaperPoint),
    /// The two points of the segment it is a piece of, in the same order.
    segment: (PaperPoint, PaperPoint),
    from: DVec2,
    /// Unit length.
    along: DVec2,
    length: f64,
}

impl Track {
    /// The segment as one piece from the places of its two points, for the
    /// tests that move single points.
    #[cfg(test)]
    pub(super) fn between_ends(
        segment: Segment,
        place: &impl Fn(PaperPoint) -> Result<DVec2, FoldError>,
    ) -> Result<Track, FoldError> {
        let ends = segment.ends();
        let (from, to) = (place(ends.0)?, place(ends.1)?);
        let length = from.distance(to);
        if length < LENGTH_EPS {
            return Err(FoldError::LineUndefined);
        }
        Ok(Track { ends, segment: ends, from, along: (to - from) / length, length })
    }

    fn at(&self, s: f64) -> DVec2 {
        self.from + s * self.along
    }

    /// Unit vector at a right angle to the segment.
    fn normal(&self) -> DVec2 {
        self.along.perp()
    }

    /// Signed distance of a point from the segment's line.
    fn offset(&self, point: DVec2) -> f64 {
        self.normal().dot(point - self.from)
    }

    /// True if position `s` lies on the segment, ends included, within the
    /// finest detail.
    fn holds(&self, s: f64) -> bool {
        (-FINEST_DETAIL..=self.length + FINEST_DETAIL).contains(&s)
    }

    /// Position `s` as a point of the paper: at the same fraction of the
    /// way between the segment's two points of the paper.
    fn on_paper(&self, s: f64) -> PaperPoint {
        let (a, b) = (self.ends.0.0, self.ends.1.0);
        PaperPoint(a + (b - a) * (s / self.length))
    }

    /// The point of the segment that stays when `line` folds it onto
    /// itself: the end farther right, of the whole segment, whichever piece
    /// the line crosses. `None` if the line does not cross this piece.
    fn staying_end(&self, line: &Line2) -> Option<PaperPoint> {
        let across = line.left_normal().dot(self.along);
        if across.abs() < PARALLEL_SINE {
            return None;
        }
        let crossing = -line.signed_distance(self.from) / across;
        let first_stays = line.signed_distance(self.from) <= line.signed_distance(self.at(self.length));
        self.holds(crossing).then_some(if first_stays { self.segment.0 } else { self.segment.1 })
    }
}

/// An incidence with its features placed on the packet.
struct Hit {
    point: DVec2,
    track: Track,
    moves: Mover,
}

impl Hit {
    /// The fold line that lands the point at position `s` of the segment,
    /// with the moving feature on its left. `None` if the point would move
    /// by less than the finest detail: it then stays where it is, and no
    /// side moves.
    fn line_at(&self, s: f64) -> Option<Line2> {
        let landing = self.track.at(s);
        if landing.distance(self.point) < FINEST_DETAIL {
            return None;
        }
        match self.moves {
            Mover::Point => Line2::bisector(self.point, landing),
            Mover::Line => Line2::bisector(landing, self.point),
        }
    }

    /// Where `line` lands this incidence as the second of a pair, as a
    /// point of the paper (see [`Track::on_paper`]). `None` unless the point
    /// moves (or stays, if the line moves) on the side that its alignment
    /// says and its image lies on the segment.
    fn landing(&self, line: &Line2) -> Option<PaperPoint> {
        let side = line.signed_distance(self.point);
        let on_its_side = match self.moves {
            Mover::Point => side > 0.0,
            Mover::Line => side < 0.0,
        };
        let image = line.reflect(self.point);
        let s = self.track.along.dot(image - self.track.from);
        (on_its_side && side.abs() >= FINEST_DETAIL / 2.0 && self.track.holds(s)).then(|| self.track.on_paper(s))
    }

    /// The polynomial in `s` whose roots put the point of `other` onto its
    /// segment's line too (O6). With `w(s) = c(s) − point` and `m(s)` the
    /// middle of the point and its landing, the fold mirrors `other.point`
    /// to `other.point − 2((other.point − m)·w) w / |w|²`. Its offset from
    /// the other line, times `|w|²`, is
    /// `e|w|² − 2(r·w)(n·w) + |w|²(n·w)`, with `e` the offset of
    /// `other.point`, `r = other.point − point` and `n` the other line's
    /// normal: a cubic, since `w` is linear in `s`. Its leading coefficient
    /// is `n·along`, zero for parallel lines; the third root then lies at
    /// infinity, where the fold line would stand at a right angle to this
    /// segment.
    fn cubic_onto(&self, other: &Hit) -> Cubic {
        let along = self.track.along;
        let w = self.track.from - self.point;
        let n = other.track.normal();
        let e = other.track.offset(other.point);
        let r = other.point - self.point;
        // |w|² = w0 + w1·s + s², r·w = r0 + r1·s, n·w = n0 + n1·s.
        let (w0, w1) = (w.length_squared(), 2.0 * w.dot(along));
        let (r0, r1) = (r.dot(w), r.dot(along));
        let (n0, n1) = (n.dot(w), n.dot(along));
        Cubic([
            e * w0 - 2.0 * r0 * n0 + w0 * n0,
            e * w1 - 2.0 * (r0 * n1 + r1 * n0) + w0 * n1 + w1 * n0,
            e - 2.0 * r1 * n1 + w1 * n1 + n0,
            n1,
        ])
    }

    /// The candidates at the roots of `poly` on the segment. `miss` says by
    /// how far a line misses the other alignment, in metres; `finish`
    /// checks the rest of a line at position `s` and gives its candidate.
    fn solve(
        &self,
        poly: Cubic,
        miss: impl Fn(&Line2) -> f64,
        finish: impl Fn(Line2, f64) -> Option<Candidate>,
    ) -> Result<Vec<Candidate>, FoldError> {
        let (lo, hi) = (-FINEST_DETAIL, self.track.length + FINEST_DETAIL);
        let off = |s: f64| self.line_at(s).map(|line| miss(&line).abs());
        // A polynomial of degree three that vanishes at four places
        // vanishes everywhere: the other alignment holds for every landing
        // on the segment. Five samples, since one of them may land the
        // point where it lies.
        let samples: Vec<f64> = (0..5).filter_map(|k| off(lo + (hi - lo) * f64::from(k) / 4.0)).collect();
        if samples.len() >= 4 && samples.iter().all(|&miss| miss <= LENGTH_EPS) {
            return Err(FoldError::Unaligned(Unaligned::Dependent));
        }
        let touches = |s: f64| off(s).is_some_and(|miss| miss <= FINEST_DETAIL);
        Ok(roots_in(&poly, lo, hi, FINEST_DETAIL, touches)
            .into_iter()
            .filter_map(|s| {
                let line = self.line_at(s).filter(|line| miss(line).abs() <= FINEST_DETAIL)?;
                finish(line, s)
            })
            .collect())
    }
}
