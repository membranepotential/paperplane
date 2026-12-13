//! Text of the throw screen (D18 "Words").
//!
//! What happened in a flight comes from `paper-flight` as typed data (D20):
//! a class, events and a tip. [`sentence`], [`event`] and [`tip`] put them
//! into words, each with a `match` that names every case, so a new class,
//! event or tip does not compile until it has words. Numbers in a sentence
//! come from that data, never from this file.

use paper_flight::{
    BalanceVerdict, FlightClass, FlightEvent, FlightNumbers, Handling, ModelError, Obstacle, Sideways, SimulationError,
    SpeedRange, Tip, YawStability,
};
use paper_geom::Angle;

use super::ThrowTab;
use super::flight::{Bend, Unbendable};
use super::forces::Force;
use super::settings::{FASTEST, Gauge, Paper, PaperStiffness, Strength, ThrowSettings};
use crate::ui::number::shown_number;
use crate::ui::widgets::Unit;

pub const THROW: &str = "Throw";
pub const FLIGHT: &str = "Flight";
pub const BALANCE: &str = "Balance";

// The throw panel.
/// The switch between aim and hold and setting the throw by numbers. Not
/// "Exact values": it did not say what the values are of (request 85).
pub const EXACT: &str = "Set the throw by numbers";
/// [`EXACT`] in a sheet too narrow for it and "Paper bends" in one row.
pub const EXACT_SHORT: &str = "By numbers";
pub const SPEED: &str = "Speed";
pub const ANGLE: &str = "Angle";
pub const DIRECTION: &str = "Direction";
pub const TILT: &str = "Tilt";
pub const BANK: &str = "Bank";
// `SERIES`, `RANGE` and the hints of a series name its number of throws.
const _: () = assert!(super::SERIES_THROWS == 20, "the texts of a series say 20 throws");
/// Short, so that the throw panel fits a window 800 points high (review of
/// step A1, finding 8): the rows under it name what the arrow sets.
pub const AIM_HELP: &str = "Drag the arrow, then click the plane.";
pub const AIM_HELP_TOUCH: &str = "Drag the arrow, then tap the plane.";
/// The line under the timeline (D119); left out on a touch screen.
pub const SCRUB_HINT: &str = "Shift and drag in the view to scrub.";
pub const STRAIGHT: &str = "straight";

/// A direction across the hall, such as "3° left".
pub fn direction(heading: Angle) -> String {
    side(heading, "left", "right").unwrap_or_else(|| STRAIGHT.to_owned())
}

/// `angle` with the name of its side, or `None` if it rounds to zero.
fn side(angle: Angle, negative: &str, positive: &str) -> Option<String> {
    let degrees = angle.degrees().round();
    (degrees != 0.0)
        .then(|| format!("{} {}", Unit::Degrees.format(degrees.abs()), if degrees < 0.0 { negative } else { positive }))
}

// The charge gauge and the speed slider.
pub const CANCEL: &str = "Cancel";
/// Beside the band of the speeds the plane takes.
pub const GLIDES: &str = "glides";
/// Beside the mark of the speed above which the plane stands on its tail
/// or goes over (`SpeedRange::loops_above`).
pub const LOOPS: &str = "rears up";
/// Beside the mark of the slowest speed at which a throw can fold the
/// plane up (`Airframe::can_fold_from`, D77).
pub const MAY_FOLD: &str = "can fold up";
/// Under the speeds while the scan for that mark runs (D77): without it, a
/// slider without a mark would read as "never folds up". It stands in a
/// place of its own height (D80).
pub const SEEKING_MARK: &str = "Looking for the speed it can fold up at.";

pub fn strength(strength: Strength) -> &'static str {
    match strength {
        Strength::Toss => "toss",
        Strength::Firm => "firm throw",
        Strength::Hard => "hard throw",
    }
}

/// The speeds this plane takes, in one line: what the yellow band and the
/// mark at the gauge and under the speed slider mean. A plane that only
/// glides slower than a hand throws has no band there, and the line says
/// so. A plane without such speeds says why. A plane that goes over the
/// top only above the slider's top ([`FASTEST`]) gets the top named
/// instead: up to it, it does not loop.
///
/// `handling` is worked out for the plane's stiff shape. With the switch
/// "Paper bends" on (`paper`) the line says so: it names stiff paper,
/// which the plane bending in the air may not match (R13, D77).
pub fn speeds(handling: &Handling, paper: Paper) -> String {
    let speeds = handling.throw_speeds();
    let gentlest = Gauge::for_plane(speeds.as_ref()).gentlest();
    // No throw is faster than the slider's top: past it, the line names the
    // top, up to which a level throw does not go over the top. It may still
    // rear up there: between `fastest` and `loops_above` its path swings
    // up by more than 30°.
    let rears = |loops_above: f64| match loops_above > FASTEST {
        false => format!("Above {} it rears up or loops.", Unit::MetresPerSecond.format(loops_above)),
        true => format!("Up to {} it does not loop.", Unit::MetresPerSecond.format(FASTEST)),
    };
    let glides = |slowest: f64, fastest: f64| {
        let slowest = shown_number(slowest, Unit::MetresPerSecond.decimals());
        format!("{slowest} to {}", Unit::MetresPerSecond.format(fastest))
    };
    match (speeds, handling.balance.verdict()) {
        (Some(SpeedRange { slowest, fastest, loops_above }), _) if fastest < gentlest => format!(
            "{} glides only at {}, slower than a hand throws. {}",
            capitalised(it(paper)),
            glides(slowest, fastest),
            rears(loops_above)
        ),
        (Some(SpeedRange { slowest, fastest, loops_above }), _) => {
            format!("Yellow: {} glides when thrown at {}. {}", it(paper), glides(slowest, fastest), rears(loops_above))
        }
        (None, verdict) => {
            let line = match verdict {
                // Not "no speed makes it glide": thrown hard, such a plane
                // still flies a good way (request 89). It finds no steady
                // glide, the line's subject.
                BalanceVerdict::NoseHeavy => "it finds no steady glide: the air tips its nose down and it dives.",
                BalanceVerdict::TailHeavy => "it finds no steady glide: the air lifts its nose and it stalls.",
                BalanceVerdict::Balanced => "it glides, but its path dips steeply first at every speed.",
            };
            capitalised(&with_stiff_paper(line, paper))
        }
    }
}

/// What becomes of the small error every hand makes at the release: the
/// plane straightens itself, or it turns further and further away. Like
/// [`speeds`], worked out for stiff paper, and said so while the switch
/// "Paper bends" is on.
pub fn release_error(yaw: YawStability, paper: Paper) -> String {
    let line = match yaw {
        YawStability::Restoring => "a small error of the release dies down.",
        YawStability::Diverging => "a small error of the release grows.",
    };
    capitalised(&with_stiff_paper(line, paper))
}

/// The plane as the subject of a line about its stiff handling: "it", and
/// with bending paper "with stiff paper it".
fn it(paper: Paper) -> &'static str {
    match paper {
        Paper::Stiff => "it",
        Paper::Bending => "with stiff paper it",
    }
}

/// `clause`, a line about the plane with stiff paper, as it reads with
/// `paper`: unchanged with stiff paper, led by "with stiff paper" with
/// bending paper, which keeps every word of it true.
fn with_stiff_paper(clause: &str, paper: Paper) -> String {
    match paper {
        Paper::Stiff => clause.to_owned(),
        Paper::Bending => format!("with stiff paper, {clause}"),
    }
}

/// `line` with a capital first letter.
fn capitalised(line: &str) -> String {
    let mut letters = line.chars();
    letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect()
}

// The balance drawing.
pub const NOSE: &str = "nose";
pub const TAIL: &str = "tail";
pub const CENTRE_OF_MASS: &str = "centre of mass";
/// The neutral point near zero angle of attack. Named by what it is there,
/// and nothing more: at larger angles the lift acts further back (see the
/// limits of validity at `paper_flight::Balance`).
pub const LIFT_AT_SMALL_ANGLES: &str = "lift at small angles";
/// The neutral point at the angle of attack the plane glides at.
pub const LIFT_IN_THE_GLIDE: &str = "lift in the glide";
/// The angle of attack at which the air holds the plane. Not "balances":
/// the word reads as the weight alone (request 104).
pub const TRIM_ANGLE: &str = "Settles at";

/// The name of the readout of the steady flight the plane settles into.
/// That of a nose-heavy plane is steeper than 30°, which the verdict above
/// it, the line about the speeds and the result card all call a dive.
pub fn steady_flight(verdict: BalanceVerdict) -> &'static str {
    match verdict {
        BalanceVerdict::NoseHeavy => "Dives at",
        BalanceVerdict::Balanced | BalanceVerdict::TailHeavy => "Glides at",
    }
}

/// What the balance means for the flight (D18 "The three drawings"), in
/// words of what the air does to the plane: whether its forces hold the
/// plane at an angle it can fly at. Words of weight alone ("nose-heavy",
/// "balanced") read as the centre of mass, which a bent corner does not
/// move (request 104). The fold screen's balance panel shows it too.
pub fn verdict(verdict: BalanceVerdict) -> &'static str {
    match verdict {
        BalanceVerdict::NoseHeavy => "The air tips its nose down: it dives",
        BalanceVerdict::Balanced => "The air holds it level: it glides",
        BalanceVerdict::TailHeavy => "The air lifts its nose: it stalls or tumbles",
    }
}

/// A glide by its speed and its path below the horizon, such as "9.7 m/s,
/// 35° down".
pub fn glide(speed: f64, descent: Angle) -> String {
    format!("{}, {} down", Unit::MetresPerSecond.format(speed), Unit::Degrees.format(descent.degrees()))
}

// The flight panel.
pub const DISTANCE: &str = "Distance";
pub const TIME: &str = "Time";
pub const ANGLE_OF_ATTACK: &str = "Angle of attack";
pub const STALL: &str = "stall";
pub const THROWS: &str = "Throws";
/// In place of a value there is none of yet.
pub const NO_VALUE: &str = "–";

/// How far a series has come, such as "7 of 20".
pub fn progress(done: usize, of: usize) -> String {
    format!("{done} of {of}")
}

/// The axes of the flight record with how far they reach.
pub fn distance_axis(metres: f64) -> String {
    format!("distance, to {} m", shown_number(metres, 0))
}

pub fn height_axis(metres: f64) -> String {
    format!("height, to {} m", shown_number(metres, 0))
}

// The tools.
pub const REPLAY: &str = "Slow-motion replay";
/// The same button on the short card of a small view.
pub const REPLAY_SHORT: &str = "Replay";
/// The words of the tools: in full, or short where the view of a phone
/// has no room for them ([`TOOLS`], [`TOOLS_SHORT`]).
#[derive(Debug, Clone, Copy)]
pub struct ToolWords {
    pub series: &'static str,
    pub stop_series: &'static str,
    pub skip: &'static str,
    /// Throws the throw set up once more, a little different, as a hand
    /// repeats a throw (D90).
    pub repeat: &'static str,
    pub follow: &'static str,
    /// Back from the player's own view of the plane in the hand.
    pub reset_view: &'static str,
    pub show_card: &'static str,
    /// The switch of the force arrows (D115).
    pub forces: &'static str,
}

pub const TOOLS: ToolWords = ToolWords {
    series: "Throw it 20 times",
    stop_series: "Stop",
    skip: "Skip to the end",
    repeat: "Repeat the throw",
    follow: "Follow the plane",
    reset_view: "Reset the view",
    show_card: "Show the result",
    forces: FORCES,
};

/// The tools where the full words take more lines: in a side panel, and on
/// the view of a phone.
pub const TOOLS_SHORT: ToolWords = ToolWords {
    series: "20 throws",
    stop_series: "Stop",
    skip: "Skip",
    repeat: "Repeat",
    follow: "Follow",
    reset_view: "Reset view",
    show_card: "Result",
    forces: FORCES,
};

// The force arrows (D115).
pub const FORCES: &str = "Forces";
/// The tooltip of the switch "Forces": what the numbers of the labels mean.
pub const FORCES_NOTE: &str = "The forces on the plane, in times its weight.";

/// The label of a force arrow: its name and the force in times the weight,
/// with one decimal, such as "Lift 1.0×".
pub fn force_label(force: Force, times_weight: f64) -> String {
    let name = match force {
        Force::Weight => "Weight",
        Force::Lift => "Lift",
        Force::Drag => "Drag",
    };
    format!("{name} {times_weight:.1}×")
}
pub const HIDE_CARD: &str = "Hide";
pub const SLOW_MOTION: &str = "Slow motion";
pub const CLOSE_REPLAY: &str = "Back to the result";

// The result card.
pub const THROW_AGAIN: &str = "Throw again";
pub const CHANGE_PLANE: &str = "Change the plane";
pub const RANGE: &str = "Distance of 20 throws";
pub const NONE_LANDED: &str = "none landed";

/// Distance and time in one line, for the short card of a small view, such
/// as "5.3 m in 1.2 s".
pub fn result_line(distance: f64, seconds: f64) -> String {
    format!("{} in {}", Unit::Metres.format(distance), Unit::Seconds.format(seconds))
}

/// A range of distances, such as "18.2 to 23.1 m".
pub fn range(shortest: f64, longest: f64) -> String {
    format!("{} to {}", shown_number(shortest, Unit::Metres.decimals()), Unit::Metres.format(longest))
}

fn to_the(side: Sideways) -> &'static str {
    match side {
        Sideways::Left => "to the left",
        Sideways::Right => "to the right",
    }
}

/// "twice", "3 times"; nothing for once.
fn times(count: u32) -> String {
    match count {
        0 | 1 => String::new(),
        2 => " twice".to_owned(),
        more => format!(" {more} times"),
    }
}

/// What happened, in one sentence (D18 "What happened").
pub fn sentence(class: &FlightClass) -> String {
    match *class {
        // The report calls a flight a glide by how it ends, also one whose
        // path dipped steeply first, so the sentence claims no steadiness.
        FlightClass::Glide => "Glided to the floor.".to_owned(),
        FlightClass::Dive => "Dived into the floor.".to_owned(),
        FlightClass::StallAndRecovery => "Stalled, then recovered.".to_owned(),
        FlightClass::StallAndDrop => "Stalled and dropped.".to_owned(),
        FlightClass::RepeatedStalls { stalls } => format!("Stalled{}.", times(stalls)),
        FlightClass::Loop { loops } => format!("Looped{}.", times(loops)),
        FlightClass::Tumble { turns } => format!("Tumbled{}.", times(turns)),
        FlightClass::RolledOver { direction } => format!("Rolled over {}.", to_the(direction)),
        // A course that went all the way around is a spiral (D20).
        FlightClass::TurnedAway { direction, turn } if turn.degrees() >= 360.0 => {
            format!("Spiralled down {}.", to_the(direction))
        }
        FlightClass::TurnedAway { direction, turn: _ } => format!("Turned away {}.", to_the(direction)),
        FlightClass::HitWall => "Hit the wall.".to_owned(),
        FlightClass::HitCeiling => "Hit the roof.".to_owned(),
        // Which part gave way has no name a player knows. Not why: a slow
        // toss that climbs steeply folds some planes up too (R13). The card
        // says when and how fast ([`folded_up`]).
        FlightClass::FoldedUp { member: _ } => "Folded up in the air.".to_owned(),
    }
}

/// What to try next with a sheet that nobody folded.
pub const FOLD_IT_FIRST: &str = "A flat sheet has no heavy nose. Fold it into a plane first.";

/// What the card advises after a flight with `tip`. For a flat sheet (see
/// `flight::is_flat_sheet`) every tip about the plane's form is the same
/// one: such a sheet has no nose to fold more layers into and no trailing
/// edge to speak of, and what it needs is folds. A tip about the throw
/// stays, because it is true of a sheet too.
pub fn advice(tip_of_the_report: &Tip, flat_sheet: bool) -> String {
    let about_the_form = matches!(
        tip_of_the_report,
        Tip::MoveWeightForward | Tip::BendTrailingEdgeUp | Tip::AddFinAtTail | Tip::EvenOutTheSides
    );
    if flat_sheet && about_the_form { FOLD_IT_FIRST.to_owned() } else { tip(tip_of_the_report) }
}

/// What to try next, in one sentence, with the number where the tip has one.
pub fn tip(tip: &Tip) -> String {
    match *tip {
        Tip::ThrowFaster { above } => format!("Throw it faster, above {}.", Unit::MetresPerSecond.format(above)),
        Tip::ThrowSlower { below: Some(below) } => {
            format!("Throw it slower, below {}.", Unit::MetresPerSecond.format(below))
        }
        Tip::ThrowSlower { below: None } => "Throw it slower.".to_owned(),
        Tip::ThrowFlatter => "Throw it flatter.".to_owned(),
        Tip::MoveWeightForward => "Move weight forward: fold more layers into the nose.".to_owned(),
        Tip::BendTrailingEdgeUp => "Bend the trailing edge up a little.".to_owned(),
        Tip::ThrowStraighter => "Throw it straighter.".to_owned(),
        Tip::AddFinAtTail => "It needs more fin at the tail.".to_owned(),
        Tip::EvenOutTheSides => "The two sides differ: make them alike.".to_owned(),
    }
}

/// What happened at one moment of a flight, for the list under the flight
/// record and for the hint line of the replay.
pub fn event(event: &FlightEvent) -> String {
    // The air force as a multiple of the plane's weight.
    let load = |load_factor: f64| format!("{} times its weight", shown_number(load_factor, 0));
    match *event {
        FlightEvent::Stalled { time: _ } => "Stall begins".to_owned(),
        FlightEvent::Recovered { time: _ } => "Recovered".to_owned(),
        FlightEvent::Looped { time: _ } => "Loop complete".to_owned(),
        FlightEvent::TumbledOver { time: _ } => "Tumbled over".to_owned(),
        FlightEvent::RolledOver { time: _, direction } => format!("Rolled over {}", to_the(direction)),
        FlightEvent::TurnedAway { time: _, direction } => format!("Turned away {}", to_the(direction)),
        FlightEvent::Strained { time: _, member: _, load_factor } => format!("Strained by {}", load(load_factor)),
        FlightEvent::Touched { time: _, obstacle } => match obstacle {
            Obstacle::Floor => "Touched the floor".to_owned(),
            Obstacle::BackWall => "Hit the wall behind the throw line".to_owned(),
            Obstacle::FarWall => "Hit the far wall".to_owned(),
            Obstacle::SideWall => "Hit a side wall".to_owned(),
            Obstacle::Roof => "Hit the roof".to_owned(),
            Obstacle::RoofBeam => "Hit a beam under the roof".to_owned(),
        },
        FlightEvent::FoldedUp { time: _, member: _, load_factor } => format!("Folded up under {}", load(load_factor)),
    }
}

/// An event with its time, such as "0.4 s: Stall begins".
pub fn event_at(at: &FlightEvent) -> String {
    format!("{}: {}", Unit::Seconds.format(at.time()), event(at))
}

/// What happened in a flight that ended on `ended_on`, and where: the
/// surface it hit is named wherever it was hit (review R16), and the throw
/// line where it ended `behind` it. On the floor ahead of the line the
/// class says it all.
pub fn what_happened(class: &FlightClass, ended_on: Option<Obstacle>, behind: bool) -> String {
    let there = if behind { " behind the throw line" } else { "" };
    let what = match ended_on {
        None => return sentence(class),
        Some(Obstacle::Floor) if behind => return format!("{} It came down{there}.", sentence(class)),
        Some(Obstacle::Floor) => return sentence(class),
        // Always behind the line, and named so.
        Some(Obstacle::BackWall) => "the wall behind the throw line".to_owned(),
        Some(Obstacle::FarWall) => "the far wall".to_owned(),
        Some(Obstacle::SideWall) => format!("a side wall{there}"),
        Some(Obstacle::Roof) => format!("the roof{there}"),
        Some(Obstacle::RoofBeam) => format!("a beam under the roof{there}"),
    };
    match class {
        FlightClass::HitWall | FlightClass::HitCeiling => format!("Hit {what}."),
        _ => format!("{} It hit {what}.", sentence(class)),
    }
}

/// What the mark "can fold up" is for: a throw `elevation` up, to the
/// nearest 5°, with the paper set (D77). The mark moves with the angle and
/// the paper, and comes and goes with them: The Basic's with bending paper
/// by 5 m/s between 10° and 45° up. The line names both, because the owner
/// took a mark that came and went for a bug (request 88). It is short
/// enough for one line of a panel, as the lines that take its place are
/// (D80).
pub fn fold_mark_for(elevation: Angle) -> String {
    format!("\"Can fold up\" is for this paper, {} up.", Unit::Degrees.format(elevation.degrees()))
}

/// In the place of [`fold_mark_for`] once the scan found no mark (D77,
/// D80): every test throw `elevation` up with this paper held.
pub fn no_fold_for(elevation: Angle) -> String {
    format!("No test throw {} up folded it up.", Unit::Degrees.format(elevation.degrees()))
}

/// What happened to a plane that folded up (R13, D77): as it left the
/// hand (`in_the_hand`), or `after` seconds in the air, at `speed`. It
/// says nothing of why: a hard throw, and also a slow toss that climbs
/// steeply, can do it.
pub fn folded_up(in_the_hand: bool, after: f64, speed: f64) -> String {
    if in_the_hand {
        "Folded up as it left the hand.".to_owned()
    } else {
        format!(
            "Folded up in the air {} after the release, at {}.",
            Unit::Seconds.format(after),
            Unit::MetresPerSecond.format(speed)
        )
    }
}

/// The mark "can fold up" on the card of a plane that folded up: the
/// slowest speed at which a throw at the angles of this one folded it up,
/// and that every slower test throw held (D77).
pub fn can_fold_from(speed: f64) -> String {
    format!("It can fold up from {} on. Every slower test throw held.", Unit::MetresPerSecond.format(speed))
}

/// The sentence of a flight that was still in the air when it was stopped.
pub fn cut_off(seconds: f64) -> String {
    format!("Still in the air after {}. The flight was stopped there.", Unit::Seconds.format(seconds))
}

/// What the distance of the card measures, for a flight where that is not
/// plain: one that went aside, so that it flew further over the floor than
/// it came down the hall. `None` where both are the same at the card's one
/// decimal.
pub fn measured(numbers: &FlightNumbers) -> Option<String> {
    let shown = |metres: f64| (metres * 10.0).round();
    (shown(numbers.flown) > shown(numbers.distance)).then(|| {
        format!(
            "It flew {} over the floor. The distance is measured along the hall.",
            Unit::Metres.format(numbers.flown)
        )
    })
}

/// What most throws of a series did, such as "14 of 20: glided to the
/// floor."
pub fn most_often(count: usize, of: usize, sentence: &str) -> String {
    let mut letters = sentence.chars();
    let lower: String = letters.next().into_iter().flat_map(char::to_lowercase).chain(letters).collect();
    format!("{count} of {of}: {lower}")
}

/// A throw in words, such as "9.3 m/s, 12° up, 1° left, nose 5° up, banked
/// 2° right".
fn described(thrown: &ThrowSettings) -> String {
    let angles = thrown.angles;
    let mut parts = vec![Unit::MetresPerSecond.format(thrown.speed)];
    parts.push(side(angles.elevation, "down", "up").unwrap_or_else(|| "level".to_owned()));
    parts.extend(side(angles.heading, "left", "right"));
    parts.extend(side(angles.tilt, "down", "up").map(|tilt| format!("nose {tilt}")));
    parts.extend(side(angles.bank, "left", "right").map(|bank| format!("banked {bank}")));
    parts.join(", ")
}

/// The values that were really thrown, such as "Thrown at 9.3 m/s, 12° up,
/// 1° left, nose 5° up, banked 2° right."
pub fn thrown(thrown: &ThrowSettings) -> String {
    format!("Thrown at {}.", described(thrown))
}

/// The throw that the throws of a series repeat with small changes.
pub fn series_of(base: &ThrowSettings) -> String {
    format!("Each close to {}.", described(base))
}

// The section "Simulation" of the throw panel (request 186).
pub const SIMULATION: &str = "Simulation";
pub const SIMULATION_NOTE: &str = "How the paper behaves in the air.";
pub const STIFFNESS: &str = "Stiffness";
pub const STIFFNESS_NOTE: &str =
    "How stiff the paper is, against copy paper. The plane is worked out anew when you let go.";

/// The paper's stiffness as the slider reads it, such as "1.0× copy paper"
/// or "0.59× copy paper".
pub fn stiffness(stiffness: PaperStiffness) -> String {
    let times = stiffness.times();
    format!("{}× copy paper", shown_number(times, if times < 1.0 { 2 } else { 1 }))
}

// The switch "Paper bends" (D73).
pub const PAPER_BENDS: &str = "Paper bends";
/// True of every plane that bends. Whether and from which speed it folds
/// up is the speed slider's mark (D77): most planes of the gallery hold at
/// every speed, and The Basic folds up from a slow toss 45° up.
pub const PAPER_BENDS_NOTE: &str = "The wings give way under the air.";
/// The flight panel's readout of the largest turn of a part so far.
pub const BENT: &str = "Bent up to";

/// While the bending model of the plane is worked out
/// (`Readiness::Waiting`). Stiff paper needs it too: both papers fold up
/// by its rule (D68).
pub fn preparing(paper: Paper) -> &'static str {
    match paper {
        Paper::Stiff => "Working out when this plane folds up.",
        Paper::Bending => "Working out how this paper bends.",
    }
}

/// Why a plane has no bending model: it flies stiff with either paper, and
/// without the model nothing tells when it would fold up.
pub fn cannot_bend(why: Unbendable) -> &'static str {
    match why {
        Unbendable::NoStiffness | Unbendable::Model(_) => {
            "How this plane bends cannot be worked out, so it flies stiff and never folds up."
        }
    }
}

/// On the card of a flight of bending paper that left the hand unbent
/// (`ReleaseShape::Unsettled`, D61): the air then bent it with a swing that
/// a real throw does not have.
pub const LEFT_UNBENT: &str = "It left the hand unbent: its bend at the release could not be worked out.";

/// How the paper of a flight behaved, on its card: how far it bent at its
/// folds and between them (weakness 161), `None` for stiff paper. A plane
/// without a fold that turns, such as a blank sheet, names only the bend
/// in the paper.
pub fn paper_of(bend: Option<Bend>) -> String {
    let degrees = |angle: Angle| Unit::Degrees.format(angle.degrees());
    match bend {
        None => "Stiff paper.".to_owned(),
        Some(Bend { at_fold: Some(fold), inside: Some(inside) }) => {
            format!("Bending paper: bent up to {} at a fold, {} between folds.", degrees(fold), degrees(inside))
        }
        Some(Bend { at_fold: Some(fold), inside: None }) => {
            format!("Bending paper: bent up to {} at a fold.", degrees(fold))
        }
        Some(Bend { at_fold: None, inside: Some(inside) }) => format!("Bending paper: bent up to {}.", degrees(inside)),
        Some(Bend { at_fold: None, inside: None }) => "Bending paper.".to_owned(),
    }
}

/// How the paper of a series behaved, on its card, and how many of its
/// `of` throws folded up.
pub fn paper_of_series(paper: Paper, folded: usize, of: usize) -> String {
    let paper = match paper {
        Paper::Stiff => "Stiff paper.",
        Paper::Bending => "Bending paper.",
    };
    match folded {
        0 => format!("{paper} None folded up."),
        folded => format!("{paper} {folded} of {of} folded up."),
    }
}

// The hint line. The lines for touch fit a phone 320 points wide.
pub const HINT_AIM: &str = "Drag the arrow to aim. Click the plane to throw, hold it to charge. Drag the hall to turn the view, scroll to zoom.";
pub const HINT_AIM_TOUCH: &str = "Drag the arrow, then tap or hold the plane.";
pub const HINT_EXACT: &str =
    "Set the throw at the left or drag the arrow, then click the plane or press Space. Drag the hall to turn the view.";
/// Where the panels are tabs of one sheet: a narrow or low window.
pub const HINT_EXACT_SHEET: &str =
    "Drag the arrow or set the throw in the Throw tab, then click the plane. Drag the hall to look around.";
pub const HINT_EXACT_TOUCH: &str = "Drag the arrow, then tap the plane.";
pub const HINT_CHARGING: &str = "Let go to throw. Escape, the right button or the Cancel field calls it off.";
pub const HINT_CHARGING_TOUCH: &str = "Lift to throw, or drag onto Cancel.";
/// While a throw waits for the bending model (D77), with either paper:
/// stiff paper folds up by its rule too (D68). It fits a phone 320 points
/// wide.
pub const HINT_WAITING: &str = "One moment: working out how this plane bends. Then it flies.";
pub const HINT_FLYING: &str =
    "Click the plane or press Space to skip to the end. Drag to turn the view, scroll to zoom.";
pub const HINT_FLYING_TOUCH: &str = "Tap the plane to skip. Drag to look around.";
pub const HINT_SKIPPING: &str = "Skipping to the end.";
pub const HINT_LANDED: &str =
    "Throw again, or a click on the plane, puts it back in the hand. Drag to turn the view, scroll to zoom.";
pub const HINT_LANDED_TOUCH: &str = "Tap the plane for the next throw.";
/// After a landing, where the plane lies under a card, a button or the
/// hint, or outside the view: no press on it can be aimed.
pub const HINT_LANDED_HIDDEN: &str = "Throw again for the next throw. Drag to turn the view, scroll to zoom.";
pub const HINT_LANDED_HIDDEN_TOUCH: &str = "Throw again for the next throw.";
pub const HINT_REPLAY: &str = "Drag the slider to any moment of the flight. The marks are what happened.";
pub const HINT_REPLAY_TOUCH: &str = "Drag the slider to any moment.";
pub const HINT_SERIES: &str = "Throwing 20 times with small changes in speed and angles.";
pub const HINT_SERIES_TOUCH: &str = "20 throws, each a little different.";
pub const HINT_SERIES_DONE: &str = "Every line is one of the 20 throws. Throw again for the next throw.";
pub const HINT_SERIES_DONE_TOUCH: &str = "Throw again for the next throw.";

// What stops a throw.

/// Why this plane cannot fly at all, and what to do.
pub fn cannot_fly(error: &ModelError) -> &'static str {
    match error {
        ModelError::Empty => "This plane has no paper, so it cannot fly. Go back and fold it again.",
    }
}

/// Why this throw cannot start, and what to do.
pub fn cannot_start(error: &SimulationError) -> String {
    match error {
        SimulationError::OutOfRange { quantity, .. } => {
            format!("This throw cannot be flown: {quantity} must be {}. Change the throw.", quantity.expected())
        }
        SimulationError::StartsOutsideHall { obstacle, .. } => {
            let what = match obstacle {
                Obstacle::Floor => "the floor",
                Obstacle::BackWall => "the wall behind the thrower",
                Obstacle::FarWall => "the far wall",
                Obstacle::SideWall => "a side wall",
                Obstacle::Roof => "the roof",
                Obstacle::RoofBeam => "a beam under the roof",
            };
            format!("The plane does not fit between the thrower's hand and {what}. Change the plane.")
        }
    }
}

pub fn tab(tab: ThrowTab) -> &'static str {
    match tab {
        ThrowTab::Throw => THROW,
        ThrowTab::Flight => FLIGHT,
    }
}

#[cfg(test)]
mod tests {
    use paper_flight::Quantity;
    use paper_flight::structure::{Half, Member};

    use super::*;
    use crate::throw_stage::settings::{ReleaseAngles, SLOWEST_HAND};

    fn classes() -> Vec<FlightClass> {
        let turn = Angle::from_degrees(80.0);
        vec![
            FlightClass::Glide,
            FlightClass::Dive,
            FlightClass::StallAndRecovery,
            FlightClass::StallAndDrop,
            FlightClass::RepeatedStalls { stalls: 3 },
            FlightClass::Loop { loops: 1 },
            FlightClass::Tumble { turns: 2 },
            FlightClass::RolledOver { direction: Sideways::Left },
            FlightClass::TurnedAway { direction: Sideways::Right, turn },
            FlightClass::HitWall,
            FlightClass::HitCeiling,
            FlightClass::FoldedUp { member: Member::Half(Half::Left) },
        ]
    }

    #[test]
    fn every_class_has_one_sentence_in_the_plain_style() {
        let sentences: Vec<String> = classes().iter().map(sentence).collect();
        for told in &sentences {
            assert!(told.ends_with('.') && told.matches('.').count() == 1, "one sentence: {told}");
            assert!(told.starts_with(char::is_uppercase) && !told.contains("  "), "{told}");
        }
        let mut distinct = sentences.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), sentences.len(), "no two classes read the same: {sentences:?}");
        assert_eq!(sentence(&FlightClass::Loop { loops: 1 }), "Looped.");
        assert_eq!(sentence(&FlightClass::Loop { loops: 2 }), "Looped twice.");
        assert_eq!(sentence(&FlightClass::Tumble { turns: 3 }), "Tumbled 3 times.");
        assert_eq!(sentence(&FlightClass::RepeatedStalls { stalls: 2 }), "Stalled twice.");
        assert_eq!(sentence(&FlightClass::RepeatedStalls { stalls: 4 }), "Stalled 4 times.");
        // The report calls a flight a glide by how it ends; a path that
        // dipped steeply first is one too, so the card claims no more.
        assert_eq!(sentence(&FlightClass::Glide), "Glided to the floor.");
        // A fold-up names no cause: a slow toss can do it too (R13).
        assert_eq!(sentence(&FlightClass::FoldedUp { member: Member::Half(Half::Left) }), "Folded up in the air.");
        assert_eq!(sentence(&FlightClass::RolledOver { direction: Sideways::Left }), "Rolled over to the left.");
        let around =
            |degrees: f64| FlightClass::TurnedAway { direction: Sideways::Right, turn: Angle::from_degrees(degrees) };
        assert_eq!(sentence(&around(100.0)), "Turned away to the right.");
        assert_eq!(sentence(&around(400.0)), "Spiralled down to the right.", "a full circle is a spiral");
        assert_eq!(most_often(14, 20, &sentence(&FlightClass::Glide)), "14 of 20: glided to the floor.");
    }

    /// A flight says what it hit, named by the obstacle the flight met,
    /// ahead of the throw line too (review R16), and where it ended if that
    /// was behind the line: on the floor it came down there.
    #[test]
    fn a_flight_says_what_it_hit_and_where_it_ended() {
        let hit = |class: FlightClass, obstacle: Obstacle, behind: bool| what_happened(&class, Some(obstacle), behind);
        assert_eq!(hit(FlightClass::HitWall, Obstacle::BackWall, true), "Hit the wall behind the throw line.");
        assert_eq!(hit(FlightClass::HitWall, Obstacle::SideWall, true), "Hit a side wall behind the throw line.");
        assert_eq!(hit(FlightClass::HitCeiling, Obstacle::Roof, true), "Hit the roof behind the throw line.");
        let looped = hit(FlightClass::Loop { loops: 1 }, Obstacle::BackWall, true);
        assert_eq!(looped, "Looped. It hit the wall behind the throw line.");
        let rolled = hit(FlightClass::RolledOver { direction: Sideways::Left }, Obstacle::RoofBeam, true);
        assert_eq!(rolled, "Rolled over to the left. It hit a beam under the roof behind the throw line.");
        let glided = hit(FlightClass::Glide, Obstacle::Floor, true);
        assert_eq!(glided, "Glided to the floor. It came down behind the throw line.");
        // Ahead of the line: no "Hit the ceiling." in a hall without one.
        assert_eq!(hit(FlightClass::HitCeiling, Obstacle::Roof, false), "Hit the roof.");
        assert_eq!(hit(FlightClass::HitCeiling, Obstacle::RoofBeam, false), "Hit a beam under the roof.");
        assert_eq!(hit(FlightClass::HitWall, Obstacle::SideWall, false), "Hit a side wall.");
        assert_eq!(hit(FlightClass::HitWall, Obstacle::FarWall, false), "Hit the far wall.");
        let turned =
            hit(FlightClass::TurnedAway { direction: Sideways::Right, turn: Angle::ZERO }, Obstacle::SideWall, false);
        assert_eq!(turned, "Turned away to the right. It hit a side wall.");
        assert_eq!(hit(FlightClass::Glide, Obstacle::Floor, false), "Glided to the floor.");
        assert_eq!(what_happened(&FlightClass::Glide, None, false), "Glided to the floor.", "stopped in the air");
    }

    #[test]
    fn every_tip_is_one_sentence_and_carries_its_number() {
        let tips = [
            Tip::ThrowFaster { above: 6.63 },
            Tip::ThrowSlower { below: Some(4.92) },
            Tip::ThrowSlower { below: None },
            Tip::ThrowFlatter,
            Tip::MoveWeightForward,
            Tip::BendTrailingEdgeUp,
            Tip::ThrowStraighter,
            Tip::AddFinAtTail,
            Tip::EvenOutTheSides,
        ];
        for given in &tips {
            let told = tip(given);
            assert!(told.ends_with('.') && told.starts_with(char::is_uppercase), "{told}");
        }
        assert_eq!(advice(&Tip::MoveWeightForward, true), FOLD_IT_FIRST, "a sheet has no nose to fold into");
        assert_eq!(advice(&Tip::MoveWeightForward, false), tip(&Tip::MoveWeightForward));
        assert_eq!(advice(&Tip::ThrowFlatter, true), tip(&Tip::ThrowFlatter), "a tip about the throw stays");
        assert_eq!(tip(&tips[0]), "Throw it faster, above 6.6 m/s.");
        assert_eq!(tip(&tips[1]), "Throw it slower, below 4.9 m/s.");
        assert_eq!(tip(&tips[2]), "Throw it slower.");
    }

    #[test]
    fn events_are_named_with_their_time_side_and_load() {
        let member = Member::Half(Half::Right);
        assert_eq!(event_at(&FlightEvent::Stalled { time: 0.42 }), "0.4 s: Stall begins");
        assert_eq!(event(&FlightEvent::Recovered { time: 0.9 }), "Recovered");
        assert_eq!(
            event(&FlightEvent::RolledOver { time: 0.3, direction: Sideways::Right }),
            "Rolled over to the right"
        );
        assert_eq!(
            event(&FlightEvent::Strained { time: 0.0, member, load_factor: 12.4 }),
            "Strained by 12 times its weight"
        );
        assert_eq!(event(&FlightEvent::Touched { time: 1.2, obstacle: Obstacle::Floor }), "Touched the floor");
        assert_eq!(event(&FlightEvent::Touched { time: 1.2, obstacle: Obstacle::Roof }), "Hit the roof");
        assert_eq!(event(&FlightEvent::Touched { time: 1.2, obstacle: Obstacle::SideWall }), "Hit a side wall");
        assert_eq!(
            event(&FlightEvent::FoldedUp { time: 0.1, member, load_factor: 14.0 }),
            "Folded up under 14 times its weight"
        );
    }

    #[test]
    fn the_thrown_values_are_named_with_their_sides() {
        let degrees = Angle::from_degrees;
        let angles =
            ReleaseAngles { elevation: degrees(12.2), heading: degrees(-1.4), tilt: degrees(5.0), bank: degrees(2.3) };
        let settings = ThrowSettings { speed: 9.31, angles };
        assert_eq!(thrown(&settings), "Thrown at 9.3 m/s, 12° up, 1° left, nose 5° up, banked 2° right.");
        assert_eq!(series_of(&settings), "Each close to 9.3 m/s, 12° up, 1° left, nose 5° up, banked 2° right.");
        let level =
            ReleaseAngles { elevation: degrees(0.2), heading: degrees(0.3), tilt: degrees(0.0), bank: degrees(-0.4) };
        assert_eq!(thrown(&ThrowSettings { speed: 5.0, angles: level }), "Thrown at 5.0 m/s, level.");
        assert_eq!(direction(degrees(0.4)), "straight");
        assert_eq!(direction(degrees(-7.0)), "7° left");
        assert_eq!(glide(9.74, degrees(35.2)), "9.7 m/s, 35° down");
    }

    /// The line under the gauge names the speeds of the plane's handling
    /// values, and a plane without a band on the gauge says why in words.
    #[test]
    fn the_speeds_of_a_plane_are_one_line_with_its_numbers() {
        use paper_flight::{AeroParams, Balance, Environment, FlightModel, Glide, Trim};
        let model = FlightModel::new(&paper_fold::fixtures::dart()).expect("the dart flies");
        let dart = model.handling(&Environment::default(), &AeroParams::default());
        let with = |trim: Option<Trim>| Handling { balance: Balance { trim, ..dart.balance }, ..dart };
        let gliding = |speed: f64, descent: f64| {
            let glide = Glide { speed, descent: Angle::from_degrees(descent) };
            with(Some(Trim { angle_of_attack: Angle::from_degrees(4.0), glide: Some(glide), neutral_point: None }))
        };
        let glider = gliding(5.0, 15.0);
        let range = glider.throw_speeds().expect("a plane that glides has speeds it takes");
        assert!(range.loops_above <= FASTEST, "the slider reaches it: {range:?}");
        let line = speeds(&glider, Paper::Stiff);
        for speed in [range.slowest, range.fastest, range.loops_above] {
            assert!(line.contains(&format!("{speed:.1}")), "{line} names {speed:.1}");
        }
        assert!(line.starts_with("Yellow:") && line.matches(". ").count() == 1, "two short sentences: {line}");
        // Above the slider's top the line names the top instead.
        let fast = gliding(10.0, 15.0);
        let beyond = fast.throw_speeds().expect("it glides").loops_above;
        assert!(beyond > FASTEST, "{beyond}");
        let line = speeds(&fast, Paper::Stiff);
        assert!(line.ends_with("Up to 25.0 m/s it does not loop.") && !line.contains("Above"));

        assert_eq!(
            speeds(&with(None), Paper::Stiff),
            "It finds no steady glide: the air lifts its nose and it stalls."
        );
        assert_eq!(
            speeds(&gliding(9.0, 60.0), Paper::Stiff),
            "It finds no steady glide: the air tips its nose down and it dives."
        );
        let feather = gliding(0.9, 15.0);
        let line = speeds(&feather, Paper::Stiff);
        assert!(feather.throw_speeds().is_some_and(|range| range.fastest < SLOWEST_HAND), "no gauge reaches it");
        assert!(line.contains("slower than a hand throws") && !line.contains("Yellow"), "{line}");

        // The lines are worked out for the plane's stiff shape. With bending
        // paper each says so, and says nothing else (R13).
        let stiff = speeds(&glider, Paper::Stiff);
        assert_eq!(speeds(&glider, Paper::Bending), stiff.replace("Yellow: it", "Yellow: with stiff paper it"));
        let tail_heavy = speeds(&with(None), Paper::Bending);
        assert_eq!(tail_heavy, "With stiff paper, it finds no steady glide: the air lifts its nose and it stalls.");
        assert_eq!(release_error(YawStability::Restoring, Paper::Stiff), "A small error of the release dies down.");
        let grows = release_error(YawStability::Diverging, Paper::Bending);
        assert_eq!(grows, "With stiff paper, a small error of the release grows.");
    }

    /// The card of a plane that folded up says when and how fast, and
    /// cites the mark (R13, D77).
    #[test]
    fn a_fold_up_says_when_and_how_fast() {
        assert_eq!(folded_up(true, 0.04, 9.0), "Folded up as it left the hand.");
        assert_eq!(folded_up(false, 1.512, 3.64), "Folded up in the air 1.5 s after the release, at 3.6 m/s.");
        assert_eq!(can_fold_from(5.0), "It can fold up from 5.0 m/s on. Every slower test throw held.");
    }

    #[test]
    fn a_throw_that_cannot_start_says_why_and_what_to_do() {
        let fast = cannot_start(&SimulationError::OutOfRange { quantity: Quantity::Speed, value: 80.0 });
        assert_eq!(fast, "This throw cannot be flown: the speed must be 0 to 60 m/s. Change the throw.");
        let low = cannot_start(&SimulationError::StartsOutsideHall { obstacle: Obstacle::Roof, depth: 0.4 });
        assert_eq!(low, "The plane does not fit between the thrower's hand and the roof. Change the plane.");
        assert!(cannot_fly(&ModelError::Empty).contains("fold it again"));
        assert_eq!(range(18.21, 23.14), "18.2 to 23.1 m");
        assert_eq!(cut_off(40.0), "Still in the air after 40.0 s. The flight was stopped there.");
    }
}
