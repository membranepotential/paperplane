//! Helpers shared by the integration tests.

use glam::DVec2;
use paper_app::core::Core;
use paper_app::plane::Origin;
use paper_app::state::App;
use paper_fold::{Direction, FlapChoice, LineSpec, PaperPoint, Preset};

/// The Classic dart with a second step that folds along a line through one
/// point twice, which no sheet can do.
pub fn broken_dart() -> Core {
    let mut app = App::new(Origin::Preset(Preset::ClassicDart));
    let mut program = app.plane.program().clone();
    let point = PaperPoint(DVec2::new(0.05, 0.05));
    let bad = paper_fold::Step::Fold {
        line: LineSpec::Through(point, point),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    program.steps.insert(1, bad);
    app.plane.set_program(program);
    Core::new(app)
}
