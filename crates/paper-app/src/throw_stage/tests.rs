//! Tests of the throw screen through the headless runner.

use std::sync::{Arc, Mutex};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase};
use paper_flight::{Ending, Environment, Handling, Landing, Obstacle, PHYSICS_DT, RigidState};
use paper_geom::{Angle, DQuat, DVec3};

use super::flight::{
    Airframe, FAST_STEPS_PER_FRAME, Flight, Flown, Measure, Pace, Readiness, STEPS_PER_FRAME, interval,
};
use super::phase::{Flying, Landed, Phase, SetThrow, ThrowOrigin};
use super::session::Session;
use super::settings::{Aim, Paper, ReleaseAngles, Strength, ThrowMode, ThrowSettings};
use super::{ThrowState, panels, record, text};
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::state::{ScreenMut, Stage};

mod bending;
mod edges;
mod flying;
mod fold_mark;
mod forces;
mod input;
mod landing;
mod layout;
mod pictures;
mod presses;
mod repeating;
mod report;
mod snapshots;
mod throwing;

/// Events for the next frame of the runner. The runner has no action for a
/// button, a finger or a key that stays down over several frames, which
/// is how a throw is charged; this hands egui the events for one.
#[derive(Debug, Clone, Default)]
struct Queue(Arc<Mutex<Vec<Event>>>);

impl egui::Plugin for Queue {
    fn debug_name(&self) -> &'static str {
        "input of the throw tests"
    }

    fn input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        input.events.append(&mut self.0.lock().expect("no test panics while it holds the queue"));
    }
}

/// A player at the throw screen: the headless runner, and input that lasts.
struct Player {
    app: Headless,
    queue: Queue,
}

/// The seconds of one frame of the runner.
const FRAME: f64 = 1.0 / 60.0;

impl Player {
    /// A desktop window with the Classic dart in the Throw step.
    fn desktop() -> Player {
        Player::at(Headless::new(1280.0, 800.0))
    }

    /// A phone held upright.
    fn phone() -> Player {
        Player::at(Headless::new(390.0, 844.0).scale(2.0).touch(true))
    }

    /// A phone on its side.
    fn phone_sideways() -> Player {
        Player::at(Headless::new(844.0, 390.0).scale(2.0).touch(true))
    }

    /// The Throw step of `app` with the plane's bending model there, as
    /// natively after a moment on another screen (`Core::get_ready_to_fly`):
    /// a throw flies at once, in the frame it is made.
    fn at(app: Headless) -> Player {
        let mut player = Player::at_first_sight(app);
        player.bend_now();
        player
    }

    /// Works the bending model of the plane in the hand out now, waiting
    /// for its thread, as a test may and a frame never does (D77).
    fn bend_now(&mut self) {
        if let ScreenMut::Throw { stage, .. } = self.app.core_mut().app_mut().screen_mut()
            && let Ok(session) = stage.session.as_mut()
        {
            session.airframe.bend_now();
        }
    }

    /// The Throw step of `app` as it opens, the plane's bending model still
    /// to be worked out (D73, D77).
    fn at_first_sight(mut app: Headless) -> Player {
        let queue = Queue::default();
        app.core().egui_ctx().add_plugin(queue.clone());
        app.click("step-throw").expect("the dart can be thrown");
        Player { app, queue }
    }

    /// One frame with `events`.
    fn send(&mut self, events: impl IntoIterator<Item = Event>) {
        self.queue.0.lock().expect("no test panics while it holds the queue").extend(events);
        self.app.advance(0.0);
    }

    fn button(at: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE }
    }

    /// The mouse goes to `at` and its button goes down.
    fn press(&mut self, at: Pos2) {
        self.send([Event::PointerMoved(at), Player::button(at, PointerButton::Primary, true)]);
    }

    fn release(&mut self, at: Pos2) {
        self.send([Event::PointerMoved(at), Player::button(at, PointerButton::Primary, false)]);
    }

    fn right_click(&mut self, at: Pos2) {
        self.send([Player::button(at, PointerButton::Secondary, true)]);
        self.send([Player::button(at, PointerButton::Secondary, false)]);
    }

    fn key(key: Key, pressed: bool) -> Event {
        Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }
    }

    /// One frame in which a key that is held down repeats, as the system
    /// makes it after half a second.
    fn key_repeats(&mut self, key: Key) {
        self.send([Event::Key { key, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::NONE }]);
    }

    fn key_down(&mut self, key: Key) {
        self.send([Player::key(key, true)]);
    }

    fn key_up(&mut self, key: Key) {
        self.send([Player::key(key, false)]);
    }

    fn touch(phase: TouchPhase, at: Pos2) -> Event {
        Event::Touch { device_id: TouchDeviceId(0), id: TouchId(0), phase, pos: at, force: None }
    }

    /// A finger comes down at `at`, with the pointer events a browser adds.
    fn finger_down(&mut self, at: Pos2) {
        let down = Player::button(at, PointerButton::Primary, true);
        self.send([Player::touch(TouchPhase::Start, at), Event::PointerMoved(at), down]);
    }

    fn finger_to(&mut self, at: Pos2) {
        self.send([Player::touch(TouchPhase::Move, at), Event::PointerMoved(at)]);
    }

    fn finger_up(&mut self, at: Pos2) {
        let up = Player::button(at, PointerButton::Primary, false);
        self.send([Player::touch(TouchPhase::End, at), up, Event::PointerGone]);
    }

    /// The free part of the 3D view.
    fn view(&self) -> Rect {
        self.app.control("view").expect("the view is there in every step").rect
    }

    /// A point of the view: `across` from its left edge to its right, and
    /// `up` from its bottom to its top, each from 0 to 1.
    fn in_view(&self, across: f32, up: f32) -> Pos2 {
        let view = self.view();
        Pos2::new(view.left() + view.width() * across, view.bottom() - view.height() * up)
    }

    fn session(&mut self) -> &mut Session {
        match self.app.core_mut().app_mut().screen_mut() {
            ScreenMut::Throw { stage, .. } => stage.session.as_mut().expect("the dart flies"),
            _ => panic!("the Throw step is open"),
        }
    }

    fn state(&mut self) -> &mut ThrowState {
        &mut self.app.core_mut().app_mut().throw
    }

    fn phase(&self) -> &Phase {
        match self.app.core().app().stage() {
            Stage::Throw(stage) => &stage.session.as_ref().expect("the dart flies").phase,
            _ => panic!("the Throw step is open"),
        }
    }

    fn flying(&self) -> &Flying {
        match self.phase() {
            Phase::Flying(flying) => flying,
            other => panic!("a flight is in the air, not {other:?}"),
        }
    }

    fn landed(&self) -> &Landed {
        match self.phase() {
            Phase::Landed(landed) => landed,
            other => panic!("a flight has landed, not {other:?}"),
        }
    }

    /// Throws what the exact fields say, once the screen takes presses.
    fn throw_exact(&mut self) {
        if !self.session().takes_presses() {
            self.settle();
        }
        if self.state().mode != ThrowMode::Exact {
            self.app.click("throw-exact").expect("the throw panel has the switch");
        }
        self.app.click("throw").expect("the exact values have their button");
    }

    /// Flips the switch "Paper bends" (D73), opening the section
    /// "Simulation" that holds it first if it is closed (request 186).
    fn flip_paper(&mut self) {
        if !self.app.is_visible("throw-bends") {
            self.app.click("throw-simulation").expect("the throw panel has the section");
        }
        self.app.click("throw-bends").expect("the section has the switch");
    }

    /// Skips to the end of the flight in the air. Not through the "Skip"
    /// button: a flight may be too short to click it.
    fn land(&mut self) {
        if let Phase::Flying(flying) = &mut self.session().phase {
            flying.pace = Pace::Fast;
        }
        self.until_done(20.0);
    }

    /// Turns the arrow (D118) toward `at` with the mouse: its shaft is
    /// dragged there, in a few frames, and let go. The plane stays in the
    /// open hand.
    fn aim_at(&mut self, at: Pos2) {
        let from = self.handle("throw-arrow-shaft");
        self.drag_by_mouse(from, at);
    }

    /// The mouse presses at `from`, moves to `to` in four frames and lets go.
    fn drag_by_mouse(&mut self, from: Pos2, to: Pos2) {
        self.press(from);
        for step in 1..=4 {
            self.send([Event::PointerMoved(from.lerp(to, step as f32 / 4.0))]);
        }
        self.release(to);
    }

    /// The middle of a target of the view (D117, D118): `throw-plane`,
    /// `throw-arrow-head` or `throw-arrow-shaft`.
    fn handle(&self, name: &str) -> Pos2 {
        self.app.control(name).unwrap_or_else(|| panic!("{name} takes presses")).rect.center()
    }

    /// Where the plane takes a press (D117).
    fn plane_at(&self) -> Pos2 {
        self.handle("throw-plane")
    }

    /// A point of the view well beside the plane and its arrow, where a
    /// press takes neither (D117): the first of a few places in the upper
    /// part of the view, left or right, that lies clear of all three.
    fn beside_the_plane(&self) -> Pos2 {
        let taken: Vec<Rect> = ["throw-plane", "throw-arrow-head", "throw-arrow-shaft"]
            .into_iter()
            .filter_map(|name| self.app.control(name).map(|control| control.rect.expand(control.rect.width())))
            .collect();
        [(0.85, 0.7), (0.15, 0.7), (0.85, 0.45), (0.15, 0.45)]
            .into_iter()
            .map(|(across, up)| self.in_view(across, up))
            .find(|at| taken.iter().all(|rect| !rect.contains(*at)))
            .expect("some place of the view is clear of the plane")
    }

    /// Lets the screen settle after it changed: a moment longer than a
    /// double click lasts.
    fn settle(&mut self) {
        self.app.advance(0.5);
    }

    /// Whether the way back to the screen's camera is on: the view is the
    /// player's own, and the screen takes presses.
    fn offers_the_way_back(&self) -> bool {
        self.app.control("camera-follow").is_some_and(|control| control.enabled)
    }

    /// How the plane in the hand handles.
    fn handling(&mut self) -> Handling {
        *self.session().airframe.handling()
    }

    /// A flight made by hand of the plane in the hand. See [`glide`].
    fn glide(&mut self, seconds: f64) -> Flown {
        glide(seconds, &self.handling())
    }

    /// Puts `flown` on the screen as a flight that landed a second ago,
    /// without flying it: what the screen shows of a landing then does not
    /// change with the flight model.
    fn show_landed(&mut self, flown: Flown) {
        self.put_landed(flown);
        // The camera goes to the plane.
        self.app.advance(2.5);
    }

    /// Makes `flown` the flight that landed a second ago. No frame shows
    /// it yet.
    fn put_landed(&mut self, flown: Flown) {
        self.state().log.add(flown.path(record::LINE_POINTS));
        let session = self.session();
        let origin = ThrowOrigin::Player(SetThrow::Exact(flown.thrown));
        let landed = Landed { shown_for: 1.0, ..Landed::new(flown, origin, &session.airframe) };
        session.phase = Phase::Landed(landed);
    }

    /// True if a piece of text on the screen has `words` in it.
    fn tells(&self, words: &str) -> bool {
        self.app.texts().iter().any(|shown| shown.text.contains(words))
    }

    /// The pose of the paper in the last frame.
    fn paper(&self) -> paper_render::Pose {
        self.app.scene().and_then(|scene| scene.paper.as_ref()).expect("the plane is drawn").pose
    }

    /// Where a point of the hall shows in the window, in points. `None`
    /// behind the camera.
    fn on_screen(&self, point: DVec3) -> Option<Pos2> {
        let scene = self.app.scene()?;
        let [width, height] = self.app.pixel_size().map(|pixels| pixels as f32 / self.app.pixels_per_point());
        let ndc = scene.camera.to_ndc_in(point, scene.view_rect, f64::from(width / height))?;
        Some(Pos2::new((ndc.x as f32 + 1.0) / 2.0 * width, (1.0 - ndc.y as f32) / 2.0 * height))
    }

    /// True if `point` of the hall shows in the free part of the view.
    fn sees(&self, point: DVec3) -> bool {
        self.on_screen(point).is_some_and(|at| self.view().contains(at))
    }

    /// Draws frames until the bending model of the plane in the hand is
    /// there. Natively a thread works it out, whose time no frame knows
    /// (D77), so this waits for at most a minute of the clock on the wall.
    fn until_bent(&mut self) {
        let start = std::time::Instant::now();
        while self.session().airframe.readiness() == Readiness::Waiting {
            assert!(start.elapsed().as_secs() < 60, "the bending model takes more than a minute");
            self.app.advance(FRAME);
        }
        self.app.advance(FRAME);
    }

    /// Draws frames until the screen's scan for the mark "can fold up" of
    /// the panel as it stands, with `paper`, is done: at most a minute of
    /// frames.
    fn until_marked(&mut self, paper: Paper) {
        for _ in 0..(60.0 / FRAME) as usize {
            let angles = self.state().mark_angles();
            if self.session().airframe.scanned(angles, paper) {
                self.app.advance(FRAME);
                return;
            }
            self.app.advance(FRAME);
        }
        panic!("the scan for the mark takes more than a minute of frames");
    }

    /// Lets time pass until the stage is no longer in a flight or a
    /// series, for at most `seconds`, and the screen shows the end and
    /// takes presses again.
    fn until_done(&mut self, seconds: f64) {
        let frames = (seconds / FRAME).ceil() as usize;
        for _ in 0..frames {
            if !matches!(self.phase(), Phase::Flying(_) | Phase::Series(_)) {
                // The panels draw the stage as the frame found it, egui
                // measures a new card for one frame before it shows it, and
                // the screen takes no press for a moment after it changed.
                self.settle();
                return;
            }
            self.app.advance(0.0);
        }
        panic!(
            "still {} after {seconds} s",
            if matches!(self.phase(), Phase::Flying(_)) { "flying" } else { "throwing" }
        );
    }
}

/// How far the path of `thrown` leaves the hand off the path of a throw
/// at `aim` with the same speed, in degrees: the angle between the two.
fn off_the_aim(thrown: &ThrowSettings, aim: Aim) -> f64 {
    let along = |settings: ThrowSettings| settings.params().release().velocity.normalize();
    along(*thrown).angle_between(along(aim.with(thrown.speed))).to_degrees()
}

/// A flight made by hand: released at 6 m/s and 10° up, it glides down the
/// hall, drifts a little to the right and lands after `seconds`. The report
/// on it is the one `paper-flight` writes for a plane that handles as
/// `handling` says.
fn glide(seconds: f64, handling: &Handling) -> Flown {
    let mut flown = Flown::from_states(glide_states(seconds), Some(floor_landing(seconds)), handling);
    flown.thrown = ThrowSettings { speed: 6.1, angles: ReleaseAngles::default() };
    flown
}

/// A landing on the floor where [`glide_states`] ends.
fn floor_landing(seconds: f64) -> Ending {
    let states = glide_states(seconds);
    let point = states[states.len() - 1].position;
    Ending::Landed(Landing { time: seconds, point, distance: point.x, obstacle: Obstacle::Floor })
}

/// The states of [`glide`].
fn glide_states(seconds: f64) -> Vec<RigidState> {
    let count = (seconds / interval()).round() as usize;
    let fall = 2.0 * (1.8 + seconds) / (seconds * seconds);
    (0..=count)
        .map(|index| {
            let time = index as f64 * interval();
            let velocity = DVec3::new(6.0, 1.0 - fall * time, 0.2);
            let position = DVec3::new(6.0 * time, 1.8 + time - fall * time * time / 2.0, 0.2 * time);
            let climb = velocity.y.atan2(velocity.x);
            let orientation = DQuat::from_rotation_z(climb + 0.08);
            RigidState { position, velocity, orientation, angular_velocity: DVec3::ZERO }
        })
        .collect()
}

/// Prints what every plane of the gallery does with the three marked
/// strengths, as the flight report names it and as the card words it, and
/// what the plane and a physics step cost. Not a check: run it with
/// `--ignored --nocapture` to judge the words, the defaults and the budget.
#[test]
#[ignore = "prints a table for a person to read"]
fn the_flights_of_the_gallery_planes_are_printed() {
    for origin in Origin::all() {
        let plane = Plane::new(origin);
        let Ok(ready) = plane.flight_ready() else {
            println!("{:<16} cannot be thrown", origin.id());
            continue;
        };
        let start = std::time::Instant::now();
        let mut airframe = Airframe::new(ready.geometry(), &Environment::default()).expect("a plane has paper");
        let modelled = start.elapsed().as_secs_f64() * 1e3;
        let start = std::time::Instant::now();
        airframe.stiffen();
        let stiffened = start.elapsed().as_secs_f64() * 1e3;
        println!("{:<16} model and handling {modelled:.1} ms, stiffness {stiffened:.1} ms", origin.id());
        println!("{:<16} {}", "", text::speeds(airframe.handling(), Paper::Stiff));
        println!("{:<16} {}", "", text::verdict(airframe.handling().balance.verdict()));
        airframe.bend_now();
        for strength in Strength::ALL {
            let thrown = ThrowSettings { speed: strength.speed(), angles: ReleaseAngles::default() };
            let mut flight = Flight::start(&airframe, thrown, Environment::default(), Paper::Stiff, Measure::Bend)
                .expect("the bending model is worked out")
                .expect("inside the hall");
            let start = std::time::Instant::now();
            let mut steps = 0;
            let end = loop {
                let (ran, end) = flight.run(FAST_STEPS_PER_FRAME);
                steps += ran;
                if let Some(end) = end {
                    break end;
                }
            };
            let each = start.elapsed().as_secs_f64() / steps.max(1) as f64;
            let flown = flight.flown(end);
            let report = flown.report();
            let events: Vec<String> = report.events.iter().map(text::event_at).collect();
            println!(
                "{:<16} {:>4.0} m/s | {:>6.1} m | {:>5.1} s | {:<34} | {:<52} | {:?} | {} | step {:.1} µs, frame {:.1} ms, fast frame {:.1} ms",
                origin.id(),
                thrown.speed,
                report.numbers.distance,
                report.numbers.time_aloft,
                text::sentence(&report.class),
                report.tip.as_ref().map(text::tip).unwrap_or_default(),
                report.class,
                events.join("; "),
                each * 1e6,
                each * STEPS_PER_FRAME as f64 * 1e3,
                each * FAST_STEPS_PER_FRAME as f64 * 1e3,
            );
        }
    }
}

/// Prints, for every plane of the gallery, how long its bending model takes
/// to work out; the mark "can fold up" of both papers for a casual throw,
/// with what its search costs, and at other angles upward; and its throws at
/// 5, 10, 15 and 20 m/s with stiff and with bending paper as the screen
/// flies them (D73, D68): what the card says, how far a part bent, and what
/// a second of the flight costs. Not a check: run it with `--ignored
/// --nocapture` in a release build to measure.
#[test]
#[ignore = "prints a table for a person to read"]
fn the_bending_of_the_gallery_planes_is_printed() {
    let environment = Environment::default();
    let rounded = |speed: Option<f64>| speed.map_or_else(|| "none".to_owned(), |speed| format!("{speed:.1}"));
    for origin in Origin::all() {
        let plane = Plane::new(origin);
        let Ok(ready) = plane.flight_ready() else { continue };
        let mut airframe = Airframe::new(ready.geometry(), &environment).expect("a plane has paper");
        airframe.stiffen();
        let start = std::time::Instant::now();
        airframe.bend_now();
        let paper = airframe.flies(Paper::Bending);
        let prepared = start.elapsed().as_secs_f64() * 1e3;
        let mut marks = Vec::new();
        for paper in [Paper::Stiff, Paper::Bending] {
            let angles = ReleaseAngles::default();
            let start = std::time::Instant::now();
            let frames =
                std::iter::from_fn(|| airframe.search_folds(angles, paper, &environment).then_some(())).count();
            let cost = start.elapsed().as_secs_f64() * 1e3;
            let mark = rounded(airframe.can_fold_from(angles, paper));
            marks.push(format!("{paper:?} {mark} m/s ({} frames, {cost:.0} ms)", frames + 1));
        }
        println!(
            "{:<16} bending model {prepared:.0} ms, flies {paper:?}; can fold up: {}",
            origin.id(),
            marks.join(", ")
        );
        for elevation in [0.0, 20.0, 30.0, 45.0] {
            let angles = ReleaseAngles { elevation: Angle::from_degrees(elevation), ..ReleaseAngles::default() };
            let marks: Vec<String> = [Paper::Stiff, Paper::Bending]
                .into_iter()
                .map(|paper| {
                    while airframe.search_folds(angles, paper, &environment) {}
                    format!("{paper:?} {}", rounded(airframe.can_fold_from(angles, paper)))
                })
                .collect();
            println!("{:<16} {elevation:>2.0}° up: can fold up {}", "", marks.join(", "));
        }
        for speed in [5.0, 10.0, 15.0, 20.0] {
            for paper in [Paper::Stiff, Paper::Bending] {
                let thrown = ThrowSettings { speed, angles: ReleaseAngles::default() };
                let mut flight = Flight::start(&airframe, thrown, environment, paper, Measure::Bend)
                    .expect("the bending model is worked out")
                    .expect("inside the hall");
                let start = std::time::Instant::now();
                let end = loop {
                    if let (_, Some(end)) = flight.run(FAST_STEPS_PER_FRAME) {
                        break end;
                    }
                };
                let cost = start.elapsed().as_secs_f64();
                let flown = flight.flown(end);
                println!(
                    "{:<16} {speed:>4.0} m/s {:<8} | {:>5.1} m | {:>4.1} s | bent {:>5} | {:<52} | {:.3} s per s of flight",
                    "",
                    format!("{paper:?}"),
                    flown.report().numbers.distance,
                    flown.duration(),
                    flown.bend().map_or_else(|| "–".to_owned(), |bent| format!("{:.0}°", bent.largest().degrees())),
                    panels::told(&flown),
                    cost / flown.duration().max(PHYSICS_DT),
                );
            }
        }
    }
}
