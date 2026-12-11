//! Which other layers of its stack lie on a panel ([`Cover`]): parallel
//! panels close along its normal that overlap it, in the panel's 2D frame,
//! with where each lay ([`CoverRef`]) to check a later geometry against.
//! Pure geometry of the placed panels.

use paper_fold::Panel;
use paper_geom::{Angle, ConvexPolygon, DVec2, DVec3, LENGTH_EPS};

use super::flat::{Box2, PanelFrame};

/// Parallel panels closer than this many paper thicknesses belong to one
/// stack. A stack of 30 layers is already thick for a paper plane; separate
/// parts of a plane lie farther apart.
pub(super) const STACK_REACH_LAYERS: f64 = 32.0;

/// How far a layer may tilt against the panel it lay on and still count as
/// lying there. A plane that bends in flight tilts its loose layers against
/// each other by 0.087° at most (The Champ, throws at 15 and 28 m/s), and
/// the bent plane of `fix_test.rs` by up to 0.115°: their stacking holds. A
/// flap that opens from pressed flat leaves its stack at 0.3°, when a flap
/// 10 cm long has lifted its free edge by half a millimetre, about one shown
/// paper thickness in the app: until then the darkening beside its edge and
/// the layer count under it are still about what one sees. At 1° to 4°, the
/// limit the corners alone gave, the band and the count visibly stayed on
/// the panel below.
pub(super) const MAX_TILT: Angle = Angle::from_degrees(0.3);

/// Where another panel of the stack lay, seen from this panel: its corners
/// in this panel's [`PanelFrame`], with their heights.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CoverRef {
    pub(super) panel: usize,
    corners: Vec<DVec3>,
}

impl CoverRef {
    /// True if the layer still lies where it lay, seen from the panel that
    /// `frame` belongs to: as `panels` lie now, its plane is parallel to the
    /// panel's within [`MAX_TILT`], and each of its corners lies within
    /// `moved` of where it was. The tilt alone would let a far corner move by
    /// its distance times the angle; `moved` bounds how far the layer slides
    /// or lifts besides.
    pub(super) fn still_lies(&self, panels: &[Panel], frame: &PanelFrame, moved: f64) -> bool {
        let layer = &panels[self.panel];
        let corners = layer.outline();
        let normal = frame.u.cross(frame.v);
        normal.dot(layer.normal()).abs() >= MAX_TILT.radians().cos()
            && corners.len() == self.corners.len()
            && corners.iter().zip(&self.corners).all(|(&now, &was)| frame.seen(now).distance(was) < moved)
    }
}

/// Another panel of the same stack that overlaps a panel, in the panel's 2D
/// frame.
#[derive(Debug, Clone)]
pub(super) struct Cover {
    pub(super) polygon: ConvexPolygon,
    /// True if it lies on the normal side of the panel.
    pub(super) above: bool,
    pub(super) reference: CoverRef,
}

/// The box around `points`, grown by `margin` on every side.
pub(super) fn box3(points: &[DVec3], margin: f64) -> (DVec3, DVec3) {
    let start = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let (min, max) = points.iter().fold(start, |(min, max), &p| (min.min(p), max.max(p)));
    (min - DVec3::splat(margin), max + DVec3::splat(margin))
}

/// The covers of every panel, of paper `thickness` metres thick. Only
/// panels whose boxes overlap are compared, found by sweeping the boxes
/// along `x`.
pub(super) fn all_covers(panels: &[Panel], frames: &[PanelFrame], thickness: f64) -> Vec<Vec<Cover>> {
    let reach = thickness * STACK_REACH_LAYERS;
    let boxes: Vec<(DVec3, DVec3)> = panels.iter().map(|panel| box3(panel.outline(), reach)).collect();
    let mut order: Vec<usize> = (0..panels.len()).collect();
    order.sort_by(|&a, &b| boxes[a].0.x.total_cmp(&boxes[b].0.x));
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); panels.len()];
    for (k, &i) in order.iter().enumerate() {
        for &j in &order[k + 1..] {
            if boxes[j].0.x >= boxes[i].1.x {
                break;
            }
            let ((a_min, a_max), (b_min, b_max)) = (boxes[i], boxes[j]);
            if a_min.cmplt(b_max).all() && b_min.cmplt(a_max).all() {
                near[i].push(j);
                near[j].push(i);
            }
        }
    }
    // In panel order, so the covers and the cuts do not depend on where the
    // plane lies.
    near.iter_mut().for_each(|list| list.sort_unstable());
    (0..panels.len()).map(|index| covers(panels, &frames[index], index, &near[index], reach)).collect()
}

/// The panels among `near` that belong to the stack of panel `index` and
/// overlap it.
fn covers(panels: &[Panel], frame: &PanelFrame, index: usize, near: &[usize], reach: f64) -> Vec<Cover> {
    let panel = &panels[index];
    let flat: Vec<DVec2> = panel.outline().iter().map(|&p| frame.flat(p)).collect();
    let own_box = Box2::around(&flat);
    let Ok(own) = ConvexPolygon::new(flat) else {
        return Vec::new();
    };
    near.iter()
        .map(|&other| (other, &panels[other]))
        .filter(|(_, other)| other.normal().dot(panel.normal()).abs() > 1.0 - PARALLEL)
        .filter_map(|(index, other)| {
            let height = panel.normal().dot(other.outline()[0] - panel.outline()[0]);
            if height.abs() > reach || height.abs() < 1e-12 {
                return None;
            }
            let flat: Vec<DVec2> = other.outline().iter().map(|&p| frame.flat(p)).collect();
            if !own_box.overlaps(&Box2::around(&flat)) {
                return None;
            }
            if !overlap(&own, &flat) {
                return None;
            }
            let reference =
                CoverRef { panel: index, corners: other.outline().iter().map(|&p| frame.seen(p)).collect() };
            let polygon = ConvexPolygon::new(flat).ok()?;
            Some(Cover { polygon, above: height > 0.0, reference })
        })
        .collect()
}

/// True if a convex polygon and convex corners share some area: no edge of
/// either separates them. Allocates nothing, unlike a full intersection.
pub(super) fn overlap(polygon: &ConvexPolygon, corners: &[DVec2]) -> bool {
    let separates = |a: DVec2, b: DVec2, inside: &[DVec2], other: &[DVec2]| {
        let normal = (b - a).perp();
        let length = normal.length();
        if length < 1e-15 {
            return false;
        }
        // The side of the edge where its own polygon lies.
        let sign = inside
            .iter()
            .map(|&p| normal.dot(p - a))
            .fold(0.0, |acc: f64, d| if d.abs() > acc.abs() { d } else { acc })
            .signum();
        other.iter().all(|&p| sign * normal.dot(p - a) / length <= LENGTH_EPS)
    };
    let own = polygon.vertices();
    let edges = |points: &[DVec2]| {
        let n = points.len();
        (0..n).map(move |i| (points[i], points[(i + 1) % n])).collect::<Vec<_>>()
    };
    !edges(own).into_iter().any(|(a, b)| separates(a, b, own, corners))
        && !edges(corners).into_iter().any(|(a, b)| separates(a, b, corners, own))
}

/// Normals of one stack are equal up to rounding; separate parts of a plane
/// differ by far more.
pub(super) const PARALLEL: f64 = 1e-6;
