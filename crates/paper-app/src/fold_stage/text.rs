//! Text of the fold screen (D18 "Words").

use paper_fold::{
    Asymmetry, Direction, FoldError, LandmarkKind, NoPartner, PairError, ReverseWay, ShapeError, Unaligned, ViewFrom,
    WhyNoSpine,
};

use super::align::{Image, Mover, Said};
use super::propose::{FlapRun, Kind, Move, NotHere, Why};
use super::reopen::Opener;
use super::settle::Dropped;
use super::shaping::BendWhy;
use super::steps::{Held, Made, Role, Seen, What};
use super::{FoldTab, FoldTool};
use crate::ui::text::{fold_error, no_spine, shape_error, unaligned};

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
pub const PATTERN_OPEN_TIP: &str = "Opens the crease pattern large.";
pub const PATTERN_CLOSE_TIP: &str = "Back to the paper. Key: Escape.";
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
/// The same while a dot on the plane is held (D128).
pub const BALANCE_WAITS_FOR_THE_DOT: &str = "Let go to see the balance of this shape.";
pub const MASS_FROM_NOSE: &str = "Behind the nose";

pub const UNDO: &str = "Undo. Key: Ctrl+Z.";
pub const REDO: &str = "Redo. Keys: Ctrl+Shift+Z, Ctrl+Y.";

pub const TOOL: &str = "Choose the fold line by";
pub const KIND: &str = "The line makes a";
pub const MIRROR: &str = "Mirror";
pub const MIRROR_TIP: &str = "On: each fold is made on both sides of the mirror line, as one step.";
pub const CANCEL: &str = "Cancel";
pub const COMMIT_TIP: &str = "Makes the fold shown. Key: Enter.";
pub const CANCEL_TIP: &str = "Lets go of the line shown. Key: Escape.";
/// The tip of every other free button while a list is open (D88).
pub const LIST_OPEN: &str = "Choose from the open list first, or press beside it to close it.";
pub const OTHER_SIDE: &str = "Other side";
pub const NEAREST_SHORT: &str = "Use grey line";
pub const OTHER_SIDE_TIP: &str = "The paper on the other side of the line moves.";
/// The button of the list "What the line does" (D56, D89): named after the
/// two moves a player looks for, not after the move the line makes.
pub const MOVES_BUTTON: &str = "Other folds";
pub const FLAPS: &str = "Flaps";
/// Why "Flaps" is off.
pub const ONE_FLAP: &str = "Only one flap lies on this side of the line.";
/// Why "Fold" is off for a refused line.
pub const NO_FOLD: &str = "This line does not fold: the hint line says why.";
/// Why "Other side" is off for a crease.
pub const CREASE_NO_SIDE: &str = "A crease moves no paper, so it has no side that moves.";
/// The tips of the buttons of the narrow row that open the tools and the
/// kinds of line.
pub const TOOL_MENU_TIP: &str = "How you choose the fold line. Keys: 1 to 5.";
pub const KIND_MENU_TIP: &str = "What the line makes: a valley fold, a mountain fold or a crease. Keys: V, M, C.";
pub const BEND_TIP: &str = "Bends the corner shown. Key: Enter.";
/// Why the buttons of a refused bend line are off.
pub const NO_BEND: &str = "This line does not bend: the hint line says why.";
/// Why "Bend" and "Other side" are off before a bend line is chosen.
pub const BEND_NEEDS_A_LINE: &str = "Pick two points on the edges of the plane first.";
pub const NEAREST: &str = "Use the nearest line that works";
pub const NEAREST_TIP: &str = "Moves the fold line onto the grey line.";
/// Why "Use the nearest line that works" is off: the line folds, or no
/// line near it does.
pub const NEAREST_NOT_NEEDED: &str = "This line folds as it is.";
pub const NEAREST_NONE: &str = "No line near this one folds.";
pub const LET_GO: &str = "Let go to choose this line.";
/// While a point of "Point to point" is carried onto a line (D121), in
/// the folder's words: what lands where, then that letting go keeps the
/// line and `button` makes it. `through` is what the line runs through
/// once it snapped to a yellow dot. A crease moves no paper: for it the
/// point would land there.
pub fn carry_lands(corner: bool, crease: bool, through: Option<LandmarkKind>, kind: Kind, button: &str) -> String {
    let what = if corner { "corner" } else { "point" };
    let onto = if crease { "the crease" } else { "the edge" };
    let lands = match kind {
        Kind::Crease => format!("The {what} would land on {onto}."),
        Kind::Valley | Kind::Mountain => format!("The {what} lands on {onto}."),
    };
    let line = if kind == Kind::Crease { "crease" } else { "fold" };
    let held = |kind: LandmarkKind| match kind {
        LandmarkKind::SheetCorner => "a corner",
        LandmarkKind::CreaseEnd => "the end of a crease",
        LandmarkKind::CreaseCrossing => "a crossing of creases",
        LandmarkKind::EdgeMidpoint => "the middle of an edge",
        LandmarkKind::CreaseMidpoint => "the middle of a crease",
    };
    let snaps = match through {
        Some(mark) => format!("The {line} runs through {}, marked yellow.", held(mark)),
        None => "It snaps to the yellow dots.".to_owned(),
    };
    format!("{lands} {snaps} Let go to keep the line; \u{201c}{button}\u{201d} makes it.")
}
pub const LET_GO_SQUARE: &str = "Square to an edge. Let go to choose this line.";
pub const TURN_OVER: &str = "Turn over";
pub const TURN_OVER_TIP: &str = "Turns the paper over, to fold on its other side.";
pub const TURNED_OVER: &str = "The paper is turned over: you see its underside.";
pub const FLAPS_TITLE: &str = "The fold moves";
pub const MOVES_TITLE: &str = "What the line does";
/// The title of the list of moves while no line waits, or the line is a
/// crease: each entry then says what it needs (request 160).
pub const MOVES_TITLE_NO_LINE: &str = "What a fold line can do";
/// After the hint of a tuck or reverse fold that waits: the preview cannot
/// show paper under paper, so it draws the outline of that part dashed.
pub const DASHED_UNDER: &str = "Dashed: under other paper.";
pub const MOVES_TIP: &str = "Lay the flap on top, tuck it under the layers above it, turn its tip inside out \
     (a reverse fold), or open it and press it flat (a squash). Key: T.";
/// Under a tuck or a reverse fold of the step list that the engine does
/// not fold the other way.
pub const TURN_REFUSED: &str = "Made the other way, this step does not fold.";
pub const FLAPS_TIP: &str = "Several flaps lie on each other here. Choose which of them the fold moves.";
pub const MEASURE_MOVING: &str = "Point that moves";
pub const MEASURE_TARGET: &str = "Where it lands";
pub const MEASURE_FIRST: &str = "First point";
pub const MEASURE_SECOND: &str = "Second point";
pub const MEASURE_NOTE: &str = "The distance along the yellow edge. Click the number to type it.";
pub const DISCARD: &str = "Fold here";
pub const KEEP: &str = "Keep them";

pub const NOTHING_OPENS: &str = "No fold of this plane opens.";
/// The line under the tools of the Shape step (rows 102, 103, request
/// 162). The sliders stand under the title "Shape", of the left panel or of
/// the sheet's tab. A mouse brings the dot of a fold out by pointing near
/// it; a finger cannot point, so the dots show all the time (D128).
pub fn shape_action(touch: bool) -> String {
    if touch {
        "Drag a dot on the plane, or a slider under Shape, to open a fold: the fold shows in yellow.".to_owned()
    } else {
        "Point at a fold of the plane and drag the dot that shows, or a slider under Shape: the fold shows in yellow."
            .to_owned()
    }
}
pub fn bend_action(touch: bool) -> String {
    format!("{} two points on the edges of the plane: the corner beyond the line bends.", press(touch))
}
pub const ANGLE_NOTE: &str = "180° is pressed flat, as folded.";
pub const BOTH_SIDES: &str = "Both sides alike";
pub const BOTH_SIDES_TIP: &str = "Off: each side has its own slider, for a plane that is bent on purpose.";
pub const ADD_BEND: &str = "Bend a corner";
pub const ADD_BEND_TIP: &str = "Mark a line on the plane. The paper beyond the line bends up or down a little. Key: B.";
pub const BEND_IT: &str = "Bend";
/// "Flaps" of a bend line, and the title of the list it opens.
pub const BEND_FLAPS_TIP: &str = "Several flaps lie on each other here. Choose which of them the bend moves.";
pub const BEND_FLAPS_TITLE: &str = "The bend moves";
/// Why "Bend a corner" is off.
pub const BEND_NEEDS_A_PLANE: &str = "The plane does not fold: a corner can be bent once it does.";
pub const REMOVE_BEND: &str = "Remove this bend";
pub const BEND_SECOND: &str = "Now a second point. The corner between the two bends.";

/// The word for a short press: a mouse clicks, a finger taps.
fn press(touch: bool) -> &'static str {
    if touch { "Tap" } else { "Click" }
}

/// The hint line after a click or tap that met no paper of the plane (D114).
pub fn bend_beside(touch: bool) -> String {
    format!("That is beside the plane. {} a point on an edge of the plane.", press(touch))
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

/// Where the player finds the step list that numbers the steps a text
/// names: beside it in the Fold step, or there while in the Shape step,
/// which lists no steps (request 164).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepsListed {
    Here,
    InTheFoldStep,
}

impl StepsListed {
    /// Step `row`, in words that say where its number comes from.
    fn step(self, row: usize) -> String {
        match self {
            StepsListed::Here => format!("Step {row}"),
            StepsListed::InTheFoldStep => format!("Step {row} of the Fold step"),
        }
    }
}

/// The hint line for a program with a step that the engine refuses. `row`
/// is the step's row in the step list, found as `listed` says; `opener`
/// says what the step opens, if it opens a tip.
pub fn cannot_fold(row: usize, listed: StepsListed, error: &FoldError, opener: Option<Opener>) -> String {
    format!("{} cannot be folded. {}", listed.step(row), stale_step(error, opener))
}

/// Why a step of the list does not fold: after a change to an earlier
/// step, or in a plane read from a file. The shell's words for a line that
/// is no line tell the player to pick other points; nobody is picking. A
/// reverse fold or squash whose place to open is gone says so, not what a
/// new line needs (D113).
pub fn stale_step(error: &FoldError, opener: Option<Opener>) -> String {
    match (error, opener) {
        (FoldError::LineUndefined | FoldError::LineMissesPaper, _) => {
            "The line of this step is not on the paper.".to_owned()
        }
        (
            FoldError::NoSpine { why: why @ (WhyNoSpine::NoFold | WhyNoSpine::Several), candidates, .. },
            Some(opener),
        ) => {
            let what = match (opener, why) {
                (Opener::Reverse, WhyNoSpine::Several) => {
                    "The tip of this reverse fold now opens at more than one fold"
                }
                (Opener::Reverse, _) => "This reverse fold opened its tip at a fold that is no longer where it was",
                (Opener::Squash, WhyNoSpine::Several) => {
                    "This step opens the flap of a squash, and its tip now opens at more than one fold"
                }
                (Opener::Squash, _) => "This step opens the flap of a squash, at a fold that is no longer where it was",
            };
            let then = if candidates.is_empty() {
                "Undo that change, or delete the step."
            } else {
                "Choose the place again, or delete the step."
            };
            format!("{what}: an earlier step changed. {then}")
        }
        (other, _) => fold_error(other).to_owned(),
    }
}

/// What a step makes as the player sees it from `side`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeenMade {
    Fold(Direction),
    Tuck(Direction),
    Reverse(ReverseWay),
}

fn seen_made(made: Made, side: ViewFrom) -> SeenMade {
    let seen = |stored: Direction| Seen::from_stored(stored, side).direction();
    match made {
        Made::Fold(stored) => SeenMade::Fold(seen(stored)),
        Made::Tuck(stored) => SeenMade::Tuck(seen(stored)),
        Made::Reverse(way) => SeenMade::Reverse(way),
    }
}

/// The name of a row of the step list, for a player who sees the paper
/// from `side`. A tuck is most often a valley fold; only a mountain tuck
/// says its direction.
pub fn entry(what: What, side: ViewFrom) -> &'static str {
    use Direction::{Mountain, Valley};
    use ReverseWay::{Inside, Outside};
    match what {
        What::Crease => "Crease",
        What::One(made) => match seen_made(made, side) {
            SeenMade::Fold(Valley) => "Valley fold",
            SeenMade::Fold(Mountain) => "Mountain fold",
            SeenMade::Tuck(Valley) => "Tuck",
            SeenMade::Tuck(Mountain) => "Mountain tuck",
            SeenMade::Reverse(Inside) => "Inside reverse fold",
            SeenMade::Reverse(Outside) => "Outside reverse fold",
        },
        What::Pair(made) => match seen_made(made, side) {
            SeenMade::Fold(Valley) => "Valley folds, both sides",
            SeenMade::Fold(Mountain) => "Mountain folds, both sides",
            SeenMade::Tuck(Valley) => "Tucks, both sides",
            SeenMade::Tuck(Mountain) => "Mountain tucks, both sides",
            SeenMade::Reverse(Inside) => "Inside reverse folds, both sides",
            SeenMade::Reverse(Outside) => "Outside reverse folds, both sides",
        },
    }
}

/// The button that makes a step the other way: what it `becomes`, as the
/// player sees it from `side`.
pub fn turn(becomes: Made, side: ViewFrom) -> &'static str {
    use Direction::{Mountain, Valley};
    match seen_made(becomes, side) {
        SeenMade::Fold(Valley) => "Make it a valley fold",
        SeenMade::Fold(Mountain) => "Make it a mountain fold",
        SeenMade::Tuck(Valley) => "Make it a valley tuck",
        SeenMade::Tuck(Mountain) => "Make it a mountain tuck",
        SeenMade::Reverse(ReverseWay::Inside) => "Make it an inside reverse fold",
        SeenMade::Reverse(ReverseWay::Outside) => "Make it an outside reverse fold",
    }
}

/// The name of a move in the list of moves, and on the button that opens
/// it.
pub fn move_name(how: Move) -> &'static str {
    match how {
        Move::Fold => "Plain fold",
        Move::Tuck => "Tuck",
        Move::Reverse(ReverseWay::Inside) => "Inside reverse fold",
        Move::Reverse(ReverseWay::Outside) => "Outside reverse fold",
        Move::Squash => "Squash",
    }
}

/// What a move does, in a few words under its name in the list: where the
/// player first meets the tuck and the reverse fold (D56).
pub fn move_note(how: Move, kind: Kind) -> &'static str {
    match (how, kind) {
        (Move::Fold, Kind::Mountain) => "The flap goes behind all the paper.",
        (Move::Fold, _) => "The flap lands on top of all the paper.",
        (Move::Tuck, Kind::Mountain) => "The flap slides between its paper and the layers behind it.",
        (Move::Tuck, _) => "The flap slides under the layers above it, as into a pocket.",
        (Move::Reverse(ReverseWay::Inside), _) => "The tip of a flap folded in two turns in, between its layers.",
        (Move::Reverse(ReverseWay::Outside), _) => "The tip of a flap folded in two turns out, around its layers.",
        (Move::Squash, _) => "The flap opens and is pressed flat on this line.",
    }
}

/// Why a move is greyed out in the list, in a few words under its name.
/// `kind` is the direction of the line as the player sees it: a mountain
/// tuck goes behind its paper, so it needs layers there.
pub fn not_here(not: &NotHere, how: Move, kind: Kind) -> &'static str {
    match (not, how) {
        (NotHere::NothingAbove, _) if kind == Kind::Mountain => "No layers lie behind the paper of this flap here.",
        (NotHere::NothingAbove, _) => "No layers lie above this flap here.",
        (NotHere::OtherWay, Move::Reverse(ReverseWay::Inside)) => "This line makes only the outside one.",
        (NotHere::OtherWay, _) => "This line makes only the inside one.",
        // What each move needs, while no line waits (request 160).
        (NotHere::NoLine, Move::Fold) => "Every fold line makes it: draw one on the paper.",
        (NotHere::NoLine, Move::Tuck) if kind == Kind::Mountain => {
            "Draw a line across a flap with layers behind it first."
        }
        (NotHere::NoLine, Move::Tuck) => "Draw a line across a flap with layers above it first.",
        (NotHere::NoLine, Move::Reverse(_)) => "Draw a line across a folded tip first.",
        (NotHere::NoLine, Move::Squash) => "Draw a line across a flap folded in two first.",
        (NotHere::Crease, _) => "A crease moves no paper. Choose Valley or Mountain.",
        (NotHere::Refused(Why::Fold(FoldError::NoSpine { why, .. })), _) => match why {
            WhyNoSpine::NoFold => "Needs a flap folded in two, the line across its fold.",
            WhyNoSpine::Several => "The tip can open at more than one fold.",
            WhyNoSpine::HeldShut => "A flap holds the tip shut.",
            WhyNoSpine::LooseLayer => "A loose layer lies inside the tip.",
            WhyNoSpine::SideNotHeld => "Part of the tip hangs on no paper beyond the line.",
        },
        (NotHere::Refused(Why::Fold(FoldError::PassesThrough { .. })), Move::Tuck) => {
            "The flap would pass through paper."
        }
        (NotHere::Refused(Why::Fold(FoldError::PassesThrough { .. })), _) => "The tip would pass through paper.",
        (NotHere::Refused(Why::Fold(FoldError::Blocked { .. })), _) => "Other paper is in the way.",
        (NotHere::Refused(Why::Fold(_)), _) => "Not along this line.",
        (NotHere::Refused(Why::Partner(_) | Why::NoPartner(_)), _) => "Its mirror image does not fold.",
        (NotHere::Refused(Why::JoinedFlaps), _) => "Other paper is joined to the flap here.",
    }
}

/// The words for the refusals that only a tuck or a reverse fold meets: a
/// flap through paper, and a tip that does not open at one spine (D110).
fn move_refused(error: &FoldError, how: Move) -> &'static str {
    match (error, how) {
        // The fold screen marks the spines, and the player chooses (D113).
        (FoldError::NoSpine { why: WhyNoSpine::Several, .. }, _) => SEVERAL_SPINES,
        (FoldError::NoSpine { why, .. }, _) => no_spine(*why),
        (_, Move::Tuck) => "To slide under the layers above, the flap would pass through the marked paper.",
        (_, Move::Reverse(_)) => "The tip would pass through the marked paper.",
        (_, Move::Squash) => "The opened flap would pass through the marked paper.",
        (_, Move::Fold) => fold_error(error),
    }
}

/// After the reason for a refused move: another move that works for the
/// line. `button` is the label of the button that opens the list.
pub fn instead(works: Move, button: &str) -> String {
    let name = match works {
        Move::Fold => "A plain fold",
        Move::Tuck => "A tuck",
        Move::Reverse(ReverseWay::Inside) => "An inside reverse fold",
        Move::Reverse(ReverseWay::Outside) => "An outside reverse fold",
        Move::Squash => "A squash",
    };
    format!("{name} works here: press “{button}” and choose it.")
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

pub const fn tool(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "Point to point",
        FoldTool::EdgeToEdge => "Edge to edge",
        FoldTool::TwoPoints => "Two points",
        FoldTool::Align => "Align",
        FoldTool::Free => "Free",
    }
}

/// The name of every tool, in the order of `FoldTool::ALL`.
pub const TOOLS: [&str; 5] = {
    let mut names = [""; 5];
    let mut at = 0;
    while at < FoldTool::ALL.len() {
        names[at] = tool(FoldTool::ALL[at]);
        at += 1;
    }
    names
};

pub const fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Valley => "Valley",
        Kind::Mountain => "Mountain",
        Kind::Crease => "Crease",
    }
}

/// The name of every kind of line, in the order of `Kind::ALL`.
pub const KINDS: [&str; 3] = {
    let mut names = [""; 3];
    let mut at = 0;
    while at < Kind::ALL.len() {
        names[at] = kind(Kind::ALL[at]);
        at += 1;
    }
    names
};

pub fn kind_tip(kind: Kind) -> &'static str {
    match kind {
        Kind::Valley => "Valley fold: the flap comes up toward you. Drawn dashed. Key: V.",
        Kind::Mountain => "Mountain fold: the flap goes down behind. Drawn dash-dot. Key: M.",
        Kind::Crease => "Crease: fold and unfold again. Leaves a guide line to fold to. Key: C.",
    }
}

/// What a tool does, for the tip of its button, with its key.
pub fn tool_tip(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => {
            "The fold lays one point onto another: it runs halfway between them. A point dragged onto an edge or a crease lands on it there, and snaps where the fold runs through a corner. Clicked, a point on an edge is taken by its distance from the end of the edge. Key: 1."
        }
        FoldTool::EdgeToEdge => "The fold lays one edge onto another edge or crease. Key: 2.",
        FoldTool::TwoPoints => "The fold runs through two points. Key: 3.",
        FoldTool::Align => {
            "Two picks fix the fold. Click a point: the fold passes through it. Click a line: the fold crosses it square. Drag a point onto a line, or a line onto a point: what you drag moves onto the other. Key: 4."
        }
        FoldTool::Free => {
            "The fold runs along a line you draw. It snaps to points, and to square with an edge. Hold Alt for a free hand. Key: 5."
        }
    }
}

/// The button of the advanced tools (D112), while a basic tool is in force.
pub const ADVANCED: &str = "Advanced";
/// Every label of the button of the advanced tools: it is as wide as the
/// widest (D88).
pub const ADVANCED_LABELS: [&str; 3] = [ADVANCED, tool(FoldTool::Align), tool(FoldTool::Free)];
pub const ADVANCED_TIP: &str = "Two more ways to choose the fold line: Align, by points and lines it meets, and \
     Free, drawn by hand. Keys: 4, 5.";
/// The title of the list of the advanced tools.
pub const ADVANCED_TITLE: &str = "More ways to choose the line";
/// The names of the advanced tools, in the order of `FoldTool::ADVANCED`.
pub const ADVANCED_TOOLS: [&str; 2] = [tool(FoldTool::ADVANCED[0]), tool(FoldTool::ADVANCED[1])];

/// What the active tool does with the kind of line chosen, in the words of
/// the action: the line under the tools (row 95). Short: an upright phone
/// shows two lines of some fifty letters.
pub fn tool_action(tool: FoldTool, kind: Kind) -> &'static str {
    match (tool, kind == Kind::Crease) {
        // The drag onto an edge or a crease (D121) is said here: the note
        // is the only line that speaks before the first press (D116).
        (FoldTool::PointToPoint, false) => {
            "Pick a point, then where it lands, or drag it onto an edge or a crease: the paper folds to lay it there."
        }
        (FoldTool::PointToPoint, true) => {
            "Pick a point, then where it would land, or drag it onto an edge or a crease: the crease runs halfway between them."
        }
        (FoldTool::EdgeToEdge, false) => {
            "Pick an edge, then the edge or crease it should lie on, or drag the edge onto it."
        }
        (FoldTool::EdgeToEdge, true) => {
            "Pick an edge, then the edge or crease it would lie on, or drag the edge onto it: the crease runs between."
        }
        (FoldTool::TwoPoints, false) => "Pick two points, or drag from one to the other: the fold runs through both.",
        (FoldTool::TwoPoints, true) => "Pick two points, or drag from one to the other: the crease runs through both.",
        (FoldTool::Free, false) => "Draw a line across the paper: the fold runs along it.",
        (FoldTool::Free, true) => "Draw a line across the paper: the crease runs along it.",
        (FoldTool::Align, _) => {
            "Pick twice: a point the fold passes through, a line it crosses square, or drag a point onto a line."
        }
    }
}

/// After the hint of a point-to-point line whose two points the player may
/// have meant as the ends of the line (row 95).
pub const THROUGH_INSTEAD: &str = "For a line through both points, use Two points.";

/// The hint line while the first thing is dragged and nothing is aimed at.
pub fn drag_on(tool: FoldTool) -> &'static str {
    match tool {
        FoldTool::PointToPoint => "Drag onto a second point, a crease or an edge.",
        FoldTool::TwoPoints => "Drag onto a second point.",
        FoldTool::EdgeToEdge => "Drag onto a second edge or crease.",
        FoldTool::Free => "Drag on to draw the line.",
        FoldTool::Align => ALIGN_DRAG,
    }
}

/// The hint line while "Align" drags a point or a line (D112).
pub const ALIGN_DRAG: &str = "Let go on a line to lay the point onto it, or on a point to lay the line onto it.";

/// What the first action of "Align" fixed, and what may follow: only the
/// actions that make a pair with it (D112).
pub fn align_half(first: &Said, touch: bool) -> String {
    let press = press(touch).to_lowercase();
    match first {
        Said::Through(_) => {
            format!(
                "The fold goes through this point. One more: {press} an edge or a crease, or drag a point onto one."
            )
        }
        Said::Square(_) => {
            format!("The fold crosses this line square. One more: {press} a point, or drag a point onto another line.")
        }
        Said::Onto { moves: Mover::Point, .. } => {
            format!(
                "This point lands on this line. One more: {press} a point or a line, or drag another point onto a line."
            )
        }
        Said::Onto { moves: Mover::Line, .. } => {
            format!(
                "This line passes through this point. One more: {press} a point or a line, or drag another point onto a line."
            )
        }
    }
}

/// While the lines of a pair wait for the player to take one (D112).
pub fn align_choose(lines: usize, touch: bool) -> String {
    if touch {
        format!("{lines} lines fit both picks. Tap one to make it bold, then tap it again to take it.")
    } else {
        format!("{lines} lines fit both picks. Click the one you want, or press 4 for the next and Enter.")
    }
}

/// While an aligned line that no longer lands where it did is chosen again.
/// `image` is what becomes of the next step with the bold line: where it
/// is the step's mirror image and that line has none, the hint says why
/// and what follows.
pub fn align_again(lines: usize, touch: bool, image: &Image) -> String {
    let choose = match (lines, touch) {
        (1, _) => format!("{} the line to take it for this step.", press(touch)),
        (_, true) => format!("{lines} lines fit: tap one to make it bold, then tap it again to take it for this step."),
        (_, false) => format!("{lines} lines fit: click the one you want for this step, or press 4 and Enter."),
    };
    match image {
        Image::Kept(none) => format!(
            "{choose} Its mirror image is not made with it: {}. The next step keeps its own line; if it no longer \
             fits, choose it again by itself.",
            no_image(none)
        ),
        Image::Unrelated | Image::Made(_) => choose,
    }
}

/// Why a line chosen again has no mirror image, as a clause.
fn no_image(refused: &PairError) -> &'static str {
    let none = match refused {
        PairError::First(_) => return "the fold of this line is refused",
        PairError::Partner { .. } => return "the fold of its mirror image is refused",
        PairError::NoPartner(none) => none,
    };
    match none {
        NoPartner::PacketNotSymmetric { .. } => "the paper is not symmetric here",
        NoPartner::NoSuchFlaps => "no flaps on the other side match this line",
        NoPartner::NotAMirrorImage => "no single fold makes it on the paper as this line leaves it",
        NoPartner::NoneFound => "the program found no single fold that makes it",
        NoPartner::NoMirrorLine => "the mirror line is no line",
        NoPartner::Refused(_) => "the fold of this line is refused",
        NoPartner::OnMirrorLine | NoPartner::OwnMirrorImage => "this line is its own mirror image",
    }
}

/// Why the engine finds no line for two actions of "Align" (D112).
pub fn align_refused(why: &FoldError) -> &'static str {
    match why {
        FoldError::Unaligned(why) => unaligned(*why),
        _ => unaligned(Unaligned::NoLine),
    }
}

/// The button that chooses an aligned line again.
pub const CHOOSE_AGAIN: &str = "Choose the line again";
pub const CHOOSE_PLACE_AGAIN: &str = "Choose the place again";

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
        FoldTool::Align => ALIGN_DRAG.to_owned(),
    }
}

/// The button that makes the line shown: `both` for a fold with its
/// mirror image.
pub const fn commit(kind: Kind, both: bool) -> &'static str {
    match (kind, both) {
        (Kind::Crease, false) => "Crease",
        (Kind::Crease, true) => "Crease both sides",
        (_, false) => "Fold",
        (_, true) => "Fold both sides",
    }
}

/// Every label of the button that makes the line shown, of one step and of
/// a mirrored pair: the button is as wide as the widest (D88).
pub const COMMITS: [&str; 6] = {
    let mut labels = [""; 6];
    let mut at = 0;
    while at < Kind::ALL.len() {
        labels[2 * at] = commit(Kind::ALL[at], false);
        labels[2 * at + 1] = commit(Kind::ALL[at], true);
        at += 1;
    }
    labels
};

/// The hint line while a line waits for its button, `both` with its mirror
/// image. Short: a phone shows some fifty letters of it.
pub fn waiting(kind: Kind, how: Move, both: bool) -> &'static str {
    let one = !both;
    match (kind, how) {
        (Kind::Crease, _) if one => "A guide line. Not creased yet.",
        (Kind::Crease, _) => "A guide line on both sides. Not creased yet.",
        (Kind::Valley, Move::Fold) if one => "A valley fold. Not folded yet.",
        (Kind::Mountain, Move::Fold) if one => "A mountain fold. Not folded yet.",
        (Kind::Valley, Move::Fold) => "A valley fold on both sides. Not folded yet.",
        (Kind::Mountain, Move::Fold) => "A mountain fold on both sides. Not folded yet.",
        (Kind::Valley, Move::Tuck) if one => "A tuck. Not folded yet.",
        (Kind::Mountain, Move::Tuck) if one => "A mountain tuck. Not folded yet.",
        (Kind::Valley, Move::Tuck) => "Tucks on both sides. Not folded yet.",
        (Kind::Mountain, Move::Tuck) => "Mountain tucks on both sides. Not folded yet.",
        (_, Move::Reverse(ReverseWay::Inside)) if one => "An inside reverse fold. Not folded yet.",
        (_, Move::Reverse(ReverseWay::Outside)) if one => "An outside reverse fold. Not folded yet.",
        (_, Move::Reverse(ReverseWay::Inside)) => "Inside reverse folds, both sides. Not folded yet.",
        (_, Move::Reverse(ReverseWay::Outside)) => "Outside reverse folds, both sides. Not folded yet.",
        (_, Move::Squash) if one => "A squash. Not folded yet.",
        (_, Move::Squash) => "Squashes on both sides. Not folded yet.",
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

/// The folds that cannot open, by their rows in the step list, with why:
/// one sentence for those that later folds hold, and one for each reverse
/// fold and each fold a reverse fold holds. `row` gives the row of a step.
/// The Shape step says them, which lists no steps: the numbers are those
/// of the Fold step's list (request 164).
pub fn stay_shut(shut: &[(usize, Held)], row: impl Fn(usize) -> usize) -> Vec<String> {
    let later: Vec<String> =
        shut.iter().filter(|(_, held)| *held == Held::Later).map(|(row, _)| row.to_string()).collect();
    let later = match later.as_slice() {
        [] => None,
        [one] => Some(format!("The fold of step {one} of the Fold step stays shut: a later fold holds it.")),
        [first @ .., last] => Some(format!(
            "The folds of steps {} and {last} of the Fold step stay shut: later folds hold them.",
            first.join(", ")
        )),
    };
    let step = |row: usize| StepsListed::InTheFoldStep.step(row);
    let reverse = shut.iter().filter_map(|&(at, held)| match held {
        Held::Later => None,
        Held::Reverse(ReverseWay::Inside) => Some(format!(
            "{} is an inside reverse fold: its tip is caught between the layers, so it stays shut.",
            step(at)
        )),
        Held::Reverse(ReverseWay::Outside) => {
            Some(format!("{} is an outside reverse fold: its tip wraps around the layers, so it stays shut.", step(at)))
        }
        Held::ByReverse(by) => {
            Some(format!("In the Fold step, the reverse fold of step {} holds the fold of step {at} shut.", row(by)))
        }
    });
    later.into_iter().chain(reverse).collect()
}

/// The question before a fold at an earlier step takes `later` steps away.
pub fn discard(later: usize) -> String {
    match later {
        1 => "A fold here replaces the step that comes after it. Undo brings it back.".to_owned(),
        _ => format!("A fold here replaces the {later} steps that come after it. Undo brings them back."),
    }
}

const WITHOUT_MIRROR: &str = "Switch Mirror off to fold one side only.";

/// What the player does where no single fold makes the mirror image (D112).
const EACH_SIDE_ALONE: &str = "Switch Mirror off and fold each side by itself.";

/// A fold refused by the engine, for the line a tool made with the move
/// `how`. The shell's words for a line that is no line speak of two points;
/// two edges that lie on one line need their own.
fn refused_fold(error: &FoldError, tool: FoldTool, how: Move) -> &'static str {
    match (error, tool) {
        (FoldError::LineUndefined, FoldTool::EdgeToEdge) => {
            "These two edges lie on one line, so no fold lays one onto the other. Pick another edge."
        }
        (FoldError::PassesThrough { .. } | FoldError::NoSpine { .. }, _) => move_refused(error, how),
        _ => fold_error(error),
    }
}

/// A line refused because it runs a hair beside the guide line of the step
/// in row `row` of the step list (D71).
pub fn near_guide(row: usize) -> String {
    format!("This line runs a hair beside the guide line of step {row}. Fold along it or clearly away from it.")
}

/// Why a fold is refused. `nearest` says that a line that works is offered.
/// `lone` is the row of the step list with the first fold that has no
/// mirror image, where the paper is not symmetric. `row` turns the position
/// of a step into its row in the step list.
pub fn refusal(
    why: &Why,
    tool: FoldTool,
    how: Move,
    nearest: bool,
    lone: Option<usize>,
    row: impl Fn(usize) -> usize,
) -> String {
    let refused = |error: &FoldError| match error {
        FoldError::NearGuide { guide, .. } => near_guide(row(*guide)),
        _ => refused_fold(error, tool, how).to_owned(),
    };
    match why {
        Why::Fold(error) if nearest => format!("{} The grey line works.", refused(error)),
        Why::Fold(error) => refused(error),
        // An aligned line's mirror image is built on points that the fold
        // itself moves, and the search found no fold through its crease
        // (D112). It did not see every crease, so it does not claim that
        // none exists.
        Why::Partner(FoldError::Unaligned(_)) => {
            format!(
                "The program found no single fold that makes the mirror image of this line: this fold moves the \
                 paper it is built on. {EACH_SIDE_ALONE}"
            )
        }
        Why::Partner(error) => {
            format!("The mirror image of this fold is refused. {} {WITHOUT_MIRROR}", fold_error(error))
        }
        Why::NoPartner(none) => no_partner(none, lone),
        Why::JoinedFlaps => JOINED_FLAPS.to_owned(),
    }
}

/// A squash whose flap cannot be opened alone.
const JOINED_FLAPS: &str =
    "Other paper is joined to this flap, so it does not open alone. Choose other flaps or another line.";

/// A reverse fold or a squash whose tip opens at several spines: the screen
/// marks them, and the player chooses one (D113).
pub const SEVERAL_SPINES: &str = "This tip can open at more than one of its folds. The yellow dots mark them; a number says how many share a dot. \
     Choose one, then Fold.";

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
            format!(
                "No single fold makes the mirror image of this fold: this fold moves paper that the mirror image \
                 crosses. {EACH_SIDE_ALONE}"
            )
        }
        (NoPartner::NoneFound, _) => {
            format!("The program found no single fold that makes the mirror image of this fold. {EACH_SIDE_ALONE}")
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

/// The hint line while a bend line waits for its button. `other_layers`:
/// the line crosses paper that does not bend, which it is not drawn on.
pub fn bend_waiting(bends: usize, other_layers: bool) -> &'static str {
    match (bends, other_layers) {
        (1, true) => "Only the paper with the green line bends. Not bent yet.",
        (1, false) => "The corner beyond this line bends. Not bent yet.",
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

#[cfg(test)]
mod tests {
    use paper_fold::{Location, Mark};
    use paper_geom::DVec2;

    use super::*;

    /// D71: a line a hair beside a guide line is refused with the row of
    /// the step that left the guide line, as the step list shows it.
    #[test]
    fn a_line_beside_a_guide_line_names_the_row_of_its_step() {
        let at = Location { facet: 0, on_sheet: Mark::Point(DVec2::ZERO) };
        let why = Why::Fold(FoldError::NearGuide { guide: 4, at, instead: None });
        let words = refusal(&why, FoldTool::TwoPoints, Move::Fold, true, None, |step| step - 1);
        assert_eq!(
            words,
            "This line runs a hair beside the guide line of step 3. Fold along it or clearly away from it. \
             The grey line works."
        );
    }

    /// Review R32: a refusal claims that no single fold makes the mirror
    /// image only where the engine looked at every fold that could. Where
    /// it skipped one whose crease it could not see, or found the mirrored
    /// construction refused, it says that the program found none.
    #[test]
    fn a_refusal_claims_no_fold_only_where_the_engine_checked_them_all() {
        let words = |why: Why| refusal(&why, FoldTool::TwoPoints, Move::Fold, false, None, |step| step);
        let checked = words(Why::NoPartner(NoPartner::NotAMirrorImage));
        assert!(checked.starts_with("No single fold makes the mirror image"), "{checked}");
        for why in [Why::NoPartner(NoPartner::NoneFound), Why::Partner(FoldError::Unaligned(Unaligned::NoLine))] {
            let said = words(why);
            assert!(said.starts_with("The program found no single fold"), "{said}");
            assert!(said.ends_with(EACH_SIDE_ALONE), "{said}");
        }
        assert_eq!(
            no_image(&PairError::NoPartner(NoPartner::NoneFound)),
            "the program found no single fold that makes it",
            "the clause for a line chosen again"
        );
    }
}
