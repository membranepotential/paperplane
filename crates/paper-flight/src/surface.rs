//! Aerodynamic surfaces: groups of panels that lie in one plane and that the
//! air sees as one plate. See `docs/flight/README.md`, sections "Aerodynamic
//! surfaces" and "Strips and stations".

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

/// Surfaces joined by a hinge and tilted against each other by less than this
/// form one lifting group (decision D11, the aspect ratio).
const LIFTING_GROUP_TILT: Angle = Angle::from_degrees(45.0);

/// Strips used once per surface to measure its area for the aspect ratio.
/// Only build time pays for them.
const AREA_STRIPS: usize = 256;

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
    /// Of the lifting group the surface belongs to: span² / area.
    aspect_ratio: f64,
}

impl Surface {
    pub(crate) fn centre(&self) -> DVec3 {
        self.centre
    }

    pub(crate) fn normal(&self) -> DVec3 {
        self.normal
    }

    pub(crate) fn aspect_ratio(&self) -> f64 {
        self.aspect_ratio
    }

    /// A vector of the body frame, projected into surface coordinates.
    pub(crate) fn in_plane(&self, v: DVec3) -> DVec2 {
        DVec2::new(v.dot(self.axes[0]), v.dot(self.axes[1]))
    }

    /// A point in surface coordinates, in the body frame.
    pub(crate) fn point(&self, p: DVec2) -> DVec3 {
        self.centre + self.axes[0] * p.x + self.axes[1] * p.y
    }

    /// `count` lines along `flow`, evenly spaced across the surface, each
    /// standing for a strip of the returned width. `flow` is a unit vector in
    /// surface coordinates.
    pub(crate) fn strips(&self, flow: DVec2, count: usize) -> (f64, impl Iterator<Item = Line2> + '_) {
        let across = flow.perp();
        let offsets = self.outlines.iter().flat_map(|outline| outline.vertices()).map(|&v| across.dot(v));
        let (low, high) = offsets.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)));
        let width = (high - low) / count as f64;
        let lines = (0..count).filter_map(move |j| Line2::new(across * (low + (j as f64 + 0.5) * width), flow));
        (width, lines)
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
    fn area(&self) -> f64 {
        let (width, lines) = self.strips(DVec2::X, AREA_STRIPS);
        lines.flat_map(|line| self.chords(&line)).map(|(start, end)| (end - start) * width).sum()
    }
}

/// Groups the panels into surfaces. `center_of_mass` is in the plane frame of
/// the panels; the surfaces are in the body frame. `thickness` is the
/// thickness of the paper in metres.
pub(crate) fn build_surfaces(panels: &[Panel], thickness: f64, center_of_mass: DVec3) -> Vec<Surface> {
    let groups = group_by_plane(panels, STACK_GAP.max(STACK_GAP_LAYERS * thickness));
    let mut surfaces: Vec<Surface> = groups.iter().map(|group| surface(group, center_of_mass)).collect();
    for members in lifting_groups(&groups, &surfaces) {
        let aspect_ratio = aspect_ratio(&members, &groups, &surfaces);
        for &i in &members {
            surfaces[i].aspect_ratio = aspect_ratio;
        }
    }
    surfaces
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
    Surface { centre, normal, axes, outlines, aspect_ratio: f64::NAN }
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

/// Indices of surfaces that form one wing: joined by a hinge, directly or
/// through other members, and tilted against each other by less than 45°.
fn lifting_groups(groups: &[Vec<&Panel>], surfaces: &[Surface]) -> Vec<Vec<usize>> {
    components(surfaces.len(), |i, j| {
        let level = surfaces[i].normal.dot(surfaces[j].normal).abs() > LIFTING_GROUP_TILT.cos();
        level && groups[i].iter().any(|a| groups[j].iter().any(|b| hinged(a, b)))
    })
}

/// True if the panels share a piece of edge on the paper: they are neighbours
/// across a crease. Panels never overlap on the paper, so a shared edge is the
/// only way two of them can touch there.
fn hinged(a: &Panel, b: &Panel) -> bool {
    fn edges(panel: &Panel) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
        let points = panel.paper_points();
        (0..points.len()).map(move |i| (points[i], points[(i + 1) % points.len()]))
    }
    edges(a).any(|(a0, a1)| {
        let Some(line) = Line2::through(a0, a1) else { return false };
        let length = a0.distance(a1);
        edges(b).any(|(b0, b1)| {
            let on_line = line.signed_distance(b0).abs() < LENGTH_EPS && line.signed_distance(b1).abs() < LENGTH_EPS;
            let (t0, t1) = (line.param(b0), line.param(b1));
            on_line && t0.max(t1).min(length) - t0.min(t1).max(0.0) > LENGTH_EPS
        })
    })
}

/// Span² / area of a lifting group. The span is measured across the nose
/// direction, in the plane of the group's largest surface; the area is the sum
/// of the surfaces' areas.
fn aspect_ratio(members: &[usize], groups: &[Vec<&Panel>], surfaces: &[Surface]) -> f64 {
    let areas: Vec<(usize, f64)> = members.iter().map(|&i| (i, surfaces[i].area())).collect();
    let area: f64 = areas.iter().map(|(_, a)| a).sum();
    let largest = &surfaces[areas.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(members[0], |(i, _)| *i)];
    // For a surface that faces the nose there is no "across the nose"; any
    // direction in its plane will do.
    let across = largest.normal.cross(DVec3::X);
    let span_axis = if across.length() > 0.5 { across.normalize() } else { largest.axes[1] };
    let offsets = members.iter().flat_map(|&i| groups[i].iter()).flat_map(|p| p.outline()).map(|c| c.dot(span_axis));
    let (low, high) = offsets.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)));
    (high - low).powi(2) / area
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
        assert!((surfaces[0].aspect_ratio() - 3.0).abs() < 1e-9);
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
        // Wing and keel stand at 90°: two lifting groups. Half span 8 cm.
        assert!(wing.aspect_ratio() > keel.aspect_ratio());
        assert!((wing.aspect_ratio() - 0.16 * 0.16 / wing.area()).abs() < 1e-9);
        let panels = |s: &Surface| s.outlines.len();
        assert!(panels(wing) >= 2 && panels(keel) >= 1);
    }

    #[test]
    fn hinged_surfaces_at_a_small_angle_form_one_lifting_group() {
        // Split the sheet along its long centre line into two halves and tilt
        // the right half up by 10°: a wing with dihedral.
        let (half_z, half_x) = (0.105, 0.1485);
        let tilt = Angle::from_degrees(10.0);
        let right = |z: f64| DVec3::new(0.0, z * tilt.sin(), z * tilt.cos());
        let left_half = Panel::new(
            vec![
                DVec3::new(-half_x, 0.0, -half_z),
                DVec3::new(half_x, 0.0, -half_z),
                DVec3::new(half_x, 0.0, 0.0),
                DVec3::new(-half_x, 0.0, 0.0),
            ],
            vec![DVec2::new(0.0, 0.297), DVec2::new(0.0, 0.0), DVec2::new(0.105, 0.0), DVec2::new(0.105, 0.297)],
            0,
        )
        .unwrap();
        let right_half = Panel::new(
            vec![
                DVec3::new(-half_x, 0.0, 0.0),
                DVec3::new(half_x, 0.0, 0.0),
                DVec3::new(half_x, 0.0, 0.0) + right(half_z),
                DVec3::new(-half_x, 0.0, 0.0) + right(half_z),
            ],
            vec![DVec2::new(0.105, 0.297), DVec2::new(0.105, 0.0), DVec2::new(0.21, 0.0), DVec2::new(0.21, 0.297)],
            0,
        )
        .unwrap();
        let surfaces = build_surfaces(&[left_half, right_half], 1e-4, DVec3::ZERO);
        assert_eq!(surfaces.len(), 2);
        let span = half_z + half_z * tilt.cos();
        let expected = span * span / (2.0 * half_z * 2.0 * half_x);
        for surface in &surfaces {
            assert!((surface.aspect_ratio() - expected).abs() < 1e-9, "{}", surface.aspect_ratio());
        }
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
            aspect_ratio: 1.0,
        };
        let line = Line2::new(DVec2::ZERO, DVec2::X).unwrap();
        let chords = surface.chords(&line);
        assert_eq!(chords.len(), 2);
        assert!((chords[0].0 - 0.0).abs() < 1e-12 && (chords[0].1 - 1.5).abs() < 1e-12);
        assert!((chords[1].0 - 2.0).abs() < 1e-12 && (chords[1].1 - 3.0).abs() < 1e-12);
    }
}
