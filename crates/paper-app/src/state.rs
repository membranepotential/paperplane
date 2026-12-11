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
//! `shelf` holds what concerns the shelf and "Save" (D51), `work` the
//! plane in work kept in the store (D52).

use crate::fold_stage::FoldState;
use crate::gallery::{GalleryState, Item};
use crate::plane::{FlightReady, Origin, Plane};
use crate::screen::OpenPlane;
use crate::storage::keeping::Keeper;
use crate::storage::{Library, PlaneId, Saved};
use crate::throw_stage::{ThrowStage, ThrowState};
use crate::ui::registry::TestId;

mod shelf;
mod work;

use shelf::SavedAs;
pub use shelf::{Belongs, Offer, SaveOffer};
pub use work::{KeepWork, Kept, StartProblem};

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

#[cfg(test)]
mod tests;
