//! Tests of D108: what the type refuses, how a line is chosen among
//! several, each axiom against a construction from the literature, and the
//! numbers.

use paper_geom::{DVec2, Line2};
use proptest::prelude::*;

use super::roots::{Cubic, roots_in};
use super::{Candidate, LANDING_TOLERANCE, Pick, candidate_lines, nearest, readings, solve};
use crate::construction::constructed_line;
use crate::detail::FINEST_DETAIL;
use crate::{
    Alignment, Alignments, AlignmentsError, Direction, FlapChoice, FoldError, LineError, LineSpec, Packet, Paper,
    PaperPoint, SamePoint, Segment, SheetSize, Step, Unaligned, fold_step,
};

use Alignment::{LineOntoItself, LineOntoPoint, OnFold, PointOntoLine};

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn seg(a: (f64, f64), b: (f64, f64)) -> Segment {
    Segment::new(at(a.0, a.1), at(b.0, b.1)).unwrap()
}

fn sheet(width: f64, height: f64) -> Packet {
    Packet::unfolded(Paper { size: SheetSize { width, height }, ..Paper::A4_80 }).unwrap()
}

fn a4() -> Packet {
    Packet::unfolded(Paper::A4_80).unwrap()
}

fn pair(a: Alignment, b: Alignment) -> Alignments {
    Alignments::new(a, b).unwrap()
}

/// The line of `LineSpec::Aligned { pair, lands }` on the packet, by the
/// path every step takes.
fn resolve(packet: &Packet, pair: Alignments, lands: PaperPoint) -> Result<Line2, FoldError> {
    constructed_line(packet.paper(), packet.facets(), &LineSpec::Aligned { pair, lands })
}

/// How far apart two fold lines are, as D7 measures it: half the distance
/// between the places where the two folds put a corner of a 1 m square
/// around the origin, the largest over its corners. Infinite if the lines
/// point opposite ways, which moves the other side.
fn apart(a: &Line2, b: &Line2) -> f64 {
    if a.dir().dot(b.dir()) <= 0.0 {
        return f64::INFINITY;
    }
    let corners = [DVec2::ZERO, DVec2::X, DVec2::Y, DVec2::ONE];
    corners.into_iter().map(|corner| a.reflect(corner).distance(b.reflect(corner)) / 2.0).fold(0.0, f64::max)
}

/// By how far `line` misses `alignment`, in metres, checked from the
/// definitions with no code of the solver: a point on the fold; a point
/// whose mirror image lies on the segment, with the moving feature on the
/// left; a segment that the fold crosses at a right angle. `None` if the
/// line breaks a condition that is not a distance (the wrong side, a
/// landing off the segment).
fn misses(alignment: &Alignment, line: &Line2, packet: &Packet) -> Option<f64> {
    let place = |point: PaperPoint| packet.locate(point).unwrap();
    let on_segment = |segment: &Segment, point: DVec2| {
        let (a, b) = (place(segment.ends().0), place(segment.ends().1));
        let t = (point - a).dot(b - a) / a.distance_squared(b);
        let off = (b - a).normalize().perp_dot(point - a).abs();
        let slack = FINEST_DETAIL / a.distance(b);
        ((-slack..=1.0 + slack).contains(&t)).then_some(off)
    };
    match alignment {
        OnFold(point) => Some(line.signed_distance(place(*point)).abs()),
        LineOntoItself(segment) => {
            let (a, b) = (place(segment.ends().0), place(segment.ends().1));
            let crossing =
                a + (b - a) * (line.signed_distance(a) / (line.signed_distance(a) - line.signed_distance(b)));
            on_segment(segment, crossing)?;
            Some(line.dir().dot(b - a).abs())
        }
        PointOntoLine { point, line: segment } => {
            let point = place(*point);
            (line.signed_distance(point) > 0.0).then_some(())?;
            on_segment(segment, line.reflect(point))
        }
        LineOntoPoint { line: segment, point } => {
            let point = place(*point);
            (line.signed_distance(point) < 0.0).then_some(())?;
            on_segment(segment, line.reflect(point))
        }
    }
}

// The type: what `Alignments::new` refuses.

#[test]
fn a_segment_has_one_value_for_both_orders_of_its_points() {
    assert_eq!(seg((0.0, 0.0), (0.21, 0.1)), seg((0.21, 0.1), (0.0, 0.0)));
    assert_eq!(Segment::new(at(0.1, 0.1), at(0.1, 0.1)), Err(SamePoint));
}

#[test]
fn pairs_that_fix_no_line_are_refused() {
    let (p, q) = (at(0.05, 0.1), at(0.15, 0.2));
    let (l, m) = (seg((0.0, 0.0), (0.21, 0.0)), seg((0.0, 0.0), (0.0, 0.297)));
    let refused = |a, b| Alignments::new(a, b).unwrap_err();
    // Lang, table 12: O1 is `Through`, two lines onto themselves is "not possible".
    assert_eq!(refused(OnFold(p), OnFold(q)), AlignmentsError::TwoPointsOnFold);
    assert_eq!(refused(LineOntoItself(l), LineOntoItself(m)), AlignmentsError::TwoLinesOntoThemselves);
    assert_eq!(refused(LineOntoItself(l), LineOntoItself(l)), AlignmentsError::TwoLinesOntoThemselves);
    // The same alignment twice.
    let onto = PointOntoLine { point: p, line: l };
    assert_eq!(refused(onto, onto), AlignmentsError::SharedPoint(p));
    // The same point and line, once each way.
    assert_eq!(refused(onto, LineOntoPoint { line: l, point: p }), AlignmentsError::SharedPoint(p));
    // A point on the fold does not move, so it lands nowhere.
    assert_eq!(refused(OnFold(p), onto), AlignmentsError::SharedPoint(p));
    assert_eq!(refused(OnFold(p), LineOntoPoint { line: l, point: p }), AlignmentsError::SharedPoint(p));
    // One point onto two lines: "point onto point", onto their crossing.
    assert_eq!(refused(onto, PointOntoLine { point: p, line: m }), AlignmentsError::SharedPoint(p));
    // Two points onto one line: "line onto line".
    assert_eq!(refused(onto, PointOntoLine { point: q, line: l }), AlignmentsError::SharedLine(l));
    // A point onto a line that folds onto itself.
    assert_eq!(refused(onto, LineOntoItself(l)), AlignmentsError::SharedLine(l));
}

#[test]
fn the_four_axioms_are_accepted_in_either_order() {
    let (p, q) = (at(0.05, 0.1), at(0.15, 0.2));
    let (l, m) = (seg((0.0, 0.0), (0.21, 0.0)), seg((0.0, 0.0), (0.0, 0.297)));
    for (a, b) in [
        (OnFold(p), LineOntoItself(l)),
        (OnFold(p), PointOntoLine { point: q, line: l }),
        (PointOntoLine { point: p, line: l }, LineOntoPoint { line: m, point: q }),
        (LineOntoItself(m), LineOntoPoint { line: l, point: q }),
    ] {
        assert_eq!(Alignments::new(a, b), Alignments::new(b, a));
        assert_eq!(pair(a, b).alignments(), pair(b, a).alignments());
    }
}

#[test]
fn a_file_holds_only_pairs_that_fix_a_line() {
    let line = |pair: &str| ron::from_str::<LineSpec>(&format!("Aligned(pair: {pair}, lands: ((0.0, 0.0)))"));
    let o4 = "(OnFold(((0.1, 0.2))), LineOntoItself((((0.21, 0.0)), ((0.0, 0.0)))))";
    let spec = line(o4).unwrap();
    let expected = LineSpec::Aligned {
        pair: pair(OnFold(at(0.1, 0.2)), LineOntoItself(seg((0.0, 0.0), (0.21, 0.0)))),
        lands: at(0.0, 0.0),
    };
    assert_eq!(spec, expected);
    // Written back, read again: the same value.
    assert_eq!(ron::from_str::<LineSpec>(&ron::to_string(&spec).unwrap()).unwrap(), spec);
    // Two points on the fold, and a line whose two points are one.
    let error = line("(OnFold(((0.1, 0.2))), OnFold(((0.0, 0.0))))").unwrap_err();
    assert!(error.to_string().contains("two points on the fold"), "{error}");
    let error = line("(OnFold(((0.1, 0.2))), LineOntoItself((((0.0, 0.0)), ((0.0, 0.0)))))").unwrap_err();
    assert!(error.to_string().contains("the same point"), "{error}");
}

#[test]
fn every_point_of_an_aligned_line_must_lie_on_the_sheet() {
    let o4 = pair(OnFold(at(0.1, 0.2)), LineOntoItself(seg((0.0, 0.0), (0.21, 0.0))));
    assert_eq!(LineSpec::Aligned { pair: o4, lands: at(0.0, 0.0) }.validate(&Paper::A4_80), Ok(()));
    assert_eq!(
        LineSpec::Aligned { pair: o4, lands: at(0.3, 0.0) }.validate(&Paper::A4_80),
        Err(LineError::PointOffSheet { x: 0.3, y: 0.0 })
    );
    let off = pair(OnFold(at(0.1, 0.4)), LineOntoItself(seg((0.0, 0.0), (0.21, 0.0))));
    assert_eq!(
        LineSpec::Aligned { pair: off, lands: at(0.0, 0.0) }.validate(&Paper::A4_80),
        Err(LineError::PointOffSheet { x: 0.1, y: 0.4 })
    );
}

// The axioms, each against a construction that the source states.

/// O4: the line through a point at a right angle to a segment. The stored
/// landing, the end that stays, chooses the side that moves.
#[test]
fn o4_folds_at_a_right_angle_through_the_point() {
    let packet = a4();
    let o4 = pair(OnFold(at(0.1, 0.15)), LineOntoItself(seg((0.21, 0.0), (0.0, 0.0))));
    let candidates = candidate_lines(&packet, &o4).unwrap();
    assert_eq!(candidates.len(), 2);
    for (stays, moves) in [(at(0.0, 0.0), DVec2::new(0.21, 0.0)), (at(0.21, 0.0), DVec2::ZERO)] {
        let line = resolve(&packet, o4, stays).unwrap();
        assert!(line.signed_distance(DVec2::new(0.1, 0.15)).abs() < 1e-12);
        assert!(line.dir().x.abs() < 1e-12, "at a right angle to the bottom edge: {line:?}");
        assert!(line.signed_distance(moves) > 0.0, "the other end moves");
    }
}

/// O5: the landings are where the circle around the point on the fold,
/// through the moving point, meets the segment.
#[test]
fn o5_lands_where_the_circle_meets_the_segment() {
    let packet = a4();
    let (pivot, corner) = (DVec2::new(0.1, 0.15), DVec2::ZERO);
    let o5 = pair(
        OnFold(PaperPoint(pivot)),
        PointOntoLine { point: PaperPoint(corner), line: seg((0.21, 0.0), (0.21, 0.297)) },
    );
    let half = (pivot.distance_squared(corner) - 0.11_f64.powi(2)).sqrt();
    let landings = [DVec2::new(0.21, 0.15 - half), DVec2::new(0.21, 0.15 + half)];
    let candidates = candidate_lines(&packet, &o5).unwrap();
    assert_eq!(candidates.len(), 2);
    for (candidate, landing) in candidates.iter().zip(landings) {
        assert!(candidate.lands.0.distance(landing) < 1e-12);
        assert!(apart(&candidate.line, &Line2::bisector(corner, landing).unwrap()) < 1e-9);
    }
}

/// O5 at a tangent: the circle touches the segment, one line. Rounding
/// may give two roots a hair apart or none; both count as the one.
#[test]
fn o5_at_a_tangent_gives_one_line() {
    let packet = a4();
    let target = seg((0.0, 0.2), (0.21, 0.2));
    let expected = Line2::bisector(DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.2)).unwrap();
    for lift in [0.0, 1e-11, -1e-11] {
        let o5 = pair(OnFold(at(0.1, 0.1 + lift)), PointOntoLine { point: at(0.1, 0.0), line: target });
        let candidates = candidate_lines(&packet, &o5).unwrap();
        assert_eq!(candidates.len(), 1, "lift {lift}: {candidates:?}");
        assert!(apart(&candidates[0].line, &expected) < 1e-5, "lift {lift}");
    }
    // A circle that crosses the segment clearly gives two lines.
    let o5 = pair(OnFold(at(0.1, 0.100002)), PointOntoLine { point: at(0.1, 0.0), line: target });
    assert_eq!(candidate_lines(&packet, &o5).unwrap().len(), 2);
}

/// O6, one real root: Peter Messer's cube root of two (Lang, p. 46,
/// figure 34). A square creased in thirds; the bottom right corner onto the
/// left edge and the right end of the lower crease onto the upper crease.
/// The corner divides the left edge in the ratio ∛2 : 1.
#[test]
fn o6_doubles_the_cube() {
    let side = 0.2;
    let messer = pair(
        PointOntoLine { point: at(side, 0.0), line: seg((0.0, 0.0), (0.0, side)) },
        PointOntoLine { point: at(side, side / 3.0), line: seg((0.0, 2.0 * side / 3.0), (side, 2.0 * side / 3.0)) },
    );
    let candidates = candidate_lines(&sheet(side, side), &messer).unwrap();
    assert_eq!(candidates.len(), 1);
    let lands = candidates[0].lands.0;
    assert!(lands.x.abs() < 1e-15);
    assert!(((side - lands.y) / lands.y - 2_f64.cbrt()).abs() < 1e-9, "{lands}");
    let expected = Line2::bisector(DVec2::new(side, 0.0), DVec2::new(0.0, side / (1.0 + 2_f64.cbrt()))).unwrap();
    assert!(apart(&candidates[0].line, &expected) < 1e-9);
}

/// Hisashi Abe's trisection of an angle (Lang, pp. 32–33, figure 25), in
/// the middle of a large sheet so that every root lands on paper: the angle
/// θ at B between a horizontal line and the segment BP; creases at heights
/// d and 2d above B; the point E at 2d above B. Folding B onto the lower
/// crease and E onto BP puts B where the line from B makes θ/3 with the
/// horizontal. The cubic has three real roots here, the three angles whose
/// triple is θ modulo 180°. In the two other roots E lands on BP from the
/// other side of the fold: those are lines of "BP onto E", not of "E onto
/// BP" (Lang, p. 48: only part of the curve is physical).
#[test]
fn o6_trisects_an_angle_with_three_real_roots() {
    let packet = sheet(1.0, 1.0);
    let theta = 50_f64.to_radians();
    let (b, d) = (DVec2::new(0.5, 0.4), 0.1);
    let toward = DVec2::from_angle(theta);
    // The segment BP across the whole sheet.
    let (ends_x, ends_y) = ((0.0 - b.x) / toward.x, (0.0 - b.y) / toward.y);
    let chord = Segment::new(
        PaperPoint(b + ends_x.max(ends_y) * toward),
        PaperPoint(b + ((1.0 - b.x) / toward.x).min((1.0 - b.y) / toward.y) * toward),
    )
    .unwrap();
    let crease = seg((0.0, b.y + d), (1.0, b.y + d));
    let (b_point, e_point) = (PaperPoint(b), PaperPoint(b + DVec2::new(0.0, 2.0 * d)));
    let angle_of = |candidate: &Candidate| (candidate.lands.0 - b).to_angle().to_degrees();
    let abe = pair(PointOntoLine { point: b_point, line: crease }, PointOntoLine { point: e_point, line: chord });
    let angles: Vec<f64> = candidate_lines(&packet, &abe).unwrap().iter().map(angle_of).collect();
    assert_eq!(angles.len(), 1, "{angles:?}");
    assert!((angles[0] - 50.0 / 3.0).abs() < 1e-9, "{angles:?}");
    let other_side =
        pair(PointOntoLine { point: b_point, line: crease }, LineOntoPoint { line: chord, point: e_point });
    let angles: Vec<f64> = candidate_lines(&packet, &other_side).unwrap().iter().map(angle_of).collect();
    assert_eq!(angles.len(), 2, "{angles:?}");
    for (angle, expected) in angles.iter().zip([(50.0 + 360.0) / 3.0, (50.0 + 180.0) / 3.0]) {
        assert!((angle - expected).abs() < 1e-9, "{angles:?}");
    }
}

/// O6 at a double root: the target line is the tangent of the curve that
/// the moving point's image draws as its partner's landing slides along
/// its segment. The tangent is taken by finite differences, so it touches
/// the curve to about a nanometre: rounding then gives two roots a hair
/// apart or none, and both must come out as the one line.
#[test]
fn o6_at_a_double_root_gives_one_line() {
    let packet = a4();
    let (p1, p2) = (DVec2::new(0.06, 0.12), DVec2::new(0.15, 0.2));
    let top = seg((0.0, 0.297), (0.21, 0.297));
    let image = |s: f64| Line2::bisector(p1, DVec2::new(s, 0.297)).unwrap().reflect(p2);
    let s0 = 0.05;
    let h = 1e-6;
    let (here, slope) = (image(s0), (image(s0 + h) - image(s0 - h)) / (2.0 * h));
    for shift in [0.0, 1e-12, -1e-12] {
        let normal = slope.perp().normalize();
        let (from, to) =
            (here - 0.5 * slope.normalize() + shift * normal, here + 0.5 * slope.normalize() + shift * normal);
        // The tangent clipped to the sheet.
        let clip = |from: DVec2, to: DVec2| {
            let mut t = (0.0_f64, 1.0_f64);
            for (start, delta, low, high) in [(from.x, to.x - from.x, 0.0, 0.21), (from.y, to.y - from.y, 0.0, 0.297)] {
                if delta != 0.0 {
                    let (a, b) = ((low - start) / delta, (high - start) / delta);
                    t = (t.0.max(a.min(b)), t.1.min(a.max(b)));
                }
            }
            Segment::new(PaperPoint(from + t.0 * (to - from)), PaperPoint(from + t.1 * (to - from))).unwrap()
        };
        let tangent = clip(from, to);
        let o6 = pair(
            PointOntoLine { point: PaperPoint(p1), line: top },
            PointOntoLine { point: PaperPoint(p2), line: tangent },
        );
        let near: Vec<Candidate> = candidate_lines(&packet, &o6)
            .unwrap()
            .into_iter()
            .filter(|candidate| (candidate.lands.0.x - s0).abs() < 0.01)
            .collect();
        assert_eq!(near.len(), 1, "shift {shift}: {near:?}");
        assert!((near[0].lands.0.x - s0).abs() < 1e-5, "shift {shift}: {near:?}");
    }
}

/// O6 with parallel segments: the leading coefficient of the cubic is zero
/// and its third root lies at infinity, where the fold would stand at a
/// right angle to the segment. Tilting one segment by a hair moves that
/// root far off the paper and leaves the two others where they were.
#[test]
fn o6_with_parallel_segments_has_no_root_at_infinity() {
    let packet = a4();
    let (p1, p2) = (at(0.14, 0.19), at(0.13, 0.15));
    let bottom = seg((0.0, 0.0), (0.21, 0.0));
    let solve = |tilt: f64| {
        let crease = seg((0.0, 0.04), (0.21, 0.04 + 0.21 * tilt));
        let o6 = pair(PointOntoLine { point: p1, line: bottom }, PointOntoLine { point: p2, line: crease });
        candidate_lines(&packet, &o6).unwrap()
    };
    let parallel = solve(0.0);
    assert_eq!(parallel.len(), 2);
    for tilt in [1e-12, -1e-12, 1e-9] {
        let tilted = solve(tilt);
        assert_eq!(tilted.len(), parallel.len(), "tilt {tilt}");
        for (a, b) in parallel.iter().zip(&tilted) {
            // The tilt moves the crease's far end by 0.21 m × tilt; the
            // lines follow it with a gain of a few.
            let moved = apart(&a.line, &b.line);
            assert!(moved < 1e-9_f64.max(100.0 * 0.21 * tilt.abs()), "tilt {tilt}: {moved}");
        }
    }
    // Every line meets both alignments.
    let o6 = pair(
        PointOntoLine { point: p1, line: bottom },
        PointOntoLine { point: p2, line: seg((0.0, 0.04), (0.21, 0.04)) },
    );
    for candidate in &parallel {
        let (first, second) = o6.alignments();
        assert!(misses(&first, &candidate.line, &packet).unwrap() < 1e-12);
        assert!(misses(&second, &candidate.line, &packet).unwrap() < 1e-12);
    }
}

/// O7: a point onto a segment by a fold at a right angle to another
/// segment. The point moves along the second segment's direction.
#[test]
fn o7_moves_the_point_along_the_other_segment() {
    let packet = a4();
    let o7 = pair(
        LineOntoItself(seg((0.0, 0.0), (0.0, 0.297))),
        PointOntoLine { point: at(0.05, 0.25), line: seg((0.0, 0.0), (0.21, 0.0)) },
    );
    let candidates = candidate_lines(&packet, &o7).unwrap();
    assert_eq!(candidates.len(), 1);
    let expected = Line2::bisector(DVec2::new(0.05, 0.25), DVec2::new(0.05, 0.0)).unwrap();
    assert!(apart(&candidates[0].line, &expected) < 1e-12);
    // The left edge folds onto itself: its lower end stays.
    assert_eq!(candidates[0].lands, at(0.0, 0.0));
    // Parallel segments: no line, or every one.
    let parallel = pair(
        LineOntoItself(seg((0.0, 0.0), (0.21, 0.0))),
        PointOntoLine { point: at(0.05, 0.25), line: seg((0.0, 0.297), (0.21, 0.297)) },
    );
    assert_eq!(candidate_lines(&packet, &parallel), Err(FoldError::Unaligned(Unaligned::Parallel)));
}

/// Features that are different points of the paper but lie on each other
/// in the packet: the sheet folded in half.
#[test]
fn features_on_each_other_are_refused_on_the_packet() {
    let half = Step::Fold {
        line: LineSpec::Through(at(0.105, 0.0), at(0.105, 0.297)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let packet = fold_step(&a4(), &half).unwrap();
    // The same incidence twice, once on each half: one condition.
    let dependent = pair(
        PointOntoLine { point: at(0.15, 0.2), line: seg((0.11, 0.05), (0.2, 0.05)) },
        PointOntoLine { point: at(0.06, 0.2), line: seg((0.1, 0.05), (0.01, 0.05)) },
    );
    assert_eq!(candidate_lines(&packet, &dependent), Err(FoldError::Unaligned(Unaligned::Dependent)));
    // A segment whose two points lie on each other: the fold bent it, and
    // both pieces lie on one line of the packet. The line square to it
    // through the point is one line, each way.
    let bent = pair(OnFold(at(0.15, 0.25)), LineOntoItself(seg((0.15, 0.1), (0.06, 0.1))));
    let lines = candidate_lines(&packet, &bent).unwrap();
    assert_eq!(lines.len(), 2, "{lines:?}");
    let pivot = packet.locate(at(0.15, 0.25)).unwrap();
    assert!(lines.iter().all(|candidate| candidate.line.signed_distance(pivot).abs() < 1e-9), "{lines:?}");
}

/// The candidates of `pair` with `place` moving single points, and each
/// segment as one piece between the places of its points.
fn by_points(
    pair: &crate::program::Pair,
    place: impl Fn(PaperPoint) -> Result<DVec2, FoldError> + Copy,
) -> Result<Vec<Candidate>, FoldError> {
    solve::candidates(pair, place, |segment| solve::Track::between_ends(segment, &place).map(|track| vec![track]))
}

// Which of several lines: the landing, not an index.

/// The fold of the bottom strip up along `y = height`, so that the bottom
/// edge lies at twice that height: an earlier step that an edit moves.
fn strip_up(height: f64) -> Packet {
    let up = Step::Fold {
        line: LineSpec::Through(at(0.21, height), at(0.0, height)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    fold_step(&a4(), &up).unwrap()
}

/// O5 on the folded strip's edge: the circle around (0.1, 0.2) through the
/// top left corner meets it near both of its ends. Raising the strip by
/// 0.2 mm moves the landing near the left end off the edge. The index
/// that the design proposed counted from that end, so the other line
/// would have become line 0; with landings, the spec of the other line
/// still gives it, and the spec of the lost one is refused.
#[test]
fn a_line_that_drops_out_leaves_the_other_spec_as_it_was() {
    let o5 = pair(OnFold(at(0.1, 0.2)), PointOntoLine { point: at(0.0, 0.297), line: seg((0.0, 0.0), (0.21, 0.0)) });
    let (before, after) = (strip_up(0.0515 - 1e-4), strip_up(0.0515 + 1e-4));
    let was = candidate_lines(&before, &o5).unwrap();
    let now = candidate_lines(&after, &o5).unwrap();
    assert_eq!((was.len(), now.len()), (2, 1));
    // An index would now name the other line.
    assert!(was[0].lands.0.x < 0.001 && now[0].lands.0.x > 0.19);
    // The landing still names the same one.
    assert!(apart(&resolve(&after, o5, was[1].lands).unwrap(), &now[0].line) < 1e-12);
    assert!(matches!(resolve(&after, o5, was[0].lands), Err(FoldError::Unaligned(Unaligned::NoneNear { .. }))));
}

/// Near a double root an edit can switch to the other root without an
/// error (R25). O5 with its two landings 0.2 mm apart; the step stores the
/// lower one. An earlier step moves the pivot by 0.25 mm: the root that
/// continues the stored one lands 0.42 mm from it, the other root 0.12 mm.
/// The step folds on the other root. No tolerance prevents this: both lie
/// well within a millimetre.
#[test]
fn near_a_double_root_an_edit_can_switch_to_the_other_root() {
    // The circle about the pivot through (0.1, 0) meets y = 0.2 at
    // x = 0.1 ± 0.1 mm.
    let pivot = at(0.1, 0.1 + 2.5e-8);
    let o5 = pair(OnFold(pivot), PointOntoLine { point: at(0.1, 0.0), line: seg((0.0, 0.2), (0.21, 0.2)) });
    let was = candidate_lines(&a4(), &o5).unwrap();
    let [lower, upper] = was.as_slice() else { panic!("{was:?}") };
    assert!((lower.lands.0.x - 0.0999).abs() < 1e-9 && (upper.lands.0.x - 0.1001).abs() < 1e-9);
    let shift = DVec2::new(-2.5e-4, 0.0);
    let moved = by_points(o5.pair(), |point| Ok(if point == pivot { point.0 + shift } else { point.0 }));
    let now = moved.unwrap();
    let [continued, other] = now.as_slice() else { panic!("{now:?}") };
    assert!((continued.lands.0.x - 0.09948).abs() < 1e-5 && (other.lands.0.x - 0.10002).abs() < 1e-5, "{now:?}");
    assert_eq!(nearest(&now, lower.lands).unwrap(), *other);
}

/// A new pair of O6 roots (R25): moving the second point down by 0.5 mm
/// adds two lines 3 and 4 cm along the first segment from the one that was
/// there. The stored landing of that line still names it. The two new
/// landings move about five times as far as the point that moves them: a
/// further 0.5 mm moves the far one by more than 2 mm, and its spec is then
/// refused.
#[test]
fn a_new_pair_of_roots_leaves_the_stored_line_as_it_was() {
    let with = |dy: f64| {
        pair(
            PointOntoLine { point: at(0.047591, 0.224994), line: seg((0.006565, 0.106559), (0.145871, 0.059904)) },
            PointOntoLine { point: at(0.087993, 0.166867 + dy), line: seg((0.028524, 0.052135), (0.143132, 0.237503)) },
        )
    };
    let xs = |candidates: &[Candidate]| candidates.iter().map(|candidate| candidate.lands.0.x).collect::<Vec<_>>();
    let packet = a4();
    let one = candidate_lines(&packet, &with(0.003)).unwrap();
    let three = candidate_lines(&packet, &with(0.0025)).unwrap();
    assert_eq!((one.len(), three.len()), (1, 3), "{:?} {:?}", xs(&one), xs(&three));
    let expected = [0.0132, 0.0438, 0.0554];
    assert!(xs(&three).iter().zip(expected).all(|(x, e)| (x - e).abs() < 1e-4), "{:?}", xs(&three));
    let kept = nearest(&three, one[0].lands).unwrap();
    assert_eq!(kept, three[0]);
    assert!(kept.lands.0.distance(one[0].lands.0) < 1e-3);
    // Five times as far.
    let further = candidate_lines(&packet, &with(0.002)).unwrap();
    let far = three[2].lands;
    let moved = further.iter().map(|candidate| candidate.distance(far)).fold(f64::INFINITY, f64::min);
    assert!(moved > 4.0 * 5e-4, "{moved}");
    assert!(matches!(nearest(&further, far), Err(Unaligned::NoneNear { .. })));
}

#[test]
fn the_order_of_a_segments_points_changes_nothing() {
    let packet = a4();
    let make = |target: Segment| pair(OnFold(at(0.1, 0.15)), PointOntoLine { point: at(0.0, 0.0), line: target });
    let (forth, back) = (make(seg((0.21, 0.0), (0.21, 0.297))), make(seg((0.21, 0.297), (0.21, 0.0))));
    assert_eq!(forth, back);
    let candidates = candidate_lines(&packet, &forth).unwrap();
    assert_eq!(candidates, candidate_lines(&packet, &back).unwrap());
    for candidate in &candidates {
        assert_eq!(resolve(&packet, forth, candidate.lands), resolve(&packet, back, candidate.lands));
    }
    // In a file too.
    let text = |a: &str, b: &str| {
        format!(
            "Aligned(pair: (OnFold(((0.1, 0.15))), PointOntoLine(point: ((0.0, 0.0)), line: ({a}, {b}))), lands: ((0.21, 0.0)))"
        )
    };
    let (a, b) = ("((0.21, 0.0))", "((0.21, 0.297))");
    assert_eq!(ron::from_str::<LineSpec>(&text(a, b)).unwrap(), ron::from_str::<LineSpec>(&text(b, a)).unwrap());
}

#[test]
fn a_landing_far_from_every_line_or_between_two_is_refused() {
    let packet = a4();
    // A segment 1.5 mm long, crossed in its middle: both ends lie within
    // the tolerance of its middle, and equally near.
    let short = pair(OnFold(at(0.10075, 0.15)), LineOntoItself(seg((0.1, 0.0), (0.1015, 0.0))));
    assert_eq!(resolve(&packet, short, at(0.10075, 0.0)), Err(FoldError::Unaligned(Unaligned::TwoNear)));
    let o4 = pair(OnFold(at(0.1, 0.15)), LineOntoItself(seg((0.0, 0.0), (0.21, 0.0))));
    // Two millimetres beside the end that stays.
    assert_eq!(
        resolve(&packet, o4, at(0.0, 0.002)),
        Err(FoldError::Unaligned(Unaligned::NoneNear { nearest: at(0.0, 0.0) }))
    );
    assert!(resolve(&packet, o4, at(0.0, LANDING_TOLERANCE * 0.9)).is_ok());
    // A circle about the pivot through the moving point that does not reach
    // the target segment: no line, whatever the landing.
    let short_reach =
        pair(OnFold(at(0.1, 0.15)), PointOntoLine { point: at(0.1, 0.14), line: seg((0.0, 0.0), (0.21, 0.0)) });
    assert_eq!(candidate_lines(&packet, &short_reach).unwrap(), []);
    assert_eq!(resolve(&packet, short_reach, at(0.1, 0.0)), Err(FoldError::Unaligned(Unaligned::NoLine)));
}

// What the fold screen calls.

#[test]
fn readings_use_every_pick_once() {
    let (p, q) = (Pick::Point(at(0.05, 0.1)), Pick::Point(at(0.15, 0.2)));
    let (l, m) = (Pick::Line(seg((0.0, 0.0), (0.21, 0.0))), Pick::Line(seg((0.0, 0.0), (0.0, 0.297))));
    let count = |picks: &[Pick]| readings(picks).len();
    assert_eq!(count(&[p, l]), 1);
    assert_eq!(count(&[p, q, l]), 4);
    assert_eq!(count(&[l, p, m]), 4);
    assert_eq!(count(&[p, l, q, m]), 8);
    // Two points: `Through`; two lines: not possible; one pick; five picks.
    for picks in [&[p, q][..], &[l, m], &[p], &[p, q, l, m, p]] {
        assert_eq!(count(picks), 0);
    }
    // The same point twice, the same line twice.
    assert_eq!(count(&[p, p, l]), 0);
    assert_eq!(count(&[p, l, l]), 0);
    // The order of the picks does not matter.
    let mut forth = readings(&[p, q, l, m]);
    let mut back = readings(&[m, q, l, p]);
    let key = |pair: &Alignments| format!("{pair:?}");
    forth.sort_by_key(key);
    back.sort_by_key(key);
    assert_eq!(forth, back);
}

#[test]
fn a_chosen_candidate_folds_where_it_says() {
    let packet = a4();
    let o5 = pair(OnFold(at(0.1, 0.15)), PointOntoLine { point: at(0.0, 0.0), line: seg((0.21, 0.0), (0.21, 0.297)) });
    for candidate in candidate_lines(&packet, &o5).unwrap() {
        let line = LineSpec::Aligned { pair: o5, lands: candidate.lands };
        let step = Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
        let after = fold_step(&packet, &step).unwrap();
        // The corner lies where it was to land, within D7's 0.02 mm.
        let corner = after.locate(at(0.0, 0.0)).unwrap();
        assert!(corner.distance(candidate.lands.0) < 2e-5, "{corner} {:?}", candidate.lands);
    }
}

// The roots of the polynomial.

fn exact(_: f64) -> bool {
    false
}

#[test]
fn the_roots_of_each_branch() {
    // Three real roots: (s − 1)(s − 2)(s − 3).
    let three = Cubic([-6.0, 11.0, -6.0, 1.0]);
    assert_eq!(roots_in(&three, 0.0, 4.0, 1e-9, exact), vec![1.0, 2.0, 3.0]);
    assert_eq!(roots_in(&three, 1.5, 4.0, 1e-9, exact), vec![2.0, 3.0]);
    // One real root: s³ − 2.
    let one = roots_in(&Cubic([-2.0, 0.0, 0.0, 1.0]), -5.0, 5.0, 1e-9, exact);
    assert_eq!(one.len(), 1);
    assert!((one[0] - 2_f64.cbrt()).abs() < 1e-15);
    // A double root: (s − 1)²(s − 3) = s³ − 5s² + 7s − 3, and the same
    // pushed up and down by a hair: one root at 1 each time.
    for push in [0.0, 1e-14, -1e-14] {
        let double = Cubic([-3.0 + push, 7.0, -5.0, 1.0]);
        let roots = roots_in(&double, 0.0, 4.0, 1e-5, |s| double.at(s).abs() < 1e-12);
        assert_eq!(roots.len(), 2, "push {push}: {roots:?}");
        assert!((roots[0] - 1.0).abs() < 1e-6 && (roots[1] - 3.0).abs() < 1e-12, "push {push}: {roots:?}");
    }
    // A leading coefficient near zero: the third root lies near 1e18.
    let flat = Cubic([0.125, -0.75, 1.0, 1e-18]);
    assert_eq!(roots_in(&flat, 0.0, 1.0, 1e-9, exact), vec![0.25, 0.5]);
    // Nothing, and no panic, for a polynomial that is zero or not a number.
    for poly in [Cubic([0.0; 4]), Cubic([f64::NAN, 1.0, 0.0, 0.0])] {
        let _ = roots_in(&poly, 0.0, 1.0, 1e-9, exact);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// A cubic built from three roots in [0, 1], at least 0.01 apart, gives
    /// them back; one with a pair of complex roots gives its real one.
    #[test]
    fn a_cubic_gives_back_its_roots(mut roots in prop::array::uniform3(0.0..1.0_f64), scale in 0.1..10.0_f64, (re, im) in (-1.0..2.0_f64, 0.01..1.0_f64)) {
        roots.sort_by(f64::total_cmp);
        prop_assume!(roots[1] - roots[0] > 0.01 && roots[2] - roots[1] > 0.01);
        let [a, b, c] = roots;
        let three = Cubic([-a * b * c * scale, (a * b + b * c + a * c) * scale, -(a + b + c) * scale, scale]);
        let found = roots_in(&three, -0.5, 1.5, 1e-9, exact);
        prop_assert_eq!(found.len(), 3);
        for (found, root) in found.iter().zip(roots) {
            prop_assert!((found - root).abs() < 1e-10);
        }
        // (s − a)((s − re)² + im²)
        let (q1, q0) = (-2.0 * re, re * re + im * im);
        let one = Cubic([-a * q0, q0 - a * q1, q1 - a, 1.0]);
        let found = roots_in(&one, -0.5, 1.5, 1e-9, exact);
        prop_assert_eq!(found.len(), 1);
        prop_assert!((found[0] - a).abs() < 1e-9);
    }
}

/// The case that made the scan below fail about one run in twenty (R25):
/// the first point lies 0.03 mm from its own segment's line. The solver
/// finds one line, which moves that point by 0.03 mm onto the segment, more
/// than the finest detail; a scan in steps of 57 µm passes it by.
#[test]
fn a_point_a_hair_from_its_own_line_still_has_its_line() {
    let segment = |a, b| Segment::new(a, b).unwrap();
    let (near, other) = (at(0.14260755457062502, 0.15484069159013814), at(0.06498566699103767, 0.19219041144056973));
    let pair = Alignments::new(
        PointOntoLine {
            point: near,
            line: segment(at(0.002737695646818336, 0.24952966112458483), at(0.17348365209389635, 0.13403950127635958)),
        },
        LineOntoPoint {
            line: segment(at(0.04614259430304468, 0.18022190714327774), at(0.17129138741268146, 0.2584032407229559)),
            point: other,
        },
    )
    .unwrap();
    let packet = a4();
    let candidates = candidate_lines(&packet, &pair).unwrap();
    let [candidate] = candidates.as_slice() else { panic!("{candidates:?}") };
    let moved = candidate.line.reflect(near.0).distance(near.0);
    assert!(moved > FINEST_DETAIL && moved < 1e-4, "{moved}");
    let (first, second) = pair.alignments();
    for alignment in [first, second] {
        assert!(misses(&alignment, &candidate.line, &packet).is_some_and(|miss| miss <= FINEST_DETAIL));
    }
}

/// The second case that made the scan below fail (F25): no landing on the
/// segment puts the fold through the pivot exactly, but at the turning
/// point the line misses it by 0.0095 mm, less than the finest detail. The
/// solver takes that line, as for a tangent; the scan saw no change of sign.
#[test]
fn a_line_that_misses_by_less_than_the_finest_detail_counts() {
    let pivot = at(0.15996532584800724, 0.16640570992427395);
    let pair = Alignments::new(
        OnFold(pivot),
        PointOntoLine {
            point: at(0.13064845330795138, 0.1446529390964251),
            line: Segment::new(
                at(0.07539112971247057, 0.13566762118599013),
                at(0.1449301915889361, 0.2026234638521349),
            )
            .unwrap(),
        },
    )
    .unwrap();
    let candidates = candidate_lines(&a4(), &pair).unwrap();
    let [candidate] = candidates.as_slice() else { panic!("{candidates:?}") };
    let miss = candidate.line.signed_distance(pivot.0).abs();
    assert!(miss > 9e-6 && miss <= FINEST_DETAIL, "{miss}");
}

// Properties on random inputs.

fn sheet_point() -> impl Strategy<Value = PaperPoint> {
    (0.0..0.21_f64, 0.0..0.297_f64).prop_map(|(x, y)| at(x, y))
}

fn pick() -> impl Strategy<Value = Pick> {
    prop_oneof![
        sheet_point().prop_map(Pick::Point),
        (sheet_point(), sheet_point()).prop_filter_map("two points", |(a, b)| Segment::new(a, b).ok().map(Pick::Line)),
    ]
}

/// The pairs that random picks give, with the picks as a point and a line,
/// two points and a line, a point and two lines, or two of each.
fn random_pairs() -> impl Strategy<Value = Vec<Alignments>> {
    prop::collection::vec(pick(), 2..=4).prop_map(|picks| readings(&picks))
}

/// The most lines a pair can have (Lang, p. 48, for O6), counting the two
/// sides of O4's one line apart.
fn most_lines(pair: &Alignments) -> usize {
    match pair.alignments() {
        (OnFold(_), LineOntoItself(_)) => 2,
        (OnFold(_), _) => 2,
        (LineOntoItself(_), _) => 1,
        _ => 3,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    /// Every line of every pair meets both alignments, checked from their
    /// definitions; no pair has more lines than the theory allows.
    #[test]
    fn every_candidate_meets_both_alignments(pairs in random_pairs()) {
        let packet = a4();
        for pair in pairs {
            let Ok(candidates) = candidate_lines(&packet, &pair) else { continue };
            prop_assert!(candidates.len() <= most_lines(&pair), "{pair:?}: {candidates:?}");
            let (first, second) = pair.alignments();
            for candidate in &candidates {
                for alignment in [first, second] {
                    let miss = misses(&alignment, &candidate.line, &packet);
                    prop_assert!(miss.is_some_and(|miss| miss <= FINEST_DETAIL), "{alignment:?} {miss:?} {candidate:?}");
                }
            }
        }
    }

    /// The count of lines matches the theory, found without the solver's
    /// polynomials: slide the landing of the pair's incidence along its
    /// segment in 4000 steps, count where the other alignment changes sign,
    /// and keep the places whose line meets both alignments. Inputs that put
    /// a root within reach of the steps' rounding (near a tangent, near a
    /// segment's end) are left out.
    #[test]
    fn the_count_of_lines_matches_a_scan(pairs in random_pairs()) {
        let packet = a4();
        for pair in pairs {
            let (first, second) = pair.alignments();
            let (incidence, other) = match (first, second) {
                (OnFold(_), LineOntoItself(_)) => continue,
                (OnFold(_) | LineOntoItself(_), incidence) => (incidence, first),
                _ => (first, second),
            };
            let Ok(candidates) = candidate_lines(&packet, &pair) else { continue };
            let Some(expected) = scan(&packet, incidence, other) else { continue };
            prop_assert_eq!(candidates.len(), expected, "{:?}: {:?}", pair, candidates);
        }
    }

    /// A stored line stays the same line when every feature moves by a
    /// tenth of a nanometre, as after an edit far from it: the nearest
    /// landing names the same root. Pairs with two lines within a
    /// millimetre, or a landing near the end of its segment, are left out:
    /// there a tiny move can join two roots or push one off the paper.
    #[test]
    fn a_stored_line_is_stable_under_tiny_moves(pairs in random_pairs(), seed in 0.0..1000.0_f64) {
        let packet = a4();
        let jitter = |point: PaperPoint| {
            let phase = seed + point.0.x * 1e4 + point.0.y * 7e3;
            Ok(point.0 + 1e-10 * DVec2::new(phase.sin(), phase.cos()))
        };
        for pair in pairs {
            let Ok(candidates) = candidate_lines(&packet, &pair) else { continue };
            let separated = candidates.iter().enumerate().all(|(i, a)| {
                candidates[i + 1..].iter().all(|b| a.lands.0.distance(b.lands.0) > 1e-3)
            });
            if !separated || near_an_end(&packet, &pair, &candidates) {
                continue;
            }
            let moved = by_points(pair.pair(), jitter).unwrap();
            for candidate in &candidates {
                let line = nearest(&moved, candidate.lands).unwrap().line;
                prop_assert!(apart(&line, &candidate.line) < 1e-6, "{pair:?} {candidate:?} {line:?}");
            }
        }
    }

    /// The same through the path every step takes, which reads each
    /// segment in the pieces it lies in on the packet
    /// (`aligned::solve::pieces`), on the flat sheet and on A4 folded along
    /// `x = 0.15`, whose fold bends every segment that crosses it (review
    /// R32: the test above builds each segment as one piece). Every point
    /// of the pair moves by a tenth of a nanometre on the sheet.
    #[test]
    fn a_stored_line_is_stable_under_tiny_moves_of_its_pieces(
        pairs in random_pairs(),
        seed in 0.0..1000.0_f64,
        folded in any::<bool>(),
    ) {
        let packet = if folded { folded_at_x_015() } else { a4() };
        let jitter = |PaperPoint(point): PaperPoint| {
            let phase = seed + point.x * 1e4 + point.y * 7e3;
            PaperPoint(point + 1e-10 * DVec2::new(phase.sin(), phase.cos()))
        };
        for pair in pairs {
            let Ok(candidates) = candidate_lines(&packet, &pair) else { continue };
            let separated = candidates.iter().enumerate().all(|(i, a)| {
                candidates[i + 1..].iter().all(|b| a.lands.0.distance(b.lands.0) > 1e-3)
            });
            if !separated || near_an_end(&packet, &pair, &candidates) {
                continue;
            }
            let Some(moved) = pair.mapped(jitter) else { continue };
            let moved = candidate_lines(&packet, &moved).unwrap();
            for candidate in &candidates {
                let line = nearest(&moved, candidate.lands).unwrap().line;
                prop_assert!(apart(&line, &candidate.line) < 1e-6, "{pair:?} {candidate:?} {line:?}");
            }
        }
    }
}

/// A4 with the part left of `x = 0.15` folded over to the right.
fn folded_at_x_015() -> Packet {
    let fold = Step::Fold {
        line: LineSpec::Through(at(0.15, 0.297), at(0.15, 0.0)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    fold_step(&a4(), &fold).unwrap()
}

/// The number of lines of `incidence` and `other` that a scan of the
/// incidence's segment finds. `None` if a root lies too near a step, an
/// end, or a place where the line flips, or if a point lies within a tenth
/// of a millimetre of its own segment's line: its lines then land it a few
/// hundredths of a millimetre away, closer than the scan's steps (R25).
fn scan(packet: &Packet, incidence: Alignment, other: Alignment) -> Option<usize> {
    let (point, segment, point_moves) = match incidence {
        PointOntoLine { point, line } => (point, line, true),
        LineOntoPoint { line, point } => (point, line, false),
        _ => return None,
    };
    let place = |point: PaperPoint| packet.locate(point).unwrap();
    let near_its_line = |alignment: &Alignment| match *alignment {
        PointOntoLine { point, line } | LineOntoPoint { line, point } => {
            let (a, b) = (place(line.ends().0), place(line.ends().1));
            (b - a).normalize().perp_dot(place(point) - a).abs() < 1e-4
        }
        OnFold(_) | LineOntoItself(_) => false,
    };
    if near_its_line(&incidence) || near_its_line(&other) {
        return None;
    }
    let (p, a, b) = (place(point), place(segment.ends().0), place(segment.ends().1));
    let line_at = |t: f64| {
        let landing = a + t * (b - a);
        if point_moves { Line2::bisector(p, landing) } else { Line2::bisector(landing, p) }
    };
    // The signed amount by which the line misses the other alignment.
    let value = |line: &Line2| match other {
        OnFold(pivot) => line.signed_distance(place(pivot)),
        LineOntoItself(segment) => line.dir().dot(place(segment.ends().1) - place(segment.ends().0)),
        PointOntoLine { point, line: target } | LineOntoPoint { line: target, point } => {
            let (c, d) = (place(target.ends().0), place(target.ends().1));
            (d - c).normalize().perp_dot(line.reflect(place(point)) - c)
        }
    };
    // A little past both ends, as far as a landing may lie.
    let (steps, margin) = (4000_u32, 3.0 * FINEST_DETAIL / a.distance(b));
    let t_of = |k: u32| -margin + (1.0 + 2.0 * margin) * f64::from(k) / f64::from(steps);
    let values: Vec<f64> = (0..=steps).map(|k| line_at(t_of(k)).map_or(f64::NAN, |line| value(&line))).collect();
    // Near a tangent the solver takes a line that misses the other
    // alignment by up to the finest detail, where the scan sees no change
    // of sign: leave out values that come that close and turn back.
    let turns_back_near = values.windows(3).any(|three| {
        let [before, here, after] = [three[0], three[1], three[2]];
        let same_sign = (before < 0.0) == (here < 0.0) && (here < 0.0) == (after < 0.0);
        same_sign && here.abs() <= before.abs() && here.abs() <= after.abs() && here.abs() < 2.0 * FINEST_DETAIL
    });
    if turns_back_near {
        return None;
    }
    let mut found = 0;
    for k in 0..steps {
        let (left, right) = (values[k as usize], values[k as usize + 1]);
        if !(left.is_finite() && right.is_finite()) {
            return None;
        }
        // Near a tangent or a step: too close to tell.
        if left.abs() < 1e-7 {
            return None;
        }
        if (left < 0.0) == (right < 0.0) {
            continue;
        }
        let (mut lo, mut hi) = (t_of(k), t_of(k + 1));
        for _ in 0..80 {
            let mid = (lo + hi) / 2.0;
            let v = line_at(mid).map_or(f64::NAN, |line| value(&line));
            if (v < 0.0) == (left < 0.0) { lo = mid } else { hi = mid }
        }
        let t = (lo + hi) / 2.0;
        if t.abs() < 2.0 * margin || (1.0 - t).abs() < 2.0 * margin {
            return None;
        }
        let line = line_at(t)?;
        let meets = |alignment: &Alignment| misses(alignment, &line, packet);
        match (meets(&incidence), meets(&other)) {
            (Some(x), Some(y)) if x <= FINEST_DETAIL && y <= FINEST_DETAIL => {
                // Too near a boundary of the side rule or of a segment.
                if borderline(&line, packet, &other)
                    || borderline(&line, packet, &incidence)
                    || p.distance(a + t * (b - a)) < 3.0 * FINEST_DETAIL
                {
                    return None;
                }
                found += 1;
            }
            _ => {
                if borderline(&line, packet, &other) || borderline(&line, packet, &incidence) {
                    return None;
                }
            }
        }
    }
    Some(found)
}

/// True if `line` puts a feature of `alignment` within a few finest
/// details of a boundary that decides whether it counts: the fold line
/// itself for a point, or an end of the segment for a landing or crossing.
fn borderline(line: &Line2, packet: &Packet, alignment: &Alignment) -> bool {
    let place = |point: PaperPoint| packet.locate(point).unwrap();
    let margin = 3.0 * FINEST_DETAIL;
    let near_end = |segment: &Segment, point: DVec2| {
        let (a, b) = (place(segment.ends().0), place(segment.ends().1));
        let t = (point - a).dot(b - a) / a.distance(b);
        t.abs() < margin || (t - a.distance(b)).abs() < margin
    };
    match alignment {
        OnFold(_) => false,
        LineOntoItself(segment) => {
            let (a, b) = (place(segment.ends().0), place(segment.ends().1));
            let (da, db) = (line.signed_distance(a), line.signed_distance(b));
            da.abs() < margin || db.abs() < margin || (da - db).abs() < margin
        }
        PointOntoLine { point, line: segment } | LineOntoPoint { line: segment, point } => {
            let point = place(*point);
            line.signed_distance(point).abs() < margin || near_end(segment, line.reflect(point))
        }
    }
}

/// True if a candidate's landing, or the crossing of a line onto itself,
/// lies near the end of its segment.
fn near_an_end(packet: &Packet, pair: &Alignments, candidates: &[Candidate]) -> bool {
    let (first, second) = pair.alignments();
    candidates
        .iter()
        .any(|candidate| borderline(&candidate.line, packet, &first) || borderline(&candidate.line, packet, &second))
}
