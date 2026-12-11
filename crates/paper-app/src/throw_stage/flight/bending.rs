//! The bending model of a plane, worked out beside the frames (D73): on a
//! thread of its own natively, in a frame of its own in the browser. Every
//! throw needs it (D68), so [`Bendable`] starts it as soon as the plane is
//! stiffened, and every copy of an airframe shares one [`Job`]. No frame
//! waits for the thread (D77): a frame asks whether the work is done
//! ([`Job::poll`]) and goes on without the model if it is not.

use std::sync::{Arc, Mutex, PoisonError};

use paper_flight::flex::{FlexError, FlexModel, Layers, Shape};
use paper_flight::structure::Structure;
use paper_fold::PlaneGeometry;

/// Whether the work on a bending model runs beside the frames: natively on
/// a thread of its own. The browser build has no second thread, so there
/// the work runs in the frame that first asks for it ([`Job::poll`]).
pub const RUNS_BESIDE: bool = cfg!(not(target_arch = "wasm32"));

/// Seconds of frames after which the screen asks whether the bending model
/// is done (D73), and from then on in every frame until it is. Natively the
/// work takes 0.1 to 0.7 s for the planes of the gallery on a loaded
/// machine (`the_bending_of_the_gallery_planes_is_printed` in `tests.rs`),
/// so it is mostly done by then. The time is counted in the frames' own
/// seconds, never on the clock: a session replays to the same states (D64)
/// if the model is done by then, as it nearly always is. A model that comes
/// later arrives in whichever frame finds it done (D77). In the browser the
/// work runs in the frame after the one that says "One moment".
///
/// A throw asks at once; if the model is not there, the throw waits for it
/// in the hand, and the screen says so (D77).
pub(super) const READY_AFTER: f64 = if RUNS_BESIDE { 0.75 } else { 0.0 };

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
    Running(Option<std::thread::JoinHandle<Result<FlexModel, FlexError>>>),
    Done(Result<Arc<FlexModel>, FlexError>),
}

impl std::fmt::Debug for Job {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        f.write_str(match &*work {
            Work::Queued { .. } => "Job::Queued",
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(_) => "Job::Running",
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

    /// The model if the work is done, without waiting for it (D77):
    /// natively once its thread has finished, `None` before. The browser
    /// has no thread, so there the work is done now, in this frame. A panic
    /// of the work is the program's own and goes on here.
    pub(super) fn poll(&self) -> Option<Result<Arc<FlexModel>, FlexError>> {
        self.finish(false)
    }

    /// The model, waiting for its thread if it runs. Only tests wait: a
    /// frame never does (D77).
    #[cfg(test)]
    pub(super) fn wait(&self) -> Result<Arc<FlexModel>, FlexError> {
        self.finish(true).expect("a job that may wait ends with its result")
    }

    #[cfg_attr(target_arch = "wasm32", expect(unused_variables, reason = "the browser has no thread to wait for"))]
    fn finish(&self, may_wait: bool) -> Option<Result<Arc<FlexModel>, FlexError>> {
        let mut work = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let result = match &mut *work {
            Work::Done(result) => return Some(result.clone()),
            Work::Queued { plane, structure } => bending_model(plane, Structure::clone(structure)),
            #[cfg(not(target_arch = "wasm32"))]
            Work::Running(handle) => {
                let done = handle.as_ref().is_some_and(std::thread::JoinHandle::is_finished);
                if !(done || may_wait) {
                    return None;
                }
                match handle.take().map(std::thread::JoinHandle::join) {
                    Some(Ok(result)) => result,
                    Some(Err(panic)) => std::panic::resume_unwind(panic),
                    None => unreachable!("a job is joined only here, and then holds its result"),
                }
            }
        }
        .map(Arc::new);
        *work = Work::Done(result.clone());
        Some(result)
    }

    /// Starts the work on the bending model of `plane` on a thread that
    /// does not begin before the test opens the returned [`Gate`]: a model
    /// that arrives as late as the test wants.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn held(plane: &Arc<PlaneGeometry>, structure: Arc<Structure>) -> (Job, Gate) {
        let (open, opened) = std::sync::mpsc::channel::<()>();
        let (plane, structure) = (Arc::clone(plane), Structure::clone(&structure));
        let handle = std::thread::spawn(move || {
            // A gate dropped unopened lets the work go on too.
            let _ = opened.recv();
            bending_model(&plane, structure)
        });
        (Job(Arc::new(Mutex::new(Work::Running(Some(handle))))), Gate(open))
    }
}

/// What holds back the work of [`Job::held`] until a test opens it.
#[cfg(all(test, not(target_arch = "wasm32")))]
#[derive(Debug)]
pub struct Gate(std::sync::mpsc::Sender<()>);

#[cfg(all(test, not(target_arch = "wasm32")))]
impl Gate {
    /// Lets the work begin.
    pub fn open(self) {
        // The thread is gone only if it panicked, which its join reports.
        let _ = self.0.send(());
    }
}

/// The largest turn of a part of `flex`'s plane against the paper across
/// its fold line in `shape`, radians: what D49 compares with its limit.
pub(super) fn largest_turn(flex: &FlexModel, shape: &Shape) -> f64 {
    flex.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max)
}
