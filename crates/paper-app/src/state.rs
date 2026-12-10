//! The application state (architecture, "Application state"): the plane,
//! which screen is open, and what each screen keeps between visits.
//!
//! What moving between screens does to their state:
//!
//! - The plane and each screen's own state (`GalleryState`, `FoldState`,
//!   `ThrowState`) live outside the stage, so going from step to step and
//!   into the gallery and back loses nothing.
//! - Choosing the step that is already open does nothing.
//! - Fold and Shape are one screen with one `FoldState`.
//! - Entering Throw builds a new `ThrowStage` with `ThrowStage::enter`;
//!   leaving Throw drops it, so a flight in progress ends there.
//! - Opening another plane from the gallery replaces the fold program,
//!   tells the fold screen with `FoldState::plane_replaced`, and opens the
//!   Fold step.
//! - The question before the gallery replaces a plane the player changed is
//!   part of the gallery's stage: leaving the gallery ends it.
//!
//! The app also holds the shelf "My planes" (`library`), which saved plane
//! the plane in work is, and when the plane in work was last written
//! (docs/interface/saving.md, D51 and D52). Whether the plane has unsaved
//! changes is derived from the stored program, never kept as a flag.

use paper_fold::{FoldProgram, Preset};

use crate::fold_stage::FoldState;
use crate::gallery::{GalleryState, Item};
use crate::plane::{Changes, FlightReady, Origin, Plane, Start};
use crate::screen::OpenPlane;
use crate::storage::format::{PlaneFile, PlaneName};
use crate::storage::keeping::{Decision, Keeper};
use crate::storage::{
    FetchError, Library, OpenError, Outgoing, PlaneId, ReadError, Restored, SaveError, Saved, Started, StoreError, Work,
};
use crate::throw_stage::{ThrowStage, ThrowState};
use crate::ui::registry::TestId;
use crate::ui::text;

/// The three steps of D18, in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Fold,
    Shape,
    Throw,
}

impl Step {
    pub const ALL: [Step; 3] = [Step::Fold, Step::Shape, Step::Throw];

    pub fn test_id(self) -> TestId {
        TestId::new(match self {
            Step::Fold => "step-fold",
            Step::Shape => "step-shape",
            Step::Throw => "step-throw",
        })
    }

    /// The name tests and the command line use.
    pub fn name(self) -> &'static str {
        match self {
            Step::Fold => "fold",
            Step::Shape => "shape",
            Step::Throw => "throw",
        }
    }

    pub fn from_name(name: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.name() == name)
    }
}

/// How the fold stage shows the plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldView {
    /// The flat packet on the floor: the Fold step.
    Flat,
    /// The folds opened into a plane: the Shape step.
    Shaped,
}

#[derive(Debug, Clone)]
pub enum Stage {
    /// The plane gallery: the start screen, before the three steps.
    /// `replacing` is the plane the player chose while the plane in work
    /// has changes of their own: the shell asks before it replaces that.
    /// The question is asked on the gallery and lives in its stage, so no
    /// other screen can be left with it.
    Gallery {
        replacing: Option<Replacement>,
    },
    Fold(FoldView),
    Throw(ThrowStage),
    /// A screen that exists only in this crate's tests, to prove the
    /// contract of `screen`. Boxed: it records far more than a screen keeps.
    #[cfg(test)]
    Probe(Box<crate::probe::Probe>),
}

impl Stage {
    /// The step that is open. `None` in the gallery.
    pub fn step(&self) -> Option<Step> {
        match self {
            Stage::Gallery { .. } => None,
            Stage::Fold(FoldView::Flat) => Some(Step::Fold),
            Stage::Fold(FoldView::Shaped) => Some(Step::Shape),
            Stage::Throw(_) => Some(Step::Throw),
            #[cfg(test)]
            Stage::Probe(_) => None,
        }
    }
}

/// A plane the player chose in the gallery while the plane in work has
/// unsaved changes: the shell asks before it replaces that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replacement {
    /// A plane of the gallery.
    Gallery(OpenPlane),
    /// A saved plane, to open in the step `to`: Fold or Throw.
    Saved { id: PlaneId, to: Step },
}

/// The open screen's share of the state. The fold screen may change the
/// plane; the throw screen sees it only inside its stage; the gallery sees
/// which entry is open.
#[derive(Debug)]
pub enum ScreenMut<'a> {
    Gallery {
        state: &'a mut GalleryState,
        /// The saved planes, in the order of the shelf.
        shelf: &'a [Saved],
        /// The plane the plane in work still is, if any: a gallery entry
        /// nobody changed, or a saved plane without unsaved changes.
        current: Option<Item>,
    },
    Fold {
        view: FoldView,
        state: &'a mut FoldState,
        plane: &'a mut Plane,
    },
    Throw {
        stage: &'a mut ThrowStage,
        state: &'a mut ThrowState,
    },
    #[cfg(test)]
    Probe(&'a mut crate::probe::Probe),
}

/// Everything the program keeps.
#[derive(Debug)]
pub struct App {
    pub plane: Plane,
    pub gallery: GalleryState,
    pub fold: FoldState,
    pub throw: ThrowState,
    stage: Stage,
    /// The shelf "My planes" and the store behind it. In memory until the
    /// shell gives the platform's store with [`App::open_store`].
    library: Library,
    /// The saved plane the plane in work is, if any (D51). It stays when
    /// that plane is deleted: "Save" then puts it back.
    saved_as: Option<SavedAs>,
    /// When the plane in work was last written (D52). `None` while it is
    /// never written: until [`App::open_store`] has read the store's record,
    /// after a start that named a plane, and when the record could not be
    /// read, so that nothing overwrites it.
    keeper: Option<Keeper>,
}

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

/// The saved plane the plane in work is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SavedAs {
    id: PlaneId,
    /// Its name as this program last saw it on the shelf: the name the top
    /// bar shows and "Save" puts back once the shelf no longer has it.
    name: PlaneName,
}

/// Where the plane in work belongs, which decides what "Save" may do with
/// it (D51, "What Save does").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Belongs {
    /// A saved plane.
    Shelf(PlaneId),
    /// A preset of the gallery, which is never overwritten.
    Preset(Preset),
    /// The player's own: a blank sheet, or a fold program file.
    Own,
}

/// How a button of the plane's menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Hidden,
    /// Shown, and off: there is nothing to do.
    Off,
    On,
}

/// What the menu offers for the plane in work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveOffer {
    /// "Save".
    pub save: Offer,
    /// "Save as a copy".
    pub copy: Offer,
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
    /// The program as it starts: the gallery, with the Classic dart as the
    /// plane until the player chooses one.
    pub fn start() -> Self {
        App { stage: Stage::Gallery { replacing: None }, ..App::new(Origin::Preset(paper_fold::Preset::ClassicDart)) }
    }

    /// The Fold step with the plane of `origin`.
    pub fn new(origin: Origin) -> Self {
        App::with_plane(Plane::new(origin))
    }

    /// The Fold step with `plane`, such as one read from a file.
    pub fn with_plane(plane: Plane) -> Self {
        App {
            plane,
            gallery: GalleryState::default(),
            fold: FoldState::default(),
            throw: ThrowState::default(),
            stage: Stage::Fold(FoldView::Flat),
            library: Library::in_memory(),
            saved_as: None,
            keeper: None,
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The step that is open. `None` in the gallery.
    pub fn step(&self) -> Option<Step> {
        self.stage.step()
    }

    /// Opens `step`; the open step stays as it is. Throw needs a plane that
    /// folds and shapes; without one nothing changes and the error comes
    /// back.
    pub fn go_to(&mut self, step: Step) -> Result<(), paper_fold::BuildError> {
        if self.step() == Some(step) {
            return Ok(());
        }
        self.stage = match step {
            Step::Fold => Stage::Fold(FoldView::Flat),
            Step::Shape => Stage::Fold(FoldView::Shaped),
            Step::Throw => {
                let plane = self.plane.flight_ready().cloned().map_err(Clone::clone)?;
                Stage::Throw(ThrowStage::enter(plane, &mut self.throw))
            }
        };
        Ok(())
    }

    /// "Choose a plane": the gallery with every plane, also for a player
    /// who left it from the page of one.
    pub fn open_gallery(&mut self) {
        self.gallery.show_all();
        self.stage = Stage::Gallery { replacing: None };
    }

    /// The plane the gallery asks to replace the changed plane with, while
    /// it asks.
    pub fn replacing(&self) -> Option<Replacement> {
        match self.stage {
            Stage::Gallery { replacing } => replacing,
            _ => None,
        }
    }

    /// Asks before the plane in work, which has unsaved changes, is
    /// replaced by `replacement`. The question is the gallery's: it opens
    /// the gallery if another screen is open, as for a file dropped onto
    /// the window.
    pub fn ask_to_replace(&mut self, replacement: Replacement) {
        if !matches!(self.stage, Stage::Gallery { .. }) {
            self.gallery.show_all();
        }
        self.stage = Stage::Gallery { replacing: Some(replacement) };
    }

    /// Ends the question before a replacement, and returns what it asked
    /// about.
    pub fn take_replacing(&mut self) -> Option<Replacement> {
        match &mut self.stage {
            Stage::Gallery { replacing } => replacing.take(),
            _ => None,
        }
    }

    /// Replaces the plane by the one of `origin` and opens it in the Fold
    /// step (D18 "The plane gallery").
    pub fn open_plane(&mut self, origin: Origin) {
        self.plane.reset(origin);
        self.saved_as = None;
        self.fold.plane_replaced();
        self.stage = Stage::Fold(FoldView::Flat);
    }

    /// [`App::open_plane`], with the walk through the steps at its start:
    /// the Fold step shows the bare sheet of the plane, every step still
    /// ahead (the gallery's "Fold it step by step").
    pub fn open_plane_at_the_sheet(&mut self, origin: Origin) {
        self.open_plane(origin);
        self.fold.start_at_the_sheet();
    }

    /// The plane that the open screen offers to throw, where the player is
    /// not at work on its form: the plane of the gallery's open page, the
    /// plane in the Shape step, and a gallery plane in the Fold step that
    /// nobody has changed. The shell gets this plane ready to fly while the
    /// player rests (see `Core::frame`).
    ///
    /// `None` in the Throw step, whose plane is ready, and while the player
    /// folds a plane of their own: every pause between two folds would work
    /// out a plane that is not thrown.
    pub fn next_to_fly(&self) -> Option<&FlightReady> {
        match &self.stage {
            Stage::Gallery { .. } => self.gallery.plane_on_the_page(),
            Stage::Fold(FoldView::Shaped) => self.plane.flight_ready().ok(),
            Stage::Fold(FoldView::Flat) => {
                self.plane.source().unchanged_origin().and_then(|_| self.plane.flight_ready().ok())
            }
            Stage::Throw(_) => None,
            #[cfg(test)]
            Stage::Probe(_) => None,
        }
    }

    /// What the open screen may read and change.
    pub fn screen_mut(&mut self) -> ScreenMut<'_> {
        let current = match self.saved_as() {
            Some(id) => (!self.unsaved()).then_some(Item::Shelf(id)),
            None => self.plane.source().unchanged_origin().map(Item::Gallery),
        };
        match &mut self.stage {
            Stage::Gallery { .. } => {
                ScreenMut::Gallery { state: &mut self.gallery, shelf: self.library.planes(), current }
            }
            Stage::Fold(view) => ScreenMut::Fold { view: *view, state: &mut self.fold, plane: &mut self.plane },
            Stage::Throw(stage) => ScreenMut::Throw { stage, state: &mut self.throw },
            #[cfg(test)]
            Stage::Probe(probe) => ScreenMut::Probe(probe),
        }
    }

    /// The plane of the throw stage, if it is open.
    pub fn thrown_plane(&self) -> Option<&FlightReady> {
        match &self.stage {
            Stage::Throw(throw) => Some(throw.plane()),
            _ => None,
        }
    }

    /// The shelf "My planes".
    pub fn library(&self) -> &Library {
        &self.library
    }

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

    /// Reads the shelf from the store anew, as another tab or window may
    /// have changed it. The shell calls it when the gallery opens.
    pub fn reload_shelf(&mut self) -> Result<(), StoreError> {
        self.library.reload()?;
        if let Some(saved) = &self.saved_as {
            self.become_saved(saved.id);
        }
        Ok(())
    }

    /// The saved plane the plane in work is, if any.
    pub fn saved_as(&self) -> Option<PlaneId> {
        self.saved_as.as_ref().map(|saved| saved.id)
    }

    /// Where the plane in work belongs.
    pub fn belongs(&self) -> Belongs {
        match (self.saved_as(), self.plane.source().start) {
            (Some(id), _) => Belongs::Shelf(id),
            (None, Start::Gallery(Origin::Preset(preset))) => Belongs::Preset(*preset),
            (None, _) => Belongs::Own,
        }
    }

    /// Whether the plane in work has changes that are stored nowhere: a
    /// saved plane whose program differs from the stored one, or that is
    /// no longer on the shelf; any other plane that differs from what it
    /// started as (D51, "Unsaved changes").
    pub fn unsaved(&self) -> bool {
        match self.saved_as() {
            Some(id) => self.library.program(id) != Some(self.plane.program()),
            None => self.plane.source().changed,
        }
    }

    /// Which parts of the plane in work replacing it loses: those that
    /// differ from the stored program of a saved plane (all of them once
    /// the shelf no longer has it), or from what any other plane started
    /// as.
    pub fn unsaved_changes(&self) -> Changes {
        let Some(id) = self.saved_as() else { return self.plane.changes() };
        let now = self.plane.program();
        match self.library.program(id) {
            Some(stored) => Changes {
                paper: now.paper != stored.paper,
                folds: now.steps != stored.steps || now.mirror != stored.mirror,
                shape: now.shape != stored.shape,
            },
            None => Changes { paper: true, folds: true, shape: true },
        }
    }

    /// The name of the plane in work as the top bar shows it: "Long
    /// glider", or "Long glider, changed" while it has unsaved changes.
    pub fn plane_name(&self) -> String {
        match &self.saved_as {
            Some(saved) => {
                let name = self.saved_name(saved);
                if self.unsaved() { format!("{name}, changed") } else { name.to_string() }
            }
            None => text::source_name(self.plane.source()),
        }
    }

    /// The name of the saved plane the plane in work is: its name on the
    /// shelf, or the last name seen there if the shelf no longer has it.
    fn saved_name(&self, saved: &SavedAs) -> PlaneName {
        self.library.get(saved.id).map_or_else(|| saved.name.clone(), |shelf| shelf.plane.name.clone())
    }

    /// Makes the plane in work the saved plane `id`, named as the shelf
    /// names it, or as before if the shelf does not have it.
    fn become_saved(&mut self, id: PlaneId) {
        let last = self.saved_as.as_ref().filter(|saved| saved.id == id).map(|saved| saved.name.clone());
        let shelf = self.library.get(id).map(|saved| saved.plane.name.clone());
        let name = shelf.or(last).unwrap_or_else(PlaneName::untitled);
        self.saved_as = Some(SavedAs { id, name });
    }

    /// What the plane's menu offers (D51, "What Save does").
    pub fn save_offer(&self) -> SaveOffer {
        match self.belongs() {
            Belongs::Shelf(_) => {
                SaveOffer { save: if self.unsaved() { Offer::On } else { Offer::Off }, copy: Offer::On }
            }
            Belongs::Preset(_) => SaveOffer { save: Offer::Hidden, copy: Offer::On },
            Belongs::Own => SaveOffer { save: Offer::On, copy: Offer::Hidden },
        }
    }

    /// "Save": a saved plane replaces itself, under the name the store has
    /// for it (another window may have renamed it); a plane of the player's
    /// own goes onto the shelf as a new plane; a preset goes there as a
    /// copy, as "Save as a copy" does. Returns the name it is saved under.
    /// On a failure nothing changes; a stored plane this program cannot
    /// read is never written over.
    pub fn save(&mut self) -> Result<PlaneName, SaveError> {
        match &self.saved_as {
            Some(saved) => {
                let (id, last) = (saved.id, self.saved_name(saved));
                let name = self.library.save(id, &last, self.plane.program())?;
                self.become_saved(id);
                Ok(name)
            }
            None => Ok(self.save_as_copy()?),
        }
    }

    /// "Save as a copy": the plane in work goes onto the shelf as a new
    /// plane and becomes that plane. A saved plane it was stays as stored.
    pub fn save_as_copy(&mut self) -> Result<PlaneName, StoreError> {
        let name = match self.belongs() {
            Belongs::Preset(_) | Belongs::Shelf(_) => self.library.copy_name(&self.name_for_file()),
            Belongs::Own => self.library.new_name(&self.name_for_file()),
        };
        let id = self.library.add(PlaneFile { name: name.clone(), program: self.plane.program().clone() })?;
        self.saved_as = Some(SavedAs { id, name: name.clone() });
        Ok(name)
    }

    /// The name of the plane in work in a file: the saved plane's name,
    /// the preset's, or for a plane of the player's own the name of its
    /// file or "My plane".
    fn name_for_file(&self) -> PlaneName {
        let named = |name: &str| PlaneName::new(name).unwrap_or_else(|_| PlaneName::untitled());
        match (&self.saved_as, self.plane.source().start) {
            (Some(saved), _) => self.saved_name(saved),
            (None, Start::Gallery(Origin::Preset(preset))) => named(text::preset_name(*preset)),
            (None, Start::File { name } | Start::Unreadable { name, .. }) => PlaneName::of_file(name),
            (None, Start::Gallery(Origin::BlankSheet)) => named(crate::storage::text::MY_PLANE),
        }
    }

    /// The plane in work as a file to hand to the player: "Save to a file"
    /// in the plane's menu, which writes it as it is, saved or not.
    pub fn file_of_plane(&self) -> Outgoing {
        let file = PlaneFile { name: self.name_for_file(), program: self.plane.program().clone() };
        Outgoing { file_name: crate::storage::format::file_name(&file.name), text: file.to_text() }
    }

    /// Replaces the plane in work by the saved plane `id` and opens it in
    /// the Fold step with every step folded. Returns `false`, and changes
    /// nothing, if the shelf does not have it.
    pub fn open_saved(&mut self, id: PlaneId) -> bool {
        let Some(saved) = self.library.get(id) else { return false };
        self.plane = saved_plane(&saved.plane.name, &saved.plane.program);
        self.become_saved(id);
        self.fold.plane_replaced();
        self.stage = Stage::Fold(FoldView::Flat);
        true
    }

    /// Renames the saved plane `id`, as the store holds it now. A plane
    /// another window deleted, or one this program cannot read, stays as
    /// it is, and the error says which.
    pub fn rename(&mut self, id: PlaneId, name: PlaneName) -> Result<(), FetchError> {
        let renamed = self.library.rename(id, name);
        if self.saved_as() == Some(id) {
            self.become_saved(id);
        }
        renamed
    }

    /// Puts a copy of the saved plane `id`, as the store holds it now, onto
    /// the shelf. Returns the copy's id and name.
    pub fn duplicate(&mut self, id: PlaneId) -> Result<(PlaneId, PlaneName), FetchError> {
        let copy = self.library.duplicate(id)?;
        let name = self.library.get(copy).map_or_else(PlaneName::untitled, |saved| saved.plane.name.clone());
        Ok((copy, name))
    }

    /// The saved plane `id` as the store holds it now, as a file to hand to
    /// the player: "Save to a file" on its page.
    pub fn file_of_saved(&mut self, id: PlaneId) -> Result<Outgoing, FetchError> {
        self.library.file_of(id)
    }

    /// Deletes the saved plane `id`. If it is the plane in work, that stays
    /// open with unsaved changes, and "Save" puts it back.
    pub fn delete(&mut self, id: PlaneId) -> Result<(), StoreError> {
        self.library.delete(id)
    }

    /// Puts the plane of a plane file onto the shelf. Returns its id and
    /// name; the shell then opens it as it opens any saved plane.
    pub fn add_file(&mut self, text: &str, file_name: &str) -> Result<(PlaneId, PlaneName), OpenError> {
        let id = self.library.open_file(text, file_name)?;
        let name = self.library.get(id).map_or_else(PlaneName::untitled, |saved| saved.plane.name.clone());
        Ok((id, name))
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
        self.stage = Stage::Gallery { replacing: None };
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

    /// Opens the test screen.
    #[cfg(test)]
    pub(crate) fn open_probe(&mut self, probe: crate::probe::Probe) {
        self.stage = Stage::Probe(Box::new(probe));
    }

    #[cfg(test)]
    pub(crate) fn probe(&self) -> Option<&crate::probe::Probe> {
        match &self.stage {
            Stage::Probe(probe) => Some(probe),
            _ => None,
        }
    }
}

/// A plane opened from the shelf or from a file: it starts as a fold
/// program file of its name, so that it has no gallery entry and its
/// unchanged form is the program given.
fn saved_plane(name: &PlaneName, program: &FoldProgram) -> Plane {
    // A program writes and reads back exactly (D6); it was checked when
    // its file was read.
    let text = ron::to_string(program).expect("a fold program is plain data");
    Plane::from_file(name.to_string(), &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plane::tests::broken_program;

    fn dart() -> App {
        App::new(Origin::Preset(Preset::ClassicDart))
    }

    #[test]
    fn the_program_starts_in_the_gallery() {
        let app = App::start();
        assert!(matches!(app.stage(), Stage::Gallery { .. }));
        assert_eq!(app.step(), None);
    }

    #[test]
    fn steps_follow_each_other_and_going_back_keeps_the_program() {
        let mut app = dart();
        assert_eq!(app.step(), Some(Step::Fold));
        app.go_to(Step::Shape).expect("shape is always open");
        assert_eq!(app.step(), Some(Step::Shape));
        app.go_to(Step::Throw).expect("the dart flies");
        assert_eq!(app.step(), Some(Step::Throw));
        let program = app.plane.program().clone();
        app.go_to(Step::Fold).expect("fold is always open");
        assert_eq!(app.plane.program(), &program);
    }

    #[test]
    fn a_broken_plane_cannot_be_thrown() {
        let mut app = dart();
        app.plane.set_program(broken_program());
        assert!(app.go_to(Step::Throw).is_err());
        assert_eq!(app.step(), Some(Step::Fold), "the stage stays");
    }

    /// Choosing the open step must not build a new throw stage: that would
    /// end a flight in progress.
    #[test]
    fn choosing_the_open_step_changes_nothing() {
        let mut app = dart();
        // A throw stage that a rebuild from the app's plane would not give.
        let sheet = Plane::new(Origin::BlankSheet).flight_ready().expect("a sheet can be thrown").clone();
        app.stage = Stage::Throw(ThrowStage::enter(sheet.clone(), &mut app.throw));
        app.go_to(Step::Throw).expect("already there");
        assert_eq!(app.thrown_plane(), Some(&sheet), "the open throw stage stays");
        app.go_to(Step::Shape).expect("shape is always open");
        app.go_to(Step::Throw).expect("the dart flies");
        assert_eq!(app.thrown_plane(), app.plane.flight_ready().ok(), "coming back enters it anew");
    }

    #[test]
    fn a_plane_from_the_gallery_opens_in_the_fold_step_and_the_gallery_keeps_the_rest() {
        let mut app = dart();
        app.go_to(Step::Throw).expect("the dart flies");
        app.throw.speed = 9.0;
        app.open_gallery();
        assert_eq!(app.step(), None);
        assert_eq!(app.plane.source().unchanged_origin(), Some(Origin::Preset(Preset::ClassicDart)));
        app.open_plane(Origin::BlankSheet);
        assert_eq!(app.step(), Some(Step::Fold));
        assert_eq!(app.plane.source().unchanged_origin(), Some(Origin::BlankSheet));
        assert_eq!(app.throw.speed, 9.0, "throw settings outlive a change of plane");
    }

    #[test]
    fn step_names_round_trip() {
        for step in Step::ALL {
            assert_eq!(Step::from_name(step.name()), Some(step));
        }
        assert_eq!(Step::from_name("fly"), None);
    }

    use crate::fold_stage::Progress;
    use crate::storage::{Key, MemoryStore, Store};

    /// The program with its last step taken away: a change of the player's.
    fn shortened(app: &mut App) {
        let mut program = app.plane.program().clone();
        program.steps.pop();
        app.plane.set_program(program);
    }

    /// The same program with its first hinge opened 1° more.
    fn reshaped(app: &mut App) {
        let mut program = app.plane.program().clone();
        let hinge = program.shape.hinges.first_mut().expect("the plane opens a fold");
        hinge.angle = paper_geom::Angle::from_degrees(hinge.angle.degrees() - 1.0);
        app.plane.set_program(program);
    }

    /// The program closed and started again on the same store: a new app
    /// whose store holds every text of the old one's.
    fn restart(app: &App) -> App {
        let old = app.library().store();
        let mut store = MemoryStore::default();
        let keys = old.planes().unwrap().into_iter().map(Key::Plane).chain([Key::Work, Key::SetAside]);
        for key in keys {
            if let Some(text) = old.read(key).unwrap() {
                store.write(key, &text).unwrap();
            }
        }
        let mut fresh = App::start();
        let problems = fresh.open_store(Library::new(Box::new(store), 99), KeepWork::Restore);
        assert_eq!(problems, []);
        fresh
    }

    /// `app` on a store of its own, its plane in work kept from now on.
    fn kept(mut app: App, store: MemoryStore) -> App {
        assert_eq!(app.open_store(Library::new(Box::new(store), 1), KeepWork::Restore), []);
        app
    }

    #[test]
    fn a_blank_sheet_is_saved_once_and_then_replaces_itself() {
        let mut app = App::new(Origin::BlankSheet);
        assert_eq!(app.save_offer(), SaveOffer { save: Offer::On, copy: Offer::Hidden });
        app.plane.set_program(Origin::Preset(Preset::ClassicDart).program());
        assert!(app.unsaved());
        assert_eq!(app.save().unwrap().as_str(), "My plane");
        assert!(!app.unsaved());
        assert_eq!(app.plane_name(), "My plane");
        assert_eq!(app.save_offer(), SaveOffer { save: Offer::Off, copy: Offer::On }, "nothing to save");

        shortened(&mut app);
        assert_eq!(app.plane_name(), "My plane, changed");
        app.save().unwrap();
        assert_eq!(app.library().planes().len(), 1, "saved twice, one plane");
        assert_eq!(app.library().planes()[0].plane.program, *app.plane.program());

        // Undoing every change since the save is no change.
        let saved = app.plane.program().clone();
        reshaped(&mut app);
        assert!(app.unsaved());
        app.plane.set_program(saved);
        assert!(!app.unsaved());
    }

    #[test]
    fn a_preset_is_never_overwritten() {
        let mut app = dart();
        assert_eq!(app.save_offer(), SaveOffer { save: Offer::Hidden, copy: Offer::On });
        reshaped(&mut app);
        let name = app.save().unwrap();
        assert_eq!(name.as_str(), "Classic dart (copy)");
        assert_eq!(app.belongs(), Belongs::Shelf(app.saved_as().unwrap()));
        assert_ne!(app.library().planes()[0].plane.program, Preset::ClassicDart.program());
        // From now on "Save" replaces the copy, never the preset.
        reshaped(&mut app);
        app.save().unwrap();
        assert_eq!(app.library().planes().len(), 1);
        assert_eq!(app.plane_name(), "Classic dart (copy)");
        // Another copy of the preset gets a name of its own.
        app.open_plane(Origin::Preset(Preset::ClassicDart));
        assert_eq!(app.save_as_copy().unwrap().as_str(), "Classic dart (copy 2)");
    }

    #[test]
    fn save_as_a_copy_gives_two_planes_and_leaves_the_first_as_stored() {
        let mut app = App::new(Origin::BlankSheet);
        app.plane.set_program(Origin::Preset(Preset::TheBasic).program());
        app.save().unwrap();
        let first = app.saved_as().unwrap();
        let stored = app.plane.program().clone();
        shortened(&mut app);
        assert_eq!(app.save_as_copy().unwrap().as_str(), "My plane (copy)");
        assert_ne!(app.saved_as(), Some(first), "the copy is the plane in work");
        assert!(!app.unsaved());
        assert_eq!(app.library().planes().len(), 2);
        assert_eq!(app.library().program(first), Some(&stored));
    }

    #[test]
    fn a_saved_plane_opens_renames_duplicates_and_deletes() {
        let mut app = App::new(Origin::BlankSheet);
        app.plane.set_program(Origin::Preset(Preset::Suzanne).program());
        app.save().unwrap();
        let id = app.saved_as().unwrap();
        app.open_plane(Origin::BlankSheet);
        assert_eq!(app.saved_as(), None);

        assert!(app.open_saved(id));
        assert_eq!((app.step(), app.saved_as()), (Some(Step::Fold), Some(id)));
        assert_eq!(app.plane.program(), &Preset::Suzanne.program());
        assert_eq!(app.plane.source().unchanged_origin(), None, "a saved plane is no gallery entry");
        assert!(!app.unsaved());

        app.rename(id, PlaneName::new("Long glider").unwrap()).unwrap();
        assert_eq!(app.plane_name(), "Long glider", "the top bar follows the shelf");

        let (copy, name) = app.duplicate(id).unwrap();
        assert_eq!(name.as_str(), "Long glider (copy)");
        assert_eq!(app.library().program(copy), app.library().program(id));

        app.delete(id).unwrap();
        assert!(app.unsaved(), "the plane in work is no longer stored");
        assert_eq!(app.plane_name(), "Long glider, changed");
        app.save().unwrap();
        assert_eq!(app.saved_as(), Some(id), "Save puts it back under its id");
        assert_eq!(app.library().planes().len(), 2);
        assert!(!app.open_saved(PlaneId::from_hex("0000000000000001").unwrap()), "no such plane");
        assert_eq!(app.saved_as(), Some(id), "and nothing changed");
    }

    #[test]
    fn a_plane_written_to_a_file_opens_in_a_fresh_store_as_the_same_plane() {
        let mut app = dart();
        reshaped(&mut app);
        let file = app.file_of_plane();
        assert_eq!(file.file_name, "Classic dart.paperplane");
        let mut other = App::start();
        let (id, name) = other.add_file(&file.text, &file.file_name).unwrap();
        assert_eq!(name.as_str(), "Classic dart");
        assert!(other.open_saved(id));
        assert_eq!(other.plane.program(), app.plane.program());
        assert_eq!(other.step(), Some(Step::Fold));
        assert!(!other.unsaved(), "an opened file is on the shelf");
        assert_eq!(other.library().planes().len(), 1);

        let refused = other.add_file("(format: 3, name: \"x\")", "new.paperplane");
        assert_eq!(refused, Err(OpenError::Read(crate::storage::ReadError::Newer { format: 3 })));
        assert_eq!(other.library().planes().len(), 1, "a refused file changes nothing");
        assert_eq!(other.plane.program(), app.plane.program());
    }

    #[test]
    fn the_plane_in_work_comes_back_after_a_restart_as_it_was() {
        let mut app = kept(App::new(Origin::Preset(Preset::NakamuraLock)), MemoryStore::default());
        shortened(&mut app);
        app.go_to(Step::Shape).unwrap();
        app.fold.progress = Progress::After(2);
        assert!(app.keep(0.0).failure.is_none());

        let mut again = restart(&app);
        assert_eq!(again.plane.program(), app.plane.program());
        assert_eq!(again.step(), Some(Step::Shape));
        assert_eq!(again.fold.progress, Progress::After(2));
        assert_eq!(again.plane_name(), app.plane_name(), "Nakamura lock, changed");
        assert!(again.unsaved());
        assert_eq!(again.keep(10.0), Kept::default(), "what was restored needs no write");

        // A saved plane comes back as that saved plane, here in the Throw
        // step: the whole lock flies.
        again.plane.set_program(Preset::NakamuraLock.program());
        again.save().unwrap();
        let id = again.saved_as();
        again.go_to(Step::Throw).unwrap();
        again.keep_now();
        let third = restart(&again);
        assert_eq!((third.saved_as(), third.step(), third.unsaved()), (id, Some(Step::Throw), false));
    }

    #[test]
    fn a_plane_that_no_longer_flies_comes_back_in_the_shape_step() {
        let mut app = dart();
        app.go_to(Step::Throw).unwrap();
        let mut work = app.work();
        work.program = crate::plane::tests::broken_program();
        let mut store = MemoryStore::default();
        store.write(Key::Work, &work.to_text()).unwrap();
        let mut again = App::start();
        assert_eq!(again.open_store(Library::new(Box::new(store), 1), KeepWork::Restore), []);
        assert_eq!(again.step(), Some(Step::Shape));
        assert!(again.plane.fold_failure().is_some(), "the plane says which step fails");
    }

    #[test]
    fn a_change_is_kept_once_an_interval_and_a_failure_told_once() {
        let mut app = kept(dart(), MemoryStore::default());
        assert_eq!(app.keep(0.0), Kept::default(), "the first write");
        reshaped(&mut app);
        let waiting = app.keep(0.5);
        assert!(waiting.wake_after.is_some_and(|after| after > 0.0), "{waiting:?}");
        assert_eq!(app.keep(2.0), Kept::default(), "written");
        assert_eq!(app.library.read_work().unwrap(), Restored::Work(Box::new(app.work())));

        // A store with no room for a write.
        let mut app = kept(dart(), MemoryStore::with_room(100));
        reshaped(&mut app);
        let failed = app.keep(5.0);
        assert_eq!(failed.failure, Some(StoreError::Full));
        reshaped(&mut app);
        assert_eq!(app.keep(5.0).failure, None, "told once");
        assert_eq!(app.save(), Err(SaveError::Store(StoreError::Full)));
        assert_eq!((app.saved_as(), app.library().planes().len()), (None, 0), "a failed save changes nothing");
    }

    /// Review 2, finding 6: a failed write of the plane in work is tried
    /// again after the interval, also once the player was told of the
    /// failure, so that it is written soon after the store recovers and not
    /// only at the next input. The player is told once.
    #[test]
    fn a_failed_write_of_the_plane_in_work_is_tried_again_each_interval() {
        use crate::storage::keeping::INTERVAL;
        use crate::storage::store::SharedStore;

        let shared = SharedStore::of(MemoryStore::with_room(100));
        let mut app = dart();
        assert_eq!(app.open_store(Library::new(Box::new(shared.clone()), 1), KeepWork::Restore), []);
        reshaped(&mut app);
        assert_eq!(app.keep(0.0), Kept { wake_after: Some(INTERVAL), failure: Some(StoreError::Full) });
        assert_eq!(app.keep(INTERVAL), Kept { wake_after: Some(INTERVAL), failure: None }, "tried again, told once");
        shared.replace(MemoryStore::default());
        assert_eq!(app.keep(INTERVAL), Kept::default(), "written once the store has room");
        assert_eq!(app.library.read_work().unwrap(), Restored::Work(Box::new(app.work())));
    }

    #[test]
    fn a_full_store_refuses_a_save_and_keeps_what_it_held() {
        let mut app = kept(App::new(Origin::BlankSheet), MemoryStore::with_room(30_000));
        app.plane.set_program(Origin::Preset(Preset::TheBasic).program());
        app.save().unwrap();
        let mut copies = 0;
        let error = loop {
            match app.save_as_copy() {
                Ok(_) => copies += 1,
                Err(error) => break error,
            }
        };
        assert_eq!(error, StoreError::Full);
        assert!(copies > 0);
        assert_eq!(app.library().planes().len(), copies + 1, "every plane saved before is there");
    }
}
