//! The mark "can fold up" of the speed slider: the speeds above which a
//! throw folds the plane up, found by test throws a few steps per frame
//! ([`FoldSearch`]), kept per paper and release angles ([`FoldSpeeds`]).
//! The test throws fly through `Stepper::new`, as a real throw does.

use std::sync::Arc;

use paper_flight::Environment;
use paper_flight::flex::FlexModel;

use super::in_flight::Stepper;
use crate::throw_stage::settings::{Paper, ReleaseAngles, ThrowSettings, range};

/// Seconds of flight that a try of [`FoldSearch`] flies. The largest turn
/// of a part comes at the release for most planes of the gallery, and up to
/// 0.7 s later for The Basic, which pitches up and bends most then (44° at
/// 10 m/s; `the_bending_of_the_gallery_planes_is_printed` in `tests.rs`).
pub(super) const FOLD_TRY_TIME: f64 = 1.0;

/// How many speeds below the top of the slider [`FoldSearch`] tries: each
/// halves the range in which the speed lies, to 0.26 m/s.
pub(super) const FOLD_SEARCH_ROUNDS: usize = 7;

/// Physics steps [`FoldSearch`] runs in a frame. Natively (W5, a release
/// build, load average about 20) a search for one paper takes 5 to 51 such
/// frames and 30 to 580 ms in all, at most about 11 ms a frame, so the
/// mark "can fold up" is there within a second and no frame waits for it.
/// The browser computes a step about six times slower (200 steps took
/// 50 ms in Chromium), so it runs fewer. Like a series, the search is worked
/// out in frames, never on a thread: a session then replays to the same
/// states.
pub const FOLD_SEARCH_STEPS_PER_FRAME: usize = if cfg!(target_arch = "wasm32") { 50 } else { 200 };

/// The paper and the release angles a mark "can fold up" is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FoldCase {
    pub(super) paper: Paper,
    pub(super) angles: ReleaseAngles,
}

/// The search for the release speed above which a throw of `case` can fold
/// the plane up (D73, D68): the slowest speed whose first
/// [`FOLD_TRY_TIME`] seconds of flight turn a part beyond `FOLD_LIMIT`,
/// which `paper-flight` records as a strain, or fold it up. Whether a throw
/// there folds up depends on how long the load lasts (D49). It flies the top
/// of the slider first, then halves the range [`FOLD_SEARCH_ROUNDS`] times.
/// Each try flies as a throw of that paper flies ([`Stepper::new`]), so the
/// marks of stiff and of bending paper differ only by the paper.
///
/// The halving takes the bend to grow with the speed. For most planes it
/// does; The Basic's does not everywhere (44° at 10 m/s, 34° at 12 m/s with
/// bending paper), so a throw below the mark can reach the limit too. The
/// mark therefore says "can fold up", never "folds up".
#[derive(Debug, Clone)]
pub(super) struct FoldSearch {
    pub(super) case: FoldCase,
    /// The fastest speed tried that held.
    pub(super) holds: f64,
    /// The slowest speed tried that reached the limit. `None` until the top
    /// of the slider is tried.
    pub(super) folds: Option<f64>,
    pub(super) rounds: usize,
    /// The speed of the try in the air.
    pub(super) try_speed: f64,
    /// The flight of the try. `None` for a speed that cannot be thrown,
    /// which counts as one that holds.
    pub(super) flight: Option<Stepper>,
}

impl FoldSearch {
    pub(super) fn new(flex: &Arc<FlexModel>, case: FoldCase, environment: &Environment) -> FoldSearch {
        let mut search =
            FoldSearch { case, holds: *range::SPEED.start(), folds: None, rounds: 0, try_speed: 0.0, flight: None };
        search.try_at(*range::SPEED.end(), flex, environment);
        search
    }

    pub(super) fn try_at(&mut self, speed: f64, flex: &Arc<FlexModel>, environment: &Environment) {
        let throw = ThrowSettings { speed, angles: self.case.angles }.params();
        self.try_speed = speed;
        self.flight = Stepper::new(flex.structure().model(), Some(flex), self.case.paper, throw, *environment).ok();
    }

    /// Runs at most `steps` physics steps. Returns the speed once it is
    /// found: `None` inside it if no speed of the slider reaches the limit.
    pub(super) fn run(
        &mut self,
        steps: usize,
        flex: &Arc<FlexModel>,
        environment: &Environment,
    ) -> Option<Option<f64>> {
        let mut left = steps;
        while left > 0 {
            let (ran, reached) = match &mut self.flight {
                None => (1, Some(false)),
                Some(flight) => try_flight(flight, left),
            };
            left = left.saturating_sub(ran);
            let Some(reached) = reached else { continue };
            match (self.folds, reached) {
                (None, false) => return Some(None),
                (_, true) => self.folds = Some(self.try_speed),
                (Some(_), false) => self.holds = self.try_speed,
            }
            if self.folds.is_some() && self.try_speed < *range::SPEED.end() {
                self.rounds += 1;
            }
            let folds = self.folds.unwrap_or(*range::SPEED.end());
            if self.rounds == FOLD_SEARCH_ROUNDS {
                return Some(Some(folds));
            }
            self.try_at((self.holds + folds) / 2.0, flex, environment);
        }
        None
    }
}

/// Flies a try of [`FoldSearch`] for at most `steps` steps. Returns the
/// steps it ran, and once it is decided whether it reached the limit: a
/// strain (a part beyond the limit), with or without folding up, is
/// recorded in the step that reaches it, for either paper.
pub(super) fn try_flight(flight: &mut Stepper, steps: usize) -> (usize, Option<bool>) {
    for ran in 1..=steps {
        let ending = flight.step();
        let simulation = flight.simulation();
        match ending {
            _ if !simulation.strains().is_empty() => return (ran, Some(true)),
            Some(_) => return (ran, Some(false)),
            None if simulation.time() >= FOLD_TRY_TIME => return (ran, Some(false)),
            None => {}
        }
    }
    (steps, None)
}

/// What an airframe knows of the speeds above which a throw can fold it up,
/// by paper and release angles, newest last, and the search under way.
#[derive(Debug, Clone, Default)]
pub(super) struct FoldSpeeds {
    pub(super) known: Vec<(FoldCase, Option<f64>)>,
    pub(super) search: Option<FoldSearch>,
}

/// How many speeds an airframe keeps: for both papers, the angles of the
/// exact fields and of aim and hold, and a few more for a player who goes
/// back and forth.
pub(super) const KEPT_FOLD_SPEEDS: usize = 8;
