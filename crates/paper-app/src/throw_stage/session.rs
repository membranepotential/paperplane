//! One visit to the Throw step with a plane that can fly: the frame in
//! order (`Session::show`), the transitions of the phase by time and input
//! (`Session::advance`) and by the panels' commands (`Session::obey`), and
//! the throws they start. Drawing is not here: the panels draw from the
//! session, and `scene` builds the 3D view from it.

use egui::{Pos2, Rect, Ui, Vec2};
use paper_flight::{Environment, PHYSICS_DT};
use paper_geom::DVec3;
use paper_render::{Camera, Pose};

use super::camera::{Follow, OwnView};
use super::controls::Controls;
use super::flight::{Airframe, FAST_STEPS_PER_FRAME, Flight, Pace, Readiness, STEPS_PER_FRAME};
use super::panels::Command;
use super::phase::{
    Aiming, Card, Charging, Flying, Hand, Landed, Phase, Replay, Series, SeriesDone, SeriesThrow, ThrowOrigin, Trigger,
};
use super::settings::{Charge, Gauge, Paper, ReleaseAngles, ThrowMode, ThrowSettings, aim, released, scattered};
use super::{
    LANDED_GUARD, SERIES_LINE_POINTS, SERIES_THROWS, SETTLE, SKIP_GUARD, SLOW_MOTION, ThrowState, ThrowTab, aspect,
    hud, mark_angles, panels, record, release_point, series_budget,
};
use crate::plane::FlightReady;
use crate::screen::{Pointer, Request, ScreenFrame, ScreenOutput};
use crate::ui::theme::Metrics;
use crate::ui::widgets;
use crate::view::Bounds;

/// One visit to the Throw step with a plane that can fly.
#[derive(Debug, Clone)]
pub(super) struct Session {
    pub(super) airframe: Airframe,
    pub(super) environment: Environment,
    /// The radius of a sphere around the plane, for the cameras.
    pub(super) radius: f64,
    pub(super) phase: Phase,
    pub(super) look: Look,
    /// The following camera. `None` until it next shows a flight: it then
    /// starts from the picture on screen.
    pub(super) chase: Option<Follow>,
    /// The following camera jumps to the plane in the next frame instead of
    /// flying there: the replay shows another moment of the flight.
    pub(super) cut: bool,
    /// Where the card over the view stood in the last frame.
    pub(super) card: Option<Rect>,
    /// Seconds for which the screen still asks for frames. See [`SETTLE`].
    pub(super) settle: f64,
    /// The physics steps a frame of a series runs. See [`series_budget`].
    pub(super) series_steps: usize,
    /// A frame of this visit has been shown.
    pub(super) shown: bool,
}

/// Who places the camera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Look {
    /// The screen: the view of the hand, the camera that follows the
    /// flight, the view of a series.
    Staged,
    /// The player, since they turned, zoomed or moved the view. It lasts
    /// until the plane is back in the hand, a new flight starts, or the
    /// player asks for the screen's camera again.
    Own {
        view: OwnView,
        /// The player took the view over in this frame: the shell's orbit
        /// camera starts anew with it.
        anew: bool,
    },
}

impl Session {
    /// The charge gauge of the plane in the hand.
    pub(super) fn gauge(&self) -> Gauge {
        Gauge::for_plane(self.airframe.handling().throw_speeds().as_ref())
    }

    /// The release speed above which a throw at `angles` can fold the plane
    /// up in the hall, with the switch "Paper bends" at `paper`
    /// ([`Airframe::folds_above`]).
    pub(super) fn folds_above(&self, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
        self.airframe.folds_above(angles, paper)
    }

    pub(super) fn new(airframe: Airframe, environment: Environment, plane: &FlightReady) -> Session {
        let radius = Bounds::of(plane.geometry(), Pose::at(DVec3::ZERO)).map_or(0.0, |bounds| bounds.radius);
        Session {
            airframe,
            environment,
            radius,
            phase: Phase::default(),
            look: Look::Staged,
            chase: None,
            cut: false,
            card: None,
            settle: 0.0,
            series_steps: FAST_STEPS_PER_FRAME,
            shown: false,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        frame: &ScreenFrame<'_, ThrowTab>,
        plane: &FlightReady,
        state: &mut ThrowState,
    ) -> ScreenOutput {
        let metrics = widgets::metrics(ui);
        let controls = Controls::read(ui, frame);
        let on_screen = frame.view.projection.camera;
        self.advance(state, &controls, frame.dt, &on_screen, metrics);
        let shown = panels::show(ui, frame, self, state, metrics.touch);
        self.card = shown.card;
        let request = shown.command.and_then(|command| self.obey(command, state, &on_screen));

        if let Phase::Aiming(Aiming { hand: Hand::Charging(charging), .. }) = &self.phase {
            let hand = frame.view.to_screen(release_point()).unwrap_or(frame.view.rect.center());
            let (at, above) = match charging.by {
                Trigger::Pointer => (controls.pointer.unwrap_or(hand), metrics.touch),
                Trigger::Key => (hand, false),
            };
            // The plane in the hand and the start of its arc stay in sight.
            let reach = frame.view.to_screen(release_point() + DVec3::Y * self.radius);
            let keep_free = reach.map(|reach| Rect::from_center_size(hand, Vec2::splat(2.0 * hand.distance(reach))));
            let speeds = self.airframe.handling().throw_speeds();
            let folds = self.folds_above(mark_angles(state), state.paper);
            let place = hud::gauge_rect(at, above, frame.view.rect, keep_free);
            hud::charge_gauge(ui, place, Charge::after(charging.held), self.gauge(), speeds, folds);
            if charging.by == Trigger::Pointer {
                let field = hud::cancel_rect(frame.view.rect, metrics);
                let calls_off = |at: Pos2| field.contains(at) || !frame.view.rect.contains(at);
                hud::cancel_field(ui, field, controls.pointer.is_some_and(calls_off));
            }
        }

        let scene = self.scene(plane, state);
        let camera = self.film(frame.dt, frame.view.rect, &on_screen);
        let pointer = self.pointer(state.mode);

        // How stiff the plane is takes the longest to work out, so the
        // first frame of a visit is drawn without it and asks for a second.
        // How it bends, which both papers need for their rule of folding up
        // (D68), is worked out from the second frame on, beside the frames
        // that follow (D73).
        let mut waits = !self.airframe.is_stiffened() || self.airframe.readiness() == Readiness::Waiting;
        if self.shown {
            self.airframe.stiffen();
            self.airframe.prepare_bending(frame.dt);
        }
        // The mark "can fold up" is searched for in the frames in which no
        // flight is computed.
        let quiet = !matches!(self.phase, Phase::Flying(_) | Phase::Series(_));
        if quiet {
            waits |= self.airframe.search_folds(mark_angles(state), state.paper, &self.environment);
        }
        self.shown = true;
        state.airframes.keep(&self.airframe);
        ScreenOutput { scene, camera, pointer, animating: self.animating() || waits, request }
    }

    /// One frame of the stage: what the player did on the view and with
    /// the keys, and `dt` seconds.
    pub(super) fn advance(
        &mut self,
        state: &mut ThrowState,
        controls: &Controls,
        dt: f64,
        on_screen: &Camera,
        metrics: Metrics,
    ) {
        self.settle = (self.settle - dt).max(0.0);
        self.take_over(controls, state.mode, on_screen);
        self.phase = match std::mem::take(&mut self.phase) {
            Phase::Aiming(aiming) => {
                let cancel_field = hud::cancel_rect(controls.view, metrics);
                self.aiming(aiming, state, controls, dt, on_screen, cancel_field)
            }
            Phase::Flying(flying) => self.flying(flying, state, controls, dt),
            Phase::Landed(mut landed) => {
                landed.shown_for += dt;
                let rested = landed.shown_for >= LANDED_GUARD;
                match self.next_throw(state, controls, rested, on_screen) {
                    Some(next) => next,
                    None => Phase::Landed(landed),
                }
            }
            Phase::Replay(replay) => self.replay(replay, controls, dt),
            Phase::Series(series) => self.series(series, state, dt),
            Phase::SeriesDone(done) => match self.next_throw(state, controls, true, on_screen) {
                Some(next) => next,
                None => Phase::SeriesDone(done),
            },
        };
    }

    /// Carries out what the player asked for with a control of the panels.
    pub(super) fn obey(&mut self, command: Command, state: &mut ThrowState, on_screen: &Camera) -> Option<Request> {
        self.settle = SETTLE;
        self.phase = match (command, std::mem::take(&mut self.phase)) {
            (Command::ChangePlane(step), phase) => {
                self.phase = phase;
                return Some(Request::GoTo(step));
            }
            (Command::Follow, phase) => {
                self.look = Look::Staged;
                // It flies back to the plane from the player's view.
                let follows = matches!(phase, Phase::Flying(_) | Phase::Landed(_) | Phase::Replay(_));
                self.chase = follows.then(|| Follow::from(on_screen));
                phase
            }
            // "Throw" while a plane flies does what the space key does then:
            // it skips to the end, and the flight lands in the record.
            (Command::Throw, Phase::Flying(mut flying)) => {
                flying.pace = Pace::Fast;
                Phase::Flying(flying)
            }
            // The button is off then (`panels::can_throw`).
            (Command::Throw, phase @ (Phase::Series(_) | Phase::Replay(_))) => phase,
            (Command::Throw, _) => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
            (Command::ThrowAgain, phase) => self.again(state, &phase, on_screen),
            (Command::Series, phase) => {
                let paper = self.airframe.ready_for(state.paper);
                let (origin, base, seed) = match phase {
                    // The switch "Paper bends" was flipped since this
                    // series: the same twenty throws the other way (D73).
                    Phase::SeriesDone(done) if done.paper != paper => (done.origin, done.base, done.seed),
                    phase => {
                        let origin = self.repeat(state, phase.origin());
                        (origin, self.intended(state, origin), state.throws)
                    }
                };
                let series = Series { origin, base, seed, paper, done: Vec::new(), current: None };
                state.throws += SERIES_THROWS as u64;
                self.series_steps = FAST_STEPS_PER_FRAME;
                self.back_to_hand();
                Phase::Series(series)
            }
            (Command::StopSeries, Phase::Series(_)) => Phase::default(),
            (Command::Replay, Phase::Landed(landed)) => {
                self.cut = true;
                Phase::Replay(Replay { landed, time: 0.0, playing: true, slow: true, ended_for: 0.0 })
            }
            (Command::CloseReplay, Phase::Replay(replay)) => {
                self.cut = true;
                Phase::Landed(replay.landed)
            }
            // A press on an event of a landed flight opens the replay there.
            (Command::Scrub(time), Phase::Landed(landed)) => {
                self.cut = true;
                let time = time.clamp(0.0, landed.flown.duration());
                Phase::Replay(Replay { landed, time, playing: false, slow: true, ended_for: 0.0 })
            }
            (Command::Scrub(time), Phase::Replay(mut replay)) => {
                replay.time = time.clamp(0.0, replay.landed.flown.duration());
                replay.playing = false;
                self.cut = true;
                Phase::Replay(replay)
            }
            (Command::TogglePlay, Phase::Replay(mut replay)) => {
                self.cut |= replay.toggle();
                Phase::Replay(replay)
            }
            (Command::ToggleSlow, Phase::Replay(mut replay)) => {
                replay.slow = !replay.slow;
                Phase::Replay(replay)
            }
            (Command::Skip, Phase::Flying(mut flying)) => {
                flying.pace = Pace::Fast;
                Phase::Flying(flying)
            }
            (Command::HideCard, Phase::Landed(landed)) => Phase::Landed(Landed { card: Card::Hidden, ..landed }),
            (Command::ShowCard, Phase::Landed(landed)) => Phase::Landed(Landed { card: Card::Shown, ..landed }),
            // A control of a phase that has just ended: nothing to do.
            (
                Command::StopSeries
                | Command::Replay
                | Command::CloseReplay
                | Command::Scrub(_)
                | Command::TogglePlay
                | Command::ToggleSlow
                | Command::Skip
                | Command::HideCard
                | Command::ShowCard,
                phase,
            ) => phase,
        };
        None
    }

    /// Puts the plane back into the hand, as far as the camera goes: the
    /// player's own view of the last flight ends with it.
    pub(super) fn back_to_hand(&mut self) {
        self.look = Look::Staged;
        self.chase = None;
    }

    /// Whether the player may turn the view now. By aim and hold a drag on
    /// the view aims and charges while the plane is in the hand.
    pub(super) fn may_turn(&self, mode: ThrowMode) -> bool {
        !(matches!(self.phase, Phase::Aiming(_)) && mode == ThrowMode::AimAndHold)
    }

    /// Hands the view to the player when they start to turn, zoom or move
    /// it: they go on from the picture they see. From the next frame on the
    /// shell's orbit camera turns it; the frame of the hand-over shows the
    /// picture as it was.
    pub(super) fn take_over(&mut self, controls: &Controls, mode: ThrowMode, on_screen: &Camera) {
        if self.look == Look::Staged && controls.steers && self.may_turn(mode) {
            let view = OwnView::from(on_screen, self.subject(), aspect(controls.view));
            self.look = Look::Own { view, anew: true };
            self.chase = None;
        }
    }

    /// Starts the flight of `thrown`, or says why it cannot start.
    pub(super) fn launch(
        &mut self,
        state: &mut ThrowState,
        thrown: ThrowSettings,
        origin: ThrowOrigin,
        on_screen: &Camera,
    ) -> Phase {
        match Flight::start(&mut self.airframe, thrown, self.environment, state.paper) {
            Ok(flight) => {
                state.hold(thrown);
                state.throws += 1;
                self.look = Look::Staged;
                self.chase = Some(Follow::from(on_screen));
                self.cut = false;
                Phase::Flying(Flying { flight, origin, pace: Pace::RealTime, shown_for: 0.0 })
            }
            Err(error) => {
                self.back_to_hand();
                Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) })
            }
        }
    }

    /// Throws the player's aim with `charge`, with the error of a real arm.
    pub(super) fn release(&mut self, state: &mut ThrowState, charge: Charge, on_screen: &Camera) -> Phase {
        let thrown = released(state.aim, charge, self.gauge(), state.throws);
        self.launch(state, thrown, ThrowOrigin::Aimed(charge), on_screen)
    }

    /// How a repeat of the throw made as `last` is made in the way to throw
    /// that is on now. With exact values it throws the fields as they
    /// stand. By aim and hold it throws the player's aim with the charge of
    /// that throw; after an exact throw, or with none, with the charge of
    /// the speed in the fields, cut to the gauge.
    pub(super) fn repeat(&self, state: &ThrowState, last: Option<ThrowOrigin>) -> ThrowOrigin {
        match (state.mode, last) {
            (ThrowMode::Exact, _) => ThrowOrigin::Exact,
            (ThrowMode::AimAndHold, Some(ThrowOrigin::Aimed(charge))) => ThrowOrigin::Aimed(charge),
            (ThrowMode::AimAndHold, Some(ThrowOrigin::Exact) | None) => {
                ThrowOrigin::Aimed(self.gauge().charge(state.speed))
            }
        }
    }

    /// The throw `origin` makes, before any error of the arm.
    pub(super) fn intended(&self, state: &ThrowState, origin: ThrowOrigin) -> ThrowSettings {
        match origin {
            ThrowOrigin::Exact => state.settings(),
            ThrowOrigin::Aimed(charge) => state.aim.with(self.gauge().speed(charge)),
        }
    }

    /// "Throw again": the same throw at once, made as [`Session::repeat`]
    /// says. By aim and hold that is the same aim and strength with a new
    /// error of the arm.
    ///
    /// If the switch "Paper bends" was flipped since the flight on the card,
    /// it throws exactly the values of that flight, the error of the arm
    /// included: the player compares the same throw flown stiff and flown
    /// bending (D73).
    pub(super) fn again(&mut self, state: &mut ThrowState, last: &Phase, on_screen: &Camera) -> Phase {
        if let (Some(flown), Some(origin)) = (last.flown(), last.origin())
            && flown.paper() != self.airframe.flies(state.paper)
        {
            return self.launch(state, flown.thrown, origin, on_screen);
        }
        match self.repeat(state, last.origin()) {
            ThrowOrigin::Exact => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
            ThrowOrigin::Aimed(charge) => self.release(state, charge, on_screen),
        }
    }

    pub(super) fn aiming(
        &mut self,
        aiming: Aiming,
        state: &mut ThrowState,
        controls: &Controls,
        dt: f64,
        on_screen: &Camera,
        cancel_field: Rect,
    ) -> Phase {
        let charging = |held: f64, by: Trigger| {
            Phase::Aiming(Aiming { hand: Hand::Charging(Charging { held, by }), refused: None })
        };
        match (state.mode, aiming.hand) {
            (ThrowMode::Exact, _) if controls.space.pressed => {
                self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen)
            }
            (ThrowMode::Exact, _) => Phase::Aiming(Aiming { hand: Hand::Open, ..aiming }),
            (ThrowMode::AimAndHold, Hand::Open) => {
                if controls.nudge != (0, 0) {
                    state.aim = aim::nudged(state.aim, controls.nudge.0, controls.nudge.1);
                }
                if let Some(at) = controls.hover.or(controls.pressed) {
                    state.aim = aim::at(at, controls.view);
                }
                match (controls.pressed, controls.space.pressed) {
                    // Down and up within one frame, as a tap is on a device
                    // that draws slowly: the gentlest toss.
                    (Some(_), _) if controls.released => self.release(state, Charge::EMPTY, on_screen),
                    (Some(_), _) => charging(0.0, Trigger::Pointer),
                    (None, true) => charging(0.0, Trigger::Key),
                    (None, false) => Phase::Aiming(aiming),
                }
            }
            (ThrowMode::AimAndHold, Hand::Charging(Charging { held, by })) => {
                if controls.cancelled {
                    return Phase::default();
                }
                if controls.nudge != (0, 0) {
                    state.aim = aim::nudged(state.aim, controls.nudge.0, controls.nudge.1);
                }
                // What the gauge shows is what is thrown: the frame of the
                // release adds nothing to the charge.
                let charge = Charge::after(held);
                // Letting go throws. Anything else that ends the hold calls
                // the throw off: the pointer leaves the window, the window
                // loses the focus, the button is up without a release.
                let let_go = match by {
                    Trigger::Pointer => {
                        // The pointer aims while it is over the hall.
                        let over_hall = controls.pointer.filter(|at| controls.view.contains(*at));
                        if let Some(at) = over_hall {
                            state.aim = aim::at(at, controls.view);
                        }
                        // Let go on the Cancel field or beside the hall,
                        // over a panel: the throw is called off.
                        let aimed = over_hall.is_some_and(|at| !cancel_field.contains(at));
                        match (controls.released, aimed) {
                            (true, true) => Some(true),
                            (true, false) => Some(false),
                            (false, _) if controls.gone || controls.unfocused || !controls.held => Some(false),
                            (false, _) => None,
                        }
                    }
                    Trigger::Key => {
                        if let Some(at) = controls.hover {
                            state.aim = aim::at(at, controls.view);
                        }
                        match controls.space.released {
                            true => Some(true),
                            false if controls.unfocused || !controls.space.down => Some(false),
                            false => None,
                        }
                    }
                };
                match let_go {
                    Some(true) => self.release(state, charge, on_screen),
                    Some(false) => Phase::default(),
                    None => charging(held + dt, by),
                }
            }
        }
    }

    pub(super) fn flying(&mut self, mut flying: Flying, state: &mut ThrowState, controls: &Controls, dt: f64) -> Phase {
        flying.shown_for += dt;
        if (controls.clicked && flying.shown_for >= SKIP_GUARD) || controls.space.pressed {
            flying.pace = Pace::Fast;
        }
        // A skipped flight jumps a fifth of a second per frame: the camera
        // stays at its place beside the plane.
        self.cut |= flying.pace == Pace::Fast;
        match flying.flight.advance(dt, flying.pace) {
            None => Phase::Flying(flying),
            Some(end) => {
                let flown = flying.flight.flown(end);
                state.log.add(flown.path(record::LINE_POINTS));
                let landed = Landed::new(flown, flying.origin, &self.airframe);
                self.settle = SETTLE + landed.comes_to_rest_in();
                self.cut = false;
                Phase::Landed(landed)
            }
        }
    }

    /// The next throw from a result, by something the player does on the
    /// view or with the keys. The rule is the same for a mouse and a
    /// finger, and in both ways to throw:
    ///
    /// - a drag turns the view (see [`Session::steer`]);
    /// - a press that comes up again without moving puts the plane back
    ///   into the hand, ready to aim or to set;
    /// - the space key throws: at once with exact values, and by aim and
    ///   hold it starts to charge.
    ///
    /// `rested` is false just after a landing, when a click is still the
    /// player's last click on the flight.
    pub(super) fn next_throw(
        &mut self,
        state: &mut ThrowState,
        controls: &Controls,
        rested: bool,
        on_screen: &Camera,
    ) -> Option<Phase> {
        if controls.space.pressed {
            return Some(match state.mode {
                ThrowMode::Exact => self.launch(state, state.settings(), ThrowOrigin::Exact, on_screen),
                ThrowMode::AimAndHold => {
                    self.back_to_hand();
                    Phase::Aiming(Aiming {
                        hand: Hand::Charging(Charging { held: 0.0, by: Trigger::Key }),
                        refused: None,
                    })
                }
            });
        }
        (controls.clicked && rested).then(|| {
            self.back_to_hand();
            Phase::default()
        })
    }

    pub(super) fn replay(&mut self, mut replay: Replay, controls: &Controls, dt: f64) -> Phase {
        let duration = replay.landed.flown.duration();
        if controls.space.pressed {
            self.cut |= replay.toggle();
        }
        if replay.playing {
            // Like a flight in the air, no frame shows more than the
            // flight of a full budget of steps: on a device that draws
            // slowly the replay runs in slow motion, as the flight did.
            let pace = if replay.slow { SLOW_MOTION } else { 1.0 };
            replay.time += (dt * pace).min(STEPS_PER_FRAME as f64 * PHYSICS_DT);
            if replay.time >= duration {
                replay.time = duration;
                replay.playing = false;
                self.settle = SETTLE + replay.landed.comes_to_rest_in();
            }
        }
        replay.ended_for = if replay.at_the_end() { replay.ended_for + dt } else { 0.0 };
        Phase::Replay(replay)
    }

    /// One frame of "Throw it 20 times": as many physics steps as the
    /// budget allows, over as many throws as they reach.
    pub(super) fn series(&mut self, mut series: Series, state: &mut ThrowState, dt: f64) -> Phase {
        self.series_steps = series_budget(self.series_steps, dt);
        let mut budget = self.series_steps;
        while budget > 0 && series.done.len() < SERIES_THROWS {
            let mut flight = match series.current.take() {
                Some(flight) => flight,
                None => {
                    let thrown = scattered(series.base, series.seed, series.done.len());
                    match Flight::start(&mut self.airframe, thrown, self.environment, series.paper) {
                        Ok(flight) => flight,
                        Err(error) => return Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) }),
                    }
                }
            };
            let (ran, end) = flight.run(budget);
            // A throw that ends at once still uses up a step, so the loop ends.
            budget -= ran.clamp(1, budget);
            match end {
                None => series.current = Some(flight),
                Some(end) => {
                    let flown = flight.flown(end);
                    let path = flown.path(SERIES_LINE_POINTS);
                    state.log.add(path.clone());
                    series.done.push(SeriesThrow::of(&flown, path));
                }
            }
        }
        if series.done.len() == SERIES_THROWS {
            self.settle = SETTLE;
            let Series { origin, base, seed, paper, done, .. } = series;
            Phase::SeriesDone(SeriesDone { origin, base, seed, paper, throws: done })
        } else {
            Phase::Series(series)
        }
    }
}

impl Session {
    /// While the plane is in the hand and the pointer aims and charges, the
    /// pointer on the view belongs to the throw. Otherwise it is the
    /// camera's: the shell turns the player's own view with it.
    pub(super) fn pointer(&self, mode: ThrowMode) -> Pointer {
        if self.may_turn(mode) { Pointer::Camera } else { Pointer::Screen }
    }

    pub(super) fn animating(&self) -> bool {
        let moving = match &self.phase {
            Phase::Aiming(aiming) => aiming.hand != Hand::Open,
            Phase::Flying(_) | Phase::Series(_) => true,
            Phase::Replay(replay) => replay.playing,
            Phase::Landed(_) | Phase::SeriesDone(_) => false,
        };
        moving || self.settle > 0.0
    }
}

/// The throw a release right now would make, before the error of the arm.
pub(super) fn pending(state: &ThrowState, hand: &Hand, gauge: Gauge) -> ThrowSettings {
    match (state.mode, hand) {
        (ThrowMode::Exact, _) => state.settings(),
        (ThrowMode::AimAndHold, Hand::Charging(charging)) => state.aim.with(gauge.speed(Charge::after(charging.held))),
        (ThrowMode::AimAndHold, Hand::Open) => state.aim.with(gauge.speed(Charge::EMPTY)),
    }
}
