//! A flight in progress ([`Flight`]): the simulation advanced as many steps
//! as the frame's time asks for, up to a fixed budget, stiff or bending
//! ([`Stepper`], the one place that chooses how a throw flies).

use std::sync::Arc;

use paper_flight::flex::{FlexModel, PaperBend, ReleaseShape, Shape};
use paper_flight::{
    AeroParams, Ending, Environment, Forces, Handling, PHYSICS_DT, PaperFlight, Plane, RigidState, Simulation,
    SimulationError, ThrowParams, Trajectory,
};
use paper_fold::PlaneGeometry;

use super::airframe::Airframe;
use super::flown::Flown;
use super::{CUT_OFF, FAST_STEPS_PER_FRAME, KEEP_EVERY, STEPS_PER_FRAME, release_pace};
use crate::throw_stage::settings::{Paper, PaperStiffness, ThrowSettings};

/// Whether a flight measures how far its paper bends (weakness 161). The
/// player's throws do, for the flight panel, the card and the session log;
/// the throws of "Throw it 20 times", whose card shows no bend, and the
/// test throws of the mark "can fold up" do not (review finding M2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    Bend,
    Nothing,
}

/// How fast a flight in progress is computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// As fast as time passes, after the slow motion of the release.
    RealTime,
    /// As fast as the frame's budget allows: the player skipped to the end.
    Fast,
}

/// How a flight ended.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum End {
    /// The plane touched the hall or folded up in the air (D49, D68), as
    /// `paper-flight` says. The flight model is of a rigid plane and has no
    /// sliding, so the flight ends there.
    Ended(Ending),
    /// Still in the air after [`CUT_OFF`] seconds.
    CutOff,
}

impl End {
    /// The ending of the flight model. `None` for a flight that was cut off.
    pub fn ending(self) -> Option<Ending> {
        match self {
            End::Ended(ending) => Some(ending),
            End::CutOff => None,
        }
    }
}

/// The simulation of a flight, in one of the two ways of D73. Both fold up
/// by one rule (D68): a part of the bending model that turns beyond
/// `flex::FOLD_LIMIT`, 45°, for `FOLD_TIME`.
#[derive(Debug, Clone)]
pub(super) enum Stepper {
    /// Stiff paper: `Simulation::stiff_watched`, whose plane flies as the
    /// rigid one of `Simulation::new`, bit for bit, while the bending model
    /// beside it watches for folding up. A plane without a bending model
    /// flies `Simulation::new` and never folds up.
    Stiff(Simulation),
    /// Bending paper (D46 to D49): `Simulation::flexible`.
    Bending(Bending),
}

/// A flight of bending paper, and the shapes it has kept.
#[derive(Debug, Clone)]
pub(super) struct Bending {
    pub(super) simulation: Simulation,
    pub(super) flex: Arc<FlexModel>,
    /// The shape at each kept state, in step with them.
    pub(super) shapes: Vec<Shape>,
    /// How far the paper was bent at each kept state
    /// (`FlexModel::bend`); `None` for a flight that does not measure it
    /// ([`Measure::Nothing`]).
    pub(super) bends: Option<Vec<PaperBend>>,
}

impl Bending {
    /// The shape now. A plane that `paper-flight` finds too stiff for any
    /// mode below its cap has none, and stays as it rests.
    pub(super) fn shape(&self) -> Shape {
        self.simulation.shape().cloned().unwrap_or_else(|| self.flex.at_rest())
    }

    pub(super) fn keep(&mut self) {
        let shape = self.shape();
        if let Some(bends) = &mut self.bends {
            bends.push(self.flex.bend(&shape));
        }
        self.shapes.push(shape);
    }
}

impl Stepper {
    /// The flight of `throw` of `plane` with the switch "Paper bends" at
    /// `paper`, for the player's throws and for the test throws of the
    /// mark "can fold up" (`fold_search`, D77). How it flies is
    /// chosen in `paper-flight` alone (`PaperFlight::new`, D68, D73), which
    /// `paper-cli` calls too. Fails like `Simulation::new`.
    pub(super) fn new(
        plane: Plane,
        paper: Paper,
        throw: ThrowParams,
        environment: Environment,
    ) -> Result<Stepper, SimulationError> {
        Ok(match PaperFlight::new(plane, paper, throw, environment, AeroParams::default())? {
            PaperFlight::Stiff(simulation) => Stepper::Stiff(simulation),
            PaperFlight::Bending { simulation, flex } => {
                Stepper::Bending(Bending { simulation, flex, shapes: Vec::new(), bends: None })
            }
        })
    }

    pub(super) fn step(&mut self) -> Option<Ending> {
        match self {
            Stepper::Stiff(simulation) | Stepper::Bending(Bending { simulation, .. }) => simulation.advance(),
        }
    }

    pub(super) fn simulation(&self) -> &Simulation {
        match self {
            Stepper::Stiff(simulation) | Stepper::Bending(Bending { simulation, .. }) => simulation,
        }
    }

    /// Keeps what goes with a kept state besides it: the shape of bending
    /// paper.
    pub(super) fn keep(&mut self) {
        if let Stepper::Bending(bending) = self {
            bending.keep();
        }
    }

    pub(super) fn bending(&self) -> Option<&Bending> {
        match self {
            Stepper::Bending(bending) => Some(bending),
            Stepper::Stiff(_) => None,
        }
    }
}

/// A flight in progress.
#[derive(Debug, Clone)]
pub struct Flight {
    pub(super) stepper: Stepper,
    pub(super) handling: Handling,
    pub(super) thrown: ThrowSettings,
    pub(super) stiffness: PaperStiffness,
    /// The states kept so far: at release and after every [`KEEP_EVERY`] steps.
    pub(super) kept: Vec<RigidState>,
    pub(super) steps: usize,
    /// Time that has passed and is not simulated yet, below one step.
    pub(super) owed: f64,
}

impl Flight {
    /// The flight of `airframe` at the moment of release, with the switch
    /// "Paper bends" at `paper`, once its bending model, which both papers
    /// need (D68), is there: `None` before ([`Airframe::plane`]). A throw
    /// then waits in the hand for the model rather than fold up by another
    /// rule than the next throw (D77). `measure` says whether it measures
    /// how far its paper bends.
    pub fn start(
        airframe: &Airframe,
        thrown: ThrowSettings,
        environment: Environment,
        paper: Paper,
        measure: Measure,
    ) -> Option<Result<Flight, SimulationError>> {
        let plane = airframe.plane()?;
        Some(Stepper::new(plane, paper, thrown.params(), environment).map(|mut stepper| {
            if let (Stepper::Bending(bending), Measure::Bend) = (&mut stepper, measure) {
                bending.bends = Some(Vec::new());
            }
            stepper.keep();
            let kept = vec![*stepper.simulation().state()];
            let stiffness = airframe.paper();
            Flight { stepper, handling: airframe.handling, thrown, stiffness, kept, steps: 0, owed: 0.0 }
        }))
    }

    /// How stiff the paper is, against copy paper (request 186).
    pub fn stiffness(&self) -> PaperStiffness {
        self.stiffness
    }

    pub fn thrown(&self) -> ThrowSettings {
        self.thrown
    }

    /// How the paper of this flight behaves.
    pub fn paper(&self) -> Paper {
        match self.stepper {
            Stepper::Bending(_) => Paper::Bending,
            Stepper::Stiff(_) => Paper::Stiff,
        }
    }

    /// The shape the plane left the hand in (D61): bent so that it balances
    /// the air load of the release, or unbent if that balance could not be
    /// found. `None` for a plane without a bending model.
    pub fn release_shape(&self) -> Option<ReleaseShape> {
        self.stepper.simulation().release_shape()
    }

    /// The plane as bent now, in the frame of its geometry. `None` for
    /// stiff paper: the plane then has its shaped geometry.
    pub fn bent_now(&self) -> Option<PlaneGeometry> {
        self.stepper.bending().map(|bending| bending.flex.bent(&bending.shape()))
    }

    /// How far the paper has bent so far, at the kept states. `None` for
    /// stiff paper and for a flight that does not measure it.
    pub fn bend(&self) -> Option<PaperBend> {
        self.stepper.bending().and_then(|bending| most(bending.bends.as_deref()?))
    }

    /// Seconds since release.
    pub fn time(&self) -> f64 {
        self.stepper.simulation().time()
    }

    /// The forces on the plane now (D115), as `paper-flight` computes them.
    pub fn forces(&self) -> Forces {
        self.stepper.simulation().forces()
    }

    /// The plane now, in the hall.
    pub fn state(&self) -> RigidState {
        *self.stepper.simulation().state()
    }

    /// The states kept so far, [`interval`] seconds apart.
    pub fn kept(&self) -> &[RigidState] {
        &self.kept
    }

    /// Lets `dt` seconds pass. Returns how the flight ended, once it has.
    pub fn advance(&mut self, dt: f64, pace: Pace) -> Option<End> {
        let steps = match pace {
            Pace::RealTime => {
                let shown = dt * release_pace(self.time());
                steps_due(&mut self.owed, shown)
            }
            Pace::Fast => FAST_STEPS_PER_FRAME,
        };
        self.run(steps).1
    }

    /// Runs up to `steps` physics steps. Returns how many it ran, and how
    /// the flight ended if it did.
    pub fn run(&mut self, steps: usize) -> (usize, Option<End>) {
        let last = (CUT_OFF / PHYSICS_DT).round() as usize;
        for ran in 0..steps {
            if self.steps >= last {
                return (ran, Some(End::CutOff));
            }
            let ending = self.stepper.step();
            self.steps += 1;
            if let Some(ending) = ending {
                return (ran + 1, Some(End::Ended(ending)));
            }
            if self.steps.is_multiple_of(KEEP_EVERY) {
                self.kept.push(self.state());
                self.stepper.keep();
            }
        }
        (steps, (self.steps >= last).then_some(End::CutOff))
    }

    /// The flight as a record, once [`Flight::advance`] has returned its end.
    pub fn flown(mut self, end: End) -> Flown {
        let mut samples = self.kept;
        // The state at the ending is the last sample, as the flight report
        // asks. A flight that was cut off stopped on a kept state.
        if end.ending().is_some() || !self.steps.is_multiple_of(KEEP_EVERY) {
            samples.push(*self.stepper.simulation().state());
            self.stepper.keep();
        }
        let trajectory = Trajectory {
            sample_interval: interval(),
            samples,
            ending: end.ending(),
            strains: self.stepper.simulation().strains().to_vec(),
        };
        let release = self.stepper.simulation().release_shape();
        let folded_up = matches!(end.ending(), Some(Ending::FoldedUp(_)));
        let params = *self.stepper.simulation().params();
        let shapes = match self.stepper {
            Stepper::Bending(Bending { flex, shapes, bends, .. }) => Shapes::Bending(Bends { flex, shapes, bends }),
            Stepper::Stiff(simulation) => {
                Shapes::Stiff { folded: folded_up.then(|| simulation.watched_plane()).flatten().map(Arc::new) }
            }
        };
        Flown::new(self.thrown, self.stiffness, trajectory, &self.handling, shapes, release, params)
    }
}

/// The most the paper bent over `bends`; `None` for none.
pub(super) fn most(bends: &[PaperBend]) -> Option<PaperBend> {
    bends.iter().copied().reduce(PaperBend::most)
}

/// What a flight keeps of its paper's shape besides its states (D73), to
/// draw the plane in the replay and at rest.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shapes {
    /// Stiff paper flies unbent. A flight that folded up keeps the plane as
    /// the bending model that watched it had bent it then (D68): it ends in
    /// that shape. `None` for every other flight of stiff paper.
    Stiff {
        folded: Option<Arc<PlaneGeometry>>,
    },
    Bending(Bends),
}

/// What a flight of bending paper keeps besides its states (D73): the
/// shape at each of them, to draw the plane bent in the replay and at rest,
/// and how far it was bent then.
#[derive(Debug, Clone)]
pub(super) struct Bends {
    pub(super) flex: Arc<FlexModel>,
    /// In step with the states of the flight.
    pub(super) shapes: Vec<Shape>,
    /// How far it was bent at each state; `None` if the flight did not
    /// measure it.
    pub(super) bends: Option<Vec<PaperBend>>,
}

/// Two records are equal if they are of the same model and kept the same.
impl PartialEq for Bends {
    fn eq(&self, other: &Bends) -> bool {
        Arc::ptr_eq(&self.flex, &other.flex) && self.shapes == other.shapes && self.bends == other.bends
    }
}

/// How many steps a frame of `dt` seconds runs in real time. `owed` carries
/// the part of a step left over to the next frame, so that many short
/// frames fly exactly as far as one long one. A frame that asks for more
/// than [`STEPS_PER_FRAME`] gets that many and the rest is dropped: the
/// flight then runs slower than time, which is the point.
pub fn steps_due(owed: &mut f64, dt: f64) -> usize {
    *owed += dt.max(0.0);
    let due = (*owed / PHYSICS_DT).floor();
    if due > STEPS_PER_FRAME as f64 {
        *owed = 0.0;
        return STEPS_PER_FRAME;
    }
    *owed -= due * PHYSICS_DT;
    due as usize
}

/// Seconds between two kept states.
pub fn interval() -> f64 {
    KEEP_EVERY as f64 * PHYSICS_DT
}
