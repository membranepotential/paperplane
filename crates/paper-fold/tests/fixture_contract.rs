//! The hand-made planes of `fixtures` that flight and rendering are tested
//! against: where each panel lies, at which height in the stack, and which
//! paper it is made of. Found by the mutation run of 2026-12-11
//! (docs/architecture/test-quality.md, weakness row 120): the fixtures' own
//! tests checked mass and balance only.

use paper_fold::{Panel, PlaneGeometry, fixtures};
use paper_geom::{DVec2, DVec3};

/// Paper does not stretch: every two corners of a panel lie as far apart
/// in space as on the sheet.
fn is_the_paper_moved_rigidly(panel: &Panel) -> bool {
    let (outline, paper) = (panel.outline(), panel.paper_points());
    (0..outline.len()).all(|i| {
        (0..outline.len()).all(|j| (outline[i].distance(outline[j]) - paper[i].distance(paper[j])).abs() < 1e-12)
    })
}

fn on_the_sheet(plane: &PlaneGeometry) -> bool {
    let size = plane.paper().size;
    let inside = |p: &DVec2| p.x > -1e-12 && p.y > -1e-12 && p.x < size.width + 1e-12 && p.y < size.height + 1e-12;
    plane.panels().iter().all(|panel| panel.paper_points().iter().all(inside))
}

/// Its doc comment: an A4 sheet lying flat, long side along x, centred on
/// the origin. The paper point (u, v) lies at x = v − 0.1485, z = u − 0.105.
#[test]
fn the_flat_sheet_lies_centred_on_the_origin() {
    let plane = fixtures::flat_sheet();
    let [panel] = plane.panels() else { panic!("one panel") };
    for (corner, paper) in panel.outline().iter().zip(panel.paper_points()) {
        let expected = DVec3::new(paper.y - 0.297 / 2.0, 0.0, paper.x - 0.21 / 2.0);
        assert!(corner.distance(expected) < 1e-12, "{paper} lies at {corner}, not {expected}");
    }
}

/// The weighted plate: a wing of 5 cm chord, its leading edge folded back
/// onto itself in strips of 5 mm like an accordion. Layer j lies at the
/// middle of the j-th thickness, (j + 0.5) · 0.1 mm. The wing is the paper
/// from v = 0 to 0.05; strip j is the paper from 0.05 + (j − 1) · 0.005 to
/// 0.05 + j · 0.005. Each strip is joined to the layer below it at a fold:
/// the paper points of that fold lie at the same place in x and z in both.
#[test]
fn the_weighted_plate_stacks_its_strips_like_an_accordion() {
    const CHORD: f64 = 0.05;
    const STRIP: f64 = 0.005;
    const T: f64 = 0.0001;
    let plane = fixtures::weighted_plate(3);
    assert!(on_the_sheet(&plane));
    for (j, panel) in plane.panels().iter().enumerate() {
        assert!(is_the_paper_moved_rigidly(panel), "layer {j} is stretched");
        let height = (j as f64 + 0.5) * T;
        assert!(panel.outline().iter().all(|corner| (corner.y - height).abs() < 1e-15), "layer {j} is not at {height}");
        let (from, to) = if j == 0 { (0.0, CHORD) } else { (CHORD + (j - 1) as f64 * STRIP, CHORD + j as f64 * STRIP) };
        let v = panel.paper_points().iter().map(|point| point.y);
        let (low, high) = v.clone().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        assert!((low - from).abs() < 1e-12 && (high - to).abs() < 1e-12, "layer {j} is paper {low} to {high}");
    }
    for pair in plane.panels().windows(2) {
        // Every paper point that both panels hold lies at one place, up to
        // the thickness between them.
        for (paper, corner) in pair[1].paper_points().iter().zip(pair[1].outline()) {
            let below = pair[0].paper_points().iter().zip(pair[0].outline()).find(|(p, _)| p.distance(*paper) < 1e-12);
            if let Some((_, under)) = below {
                assert!((corner.x - under.x).abs() < 1e-12 && (corner.z - under.z).abs() < 1e-12, "{paper} is torn");
            }
        }
        let shared =
            pair[1].paper_points().iter().filter(|p| pair[0].paper_points().iter().any(|q| q.distance(**p) < 1e-12));
        assert_eq!(shared.count(), 2, "two neighbouring layers share the two ends of their fold");
    }
}

/// The dart: "each layer sits at its position in the stack". Layer `rank`
/// of the wing lies at the middle of its thickness, (rank + 0.5) · t, and
/// in the keel the unfolded layer lies outermost, at (3.5 − rank) · t from
/// the centre plane on either side.
#[test]
fn the_dart_puts_each_layer_at_its_place_in_the_stack() {
    const T: f64 = 0.0001;
    let plane = fixtures::dart();
    for panel in plane.panels() {
        assert!(is_the_paper_moved_rigidly(panel));
        let rank = f64::from(panel.stack_rank());
        let wing = panel.normal().distance(DVec3::Y) < 1e-9 || panel.normal().distance(-DVec3::Y) < 1e-9;
        let (coordinate, expected): (fn(&DVec3) -> f64, f64) =
            if wing { (|c| c.y, (rank + 0.5) * T) } else { (|c| c.z.abs(), (3.5 - rank) * T) };
        assert!(
            panel.outline().iter().all(|corner| (coordinate(corner) - expected).abs() < 1e-12),
            "a {} panel of layer {rank} is not at {expected}",
            if wing { "wing" } else { "keel" }
        );
    }
}
