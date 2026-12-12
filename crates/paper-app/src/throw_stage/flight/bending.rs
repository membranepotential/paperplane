//! The bending model of a plane, worked out beside the frames (D73): on a
//! thread of its own natively, in a frame of its own in the browser. Every
//! throw needs it (D68), so [`Bendable`] starts it as soon as the plane is
//! stiffened, and every copy of an airframe shares one [`Job`]. The screen
//! takes the model at a moment its frames set, [`READY_AFTER`], never when
//! the thread happens to finish: a session then replays exactly (D64, D77).

use std::sync::{Arc, Mutex, PoisonError};

use paper_flight::flex::{FlexError, FlexModel, Layers, Shape};
use paper_flight::structure::Structure;
use paper_fold::PlaneGeometry;

/// Whether the work on a bending model runs beside the frames: natively on
/// a thread of its own. The browser build has no second thread, so there
/// the work runs in the frame that takes it ([`Job::take`]).
pub const RUNS_BESIDE: bool = cfg!(not(target_arch = "wasm32"));

/// Seconds of the throw screen's frames after which the first frame takes
/// the bending model (D73, D77), and nothing takes it before: a throw made
/// earlier waits in the hand until then, and the screen says so. The time
/// is counted in the frames' own seconds, never on the clock, and the
/// moment does not depend on the thread, so a session replays exactly
/// (D64). Natively the work takes 0.1 to 0.7 s for most planes of the
/// gallery and up to 1.5 s for the Nakamura lock on a loaded machine
/// (`the_bending_of_the_gallery_planes_is_printed` in `tests.rs`). One
/// second covers the most of them with room; a work still running then
/// makes that one frame wait for the rest, at most about half a second, with
/// "One moment" already on the screen. In the browser the work runs in the
/// frame after the one that says "One moment".
pub(crate) const READY_AFTER: f64 = if RUNS_BESIDE { 1.0 } else { 0.0 };

/// How far the bending of a plane is worked out (D73). Every throw needs it
/// (D68), so it is started as soon as the plane is stiffened.
#[derive(Debug, Clone)]
pub(super) enum Bendable {
    /// Not started yet.
    Unasked,
    /// Being worked out by `job`, for `waited` seconds of the screen's
    /// frames so far (see [`READY_AFTER`]).
    Preparing { job: Job, waited: f64 },
    /// Worked out. `Err` for a plane that cannot bend: it flies stiff.
    Known(Result<Arc<FlexModel>, Unbendable>),
}

/// Why a plane has no bending model. It then flies as a rigid plane with
/// either paper, and never folds up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unbendable {
    /// Its stiffness cannot be worked out, and its bending needs it.
    NoStiffness,
    /// Its paper has no bending model (`FlexModel::new` refused it).
    Model(FlexError),
}

/// How far the bending of a plane is, as the throw panel says it (D73).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// Not worked out yet: being worked out, or about to be.
    Waiting,
    Ready,
    /// The plane cannot bend, so it flies rigid and never folds up.
    Cannot(Unbendable),
}

/// The work of `FlexModel::new` for one plane. Every copy of the plane's
/// airframe shares it: the one the screen took it from and the one kept for
/// the next visit.
#[derive(Clone)]
pub(super) struct Job(Arc<Mutex<Work>>);

pub(super) enum Work {
    /// To be done in the frame that takes it. Only the browser queues work.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Queued {
        plane: Arc<PlaneGeometry>,
        structure: Arc<Structure>,
    },
    /// Running on a thread of its own. `None` once joined, for the moment
    /// [`Job::poll`] holds the result.
    #[cfg(not(target_arch = "wasm32"))]
    Running(Option<Worker>),
    /// Held on a thread that begins only when a frame waits for it (see
    /// [`Job::held`]): a model that is late for certain.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    Held {
        gate: std::sync::mpsc::Sender<()>,
        worker: Option<Worker>,
    },
    Done(Result<Arc<FlexModel>, FlexError>),
}

/// The thread that works a bending model out.
#[cfg(not(target_arch = "wasm32"))]
type Worker = std::thread::JoinHandle<Result<FlexModel, FlexError>>;

/// Whether the frame that took a bending model found its work finished or
/// had to wait for it (D77). Only tests ask: the frame takes the model the
/// same way in both cases.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// The work was done: the frame took its result at once.
    Finished,
    /// The work still ran, or in the browser had not begun: the frame
    /// waited for it.
    Waited,
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f.write_str(match &*work {
            Work::Queued { .. } => "Job::Queued",
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(_) => "Job::Running",
            #[cfg(all(test, not(target_arch = "wasm32")))]
            Work::Held { .. } => "Job::Held",
            Work::Done(Ok(_)) => "Job::Done(Ok)",
            Work::Done(Err(_)) => "Job::Done(Err)",
        })
    }
}

/// The bending model of `plane` with loose layers, the pick of
/// `docs/flight/flexible-plane.md` ("Open decisions").
pub(super) fn bending_model(plane: &PlaneGeometry, structure: Structure) -> Result<FlexModel, FlexError> {
    FlexModel::new(plane, structure, Layers::Loose)
}

impl Job {
    /// Starts the work on the bending model of `plane`: natively on a
    /// thread of its own, in the browser not before it is taken.
    pub(super) fn start(plane: &Arc<PlaneGeometry>, structure: Arc<Structure>) -> Job {
        #[cfg(not(target_arch = "wasm32"))]
        let work = {
            let (plane, structure) = (Arc::clone(plane), Structure::clone(&structure));
            Work::Running(Some(std::thread::spawn(move || bending_model(&plane, structure))))
        };
        #[cfg(target_arch = "wasm32")]
        let work = Work::Queued { plane: Arc::clone(plane), structure };
        Job(Arc::new(Mutex::new(work)))
    }

    /// The model: natively it waits for the thread if that still runs; in
    /// the browser, which has no thread, it works the model out now. A
    /// panic of the work is the program's own and goes on here.
    pub(super) fn take(&self) -> Result<Arc<FlexModel>, FlexError> {
        let mut work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let result = match &mut *work {
            Work::Done(result) => return result.clone(),
            Work::Queued { plane, structure } => bending_model(plane, Structure::clone(structure)),
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(worker) => join(worker),
            #[cfg(all(test, not(target_arch = "wasm32")))]
            Work::Held { gate, worker } => {
                // The frame waits from here on, so the work may begin. The
                // thread is gone only if it panicked, which its join reports.
                let _ = gate.send(());
                join(worker)
            }
        }
        .map(Arc::new);
        *work = Work::Done(result.clone());
        result
    }

    /// Whether [`Job::take`] would find the work finished now, or wait.
    #[cfg(test)]
    pub(super) fn arrival(&self) -> Arrival {
        match &*self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            Work::Done(_) => Arrival::Finished,
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(Some(worker)) if worker.is_finished() => Arrival::Finished,
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(_) => Arrival::Waited,
            #[cfg(not(target_arch = "wasm32"))]
            Work::Held { .. } => Arrival::Waited,
            Work::Queued { .. } => Arrival::Waited,
        }
    }

    /// Starts the work on the bending model of `plane` on a thread that
    /// begins only when [`Job::take`] waits for it: a model that is late
    /// whatever the load of the machine, with no clock involved.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn held(plane: &Arc<PlaneGeometry>, structure: Arc<Structure>) -> Job {
        let (gate, opened) = std::sync::mpsc::channel::<()>();
        let (plane, structure) = (Arc::clone(plane), Structure::clone(&structure));
        let worker = std::thread::spawn(move || {
            // A gate dropped unopened lets the work go on too.
            let _ = opened.recv();
            bending_model(&plane, structure)
        });
        Job(Arc::new(Mutex::new(Work::Held { gate, worker: Some(worker) })))
    }
}

/// Waits for `worker` and gives its result. A panic of the work is the
/// program's own and goes on here.
#[cfg(not(target_arch = "wasm32"))]
fn join(worker: &mut Option<Worker>) -> Result<FlexModel, FlexError> {
    match worker.take().map(std::thread::JoinHandle::join) {
        Some(Ok(result)) => result,
        Some(Err(panic)) => std::panic::resume_unwind(panic),
        None => unreachable!("a job is joined only in `Job::take`, and then holds its result"),
    }
}

/// The largest turn of a part of `flex`'s plane against the paper across
/// its fold line in `shape`, radians: what D49 compares with its limit.
pub(super) fn largest_turn(flex: &FlexModel, shape: &Shape) -> f64 {
    flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max)
}
