//! Who asked for each frame the window drew.
//!
//! The window draws only when someone asks: a window event, a time egui
//! set, a screen that animates. When frames do not stop, the question is
//! who keeps asking. [`Frames`] remembers that for the last
//! [`Frames::REMEMBERED`] frames. The browser's test interface publishes it,
//! and `paperplane --frame-causes` prints it.
//!
//! A frame the GPU did not draw is drawn again: the renderer says so, and
//! `graphics::faults` decides, a bounded number of times in a row. Such a
//! frame is asked for as [`Cause::Retry`].

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

/// Who asked the window for a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// A window event, by winit's name for it, such as `CursorMoved`.
    Event(&'static str),
    /// The GPU connected.
    Connected,
    /// The time an earlier frame asked for has come.
    Timer,
    /// The frame before asked for the next one at once.
    Next,
    /// A picture of the gallery was rendered after the frame before, or
    /// is tried again.
    Picture,
    /// The GPU did not draw the frame before, or did not draw all of it.
    Retry,
    /// A place in the program asked egui for a frame during the frame
    /// before (`Context::request_repaint`), with its reason if it gave one.
    Asked { file: &'static str, line: u32, reason: String },
}

impl From<egui::RepaintCause> for Cause {
    fn from(cause: egui::RepaintCause) -> Self {
        Cause::Asked { file: cause.file, line: cause.line, reason: cause.reason.into_owned() }
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Event(name) => f.write_str(name),
            Cause::Connected => f.write_str("connected"),
            Cause::Timer => f.write_str("timer"),
            Cause::Next => f.write_str("next"),
            Cause::Picture => f.write_str("picture"),
            Cause::Retry => f.write_str("retry"),
            Cause::Asked { file, line, reason } => {
                // The end of the path says which file; the rest is the
                // folder of whoever built the program.
                let parts: Vec<&str> = file.rsplit(['/', '\\']).take(3).collect();
                let short: Vec<&str> = parts.into_iter().rev().collect();
                write!(f, "{}:{line}", short.join("/"))?;
                if reason.is_empty() { Ok(()) } else { write!(f, " ({reason})") }
            }
        }
    }
}

/// What the window does after a frame. See [`Frames::after_frame`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Then {
    /// Draw the next frame now.
    pub draw_now: bool,
    /// If no event comes first, a frame is due after this time.
    pub wake_after: Option<Duration>,
}

/// The record of the window's frames. See the module documentation.
#[derive(Debug, Default)]
pub struct Frames {
    /// Who has asked for the frame that comes next.
    asking: Vec<Cause>,
    /// The causes of the last frames, oldest first, each with its number.
    drawn: VecDeque<(u64, Vec<Cause>)>,
    /// How many frames were drawn.
    count: u64,
}

impl Frames {
    /// How many frames are remembered.
    pub const REMEMBERED: usize = 20;
    /// How many different causes of one frame are remembered.
    const MOST_CAUSES: usize = 8;

    /// Someone asks for a frame.
    pub fn ask(&mut self, cause: Cause) {
        add(&mut self.asking, cause);
    }

    /// A frame was drawn. `asked_inside` is egui's record of the places in
    /// the program that asked for it.
    pub fn drawn(&mut self, asked_inside: impl IntoIterator<Item = Cause>) {
        let mut causes = std::mem::take(&mut self.asking);
        for cause in asked_inside {
            add(&mut causes, cause);
        }
        self.count += 1;
        if self.drawn.len() == Self::REMEMBERED {
            self.drawn.pop_front();
        }
        self.drawn.push_back((self.count, causes));
    }

    /// The window's rule after each frame. The frame asked for the next
    /// one after `after` (zero: at once; `Duration::MAX`: never);
    /// `pictured` says that the shell tried a picture of the gallery after
    /// it, which the next frame shows; `retry` says that the GPU did not
    /// draw it and the window draws it again.
    ///
    /// Any of the three draws the next frame now. Otherwise the window
    /// sleeps until `after` has passed.
    pub fn after_frame(&mut self, after: Duration, pictured: bool, retry: bool) -> Then {
        let causes = [(after.is_zero(), Cause::Next), (pictured, Cause::Picture), (retry, Cause::Retry)];
        let mut draw_now = false;
        for (asks, cause) in causes {
            if asks {
                self.ask(cause);
                draw_now = true;
            }
        }
        let wake_after = (!draw_now && after != Duration::MAX).then_some(after);
        Then { draw_now, wake_after }
    }

    /// How many frames were drawn.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// The causes of the last frame.
    pub fn last(&self) -> Option<&[Cause]> {
        self.drawn.back().map(|(_, causes)| causes.as_slice())
    }

    /// The last frames, oldest first, one line each: the frame's number and
    /// who asked for it, such as `412: CursorMoved, next`.
    pub fn lines(&self) -> impl Iterator<Item = String> + '_ {
        self.drawn.iter().map(|(number, causes)| line(*number, causes))
    }

    /// The line of the last frame, as [`Frames::lines`] writes it.
    pub fn last_line(&self) -> Option<String> {
        self.drawn.back().map(|(number, causes)| line(*number, causes))
    }
}

fn add(causes: &mut Vec<Cause>, cause: Cause) {
    if causes.len() < Frames::MOST_CAUSES && !causes.contains(&cause) {
        causes.push(cause);
    }
}

fn line(number: u64, causes: &[Cause]) -> String {
    let causes: Vec<String> = causes.iter().map(Cause::to_string).collect();
    let causes = if causes.is_empty() { "nobody asked".to_owned() } else { causes.join(", ") };
    format!("{number}: {causes}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_that_asks_for_a_later_frame_sets_the_time_and_a_picture_draws_at_once() {
        let mut frames = Frames::default();
        frames.ask(Cause::Event("MouseInput"));
        frames.drawn([]);
        let later = Duration::from_millis(300);
        assert_eq!(frames.after_frame(later, false, false), Then { draw_now: false, wake_after: Some(later) });
        assert_eq!(frames.after_frame(Duration::MAX, false, false), Then { draw_now: false, wake_after: None });
        assert_eq!(frames.after_frame(Duration::MAX, true, false), Then { draw_now: true, wake_after: None });
        frames.drawn([]);
        assert_eq!(frames.last_line().as_deref(), Some("2: picture"));
        assert_eq!(frames.after_frame(Duration::ZERO, false, false), Then { draw_now: true, wake_after: None });
        frames.drawn([]);
        assert_eq!(frames.last_line().as_deref(), Some("3: next"));
    }

    /// A drawn frame that asks for nothing is the last one: the window
    /// sleeps. Only a frame the GPU did not draw is drawn again.
    #[test]
    fn the_window_sleeps_after_a_drawn_frame_and_draws_again_after_a_missed_one() {
        let mut frames = Frames::default();
        frames.ask(Cause::Event("CursorMoved"));
        frames.drawn([]);
        assert!(!frames.after_frame(Duration::MAX, false, false).draw_now, "no repeat");
        frames.ask(Cause::Event("Resized"));
        frames.drawn([]);
        let later = Duration::from_millis(300);
        assert_eq!(frames.after_frame(later, false, true), Then { draw_now: true, wake_after: None });
        frames.drawn([]);
        let lines: Vec<String> = frames.lines().collect();
        assert_eq!(lines, ["1: CursorMoved", "2: Resized", "3: retry"]);
    }

    #[test]
    fn the_last_twenty_frames_are_remembered_with_who_asked() {
        let mut frames = Frames::default();
        for _ in 0..25 {
            frames.ask(Cause::Event("CursorMoved"));
            frames.ask(Cause::Event("CursorMoved"));
            frames.drawn([Cause::Asked {
                file: "/home/someone/paperplane/crates/paper-app/src/core.rs",
                line: 163,
                reason: "animation".to_owned(),
            }]);
        }
        let lines: Vec<String> = frames.lines().collect();
        assert_eq!(lines.len(), Frames::REMEMBERED);
        assert_eq!(lines[0], "6: CursorMoved, paper-app/src/core.rs:163 (animation)", "a cause is named once");
        assert_eq!(frames.last_line().as_deref(), Some("25: CursorMoved, paper-app/src/core.rs:163 (animation)"));

        frames.drawn([]);
        assert_eq!(frames.last_line().as_deref(), Some("26: nobody asked"));
        for index in 0..20 {
            frames.ask(Cause::Asked { file: "a.rs", line: index, reason: String::new() });
        }
        frames.drawn([]);
        assert_eq!(frames.last().map(<[Cause]>::len), Some(Frames::MOST_CAUSES), "a frame keeps a few causes");
    }
}
