//! Every line the tool prints, made from typed values. The types come from
//! `paper-flight`; only the words are made here (decision D20: the library
//! gives data, each front end its own wording). Each line starts with its
//! label, padded to eleven characters, so the output reads as a table.

use std::path::Path;

use paper_flight::flex::PaperBend;
use paper_flight::structure::{Half, Member};
use paper_flight::{
    BalanceVerdict, Ending, FlightClass, FlightEvent, FlightModel, FlightReport, FoldUp, Handling, Landing, Sideways,
    ThrowParams, Tip, Trajectory, YawStability,
};
use paper_geom::DVec3;

use crate::flight::{Flight, Unbendable};

/// The line `plane`: its name, mass and where its centre of mass lies.
pub fn plane(name: &str, model: &FlightModel) -> String {
    format!(
        "plane:     {name}, {:.2} g, centre of mass at x = {:+.1} mm",
        model.mass() * 1e3,
        model.center_of_mass().x * 1e3
    )
}

/// The line `throw`, in the units of the options.
pub fn throw(throw: &ThrowParams) -> String {
    format!(
        "throw:     {:.1} m/s, heading {:.1}°, elevation {:.1}°, pitch {:.1}°, bank {:.1}°, yaw {:.1}°, from {:.2} m",
        throw.speed,
        throw.heading.degrees(),
        throw.elevation.degrees(),
        throw.pitch_offset.degrees(),
        throw.bank.degrees(),
        throw.yaw_offset.degrees(),
        throw.release_height
    )
}

/// The lines about a flight: why it flew rigid, if it did against the
/// request, how it ended, how far the paper bent, then [`report`] and
/// [`handling`].
pub fn flight(flight: &Flight) -> String {
    let rigid = flight.unbendable.as_ref().map_or(String::new(), |why| format!("{}\n", unbendable(why)));
    let bent = flight.bent.map_or(String::new(), |bent| format!("{}\n", bending(bent)));
    format!("{rigid}{}\n{bent}{}{}", ending(&flight.trajectory), report(&flight.report), handling(&flight.handling))
}

/// The line `paper` for a plane without a bending model: it says what the
/// throw screen's red note says, and why.
fn unbendable(why: &Unbendable) -> String {
    let why = match why {
        Unbendable::Stiffness(error) => format!("its stiffness: {error}"),
        Unbendable::Model(error) => error.to_string(),
    };
    format!("paper:     how this plane bends cannot be worked out ({why}), so it flies stiff and never folds up")
}

/// The line about the landing, the fold-up, or where a flight that was cut
/// off stopped.
fn ending(trajectory: &Trajectory) -> String {
    match trajectory.ending {
        Some(Ending::Landed(Landing { time, point, distance, obstacle })) => {
            format!(
                "landing:   {obstacle} after {time:.2} s, {distance:.2} m from the throw line \
                 (x {:.2}, y {:.2}, z {:+.2} m)",
                point.x, point.y, point.z
            )
        }
        Some(Ending::FoldedUp(FoldUp { time, position, member: gave_way, load_factor })) => {
            format!(
                "folded up: {} gave way after {time:.2} s under {load_factor:.1} times the weight \
                 (x {:.2}, y {:.2}, z {:+.2} m)",
                member(gave_way),
                position.x,
                position.y,
                position.z
            )
        }
        None => {
            let last = trajectory.samples.last().map_or(DVec3::ZERO, |s| s.position);
            format!(
                "no landing within {:.2} s; last position x {:.2}, y {:.2}, z {:+.2} m",
                trajectory.duration(),
                last.x,
                last.y,
                last.z
            )
        }
    }
}

/// The line `bending`: how far the paper bent, at a fold and between the
/// folds, as the result card says it (`FlexModel::bend`).
fn bending(bent: PaperBend) -> String {
    let between = bent.between_folds().degrees();
    match bent.at_fold() {
        Some(fold) => format!("bending:   bent up to {:.1}° at a fold, {between:.1}° between folds", fold.degrees()),
        None => format!("bending:   bent up to {between:.1}°, no fold"),
    }
}

/// The line that says the CSV file of `--csv` was written.
pub fn csv_written(samples: usize, path: &Path) -> String {
    format!("trajectory: {samples} samples written to {}", path.display())
}

/// The line that says the JSON file of `--report` was written.
pub fn report_written(path: &Path) -> String {
    format!("report:    written to {}", path.display())
}

/// The line that says the FOLD file of `--export-fold` was written.
pub fn fold_written(path: &Path) -> String {
    format!("crease pattern: written to {}", path.display())
}

/// The member of the stiffness check that carried the load.
fn member(member: Member) -> String {
    match member {
        Member::Part(index) => format!("part {index}"),
        Member::Half(Half::Nose) => "the nose half".to_owned(),
        Member::Half(Half::Tail) => "the tail half".to_owned(),
        Member::Half(Half::Left) => "the left half".to_owned(),
        Member::Half(Half::Right) => "the right half".to_owned(),
    }
}

fn side(direction: Sideways) -> &'static str {
    match direction {
        Sideways::Left => "to the left",
        Sideways::Right => "to the right",
    }
}

fn times(count: u32) -> String {
    match count {
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        more => format!("{more} times"),
    }
}

fn class(class: FlightClass) -> String {
    match class {
        FlightClass::FoldedUp { member: gave_way } => format!("folded up in the air at {}", member(gave_way)),
        FlightClass::HitCeiling => "hit the roof".to_owned(),
        FlightClass::HitWall => "hit a wall".to_owned(),
        FlightClass::Tumble { turns } => format!("tumbled {}", times(turns)),
        FlightClass::Loop { loops } => format!("looped {}", times(loops)),
        FlightClass::RolledOver { direction } => format!("rolled over {}", side(direction)),
        FlightClass::TurnedAway { direction, turn } => {
            format!("turned away {}, its course by up to {:.0}°", side(direction), turn.degrees().abs())
        }
        FlightClass::RepeatedStalls { stalls } => format!("stalled {}", times(stalls)),
        FlightClass::StallAndRecovery => "stalled once and recovered".to_owned(),
        FlightClass::StallAndDrop => "stalled and dropped".to_owned(),
        FlightClass::Dive => "dived".to_owned(),
        FlightClass::Glide => "glided".to_owned(),
    }
}

fn event(event: FlightEvent) -> String {
    let what = match event {
        FlightEvent::Stalled { .. } => "stalled".to_owned(),
        FlightEvent::Recovered { .. } => "recovered".to_owned(),
        FlightEvent::Looped { .. } => "looped".to_owned(),
        FlightEvent::TumbledOver { .. } => "tumbled over".to_owned(),
        FlightEvent::RolledOver { direction, .. } => format!("rolled over {}", side(direction)),
        FlightEvent::TurnedAway { direction, .. } => format!("turned away {}", side(direction)),
        FlightEvent::Strained { member: strained, load_factor, .. } => {
            format!("strained at {} ({load_factor:.1} times the weight)", member(strained))
        }
        FlightEvent::Touched { obstacle, .. } => format!("touched {obstacle}"),
        FlightEvent::FoldedUp { member: gave_way, load_factor, .. } => {
            format!("folded up at {} ({load_factor:.1} times the weight)", member(gave_way))
        }
    };
    format!("{:.2} s {what}", event.time())
}

fn tip(tip: Option<Tip>) -> String {
    match tip {
        None => "none".to_owned(),
        Some(Tip::ThrowFaster { above }) => format!("throw faster, above {above:.1} m/s"),
        Some(Tip::ThrowSlower { below: Some(below) }) => format!("throw slower, below {below:.1} m/s"),
        Some(Tip::ThrowSlower { below: None }) => "throw slower".to_owned(),
        Some(Tip::ThrowFlatter) => "throw closer to level".to_owned(),
        Some(Tip::MoveWeightForward) => "put more weight into the nose".to_owned(),
        Some(Tip::BendTrailingEdgeUp) => "bend the trailing edge up a little".to_owned(),
        Some(Tip::ThrowStraighter) => "release the plane straighter".to_owned(),
        Some(Tip::AddFinAtTail) => "give the plane more upright area at the tail".to_owned(),
        Some(Tip::EvenOutTheSides) => "make the two sides alike".to_owned(),
    }
}

/// The direction of flight against the horizon.
fn path(climb: f64) -> String {
    let side = if climb > 0.0 { "above" } else { "below" };
    format!("{:.0}° {side} the horizon", climb.abs())
}

/// At most this many events are printed: the first ones and the last one.
/// The report file has all of them.
const EVENTS_SHOWN: usize = 8;

/// The first events, how many were left out, and the last one.
fn shortened(events: Vec<String>) -> Vec<String> {
    if events.len() <= EVENTS_SHOWN {
        return events;
    }
    let left_out = events.len() - EVENTS_SHOWN;
    let first = events[..EVENTS_SHOWN - 1].iter().cloned();
    first.chain([format!("{left_out} more"), events[events.len() - 1].clone()]).collect()
}

/// The lines `flight`, `events` and `tip`.
pub fn report(report: &FlightReport) -> String {
    let numbers = report.numbers;
    let events: Vec<String> = report.events.iter().map(|&happened| event(happened)).collect();
    format!(
        "flight:    {}; {:.2} s in the air, {:.2} m high at most, {:.1} m/s and {} at the end\n\
         events:    {}\n\
         tip:       {}\n",
        class(report.class),
        numbers.time_aloft,
        numbers.greatest_height,
        numbers.end.speed,
        path(numbers.end.climb.degrees()),
        shortened(events).join("; "),
        tip(report.tip),
    )
}

/// The lines `balance`, `trim`, `speeds` and `yaw`.
pub fn handling(handling: &Handling) -> String {
    let balance = handling.balance;
    // Positions as a share of the length behind the nose.
    let behind_the_nose = |x: f64| 100.0 * (balance.nose - x) / balance.length();
    let verdict = match balance.verdict() {
        BalanceVerdict::NoseHeavy => "nose-heavy",
        BalanceVerdict::Balanced => "balanced",
        BalanceVerdict::TailHeavy => "tail-heavy",
    };
    let neutral_point = balance
        .neutral_point
        .map_or("no neutral point".to_owned(), |x| format!("neutral point at {:.1} %", behind_the_nose(x)));
    let stall = balance
        .stall_angle
        .map_or("no lift at any angle".to_owned(), |angle| format!("stalls at {:.1}°", angle.degrees()));
    let trim = balance.trim.map_or("no balance below the stall".to_owned(), |trim| {
        let glide = trim.glide.map_or("no lift there".to_owned(), |glide| {
            format!("glides at {:.1} m/s, {:.0}° below the horizon", glide.speed, glide.descent.degrees())
        });
        format!("balances at {:.1}° angle of attack, {glide}", trim.angle_of_attack.degrees())
    });
    let speeds = match (handling.throw_speeds(), balance.verdict()) {
        (Some(speeds), _) => {
            format!("{:.1} to {:.1} m/s, loops above {:.1} m/s", speeds.slowest, speeds.fastest, speeds.loops_above)
        }
        (None, BalanceVerdict::Balanced) => {
            "no range, the path dips by more than 30° from every level throw".to_owned()
        }
        (None, BalanceVerdict::NoseHeavy | BalanceVerdict::TailHeavy) => {
            "no range, the plane is not balanced".to_owned()
        }
    };
    let stall_speed =
        handling.stall_speed.map_or(String::new(), |speed| format!("; cannot fly level below {speed:.1} m/s"));
    let yaw = match handling.yaw_stability() {
        YawStability::Restoring => "a small error of the release dies down",
        YawStability::Diverging => "a small error of the release grows",
    };
    let sides = if handling.lopsided() { "the two sides differ" } else { "the two sides are alike" };
    format!(
        "balance:   {verdict}; centre of mass at {:.1} % of the length behind the nose, {neutral_point}\n\
         trim:      {trim}; {stall}\n\
         speeds:    {speeds}{stall_speed}\n\
         yaw:       {yaw}; {sides}\n",
        behind_the_nose(balance.center_of_mass),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use paper_flight::{AeroParams, Environment, FlightModel};
    use paper_fold::fixtures;

    #[test]
    fn every_line_has_its_label_and_no_line_is_empty() {
        for plane in [fixtures::flat_sheet(), fixtures::weighted_plate(6), fixtures::dart()] {
            let model = FlightModel::new(&plane).unwrap();
            let text = handling(&model.handling(&Environment::default(), &AeroParams::default()));
            let labels: Vec<&str> = text.lines().map(|line| &line[..11]).collect();
            assert_eq!(labels, ["balance:   ", "trim:      ", "speeds:    ", "yaw:       "]);
            assert!(text.lines().all(|line| line.len() > 20), "{text}");
        }
    }

    #[test]
    fn counts_and_sides_are_worded() {
        assert_eq!(class(FlightClass::Loop { loops: 1 }), "looped once");
        assert_eq!(class(FlightClass::RepeatedStalls { stalls: 3 }), "stalled 3 times");
        assert_eq!(class(FlightClass::RolledOver { direction: Sideways::Left }), "rolled over to the left");
        assert_eq!(tip(Some(Tip::ThrowSlower { below: Some(5.46) })), "throw slower, below 5.5 m/s");
        assert_eq!(event(FlightEvent::Stalled { time: 0.5 }), "0.50 s stalled");
        assert_eq!(member(Member::Half(Half::Left)), "the left half");
        let many: Vec<String> = (0..20).map(|i| i.to_string()).collect();
        assert_eq!(shortened(many).join(" "), "0 1 2 3 4 5 6 12 more 19");
        assert_eq!(shortened(vec!["a".to_owned()]), ["a"]);
        assert_eq!((path(16.2), path(-34.0)), ("16° above the horizon".to_owned(), "34° below the horizon".to_owned()));
    }

    /// A plane without a bending model gets one line that says it flies
    /// stiff, and why.
    #[test]
    fn a_plane_that_cannot_bend_is_said_to_fly_stiff() {
        let line = unbendable(&Unbendable::Model(paper_flight::flex::FlexError::Mesh { panel: 3 }));
        assert_eq!(
            line,
            "paper:     how this plane bends cannot be worked out (panel 3 is too small or too thin to cut into \
             triangles), so it flies stiff and never folds up"
        );
    }
}
