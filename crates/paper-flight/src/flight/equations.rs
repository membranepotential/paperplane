//! The equations of motion of a flight (D10, D12, D46): the rates of the
//! rigid body under gravity and the air load, and those of the shape
//! coordinates of a plane that bends. [`super::integrator`] advances the
//! state by these rates; [`super::Simulation`] decides between steps.

use paper_geom::{DQuat, DVec3};

use super::BENT_REACH;
use super::fold_up::load_factor;
use super::hall::{Contact, first_contact, near_hall};
use super::integrator::{Bent, BentRate, Rate};
use crate::air::{Flow, ForceTorque, Kept, PlaneAirLoad, air_load_and_kept, plane_air_load};
use crate::flex::{FlexModel, Flexing};
use crate::linalg::{Mat6, apply};
use crate::{AeroParams, Environment, FlightModel, RigidState};

/// The equations of motion of one flight (D10, D12, D46): the plane, the
/// air, the parameters of the force model and the mass matrix, fixed from
/// release to landing. The rates of a state are pure functions of these and
/// the state. What an evaluation finds on the way, the shares the guard on
/// the power of the air loads kept, it returns beside the rate; the step
/// counts them ([`Simulation::energy_guard`]).
#[derive(Debug, Clone)]
pub(super) struct Equations {
    pub(super) model: FlightModel,
    pub(super) environment: Environment,
    pub(super) params: AeroParams,
    /// Inverse of the mass matrix of plane and added mass. It acts on force
    /// and torque about the centre of mass, both in the body frame.
    pub(super) inverse_inertia: Mat6,
}

impl Equations {
    /// Newtons.
    pub(super) fn weight(&self) -> f64 {
        self.model.mass() * self.environment.gravity
    }

    /// The air as the plane meets it in `state`. There is no wind yet.
    pub(super) fn flow(&self, state: &RigidState) -> Flow<'_> {
        // Inside a Runge–Kutta step the quaternion drifts from unit length;
        // the rotation must not scale.
        let orientation = state.orientation.normalize();
        Flow {
            air: orientation.inverse() * -state.velocity,
            omega: state.angular_velocity,
            density: self.environment.air_density,
            viscosity: self.environment.kinematic_viscosity,
            params: &self.params,
        }
    }

    /// The air force on the stiff plane in `state` divided by its weight.
    /// Infinite without gravity.
    pub(super) fn stiff_load_factor(&self, state: &RigidState) -> f64 {
        load_factor(air_load_and_kept(self.model.lattices(), &self.flow(state)).0.0, self.weight())
    }

    /// The air force on the plane in `state`, bent as `flexing` has it now,
    /// divided by its weight. Infinite without gravity.
    pub(super) fn bent_load_factor(&self, state: &RigidState, flexing: &Flexing) -> f64 {
        let shape = flexing.shape();
        load_factor(flexing.load(&self.flow(state), shape.sizes(), shape.rates()).0.force, self.weight())
    }

    /// The first contact with the hall of the stiff plane in the step from
    /// `from` to `next`.
    pub(super) fn stiff_contact(&self, from: &RigidState, next: &RigidState) -> Option<Contact> {
        let (hall, corners) = (&self.environment.hall, self.model.corners());
        near_hall(hall, next, self.model.reach())
            .then(|| first_contact(hall, (from, corners.iter().copied()), (next, corners.iter().copied())))
            .flatten()
    }

    /// The first contact with the hall of the plane bent by the mode sizes
    /// `sizes` at the start and the end of the step from `from` to `next`.
    pub(super) fn bent_contact(
        &self,
        from: &RigidState,
        flex: &FlexModel,
        sizes: (&[f64], &[f64]),
        next: &RigidState,
    ) -> Option<Contact> {
        let hall = &self.environment.hall;
        if !near_hall(hall, next, BENT_REACH * self.model.reach()) {
            return None;
        }
        first_contact(hall, (from, flex.corners(sizes.0)), (next, flex.corners(sizes.1)))
    }

    /// The right-hand side of a watched flight (D68): the rigid body as in
    /// [`Equations::rate`], the shape coordinates under the air load of the
    /// bent plane as in [`Equations::flexible_rate`]. The shares the guard
    /// kept are the rigid body's.
    pub(super) fn watched_rate(&self, flexing: &Flexing, state: &Bent) -> (BentRate, Kept) {
        let (rigid, kept) = self.rate(&state.rigid);
        let (load, _) = flexing.load(&self.flow(&state.rigid), &state.sizes, &state.rates);
        let accelerations = flexing.accelerations(&state.sizes, &state.rates, &load.work);
        (BentRate { rigid, sizes: state.rates, rates: accelerations }, kept)
    }

    /// The right-hand side of the equations of motion in the body frame,
    /// under the whole load of the air on the stiff plane. Also the shares
    /// of the loads that the guard on their power kept.
    pub(super) fn rate(&self, state: &RigidState) -> (Rate, Kept) {
        let flow = self.flow(state);
        let air = plane_air_load(self.model.lattices(), &self.model.added_mass(), &flow);
        (self.motion_rate(state, &flow, &air), air.kept)
    }

    /// The right-hand side of the equations of a flexible flight: those of
    /// [`Equations::rate`] with the air load of the bent plane, and those
    /// of the shape coordinates (D46). Also the shares the guard kept.
    pub(super) fn flexible_rate(&self, flexing: &Flexing, state: &Bent) -> (BentRate, Kept) {
        let flow = self.flow(&state.rigid);
        let (load, strips) = flexing.load(&flow, &state.sizes, &state.rates);
        let on_strips = ForceTorque { force: load.force, torque: load.torque };
        let air = PlaneAirLoad::of_strips(on_strips, strips, &self.model.added_mass(), &flow);
        let rigid = self.motion_rate(&state.rigid, &flow, &air);
        let accelerations = flexing.accelerations(&state.sizes, &state.rates, &load.work);
        (BentRate { rigid, sizes: state.rates, rates: accelerations }, air.kept)
    }

    /// The force and the torque that [`Equations::motion_rate`] turns into
    /// rates, body frame: the air's, gravity, and the turning terms of the
    /// body's own momentum. Apart so that the arrows of D115 can be held to
    /// what the step uses.
    pub(super) fn load_on_body(&self, state: &RigidState, flow: &Flow, air: &PlaneAirLoad) -> (DVec3, DVec3) {
        let orientation = state.orientation.normalize();
        let (v, omega) = (-flow.air, flow.omega);
        let gravity = orientation.inverse() * DVec3::new(0.0, -self.environment.gravity, 0.0) * self.model.mass();
        // The force of the turning air, `−ω × p` (D103), joins the turning
        // term of the plane's own momentum in one cross product, the sum
        // the flight has always made.
        let force = air.strips.force + gravity - omega.cross(v * self.model.mass() + air.air_momentum);
        let torque = air.strips.torque - omega.cross(self.model.inertia() * omega);
        (force, torque)
    }

    /// The rates of the rigid body under the load of the air `air` (D10,
    /// D11, D103): it adds gravity and the turning terms of the body. The
    /// stiff, the watched and the bending flight all come here.
    pub(super) fn motion_rate(&self, state: &RigidState, flow: &Flow, air: &PlaneAirLoad) -> Rate {
        let orientation = state.orientation.normalize();
        let (v, omega) = (-flow.air, flow.omega);
        let (force, torque) = self.load_on_body(state, flow, air);
        let change = apply(&self.inverse_inertia, &[force.x, force.y, force.z, torque.x, torque.y, torque.z]);
        // `change` holds the rates of the body-frame components. The world
        // sees the velocity turn with the body as well.
        let acceleration = DVec3::new(change[0], change[1], change[2]) + omega.cross(v);
        Rate {
            velocity: state.velocity,
            acceleration: orientation * acceleration,
            orientation: state.orientation * DQuat::from_xyzw(omega.x, omega.y, omega.z, 0.0) * 0.5,
            angular_acceleration: DVec3::new(change[3], change[4], change[5]),
        }
    }
}

/// The mass matrix of the plane together with its added mass in air of the
/// given density. It acts on the velocity of the centre of mass and the
/// angular velocity, both in the body frame.
pub(super) fn total_inertia(model: &FlightModel, air_density: f64) -> Mat6 {
    let mut total = model.added_mass().map(|row| row.map(|x| x * air_density));
    let inertia = model.inertia().to_cols_array_2d();
    for i in 0..3 {
        total[i][i] += model.mass();
        for j in 0..3 {
            // The inertia tensor is symmetric, so rows and columns agree.
            total[3 + i][3 + j] += inertia[i][j];
        }
    }
    total
}
