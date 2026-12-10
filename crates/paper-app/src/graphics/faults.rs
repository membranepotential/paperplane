//! What the window does when the GPU does not draw a frame: the reactions
//! to the outcomes and errors of `paper-render` (its README, "GPU
//! errors"). One pure rule, [`react`], takes what became of a frame and a
//! small record of the frames before it ([`Streak`]) to a [`Reaction`];
//! the window only carries the reaction out.
//!
//! | What became of the frame | Reaction |
//! |---|---|
//! | Drawn | [`Reaction::Rest`]; the record starts afresh |
//! | Skipped: the window is hidden | [`Reaction::Rest`]: showing the window asks for a frame |
//! | Skipped: no frame in time, or the surface no longer fits | [`Reaction::DrawAgain`], at most [`MOST_RETRIES`] times in a row |
//! | Skipped: the surface was taken away | The same; twice in a row: [`Reaction::Reconnect`] |
//! | Out of memory | [`Reaction::Lighten`]; once lightened: [`Reaction::TellOutOfMemory`] |
//! | Device lost | [`Reaction::Reconnect`]; after [`MOST_RECONNECTS`] without a drawn frame: [`Reaction::GiveUp`] |
//! | Rejected | [`Reaction::Report`] the first time; then as a skipped frame |
//!
//! A picture of the gallery that fails is the business of its slot
//! (`pictures`), except a lost device, which takes everything with it:
//! [`react_to_picture`].

use paper_render::{FrameOutcome, RenderError, SkipReason};

/// How many frames in a row the window draws again after one that was not
/// drawn. Then it waits for the next input.
pub const MOST_RETRIES: u8 = 3;

/// How often in a row the window connects to the GPU anew without drawing
/// a frame in between. Then it gives up and says so.
pub const MOST_RECONNECTS: u8 = 2;

/// What the frames before left behind, as far as [`react`] needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Streak {
    /// Frames not drawn since the last one that was.
    missed: u8,
    /// Of those, how many in a row ended with the surface taken away.
    lost: u8,
    /// Connections since the last frame that was drawn.
    reconnects: u8,
    /// The window has freed what it could because the GPU ran out of
    /// memory. It stays so: the GPU has no more memory later.
    lightened: bool,
    /// A refused call has been reported. One report says it.
    reported: bool,
}

impl Streak {
    /// Whether the window draws with less because the GPU ran out of
    /// memory. A renderer built anew, after a lost device, starts so too.
    pub fn lightened(self) -> bool {
        self.lightened
    }

    /// Whether the window is connecting anew after losing the GPU, not for
    /// the first time.
    pub fn reconnecting(self) -> bool {
        self.reconnects > 0
    }
}

/// What the window does about a frame. See the module documentation.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    /// Nothing. The frame is on screen; or the window is hidden, and
    /// showing it asks for a frame; or the frames drawn again are used up,
    /// and the next input draws.
    Rest,
    /// Draw the next frame at once.
    DrawAgain,
    /// Report the GPU's refusal for whoever looks into it, and draw again.
    Report,
    /// The GPU is out of memory: free every picture of the gallery, draw
    /// with `Quality::Low` and one pixel per point, and draw again.
    Lighten,
    /// Out of memory although the window draws with less: tell the player
    /// that pictures are simpler now, and draw again to show it.
    TellOutOfMemory,
    /// The device or the window's surface is gone: drop everything on the
    /// GPU and connect anew, by the path of the start. The program keeps
    /// its state, and with it the player's plane.
    Reconnect,
    /// Connecting anew did not help: stop, and tell the player to start
    /// the program again.
    GiveUp,
}

/// What became of a frame for the window: the renderer's answer.
pub type Drawn = Result<FrameOutcome, RenderError>;

/// The window's rule for a frame. Returns the record for the next frame
/// and what to do.
pub fn react(streak: Streak, drawn: &Drawn) -> (Streak, Reaction) {
    let missed = Streak { missed: streak.missed.saturating_add(1), lost: 0, ..streak };
    let again = |streak: Streak| {
        if streak.missed < MOST_RETRIES { (missed, Reaction::DrawAgain) } else { (streak, Reaction::Rest) }
    };
    match drawn {
        Ok(FrameOutcome::Drawn) => (Streak { missed: 0, lost: 0, reconnects: 0, ..streak }, Reaction::Rest),
        Ok(FrameOutcome::Skipped(SkipReason::Occluded)) => (Streak { missed: 0, lost: 0, ..streak }, Reaction::Rest),
        Ok(FrameOutcome::Skipped(SkipReason::Timeout | SkipReason::Outdated)) => again(streak),
        Ok(FrameOutcome::Skipped(SkipReason::Lost)) if streak.lost == 0 => match again(streak) {
            (next, Reaction::DrawAgain) => (Streak { lost: 1, ..next }, Reaction::DrawAgain),
            other => other,
        },
        Ok(FrameOutcome::Skipped(SkipReason::Lost)) | Err(RenderError::DeviceLost { .. }) => reconnect(streak),
        Err(RenderError::OutOfMemory(_)) if !streak.lightened => {
            (Streak { lightened: true, ..missed }, Reaction::Lighten)
        }
        Err(RenderError::OutOfMemory(_)) => match again(streak) {
            (next, Reaction::DrawAgain) => (next, Reaction::TellOutOfMemory),
            other => other,
        },
        Err(RenderError::Rejected(_)) if !streak.reported => (Streak { reported: true, ..missed }, Reaction::Report),
        Err(RenderError::Rejected(_)) => again(streak),
    }
}

/// The window's part when a picture of the gallery fails: only a lost
/// device concerns it. The slot itself answers the rest (`pictures`).
pub fn react_to_picture(streak: Streak, error: &RenderError) -> (Streak, Reaction) {
    match error {
        RenderError::DeviceLost { .. } => reconnect(streak),
        RenderError::Rejected(_) if !streak.reported => (Streak { reported: true, ..streak }, Reaction::Report),
        RenderError::OutOfMemory(_) | RenderError::Rejected(_) => (streak, Reaction::Rest),
    }
}

fn reconnect(streak: Streak) -> (Streak, Reaction) {
    if streak.reconnects < MOST_RECONNECTS {
        let next = Streak { missed: 0, lost: 0, reconnects: streak.reconnects + 1, ..streak };
        (next, Reaction::Reconnect)
    } else {
        (streak, Reaction::GiveUp)
    }
}

#[cfg(test)]
mod tests {
    use paper_render::{FrameOutcome, RenderError, SkipReason};

    use super::*;

    const DRAWN: Drawn = Ok(FrameOutcome::Drawn);
    const HIDDEN: Drawn = Ok(FrameOutcome::Skipped(SkipReason::Occluded));
    const TIMEOUT: Drawn = Ok(FrameOutcome::Skipped(SkipReason::Timeout));
    const OUTDATED: Drawn = Ok(FrameOutcome::Skipped(SkipReason::Outdated));
    const SURFACE_LOST: Drawn = Ok(FrameOutcome::Skipped(SkipReason::Lost));

    fn memory() -> Drawn {
        Err(RenderError::OutOfMemory("a test".to_owned()))
    }

    fn device_lost() -> Drawn {
        Err(RenderError::DeviceLost { reason: wgpu::DeviceLostReason::Unknown, message: "a test".to_owned() })
    }

    fn rejected() -> Drawn {
        Err(RenderError::Rejected("a test".to_owned()))
    }

    /// The reactions to a run of frames, from a fresh record.
    fn run(frames: &[Drawn]) -> Vec<Reaction> {
        let mut streak = Streak::default();
        frames
            .iter()
            .map(|drawn| {
                let (next, reaction) = react(streak, drawn);
                streak = next;
                reaction
            })
            .collect()
    }

    use Reaction::{DrawAgain, GiveUp, Lighten, Reconnect, Report, Rest, TellOutOfMemory};

    #[test]
    fn the_reactions_to_each_outcome() {
        let table: [(&str, Vec<Drawn>, Vec<Reaction>); 12] = [
            ("a drawn frame", vec![DRAWN], vec![Rest]),
            ("a hidden window", vec![HIDDEN, HIDDEN], vec![Rest, Rest]),
            (
                "no frame in time: again, a bounded number of times",
                vec![TIMEOUT; 5],
                vec![DrawAgain, DrawAgain, DrawAgain, Rest, Rest],
            ),
            ("an outdated surface", vec![OUTDATED, DRAWN, OUTDATED], vec![DrawAgain, Rest, DrawAgain]),
            (
                "a drawn frame starts the count afresh",
                vec![TIMEOUT, TIMEOUT, TIMEOUT, DRAWN, TIMEOUT],
                vec![DrawAgain, DrawAgain, DrawAgain, Rest, DrawAgain],
            ),
            ("a surface taken away once is configured anew", vec![SURFACE_LOST, DRAWN], vec![DrawAgain, Rest]),
            ("taken away twice in a row: connect anew", vec![SURFACE_LOST, SURFACE_LOST], vec![DrawAgain, Reconnect]),
            (
                "out of memory: lighten once, then tell",
                vec![memory(), memory(), DRAWN, memory()],
                vec![Lighten, TellOutOfMemory, Rest, TellOutOfMemory],
            ),
            (
                "telling is bounded too",
                vec![memory(); 6],
                vec![Lighten, TellOutOfMemory, TellOutOfMemory, Rest, Rest, Rest],
            ),
            ("a lost device: connect anew, then give up", vec![device_lost(); 3], vec![Reconnect, Reconnect, GiveUp]),
            (
                "a drawn frame between losses: connect anew each time",
                vec![device_lost(), DRAWN, device_lost(), DRAWN, device_lost()],
                vec![Reconnect, Rest, Reconnect, Rest, Reconnect],
            ),
            (
                "a refusal is reported once, then drawn again",
                vec![rejected(), rejected(), DRAWN, rejected()],
                vec![Report, DrawAgain, Rest, DrawAgain],
            ),
        ];
        for (case, frames, reactions) in table {
            assert_eq!(run(&frames), reactions, "{case}");
        }
    }

    #[test]
    fn a_lighter_window_stays_lighter_and_a_surface_lost_after_other_misses_counts_as_one() {
        let (streak, reaction) = react(Streak::default(), &memory());
        assert_eq!(reaction, Lighten);
        let (streak, _) = react(streak, &DRAWN);
        let (streak, _) = react(streak, &device_lost());
        assert!(streak.lightened(), "a renderer built anew draws with less too");
        assert_eq!(run(&[TIMEOUT, SURFACE_LOST, TIMEOUT, SURFACE_LOST]), [DrawAgain, DrawAgain, DrawAgain, Rest]);
    }

    #[test]
    fn a_failed_picture_concerns_the_window_only_when_the_device_is_lost() {
        let lost = RenderError::DeviceLost { reason: wgpu::DeviceLostReason::Unknown, message: String::new() };
        assert_eq!(react_to_picture(Streak::default(), &lost).1, Reconnect);
        assert_eq!(react_to_picture(Streak::default(), &RenderError::OutOfMemory(String::new())).1, Rest);
        let refused = RenderError::Rejected(String::new());
        let (streak, reaction) = react_to_picture(Streak::default(), &refused);
        assert_eq!(reaction, Report);
        assert_eq!(react_to_picture(streak, &refused).1, Rest, "reported once");
    }
}
