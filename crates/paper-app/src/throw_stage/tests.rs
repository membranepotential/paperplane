//! Tests of the throw screen through the headless runner.

use std::sync::{Arc, Mutex};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, TouchDeviceId, TouchId, TouchPhase};
use paper_flight::{Environment, Landing, Obstacle, RigidState};
use paper_geom::{DQuat, DVec3};

use super::classify::{FlightClass, classify};
use super::flight::{Airframe, End, FAST_STEPS_PER_FRAME, Flight, Flown, Pace, STEPS_PER_FRAME, interval};
use super::settings::{ReleaseAngles, Strength, ThrowMode, ThrowSettings};
use super::{Flying, Landed, Phase, Session, ThrowOrigin, ThrowState, record};
use crate::headless::Headless;
use crate::plane::{Origin, Plane};
use crate::state::{ScreenMut, Stage};

mod edges;
mod flying;
mod pictures;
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

    fn at(mut app: Headless) -> Player {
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

    /// Throws what the exact fields say.
    fn throw_exact(&mut self) {
        if self.state().mode != ThrowMode::Exact {
            self.app.click("throw-exact").expect("the throw panel has the switch");
        }
        self.app.click("throw").expect("the exact values have their button");
    }

    /// Skips to the end of the flight in the air. Not through the "Skip"
    /// button: a flight may be too short to click it.
    fn land(&mut self) {
        if let Phase::Flying(flying) = &mut self.session().phase {
            flying.pace = Pace::Fast;
        }
        self.until_done(20.0);
    }

    /// Puts `flown` on the screen as a flight that has just landed, without
    /// flying it: what the screen shows of a landing then does not change
    /// with the flight model.
    fn show_landed(&mut self, flown: Flown, class: FlightClass) {
        self.state().log.add(flown.path(record::LINE_POINTS));
        self.session().phase = Phase::Landed(Landed { flown, class, origin: ThrowOrigin::Exact, shown_for: 1.0 });
        // The camera goes to the plane.
        self.app.advance(2.5);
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

    /// Lets time pass until the stage is no longer in a flight or a
    /// series, for at most `seconds`, and the screen shows the end.
    fn until_done(&mut self, seconds: f64) {
        let frames = (seconds / FRAME).ceil() as usize;
        for _ in 0..frames {
            if !matches!(self.phase(), Phase::Flying(_) | Phase::Series(_)) {
                // The panels draw the stage as the frame found it, and egui
                // measures a new card for one frame before it shows it.
                self.app.advance(0.0);
                self.app.advance(0.0);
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

/// A flight made by hand: released at 6 m/s and 10° up, it glides down the
/// hall, drifts a little to the right and lands after `seconds`.
fn glide(seconds: f64) -> Flown {
    let count = (seconds / interval()).round() as usize;
    let fall = 2.0 * (1.8 + seconds) / (seconds * seconds);
    let states: Vec<RigidState> = (0..=count)
        .map(|index| {
            let time = index as f64 * interval();
            let velocity = DVec3::new(6.0, 1.0 - fall * time, 0.2);
            let position = DVec3::new(6.0 * time, 1.8 + time - fall * time * time / 2.0, 0.2 * time);
            let climb = velocity.y.atan2(velocity.x);
            let orientation = DQuat::from_rotation_z(climb + 0.08);
            RigidState { position, velocity, orientation, angular_velocity: DVec3::ZERO }
        })
        .collect();
    let point = states[count].position;
    let landing = Landing { time: seconds, point, distance: point.x, obstacle: Obstacle::Floor };
    let mut flown = Flown::from_states(states, End::Touched(landing));
    flown.thrown = ThrowSettings { speed: 6.1, angles: ReleaseAngles::default() };
    flown
}

/// Prints what every plane of the gallery does with the three marked
/// strengths, and what a physics step costs for it. Not a check: run it
/// with `--ignored --nocapture` to judge the defaults and the budget.
#[test]
#[ignore = "prints a table for a person to read"]
fn the_flights_of_the_gallery_planes_are_printed() {
    for origin in Origin::all() {
        let plane = Plane::new(origin);
        let Ok(ready) = plane.flight_ready() else {
            println!("{:<22} cannot be thrown", origin.id());
            continue;
        };
        let start = std::time::Instant::now();
        let model = Airframe::new(ready.geometry()).expect("a plane that folds has paper");
        println!("{:<22} is ready to fly after {:.1} ms", origin.id(), start.elapsed().as_secs_f64() * 1e3);
        for strength in Strength::ALL {
            let thrown = ThrowSettings { speed: strength.speed(), angles: ReleaseAngles::default() };
            let mut flight = Flight::start(&model, thrown, Environment::default()).expect("inside the hall");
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
            let last = flown.last().velocity;
            let down = (-last.y).atan2(last.with_y(0.0).length()).to_degrees();
            let highest = flown.states().map(|(_, state)| state.position.y).fold(0.0, f64::max);
            let landed = match end {
                End::Touched(landing) => format!("{:>6.1} m on the {:?}", landing.distance, landing.obstacle),
                End::CutOff => "still flying".to_owned(),
                End::FoldedUp => format!("{:>6.1} m, folded up", flown.last().position.x),
            };
            println!(
                "{:<22} {:>4.0} m/s: {landed:<24} {:>5.1} s  {:<16} ends {down:>3.0}° down at {:>4.1} m/s, top {highest:>4.1} m, step {:>5.1} µs, frame {:>4.1} ms, fast frame {:>5.1} ms",
                origin.id(),
                thrown.speed,
                flown.duration(),
                format!("{:?}", classify(&flown)),
                last.length(),
                each * 1e6,
                each * STEPS_PER_FRAME as f64 * 1e3,
                each * FAST_STEPS_PER_FRAME as f64 * 1e3,
            );
        }
    }
}
