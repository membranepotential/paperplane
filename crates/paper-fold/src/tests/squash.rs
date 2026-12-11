//! The breaking test of the squash fold of D109 (`docs/folding/fold-moves.md`),
//! on the probe in `crate::squash`. Every packet passes the checks of the
//! fuzz test ([`check_packet`]): the area, no torn crease, Maekawa and
//! Kawasaki at every vertex, the recorded crease, and the layer order by
//! sample points, which shares no code with the engine.

use paper_geom::{Angle, DVec2, Line2};

use super::fuzz::check_packet;
use crate::squash::squash_step;
use crate::{Direction, FlapChoice, FoldError, LineSpec, Packet, Paper, PaperPoint, SheetSize, Step, fold_step};

fn at(x: f64, y: f64) -> PaperPoint {
    PaperPoint(DVec2::new(x, y))
}

fn through(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    LineSpec::Through(at(a.0, a.1), at(b.0, b.1))
}

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

fn fold(line: LineSpec, direction: Direction) -> Step {
    Step::Fold { line, direction, flaps: FlapChoice::All }
}

/// Folds the steps one after the other and checks every packet.
pub(super) fn folded(paper: Paper, steps: &[Step]) -> Packet {
    steps.iter().fold(Packet::unfolded(paper).unwrap(), |packet, step| {
        let next = fold_step(&packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"));
        check_packet(&next).unwrap_or_else(|why| panic!("after {step:?}: {why}"));
        next
    })
}

/// Squashes and checks the packet.
pub(super) fn squashed(packet: &Packet, line: &LineSpec, flaps: FlapChoice) -> Packet {
    let after = squash_step(packet, line, &flaps).unwrap_or_else(|error| panic!("the squash is refused: {error}"));
    check_packet(&after).unwrap_or_else(|why| panic!("after the squash: {why}"));
    after
}

/// Where a point of the paper lies on the packet, in every facet that holds it.
fn places(packet: &Packet, point: DVec2) -> Vec<DVec2> {
    let holds = |facet: &&crate::Facet| facet.outline.contains(point);
    packet.facets().iter().filter(holds).map(|facet| facet.placement.apply(point)).collect()
}

fn extent(packet: &Packet, facets: impl Iterator<Item = usize>) -> (DVec2, DVec2) {
    let corners = facets.flat_map(|at| packet.facets()[at].packet_outline().vertices().to_vec());
    corners.fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), corner| (lo.min(corner), hi.max(corner)))
}

const SQUARE: Paper = Paper { size: SheetSize { width: 0.2, height: 0.2 }, ..Paper::A4_80 };

/// The square base from one side: a square folded along its diagonal and
/// in half again, the top flap squashed into a square with the hinge as its
/// diagonal. The spine and the hinge meet at the centre at 90°.
#[test]
fn the_top_flap_of_a_folded_triangle_squashes_into_a_square() {
    let triangle = folded(
        SQUARE,
        &[
            fold(through((0.0, 0.2), (0.2, 0.0)), Direction::Valley),
            fold(through((0.1, 0.1), (0.0, 0.0)), Direction::Valley),
        ],
    );
    let hinge = through((0.0, 0.0), (0.1, 0.1));
    let packet = squashed(&triangle, &hinge, FlapChoice::Only(vec![0]));
    // The flap moved by the squash covers the square with the hinge as its diagonal.
    let moved = (0..packet.facets().len()).filter(|&at| packet.facets()[at].moved_by.contains(&2));
    let (lo, hi) = extent(&packet, moved);
    assert!(
        lo.distance(DVec2::ZERO) < 1e-9 && hi.distance(DVec2::new(0.1, 0.1)) < 1e-9,
        "the flap lies at {lo} to {hi}"
    );
    // The far end of the spine, the corner (0.2, 0), lands on the hinge at (0, 0).
    assert!(places(&packet, DVec2::new(0.2, 0.0)).iter().all(|p| p.distance(DVec2::ZERO) < 1e-9));
}

/// A flap whose spine meets the hinge at 70°: the tip of a sheet folded in
/// half, folded down over a slanted line and squashed.
#[test]
fn a_tip_folded_over_a_slanted_hinge_squashes_with_its_spine_on_the_hinge() {
    let v = DVec2::new(0.105, 0.2);
    let tip_down = folded(
        Paper::A4_80,
        &[fold(free(0.105, 0.0, 270.0), Direction::Valley), fold(free(v.x, v.y, 20.0), Direction::Valley)],
    );
    let packet = squashed(&tip_down, &free(v.x, v.y, 200.0), FlapChoice::Only(vec![0]));
    let hinge = Line2::new(v, DVec2::from_angle(20f64.to_radians())).unwrap();
    for place in places(&packet, DVec2::new(0.105, 0.297)) {
        assert!(hinge.signed_distance(place).abs() < 1e-9, "the tip of the spine lies at {place}");
    }
}

/// The breaking test of the probe for paper that does not lie folded over
/// the hinge: the tip of a sheet folded in half, not folded down first.
#[test]
fn a_flap_that_does_not_lie_folded_over_the_hinge_is_refused() {
    let in_half = folded(Paper::A4_80, &[fold(free(0.105, 0.0, 270.0), Direction::Valley)]);
    let result = squash_step(&in_half, &free(0.105, 0.2, 20.0), &FlapChoice::All);
    assert!(matches!(result, Err(FoldError::NoSpine { .. })), "{result:?}");
}

fn crease(line: LineSpec) -> Step {
    Step::Crease(line)
}

/// A free line through a point given in millimetres.
fn free_mm(x: f64, y: f64, degrees: f64) -> LineSpec {
    free(x / 1000.0, y / 1000.0, degrees)
}

fn through_mm(a: (f64, f64), b: (f64, f64)) -> LineSpec {
    through((a.0 / 1000.0, a.1 / 1000.0), (b.0 / 1000.0, b.1 / 1000.0))
}

/// Toda's Sky King up to its squash fold (step 10), on A4 landscape with
/// the nose on the left, as the reader of the step photos of source 41 of
/// `docs/research/08-planes-and-throws.md` gives it in millimetres
/// (derived numbers; see `docs/folding/fold-moves.md`). The source
/// squashes the tip while it lies flat beyond the hinge; here the tip is
/// folded over the hinge first, which gives the same paper.
#[test]
fn the_sky_king_folds_up_to_and_including_its_squash_fold() {
    let landscape = Paper { size: SheetSize { width: 0.297, height: 0.21 }, ..Paper::A4_80 };
    let (kx, ky) = (166.55, 105.0);
    let tip_over = folded(
        landscape,
        &[
            crease(free_mm(0.0, 105.0, 0.0)),
            fold(through_mm((0.0, 105.0), (105.0, 210.0)), Direction::Valley),
            fold(through_mm((105.0, 0.0), (0.0, 105.0)), Direction::Valley),
            fold(free_mm(135.8, 0.0, 90.0), Direction::Valley),
            crease(free_mm(135.8, 105.0, 45.0)),
            crease(free_mm(135.8, 105.0, 315.0)),
            fold(free_mm(135.8, 166.5, 22.5), Direction::Valley),
            fold(free_mm(240.8, 0.0, 180.0 - 22.5), Direction::Valley),
            fold(free_mm(135.8, 105.0, 45.0), Direction::Valley),
            fold(free_mm(135.8, 105.0, 135.0), Direction::Valley),
            crease(free_mm(kx, 0.0, 90.0)),
            fold(free_mm(0.0, ky, 180.0), Direction::Mountain),
            crease(free_mm(kx, ky, 135.0)),
            fold(free_mm(kx, ky, 90.0), Direction::Valley),
        ],
    );
    let packet = squashed(&tip_over, &free_mm(kx, ky, 270.0), FlapChoice::Only(vec![0]));
    // The nose, the far end of the spine, lands on the hinge at L.
    for place in places(&packet, DVec2::new(0.1358, 0.105)) {
        assert!((place.x - kx / 1000.0).abs() < 1e-9, "the nose lies at {place}");
    }
}

/// Collins' Boomerang up to its squash fold (steps 6A and 6B): US Letter
/// folded in half to 215.9 by 139.7 mm, the corner at the fold squashed
/// on a slanted hinge from the fold to the far corner of the edge, with
/// one layer in each half and 68.9° between spine and hinge. Millimetres
/// as the reader of the step photos gives them (derived; see
/// `docs/folding/fold-moves.md`). As for the Sky King, the corner is folded
/// over the hinge first.
#[test]
fn the_boomerang_folds_up_to_and_including_its_squash_fold() {
    let letter = Paper { size: SheetSize { width: 0.2159, height: 0.2794 }, ..Paper::A4_80 };
    let (v, far) = ((53.98, 139.7), (0.0, 279.4));
    let corner_over = folded(
        letter,
        &[fold(free_mm(0.0, 139.7, 180.0), Direction::Valley), fold(through_mm(v, far), Direction::Valley)],
    );
    let packet = squashed(&corner_over, &through_mm(far, v), FlapChoice::Only(vec![0]));
    // The end of the spine, the corner at the fold, lands on the hinge.
    let hinge = DVec2::new(far.0 - v.0, far.1 - v.1).normalize();
    for place in places(&packet, DVec2::new(0.0, 0.1397)) {
        let from_v = place - DVec2::new(v.0, v.1) / 1000.0;
        assert!(from_v.perp_dot(hinge).abs() < 1e-9, "the corner lies at {place}");
        assert!((from_v.length() - 0.05398).abs() < 1e-9, "the corner lies at {place}");
    }
}

/// Collins' Suzy Lock up to its squash fold (step 8A), on US Letter
/// portrait with the nose up, in millimetres as the reader of the step
/// photos gives them (derived). The squash is refused: the corner layers
/// of steps 2 to 4 lie folded over the hinge inside each half, but they
/// are joined to their half only through the body, not through the tip,
/// so they are flaps of their own (open in `docs/folding/fold-moves.md`).
#[test]
fn the_suzy_lock_tip_holds_flaps_that_no_half_takes_along() {
    let letter = Paper { size: SheetSize { width: 0.2159, height: 0.2794 }, ..Paper::A4_80 };
    let (kx, ky) = (107.95, 150.0);
    let tip_over = folded(
        letter,
        &[
            crease(through_mm((0.0, 279.4), (215.9, 63.5))),
            crease(through_mm((215.9, 279.4), (0.0, 63.5))),
            fold(through_mm((0.0, 63.5), (89.4, 279.4)), Direction::Valley),
            fold(through_mm((126.5, 279.4), (215.9, 63.5)), Direction::Valley),
            fold(free_mm(0.0, 171.45, 0.0), Direction::Valley),
            fold(through_mm((0.0, 63.5), (kx, 171.45)), Direction::Valley),
            fold(through_mm((kx, 171.45), (215.9, 63.5)), Direction::Valley),
            crease(free_mm(0.0, ky, 0.0)),
            fold(free_mm(kx, 0.0, 90.0), Direction::Mountain),
            fold(free_mm(kx, ky, 0.0), Direction::Valley),
        ],
    );
    let line = free_mm(kx, ky, 180.0);
    // The main layers alone: the corner layers block them.
    let main = squash_step(&tip_over, &line, &FlapChoice::Only(vec![0]));
    assert!(matches!(main, Err(FoldError::Blocked { .. })), "{main:?}");
    // With a corner flap: no two halves.
    let with_corner = squash_step(&tip_over, &line, &FlapChoice::Only(vec![0, 1]));
    assert!(matches!(with_corner, Err(FoldError::NoSpine { .. })), "{with_corner:?}");
}

/// The nose of a dart: both top corners folded to the centre line, the
/// sheet folded in half, the tip folded down across the spine and
/// squashed. The squashed flap holds the corner flaps inside it.
#[test]
fn the_nose_of_a_dart_squashes_with_its_corner_flaps_inside() {
    let corner = |moving: (f64, f64)| Step::Fold {
        line: LineSpec::EdgeOnto {
            moving: (at(moving.0, moving.1), at(0.105, 0.297)),
            target: (at(0.105, 0.0), at(0.105, 0.297)),
        },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let tip_down = folded(
        Paper::A4_80,
        &[
            corner((0.0, 0.297)),
            corner((0.21, 0.297)),
            fold(free(0.105, 0.0, 270.0), Direction::Valley),
            fold(free(0.105, 0.2, 0.0), Direction::Valley),
        ],
    );
    let packet = squashed(&tip_down, &free(0.105, 0.2, 180.0), FlapChoice::Only(vec![0]));
    for place in places(&packet, DVec2::new(0.105, 0.297)) {
        assert!((place.y - 0.2).abs() < 1e-9, "the tip of the spine lies at {place}");
    }
}
