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
use super::settings::{Charge, Paper, ThrowMode, ThrowSettings};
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

impl Phase {
    /// How the throw the stage shows was made, if it shows one.
    pub(super) fn origin(&self) -> Option<ThrowOrigin> {
        match self {
            Phase::Flying(Flying { origin, .. })
            | Phase::Landed(Landed { origin, .. })
            | Phase::Replay(Replay { landed: Landed { origin, .. }, .. })
            | Phase::Series(Series { origin, .. })
            | Phase::SeriesDone(SeriesDone { origin, .. }) => Some(*origin),
            Phase::Aiming(_) => None,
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
}

#[derive(Debug, Clone, Default)]
pub(super) struct Aiming {
    pub(super) hand: Hand,
    /// Why the last throw could not start.
    pub(super) refused: Option<SimulationError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Hand {
    #[default]
    Open,
    Charging(Charging),
    /// The player threw before the plane's bending model was there, which
    /// every throw needs (D68). The plane stays in the hand and goes in the
    /// first frame that finds the model; no frame waits for it (D77).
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
    Series { origin: ThrowOrigin, base: ThrowSettings, seed: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Charging {
    /// Seconds the press has lasted, as the gauge shows them.
    pub(super) held: f64,
    pub(super) by: Trigger,
}

/// What charges a throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trigger {
    /// The mouse button or a finger on the view.
    Pointer,
    /// The space key.
    Key,
}

/// How a throw was made, so that a repeat ("Throw again", "Throw it 20
/// times") makes it the same way.
///
/// It holds no direction: a repeat by aim and hold always throws the
/// player's aim ([`ThrowState`](super::ThrowState)'s `aim`, which no throw changes), never
/// the values of a throw that already carry an error of the arm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ThrowOrigin {
    /// With the exact values, as the fields stood.
    Exact,
    /// By aim and hold, with the press held to this charge.
    Aimed(Charge),
}

impl ThrowOrigin {
    /// The way of throwing that made it.
    pub(super) fn mode(self) -> ThrowMode {
        match self {
            ThrowOrigin::Exact => ThrowMode::Exact,
            ThrowOrigin::Aimed(_) => ThrowMode::AimAndHold,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Flying {
    pub(super) flight: Flight,
    pub(super) origin: ThrowOrigin,
    pub(super) pace: Pace,
    /// Seconds the flight has been on screen.
    pub(super) shown_for: f64,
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
    /// bending paper.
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
    /// How the throw the series repeats was made: "Throw again" on its
    /// card repeats that.
    pub(super) origin: ThrowOrigin,
    /// The throw every throw of the series repeats with small changes:
    /// what the player set or aimed, without an error of the arm.
    pub(super) base: ThrowSettings,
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
    pub(super) origin: ThrowOrigin,
    pub(super) base: ThrowSettings,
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
