//! Text of the fold screen (D18 "Words").

use paper_fold::Direction;

use super::{FoldTab, FoldTool};

pub const CREASE_PATTERN: &str = "Crease pattern";
pub const STEPS: &str = "Steps";
pub const SHEET: &str = "Sheet";
pub const BALANCE: &str = "Balance";
pub const SHAPE: &str = "Shape";

pub const SIZE: &str = "Size";
pub const PAPER: &str = "Paper";
pub const MASS: &str = "Mass";
pub const PANELS: &str = "Panels";

pub const BLANK_SHEET: &str = "A blank sheet. Drag a corner onto another point to make the first fold.";
pub const CREASE: &str = "Crease";
pub const UNFOLDED: &str = "Unfolded sheet";
pub const PREVIOUS: &str = "Previous";
pub const NEXT: &str = "Next";
pub const PREVIOUS_TIP: &str = "The paper one step earlier. Key: left arrow.";
pub const NEXT_TIP: &str = "The paper one step later. Key: right arrow.";
pub const CANNOT_FOLD: &str = "cannot be folded";
pub const BALANCE_LATER: &str = "The balance drawing appears here once the flight model reports it.";
pub const NOTHING_OPENS: &str = "No fold of this plane opens.";
pub const SHAPE_HINT: &str = "Drag a slider to open a fold.";
pub const UNDO: &str = "Undo fold";
pub const REDO: &str = "Redo fold";
pub const VALLEY: &str = "Valley";
pub const MOUNTAIN: &str = "Mountain";
pub const VALLEY_TIP: &str = "Valley fold: the flap comes up toward you. Drawn dashed.";
pub const MOUNTAIN_TIP: &str = "Mountain fold: the flap goes down behind. Drawn dash-dot.";

/// Where the walk through the steps stands: `shown` of `total` steps folded.
pub fn progress(shown: usize, total: usize) -> String {
    match shown {
        0 => format!("{UNFOLDED}, before step 1 of {total}"),
        _ => format!("After step {shown} of {total}"),
    }
}

pub fn fold(direction: Direction) -> &'static str {
    match direction {
        Direction::Valley => "Valley fold",
        Direction::Mountain => "Mountain fold",
    }
}

/// The slider of the fold made by step `step` (counted from 0).
pub fn hinge(step: usize) -> String {
    format!("Fold {}", step + 1)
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

/// The hint line while a tool is chosen (D18 "Folding by hand").
pub fn tool_hint(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "Drag a corner onto another point.",
        FoldTool::EdgeToEdge => "Drag an edge onto another edge or crease.",
        FoldTool::TwoPoints => "Click two points. The fold runs through both.",
        FoldTool::Free => "Drag a line across the sheet.",
    }
}
