//! What an entry of `expectations.rs` is made of. Every part that a test
//! has to act on is a type, not a text: the plane, the throw, the value of
//! the flight model that is asked, and the answer that the source gives.
//! The texts beside them are for the reader.
//!
//! The words of the sources are turned into throws and values by one table
//! for all planes, written before any flight; it is in
//! `docs/flight/corpus.md`, "How the words of a source become a test".
//!
//! This round only checks that the entries are whole. The test of the later
//! round reads them and flies the planes.

#![allow(
    dead_code,
    reason = "the flight test of the later round reads every part; the fold test of this round reads only some"
)]

use paper_flight::{BalanceVerdict, FlightClass};
use paper_fold::Preset;

use crate::planes::Plane;

/// A book, a page or a paper that a plane or a statement comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// John M. Collins, *The New World Champion Paper Airplane Book*, 2013.
    Collins,
    /// Takuo Toda and Andrew Dewar, *Out of This World Paper Airplanes Kit*, 2018.
    TodaDewar,
    /// Sam Ita, *Next Generation Paper Airplanes*, 2016.
    Ita,
}

/// How firm a statement of a source is: the codes of the survey of
/// 2026-12-11 (`docs/flight/corpus.md`, "Firmness").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Firmness {
    /// R: a record or a contest with a known thrower.
    Record,
    /// M: a measurement with a stated method.
    Measured,
    /// S: a number from a site without a stated method.
    SiteNumber,
    /// C: the author's claim in words.
    Claim,
    /// H: a hint, such as a one-line throw note.
    Hint,
}

impl Firmness {
    pub fn code(self) -> char {
        match self {
            Firmness::Record => 'R',
            Firmness::Measured => 'M',
            Firmness::SiteNumber => 'S',
            Firmness::Claim => 'C',
            Firmness::Hint => 'H',
        }
    }
}

/// Where an expectation comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// A source says it. `place` is the chapter, page or step.
    Stated { work: Work, place: &'static str, firmness: Firmness },
    /// No source: physics gives the direction, for a construction of our
    /// own. `reasoning` is one sentence.
    Physics { reasoning: &'static str },
}

impl Source {
    /// The firmness code of the survey, or `P` for physics.
    pub fn code(&self) -> char {
        match self {
            Source::Stated { firmness, .. } => firmness.code(),
            Source::Physics { .. } => 'P',
        }
    }
}

/// A plane that an entry is about or compares with: one of the corpus, or
/// a preset of the game as a reference. The presets are not held out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Corpus(Plane),
    Preset(Preset),
}

/// A throw in the terms of the flight model. The plane is released at its
/// trim angle of attack, or at 5° if it has none, with level wings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Throw {
    /// Speed at release, m/s.
    pub speed: f64,
    /// Angle of the path above the horizon at release, degrees.
    pub elevation: f64,
    /// Height of the release above the floor, metres.
    pub height: f64,
}

impl Throw {
    /// The release height of every throw of the corpus, metres: the
    /// default of the flight model. No source gives a height in numbers;
    /// Collins says "shoulder height".
    pub const HEIGHT: f64 = 1.8;

    /// "A gentle toss", "a flat toss", "toss it": level, at 5 m/s.
    pub const TOSS: Throw = Throw { speed: 5.0, elevation: 0.0, height: Throw::HEIGHT };
    /// "Throw it firmly", "like a dart": 9 m/s, 10° up.
    pub const FIRM: Throw = Throw { speed: 9.0, elevation: 10.0, height: Throw::HEIGHT };
    /// "A strong throw", "throw it hard", where the source means more than
    /// a firm throw but no record throw: 15 m/s, 10° up.
    pub const STRONG: Throw = Throw { speed: 15.0, elevation: 10.0, height: Throw::HEIGHT };
}

/// The class of a flight, as the flight report names it, without its
/// numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Glide,
    Dive,
    StallAndRecovery,
    StallAndDrop,
    RepeatedStalls,
    Loop,
    Tumble,
    RolledOver,
    TurnedAway,
    HitWall,
    HitCeiling,
    FoldedUp,
}

impl Class {
    pub fn of(class: &FlightClass) -> Class {
        match class {
            FlightClass::Glide => Class::Glide,
            FlightClass::Dive => Class::Dive,
            FlightClass::StallAndRecovery => Class::StallAndRecovery,
            FlightClass::StallAndDrop => Class::StallAndDrop,
            FlightClass::RepeatedStalls { .. } => Class::RepeatedStalls,
            FlightClass::Loop { .. } => Class::Loop,
            FlightClass::Tumble { .. } => Class::Tumble,
            FlightClass::RolledOver { .. } => Class::RolledOver,
            FlightClass::TurnedAway { .. } => Class::TurnedAway,
            FlightClass::HitWall => Class::HitWall,
            FlightClass::HitCeiling => Class::HitCeiling,
            FlightClass::FoldedUp { .. } => Class::FoldedUp,
        }
    }
}

/// A number that the flight model gives for a plane. Each names where the
/// test of the later round reads it. The model does not give every number
/// for every plane: a plane without a balance has no glide speed. An entry
/// that asks for such a number is reported as not decided, with the reason
/// (`docs/flight/corpus.md`, "The rule for the test").
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Quantity {
    /// The speed of the steady glide at the trim, m/s
    /// (`Handling::balance.trim.glide.speed`).
    GlideSpeed,
    /// The best lift over drag of the plane's polar (`Polar::best_glide`).
    BestGlideRatio,
    /// The slowest speed at which the lift carries the weight, m/s
    /// (`Handling::stall_speed`).
    StallSpeed,
    /// The angle of attack at which the plane balances, degrees
    /// (`Trim::angle_of_attack`).
    TrimAngle,
    /// How far the centre of mass lies ahead of the neutral point
    /// (`Balance::static_margin`).
    StaticMargin,
    /// The yaw torque that turns the nose back into the wind, m³
    /// (`Handling::yaw_stiffness`).
    YawStiffness,
    /// The same, counting the roll that a sideslip starts, m³
    /// (`Handling::sideslip_stiffness`). A wing that rises on the side the
    /// plane slips toward adds to it.
    SideslipStiffness,
    /// The largest bank after a release with an error of 3°, degrees, up
    /// to 30 (`Handling::bank_after_error`).
    BankAfterError,
    /// The fastest level throw the plane takes, m/s
    /// (`SpeedRange::fastest` of `Handling::throw_speeds`).
    FastestThrow,
}

/// How the number of one plane stands to that of another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Relation {
    /// Greater.
    More,
    /// Smaller.
    Less,
    /// Greater or equal.
    NotLess,
    /// The number of this plane divided by that of the other lies between
    /// the two bounds, both included. Only for numbers above zero.
    Ratio { from: f64, to: f64 },
}

/// A statement in the terms of the flight model, which a test can decide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Claim {
    /// A flight from this throw gets one of these classes.
    Class { throw: Throw, one_of: &'static [Class] },
    /// The balance of the plane gets one of these verdicts.
    Balance { one_of: &'static [BalanceVerdict] },
    /// The number lies between the two bounds, both included, in the unit
    /// of the quantity.
    Number { quantity: Quantity, from: f64, to: f64 },
    /// The release speeds the plane takes (`Handling::throw_speeds`)
    /// include every speed between the two, m/s.
    TakesSpeeds { from: f64, to: f64 },
    /// The number of this plane stands in this relation to that of `than`.
    Compared { quantity: Quantity, relation: Relation, than: Subject },
}

/// The state of the plane's trim that a statement is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trim {
    /// The program as it is in its file. For a book plane that is the
    /// plane as folded, with flat wings.
    AsFolded,
    /// The elevator of the program set by the trim rule of the corpus
    /// (`docs/flight/corpus.md`, "The trim rule"). The sources speak of a
    /// plane that was test-flown and adjusted; this stands for it. Only
    /// for a plane with such an elevator (`Plane::elevator_lever`).
    ByRule,
}

/// One statement about the flight of one plane, to be decided by a test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Expectation {
    pub about: Subject,
    /// What the source says, in our words.
    pub says: &'static str,
    pub source: Source,
    pub trim: Trim,
    pub claim: Claim,
    /// What counts as a miss, in words. The test decides by `claim`; this
    /// line says the same to the reader.
    pub miss: &'static str,
}

/// A statement of a source that no test of the flight model can decide. It
/// is kept so that nobody turns it into an expectation after the flights.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub about: Subject,
    pub says: &'static str,
    pub work: Work,
    pub place: &'static str,
    /// Why no test can decide it.
    pub why: &'static str,
}
