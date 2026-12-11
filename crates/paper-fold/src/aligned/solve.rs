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

use paper_geom::{DVec2, LENGTH_EPS, Line2};

use super::Candidate;
use super::roots::{Cubic, roots_in};
use crate::detail::{FINEST_DETAIL, PARALLEL_SINE};
use crate::program::{Incidence, Mover, Pair};
use crate::{FoldError, PaperPoint, Segment, Unaligned};

/// The candidate lines of `pair`, with `place` giving where a point of the
/// paper lies on the packet.
pub(super) fn candidates(
    pair: &Pair,
    place: impl Fn(PaperPoint) -> Result<DVec2, FoldError>,
) -> Result<Vec<Candidate>, FoldError> {
    match *pair {
        Pair::O4 { on_fold, onto_itself } => {
            let (pivot, track) = (place(on_fold)?, Track::place(onto_itself, &place)?);
            let line = Line2::new(pivot, track.normal()).ok_or(FoldError::LineUndefined)?;
            // No feature moves, so both sides are candidates: each lays one
            // part of the segment onto the other.
            Ok([line, line.reversed()]
                .into_iter()
                .filter_map(|line| Some(Candidate { lands: track.staying_end(&line)?, line, also_lands: None }))
                .collect())
        }
        Pair::O5 { on_fold, incidence } => {
            let (pivot, hit) = (place(on_fold)?, Hit::place(incidence, &place)?);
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
            hit.solve(poly, miss, |line, s| Some(Candidate { line, lands: hit.track.on_paper(s), also_lands: None }))
        }
        Pair::O6(first, second) => {
            let (hit, other) = (Hit::place(first, &place)?, Hit::place(second, &place)?);
            let miss = |line: &Line2| other.track.offset(line.reflect(other.point));
            hit.solve(hit.cubic_onto(&other), miss, |line, s| {
                let also_lands = other.landing(&line)?;
                Some(Candidate { line, lands: hit.track.on_paper(s), also_lands: Some(also_lands) })
            })
        }
        Pair::O7 { onto_itself, incidence } => {
            let (track, hit) = (Track::place(onto_itself, &place)?, Hit::place(incidence, &place)?);
            let (along, toward) = (hit.track.along, track.along);
            if along.perp_dot(toward).abs() < PARALLEL_SINE {
                return Err(FoldError::Unaligned(Unaligned::Parallel));
            }
            // The fold lies at a right angle to the segment where the point
            // moves along it: where `c(s) − point` is parallel to it.
            let poly = Cubic([(hit.track.from - hit.point).perp_dot(toward), along.perp_dot(toward), 0.0, 0.0]);
            // How far the far end of the segment would leave its line.
            let miss = |line: &Line2| track.length * line.dir().dot(toward);
            hit.solve(poly, miss, |line, _| {
                Some(Candidate { lands: track.staying_end(&line)?, line, also_lands: None })
            })
        }
    }
}

/// A segment as it lies on the packet. Positions `s` along it are measured
/// from its first end, in metres.
struct Track {
    ends: (PaperPoint, PaperPoint),
    from: DVec2,
    /// Unit length.
    along: DVec2,
    length: f64,
}

impl Track {
    fn place(segment: Segment, place: &impl Fn(PaperPoint) -> Result<DVec2, FoldError>) -> Result<Track, FoldError> {
        let ends = segment.ends();
        let (from, to) = (place(ends.0)?, place(ends.1)?);
        let length = from.distance(to);
        if length < LENGTH_EPS {
            // Two points of the paper that lie on each other in the packet.
            return Err(FoldError::LineUndefined);
        }
        Ok(Track { ends, from, along: (to - from) / length, length })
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

    /// The end of the segment that stays when `line` folds it onto itself:
    /// the one farther right. `None` if the line does not cross the segment.
    fn staying_end(&self, line: &Line2) -> Option<PaperPoint> {
        let across = line.left_normal().dot(self.along);
        if across.abs() < PARALLEL_SINE {
            return None;
        }
        let crossing = -line.signed_distance(self.from) / across;
        let first_stays = line.signed_distance(self.from) <= line.signed_distance(self.at(self.length));
        self.holds(crossing).then_some(if first_stays { self.ends.0 } else { self.ends.1 })
    }
}

/// An incidence with its features placed on the packet.
struct Hit {
    point: DVec2,
    track: Track,
    moves: Mover,
}

impl Hit {
    fn place(incidence: Incidence, place: &impl Fn(PaperPoint) -> Result<DVec2, FoldError>) -> Result<Hit, FoldError> {
        Ok(Hit { point: place(incidence.point)?, track: Track::place(incidence.line, place)?, moves: incidence.moves })
    }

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
