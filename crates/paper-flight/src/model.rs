//! What the simulation needs to know about a plane: mass properties, the
//! vortex lattices, the added mass and the corners that can touch the hall.
//! See `docs/flight/README.md`, section "Mass properties".

use std::collections::HashSet;

use paper_fold::PlaneGeometry;
use paper_geom::{DMat3, DVec3};

use crate::added_mass::{Mat6, added_mass};
use crate::aero::lattice_weights;
use crate::lattice::{DIRECTIONS, Lattice};
use crate::surface::{Surface, build_surfaces, stack_gap};

/// Why a geometry cannot fly.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ModelError {
    #[error("the plane has no panels")]
    Empty,
}

/// Everything about a plane that the simulation needs and that does not change
/// during a flight: mass properties, aerodynamic surfaces, the vortex lattices
/// on them and the added mass.
#[derive(Debug, Clone)]
pub struct FlightModel {
    mass: f64,
    center_of_mass: DVec3,
    inertia: DMat3,
    surfaces: Vec<Surface>,
    /// One lattice for each of [`DIRECTIONS`].
    lattices: [Lattice; 6],
    added_mass: Mat6,
    corners: Vec<DVec3>,
    /// The distance of the farthest corner from the centre of mass.
    reach: f64,
}

/// Corners closer together than this count as one, in metres: far below
/// what a landing point is read to. Panels share their corners along every
/// crease, and the layers of a stack repeat them.
const SAME_CORNER: f64 = 1e-6;

impl FlightModel {
    pub fn new(plane: &PlaneGeometry) -> Result<Self, ModelError> {
        if plane.panels().is_empty() {
            return Err(ModelError::Empty);
        }
        let (mass, center_of_mass, inertia) = mass_properties(plane);
        let mut seen = HashSet::new();
        let corners: Vec<DVec3> = plane
            .panels()
            .iter()
            .flat_map(|panel| panel.outline())
            .filter(|corner| seen.insert((**corner / SAME_CORNER).round().as_i64vec3().to_array()))
            .map(|&corner| corner - center_of_mass)
            .collect();
        let reach = corners.iter().map(|corner| corner.length()).fold(0.0, f64::max);
        let thickness = plane.paper().thickness.metres();
        let surfaces = build_surfaces(plane.panels(), thickness, center_of_mass);
        // Surfaces that meet at a crease lie within a few paper thicknesses
        // of each other there, like the layers of a stack. A flat piece of
        // paper lies at one height, above the highest pile under it, and a
        // bend cuts it in two pieces with a height each: the two can lie
        // apart by the height of the highest pile of the plane.
        let highest_pile = plane.panels().iter().map(|panel| panel.stack_rank() + 1).max().unwrap_or(1);
        let joint_reach = stack_gap(thickness).max(f64::from(highest_pile) * thickness);
        let lattices = DIRECTIONS.map(|from| Lattice::new(&surfaces, from, joint_reach));
        let added_mass = added_mass(&surfaces);
        Ok(FlightModel { mass, center_of_mass, inertia, surfaces, lattices, added_mass, corners, reach })
    }

    /// Kilograms.
    pub fn mass(&self) -> f64 {
        self.mass
    }

    /// In the plane frame of the [`PlaneGeometry`] the model was built from.
    /// A point `p` of that frame lies at `p - center_of_mass()` in the body
    /// frame, so its world position is `state.to_world(p - center_of_mass())`.
    pub fn center_of_mass(&self) -> DVec3 {
        self.center_of_mass
    }

    /// About the centre of mass, body frame, kg·m².
    pub fn inertia(&self) -> DMat3 {
        self.inertia
    }

    /// The added mass of the plane per unit of air density: a symmetric
    /// matrix that acts on the velocity of the centre of mass and the angular
    /// velocity, both in the body frame, in this order. Multiplied by the air
    /// density, half of `(v, ω) · matrix · (v, ω)` is the kinetic energy of
    /// the air that moves with the plane.
    pub fn added_mass(&self) -> [[f64; 6]; 6] {
        self.added_mass
    }

    /// The most strips whose loads one evaluation of the air force adds
    /// up, over the directions the air can come from. A time step evaluates
    /// the force four times, so a second of flight costs at most
    /// `4 / PHYSICS_DT` times this many strip loads. This is the measure of
    /// what a flight costs to compute that does not depend on the machine.
    pub fn strips_per_load(&self) -> usize {
        // The most lattices take part where the air comes from between
        // them: along an axis, between two axes, between three.
        let steps = [-1.0, 0.0, 1.0];
        let from =
            steps.into_iter().flat_map(|x| steps.into_iter().flat_map(move |y| steps.map(|z| DVec3::new(x, y, z))));
        from.filter(|from| *from != DVec3::ZERO)
            .map(|from| {
                let taking_part = self.lattices.iter().zip(lattice_weights(-from)).filter(|(_, weight)| *weight > 0.0);
                taking_part.map(|(lattice, _)| lattice.strips.len()).sum()
            })
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    pub(crate) fn lattices(&self) -> &[Lattice; 6] {
        &self.lattices
    }

    /// The panel corners in the body frame: the points that can touch the
    /// hall. Each point is listed once.
    pub(crate) fn corners(&self) -> &[DVec3] {
        &self.corners
    }

    /// No corner lies farther from the centre of mass than this, in metres.
    pub(crate) fn reach(&self) -> f64 {
        self.reach
    }
}

/// Mass, centre of mass, and inertia about the centre of mass, from the
/// triangles of all panels. Each triangle is a thin plate of uniform density.
fn mass_properties(plane: &PlaneGeometry) -> (f64, DVec3, DMat3) {
    let density = plane.paper().grammage.kg_per_m2();
    let triangles = plane.panels().iter().flat_map(|panel| panel.triangles());
    // First moment and second moment C about the plane frame's origin.
    let (mass, first, second) = triangles.fold((0.0, DVec3::ZERO, DMat3::ZERO), |(mass, first, second), [a, b, c]| {
        let m = density * (b - a).cross(c - a).length() / 2.0;
        let s = a + b + c;
        let c_triangle = (outer(a) + outer(b) + outer(c) + outer(s)) * (m / 12.0);
        (mass + m, first + s * (m / 3.0), second + c_triangle)
    });
    let center = first / mass;
    let inertia_about_origin = DMat3::from_diagonal(DVec3::splat(trace(second))) - second;
    // Parallel-axis theorem, from the origin to the centre of mass.
    let shift = (DMat3::from_diagonal(DVec3::splat(center.length_squared())) - outer(center)) * mass;
    (mass, center, inertia_about_origin - shift)
}

fn outer(v: DVec3) -> DMat3 {
    DMat3::from_cols(v * v.x, v * v.y, v * v.z)
}

fn trace(m: DMat3) -> f64 {
    m.x_axis.x + m.y_axis.y + m.z_axis.z
}

#[cfg(test)]
mod tests {
    use super::*;
    use paper_fold::fixtures::{dart, flat_sheet, weighted_plate};

    fn assert_close(actual: f64, expected: f64, relative: f64) {
        assert!((actual - expected).abs() <= relative * expected.abs(), "{actual} differs from {expected}");
    }

    #[test]
    fn each_corner_is_listed_once_and_lies_within_the_reach() {
        // The wings and the keel halves of the dart meet in corners that
        // each of them lists.
        let plane = dart();
        let model = FlightModel::new(&plane).unwrap();
        let listed: usize = plane.panels().iter().map(|panel| panel.outline().len()).sum();
        let corners = model.corners();
        assert!(corners.len() < listed, "{} corners from {listed} panel corners", corners.len());
        for (index, corner) in corners.iter().enumerate() {
            assert!(corners[..index].iter().all(|other| other.distance(*corner) > SAME_CORNER / 2.0));
            assert!(corner.length() <= model.reach());
        }
        // Every panel corner is still there.
        for panel in plane.panels() {
            for &corner in panel.outline() {
                let body = corner - model.center_of_mass();
                assert!(corners.iter().any(|kept| kept.distance(body) < 2.0 * SAME_CORNER));
            }
        }
    }

    #[test]
    fn flat_sheet_has_the_textbook_inertia() {
        let plane = flat_sheet();
        let model = FlightModel::new(&plane).unwrap();
        let m = plane.paper().mass();
        // The long side (0.297 m) lies along x, the short side (0.21 m) along z.
        let (along_x, along_z) = (plane.paper().size.height, plane.paper().size.width);
        assert_close(model.mass(), m, 1e-12);
        assert!(model.center_of_mass().length() < 1e-12);
        let inertia = model.inertia();
        assert_close(inertia.x_axis.x, m * along_z * along_z / 12.0, 1e-12);
        assert_close(inertia.z_axis.z, m * along_x * along_x / 12.0, 1e-12);
        assert_close(inertia.y_axis.y, m * (along_x * along_x + along_z * along_z) / 12.0, 1e-12);
        let off_diagonal = [inertia.x_axis.y, inertia.x_axis.z, inertia.y_axis.z];
        assert!(off_diagonal.iter().all(|v| v.abs() < 1e-15), "{inertia}");
    }

    #[test]
    fn total_mass_equals_the_mass_of_the_panels() {
        for plane in [flat_sheet(), weighted_plate(6), dart()] {
            let model = FlightModel::new(&plane).unwrap();
            assert_close(model.mass(), plane.mass(), 1e-12);
        }
    }

    #[test]
    fn inertia_does_not_depend_on_where_the_plane_frame_has_its_origin() {
        let plane = weighted_plate(4);
        let model = FlightModel::new(&plane).unwrap();
        let shifted = shift(&plane, DVec3::new(0.3, -0.2, 0.1));
        let moved = FlightModel::new(&shifted).unwrap();
        assert!(moved.center_of_mass().distance(model.center_of_mass() + DVec3::new(0.3, -0.2, 0.1)) < 1e-12);
        assert!(moved.inertia().abs_diff_eq(model.inertia(), 1e-15));
    }

    fn shift(plane: &PlaneGeometry, by: DVec3) -> PlaneGeometry {
        let panels = plane
            .panels()
            .iter()
            .map(|panel| {
                let outline = panel.outline().iter().map(|&p| p + by).collect();
                paper_fold::Panel::new(outline, panel.paper_points().to_vec(), panel.stack_rank()).unwrap()
            })
            .collect();
        PlaneGeometry::new(*plane.paper(), panels)
    }

    #[test]
    fn an_empty_plane_cannot_fly() {
        let empty = PlaneGeometry::new(paper_fold::Paper::A4_80, vec![]);
        assert_eq!(FlightModel::new(&empty).unwrap_err(), ModelError::Empty);
    }
}
