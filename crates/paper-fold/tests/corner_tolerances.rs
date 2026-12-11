//! When a fold line counts as going through a corner, as passing it too
//! closely, or as passing it by (D7, D71). Each tolerance is pinned from
//! both sides. Found by the mutation run of 2026-12-11
//! (docs/architecture/test-quality.md, weakness row 120): the values could
//! change tenfold unnoticed.

use paper_fold::{Direction, FlapChoice, LineSpec, Packet, Paper, Step, fold_step, resolve_line};
use paper_geom::{Angle, DVec2};

/// The line at 135° that passes the corner (0.21, 0) of the sheet `offset`
/// metres away. It crosses the sheet, which the corner belongs to.
fn beside_the_corner(offset: f64) -> LineSpec {
    let corner = DVec2::new(0.21, 0.0);
    let across = DVec2::new(1.0, 1.0).normalize();
    LineSpec::Free { point: corner + across * offset, direction: Angle::from_degrees(135.0) }
}

/// A line closer to a corner than a tenth of `LENGTH_EPS` (0.1 nm) goes
/// through it, up to rounding, and is used as it is. Farther away, but
/// within a hundredth of a millimetre, it grazes the corner and is moved
/// onto it.
#[test]
fn a_line_a_tenth_of_a_nanometre_from_a_corner_goes_through_it() {
    let sheet = Packet::unfolded(Paper::A4_80).unwrap();
    let through = resolve_line(&sheet, &beside_the_corner(0.05e-9)).unwrap();
    assert!(!through.is_snapped(), "0.05 nm away: {through:?}");
    for offset in [0.5e-9, 5e-9] {
        let grazing = resolve_line(&sheet, &beside_the_corner(offset)).unwrap();
        assert!(grazing.is_snapped(), "{offset} m away is not moved onto the corner");
        assert!(grazing.line.signed_distance(DVec2::new(0.21, 0.0)).abs() < 1e-15);
    }
}

/// The bottom strip folded up onto y = 0.05 to 0.1. A line along
/// y = 0.100005 crosses the sheet but not the strip; it passes the strip's
/// top corners 5 µm away. Only corners of paper that the line crosses are
/// moved onto (a cut there would leave a sliver); the strip is not cut, so
/// the line stays where it is.
#[test]
fn a_line_beside_the_corner_of_paper_it_does_not_cross_stays() {
    let strip = Step::Fold {
        line: LineSpec::Free { point: DVec2::new(0.0, 0.05), direction: Angle::from_degrees(180.0) },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let packet = fold_step(&Packet::unfolded(Paper::A4_80).unwrap(), &strip).unwrap();
    let line = LineSpec::Free { point: DVec2::new(0.0, 0.100005), direction: Angle::from_degrees(0.0) };
    let resolved = resolve_line(&packet, &line).unwrap();
    assert!(!resolved.is_snapped(), "{resolved:?}");
    assert_eq!(resolved.line, resolved.constructed);
}
