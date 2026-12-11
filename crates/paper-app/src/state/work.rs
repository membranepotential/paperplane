//! The plane in work kept in the store (D52): taking the platform's store
//! at the start, opening the plane in work as it was kept, and writing it
//! after frames and before the program closes.

use super::shelf::{SavedAs, saved_plane};
use super::{App, Stage, Step};
use crate::plane::{Plane, Start};
use crate::storage::format::PlaneName;
use crate::storage::keeping::{Decision, Keeper};
use crate::storage::{Library, ReadError, Restored, Started, StoreError, Work};

/// Whether a start restores the plane in work and keeps it from then on
/// (D52). A start that names a plane (`--plane`, `--program`, `--step`)
/// does neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeepWork {
    Restore,
    Never,
}

/// What went wrong when the program took the platform's store.
#[derive(Debug, Clone, PartialEq)]
pub enum StartProblem {
    /// The shelf could not be read.
    Shelf(StoreError),
    /// The record of the plane in work could not be read. It stays as it
    /// is, and the plane in work is not kept.
    Work(StoreError),
    /// The record does not read; it was set aside.
    SetAside(ReadError),
}

/// What keeping the plane in work did in a frame (D52).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Kept {
    /// A frame is due after these seconds, to write a change then.
    pub wake_after: Option<f64>,
    /// A write failed in a way the player has not been told of yet.
    pub failure: Option<StoreError>,
}

impl App {
    /// Takes the platform's library and reads its shelf. With
    /// [`KeepWork::Restore`] it also opens the plane in work as the store
    /// keeps it, on the screen that was open, and keeps it from then on;
    /// keeping starts only once the record was read, or set aside because
    /// it does not read (D52). Returns what went wrong, the first problem
    /// first.
    pub fn open_store(&mut self, mut library: Library, keep: KeepWork) -> Vec<StartProblem> {
        let mut problems = Vec::new();
        if let Err(error) = library.reload() {
            problems.push(StartProblem::Shelf(error));
        }
        self.library = library;
        self.saved_as = None;
        self.keeper = None;
        if keep == KeepWork::Never {
            return problems;
        }
        match self.library.read_work() {
            Ok(Restored::Nothing) => self.keeper = Some(Keeper::default()),
            Ok(Restored::Work(work)) => self.restore(*work),
            Ok(Restored::SetAside(why)) => {
                problems.push(StartProblem::SetAside(why));
                self.keeper = Some(Keeper::default());
            }
            Err(error) => problems.push(StartProblem::Work(error)),
        }
        problems
    }

    /// The record of the plane in work, as it is now.
    pub fn work(&self) -> Work {
        let started = match (&self.saved_as, self.plane.source().start) {
            (Some(saved), _) => Started::Saved { id: saved.id, name: self.saved_name(saved) },
            (None, Start::Gallery(origin)) => Started::Gallery(*origin),
            (None, Start::File { name } | Start::Unreadable { name, .. }) => Started::File(name.clone()),
        };
        Work { started, program: self.plane.program().clone(), screen: self.step(), shown: self.fold.progress }
    }

    /// Opens the plane in work as `work` keeps it, on the screen that was
    /// open, and keeps it from now on. Throw opens only for a plane that
    /// flies; Shape otherwise. Only [`App::open_store`] calls it, after the
    /// record was read.
    fn restore(&mut self, work: Work) {
        self.saved_as = None;
        self.plane = match &work.started {
            Started::Gallery(origin) => {
                let mut plane = Plane::new(*origin);
                plane.set_program(work.program.clone());
                plane
            }
            Started::Saved { id, name } => {
                // Whether the plane has unsaved changes follows from the
                // stored plane, which a shelf that could not be listed
                // lacks. If the store does not hand it out either, the
                // plane counts as changed, which loses nothing.
                let _ = self.library.refresh(*id);
                // The shelf's name if it has the plane; the record's if it
                // was deleted.
                let saved = SavedAs { id: *id, name: name.clone() };
                let shown = self.saved_name(&saved);
                self.saved_as = Some(saved);
                saved_plane(&shown, &work.program)
            }
            Started::File(name) => {
                let name = PlaneName::new(name).unwrap_or_else(|_| PlaneName::untitled());
                saved_plane(&name, &work.program)
            }
        };
        self.fold.plane_replaced();
        self.fold.progress = work.shown;
        self.stage = Stage::Gallery;
        if let Some(step) = work.screen
            && self.go_to(step).is_err()
        {
            let _ = self.go_to(Step::Shape);
        }
        self.keeper = Some(Keeper::started_from(work));
    }

    /// Keeps the plane in work after a frame `passed` seconds after the
    /// last one (D52): writes it if it changed and the last write is long
    /// enough ago. Nothing while the plane in work is not kept.
    pub fn keep(&mut self, passed: f64) -> Kept {
        if self.keeper.is_none() {
            return Kept::default();
        }
        let work = self.work();
        let Some(keeper) = self.keeper.as_mut() else { return Kept::default() };
        let failure = match keeper.after_frame(passed, &work) {
            Decision::Write => keeper.wrote(&work, self.library.keep(&work)),
            Decision::Nothing | Decision::Wait(_) => None,
        };
        // A write that failed is due again, whether or not the player was
        // told of the failure.
        Kept { wake_after: keeper.wake_after(&work), failure }
    }

    /// Whether the plane in work is kept by itself (D52), so that the next
    /// start opens it: not after a start that named a plane, nor when the
    /// record could not be read.
    pub fn keeps_work(&self) -> bool {
        self.keeper.is_some()
    }

    /// Writes the plane in work at once if it changed and is kept: before
    /// the program closes and when the page hides (D52).
    pub fn keep_now(&mut self) -> Option<StoreError> {
        let work = self.work();
        if !self.keeper.as_ref()?.changed(&work) {
            return None;
        }
        let outcome = self.library.keep(&work);
        self.keeper.as_mut()?.wrote(&work, outcome)
    }

    /// Why the plane in work is not kept after a write that failed. `None`
    /// where it is kept, and where Paperplane does not keep it by itself.
    pub fn unkept(&self) -> Option<StoreError> {
        self.keeper.as_ref()?.failure(&self.work()).cloned()
    }
}
