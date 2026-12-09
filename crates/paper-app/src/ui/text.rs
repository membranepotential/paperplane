//! Text of the shell: top bar, menu, sheet, and the reasons a plane cannot
//! be thrown. Each screen keeps its own text in its `text.rs` (D18 "Words").

use paper_fold::{BuildError, FoldError, FoldFailure, ShapeError};

use crate::plane::{Origin, Source};
use crate::state::Step;

pub const APP_NAME: &str = "Paperplane";
pub const MENU: &str = "Menu";
pub const PLANE_MENU: &str = "Choose a plane";
pub const SHEET_GRIP: &str = "Pull up the panels";
pub const TICK: &str = "✓";

/// Shown in place of the program when it cannot draw at all.
pub fn no_graphics(detail: &str) -> String {
    format!("Paperplane cannot draw here: this device or browser offers neither WebGPU nor WebGL2 ({detail}).")
}

pub fn step_label(step: Step) -> &'static str {
    match step {
        Step::Fold => "Fold",
        Step::Shape => "Shape",
        Step::Throw => "Throw",
    }
}

/// The display name of a preset. The only place that reads it from
/// `paper-fold`; the menu, the command line and test names follow it.
pub fn preset_name(preset: paper_fold::Preset) -> &'static str {
    preset.name()
}

pub fn origin_name(origin: Origin) -> &'static str {
    match origin {
        Origin::Preset(preset) => preset_name(preset),
        Origin::BlankSheet => "Blank A4 sheet",
    }
}

/// The name of the plane being built, as the plane menu shows it.
pub fn source_name(source: &Source) -> &str {
    match source {
        Source::Menu(origin) => origin_name(*origin),
        Source::File { name, .. } => name,
    }
}

/// Why a fold program file shows as a blank sheet.
pub fn unreadable(name: &str, why: &str) -> String {
    format!("{name} is not a fold program: {why}")
}

/// What stops the plane, if anything: an unreadable file, or why it cannot
/// be thrown. The hint line shows it; `--screenshot` prints it.
pub fn plane_problem(plane: &crate::plane::Plane) -> Option<String> {
    match plane.source() {
        Source::File { name, unreadable: Some(why) } => Some(unreadable(name, why)),
        _ => plane.flight_ready().err().map(throw_blocked),
    }
}

/// Why the Throw step is closed, in one or two sentences.
pub fn throw_blocked(error: &BuildError) -> String {
    match error {
        BuildError::Fold(FoldFailure::Step { step, error }) => {
            format!("Step {} cannot be folded. {}", step + 1, fold_error(error))
        }
        BuildError::Fold(FoldFailure::Paper(error)) => format!("This sheet cannot be folded: {error}."),
        BuildError::Shape(error) => format!("The plane cannot be shaped. {}", shape_error(error)),
    }
}

/// The hint line for a refused fold (D18 "Words").
pub fn fold_error(error: &FoldError) -> &'static str {
    match error {
        FoldError::LineUndefined => "These two points are the same. Pick two different points.",
        FoldError::LineMissesPaper => "This line does not cross the paper.",
        FoldError::NoSuchFlap { .. } | FoldError::NoFlapChosen => "Choose a flap to fold.",
        FoldError::WouldTear => "This would tear the paper: the flap is joined along the marked edge.",
        FoldError::Blocked { .. } => "The marked layer is in the way. Fold it first, or choose more flaps.",
        FoldError::TooThick { .. } => "Too many layers to fold this close to the edge.",
        FoldError::Sliver => "This line passes a corner by a hair. Move it onto the corner or clearly away from it.",
    }
}

pub fn shape_error(error: &ShapeError) -> String {
    match error {
        ShapeError::NotAFold { step } => format!("Step {} is not a fold, so it cannot open.", step + 1),
        ShapeError::DuplicateHinge { step } => format!("The fold of step {} is opened twice.", step + 1),
        ShapeError::HingeAngleOutOfRange { step } => {
            format!("The fold of step {} must open between 0° and 180°.", step + 1)
        }
        ShapeError::Locked { step } => format!("A later fold holds the fold of step {} shut.", step + 1),
        ShapeError::Collides { step } => format!("Opening the fold of step {} pushes paper through paper.", step + 1),
        ShapeError::LaidFlat { step } => {
            format!("A later fold laid the fold of step {} flat again, so it cannot open.", step + 1)
        }
        ShapeError::BendCollides { .. } => "A bend pushes paper through paper.".to_owned(),
        ShapeError::Bend { error, .. } => format!("A bend cannot be made. {}", fold_error(error)),
        ShapeError::BendAngleOutOfRange { .. } => "A bend must lie between 0° and 180°.".to_owned(),
        ShapeError::BendCrosses { .. } => "A bend crosses an opened fold, so the paper would tear.".to_owned(),
        ShapeError::Orientation(error) => format!("The plane has no clear nose. {}", fold_error(error)),
        ShapeError::Panel(_) => "The plane came out broken. Please report this plane.".to_owned(),
    }
}
