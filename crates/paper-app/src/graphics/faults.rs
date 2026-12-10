//! What the window does when the GPU does not draw a frame: the reactions
//! to the outcomes and errors of `paper-render` (its README, "GPU
//! errors"). Two pure rules, which the window only carries out:
//!
//! - [`react`] takes what became of a frame and a small record of the
//!   frames before it ([`Streak`]) to a [`Reaction`].
//! - [`Link`] is where the window stands with the GPU: connecting,
//!   connected, waiting for the browser to give a lost WebGL context back,
//!   or given up. Only a connected window has anything to draw with, so a
//!   frame on a lost GPU cannot be written.
//!
//! | What became of the frame | Reaction |
//! |---|---|
//! | Drawn | [`Reaction::Rest`]; the record and the count of reconnects start afresh |
//! | Skipped: the window is hidden | [`Reaction::Rest`]: showing the window asks for a frame |
//! | Skipped: no frame in time, or the surface no longer fits | [`Reaction::DrawAgain`], at most [`MOST_RETRIES`] times in a row; then the next input draws |
//! | Skipped: the surface was taken away | The same the first time; the second time before a frame is drawn: [`Reaction::Reconnect`] |
//! | Out of memory | [`Reaction::Lighten`]; once lightened: [`Reaction::TellOutOfMemory`] |
//! | Device lost | [`Reaction::Reconnect`] |
//! | Rejected | [`Reaction::Report`] the first time; then as a skipped frame |
//!
//! [`Reaction::Reconnect`] drops everything on the GPU ([`Link::lose`]).
//! The window connects anew, at most [`MOST_RECONNECTS`] times before it
//! draws a frame; then it gives up and tells the player.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Streak {
    /// Frames the window drew again since the last one the GPU drew.
    retries: u8,
    /// The window system took the surface away since the last frame the
    /// GPU drew. Counted apart from `retries`: a surface taken away twice
    /// is gone, however the retries went.
    surface_taken: bool,
    /// A refused call has been reported. One report says it.
    reported: bool,
}

impl Streak {
    /// The record for a new connection, or after a frame on screen:
    /// nothing missed, and the surface is there. What the window has
    /// learnt about the GPU stays.
    pub fn connected(self) -> Streak {
        Streak { retries: 0, surface_taken: false, ..self }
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
    /// The device or the window's surface is gone: [`Link::lose`] drops
    /// everything on the GPU, and the window connects anew by the path of
    /// the start, or gives up. The program keeps its state, and with it the
    /// player's plane.
    Reconnect,
}

impl Reaction {
    /// Whether the window draws the next frame at once.
    pub fn draws_again(self) -> bool {
        matches!(self, Reaction::DrawAgain | Reaction::Report | Reaction::Lighten | Reaction::TellOutOfMemory)
    }
}

/// What became of a frame for the window: the renderer's answer.
pub type Drawn = Result<FrameOutcome, RenderError>;

/// The window's rule for a frame. `lightened` says whether the window
/// draws with less already because the GPU ran out of memory before
/// (`Core::lightened`, which keeps that fact). Returns the record for the
/// next frame and what to do.
pub fn react(streak: Streak, lightened: bool, drawn: &Drawn) -> (Streak, Reaction) {
    // Draws again while retries are left.
    let again = |streak: Streak| {
        if streak.retries < MOST_RETRIES {
            (Streak { retries: streak.retries + 1, ..streak }, Reaction::DrawAgain)
        } else {
            (streak, Reaction::Rest)
        }
    };
    let retried = Streak { retries: streak.retries.saturating_add(1), ..streak };
    match drawn {
        Ok(FrameOutcome::Drawn) => (streak.connected(), Reaction::Rest),
        Ok(FrameOutcome::Skipped(SkipReason::Occluded)) => (Streak { retries: 0, ..streak }, Reaction::Rest),
        Ok(FrameOutcome::Skipped(SkipReason::Timeout | SkipReason::Outdated)) => again(streak),
        Ok(FrameOutcome::Skipped(SkipReason::Lost)) if streak.surface_taken => (streak, Reaction::Reconnect),
        Ok(FrameOutcome::Skipped(SkipReason::Lost)) => again(Streak { surface_taken: true, ..streak }),
        Err(RenderError::DeviceLost { .. }) => (streak, Reaction::Reconnect),
        Err(RenderError::OutOfMemory(_)) if !lightened => (retried, Reaction::Lighten),
        Err(RenderError::OutOfMemory(_)) => match again(streak) {
            (next, Reaction::DrawAgain) => (next, Reaction::TellOutOfMemory),
            other => other,
        },
        Err(RenderError::Rejected(_)) if !streak.reported => (Streak { reported: true, ..retried }, Reaction::Report),
        Err(RenderError::Rejected(_)) => again(streak),
    }
}

/// The window's part when a picture of the gallery fails: only a lost
/// device concerns it. The slot itself answers the rest (`pictures`).
pub fn react_to_picture(streak: Streak, error: &RenderError) -> (Streak, Reaction) {
    match error {
        RenderError::DeviceLost { .. } => (streak, Reaction::Reconnect),
        RenderError::Rejected(_) if !streak.reported => (Streak { reported: true, ..streak }, Reaction::Report),
        RenderError::OutOfMemory(_) | RenderError::Rejected(_) => (streak, Reaction::Rest),
    }
}

/// How many times the window has connected anew since it last drew a
/// frame: none at the start, at most [`MOST_RECONNECTS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Reconnects(u8);

impl Reconnects {
    /// The count for one more connection, or `None` when the window has
    /// connected anew [`MOST_RECONNECTS`] times and gives up.
    fn next(self) -> Option<Reconnects> {
        (self.0 < MOST_RECONNECTS).then_some(Reconnects(self.0 + 1))
    }

    /// Whether the window had a GPU and lost it. A connection that fails
    /// then means that the graphics card is gone, not that the computer
    /// or the browser has none.
    pub fn after_a_loss(self) -> bool {
        self.0 > 0
    }
}

/// Where the window stands with the GPU. `R` is what the window draws
/// with on a connected GPU; the rules here never look into it, and drop it
/// as soon as the GPU is gone.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Link<R> {
    /// Connecting to the GPU: at the start, or anew after a loss.
    Connecting(Reconnects),
    /// Connected: the window draws with `R`.
    Connected(R, Reconnects),
    /// The browser took the WebGL context away. Nothing is on the GPU, and
    /// nothing is drawn, until the browser gives the context back.
    Waiting(Reconnects),
    /// The GPU is gone for good, and the player has been told.
    GaveUp,
}

impl<R> Default for Link<R> {
    /// Connecting for the first time.
    fn default() -> Self {
        Link::Connecting(Reconnects::default())
    }
}

impl<R> Link<R> {
    /// What the window draws with, if it is connected.
    pub fn running(&mut self) -> Option<&mut R> {
        match self {
            Link::Connected(running, _) => Some(running),
            Link::Connecting(_) | Link::Waiting(_) | Link::GaveUp => None,
        }
    }

    /// A connection the window asked for has arrived. Returns it back if
    /// the window no longer waits for one: the browser took the WebGL
    /// context away meanwhile, or the window gave up.
    pub fn connected(&mut self, running: R) -> Result<(), R> {
        match *self {
            Link::Connecting(reconnects) => {
                *self = Link::Connected(running, reconnects);
                Ok(())
            }
            Link::Connected(..) | Link::Waiting(_) | Link::GaveUp => Err(running),
        }
    }

    /// Connecting failed: the window gives up. Returns whether it had lost
    /// the GPU before ([`Reconnects::after_a_loss`]); `None` if it was not
    /// connecting.
    pub fn failed(&mut self) -> Option<Reconnects> {
        let Link::Connecting(reconnects) = *self else { return None };
        *self = Link::GaveUp;
        Some(reconnects)
    }

    /// Takes what became of a frame: a frame on screen starts the count of
    /// reconnects afresh.
    pub fn after_frame(&mut self, drawn: &Drawn) {
        if let (Link::Connected(_, reconnects), Ok(FrameOutcome::Drawn)) = (self, drawn) {
            *reconnects = Reconnects::default();
        }
    }

    /// The device or the surface is gone ([`Reaction::Reconnect`]): drops
    /// everything on the GPU, then connects anew ([`Link::Connecting`]) or
    /// gives up ([`Link::GaveUp`]). Returns whether anything changed: only
    /// a connected window can lose its GPU.
    pub fn lose(&mut self) -> bool {
        let Link::Connected(_, reconnects) = *self else { return false };
        *self = reconnects.next().map_or(Link::GaveUp, Link::Connecting);
        true
    }

    /// The browser took the WebGL context away: drops everything on the
    /// GPU at once. WebGL ignores deleting an object while the context is
    /// lost, and warns of each one after it is back.
    pub fn context_lost(&mut self) {
        if let Link::Connected(_, reconnects) | Link::Connecting(reconnects) = *self {
            *self = Link::Waiting(reconnects);
        }
    }

    /// The browser gave the WebGL context back: connects anew, or gives up
    /// if that has not helped [`MOST_RECONNECTS`] times.
    pub fn context_restored(&mut self) {
        if let Link::Waiting(reconnects) = *self {
            *self = reconnects.next().map_or(Link::GaveUp, Link::Connecting);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashSet, VecDeque};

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

    /// The reactions to a run of frames, from a fresh record. A lighten
    /// lightens, as the core does for the window.
    fn run(frames: &[Drawn]) -> Vec<Reaction> {
        let mut streak = Streak::default();
        let mut lightened = false;
        frames
            .iter()
            .map(|drawn| {
                let (next, reaction) = react(streak, lightened, drawn);
                streak = next;
                lightened |= reaction == Reaction::Lighten;
                reaction
            })
            .collect()
    }

    use Reaction::{DrawAgain, Lighten, Reconnect, Report, Rest, TellOutOfMemory};

    #[test]
    fn the_reactions_to_each_outcome() {
        let table: [(&str, Vec<Drawn>, Vec<Reaction>); 13] = [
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
                "taken away twice with other misses between: connect anew too",
                vec![TIMEOUT, SURFACE_LOST, TIMEOUT, SURFACE_LOST],
                vec![DrawAgain, DrawAgain, DrawAgain, Reconnect],
            ),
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
            ("a lost device: connect anew", vec![device_lost(); 2], vec![Reconnect, Reconnect]),
            (
                "a refusal is reported once, then drawn again",
                vec![rejected(), rejected(), DRAWN, rejected()],
                vec![Report, DrawAgain, Rest, DrawAgain],
            ),
            (
                "a hidden window keeps a surface taken away",
                vec![SURFACE_LOST, HIDDEN, SURFACE_LOST],
                vec![DrawAgain, Rest, Reconnect],
            ),
        ];
        for (case, frames, reactions) in table {
            assert_eq!(run(&frames), reactions, "{case}");
        }
    }

    /// Review R5: three frames without a frame in time use up the retries;
    /// a surface taken away after that rested for ever, each input drawing
    /// one more frame that was skipped again, and the window showed the
    /// old picture although the GPU was fine.
    #[test]
    fn a_surface_taken_away_after_the_retries_are_used_up_is_connected_anew() {
        let mut frames = vec![TIMEOUT; 3];
        frames.extend([SURFACE_LOST, SURFACE_LOST]);
        assert_eq!(run(&frames), [DrawAgain, DrawAgain, DrawAgain, Rest, Reconnect]);
    }

    /// A window that draws with less already, as after a lost device once
    /// it had lightened, tells at once instead of lightening again.
    #[test]
    fn a_lighter_window_tells_at_once() {
        assert_eq!(react(Streak::default(), false, &memory()).1, Lighten);
        assert_eq!(react(Streak::default(), true, &memory()).1, TellOutOfMemory);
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

    #[test]
    fn a_lost_device_is_connected_anew_twice_then_given_up() {
        let mut link = Link::Connected((), Reconnects::default());
        assert!(link.lose());
        assert!(matches!(link, Link::Connecting(reconnects) if reconnects.after_a_loss()));
        assert_eq!(link.connected(()), Ok(()));
        assert!(link.lose());
        assert_eq!(link.connected(()), Ok(()));
        assert!(link.lose());
        assert!(matches!(link, Link::GaveUp));
        assert!(!link.lose(), "nothing left to lose");

        // A frame on screen between the losses: connect anew each time.
        let mut link = Link::Connected((), Reconnects::default());
        for _ in 0..5 {
            assert!(link.lose());
            assert_eq!(link.connected(()), Ok(()));
            link.after_frame(&DRAWN);
        }
        assert!(matches!(link, Link::Connected((), Reconnects(0))));
    }

    /// Review R5: after a WebGL context came back, a failed connection
    /// said that the browser has no WebGL2 instead of that the graphics
    /// card was lost: that path never counted a reconnect.
    #[test]
    fn a_connection_that_fails_after_the_webgl_context_came_back_counts_as_a_loss() {
        let mut link = Link::Connected((), Reconnects::default());
        link.context_lost();
        assert!(matches!(link, Link::Waiting(_)), "{link:?}");
        assert!(link.running().is_none(), "nothing to draw with while the context is lost");
        link.context_restored();
        assert!(link.failed().is_some_and(Reconnects::after_a_loss));
        assert!(matches!(link, Link::GaveUp));
        assert_eq!(Link::<()>::default().failed(), Some(Reconnects::default()), "at the start: not after a loss");
    }

    #[test]
    fn a_connection_that_comes_too_late_is_turned_away() {
        let mut link = Link::<u8>::default();
        link.context_lost();
        assert_eq!(link.connected(7), Err(7), "made for the lost context");
        link.context_restored();
        assert_eq!(link.connected(8), Ok(()));
        assert_eq!(link.connected(9), Err(9), "one connection at a time");
    }

    /// Something that happens to the window, as the property test below
    /// draws it.
    #[derive(Debug, Clone)]
    enum Happening {
        /// A frame on a connected GPU, with what became of it. The window
        /// draws it by itself after a reaction that draws again, and after
        /// a rest on the next input.
        Frame(Drawn),
        /// A picture of the gallery after a frame, which failed.
        Picture(RenderError),
        /// The connection the window asked for arrives, or fails.
        Connects(bool),
        /// The browser takes the WebGL context away, or gives it back.
        ContextLost,
        ContextRestored,
    }

    fn happenings() -> Vec<Happening> {
        let mut all: Vec<Happening> =
            [DRAWN, HIDDEN, TIMEOUT, OUTDATED, SURFACE_LOST, memory(), device_lost(), rejected()]
                .into_iter()
                .map(Happening::Frame)
                .collect();
        all.extend(
            [
                RenderError::OutOfMemory(String::new()),
                RenderError::Rejected(String::new()),
                RenderError::DeviceLost { reason: wgpu::DeviceLostReason::Unknown, message: String::new() },
            ]
            .map(Happening::Picture),
        );
        all.extend([
            Happening::Connects(true),
            Happening::Connects(false),
            Happening::ContextLost,
            Happening::ContextRestored,
        ]);
        all
    }

    /// The window's state as the rules see it, and what the test counts
    /// on top: every count that must stay bounded.
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    struct World {
        link: Link<()>,
        streak: Streak,
        /// Frames in a row the window asked for by itself.
        own_frames: u8,
        /// Surfaces taken away since the last frame on screen or the last
        /// connection.
        surfaces_taken: u8,
        /// Connections since the last frame on screen.
        reconnects: u8,
        /// Whether the core draws with less (`Core::lightened`).
        lightened: bool,
    }

    /// The GPU is gone: what the window does about [`Reaction::Reconnect`].
    fn reconnect(world: &mut World) {
        if world.link.lose() && matches!(world.link, Link::Connecting(_)) {
            world.reconnects += 1;
        }
    }

    /// One happening, carried out as the window does (`window.rs`), with
    /// the checks of the property test. `None` if it cannot happen now.
    fn step(world: &World, happening: &Happening) -> Option<World> {
        let mut next = world.clone();
        match happening {
            Happening::Frame(drawn) => {
                next.link.running()?;
                let (streak, reaction) = react(world.streak, world.lightened, drawn);
                next.streak = streak;
                next.lightened |= reaction == Lighten;
                next.link.after_frame(drawn);
                next.own_frames = if reaction.draws_again() { world.own_frames + 1 } else { 0 };
                if drawn == &SURFACE_LOST {
                    next.surfaces_taken += 1;
                    assert!(
                        next.surfaces_taken < 2 || reaction == Reconnect,
                        "endless rest while the surface is gone: {world:?} then {reaction:?}"
                    );
                }
                if drawn == &DRAWN {
                    (next.surfaces_taken, next.reconnects) = (0, 0);
                }
                if matches!(drawn, Err(RenderError::DeviceLost { .. })) {
                    assert_eq!(reaction, Reconnect, "{world:?}");
                }
                if reaction == Reconnect {
                    reconnect(&mut next);
                }
            }
            Happening::Picture(error) => {
                next.link.running()?;
                let (streak, reaction) = react_to_picture(world.streak, error);
                next.streak = streak;
                if reaction.draws_again() {
                    next.own_frames += 1;
                }
                if reaction == Reconnect {
                    reconnect(&mut next);
                }
            }
            Happening::Connects(true) => {
                next.link.connected(()).ok()?;
                next.streak = world.streak.connected();
                (next.own_frames, next.surfaces_taken) = (0, 0);
            }
            Happening::Connects(false) => {
                next.link.failed()?;
            }
            Happening::ContextLost => next.link.context_lost(),
            Happening::ContextRestored => {
                let Link::Waiting(_) = next.link else { return None };
                next.link.context_restored();
                if matches!(next.link, Link::Connecting(_)) {
                    next.reconnects += 1;
                }
            }
        }
        Some(next)
    }

    /// For every sequence of what can happen to the window, it ends up
    /// drawing, connecting anew a bounded number of times, or having told
    /// the player that it gave up: no endless "draw again", no endless
    /// rest while the surface is gone, no endless reconnect.
    ///
    /// The states are few, so instead of random sequences the test visits
    /// every state the window can reach, by every happening, from the
    /// start. That covers every sequence of any length.
    #[test]
    fn every_sequence_of_outcomes_ends_drawing_reconnecting_within_a_bound_or_given_up() {
        let start = World {
            link: Link::default(),
            streak: Streak::default(),
            own_frames: 0,
            surfaces_taken: 0,
            reconnects: 0,
            lightened: false,
        };
        let happenings = happenings();
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = VecDeque::from([start]);
        while let Some(world) = queue.pop_front() {
            for happening in &happenings {
                let Some(next) = step(&world, happening) else { continue };
                assert!(next.own_frames <= MOST_RETRIES + 2, "endless draw again: {world:?} then {happening:?}");
                assert!(next.reconnects <= MOST_RECONNECTS, "endless reconnect: {world:?} then {happening:?}");
                if world.link == Link::GaveUp {
                    assert_eq!(next.link, Link::GaveUp, "given up for good: {happening:?}");
                }
                if seen.insert(next.clone()) {
                    queue.push_back(next);
                }
            }
        }
        // Every phase is reached, drawing and giving up after the last
        // reconnect included.
        let phases: HashSet<_> = seen.iter().map(|world| std::mem::discriminant(&world.link)).collect();
        assert_eq!(phases.len(), 4);
        assert!(seen.iter().any(|world| world.link == Link::GaveUp && world.reconnects == MOST_RECONNECTS));
        assert!(seen.iter().any(|world| world.own_frames == MOST_RETRIES + 2), "the bound is tight");
    }
}
