//! A count of the work the engine was asked to do, for tests of its callers.
//!
//! A screen that shows a packet asks the engine for its landmarks, its
//! creases and what a fold would do. These answers take time that grows
//! with the packet, so a caller keeps them while the packet stays. A test of
//! the caller reads [`calls`] before and after a stretch of frames in which
//! nothing changes, and expects the same number.

use std::cell::Cell;

thread_local! {
    static CALLS: Cell<u64> = const { Cell::new(0) };
}

/// Counts one question to the engine.
pub(crate) fn count() {
    CALLS.with(|calls| calls.set(calls.get() + 1));
}

/// How many questions this thread has asked the engine: every call of
/// [`crate::preview_step`] (and so of `fold_step`, `fold` and `build`),
/// [`crate::flaps`], [`crate::resolve_line`], [`crate::shape()`],
/// [`crate::partner`], [`crate::partner_bend`], [`crate::symmetry`], and of
/// `landmarks`, `creases`, `layers_at` and `thickest_place` of a packet.
pub fn calls() -> u64 {
    CALLS.with(Cell::get)
}
