//! What lies between the faces: the rim along a cut edge or a step between
//! layers ([`rim`]), and the rounded joint around a crease between two panels
//! ([`joint`]), which a turning fold rebuilds in the room it keeps.

use paper_fold::{EdgeKind, Panel, PaperSide};
use paper_geom::{DVec2, DVec3};

use super::creases::CreaseMatch;
use super::crevice::outward;
use super::shown::Shown;
use super::vertex::{Corner, Crevice, StackReach, Surface};

/// Segments of the half-round cap on a crease edge without a partner panel.
const CAP_SEGMENTS: usize = 4;

/// Segments of the curve of a joint around a fold.
const JOINT_SEGMENTS: usize = 6;

/// The vertices of the largest joint: two curved sides and two end walls,
/// each two triangles per segment. A joint that shows at all keeps this
/// many, so it can be made anew in place when its fold turns.
pub(super) const JOINT_VERTICES: usize = 4 * JOINT_SEGMENTS * 2 * 3;

/// A part of one edge of a panel, as fractions of the way along it.
pub(super) struct EdgePiece<'a> {
    pub(super) panel: &'a Panel,
    pub(super) lift: DVec3,
    pub(super) edge: usize,
    pub(super) from: f64,
    pub(super) to: f64,
}

impl EdgePiece<'_> {
    /// The point at fraction `s` of the edge, in space and on the paper.
    fn at(&self, s: f64) -> (DVec3, DVec2) {
        let (outline, paper) = (self.panel.outline(), self.panel.paper_points());
        let j = (self.edge + 1) % outline.len();
        (outline[self.edge].lerp(outline[j], s) + self.lift, paper[self.edge].lerp(paper[j], s))
    }
}

/// The wall along a part of an edge, from the face along the normal to the
/// other: flat on a sheet edge, half-round on a crease without a partner.
pub(super) fn rim(piece: &EdgePiece, kind: EdgeKind, shown: &Shown, layers: u32) -> Vec<[Corner; 3]> {
    let normal = piece.panel.normal();
    let out = outward(piece.panel, piece.edge);
    // Directions across the wall from one face to the other, each with the
    // surface normal there and the fraction of the way across.
    let profile: Vec<(DVec3, DVec3, f64)> = match kind {
        EdgeKind::SheetEdge => vec![(normal, out, 0.0), (-normal, out, 1.0)],
        EdgeKind::Crease => (0..=CAP_SEGMENTS)
            .map(|k| {
                let across = k as f64 / CAP_SEGMENTS as f64;
                let angle = std::f64::consts::PI * across;
                let direction = normal * angle.cos() + out * angle.sin();
                (direction, direction, across)
            })
            .collect(),
    };
    let corner = |s: f64, (direction, surface_normal, across): (DVec3, DVec3, f64)| {
        let (position, paper) = piece.at(s);
        Corner {
            position: position + direction * shown.half(),
            normal: surface_normal,
            paper,
            edge_distance: across,
            crease: kind == EdgeKind::Crease,
            bend: 0.0,
            layers,
            stack_reach: StackReach::Wall { across: shown.of_layers(layers) },
            covered: shown.band(),
            surface: Surface::Rim,
            crevice: Crevice::default(),
        }
    };
    profile
        .windows(2)
        .flat_map(|pair| {
            let (a0, a1) = (corner(piece.from, pair[0]), corner(piece.from, pair[1]));
            let (b0, b1) = (corner(piece.to, pair[0]), corner(piece.to, pair[1]));
            [[a0, a1, b1], [a0, b1, b0]]
        })
        .collect()
}

/// Points across a joint, each with its normal and paper coordinates.
type Curve = Vec<(DVec3, DVec3, DVec2)>;

/// The paper between two panels that meet at a crease: for each side of the
/// paper, a curve from the face of one panel to the face of the other that
/// shows the same side, swept along the shared part of the crease.
///
/// Each curve is a cubic Bézier that leaves the first panel straight out
/// across its edge and enters the second the same way. Its handles grow from
/// a third of the gap, which keeps a step between two flat layers straight,
/// to two thirds, which turns a fold pressed flat into a half circle.
///
/// A wall closes each end of the joint between the two curves, as a rim
/// closes a sheet edge.
pub(super) fn joint(
    panels: &[Panel],
    lifts: &[DVec3],
    found: &CreaseMatch,
    shown: &Shown,
    layers: u32,
) -> Vec<[Corner; 3]> {
    let (a, b) = (&panels[found.a.panel], &panels[found.b.panel]);
    let ends = [
        EdgePiece { panel: a, lift: lifts[found.a.panel], edge: found.a.edge, from: found.a.from, to: found.a.to },
        EdgePiece { panel: b, lift: lifts[found.b.panel], edge: found.b.edge, from: found.b.from, to: found.b.to },
    ];
    let (out_a, out_b) = (outward(a, found.a.edge), outward(b, found.b.edge));
    let turn = out_a.dot(-out_b).clamp(-1.0, 1.0).acos();
    let handle = 1.0 / 3.0 + turn / (3.0 * std::f64::consts::PI);
    let axis = (a.outline()[(found.a.edge + 1) % a.outline().len()] - a.outline()[found.a.edge]).normalize();

    let mut triangles = Vec::new();
    let push = |triangles: &mut Vec<[Corner; 3]>, triangle: [Corner; 3]| {
        let area = (triangle[1].position - triangle[0].position).cross(triangle[2].position - triangle[0].position);
        if area.length() > 1e-14 {
            triangles.push(triangle);
        }
    };
    // The curves at both ends of the shared part, per side of the paper,
    // with normals that may still point into the paper.
    let mut sides: Vec<(PaperSide, [Curve; 2])> = Vec::new();
    for paper_side in [PaperSide::Front, PaperSide::Back] {
        let sign = |panel: &Panel| if panel.facing() == paper_side { 1.0 } else { -1.0 };
        let (face_a, face_b) = (a.normal() * sign(a), b.normal() * sign(b));
        // The curve at fraction `s` of the shared part: points with normals.
        let curve = |s: f64| -> Option<Curve> {
            let (start, paper) = ends[0].at(ends[0].from + (ends[0].to - ends[0].from) * s);
            let (end, _) = ends[1].at(ends[1].from + (ends[1].to - ends[1].from) * s);
            let (p0, p3) = (start + face_a * shown.half(), end + face_b * shown.half());
            let gap = p0.distance(p3);
            if gap < 1e-9 {
                return None;
            }
            // Where the far face lies behind the way the curve leaves (only
            // in approximate geometry, such as hand-made fixtures), a curve
            // would loop; a straight strip closes the gap instead.
            let ahead = (p3 - p0).dot(out_a) > -0.25 * gap && (p0 - p3).dot(out_b) > -0.25 * gap;
            let reach = if ahead { gap * handle } else { 0.0 };
            let (p1, p2) = (p0 + out_a * reach, p3 + out_b * reach);
            let points = (0..=JOINT_SEGMENTS).map(|k| {
                let t = k as f64 / JOINT_SEGMENTS as f64;
                let u = 1.0 - t;
                let point = p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t);
                let tangent = (p1 - p0) * (3.0 * u * u) + (p2 - p1) * (6.0 * u * t) + (p3 - p2) * (3.0 * t * t);
                let tangent = if tangent.length() > 1e-12 { tangent } else { p3 - p0 };
                let across = tangent.cross(axis).try_normalize().unwrap_or(face_a);
                (point, across, paper)
            });
            Some(points.collect())
        };
        if let (Some(first), Some(last)) = (curve(0.0), curve(1.0)) {
            sides.push((paper_side, [first, last]));
        }
    }
    // Normals point away from the middle of the paper. With both sides, the
    // middle lies between their curves. A straight strip across a step can
    // run nearly along the faces' normals, so the faces alone cannot tell.
    // Where the two curves cross evenly, as the strips between layers whose
    // shown thickness runs into each other can, the middle is on neither
    // side. Then the face at one end of the curve decides: that of the panel
    // that lies flatter, which is the same panel in a mirror image of the
    // joint, whichever of the two the joint starts from.
    const NO_SIDE: f64 = 1e-12;
    let middles: Vec<f64> = sides
        .iter()
        .enumerate()
        .map(|(k, (paper_side, curves))| {
            let face = |panel: &Panel| if panel.facing() == *paper_side { panel.normal() } else { -panel.normal() };
            let from_face = if a.normal().y.abs() >= b.normal().y.abs() {
                curves[0][0].1.dot(face(a))
            } else {
                curves[0][JOINT_SEGMENTS].1.dot(face(b))
            };
            let [(_, front), (_, back)] = sides.as_slice() else { return from_face };
            let other = if k == 0 { back } else { front };
            let pairs = curves.iter().zip(other).flat_map(|(mine, theirs)| mine.iter().zip(theirs));
            let from_middle: f64 = pairs.map(|(&(point, normal, _), &(far, _, _))| normal.dot(point - far)).sum();
            if from_middle.abs() > NO_SIDE { from_middle } else { from_face }
        })
        .collect();
    let mut ends_by_side = Vec::new();
    for ((paper_side, curves), middle) in sides.into_iter().zip(middles) {
        let flip = if middle < 0.0 { -1.0 } else { 1.0 };
        let [first, last] =
            curves.map(|curve| curve.into_iter().map(|(p, n, paper)| (p, n * flip, paper)).collect::<Vec<_>>());
        let corner = |(position, normal, paper): (DVec3, DVec3, DVec2)| Corner {
            position,
            normal,
            paper,
            edge_distance: 0.0,
            crease: false,
            bend: 0.0,
            layers,
            stack_reach: StackReach::Wall { across: shown.of_layers(layers) },
            covered: shown.band(),
            surface: Surface::Face(paper_side),
            crevice: Crevice::default(),
        };
        for k in 0..JOINT_SEGMENTS {
            let (a0, a1, b0, b1) = (corner(first[k]), corner(first[k + 1]), corner(last[k]), corner(last[k + 1]));
            push(&mut triangles, [a0, a1, b1]);
            push(&mut triangles, [a0, b1, b0]);
        }
        ends_by_side.push([first, last]);
    }
    let [front, back] = ends_by_side.as_slice() else { return triangles };
    for (end, outward) in [(0, -axis), (1, axis)] {
        let wall = |point: &(DVec3, DVec3, DVec2), across: f64| Corner {
            position: point.0,
            normal: outward,
            paper: point.2,
            edge_distance: across,
            crease: false,
            bend: 0.0,
            layers,
            stack_reach: StackReach::Wall { across: shown.of_layers(layers) },
            covered: shown.band(),
            surface: Surface::Rim,
            crevice: Crevice::default(),
        };
        for k in 0..JOINT_SEGMENTS {
            let (f0, f1) = (wall(&front[end][k], 0.0), wall(&front[end][k + 1], 0.0));
            let (b0, b1) = (wall(&back[end][k], 1.0), wall(&back[end][k + 1], 1.0));
            // Split along the shorter diagonal: the same two triangles
            // whichever end the joint is walked from, so a mirrored joint
            // gets a mirrored wall even where the two curves touch.
            if f0.position.distance_squared(b1.position) <= f1.position.distance_squared(b0.position) {
                push(&mut triangles, [f0, f1, b1]);
                push(&mut triangles, [f0, b1, b0]);
            } else {
                push(&mut triangles, [f0, f1, b0]);
                push(&mut triangles, [f1, b1, b0]);
            }
        }
    }
    triangles
}

/// The parts of `0..1` that `covered` (sorted) leaves free.
/// The parts of an edge that none of its crease partners `found`
/// continues, as fractions of the way along it: where it has a rim.
pub(super) fn open_parts(found: &[CreaseMatch]) -> Vec<(f64, f64)> {
    let mut covered: Vec<(f64, f64)> = found.iter().map(|m| (m.a.from, m.a.to)).collect();
    covered.sort_by(|x, y| x.0.total_cmp(&y.0));
    gaps(&covered)
}

pub(super) fn gaps(covered: &[(f64, f64)]) -> Vec<(f64, f64)> {
    const MIN_GAP: f64 = 1e-6;
    let mut free = Vec::new();
    let mut at = 0.0;
    for &(from, to) in covered {
        if from - at > MIN_GAP {
            free.push((at, from));
        }
        at = f64::max(at, to);
    }
    if 1.0 - at > MIN_GAP {
        free.push((at, 1.0));
    }
    free
}
