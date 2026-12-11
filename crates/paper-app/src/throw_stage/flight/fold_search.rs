//! The mark "can fold up" of the speed slider and the charge gauge (D77):
//! the slowest speed of the slider at which a throw at the angles that are
//! set can fold the plane up. A scan finds it ([`FoldSpeeds::search`]):
//! test throws exact and with the arm's usual error to either side
//! ([`settings::usually_off`](crate::throw_stage::settings::usually_off)),
//! flown through `Stepper::new` as a real throw flies, a few steps per
//! frame. First at the top of the slider: if none folds the plane up there,
//! none slower does, and the scan ends without a mark. Otherwise from the
//! bottom of the slider up, every [`COARSE`] steps of [`SCAN_STEP`], to the
//! first speed at which one does, and then every [`SCAN_STEP`] between that
//! speed and the last one that held. A throw of the player's that folds up
//! lowers the mark too ([`FoldSpeeds::folded`]).

use std::sync::Arc;

use paper_flight::flex::FlexModel;
use paper_flight::{Ending, Environment, Handling};

use super::in_flight::Stepper;
use crate::throw_stage::settings::{Gauge, Paper, ReleaseAngles, Side, ThrowSettings, range, usually_off};

/// Metres per second between two speeds of the scan: a tenth of the
/// slider's labelled steps, and the steps of the review's sweep (R13).
pub(crate) const SCAN_STEP: f64 = 0.5;

/// How many [`SCAN_STEP`]s the scan goes up at a time before it has found a
/// speed that folds the plane up: 1 m/s. That halves the test throws. The
/// narrowest range of speeds that folds a plane of the gallery up is 1 m/s
/// wide (The Basic with bending paper, 5.0 to 5.5 m/s 45° up), so a step
/// of 1 m/s still meets it; 2 m/s steps passed over it (D77).
const COARSE: usize = 2;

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

/// Physics steps the scan runs in a frame without a flight, so that its
/// share of a frame is about 4 ms natively (D77): a step of a test throw
/// costs 25 to 47 µs on a quiet machine, so 100 steps cost 2.5 to 4.7 ms.
/// The browser computes a step about six times slower, but fewer steps
/// there stretch the scan past what a slow device can wait: with 25, the
/// three test throws of a plane that holds took 600 frames, over 80 s in
/// software rendering. With 100 and the top of the slider at 25 m/s, a
/// plane that holds there takes up to 153 frames, three test throws of the
/// full [`WATCH`] (measured natively on 2026-12-11: the Classic dart 153
/// at 10°, 30° and 45° up with both papers, the Nakamura lock 139 to 153);
/// at the old top of 35 m/s many of them ended sooner. In software
/// rendering that is 150 to 153 frames and up to 92 s on a loaded machine,
/// which the browser tests' wait for rest allows for
/// (`web-tests/playwright.config.ts`). A frame that starts a test throw does only that
/// (`Stepper::new`, 1 to 6 ms natively). Like a series, the scan is worked
/// out in frames, never on a thread: a session then replays to the same
/// states (D64).
pub const FOLD_SEARCH_STEPS_PER_FRAME: usize = 100;

/// The most test throws one scan can make: three at the top and three at
/// each speed of the slider, for each speed is tried at most once.
const MOST_TEST_THROWS: usize = ERRORS.len() * (1 + SCAN_PLACES);

/// The speeds of the slider the scan can try, [`SCAN_STEP`] apart: 47
/// from 2 to 25 m/s.
pub(crate) const SCAN_PLACES: usize = ((*range::SPEED.end() - *range::SPEED.start()) / SCAN_STEP) as usize + 1;

/// The most frames one test throw takes: the frame that starts it, and its
/// steps up to [`WATCH`].
const MOST_FRAMES_PER_TEST_THROW: usize = 1 + WATCH_STEPS.div_ceil(FOLD_SEARCH_STEPS_PER_FRAME) + 1;

/// The physics steps of [`WATCH`] seconds.
const WATCH_STEPS: usize = (WATCH / paper_flight::PHYSICS_DT) as usize;

/// The most frames one scan for a mark can take (D77): a scan that goes on
/// longer never ends. The random player's check that the screen comes to
/// rest allows a running scan this many frames.
pub const MOST_SCAN_FRAMES: usize = MOST_TEST_THROWS * MOST_FRAMES_PER_TEST_THROW;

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
    /// every speed (true over R13's sweep of the gallery). Since the top is
    /// 25 m/s ([`FASTEST`](crate::throw_stage::settings::FASTEST)) the load there is half
    /// that, five times or more; every mark of the gallery stayed where it
    /// was (checked at 10°, 30° and 45° up with both papers, 2026-12-11).
    Top,
    /// The speed `place` [`SCAN_STEP`]s above the bottom of the slider, in
    /// a scan that goes up `stride` of them at a time.
    Up { place: usize, stride: usize },
}

impl Step {
    /// Its speed, `None` beyond the top of the slider.
    fn speed(self) -> Option<f64> {
        match self {
            Step::Top => Some(*range::SPEED.end()),
            Step::Up { place, .. } => {
                let speed = range::SPEED.start() + place as f64 * SCAN_STEP;
                (speed <= *range::SPEED.end() + 1e-9).then_some(speed)
            }
        }
    }

    /// The step, if there is something to learn there: a speed of the
    /// slider below one known to fold the plane up.
    fn below(self, folds_at: Option<f64>) -> Option<Step> {
        self.speed().filter(|speed| folds_at.is_none_or(|folds| *speed < folds)).map(|_| self)
    }

    /// The step after the speed at `place` held, in a scan going up `stride`
    /// places at a time: the next one, or if that is not below `folds_at`,
    /// the speeds between one by one.
    fn after_held(place: usize, stride: usize, folds_at: Option<f64>) -> Option<Step> {
        Step::Up { place: place + stride, stride }
            .below(folds_at)
            .or_else(|| Step::Up { place: place + 1, stride: 1 }.below(folds_at))
    }

    /// The start of the upward scan: coarse from the bottom of the slider.
    fn first(folds_at: Option<f64>) -> Option<Step> {
        Step::Up { place: 0, stride: COARSE }.below(folds_at)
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

    /// The scan after a throw at `speed` folded the plane up: a test throw
    /// of step `at`, or one of the player's (`None`).
    fn folded_at(self, speed: f64, at: Option<Step>) -> Scan {
        let folds_at = Some(self.folds_at.map_or(speed, |known| known.min(speed)));
        let next = match (at.or(self.next), self.folds_at) {
            // A throw of the player's above the speed the scan tries next.
            (Some(next), _) if at.is_none() && next.below(folds_at).is_some() => Some(next),
            // Between the last speed that held and this one, one by one.
            (Some(Step::Up { place, stride }), _) if place >= stride => {
                Step::Up { place: place - stride + 1, stride: 1 }.below(folds_at)
            }
            (Some(Step::Up { .. }), _) => Step::Up { place: 0, stride: 1 }.below(folds_at),
            // The upward scan has not begun: at the top, or done because
            // the top held, which this throw contradicts.
            (Some(Step::Top), _) | (None, None) => Step::first(folds_at),
            // The scan below the old mark is done.
            (None, Some(_)) => None,
        };
        Scan { folds_at, next }
    }
}

/// A test throw of the scan.
#[derive(Debug, Clone)]
struct Try {
    case: FoldCase,
    step: Step,
    /// Which of [`ERRORS`] it has.
    error: usize,
    flight: TestFlight,
}

/// How far a test throw is.
#[derive(Debug, Clone)]
enum TestFlight {
    /// To be started: [`Stepper::new`] takes up to 6 ms natively, so a
    /// frame that starts a test throw does nothing else.
    Unstarted,
    InTheAir(Box<Stepper>),
    /// A throw that cannot be flown counts as one that held: the player
    /// cannot make it either.
    Unflyable,
}

impl Try {
    fn new(case: FoldCase, step: Step, error: usize) -> Try {
        Try { case, step, error, flight: TestFlight::Unstarted }
    }

    /// Starts the throw if it is not, and ends there; or flies at most
    /// `steps` steps. Returns the steps it ran, and once it is decided
    /// whether it folded the plane up.
    fn fly(
        &mut self,
        steps: usize,
        flex: &Arc<FlexModel>,
        air: &Environment,
        handling: &Handling,
    ) -> (usize, Option<bool>) {
        let flight = match &mut self.flight {
            TestFlight::Unstarted => {
                // The plane's handling sets the arm's usual error. Its
                // speeds take some milliseconds to work out, so only here.
                let gauge = Gauge::for_plane(handling.throw_speeds().as_ref());
                let started = self.step.speed().and_then(|speed| {
                    let exact = ThrowSettings { speed, angles: self.case.angles };
                    let thrown = ERRORS[self.error].map_or(exact, |side| usually_off(exact, gauge, side));
                    let plane = paper_flight::Plane::Bendable(Arc::clone(flex));
                    Stepper::new(plane, self.case.paper, thrown.params(), *air).ok()
                });
                self.flight = started.map_or(TestFlight::Unflyable, |flight| TestFlight::InTheAir(Box::new(flight)));
                return (steps, None);
            }
            TestFlight::Unflyable => return (1, Some(false)),
            TestFlight::InTheAir(flight) => flight,
        };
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

    /// Whether a scan is under way: a test throw is to be made or in the
    /// air. A scan left for other angles counts until it is searched again.
    pub(super) fn scans(&self) -> bool {
        self.trying.is_some()
    }

    /// Whether the scan of `case` is done.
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
        handling: &Handling,
        steps: usize,
    ) -> bool {
        let place = self.place(case);
        let scan = &mut self.scans[place].1;
        let Some(next) = scan.next else { return false };
        let mut trying = match self.trying.take() {
            Some(trying) if trying.case == case && trying.step == next => trying,
            _ => Try::new(case, next, 0),
        };
        let mut left = steps;
        loop {
            let (ran, folded) = trying.fly(left, flex, air, handling);
            left = left.saturating_sub(ran);
            let after = match folded {
                None => None,
                Some(true) => {
                    let speed = trying.step.speed().expect("a test throw flies at a speed of the slider");
                    *scan = scan.folded_at(speed, Some(trying.step));
                    Some(scan.next.map(|step| Try::new(case, step, 0)))
                }
                Some(false) if trying.error + 1 < ERRORS.len() => {
                    Some(Some(Try::new(case, trying.step, trying.error + 1)))
                }
                Some(false) => {
                    scan.next = match trying.step {
                        Step::Top => None,
                        Step::Up { place, stride } => Step::after_held(place, stride, scan.folds_at),
                    };
                    Some(scan.next.map(|step| Try::new(case, step, 0)))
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
        *scan = scan.folded_at(speed, None);
    }
}
