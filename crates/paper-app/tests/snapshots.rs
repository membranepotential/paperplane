//! References of the whole program: the gallery and each step on a desktop
//! and a phone, the open sheet upright and on its side, a phone with a
//! notch, and the closed Throw step of a plane that does not fold.
//!
//! Each reference in `tests/snapshots/` is a text list (`.txt`) that must
//! match exactly, and a picture (`.png`) compared strictly inside the
//! interface and loosely in the 3D scene; see `paper_app::golden`.
//!
//! Rewrite every reference after an intended change:
//!
//! ```text
//! PAPERPLANE_UPDATE_SNAPSHOTS=1 cargo test -p paper-app
//! ```
//!
//! Without a graphics adapter the pictures are skipped with a SKIPPED line
//! and the text lists are still compared.

use egui::epaint::MarginF32;
use paper_app::golden;
use paper_app::headless::Headless;

mod common;

const FOLDER: &str = "tests/snapshots";

fn desktop() -> Headless {
    Headless::new(1280.0, 800.0)
}

fn phone() -> Headless {
    Headless::new(390.0, 844.0).scale(2.0).touch(true)
}

#[test]
fn the_gallery_on_a_desktop() {
    golden::check(FOLDER, "gallery-desktop", &mut Headless::start(1280.0, 800.0));
}

#[test]
fn the_gallery_on_a_phone() {
    golden::check(FOLDER, "gallery-phone", &mut Headless::start(390.0, 844.0).scale(2.0).touch(true));
}

#[test]
fn fold_on_a_desktop() {
    golden::check(FOLDER, "fold-desktop", &mut desktop());
}

#[test]
fn shape_on_a_desktop() {
    let mut app = desktop();
    app.click("step-shape").expect("the step control shows");
    golden::check(FOLDER, "shape-desktop", &mut app);
}

#[test]
fn throw_on_a_desktop() {
    let mut app = desktop();
    app.click("step-throw").expect("the dart can be thrown");
    golden::check(FOLDER, "throw-desktop", &mut app);
}

#[test]
fn fold_on_a_phone() {
    golden::check(FOLDER, "fold-phone", &mut phone());
}

#[test]
fn shape_on_a_phone_with_the_sheet_open() {
    let mut app = phone();
    app.tap("step-shape").expect("the step control shows");
    app.tap("sheet-grip").expect("the grip shows");
    app.advance(0.5);
    golden::check(FOLDER, "shape-phone-sheet", &mut app);
}

#[test]
fn throw_on_a_phone() {
    let mut app = phone();
    app.tap("step-throw").expect("the dart can be thrown");
    golden::check(FOLDER, "throw-phone", &mut app);
}

/// A notch above and a home bar below: the bars' paper reaches the edges,
/// their controls keep clear.
#[test]
fn fold_on_a_phone_with_a_notch() {
    let insets = MarginF32 { left: 0.0, right: 0.0, top: 47.0, bottom: 34.0 };
    golden::check(FOLDER, "fold-phone-notch", &mut phone().safe_area(insets));
}

/// A small phone held sideways: the sheet opens beside the view.
#[test]
fn fold_on_a_phone_on_its_side_with_the_sheet_open() {
    let mut app = Headless::new(667.0, 375.0).scale(2.0).touch(true);
    app.tap("tab-steps").expect("the closed sheet shows its tabs");
    app.advance(0.5);
    golden::check(FOLDER, "fold-phone-sideways-sheet", &mut app);
}

/// The Throw step is closed and the hint line says why.
#[test]
fn a_plane_that_does_not_fold() {
    let mut app = Headless::with_core(common::broken_dart(), 1280.0, 800.0);
    app.click("step-shape").expect("shape stays open");
    golden::check(FOLDER, "broken-desktop", &mut app);
}
