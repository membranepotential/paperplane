//! Tests of the fold screen through the headless runner: a player who
//! points at the paper and presses the screen's own buttons.

use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase};
use paper_fold::{FoldProgram, Packet, PaperPoint, PlaneGeometry};
use paper_geom::{DVec2, DVec3};

use super::bench::Bench;
use super::folding::exaggeration;
use super::shaping::SHAPE_SPOT;
use super::{Action, FoldState, FoldTool, Kind, orient};
use crate::core::Core;
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::screen::WORK_SPOT;
use crate::state::{App, FoldView, Stage};

mod aligning;
mod broken;
mod carrying;
mod dialogs;
mod editing;
mod folding;
mod handles;
mod journaled;
mod moves;
mod phone;
mod pictures;
mod presets;
mod refusals;
mod review;
mod room;
mod second_review;
mod shaping;
mod snapshots;
mod squash;
mod third_review;
mod zero_fighter;

/// Events for the next frame of the runner. The runner has no action for a
/// button or a finger that stays down over several frames, which is how a
/// point is dragged onto another; this hands egui the events for one.
#[derive(Debug, Clone, Default)]
struct Queue(Arc<Mutex<Vec<Event>>>);

impl egui::Plugin for Queue {
    fn debug_name(&self) -> &'static str {
        "input of the fold tests"
    }

    fn input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.events.append(&mut self.0.lock().expect("no test panics while it holds the queue"));
    }
}

/// What the player points with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Device {
    Mouse,
    Finger,
}

/// A player at the fold screen: the headless runner, and input that lasts.
struct Player {
    app: Headless,
    queue: Queue,
    device: Device,
}

impl Player {
    /// A desktop window with `origin` in the Fold step.
    fn desktop(origin: Origin) -> Player {
        Player::with(Headless::with_core(Core::new(App::new(origin)), 1280.0, 800.0), Device::Mouse)
    }

    /// A phone held upright.
    fn phone(origin: Origin) -> Player {
        Player::phone_of(origin, 390.0, 844.0)
    }

    fn phone_of(origin: Origin, width: f32, height: f32) -> Player {
        let app = Headless::with_core(Core::new(App::new(origin)), width, height).scale(2.0).touch(true);
        Player::with(app, Device::Finger)
    }

    fn with(app: Headless, device: Device) -> Player {
        let queue = Queue::default();
        app.core().egui_ctx().add_plugin(queue.clone());
        Player { app, queue, device }
    }

    /// One frame with `events`.
    fn send(&mut self, events: impl IntoIterator<Item = Event>) {
        self.queue.0.lock().expect("no test panics while it holds the queue").extend(events);
        self.app.advance(0.0);
    }

    fn button(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn touch(phase: TouchPhase, at: Pos2) -> Event {
        Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase, pos: at, force: None }
    }

    /// The mouse button or the finger goes down at `at`.
    fn down(&mut self, at: Pos2) {
        match self.device {
            Device::Mouse => self.send([Event::PointerMoved(at), Player::button(at, true)]),
            Device::Finger => {
                self.send([Player::touch(TouchPhase::Start, at), Event::PointerMoved(at), Player::button(at, true)]);
            }
        }
    }

    /// The pointer moves to `at`, down or not.
    fn to(&mut self, at: Pos2) {
        match self.device {
            Device::Mouse => self.send([Event::PointerMoved(at)]),
            Device::Finger => self.send([Player::touch(TouchPhase::Move, at), Event::PointerMoved(at)]),
        }
    }

    fn up(&mut self, at: Pos2) {
        match self.device {
            Device::Mouse => self.send([Event::PointerMoved(at), Player::button(at, false)]),
            Device::Finger => {
                self.send([Player::touch(TouchPhase::End, at), Player::button(at, false), Event::PointerGone]);
            }
        }
    }

    /// Press at `from`, move to `to` over a few frames, and let go there.
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.down(from);
        for share in [0.25, 0.5, 0.75, 1.0] {
            self.to(from + (to - from) * share);
        }
        self.up(to);
    }

    /// Press and let go at one place.
    fn click_at(&mut self, at: Pos2) {
        self.down(at);
        self.up(at);
    }

    fn key(&mut self, key: Key) {
        self.key_with(Modifiers::NONE, key);
    }

    /// A key pressed while `modifiers` are held, such as Ctrl+Z.
    fn key_with(&mut self, modifiers: Modifiers, key: Key) {
        for pressed in [true, false] {
            self.send([Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
    }

    /// Types a number into the field called `name`: a click on it, the
    /// digits in place of what it held, and Enter.
    fn type_into(&mut self, name: &str, text: &str) {
        self.push(name);
        self.key_with(Modifiers::COMMAND, Key::A);
        self.send([Event::Text(text.to_owned())]);
        self.key(Key::Enter);
        self.app.advance(0.0);
    }

    /// Whether the control called `name` shows and takes a press.
    fn can_press(&self, name: &str) -> bool {
        self.app.control(name).is_some_and(|control| control.enabled)
    }

    /// Presses the control called `name`, as this player's device does.
    fn push(&mut self, name: &str) {
        let pushed = match self.device {
            Device::Mouse => self.app.click(name),
            Device::Finger => self.app.tap(name),
        };
        pushed.unwrap_or_else(|error| panic!("{name} can be pressed: {error:?}"));
    }

    /// Lets a fold turn into place.
    fn settle(&mut self) {
        self.app.advance(0.6);
    }

    fn state(&self) -> &FoldState {
        &self.app.core().app().fold
    }

    fn plane(&self) -> &Plane {
        &self.app.core().app().plane
    }

    fn program(&self) -> &FoldProgram {
        self.plane().program()
    }

    fn action(&self) -> &Action {
        &self.state().action
    }

    /// The number of steps of the paper in the view.
    fn shown(&self) -> usize {
        self.state().progress.steps(self.plane().folded_steps())
    }

    fn shaping(&self) -> bool {
        matches!(self.app.core().app().stage(), Stage::Fold(FoldView::Shaped))
    }

    /// The flat packet: the one shown in the Fold step, the finished one,
    /// which a bend line is defined on, in the Shape step.
    fn packet(&self) -> &Packet {
        if self.shaping() { self.plane().packet() } else { self.plane().packet_after(self.shown()) }
    }

    fn flat(&self) -> &Arc<PlaneGeometry> {
        self.plane().flat_after(self.shown()).expect("the packet lies flat")
    }

    /// The free part of the 3D view.
    fn view(&self) -> Rect {
        self.app.control("view").expect("the view is there in every step").rect
    }

    /// Where a point of the screen's own frame shows in the window, in points.
    fn window(&self, point: DVec3) -> Pos2 {
        let scene = self.app.scene().expect("a frame ran");
        // The shell shows the screen's floor on the work surface of the setting.
        let shift = scene.setting.work_surface().map_or(DVec3::ZERO, |surface| surface - WORK_SPOT);
        let [width, height] = self.app.pixel_size().map(|pixels| pixels as f32 / self.app.pixels_per_point());
        let ndc = scene
            .camera
            .to_ndc_in(point + shift, scene.view_rect, f64::from(width / height))
            .expect("the paper lies before the camera");
        Pos2::new((ndc.x as f32 + 1.0) / 2.0 * width, (1.0 - ndc.y as f32) / 2.0 * height)
    }

    /// Where a place of the flat packet shows in the window, in the Fold step.
    fn at_place(&self, on_packet: DVec2) -> Pos2 {
        assert!(!self.shaping(), "the Shape step shows the plane in its shape: use `at`");
        let (packet, flat) = (self.packet(), self.flat());
        let bench = Bench::new(WORK_SPOT, packet, Some(flat), exaggeration(flat)).seen_from(self.state().side);
        self.window(bench.to_world(on_packet))
    }

    /// Where a point of the sheet shows in the window: on the flat packet
    /// in the Fold step, on the plane in its shape in the Shape step (D114).
    fn at(&self, x: f64, y: f64) -> Pos2 {
        let point = DVec2::new(x, y);
        if self.shaping() {
            let shown = self.plane().flight_ready().map(|ready| Arc::clone(ready.geometry()));
            let shown = shown.ok().or_else(|| self.plane().flat().cloned()).expect("the Shape step shows paper");
            let place = orient::on_plane(shown.panels(), point).expect("the point lies on the plane");
            return self.window(SHAPE_SPOT + place);
        }
        let place = self.packet().locate(PaperPoint(point)).expect("the point lies on the sheet");
        self.at_place(place)
    }

    /// The middle between two points of the sheet, in the window: where to
    /// take hold of the edge between them.
    fn between(&self, from: (f64, f64), to: (f64, f64)) -> Pos2 {
        let (from, to) = (self.at(from.0, from.1), self.at(to.0, to.1));
        from + (to - from) / 2.0
    }

    /// Chooses a tool of the Fold step: in the tool row of a wide window,
    /// the advanced ones from the list of "Advanced" (D112); in the list
    /// the row opens on a phone.
    fn tool(&mut self, tool: FoldTool) {
        if self.app.control("tool-menu").is_some() {
            self.push("tool-menu");
            let at = FoldTool::ALL.iter().position(|&this| this == tool).expect("every tool is listed");
            self.push(&format!("tool-choice-{at}"));
        } else if tool.is_advanced() {
            self.push("tool-advanced");
            let at = FoldTool::ADVANCED.iter().position(|&this| this == tool).expect("every advanced tool is listed");
            self.push(&format!("advanced-choice-{at}"));
        } else {
            let name = tool.test_id();
            self.push(name.as_str());
        }
        assert_eq!(self.state().tool, tool);
    }

    /// Chooses what a fold line makes.
    fn kind(&mut self, kind: Kind) {
        if self.app.control("kind-menu").is_some() {
            self.push("kind-menu");
            let at = Kind::ALL.iter().position(|&this| this == kind).expect("every kind is listed");
            self.push(&format!("kind-choice-{at}"));
        } else {
            self.push(match kind {
                Kind::Valley => "direction-valley",
                Kind::Mountain => "direction-mountain",
                Kind::Crease => "direction-crease",
            });
        }
        assert_eq!(self.state().kind, kind);
    }

    /// Sets the slider called `name` to `value` by a press on its rail.
    fn slide(&mut self, name: &str, value: f64, range: RangeInclusive<f64>) {
        let rail = self.app.control(name).unwrap_or_else(|| panic!("the slider {name} shows")).rect;
        // egui keeps the handle inside the rail: the value runs from half a
        // handle inside the left end to half a handle inside the right.
        let handle = rail.height() / 2.5
            * match self.app.core().egui_ctx().global_style().visuals.handle_shape {
                egui::style::HandleShape::Circle => 1.0,
                egui::style::HandleShape::Rect { aspect_ratio } => aspect_ratio,
            };
        let share = ((value - range.start()) / (range.end() - range.start())) as f32;
        // The ends of the range are pressed near the ends of the rail, as a
        // player does who wants all of it.
        let x = if share <= 0.0 {
            rail.left() + 3.0
        } else if share >= 1.0 {
            rail.right() - 3.0
        } else {
            rail.left() + handle + (rail.width() - 2.0 * handle) * share
        };
        // The pointer rests on the rail before it presses: egui rounds the
        // value of a slider to a rounder number the faster the pointer
        // moves, and a pointer that has just crossed the window is fast.
        let at = Pos2::new(x, rail.center().y);
        self.to(at);
        self.app.advance(0.3);
        self.click_at(at);
        self.app.advance(0.1);
    }

    /// Brings the sliders of the Shape step into reach: they are beside the
    /// view in a wide window, in the sheet on a phone.
    fn show_shape_controls(&mut self) {
        if self.device == Device::Finger && !self.app.core().sheet_open() {
            self.push("tab-steps");
            self.app.advance(0.5);
            assert!(self.app.core().sheet_open(), "a tap on a tab opens the sheet");
        }
    }

    /// Pulls the sheet of a phone off the view again: down where it stands
    /// on the bottom of an upright phone, up where it hangs from the top
    /// bar of a phone on its side. The grip is at the edge it is pulled by.
    fn close_the_sheet(&mut self) {
        if self.device == Device::Finger && self.app.core().sheet_open() {
            let grip = self.app.control("sheet-grip").expect("the open sheet has a grip").rect.center();
            let body = self.app.control("sheet-body").expect("the open sheet has a body").rect.center();
            let away = if grip.y > body.y { -300.0 } else { 300.0 };
            self.app.touch_drag(grip, grip + egui::vec2(0.0, away));
            self.app.advance(0.5);
            assert!(!self.app.core().sheet_open(), "a pull on the grip closes the sheet");
        }
    }

    /// The plane of a fold program, opened in the Fold step in place of
    /// the one in the window.
    fn open(&mut self, program: FoldProgram) {
        let app = self.app.core_mut().app_mut();
        app.plane.set_program(program);
        app.fold.plane_replaced();
        self.app.advance(0.0);
    }
}

/// The corners of two shaped planes lie on each other within `tolerance`
/// metres, once the second is moved by `shift`. The panels are matched by
/// their place on the sheet.
fn same_panels(mine: &PlaneGeometry, theirs: &PlaneGeometry, shift: DVec3, tolerance: f64) -> Result<(), String> {
    if mine.panels().len() != theirs.panels().len() {
        return Err(format!("{} panels against {}", mine.panels().len(), theirs.panels().len()));
    }
    let middle = |points: &[DVec2]| points.iter().sum::<DVec2>() / points.len() as f64;
    for panel in mine.panels() {
        // The panels of a plane share the sheet between them, so the middle
        // of a panel on the sheet names it.
        let on_sheet = middle(panel.paper_points());
        let apart = |other: &&paper_fold::Panel| middle(other.paper_points()).distance(on_sheet);
        let partner = theirs.panels().iter().min_by(|a, b| apart(a).total_cmp(&apart(b))).expect("a plane has panels");
        if middle(partner.paper_points()).distance(on_sheet) > tolerance {
            return Err(format!("no panel around {on_sheet} of the sheet"));
        }
        for corner in panel.outline() {
            let nearest =
                partner.outline().iter().map(|other| (*other + shift).distance(*corner)).fold(f64::INFINITY, f64::min);
            if nearest > tolerance {
                return Err(format!("a corner at {corner} lies {nearest} m from the nearest of its panel"));
            }
        }
    }
    Ok(())
}

/// Two packets are the same paper folded the same way: every facet of the
/// first has one of the second that covers the same part of the sheet and
/// lies at the same place, within `tolerance` metres.
fn same_packet(mine: &Packet, theirs: &Packet, tolerance: f64) -> Result<(), String> {
    if mine.facets().len() != theirs.facets().len() {
        return Err(format!("{} facets against {}", mine.facets().len(), theirs.facets().len()));
    }
    for facet in mine.facets() {
        let on_sheet = facet.outline.centroid();
        let apart = |other: &&paper_fold::Facet| other.outline.centroid().distance(on_sheet);
        let partner = theirs.facets().iter().min_by(|a, b| apart(a).total_cmp(&apart(b))).expect("a packet has facets");
        if apart(&partner) > tolerance || (partner.outline.area() - facet.outline.area()).abs() > tolerance * 0.3 {
            return Err(format!("no facet around {on_sheet} of the sheet"));
        }
        let moved = partner.packet_outline().centroid().distance(facet.packet_outline().centroid());
        if moved > tolerance {
            return Err(format!("the facet around {on_sheet} of the sheet lies {moved} m away"));
        }
    }
    Ok(())
}

/// How far the second plane's frame lies from the first's: the difference
/// of the centres of mass.
fn frame_shift(mine: &PlaneGeometry, theirs: &PlaneGeometry) -> DVec3 {
    let centre = |geometry: &PlaneGeometry| super::panels::centre_of_mass(geometry).expect("the plane has mass");
    centre(mine) - centre(theirs)
}

/// The classic dart with the bends `folding::shape_the_dart` makes: the rear corner
/// of each wing, 40 mm along the trailing edge and 15 mm along the tip, up
/// by 4°. The preset's own trim bend is another one and changes with the
/// flight model; these tests are about the screen.
pub(crate) fn dart_with_bent_corners() -> paper_fold::FoldProgram {
    use paper_fold::{Bend, Direction, FlapChoice, LineSpec, PaperPoint, Preset};
    use paper_geom::{Angle, DVec2};
    let mut dart = Preset::ClassicDart.program();
    let corner = |from: (f64, f64), to: (f64, f64), direction, flap| Bend {
        line: LineSpec::Through(PaperPoint(DVec2::new(from.0, from.1)), PaperPoint(DVec2::new(to.0, to.1))),
        direction,
        angle: Angle::from_degrees(4.0),
        flaps: FlapChoice::Only(vec![flap]),
    };
    dart.shape.bends = vec![
        corner((0.04, 0.0), (0.0, 0.015), Direction::Valley, 0),
        corner((0.17, 0.0), (0.21, 0.015), Direction::Mountain, 1),
    ];
    dart
}
