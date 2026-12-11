//! Guide lines are segments, not endless lines (D71). Found by the mutation
//! run of 2026-12-11 (docs/architecture/test-quality.md, weakness row 120):
//! a guide line could count as its whole line, and no test noticed.

use paper_fold::{CreaseKind, Direction, FlapChoice, LineSpec, Packet, Paper, Step, fold_step};
use paper_geom::{Angle, DVec2, Line2};

fn free(x: f64, y: f64, degrees: f64) -> LineSpec {
    LineSpec::Free { point: DVec2::new(x, y), direction: Angle::from_degrees(degrees) }
}

/// The bottom 10 cm folded up onto y = 0.1 to 0.2, then a crease step
/// through (0.05, 0.1) at 60° on the packet. On the sheet it leaves two
/// guide segments that start at that point: one on the sheet above y = 0.1,
/// up and to the right at 60° to the top edge, and its mirror image on the
/// strip below, down and to the right at −60° to the bottom edge. Where
/// the lines of these segments continue past their common end, at 240° and
/// 120°, the paper has no guide line: the crease step never crossed it.
#[test]
fn a_guide_line_ends_where_its_crease_step_left_the_paper() {
    let steps = [
        Step::Fold { line: free(0.0, 0.1, 180.0), direction: Direction::Valley, flaps: FlapChoice::All },
        Step::Crease(free(0.05, 0.1, 60.0)),
    ];
    let packet = steps.iter().fold(Packet::unfolded(Paper::A4_80).unwrap(), |packet, step| {
        fold_step(&packet, step).unwrap_or_else(|error| panic!("{step:?} is refused: {error}"))
    });
    let start = DVec2::new(0.05, 0.1);
    let guides: Vec<(DVec2, DVec2)> = packet
        .creases()
        .into_iter()
        .filter(|crease| crease.kind == CreaseKind::Guide)
        .map(|crease| (crease.from, crease.to))
        .collect();
    // The length of guide line on the ray from the start at `degrees`.
    let along = |degrees: f64| -> f64 {
        let ray = Line2::new(start, DVec2::from_angle(f64::to_radians(degrees))).unwrap();
        let on_ray = |p: DVec2| ray.signed_distance(p).abs() < 1e-9 && ray.param(p) > -1e-9;
        guides.iter().filter(|&&(a, b)| on_ray(a) && on_ray(b)).map(|(a, b)| a.distance(*b)).sum()
    };
    // From the start to the top edge at y = 0.297, and to the bottom edge.
    let (up, down) = (0.197 / 60_f64.to_radians().sin(), 0.1 / 60_f64.to_radians().sin());
    assert!((along(60.0) - up).abs() < 1e-9, "{} of guide line up to the right", along(60.0));
    assert!((along(-60.0) - down).abs() < 1e-9, "{} of guide line down to the right", along(-60.0));
    assert_eq!(along(120.0), 0.0, "a guide line where none was creased");
    assert_eq!(along(240.0), 0.0, "a guide line where none was creased");
}
