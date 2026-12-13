//! The message in place of the screens on a screen too small for them
//! (D111): it changes nothing, takes no input, and goes when the window
//! grows again. The fold screen's own states are checked in
//! `fold_stage::tests::room`, the rename dialog in `saving_tests`.

use std::time::Duration;

use egui::{Event, Key, Modifiers, Pos2, Vec2};

use crate::headless::Headless;
use crate::state::Stage;
use crate::throw_stage::ToldPhase;
use crate::ui::room::{FOR_A_FINGER, FOR_A_MOUSE, TooSmall};
use crate::ui::text;

const DESKTOP: [f32; 2] = [1280.0, 800.0];
const PHONE: [f32; 2] = [390.0, 844.0];
/// Below the smallest size for a window, and for a phone either way.
const SMALL_WINDOW: [f32; 2] = [700.0, 360.0];
const SMALL_PHONE: [f32; 2] = [320.0, 568.0];

/// The state of the program, as one program compares with itself.
fn state(app: &Headless) -> String {
    format!("{:#?}", app.core().app())
}

/// What the player sees besides the 3D: the controls with their places,
/// the keyboard's focus, the sheet and the notice. `throw-plane` is left
/// out: it follows the plane, which flies on when the window grows back.
fn shown(app: &Headless) -> String {
    let core = app.core();
    let controls: Vec<_> = core
        .controls()
        .iter()
        .filter(|(id, _)| id.as_str() != "throw-plane")
        .map(|(id, control)| (id.as_str().to_owned(), control.rect, control.enabled))
        .collect();
    let focus = core.egui_ctx().memory(|memory| memory.focused());
    format!("{controls:#?}\n{focus:?}\n{}\n{:?}", core.sheet_open(), core.notice_shown())
}

/// Fails with the first line where `a` and `b` differ, and the line
/// before it.
fn same(a: &str, b: &str, what: &str) {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    if let Some(index) = (0..a.len().min(b.len())).find(|index| a[*index] != b[*index]) {
        let before = a[index.saturating_sub(1)];
        panic!("{what}: line {index} differs, after {before}:\n{}\n{}", a[index], b[index]);
    }
    assert_eq!(a.len(), b.len(), "{what}");
}

/// Input of every kind at a screen of `size` points: presses, or taps on
/// a `touch` screen, over all of it and a drag across it, the keys that
/// act on the screens, typed text. (A finger on a desktop would make egui
/// take the screen for a touch screen from then on.)
fn everything_at(app: &mut Headless, size: [f32; 2], touch: bool) {
    let places = [(0.5, 0.5), (0.05, 0.05), (0.95, 0.05), (0.05, 0.95), (0.95, 0.95), (0.5, 0.1), (0.5, 0.9)];
    for (x, y) in places {
        let at = Pos2::new(x * size[0], y * size[1]);
        if touch {
            app.finger_down(0, at);
            app.finger_up(0, at);
        } else {
            app.press(at);
            app.release(at);
        }
    }
    let (from, to) = (Pos2::new(0.2 * size[0], 0.5 * size[1]), Pos2::new(0.8 * size[0], 0.5 * size[1]));
    if touch {
        app.touch_drag(from, to);
    } else {
        app.drag(from, to);
    }
    for key in [Key::Enter, Key::Escape, Key::Space, Key::Num1, Key::V, Key::T, Key::Delete] {
        app.key(key);
    }
    let with_command =
        |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    app.send([with_command(Key::Z), with_command(Key::S), Event::Text("x".to_owned())]);
    app.pointer_leaves();
}

/// The window of `app`, `size` points, becomes `small`: the message shows
/// there and nothing else, through 30 seconds and input of every kind,
/// and the program's state does not change. Then it grows back, and every
/// control shows as before, with the focus where it was. Returns the
/// state from before.
fn waits_behind_the_message(app: &mut Headless, size: [f32; 2], small: [f32; 2]) -> String {
    app.pointer_leaves();
    app.advance(0.5);
    let (state_before, shown_before) = (state(app), shown(app));
    let touch = app.core().layout().expect("the screens show").metrics.touch;

    app.resize(small[0], small[1]);
    shows_only_the_message(app);
    app.pause(30.0);
    everything_at(app, small, touch);
    shows_only_the_message(app);
    same(&state(app), &state_before, "nothing changes behind the message");

    app.resize(size[0], size[1]);
    assert_eq!(app.core().too_small(), None);
    same(&shown(app), &shown_before, "every control is back as it was");
    state_before
}

/// [`waits_behind_the_message`], and the program's state is still as it
/// was after it grew back.
pub(crate) fn comes_back_as_it_was(app: &mut Headless, size: [f32; 2], small: [f32; 2]) {
    let before = waits_behind_the_message(app, size, small);
    same(&state(app), &before, "the program is back as it was");
}

/// The last frame showed the message, and nothing of the screens: no
/// control, no 3D, the one sentence.
pub(crate) fn shows_only_the_message(app: &Headless) {
    let why = app.core().too_small().expect("the message shows");
    assert_eq!(app.core().controls().iter().count(), 0, "no control shows beside the message");
    assert_eq!(app.core().layout(), None);
    assert!(app.scene().is_some_and(|scene| scene.paper.is_none() && scene.lines.is_empty()), "no 3D");
    let words = text::too_small(why);
    let shown: String = app.texts().iter().map(|shown| shown.text.as_str()).collect::<Vec<_>>().join(" ");
    assert_eq!(shown.split_whitespace().collect::<Vec<_>>(), words.split_whitespace().collect::<Vec<_>>());
}

fn recording(mut app: Headless) -> Headless {
    app.core_mut().record_texts();
    app.advance(1.0);
    app
}

#[test]
fn the_gallery_comes_back_as_it_was() {
    let mut app = recording(Headless::start(DESKTOP[0], DESKTOP[1]));
    assert!(app.is_visible("plane-classic_dart"), "the gallery shows");
    comes_back_as_it_was(&mut app, DESKTOP, SMALL_WINDOW);
}

#[test]
fn a_planes_page_comes_back_as_it_was() {
    let mut app = recording(Headless::start(PHONE[0], PHONE[1]).scale(2.0).touch(true));
    app.tap("plane-classic_dart").expect("the gallery lists the dart");
    comes_back_as_it_was(&mut app, PHONE, SMALL_PHONE);
}

fn flies(app: &Headless) -> bool {
    match app.core().app().stage() {
        Stage::Throw(stage) => stage.told().is_some_and(|told| told.phase == ToldPhase::Flying),
        _ => false,
    }
}

/// The flight waits behind the message, to the frame: the screen that
/// counts its time is not run. It flies on when the window grows back.
#[test]
fn a_throw_in_flight_waits_behind_the_message() {
    let mut app = recording(Headless::new(DESKTOP[0], DESKTOP[1]));
    app.click("step-throw").expect("the step control shows");
    app.advance(3.0);
    if app.is_visible("throw-exact") {
        app.click("throw-exact").expect("the way of throwing can be chosen");
    }
    app.click("throw").expect("the Throw step offers it");
    app.advance(0.3);
    assert!(flies(&app), "the dart flies");
    let before = waits_behind_the_message(&mut app, DESKTOP, SMALL_WINDOW);
    assert!(flies(&app), "and flies on");
    assert_ne!(state(&app), before, "from where it was");
}

#[test]
fn an_open_dialog_and_the_menu_come_back_as_they_were() {
    let mut app = recording(Headless::new(DESKTOP[0], DESKTOP[1]));
    app.click("app-menu").expect("the top bar has the menu");
    assert!(app.is_visible("menu-about"));
    comes_back_as_it_was(&mut app, DESKTOP, SMALL_WINDOW);
    app.click("menu-about").expect("the menu offers About");
    app.advance(0.2);
    assert!(app.is_visible("about-close"));
    comes_back_as_it_was(&mut app, DESKTOP, SMALL_WINDOW);
}

/// The open sheet of a phone, and the phone turned on its side and back.
#[test]
fn the_open_sheet_comes_back_after_the_phone_turns() {
    let mut app = recording(Headless::new(PHONE[0], PHONE[1]).scale(2.0).touch(true));
    app.tap("tab-steps").expect("the sheet has its tabs");
    app.advance(1.0);
    assert!(app.core().sheet_open());
    // An iPhone 17 on its side, inside its notch and home bar.
    comes_back_as_it_was(&mut app, PHONE, [756.0, 381.0]);
}

/// Behind the message a notice's time stands still and wakes nothing: no
/// frame is drawn until something happens. When the window grows back,
/// the notice shows for the time it had left.
#[test]
fn a_notice_waits_behind_the_message_and_wakes_nothing() {
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.core_mut().session_log_incomplete("a line");
    app.pause(19.9);
    let left = app.core().log.notice_left.expect("the notice shows");
    assert!(app.repaint_after() < Duration::from_secs_f64(0.2), "it is due to go: {:?}", app.repaint_after());

    app.resize(SMALL_WINDOW[0], SMALL_WINDOW[1]);
    for _ in 0..3 {
        app.pause(10.0);
        assert_eq!(app.repaint_after(), Duration::MAX, "nothing is due behind the message");
    }
    assert_eq!(app.core().log.notice_left, Some(left));

    app.resize(DESKTOP[0], DESKTOP[1]);
    assert!(app.core().notice_shown().is_some(), "the notice is back");
    let due = app.repaint_after().as_secs_f64();
    assert!(due > 0.0 && due <= left, "it goes in the time it had left: {due} of {left}");
}

/// The message reads whole in a window of 200 by 150 points: every line
/// lies inside it.
#[test]
fn the_message_reads_whole_in_a_tiny_window() {
    for (size, touch) in [([200.0, 150.0], false), ([200.0, 150.0], true), ([320.0, 568.0], true)] {
        let mut app = Headless::new(size[0], size[1]).touch(touch);
        app.core_mut().record_texts();
        app.advance(0.1);
        shows_only_the_message(&app);
        let window = egui::Rect::from_min_size(Pos2::ZERO, Vec2::from(size));
        for shown in app.texts() {
            let lines = shown.text.lines().count().max(1) as f32;
            let rect = egui::Rect::from_min_size(shown.pos, Vec2::new(1.0, lines * shown.size));
            assert!(window.contains_rect(rect), "{size:?}: {:?} is cut", shown.text);
        }
    }
}

/// A screen of `size` points with the controls of a finger (`touch`), at
/// twice the pixels, or of a mouse.
fn at_size(size: Vec2, touch: bool) -> Headless {
    let app = Headless::new(size.x, size.y);
    if touch { app.scale(2.0).touch(true) } else { app }
}

fn press(app: &mut Headless, name: &str, touch: bool) {
    let pressed = if touch { app.tap(name) } else { app.click(name) };
    pressed.unwrap_or_else(|error| panic!("{name} can be pressed: {error:?}"));
    app.advance(0.5);
}

/// The screens show, and every control of theirs lies whole in the window.
fn whole(app: &Headless, what: &str) {
    assert_eq!(app.core().too_small(), None, "{what}");
    let size = Vec2::from(app.pixel_size().map(|pixels| pixels as f32)) / app.pixels_per_point();
    let window = egui::Rect::from_min_size(Pos2::ZERO, size).expand(0.5);
    for (id, control) in app.core().controls().iter() {
        assert!(window.contains_rect(control.rect), "{what}: {id:?} at {:?} is cut", control.rect);
    }
}

/// At each smallest size, with the controls of its pointer, every screen
/// besides the fold screen (whose controls `fold_stage::tests::room`
/// checks) shows whole: the gallery, a plane's page, the plane's menu,
/// the dialog of "Save as a copy", About, and the Throw step.
#[test]
fn every_screen_shows_whole_at_each_smallest_size() {
    for (smallest, touch) in [(FOR_A_FINGER, true), (FOR_A_MOUSE, false)] {
        for &size in smallest.sizes {
            let what = |screen: &str| format!("{screen} at {size:?}, touch {touch}");
            let app = Headless::start(size.x, size.y);
            let mut app = if touch { app.scale(2.0).touch(true) } else { app };
            app.advance(0.5);
            whole(&app, &what("the gallery"));
            // In a low window the dart's card lies below the first row.
            for _ in 0..8 {
                if app.is_visible("plane-classic_dart") {
                    break;
                }
                app.scroll(Pos2::new(size.x / 2.0, size.y / 2.0), -120.0);
            }
            press(&mut app, "plane-classic_dart", touch);
            whole(&app, &what("a plane's page"));

            let mut app = at_size(size, touch);
            press(&mut app, "app-menu", touch);
            assert!(app.is_visible("menu-about"), "{}", what("the menu"));
            whole(&app, &what("the menu"));
            press(&mut app, "menu-save-copy", touch);
            assert!(app.core().controls().dialog_shown(), "{}", what("the dialog"));
            whole(&app, &what("the dialog of Save as a copy"));
            app.key(Key::Escape);
            app.advance(0.5);
            press(&mut app, "app-menu", touch);
            press(&mut app, "menu-about", touch);
            assert!(app.is_visible("about-close"), "{}", what("About"));
            whole(&app, &what("About"));
            press(&mut app, "about-close", touch);

            press(&mut app, "step-throw", touch);
            app.advance(3.0);
            whole(&app, &what("the Throw step"));
        }
    }
}

/// A screen just below a size of the finger's that is high enough upright
/// says so.
#[test]
fn a_phone_on_its_side_is_told_to_turn_upright() {
    let widest = FOR_A_FINGER.sizes[0];
    let app = at_size(widest - Vec2::X, true);
    assert_eq!(app.core().too_small(), Some(TooSmall::OnItsSide));
}
