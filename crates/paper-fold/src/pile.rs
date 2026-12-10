//! The thickest place of a flat packet: where the most layers lie on each
//! other, and how many.
//!
//! The layer heights of `stack` come from the longest chain of facets that
//! overlap pair by pair. Such a chain need not have a place in common: the
//! first facet can lie under the left end of the second and the third on its
//! right end. The count here is of one place.
//!
//! The search divides the packet. A region and the facets that reach into
//! it are cut along an edge of a facet that covers the region in part, until
//! every facet that is left covers its whole region. A region that holds no
//! more facets than a place already found is not divided further.

use paper_geom::{AREA_EPS, ConvexPolygon, DVec2, Line2};

use crate::overlap::Bounds;

/// The most layers at one place of a packet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThickestPlace {
    /// How many layers lie on each other there. At least 1.
    pub layers: usize,
    /// A point of that place, in packet coordinates: the middle of the
    /// region that all these layers cover.
    pub at: DVec2,
}

/// A facet of the packet that reaches into a region.
#[derive(Debug, Clone, Copy)]
struct Reach<'a> {
    outline: &'a ConvexPolygon,
    bounds: Bounds,
}

/// The thickest place of the facets `outlines`, given in packet
/// coordinates. `None` for no facets.
///
/// A place counts if it is larger than the tolerance for areas, so layers
/// that only touch along an edge do not lie on each other.
pub(crate) fn thickest_place(outlines: &[ConvexPolygon]) -> Option<ThickestPlace> {
    let corners = outlines.iter().flat_map(|outline| outline.vertices().iter().copied());
    let (min, max) = corners
        .fold((DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)), |(min, max), p| (min.min(p), max.max(p)));
    let whole = ConvexPolygon::new(vec![min, DVec2::new(max.x, min.y), max, DVec2::new(min.x, max.y)]).ok()?;
    let facets: Vec<Reach<'_>> =
        outlines.iter().map(|outline| Reach { outline, bounds: Bounds::of(outline) }).collect();
    let mut best = ThickestPlace { layers: 0, at: whole.centroid() };
    divide(&whole, &facets, &mut best);
    (best.layers > 0).then_some(best)
}

/// The part of `facet` inside `region`, if it is a place.
fn inside(region: &ConvexPolygon, bounds: &Bounds, facet: &Reach<'_>) -> Option<ConvexPolygon> {
    if !facet.bounds.overlaps(bounds) {
        return None;
    }
    facet.outline.intersection(region).filter(|part| part.area() > AREA_EPS)
}

/// Looks for a place in `region` with more layers than `best`. Every facet
/// of `facets` reaches into the region.
fn divide(region: &ConvexPolygon, facets: &[Reach<'_>], best: &mut ThickestPlace) {
    if facets.len() <= best.layers {
        return;
    }
    let area = region.area();
    // A line along an edge of a facet that leaves a place on both sides.
    let cut = facets.iter().find_map(|facet| {
        let covered = facet.outline.intersection(region).map_or(0.0, |part| part.area());
        if covered > area - AREA_EPS {
            return None;
        }
        facet.outline.edges().filter_map(|(from, to)| Line2::through(from, to)).find_map(|line| {
            let split = region.split(&line);
            let (left, right) = (split.left?, split.right?);
            (left.area() > AREA_EPS && right.area() > AREA_EPS).then_some((left, right))
        })
    });
    let Some((left, right)) = cut else {
        // Every facet covers the region, up to less than a place.
        *best = ThickestPlace { layers: facets.len(), at: region.centroid() };
        return;
    };
    let reaching = |part: &ConvexPolygon| -> Vec<Reach<'_>> {
        let bounds = Bounds::of(part);
        facets.iter().filter(|facet| inside(part, &bounds, facet).is_some()).copied().collect()
    };
    let mut parts = [(reaching(&left), left), (reaching(&right), right)];
    // The side with more facets first: it raises `best` sooner, which
    // spares the other side.
    parts.sort_by_key(|(facets, _)| std::cmp::Reverse(facets.len()));
    for (facets, part) in &parts {
        divide(part, facets, best);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> ConvexPolygon {
        ConvexPolygon::new(vec![
            DVec2::new(x, y),
            DVec2::new(x + width, y),
            DVec2::new(x + width, y + height),
            DVec2::new(x, y + height),
        ])
        .expect("a rectangle is convex")
    }

    /// Three facets that overlap pair by pair in a row are a chain of
    /// three, and two layers at every place.
    #[test]
    fn a_chain_of_overlaps_is_not_a_pile() {
        let chain = [rect(0.0, 0.0, 0.1, 0.1), rect(0.08, 0.0, 0.1, 0.1), rect(0.16, 0.0, 0.1, 0.1)];
        let thickest = thickest_place(&chain).expect("there is paper");
        assert_eq!(thickest.layers, 2);
        let there = chain.iter().filter(|facet| facet.contains(thickest.at)).count();
        assert_eq!(there, 2, "the place named holds the layers counted");
    }

    #[test]
    fn facets_side_by_side_are_one_layer_and_a_pile_counts_every_layer() {
        let side_by_side = [rect(0.0, 0.0, 0.1, 0.1), rect(0.1, 0.0, 0.1, 0.1)];
        assert_eq!(thickest_place(&side_by_side).map(|place| place.layers), Some(1));
        let pile: Vec<ConvexPolygon> = (0..7).map(|layer| rect(0.01 * f64::from(layer), 0.0, 0.1, 0.1)).collect();
        let thickest = thickest_place(&pile).expect("there is paper");
        assert_eq!(thickest.layers, 7);
        assert!(thickest.at.x > 0.06 && thickest.at.x < 0.1, "where all seven lie: {}", thickest.at);
        assert_eq!(thickest_place(&[]), None);
    }
}
