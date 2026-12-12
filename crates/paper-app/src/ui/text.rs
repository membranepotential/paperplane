//! Text the shell shows and text that more than one screen needs: the top
//! bar, the sheet, the names of planes and steps, and the reasons a plane
//! cannot be folded, shaped or thrown.
//!
//! A screen keeps the text only it shows in a `text.rs` in its own folder,
//! as constants and small functions (D18 "Words"), and reads shared text
//! from here.

use paper_fold::{BuildError, FoldError, FoldFailure, ShapeError, Unaligned, WhyNoSpine};

use crate::graphics::Graphics;
use crate::plane::{Changes, Origin, Source, Start};
use crate::state::Step;
use crate::ui::room::TooSmall;
use crate::ui::widgets::Unit;

pub const APP_NAME: &str = "Paperplane";
pub const GALLERY: &str = "Choose a plane";
pub const MENU: &str = "Menu";
pub const ABOUT: &str = "About Paperplane";
pub const CLOSE: &str = "Close";
pub const DISMISS: &str = "Dismiss";
/// Shown while the Throw step opens: the program works out how the plane flies.
pub const ONE_MOMENT: &str = "One moment: getting the plane ready to fly.";
pub const CREDITS: &str = "Credits";

/// What shows in place of the screens on a screen too small for them
/// (D111), and what the player can do about it.
pub fn too_small(why: TooSmall) -> &'static str {
    match why {
        TooSmall::Window => "Make the window larger: Paperplane needs more room.",
        TooSmall::OnItsSide => "Turn the phone upright: Paperplane needs more room.",
        TooSmall::Screen => "Paperplane needs a larger screen or window.",
    }
}
/// A plane's main action on its page (D86).
pub const OPEN_PLANE: &str = "Open this plane";

/// Asked before the plane `chosen` replaces the plane in work, `mine`,
/// which has unsaved changes (D87), such as "“Blank A4 sheet” has changes
/// to its folds and its shape that are not saved. If you open “Classic
/// dart” now, they are lost."
pub fn replace_plane(mine: &str, chosen: &str, changes: Changes) -> String {
    let parts: Vec<&str> = [(changes.paper, "its paper"), (changes.folds, "its folds"), (changes.shape, "its shape")]
        .into_iter()
        .filter_map(|(changed, part)| changed.then_some(part))
        .collect();
    let changes = match parts.as_slice() {
        [] => "changes".to_owned(),
        [one] => format!("changes to {one}"),
        [first @ .., last] => format!("changes to {} and {last}", first.join(", ")),
    };
    format!("“{mine}” has {changes} that are not saved. If you open “{chosen}” now, they are lost.")
}
/// The buttons of that question. "Open" goes on with what the page's
/// "Open this plane" began; the question names the plane already.
pub const OPEN: &str = "Open";
pub const SAVE_MINE_FIRST: &str = "Save mine first";
pub const KEEP_MINE: &str = "Keep mine";

/// The menu's entry that ends the program, natively.
pub const QUIT: &str = "Quit Paperplane";
/// Asked before the program quits with unsaved changes to the plane in
/// work `name`. `kept`: the plane in work is kept by itself (D52), so the
/// next start opens it again.
pub fn quit_question(name: &str, kept: bool) -> String {
    if kept {
        format!(
            "Your changes to “{name}” are not saved in My planes. Paperplane keeps them and opens the plane \
             again at the next start; to put them in My planes, choose Save first."
        )
    } else {
        format!(
            "Your changes to “{name}” are not saved. If you quit now, they are lost; to keep them, choose Save first."
        )
    }
}
pub const QUIT_CONFIRM: &str = "Quit";
/// The button of the question after "Quit" could not keep the changes.
pub const QUIT_ANYWAY: &str = "Quit anyway";

/// The program's name and version, such as "Paperplane 0.1.0".
pub fn name_and_version() -> String {
    format!("{APP_NAME} {}", env!("CARGO_PKG_VERSION"))
}

/// What the program draws with, such as "Draws with WebGPU on NVIDIA GeForce
/// GTX 1650." `None` before the graphics adapter is connected.
pub fn draws_with(graphics: Option<&Graphics>) -> String {
    match graphics {
        None => "Connecting to the graphics adapter.".to_owned(),
        Some(Graphics { api, adapter, software }) => {
            let on = if adapter.is_empty() { String::new() } else { format!(" on {adapter}") };
            let without = if *software { ", without the graphics card" } else { "" };
            format!("Draws with {}{on}{without}.", api.name())
        }
    }
}

/// The credit for the font. The SIL Open Font License 1.1 asks that every
/// copy of a program that bundles the font carries the copyright notice and
/// the licence; the About panel shows both, the licence in full on request.
pub const FONT_CREDIT: &str = "Text is set in B612, copyright 2012 The B612 Project Authors \
    (https://github.com/polarsys/b612), used under the SIL Open Font License 1.1.";
/// Where the full licence text is.
pub const FONT_LICENCE_WHERE: &str = "The licence follows in full. The web version also serves it as OFL.txt, \
    and the source code keeps it beside the font files.";
/// The full text of the font's licence, as it ships with the font.
const FONT_LICENCE: &str = include_str!("../../assets/fonts/OFL.txt");

/// The font's licence as paragraphs that wrap to the panel's width: the
/// file breaks its lines at 70 characters and underlines headings with
/// dashes, which a narrow panel would break up again.
pub fn font_licence() -> impl Iterator<Item = String> {
    paragraphs(FONT_LICENCE).into_iter()
}

/// The paragraphs of `text`: runs of lines between blank lines, each joined
/// to one line, without lines that are only dashes. Works for both kinds of
/// line ending, because a checkout may store the file with either.
fn paragraphs(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines
        .split(|line| line.is_empty())
        .map(|paragraph| paragraph.iter().copied().filter(|line| !line.chars().all(|c| c == '-')).collect::<Vec<_>>())
        .filter(|paragraph| !paragraph.is_empty())
        .map(|paragraph| paragraph.join(" "))
        .collect()
}

/// The warning line for a software renderer: what it means and what to try.
pub fn software_warning() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "Your browser draws without the graphics card, so the picture may stutter. \
         Turn on hardware acceleration in the browser's settings, or try another browser."
    } else {
        "Paperplane draws without the graphics card here, so the picture may stutter. \
         Installing the graphics card's driver usually helps."
    }
}
pub const SHEET_GRIP: &str = "Show or hide the panels";
pub const TICK: &str = "✓";
pub const PLAY: &str = "Play";
pub const PAUSE: &str = "Pause";

/// Where a replay stands, such as "2.4 s of 5.1 s".
pub fn time_of(time: f64, duration: f64) -> String {
    format!("{} of {}", Unit::Seconds.format(time), Unit::Seconds.format(duration))
}

/// Shown in place of the program when it cannot draw at all.
/// Said when the program cannot connect to the GPU at the start. `detail`
/// is the renderer's own sentence about it.
pub fn no_graphics(detail: &str) -> String {
    if cfg!(target_arch = "wasm32") {
        format!(
            "Paperplane cannot draw here: this browser offers neither WebGPU nor WebGL2 ({detail}). \
             Reload the page, or try another browser."
        )
    } else {
        format!(
            "Paperplane cannot draw here: it found no graphics card it can draw with ({detail}). \
             Installing the graphics card's driver usually helps."
        )
    }
}

/// Shown while the program connects to the GPU again after losing it.
pub const RECONNECTING: &str = "Reconnecting to the graphics card…";

/// Said when the program lost the GPU and could not connect to it again.
pub fn graphics_gone() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "Paperplane lost the graphics card and cannot reconnect to it. Reload the page to go on."
    } else {
        "Paperplane lost the graphics card and cannot reconnect to it. Start Paperplane again to go on."
    }
}

/// Said when the program stops on a fault of its own (a panic). The
/// fault's own text goes to the console or to stderr, where a person who
/// reports it finds it; the player reads only this.
pub fn crashed() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "Paperplane stopped because of an error in the program. Reload the page to start again."
    } else {
        "Paperplane stopped because of an error in the program. Start Paperplane again."
    }
}

/// Said in the page when the program could not start at all. The reason
/// goes to the console.
pub const fn cannot_start() -> &'static str {
    "Paperplane could not start in this browser. Reload the page; if it happens again, try another browser."
}

/// Said when the GPU ran out of memory although the window draws with less.
pub const OUT_OF_MEMORY: &str = "The graphics card is out of memory; pictures are simpler now.";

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

/// What a plane of the gallery is built for, in one word. The blank sheet
/// is not built for anything yet.
pub fn origin_kind(origin: Origin) -> Option<&'static str> {
    match origin {
        Origin::Preset(preset) => Some(match preset.kind() {
            paper_fold::PlaneKind::Dart => "Dart",
            paper_fold::PlaneKind::Glider => "Glider",
        }),
        Origin::BlankSheet => None,
    }
}

/// One line about a plane of the gallery. The presets bring their own
/// from `paper-fold`.
pub fn origin_description(origin: Origin) -> &'static str {
    match origin {
        Origin::Preset(preset) => preset.description(),
        Origin::BlankSheet => "An unfolded sheet, for a plane of your own.",
    }
}

/// The name of the plane being built, as the top bar shows it. A plane the
/// player has changed says so: it is no longer the plane of that name.
pub fn source_name(source: Source<'_>) -> String {
    let name = start_name(source.start);
    if source.changed { format!("{name}, changed") } else { name.to_owned() }
}

/// The name of what a plane started as: a gallery plane's name or the
/// name of its file.
pub fn start_name(start: &Start) -> &str {
    match start {
        Start::Gallery(origin) => origin_name(*origin),
        Start::File { name } | Start::Unreadable { name, .. } => name,
    }
}

/// Why a fold program file shows as a blank sheet.
pub fn unreadable(name: &str, why: &str) -> String {
    format!("{name} is not a fold program: {why}")
}

/// What stops the plane, if anything: an unreadable file, or why it cannot
/// be thrown. The hint line shows it; `--screenshot` prints it. Once the
/// player folds the blank sheet that stands in for an unreadable file, the
/// file no longer describes the plane and its problem is gone.
pub fn plane_problem(plane: &crate::plane::Plane, row_of_step: impl Fn(usize) -> usize) -> Option<String> {
    match plane.source() {
        Source { start: Start::Unreadable { name, why }, changed: false } => Some(unreadable(name, why)),
        _ => plane.flight_ready().err().map(|error| throw_blocked(error, row_of_step)),
    }
}

/// The number of a fold step where no step list says otherwise: its
/// position in the program, counted from 1. The gallery numbers the steps
/// of its planes so. For the plane in work the fold screen's list numbers
/// rows, and a mirrored pair of folds shares one: there the number comes
/// from `FoldState::row_of_step`.
pub fn position_number(step: usize) -> usize {
    step + 1
}

/// Why the Throw step is closed for a plane, in one or two sentences.
/// `row_of_step` turns the position of a step in the program, counted from
/// 0, into the number the player knows the step by.
pub fn throw_blocked(error: &BuildError, row_of_step: impl Fn(usize) -> usize) -> String {
    match error {
        BuildError::Fold(FoldFailure::Step { step, error }) => {
            format!("Step {} cannot be folded. {}", row_of_step(*step), fold_error(error))
        }
        BuildError::Fold(FoldFailure::Paper(error)) => format!("This sheet cannot be folded: {error}."),
        BuildError::Shape(error) => format!("The plane cannot be shaped. {}", shape_error(error)),
    }
}

/// The hint line for a refused fold (D18 "Words").
pub fn fold_error(error: &FoldError) -> &'static str {
    match error {
        FoldError::LineUndefined => "These two points or edges are the same. Pick two different ones.",
        FoldError::LineMissesPaper => "This line does not cross the paper.",
        FoldError::NoSuchFlap { .. } | FoldError::NoFlapChosen => "Choose a flap to fold.",
        FoldError::WouldTear { .. } => "This would tear the paper: the flap is joined along the marked edge.",
        FoldError::Blocked { .. } => "The marked layer is in the way. Fold it first, or choose more flaps.",
        FoldError::TooThick { .. } => "Too many layers to fold this close to the edge.",
        FoldError::Sliver { .. } => {
            "This line passes a corner by a hair. Move it onto the corner or clearly away from it."
        }
        FoldError::NearGuide { .. } => {
            "This line runs a hair beside a guide line. Fold along the guide line or clearly away from it."
        }
        FoldError::TooManyFacets { .. } => "The paper has too many folds for one more.",
        FoldError::PassesThrough { .. } => "The paper would pass through the marked fold. Choose another line.",
        FoldError::NoSpine { why, .. } => no_spine(*why),
        // Lines from two alignments (D108, D112).
        FoldError::Unaligned(why) => unaligned(*why),
    }
}

/// Why the two alignments of a line give no fold (D112). The fold screen
/// marks the points and lines of the pair; a line that no longer lands
/// where it did can be chosen again from the step list.
pub fn unaligned(why: Unaligned) -> &'static str {
    match why {
        Unaligned::Parallel => "These two lines are parallel, so no fold meets both. Choose another line.",
        Unaligned::Dependent => {
            "The marked points and lines lie on each other here, so they fix no line. Choose another."
        }
        Unaligned::NoLine => "No fold meets both of these. Choose another point or line.",
        Unaligned::NoneNear { .. } => "This line no longer lands where it did. Choose it again, or delete it.",
        Unaligned::TwoNear => "Two lines land where this one did. Choose one again, or delete it.",
    }
}

/// Why the tip of a reverse fold does not open, and what to do about it.
/// The fold screen marks the place that the reason speaks of.
pub fn no_spine(why: WhyNoSpine) -> &'static str {
    match why {
        WhyNoSpine::NoFold => "A reverse fold needs a flap folded in two, with the line across its fold.",
        WhyNoSpine::Several => "This tip can open at more than one of its folds. Choose another line, or fewer flaps.",
        WhyNoSpine::HeldShut => "The marked flap holds the tip shut. Unfold it first.",
        WhyNoSpine::LooseLayer => {
            "The marked layer lies loose inside the tip, and nothing says which side it goes with. Choose another line."
        }
        WhyNoSpine::SideNotHeld => {
            "The marked part of the tip hangs on no paper beyond the line, so nothing turns it. Choose another line."
        }
    }
}

pub fn shape_error(error: &ShapeError) -> String {
    match error {
        ShapeError::NotAFold { step } => format!("Step {} is not a fold, so it cannot open.", step + 1),
        ShapeError::DuplicateHinge { step } => format!("The fold of step {} is opened twice.", step + 1),
        ShapeError::HingeAngleOutOfRange { step } => {
            format!("The fold of step {} must open between 0° and 180°.", step + 1)
        }
        ShapeError::Locked { step, .. } => format!("A later fold holds the fold of step {} shut.", step + 1),
        ShapeError::Collides { step, .. } => {
            format!("Opening the fold of step {} pushes paper through paper.", step + 1)
        }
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

#[cfg(test)]
mod tests {
    use paper_fold::WhyNoSpine;

    use super::{Changes, crashed, no_spine, paragraphs, replace_plane};

    /// The player reads what happened and what to do, in plain words and
    /// without the panic's own text.
    #[test]
    fn a_fault_of_the_program_says_what_happened_and_what_to_do() {
        assert_eq!(crashed(), "Paperplane stopped because of an error in the program. Start Paperplane again.");
    }

    /// A reverse fold whose tip does not open says why, not always that the
    /// flap is not folded in two (review R26): a flap that holds the tip
    /// shut is folded in two, and the line does cross its fold.
    #[test]
    fn a_tip_that_does_not_open_says_why_and_what_to_do() {
        assert_eq!(no_spine(WhyNoSpine::HeldShut), "The marked flap holds the tip shut. Unfold it first.");
        let whys = [
            WhyNoSpine::NoFold,
            WhyNoSpine::Several,
            WhyNoSpine::HeldShut,
            WhyNoSpine::LooseLayer,
            WhyNoSpine::SideNotHeld,
        ];
        for (at, why) in whys.iter().enumerate() {
            assert!(whys[..at].iter().all(|other| no_spine(*other) != no_spine(*why)), "{why:?} has its own words");
        }
        for why in &whys[1..] {
            assert_eq!(no_spine(*why).matches(". ").count(), 1, "{why:?} says what is the case, then what to do");
        }
    }

    #[test]
    fn the_replace_question_names_both_planes_and_what_is_lost() {
        let shape = Changes { shape: true, ..Changes::default() };
        assert_eq!(
            replace_plane("Classic dart", "Long glider", shape),
            "“Classic dart” has changes to its shape that are not saved. If you open “Long glider” now, they are lost."
        );
        let all = Changes { paper: true, folds: true, shape: true };
        assert_eq!(
            replace_plane("My plane", "Classic dart", all),
            "“My plane” has changes to its paper, its folds and its shape that are not saved. \
             If you open “Classic dart” now, they are lost."
        );
    }

    #[test]
    fn paragraphs_do_not_depend_on_the_line_ending() {
        let unix = "Title\n-----\n\nFirst line\nsecond line\n\n\nLast\n";
        let windows = unix.replace('\n', "\r\n");
        let expected = ["Title", "First line second line", "Last"];
        assert_eq!(paragraphs(unix), expected);
        assert_eq!(paragraphs(&windows), expected);
    }
}
