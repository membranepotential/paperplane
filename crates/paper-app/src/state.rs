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

use crate::fold_stage::FoldState;
use crate::gallery::GalleryState;
use crate::plane::{FlightReady, Origin, Plane};
use crate::screen::OpenPlane;
use crate::throw_stage::{ThrowStage, ThrowState};
use crate::ui::registry::TestId;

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
        replacing: Option<OpenPlane>,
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

/// The open screen's share of the state. The fold screen may change the
/// plane; the throw screen sees it only inside its stage; the gallery sees
/// which entry is open.
#[derive(Debug)]
pub enum ScreenMut<'a> {
    Gallery {
        state: &'a mut GalleryState,
        /// The gallery entry that the plane being built still is, if any.
        current: Option<Origin>,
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
#[derive(Debug, Clone)]
pub struct App {
    pub plane: Plane,
    pub gallery: GalleryState,
    pub fold: FoldState,
    pub throw: ThrowState,
    stage: Stage,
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
    pub fn replacing(&self) -> Option<OpenPlane> {
        match self.stage {
            Stage::Gallery { replacing } => replacing,
            _ => None,
        }
    }

    /// The question before the gallery replaces a plane the player changed,
    /// for the shell to ask and answer. `None` outside the gallery, which
    /// has no such question.
    pub fn replacing_mut(&mut self) -> Option<&mut Option<OpenPlane>> {
        match &mut self.stage {
            Stage::Gallery { replacing } => Some(replacing),
            _ => None,
        }
    }

    /// Replaces the plane by the one of `origin` and opens it in the Fold
    /// step (D18 "The plane gallery").
    pub fn open_plane(&mut self, origin: Origin) {
        self.plane.reset(origin);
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
        match &mut self.stage {
            Stage::Gallery { .. } => {
                ScreenMut::Gallery { state: &mut self.gallery, current: self.plane.source().unchanged_origin() }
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
mod tests {
    use paper_fold::Preset;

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
}
