//! Text of the fold screen (D18 "Words").

use paper_fold::{Asymmetry, Direction, FoldError, NoPartner, ShapeError, ViewFrom};

use super::propose::{FlapRun, Kind, Why};
use super::settle::Dropped;
use super::shaping::BendWhy;
use super::steps::{Role, Seen, What};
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
pub const WIDTH: &str = "Width";

pub const BLANK_SHEET: &str = "A blank sheet. Drag a corner onto another point.";
pub const UNFOLDED: &str = "Unfolded sheet";
pub const PREVIOUS: &str = "Previous";
pub const NEXT: &str = "Next";
pub const PREVIOUS_TIP: &str = "The paper one step earlier. Key: left arrow.";
pub const NEXT_TIP: &str = "The paper one step later. Key: right arrow.";
/// Why Previous and Next are off while a fold line waits.
pub const WALK_WAITS: &str = "Fold the line shown, or cancel it, before you go to another step.";
pub const CANNOT_FOLD: &str = "cannot be folded";
pub const WAITS: &str = "(not folded)";
pub const DELETE: &str = "Delete this step";
pub const DELETE_TIP: &str = "Takes the step shown out of the list. The later steps are folded again without it.";
pub const DELETE_FAILED: &str = "Delete the step that cannot be folded";
pub const PATTERN_LEGEND: &str = "Blue dashes: valley. Red dash-dot: mountain. Grey: guide line and mirror line. \
     Yellow: the step shown.";
/// After the legend while the paper is turned over.
pub const PATTERN_TURNED_OVER: &str = "Turned over: the sheet is drawn from its underside.";

pub const SYMMETRIC: &str = "Symmetric";
pub const SHOW_IT: &str = "Show that step";
pub const MIRROR_CENTRE: &str = "Mirror line: the long centre line of the sheet.";
pub const MIRROR_CHOSEN: &str = "Mirror line: a line you chose.";
pub const SET_MIRROR: &str = "Set as mirror line";
pub const SET_MIRROR_TIP: &str = "Mirrored folds are mirrored across the line of the step shown.";
pub const MIRROR_BACK: &str = "Use the centre line";

pub const BALANCE_NEEDS_A_PLANE: &str = "The balance drawing appears when the plane can be shaped.";
pub const BALANCE_LEGEND: &str = "The plane from the side, nose to the left. The mark is its centre of mass, \
     the tick where the lift acts in the glide.";
pub const BALANCE_NO_FLIGHT: &str = "This shape has no lift, so it has no balance.";
pub const BALANCE_WAITS: &str = "Let go of the slider to see the balance of this shape.";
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
/// On a phone, where the row is short.
pub const OTHER_SIDE_SHORT: &str = "Flip";
pub const FLAPS_SHORT: &str = "Flaps";
pub const NEAREST_SHORT: &str = "Use grey line";
pub const OTHER_SIDE_TIP: &str = "The paper on the other side of the line moves.";
pub const NEAREST: &str = "Use the nearest line that works";
pub const NEAREST_TIP: &str = "Moves the fold line onto the grey line.";
pub const LET_GO: &str = "Let go to choose this line.";
pub const LET_GO_SQUARE: &str = "Square to an edge. Let go to choose this line.";
pub const TURN_OVER: &str = "Turn over";
pub const TURN_OVER_TIP: &str = "Turns the paper over, to fold on its other side.";
pub const TURNED_OVER: &str = "The paper is turned over: you see its underside.";
pub const FLAPS_TITLE: &str = "The fold moves";
pub const FLAPS_TIP: &str = "Several flaps lie on each other here. Choose which of them the fold moves.";
pub const MEASURE_TITLE: &str = "Distance along the edge";
pub const MEASURE_MOVING: &str = "Point that moves";
pub const MEASURE_TARGET: &str = "Where it lands";
pub const MEASURE_FIRST: &str = "First point";
pub const MEASURE_SECOND: &str = "Second point";
pub const MEASURE_NOTE: &str = "The distance along the yellow edge. Click the number to type it.";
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
pub const BEND_SECOND: &str = "Now a second point. The corner between the two bends.";

/// The word for a short press: a mouse clicks, a finger taps.
fn press(touch: bool) -> &'static str {
    if touch { "Tap" } else { "Click" }
}

pub fn bend_first(touch: bool) -> String {
    format!("{} a point on an edge. Points lie every 5 mm.", press(touch))
}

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

/// The name of a row of the step list, for a player who sees the paper
/// from `side`.
pub fn entry(what: What, side: ViewFrom) -> &'static str {
    let seen = |stored: Direction| Seen::from_stored(stored, side).direction();
    match what {
        What::Crease => "Crease",
        What::Fold(stored) => match seen(stored) {
            Direction::Valley => "Valley fold",
            Direction::Mountain => "Mountain fold",
        },
        What::Pair(stored) => match seen(stored) {
            Direction::Valley => "Valley folds, both sides",
            Direction::Mountain => "Mountain folds, both sides",
        },
    }
}

/// The button that makes a fold the other way: what it becomes, as the
/// player sees it.
pub fn turn(becomes: Seen) -> &'static str {
    match becomes.direction() {
        Direction::Valley => "Make it a valley fold",
        Direction::Mountain => "Make it a mountain fold",
    }
}

/// After the name of the row whose fold has no mirror image, while a new
/// fold with Mirror on is refused for it.
pub const NO_MIRROR_IMAGE: &str = "(no mirror image)";

/// Under the step list while the paper is turned over.
pub const LIST_TURNED_OVER: &str = "Turned over: the folds are named as you see them now.";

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

/// What a tool does, for the tip of its button.
pub fn tool_tip(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => {
            "The fold lays one point onto another. Away from the marked points, a point on an edge is taken by its distance from the end of the edge."
        }
        FoldTool::EdgeToEdge => "The fold lays one edge onto another edge or crease.",
        FoldTool::TwoPoints => "The fold runs through two points.",
        FoldTool::Free => {
            "The fold runs along a line you draw. It snaps to points, and to square with an edge. Hold Alt for a free hand."
        }
    }
}

/// The hint line while a tool is chosen (D18 "Folding by hand"). Short: an
/// upright phone shows two lines of some forty letters.
pub fn tool_hint(tool: FoldTool, touch: bool) -> String {
    let press = press(touch);
    match tool {
        FoldTool::PointToPoint => {
            format!("Drag a point onto another. Or {} one, then the other.", press.to_lowercase())
        }
        FoldTool::EdgeToEdge => "Drag an edge onto another edge or crease.".to_owned(),
        FoldTool::TwoPoints => format!("{press} two points. The fold runs through both."),
        FoldTool::Free => "Drag a line across the paper.".to_owned(),
    }
}

/// The hint line for a blank sheet.
pub fn first_fold(tool: FoldTool, touch: bool) -> String {
    match tool {
        FoldTool::PointToPoint => BLANK_SHEET.to_owned(),
        FoldTool::EdgeToEdge => "A blank sheet. Drag an edge onto another edge.".to_owned(),
        FoldTool::TwoPoints => format!("A blank sheet. {} two points to fold through both.", press(touch)),
        FoldTool::Free => "A blank sheet. Drag a line across it.".to_owned(),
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
pub fn second(tool: FoldTool, touch: bool) -> String {
    let press = press(touch);
    match tool {
        FoldTool::PointToPoint => format!("Now {} the point it folds onto.", press.to_lowercase()),
        FoldTool::EdgeToEdge => {
            format!("Now the edge it folds onto. {press} here again for the next edge at this place.")
        }
        FoldTool::TwoPoints => format!("Now {} the second point.", press.to_lowercase()),
        FoldTool::Free => format!("Now {} where the line ends.", press.to_lowercase()),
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

/// A choice of flaps, in the words of the player who sees the packet from
/// `side`: `run` of the `total` flaps on the moving side of the line, which
/// the engine counts from the top down.
pub fn flaps(run: FlapRun, total: usize, side: ViewFrom) -> String {
    // The flaps above the run, as the player sees the packet.
    let above = match side {
        ViewFrom::Above => run.first,
        ViewFrom::Below => total.saturating_sub(run.first + run.count),
    };
    let below = total.saturating_sub(above + run.count);
    match (above, below, run.count) {
        (0, 0, _) => "All flaps".to_owned(),
        (0, _, 1) => "Top flap".to_owned(),
        (0, _, count) => format!("Top {count} flaps"),
        (_, 0, 1) => "Bottom flap".to_owned(),
        (_, 0, count) => format!("Bottom {count} flaps"),
        (above, _, 1) => format!("Flap {} from the top", above + 1),
        (above, _, count) => format!("Flaps {} to {} from the top", above + 1, above + count),
    }
}

/// A choice of flaps in the list, with the size of the paper it moves: two
/// flaps at one place differ by it, "the small tip" from "the large flap".
pub fn flap_choice(run: FlapRun, total: usize, side: ViewFrom, area: f64) -> String {
    format!("{}: {:.0} cm²", flaps(run, total, side), area * 1e4)
}

/// Under the field of a measure that could not read what the player typed.
pub fn not_a_number(typed: &str) -> String {
    format!("\u{201c}{typed}\u{201d} is no number. Type a distance such as 50 or 50,5 mm.")
}

/// A measured point: how far along its edge it lies.
pub fn measured(length: f64) -> String {
    format!("{:.1} mm along the yellow edge.", length * 1000.0)
}

/// The folds that cannot open, by their rows in the step list.
pub fn stay_shut(rows: &[usize]) -> String {
    let rows: Vec<String> = rows.iter().map(usize::to_string).collect();
    match rows.as_slice() {
        [] => String::new(),
        [row] => format!("The fold of step {row} stays shut: a later fold holds it."),
        [first @ .., last] => {
            format!("The folds of steps {} and {last} stay shut: later folds hold them.", first.join(", "))
        }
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
/// `lone` is the row of the step list with the first fold that has no
/// mirror image, where the paper is not symmetric.
pub fn refusal(why: &Why, tool: FoldTool, nearest: bool, lone: Option<usize>) -> String {
    match why {
        Why::Fold(error) if nearest => format!("{} The grey line works.", refused_fold(error, tool)),
        Why::Fold(error) => refused_fold(error, tool).to_owned(),
        Why::Partner(error) => {
            format!("The mirror image of this fold is refused. {} {WITHOUT_MIRROR}", fold_error(error))
        }
        Why::NoPartner(none) => no_partner(none, lone),
    }
}

fn no_partner(none: &NoPartner, lone: Option<usize>) -> String {
    match (none, lone) {
        (NoPartner::PacketNotSymmetric { .. }, Some(row)) => format!(
            "Step {row} has no mirror image, so the paper is not symmetric. Fold its mirror image first, or \
             switch Mirror off to fold one side only."
        ),
        (NoPartner::PacketNotSymmetric { .. }, None) => {
            format!(
                "The paper is not symmetric at the marked place, so this fold has no mirror image. {WITHOUT_MIRROR}"
            )
        }
        (NoPartner::NoSuchFlaps, _) => format!("No flaps on the other side match this fold. {WITHOUT_MIRROR}"),
        (NoPartner::NotAMirrorImage, _) => {
            format!("This fold moves paper that its mirror image is built on. {WITHOUT_MIRROR}")
        }
        (NoPartner::NoMirrorLine, _) => "The mirror line is no line. Use the centre line.".to_owned(),
        (NoPartner::Refused(error), _) => fold_error(error).to_owned(),
        (NoPartner::OnMirrorLine | NoPartner::OwnMirrorImage, _) => "This fold is its own mirror image.".to_owned(),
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

/// Why a bend line is refused. `lone` is the row of the first fold of the
/// plane that has no mirror image.
pub fn bend_refusal(why: &BendWhy, row: impl Fn(usize) -> usize, lone: Option<usize>) -> String {
    match why {
        BendWhy::Line(error) => fold_error(error).to_owned(),
        BendWhy::NoPartner(none) => no_partner(none, lone),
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
        ShapeError::BendCollides { .. } => "This pushes a bent corner through paper. Remove the bend first.".to_owned(),
        ShapeError::BendCrosses { .. } => {
            "A bend runs across this fold, so the fold cannot move. Remove the bend first.".to_owned()
        }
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
