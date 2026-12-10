//! What the hint line of the fold screen says when the plane is broken
//! (decision D40).
//!
//! A plane whose steps do not fold says so on the hint line, in every state
//! of the Fold and the Shape step and on every window size: the problem
//! comes first. What the player is in the middle of, such as a line that
//! waits or a first point chosen, stays after it where the line has room
//! for both, and goes where it has not. The problem never gives way.

use egui::{FontId, Rect, Ui};

use crate::ui::theme;
use crate::ui::widgets::Tone;

/// A text for the hint line, and whether it is guidance or a problem.
pub type Said = (String, Tone);

/// What the hint line shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub tone: Tone,
    /// Whether the text of what the player is doing shows whole on the
    /// line. Where it does not, a card beside the paper may say it.
    pub doing_whole: bool,
}

/// The hint line, from the `problem` of a plane that does not fold and what
/// the player is `doing`. `rest` is the line when there is neither: what to
/// do next. `fits` says whether a text shows whole on the line.
pub fn line(
    problem: Option<String>,
    doing: Option<Said>,
    rest: impl FnOnce() -> Said,
    fits: impl Fn(&str) -> bool,
) -> Line {
    match (problem, doing) {
        (Some(problem), Some((doing, _))) => {
            let both = format!("{problem} {doing}");
            let doing_whole = fits(&both);
            Line { text: if doing_whole { both } else { problem }, tone: Tone::Problem, doing_whole }
        }
        (Some(problem), None) => Line { text: problem, tone: Tone::Problem, doing_whole: false },
        (None, Some((doing, tone))) => Line { doing_whole: fits(&doing), text: doing, tone },
        (None, None) => {
            let (text, tone) = rest();
            Line { text, tone, doing_whole: false }
        }
    }
}

/// Whether `text` shows whole in the hint line `rect`, wrapped into as many
/// lines as `widgets::hint_line` gives it, with nothing cut.
pub fn fits(ui: &Ui, rect: Rect, text: &str) -> bool {
    let font = FontId::proportional(theme::TEXT_BODY);
    let row_height = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let rows = ((rect.height() / row_height).floor() as usize).max(1);
    let galley = ui.painter().layout(text.to_owned(), font, theme::INK, rect.width());
    galley.rows.len() <= rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBLEM: &str = "Step 5 cannot be folded. The line of this step is not on the paper.";

    fn guide(text: &str) -> Option<Said> {
        Some((text.to_owned(), Tone::Guide))
    }

    fn rest() -> Said {
        ("Drag a point onto another.".to_owned(), Tone::Guide)
    }

    /// The problem comes first in every case, and what the player does
    /// follows it only where both fit; without a problem nothing changes.
    #[test]
    fn the_problem_comes_first_and_the_gesture_follows_where_both_fit() {
        let problem = || Some(PROBLEM.to_owned());
        let roomy = |_: &str| true;
        let short = |text: &str| text.len() <= PROBLEM.len();

        let both = line(problem(), guide("A valley fold. Not folded yet."), rest, roomy);
        assert_eq!(both.text, format!("{PROBLEM} A valley fold. Not folded yet."));
        assert_eq!((both.tone, both.doing_whole), (Tone::Problem, true));

        let alone = line(problem(), guide("Now tap the point it folds onto."), rest, short);
        assert_eq!((alone.text.as_str(), alone.tone, alone.doing_whole), (PROBLEM, Tone::Problem, false));

        let refused = Some(("This line does not cross the paper.".to_owned(), Tone::Problem));
        assert_eq!(line(problem(), refused, rest, short).text, PROBLEM, "a refusal gives way to it as well");
        assert_eq!(line(problem(), None, rest, roomy).text, PROBLEM, "at rest it replaces what to do next");

        let waits = line(None, guide("A valley fold. Not folded yet."), rest, short);
        assert_eq!(
            (waits.text.as_str(), waits.tone, waits.doing_whole),
            ("A valley fold. Not folded yet.", Tone::Guide, true)
        );
        assert_eq!(line(None, None, rest, roomy).text, rest().0);
    }
}
