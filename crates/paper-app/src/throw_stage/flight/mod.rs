//! A flight: the simulation of `paper-flight` advanced a few steps per
//! frame, and what it leaves behind.
//!
//! - [`Airframe`] is a plane as a flight needs it: its flight model, how it
//!   handles (`paper_flight::Handling`), and how stiff it is.
//! - [`Airframes`] keeps the airframes of the last `KEPT_PLANES` planes,
//!   so that going back and forth between planes works none out twice.
//! - [`Flight`] is a flight in progress. [`Flight::advance`] runs as many
//!   physics steps as the frame's time asks for, up to a fixed number, so a
//!   slow device shows the flight in slow motion and never waits for it.
//! - [`Flown`] is a flight that has ended: its states every few
//!   milliseconds, for the trail, the flight record and the replay, and the
//!   report of `paper-flight` on it (D20): class, events, numbers, tip.
//!
//! A flight flies stiff paper or bending paper (D73, the switch "Paper
//! bends"). Both fold up by one rule, that of the bending model (D68): a
//! part that turns beyond `flex::FOLD_LIMIT` for `FOLD_TIME`. So every
//! throw needs the plane's bending model, whichever the paper.
//! [`Stepper::new`](in_flight::Stepper::new) is the one place that
//! chooses how a throw flies; the test throws of the scan for the mark
//! "can fold up" (D77) fly through it too. The bending model is taken
//! after a second of frames: a throw asked for before then waits in the
//! hand.
//!
//! | Module | What it holds |
//! |---|---|
//! | `airframe` | [`Airframe`] and [`Airframes`], and whether a sheet is still flat. |
//! | `bending` | The work on a plane's bending model beside the frames, and how far it is ([`Readiness`]). |
//! | `fold_search` | The scan for the slowest speed that folds a plane up: the mark "can fold up" (D77). |
//! | `in_flight` | [`Flight`] and its stepper, stiff or bending, and the budget of steps per frame ([`Pace`]). |
//! | `flown` | [`Flown`], its [`Path`], and what the flight panel reads of one moment ([`Reading`]). |
//!
//! This module holds the pace of a flight and the counts of what was
//! worked out ([`builds`]).

mod airframe;
mod bending;
mod flown;
mod fold_search;
mod in_flight;

pub use self::airframe::{Airframe, Airframes, Missing, is_flat_sheet};
#[cfg(test)]
pub(crate) use self::bending::READY_AFTER;
pub use self::bending::{RUNS_BESIDE, Readiness, Unbendable};
pub use self::flown::{Flown, Path, Reading, pose};
pub use self::fold_search::MOST_SCAN_FRAMES;
#[cfg(test)]
pub(crate) use self::fold_search::{SCAN_PLACES, SCAN_STEP};
pub use self::in_flight::{Flight, Measure, Pace, interval};
#[cfg(test)]
pub(crate) use self::{airframe::BendingTaken, bending::Arrival};

use std::cell::Cell;

/// The most physics steps one frame of a flight in real time runs: 40 ms of
/// flight. A window that draws 25 frames a second or more shows the flight
/// in real time; a slower one shows it in slow motion, and no frame ever
/// computes more than this.
///
/// Measured with `the_flights_of_the_gallery_planes_are_printed` in
/// `tests.rs` (a native debug build with `paper-flight` optimised, as the
/// workspace builds it; the machine had a load of 5 to 17 on 16 threads):
/// one step takes 10 to 45 µs, depending on the plane, and took 30 to
/// 150 µs before the flight model got faster. A full budget therefore takes
/// 0.8 to 3.6 ms (12 ms with the slower model). Not measured in a browser.
pub const STEPS_PER_FRAME: usize = 80;
/// The most steps a frame runs when the player skips to the end of a
/// flight. 0.2 s of flight, 4 to 18 ms by the same measurement (60 ms with
/// the slower model): the window then draws fewer frames, and still answers.
pub const FAST_STEPS_PER_FRAME: usize = 400;
/// Every this many steps a state is kept: every 5 ms, 200 a second. Enough
/// for a replay in slow motion, and a flight of [`CUT_OFF`] seconds stays
/// below a megabyte. It is also the interval at which the flight report of
/// `paper-flight` looks at a flight, so the report on the kept states is
/// the report on the whole flight.
pub const KEEP_EVERY: usize = 10;
/// Seconds after which a flight that has not landed is stopped. The longest
/// flight of a paper plane indoors lasted 31.2 s (research note 08).
pub const CUT_OFF: f64 = 40.0;

/// The release is shown in slow motion (see [`release_pace`]): at this
/// share of real time for the first [`SLOW_UNTIL`] seconds of the flight,
/// and in real time from [`REAL_FROM`] seconds on.
///
/// Why: a toss of a dart lasts 1 to 1.5 s, and what decides it happens in
/// the first tenths of a second, when the plane turns its nose into the
/// wind or rears up. In real time that is a handful of frames. Slowed, the
/// player sees the plane leave the hand. The flight itself is not changed,
/// and the time readout counts the seconds of the flight.
pub const RELEASE_PACE: f64 = 0.3;
pub const SLOW_UNTIL: f64 = 0.12;
pub const REAL_FROM: f64 = 0.4;

/// How fast a flight is shown `time` seconds after the release, as a share
/// of real time: [`RELEASE_PACE`] at first, then rising smoothly to 1.
pub fn release_pace(time: f64) -> f64 {
    let along = ((time - SLOW_UNTIL) / (REAL_FROM - SLOW_UNTIL)).clamp(0.0, 1.0);
    RELEASE_PACE + (1.0 - RELEASE_PACE) * along * along * (3.0 - 2.0 * along)
}

/// How often this thread has done the two slow pieces of work on a plane
/// since it started. Tests count with it that no plane is worked out twice,
/// and `start_times` in `tests/shell.rs` reads what a start costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Builds {
    /// Flight models with their handling values ([`Airframe::new`]).
    pub models: u32,
    /// Stiffnesses ([`Airframe::stiffen`]).
    pub stiffnesses: u32,
    /// Bending models started ([`Airframe::start_bending`]).
    pub bendings: u32,
}

thread_local! {
    static BUILDS: Cell<Builds> = const { Cell::new(Builds { models: 0, stiffnesses: 0, bendings: 0 }) };
}

/// See [`Builds`].
pub fn builds() -> Builds {
    BUILDS.get()
}

#[cfg(test)]
mod tests;
