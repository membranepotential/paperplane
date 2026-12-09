//! Aerodynamic surfaces: groups of panels that lie in one plane and that the
//! air sees as one plate. See `docs/flight/README.md`, section "Aerodynamic
//! surfaces".

use paper_fold::Panel;
use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3, LENGTH_EPS, Line2};

/// Two parallel panels that touch or overlap, and whose planes lie closer
/// together than this, in metres, are one plate to the air: a gap of 1 mm is
/// far below any chord. Layers of a stack lie one paper thickness apart
/// (0.1 mm for copy paper), and where a layer is missing in between, a few
/// thicknesses.
const STACK_GAP: f64 = 0.001;

/// For paper so thick that neighbouring layers lie further apart than
/// [`STACK_GAP`]: the gap in paper thicknesses that still counts as one plate.
const STACK_GAP_LAYERS: f64 = 1.5;

/// Outlines that come closer than this, in metres, touch. Looser than
/// `LENGTH_EPS` because the corners went through 3D rotations; it matches the
/// tolerance `paper-fold` uses for the corners of a panel.
const TOUCH_TOLERANCE: f64 = 1e-7;

/// Panels whose normals differ by more than this never share a surface.
/// Panels of one plane differ only by rounding.
const PARALLEL_TOLERANCE: Angle = Angle::from_degrees(0.5);

/// Strips used once per surface to measure its area. Only build time pays
/// for them.
const AREA_STRIPS: usize = 256;

/// Force coefficient of a flat plate held across the flow, from its outline
/// (ESDU 70015, as quoted in research note 06): `1.11 + 0.02·(AR + 1/AR)`.
/// A plate without ends reaches 2.0.
const PLATE_COEFFICIENT_BASE: f64 = 1.11;
const PLATE_COEFFICIENT_SLOPE: f64 = 0.02;
const PLATE_COEFFICIENT_MAX: f64 = 2.0;

/// One aerodynamic surface, in the body frame.
#[derive(Debug, Clone)]
pub(crate) struct Surface {
    /// Centre of the panels' area. Lies in the plane of the surface; for a
    /// stack this is the middle of the stack.
    centre: DVec3,
    /// Unit vector across the surface.
    normal: DVec3,
    /// Two unit vectors in the plane. Surface coordinates `(a, b)` stand for
    /// the point `centre + a·axes[0] + b·axes[1]`.
    axes: [DVec3; 2],
    /// The panel outlines in surface coordinates. An outline that lies inside
    /// another one is left out: it adds nothing to the union of intervals.
    outlines: Vec<ConvexPolygon>,
    /// Force coefficient of the surface held across the flow.
    plate_coefficient: f64,
}

impl Surface {
    pub(crate) fn centre(&self) -> DVec3 {
        self.centre
    }

    pub(crate) fn normal(&self) -> DVec3 {
        self.normal
    }

    pub(crate) fn axes(&self) -> [DVec3; 2] {
        self.axes
    }

    pub(crate) fn plate_coefficient(&self) -> f64 {
        self.plate_coefficient
    }

    /// A vector of the body frame, projected into surface coordinates.
    pub(crate) fn in_plane(&self, v: DVec3) -> DVec2 {
        DVec2::new(v.dot(self.axes[0]), v.dot(self.axes[1]))
    }

    /// A point in surface coordinates, in the body frame.
    pub(crate) fn point(&self, p: DVec2) -> DVec3 {
        self.centre + self.axes[0] * p.x + self.axes[1] * p.y
    }

    /// The range the surface covers along `direction`, a unit vector in
    /// surface coordinates.
    pub(crate) fn extent(&self, direction: DVec2) -> (f64, f64) {
        let offsets = self.outlines.iter().flat_map(|outline| outline.vertices()).map(|&v| direction.dot(v));
        offsets.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)))
    }

    /// The line along `flow` at the position `offset` across it. Both are in
    /// surface coordinates; `flow` is a unit vector.
    pub(crate) fn line(flow: DVec2, offset: f64) -> Option<Line2> {
        Line2::new(flow.perp() * offset, flow)
    }

    /// `count` lines along `flow`, evenly spaced across the surface, each
    /// standing for a strip of the returned width.
    pub(crate) fn strips(&self, flow: DVec2, count: usize) -> (f64, impl Iterator<Item = Line2> + '_) {
        let (low, high) = self.extent(flow.perp());
        let width = (high - low) / count as f64;
        let lines = (0..count).filter_map(move |j| Surface::line(flow, low + (j as f64 + 0.5) * width));
        (width, lines)
    }

    /// True if `point` of the body frame lies on the surface or closer to it
    /// than `reach`, in metres.
    pub(crate) fn reaches(&self, point: DVec3, reach: f64) -> bool {
        let offset = point - self.centre;
        let q = self.in_plane(offset);
        let near_an_edge = |outline: &ConvexPolygon| {
            outline.edges().any(|(a, b)| {
                let along = ((q - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                q.distance(a + (b - a) * along) <= reach
            })
        };
        offset.dot(self.normal).abs() <= reach && self.outlines.iter().any(|o| o.contains(q) || near_an_edge(o))
    }

    /// True if `point` of the body frame lies above or below the paper of the
    /// surface, at most `gap` metres from its plane. A point beside the
    /// surface is not covered, however close it is.
    pub(crate) fn covers(&self, point: DVec3, gap: f64) -> bool {
        let offset = point - self.centre;
        let q = self.in_plane(offset);
        offset.dot(self.normal).abs() <= gap && self.outlines.iter().any(|o| o.contains(q))
    }

    /// The parts of `line` that lie on the surface, as disjoint ranges of
    /// positions along it, in increasing order. Each range is one chord.
    pub(crate) fn chords(&self, line: &Line2) -> Vec<(f64, f64)> {
        let mut intervals: Vec<(f64, f64)> = self.outlines.iter().filter_map(|o| o.line_interval(line)).collect();
        intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut chords: Vec<(f64, f64)> = Vec::with_capacity(intervals.len());
        for (start, end) in intervals {
            match chords.last_mut() {
                Some(last) if start <= last.1 + LENGTH_EPS => last.1 = last.1.max(end),
                _ => chords.push((start, end)),
            }
        }
        chords
    }

    /// Area of the union of the outlines, measured with fine strips.
    pub(crate) fn area(&self) -> f64 {
        let (width, lines) = self.strips(DVec2::X, AREA_STRIPS);
        lines.flat_map(|line| self.chords(&line)).map(|(start, end)| (end - start) * width).sum()
    }
}

/// Groups the panels into surfaces. `center_of_mass` is in the plane frame of
/// the panels; the surfaces are in the body frame. `thickness` is the
/// thickness of the paper in metres.
pub(crate) fn build_surfaces(panels: &[Panel], thickness: f64, center_of_mass: DVec3) -> Vec<Surface> {
    let groups = group_by_plane(panels, stack_gap(thickness));
    groups.iter().map(|group| surface(group, center_of_mass)).collect()
}

/// The largest distance in metres between the planes of two panels that the
/// air sees as one plate, for paper of the given thickness.
pub(crate) fn stack_gap(thickness: f64) -> f64 {
    STACK_GAP.max(STACK_GAP_LAYERS * thickness)
}

/// The panels that the air sees as one plate each: panels joined, directly or
/// through other panels, by [`one_plate`]. A stack of any height is one group,
/// because each layer lies on the next. The result does not depend on the
/// order of the panels, except for the order of the groups and of their
/// members, which follows the order of the panels.
fn group_by_plane(panels: &[Panel], gap: f64) -> Vec<Vec<&Panel>> {
    components(panels.len(), |i, j| one_plate(&panels[i], &panels[j], gap))
        .into_iter()
        .map(|members| members.into_iter().map(|i| &panels[i]).collect())
        .collect()
}

/// True if the panels are parallel, lie at most `gap` apart, and touch or
/// overlap when seen along their normal: neighbouring layers of a stack, or
/// neighbouring pieces of one flat sheet.
fn one_plate(a: &Panel, b: &Panel, gap: f64) -> bool {
    let normal = a.normal();
    let origin = a.outline()[0];
    normal.dot(b.normal()).abs() >= PARALLEL_TOLERANCE.cos()
        && b.outline().iter().all(|&corner| normal.dot(corner - origin).abs() <= gap)
        && !separated(a, b)
        && !separated(b, a)
}

/// True if one edge of `a` has all of `b` on its outer side, further away than
/// [`TOUCH_TOLERANCE`]. Two convex outlines in one plane are apart exactly if
/// this holds for an edge of one of them.
fn separated(a: &Panel, b: &Panel) -> bool {
    let outline = a.outline();
    (0..outline.len()).any(|i| {
        let (start, end) = (outline[i], outline[(i + 1) % outline.len()]);
        // The outline runs counter-clockwise about the normal, so this points
        // out of the panel.
        let outward = (end - start).cross(a.normal()).normalize_or_zero();
        b.outline().iter().all(|&corner| outward.dot(corner - start) > TOUCH_TOLERANCE)
    })
}

/// Splits the indices `0..count` into groups: two indices share a group if
/// `connected` holds for them directly or through other indices. Groups and
/// members are in increasing order of index.
fn components(count: usize, connected: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let mut leader: Vec<usize> = (0..count).collect();
    fn root(leader: &mut [usize], i: usize) -> usize {
        let mut i = i;
        while leader[i] != i {
            leader[i] = leader[leader[i]];
            i = leader[i];
        }
        i
    }
    for i in 0..count {
        for j in i + 1..count {
            let (a, b) = (root(&mut leader, i), root(&mut leader, j));
            if a != b && connected(i, j) {
                // The smaller index leads, so the leader of a group is its
                // first member.
                leader[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut group_of_leader: Vec<Option<usize>> = vec![None; count];
    for i in 0..count {
        let r = root(&mut leader, i);
        match group_of_leader[r] {
            Some(k) => groups[k].push(i),
            None => {
                group_of_leader[r] = Some(groups.len());
                groups.push(vec![i]);
            }
        }
    }
    groups
}

fn surface(panels: &[&Panel], center_of_mass: DVec3) -> Surface {
    let normal = panels[0].normal();
    let area: f64 = panels.iter().map(|p| p.area()).sum();
    let centre = panels.iter().map(|p| p.centroid() * p.area()).sum::<DVec3>() / area - center_of_mass;
    // The first axis points as close to the nose as the plane allows, so that
    // the strips of a wing in still air run along the chord. A surface that
    // faces the nose takes the up direction instead; no normal is close to
    // both axes, so one of the two projections is long.
    let along = |axis: DVec3| axis - normal * axis.dot(normal);
    let first = if along(DVec3::X).length() > 0.5 { along(DVec3::X) } else { along(DVec3::Y) }.normalize();
    let axes = [first, normal.cross(first)];
    let projected: Vec<ConvexPolygon> = panels
        .iter()
        .filter_map(|panel| {
            let corners = panel
                .outline()
                .iter()
                .map(|&c| c - center_of_mass - centre)
                .map(|v| DVec2::new(v.dot(axes[0]), v.dot(axes[1])));
            // Projection onto a plane within half a degree keeps a valid panel
            // convex. Only a panel of almost no area can fail here, and the
            // air would not feel it.
            ConvexPolygon::new(corners.collect()).ok()
        })
        .collect();
    let outlines = drop_covered(projected);
    let flat = Surface { centre, normal, axes, outlines, plate_coefficient: PLATE_COEFFICIENT_MAX };
    Surface { plate_coefficient: plate_coefficient(&flat), ..flat }
}

/// See [`PLATE_COEFFICIENT_BASE`]. For an outline that is not a rectangle,
/// `AR + 1/AR` is taken as `(a² + b²) / area`, with `a` and `b` the extents of
/// the surface along its axes; for a rectangle the two agree.
fn plate_coefficient(surface: &Surface) -> f64 {
    let (a, b) = (surface.extent(DVec2::X), surface.extent(DVec2::Y));
    let area = surface.area();
    if area <= 0.0 {
        return PLATE_COEFFICIENT_MAX;
    }
    let slenderness = ((a.1 - a.0).powi(2) + (b.1 - b.0).powi(2)) / area;
    (PLATE_COEFFICIENT_BASE + PLATE_COEFFICIENT_SLOPE * slenderness).min(PLATE_COEFFICIENT_MAX)
}

/// Removes outlines that lie inside another outline. Of identical outlines
/// the first one stays.
fn drop_covered(outlines: Vec<ConvexPolygon>) -> Vec<ConvexPolygon> {
    let covers = |outer: &ConvexPolygon, inner: &ConvexPolygon| inner.vertices().iter().all(|&v| outer.contains(v));
    let keep: Vec<bool> = outlines
        .iter()
        .enumerate()
        .map(|(i, inner)| {
            !outlines
                .iter()
                .enumerate()
                .any(|(j, outer)| j != i && covers(outer, inner) && (j < i || !covers(inner, outer)))
        })
        .collect();
    outlines.into_iter().zip(keep).filter_map(|(outline, keep)| keep.then_some(outline)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use paper_fold::fixtures::{dart, weighted_plate};

    #[test]
    fn a_stack_is_one_surface() {
        let plane = weighted_plate(12);
        let surfaces = build_surfaces(plane.panels(), plane.paper().thickness.metres(), DVec3::ZERO);
        assert_eq!(surfaces.len(), 1);
        // The folded strips lie on the wing, so only the wing's outline is left.
        assert_eq!(surfaces[0].outlines.len(), 1);
        assert!((surfaces[0].area() - 0.05 * 0.15).abs() < 1e-12);
        // A rectangle of aspect ratio 3.
        assert!((surfaces[0].plate_coefficient() - (1.11 + 0.02 * (3.0 + 1.0 / 3.0))).abs() < 1e-9);
    }

    #[test]
    fn a_stack_of_any_height_is_one_surface_whatever_the_order_of_the_panels() {
        // 51 layers are 5.1 mm thick.
        let plane = weighted_plate(50);
        let thickness = plane.paper().thickness.metres();
        let mut panels = plane.panels().to_vec();
        for _ in 0..3 {
            let surfaces = build_surfaces(&panels, thickness, DVec3::ZERO);
            assert_eq!(surfaces.len(), 1);
            assert!((surfaces[0].area() - 0.05 * 0.15).abs() < 1e-12);
            // Another order: the wing last, then the strips interleaved.
            panels.reverse();
            panels.swap(3, 40);
        }
    }

    #[test]
    fn parallel_panels_with_air_between_them_are_two_surfaces() {
        let rect = |y: f64, x0: f64| {
            Panel::new(
                vec![
                    DVec3::new(x0, y, 0.0),
                    DVec3::new(x0, y, 0.1),
                    DVec3::new(x0 + 0.1, y, 0.1),
                    DVec3::new(x0 + 0.1, y, 0.0),
                ],
                vec![DVec2::ZERO, DVec2::X * 0.1, DVec2::ONE * 0.1, DVec2::Y * 0.1],
                0,
            )
            .unwrap()
        };
        let count = |panels: &[Panel]| build_surfaces(panels, 1e-4, DVec3::ZERO).len();
        // 3 mm of air between two sheets that cover each other.
        assert_eq!(count(&[rect(0.0, 0.0), rect(0.003, 0.0)]), 2);
        // Lying on each other.
        assert_eq!(count(&[rect(0.0, 0.0), rect(0.0001, 0.0)]), 1);
        // In one plane, edge to edge: one sheet. With a gap between them: two.
        assert_eq!(count(&[rect(0.0, 0.0), rect(0.0, 0.1)]), 1);
        assert_eq!(count(&[rect(0.0, 0.0), rect(0.0, 0.11)]), 2);
    }

    #[test]
    fn the_dart_has_a_wing_and_a_keel() {
        let plane = dart();
        let surfaces = build_surfaces(plane.panels(), plane.paper().thickness.metres(), DVec3::ZERO);
        assert_eq!(surfaces.len(), 2);
        let wing = surfaces.iter().find(|s| s.normal().y.abs() > 0.99).unwrap();
        let keel = surfaces.iter().find(|s| s.normal().z.abs() > 0.99).unwrap();
        // Half span 8 cm.
        let (low, high) = wing.extent(wing.in_plane(DVec3::Z));
        assert!((high - low - 0.16).abs() < 1e-9);
        // The long, shallow keel is the more slender plate.
        assert!(keel.plate_coefficient() > wing.plate_coefficient());
        let panels = |s: &Surface| s.outlines.len();
        assert!(panels(wing) >= 2 && panels(keel) >= 1);
    }

    #[test]
    fn a_surface_reaches_points_on_it_and_close_to_it() {
        let plane = weighted_plate(0);
        let surfaces = build_surfaces(plane.panels(), 1e-4, DVec3::ZERO);
        let sheet = &surfaces[0];
        let corner = plane.panels()[0].outline()[0];
        let inside = sheet.centre();
        assert!(sheet.reaches(inside, 1e-3));
        assert!(sheet.reaches(inside + sheet.normal() * 0.5e-3, 1e-3));
        assert!(!sheet.reaches(inside + sheet.normal() * 2e-3, 1e-3));
        // Just outside a corner, and far outside it.
        let outward = (corner - inside).normalize();
        assert!(sheet.reaches(corner + outward * 0.5e-3, 1e-3));
        assert!(!sheet.reaches(corner + outward * 2e-3, 1e-3));
    }

    #[test]
    fn chords_merge_overlapping_intervals_and_keep_gaps() {
        let rect = |x0: f64, x1: f64| {
            ConvexPolygon::new(vec![
                DVec2::new(x0, -1.0),
                DVec2::new(x1, -1.0),
                DVec2::new(x1, 1.0),
                DVec2::new(x0, 1.0),
            ])
            .unwrap()
        };
        let surface = Surface {
            centre: DVec3::ZERO,
            normal: DVec3::Y,
            axes: [DVec3::X, DVec3::NEG_Z],
            outlines: vec![rect(2.0, 3.0), rect(0.0, 1.0), rect(0.5, 1.5)],
            plate_coefficient: 2.0,
        };
        let line = Line2::new(DVec2::ZERO, DVec2::X).unwrap();
        let chords = surface.chords(&line);
        assert_eq!(chords.len(), 2);
        assert!((chords[0].0 - 0.0).abs() < 1e-12 && (chords[0].1 - 1.5).abs() < 1e-12);
        assert!((chords[1].0 - 2.0).abs() < 1e-12 && (chords[1].1 - 3.0).abs() < 1e-12);
    }
}
