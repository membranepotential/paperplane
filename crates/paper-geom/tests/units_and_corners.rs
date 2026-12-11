//! Values that the rest of the workspace reads from `paper-geom` and that
//! the unit tests next to the code do not pin: the trigonometry and the
//! grammage of the unit types, the dropping of repeated corners when a
//! polygon is built, and the length below which two points give no line.
//! Found by the mutation run of 2026-12-11 (docs/architecture/test-quality.md).

use paper_geom::{Angle, ConvexPolygon, DVec2, Grammage, LENGTH_EPS, Line2};

/// The textbook values sin 30° = cos 60° = 1/2 and sin 90° = 1, cos 180° = −1.
#[test]
fn sine_and_cosine_give_the_textbook_values() {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-15;
    assert!(close(Angle::from_degrees(30.0).sin(), 0.5));
    assert!(close(Angle::from_degrees(60.0).cos(), 0.5));
    assert!(close(Angle::from_degrees(90.0).sin(), 1.0));
    assert!(close(Angle::from_degrees(90.0).cos(), 0.0));
    assert!(close(Angle::from_degrees(180.0).cos(), -1.0));
    assert!(close(Angle::from_degrees(-30.0).sin(), -0.5));
}

/// Copy paper is sold as 80 g/m², card as 300 g/m²; the value reads back
/// in the unit it was given in, and in kg/m² a thousandth of it.
#[test]
fn grammage_reads_back_in_grams_per_square_metre() {
    for gsm in [80.0, 300.0] {
        let grammage = Grammage::from_gsm(gsm);
        assert!((grammage.gsm() - gsm).abs() < 1e-12, "{gsm} g/m² reads back as {}", grammage.gsm());
        assert!((grammage.kg_per_m2() - gsm / 1000.0).abs() < 1e-15);
    }
}

fn square() -> [DVec2; 4] {
    [DVec2::new(0.0, 0.0), DVec2::new(0.1, 0.0), DVec2::new(0.1, 0.1), DVec2::new(0.0, 0.1)]
}

/// The module's rule: no two neighbouring corners closer than `LENGTH_EPS`.
/// A corner given twice, exactly or a rounding step apart, is one corner.
#[test]
fn a_corner_given_twice_is_one_corner() {
    let [a, b, c, d] = square();
    let hair = DVec2::new(LENGTH_EPS / 2.0, 0.0);
    for twice in [b, b + hair] {
        let polygon = ConvexPolygon::new(vec![a, b, twice, c, d]).expect("a square");
        assert_eq!(polygon.vertices().len(), 4, "the second copy {twice} is kept");
    }
}

/// The corners are a closed ring: the first corner repeated at the end, as
/// a closed path is often written, is the same corner.
#[test]
fn the_first_corner_repeated_at_the_end_is_one_corner() {
    let [a, b, c, d] = square();
    let hair = DVec2::new(0.0, LENGTH_EPS / 2.0);
    for again in [a, a + hair] {
        let polygon = ConvexPolygon::new(vec![a, b, c, d, again]).expect("a square");
        assert_eq!(polygon.vertices().len(), 4, "the closing copy {again} is kept");
    }
}

/// Two points less than `LENGTH_EPS` apart count as one point (the crate's
/// definition of the tolerance), so they give no line and no bisector; two
/// points just over it do.
#[test]
fn points_closer_than_the_length_tolerance_give_no_line() {
    let a = DVec2::new(0.05, 0.02);
    let near = a + DVec2::new(LENGTH_EPS / 2.0, 0.0);
    let far = a + DVec2::new(2.0 * LENGTH_EPS, 0.0);
    assert_eq!(Line2::through(a, near), None);
    assert_eq!(Line2::bisector(a, near), None);
    assert!(Line2::through(a, far).is_some());
    assert!(Line2::bisector(a, far).is_some());
}
