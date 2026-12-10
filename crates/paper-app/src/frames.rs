//! Who asked for each frame the window drew, and the one frame the window
//! draws again before it sleeps.
//!
//! The window draws only when someone asks: a window event, a time egui
//! set, a screen that animates. When frames do not stop, the question is
//! who keeps asking. [`Frames`] remembers that for the last
//! [`Frames::REMEMBERED`] frames. The browser's test interface publishes it,
//! and `paperplane --frame-causes` prints it.
//!
//! # The repeated frame
//!
//! The renderer skips a frame quietly when the window's surface has no
//! picture to draw into: right after a resize, while the window is hidden,
//! or when the GPU is busy. It does not say so. The program has then moved
//! on, the screen has not, and a window that goes to sleep now shows the
//! old picture until the next input. So before the window sleeps it draws
//! the last frame once more.
//!
//! The bound: one repeated frame for each time the window goes to sleep
//! after something from outside asked for a frame (a window event, a
//! timer, the GPU, a picture). A repeated frame never earns another, and
//! neither do the frames it asks for itself, so repeats cannot keep the
//! window awake. Two skipped frames in a row still leave the old picture;
//! closing that needs the renderer to say that it skipped.

use std::collections::VecDeque;
use std::fmt;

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
    /// A picture of the gallery was rendered after the frame before.
    Picture,
    /// The window draws its last frame once more before it sleeps.
    Repeat,
    /// A place in the program asked egui for a frame during the frame
    /// before (`Context::request_repaint`), with its reason if it gave one.
    Asked { file: &'static str, line: u32, reason: String },
}

impl Cause {
    /// True for the causes that come from the window's own bookkeeping.
    /// Every other cause is from outside and earns a repeated frame.
    fn is_the_windows_own(&self) -> bool {
        matches!(self, Cause::Next | Cause::Repeat | Cause::Asked { .. })
    }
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
            Cause::Repeat => f.write_str("repeat"),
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

/// The record of the window's frames. See the module documentation.
#[derive(Debug, Default)]
pub struct Frames {
    /// Who has asked for the frame that comes next.
    asking: Vec<Cause>,
    /// The causes of the last frames, oldest first, each with its number.
    drawn: VecDeque<(u64, Vec<Cause>)>,
    /// How many frames were drawn.
    count: u64,
    /// Something from outside has asked for a frame since the last repeat.
    repeat_earned: bool,
}

impl Frames {
    /// How many frames are remembered.
    pub const REMEMBERED: usize = 20;
    /// How many different causes of one frame are remembered.
    const MOST_CAUSES: usize = 8;

    /// Someone asks for a frame.
    pub fn ask(&mut self, cause: Cause) {
        self.repeat_earned |= !cause.is_the_windows_own();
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

    /// The window is about to sleep: nobody has asked for a frame at once.
    /// True if it draws the last frame once more first; the repeat is then
    /// asked for. See the module documentation for the bound.
    pub fn repeat_before_sleep(&mut self) -> bool {
        let repeat = std::mem::take(&mut self.repeat_earned);
        if repeat {
            add(&mut self.asking, Cause::Repeat);
        }
        repeat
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

    /// Runs the window's rule after a frame: `at_once` says that the frame
    /// asked for the next one. Returns whether another frame follows.
    fn after_frame(frames: &mut Frames, at_once: bool) -> bool {
        frames.drawn([]);
        if at_once {
            frames.ask(Cause::Next);
            return true;
        }
        frames.repeat_before_sleep()
    }

    #[test]
    fn the_window_draws_its_last_frame_once_more_before_it_sleeps() {
        let mut frames = Frames::default();
        frames.ask(Cause::Event("CursorMoved"));
        assert!(after_frame(&mut frames, false), "the frame may have been skipped: once more");
        assert!(!after_frame(&mut frames, false), "the repeat earns no repeat: the window sleeps");
        assert_eq!(frames.count(), 2);
        let lines: Vec<String> = frames.lines().collect();
        assert_eq!(lines, ["1: CursorMoved", "2: repeat"]);
    }

    #[test]
    fn frames_that_follow_each_other_are_repeated_once_at_the_end() {
        let mut frames = Frames::default();
        frames.ask(Cause::Event("MouseInput"));
        assert!(after_frame(&mut frames, true));
        assert!(after_frame(&mut frames, true));
        assert!(after_frame(&mut frames, false), "one repeat after the animation");
        assert!(!after_frame(&mut frames, false));
        assert_eq!(frames.count(), 4);
    }

    /// The bound: whatever a repeated frame asks for, no second repeat
    /// follows until something from outside asks again.
    #[test]
    fn a_repeat_that_asks_for_frames_does_not_earn_another_repeat() {
        let mut frames = Frames::default();
        frames.ask(Cause::Timer);
        assert!(after_frame(&mut frames, false), "the repeat");
        // The repeated frame asks for the next one at once, and that one too.
        assert!(after_frame(&mut frames, true));
        frames.ask(Cause::Asked { file: "src/core.rs", line: 1, reason: String::new() });
        assert!(after_frame(&mut frames, true));
        assert!(!after_frame(&mut frames, false), "nothing from outside asked: no repeat, the window sleeps");

        frames.ask(Cause::Picture);
        assert!(after_frame(&mut frames, false), "a new cause from outside earns one again");
        assert!(!after_frame(&mut frames, false));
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
