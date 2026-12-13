//! What only a screen knows, handed to the journal as data (D63, "Part 2").
//!
//! The core holds no journal (D4). A screen that learns something no getter
//! of the core shows, such as which moves a fold line can make or that the
//! player undid an edit, notes it in egui's memory for the frame
//! ([`note`]); the core takes the notes of the frame after it ran
//! ([`take`]) and returns them in `FrameOutput::noted`, and the
//! [`super::Recorder`] writes them. Without a recorder they are dropped
//! with the frame's output.
//!

use paper_fold::Step;

use super::event::{Answer, ArrowPart, MoveAnswer, MoveName, ShelfAction};

/// Something a screen or the shell's own panels know of a frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Noted {
    FoldUndone,
    FoldRedone,
    /// A fold line waits for its button, once per line: see
    /// [`super::Event::LineOffered`].
    LineOffered {
        at_step: usize,
        steps: Vec<Step>,
        moves: Vec<MoveAnswer>,
    },
    /// The player chose a move from the list.
    MoveChosen {
        how: MoveName,
    },
    /// The line that waits is refused.
    FoldRefused(super::Refused),
    /// A slider of the Shape step went no further: the control and why.
    ShapeRefused {
        control: String,
        reason: String,
    },
    Shelf(ShelfAction),
    /// A drag of the throw arrow ended: see [`super::Event::ArrowSet`].
    ArrowSet {
        part: ArrowPart,
        speed: f64,
        elevation: f64,
        heading: f64,
    },
    /// A dialog, by its test name, was answered.
    Answered {
        dialog: &'static str,
        answer: Answer,
    },
}

/// Where the notes of the frame being built live in egui's memory.
fn storage() -> egui::Id {
    egui::Id::unique("paperplane journal notes")
}

/// Notes the answer to the dialog of test name `dialog`.
pub fn answered(ctx: &egui::Context, dialog: &'static str, answer: impl Into<Answer>) {
    note(ctx, Noted::Answered { dialog, answer: answer.into() });
}

/// Notes `noted` for the frame being built.
pub fn note(ctx: &egui::Context, noted: Noted) {
    ctx.data_mut(|data| data.get_temp_mut_or_default::<Vec<Noted>>(storage()).push(noted));
}

/// The notes since the last call: those of the frame that just ran, and
/// of calls into the core between frames.
pub fn take(ctx: &egui::Context) -> Vec<Noted> {
    ctx.data_mut(|data| data.remove_temp::<Vec<Noted>>(storage())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_taken_once() {
        let ctx = egui::Context::default();
        note(&ctx, Noted::FoldUndone);
        note(&ctx, Noted::FoldRedone);
        assert_eq!(take(&ctx), [Noted::FoldUndone, Noted::FoldRedone]);
        assert!(take(&ctx).is_empty());
    }
}
