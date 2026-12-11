//! Getting a plane ready to fly while the player rests, so that entering
//! the Throw step seldom waits.

use std::time::Duration;

use super::Core;

impl Core {
    /// Gets the plane that the open screen offers to throw ready to fly,
    /// one piece of work in a frame, once the player has rested for
    /// [`REST_BEFORE_WORK`] seconds. Returns when the next frame is due:
    /// `repaint_after`, or sooner if work waits.
    ///
    /// Why here: working a plane out blocks the frame that does it (see the
    /// README, "Slow starts"). When the player asks for the Throw step, that
    /// is a wait; while they look at the plane, nobody waits.
    ///
    /// Rest is: no key, no button, no wheel, no finger on the screen, and
    /// nothing that moves by itself. The pictures of the gallery do not
    /// count: the shell renders one after each frame, so those of a page
    /// are on screen before the rest is over.
    pub(super) fn get_ready_to_fly(&mut self, passed: f64, input: Input, repaint_after: Duration) -> Duration {
        // Egui asks for one more frame after every frame with input, so
        // only a frame without input that asks for the next one is an
        // animation. One that runs while the pointer moves is not seen.
        let moving = input == Input::None && repaint_after.is_zero();
        // A held button or finger drags something: a slider of the Shape
        // step makes another plane in every frame. Such a frame does not
        // even ask whether its plane is ready, which compares the plane
        // with the ones kept; the frame of the release asks again.
        if self.ctx.input(|input| input.pointer.any_down()) {
            self.shell.rest = 0.0;
            return repaint_after;
        }
        self.shell.rest = if input == Input::Act || moving { 0.0 } else { self.shell.rest + passed };
        let waiting = self.app.next_to_fly().filter(|plane| self.app.throw.missing_for(plane).is_some()).cloned();
        match getting_ready(waiting.is_some(), self.shell.rest) {
            GettingReady::Nothing => repaint_after,
            GettingReady::Wait(rest) => repaint_after.min(rest),
            GettingReady::Work => {
                if let Some(plane) = waiting {
                    self.app.throw.prepare(&plane);
                }
                // The next frame looks for the next piece.
                Duration::ZERO
            }
        }
    }
}
/// How long the player must have rested before the shell works a plane out
/// for flight, in seconds. Long enough that a pause inside a gesture is
/// not taken for rest; short enough that the plane is ready when a player
/// who looked at it reaches for "Throw".
pub const REST_BEFORE_WORK: f64 = 0.3;

/// What a frame does about a plane that is not ready to fly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum GettingReady {
    /// Every plane in reach is ready.
    Nothing,
    /// A plane waits; the player has not rested long enough. A frame is
    /// due after this time.
    Wait(Duration),
    /// The frame does one piece of the work.
    Work,
}

/// The rule of [`Core::get_ready_to_fly`]: `waiting` says that a plane is
/// not ready, `rest` for how many seconds the player has rested.
pub(super) fn getting_ready(waiting: bool, rest: f64) -> GettingReady {
    if !waiting {
        GettingReady::Nothing
    } else if rest >= REST_BEFORE_WORK {
        GettingReady::Work
    } else {
        GettingReady::Wait(Duration::from_secs_f64(REST_BEFORE_WORK - rest))
    }
}

/// What the player did in a frame, as far as their rest goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Input {
    None,
    /// The pointer moved and nothing else. That is still rest: a player
    /// reads a page with the pointer wandering over it, and a frame that
    /// takes longer then costs them nothing.
    PointerMoved,
    /// A key, a button, the wheel, a finger, text.
    Act,
}

impl Input {
    pub(super) fn of(events: &[egui::Event]) -> Input {
        let only_moves = |event: &egui::Event| {
            matches!(event, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_) | egui::Event::PointerGone)
        };
        match events {
            [] => Input::None,
            events if events.iter().all(only_moves) => Input::PointerMoved,
            _ => Input::Act,
        }
    }
}
