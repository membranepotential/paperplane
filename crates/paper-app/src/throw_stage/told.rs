//! What the throw stage tells the world outside the screen: its phase,
//! the flight on the card, the paper and the release, the throws of a
//! series. The session journal, the browser's test interface and the random
//! player read it ([`ThrowStage::told`]); none of them sees the stage
//! itself.

use paper_flight::flex::{PaperBend, ReleaseShape};

use super::flight::Flown;
use super::phase::{Aiming, Hand, Phase};
use super::settings::Paper;
use super::{ThrowStage, panels};

impl ThrowStage {
    /// What the stage is doing, for a test that drives the program from
    /// outside (the browser's test interface publishes it). `None` for a
    /// plane that cannot fly at all.
    pub fn told(&self) -> Option<Told> {
        let session = self.session.as_ref().ok()?;
        let of = |flown: &Flown| (ToldFlight::of(flown), flown.thrown.params());
        let (phase, flight, series) = match &session.phase {
            Phase::Aiming(Aiming { hand: Hand::Charging(_), .. }) => (ToldPhase::Charging, None, None),
            Phase::Aiming(_) => (ToldPhase::Aiming, None, None),
            Phase::Flying(flying) => {
                return Some(Told {
                    phase: ToldPhase::Flying,
                    flight: None,
                    thrown: Some(flying.flight.thrown().params()),
                    paper: Some(flying.flight.paper()),
                    stiffness: Some(flying.flight.stiffness().times()),
                    release: flying.flight.release_shape(),
                    series: None,
                    series_throws: Vec::new(),
                });
            }
            Phase::Landed(landed) => (ToldPhase::Landed, Some(of(&landed.flown)), None),
            Phase::Replay(replay) => (ToldPhase::Replay, Some(of(&replay.landed.flown)), None),
            Phase::Series(series) => (ToldPhase::Series, None, Some((&series.done, series.paper))),
            Phase::SeriesDone(done) => (ToldPhase::SeriesDone, None, Some((&done.throws, done.paper))),
        };
        let paper = flight.as_ref().map(|(flight, _)| flight.paper).or(series.map(|(_, paper)| paper));
        let stiffness = flight.as_ref().map(|(flight, _)| flight.stiffness);
        let (flight, thrown) = flight.unzip();
        let release = flight.as_ref().and_then(|flight| flight.release);
        let series_throws = series
            .map_or_else(Vec::new, |(done, _)| done.iter().map(|throw| (throw.thrown, throw.told.clone())).collect());
        let series = series.map(|(done, _)| done.len());
        Some(Told { phase, flight, thrown, paper, stiffness, release, series, series_throws })
    }
}

/// See [`ThrowStage::told`].
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub phase: ToldPhase,
    /// The flight that the result card or the replay is about.
    pub flight: Option<ToldFlight>,
    /// The values really thrown, with the error of the arm: of the flight
    /// in the air, on the result card or in the replay.
    pub thrown: Option<paper_flight::ThrowParams>,
    /// How the paper of that flight behaves, or of the throws of a series.
    pub paper: Option<Paper>,
    /// How stiff the paper of that flight is, in times copy paper (request
    /// 186). `None` during a series, whose throws say it each.
    pub stiffness: Option<f64>,
    /// The shape that flight left the hand in (D61): bent in the balance of
    /// the air load, or unbent if that balance could not be found. `None`
    /// for a plane without a bending model.
    pub release: Option<ReleaseShape>,
    /// How many throws of "Throw it 20 times" have been made, whatever
    /// became of them: landed, folded up or stopped in the air.
    pub series: Option<usize>,
    /// Those throws, each as thrown and as it ended.
    pub series_throws: Vec<(paper_flight::ThrowParams, ToldFlight)>,
}

/// What the stage is doing, as [`Phase`] says it without its data: the
/// plane in the hand (open or charging), in the air, landed, replayed, or a
/// series under way or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToldPhase {
    Aiming,
    Charging,
    Flying,
    Landed,
    Replay,
    Series,
    SeriesDone,
}

impl ToldPhase {
    /// The name the browser's test interface publishes, such as
    /// `"series-done"`.
    pub fn name(self) -> &'static str {
        match self {
            ToldPhase::Aiming => "aiming",
            ToldPhase::Charging => "charging",
            ToldPhase::Flying => "flying",
            ToldPhase::Landed => "landed",
            ToldPhase::Replay => "replay",
            ToldPhase::Series => "series",
            ToldPhase::SeriesDone => "series-done",
        }
    }
}

/// A landed flight as the result card tells it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToldFlight {
    /// Metres from the throw line, as the card writes it.
    pub distance: f64,
    pub seconds: f64,
    /// The card's sentence of what happened.
    pub sentence: String,
    /// The speed that was really thrown, in m/s.
    pub speed: f64,
    /// How the paper of the flight behaved.
    pub paper: Paper,
    /// How stiff it was, in times copy paper.
    pub stiffness: f64,
    /// How far bending paper bent over the flight, as the card says it.
    /// `None` for stiff paper, and for a throw of a series, which does not
    /// measure it.
    pub bent: Option<PaperBend>,
    /// See [`Told::release`].
    pub release: Option<ReleaseShape>,
}

impl ToldFlight {
    pub(super) fn of(flown: &Flown) -> ToldFlight {
        ToldFlight {
            distance: flown.report().numbers.distance,
            seconds: flown.duration(),
            sentence: panels::told(flown),
            speed: flown.thrown.speed,
            paper: flown.paper(),
            stiffness: flown.stiffness.times(),
            bent: flown.bend(),
            release: flown.release_shape(),
        }
    }
}
