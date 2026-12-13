//! What a screen reads off one state of a flight beyond where the plane is:
//! the forces on it, split into weight, lift and drag (D115). How far the
//! paper bends is `FlexModel::bend`.
//!
//! The forces are a pure function of a state, so a flight in progress and
//! the replay of its kept states read them alike, and nothing is stored
//! that could go stale.

use paper_geom::DVec3;

use super::Kind;
use crate::air::{Flow, ForceTorque, PlaneAirLoad, plane_air_load};
use crate::flex::air::{Bend, LatticeChanges, bent_load};
use crate::flex::{FlexModel, Shape};
use crate::{AeroParams, Environment, FlightModel, RigidState, Simulation};

/// Below this share of the weight the air's force has no point of action
/// worth drawing (D115): the arrows of lift and drag then start at the
/// centre of mass.
pub const SMALL_AIR: f64 = 0.05;

/// The plane whose forces are asked for: stiff, or bent in a shape of its
/// bending model.
#[derive(Debug, Clone, Copy)]
pub enum Loaded<'a> {
    /// The plane as one rigid body: a stiff flight, and a watched one,
    /// whose rigid body flies stiff (D68).
    Stiff(&'a FlightModel),
    /// A plane of bending paper in `shape` (D46, D48).
    Bent { flex: &'a FlexModel, shape: &'a Shape },
}

/// The forces on the plane in one state (D115), world frame, newtons: its
/// weight, and the force of the air split along the plane's path through
/// the air. The air's force is the one with which the flight's step from
/// that state begins: the loads of the strips after the guard on their
/// power and the force of the turning air (D103).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forces {
    weight: DVec3,
    lift: DVec3,
    drag: DVec3,
    /// The air's torque about the centre of mass, N·m, world frame.
    air_torque: DVec3,
}

impl Forces {
    /// Straight down: the plane's mass times gravity.
    pub fn weight(&self) -> DVec3 {
        self.weight
    }

    /// The part of the air's force at a right angle to the path through the
    /// air, the sideways force of a turn included.
    pub fn lift(&self) -> DVec3 {
        self.lift
    }

    /// The part of the air's force along the path, against the motion.
    pub fn drag(&self) -> DVec3 {
        self.drag
    }

    /// The whole force of the air.
    pub fn air(&self) -> DVec3 {
        self.lift + self.drag
    }

    /// The point of the air force's line of action nearest to the centre of
    /// mass, as an offset from it, world frame, metres: `(F × M) / |F|²`
    /// (D115). The part of the torque along the force, which twists the
    /// plane about the force's own line, has no such point and is left out.
    /// `None` for an air force under [`SMALL_AIR`] of the weight, whose
    /// point would be the quotient of two small numbers.
    pub fn acts_at(&self) -> Option<DVec3> {
        let force = self.air();
        let squared = force.length_squared();
        (squared > 0.0 && force.length() >= SMALL_AIR * self.weight.length())
            .then(|| force.cross(self.air_torque) / squared)
    }

    /// The air's torque about the centre of mass, N·m, world frame.
    pub fn air_torque(&self) -> DVec3 {
        self.air_torque
    }
}

/// The forces on `plane` in `state` (D115), in the air of `environment`
/// with the force model `params`. For a kept state of a flight they are,
/// bit for bit, the forces of the first evaluation of the step from that
/// state: the same functions compute them from the same values. For a bent
/// plane the changes of the lattice loads are renewed from the state and
/// the shape, as the step renews them (D48).
pub fn forces(plane: Loaded, state: &RigidState, environment: &Environment, params: &AeroParams) -> Forces {
    let flow = flow(state, environment, params);
    let (model, air) = match plane {
        Loaded::Stiff(model) => (model, plane_air_load(model.lattices(), &model.added_mass(), &flow)),
        Loaded::Bent { flex, shape } => {
            let model = flex.structure().model();
            let bend = Bend { sizes: shape.sizes(), rates: shape.rates() };
            let changes = LatticeChanges::new(flex.air(), &flow, bend);
            let (load, kept) = bent_load(flex.air(), &flow, bend, &changes);
            let strips = ForceTorque { force: load.force, torque: load.torque };
            (model, PlaneAirLoad::of_strips(strips, kept, &model.added_mass(), &flow))
        }
    };
    let orientation = state.orientation.normalize();
    // Body frame: the strips' force and the force of the turning air,
    // `−ω × p` (D103), as `Equations::motion_rate` adds them.
    let air_force = orientation * (air.strips.force - flow.omega.cross(air.air_momentum));
    let along = state.velocity.normalize_or_zero();
    let drag = along * air_force.dot(along);
    Forces {
        weight: DVec3::new(0.0, -environment.gravity * model.mass(), 0.0),
        lift: air_force - drag,
        drag,
        air_torque: orientation * air.strips.torque,
    }
}

/// The air as the plane meets it in `state`, as `Equations::flow` has it:
/// no wind, and the orientation held to unit length.
fn flow<'a>(state: &RigidState, environment: &Environment, params: &'a AeroParams) -> Flow<'a> {
    Flow {
        air: state.orientation.normalize().inverse() * -state.velocity,
        omega: state.angular_velocity,
        density: environment.air_density,
        viscosity: environment.kinematic_viscosity,
        params,
    }
}

impl Simulation {
    /// The forces on the plane now (D115): on the bent plane in a flight of
    /// bending paper, on the stiff plane in every other flight.
    pub fn forces(&self) -> Forces {
        let equations = &self.equations;
        let plane = match &self.kind {
            Kind::Flexible(bending) => Loaded::Bent { flex: bending.flexing.model(), shape: bending.flexing.shape() },
            Kind::Stiff | Kind::Watched(_) => Loaded::Stiff(&equations.model),
        };
        forces(plane, &self.state, &equations.environment, &equations.params)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use paper_geom::Angle;

    use super::*;
    use crate::flex::Layers;
    use crate::flex::targets::{flex_of, preset};
    use crate::flight::integrator::{Bent, Rate};
    use crate::structure::StiffnessParams;
    use crate::{PHYSICS_DT, ThrowParams};

    /// The rates of the rigid body under `air`, and those the step itself
    /// computes first from `state`, must agree bit for bit.
    fn same_rates(ours: Rate, steps: Rate) {
        assert_eq!(ours.acceleration, steps.acceleration);
        assert_eq!(ours.angular_acceleration, steps.angular_acceleration);
        assert_eq!(ours.orientation, steps.orientation);
    }

    /// The forces and the plane load they come from, as [`forces`] finds
    /// them, fed into the equations of motion of the flight.
    fn rate_of_ours(simulation: &Simulation, load: PlaneAirLoad) -> Rate {
        let equations = &simulation.equations;
        let flow = equations.flow(&simulation.state);
        equations.motion_rate(&simulation.state, &flow, &load)
    }

    /// The load of [`forces`], with its body-frame parts kept, for the test.
    fn load_of(plane: Loaded, state: &RigidState) -> PlaneAirLoad {
        let (environment, params) = (Environment::default(), AeroParams::default());
        let flow = flow(state, &environment, &params);
        match plane {
            Loaded::Stiff(model) => plane_air_load(model.lattices(), &model.added_mass(), &flow),
            Loaded::Bent { flex, shape } => {
                let bend = Bend { sizes: shape.sizes(), rates: shape.rates() };
                let (load, kept) = bent_load(flex.air(), &flow, bend, &LatticeChanges::new(flex.air(), &flow, bend));
                let model = flex.structure().model();
                PlaneAirLoad::of_strips(
                    ForceTorque { force: load.force, torque: load.torque },
                    kept,
                    &model.added_mass(),
                    &flow,
                )
            }
        }
    }

    fn advanced(mut simulation: Simulation, seconds: f64) -> Simulation {
        for _ in 0..(seconds / PHYSICS_DT).round() as usize {
            simulation.advance();
        }
        simulation
    }

    fn hard_throw() -> ThrowParams {
        ThrowParams { speed: 14.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() }
    }

    /// The forces of `simulation` against the force and torque the step's
    /// equations of motion use (`Equations::load_on_body`) for the air load
    /// `air` in its state: the same but for the turning terms of the body's
    /// own momentum, which are no force. Review finding M5: a new term of
    /// the air in the step fails here.
    fn as_the_step_uses(simulation: &Simulation, air: &PlaneAirLoad) {
        let (equations, state) = (&simulation.equations, &simulation.state);
        let flow = equations.flow(state);
        let (force, torque) = equations.load_on_body(state, &flow, air);
        let (v, omega) = (-flow.air, flow.omega);
        let forces = simulation.forces();
        let into_body = state.orientation.normalize().inverse();
        let ours = into_body * (forces.air() + forces.weight());
        let steps = force + omega.cross(v * equations.model.mass());
        let scale = forces.weight().length();
        assert!((ours - steps).length() < 1e-12 * scale, "force {ours} against the step's {steps}");
        let ours = into_body * forces.air_torque();
        let steps = torque + omega.cross(equations.model.inertia() * omega);
        assert!((ours - steps).length() < 1e-12 * scale, "torque {ours} against the step's {steps}");
    }

    /// D115, "One source of truth": the force the arrows show is the force
    /// with which the step from that state begins, for a stiff, a watched
    /// and a bending flight. The load the test builds drives the step's own
    /// equations of motion to the step's rates bit for bit, and the forces
    /// are what those equations add up from it.
    #[test]
    fn the_forces_are_those_the_step_begins_with() {
        let plane = preset("classic_dart");
        let flex = Arc::new(flex_of(&plane, StiffnessParams::default(), Layers::Loose));
        let (environment, params) = (Environment::default(), AeroParams::default());
        let model = flex.structure().model().clone();
        let stiff = Simulation::new(model.clone(), hard_throw(), environment, params).unwrap();
        let watched = Simulation::stiff_watched(Arc::clone(&flex), hard_throw(), environment, params).unwrap();
        for simulation in [stiff, watched] {
            let simulation = advanced(simulation, 0.3);
            let load = load_of(Loaded::Stiff(&model), &simulation.state);
            same_rates(rate_of_ours(&simulation, load), simulation.equations.rate(&simulation.state).0);
            as_the_step_uses(&simulation, &load);
        }
        let bending =
            advanced(Simulation::flexible(Arc::clone(&flex), hard_throw(), environment, params).unwrap(), 0.3);
        let Kind::Flexible(bent) = &bending.kind else { panic!("a bending flight") };
        let load = load_of(Loaded::Bent { flex: &flex, shape: bent.flexing.shape() }, &bending.state);
        // The step renews the changes of the lattice loads from the state
        // it starts from, then evaluates the rates there.
        let mut flexing = bent.flexing.clone();
        let flow = bending.equations.flow(&bending.state);
        flexing.renew(&flow);
        let (sizes, rates) = flexing.shape().coordinates();
        let start = Bent { rigid: bending.state, sizes, rates };
        let steps = bending.equations.flexible_rate(&flexing, &start).0.rigid;
        same_rates(rate_of_ours(&bending, load), steps);
        // The load as `flexible_rate` builds it, from the renewed flexing.
        let (on_strips, kept) = flexing.load(&flow, &sizes, &rates);
        let strips = ForceTorque { force: on_strips.force, torque: on_strips.torque };
        let step_load = PlaneAirLoad::of_strips(strips, kept, &model.added_mass(), &flow);
        as_the_step_uses(&bending, &step_load);
        // D115: the cost of a frame's call against the step it stands for.
        let micros = |run: &dyn Fn()| {
            let start = std::time::Instant::now();
            (0..50).for_each(|_| run());
            start.elapsed().as_secs_f64() * 1e6 / 50.0
        };
        let stiff = Simulation::new(model.clone(), hard_throw(), environment, params).unwrap();
        let (stiff_forces, stiff_step) = (micros(&|| _ = stiff.forces()), micros(&|| _ = stiff.clone().advance()));
        let (bent_forces, bent_step) = (micros(&|| _ = bending.forces()), micros(&|| _ = bending.clone().advance()));
        println!(
            "forces {stiff_forces:.0} µs against a step of {stiff_step:.0} µs stiff, {bent_forces:.0} against {bent_step:.0} µs bending"
        );
    }

    /// D115: in a steady glide lift and drag together are as long as the
    /// weight and point against it, and the air's force acts at the centre
    /// of mass. Suzanne released in its trimmed glide.
    #[test]
    fn in_a_steady_glide_lift_and_drag_carry_the_weight_at_the_centre_of_mass() {
        let (environment, params) = (Environment::default(), AeroParams::default());
        let model = FlightModel::new(&preset("suzanne")).unwrap();
        let balance = model.handling(&environment, &params).balance;
        let trim = balance.trim.expect("Suzanne trims");
        let glide = trim.glide.expect("and glides");
        let throw = ThrowParams {
            speed: glide.speed,
            elevation: Angle::from_radians(-glide.descent.radians()),
            pitch_offset: trim.angle_of_attack,
            ..ThrowParams::default()
        };
        let simulation = Simulation::new(model, throw, environment, params).unwrap();
        let forces = simulation.forces();
        let weight = forces.weight().length();
        let rest = (forces.lift() + forces.drag() + forces.weight()).length() / weight;
        let offset = forces.acts_at().expect("an air force").length() / balance.length();
        println!(
            "unbalanced {:.2} % of the weight, acting {:.2} % of the length from the centre of mass",
            rest * 100.0,
            offset * 100.0
        );
        assert!(rest < 0.02, "lift, drag and weight leave {rest}");
        assert!(offset < 0.02, "the air's force acts {offset} of the length away");
        assert!(forces.lift().dot(forces.drag()).abs() < 1e-12 * weight * weight);
        assert!(forces.drag().dot(simulation.state().velocity) < 0.0, "drag holds the plane back");
    }

    /// Weakness 161: a blank sheet thrown hard bends by centimetres inside
    /// its one panel, which the turn at a fold cannot show, as it has no
    /// fold; the bend between folds does. Unbent, it reads zero. Review
    /// finding M2: the bend costs a small share of the physics.
    #[test]
    fn a_blank_sheet_bends_between_its_folds() {
        let plane = paper_fold::fixtures::flat_sheet();
        let flex = Arc::new(flex_of(&plane, StiffnessParams::default(), Layers::Loose));
        let rest = flex.bend(&flex.at_rest());
        assert_eq!(rest.at_fold(), None, "a sheet has no fold");
        assert!(rest.between_folds().degrees() < 1e-9);
        let throw = ThrowParams { speed: 14.0, elevation: Angle::from_degrees(3.0), ..ThrowParams::default() };
        let simulation = Simulation::flexible(Arc::clone(&flex), throw, Environment::default(), AeroParams::default());
        let simulation = advanced(simulation.unwrap(), 0.2);
        let shape = simulation.shape().expect("bending paper");
        let bend = flex.bend(shape).between_folds();
        println!("between folds {:.1}°", bend.degrees());
        assert!(bend.degrees() > 20.0, "{bend:?}");
        // The screen keeps a state, and measures its bend, every 10 steps
        // (`KEEP_EVERY` of `paper-app`).
        const KEPT_EVERY: usize = 10;
        let micros = |run: &dyn Fn()| {
            let start = std::time::Instant::now();
            (0..200).for_each(|_| run());
            start.elapsed().as_secs_f64() * 1e6 / 200.0
        };
        for name in ["classic_dart", "the_basic"] {
            let flex = flex_of(&preset(name), StiffnessParams::default(), Layers::Loose);
            let simulation = Simulation::flexible(
                Arc::new(flex.clone()),
                hard_throw(),
                Environment::default(),
                AeroParams::default(),
            );
            let simulation = advanced(simulation.unwrap(), 0.2);
            let shape = simulation.shape().expect("bending paper").clone();
            let bend = micros(&|| _ = flex.bend(&shape));
            let step = micros(&|| _ = simulation.clone().advance());
            let share = bend / (step * KEPT_EVERY as f64);
            println!(
                "{name}: the bend {bend:.1} µs against {KEPT_EVERY} steps of {step:.0} µs: {:.1} %",
                share * 100.0
            );
        }
    }
}
