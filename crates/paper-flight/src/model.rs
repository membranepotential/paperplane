//! What the simulation needs to know about a plane: mass properties, the
//! aerodynamic surfaces and the corners that can touch the hall.
//! See `docs/flight/README.md`, section "Mass properties".

use paper_fold::PlaneGeometry;
use paper_geom::{DMat3, DVec3};

use crate::surface::{Surface, build_surfaces};

/// Why a geometry cannot fly.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ModelError {
    #[error("the plane has no panels")]
    Empty,
}

/// Everything about a plane that the simulation needs and that does not change
/// during a flight: mass properties and aerodynamic surfaces.
#[derive(Debug, Clone)]
pub struct FlightModel {
    mass: f64,
    center_of_mass: DVec3,
    inertia: DMat3,
    inertia_inverse: DMat3,
    surfaces: Vec<Surface>,
    corners: Vec<DVec3>,
}

impl FlightModel {
    pub fn new(plane: &PlaneGeometry) -> Result<Self, ModelError> {
        if plane.panels().is_empty() {
            return Err(ModelError::Empty);
        }
        let (mass, center_of_mass, inertia) = mass_properties(plane);
        let corners =
            plane.panels().iter().flat_map(|panel| panel.outline()).map(|&corner| corner - center_of_mass).collect();
        Ok(FlightModel {
            mass,
            center_of_mass,
            inertia,
            // A plate of paper always spans two directions, so all three
            // principal moments are positive and the inverse exists.
            inertia_inverse: inertia.inverse(),
            surfaces: build_surfaces(plane.panels(), plane.paper().thickness.metres(), center_of_mass),
            corners,
        })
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

    pub(crate) fn inertia_inverse(&self) -> DMat3 {
        self.inertia_inverse
    }

    pub(crate) fn surfaces(&self) -> &[Surface] {
        &self.surfaces
    }

    /// The panel corners in the body frame: the points that can touch the hall.
    pub(crate) fn corners(&self) -> &[DVec3] {
        &self.corners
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
