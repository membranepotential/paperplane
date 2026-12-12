//! Whether a screen has room for Paperplane's screens (D111). Below the
//! smallest size the shell shows one message in their place and keeps
//! everything as it was.

use egui::Vec2;
use serde::{Deserialize, Serialize};

use crate::ui::theme::Metrics;

/// The smallest screens that show every control of every screen of
/// Paperplane with the controls of one kind of pointer, in points of the
/// part inside the safe area. A screen is enough if it holds one of the
/// sizes. They form a staircase, each narrower and higher than the one
/// before: the fold screen, whose rows and measure card need the most
/// room, gives up width for height. The sizes come from the survey in
/// `fold_stage::tests::room`, which shows the fold screen with the limit
/// off; each is the least on the 4-point grid of D18. The narrowest size
/// is 320 points wide by choice: no phone in use is narrower (D111).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smallest {
    /// Widest and lowest first.
    pub sizes: &'static [Vec2],
}

/// With the controls for a finger: 44-point targets.
pub const FOR_A_FINGER: Smallest = Smallest {
    sizes: &[
        Vec2::new(828.0, 388.0),
        Vec2::new(788.0, 448.0),
        Vec2::new(596.0, 500.0),
        Vec2::new(468.0, 572.0),
        Vec2::new(348.0, 624.0),
        Vec2::new(320.0, 684.0),
    ],
};

/// With the controls for a mouse.
pub const FOR_A_MOUSE: Smallest = Smallest {
    sizes: &[
        Vec2::new(828.0, 300.0),
        Vec2::new(788.0, 348.0),
        Vec2::new(596.0, 388.0),
        Vec2::new(476.0, 436.0),
        Vec2::new(348.0, 488.0),
        Vec2::new(320.0, 536.0),
    ],
};

impl Smallest {
    /// The sizes for the controls `metrics` gives the widgets.
    pub fn of(metrics: Metrics) -> Smallest {
        if metrics.touch { FOR_A_FINGER } else { FOR_A_MOUSE }
    }

    /// The widest and lowest size: for a finger, a phone on its side at
    /// the least.
    pub const fn lowest(&self) -> Vec2 {
        self.sizes[0]
    }

    /// The narrowest and highest size: for a finger, a phone held upright
    /// at the least.
    pub const fn narrowest(&self) -> Vec2 {
        self.sizes[self.sizes.len() - 1]
    }

    /// Whether a screen of `size` points holds one of the sizes.
    pub fn holds(&self, size: Vec2) -> bool {
        self.sizes.iter().any(|least| size.x >= least.x && size.y >= least.y)
    }

    /// The least height of a size that is higher than wide: a screen held
    /// upright that is at least this high is enough at some width.
    fn upright_height(&self) -> f32 {
        self.sizes.iter().filter(|least| least.y > least.x).map(|least| least.y).fold(f32::INFINITY, f32::min)
    }
}

/// Why a screen is too small, which decides what the message says. The
/// session journal writes it as it is named here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TooSmall {
    /// A window, which the player can make larger: the main pointer is
    /// fine, a mouse or a touchpad, or the program runs natively.
    Window,
    /// A phone or tablet on its side whose long side is high enough for
    /// Paperplane held upright.
    OnItsSide,
    /// A phone, or a tablet's narrow pane, that is too small: the player
    /// may have a larger screen or window at hand, or not.
    Screen,
}

impl TooSmall {
    /// Why a screen whose part inside the safe area is `size` points is too
    /// small for `smallest`, or `None` if it is not. `coarse`: the platform
    /// says the main pointer is coarse, a finger (a browser's
    /// `(pointer: coarse)`); a touch on a laptop's screen does not make it
    /// so.
    ///
    /// Turned upright, a screen's long side becomes its height; what it
    /// keeps of its width is not known here, as the safe area and a
    /// browser's bars change with the turn. So "turn it upright" is said
    /// only where the long side is high enough, and nothing is said of the
    /// screen as such.
    pub fn of(size: Vec2, smallest: Smallest, coarse: bool) -> Option<TooSmall> {
        if smallest.holds(size) {
            None
        } else if !coarse {
            Some(TooSmall::Window)
        } else if size.x > size.y && size.x >= smallest.upright_height() {
            Some(TooSmall::OnItsSide)
        } else {
            Some(TooSmall::Screen)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: f32, height: f32) -> Vec2 {
        Vec2::new(width, height)
    }

    /// Each list of sizes is a staircase: each narrower and higher than
    /// the one before, so that none holds another.
    #[test]
    fn the_sizes_are_a_staircase() {
        for smallest in [FOR_A_FINGER, FOR_A_MOUSE] {
            for pair in smallest.sizes.windows(2) {
                assert!(pair[1].x < pair[0].x && pair[1].y > pair[0].y, "{pair:?}");
            }
        }
    }

    /// The phones D111 names, the windows the review R28 measured, and the
    /// windows from 720 by 480 points that had side panels before D111.
    #[test]
    fn phones_and_windows_that_are_enough() {
        let phones = [(390.0, 844.0), (402.0, 874.0), (360.0, 780.0), (320.0, 700.0), (844.0, 390.0)];
        let windows = [(716.0, 540.0), (720.0, 536.0), (700.0, 600.0), (800.0, 500.0), (1280.0, 400.0)];
        for (width, height) in phones.into_iter().chain(windows) {
            assert!(FOR_A_FINGER.holds(size(width, height)), "{width} by {height}");
        }
        let mouse = [(640.0, 480.0), (352.0, 624.0), (824.0, 388.0), (640.0, 590.0), (1280.0, 320.0)];
        let laptops = (720..828).step_by(4).flat_map(|width| (480..540).step_by(4).map(move |height| (width, height)));
        for (width, height) in mouse.into_iter().chain(windows).chain(laptops.map(|(w, h)| (w as f32, h as f32))) {
            assert_eq!(TooSmall::of(size(width, height), FOR_A_MOUSE, false), None, "{width} by {height}");
        }
    }

    #[test]
    fn screens_that_are_too_small_say_why() {
        let cases = [
            // A small phone, held either way, and the iPhone SE on its side.
            (320.0, 568.0, true, TooSmall::Screen),
            (568.0, 320.0, true, TooSmall::Screen),
            (667.0, 375.0, true, TooSmall::OnItsSide),
            (390.0, 390.0, true, TooSmall::Screen),
            // An iPhone 17 on its side, inside its safe area, with and
            // without Safari's bar.
            (750.0, 382.0, true, TooSmall::OnItsSide),
            (750.0, 340.0, true, TooSmall::OnItsSide),
            // A tablet's narrow pane.
            (320.0, 600.0, true, TooSmall::Screen),
            // Windows, and a laptop's touch screen after a tap: its
            // controls are a finger's, its pointer is fine.
            (700.0, 440.0, false, TooSmall::Window),
            (200.0, 150.0, false, TooSmall::Window),
            (1280.0, 296.0, false, TooSmall::Window),
        ];
        for (width, height, coarse, why) in cases {
            assert_eq!(TooSmall::of(size(width, height), FOR_A_FINGER, coarse), Some(why), "{width} by {height}");
        }
        assert_eq!(TooSmall::of(size(1280.0, 296.0), FOR_A_MOUSE, false), Some(TooSmall::Window));
    }
}
