//! A flight in progress: the state of the rigid body and, for a plane
//! that bends, its shape coordinates, advanced one fixed step at a time
//! (D12, D46). See `docs/flight/README.md`, sections "Equations of
//! motion", "D12: Fixed-step integration", "Throw, wind and landing" and
//! "D21: Folded up in the air", and for the flight of a plane that bends
//! `docs/flight/flexible-plane.md`, D46 to D49.
//!
//! - [`input`]: the limits of every number of a flight and their check.
//! - [`hall`]: the sides of the hall, the landing, and the first contact
//!   of a corner within a step.
//! - [`integrator`]: the classic Runge–Kutta step of D12 for the rigid body
//!   and for the rigid body with shape coordinates.
//! - [`fold_up`]: folding up in the air (D21, D49) and the strains on the
//!   way there.
//! - [`checked`]: the flight with the stiffness check of D17 step 1.
//! - [`record`]: a whole flight as a [`Trajectory`].
//! - [`paper`]: the one place that chooses how a throw of stiff or
//!   bending paper flies ([`PaperFlight::new`], D68, D73).
//! - `probe`, in tests only: experiment E4, the plates of Andersen and
//!   others and the presets with the paper's moment.

mod checked;
mod fold_up;
mod hall;
mod input;
mod integrator;
mod paper;
#[cfg(test)]
mod probe;
mod record;

use std::sync::Arc;

use paper_geom::{DQuat, DVec3};
use serde::Serialize;

use crate::aero::{
    Flow, ForceTorque, Kept, PlaneAirLoad, StripAirLoads, SurfaceLoad, Terms, air_load_and_kept, plane_air_load,
};
use crate::flex::{FOLD_LIMIT, FlexModel, Flexing, ReleaseShape, Shape};
use crate::linalg::{Mat6, apply, inverse};
use crate::structure::Member;
use crate::{AeroParams, Environment, FlightModel, PHYSICS_DT, RigidState, ThrowParams};

pub use checked::CheckedFlight;
pub use fold_up::{FOLD_TIME, FoldUp, Strain};
pub use hall::{Landing, Obstacle};
pub use input::{MAX_FLIGHT_TIME, MAX_THROW_SPEED, MAX_THROW_SPIN, Quantity, SimulationError};
pub use paper::{PaperFlight, PaperMode, Plane};
pub use record::{Trajectory, simulate, simulate_paper, simulate_with_structure};

use fold_up::{FoldWatch, load_factor};
use hall::{Contact, check_start, first_contact, near_hall};
use input::check_input;
use integrator::{Bent, BentRate, Rate, rk4_step};

/// How a flight ended.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum Ending {
    /// A corner of the plane touched the floor, a wall, the roof or a beam
    /// under it.
    Landed(Landing),
    /// The air load folded the plane up. Only a flight with a stiffness
    /// check ([`CheckedFlight`]), a flexible flight
    /// ([`Simulation::flexible`]) or a stiff flight whose bending is watched
    /// ([`Simulation::stiff_watched`]) can end this way.
    FoldedUp(FoldUp),
}

impl Ending {
    /// Seconds since release.
    pub fn time(&self) -> f64 {
        match self {
            Ending::Landed(landing) => landing.time,
            Ending::FoldedUp(fold_up) => fold_up.time,
        }
    }

    /// Where the flight ended, world frame: the point of first contact, or
    /// the centre of mass of a plane that folded up.
    pub fn point(&self) -> DVec3 {
        match self {
            Ending::Landed(landing) => landing.point,
            Ending::FoldedUp(fold_up) => fold_up.position,
        }
    }

    /// The landing, if the flight ended with one.
    pub fn landing(&self) -> Option<Landing> {
        match self {
            Ending::Landed(landing) => Some(*landing),
            Ending::FoldedUp(_) => None,
        }
    }
}

/// A flight in progress, of one of three kinds ([`Kind`]): of a plane that
/// is taken as perfectly stiff ([`Simulation::new`]), of one that bends
/// ([`Simulation::flexible`]), or of a stiff one whose bending is watched
/// for folding up ([`Simulation::stiff_watched`]).
#[derive(Debug, Clone)]
pub struct Simulation {
    /// What the rates of the state are computed from: the same in every
    /// step of the flight.
    equations: Equations,
    state: RigidState,
    time: f64,
    /// How the flight ended: `None` while the plane is in the air.
    ending: Option<Ending>,
    guard: EnergyGuardActivity,
    kind: Kind,
}

/// The equations of motion of one flight (D10, D12, D46): the plane, the
/// air, the parameters of the force model and the mass matrix, fixed from
/// release to landing. The rates of a state are pure functions of these and
/// the state. What an evaluation finds on the way, the shares the guard on
/// the power of the air loads kept, it returns beside the rate; the step
/// counts them ([`Simulation::energy_guard`]).
#[derive(Debug, Clone)]
struct Equations {
    model: FlightModel,
    environment: Environment,
    params: AeroParams,
    /// Inverse of the mass matrix of plane and added mass. It acts on force
    /// and torque about the centre of mass, both in the body frame.
    inverse_inertia: Mat6,
    /// The terms of the air's load that the flight sums: all of them, but
    /// in a probe that leaves one out.
    terms: Terms,
}

/// The kind of a flight (D68): what its step advances, which plane the air
/// and the hall see, and how it can end. A plane without shape coordinates
/// flies [`Kind::Stiff`] from every constructor.
#[derive(Debug, Clone)]
enum Kind {
    /// [`Simulation::new`]: the rigid body alone. It ends by landing.
    Stiff,
    /// [`Simulation::stiff_watched`]: the rigid body flies as
    /// [`Kind::Stiff`] flies it and lands with the stiff plane's corners;
    /// the shape follows the air of the bent plane without acting back, and
    /// the flight ends where the shape folds up (D49).
    Watched(Bending),
    /// [`Simulation::flexible`]: the rigid body flies in the air of the bent
    /// plane, the bent plane's corners touch the hall, and the flight ends
    /// by landing or by folding up.
    Flexible(Bending),
}

/// The bending of a flexible or watched flight, and the moments it came
/// close to folding up.
#[derive(Debug, Clone)]
struct Bending {
    flexing: Flexing,
    /// Since when each part of the structure has turned beyond
    /// [`FOLD_LIMIT`], and the strains.
    folding: FoldWatch,
}

/// No corner of a bent plane lies further than this many times the reach of
/// the stiff plane from the centre of mass: a part turned by the fold limit
/// of 45° moves its corners by 0.77 times their distance from its fold line
/// (`2 sin 22.5°`), and the flight ends there.
const BENT_REACH: f64 = 2.0;

/// How often and how strongly the guard on the power of the air loads acted
/// in a flight so far: on the loads of the strips (see the doc, "The
/// blend"), and on the force of the turning air (D103, see the doc, "Added
/// mass"). They are counted apart because they have different bounds in the
/// corpus test.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct EnergyGuardActivity {
    pub strips: GuardActivity,
    pub turning: GuardActivity,
}

/// How often and how strongly the guard acted on one kind of load.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GuardActivity {
    /// The steps in which it scaled a group of loads down in at least one
    /// of the four evaluations of the step.
    pub steps: u32,
    /// The smallest share of a group of loads that it kept: 1 if it never
    /// acted, 0 if it removed a whole group.
    pub least_kept: f64,
}

impl GuardActivity {
    const NONE: GuardActivity = GuardActivity { steps: 0, least_kept: 1.0 };

    /// This activity and a step in which the guard kept `kept`.
    fn counted(self, kept: f64) -> GuardActivity {
        if kept < 1.0 { GuardActivity { steps: self.steps + 1, least_kept: self.least_kept.min(kept) } } else { self }
    }
}

impl Simulation {
    /// A flight at the moment of release. Fails if a number of the input is
    /// not usable or if the plane does not start inside the hall.
    pub fn new(
        model: FlightModel,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        Simulation::new_with_terms(model, throw, environment, params, Terms::ALL)
    }

    /// [`Simulation::new`], with the air summing the terms `terms`.
    pub(crate) fn new_with_terms(
        model: FlightModel,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
        terms: Terms,
    ) -> Result<Self, SimulationError> {
        check_input(&throw, &environment, &params)?;
        let state = throw.release();
        check_start(&model, &environment.hall, &state)?;
        let inverse_inertia = inverse(&total_inertia(&model, environment.air_density));
        Ok(Simulation {
            equations: Equations { model, environment, params, inverse_inertia, terms },
            state,
            time: 0.0,
            ending: None,
            guard: EnergyGuardActivity { strips: GuardActivity::NONE, turning: GuardActivity::NONE },
            kind: Kind::Stiff,
        })
    }

    /// A flight of a plane that bends (D46): the rigid body of
    /// [`Simulation::new`] and the shape coordinates of `flex`, in the same
    /// step. The air sees the bent plane (D48), and the flight can end by
    /// folding up (D49). The flight starts in the shape that balances the
    /// air load of the release (D61). With `flex.coordinates() == 0` it is
    /// the flight of `Simulation::new`, bit for bit. Fails like
    /// `Simulation::new`.
    ///
    /// The landing is found with the corners of the bent panels (FX4).
    pub fn flexible(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        Simulation::bending(flex, throw, environment, params, Kind::Flexible, Terms::ALL)
    }

    /// [`Simulation::flexible`], with the air summing the terms `terms`.
    #[cfg(test)]
    pub(crate) fn flexible_with_terms(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
        terms: Terms,
    ) -> Result<Self, SimulationError> {
        Simulation::bending(flex, throw, environment, params, Kind::Flexible, terms)
    }

    /// A flight of the stiff plane that ends by folding up as a flexible
    /// flight does (D68): the rigid body flies as [`Simulation::new`] flies
    /// it, bit for bit, and lands with the stiff plane's corners. Beside it
    /// the shape coordinates of `flex` follow the air load of the bent
    /// plane, as in [`Simulation::flexible`], without acting back on the
    /// rigid body. A part that turns beyond [`FOLD_LIMIT`] for
    /// [`FOLD_TIME`] ends the flight (D49). So "folded up" means the same
    /// with and without bending; only the bending's effect on the flight
    /// differs. [`Simulation::shape`] is `None`: the plane flies stiff;
    /// [`Simulation::watched_plane`] gives the shape it folds up in. Fails
    /// like `Simulation::new`.
    ///
    /// [`FOLD_LIMIT`]: crate::flex::FOLD_LIMIT
    pub fn stiff_watched(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        Simulation::bending(flex, throw, environment, params, Kind::Watched, Terms::ALL)
    }

    /// A flight of `kind` with the bending of `flex`, or a stiff one if
    /// `flex` has no shape coordinates.
    fn bending(
        flex: Arc<FlexModel>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
        kind: fn(Bending) -> Kind,
        terms: Terms,
    ) -> Result<Self, SimulationError> {
        let model = flex.structure().model().clone();
        let mut simulation = Simulation::new_with_terms(model, throw, environment, params, terms)?;
        if flex.coordinates() > 0 {
            let folding = FoldWatch::new(flex.structure().parts().len());
            let flexing = Flexing::new(flex, &simulation.equations.flow(&simulation.state));
            simulation.kind = kind(Bending { flexing, folding });
        }
        Ok(simulation)
    }

    /// The bending now. `None` for a stiff flight, also for one whose
    /// bending is watched ([`Simulation::stiff_watched`]).
    pub fn shape(&self) -> Option<&Shape> {
        match &self.kind {
            Kind::Flexible(bending) => Some(bending.flexing.shape()),
            Kind::Stiff | Kind::Watched(_) => None,
        }
    }

    /// The shape the paper of a watched flight ([`Simulation::stiff_watched`])
    /// would bend to now: the shape that decides whether it folds up, which
    /// the flight itself does not feel. `None` for every other flight.
    pub fn watched_shape(&self) -> Option<&Shape> {
        match &self.kind {
            Kind::Watched(bending) => Some(bending.flexing.shape()),
            Kind::Stiff | Kind::Flexible(_) => None,
        }
    }

    /// The plane of a watched flight bent as [`Simulation::watched_shape`]
    /// has it now, in the frame of its geometry: after a fold-up, the shape
    /// the stiff plane folded up in. `None` for every other flight.
    pub fn watched_plane(&self) -> Option<paper_fold::PlaneGeometry> {
        match &self.kind {
            Kind::Watched(bending) => Some(bending.flexing.model().bent(bending.flexing.shape())),
            Kind::Stiff | Kind::Flexible(_) => None,
        }
    }

    /// The shape the flight started in (D61). `None` for a stiff flight and
    /// for a plane without shape coordinates.
    pub fn release_shape(&self) -> Option<ReleaseShape> {
        self.kind.bending().map(|bending| bending.flexing.release())
    }

    /// The moments so far from which a part of a flexible or watched flight
    /// had turned beyond [`FOLD_LIMIT`]: one record
    /// per stretch, as [`CheckedFlight::strains`] records them. Empty for a
    /// stiff flight.
    pub fn strains(&self) -> &[Strain] {
        self.kind.bending().map_or(&[], |bending| bending.folding.strains())
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns the landing once the
    /// plane has touched something; further calls change nothing. A
    /// flexible flight that folded up returns `None` and does not move any
    /// more; use [`Simulation::advance`] for it.
    pub fn step(&mut self) -> Option<Landing> {
        self.advance().and_then(|ending| ending.landing())
    }

    /// Advances the flight by [`PHYSICS_DT`]. Returns how it ended once it
    /// has; further calls change nothing. Only a flexible or watched flight
    /// can end by folding up.
    pub fn advance(&mut self) -> Option<Ending> {
        self.step_by(PHYSICS_DT);
        self.ending
    }

    /// `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    /// One step of `dt` of a flight still in the air (D12): the rigid body,
    /// and in a flexible or watched flight its shape coordinates with it
    /// (D46, D68); then the landing in the step, and for a bending flight a
    /// part that has now folded up (D49).
    fn step_by(&mut self, dt: f64) {
        if self.ending.is_some() {
            return;
        }
        let (equations, from, time) = (&self.equations, &self.state, self.time);
        let landed = |contact: Contact| Ending::Landed(contact.at(time, dt));
        let (next, kept, ending) = match &mut self.kind {
            Kind::Stiff => {
                let (next, kept) = rk4_step(from, dt, |state| equations.rate(state));
                (next, kept, equations.stiff_contact(from, &next).map(landed))
            }
            Kind::Watched(bending) => {
                let (_, next, kept) = bending.advance(equations, from, dt, Equations::watched_rate);
                let ending = equations.stiff_contact(from, &next.rigid).map(landed).or_else(|| {
                    let load_factor = |_: &Flexing| equations.stiff_load_factor(&next.rigid);
                    bending.fold_up(time + dt, next.rigid.position, load_factor).map(Ending::FoldedUp)
                });
                (next.rigid, kept, ending)
            }
            Kind::Flexible(bending) => {
                let (start, next, kept) = bending.advance(equations, from, dt, Equations::flexible_rate);
                let sizes = (&start.sizes[..], &next.sizes[..]);
                let contact = equations.bent_contact(from, bending.flexing.model(), sizes, &next.rigid);
                let ending = contact.map(landed).or_else(|| {
                    let load_factor = |flexing: &Flexing| equations.bent_load_factor(&next.rigid, flexing);
                    bending.fold_up(time + dt, next.rigid.position, load_factor).map(Ending::FoldedUp)
                });
                (next.rigid, kept, ending)
            }
        };
        self.guard = self.guard.counted(kept);
        self.state = next;
        self.time += dt;
        self.ending = ending;
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// After the landing: the state at the end of the step in which the plane
    /// touched, so a corner may lie up to one step inside the obstacle.
    pub fn state(&self) -> &RigidState {
        &self.state
    }

    pub fn landing(&self) -> Option<Landing> {
        self.ending.and_then(|ending| ending.landing())
    }

    /// How often and how strongly the guard on the power of the air loads
    /// acted so far.
    pub fn energy_guard(&self) -> EnergyGuardActivity {
        self.guard
    }

    pub fn model(&self) -> &FlightModel {
        &self.equations.model
    }

    /// Newtons.
    fn weight(&self) -> f64 {
        self.equations.weight()
    }

    /// The air load on each aerodynamic surface in the current state. For
    /// a flexible flight: on the bent plane, with the change of the lattice
    /// loads as last renewed.
    pub fn surface_loads(&self) -> Vec<SurfaceLoad> {
        let model = &self.equations.model;
        let flow = self.equations.flow(&self.state);
        match &self.kind {
            Kind::Flexible(bending) => SurfaceLoad::per_surface(model.surfaces(), bending.flexing.strip_loads(&flow)),
            Kind::Stiff | Kind::Watched(_) => {
                SurfaceLoad::per_surface(model.surfaces(), StripAirLoads::new(model.lattices(), &flow).strips())
            }
        }
    }
}

impl Kind {
    /// The bending of a flexible or watched flight.
    fn bending(&self) -> Option<&Bending> {
        match self {
            Kind::Stiff => None,
            Kind::Watched(bending) | Kind::Flexible(bending) => Some(bending),
        }
    }
}

impl Bending {
    /// Renews the changes of the lattice loads by the bending (D48), then
    /// advances the rigid body from `from` and the shape coordinates
    /// together by `dt` under `rate`, and keeps the new shape. Returns the
    /// state at the start and the end of the step and the shares the guard
    /// kept.
    fn advance(
        &mut self,
        equations: &Equations,
        from: &RigidState,
        dt: f64,
        rate: impl Fn(&Equations, &Flexing, &Bent) -> (BentRate, Kept),
    ) -> (Bent, Bent, Kept) {
        self.flexing.renew(&equations.flow(from));
        let (sizes, rates) = self.flexing.shape().coordinates();
        let start = Bent { rigid: *from, sizes, rates };
        let flexing = &self.flexing;
        let (next, kept) = rk4_step(&start, dt, |state| rate(equations, flexing, state));
        self.flexing.set_shape(next.sizes, next.rates);
        (start, next, kept)
    }

    /// D49: a part folds up once it has turned beyond the fold limit for
    /// [`FOLD_TIME`]. Looks at the shape now, at `time`, with the centre of
    /// mass at `position`, and returns the fold-up if a part has: of
    /// several, the part that turned furthest. `load_factor` gives the load
    /// factor of the plane bent as the shape is now, for the fold-up and
    /// for a strain that begins.
    fn fold_up(&mut self, time: f64, position: DVec3, load_factor: impl Fn(&Flexing) -> f64) -> Option<FoldUp> {
        let (flexing, folding) = (&self.flexing, &mut self.folding);
        let (flex, shape) = (flexing.model(), flexing.shape());
        let turn = |part: usize| flex.part_turn(shape, part).length();
        let furthest = |parts: &mut dyn Iterator<Item = usize>| {
            parts.max_by(|&a, &b| turn(a).total_cmp(&turn(b))).map(Member::Part)
        };
        let beyond = (0..flex.structure().parts().len()).map(|part| turn(part) > FOLD_LIMIT.radians());
        let strain = |parts: &mut dyn Iterator<Item = usize>| Some((furthest(parts)?, load_factor(flexing)));
        let member = furthest(&mut folding.look(time, beyond, strain))?;
        Some(FoldUp { time, position, member, load_factor: load_factor(flexing) })
    }
}

impl EnergyGuardActivity {
    /// This activity and a step in which the guard kept `kept`: the
    /// smallest shares of the step's evaluations.
    fn counted(self, kept: Kept) -> EnergyGuardActivity {
        EnergyGuardActivity {
            strips: self.strips.counted(kept.strips),
            turning: self.turning.counted(kept.turning_air),
        }
    }
}

impl Equations {
    /// Newtons.
    fn weight(&self) -> f64 {
        self.model.mass() * self.environment.gravity
    }

    /// The air as the plane meets it in `state`. There is no wind yet.
    fn flow(&self, state: &RigidState) -> Flow<'_> {
        // Inside a Runge–Kutta step the quaternion drifts from unit length;
        // the rotation must not scale.
        let orientation = state.orientation.normalize();
        Flow {
            air: orientation.inverse() * -state.velocity,
            omega: state.angular_velocity,
            density: self.environment.air_density,
            viscosity: self.environment.kinematic_viscosity,
            params: &self.params,
            terms: self.terms,
        }
    }

    /// The air force on the stiff plane in `state` divided by its weight.
    /// Infinite without gravity.
    fn stiff_load_factor(&self, state: &RigidState) -> f64 {
        load_factor(air_load_and_kept(self.model.lattices(), &self.flow(state)).0.0, self.weight())
    }

    /// The air force on the plane in `state`, bent as `flexing` has it now,
    /// divided by its weight. Infinite without gravity.
    fn bent_load_factor(&self, state: &RigidState, flexing: &Flexing) -> f64 {
        let shape = flexing.shape();
        load_factor(flexing.load(&self.flow(state), shape.sizes(), shape.rates()).0.force, self.weight())
    }

    /// The first contact with the hall of the stiff plane in the step from
    /// `from` to `next`.
    fn stiff_contact(&self, from: &RigidState, next: &RigidState) -> Option<Contact> {
        let (hall, corners) = (&self.environment.hall, self.model.corners());
        near_hall(hall, next, self.model.reach())
            .then(|| first_contact(hall, (from, corners.iter().copied()), (next, corners.iter().copied())))
            .flatten()
    }

    /// The first contact with the hall of the plane bent by the mode sizes
    /// `sizes` at the start and the end of the step from `from` to `next`.
    fn bent_contact(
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
    fn watched_rate(&self, flexing: &Flexing, state: &Bent) -> (BentRate, Kept) {
        let (rigid, kept) = self.rate(&state.rigid);
        let (load, _) = flexing.load(&self.flow(&state.rigid), &state.sizes, &state.rates);
        let accelerations = flexing.accelerations(&state.sizes, &state.rates, &load.work);
        (BentRate { rigid, sizes: state.rates, rates: accelerations }, kept)
    }

    /// The right-hand side of the equations of motion in the body frame,
    /// under the whole load of the air on the stiff plane. Also the shares
    /// of the loads that the guard on their power kept.
    fn rate(&self, state: &RigidState) -> (Rate, Kept) {
        let flow = self.flow(state);
        let air = plane_air_load(self.model.lattices(), &self.model.added_mass(), &flow);
        (self.motion_rate(state, &flow, &air), air.kept)
    }

    /// The right-hand side of the equations of a flexible flight: those of
    /// [`Equations::rate`] with the air load of the bent plane, and those
    /// of the shape coordinates (D46). Also the shares the guard kept.
    fn flexible_rate(&self, flexing: &Flexing, state: &Bent) -> (BentRate, Kept) {
        let flow = self.flow(&state.rigid);
        let (load, strips) = flexing.load(&flow, &state.sizes, &state.rates);
        let on_strips = ForceTorque { force: load.force, torque: load.torque };
        let air = PlaneAirLoad::of_strips(on_strips, strips, &self.model.added_mass(), &flow);
        let rigid = self.motion_rate(&state.rigid, &flow, &air);
        let accelerations = flexing.accelerations(&state.sizes, &state.rates, &load.work);
        (BentRate { rigid, sizes: state.rates, rates: accelerations }, air.kept)
    }

    /// The rates of the rigid body under the load of the air `air` (D10,
    /// D11, D103): it adds gravity and the turning terms of the body. The
    /// stiff, the watched and the bending flight all come here.
    fn motion_rate(&self, state: &RigidState, flow: &Flow, air: &PlaneAirLoad) -> Rate {
        let orientation = state.orientation.normalize();
        let (v, omega) = (-flow.air, flow.omega);
        let gravity = orientation.inverse() * DVec3::new(0.0, -self.environment.gravity, 0.0) * self.model.mass();
        // The force of the turning air, `−ω × p` (D103), joins the turning
        // term of the plane's own momentum in one cross product, the sum
        // the flight has always made.
        let force = air.strips.force + gravity - omega.cross(v * self.model.mass() + air.air_momentum);
        let torque = air.strips.torque - omega.cross(self.model.inertia() * omega);
        // Experiment E4, in tests only (`aero/probe.rs`): Munk's moment and
        // the braking torque of Andersen and others, if the switch asks.
        #[cfg(test)]
        let torque = match crate::aero::probe::moment().plane_torque(&self.model, flow, self.environment.gravity) {
            Some(added) => torque + added,
            None => torque,
        };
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
fn total_inertia(model: &FlightModel, air_density: f64) -> Mat6 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ThrowParams;
    use paper_fold::fixtures::{dart, weighted_plate};
    use paper_geom::{Angle, HALL, Hall};

    fn simulation(plane: &paper_fold::PlaneGeometry, throw: ThrowParams) -> Simulation {
        let model = FlightModel::new(plane).unwrap();
        Simulation::new(model, throw, Environment::default(), AeroParams::default()).unwrap()
    }

    fn fly_for(mut simulation: Simulation, dt: f64, time: f64) -> RigidState {
        for _ in 0..(time / dt).round() as usize {
            simulation.step_by(dt);
        }
        *simulation.state()
    }

    /// D46, "Checks": halving the physics step changes the distance of the
    /// flexible dart thrown at 15 m/s by less than 0.5 %. The changes of the
    /// lattice loads are renewed at every step, of either size (D48).
    #[test]
    fn halving_the_time_step_changes_a_flexible_flight_by_less_than_half_a_percent() {
        use crate::flex::Layers;
        use crate::structure::StiffnessParams;
        let plane = crate::flex::checks::preset("classic_dart");
        let flex = Arc::new(crate::flex::checks::flex_of(&plane, StiffnessParams::default(), Layers::Loose));
        let throw = ThrowParams { speed: 15.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
        let distance = |dt: f64| {
            let mut simulation =
                Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
            while simulation.ending().is_none() {
                simulation.step_by(dt);
            }
            match simulation.ending() {
                Some(Ending::Landed(landing)) => landing.distance,
                other => panic!("{other:?}"),
            }
        };
        let (full, half) = (distance(PHYSICS_DT), distance(PHYSICS_DT / 2.0));
        println!("distance {full:.4} m, at the halved step {half:.4} m");
        assert!((half / full - 1.0).abs() < 0.005);
    }

    /// The owner's throws of 2026-12-11 with his dart (`tests/fixtures/owners_dart.ron`):
    /// speed in m/s and how far up, degrees. His throw at 27 m/s went 6.5° up.
    const OWNERS_THROWS: [(f64, f64); 3] =
        [(25.0, 16.751_995_836_854_224), (27.0, 6.5), (30.5, 16.751_995_836_854_224)];

    /// The largest turn of a part, degrees, of the owner's dart thrown at
    /// `speed`, `elevation` degrees up, on a mesh with the edge `edge`,
    /// flown with the step `dt`.
    fn owners_largest_turn(edge: f64, (speed, elevation): (f64, f64), dt: f64) -> f64 {
        use crate::flex::{FlexModel, Layers, MAX_SHAPE_COORDINATES};
        use crate::structure::{StiffnessParams, Structure};
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/owners_dart.ron");
        let program = paper_fold::parse_program(&std::fs::read_to_string(path).unwrap()).unwrap();
        let plane = paper_fold::shape(&paper_fold::fold(&program).unwrap(), &program.shape).unwrap();
        let model = FlightModel::new(&plane).unwrap();
        let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
        let flex = Arc::new(FlexModel::on_mesh(&plane, structure, Layers::Loose, edge, MAX_SHAPE_COORDINATES).unwrap());
        let throw = ThrowParams {
            speed,
            heading: Angle::from_degrees(-0.121_293_776_513_337_53),
            elevation: Angle::from_degrees(elevation),
            pitch_offset: Angle::from_degrees(2.0),
            bank: Angle::from_degrees(1.141_660_189_010_89),
            yaw_offset: Angle::ZERO,
            spin: paper_geom::DVec3::ZERO,
            release_height: 1.8,
        };
        let mut simulation =
            Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).unwrap();
        let turn = |simulation: &Simulation| {
            let turns = flex.part_turns(simulation.shape().expect("a flexible flight"));
            turns.iter().map(|turn| turn.length()).fold(0.0, f64::max)
        };
        let mut most = turn(&simulation);
        while simulation.ending().is_none() {
            simulation.step_by(dt);
            most = most.max(turn(&simulation));
        }
        most.to_degrees()
    }

    /// D48: the air on the bending shapes is renewed at every step, so the
    /// owner's hard throws at 25 and 27 m/s turn the largest part alike
    /// within 2 % at the step of the flight and at a quarter of it (46.1°
    /// and 45.6°, 50.5° and 49.9°). With a renewal every 4th step the
    /// throw at 30.5 m/s turned it by 85° at the full step and 71° at a
    /// quarter step.
    #[test]
    fn a_hard_throw_turns_the_parts_alike_at_a_quarter_of_the_step() {
        for throw in &OWNERS_THROWS[..2] {
            let flown = owners_largest_turn(crate::flex::MESH_EDGE, *throw, PHYSICS_DT);
            let shorter = owners_largest_turn(crate::flex::MESH_EDGE, *throw, PHYSICS_DT / 4.0);
            println!("{} m/s: largest turn {flown:.1}°, at a quarter step {shorter:.1}°", throw.0);
            assert!((shorter / flown - 1.0).abs() < 0.02);
        }
    }

    /// D70: the owner's hard throws on the flight's mesh of 12 mm and on 8
    /// and 6 mm, at the full and a quarter step. It prints the offset of
    /// the 12 mm mesh and asserts nothing; ignored because it is slow.
    #[test]
    #[ignore = "a probe that prints the table of D70; about 80 s in release"]
    fn the_hard_throws_on_three_meshes() {
        for throw in OWNERS_THROWS {
            let turn = |edge: f64, dt: f64| owners_largest_turn(edge, throw, dt);
            println!(
                "{} m/s: 12 mm {:.1}°, at a quarter step {:.1}°; 8 mm {:.1}°, at a quarter step {:.1}°; 6 mm {:.1}°",
                throw.0,
                turn(0.012, PHYSICS_DT),
                turn(0.012, PHYSICS_DT / 4.0),
                turn(0.008, PHYSICS_DT),
                turn(0.008, PHYSICS_DT / 4.0),
                turn(0.006, PHYSICS_DT)
            );
        }
    }

    /// D13: halving the time step changes the result by less than 1 mm after
    /// 1.5 s of flight. That is far below anything the player can see.
    #[test]
    fn halving_the_time_step_changes_the_flight_by_less_than_a_millimetre() {
        let throws = [
            (weighted_plate(6), ThrowParams { speed: 4.0, release_height: 10.0, ..ThrowParams::default() }),
            (
                dart(),
                ThrowParams {
                    speed: 15.0,
                    elevation: Angle::from_degrees(20.0),
                    bank: Angle::from_degrees(15.0),
                    release_height: 10.0,
                    ..ThrowParams::default()
                },
            ),
        ];
        for (plane, throw) in throws {
            let coarse = fly_for(simulation(&plane, throw), PHYSICS_DT, 1.5);
            let fine = fly_for(simulation(&plane, throw), PHYSICS_DT / 2.0, 1.5);
            let difference = coarse.position.distance(fine.position);
            eprintln!("time step halved: positions differ by {difference:.1e} m");
            assert!(difference < 1e-3);
        }
    }

    #[test]
    fn a_flight_ends_at_the_first_contact_and_stays_there() {
        let steep = ThrowParams { speed: 25.0, elevation: Angle::from_degrees(80.0), ..ThrowParams::default() };
        let mut simulation = simulation(&dart(), steep);
        let landing = (0..20_000).find_map(|_| simulation.step()).expect("the throw reaches the roof");
        assert_eq!(landing.obstacle, Obstacle::Roof);
        // On the roof's ellipse.
        let (z, y) = (landing.point.z / HALL.half_width, (landing.point.y - HALL.wall_height) / HALL.rise);
        assert!((z * z + y * y - 1.0).abs() < 1e-9, "{landing:?}");
        assert!(landing.time <= simulation.time() && landing.time > simulation.time() - PHYSICS_DT);
        assert_eq!(landing.distance, landing.point.x);
        let (state, time) = (*simulation.state(), simulation.time());
        assert_eq!(simulation.step(), Some(landing));
        assert_eq!((*simulation.state(), simulation.time()), (state, time));
    }

    #[test]
    fn the_heading_turns_the_whole_throw_about_the_vertical_axis() {
        let throw = ThrowParams {
            speed: 10.0,
            elevation: Angle::from_degrees(20.0),
            bank: Angle::from_degrees(15.0),
            yaw_offset: Angle::from_degrees(3.0),
            spin: DVec3::new(1.0, -2.0, 0.5),
            release_height: 500.0,
            ..ThrowParams::default()
        };
        let hall = Hall { start: -5_000.0, end: 5_000.0, half_width: 5_000.0, wall_height: 1_000.0, ..HALL };
        let open_air = Environment { hall, ..Environment::default() };
        let fly = |heading: f64| {
            let throw = ThrowParams { heading: Angle::from_degrees(heading), ..throw };
            let simulation =
                Simulation::new(FlightModel::new(&dart()).unwrap(), throw, open_air, AeroParams::default()).unwrap();
            (throw.release(), fly_for(simulation, PHYSICS_DT, 1.5))
        };
        let (straight_release, straight) = fly(0.0);
        assert!(straight_release.velocity.z == 0.0);
        // A positive heading points to the right, toward `+Z`.
        assert!(
            (fly(90.0).0.velocity.normalize() - DVec3::new(0.0, 20f64.to_radians().sin(), 20f64.to_radians().cos()))
                .length()
                < 1e-12
        );
        for heading in [35.0, -120.0, 180.0] {
            let turn = DQuat::from_rotation_y(-f64::to_radians(heading));
            let turned = |state: &RigidState| RigidState {
                position: turn * state.position,
                velocity: turn * state.velocity,
                orientation: turn * state.orientation,
                angular_velocity: state.angular_velocity,
            };
            for (name, (expected, state)) in [
                ("release", (turned(&straight_release), fly(heading).0)),
                ("after 1.5 s", (turned(&straight), fly(heading).1)),
            ] {
                let difference = (state.position - expected.position).length()
                    + (state.velocity - expected.velocity).length()
                    + (state.orientation * expected.orientation.inverse()).xyz().length()
                    + (state.angular_velocity - expected.angular_velocity).length();
                eprintln!("heading {heading}°, {name}: differs from the turned straight throw by {difference:.1e}");
                assert!(difference < 1e-9, "heading {heading}°, {name}");
            }
        }
    }
}
