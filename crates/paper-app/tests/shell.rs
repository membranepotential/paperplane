//! The program driven through the headless runner, without a GPU: the
//! gallery, the steps, the disabled Throw, the plane's name, the layouts,
//! the sheet, and the camera gestures.

use std::time::Duration;

use egui::epaint::MarginF32;
use egui::{Key, Pos2, Vec2};
use paper_app::core::{Core, FrameInput};
use paper_app::fold_stage::Progress;
use paper_app::frames::{Cause, Frames};
use paper_app::headless::{Headless, ScriptError};
use paper_app::pictures::Slot;
use paper_app::plane::Origin;
use paper_app::state::{App, Stage, Step};
use paper_app::throw_stage::ToldPhase;
use paper_app::throw_stage::flight::{Builds, builds};
use paper_app::ui::layout::{Form, Panels, Pull};
use paper_app::ui::room::FOR_A_FINGER;
use paper_fold::Preset;

mod common;
use common::broken_dart;

const DESKTOP: [f32; 2] = [1280.0, 800.0];
const PHONE: [f32; 2] = [390.0, 844.0];
const DART: Origin = Origin::Preset(Preset::ClassicDart);

fn desktop() -> Headless {
    Headless::new(DESKTOP[0], DESKTOP[1])
}

fn phone(scale: f32) -> Headless {
    Headless::new(PHONE[0], PHONE[1]).scale(scale).touch(true)
}

/// Opens the gallery through the menu in the top bar.
fn open_gallery(app: &mut Headless) {
    app.click("app-menu").expect("the top bar has the menu");
    app.click("menu-gallery").expect("the menu offers the gallery");
}

fn in_gallery(app: &Headless) -> bool {
    matches!(app.core().app().stage(), Stage::Gallery)
}

#[test]
fn the_program_starts_in_the_gallery_and_a_plane_opens_in_the_fold_step() {
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    assert!(in_gallery(&app));
    assert_eq!(app.step(), None);
    assert!(!app.is_visible("view"), "the gallery covers the 3D view");
    app.click("app-menu").expect("the gallery has the menu");
    assert!(app.is_visible("menu-about"));
    assert!(!app.is_visible("menu-gallery"), "the gallery needs no way to itself");
    app.click("app-menu").expect("a second click closes the menu");
    assert!(!app.is_visible("menu-about"));
    for origin in Origin::all() {
        let name = origin.id();
        assert!(app.is_visible(&format!("plane-{name}")), "{name} is listed");
        assert!(app.shows_text(paper_app::ui::text::origin_name(origin)), "{name} shows its name");
    }
    app.click("plane-blank_sheet").expect("the gallery lists the blank sheet");
    assert_eq!(app.step(), None, "a card opens the plane's page in the gallery");
    app.click("gallery-fold").expect("the plane's page offers to fold it");
    assert_eq!(app.step(), Some(Step::Fold));
    assert_eq!(app.core().app().plane.source().unchanged_origin(), Some(Origin::BlankSheet));
    assert!(app.is_visible("view"));
}

#[test]
fn the_menu_opens_the_gallery_and_the_step_control_leaves_it() {
    let mut app = desktop();
    app.click("step-shape").expect("the step control shows");
    open_gallery(&mut app);
    assert!(in_gallery(&app));
    assert_eq!(app.core().app().plane.source().unchanged_origin(), Some(DART), "the plane stays until one is chosen");
    app.click("step-throw").expect("the gallery keeps the step control");
    assert_eq!(app.step(), Some(Step::Throw), "back to the plane that was open");

    open_gallery(&mut app);
    app.click("plane-classic_dart").expect("the gallery lists the dart");
    app.click("gallery-fold").expect("the dart's page offers to fold it");
    assert_eq!(app.step(), Some(Step::Fold), "a chosen plane opens in the Fold step");
}

#[test]
fn the_gallery_works_on_a_phone() {
    let mut app = Headless::start(PHONE[0], PHONE[1]).scale(3.0).touch(true);
    assert!(app.is_visible("plane-classic_dart"));
    app.tap("plane-classic_dart").expect("the gallery lists the dart");
    app.tap("gallery-fold").expect("the dart's page offers to fold it");
    assert_eq!(app.step(), Some(Step::Fold));
    app.tap("app-menu").expect("the phone's top bar has the menu");
    app.tap("menu-gallery").expect("the menu offers the gallery");
    assert!(in_gallery(&app));
}

/// The core hands the shell one picture job per frame. A shell that renders
/// every job, as the window does, is asked for each card's picture once:
/// a picture that is current is not asked for again in later frames, and
/// once all are there the window sleeps.
#[test]
fn the_gallery_asks_for_each_picture_once_and_then_sleeps() {
    let mut core = Core::new(App::start());
    let planes = Origin::all().count();
    let mut jobs = Vec::new();
    let mut last = Duration::ZERO;
    for frame in 0..3 * planes {
        let raw = egui::RawInput { time: Some(frame as f64 / 60.0), ..Default::default() };
        let input = FrameInput { raw, size: [1280, 800], scale: 1.0, dt: 1.0 / 60.0, touch: false };
        let mut output = core.frame(input);
        output.ui.textures_delta.clear();
        if let Some(job) = output.pictures.job {
            jobs.push(job.slot);
            core.picture_ready(job, Ok(egui::TextureId::User(jobs.len() as u64)));
        }
        last = output.repaint_after;
    }
    assert_eq!(jobs.len(), planes, "one job per plane, not one per frame: {jobs:?}");
    assert!(jobs.iter().all(|slot| matches!(slot, Slot::Card(_))), "{jobs:?}");
    assert_eq!(core.pending_pictures(), 0);
    assert!(last > Duration::from_secs(1), "with every picture there the window sleeps: {last:?}");
}

/// Without a shell that renders, the pictures wait, and their waiting does
/// not keep the window awake.
#[test]
fn pictures_that_nobody_renders_do_not_keep_the_window_awake() {
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    assert_eq!(app.pending_pictures(), Origin::all().count(), "one picture per plane");
    app.advance(1.0);
    assert!(app.repaint_after() > Duration::from_secs(1), "{:?}", app.repaint_after());
}

#[test]
fn the_three_steps_are_clickable_and_going_back_keeps_the_plane() {
    let mut app = desktop();
    assert_eq!(app.step(), Some(Step::Fold));
    let program = app.core().app().plane.program().clone();
    for step in [Step::Shape, Step::Throw, Step::Fold, Step::Throw] {
        app.click(step.test_id().as_str()).expect("the step control shows every step");
        assert_eq!(app.step(), Some(step));
    }
    assert_eq!(app.core().app().plane.program(), &program, "moving between steps changes no fold");
}

#[test]
fn choosing_the_open_step_keeps_the_view_as_the_player_turned_it() {
    let mut app = desktop();
    // A corner of the view, away from the paper and the free tool rows.
    let corner = app.core().layout().expect("a frame ran").view.left_bottom() + egui::vec2(24.0, -24.0);
    app.drag(corner, corner + egui::vec2(100.0, -30.0));
    let turned = app.camera().expect("a frame ran");
    app.click("step-fold").expect("the open step is shown too");
    assert_eq!(app.camera().expect("a frame ran"), turned, "nothing happens");
    app.click("step-shape").expect("the step control shows");
    app.click("step-fold").expect("back");
    assert_ne!(app.camera().expect("a frame ran"), turned, "a step that is entered starts with its own view");
}

#[test]
fn a_plane_that_does_not_fold_cannot_be_thrown() {
    let mut app = Headless::with_core(broken_dart(), DESKTOP[0], DESKTOP[1]);
    let throw = app.control("step-throw").expect("the throw step shows");
    assert!(!throw.enabled);
    let refused = app.click("step-throw");
    assert!(matches!(refused, Err(ScriptError::Disabled(_))), "{refused:?}");
    assert_eq!(app.step(), Some(Step::Fold));
    app.click("step-shape").expect("shape stays open");
    assert_eq!(app.step(), Some(Step::Shape));
}

/// The top bar once kept saying "Classic dart" for a plane that had other
/// folds by then.
#[test]
fn the_name_of_a_changed_plane_says_so() {
    let mut app = desktop();
    assert!(app.shows_text("Classic dart"));
    let mut program = app.core().app().plane.program().clone();
    program.steps.pop();
    app.core_mut().app_mut().plane.set_program(program);
    app.advance(0.1);
    assert!(app.shows_text("Classic dart, changed"), "{:?}", app.texts());
    open_gallery(&mut app);
    let marked = app.core().app().plane.source().unchanged_origin();
    assert_eq!(marked, None, "the gallery marks no entry as the open plane");
    let dart = DART.program();
    app.core_mut().app_mut().plane.set_program(dart);
    assert_eq!(app.core().app().plane.source().unchanged_origin(), Some(DART), "folded back, it is the dart again");
}

/// The hint line once kept the error of a file after the player had folded
/// the blank sheet that stood in for it.
#[test]
fn the_error_of_an_unreadable_file_goes_when_the_player_folds() {
    let plane = paper_app::plane::Plane::from_file("mine.ron".to_owned(), "not a program");
    let core = paper_app::core::Core::new(paper_app::state::App::with_plane(plane));
    let mut app = Headless::with_core(core, DESKTOP[0], DESKTOP[1]);
    let error =
        |app: &Headless| app.texts().iter().any(|shown| shown.text.starts_with("mine.ron is not a fold program"));
    assert!(error(&app), "the hint line names the problem: {:?}", app.texts());
    assert!(app.shows_text("mine.ron"), "the top bar names the file");
    app.core_mut().app_mut().plane.set_program(DART.program());
    app.advance(0.1);
    assert!(!error(&app), "the plane is no longer that file");
    assert!(app.shows_text("mine.ron, changed"));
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
    // The corners are a mirrored pair, one row: one press shows both.
    assert_eq!(progress(&app), Progress::After(3));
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

    open_gallery(&mut app);
    app.click("plane-classic_dart").expect("the gallery lists the dart");
    app.click("gallery-fold").expect("the dart's page offers to fold it");
    assert_eq!(progress(&app), Progress::After(0), "\"Fold it step by step\" begins at the bare sheet");
    assert!(app.control("fold-step-0").is_some_and(|step| step.enabled), "with every step still listed");

    // "Throw it" opens the finished plane; back in the Fold step it is still finished.
    open_gallery(&mut app);
    app.click("plane-classic_dart").expect("the gallery lists the dart");
    app.click("gallery-throw").expect("the dart's page offers to throw it");
    assert_eq!(app.step(), Some(Step::Throw));
    app.click("step-fold").expect("back to the Fold step");
    assert_eq!(progress(&app), Progress::Finished, "a thrown plane is the finished one");
}

#[test]
fn undo_and_redo_have_their_place_in_the_top_bar() {
    for mut app in [desktop(), phone(2.0)] {
        let layout = *app.core().layout().expect("a frame ran");
        for name in ["undo", "redo"] {
            let button = app.control(name).unwrap_or_else(|| panic!("{name} shows")).rect;
            assert!(layout.top_bar.contains_rect(button), "{name} at {button:?}");
        }
        app.click("step-throw").expect("the dart can be thrown");
        assert!(!app.is_visible("undo"), "the throw screen has no buttons there");
        let wide_steps = app.control("step-fold").expect("shown").rect.width();
        app.click("step-fold").expect("back");
        if layout.form == Form::Narrow {
            assert!(app.control("step-fold").expect("shown").rect.width() < wide_steps, "the steps make room");
        }
    }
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

/// A sleeping window draws one frame for a whole tap when the finger is
/// quick or the device slow: finger down and up arrive together.
#[test]
fn a_tap_within_one_frame_counts() {
    let mut app = phone(3.0);
    app.tap_lasting("step-shape", 0.0).expect("the step control shows Shape");
    assert_eq!(app.step(), Some(Step::Shape));
    app.tap_lasting("sheet-grip", 0.0).expect("the closed sheet shows its grip");
    app.advance(0.5);
    assert!(app.core().sheet_open());

    let mut app = Headless::start(PHONE[0], PHONE[1]).scale(3.0).touch(true);
    app.tap_lasting("plane-classic_dart", 0.0).expect("the gallery shows the dart");
    app.tap_lasting("gallery-fold", 0.0).expect("the dart's page offers to fold it");
    assert_eq!(app.step(), Some(Step::Fold));
}

/// Egui by itself drops a press that lasts longer than 0.8 seconds. The
/// program has nothing a long press could mean, and a slow finger or a
/// slow device must not lose a tap.
#[test]
fn a_slow_tap_counts() {
    let mut app = phone(3.0);
    app.tap_lasting("step-shape", 2.0).expect("the step control shows Shape");
    assert_eq!(app.step(), Some(Step::Shape));
}

/// A small phone held sideways once got a strip of 20 points of view above
/// the open sheet; the smallest screen on its side (D111) does not.
#[test]
fn a_phone_on_its_side_opens_the_sheet_beside_a_usable_view() {
    let mut app = Headless::new(FOR_A_FINGER.lowest().x, FOR_A_FINGER.lowest().y).scale(2.0).touch(true);
    let layout = |app: &Headless| *app.core().layout().expect("a frame ran");
    let closed = layout(&app);
    assert_eq!(closed.form, Form::Narrow);
    app.tap("tab-steps").expect("the closed sheet shows its tabs");
    app.advance(0.5);
    assert!(app.core().sheet_open());
    let open = layout(&app);
    assert_eq!(open.view, closed.view, "the picture does not move");
    assert!(open.view.width() > 330.0 && open.view.height() > 200.0, "{:?}", open.view);
    let Panels::Sheet(sheet) = open.panels else { panic!("narrow layouts have a sheet") };
    assert_eq!(sheet.pull, Pull::Down);
    assert!(sheet.rect.left() >= open.view.right());
    assert!(app.is_visible("fold-step-1"), "the steps tab lists the steps");
    let view = app.control("view").expect("the view stays free").rect;
    assert_eq!(view, open.view);

    // It hangs from the top bar, so pulling up closes it and down opens it.
    let grip = app.control("sheet-grip").expect("the grip is below the sheet").rect.center();
    app.touch_drag(grip, grip - Vec2::new(0.0, 120.0));
    app.advance(0.5);
    assert!(!app.core().sheet_open());
    let grip = app.control("sheet-grip").expect("the grip follows the sheet").rect.center();
    app.touch_drag(grip, grip + Vec2::new(0.0, 120.0));
    app.advance(0.5);
    assert!(app.core().sheet_open());
}

#[test]
fn a_tap_on_another_tab_switches_tabs_and_opens_the_sheet() {
    let mut app = phone(2.0);
    app.tap("tab-pattern").expect("the sheet shows its tabs while closed");
    app.advance(0.5);
    assert!(app.core().sheet_open());
    assert!(!app.is_visible("fold-step-1"), "the pattern tab shows the drawing, not the list");
}

#[test]
fn controls_stay_out_of_the_notch_and_the_home_bar() {
    let insets = MarginF32 { left: 0.0, right: 0.0, top: 47.0, bottom: 34.0 };
    let mut app = phone(3.0).safe_area(insets);
    app.tap("sheet-grip").expect("the grip shows");
    app.advance(0.5);
    let safe = egui::Rect::from_min_max(Pos2::new(0.0, 47.0), Pos2::new(PHONE[0], PHONE[1] - 34.0));
    let controls: Vec<_> =
        app.core().controls().iter().map(|(id, control)| (id.as_str().to_owned(), control.rect)).collect();
    assert!(controls.len() > 10);
    for (name, rect) in controls {
        assert!(safe.contains_rect(rect), "{name} at {rect:?} leaves the safe area {safe:?}");
    }
    // The tool row stands on the home bar's inset, not a second inset above it.
    let tools = app.core().layout().expect("a frame ran").tool_row;
    assert!(tools.bottom() > PHONE[1] - 34.0 - 12.0 && tools.bottom() <= PHONE[1] - 34.0, "{tools:?}");
}

/// A drag in points turns the camera by the same angle whatever the pixel
/// ratio: the camera's controls count points. That the window's pixels
/// become points at all is tested in the core (`core::tests`) and, for the
/// pointer, in the browser (`web-tests`, "a drag turns the camera alike at
/// one and two device pixels per CSS pixel").
#[test]
fn the_camera_turns_by_points_at_every_pixel_ratio() {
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

/// A system gesture takes a touch away without a release. The button once
/// stayed down, and the next pointer move turned the camera.
#[test]
fn a_cancelled_touch_lets_go_of_the_camera() {
    let mut app = phone(2.0);
    app.touch_cancelled(Pos2::new(120.0, 300.0), Pos2::new(180.0, 320.0));
    let pointer_down = app.core().egui_ctx().input(|input| input.pointer.any_down());
    assert!(!pointer_down, "the press ended with the touch");
    let after_cancel = app.camera().expect("a frame ran");
    app.mouse_move(Pos2::new(240.0, 360.0));
    app.mouse_move(Pos2::new(300.0, 380.0));
    assert_eq!(app.camera().expect("a frame ran"), after_cancel, "a move without a press turns nothing");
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

/// On a phone the first tab of the fold screen holds the steps in the Fold
/// step and the sliders that shape the plane in the Shape step. It was
/// called "Steps" in both.
#[test]
fn the_first_tab_of_the_sheet_is_named_after_what_it_holds_in_each_step() {
    let mut app = phone(2.0);
    let label = |app: &Headless| {
        let tab = app.control("tab-steps").expect("the sheet has its tabs").rect;
        let inside: Vec<String> =
            app.texts().iter().filter(|text| tab.contains(text.pos)).map(|text| text.text.clone()).collect();
        inside.join(" ")
    };
    assert_eq!(label(&app), "Steps");
    app.tap("step-shape").expect("the Shape step opens");
    assert_eq!(label(&app), "Shape");
    app.tap("step-fold").expect("and back");
    assert_eq!(label(&app), "Steps");
}

/// Entering the Throw step takes some tenths of a second, in which the
/// program draws nothing. The frame before says so, and it is the frame
/// the player looks at meanwhile.
#[test]
fn the_frame_before_the_throw_step_opens_says_one_moment() {
    const ONE_MOMENT: &str = "One moment: getting the plane ready to fly.";
    let mut app = desktop();
    let throw = app.control("step-throw").expect("the step control").rect.center();
    app.press(throw);
    assert!(!app.shows_text(ONE_MOMENT));
    // The frame of the click: still the Fold step, with the message.
    app.release(throw);
    assert_eq!(app.step(), Some(Step::Fold), "the step opens in the next frame");
    assert!(app.shows_text(ONE_MOMENT), "{:?}", app.texts());
    assert!(app.repaint_after().is_zero(), "and the next frame comes at once");
    app.advance(0.0);
    assert_eq!(app.step(), Some(Step::Throw));
    assert!(!app.shows_text(ONE_MOMENT), "the message goes with the wait");

    // Fold and Shape open at once, without a message.
    let shape = app.control("step-shape").expect("the step control").rect.center();
    app.press(shape);
    app.release(shape);
    assert!(!app.shows_text(ONE_MOMENT));
    app.advance(0.0);
    assert_eq!(app.step(), Some(Step::Shape));

    // "Throw it" in the gallery says it too, over the plane's page.
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.click("plane-classic_dart").expect("the dart has a card");
    let throw_it = app.control("gallery-throw").expect("the page offers Throw").rect.center();
    app.press(throw_it);
    app.release(throw_it);
    assert!(app.shows_text(ONE_MOMENT));
    assert!(app.shows_text("Throw it"), "over the page the player clicked on");
    app.advance(0.0);
    assert_eq!(app.step(), Some(Step::Throw));
}

/// How long the slow starts take: the first frames of the gallery, which
/// fold and shape every plane, and entering the Throw step, which needs the
/// plane worked out for flight. It prints the times and asserts nothing
/// about them. Run it with
///
/// ```text
/// cargo test -p paper-app --release --test shell -- --ignored start_times --nocapture
/// ```
#[test]
#[ignore = "prints times for a person to read; run it with --release"]
fn start_times() {
    let milliseconds = |work: &mut dyn FnMut()| {
        let start = std::time::Instant::now();
        work();
        start.elapsed().as_secs_f64() * 1000.0
    };
    for _ in 0..3 {
        // `Headless::start` runs the gallery's first two frames.
        let mut app = None;
        let gallery = milliseconds(&mut || app = Some(Headless::start(DESKTOP[0], DESKTOP[1])));
        let mut app = app.expect("started");
        let idle = milliseconds(&mut || app.advance(0.0));
        println!("gallery, first two frames: {gallery:.1} ms; a later frame: {idle:.2} ms");
    }
    for origin in Origin::all() {
        // A player who asks for Throw at once: the frame of the click says
        // "One moment", the next enters the step with the flight model, and
        // the one after works out the stiffness.
        let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
        app.core_mut().app_mut().open_plane(origin);
        app.advance(0.1);
        if app.core().app().plane.flight_ready().is_err() {
            println!("{}: does not fly", origin.id());
            continue;
        }
        let enter = milliseconds(&mut || app.core_mut().app_mut().go_to(Step::Throw).expect("it flies"));
        let first = milliseconds(&mut || app.advance(0.0));
        let second = milliseconds(&mut || app.advance(0.0));
        let later = milliseconds(&mut || app.advance(0.0));

        // A player who looked at the plane's page first: the work is done
        // in two frames of their rest, and the click opens the step.
        let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
        app.click(&format!("plane-{}", origin.id())).expect("the plane has a card");
        let mut resting: Vec<f64> = (0..60).map(|_| milliseconds(&mut || app.advance(0.0))).collect();
        resting.sort_by(|a, b| b.total_cmp(a));
        let throw_it = app.control("gallery-throw").expect("the page offers Throw").rect.center();
        app.press(throw_it);
        let click = milliseconds(&mut || app.release(throw_it));
        assert_eq!(app.step(), Some(Step::Throw));
        let after = milliseconds(&mut || app.advance(0.0));
        println!(
            "{}: asked at once: entering {enter:.1} ms, first frame {first:.1} ms, second frame {second:.1} ms, \
             a later frame {later:.2} ms; after a rest on its page: the two longest frames of the rest {:.1} and \
             {:.1} ms, the frame of the click {click:.1} ms, the frame after {after:.1} ms",
            origin.id(),
            resting[0],
            resting[1]
        );
    }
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

/// The camera turns with the first point of a drag on the view: egui waits
/// 6 points before it calls a press a drag, which swallowed the start of
/// every turn. Buttons keep that threshold, so a shaky click still clicks.
#[test]
fn a_drag_on_the_view_turns_the_camera_at_once_and_buttons_keep_their_click() {
    let mut app = desktop();
    let view = app.control("view").expect("the view shows").rect.center();
    let before = app.camera().expect("a frame ran").eye;
    app.drag(view, view + Vec2::new(4.0, 0.0));
    let after_short = app.camera().expect("a frame ran").eye;
    assert!(before.distance(after_short) > 1e-3, "a drag of 4 points turns the camera");
    app.drag(view, view + Vec2::new(4.0, 0.0));
    let after_second = app.camera().expect("a frame ran").eye;
    let (first, second) = (before.distance(after_short), after_short.distance(after_second));
    assert!((first - second).abs() < 0.1 * first, "each drag turns by its whole path: {first} and {second}");

    let shape = app.control("step-shape").expect("the step control shows").rect.center();
    app.drag(shape, shape + Vec2::new(3.0, 0.0));
    assert_eq!(app.step(), Some(Step::Shape), "a press that moves 3 points on a button is a click");
}

/// The Fold step takes place at the workbench, with the packet on the
/// cutting mat and the camera on it; Shape and Throw in the hall.
#[test]
fn the_fold_step_is_at_the_workbench_and_the_others_in_the_hall() {
    use paper_render::Setting;
    let mut app = desktop();
    let scene = app.scene().expect("a frame ran");
    assert_eq!(scene.setting, Setting::Workbench);
    let mat = Setting::Workbench.work_surface().expect("the bench has a mat");
    let paper = scene.paper.as_ref().expect("the packet shows").pose.translation;
    assert!((paper - mat).length() < 0.01, "the packet lies on the mat: {paper} and {mat}");
    let target = app.camera().expect("a frame ran").target;
    assert!(target.distance(mat) < 0.2, "the camera looks at the mat: {target}");
    for step in ["step-shape", "step-throw"] {
        app.click(step).expect("the step control shows");
        assert_eq!(app.scene().expect("a frame ran").setting, Setting::Hall, "{step}");
    }
    app.click("step-fold").expect("the step control shows");
    assert_eq!(app.scene().expect("a frame ran").setting, Setting::Workbench);
}

mod graphics {
    use paper_app::graphics::{Api, Graphics};
    use paper_app::ui::text;

    use super::*;

    fn software() -> Graphics {
        Graphics { api: Api::WebGl2, adapter: "SwiftShader Device (Subzero)".to_owned(), software: true }
    }

    fn hardware() -> Graphics {
        Graphics { api: Api::WebGpu, adapter: "NVIDIA GeForce GTX 1650".to_owned(), software: false }
    }

    fn shows(app: &Headless, part: &str) -> bool {
        app.texts().iter().any(|shown| shown.text.contains(part))
    }

    #[test]
    fn a_software_renderer_brings_a_warning_the_player_can_dismiss() {
        for mut app in [desktop(), phone(3.0), Headless::start(DESKTOP[0], DESKTOP[1])] {
            assert!(!app.is_visible("software-warning"), "no warning before the GPU is known");
            app.core_mut().set_graphics(software());
            app.advance(0.1);
            assert!(app.is_visible("software-warning"));
            assert!(shows(&app, "without the graphics card"), "{:?}", app.texts());
            if app.core().layout().expect("a frame ran").form == Form::Narrow {
                app.tap("software-warning-dismiss").expect("the warning can be dismissed");
            } else {
                app.click("software-warning-dismiss").expect("the warning can be dismissed");
            }
            assert!(!app.is_visible("software-warning"));
        }
        let mut app = desktop();
        app.core_mut().set_graphics(hardware());
        app.advance(0.1);
        assert!(!app.is_visible("software-warning"), "a graphics card brings no warning");
    }

    /// The warning once floated over whatever the screen showed below the
    /// top bar: the first cards of the gallery, a card in the view.
    #[test]
    fn the_warning_lies_on_nothing_a_screen_shows() {
        for (size, touch) in [
            ([1280.0, 800.0], false),
            ([844.0, 390.0], true),
            ([390.0, 844.0], true),
            ([FOR_A_FINGER.narrowest().x, FOR_A_FINGER.narrowest().y], true),
        ] {
            let mut app = Headless::start(size[0], size[1]).touch(touch);
            app.core_mut().set_graphics(software());
            app.advance(0.1);
            let warning = app.control("software-warning").expect("the warning shows").rect;
            let dismiss = app.control("software-warning-dismiss").expect("with its button").rect;
            assert!(warning.contains_rect(dismiss), "{size:?}: the button is on the warning");
            assert!(dismiss.height() >= if touch { 44.0 } else { 24.0 }, "{size:?}: {dismiss:?}");
            let text = app.texts().iter().find(|shown| shown.text.contains("graphics card")).expect("the text").pos;
            assert!(warning.contains(text) && text.x < dismiss.left(), "{size:?}: the text stands beside the button");

            // In the gallery: every card that shows lies below the warning.
            let cards: Vec<_> = app
                .core()
                .controls()
                .iter()
                .filter(|(id, _)| id.as_str().starts_with("plane-"))
                .map(|(id, control)| (id.as_str().to_owned(), control.rect))
                .collect();
            assert!(!cards.is_empty(), "{size:?}: cards show");
            for (name, card) in cards {
                assert!(!card.intersects(warning.shrink(0.5)), "{size:?}: {name} meets the warning");
            }

            // In a step: the view, the panels and the sheet begin below it.
            app.core_mut().app_mut().open_plane(DART);
            app.advance(0.1);
            assert!(app.step().is_some(), "a step is open");
            let layout = *app.core().layout().expect("a frame ran");
            let warning = app.control("software-warning").expect("the warning stays").rect;
            assert_eq!(warning, layout.notice_bar);
            let surfaces = app.core().controls().surfaces().to_vec();
            let below: Vec<_> = surfaces.into_iter().filter(|surface| *surface != warning).collect();
            assert!(below.len() >= 2, "{size:?}: panels and bars show");
            for surface in below {
                let top_bar = surface.bottom() <= warning.top() + 0.5;
                assert!(top_bar || surface.top() >= warning.bottom() - 0.5, "{size:?}: {surface:?} meets the warning");
            }
            for name in ["view", "sheet-grip"] {
                if let Some(control) = app.control(name) {
                    assert!(!control.rect.intersects(warning.shrink(0.5)), "{size:?}: {name} meets the warning");
                }
            }
        }
    }

    /// The grip of the sheet was 16 points high for a finger.
    #[test]
    fn a_finger_pulls_the_sheet_by_a_grip_of_44_points() {
        let (upright, beside) = (FOR_A_FINGER.narrowest(), FOR_A_FINGER.lowest());
        for size in [[390.0, 844.0], [upright.x, upright.y], [beside.x, beside.y]] {
            let mut app = Headless::new(size[0], size[1]).touch(true);
            let grip = app.control("sheet-grip").expect("a narrow layout has the sheet").rect;
            assert!(grip.height() >= 44.0 && grip.width() >= 44.0, "{size:?}: {grip:?}");
            for name in ["tab-steps", "tab-pattern"] {
                let tab = app.control(name).expect("the tabs show").rect;
                assert!(!tab.intersects(grip.shrink(0.5)), "{size:?}: the grip takes nothing from {name}");
            }
            // A finger at the far edge of the grip, outside the strip, opens the sheet.
            let layout = *app.core().layout().expect("a frame ran");
            let Panels::Sheet(sheet) = layout.panels else { panic!("narrow") };
            let outside = match sheet.pull {
                Pull::Up => egui::pos2(grip.center().x, grip.top() + 4.0),
                Pull::Down => egui::pos2(grip.center().x, grip.bottom() - 4.0),
            };
            assert!(!sheet.grip.contains(outside));
            app.finger_down(0, outside);
            app.finger_up(0, outside);
            app.advance(1.0);
            assert!(app.is_visible("sheet-body"), "{size:?}: the tap opened the sheet");
        }
    }

    #[test]
    fn the_about_panel_names_the_program_the_adapter_and_the_font() {
        let mut app = desktop();
        app.core_mut().set_graphics(hardware());
        app.click("app-menu").expect("the top bar has the menu");
        app.click("menu-about").expect("the menu offers About");
        assert!(!app.is_visible("menu-about"), "the menu closes");
        assert!(shows(&app, &text::name_and_version()));
        assert!(shows(&app, "Draws with WebGPU on NVIDIA GeForce GTX 1650."), "{:?}", app.texts());
        assert!(shows(&app, "Copyright 2012 The B612 Project Authors"), "the licence's own notice");
        assert!(shows(&app, "SIL Open Font License 1.1"));
        // The panel measures its scrolling text in its first frames.
        app.advance(0.1);
        app.click("about-close").expect("the panel closes");
        assert!(!app.is_visible("about-close"));
        assert_eq!(app.step(), Some(Step::Fold), "About changes nothing else");
    }
}

/// Phones held sideways, wide and short: the smallest screen on its side
/// (D111) among them.
const SIDEWAYS: [[f32; 2]; 3] = [[844.0, 390.0], [874.0, 402.0], [FOR_A_FINGER.lowest().x, FOR_A_FINGER.lowest().y]];

/// What scrolls in a state of the program, besides the body of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scrolls {
    Nothing,
    /// The page of the gallery, up and down.
    Page,
    /// The tool row, sideways: it has more tools than the window is wide.
    ToolRow,
}

/// What is wrong with the controls of the last frame for a finger: a
/// control that the window or a bar cuts, one smaller than 44 points, a
/// text cut short. Where something scrolls, its edge may cut a control:
/// the body of the sheet above and below, and what `scrolls` names.
fn faults(app: &Headless, scrolls: Scrolls) -> Vec<String> {
    let layout = app.core().layout().expect("a frame ran");
    let body = match layout.panels {
        Panels::Sheet(sheet) => sheet.body,
        Panels::Sides { .. } => None,
    };
    let mut faults = Vec::new();
    for (id, control) in app.core().controls().iter() {
        let (rect, whole) = (control.rect, control.whole);
        let in_body = body.is_some_and(|body| body.expand(1.0).contains_rect(rect));
        let in_tool_row = layout.tool_row.expand(1.0).contains_rect(rect);
        if !layout.screen.contains_rect(rect) {
            faults.push(format!("{id} reaches out of the window: {rect:?}"));
        }
        if !control.pressed {
            continue;
        }
        if whole.width() < 43.9 || whole.height() < 43.9 {
            faults.push(format!("{id} is {} by {} points", whole.width(), whole.height()));
        }
        // Half a point is the rounding of a layout to whole pixels.
        let cut_sideways = rect.left() > whole.left() + 0.5 || rect.right() < whole.right() - 0.5;
        let cut_upright = rect.top() > whole.top() + 0.5 || rect.bottom() < whole.bottom() - 0.5;
        let may_be_cut_sideways = in_tool_row && scrolls == Scrolls::ToolRow;
        let may_be_cut_upright = in_body || scrolls == Scrolls::Page;
        if (cut_sideways && !may_be_cut_sideways) || (cut_upright && !may_be_cut_upright) {
            faults.push(format!("{id} is cut: {rect:?} of {whole:?}"));
        }
    }
    let cut = app.texts().iter().filter(|shown| shown.text.ends_with('…'));
    faults.extend(cut.map(|shown| format!("the text {:?} is cut", shown.text)));
    faults
}

/// Checks the state on screen, then each tab of the sheet, and closes the
/// sheet again.
fn check_with_the_sheet(app: &mut Headless, state: &str, scrolls: Scrolls, found: &mut Vec<String>) {
    let mut note = |app: &Headless, state: &str| {
        let [width, height] = app.pixel_size().map(|pixels| pixels as f32 / app.pixels_per_point());
        found.extend(faults(app, scrolls).into_iter().map(|fault| format!("{width}×{height}, {state}: {fault}")));
    };
    note(app, state);
    app.core_mut().set_sheet_open(false);
    app.advance(0.5);
    let tabs: Vec<String> = app.core().controls().iter().map(|(id, _)| id.as_str().to_owned()).collect();
    for tab in tabs.iter().filter(|name| name.starts_with("tab-")) {
        app.tap(tab).expect("the tab was just seen");
        app.advance(0.5);
        assert!(app.core().sheet_open(), "{state}: a tap on {tab} opens the sheet");
        note(app, &format!("{state}, {tab} open"));
    }
    app.core_mut().set_sheet_open(false);
    app.advance(0.5);
}

/// Lets time pass until the control called `name` shows.
fn wait_for(app: &mut Headless, name: &str) {
    for _ in 0..(90.0 * 60.0) as usize {
        if app.is_visible(name) {
            return;
        }
        app.advance(0.0);
    }
    let told = match app.core().app().stage() {
        Stage::Throw(stage) => stage.told(),
        _ => None,
    };
    panic!("{name} did not show within 90 s: {told:?}");
}

/// A phone held sideways has room for one column beside the view, and for
/// that only while the player wants it. Everything the gallery and the
/// Throw step offer there is whole and large enough for a finger, and so
/// is what the shell draws around the Fold and Shape steps.
#[test]
fn a_phone_on_its_side_shows_every_control_whole_and_large_enough_for_a_finger() {
    let mut found = Vec::new();
    for [width, height] in SIDEWAYS {
        let mut app = Headless::start(width, height).touch(true);
        check_with_the_sheet(&mut app, "the gallery", Scrolls::Page, &mut found);
        app.tap("plane-classic_dart").expect("the gallery lists the dart");
        app.advance(0.5);
        check_with_the_sheet(&mut app, "a plane's page", Scrolls::Page, &mut found);
        app.tap("gallery-throw").expect("the page offers to throw the plane");
        app.advance(0.5);
        assert_eq!(app.step(), Some(Step::Throw));
        let layout = app.core().layout().expect("a frame ran");
        assert_eq!(layout.form, Form::Narrow, "{width}×{height}: the panels are a sheet");
        assert!(layout.view.width() >= width * 0.55, "{width}×{height}: the hall has the larger part");

        check_with_the_sheet(&mut app, "aiming", Scrolls::Nothing, &mut found);
        app.tap("tab-throw").expect("the closed sheet shows its tabs");
        app.advance(0.5);
        app.tap("throw-exact").expect("the throw panel has the switch");
        check_with_the_sheet(&mut app, "the exact values", Scrolls::Nothing, &mut found);
        app.tap("throw").expect("the tool row has the button for the exact values");
        check_with_the_sheet(&mut app, "in flight", Scrolls::Nothing, &mut found);
        wait_for(&mut app, "throw-again");
        app.advance(1.0);
        check_with_the_sheet(&mut app, "landed", Scrolls::Nothing, &mut found);
        app.tap("replay").expect("the card offers the replay");
        app.advance(0.5);
        check_with_the_sheet(&mut app, "the replay", Scrolls::Nothing, &mut found);
        app.tap("replay-close").expect("the replay can be closed");
        // The tools take a press a moment after the screen became another (D92).
        app.advance(0.5);
        app.tap("throw-series").expect("the tool row offers twenty throws");
        check_with_the_sheet(&mut app, "twenty throws under way", Scrolls::Nothing, &mut found);
        wait_for(&mut app, "throw-again");
        app.advance(1.0);
        check_with_the_sheet(&mut app, "twenty throws done", Scrolls::Nothing, &mut found);
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// The same for the Fold and Shape steps as they open. Their tool row has
/// more tools than a phone is wide and scrolls sideways.
#[test]
fn a_phone_on_its_side_shows_the_fold_and_shape_steps_whole() {
    let mut found = Vec::new();
    for [width, height] in SIDEWAYS {
        let mut app = Headless::new(width, height).touch(true);
        check_with_the_sheet(&mut app, "Fold", Scrolls::ToolRow, &mut found);
        app.tap("step-shape").expect("the steps are in the top bar");
        app.advance(0.5);
        check_with_the_sheet(&mut app, "Shape", Scrolls::ToolRow, &mut found);
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// What the program has worked out for flight since `before`: flight
/// models, and stiffnesses.
fn built_since(before: Builds) -> (u32, u32) {
    let now = builds();
    (now.models - before.models, now.stiffnesses - before.stiffnesses)
}

/// A plane is worked out for flight while the player looks at it, and once:
/// "Throw it" then opens the Throw step in the frame of the click, without
/// "One moment", and neither coming back to the plane nor changing it and
/// changing it back works it out again.
#[test]
fn a_plane_the_player_looked_at_opens_the_throw_step_at_once_and_is_worked_out_once() {
    const ONE_MOMENT: &str = "One moment: getting the plane ready to fly.";
    let before = builds();
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.advance(1.0);
    assert_eq!(built_since(before), (0, 0), "the grid of all planes works none out");

    // The page of a plane: after a moment of rest the plane is ready.
    app.click("plane-classic_dart").expect("the dart has a card");
    assert_eq!(built_since(before), (0, 0), "not in the frame of the click");
    app.advance(1.0);
    assert_eq!(built_since(before), (1, 1), "the model in one frame and the stiffness in another");
    app.advance(1.0);
    assert!(app.repaint_after() > Duration::from_secs(1), "then the window sleeps: {:?}", app.repaint_after());

    let throw_it = app.control("gallery-throw").expect("the page offers Throw").rect.center();
    app.press(throw_it);
    app.release(throw_it);
    assert_eq!(app.step(), Some(Step::Throw), "the step opens in the frame of the click");
    assert!(!app.shows_text(ONE_MOMENT));
    app.advance(1.0);
    assert_eq!(built_since(before), (1, 1), "entering the step for a plane that is ready builds nothing");

    // Shape and back, with a throw between: the same plane.
    app.key(Key::Space);
    app.advance(0.5);
    for _ in 0..2 {
        app.click("step-shape").expect("the step control shows");
        app.advance(1.0);
        app.click("step-throw").expect("the step control shows");
        assert_eq!(app.step(), Some(Step::Throw), "at once");
        app.advance(0.5);
    }
    assert_eq!(built_since(before), (1, 1));

    // A changed plane is another plane. In the Shape step it is worked out
    // while the player rests, so Throw opens at once for it too.
    app.click("step-shape").expect("the step control shows");
    let another = Origin::from_id("the_basic").expect("a plane of the gallery").program();
    app.core_mut().app_mut().plane.set_program(another);
    assert!(app.core().app().plane.flight_ready().is_ok(), "the changed plane flies");
    app.advance(0.1);
    assert_eq!(built_since(before), (1, 1), "a tenth of a second is no rest");
    app.advance(1.0);
    assert_eq!(built_since(before), (2, 2));
    app.click("step-throw").expect("the step control shows");
    assert_eq!(app.step(), Some(Step::Throw));
    assert!(!app.shows_text(ONE_MOMENT));

    // Changed back, it is the dart again, which is kept.
    app.click("step-shape").expect("the step control shows");
    app.core_mut().app_mut().plane.set_program(DART.program());
    app.advance(1.0);
    app.click("step-throw").expect("the step control shows");
    app.advance(1.0);
    assert_eq!(built_since(before), (2, 2), "no plane is worked out twice");

    // Another plane from the gallery, and the dart once more.
    for (card, built) in [("plane-heavy_nosed", (3, 3)), ("plane-classic_dart", (3, 3))] {
        open_gallery(&mut app);
        app.click(card).expect("\"Choose a plane\" shows every plane, not the page it was left at");
        app.advance(1.0);
        app.click("gallery-throw").expect("the page offers Throw");
        assert_eq!(app.step(), Some(Step::Throw), "{card}");
        app.advance(1.0);
        assert_eq!(built_since(before), built, "{card}");
    }
}

/// A player who does not rest gets the plane worked out when they ask for
/// the Throw step, as before: nothing is worked out while they are busy.
#[test]
fn nothing_is_worked_out_while_the_player_is_busy() {
    let before = builds();
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.click("plane-classic_dart").expect("the dart has a card");
    // A key pressed again and again, and a button held.
    let picture = app.control("gallery-view").expect("the page has the large picture").rect.center();
    for _ in 0..40 {
        app.key(Key::ArrowRight);
    }
    assert_eq!(built_since(before), (0, 0), "pressing keys is no rest");
    app.press(picture);
    app.advance(1.0);
    assert_eq!(built_since(before), (0, 0), "nor is a held button");
    app.release(picture);
    // A pointer that only moves does not put the work off.
    for step in 0..30 {
        app.mouse_move(picture + Vec2::new(step as f32, 0.0));
    }
    assert_eq!(built_since(before), (1, 1), "the player reads the page, the pointer wanders");
}

/// Runs the program as the window does, with the window's rule after each
/// frame (`Frames::after_frame`), from a frame that `first` asked for until
/// the window would sleep for good or `most` frames were drawn. A time a
/// frame asks for is taken as passed, as the window's timer would say.
/// Returns the lines that `paperplane --frame-causes` prints.
fn window_frames(app: &mut Headless, frames: &mut Frames, first: Cause, most: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut slept = None;
    frames.ask(first);
    for _ in 0..most {
        match slept.take() {
            Some(seconds) => app.pause(seconds),
            None => app.advance(0.0),
        }
        frames.drawn(app.core().egui_ctx().repaint_causes().into_iter().map(Cause::from));
        lines.push(frames.last_line().expect("a frame was drawn"));
        // The headless runner draws every frame: none to retry.
        let then = frames.after_frame(app.repaint_after(), false, false);
        match (then.draw_now, then.wake_after) {
            (true, _) => {}
            (false, Some(after)) if after < Duration::from_secs(1) => {
                slept = Some(after.as_secs_f64());
                frames.ask(Cause::Timer);
            }
            (false, _) => break,
        }
    }
    lines
}

/// The lines of `--frame-causes` for the real program: a click draws its
/// frames, the frames an animation asks for name the place that asked, the
/// plane is worked out in frames that the timer asked for, and then the
/// window sleeps. A drawn frame is not drawn again.
#[test]
fn the_frame_causes_name_who_asked_and_the_window_sleeps_after_the_last() {
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    let mut frames = Frames::default();
    app.advance(1.0);
    let lines = window_frames(&mut app, &mut frames, Cause::Event("CursorMoved"), 50);
    assert_eq!(lines, ["1: CursorMoved"], "an idle gallery: one frame");

    // A click on a card: the page opens, and its plane is worked out for
    // flight after the rest, in frames the timer asked for.
    let card = app.control("plane-classic_dart").expect("the dart has a card").rect.center();
    app.press(card);
    app.release(card);
    let lines = window_frames(&mut app, &mut frames, Cause::Event("MouseInput"), 200);
    assert!(lines.len() < 200, "the window sleeps in the end: {lines:?}");
    assert!(lines[0].ends_with("MouseInput") || lines[0].contains("MouseInput,"), "{lines:?}");
    // The timer's frame works the model out and asks for the next, which
    // works out the stiffness, and the next starts the bending model on its
    // thread (D68: every throw needs it); then the window sleeps.
    let causes: Vec<&str> = lines.iter().map(|line| line.split_once(": ").expect("a number, then causes").1).collect();
    let timer = causes.iter().position(|cause| *cause == "timer").expect("the rest ends by the timer");
    assert_eq!(causes[timer + 1..], ["next", "next", "next"], "{lines:?}");
    let state = app.core().app();
    assert!(state.next_to_fly().is_some_and(|plane| state.throw.missing_for(plane).is_none()), "the plane is ready");

    // A flight: every frame asks for the next, and the line names the
    // place in the program that asked.
    app.click("gallery-throw").expect("the page offers Throw");
    app.key(Key::Space);
    let lines = window_frames(&mut app, &mut frames, Cause::Event("KeyboardInput"), 30);
    assert_eq!(lines.len(), 30, "the flight is not over after 30 frames");
    for line in &lines[1..] {
        assert!(line.contains("next") && line.contains("src/core/screens.rs:"), "an animation's frame: {line}");
    }
}

/// The gallery replaces the plane in work. A gallery plane as it came can be
/// had again, so that needs no question; a plane the player changed cannot,
/// so the shell asks first. Escape keeps the player's plane, Enter replaces
/// it, and neither key reaches the gallery behind the question.
#[test]
fn the_gallery_asks_before_it_replaces_a_plane_the_player_changed() {
    let mut app = desktop();
    let own = Origin::from_id("the_basic").expect("a plane of the gallery").program();
    app.core_mut().app_mut().plane.set_program(own.clone());
    open_gallery(&mut app);
    app.click("plane-heavy_nosed").expect("the plane has a card");
    app.click("gallery-throw").expect("the page offers Throw");
    let changes = app.core().app().plane.changes();
    assert!(changes.folds, "{changes:?}");
    let chosen = paper_app::ui::text::origin_name(Origin::from_id("heavy_nosed").expect("a plane of the gallery"));
    let question = paper_app::ui::text::replace_plane(&app.core().app().name(), chosen, changes);
    assert!(app.shows_text(&question), "the question names both planes and what is lost");
    assert!(app.is_visible("replace-plane-confirm") && app.is_visible("replace-plane-cancel"));
    assert!(app.is_visible("replace-plane-save"), "and offers to save the plane in work first");
    assert_eq!((app.step(), app.core().app().plane.program()), (None, &own), "nothing is replaced yet");

    app.key(Key::Escape);
    assert!(!app.is_visible("replace-plane-confirm"), "Escape answers no");
    assert_eq!(app.core().app().plane.program(), &own, "the player's plane stays");
    assert!(app.is_visible("gallery-throw"), "and the page stays open: Escape did not also leave it");

    app.click("gallery-throw").expect("the page offers Throw");
    app.key(Key::Enter);
    app.advance(0.1);
    assert_eq!(app.step(), Some(Step::Throw), "Enter answers yes");
    assert_ne!(app.core().app().plane.program(), &own);

    // The plane is now a gallery plane as it came: no question.
    open_gallery(&mut app);
    app.click("plane-the_basic").expect("the plane has a card");
    app.click("gallery-fold").expect("the page offers to fold the plane");
    assert!(!app.is_visible("replace-plane-confirm"));
    assert_eq!(app.step(), Some(Step::Fold));
}

/// Presses the control called `name` in the very next frame and lets it go
/// in the frame after, as a quick player does.
/// The first Tab on a step focuses a control the player sees, not the 3D
/// view, which shows no focus. The view's keys work without the focus.
#[test]
fn the_first_tab_skips_the_3d_view() {
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.click("plane-classic_dart").expect("the dart has a card");
    app.click("gallery-fold").expect("its page offers Fold");
    app.key(Key::Tab);
    let ctx = app.core().egui_ctx().clone();
    let focused = ctx.memory(|memory| memory.focused()).expect("Tab focuses a control");
    let rect = ctx.read_response(focused).expect("the control is drawn").rect;
    assert_ne!(rect, app.control("view").expect("the view").rect, "the first Tab focused the view");
}

fn press_next_frame(app: &mut Headless, name: &str) {
    let at = app.control(name).unwrap_or_else(|| panic!("{name} is drawn")).rect.center();
    app.press(at);
    app.release(at);
    app.advance(0.1);
}

/// Clicks `name` and returns at once: the frame of the release is the last
/// one run, so the next action falls into the first frame after it.
fn click_without_settling(app: &mut Headless, name: &str) {
    let at = app.control(name).unwrap_or_else(|| panic!("{name} is drawn")).rect.center();
    app.move_to(at);
    app.press(at);
    app.release(at);
}

/// The review's steps: the question shows, and in the frame right after the
/// click that asked it the player presses "Fold" in the top bar. Nothing
/// behind the question may take that press. And if the gallery is left
/// anyway, the question goes with it: it belongs to the gallery.
#[test]
fn nothing_behind_the_replace_question_takes_input_in_its_first_frame() {
    let mut app = desktop();
    let own = Origin::from_id("the_basic").expect("a plane of the gallery").program();
    app.core_mut().app_mut().plane.set_program(own.clone());
    open_gallery(&mut app);
    app.click("plane-heavy_nosed").expect("the plane has a card");
    click_without_settling(&mut app, "gallery-throw");
    press_next_frame(&mut app, "step-fold");
    assert_eq!(app.step(), None, "the press on Fold went to the question, not to the top bar");
    assert!(app.is_visible("replace-plane-confirm"), "the question stays");
    app.key(Key::Escape);
    assert!(!app.is_visible("replace-plane-confirm"));

    // On the page, "Fold" means the plane shown (D86): it asks again.
    app.click("step-fold").expect("the step control shows");
    assert!(app.is_visible("replace-plane-confirm"), "the tab opens the page's plane");
    app.key(Key::Escape);
    app.click("gallery-back").expect("the page has its way back");

    // From the grid Fold opens the plane in work, and takes its input.
    app.click("step-fold").expect("the step control shows");
    assert_eq!(app.step(), Some(Step::Fold));
    assert!(app.is_visible("view"));
    app.click("step-throw").expect("the plane flies");
    app.key_down(Key::Space);
    app.advance(0.3);
    app.key_up(Key::Space);
    app.advance(0.3);
    let phase = |app: &Headless| match app.core().app().stage() {
        Stage::Throw(stage) => stage.told().map(|told| told.phase),
        _ => None,
    };
    // A throw this early waits in the hand until the screen takes the
    // plane's bending model, after a second of frames (D77): two seconds
    // of frames are enough.
    for _ in 0..120 {
        if phase(&app) != Some(ToldPhase::Aiming) {
            break;
        }
        app.advance(1.0 / 60.0);
    }
    assert_ne!(phase(&app), Some(ToldPhase::Aiming), "Space throws in the Throw step");
    open_gallery(&mut app);
    assert!(!app.is_visible("replace-plane-confirm"), "no old question in the gallery");
}

/// The shell's other panels show in the frame that opens them, so from the
/// next frame on nothing behind them takes a press: the menu, and the About
/// panel opened from it.
#[test]
fn nothing_behind_the_menu_or_the_about_panel_takes_input_in_their_first_frame() {
    let mut app = desktop();
    click_without_settling(&mut app, "app-menu");
    press_next_frame(&mut app, "step-shape");
    assert_eq!(app.step(), Some(Step::Fold), "the press beside the menu only closes it");
    assert!(!app.is_visible("menu-about"));

    app.click("app-menu").expect("the top bar has the menu");
    click_without_settling(&mut app, "menu-about");
    press_next_frame(&mut app, "step-shape");
    assert_eq!(app.step(), Some(Step::Fold), "the About panel takes the press, and a click beside it closes it");
}

/// Request 90, the owner's case (session of 11:50:32): a blank sheet in
/// work, the Classic dart's page open, "Throw" in the top bar. The Throw
/// step opened with the blank sheet. On a page the step tabs mean the
/// plane shown (D86), and are off where it cannot go.
#[test]
fn a_step_tab_on_a_planes_page_opens_the_plane_shown() {
    let mut app = Headless::with_core(Core::new(App::new(Origin::BlankSheet)), DESKTOP[0], DESKTOP[1]);
    open_gallery(&mut app);
    app.click("plane-classic_dart").expect("the dart has a card");
    app.click("step-throw").expect("the tab shows");
    assert_eq!(app.step(), Some(Step::Throw));
    assert_eq!(app.core().app().plane.program(), &Preset::ClassicDart.program(), "the throw screen holds the dart");

    // The tab's state follows the plane shown too: with a plane in work
    // that does not fold, Throw is off in the grid and on for the dart.
    let mut app = Headless::with_core(broken_dart(), DESKTOP[0], DESKTOP[1]);
    open_gallery(&mut app);
    assert!(!app.control("step-throw").expect("the tabs show").enabled, "the plane in work cannot be thrown");
    app.click("plane-classic_dart").expect("the dart has a card");
    assert!(app.control("step-throw").expect("the tabs show").enabled, "the dart on the page can");
}

/// The About panel shows at its final size and place in its
/// first frame; it does not grow under the pointer while it settles.
#[test]
fn the_about_panel_has_its_final_size_in_its_first_frame() {
    let mut app = desktop();
    app.click("app-menu").expect("the top bar has the menu");
    click_without_settling(&mut app, "menu-about");
    let mut rects = Vec::new();
    for _ in 0..8 {
        app.advance(0.0);
        if let Some(close) = app.control("about-close") {
            rects.push(close.rect);
        }
    }
    let last = *rects.last().expect("the panel shows");
    assert!(rects.len() >= 7, "the panel shows from its second frame on: {rects:?}");
    assert!(rects.iter().all(|rect| *rect == last), "the panel moved while it settled: {rects:?}");
}

/// Draws the program at window sizes from 1 by 1 point up to 100 by 60, two
/// frames each, then returns to the desktop size.
fn through_tiny_sizes(app: &mut Headless, what: &str) {
    for width in [1.0, 2.0, 7.0, 20.0, 44.0, 71.0, 100.0] {
        for height in [1.0, 3.0, 12.0, 33.0, 60.0] {
            eprintln!("{what} at {width} by {height}");
            app.resize(width, height);
        }
    }
    app.resize(DESKTOP[0], DESKTOP[1]);
    // A floating panel takes a few frames to measure itself again.
    app.advance(0.2);
}

/// A window can be made tiny, and Windows reports a minimised window as 0 by
/// 0 pixels, which the core draws as 1 by 1. Every screen, panel and dialog
/// draws at such sizes without a panic, also where debug builds check
/// egui's sizes.
#[test]
fn every_screen_draws_in_a_tiny_window() {
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    through_tiny_sizes(&mut app, "the gallery");
    app.click("app-menu").expect("the top bar has the menu");
    through_tiny_sizes(&mut app, "the menu");
    app.click("menu-about").expect("the menu offers About");
    through_tiny_sizes(&mut app, "the About panel");
    app.click("about-close").expect("the panel has its button");
    app.click("plane-classic_dart").expect("the gallery lists the dart");
    assert!(app.is_visible("gallery-fold"), "the page is open");
    through_tiny_sizes(&mut app, "a plane's page");
    app.click("gallery-fold").expect("the page offers to fold");
    through_tiny_sizes(&mut app, "the Fold step");
    app.core_mut().set_sheet_open(true);
    through_tiny_sizes(&mut app, "the Fold step with the sheet open");
    app.core_mut().set_sheet_open(false);
    app.click("step-shape").expect("the step control shows");
    through_tiny_sizes(&mut app, "the Shape step");
    app.click("step-throw").expect("the dart flies");
    app.advance(0.2);
    through_tiny_sizes(&mut app, "the Throw step");
    app.key_down(Key::Space);
    app.advance(0.4);
    app.key_up(Key::Space);
    app.advance(8.0);
    let phase = match app.core().app().stage() {
        Stage::Throw(stage) => stage.told().map(|told| told.phase),
        _ => None,
    };
    assert_eq!(phase, Some(ToldPhase::Landed), "the result card shows");
    through_tiny_sizes(&mut app, "the Throw step with the result card");

    let own = Origin::from_id("the_basic").expect("a plane of the gallery").program();
    app.core_mut().app_mut().plane.set_program(own);
    open_gallery(&mut app);
    app.click("plane-heavy_nosed").expect("the plane has a card");
    app.click("gallery-throw").expect("the page offers Throw");
    assert!(app.is_visible("replace-plane-confirm"));
    through_tiny_sizes(&mut app, "the question before a plane is replaced");
}

/// The pass of a first-time player through the whole program, on a desktop,
/// a phone upright and a phone on its side: the gallery, a plane's page,
/// "Throw it", ten throws of different strength, the replay, "Change the
/// plane", another plane, and back through Fold and Shape to Throw. At each
/// station it prints every text on screen once (to read the wording), the
/// faults of the controls for the device, and how long the frame of each
/// action took; with `PAPERPLANE_PASS_PICTURES` set to a folder it writes a
/// picture of each station there. It asserts nothing. Run it with
///
/// ```text
/// PAPERPLANE_PASS_PICTURES=/some/folder cargo test -p paper-app --release --test shell -- --ignored a_first_time_player --nocapture
/// ```
#[test]
#[ignore = "prints what a player meets, for a person to read"]
fn a_first_time_player_goes_through_the_program() {
    let folder = std::env::var_os("PAPERPLANE_PASS_PICTURES").map(std::path::PathBuf::from);
    let devices: [(&str, [f32; 2], f32, bool); 3] =
        [("desktop", DESKTOP, 1.0, false), ("phone", PHONE, 2.0, true), ("phone-sideways", [844.0, 390.0], 2.0, true)];
    for (device, [width, height], scale, touch) in devices {
        let mut app = Headless::start(width, height).scale(scale).touch(touch);
        let mut texts_seen: Vec<String> = Vec::new();
        let mut number = 0;
        let mut station = |app: &mut Headless, name: &str, scrolls: Scrolls| {
            number += 1;
            app.advance(0.6);
            for fault in faults(app, scrolls) {
                // A mouse needs no 44 points.
                if touch || !fault.contains(" points") {
                    println!("{device} | {name} | FAULT {fault}");
                }
            }
            for text in app.texts() {
                if !texts_seen.contains(&text.text) {
                    println!("{device} | {name} | text: {}", text.text);
                    texts_seen.push(text.text.clone());
                }
            }
            if let Some(folder) = &folder {
                match app.snapshot() {
                    Ok(picture) => {
                        let file = folder.join(format!("{device}-{number:02}-{}.png", name.replace(' ', "-")));
                        picture.save_png(&file).expect("the folder can be written");
                    }
                    Err(error) => println!("{device} | {name} | no picture: {error}"),
                }
            }
        };
        let act = |app: &mut Headless, name: &str| {
            let start = std::time::Instant::now();
            let done = if touch { app.tap(name) } else { app.click(name) };
            let took = start.elapsed().as_secs_f64() * 1000.0;
            match done {
                Ok(()) if took > 50.0 => println!("{device} | SLOW {name}: {took:.0} ms"),
                Ok(()) => {}
                Err(error) => println!("{device} | CANNOT {name}: {error:?}"),
            }
        };

        station(&mut app, "gallery", Scrolls::Page);
        act(&mut app, "plane-classic_dart");
        station(&mut app, "page of the dart", Scrolls::Page);
        act(&mut app, "gallery-throw");
        station(&mut app, "aiming", Scrolls::Nothing);

        // Ten throws, from a tap to a full gauge.
        for throw in 0..10 {
            let hold = 0.13 * throw as f64;
            // Beside the result card, which lies over the middle of a low hall.
            let hall = app.control("view").expect("the hall is on screen").rect;
            let at = egui::pos2(hall.right() - 30.0, hall.top() + 0.35 * hall.height());
            if touch {
                app.finger_down(0, at);
                app.advance(hold);
                app.finger_up(0, at);
            } else {
                app.press(at);
                app.advance(hold);
                app.release(at);
            }
            if throw == 4 {
                station(&mut app, "in flight", Scrolls::Nothing);
            }
            wait_for(&mut app, "throw-again");
            if matches!(throw, 0 | 5 | 9) {
                station(&mut app, &format!("landed after {hold:.1} s of hold"), Scrolls::Nothing);
            } else {
                // A press right after the landing still belongs to the flight.
                app.advance(0.6);
            }
            if throw < 9 {
                // The next throw: a press on the hall puts the plane back in the hand.
                if touch {
                    app.finger_down(0, at);
                    app.finger_up(0, at);
                } else {
                    app.press(at);
                    app.release(at);
                }
                app.advance(0.3);
                let told = match app.core().app().stage() {
                    Stage::Throw(stage) => stage.told().map(|told| told.phase),
                    _ => None,
                };
                if told != Some(ToldPhase::Aiming) {
                    println!("{device} | a press on the hall after throw {throw} leaves the screen at {told:?}");
                }
            }
        }
        if app.core().layout().is_some_and(|layout| layout.form == Form::Narrow) {
            act(&mut app, "tab-flight");
            station(&mut app, "flight tab after ten throws", Scrolls::Nothing);
            app.core_mut().set_sheet_open(false);
            app.advance(0.5);
        }
        act(&mut app, "replay");
        station(&mut app, "replay", Scrolls::Nothing);
        act(&mut app, "replay-close");
        act(&mut app, "throw-series");
        wait_for(&mut app, "throw-again");
        station(&mut app, "twenty throws", Scrolls::Nothing);
        act(&mut app, "change-plane");
        station(&mut app, "after change the plane", Scrolls::ToolRow);

        // Another plane.
        act(&mut app, "app-menu");
        station(&mut app, "menu", Scrolls::ToolRow);
        act(&mut app, "menu-gallery");
        station(&mut app, "gallery again", Scrolls::Page);
        // Another plane, whichever of these has its card on this screen.
        let other =
            ["plane-suzanne", "plane-the_basic", "plane-heavy_nosed"].into_iter().find(|name| app.is_visible(name));
        match other {
            Some(card) => act(&mut app, card),
            None => println!("{device} | CANNOT open another plane: none of the three cards is on screen"),
        }
        station(&mut app, "page of another plane", Scrolls::Page);
        act(&mut app, "gallery-fold");
        station(&mut app, "fold from the start", Scrolls::ToolRow);
        act(&mut app, "step-shape");
        station(&mut app, "shape", Scrolls::ToolRow);
        act(&mut app, "step-throw");
        station(&mut app, "throw again", Scrolls::Nothing);
        if app.core().layout().is_some_and(|layout| layout.form == Form::Narrow) {
            act(&mut app, "tab-throw");
            station(&mut app, "throw tab", Scrolls::Nothing);
            act(&mut app, "throw-exact");
            station(&mut app, "exact values in the sheet", Scrolls::Nothing);
        } else {
            act(&mut app, "throw-exact");
            station(&mut app, "exact values", Scrolls::Nothing);
        }

        // A plane of the player's own, and then another from the gallery.
        let own = Origin::from_id("the_basic").expect("a plane of the gallery").program();
        app.core_mut().app_mut().plane.set_program(own);
        act(&mut app, "app-menu");
        act(&mut app, "menu-gallery");
        act(&mut app, "plane-classic_dart");
        act(&mut app, "gallery-throw");
        station(&mut app, "the question before a plane is replaced", Scrolls::Page);
    }
}
