//! The program driven through the headless runner, without a GPU: steps,
//! the disabled Throw, the layout switch, the pull-up sheet, and the camera
//! gestures at two pixel ratios.

use std::time::Duration;

use egui::{Key, Pos2, Vec2};
use glam::DVec2;
use paper_app::core::Core;
use paper_app::fold_stage::Progress;
use paper_app::headless::{Headless, ScriptError};
use paper_app::plane::{Origin, Source};
use paper_app::state::{App, Step};
use paper_app::ui::layout::Form;
use paper_fold::{Direction, FlapChoice, LineSpec, PaperPoint, Preset};

const DESKTOP: [f32; 2] = [1280.0, 800.0];
const PHONE: [f32; 2] = [390.0, 844.0];

fn desktop() -> Headless {
    Headless::new(DESKTOP[0], DESKTOP[1])
}

fn phone(scale: f32) -> Headless {
    Headless::new(PHONE[0], PHONE[1]).scale(scale).touch(true)
}

/// The Classic dart with a second step that folds along a line through one
/// point twice, which no sheet can do.
fn broken_dart() -> Core {
    let mut app = App::new(Origin::Preset(Preset::ClassicDart));
    let mut program = app.plane.program().clone();
    let point = PaperPoint(DVec2::new(0.05, 0.05));
    let bad = paper_fold::Step::Fold {
        line: LineSpec::Through(point, point),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    program.steps.insert(1, bad);
    app.plane.set_program(program);
    Core::new(app)
}

#[test]
fn the_three_steps_are_clickable_and_going_back_keeps_the_plane() {
    let mut app = desktop();
    assert_eq!(app.step(), Step::Fold);
    let program = app.core().app().plane.program().clone();
    for step in [Step::Shape, Step::Throw, Step::Fold, Step::Throw] {
        app.click(step.test_id().as_str()).expect("the step control shows every step");
        assert_eq!(app.step(), step);
    }
    assert_eq!(app.core().app().plane.program(), &program, "moving between steps changes no fold");
}

#[test]
fn a_plane_that_does_not_fold_cannot_be_thrown() {
    let mut app = Headless::with_core(broken_dart(), DESKTOP[0], DESKTOP[1]);
    let throw = app.control("step-throw").expect("the throw step shows");
    assert!(!throw.enabled);
    let refused = app.click("step-throw");
    assert!(matches!(refused, Err(ScriptError::Disabled(_))), "{refused:?}");
    assert_eq!(app.step(), Step::Fold);
    app.click("step-shape").expect("shape stays open");
    assert_eq!(app.step(), Step::Shape);
}

#[test]
fn the_steps_list_the_buttons_and_the_arrow_keys_walk_through_the_folds() {
    let mut app = desktop();
    let total = app.core().app().plane.folded_steps();
    let progress = |app: &Headless| app.core().app().fold.progress;
    assert_eq!(progress(&app), Progress::Finished);
    assert!(!app.control("fold-next").expect("the walk has buttons").enabled, "the end is shown");

    app.click("fold-step-0").expect("the list starts with the unfolded sheet");
    assert_eq!(progress(&app), Progress::After(0));
    let sheet = app.camera().expect("a frame ran");
    app.click("fold-next").expect("next is enabled");
    app.key(Key::ArrowRight);
    assert_eq!(progress(&app), Progress::After(2));
    app.key(Key::ArrowLeft);
    app.click("fold-previous").expect("previous is enabled");
    assert_eq!(progress(&app), Progress::After(0));
    assert!(!app.control("fold-previous").expect("shown").enabled, "nothing comes before the sheet");

    app.click(&format!("fold-step-{total}")).expect("the last step is listed");
    assert_eq!(progress(&app), Progress::Finished, "the last step is the finished packet");
    assert_ne!(app.camera().expect("a frame ran"), sheet, "the camera frames the paper shown");

    app.click("fold-step-3").expect("listed");
    app.click("step-shape").expect("the shape step shows");
    assert!(app.core().app().plane.flight_ready().is_ok(), "the walk changes no fold");
    app.click("step-fold").expect("back");
    assert_eq!(progress(&app), Progress::After(3), "the walk is kept while shaping");
}

#[test]
fn the_plane_menu_lists_every_preset() {
    let mut app = desktop();
    app.click("plane-menu").expect("the menu shows");
    for preset in Preset::ALL {
        let name = Origin::Preset(preset).name();
        assert!(app.is_visible(&format!("plane-{name}")), "{name} is listed");
    }
}

#[test]
fn the_plane_menu_starts_a_blank_sheet() {
    let mut app = desktop();
    app.click("plane-menu").expect("the menu shows");
    app.click("plane-blank-a4-sheet").expect("the menu lists the blank sheet");
    assert_eq!(app.core().app().plane.source(), &Source::Menu(Origin::BlankSheet));
    assert!(!app.is_visible("plane-blank-a4-sheet"), "choosing closes the menu");
}

#[test]
fn the_layout_turns_narrow_below_720_points_and_back() {
    let mut app = desktop();
    let form = |app: &Headless| app.core().layout().map(|layout| layout.form);
    assert_eq!(form(&app), Some(Form::Wide));
    assert!(!app.is_visible("tab-steps"), "wide layouts have side panels, not tabs");
    app.resize(719.0, 800.0);
    assert_eq!(form(&app), Some(Form::Narrow));
    assert!(app.is_visible("sheet-grip"));
    app.resize(720.0, 800.0);
    assert_eq!(form(&app), Some(Form::Wide));
}

#[test]
fn a_tap_on_the_grip_opens_the_sheet_and_a_drag_down_closes_it() {
    let mut app = phone(3.0);
    assert!(!app.is_visible("sheet-body"));
    app.tap("sheet-grip").expect("the closed sheet shows its grip");
    app.advance(0.5);
    assert!(app.core().sheet_open());
    let body = app.control("sheet-body").expect("the open sheet shows its body").rect;
    assert!(body.height() > PHONE[1] * 0.4, "the sheet covers a good part of the screen: {body:?}");
    assert!(app.is_visible("fold-step-1"), "the steps tab lists the steps");

    let grip = app.control("sheet-grip").expect("the grip moves up with the sheet").rect.center();
    app.touch_drag(grip, grip + Vec2::new(0.0, 200.0));
    app.advance(0.5);
    assert!(!app.core().sheet_open());
}

#[test]
fn a_tap_on_another_tab_switches_tabs_and_opens_the_sheet() {
    let mut app = phone(2.0);
    app.tap("tab-pattern").expect("the sheet shows its tabs while closed");
    app.advance(0.5);
    assert!(app.core().sheet_open());
    assert!(!app.is_visible("fold-step-1"), "the pattern tab shows the drawing, not the list");
}

/// The same finger path in points turns the camera by the same angle at
/// every pixel ratio.
#[test]
fn a_finger_turns_the_camera_alike_at_one_and_two_pixels_per_point() {
    let eye_after_drag = |scale: f32| {
        let mut app = phone(scale);
        let start = app.camera().expect("a frame ran").eye;
        app.touch_drag(Pos2::new(120.0, 300.0), Pos2::new(220.0, 340.0));
        let end = app.camera().expect("a frame ran").eye;
        assert!(start.distance(end) > 0.05, "the drag turns the camera");
        end
    };
    let one = eye_after_drag(1.0);
    let two = eye_after_drag(2.0);
    assert!(one.distance(two) < 1e-9, "1x {one} and 2x {two}");
}

#[test]
fn two_fingers_zoom_and_the_mouse_wheel_zooms_too() {
    let distance = |app: &Headless| {
        let camera = app.camera().expect("a frame ran");
        camera.eye.distance(camera.target)
    };
    let mut app = phone(2.0);
    let before = distance(&app);
    app.pinch(Pos2::new(195.0, 380.0), 80.0, 160.0, Vec2::ZERO);
    assert!(distance(&app) < before * 0.7, "spreading two fingers moves closer");

    let mut app = desktop();
    let before = distance(&app);
    app.scroll(Pos2::new(640.0, 400.0), 100.0);
    assert!(distance(&app) < before, "scrolling up moves closer");
}

#[test]
fn panels_take_the_pointer_from_the_view() {
    let mut app = desktop();
    let before = app.camera().expect("a frame ran").eye;
    let panel = Pos2::new(140.0, 700.0);
    app.drag(panel, panel + Vec2::new(100.0, 0.0));
    assert_eq!(app.camera().expect("a frame ran").eye, before, "a drag on a panel does not turn the view");
}

#[test]
fn an_idle_window_sleeps() {
    let mut app = desktop();
    app.click("step-shape").expect("the shape step shows");
    app.advance(1.0);
    assert!(
        app.repaint_after() > Duration::from_secs(1),
        "nothing moves, so no frame is due: {:?}",
        app.repaint_after()
    );
}
