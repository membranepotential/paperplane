//! What the stage is doing: [`Phase`], one enum with a variant per state
//! of the Throw step, and the data each state holds. A transition takes the
//! old phase by value and returns the new one (`Session::advance`,
//! `Session::obey`), so a state cannot carry the data of another.

use paper_flight::{Ending, FlightReport, SimulationError};
use paper_fold::PlaneGeometry;
use paper_geom::DVec3;
use paper_render::Pose;

use super::camera::Shot;
use super::flight::{Airframe, Flight, Flown, Pace, Path};
use super::rest::Rest;
use super::scene::touch_point;
use super::settings::{Aim, Charge, Gauge, Paper, SHORT_PRESS, ThrowMode, ThrowSettings};
use super::told::ToldFlight;
use super::{SPOT_IN_PICTURE, along, flight, release_point};
use crate::view::Bounds;

/// What the stage is doing.
#[derive(Debug, Clone)]
pub(super) enum Phase {
    /// The plane is in the hand.
    Aiming(Aiming),
    Flying(Flying),
    Landed(Landed),
    Replay(Replay),
    /// "Throw it 20 times", being computed.
    Series(Series),
    SeriesDone(SeriesDone),
}

impl Default for Phase {
    fn default() -> Self {
        Phase::Aiming(Aiming::default())
    }
}

/// What stands on the screen as far as a press goes: the phase, and
/// whether the result's card shows. When it becomes another, the control
/// under the pointer may be gone and another may stand in its place, so the
/// screen takes no press for a moment (`Session::takes_presses`, D92).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    Hand,
    Flying,
    Result(Card),
    Replay,
    Series,
    SeriesDone,
}

impl Phase {
    pub(super) fn face(&self) -> Face {
        match self {
            Phase::Aiming(_) => Face::Hand,
            Phase::Flying(_) => Face::Flying,
            Phase::Landed(landed) => Face::Result(landed.card),
            Phase::Replay(_) => Face::Replay,
            Phase::Series(_) => Face::Series,
            Phase::SeriesDone(_) => Face::SeriesDone,
        }
    }

    /// Whether the screen's camera follows a plane: in flight, after a
    /// landing and in the replay. Otherwise it stands still, on the hand or
    /// on the throws of a series.
    pub(super) fn follows_a_plane(&self) -> bool {
        match self {
            Phase::Flying(_) | Phase::Landed(_) | Phase::Replay(_) => true,
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => false,
        }
    }

    /// The plane in the open hand, after the throw `last` if one was made.
    pub(super) fn in_hand(last: Option<SetThrow>) -> Phase {
        Phase::Aiming(Aiming { last, ..Aiming::default() })
    }

    /// How the flight the stage shows was made, if it shows one.
    pub(super) fn origin(&self) -> Option<ThrowOrigin> {
        match self {
            Phase::Flying(Flying { origin, .. })
            | Phase::Landed(Landed { origin, .. })
            | Phase::Replay(Replay { landed: Landed { origin, .. }, .. }) => Some(*origin),
            Phase::Aiming(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
    }

    /// The last throw of this visit as the player set it, if one was made
    /// (D90): the throw in the air or on the card, the throw of a series,
    /// or the one the hand keeps from before. It lasts until the next throw
    /// starts; nothing else changes it, neither the fields nor the pointer.
    pub(super) fn last_throw(&self) -> Option<SetThrow> {
        match self {
            Phase::Aiming(Aiming { last, .. }) => *last,
            Phase::Flying(Flying { origin, .. })
            | Phase::Landed(Landed { origin, .. })
            | Phase::Replay(Replay { landed: Landed { origin, .. }, .. }) => Some(origin.set()),
            Phase::Series(Series { set, .. }) | Phase::SeriesDone(SeriesDone { set, .. }) => Some(*set),
        }
    }

    /// The throw "Repeat the throw" makes once more, or `None` while the
    /// button is off (D90): the last throw, while the plane is in the open
    /// hand or a result or a replay shows.
    pub(super) fn to_repeat(&self) -> Option<SetThrow> {
        match self {
            Phase::Aiming(Aiming { hand: Hand::Open, last, .. }) => *last,
            Phase::Landed(_) | Phase::Replay(_) | Phase::SeriesDone(_) => self.last_throw(),
            Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) => None,
        }
    }

    /// The finished flight the stage shows, if it shows one.
    pub(super) fn flown(&self) -> Option<&Flown> {
        match self {
            Phase::Landed(Landed { flown, .. }) | Phase::Replay(Replay { landed: Landed { flown, .. }, .. }) => {
                Some(flown)
            }
            Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
    }

    /// The finished flight the stage shows with its timeline, and the
    /// moment of it that shows: its end on the result, or where the replay
    /// stands.
    pub(super) fn shown(&self) -> Option<(&Flown, f64)> {
        match self {
            Phase::Landed(landed) => Some((&landed.flown, landed.flown.duration())),
            Phase::Replay(replay) => Some((&replay.landed.flown, replay.time)),
            Phase::Aiming(_) | Phase::Flying(_) | Phase::Series(_) | Phase::SeriesDone(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Aiming {
    pub(super) hand: Hand,
    /// Why the last throw could not start.
    pub(super) refused: Option<SimulationError>,
    /// The last throw of this visit, which "Repeat the throw" makes once
    /// more ([`Phase::last_throw`]).
    pub(super) last: Option<SetThrow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Hand {
    #[default]
    Open,
    Charging(Charging),
    /// The player threw before the plane's bending model was there, which
    /// every throw needs (D68). The plane stays in the hand and goes once
    /// the screen has taken the model, after a second of frames (D77).
    Waiting(Waiting),
}

/// What waits in the hand for the bending model ([`Hand::Waiting`]): what
/// the player asked for, decided when they asked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Waiting {
    /// A throw of these values, made this way.
    Throw { thrown: ThrowSettings, origin: ThrowOrigin },
    /// "Throw it 20 times" of this throw. Its paper is decided when it
    /// starts, once it is known whether the plane can bend.
    Series { set: SetThrow, seed: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Charging {
    /// Seconds the press has lasted.
    pub(super) held: f64,
    pub(super) by: Trigger,
}

impl Charging {
    /// What a release now throws (D117): the arrow's strength `set` within
    /// a short press, then `set` raised by the time held since. A hold
    /// starts where the arrow stands, so no press throws weaker than the
    /// arrow says and the arrow grows from its set length without a jump.
    pub(super) fn charge(self, set: Charge) -> Charge {
        set.raised((self.held - SHORT_PRESS).max(0.0))
    }

    /// Whether the hold is longer than a short press: from then on it
    /// charges, and the gauge and the Cancel field show.
    pub(super) fn charges(self) -> bool {
        self.held >= SHORT_PRESS
    }
}

/// What charges a throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trigger {
    /// The mouse button or a finger on the view.
    Pointer,
    /// The space key.
    Key,
}

/// A throw as the player set it, before the hand adds anything: neither
/// the error of the arm nor the small changes of a repeat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SetThrow {
    /// With the exact values: the fields as they stood.
    Exact(ThrowSettings),
    /// By aim and hold: where the player aimed, and the charge the press
    /// was held to.
    Aimed { aim: Aim, charge: Charge },
}

impl SetThrow {
    /// The way of throwing that set it.
    pub(super) fn mode(self) -> ThrowMode {
        match self {
            SetThrow::Exact(_) => ThrowMode::Exact,
            SetThrow::Aimed { .. } => ThrowMode::AimAndHold,
        }
    }

    /// The throw it means for a plane with the charge gauge `gauge`.
    pub(super) fn intended(self, gauge: Gauge) -> ThrowSettings {
        match self {
            SetThrow::Exact(settings) => settings,
            SetThrow::Aimed { aim, charge } => aim.with(gauge.speed(charge)),
        }
    }
}

/// How a flight was made from the throw the player set. The values that
/// flew are the flight's own (`Flight::thrown`); a repeat never starts from
/// them, so the changes of repeats do not add up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ThrowOrigin {
    /// By the player: "Throw" or Space with the exact values, which fly as
    /// they are, or a release by aim and hold, which flies with the error
    /// of the arm.
    Player(SetThrow),
    /// By "Repeat the throw": the set throw once more, changed a little as
    /// a hand repeats a throw (`settings::scattered`).
    Repeat(SetThrow),
}

impl ThrowOrigin {
    /// The throw the player set.
    pub(super) fn set(self) -> SetThrow {
        match self {
            ThrowOrigin::Player(set) | ThrowOrigin::Repeat(set) => set,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Flying {
    pub(super) flight: Flight,
    pub(super) origin: ThrowOrigin,
    pub(super) pace: Pace,
}

/// Whether the result card is on the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Card {
    Shown,
    /// The player took it away to see the hall.
    Hidden,
}

#[derive(Debug, Clone)]
pub(super) struct Landed {
    pub(super) flown: Flown,
    pub(super) origin: ThrowOrigin,
    /// Seconds since the landing.
    pub(super) shown_for: f64,
    /// How the plane comes to rest. `None` for a flight that was still in
    /// the air when it was stopped: the plane stays where it was.
    pub(super) rest: Option<Rest>,
    pub(super) card: Card,
}

impl Landed {
    /// A flight of `airframe` that has just ended.
    pub(super) fn new(flown: Flown, origin: ThrowOrigin, airframe: &Airframe) -> Landed {
        let lies = flown.bent_at(flown.duration());
        let geometry = lies.as_ref().unwrap_or(airframe.geometry());
        let rest = flown.ending().map(|ending| Rest::after(&ending, flown.last(), airframe.model(), geometry));
        Landed { flown, origin, shown_for: 0.0, rest, card: Card::Shown }
    }

    /// The plane as the flight left it: bent as it was at the end, for
    /// bending paper and for stiff paper that folded up.
    pub(super) fn bent(&self) -> Option<PlaneGeometry> {
        self.flown.bent_at(self.flown.duration())
    }

    /// Seconds until the plane lies still.
    pub(super) fn comes_to_rest_in(&self) -> f64 {
        self.rest.as_ref().map_or(0.0, Rest::duration)
    }

    /// Where the plane is drawn `seconds` after the end of the flight.
    pub(super) fn pose(&self, seconds: f64, airframe: &Airframe) -> Pose {
        match &self.rest {
            Some(rest) => rest.pose(seconds),
            None => flight::pose(self.flown.last(), airframe.model()),
        }
    }

    /// Where its centre of mass is then.
    pub(super) fn centre(&self, seconds: f64) -> DVec3 {
        self.rest.as_ref().map_or(self.flown.last().position, |rest| rest.centre(seconds))
    }

    /// What the following camera shows of it: the plane where it lies, and
    /// with it the spot of the first contact if that is near.
    pub(super) fn shot(&self, place: (f64, f64)) -> Shot {
        let lies = self.rest.as_ref().map_or(self.flown.last().position, Rest::lies_at);
        let spot = touch_point(self.flown.ending()).filter(|spot| spot.distance(lies) <= SPOT_IN_PICTURE);
        Shot::rest(spot.map_or(lies, |spot| (spot + lies) / 2.0), along(&self.flown.thrown), place)
    }
}

#[derive(Debug, Clone)]
pub(super) struct Replay {
    pub(super) landed: Landed,
    /// Seconds since release.
    pub(super) time: f64,
    pub(super) playing: bool,
    pub(super) slow: bool,
    /// Seconds the replay has stood at the end of the flight: the plane
    /// comes to rest there as it did after the flight.
    pub(super) ended_for: f64,
}

impl Replay {
    pub(super) fn at_the_end(&self) -> bool {
        self.time >= self.landed.flown.duration()
    }

    /// Play or pause. Play at the end starts over.
    pub(super) fn toggle(&mut self) -> bool {
        self.playing = !self.playing;
        let starts_over = self.playing && self.at_the_end();
        if starts_over {
            self.time = 0.0;
        }
        starts_over
    }
}

#[derive(Debug, Clone)]
pub(super) struct Series {
    /// The throw every throw of the series repeats with small changes:
    /// what the player set or aimed, without an error of the arm.
    pub(super) set: SetThrow,
    pub(super) seed: u64,
    /// How the paper of every throw of the series behaves: the switch
    /// "Paper bends" as it stood at the start, for this plane.
    pub(super) paper: Paper,
    pub(super) done: Vec<SeriesThrow>,
    /// The throw being computed.
    pub(super) current: Option<Flight>,
}

#[derive(Debug, Clone)]
pub(super) struct SeriesDone {
    pub(super) set: SetThrow,
    pub(super) seed: u64,
    pub(super) paper: Paper,
    pub(super) throws: Vec<SeriesThrow>,
}

impl SeriesDone {
    /// A sphere around the hand and every place a throw ended at.
    pub(super) fn bounds(&self, radius: f64) -> Bounds {
        let ends = self.throws.iter().filter_map(|throw| throw.path.points().last());
        let (low, high) =
            ends.fold((release_point(), release_point()), |(low, high), point| (low.min(*point), high.max(*point)));
        Bounds { centre: (low + high) / 2.0, radius: (high - low).length() / 2.0 + radius }
    }
}

#[derive(Debug, Clone)]
pub(super) struct SeriesThrow {
    pub(super) path: Path,
    pub(super) ending: Option<Ending>,
    pub(super) report: FlightReport,
    /// The values thrown, scattered around the series' settings.
    pub(super) thrown: paper_flight::ThrowParams,
    /// The throw as a result card would tell it.
    pub(super) told: ToldFlight,
}

impl SeriesThrow {
    /// The throw that flew as `flown`, drawn as `path`.
    pub(super) fn of(flown: &Flown, path: Path) -> SeriesThrow {
        SeriesThrow {
            path,
            ending: flown.ending(),
            report: flown.report().clone(),
            thrown: flown.thrown.params(),
            told: ToldFlight::of(flown),
        }
    }
}
