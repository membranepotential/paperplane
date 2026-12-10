//! Text of the fold screen (D18 "Words").

use paper_fold::{Asymmetry, Direction, FoldError, NoPartner, ShapeError};

use super::propose::{Kind, Why};
use super::settle::Dropped;
use super::shaping::BendWhy;
use super::steps::{Role, What};
use super::{FoldTab, FoldTool};
use crate::ui::text::{fold_error, shape_error};

pub const CREASE_PATTERN: &str = "Crease pattern";
pub const STEPS: &str = "Steps";
pub const SHEET: &str = "Sheet";
pub const BALANCE: &str = "Balance";
pub const SHAPE: &str = "Shape";

pub const SIZE: &str = "Size";
pub const PAPER: &str = "Paper";
pub const MASS: &str = "Mass";
pub const LAYERS: &str = "Layers at the thickest place";
pub const THICKNESS: &str = "Thickness there";
pub const LENGTH: &str = "Length";
pub const SPAN: &str = "Span";

pub const BLANK_SHEET: &str = "A blank sheet. Drag a corner onto another point to make the first fold.";
pub const UNFOLDED: &str = "Unfolded sheet";
pub const PREVIOUS: &str = "Previous";
pub const NEXT: &str = "Next";
pub const PREVIOUS_TIP: &str = "The paper one step earlier. Key: left arrow.";
pub const NEXT_TIP: &str = "The paper one step later. Key: right arrow.";
pub const CANNOT_FOLD: &str = "cannot be folded";
pub const WAITS: &str = "(not folded)";
pub const DELETE: &str = "Delete this step";
pub const DELETE_TIP: &str = "Takes the step shown out of the list. The later steps are folded again without it.";
pub const DELETE_FAILED: &str = "Delete the step that cannot be folded";
pub const PATTERN_LEGEND: &str = "Blue dashes: valley. Red dash-dot: mountain. Grey: guide line and mirror line. \
     Yellow: the step shown.";

pub const SYMMETRIC: &str = "Symmetric";
pub const SHOW_IT: &str = "Show that step";
pub const MIRROR_CENTRE: &str = "Mirror line: the long centre line of the sheet.";
pub const MIRROR_CHOSEN: &str = "Mirror line: a line you chose.";
pub const SET_MIRROR: &str = "Set as mirror line";
pub const SET_MIRROR_TIP: &str = "Mirrored folds are mirrored across the line of the step shown.";
pub const MIRROR_BACK: &str = "Use the centre line";

pub const BALANCE_NEEDS_A_PLANE: &str = "The balance drawing appears when the plane can be shaped.";
pub const BALANCE_LATER: &str = "The centre of pressure joins the drawing once the flight model reports it.";
pub const BALANCE_LEGEND: &str = "The plane from the side, nose to the left. The mark is its centre of mass.";
pub const MASS_FROM_NOSE: &str = "Behind the nose";

pub const UNDO: &str = "Undo";
pub const REDO: &str = "Redo";

pub const TOOL: &str = "Choose the fold line by";
pub const KIND: &str = "The line makes a";
pub const MIRROR: &str = "Mirror";
pub const MIRROR_TIP: &str = "On: each fold is made on both sides of the mirror line, as one step.";
pub const CANCEL: &str = "Cancel";
pub const COMMIT_TIP: &str = "Makes the fold shown. Key: Enter.";
pub const OTHER_SIDE: &str = "Other side";
pub const OTHER_SIDE_TIP: &str = "The paper on the other side of the line moves.";
pub const NEAREST: &str = "Use the nearest line that works";
pub const NEAREST_TIP: &str = "Moves the fold line onto the grey line.";
pub const LET_GO: &str = "Let go to choose this line.";
pub const DISCARD: &str = "Fold here";
pub const KEEP: &str = "Keep them";

pub const NOTHING_OPENS: &str = "No fold of this plane opens.";
pub const SHAPE_HINT: &str = "Drag a slider to open a fold.";
pub const ANGLE_NOTE: &str = "180° is pressed flat, as folded.";
pub const BOTH_SIDES: &str = "Both sides alike";
pub const BOTH_SIDES_TIP: &str = "Off: each side has its own slider, for a plane that is bent on purpose.";
pub const ADD_BEND: &str = "Bend a corner";
pub const ADD_BEND_TIP: &str =
    "Lays the plane flat to draw a line. The paper beyond the line bends up or down a little.";
pub const BEND_IT: &str = "Bend";
pub const REMOVE_BEND: &str = "Remove this bend";
pub const BEND_FIRST: &str = "Click a point on an edge of the plane. Points lie every 5 mm.";
pub const BEND_SECOND: &str = "Now a second point. The corner between the two points bends.";

/// Where the walk through the steps stands, in rows of the step list:
/// after row `shown` of `total`, row 0 being the unfolded sheet. `one_side`
/// says that only the first fold of a mirrored pair is folded.
pub fn progress(shown: usize, total: usize, one_side: bool) -> String {
    let place = match (shown, one_side) {
        (0, _) => format!("{UNFOLDED}, before step 1 of {total}"),
        (_, false) => format!("After step {shown} of {total}"),
        (_, true) => format!("Step {shown} of {total}, one side folded"),
    };
    format!("{place}. A fold made here replaces the later steps.")
}

/// The hint line for a program with a step that the engine refuses. `row`
/// is the step's row in the step list.
pub fn cannot_fold(row: usize, error: &FoldError) -> String {
    format!("Step {row} cannot be folded. {}", stale_step(error))
}

/// Why a step of the list does not fold: after a change to an earlier
/// step, or in a plane read from a file. The shell's words for a line that
/// is no line tell the player to pick other points; nobody is picking.
pub fn stale_step(error: &FoldError) -> &'static str {
    match error {
        FoldError::LineUndefined | FoldError::LineMissesPaper => "The line of this step is not on the paper.",
        other => fold_error(other),
    }
}

pub fn fold(direction: Direction) -> &'static str {
    match direction {
        Direction::Valley => "Valley fold",
        Direction::Mountain => "Mountain fold",
    }
}

/// The name of a row of the step list.
pub fn entry(what: What) -> &'static str {
    match what {
        What::Crease => "Crease",
        What::Fold(direction) => fold(direction),
        What::Pair(Direction::Valley) => "Valley folds, both sides",
        What::Pair(Direction::Mountain) => "Mountain folds, both sides",
    }
}

/// The button that makes a fold the other way.
pub fn turn(direction: Direction) -> &'static str {
    match direction {
        Direction::Valley => "Make it a mountain fold",
        Direction::Mountain => "Make it a valley fold",
    }
}

/// A thickness in millimetres. Paper is tenths of a millimetre thick.
pub fn millimetres(value: f64) -> String {
    format!("{value:.1} mm")
}

/// Why the plane is not symmetric. `entry` gives the number of the row of
/// the step list that holds a step.
pub fn not_symmetric(broken: Asymmetry, entry: impl Fn(usize) -> usize) -> String {
    match broken {
        Asymmetry::Step { step } => format!("Not symmetric: fold {} has no partner", entry(step)),
        Asymmetry::Hinges { step, .. } => {
            format!("Not symmetric: the two sides of fold {} open differently", entry(step))
        }
        Asymmetry::Bend { bend } => format!("Not symmetric: bend {} has no partner", bend + 1),
    }
}

pub fn tab(tab: FoldTab) -> &'static str {
    match tab {
        FoldTab::Steps => STEPS,
        FoldTab::Pattern => "Pattern",
        FoldTab::Balance => BALANCE,
    }
}

pub fn tool(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "Point to point",
        FoldTool::EdgeToEdge => "Edge to edge",
        FoldTool::TwoPoints => "Two points",
        FoldTool::Free => "Free",
    }
}

pub fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Valley => "Valley",
        Kind::Mountain => "Mountain",
        Kind::Crease => "Crease",
    }
}

pub fn kind_tip(kind: Kind) -> &'static str {
    match kind {
        Kind::Valley => "Valley fold: the flap comes up toward you. Drawn dashed.",
        Kind::Mountain => "Mountain fold: the flap goes down behind. Drawn dash-dot.",
        Kind::Crease => "Crease: fold and unfold again. Leaves a guide line to fold to.",
    }
}

/// The hint line while a tool is chosen (D18 "Folding by hand").
pub fn tool_hint(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "Drag a point onto another point. Or click the first, then the second.",
        FoldTool::EdgeToEdge => "Drag an edge onto another edge or crease. Or click the first, then the second.",
        FoldTool::TwoPoints => "Click two points. The fold runs through both.",
        FoldTool::Free => "Drag a line across the paper.",
    }
}

/// The hint line for a blank sheet.
pub fn first_fold(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => BLANK_SHEET,
        FoldTool::EdgeToEdge => "A blank sheet. Drag an edge onto another edge to make the first fold.",
        FoldTool::TwoPoints => "A blank sheet. Click two points to fold through both.",
        FoldTool::Free => "A blank sheet. Drag a line across it to make the first fold.",
    }
}

/// The hint line while the first thing is dragged and nothing is aimed at.
pub fn drag_on(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint | FoldTool::TwoPoints => "Drag onto a second point.",
        FoldTool::EdgeToEdge => "Drag onto a second edge or crease.",
        FoldTool::Free => "Drag on to draw the line.",
    }
}

/// The hint line once the first thing is chosen by a click.
pub fn second(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "Now click the point it folds onto.",
        FoldTool::EdgeToEdge => "Now click the edge or crease it folds onto.",
        FoldTool::TwoPoints => "Now click the second point.",
        FoldTool::Free => "Now click where the line ends.",
    }
}

/// The button that makes the line shown: `steps` is 2 for a mirrored pair.
pub fn commit(kind: Kind, steps: usize) -> &'static str {
    match (kind, steps) {
        (Kind::Crease, 1) => "Crease",
        (Kind::Crease, _) => "Crease both sides",
        (_, 1) => "Fold",
        (_, _) => "Fold both sides",
    }
}

/// The hint line while a line waits for its button. Short: a phone shows
/// some fifty letters of it.
pub fn waiting(kind: Kind, steps: usize) -> &'static str {
    match (kind, steps) {
        (Kind::Crease, 1) => "A guide line. Not creased yet.",
        (Kind::Crease, _) => "A guide line on both sides. Not creased yet.",
        (Kind::Valley, 1) => "A valley fold. Not folded yet.",
        (Kind::Mountain, 1) => "A mountain fold. Not folded yet.",
        (Kind::Valley, _) => "A valley fold on both sides. Not folded yet.",
        (Kind::Mountain, _) => "A mountain fold on both sides. Not folded yet.",
    }
}

/// A choice of flaps: `count` of the `total` that lie on the moving side.
pub fn flaps(kind: Kind, count: usize, total: usize) -> String {
    let end = if kind == Kind::Mountain { "Bottom" } else { "Top" };
    match count {
        all if all >= total => "All flaps".to_owned(),
        1 => format!("{end} flap"),
        _ => format!("{end} {count} flaps"),
    }
}

/// The question before a fold at an earlier step takes `later` steps away.
pub fn discard(later: usize) -> String {
    match later {
        1 => "A fold here replaces the step that comes after it. Undo brings it back.".to_owned(),
        _ => format!("A fold here replaces the {later} steps that come after it. Undo brings them back."),
    }
}

const WITHOUT_MIRROR: &str = "Switch Mirror off to fold one side only.";

/// A fold refused by the engine, for the line a tool made. The shell's
/// words for a line that is no line speak of two points; two edges that lie
/// on one line need their own.
fn refused_fold(error: &FoldError, tool: FoldTool) -> &'static str {
    match (error, tool) {
        (FoldError::LineUndefined, FoldTool::EdgeToEdge) => {
            "These two edges lie on one line, so no fold lays one onto the other. Pick another edge."
        }
        _ => fold_error(error),
    }
}

/// Why a fold is refused. `nearest` says that a line that works is offered.
pub fn refusal(why: &Why, tool: FoldTool, nearest: bool) -> String {
    match why {
        Why::Fold(error) if nearest => format!("{} The grey line works.", refused_fold(error, tool)),
        Why::Fold(error) => refused_fold(error, tool).to_owned(),
        Why::Partner(error) => {
            format!("The mirror image of this fold is refused. {} {WITHOUT_MIRROR}", fold_error(error))
        }
        Why::NoPartner(none) => no_partner(none),
    }
}

fn no_partner(none: &NoPartner) -> String {
    match none {
        NoPartner::PacketNotSymmetric { .. } => {
            format!(
                "The paper is not symmetric at the marked place, so this fold has no mirror image. {WITHOUT_MIRROR}"
            )
        }
        NoPartner::NoSuchFlaps => format!("No flaps on the other side match this fold. {WITHOUT_MIRROR}"),
        NoPartner::NotAMirrorImage => {
            format!("This fold moves paper that its mirror image is built on. {WITHOUT_MIRROR}")
        }
        NoPartner::NoMirrorLine => "The mirror line is no line. Use the centre line.".to_owned(),
        NoPartner::Refused(error) => fold_error(error).to_owned(),
        NoPartner::OnMirrorLine | NoPartner::OwnMirrorImage => "This fold is its own mirror image.".to_owned(),
    }
}

/// The name of the slider of a fold that opens. `number` is its row in the
/// step list.
pub fn opening(role: Role, number: usize) -> String {
    match role {
        Role::Wings => "Wing angle".to_owned(),
        Role::Keel => "Keel".to_owned(),
        Role::Other => format!("Fold {number}"),
    }
}

/// The slider of one side of a pair that is shaped apart.
pub fn side(name: &str, side: usize) -> String {
    match side {
        0 => format!("{name}, first side"),
        _ => format!("{name}, second side"),
    }
}

/// The slider of a bend: `bends` is 2 for a mirrored pair.
pub fn bend(number: usize, bends: usize) -> String {
    match bends {
        1 => format!("Bend {number}"),
        _ => format!("Bend {number}, both sides"),
    }
}

/// The hint line while a bend line waits for its button.
pub fn bend_waiting(bends: usize) -> &'static str {
    match bends {
        1 => "The corner beyond this line bends. Not bent yet.",
        _ => "The corner bends on both wings. Not bent yet.",
    }
}

/// Why a bend line is refused.
pub fn bend_refusal(why: &BendWhy, row: impl Fn(usize) -> usize) -> String {
    match why {
        BendWhy::Line(error) => fold_error(error).to_owned(),
        BendWhy::NoPartner(none) => no_partner(none),
        BendWhy::Shape(error) => shape_refusal(error, row),
    }
}

/// Why the plane cannot take a shape. `row` gives the row of the step list
/// that holds a step: the shell's words count the steps of the program,
/// where a mirrored pair is two.
pub fn shape_refusal(error: &ShapeError, row: impl Fn(usize) -> usize) -> String {
    match error {
        ShapeError::Locked { step, .. } => format!("A later fold holds the fold of step {} shut.", row(*step)),
        ShapeError::Collides { step, .. } => {
            format!("Opening the fold of step {} this far pushes paper through paper.", row(*step))
        }
        ShapeError::LaidFlat { step } => {
            format!("A later fold laid the fold of step {} flat again, so it cannot open.", row(*step))
        }
        ShapeError::BendCollides { .. } => "This pushes a bent corner through paper.".to_owned(),
        other => shape_error(other),
    }
}

/// What an edit of the steps took from the shape of the plane.
pub fn dropped(dropped: Dropped) -> String {
    let count = |count: usize, one: &str| match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        count => Some(format!("{count} {one}s")),
    };
    let gone = [count(dropped.angles, "angle"), count(dropped.bends, "bend")];
    let gone = gone.into_iter().flatten().collect::<Vec<_>>().join(" and ");
    format!("Removed {gone}: the paper changed. Shape it again.")
}
