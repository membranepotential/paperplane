//! The check of the layer order that the fuzz test and the property test run
//! on every packet: no paper passes through paper.
//!
//! It works from the definition of a flat folding, not from the rules of the
//! engine, and shares no code with them. The definition is pointwise
//! (Akitaya, Demaine and Ku, "Computing Flat-Folded States", section 3.1,
//! the noncrossing conditions): take two points of the paper that land on
//! the same place of the packet, at least one of them on a crease, and look
//! at the paper right beside each of them, a tiny step to either side. Each
//! point is either inside a facet, which then lies on both sides of it, or on
//! a crease, whose two facets lie on the same side (folded) or on opposite
//! sides (flat). The paper around the two points must not cross:
//!
//! - **tortilla-tortilla**: if both reach to both sides, their order is the
//!   same on both sides;
//! - **taco-tortilla**: if one is folded to one side and the other reaches
//!   to both sides, the other does not lie between the two layers of the fold;
//! - **taco-taco**: if both are folded to the same side, they nest or lie
//!   apart; folded to opposite sides, they ask nothing of each other.
//!
//! The check finds the points geometrically. It walks along every edge of
//! every facet that is not the edge of the sheet, cuts the edge where the
//! outline of any facet meets it, and in the middle of each piece takes a
//! cross-section of the packet: a short segment across the edge. Every facet
//! that the segment meets either runs through it or ends in its middle. Two
//! facets that end there join at a crease if they hold the same point of the
//! paper. Then every two of these points are tested as above.

use paper_geom::{ConvexPolygon, DVec2, Line2};

use crate::{Facet, Packet};

/// Half the length of a cross-section. Nothing that a fold makes is smaller
/// than a hundredth of a millimetre, so a micrometre either side of a crease
/// meets only the paper that meets at the crease.
const REACH: f64 = 1e-6;

/// An outline that ends this close to the middle of a cross-section ends at
/// it. Folds put corners on their lines up to some nanometres.
const AT_THE_MIDDLE: f64 = 1e-8;

/// A piece of an edge shorter than this is not sampled: four cross-sections
/// would not fit on it.
const SHORTEST_PIECE: f64 = 8.0 * REACH;

/// Paper beside the middle of a cross-section: the facet, and whether it
/// lies ahead (in the direction of the segment) or behind.
#[derive(Debug, Clone, Copy)]
struct Beside {
    facet: usize,
    ahead: bool,
}

/// The paper at the middle of a cross-section: a facet that runs through
/// it, as the same facet on both sides, or the two facets of a crease there.
type Point = [Beside; 2];

/// The first place where paper passes through paper, if there is one.
pub(super) fn layer_order_fault(packet: &Packet) -> Option<String> {
    let outlines: Vec<ConvexPolygon> = packet.facets().iter().map(Facet::packet_outline).collect();
    for (at, across) in cross_sections(packet, &outlines) {
        let Some(points) = points_at(packet, &outlines, at, across) else { continue };
        for (index, p) in points.iter().enumerate() {
            for q in &points[index + 1..] {
                let creased = |point: &Point| point[0].facet != point[1].facet;
                if (creased(p) || creased(q)) && cross(p, q) {
                    let facets = |point: &Point| [point[0].facet, point[1].facet];
                    return Some(format!(
                        "at {at} on the packet the paper of facets {:?} and of facets {:?} passes through each other",
                        facets(p),
                        facets(q)
                    ));
                }
            }
        }
    }
    None
}

/// The paper around two points that land on the same place crosses itself.
/// The facets are listed bottom to top, so a higher position lies higher.
fn cross(p: &Point, q: &Point) -> bool {
    let above = |a: Beside, b: Beside| a.facet > b.facet;
    let both_sides = |point: &Point| point[0].ahead != point[1].ahead;
    let on = |point: &Point, ahead: bool| if point[0].ahead == ahead { point[0] } else { point[1] };
    // The taco `fold` and the tortilla `flat`: the tortilla on the side of
    // the taco is above both layers of the taco, or below both.
    let taco_tortilla = |fold: &Point, flat: &Point| {
        let beside = on(flat, fold[0].ahead);
        above(fold[0], beside) != above(fold[1], beside)
    };
    match (both_sides(p), both_sides(q)) {
        (true, true) => above(on(p, false), on(q, false)) != above(on(p, true), on(q, true)),
        (false, true) => taco_tortilla(p, q),
        (true, false) => taco_tortilla(q, p),
        (false, false) => {
            let q_between = |q: Beside| above(p[0], q) != above(p[1], q);
            p[0].ahead == q[0].ahead && q_between(q[0]) != q_between(q[1])
        }
    }
}

/// The middles of the cross-sections, each with the direction across its
/// edge, in packet coordinates.
fn cross_sections(packet: &Packet, outlines: &[ConvexPolygon]) -> Vec<(DVec2, DVec2)> {
    let size = packet.paper().size;
    let on_the_rim = |a: DVec2, b: DVec2| {
        let at = |value: f64, edge: f64| (value - edge).abs() < 1e-9;
        (at(a.x, 0.0) && at(b.x, 0.0))
            || (at(a.y, 0.0) && at(b.y, 0.0))
            || (at(a.x, size.width) && at(b.x, size.width))
            || (at(a.y, size.height) && at(b.y, size.height))
    };
    let mut middles = Vec::new();
    for facet in packet.facets() {
        for (a, b) in facet.outline.edges().filter(|&(a, b)| !on_the_rim(a, b)) {
            let (from, to) = (facet.placement.apply(a), facet.placement.apply(b));
            let Some(line) = Line2::through(from, to) else { continue };
            let length = line.param(to);
            // Where the outline of a facet meets the edge: a corner on it, or
            // an edge that crosses it.
            let mut cuts = vec![0.0, length];
            for outline in outlines.iter().filter(|outline| near(outline, from, to)) {
                for (u, w) in outline.edges() {
                    let (du, dw) = (line.signed_distance(u), line.signed_distance(w));
                    if du.abs() < AT_THE_MIDDLE {
                        cuts.push(line.param(u));
                    } else if du * dw < 0.0 && dw.abs() >= AT_THE_MIDDLE {
                        cuts.push(line.param(u + (w - u) * (du / (du - dw))));
                    }
                }
            }
            cuts.retain(|&cut| (0.0..=length).contains(&cut));
            cuts.sort_by(f64::total_cmp);
            let across = line.left_normal();
            let pieces = cuts.windows(2).filter(|piece| piece[1] - piece[0] > SHORTEST_PIECE);
            middles.extend(pieces.map(|piece| (line.at((piece[0] + piece[1]) / 2.0), across)));
        }
    }
    middles
}

/// True if the outline reaches near the segment from `from` to `to`.
fn near(outline: &ConvexPolygon, from: DVec2, to: DVec2) -> bool {
    let corners = outline.vertices();
    let (low, high) =
        corners.iter().fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), &c| (lo.min(c), hi.max(c)));
    let margin = DVec2::splat(REACH);
    (low - margin).cmple(from.max(to)).all() && from.min(to).cmple(high + margin).all()
}

/// The paper at the middle `at` of a cross-section across `across`: every
/// facet that runs through it, and every crease there. `None` if some
/// outline ends near the middle but not at it, where no cross-section of
/// this length tells what meets.
fn points_at(packet: &Packet, outlines: &[ConvexPolygon], at: DVec2, across: DVec2) -> Option<Vec<Point>> {
    let section = Line2::new(at, across)?;
    let mut points = Vec::new();
    // Facets that end at the middle, with the point of the paper they hold there.
    let mut ends: Vec<(Beside, DVec2)> = Vec::new();
    for (facet, outline) in outlines.iter().enumerate().filter(|(_, outline)| near(outline, at, at)) {
        let Some((enter, exit)) = outline.line_interval(&section) else { continue };
        if exit < -REACH || enter > REACH {
            continue;
        }
        let ends_here = |position: f64| position.abs() <= AT_THE_MIDDLE;
        let paper = || packet.facets()[facet].placement.inverse().apply(at);
        match (enter < -REACH, exit > REACH) {
            (true, true) => points.push([Beside { facet, ahead: false }, Beside { facet, ahead: true }]),
            (false, true) if ends_here(enter) => ends.push((Beside { facet, ahead: true }, paper())),
            (true, false) if ends_here(exit) => ends.push((Beside { facet, ahead: false }, paper())),
            _ => return None,
        }
    }
    // Two facets that hold the same point of the paper meet at a crease.
    // A facet that holds it alone ends at the edge of the sheet.
    let mut paired = vec![false; ends.len()];
    for first in 0..ends.len() {
        let same: Vec<usize> =
            (first..ends.len()).filter(|&other| ends[other].1.distance(ends[first].1) < AT_THE_MIDDLE).collect();
        if paired[first] {
            continue;
        }
        match same.as_slice() {
            [_] => {}
            &[one, other] => points.push([ends[one].0, ends[other].0]),
            _ => return None,
        }
        same.iter().for_each(|&end| paired[end] = true);
    }
    Some(points)
}
