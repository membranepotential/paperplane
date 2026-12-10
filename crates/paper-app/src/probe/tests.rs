//! The contract of `screen`, proven with the probe through the headless
//! runner: a screen shows its own geometry with its own camera, animates,
//! draws in the world, uses the top bar and asks the shell for another
//! screen.

use std::sync::Arc;
use std::time::Duration;

use egui::{Key, Pos2, Vec2};
use paper_fold::Preset;

use super::*;
use crate::core::Core;
use crate::golden;
use crate::headless::Headless;
use crate::plane::Origin;
use crate::screen::{MAX_DT, Projection};
use crate::state::{App, Stage};
use crate::ui::layout::Form;
use crate::ui::theme;

const DESKTOP: [f32; 2] = [1280.0, 800.0];
const PHONE: [f32; 2] = [390.0, 844.0];

fn open(probe: Probe, size: [f32; 2]) -> Headless {
    let mut app = App::new(Origin::Preset(Preset::ClassicDart));
    app.open_probe(probe);
    Headless::with_core(Core::new(app), size[0], size[1])
}

fn probe(app: &Headless) -> &Probe {
    app.core().app().probe().expect("the probe is open")
}

fn probe_mut(app: &mut Headless) -> &mut Probe {
    match app.core_mut().app_mut().screen_mut() {
        crate::state::ScreenMut::Probe(probe) => probe,
        other => panic!("the probe is open, not {other:?}"),
    }
}

/// The projection of the last frame, as a screen gets it in the next.
fn projection(app: &Headless) -> Projection {
    let scene = app.scene().expect("a frame ran");
    let screen = app.core().layout().expect("a frame ran").screen;
    Projection { camera: scene.camera, view_rect: scene.view_rect, screen }
}

#[test]
fn a_screen_shows_a_geometry_it_made_this_frame_with_its_own_camera() {
    let app = open(Probe::new(ProbeCamera::Side), DESKTOP);
    let scene = app.scene().expect("a frame ran");
    let shown = probe(&app).shown.as_ref().expect("the probe showed its paper");
    let drawn = scene.paper.as_ref().expect("the scene has paper");
    assert!(Arc::ptr_eq(&drawn.geometry, &shown.geometry), "the scene holds the probe's geometry, not a copy");
    assert_eq!(drawn.pose, shown.pose);
    let plane = app.core().app().plane.flat().expect("the dart folds");
    assert_ne!(&*drawn.geometry, &**plane, "the plane being built is not shown");
    assert_eq!(scene.camera, Probe::side_camera(probe(&app).spot()), "the camera is the probe's");
    assert_eq!(scene.scene().plane.map(|plane| plane.geometry), Some(&*shown.geometry), "the renderer gets it");
}

#[test]
fn a_screen_animates_and_then_the_window_sleeps() {
    let mut animated = Probe::new(ProbeCamera::Side);
    animated.animate_for = 0.5;
    let mut app = open(animated, DESKTOP);
    let start = app.scene().expect("a frame ran").paper.as_ref().expect("paper").pose.translation;
    assert_eq!(app.repaint_after(), Duration::ZERO, "an animating screen gets the next frame at once");
    app.advance(0.2);
    assert_eq!(app.repaint_after(), Duration::ZERO);
    let moving = app.scene().expect("a frame ran");
    let on_the_way = moving.paper.as_ref().expect("paper").pose.translation;
    assert!(on_the_way.x > start.x + 0.2, "the paper moves: {start} to {on_the_way}");
    assert_eq!(moving.camera, Probe::side_camera(on_the_way), "the probe's camera follows its paper");

    app.advance(1.0);
    assert!(
        app.repaint_after() > Duration::from_secs(1),
        "the animation is over, so the window sleeps: {:?}",
        app.repaint_after()
    );
    let end = app.scene().expect("a frame ran").paper.as_ref().expect("paper").pose.translation;
    assert!((end.x - (2.0 + 0.5 * 1.5)).abs() < 1e-9, "it moved for half a second: {start} to {end}");
}

#[test]
fn a_pause_reaches_the_screen_as_one_short_step_and_each_frame_calls_it_once() {
    let mut animated = Probe::new(ProbeCamera::Side);
    animated.animate_for = 100.0;
    let mut app = open(animated, DESKTOP);
    let frames = probe(&app).steps.len();
    app.pause(300.0);
    assert_eq!(probe(&app).steps.len(), frames + 1);
    assert_eq!(probe(&app).steps.last(), Some(&MAX_DT));
    assert!(probe(&app).elapsed < 1.0, "five minutes away move the paper by one step only");

    // A dialog opening is the case in which egui would run a frame twice.
    probe_mut(&mut app).asking = true;
    let frames = probe(&app).steps.len();
    app.advance(0.1);
    assert_eq!(probe(&app).steps.len(), frames + 6, "one call per frame");
}

#[test]
fn the_top_bar_holds_the_screens_button_on_a_desktop_and_on_a_phone() {
    for (size, touch) in [(DESKTOP, false), (PHONE, true), ([320.0, 568.0], true)] {
        let mut app = open(Probe::new(ProbeCamera::Side), size).touch(touch);
        let button = app.control("probe-undo").expect("the button shows").rect;
        let layout = *app.core().layout().expect("a frame ran");
        assert!(layout.top_bar.contains_rect(button), "{size:?}: {button:?}");
        assert!(button.width() >= layout.metrics.control_height - 0.5, "{size:?}: a full target");
        for other in ["step-fold", "step-shape", "step-throw", "app-menu"] {
            let other_rect = app.control(other).unwrap_or_else(|| panic!("{other} shows at {size:?}")).rect;
            assert!(!other_rect.intersects(button.shrink(0.5)), "{size:?}: {other} overlaps the button");
            assert!(other_rect.width() >= 40.0, "{size:?}: {other} is {} wide", other_rect.width());
        }
        if touch {
            app.tap("probe-undo").expect("enabled");
        } else {
            app.click("probe-undo").expect("enabled");
        }
        assert_eq!(probe(&app).undone, 1, "{size:?}");
    }
}

#[test]
fn a_screen_asks_the_shell_for_the_gallery_or_a_step() {
    let floating = || {
        let mut probe = Probe::new(ProbeCamera::Side);
        probe.floating = true;
        open(probe, DESKTOP)
    };
    let mut app = floating();
    app.click("probe-gallery").expect("the card shows its buttons");
    assert!(matches!(app.core().app().stage(), Stage::Gallery));

    let mut app = floating();
    app.click("probe-again").expect("the card shows its buttons");
    assert_eq!(app.step(), Some(crate::state::Step::Throw));
}

#[test]
fn lines_reach_the_renderer_in_the_theme_with_dashes_as_long_as_in_a_drawing() {
    for scale in [1.0, 2.0] {
        let mut probe = Probe::new(ProbeCamera::Side);
        probe.arrows = false;
        let app = open(probe, DESKTOP).scale(scale);
        let scene = app.scene().expect("a frame ran");
        let spot = self::probe(&app).spot();
        let [from, to] = Probe::LINE.map(|end| spot + end);
        let projection = projection(&app);
        let length = projection.to_screen(from).expect("seen").distance(projection.to_screen(to).expect("seen"));

        // The renderer's dashed pattern, with dashes as long on screen as
        // the valley pen's in a drawing; they stretch a little so that the
        // line ends with a whole dash.
        let dash = theme::VALLEY_DASH[0].0;
        assert!(length > 10.0 * dash, "the line is long enough to show dashes: {length} points");
        assert!(scene.lines.len() > 5, "{length} points at {scale}: {} pieces", scene.lines.len());
        for line in &scene.lines {
            assert_eq!(line.colour, theme::scene_colour(theme::VALLEY));
            assert_eq!(line.width, f64::from(Pen::VALLEY.width() * scale), "the width is in pixels");
            for end in [line.from, line.to] {
                let along = (end - from).dot(to - from) / (to - from).length_squared();
                assert!((-1e-9..=1.0 + 1e-9).contains(&along), "a dash lies on its line");
                assert!((from + (to - from) * along).distance(end) < 1e-9);
            }
            let on_screen =
                projection.to_screen(line.from).expect("seen").distance(projection.to_screen(line.to).expect("seen"));
            assert!((on_screen - dash).abs() < 0.25 * dash, "a dash is about {dash} points long, not {on_screen}");
        }
    }
}

#[test]
fn an_arrow_is_three_solid_lines() {
    let app = open(Probe::new(ProbeCamera::Side), DESKTOP);
    let ink = theme::scene_colour(theme::INK);
    let arrow: Vec<_> = app.scene().expect("a frame ran").lines.iter().filter(|line| line.colour == ink).collect();
    assert_eq!(arrow.len(), 3, "a shaft and two barbs");
}

#[test]
fn the_orbit_camera_follows_a_moving_subject_and_keeps_the_players_turn() {
    let mut app = open(Probe::new(ProbeCamera::Orbit), DESKTOP);
    let view = app.control("view").expect("the view is a control").rect;
    let offset = |app: &Headless| {
        let camera = app.camera().expect("a frame ran");
        (camera.target - probe(app).spot(), camera.eye - camera.target)
    };
    let (target_before, arm_before) = offset(&app);
    assert!(target_before.length() < 1e-9, "the orbit looks at its subject");
    app.drag(view.center(), view.center() + Vec2::new(120.0, 30.0));
    let (_, turned) = offset(&app);
    assert!(turned.distance(arm_before) > 0.05, "a drag turns the orbit camera");

    probe_mut(&mut app).animate_for = 0.4;
    app.advance(1.0);
    assert!(probe(&app).spot().x > 2.5, "the subject moved");
    let (target_after, arm_after) = offset(&app);
    assert!(target_after.length() < 1e-9, "the camera follows the subject");
    assert!(arm_after.distance(turned) < 1e-9, "from the side the player chose");
}

/// The player's turn and zoom last while a step is open. A screen that cuts
/// to another subject, as the throw screen does from the flying plane back
/// to the hand, asks the shell to start anew: a view turned during a flight
/// once spoiled the next aim.
#[test]
fn a_screen_asks_the_shell_to_forget_the_players_turn_and_zoom() {
    let mut app = open(Probe::new(ProbeCamera::Orbit), DESKTOP);
    let view = app.control("view").expect("the view is a control").rect;
    let fresh = app.camera().expect("a frame ran");
    app.drag(view.center(), view.center() + Vec2::new(120.0, 30.0));
    app.scroll(view.center(), -200.0);
    let turned = app.camera().expect("a frame ran");
    assert!(turned.eye.distance(fresh.eye) > 0.05, "the player turned and zoomed the view");
    app.advance(0.5);
    assert_eq!(app.camera().expect("a frame ran"), turned, "which lasts while the screen asks for its orbit");

    probe_mut(&mut app).start_orbit_anew = true;
    app.advance(0.0);
    assert_eq!(app.camera().expect("a frame ran"), fresh, "the camera is the screen's orbit again, in that frame");
    app.advance(0.5);
    assert_eq!(app.camera().expect("a frame ran"), fresh, "and stays so");
    app.drag(view.center(), view.center() + Vec2::new(-80.0, 0.0));
    let again = app.camera().expect("a frame ran");
    assert!(again.eye.distance(fresh.eye) > 0.05, "the player turns the new view as before");
    app.advance(0.2);
    assert_eq!(app.camera().expect("a frame ran"), again);
}

#[test]
fn a_screen_that_takes_the_pointer_keeps_the_camera_still_and_finds_the_floor() {
    let mut claiming = Probe::new(ProbeCamera::Orbit);
    claiming.claim_pointer = true;
    let mut app = open(claiming, DESKTOP);
    let view = app.control("view").expect("the view is a control").rect;
    let before = app.camera().expect("a frame ran");
    let projection = projection(&app);
    let press = Pos2::new(view.center().x - 40.0, view.bottom() - 30.0);
    app.drag(press, press + Vec2::new(90.0, -20.0));
    assert_eq!(app.camera().expect("a frame ran"), before, "the drag belongs to the screen");

    let hits = &probe(&app).floor_hits;
    assert_eq!(hits.len(), 1, "one press");
    assert!(hits[0].y.abs() < 1e-9, "on the floor: {}", hits[0]);
    let back = projection.to_screen(hits[0]).expect("the floor point is in front of the camera");
    assert!(back.distance(press) < 0.01, "the point under the pointer appears under the pointer: {back:?}");
}

#[test]
fn a_dialog_takes_the_input_and_gives_the_answer() {
    let mut app = open(Probe::new(ProbeCamera::Side), DESKTOP);
    app.click("probe-ask").expect("the panel shows the button");
    assert!(app.is_visible("probe-discard-confirm") && app.is_visible("probe-discard-cancel"));
    assert!(app.shows_text("Discard the later steps?"));
    let step = app.step();
    let behind = app.control("step-fold").expect("the bar still shows").rect.center();
    app.mouse_move(behind);
    app.drag(behind, behind);
    assert_eq!(app.step(), step, "a click beside the dialog reaches nothing behind it");
    assert_eq!(probe(&app).answer, Some(Answer::Cancel), "it cancels");

    app.click("probe-ask").expect("the panel shows the button");
    app.click("probe-discard-confirm").expect("the dialog shows");
    assert_eq!(probe(&app).answer, Some(Answer::Confirm));
    assert!(!app.is_visible("probe-discard-confirm"), "the dialog is gone");

    app.click("probe-ask").expect("the panel shows the button");
    app.key(Key::Escape);
    assert_eq!(probe(&app).answer, Some(Answer::Cancel), "Escape cancels");
}

fn open_about(app: &mut Headless) {
    app.click("app-menu").expect("the top bar has the menu");
    app.click("menu-about").expect("the menu offers About");
    assert!(app.is_visible("about-close"), "the About panel is open");
}

/// While a panel of the shell is open, the screen below gets no keys: with
/// About open in the Throw step, Space once charged and threw behind it.
#[test]
fn a_screen_behind_the_about_panel_gets_no_keys_and_escape_closes_only_the_panel() {
    let mut app = open(Probe::new(ProbeCamera::Orbit), DESKTOP);
    app.key(Key::ArrowUp);
    assert_eq!(probe(&app).keys, [Key::ArrowUp], "a screen reads the keys while nothing covers it");
    let held = probe(&app).frames_with_a_key_down;

    open_about(&mut app);
    app.key_down(Key::Space);
    app.advance(0.2);
    app.key_up(Key::Space);
    app.key(Key::Enter);
    assert_eq!(probe(&app).keys, [Key::ArrowUp], "no key reaches the screen behind the panel");
    assert_eq!(probe(&app).frames_with_a_key_down, held, "nor a key that is held down");
    assert!(app.is_visible("about-close"), "the keys of a screen do not close the panel");

    app.key(Key::Escape);
    assert!(!app.is_visible("about-close"), "Escape closes the panel");
    assert_eq!(probe(&app).keys, [Key::ArrowUp], "and does not reach the screen");
    app.key(Key::Escape);
    assert_eq!(probe(&app).keys, [Key::ArrowUp, Key::Escape], "the next Escape belongs to the screen again");
}

/// The menu is a panel of the shell too: Escape closes it, and a press
/// beside it closes it without reaching the screen.
#[test]
fn a_screen_behind_the_menu_gets_no_keys_and_no_pointer() {
    let mut app = open(Probe::new(ProbeCamera::Orbit), DESKTOP);
    let view = app.control("view").expect("the view is a control").rect;
    app.click("app-menu").expect("the top bar has the menu");
    assert!(app.is_visible("menu-about"));
    app.key(Key::Space);
    app.key(Key::Escape);
    assert!(!app.is_visible("menu-about"), "Escape closes the menu");
    assert_eq!(probe(&app).keys, [], "the screen saw neither key");

    app.click("app-menu").expect("the top bar has the menu");
    let (before, presses, on_view) =
        (app.camera().expect("a frame ran"), probe(&app).presses, probe(&app).frames_on_view);
    app.move_to(view.center());
    app.advance(0.1);
    assert_eq!(probe(&app).frames_on_view, on_view, "the pointer over the view behind the menu is not on the view");
    app.drag(view.center(), view.center() + Vec2::new(120.0, 30.0));
    assert!(!app.is_visible("menu-about"), "a press beside the menu closes it");
    assert_eq!(probe(&app).presses, presses, "the screen does not see that press");
    assert_eq!(app.camera().expect("a frame ran"), before, "and the drag that follows it turns nothing");
    assert!(probe(&app).floor_hits.is_empty());

    app.drag(view.center(), view.center() + Vec2::new(120.0, 30.0));
    assert_ne!(app.camera().expect("a frame ran"), before, "the next drag is the screen's again");
    assert_eq!(probe(&app).presses, presses + 1);
}

/// The step control lies under the menu's layer: it takes no click while
/// the menu is open.
#[test]
fn the_top_bar_behind_the_menu_takes_no_click() {
    let mut app = Headless::new(DESKTOP[0], DESKTOP[1]);
    app.click("app-menu").expect("the top bar has the menu");
    app.click("step-shape").expect("the step control still shows");
    assert_eq!(app.step(), Some(crate::state::Step::Fold), "the click closed the menu and nothing else");
    assert!(!app.is_visible("menu-about"));
    app.click("app-menu").expect("the top bar has the menu");
    app.click("app-menu").expect("a second click closes the menu");
    assert!(!app.is_visible("menu-about"));
    app.click("step-shape").expect("the step control shows");
    assert_eq!(app.step(), Some(crate::state::Step::Shape));
}

#[test]
fn floating_widgets_take_the_pointer_from_the_view_and_report_choices() {
    let mut floating = Probe::new(ProbeCamera::Orbit);
    floating.floating = true;
    let mut app = open(floating, DESKTOP);
    let before = app.camera().expect("a frame ran");
    let card = app.control("probe-again").expect("the card shows").rect.center();
    app.drag(card - Vec2::new(0.0, 60.0), card - Vec2::new(80.0, 60.0));
    assert_eq!(app.camera().expect("a frame ran"), before, "a drag on the card does not turn the camera");
    for text in ["12.4 m", "Distance", "A long, steady glide.", "Try a flatter throw.", "Which flap"] {
        assert!(app.shows_text(text), "{text} shows");
    }
    app.click("probe-flap-1").expect("the list shows its entries");
    assert_eq!(probe(&app).chosen, Some(1));
}

#[test]
fn the_replay_bar_plays_pauses_and_scrubs() {
    let mut app = open(Probe::new(ProbeCamera::Side), DESKTOP);
    assert!(app.shows_text("2.4 s of 5.1 s"));
    app.click("probe-replay-play").expect("the bar shows play");
    assert!(probe(&app).playing);
    app.click("probe-replay-play").expect("the bar shows pause");
    assert!(!probe(&app).playing);
    let slider = app.control("probe-replay").expect("the slider shows").rect;
    app.drag(slider.center(), Pos2::new(slider.right() - 2.0, slider.center().y));
    assert!(probe(&app).time > 4.5, "dragging to the end scrubs there: {}", probe(&app).time);
    app.drag(slider.center(), Pos2::new(slider.left() - 40.0, slider.center().y));
    assert_eq!(probe(&app).time, 0.0, "the time stays in the flight");
}

#[test]
fn the_probe_fills_a_phone_too() {
    let mut app = open(Probe::new(ProbeCamera::Side), PHONE).scale(2.0).touch(true);
    assert_eq!(app.core().layout().map(|layout| layout.form), Some(Form::Narrow));
    app.tap("tab-drawing").expect("the sheet shows the probe's tabs");
    app.advance(0.5);
    assert!(app.shows_text("edge"), "the drawing tab shows");
    app.tap("tab-values").expect("the tabs stay");
    app.tap("probe-arrows").expect("the toggle shows");
    assert!(!probe(&app).arrows, "a tap flips the toggle");
}

/// Every widget of the kit that the placeholder screens do not use, as a
/// picture and a text list.
#[test]
fn the_widgets_look_as_stored() {
    let mut floating = Probe::new(ProbeCamera::Side);
    floating.floating = true;
    let mut app = open(floating, DESKTOP);
    golden::check("tests/snapshots", "widgets-desktop", &mut app);

    let mut app = open(Probe::new(ProbeCamera::Side), PHONE).scale(2.0).touch(true);
    app.tap("sheet-grip").expect("the grip shows");
    app.advance(0.5);
    app.tap("probe-ask").expect("the sheet shows the values");
    assert!(app.is_visible("probe-discard-confirm"));
    golden::check("tests/snapshots", "widgets-phone-dialog", &mut app);
}

/// "Fold it step by step" once opened the Fold step with the plane
/// finished. The shell now tells the screen that opens, in its first frame
/// and only there, to begin at the bare sheet.
#[test]
fn the_gallerys_fold_it_step_by_step_tells_the_screen_once_to_begin_at_the_bare_sheet() {
    let dart = Origin::Preset(Preset::ClassicDart);
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.click(&format!("plane-{}", dart.id())).expect("the gallery lists the dart");
    // Frame by frame: the press, then the release, in which the gallery
    // asks the shell to open the Fold step.
    let button = app.control("gallery-fold").expect("the page offers to fold it").rect.center();
    app.move_to(button);
    app.press(button);
    app.release(button);
    assert!(matches!(app.core().app().stage(), Stage::Fold(_)), "the Fold step is open");
    // The probe stands in for the Fold screen, to see what it is told.
    app.core_mut().app_mut().open_probe(Probe::new(ProbeCamera::Side));
    app.advance(0.1);
    assert_eq!(probe(&app).frames_from_start, 1, "said in the first frame, and once");
    assert!(probe(&app).steps.len() > 1, "more frames ran");

    // Throw it, and a step opened from the top bar, begin as before.
    let mut app = Headless::start(DESKTOP[0], DESKTOP[1]);
    app.click(&format!("plane-{}", dart.id())).expect("the gallery lists the dart");
    let button = app.control("gallery-throw").expect("the page offers to throw it").rect.center();
    app.move_to(button);
    app.press(button);
    app.release(button);
    // The frame of the click says "One moment"; the next one enters.
    app.advance(0.0);
    assert!(matches!(app.core().app().stage(), Stage::Throw(_)), "the Throw step is open");
    app.core_mut().app_mut().open_probe(Probe::new(ProbeCamera::Side));
    app.advance(0.1);
    assert_eq!(probe(&app).frames_from_start, 0);
}

fn software() -> crate::graphics::Graphics {
    use crate::graphics::{Api, Graphics};
    Graphics { api: Api::WebGl2, adapter: "SwiftShader Device (Subzero)".to_owned(), software: true }
}

/// The probe with its cards in the view, in a window that draws without the
/// graphics card.
fn with_cards_and_the_warning(size: [f32; 2], touch: bool) -> Headless {
    let mut floating = Probe::new(ProbeCamera::Side);
    floating.floating = true;
    let mut app = open(floating, size).touch(touch);
    app.core_mut().set_graphics(software());
    app.advance(0.2);
    app
}

/// The warning about a software renderer once floated over the top of the
/// view, on the cards a screen puts there.
#[test]
fn the_warning_keeps_clear_of_a_screens_cards() {
    for (size, touch) in [(DESKTOP, false), ([844.0, 390.0], true), (PHONE, true), ([320.0, 568.0], true)] {
        let app = with_cards_and_the_warning(size, touch);
        let warning = app.control("software-warning").expect("the warning shows").rect;
        assert!(app.is_visible("software-warning-dismiss"), "{size:?}: Dismiss is in reach");
        let cards: Vec<_> = app
            .core()
            .controls()
            .iter()
            .filter(|(id, _)| id.as_str().starts_with("probe-"))
            .map(|(id, control)| (id.as_str().to_owned(), control.rect))
            .collect();
        assert!(cards.len() >= 4, "{size:?}: the probe's cards show: {cards:?}");
        for (name, card) in cards {
            assert!(!card.intersects(warning.shrink(0.5)), "{size:?}: {name} at {card:?} meets the warning");
        }
        let view = app.core().layout().expect("a frame ran").view;
        assert!(view.top() >= warning.bottom(), "{size:?}: the view begins below the warning");
    }
}

/// Pictures for a person to look at, if `PAPERPLANE_SHELL_PICTURES` names a
/// folder: the warning with a screen's cards.
#[test]
fn pictures_to_look_at() {
    let Some(folder) = std::env::var_os("PAPERPLANE_SHELL_PICTURES").map(std::path::PathBuf::from) else { return };
    let save = |app: &mut Headless, name: &str| {
        let picture = app.snapshot().expect("a graphics adapter");
        picture.save_png(&folder.join(format!("{name}.png"))).expect("the folder is writable");
    };
    // The widgets of the kit: on a desktop, and both tabs of the sheet on a phone.
    let mut floating = Probe::new(ProbeCamera::Side);
    floating.floating = true;
    save(&mut open(floating, DESKTOP), "widgets-desktop");
    for tab in ["tab-values", "tab-drawing"] {
        let mut app = open(Probe::new(ProbeCamera::Side), PHONE).scale(2.0).touch(true);
        app.tap(tab).expect("the sheet shows the probe's tabs");
        app.advance(0.5);
        save(&mut app, &format!("widgets-phone-{tab}"));
        let body = app.control("sheet-body").expect("the sheet is open").rect;
        app.touch_drag(body.center(), body.center() - egui::vec2(0.0, 300.0));
        app.advance(0.5);
        save(&mut app, &format!("widgets-phone-{tab}-scrolled"));
    }
    for (size, touch) in [(DESKTOP, false), ([844.0, 390.0], true), (PHONE, true)] {
        let mut app = with_cards_and_the_warning(size, touch);
        app.set_scale(if touch { 2.0 } else { 1.0 });
        save(&mut app, &format!("warning-cards-{}x{}", size[0], size[1]));
        let mut app = Headless::start(size[0], size[1]).touch(touch);
        app.core_mut().set_graphics(software());
        app.set_scale(if touch { 2.0 } else { 1.0 });
        app.advance(0.2);
        save(&mut app, &format!("warning-gallery-{}x{}", size[0], size[1]));
    }
}

/// Marks and the ghost are drawn where the frame's camera shows their world
/// points.
#[test]
fn marks_are_painted_on_their_world_points() {
    let mut app = open(Probe::new(ProbeCamera::Side), DESKTOP);
    let Ok(picture) = app.snapshot() else {
        println!("SKIPPED marks_are_painted_on_their_world_points: no graphics adapter");
        return;
    };
    let spot = probe(&app).spot();
    let projection = projection(&app);
    let colour_at = |at: Pos2| {
        let [r, g, b, _] = picture.pixel(at.x.round() as u32, at.y.round() as u32);
        egui::Color32::from_rgb(r, g, b)
    };
    let close =
        |a: egui::Color32, b: egui::Color32| a.to_array().iter().zip(b.to_array()).all(|(a, b)| a.abs_diff(b) <= 12);
    // Beside the middle dot of the snap target lies its marker fill.
    let snap = projection.to_screen(spot + Probe::LINE[1]).expect("seen") + Vec2::new(0.0, 4.0);
    assert!(close(colour_at(snap), theme::MARKER), "marker at {snap:?}, found {:?}", colour_at(snap));
    let landmark = projection.to_screen(spot + Probe::LINE[0]).expect("seen");
    assert!(close(colour_at(landmark), theme::PAPER), "a landmark is a paper dot, found {:?}", colour_at(landmark));
}
