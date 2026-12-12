//! The program that flies an entry (request 128): it builds the plane that
//! an entry names, in the trim the entry asks for, reads what the flight
//! model gives for it, and decides the entry as a hit, a miss or not
//! decided (`docs/flight/corpus.md`, "The rule for the test").
//!
//! It uses the model as it is and the ways of the crate:
//!
//! - the handling values of `FlightModel::handling`, with the default air
//!   and parameters;
//! - a throw flies as the throw screen's stiff paper flies it, through
//!   `simulate_paper` with the bending model that `paper-cli` and the
//!   screen build (default stiffness, loose layers), so it can fold up;
//! - the class of a flight is that of `FlightReport::new`.
//!
//! Nothing here knows a plane by name, and nothing here may change because
//! of what a plane of the corpus does in the air.

use std::fmt::Write as _;
use std::sync::Arc;
use std::thread;

use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, BalanceVerdict, BankAfterError, Environment, FlightModel, FlightReport, Handling, PaperMode,
    ThrowParams, simulate_paper,
};
use paper_fold::{FoldProgram, PlaneGeometry, fold, shape};
use paper_geom::Angle;

use crate::expectation::{Claim, Class, Quantity, Relation, Subject, Throw, Trim};
use crate::planes::rises;

/// A flight is cut off after this many seconds, as `paper-cli` cuts it off
/// by default. Every throw of the corpus lands long before.
const MAX_TIME: f64 = 60.0;

/// The air speed of the polar that gives the best glide ratio, m/s: the
/// speed of a toss and of the polars of the presets in the flight page
/// ("The polar of the unbent planes"). The speed changes only the
/// friction, slowly; one speed for every plane compares their shapes.
const POLAR_SPEED: f64 = 5.0;

/// The polar that gives the best glide ratio runs from 0° to the stall
/// angle in steps of this many degrees, as the test of the flattest glide
/// in `tests/handling.rs` does.
const POLAR_STEP: f64 = 0.5;

/// A plane as the flying program uses it: folded and shaped, with its
/// flight model and the handling values that model gives.
pub struct Airframe {
    pub geometry: PlaneGeometry,
    pub model: FlightModel,
    pub handling: Handling,
}

impl Airframe {
    /// Folds and shapes `program` and works out its handling. Panics if
    /// the plane does not fold or has no flight model: the fold test says
    /// that every plane folds, so this is a crash.
    pub fn new(program: &FoldProgram, name: &str) -> Airframe {
        let packet = fold(program).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let geometry = shape(&packet, &program.shape).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let model = FlightModel::new(&geometry).unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let handling = model.handling(&Environment::default(), &AeroParams::default());
        Airframe { geometry, model, handling }
    }

    /// The plane as the throw screen and `paper-cli` hand it to
    /// `simulate_paper`: with its bending model, or without one if the
    /// bending cannot be worked out.
    fn plane(&self) -> paper_flight::Plane {
        let structure = Structure::new(&self.geometry, &self.model, StiffnessParams::default());
        match structure.ok().and_then(|structure| FlexModel::new(&self.geometry, structure, Layers::Loose).ok()) {
            Some(flex) => paper_flight::Plane::Bendable(Arc::new(flex)),
            None => paper_flight::Plane::Unbendable(self.model.clone()),
        }
    }
}

/// The plane that an entry asks for.
#[allow(
    clippy::large_enum_variant,
    reason = "a few dozen are built per run and never moved in a loop; a box would only burden the matches"
)]
pub enum Prepared {
    /// The plane as folded (`rise` is `None`), or with the elevator that
    /// the trim rule set: its rear corners up by `rise` metres.
    Built { rise: Option<f64>, airframe: Airframe },
    /// The trim rule found no rise at which the plane is balanced: the
    /// verdict on the balance at each rise it tried, in metres.
    NoTrim { tried: Vec<(f64, BalanceVerdict)> },
}

impl Prepared {
    /// The trim in words, for the table.
    pub fn trim_words(&self) -> String {
        match self {
            Prepared::Built { rise: None, .. } => "as folded".to_owned(),
            Prepared::Built { rise: Some(rise), .. } => format!("elevator up {:.1} mm", rise * 1e3),
            Prepared::NoTrim { .. } => "no trim by the rule".to_owned(),
        }
    }
}

/// Steps 2 to 4 of the trim rule (`docs/flight/corpus.md`, "The trim
/// rule"): the first candidate, in the order given, whose balance the
/// model calls balanced. Each candidate is a rise in metres and the
/// program with its elevator bent that far.
pub fn first_balanced(name: &str, candidates: impl IntoIterator<Item = (f64, FoldProgram)>) -> Prepared {
    let mut tried = Vec::new();
    for (rise, program) in candidates {
        let airframe = Airframe::new(&program, name);
        let verdict = airframe.handling.balance.verdict();
        if verdict == BalanceVerdict::Balanced {
            return Prepared::Built { rise: Some(rise), airframe };
        }
        tried.push((rise, verdict));
    }
    Prepared::NoTrim { tried }
}

/// The plane `subject` in the trim `trim`.
fn prepare(subject: Subject, trim: Trim) -> Prepared {
    match (subject, trim) {
        (Subject::Preset(preset), Trim::AsFolded) => {
            Prepared::Built { rise: None, airframe: Airframe::new(&preset.program(), preset.id()) }
        }
        (Subject::Corpus(plane), Trim::AsFolded) => {
            Prepared::Built { rise: None, airframe: Airframe::new(&plane.program(), plane.file()) }
        }
        (Subject::Corpus(plane), Trim::ByRule) => first_balanced(
            plane.file(),
            rises().map(|rise| (rise, plane.with_elevator(rise).expect("the trim rule asks for an elevator"))),
        ),
        (Subject::Preset(preset), Trim::ByRule) => {
            panic!("{}: a preset has no elevator for the trim rule", preset.id())
        }
    }
}

/// The trim of the plane that an entry compares with: the entry's own
/// trim if the trim rule can set that plane, otherwise as folded. A preset
/// and a construction have no elevator of the rule; the page says that
/// they are always as folded.
fn yardstick_trim(than: Subject, trim: Trim) -> Trim {
    match (than, trim) {
        (Subject::Corpus(plane), Trim::ByRule) if plane.elevator_lever().is_some() => Trim::ByRule,
        _ => Trim::AsFolded,
    }
}

/// One statement to decide: the plane, its trim and the claim.
#[derive(Debug, Clone, Copy)]
pub struct Asked {
    pub about: Subject,
    pub trim: Trim,
    pub claim: Claim,
}

/// The answer to one statement (`docs/flight/corpus.md`, rules 2 and 3).
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// The model gave what the claim says. `gave` is what it gave.
    Hit { gave: String },
    /// The model gave something else.
    Miss { gave: String },
    /// The model gives no such number for this plane; `why` says why. It
    /// is not a hit.
    NotDecided { why: String },
}

/// A decision without its words: what a recorded result holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Hit,
    Miss,
    NotDecided,
}

impl Decision {
    pub fn verdict(&self) -> Verdict {
        match self {
            Decision::Hit { .. } => Verdict::Hit,
            Decision::Miss { .. } => Verdict::Miss,
            Decision::NotDecided { .. } => Verdict::NotDecided,
        }
    }

    /// What the model gave, or why it gave nothing.
    pub fn words(&self) -> &str {
        match self {
            Decision::Hit { gave } | Decision::Miss { gave } => gave,
            Decision::NotDecided { why } => why,
        }
    }

    fn judged(holds: bool, gave: String) -> Decision {
        if holds { Decision::Hit { gave } } else { Decision::Miss { gave } }
    }
}

/// Every plane that a list of statements needs, each in its trim, built
/// once.
pub struct Fleet {
    planes: Vec<((Subject, Trim), Prepared)>,
}

impl Fleet {
    /// Builds every plane that `asked` names, side by side.
    pub fn for_statements(asked: &[Asked]) -> Fleet {
        let mut keys: Vec<(Subject, Trim)> = Vec::new();
        for statement in asked {
            let mut needed = vec![(statement.about, statement.trim)];
            if let Claim::Compared { than, .. } = statement.claim {
                needed.push((than, yardstick_trim(than, statement.trim)));
            }
            for key in needed {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        let planes = thread::scope(|scope| {
            let handles: Vec<_> = keys
                .iter()
                .map(|&(subject, trim)| scope.spawn(move || ((subject, trim), prepare(subject, trim))))
                .collect();
            handles.into_iter().map(|handle| handle.join().expect("a plane panicked")).collect()
        });
        Fleet { planes }
    }

    pub fn get(&self, subject: Subject, trim: Trim) -> &Prepared {
        let found = self.planes.iter().find(|(key, _)| *key == (subject, trim));
        &found.unwrap_or_else(|| panic!("{subject:?} {trim:?} was not built")).1
    }

    /// Decides every statement of `asked`, side by side, in its order.
    pub fn decide_all(&self, asked: &[Asked]) -> Vec<Decision> {
        thread::scope(|scope| {
            let handles: Vec<_> = asked.iter().map(|statement| scope.spawn(move || self.decide(statement))).collect();
            handles.into_iter().map(|handle| handle.join().expect("a decision panicked")).collect()
        })
    }

    /// Decides one statement.
    ///
    /// - A plane that the trim rule cannot trim fails every statement that
    ///   asks for it trimmed (the trim rule, step 4): a miss.
    /// - A number that the model does not give for the plane leaves the
    ///   statement not decided, with the reason (rule 3). So does a plane
    ///   to compare with that the rule cannot trim: its number does not
    ///   exist.
    /// - "Takes the speeds from … to …" is a statement about a set. A plane
    ///   with a glide but no speed it takes gently has the empty set: a
    ///   miss. A plane without a glide has no set: not decided.
    pub fn decide(&self, asked: &Asked) -> Decision {
        let own = match self.get(asked.about, asked.trim) {
            Prepared::Built { airframe, .. } => airframe,
            Prepared::NoTrim { tried } => return Decision::Miss { gave: no_trim(tried) },
        };
        match asked.claim {
            Claim::Class { throw, one_of } => match class(own, throw) {
                Ok(class) => Decision::judged(one_of.contains(&class), format!("{class:?}")),
                Err(why) => Decision::NotDecided { why },
            },
            Claim::Balance { one_of } => {
                let verdict = own.handling.balance.verdict();
                Decision::judged(one_of.contains(&verdict), format!("{verdict:?}"))
            }
            Claim::Number { quantity, from, to } => match number(own, quantity) {
                Ok(value) => Decision::judged((from..=to).contains(&value), shown(quantity, value)),
                Err(why) => Decision::NotDecided { why: why.to_owned() },
            },
            Claim::TakesSpeeds { from, to } => {
                let glides = own.handling.balance.trim.and_then(|trim| trim.glide).is_some();
                match own.handling.throw_speeds() {
                    Some(speeds) => Decision::judged(
                        speeds.contains(from) && speeds.contains(to),
                        format!("{:.1} to {:.1} m/s", speeds.slowest, speeds.fastest),
                    ),
                    None if glides => Decision::Miss { gave: NO_GENTLE_SPEED.to_owned() },
                    None => Decision::NotDecided { why: NO_GLIDE.to_owned() },
                }
            }
            Claim::Compared { quantity, relation, than } => {
                let other = match self.get(than, yardstick_trim(than, asked.trim)) {
                    Prepared::Built { airframe, .. } => airframe,
                    Prepared::NoTrim { .. } => {
                        return Decision::NotDecided {
                            why: "the plane compared with has no trim by the rule, so its number does not exist"
                                .to_owned(),
                        };
                    }
                };
                compared(quantity, relation, number(own, quantity), number(other, quantity))
            }
        }
    }
}

fn no_trim(tried: &[(f64, BalanceVerdict)]) -> String {
    let mut words = "no rise of the rule balances it:".to_owned();
    for (rise, verdict) in tried {
        let _ = write!(words, " {:.1} mm {verdict:?};", rise * 1e3);
    }
    words.pop();
    words
}

const NO_GLIDE: &str = "it has no steady glide: it balances at no angle below its stall, or at zero lift";
const NO_GENTLE_SPEED: &str = "it takes no speed: its path dips by more than 30° even from its level speed";

/// What the claim of a comparison makes of two numbers.
fn compared(
    quantity: Quantity,
    relation: Relation,
    own: Result<f64, &'static str>,
    other: Result<f64, &'static str>,
) -> Decision {
    let (own, other) = match (own, other) {
        (Ok(own), Ok(other)) => (own, other),
        (Err(why), _) => return Decision::NotDecided { why: format!("this plane: {why}") },
        (_, Err(why)) => return Decision::NotDecided { why: format!("the plane compared with: {why}") },
    };
    let gave = format!("{} against {}", shown(quantity, own), shown(quantity, other));
    match relation {
        Relation::More => Decision::judged(own > other, gave),
        Relation::Less => Decision::judged(own < other, gave),
        Relation::NotLess => Decision::judged(own >= other, gave),
        Relation::Ratio { from, to } => {
            if own <= 0.0 || other <= 0.0 {
                return Decision::NotDecided { why: format!("{gave}: a ratio needs two numbers above zero") };
            }
            let ratio = own / other;
            Decision::judged((from..=to).contains(&ratio), format!("{gave}, ratio {ratio:.3}"))
        }
    }
}

/// The number `quantity` of the plane, in the unit that `Quantity` names,
/// or why the model gives none.
pub fn number(airframe: &Airframe, quantity: Quantity) -> Result<f64, &'static str> {
    let handling = &airframe.handling;
    let balance = &handling.balance;
    const NO_TRIM: &str = "it balances at no angle between −15° and its stall";
    match quantity {
        Quantity::GlideSpeed => {
            let trim = balance.trim.ok_or(NO_TRIM)?;
            trim.glide.map(|glide| glide.speed).ok_or("it balances at zero lift and has no glide")
        }
        Quantity::BestGlideRatio => best_glide_ratio(airframe),
        Quantity::StallSpeed => handling.stall_speed.ok_or("no surface lifts it"),
        Quantity::TrimAngle => balance.trim.map(|trim| trim.angle_of_attack.degrees()).ok_or(NO_TRIM),
        Quantity::StaticMargin => balance.static_margin().ok_or("no surface lifts it"),
        Quantity::YawStiffness => Ok(handling.yaw_stiffness),
        Quantity::SideslipStiffness => Ok(handling.sideslip_stiffness),
        Quantity::BankAfterError => match handling.bank_after_error {
            BankAfterError::Flown(bank) => Ok(bank.degrees()),
            BankAfterError::NotFlown => Err("the simulation refused the release with an error"),
        },
        Quantity::FastestThrow => match handling.throw_speeds() {
            Some(speeds) => Ok(speeds.fastest),
            None if balance.trim.and_then(|trim| trim.glide).is_some() => Err(NO_GENTLE_SPEED),
            None => Err(NO_GLIDE),
        },
    }
}

/// The greatest lift over drag of the plane's polar at [`POLAR_SPEED`],
/// from 0° to its stall angle.
fn best_glide_ratio(airframe: &Airframe) -> Result<f64, &'static str> {
    let stall = airframe.handling.balance.stall_angle.ok_or("no surface lifts it")?;
    let steps = (stall.degrees() / POLAR_STEP).floor() as u32;
    let angles: Vec<Angle> = (0..=steps).map(|step| Angle::from_degrees(f64::from(step) * POLAR_STEP)).collect();
    let polar = airframe.model.polar(&Environment::default(), &AeroParams::default(), POLAR_SPEED, &angles);
    polar.best_glide().map(|point| point.lift_to_drag()).ok_or("its polar has no point")
}

/// A number with its unit, for the table.
pub fn shown(quantity: Quantity, value: f64) -> String {
    match quantity {
        Quantity::GlideSpeed | Quantity::StallSpeed | Quantity::FastestThrow => format!("{value:.2} m/s"),
        Quantity::BestGlideRatio => format!("{value:.2}"),
        Quantity::TrimAngle | Quantity::BankAfterError => format!("{value:.1}°"),
        Quantity::StaticMargin => format!("{:.1} % of the length", value * 100.0),
        Quantity::YawStiffness | Quantity::SideslipStiffness => format!("{value:.3e} m³"),
    }
}

/// The class of the flight of `throw`, released at the plane's trim angle
/// of attack, or at the default angle of a throw (5°) if it has none, with
/// level wings and no error. Not decided if the simulation refuses the
/// throw.
fn class(airframe: &Airframe, throw: Throw) -> Result<Class, String> {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let release = ThrowParams {
        speed: throw.speed,
        elevation: Angle::from_degrees(throw.elevation),
        pitch_offset: airframe
            .handling
            .balance
            .trim
            .map_or(ThrowParams::default().pitch_offset, |trim| trim.angle_of_attack),
        release_height: throw.height,
        ..ThrowParams::default()
    };
    let (trajectory, _) = simulate_paper(airframe.plane(), PaperMode::Stiff, release, environment, params, MAX_TIME)
        .map_err(|error| format!("the simulation refused the throw: {error}"))?;
    let report =
        FlightReport::new(&trajectory, &airframe.handling, &params).expect("a trajectory starts with its release");
    Ok(Class::of(&report.class))
}

/// A claim in words, for the table.
pub fn claim_words(claim: &Claim) -> String {
    let quantity = |quantity: Quantity| match quantity {
        Quantity::GlideSpeed => "glide speed",
        Quantity::BestGlideRatio => "best glide ratio",
        Quantity::StallSpeed => "stall speed",
        Quantity::TrimAngle => "trim angle",
        Quantity::StaticMargin => "static margin",
        Quantity::YawStiffness => "yaw stiffness",
        Quantity::SideslipStiffness => "sideslip stiffness",
        Quantity::BankAfterError => "bank after a release error of 3°",
        Quantity::FastestThrow => "fastest throw it takes",
    };
    let subject = |subject: Subject| match subject {
        Subject::Corpus(plane) => format!("`{}`", plane.file()),
        Subject::Preset(preset) => format!("`{}`", preset.id()),
    };
    match claim {
        Claim::Class { throw, one_of } => {
            let classes: Vec<String> = one_of.iter().map(|class| format!("{class:?}")).collect();
            format!("class from {} m/s, {}° up: {}", throw.speed, throw.elevation, classes.join(" or "))
        }
        Claim::Balance { one_of } => {
            let verdicts: Vec<String> = one_of.iter().map(|verdict| format!("{verdict:?}")).collect();
            format!("verdict {}", verdicts.join(" or "))
        }
        Claim::Number { quantity: which, from, to } => format!("{} from {from} to {to}", quantity(*which)),
        Claim::TakesSpeeds { from, to } => format!("takes {from} to {to} m/s"),
        Claim::Compared { quantity: which, relation, than } => {
            let relation = match relation {
                Relation::More => "above".to_owned(),
                Relation::Less => "below".to_owned(),
                Relation::NotLess => "not below".to_owned(),
                Relation::Ratio { from, to } => format!("{from} to {to} times"),
            };
            format!("{} {relation} {}", quantity(*which), subject(*than))
        }
    }
}
