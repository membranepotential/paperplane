//! Lift and drag of a plane in steady, straight air over a range of angles
//! of attack, and what they are made of. See `docs/flight/README.md`,
//! "What the model can reach".
//!
//! The values are read off the force model that flies the plane. The parts
//! are told apart by the kind of flow and by how a surface stands in the
//! plane; nothing here names a part of a plane (D10, D11).

use paper_geom::{Angle, DVec3};
use serde::Serialize;

#[cfg(test)]
use crate::aero::air_load;
use crate::aero::{Flow, ForceParts, StripAirLoads, Terms};
use crate::lattice::Strip;
use crate::{AeroParams, Environment, FlightModel};

/// One component of the air force, in newtons, by what causes it. The five
/// parts add up to the whole.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Causes {
    /// Attached flow on the level surfaces: the vortices of the lattice.
    /// In the drag this is the drag that comes with the lift of a thin
    /// plate, whose force stands along its normal.
    pub lattice: f64,
    /// Attached flow on the level surfaces: the vortices along the side
    /// edges of narrow surfaces.
    pub edge_vortices: f64,
    /// The plate force on the level surfaces where the flow has separated,
    /// with the force from turning.
    pub separated: f64,
    /// Skin friction of the level surfaces.
    pub friction: f64,
    /// Everything on the surfaces that stand upright: those whose normal
    /// lies closer to the axis from wing tip to wing tip than to the upward
    /// axis of the plane.
    pub upright: f64,
}

impl Causes {
    pub fn total(&self) -> f64 {
        self.lattice + self.edge_vortices + self.separated + self.friction + self.upright
    }

    /// The parts of `level` and the whole of `upright` along `direction`.
    fn along(direction: DVec3, level: &ForceParts, upright: &ForceParts) -> Causes {
        let whole = |parts: &ForceParts| {
            (parts.lattice + parts.edge_vortices + parts.separated + parts.friction + parts.rotational_lift)
                .dot(direction)
        };
        Causes {
            lattice: level.lattice.dot(direction),
            edge_vortices: level.edge_vortices.dot(direction),
            separated: (level.separated + level.rotational_lift).dot(direction),
            friction: level.friction.dot(direction),
            upright: whole(upright),
        }
    }
}

/// The air force on a plane at one angle of attack, without sideslip and
/// without rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PolarPoint {
    pub angle_of_attack: Angle,
    /// The force across the air stream, toward the upper side of the plane.
    pub lift: Causes,
    /// The force along the air stream.
    pub drag: Causes,
    /// The torque about the centre of mass that raises the nose, N·m.
    pub pitching_moment: f64,
}

impl PolarPoint {
    /// Lift over drag: the distance a plane covers per height it loses if it
    /// glides steadily at this angle of attack.
    pub fn lift_to_drag(&self) -> f64 {
        self.lift.total() / self.drag.total()
    }
}

/// Lift and drag of a plane at one air speed over a range of angles of
/// attack.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Polar {
    /// m/s. The friction coefficient falls slowly with the speed, the other
    /// coefficients do not depend on it.
    pub speed: f64,
    /// `½ ρ v²`, Pa.
    pub dynamic_pressure: f64,
    /// The area that makes coefficients of the forces, m²:
    /// [`FlightModel::plan_area`].
    pub reference_area: f64,
    pub points: Vec<PolarPoint>,
}

impl Polar {
    /// A force of this polar as a coefficient.
    pub fn coefficient(&self, force: f64) -> f64 {
        force / (self.dynamic_pressure * self.reference_area)
    }

    /// The point with the greatest lift over drag. `None` for a polar
    /// without points.
    pub fn best_glide(&self) -> Option<&PolarPoint> {
        self.points.iter().max_by(|a, b| a.lift_to_drag().total_cmp(&b.lift_to_drag()))
    }
}

impl FlightModel {
    /// The area of the plane as seen from above, m²: the area of the strips
    /// that the air from the nose meets, each projected onto the level
    /// plane of the plane. Paper that lies on other paper counts once.
    pub fn plan_area(&self) -> f64 {
        let area = |strip: &Strip| strip.chord * strip.width * strip.normal.y.abs() * strip.share;
        self.lattices()[0].strips.iter().map(area).sum()
    }

    /// Lift and drag at `speed` for each of the `angles` of attack.
    pub fn polar(&self, environment: &Environment, params: &AeroParams, speed: f64, angles: &[Angle]) -> Polar {
        let point = |&angle_of_attack: &Angle| {
            let (sin, cos) = angle_of_attack.radians().sin_cos();
            let flow = Flow {
                air: DVec3::new(-cos, sin, 0.0) * speed,
                omega: DVec3::ZERO,
                density: environment.air_density,
                viscosity: environment.kinematic_viscosity,
                params,
                terms: Terms::ALL,
            };
            let upright = |normal: DVec3| normal.z.abs() > normal.y.abs();
            let loads = StripAirLoads::new(self.lattices(), &flow);
            let level = loads.force_parts(|normal| !upright(normal));
            let upright = loads.force_parts(upright);
            let torque = loads.total().torque;
            PolarPoint {
                angle_of_attack,
                lift: Causes::along(DVec3::new(sin, cos, 0.0), &level, &upright),
                drag: Causes::along(DVec3::new(-cos, sin, 0.0), &level, &upright),
                pitching_moment: torque.z,
            }
        };
        Polar {
            speed,
            dynamic_pressure: 0.5 * environment.air_density * speed * speed,
            reference_area: self.plan_area(),
            points: angles.iter().map(point).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paper_fold::fixtures::{dart, weighted_plate};

    fn degrees(angles: &[f64]) -> Vec<Angle> {
        angles.iter().map(|&angle| Angle::from_degrees(angle)).collect()
    }

    #[test]
    fn the_parts_add_up_to_the_air_force() {
        let (environment, params) = (Environment::default(), AeroParams::default());
        for plane in [weighted_plate(4), dart()] {
            let model = FlightModel::new(&plane).unwrap();
            let polar = model.polar(&environment, &params, 6.0, &degrees(&[-5.0, 0.0, 4.0, 12.0, 25.0, 60.0]));
            for point in &polar.points {
                let (sin, cos) = point.angle_of_attack.radians().sin_cos();
                let flow = Flow {
                    air: DVec3::new(-cos, sin, 0.0) * 6.0,
                    omega: DVec3::ZERO,
                    density: environment.air_density,
                    viscosity: environment.kinematic_viscosity,
                    params: &params,
                    terms: Terms::ALL,
                };
                let (force, _) = air_load(model.lattices(), &flow);
                let (lift, drag) = (force.dot(DVec3::new(sin, cos, 0.0)), force.dot(DVec3::new(-cos, sin, 0.0)));
                assert!((point.lift.total() - lift).abs() < 1e-12 && (point.drag.total() - drag).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn a_flat_plate_has_the_plan_area_of_its_outline_and_only_friction_at_zero_angle() {
        // 5 cm by 15 cm.
        let model = FlightModel::new(&weighted_plate(0)).unwrap();
        assert!((model.plan_area() - 0.0075).abs() < 1e-9, "{}", model.plan_area());
        let polar = model.polar(&Environment::default(), &AeroParams::default(), 5.0, &degrees(&[0.0, 6.0]));
        let [level, raised] = [polar.points[0], polar.points[1]];
        assert!(level.lift.total().abs() < 1e-12 && level.drag.upright == 0.0);
        assert!(level.drag.friction > 0.0 && (level.drag.total() - level.drag.friction).abs() < 1e-12);
        // At 6° the plate lifts, and most of its drag comes with the lift.
        assert!(raised.lift.lattice > 0.0 && raised.drag.lattice > raised.drag.friction);
        assert_eq!(polar.best_glide().map(|point| point.angle_of_attack), Some(Angle::from_degrees(6.0)));
        // The dart has a keel, which stands upright and has friction.
        let dart = FlightModel::new(&dart()).unwrap();
        let polar = dart.polar(&Environment::default(), &AeroParams::default(), 5.0, &degrees(&[0.0]));
        assert!(polar.points[0].drag.upright > 0.0);
    }
}
