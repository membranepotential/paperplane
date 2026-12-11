//! The mark "can fold up" of the speed slider and the charge gauge (D77):
//! the slowest speed of the slider at which a throw at the angles that are
//! set can fold the plane up. A scan finds it ([`FoldSpeeds::search`]):
//! test throws exact and with the arm's usual error to either side
//! ([`settings::usually_off`](crate::throw_stage::settings::usually_off)),
//! flown through `Stepper::new` as a real throw flies, a few steps per
//! frame. First at the top of the slider: if none folds the plane up there,
//! none slower does, and the scan ends without a mark. Otherwise from the
//! bottom of the slider up, every [`SCAN_STEP`], to the first speed at
//! which one does. A throw of the player's that folds up lowers the mark
//! too ([`FoldSpeeds::folded`]). So no throw of the plane, test or real,
//! has folded it up below the mark.

use std::sync::Arc;

use paper_flight::flex::FlexModel;
use paper_flight::{Ending, Environment};

use super::in_flight::Stepper;
use crate::throw_stage::settings::{Gauge, Paper, ReleaseAngles, Side, ThrowSettings, range, usually_off};

/// Metres per second between two speeds of the scan: a tenth of the
/// slider's labelled steps, and the steps of the review's sweep (R13), so
/// the scan tries every speed that sweep threw.
pub(super) const SCAN_STEP: f64 = 0.5;

/// The test throws of the scan at each speed: exact, and with the arm's
/// usual error to the right and to the left. The two sides are flown
/// apart because a plane that a player folded can differ between its
/// sides.
const ERRORS: [Option<Side>; 3] = [None, Some(Side::Right), Some(Side::Left)];

/// Seconds of flight after which a test throw that is still in the air
/// counts as one that held. Over R13's sweep of the gallery (every 0.5 m/s,
/// 10°, 30° and 45° up, exact and with the usual error to either side) the
/// latest fold-up came at 1.58 s and 99 in 100 within 0.63 s; with the
/// arm's largest error at 2.98 s. Most flights land within 2.5 s.
pub(super) const WATCH: f64 = 2.5;

/// Physics steps the scan runs in a frame without a flight: as many as a
/// frame of a skipped flight natively, where a step costs 20 to 85 µs (D77,
/// measured), so 8 to 34 ms. The browser computes a step about six times
/// slower. Like a series, the scan is worked out in frames, never on a
/// thread: a session then replays to the same states (D64).
pub const FOLD_SEARCH_STEPS_PER_FRAME: usize = if cfg!(target_arch = "wasm32") { 100 } else { 400 };

/// How many cases an airframe keeps its scan for: both papers at the
/// angles the player goes back and forth between.
pub(super) const KEPT_SCANS: usize = 32;

/// The paper and the release angles a mark "can fold up" is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FoldCase {
    pub(super) paper: Paper,
    pub(super) angles: ReleaseAngles,
}

/// A speed the scan throws at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The top of the slider. The load of the release grows with the
    /// square of the speed, and at 35 m/s it is ten times or more the load
    /// of a dive from a slow toss, so a plane that holds there holds at
    /// every speed (true over R13's sweep of the gallery).
    Top,
    /// The speed this many [`SCAN_STEP`]s above the bottom of the slider.
    Up(usize),
}

impl Step {
    /// Its speed, `None` beyond the top of the slider.
    fn speed(self) -> Option<f64> {
        match self {
            Step::Top => Some(*range::SPEED.end()),
            Step::Up(place) => {
                let speed = range::SPEED.start() + place as f64 * SCAN_STEP;
                (speed <= *range::SPEED.end() + 1e-9).then_some(speed)
            }
        }
    }

    /// The upward scan from `place`, if there is something to learn there:
    /// a speed of the slider below one known to fold the plane up.
    fn up_from(place: usize, folds_at: Option<f64>) -> Option<Step> {
        let step = Step::Up(place);
        step.speed().filter(|speed| folds_at.is_none_or(|folds| *speed < folds)).map(|_| step)
    }
}

/// What is known of the speeds that fold the plane up in one case.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scan {
    /// The slowest speed at which a throw of the case folded the plane up
    /// so far: a test throw of the scan, or one the player made.
    folds_at: Option<f64>,
    /// The speed the scan tries next. `None` once it is done: the top held,
    /// or a test throw folded the plane up, or it reached `folds_at`.
    next: Option<Step>,
}

impl Scan {
    const NEW: Scan = Scan { folds_at: None, next: Some(Step::Top) };

    /// The mark, once the scan is done: every test throw below it held.
    fn mark(self) -> Option<f64> {
        self.next.map_or(self.folds_at, |_| None)
    }

    /// The scan after a throw at `speed` folded the plane up.
    fn folded_at(self, speed: f64) -> Scan {
        let folds_at = Some(self.folds_at.map_or(speed, |at| at.min(speed)));
        let next = match (self.next, self.folds_at) {
            (Some(Step::Up(place)), _) => Step::up_from(place, folds_at),
            // The upward scan has not begun: at the top, or done because
            // the top held, which this throw contradicts.
            (Some(Step::Top), _) | (None, None) => Step::up_from(0, folds_at),
            // Every speed of the scan below the old mark held.
            (None, Some(_)) => None,
        };
        Scan { folds_at, next }
    }
}

/// A test throw of the scan in the air.
#[derive(Debug, Clone)]
struct Try {
    case: FoldCase,
    step: Step,
    /// Which of [`ERRORS`] it has.
    error: usize,
    /// `None` for a throw that cannot be flown, which counts as one that
    /// held: the player cannot make it either.
    flight: Option<Stepper>,
}

impl Try {
    fn new(case: FoldCase, step: Step, error: usize, flex: &Arc<FlexModel>, air: &Environment, gauge: Gauge) -> Try {
        let flight = step.speed().and_then(|speed| {
            let exact = ThrowSettings { speed, angles: case.angles };
            let thrown = ERRORS[error].map_or(exact, |side| usually_off(exact, gauge, side));
            let plane = paper_flight::Plane::Bendable(Arc::clone(flex));
            Stepper::new(plane, case.paper, thrown.params(), *air).ok()
        });
        Try { case, step, error, flight }
    }

    /// Flies at most `steps` steps. Returns the steps it ran, and once it is
    /// decided whether it folded the plane up.
    fn fly(&mut self, steps: usize) -> (usize, Option<bool>) {
        let Some(flight) = &mut self.flight else { return (1, Some(false)) };
        for ran in 1..=steps {
            match flight.step() {
                Some(Ending::FoldedUp(_)) => return (ran, Some(true)),
                Some(_) => return (ran, Some(false)),
                None if flight.simulation().time() >= WATCH => return (ran, Some(false)),
                None => {}
            }
        }
        (steps, None)
    }
}

/// What an airframe knows of the speeds that fold it up, by case, newest
/// last, and the test throw in the air.
#[derive(Debug, Clone, Default)]
pub(super) struct FoldSpeeds {
    scans: Vec<(FoldCase, Scan)>,
    trying: Option<Try>,
}

impl FoldSpeeds {
    fn scan(&self, case: FoldCase) -> Option<Scan> {
        self.scans.iter().find(|(known, _)| *known == case).map(|(_, scan)| *scan)
    }

    /// The mark "can fold up" of `case`: the slowest speed at which a
    /// throw of it folded the plane up, once the scan is done. `None` until
    /// then, and if no throw folds it up.
    pub(super) fn mark(&self, case: FoldCase) -> Option<f64> {
        self.scan(case).and_then(Scan::mark)
    }

    /// Whether the scan of `case` is done.
    #[cfg(test)]
    pub(super) fn scanned(&self, case: FoldCase) -> bool {
        self.scan(case).is_some_and(|scan| scan.next.is_none())
    }

    /// The place of `case` in the list, added if it is new.
    fn place(&mut self, case: FoldCase) -> usize {
        if let Some(place) = self.scans.iter().position(|(known, _)| *known == case) {
            return place;
        }
        if self.scans.len() == KEPT_SCANS {
            self.scans.remove(0);
        }
        self.scans.push((case, Scan::NEW));
        self.scans.len() - 1
    }

    /// One frame of the scan of `case`: at most `steps` physics steps.
    /// The test throw of another case is given up; its scan goes on from
    /// the speed it had reached when it is searched again. Returns whether
    /// the scan goes on, so the screen asks for the next frame.
    pub(super) fn search(
        &mut self,
        case: FoldCase,
        flex: &Arc<FlexModel>,
        air: &Environment,
        gauge: Gauge,
        steps: usize,
    ) -> bool {
        let place = self.place(case);
        let scan = &mut self.scans[place].1;
        let Some(next) = scan.next else { return false };
        let mut trying = match self.trying.take() {
            Some(trying) if trying.case == case && trying.step == next => trying,
            _ => Try::new(case, next, 0, flex, air, gauge),
        };
        let mut left = steps;
        loop {
            let (ran, folded) = trying.fly(left);
            left = left.saturating_sub(ran);
            let after = match folded {
                None => None,
                Some(true) => {
                    let speed = trying.step.speed().expect("a test throw flies at a speed of the slider");
                    *scan = scan.folded_at(speed);
                    Some(scan.next.map(|step| Try::new(case, step, 0, flex, air, gauge)))
                }
                Some(false) if trying.error + 1 < ERRORS.len() => {
                    Some(Some(Try::new(case, trying.step, trying.error + 1, flex, air, gauge)))
                }
                Some(false) => {
                    scan.next = match trying.step {
                        Step::Top => None,
                        Step::Up(place) => Step::up_from(place + 1, scan.folds_at),
                    };
                    Some(scan.next.map(|step| Try::new(case, step, 0, flex, air, gauge)))
                }
            };
            match after {
                // The test throw is still in the air: the budget is spent.
                None => {
                    self.trying = Some(trying);
                    return true;
                }
                Some(None) => return false,
                Some(Some(next)) if left == 0 => {
                    self.trying = Some(next);
                    return true;
                }
                Some(Some(next)) => trying = next,
            }
        }
    }

    /// A throw of `case` at `speed` folded the plane up: the mark goes down
    /// to it if it stood higher, and the scan goes on below it where it has
    /// not yet been (D77).
    pub(super) fn folded(&mut self, case: FoldCase, speed: f64) {
        let place = self.place(case);
        let scan = &mut self.scans[place].1;
        *scan = scan.folded_at(speed);
    }
}
