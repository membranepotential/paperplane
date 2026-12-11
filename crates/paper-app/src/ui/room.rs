//! Whether a screen has room for Paperplane's screens (D111). Below the
//! smallest size the shell shows one message in their place and keeps
//! everything as it was.

use egui::Vec2;
use serde::{Deserialize, Serialize};

use crate::ui::theme;

/// The smallest screens that show every control of every screen of
/// Paperplane, in points of the part inside the safe area: one for each
/// way the layout places the panels (`ui::layout`). A screen is enough if
/// it holds one of the three. Measured on the fold screen, whose rows and
/// card with the measures of a line need the most room, with the sizes for
/// touch screens, which are larger than those for a mouse (D111).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smallest {
    /// The sheet pulled up from the bottom, as on a phone held upright.
    /// Below 355 points of width the fold screen's rows take two lines
    /// each and the card loses a field; below 623 of height the sheet,
    /// open under the card, keeps less than a control's height.
    pub upright: Vec2,
    /// The sheet beside the view, as on a phone on its side. Below 828
    /// points of width the line's row of the fold screen takes two lines;
    /// below 386 of height the card has no room under the rows.
    pub beside: Vec2,
    /// The panels at the sides of the view: from where the layout has
    /// them, it holds everything.
    pub panels: Vec2,
}

/// See [`Smallest`]; each measured size is rounded up to the 4-point grid
/// of D18. A phone of 390 by 844 points (the iPhone 17 has 402 by 874)
/// holds the first, and on its side, without a notch, the second.
pub const SMALLEST: Smallest = Smallest {
    upright: Vec2::new(356.0, 624.0),
    beside: Vec2::new(828.0, 388.0),
    panels: Vec2::new(theme::NARROW_BELOW, theme::SHORT_BELOW),
};

impl Smallest {
    /// Whether a screen of `size` points holds one of the three sizes.
    pub fn holds(&self, size: Vec2) -> bool {
        let holds = |least: Vec2| size.x >= least.x && size.y >= least.y;
        holds(self.upright) || holds(self.beside) || holds(self.panels)
    }
}

/// Why a screen is too small, which decides what the message says. The
/// session journal writes it as it is named here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TooSmall {
    /// A window, which the player can make larger: a pointer that is no
    /// finger.
    Window,
    /// A phone on its side that has room for Paperplane upright.
    OnItsSide,
    /// A phone that is too small either way.
    Phone,
}

impl TooSmall {
    /// Why a screen whose part inside the safe area is `size` points is too
    /// small, or `None` if it is not. `touch`: the main pointer is a finger,
    /// as on a phone.
    pub fn of(size: Vec2, touch: bool) -> Option<TooSmall> {
        if SMALLEST.holds(size) {
            None
        } else if !touch {
            Some(TooSmall::Window)
        } else if SMALLEST.holds(Vec2::new(size.y, size.x)) {
            Some(TooSmall::OnItsSide)
        } else {
            Some(TooSmall::Phone)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: f32, height: f32) -> Vec2 {
        Vec2::new(width, height)
    }

    /// The phones D111 names, and the windows of a desktop.
    #[test]
    fn phones_and_windows_that_are_enough() {
        for (width, height) in [
            (390.0, 844.0),
            (402.0, 874.0),
            (360.0, 780.0),
            (844.0, 390.0),
            (874.0, 402.0),
            (1280.0, 800.0),
            (800.0, 600.0),
            (683.0, 650.0),
            (1280.0, 400.0),
            (356.0, 624.0),
            (828.0, 388.0),
            (720.0, 540.0),
        ] {
            assert!(SMALLEST.holds(size(width, height)), "{width} by {height}");
            assert_eq!(TooSmall::of(size(width, height), true), None, "{width} by {height}");
        }
    }

    #[test]
    fn screens_that_are_too_small_say_why() {
        let cases = [
            (320.0, 568.0, true, TooSmall::Phone),
            (375.0, 553.0, true, TooSmall::Phone),
            (568.0, 320.0, true, TooSmall::Phone),
            (390.0, 390.0, true, TooSmall::Phone),
            // An iPhone 17 on its side, inside its safe area.
            (756.0, 381.0, true, TooSmall::OnItsSide),
            (667.0, 375.0, true, TooSmall::OnItsSide),
            (700.0, 360.0, true, TooSmall::OnItsSide),
            (800.0, 500.0, false, TooSmall::Window),
            (716.0, 540.0, false, TooSmall::Window),
            (355.0, 900.0, false, TooSmall::Window),
            (1280.0, 387.0, false, TooSmall::Window),
            (200.0, 150.0, false, TooSmall::Window),
        ];
        for (width, height, touch, why) in cases {
            assert_eq!(TooSmall::of(size(width, height), touch), Some(why), "{width} by {height}");
        }
    }
}
