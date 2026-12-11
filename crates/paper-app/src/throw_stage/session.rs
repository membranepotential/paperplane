//! One visit to the Throw step with a plane that can fly: the frame in
//! order (`Session::show`), the transitions of the phase by time and input
//! (`Session::advance`) and by the panels' commands (`Session::obey`), and
//! the throws they start. Drawing is not here: the panels draw from the
//! session, and `scene` builds the 3D view from it.

use egui::{Pos2, Rect, Ui, Vec2};
use paper_flight::{Ending, Environment, PHYSICS_DT};
use paper_geom::DVec3;
use paper_render::{Camera, Pose};

use super::camera::{Follow, OwnView, Steered};
use super::controls::Controls;
use super::flight::{Airframe, FAST_STEPS_PER_FRAME, Flight, Flown, Pace, Readiness, STEPS_PER_FRAME};
use super::panels::Command;
use super::phase::{
    Aiming, Card, Charging, Flying, Hand, Landed, Phase, Replay, Series, SeriesDone, SeriesThrow, ThrowOrigin, Trigger,
    Waiting,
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
    Own { view: OwnView },
}

impl Session {
    /// The charge gauge of the plane in the hand.
    pub(super) fn gauge(&self) -> Gauge {
        Gauge::for_plane(self.airframe.handling().throw_speeds().as_ref())
    }

    /// The mark "can fold up" for throws at `angles` with the switch
    /// "Paper bends" at `paper` ([`Airframe::can_fold_from`]).
    pub(super) fn can_fold_from(&self, angles: ReleaseAngles, paper: Paper) -> Option<f64> {
        self.airframe.can_fold_from(angles, paper)
    }

    /// The mark "can fold up" of the throw `origin` made with `paper`: the
    /// mark of its intended angles (D77). A card cites it.
    pub(super) fn mark_of(&self, state: &ThrowState, origin: ThrowOrigin, paper: Paper) -> Option<f64> {
        self.can_fold_from(mark_angles(origin.mode(), self.intended(state, origin).angles), paper)
    }

    /// Lowers the mark "can fold up" to a throw of the player's that folded
    /// the plane up (D77): a throw made as `origin` says, meant to leave the
    /// hand at `intended`.
    fn note_fold(&mut self, flown: &Flown, origin: ThrowOrigin, intended: ThrowSettings) {
        if matches!(flown.ending(), Some(Ending::FoldedUp(_))) {
            let angles = mark_angles(origin.mode(), intended.angles);
            self.airframe.folded(angles, flown.paper(), flown.thrown.speed);
        }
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
            let folds = self.can_fold_from(state.mark_angles(), state.paper);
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
        // The screen turns and zooms the player's view itself (`steer`).
        let pointer = Pointer::Screen;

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
            waits |= self.airframe.search_folds(state.mark_angles(), state.paper, &self.environment);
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
        self.steer(controls, state.mode, on_screen);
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
            // "Throw again" on a card puts the plane back into the hand, set
            // up as the last throw was (D90): the player throws it from
            // there, as it is or changed.
            (Command::ThrowAgain, Phase::Landed(_) | Phase::Replay(_) | Phase::SeriesDone(_)) => {
                self.back_to_hand();
                Phase::default()
            }
            (Command::ThrowAgain, phase) => phase,
            // The button is on while the plane is in the hand or a result
            // shows (`panels::can_repeat`).
            (Command::Repeat, phase) if panels::can_repeat(&phase, state.throws) => {
                self.repeat_throw(state, &phase, on_screen)
            }
            (Command::Repeat, phase) => phase,
            (Command::Series, phase) => {
                let (origin, base, seed) = match phase {
                    // The switch "Paper bends" was flipped since this
                    // series: the same twenty throws the other way (D73).
                    // A series flew, so whether the plane bends is known.
                    Phase::SeriesDone(done) if done.paper != self.airframe.flies(state.paper) => {
                        (done.origin, done.base, done.seed)
                    }
                    phase => {
                        let origin = self.repeat(state, phase.origin());
                        (origin, self.intended(state, origin), state.throws)
                    }
                };
                self.begin_series(state, origin, base, seed)
            }
            (Command::StopSeries, Phase::Series(_)) => Phase::default(),
            // The timeline's play button on a result starts the replay.
            (Command::Replay | Command::TogglePlay, Phase::Landed(landed)) => {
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

    /// Turns, zooms or moves the view as the player does (request 86). The
    /// first change hands the view to the player: they go on from the
    /// picture they see. The right button turns the view in every phase,
    /// the main button where it does not aim ([`Session::may_turn`]); the
    /// wheel and two fingers zoom in every phase.
    pub(super) fn steer(&mut self, controls: &Controls, mode: ThrowMode, on_screen: &Camera) {
        let primary_turns = self.may_turn(mode);
        let steer = controls.steer;
        if !steer.changes(primary_turns) {
            return;
        }
        let (subject, aspect) = (self.subject(), aspect(controls.view));
        if self.look == Look::Staged {
            self.look = Look::Own { view: OwnView::from(on_screen, subject, aspect) };
            self.chase = None;
        }
        if let Look::Own { view } = &mut self.look {
            let turn = steer.turn(primary_turns);
            let steered = Steered {
                turn: [f64::from(turn.x), f64::from(turn.y)],
                scroll: f64::from(steer.scroll),
                zoom: f64::from(steer.zoom),
                pan: [f64::from(steer.pan.x), f64::from(steer.pan.y)],
            };
            view.steer(subject, aspect, f64::from(controls.view.height()), steered);
        }
    }

    /// Starts the flight of `thrown`, or says why it cannot start. Before
    /// the plane's bending model is there, the throw waits in the hand
    /// ([`Hand::Waiting`], D77).
    pub(super) fn launch(
        &mut self,
        state: &mut ThrowState,
        thrown: ThrowSettings,
        origin: ThrowOrigin,
        on_screen: &Camera,
    ) -> Phase {
        match Flight::start(&self.airframe, thrown, self.environment, state.paper) {
            None => Phase::Aiming(Aiming { hand: Hand::Waiting(Waiting::Throw { thrown, origin }), refused: None }),
            Some(Ok(flight)) => {
                // After a throw by aim and hold the exact fields show what
                // the hand threw. Exact values stay as the player set them.
                if let ThrowOrigin::Aimed(_) = origin {
                    state.hold(thrown);
                }
                state.throws += 1;
                self.look = Look::Staged;
                self.chase = Some(Follow::from(on_screen));
                self.cut = false;
                Phase::Flying(Flying { flight, origin, pace: Pace::RealTime, shown_for: 0.0 })
            }
            Some(Err(error)) => {
                self.back_to_hand();
                Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) })
            }
        }
    }

    /// Starts "Throw it 20 times" of `base`, made as `origin`, with the
    /// scatter of `seed`. Before the plane's bending model is there, it
    /// waits in the hand as a throw does (D77): only then is it known
    /// whether the plane can bend, which decides the series' paper.
    pub(super) fn begin_series(
        &mut self,
        state: &mut ThrowState,
        origin: ThrowOrigin,
        base: ThrowSettings,
        seed: u64,
    ) -> Phase {
        if self.airframe.plane().is_none() {
            let waiting = Waiting::Series { origin, base, seed };
            return Phase::Aiming(Aiming { hand: Hand::Waiting(waiting), refused: None });
        }
        let paper = self.airframe.flies(state.paper);
        state.throws += SERIES_THROWS as u64;
        self.series_steps = FAST_STEPS_PER_FRAME;
        self.back_to_hand();
        Phase::Series(Series { origin, base, seed, paper, done: Vec::new(), current: None })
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

    /// "Repeat the throw" (D90): the throw that is set up, made as
    /// [`Session::repeat`] says, once more as a hand repeats it, changed a
    /// little as each throw of "Throw it 20 times" is ([`scattered`]). The
    /// exact fields stay as they are, so repeats do not add up their
    /// changes.
    ///
    /// If the switch "Paper bends" was flipped since the flight on the
    /// card, it throws exactly the values of that flight, the error of the
    /// arm included: the player compares the same throw flown stiff and
    /// flown bending (D73).
    pub(super) fn repeat_throw(&mut self, state: &mut ThrowState, last: &Phase, on_screen: &Camera) -> Phase {
        if let (Some(flown), Some(origin)) = (last.flown(), last.origin())
            && flown.paper() != self.airframe.flies(state.paper)
        {
            return self.launch(state, flown.thrown, origin, on_screen);
        }
        let origin = self.repeat(state, last.origin());
        let thrown = scattered(self.intended(state, origin), state.throws, 0);
        self.launch(state, thrown, origin, on_screen)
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
            // A throw that waits for the bending model goes once it is
            // there. Escape, or the right button, calls it off.
            (_, Hand::Waiting(waiting)) => match (controls.cancelled, waiting) {
                (true, _) => Phase::default(),
                (false, Waiting::Throw { thrown, origin }) => self.launch(state, thrown, origin, on_screen),
                (false, Waiting::Series { origin, base, seed }) => self.begin_series(state, origin, base, seed),
            },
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
                self.note_fold(&flown, flying.origin, self.intended(state, flying.origin));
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
    /// - a drag turns the view (see [`Session::take_over`]);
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
                    match Flight::start(&self.airframe, thrown, self.environment, series.paper) {
                        Some(Ok(flight)) => flight,
                        Some(Err(error)) => return Phase::Aiming(Aiming { hand: Hand::Open, refused: Some(error) }),
                        // A series begins once the bending model is there
                        // (`begin_series`), so this does not happen.
                        None => return Phase::Series(series),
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
                    self.note_fold(&flown, series.origin, series.base);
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

/// The throw a release right now would make, before the error of the arm,
/// or the one that waits in the hand.
pub(super) fn pending(state: &ThrowState, hand: &Hand, gauge: Gauge) -> ThrowSettings {
    match (state.mode, hand) {
        (_, Hand::Waiting(Waiting::Throw { thrown, .. })) => *thrown,
        (_, Hand::Waiting(Waiting::Series { base, .. })) => *base,
        (ThrowMode::Exact, _) => state.settings(),
        (ThrowMode::AimAndHold, Hand::Charging(charging)) => state.aim.with(gauge.speed(Charge::after(charging.held))),
        (ThrowMode::AimAndHold, Hand::Open) => state.aim.with(gauge.speed(Charge::EMPTY)),
    }
}
