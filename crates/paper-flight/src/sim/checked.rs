//! The flight with the stiffness check of D17 step 1: a stiff flight that
//! ends when the static check says that a member has folded up for
//! [`FOLD_TIME`](super::FOLD_TIME) (D21).

use std::sync::Arc;

use super::fold_up::{FoldWatch, load_factor};
use super::{Ending, FoldUp, Simulation, SimulationError, Strain};
use crate::aero::SurfaceLoad;
use crate::structure::{Member, MemberState, Structure, Verdict};
use crate::{AeroParams, Environment, ThrowParams};

/// A checked flight looks at its stiffness after every this many steps,
/// 5 ms apart: an eighth of [`FOLD_TIME`](super::FOLD_TIME), and short against the 15 ms in
/// which the load of a release dies down. One check costs about as much as
/// half a step, so this adds about 5 % to a flight (see the doc, D21).
const STIFFNESS_CHECK_STEPS: u32 = 10;

/// The stiffness check of a flight in progress.
#[derive(Debug, Clone)]
struct Watch {
    structure: Arc<Structure>,
    /// Since when every check has found that each member folds up, in the
    /// order of [`Structure::members`].
    folding: FoldWatch,
}

impl Watch {
    fn new(structure: Arc<Structure>) -> Watch {
        let members = structure.members().count();
        Watch { structure, folding: FoldWatch::new(members) }
    }

    /// Looks at the plane under `loads` at `time`. Returns the member that
    /// has now folded up for [`FOLD_TIME`](super::FOLD_TIME), if any, with the load factor.
    fn check(&mut self, time: f64, loads: &[SurfaceLoad], weight: f64) -> Option<(Member, f64)> {
        let (states, verdict) = self.structure.assess(loads);
        let load_factor = load_factor(loads.iter().map(|load| load.force).sum(), weight);
        let worst = match verdict {
            Verdict::Holds => None,
            Verdict::Undecided { member } | Verdict::FoldsUp { member } => Some(member),
        };
        let folding = match verdict {
            Verdict::FoldsUp { member } => Some((member, load_factor)),
            Verdict::Holds | Verdict::Undecided { .. } => None,
        };
        let beyond = states.iter().map(|state| *state == MemberState::FoldsUp);
        let members: Vec<Member> = self.structure.members().collect();
        let mut given_way = self.folding.look(time, beyond, |_| folding).map(|index| members[index]);
        // Of several members, the one that bends furthest.
        let first = given_way.next()?;
        let member = std::iter::once(first).chain(given_way).find(|member| Some(*member) == worst).unwrap_or(first);
        Some((member, load_factor))
    }
}

/// A flight in progress that ends when the plane touches the hall or when
/// the air load folds it up (D21): the stiffness check of D17 looks at the
/// plane at release and then every 5 ms, and a member that folds up at
/// every check for [`FOLD_TIME`](super::FOLD_TIME) ends the flight.
#[derive(Debug, Clone)]
pub struct CheckedFlight {
    simulation: Simulation,
    watch: Watch,
    /// Steps until the next check.
    steps_left: u32,
    fold_up: Option<FoldUp>,
}

impl CheckedFlight {
    /// The flight of the plane of `structure` at the moment of release.
    /// Build the structure once per plane and share it between its flights.
    /// Fails like [`Simulation::new`].
    pub fn new(
        structure: Arc<Structure>,
        throw: ThrowParams,
        environment: Environment,
        params: AeroParams,
    ) -> Result<Self, SimulationError> {
        let simulation = Simulation::new(structure.model().clone(), throw, environment, params)?;
        let mut flight = CheckedFlight { simulation, watch: Watch::new(structure), steps_left: 0, fold_up: None };
        // The release counts: a load that is there from the first moment
        // has lasted `FOLD_TIME` that much earlier.
        flight.fold_up = flight.check();
        Ok(flight)
    }

    /// Advances the flight by [`PHYSICS_DT`](crate::PHYSICS_DT). Returns the ending once the
    /// flight is over; further calls change nothing.
    pub fn step(&mut self) -> Option<Ending> {
        if self.ending().is_none() && self.simulation.step().is_none() {
            self.fold_up = self.check();
        }
        self.ending()
    }

    /// Runs the stiffness check on the current state if one is due.
    fn check(&mut self) -> Option<FoldUp> {
        if self.steps_left > 0 {
            self.steps_left -= 1;
            return None;
        }
        self.steps_left = STIFFNESS_CHECK_STEPS - 1;
        let simulation = &self.simulation;
        let (member, load_factor) =
            self.watch.check(simulation.time, &simulation.surface_loads(), simulation.weight())?;
        Some(FoldUp { time: simulation.time, position: simulation.state.position, member, load_factor })
    }

    /// `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending> {
        self.fold_up.map(Ending::FoldedUp).or(self.simulation.landing().map(Ending::Landed))
    }

    /// The flight of the plane as a rigid body: its state, its time, its
    /// model.
    pub fn simulation(&self) -> &Simulation {
        &self.simulation
    }

    /// The moments so far at which the stiffness check stopped being sure
    /// that the plane keeps its shape.
    pub fn strains(&self) -> &[Strain] {
        self.watch.folding.strains()
    }
}
