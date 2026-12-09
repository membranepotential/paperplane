//! The application state (architecture, "Application state"): the plane,
//! which stage is open, and what each screen keeps between visits.

use crate::fold_stage::FoldState;
use crate::plane::{FlightReady, Origin, Plane};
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
    Fold(FoldView),
    Throw(ThrowStage),
}

impl Stage {
    pub fn step(&self) -> Step {
        match self {
            Stage::Fold(FoldView::Flat) => Step::Fold,
            Stage::Fold(FoldView::Shaped) => Step::Shape,
            Stage::Throw(_) => Step::Throw,
        }
    }
}

/// The open screen's share of the state. The fold screen may change the
/// plane; the throw screen sees it only inside its stage.
#[derive(Debug)]
pub enum ScreenMut<'a> {
    Fold { view: FoldView, state: &'a mut FoldState, plane: &'a mut Plane },
    Throw { stage: &'a mut ThrowStage, state: &'a mut ThrowState },
}

/// Everything the program keeps. Going from step to step loses nothing: the
/// plane and each screen's state live outside the stage.
#[derive(Debug, Clone)]
pub struct App {
    pub plane: Plane,
    pub fold: FoldState,
    pub throw: ThrowState,
    stage: Stage,
}

impl Default for App {
    fn default() -> Self {
        App::new(Origin::Preset(paper_fold::Preset::ClassicDart))
    }
}

impl App {
    pub fn new(origin: Origin) -> Self {
        App::with_plane(Plane::new(origin))
    }

    /// Opens the Fold step with `plane`, such as one read from a file.
    pub fn with_plane(plane: Plane) -> Self {
        App { plane, fold: FoldState::default(), throw: ThrowState::default(), stage: Stage::Fold(FoldView::Flat) }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn step(&self) -> Step {
        self.stage.step()
    }

    /// Opens `step`. Throw needs a plane that folds and shapes; without one
    /// nothing changes and the error comes back.
    pub fn go_to(&mut self, step: Step) -> Result<(), paper_fold::BuildError> {
        self.stage = match step {
            Step::Fold => Stage::Fold(FoldView::Flat),
            Step::Shape => Stage::Fold(FoldView::Shaped),
            Step::Throw => Stage::Throw(ThrowStage::new(self.plane.flight_ready().cloned().map_err(Clone::clone)?)),
        };
        Ok(())
    }

    /// Starts a new plane from `origin`. In the throw stage the new plane is
    /// thrown if it can be; otherwise the shape step shows what is wrong.
    pub fn start_plane(&mut self, origin: Origin) {
        self.plane.reset(origin);
        self.fold = FoldState::default();
        if let Stage::Throw(_) = self.stage {
            self.stage = match self.plane.flight_ready() {
                Ok(plane) => Stage::Throw(ThrowStage::new(plane.clone())),
                Err(_) => Stage::Fold(FoldView::Shaped),
            };
        }
    }

    /// What the open screen may read and change.
    pub fn screen_mut(&mut self) -> ScreenMut<'_> {
        match &mut self.stage {
            Stage::Fold(view) => ScreenMut::Fold { view: *view, state: &mut self.fold, plane: &mut self.plane },
            Stage::Throw(stage) => ScreenMut::Throw { stage, state: &mut self.throw },
        }
    }

    /// The plane of the throw stage, if it is open.
    pub fn thrown_plane(&self) -> Option<&FlightReady> {
        match &self.stage {
            Stage::Throw(throw) => Some(throw.plane()),
            Stage::Fold(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plane::tests::broken_program;

    #[test]
    fn steps_follow_each_other_and_going_back_keeps_the_program() {
        let mut app = App::default();
        assert_eq!(app.step(), Step::Fold);
        app.go_to(Step::Shape).expect("shape is always open");
        assert_eq!(app.step(), Step::Shape);
        app.go_to(Step::Throw).expect("the dart flies");
        assert_eq!(app.step(), Step::Throw);
        let program = app.plane.program().clone();
        app.go_to(Step::Fold).expect("fold is always open");
        assert_eq!(app.plane.program(), &program);
    }

    #[test]
    fn a_broken_plane_cannot_be_thrown() {
        let mut app = App::default();
        app.plane.set_program(broken_program());
        assert!(app.go_to(Step::Throw).is_err());
        assert_eq!(app.step(), Step::Fold, "the stage stays");
    }

    #[test]
    fn a_new_plane_in_the_throw_stage_is_thrown_at_once() {
        let mut app = App::default();
        app.go_to(Step::Throw).expect("the dart flies");
        app.start_plane(Origin::BlankSheet);
        assert_eq!(app.step(), Step::Throw);
        assert_eq!(
            app.thrown_plane().map(FlightReady::geometry),
            app.plane.flight_ready().ok().map(FlightReady::geometry)
        );
    }

    #[test]
    fn step_names_round_trip() {
        for step in Step::ALL {
            assert_eq!(Step::from_name(step.name()), Some(step));
        }
        assert_eq!(Step::from_name("fly"), None);
    }
}
