//! Hand-made planes. The flight simulation and the renderer are developed and
//! tested against these, independent of the folding code.

use paper_geom::{ConvexPolygon, DVec2, DVec3, Grammage, Line2, Thickness};

use crate::{Panel, Paper, PlaneGeometry, SheetSize};

/// An unfolded A4 sheet of copy paper, lying flat, long side along `x`,
/// centred on the origin.
pub fn flat_sheet() -> PlaneGeometry {
    let paper = Paper::A4_80;
    let (w, h) = (paper.size.width, paper.size.height);
    let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let outline = corners.iter().map(|&(u, v)| DVec3::new(v - h / 2.0, 0.0, u - w / 2.0)).collect();
    let paper_points = corners.iter().map(|&(u, v)| DVec2::new(u, v)).collect();
    let panel = Panel::new(outline, paper_points, 0).expect("the flat sheet is a valid panel");
    PlaneGeometry::new(paper, vec![panel])
}

/// A small rectangular wing, 5 cm along `x` and 15 cm along `z`, whose leading
/// edge (at `+x`) is folded back onto itself `folds` times in strips 5 mm wide.
///
/// More folds move the centre of mass forward. This is the plate of Li et al.
/// (2022), see `docs/research/02-aerodynamics.md`: with the centre of mass at
/// mid-chord it tumbles, further forward it glides, still further it dives.
pub fn weighted_plate(folds: u32) -> PlaneGeometry {
    const CHORD: f64 = 0.05;
    const SPAN: f64 = 0.15;
    const STRIP: f64 = 0.005;
    let paper = Paper {
        size: SheetSize { width: SPAN, height: CHORD + f64::from(folds) * STRIP },
        grammage: Grammage::from_gsm(80.0),
        thickness: Thickness::from_mm(0.1),
    };
    let t = paper.thickness.metres();
    // Layer 0 is the wing. Layer j ≥ 1 is the j-th strip, folded like an
    // accordion, so every second strip is mirrored on the paper.
    let layer = |j: u32| {
        let (x_back, x_front) = if j == 0 { (-CHORD / 2.0, CHORD / 2.0) } else { (CHORD / 2.0 - STRIP, CHORD / 2.0) };
        let v_of = move |x: f64| match j {
            0 => x + CHORD / 2.0,
            j if j % 2 == 1 => CHORD + f64::from(j - 1) * STRIP + (CHORD / 2.0 - x),
            j => CHORD + f64::from(j - 1) * STRIP + (x - (CHORD / 2.0 - STRIP)),
        };
        let corners = [(-SPAN / 2.0, x_back), (SPAN / 2.0, x_back), (SPAN / 2.0, x_front), (-SPAN / 2.0, x_front)];
        let y = (f64::from(j) + 0.5) * t;
        let outline = corners.iter().map(|&(z, x)| DVec3::new(x, y, z)).collect();
        let paper_points = corners.iter().map(|&(z, x)| DVec2::new(z + SPAN / 2.0, v_of(x))).collect();
        Panel::new(outline, paper_points, j).expect("a strip of the weighted plate is a valid panel")
    };
    PlaneGeometry::new(paper, (0..=folds).map(layer).collect())
}

/// The classic dart, folded from an A4 sheet of copy paper as Fold'N Fly
/// publishes it ("Basic Dart", <https://www.foldnfly.com/1.html>):
///
/// 1. Crease the sheet in half lengthwise.
/// 2. Fold both top corners to the centre line.
/// 3. Fold both slanted edges to the centre line.
/// 4. Fold in half, the flaps inside.
/// 5. Fold both wings down, each slanted edge onto the centre fold, and open
///    them level.
///
/// The wing folds run through the nose, 11.25° from the centre fold, so the
/// keel is a triangle that is 57.9 mm deep at the tail. The origin is the
/// middle of the wing folds and `x` runs along them, as in the preset
/// `classic_dart.ron`.
///
/// All layers are present, so the mass equals the mass of the sheet and the
/// nose is as heavy as on the real plane. The heights of the layers are
/// approximate: each layer sits at its position in the stack, not on top of
/// the layers that happen to lie below it.
pub fn dart() -> PlaneGeometry {
    let paper = Paper::A4_80;
    let t = paper.thickness.metres();
    let half_width = paper.size.width / 2.0;
    let length = paper.size.height;

    // One half of the plane before steps 4 and 5, in "half coordinates":
    // (d, s) with d the distance from the nose along the centre line and s the
    // distance from the centre line.
    let nose = DVec2::ZERO;
    let corner_fold = Line2::through(nose, DVec2::new(1.0, 1.0)).expect("distinct points");
    let edge_fold = Line2::through(nose, DVec2::from_angle(std::f64::consts::FRAC_PI_8)).expect("distinct points");
    let tan = std::f64::consts::FRAC_PI_8.tan();
    let on_edge_fold = DVec2::new(half_width, half_width * tan);
    let on_centre = DVec2::new(half_width * std::f64::consts::SQRT_2, 0.0);
    let side = DVec2::new(half_width / tan, half_width);

    // The four layers of one half, bottom to top, each with the function that
    // maps a point of the layer back to where it was before folding.
    type Unfold = Box<dyn Fn(DVec2) -> DVec2>;
    let layers: [(Vec<DVec2>, Unfold); 4] = [
        // The part of the sheet that never moved.
        (vec![nose, DVec2::new(length, 0.0), DVec2::new(length, half_width), side], Box::new(|p| p)),
        // The corner folded in step 2, as far as step 3 left it in place.
        (vec![nose, DVec2::new(half_width, 0.0), on_edge_fold], Box::new(move |p| corner_fold.reflect(p))),
        // The rest of that corner, folded again in step 3.
        (vec![nose, on_centre, on_edge_fold], Box::new(move |p| corner_fold.reflect(edge_fold.reflect(p)))),
        // The slanted edge folded in step 3.
        (vec![nose, on_centre, side], Box::new(move |p| edge_fold.reflect(p))),
    ];

    // The wing fold halves the angle between the centre fold and the fold of
    // step 3. `along` and `across` are the coordinates of a point of the
    // half along the wing fold and at a right angle to it, toward the wing.
    let wing_fold_direction = DVec2::from_angle(std::f64::consts::FRAC_PI_8 / 2.0);
    let wing_fold = Line2::new(nose, wing_fold_direction).expect("unit direction");
    let along = move |p: DVec2| wing_fold_direction.dot(p);
    let across = move |p: DVec2| wing_fold_direction.perp_dot(p);
    let middle = length / 2.0 / wing_fold_direction.x;
    let mut panels = Vec::new();
    for (rank, (corners, unfold)) in layers.iter().enumerate() {
        let layer = ConvexPolygon::new(corners.clone()).expect("each layer is a convex polygon");
        let split = layer.split(&wing_fold);
        let height = rank as f64 + 0.5;
        // `mirror` is +1 for the right half of the plane and -1 for the left.
        for mirror in [1.0, -1.0] {
            let to_paper = |p: DVec2| {
                let flat = unfold(p);
                DVec2::new(half_width + mirror * flat.y, length - flat.x)
            };
            let x = |p: DVec2| middle - along(p);
            // The wing: level, layers stacking upward.
            let wing = split.left.as_ref().map(|part| {
                let place = |p: DVec2| DVec3::new(x(p), height * t, mirror * across(p));
                (part, Box::new(place) as Box<dyn Fn(DVec2) -> DVec3>)
            });
            // The keel: vertical, the unfolded layer outermost.
            let keel = split.right.as_ref().map(|part| {
                let place = |p: DVec2| DVec3::new(x(p), across(p), mirror * (4.0 - height) * t);
                (part, Box::new(place) as Box<dyn Fn(DVec2) -> DVec3>)
            });
            for (part, place) in wing.into_iter().chain(keel) {
                let mut outline: Vec<DVec3> = part.vertices().iter().map(|&p| place(p)).collect();
                let mut paper_points: Vec<DVec2> = part.vertices().iter().map(|&p| to_paper(p)).collect();
                if mirror < 0.0 {
                    // The mirror image turns the other way round.
                    outline.reverse();
                    paper_points.reverse();
                }
                panels.push(Panel::new(outline, paper_points, rank as u32).expect("a dart panel is valid"));
            }
        }
    }
    PlaneGeometry::new(paper, panels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PaperSide;

    fn centre_of_mass(plane: &PlaneGeometry) -> DVec3 {
        let weighted: DVec3 = plane.panels().iter().map(|p| p.centroid() * plane.panel_mass(p)).sum();
        weighted / plane.mass()
    }

    #[test]
    fn flat_sheet_weighs_as_much_as_the_paper() {
        let plane = flat_sheet();
        assert!((plane.mass() - plane.paper().mass()).abs() < 1e-12);
        assert!(plane.panels()[0].normal().distance(DVec3::Y) < 1e-12);
        assert_eq!(plane.panels()[0].facing(), PaperSide::Front);
    }

    #[test]
    fn folding_the_leading_edge_moves_the_mass_forward() {
        let plain = weighted_plate(0);
        let folded = weighted_plate(6);
        assert!(centre_of_mass(&plain).x.abs() < 1e-12);
        assert!(centre_of_mass(&folded).x > 0.005);
        assert!((folded.mass() - folded.paper().mass()).abs() < 1e-12);
        assert_eq!(folded.panels()[1].facing(), PaperSide::Back);
        assert_eq!(folded.panels()[2].facing(), PaperSide::Front);
    }

    #[test]
    fn dart_uses_the_whole_sheet() {
        let plane = dart();
        assert!((plane.mass() - plane.paper().mass()).abs() < 1e-9);
        for panel in plane.panels() {
            for point in panel.paper_points() {
                assert!(plane.paper().outline().contains(*point), "{point} lies off the sheet");
            }
        }
    }

    #[test]
    fn dart_is_symmetric_and_balanced_ahead_of_the_wing() {
        let plane = dart();
        let com = centre_of_mass(&plane);
        assert!(com.z.abs() < 1e-9, "centre of mass is off the centre plane: {com}");
        // The nose is at x = +0.1514, the tail of the wings at -0.1604. The
        // centre of mass lies 16.3 cm behind the nose, at 52 % of the length.
        let nose = plane.panels().iter().flat_map(|p| p.outline()).map(|c| c.x).fold(f64::MIN, f64::max);
        assert!((nose - 0.1514).abs() < 1e-4, "the nose is at {nose}");
        let behind_nose = nose - com.x;
        assert!((0.160..0.167).contains(&behind_nose), "centre of mass {behind_nose} m behind the nose");
    }

    #[test]
    fn dart_wings_are_level_and_the_keel_is_vertical() {
        let plane = dart();
        let wings = plane.panels().iter().filter(|p| p.normal().distance(DVec3::Y) < 1e-9).count();
        let keel = plane.panels().iter().filter(|p| p.normal().y.abs() < 1e-9).count();
        assert_eq!(wings + keel, plane.panels().len());
        assert!(wings >= 4 && keel >= 4);
        // The widest point of a wing is the end of the fold of step 3.
        let span = plane.panels().iter().flat_map(|p| p.outline()).map(|c| c.z).fold(0.0, f64::max);
        assert!((span - 0.0535).abs() < 1e-4, "half span is {span}");
        // The keel is a triangle: nothing at the nose, 57.9 mm deep at the tail.
        let depth = plane.panels().iter().flat_map(|p| p.outline()).map(|c| -c.y).fold(0.0, f64::max);
        assert!((depth - 0.0579).abs() < 1e-4, "the keel is {depth} deep");
    }
}
