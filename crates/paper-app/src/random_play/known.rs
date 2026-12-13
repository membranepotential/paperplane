//! The defects the random player found that are not fixed yet: the table
//! the standing run lets pass, and one regression test per defect, which
//! fails until the defect is fixed. Each test replays the short list of
//! actions the hunt cut the failure down to. A fixed defect leaves the
//! table; its test stays, no longer ignored, and guards the fix. Every
//! test here is of a fixed defect.

use egui::Key;

use super::actions::{Action, Device, Drag, Gesture, Held, Middle, Place, Window, control};
use super::checks::{Check, Finding};
use super::{Player, STEP_TIME, Setup, Tolerate, replay, step};
use crate::plane::Origin;
use crate::ui::room::FOR_A_FINGER;

/// The smallest screen with the sheet pulled up (D111). The findings below
/// that were made on a window of 320 by 480 points, which now shows the
/// message of D111, run on it.
const SMALLEST_UPRIGHT: [f32; 2] = [FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y];

/// A defect found by the random player and not fixed yet: a finding of
/// `check` whose detail contains one of `places`. The standing run lets it
/// pass; `test` is the regression test that shows it.
#[derive(Debug, Clone, Copy)]
pub struct Known {
    pub check: Check,
    pub places: &'static [&'static str],
    pub test: &'static str,
}

impl Known {
    pub fn covers(&self, finding: &Finding) -> bool {
        finding.check == self.check && self.places.iter().any(|place| finding.detail.contains(place))
    }
}

/// Every defect the standing run lets pass, each with its regression test.
pub const KNOWN: &[Known] = &[];

/// Plays `actions` from `setup` with no defect let pass, and fails with the
/// first finding.
fn shows_no_defect(setup: Setup, actions: &[Action]) {
    if let Some(finding) = replay(setup, actions, false) {
        panic!("{:?}: {}", finding.check, finding.detail);
    }
}

#[test]
fn every_known_defect_has_its_own_regression_test() {
    let mut tests: Vec<&str> = KNOWN.iter().map(|known| known.test).collect();
    tests.sort_unstable();
    tests.dedup();
    assert_eq!(tests.len(), KNOWN.len(), "one test per defect");
    assert!(tests.iter().all(|test| test.starts_with("known_")), "`--ignored known` runs them all");
}

/// A drag of `by` points over `frames` frames with nothing else going on.
fn drag(device: Device, by: [f32; 2], frames: u8) -> Gesture {
    Gesture::Drag(Drag { device, by, frames, held: Held::Nothing, middle: Middle::Nothing, cancelled: false })
}

/// The Fold step's hint line (`hint` in `fold_stage/folding.rs`) speaks of
/// a fold in progress, a line in waiting ("A valley fold. Not folded yet.")
/// or a first point chosen ("Now tap the point it folds onto."), before it
/// speaks of a step that no longer folds. Here deleting step 4 of the
/// classic dart breaks step 5, a drag on the paper then proposes a line,
/// and on a phone with the sheet closed no text says the plane is broken.
#[test]
fn known_a_fold_in_progress_hides_that_a_step_does_not_fold() {
    let setup = Setup { window: Window { size: SMALLEST_UPRIGHT, scale: 2.0, touch: true }, plane: None };
    shows_no_defect(
        setup,
        &[
            Action::Point(control("plane-classic_dart", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Point(control("gallery-view-side", [0.5, 0.5]), Gesture::Click(Device::Mouse)),
            Action::Point(control("gallery-fold", [0.5, 0.5]), Gesture::Click(Device::Mouse)),
            Action::Point(
                Place::Window([301.1, 418.6]),
                Gesture::Drag(Drag {
                    device: Device::Mouse,
                    by: [-89.45, -113.4],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Nothing,
                    cancelled: false,
                }),
            ),
            Action::Point(
                Place::Window([227.83978, 275.40634]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-71.53978, -147.05807],
                    frames: 6,
                    held: Held::Nothing,
                    middle: Middle::SecondFinger,
                    cancelled: false,
                }),
            ),
            Action::Resize([2560.0, 1440.0]),
            Action::Point(control("fold-turn-over", [0.5, 0.5]), Gesture::Click(Device::Mouse)),
            Action::Point(
                Place::Window([1140.8, 1020.4]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-786.7471, 157.07349],
                    frames: 30,
                    held: Held::Nothing,
                    middle: Middle::Nothing,
                    cancelled: false,
                }),
            ),
            Action::Point(Place::Window([1733.7906, 1283.2703]), Gesture::Zoom(1.3)),
            Action::Point(control("fold-step-3", [0.3, 0.1]), Gesture::Click(Device::Finger)),
            Action::Point(control("fold-next", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Wait(0.0),
            Action::Point(control("step-delete", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Point(
                Place::Window([1009.3, 276.6]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-80.75, -163.55],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Nothing,
                    cancelled: false,
                }),
            ),
            Action::Point(
                Place::Window([2272.5, 67.2]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-1280.0, 507.7],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Escape,
                    cancelled: false,
                }),
            ),
            Action::Point(
                Place::Window([1253.8, 395.5]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-222.60754, -347.2098],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Escape,
                    cancelled: false,
                }),
            ),
            Action::Point(
                Place::Window([926.3936, 399.80173]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [431.30048, 372.2394],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Nothing,
                    cancelled: false,
                }),
            ),
            Action::Resize(SMALLEST_UPRIGHT),
            Action::Rest,
        ],
    );
}

/// In the Throw step the orbit target can end up below the floor (here at
/// y −0.62 m after a throw and a camera drag). A pinch then zooms in until
/// `OrbitCamera::eye` lifts the eye straight above the target, and the
/// pan of the same pinch, `ViewOffset::pan` in `view.rs`, normalizes
/// `forward × Y`, which is zero there: the camera turns NaN and stays so.
#[test]
fn known_a_pinch_over_a_target_below_the_floor_turns_the_camera_to_nan() {
    let window = Window { size: [1280.0, 800.0], scale: 1.0, touch: false };
    let setup = Setup { window, plane: Some(Origin::Preset(paper_fold::Preset::TheStable)) };
    shows_no_defect(
        setup,
        &[
            Action::Point(control("step-throw", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Resize([390.0, 844.0]),
            Action::Point(Place::Window([15.447826, 142.60857]), Gesture::LongPress(Device::Finger, 1.2)),
            Action::Resize([600.0, 800.0]),
            Action::HoldKey(Key::Space, 0.3),
            Action::Point(
                Place::Window([16.8, 96.5]),
                Gesture::Drag(Drag {
                    device: Device::Mouse,
                    by: [357.30002, 256.0],
                    frames: 12,
                    held: Held::Alt,
                    middle: Middle::Escape,
                    cancelled: true,
                }),
            ),
            Action::Rest,
            Action::Point(
                Place::Window([577.8, 185.4]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-160.6, 162.4],
                    frames: 2,
                    held: Held::Nothing,
                    middle: Middle::SecondFinger,
                    cancelled: false,
                }),
            ),
        ],
    );
}

/// Readouts written with `ui::widgets::Unit::format` show "-0°" or "-0.0 m"
/// for a small negative value, and so do the line of an earlier throw
/// ("-0.0 m in 1.6 s") and the range of a series ("-0.0 to 0.9 m", from
/// `range` in `throw_stage/text.rs`): Rust's `{:.1}` keeps the sign of a
/// value that rounds to zero. Here the aim's angle in
/// the Throw step of the blank sheet, after the pointer aimed a little
/// below the horizon.
#[test]
fn known_readouts_show_a_negative_zero() {
    let setup =
        Setup { window: Window { size: [600.0, 800.0], scale: 1.0, touch: false }, plane: Some(Origin::BlankSheet) };
    shows_no_defect(
        setup,
        &[
            Action::Resize([1280.0, 800.0]),
            Action::Point(control("step-throw", [0.5, 0.5]), Gesture::Click(Device::Mouse)),
            Action::Point(Place::Window([817.6, 71.4]), drag(Device::Finger, [-23.299988, 83.700005], 6)),
            Action::Point(
                Place::Window([916.2, 780.2]),
                Gesture::Drag(Drag {
                    device: Device::Mouse,
                    by: [-162.25, -241.15],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Time(0.9),
                    cancelled: false,
                }),
            ),
            Action::Point(Place::Window([928.4, 373.6]), Gesture::LongPress(Device::Finger, 2.0)),
        ],
    );
}

/// The exact fields of the Throw step (`widgets::number_slider`, an egui
/// `DragValue` with fixed decimals) show "-0" after a throw by aim and hold
/// whose error of the arm left an angle just below zero.
#[test]
fn known_number_fields_show_a_negative_zero() {
    let setup = Setup { window: Window { size: [1280.0, 800.0], scale: 2.0, touch: true }, plane: None };
    shows_no_defect(
        setup,
        &[
            Action::Point(control("plane-heavy_nosed", [0.5, 0.5]), Gesture::LongPress(Device::Finger, 1.4)),
            Action::Point(control("gallery-fold", [0.6, -0.2]), Gesture::Click(Device::Finger)),
            Action::Point(control("gallery-throw", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Resize([2560.0, 1440.0]),
            Action::Point(control("view", [0.5, 0.5]), Gesture::LongPress(Device::Finger, 1.4)),
            Action::Point(control("throw-exact", [1.0, 0.2]), Gesture::Click(Device::Finger)),
        ],
    );
}

/// On a window of 320 by 480 points with the sheet open the view of the
/// Throw step is 51 points high, and the result card, 140 points high,
/// stands from above the window over the top bar down into the view: its
/// buttons are cut by the top bar, and it covers the steps.
#[test]
fn known_a_throw_card_reaches_over_the_top_bar_in_a_low_view() {
    let setup = Setup { window: Window { size: [1280.0, 800.0], scale: 2.0, touch: true }, plane: None };
    shows_no_defect(
        setup,
        &[
            Action::Resize(SMALLEST_UPRIGHT),
            Action::Point(control("step-throw", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Pause(12.1),
            Action::Point(control("view", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Wait(0.5),
            Action::Point(Place::Window([15.1, 345.5]), Gesture::LongPress(Device::Finger, 0.5)),
            Action::Wait(0.5),
        ],
    );
}

/// The same low view in the Fold step: the card with the distances of a
/// fold line (`fold-measure`) is cut by the open sheet below it.
#[test]
fn known_the_measure_card_is_cut_in_a_low_view() {
    let setup = Setup { window: Window { size: [390.0, 844.0], scale: 2.0, touch: true }, plane: None };
    shows_no_defect(
        setup,
        &[
            Action::Point(Place::Window([39.0, 26.2]), Gesture::Click(Device::Finger)),
            Action::Key { key: Key::ArrowDown, held: Held::Nothing, repeats: 0 },
            Action::Point(control("tab-steps", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Key { key: Key::Tab, held: Held::Nothing, repeats: 0 },
            Action::Point(Place::Window([448.1, 756.9]), Gesture::Click(Device::Finger)),
            Action::Point(control("fold-step-6", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Resize(SMALLEST_UPRIGHT),
            Action::Point(Place::Window([233.0, 332.9]), Gesture::Click(Device::Mouse)),
            Action::Point(control("tab-steps", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Point(
                Place::Window([52.4, 170.0]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [159.45, 15.65],
                    frames: 2,
                    held: Held::Nothing,
                    middle: Middle::SecondFinger,
                    cancelled: false,
                }),
            ),
            Action::Point(control("sheet-grip", [0.5, 0.5]), Gesture::Click(Device::Mouse)),
            Action::Point(control("view", [0.5, 0.5]), Gesture::Click(Device::Finger)),
            Action::Point(
                Place::Window([131.31447, 175.06665]),
                Gesture::Drag(Drag {
                    device: Device::Finger,
                    by: [-4.2962494, 78.39467],
                    frames: 12,
                    held: Held::Nothing,
                    middle: Middle::Nothing,
                    cancelled: true,
                }),
            ),
        ],
    );
}

/// "Throw it 20 times" sets its steps per frame by the time since the last
/// frame (`throw_stage::series_budget`). When the random player gave every
/// frame 1/60 s, the series raised its steps to the most it allows, and a
/// frame took 1.1 s of processor time (hunt over seeds 30000 to 30800, seed
/// 30482), which the window, whose frames come later after a long one,
/// does not do. The random player now gives a frame after a frame of the
/// series the time of its steps (D80), and the steps stay where a frame of
/// the series takes a small part of a second, also while the player drags.
/// The test looks at the steps, not at the processor time, which depends on
/// the machine: on a quiet one the frame of 6,400 steps took under a second.
#[test]
fn known_twenty_throws_under_the_random_player_take_no_second_a_frame() {
    let setup = Setup { window: Window { size: [1280.0, 800.0], scale: 2.0, touch: true }, plane: None };
    let actions = [
        Action::Point(Place::Window([615.7, 374.7]), Gesture::Click(Device::Finger)),
        Action::Point(Place::Window([659.5118, 407.68933]), Gesture::DoubleClick(Device::Finger)),
        Action::Point(Place::Window([1034.3, 202.6]), Gesture::LongPress(Device::Finger, 1.6)),
        Action::Point(control("step-shape", [0.8, 0.2]), Gesture::Click(Device::Finger)),
        Action::UndoRedo,
        Action::Point(control("hinge-8", [0.5, 0.5]), Gesture::Click(Device::Finger)),
        Action::Point(control("step-throw", [0.5, 0.5]), Gesture::LongPress(Device::Mouse, 1.2)),
        Action::Wait(0.5),
        // Hunted with a tap on the hall, which threw before D117; a tap on
        // the plane throws now.
        Action::Point(control("throw-plane", [0.5, 0.5]), Gesture::Click(Device::Finger)),
        Action::Wait(0.5),
        Action::Key { key: Key::Space, held: Held::Alt, repeats: 0 },
        Action::Key { key: Key::Enter, held: Held::Nothing, repeats: 1 },
        Action::Wait(0.5),
        Action::Point(control("throw-series", [0.6, 0.8]), Gesture::Click(Device::Finger)),
        Action::Point(Place::Window([420.4, 89.8]), drag(Device::Finger, [355.80002, 145.09999], 6)),
    ];
    let mut player = Player::new(setup, Tolerate::Nothing);
    let mut most = 0;
    for action in &actions {
        if let Err(finding) = step(&mut player, action) {
            panic!("{:?}: {}", finding.check, finding.detail);
        }
        most = most.max(player.series_steps().unwrap_or(0));
    }
    assert!(most > 0, "the series runs");
    let seconds = most as f64 * STEP_TIME;
    assert!(seconds < 0.1, "a frame of the series runs {most} steps, {seconds:.2} s at {STEP_TIME} s a step");
}
