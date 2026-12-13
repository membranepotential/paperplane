//! Aerodynamic surfaces: groups of panels that lie in one plane and that the
//! air sees as one plate. See `docs/flight/README.md`, section "Aerodynamic
//! surfaces".

use paper_fold::Panel;
use paper_geom::{Angle, ConvexPolygon, DMat3, DVec2, DVec3, LENGTH_EPS, Line2};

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

/// Points tested along each edge of an outline when two surfaces are checked
/// for a joint: the ends and 15 points between them.
const CONTACT_STEPS: usize = 16;

/// A joint is at least this many times as long as the distance at which two
/// surfaces count as touching. Shorter contacts are corners that meet, not
/// lines along which paper continues.
const SHORTEST_JOINT: f64 = 2.0;

/// The line of a joint lies along the line in which the planes of the two
/// surfaces cut each other: the cosine of the angle between the two is at
/// least this. An edge that only passes close to the other surface fails.
/// Planes closer to parallel than [`PARALLEL_TOLERANCE`] are exempt: an edge
/// of one that lies close to the other does so along its whole length.
const JOINT_ALIGNMENT: f64 = 0.98;

/// Paper also continues across a gap narrower than this share of the size of
/// the smaller of two surfaces, the square root of its area. The halves of a
/// wing meet across the thickness of the keel between them, which is closed
/// by the keel. With 12 strips across a surface, half a strip is 1/24 of its
/// extent: a narrower gap is below what the lattice resolves.
const JOINT_GAP: f64 = 1.0 / 24.0;

/// Paper that turns by all but this much of a right angle no longer continues
/// the surface on the other side of the joint: the cosine of the turn has to
/// exceed this. Without the margin a keel at exactly 90° would count or not
/// by rounding.
const LEAST_CONTINUITY: f64 = 1e-6;

/// Two surfaces whose areas differ by less than this share have the same
/// area: the two halves of a mirror-symmetric plane, but for rounding.
pub(crate) const SAME_AREA: f64 = 1e-9;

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
    /// Area of the union of the outlines.
    area: f64,
    /// For each surface of the plane, if the two are joined directly: the
    /// cosine of the angle by which the paper turns at the joint, and the
    /// motion that turns the other surface about the joint into the plane of
    /// this one.
    joints: Vec<Option<Continued>>,
    /// For each surface of the plane, how it continues this one, see
    /// [`connect`].
    continued: Vec<Continued>,
}

/// How one surface continues another.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Continued {
    /// From 0 to 1: 1 for paper in the same plane, the cosine of the turn
    /// for paper beyond one joint, the product of the cosines beyond
    /// several, 0 for paper that is not joined or turns by a right angle or
    /// more.
    continuity: f64,
    /// Lays the continuing surface into the plane of the other one, turned
    /// about the joints between the two.
    laid: Rigid,
}

/// A rigid motion of the body frame: a rotation, then a shift.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rigid {
    rotation: DMat3,
    shift: DVec3,
}

impl Rigid {
    pub(crate) const IDENTITY: Rigid = Rigid { rotation: DMat3::IDENTITY, shift: DVec3::ZERO };

    /// The rotation about an axis through `point`.
    fn about(point: DVec3, rotation: DMat3) -> Rigid {
        Rigid { rotation, shift: point - rotation * point }
    }

    pub(crate) fn point(&self, p: DVec3) -> DVec3 {
        self.rotation * p + self.shift
    }

    pub(crate) fn direction(&self, v: DVec3) -> DVec3 {
        self.rotation * v
    }

    /// This motion, then `next`.
    pub(crate) fn then(&self, next: &Rigid) -> Rigid {
        Rigid { rotation: next.rotation * self.rotation, shift: next.rotation * self.shift + next.shift }
    }

    pub(crate) fn inverse(&self) -> Rigid {
        let rotation = self.rotation.transpose();
        Rigid { rotation, shift: -(rotation * self.shift) }
    }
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

    /// The cosine of the angle by which the paper turns at the joint with the
    /// surface with the index `other`: 1 for a kink of no angle, 0 for a
    /// right angle. `None` if the two do not meet along a line, or if the
    /// paper turns by a right angle or more there.
    pub(crate) fn joint(&self, other: usize) -> Option<f64> {
        self.joints.get(other).copied().flatten().map(|joint| joint.continuity)
    }

    /// The motion that turns the surface with the index `other` about its
    /// joint with this one into the plane of this one. `None` if the two
    /// have no joint.
    pub(crate) fn laid_at_joint(&self, other: usize) -> Option<Rigid> {
        self.joints.get(other).copied().flatten().map(|joint| joint.laid)
    }

    /// How far the surface with the index `other` continues this one, from 0
    /// to 1: 1 for paper in the same plane, the cosine of the turn for paper
    /// beyond one joint, 0 for paper that is not joined to it or turns by a
    /// right angle or more.
    pub(crate) fn continuity(&self, other: usize) -> f64 {
        self.continued.get(other).map_or(0.0, |continued| continued.continuity)
    }

    /// The motion that lays the surface with the index `other` into the
    /// plane of this one, turned about the joints between the two. Only
    /// meaningful if that surface continues this one.
    pub(crate) fn laid(&self, other: usize) -> Rigid {
        self.continued.get(other).map_or(Rigid::IDENTITY, |continued| continued.laid)
    }

    /// The outlines of this surface in the coordinates of `host`, after
    /// `motion` has laid them into its plane.
    pub(crate) fn outlines_in(&self, host: &Surface, motion: &Rigid) -> Vec<ConvexPolygon> {
        let laid = |outline: &ConvexPolygon| {
            let corners = outline.vertices().iter().map(|&v| host.in_plane(motion.point(self.point(v)) - host.centre));
            // A rigid motion keeps a polygon convex; only one of almost no
            // area can fail here.
            ConvexPolygon::new(corners.collect()).ok()
        };
        self.outlines.iter().filter_map(laid).collect()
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
        offset.dot(self.normal).abs() <= reach && within(&self.outlines, self.in_plane(offset), reach)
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
        chords(&self.outlines, line)
    }

    /// Area of the union of the outlines.
    pub(crate) fn area(&self) -> f64 {
        self.area
    }

    /// Area of the union of the outlines, measured with fine strips.
    fn measured_area(&self) -> f64 {
        let (width, lines) = self.strips(DVec2::X, AREA_STRIPS);
        lines.flat_map(|line| self.chords(&line)).map(|(start, end)| (end - start) * width).sum()
    }
}

/// True if `position` lies on one of the `outlines` or closer to one than
/// `reach`.
pub(crate) fn within(outlines: &[ConvexPolygon], position: DVec2, reach: f64) -> bool {
    let near_an_edge = |outline: &ConvexPolygon| {
        outline.edges().any(|(a, b)| {
            let along = ((position - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            position.distance(a + (b - a) * along) <= reach
        })
    };
    outlines.iter().any(|outline| outline.contains(position) || near_an_edge(outline))
}

/// The parts of `line` that lie on one of the `outlines`, as disjoint ranges
/// of positions along it, in increasing order.
pub(crate) fn chords(outlines: &[ConvexPolygon], line: &Line2) -> Vec<(f64, f64)> {
    let mut intervals: Vec<(f64, f64)> = outlines.iter().filter_map(|o| o.line_interval(line)).collect();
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

/// The range that surface `index` covers along `direction`, a unit vector in
/// its coordinates, widened by the paper that continues it: every other
/// surface is laid into its plane, and what then reaches beyond an end counts
/// by its continuity. Paper in the same plane counts in full, paper beyond a
/// right angle not at all, and the range changes smoothly in between.
pub(crate) fn effective_extent(surfaces: &[Surface], index: usize, direction: DVec2) -> (f64, f64) {
    let own = &surfaces[index];
    let (low, high) = own.extent(direction);
    let continued = surfaces.iter().enumerate().filter(|&(other, _)| other != index && own.continuity(other) > 0.0);
    continued.fold((low, high), |(widest_low, widest_high), (other, surface)| {
        let motion = own.laid(other);
        let corners = surface.outlines.iter().flat_map(|outline| outline.vertices());
        let offsets = corners.map(|&v| direction.dot(own.in_plane(motion.point(surface.point(v)) - own.centre)));
        let (their_low, their_high) =
            offsets.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)));
        let weight = own.continuity(other);
        (
            widest_low.min(low - weight * (low - their_low).max(0.0)),
            widest_high.max(high + weight * (their_high - high).max(0.0)),
        )
    })
}

/// The area of surface `index` together with the paper that continues it,
/// each surface counted by its continuity.
pub(crate) fn effective_area(surfaces: &[Surface], index: usize) -> f64 {
    surfaces.iter().enumerate().map(|(other, surface)| surfaces[index].continuity(other) * surface.area).sum()
}

/// Groups the panels into surfaces. `center_of_mass` is in the plane frame of
/// the panels; the surfaces are in the body frame. `thickness` is the
/// thickness of the paper in metres.
pub(crate) fn build_surfaces(panels: &[Panel], thickness: f64, center_of_mass: DVec3) -> Vec<Surface> {
    let groups = group_by_plane(panels, stack_gap(thickness));
    let mut surfaces: Vec<Surface> = groups.iter().map(|group| surface(group, center_of_mass)).collect();
    // Surfaces that meet at a crease lie within a few paper thicknesses of
    // each other there, like the layers of a stack.
    connect(&mut surfaces, stack_gap(thickness));
    let coefficients: Vec<f64> = (0..surfaces.len()).map(|index| plate_coefficient(&surfaces, index)).collect();
    for (surface, coefficient) in surfaces.iter_mut().zip(coefficients) {
        surface.plate_coefficient = coefficient;
    }
    surfaces
}

/// A line along which two surfaces meet.
pub struct Joint {
    surfaces: [usize; 2],
    /// The cosine of the angle by which the paper turns from one surface to
    /// the other: 1 for a kink of no angle, 0 for a right angle.
    continuity: f64,
    /// Turns the second surface about the joint into the plane of the first,
    /// so that it continues the first one.
    unfold: Rigid,
}

/// Finds the joints between the surfaces and records in each surface its
/// joints and how every other surface continues it. Two surfaces touch where
/// they come closer than `reach`.
///
/// Between two surfaces that are not joined directly, the way through other
/// surfaces counts on which the paper turns least: the product of the
/// cosines of the turns along it is the largest. The surface is laid flat by
/// turning it about the joints on that way. Paper that was folded from one
/// sheet unfolds without overlap; surfaces of several layers need not.
fn connect(surfaces: &mut [Surface], reach: f64) {
    let count = surfaces.len();
    let joints: Vec<Joint> = (0..count)
        .flat_map(|a| (a + 1..count).map(move |b| (a, b)))
        .filter_map(|(a, b)| joint(surfaces, a, b, reach))
        .collect();
    let alone = |i: usize, j: usize| Continued { continuity: if i == j { 1.0 } else { 0.0 }, laid: Rigid::IDENTITY };
    let mut continued: Vec<Vec<Continued>> = (0..count).map(|i| (0..count).map(|j| alone(i, j)).collect()).collect();
    for joint in &joints {
        let [a, b] = joint.surfaces;
        continued[a][b] = Continued { continuity: joint.continuity, laid: joint.unfold };
        continued[b][a] = Continued { continuity: joint.continuity, laid: joint.unfold.inverse() };
    }
    // The best way between every two surfaces (Floyd and Warshall).
    for via in 0..count {
        for i in 0..count {
            for j in 0..count {
                let (first, second) = (continued[i][via], continued[via][j]);
                let continuity = first.continuity * second.continuity;
                if continuity > continued[i][j].continuity {
                    continued[i][j] = Continued { continuity, laid: second.laid.then(&first.laid) };
                }
            }
        }
    }
    for (surface, row) in surfaces.iter_mut().zip(continued) {
        surface.continued = row;
        surface.joints = vec![None; count];
    }
    for joint in &joints {
        let [a, b] = joint.surfaces;
        surfaces[a].joints[b] = Some(Continued { continuity: joint.continuity, laid: joint.unfold });
        surfaces[b].joints[a] = Some(Continued { continuity: joint.continuity, laid: joint.unfold.inverse() });
    }
}

/// The surfaces in groups that hang together through joints at which the
/// paper turns by an angle with a cosine of `least_cosine` or more. Each
/// group lists the indices of its surfaces.
pub(crate) fn joined(surfaces: &[Surface], least_cosine: f64) -> Vec<Vec<usize>> {
    components(surfaces.len(), |i, j| surfaces[i].joint(j).is_some_and(|cosine| cosine >= least_cosine))
}

/// How the paper of a surface lies at the line of a joint.
enum Paper {
    /// All of it on one side: the unit vector in the plane of the surface
    /// from the line into the paper, and how far from the line the paper
    /// starts.
    Beside { into: DVec3, gap: f64 },
    /// On both sides. The unit vector lies in the plane of the surface,
    /// across the line.
    Across { direction: DVec3 },
}

/// The joint between the surfaces `a < b`, if paper continues from one to the
/// other along a line.
fn joint(surfaces: &[Surface], a: usize, b: usize, reach: f64) -> Option<Joint> {
    // The smaller surface is laid into the plane of the larger one. On a
    // mirror-symmetric plane the joints of the two sides are then mirror
    // images of each other, whatever the order of the surfaces.
    let (a, b) = if surfaces[b].area > surfaces[a].area * (1.0 + SAME_AREA) { (b, a) } else { (a, b) };
    let (first, second) = (&surfaces[a], &surfaces[b]);
    let reach = reach.max(JOINT_GAP * first.area.min(second.area).sqrt());
    let contacts = [contact(first, second, reach), contact(second, first, reach)];
    let (start, end) = contacts.into_iter().flatten().max_by(|p, q| p.0.distance(p.1).total_cmp(&q.0.distance(q.1)))?;
    // The middle of the edge of each surface at the joint. A surface that
    // has no edge there has the point of its plane below the other's edge.
    let edge = |own: Option<(DVec3, DVec3)>, other: Option<(DVec3, DVec3)>, surface: &Surface| {
        let (from, to) = own.or(other)?;
        let middle = (from + to) / 2.0;
        Some(middle - surface.normal * (middle - surface.point(DVec2::ZERO)).dot(surface.normal))
    };
    let (edge_a, edge_b) = (edge(contacts[0], contacts[1], first)?, edge(contacts[1], contacts[0], second)?);
    let line = end - start;
    if line.length() < SHORTEST_JOINT * reach {
        return None;
    }
    // Planes that cut each other meet along the cut. Planes that are
    // parallel meet along the edge where they touch.
    let cut = first.normal.cross(second.normal);
    let parallel = cut.length() < PARALLEL_TOLERANCE.sin();
    if !parallel && line.normalize().dot(cut.normalize()).abs() < JOINT_ALIGNMENT {
        return None;
    }
    let along = if parallel { line.normalize() } else { cut.normalize() };
    let middle = (start + end) / 2.0;
    // For each surface the direction of the line in its plane, and how its
    // paper lies at the line.
    let at_line = |surface: &Surface| {
        let along = (along - surface.normal * along.dot(surface.normal)).normalize();
        let direction = along.cross(surface.normal);
        let corners = surface.outlines.iter().flat_map(|outline| outline.vertices());
        let offsets = corners.map(|&v| (surface.point(v) - middle).dot(direction));
        let (low, high) = offsets.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), s| (lo.min(s), hi.max(s)));
        let paper = if low < -reach && high > reach {
            Paper::Across { direction }
        } else if high > -low {
            Paper::Beside { into: direction, gap: low }
        } else {
            Paper::Beside { into: -direction, gap: -high }
        };
        (along, paper)
    };
    let ((along_a, paper_a), (along_b, paper_b)) = (at_line(first), at_line(second));
    // `into_a` points from the line into the paper of the first surface,
    // `into_b` into that of the second. A surface with paper on both sides
    // of the line is continued from the side with the smaller turn. Two
    // surfaces that cross each other, or a parallel one that lies above or
    // below the other, continue nothing.
    let toward = |direction: DVec3, other: DVec3| if direction.dot(other) > 0.0 { -direction } else { direction };
    let (into_a, into_b, gap) = match (paper_a, paper_b) {
        (Paper::Beside { into: p, gap: g }, Paper::Beside { into: q, gap: h }) => (p, q, g + h),
        (Paper::Beside { into: p, gap }, Paper::Across { direction }) if !parallel => (p, toward(direction, p), gap),
        (Paper::Across { direction }, Paper::Beside { into: q, gap }) if !parallel => (toward(direction, q), q, gap),
        _ => return None,
    };
    let continuity = -into_a.dot(into_b);
    if continuity <= LEAST_CONTINUITY {
        return None;
    }
    // The rotation that turns the plane of the second surface into that of
    // the first, with `into_b` turned to `-into_a`. Then the second surface
    // is moved up to the first within the plane: a gap between them that
    // paper closes has no width for the air.
    let frame = |along: DVec3, into: DVec3| DMat3::from_cols(along, into, along.cross(into));
    let rotation = frame(along_a, -into_a) * frame(along_b, into_b).transpose();
    let turned = Rigid::about(middle, rotation);
    let above = (turned.point(second.point(DVec2::ZERO)) - first.point(DVec2::ZERO)).dot(first.normal);
    let exact = Rigid { shift: turned.shift + into_a * gap - first.normal * above, ..turned };
    // Paper has no step at a joint, but the surfaces can: each lies in the
    // middle of its stack of layers. The step is the distance between the
    // two edges along the mean of the two normals. The second surface is
    // laid flat as if it were moved by the step, so that its edge meets the
    // edge of the first. The two halves of a wing with dihedral have no
    // step: their edges lie apart along the wing, by the thickness of the
    // keel.
    let across = (first.normal + rotation.transpose() * first.normal).normalize_or_zero();
    let step = across * (edge_a - edge_b).dot(across);
    let unfold = Rigid { shift: exact.shift - rotation * step, ..exact };
    Some(Joint { surfaces: [a, b], continuity, unfold })
}

/// The longest stretch of an edge of an outline of `a` that lies on `b` or
/// closer to it than `reach`.
fn contact(a: &Surface, b: &Surface, reach: f64) -> Option<(DVec3, DVec3)> {
    let mut longest: Option<(DVec3, DVec3)> = None;
    for (start, end) in a.outlines.iter().flat_map(|outline| outline.edges()) {
        let (start, end) = (a.point(start), a.point(end));
        let mut run: Option<(DVec3, DVec3)> = None;
        for step in 0..=CONTACT_STEPS {
            let point = start + (end - start) * (step as f64 / CONTACT_STEPS as f64);
            run = b.reaches(point, reach).then(|| (run.map_or(point, |(first, _)| first), point));
            if let Some((first, last)) = run
                && longest.is_none_or(|(p, q)| first.distance(last) > p.distance(q))
            {
                longest = Some((first, last));
            }
        }
    }
    longest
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

/// A surface on its own: the joints and what continues the surface are
/// filled in by [`connect`], the plate coefficient after that.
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
    let alone = Surface {
        centre,
        normal,
        axes,
        outlines,
        plate_coefficient: PLATE_COEFFICIENT_MAX,
        area: 0.0,
        joints: Vec::new(),
        continued: Vec::new(),
    };
    Surface { area: alone.measured_area(), ..alone }
}

/// See [`PLATE_COEFFICIENT_BASE`]. For an outline that is not a rectangle,
/// `AR + 1/AR` is taken as `(a² + b²) / area`, with `a` and `b` the extents of
/// the surface along its axes; for a rectangle the two agree. The extents
/// and the area include the paper that continues the surface, see
/// [`effective_extent`]: a wing with a bent corner is one plate to the air
/// that meets it face on.
fn plate_coefficient(surfaces: &[Surface], index: usize) -> f64 {
    let (a, b) = (effective_extent(surfaces, index, DVec2::X), effective_extent(surfaces, index, DVec2::Y));
    let area = effective_area(surfaces, index);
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
        // Half span 53.5 mm.
        let (low, high) = wing.extent(wing.in_plane(DVec3::Z));
        assert!((high - low - 0.107).abs() < 1e-4);
        // The long keel is the more slender plate.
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
            area: 5.0,
            joints: Vec::new(),
            continued: Vec::new(),
        };
        let line = Line2::new(DVec2::ZERO, DVec2::X).unwrap();
        let chords = surface.chords(&line);
        assert_eq!(chords.len(), 2);
        assert!((chords[0].0 - 0.0).abs() < 1e-12 && (chords[0].1 - 1.5).abs() < 1e-12);
        assert!((chords[1].0 - 2.0).abs() < 1e-12 && (chords[1].1 - 3.0).abs() < 1e-12);
    }
}
