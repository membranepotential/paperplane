//! The core alone, fed frames by hand: safe-area insets, keyboard zoom, and
//! the time step. The headless runner's tests cover the rest.

use egui::epaint::MarginF32;
use egui::{Event, Key, Modifiers, Rect, Vec2};
use paper_fold::Preset;
use paper_geom::DVec3;

use super::rest::{GettingReady, getting_ready};
use super::scene::paint_on_view;
use super::*;
use crate::plane::Origin;
use crate::probe::{Probe, ProbeCamera};
use crate::screen::{Projection, SceneContent};

const PHONE: [u32; 2] = [390, 844];
/// The notch and the home bar of an iPhone 14, in points.
const NOTCH: MarginF32 = MarginF32 { left: 0.0, right: 0.0, top: 47.0, bottom: 34.0 };

fn dart() -> Core {
    Core::new(App::new(Origin::Preset(Preset::ClassicDart)))
}

fn input(size: [u32; 2], scale: f32, dt: f64, raw: egui::RawInput) -> FrameInput {
    FrameInput { raw, size: size.map(|side| (side as f32 * scale) as u32), scale, dt, touch: true }
}

/// Runs one frame and returns its 3D part.
fn run(core: &mut Core, input: FrameInput) -> SceneFrame {
    let mut frame = core.frame(input);
    // No renderer takes the font texture here.
    frame.ui.textures_delta.clear();
    frame.scene
}

/// Runs `count` frames of a phone at `scale` pixels per point with `safe` insets.
fn frames(core: &mut Core, scale: f32, safe: MarginF32, count: usize) -> SceneFrame {
    let mut last = None;
    for _ in 0..count {
        let raw = egui::RawInput { safe_area_insets: Some(egui::SafeAreaInsets(safe)), ..Default::default() };
        last = Some(run(core, input(PHONE, scale, 1.0 / 60.0, raw)));
    }
    last.expect("at least one frame")
}

/// Each inset moves the layout once. The shell once took the insets out of
/// egui's content rectangle, which egui had already shrunk by them, so the
/// tool row stood two home bars above the edge.
#[test]
fn safe_area_insets_are_applied_once() {
    for scale in [1.0, 3.0] {
        let (mut plain, mut notched) = (dart(), dart());
        frames(&mut plain, scale, MarginF32::ZERO, 3);
        frames(&mut notched, scale, NOTCH, 3);
        let (plain, notched) = (plain.layout().expect("a frame ran"), notched.layout().expect("a frame ran"));
        let window = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(390.0, 844.0));
        assert_eq!(notched.screen, window, "the layout covers the whole window at {scale}");
        assert_eq!(notched.top_bar.top(), 0.0, "the bar's paper reaches under the notch");
        assert_eq!(notched.bottom_bar.bottom(), 844.0);
        assert_eq!(notched.steps.top() - plain.steps.top(), NOTCH.top);
        assert_eq!(plain.tool_row.bottom() - notched.tool_row.bottom(), NOTCH.bottom);
        assert_eq!(notched.view.top() - plain.view.top(), NOTCH.top);
        assert_eq!(plain.view.bottom() - notched.view.bottom(), NOTCH.bottom);
    }
}

/// The layout, the scene's view rectangle and the projection a screen gets
/// describe the same picture: the paper the camera frames appears in the
/// middle of the free view, where the renderer draws it.
#[test]
fn layout_view_rectangle_and_projection_agree_under_insets() {
    for scale in [1.0, 2.0] {
        let mut core = dart();
        let scene = frames(&mut core, scale, NOTCH, 3);
        let layout = *core.layout().expect("a frame ran");
        let view = core.controls().get("view").expect("the view is a control").rect;
        assert_eq!(view, layout.view, "the pointer's view is the layout's");

        // The scene's rectangle is the layout's view as a share of the surface.
        let size = layout.screen.size();
        let expected = ViewRect::new(
            glam::DVec2::new(f64::from(layout.view.left() / size.x), f64::from(layout.view.top() / size.y)),
            glam::DVec2::new(f64::from(layout.view.right() / size.x), f64::from(layout.view.bottom() / size.y)),
        )
        .expect("the view is inside the window");
        assert_eq!(scene.view_rect, expected);

        // The renderer's own projection puts the camera's target in the
        // middle of that rectangle, and so does the screen's projection.
        let aspect = f64::from(size.x / size.y);
        let ndc = scene.camera.to_ndc_in(scene.camera.target, scene.view_rect, aspect).expect("in front");
        let rendered = egui::pos2(((ndc.x + 1.0) / 2.0) as f32 * size.x, ((1.0 - ndc.y) / 2.0) as f32 * size.y);
        let projection = Projection { camera: scene.camera, view_rect: scene.view_rect, screen: layout.screen };
        let told = projection.to_screen(scene.camera.target).expect("in front");
        assert!(rendered.distance(layout.view.center()) < 0.5, "{rendered:?} in {:?} at {scale}", layout.view);
        assert!(told.distance(rendered) < 1e-3, "{told:?} and {rendered:?}");

        // And back: the line of sight through that position passes the target.
        let ray = projection.ray(told);
        let along = (scene.camera.target - ray.origin).dot(ray.direction);
        assert!((ray.origin + ray.direction * along).distance(scene.camera.target) < 1e-6);
    }
}

/// Ctrl and plus is egui's shortcut for a larger interface. The layout is
/// made for the window's real size, so the shortcut is switched off.
#[test]
fn the_keyboard_does_not_zoom_the_interface() {
    let zoom_in = |core: &mut Core| {
        for key in [Key::Plus, Key::Equals, Key::Minus, Key::Plus, Key::Plus] {
            for pressed in [true, false] {
                let modifiers = Modifiers::COMMAND | Modifiers::CTRL;
                let event = Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
                let raw = egui::RawInput { events: vec![event], ..Default::default() };
                run(core, input([1280, 800], 1.0, 1.0 / 60.0, raw));
            }
        }
        (core.egui_ctx().zoom_factor(), core.egui_ctx().pixels_per_point(), core.layout().map(|layout| layout.screen))
    };
    let mut core = dart();
    let window = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 800.0));
    assert_eq!(zoom_in(&mut core), (1.0, 1.0, Some(window)));

    // The same keys do zoom where egui's shortcut is on: the test sends
    // what egui listens for.
    let mut zooming = dart();
    zooming.egui_ctx().options_mut(|options| options.zoom_with_keyboard = true);
    let (zoom, pixels_per_point, _) = zoom_in(&mut zooming);
    assert!(zoom > 1.0 && pixels_per_point > 1.0, "{zoom} {pixels_per_point}");
}

/// A screen sees at most `MAX_DT`, and never a time that is not a time.
#[test]
fn the_time_step_is_cut_and_cleaned() {
    let mut app = App::new(Origin::Preset(Preset::ClassicDart));
    app.open_probe(Probe::new(ProbeCamera::Side));
    let mut core = Core::new(app);
    for dt in [0.016, 600.0, -1.0, f64::NAN, f64::INFINITY, 0.05] {
        run(&mut core, input([1280, 800], 1.0, dt, egui::RawInput::default()));
    }
    let seen = &core.app().probe().expect("the probe is open").steps;
    assert_eq!(seen, &[0.016, MAX_DT, 0.0, 0.0, 0.0, 0.05]);
}

/// The rule by which the shell works a plane out for flight: only when one
/// waits, and only after the rest. A pointer that moves is rest; anything
/// else the player does is not.
#[test]
fn a_plane_is_worked_out_after_a_rest_and_a_moving_pointer_is_rest() {
    assert_eq!(getting_ready(false, 60.0), GettingReady::Nothing);
    assert_eq!(getting_ready(true, 0.0), GettingReady::Wait(Duration::from_secs_f64(REST_BEFORE_WORK)));
    assert_eq!(getting_ready(true, REST_BEFORE_WORK - 0.1), GettingReady::Wait(Duration::from_secs_f64(0.1)));
    assert_eq!(getting_ready(true, REST_BEFORE_WORK), GettingReady::Work);
    assert_eq!(getting_ready(true, 60.0), GettingReady::Work);

    let moved = Event::PointerMoved(egui::Pos2::new(3.0, 4.0));
    let key =
        Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    assert_eq!(Input::of(&[]), Input::None);
    assert_eq!(Input::of(&[moved.clone(), Event::PointerGone]), Input::PointerMoved);
    assert_eq!(Input::of(&[moved, key]), Input::Act);
    assert_eq!(Input::of(&[Event::Text("7".to_owned())]), Input::Act);
}

/// The ghost is a flat drawing on the picture. A fold line along its edge
/// lay under the ghost's outline; it is now drawn once more, after the
/// ghost. A scene without a ghost draws no line a second time.
#[test]
fn a_fold_line_is_drawn_above_the_ghost_that_lies_on_it() {
    use crate::screen::{Ghost, GhostTone, SceneLine};
    use crate::ui::pen::Pen;
    use egui::Shape;

    let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
    let projection = Projection { camera: HALL_CAMERA, view_rect: ViewRect::FULL, screen };
    let at = HALL_CAMERA.target;
    let corner = |x: f64, z: f64| at + DVec3::new(x, 0.0, z);
    let line = SceneLine { from: corner(-0.1, 0.0), to: corner(0.1, 0.0), pen: Pen::VALLEY };
    let ghost =
        Ghost { polygons: vec![vec![corner(-0.1, 0.0), corner(0.1, 0.0), corner(0.0, 0.1)]], tone: GhostTone::Allowed };
    // What is painted, in order: true for a stroke in the valley pen's colour.
    let painted = |scene: SceneContent| {
        let ctx = egui::Context::default();
        let raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut output = ctx.run_pass(raw, |ctx| ctx.root_ui(|ui| paint_on_view(ui, screen, &projection, &scene)));
        // No renderer takes the font texture here.
        output.textures_delta.clear();
        let valley = Pen::VALLEY.colour();
        let is_valley = |shape: &Shape| match shape {
            Shape::LineSegment { stroke, .. } => stroke.color == valley,
            Shape::Path(path) => path.stroke.color == egui::epaint::ColorMode::Solid(valley),
            _ => false,
        };
        output.shapes.iter().map(|clipped| is_valley(&clipped.shape)).collect::<Vec<bool>>()
    };
    let with_ghost = painted(SceneContent { ghost: Some(ghost), lines: vec![line], ..SceneContent::default() });
    assert!(with_ghost.len() > 1 && !with_ghost[0], "the ghost comes first: {with_ghost:?}");
    assert!(with_ghost[1..].iter().any(|&valley| valley), "then the fold line, on top of it: {with_ghost:?}");
    let without = painted(SceneContent { lines: vec![line], ..SceneContent::default() });
    assert!(without.iter().all(|&valley| !valley), "without a ghost the renderer alone draws the line");
}

/// A number field of the kit keeps its width while the player types a long
/// text into it: the text scrolls inside, and the field does not reach out
/// of its panel or card. The random player typed 300 digits.
#[test]
fn a_number_field_keeps_its_width_while_the_player_types() {
    use crate::headless::Headless;

    let mut app = App::new(Origin::Preset(Preset::ClassicDart));
    app.open_probe(Probe::new(ProbeCamera::Side));
    let mut app = Headless::with_core(Core::new(app), 1280.0, 800.0);
    let before = app.control("probe-speed-number").expect("the field shows");
    app.click("probe-speed-number").expect("the field is enabled");
    app.send([Event::Text("8".repeat(300))]);
    app.advance(0.1);
    assert!(app.texts().iter().any(|shown| shown.text.contains("88888")), "the field took the text");
    let typing = app.control("probe-speed-number").expect("the field shows");
    assert!(typing.whole.width() <= before.whole.width() + 0.5, "{before:?} became {typing:?}");
}

/// Nothing of the shell behind a screen's dialog takes input, also in the
/// frame the dialog first shows, which egui does not block yet: a press
/// and release on the top bar, the sheet's grip or a tab, or a drag on the
/// view, sent in that frame on a phone, change nothing.
#[test]
fn nothing_behind_a_screens_dialog_takes_a_press_in_its_first_frame() {
    use crate::headless::Headless;
    use crate::probe::ProbeTab;
    use crate::state::ScreenMut;
    use egui::{PointerButton, Pos2};

    let button = |at: Pos2, pressed: bool| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    for target in ["step-fold", "app-menu", "sheet-grip", "tab-drawing", "view"] {
        let mut app = App::new(Origin::Preset(Preset::ClassicDart));
        app.open_probe(Probe::new(ProbeCamera::Orbit));
        let mut app = Headless::with_core(Core::new(app), PHONE[0] as f32, PHONE[1] as f32).touch(true);
        let before = (app.core().sheet_open(), app.camera());
        let at = match target {
            "view" => app.core().layout().expect("a frame ran").view.center(),
            name => app.control(name).unwrap_or_else(|| panic!("{name} shows")).rect.center(),
        };
        match app.core_mut().app_mut().screen_mut() {
            ScreenMut::Probe(probe) => probe.asking = true,
            other => panic!("the probe is open, not {other:?}"),
        }
        // The frame that draws the question for the first time.
        let gesture = match target {
            "view" => vec![Event::PointerMoved(at), button(at, true), Event::PointerMoved(at + Vec2::new(120.0, 40.0))],
            _ => vec![Event::PointerMoved(at), button(at, true), button(at, false)],
        };
        app.send(gesture);
        // Egui measures the new dialog unseen, so its buttons show only
        // from the next frame on; the screen drew it all the same.
        assert!(app.core().controls().dialog_shown(), "{target}: the question shows");
        // Egui blocks the rest of the gesture behind the dialog only from
        // the frame after next; a drag on the view goes on in between.
        let end = if target == "view" { at + Vec2::new(240.0, 80.0) } else { at };
        app.send([Event::PointerMoved(end)]);
        app.send([button(end, false)]);
        app.advance(0.2);
        let probe = app.core().app().probe().unwrap_or_else(|| panic!("{target}: the probe is still open"));
        assert_eq!(probe.tab, ProbeTab::Values, "{target}: the tab stays");
        assert_eq!((app.core().sheet_open(), app.camera()), before, "{target}: the sheet and the camera stay");
        assert!(!app.is_visible("menu-about"), "{target}: the menu stays closed");
    }
}
