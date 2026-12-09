//! Text of the throw screen (D18 "Words").

use paper_flight::{ModelError, Obstacle, SimulationError};
use paper_geom::Angle;

use super::ThrowTab;
use super::classify::{Barrier, FlightClass};
use super::settings::{Strength, ThrowSettings};
use crate::ui::widgets::Unit;

pub const THROW: &str = "Throw";
pub const FLIGHT: &str = "Flight";
pub const FLIGHT_RECORD: &str = "Flight record";

// The throw panel.
pub const EXACT: &str = "Exact values";
pub const SPEED: &str = "Speed";
pub const ANGLE: &str = "Angle";
pub const DIRECTION: &str = "Direction";
pub const TILT: &str = "Tilt";
pub const BANK: &str = "Bank";
pub const SERIES: &str = "Throw it 20 times";
pub const STOP_SERIES: &str = "Stop";
pub const AIM_HELP: &str = "Move the pointer over the hall to aim. Press and hold to charge, let go to throw.";
pub const AIM_HELP_TOUCH: &str = "Put a finger on the hall and drag to aim. Hold to charge, lift to throw.";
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

// The charge gauge.
pub const CANCEL: &str = "Cancel";

pub fn strength(strength: Strength) -> &'static str {
    match strength {
        Strength::Toss => "toss",
        Strength::Firm => "firm throw",
        Strength::Hard => "hard throw",
    }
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
    format!("distance, to {metres:.0} m")
}

pub fn height_axis(metres: f64) -> String {
    format!("height, to {metres:.0} m")
}

// The tool row.
pub const REPLAY: &str = "Replay";
pub const SKIP: &str = "Skip to the end";
pub const FOLLOW: &str = "Follow the plane";
pub const SLOW_MOTION: &str = "Slow motion";
pub const CLOSE_REPLAY: &str = "Back to the result";

// The result card.
pub const THROW_AGAIN: &str = "Throw again";
pub const CHANGE_PLANE: &str = "Change the plane";
pub const RANGE: &str = "Distance of 20 throws";
pub const NONE_LANDED: &str = "none landed";

/// A range of distances, such as "18.2 to 23.1 m".
pub fn range(shortest: f64, longest: f64) -> String {
    format!("{shortest:.1} to {}", Unit::Metres.format(longest))
}

/// What happened, in one sentence (D18 "What happened").
pub fn sentence(class: FlightClass) -> &'static str {
    match class {
        FlightClass::CleanGlide => "Glided steadily.",
        FlightClass::StallRecovered => "Stalled, then recovered.",
        FlightClass::Stalled => "Climbed, stalled and fell.",
        FlightClass::RepeatedStalls => "Climbed and stalled, again and again.",
        FlightClass::NoseDive => "Dived into the floor.",
        FlightClass::Tumble => "Tumbled.",
        FlightClass::Spiral => "Turned and spiralled down.",
        FlightClass::Hit(Barrier::Ceiling) => "Hit the ceiling.",
        FlightClass::Hit(Barrier::Wall) => "Hit a wall.",
        FlightClass::FoldedUp => "The wings folded in the air.",
    }
}

/// What to try next.
pub fn tip(class: FlightClass) -> Option<&'static str> {
    match class {
        FlightClass::CleanGlide => None,
        FlightClass::StallRecovered | FlightClass::Stalled => Some("Throw flatter or slower, or move weight forward."),
        FlightClass::RepeatedStalls => Some("Move weight forward, or bend the trailing edge down a little."),
        FlightClass::NoseDive => Some("Bend the trailing edge up a little, or move weight back."),
        FlightClass::Tumble => Some("The nose needs more weight: fold more layers into the front."),
        FlightClass::Spiral => Some("Check that both wings have the same angle."),
        FlightClass::Hit(Barrier::Ceiling) => Some("Throw flatter."),
        FlightClass::Hit(Barrier::Wall) => Some("Throw straight down the hall."),
        FlightClass::FoldedUp => Some("Throw slower, or stiffen the wing with a fold."),
    }
}

/// Added to the sentence of a flight that ended behind the thrower.
pub const BEHIND_THE_LINE: &str = "It came down behind the throw line.";

/// The sentence of a flight that was still in the air when it was stopped.
pub fn cut_off(seconds: f64) -> String {
    format!("Still in the air after {}. The flight was stopped there.", Unit::Seconds.format(seconds))
}

/// What most throws of a series did, such as "14 of 20: glided steadily."
pub fn most_often(count: usize, of: usize, class: FlightClass) -> String {
    let sentence = sentence(class);
    let mut letters = sentence.chars();
    let lower: String = letters.next().into_iter().flat_map(char::to_lowercase).chain(letters).collect();
    format!("{count} of {of}: {lower}")
}

/// The values that were really thrown, such as "Thrown at 9.3 m/s, 12° up,
/// 1° left, tilted 5°, banked 2° right."
pub fn thrown(thrown: &ThrowSettings) -> String {
    let angles = thrown.angles;
    let mut parts = vec![format!("Thrown at {}", Unit::MetresPerSecond.format(thrown.speed))];
    parts.push(side(angles.elevation, "down", "up").unwrap_or_else(|| "level".to_owned()));
    parts.extend(side(angles.heading, "left", "right"));
    parts.extend(side(angles.tilt, "down", "up").map(|tilt| format!("nose {tilt}")));
    parts.extend(side(angles.bank, "left", "right").map(|bank| format!("banked {bank}")));
    format!("{}.", parts.join(", "))
}

// The hint line.
pub const HINT_AIM: &str = "Move to aim, press and hold to charge, let go to throw. Space and the arrow keys work too.";
pub const HINT_AIM_TOUCH: &str = "Put a finger on the hall, drag to aim, lift to throw.";
pub const HINT_EXACT: &str = "Set the throw at the left, then press Throw or Space. Drag the hall to look around.";
pub const HINT_EXACT_TOUCH: &str = "Set the throw in the Throw tab, then press Throw.";
pub const HINT_CHARGING: &str = "Let go to throw. Escape, the right button or the Cancel field calls it off.";
pub const HINT_CHARGING_TOUCH: &str = "Lift to throw. Drag onto Cancel to call it off.";
pub const HINT_FLYING: &str = "Click or press Space to skip to the end. Drag to look around.";
pub const HINT_FLYING_TOUCH: &str = "Tap to skip to the end. Drag to look around.";
pub const HINT_SKIPPING: &str = "Skipping to the end.";
pub const HINT_LANDED_AIM: &str = "Press and hold on the hall to throw again.";
pub const HINT_LANDED_EXACT: &str = "Press Throw again or Space. Drag the hall to look around.";
pub const HINT_LANDED_EXACT_TOUCH: &str = "Press Throw again. Drag the hall to look around.";
pub const HINT_REPLAY: &str = "Drag the slider to any moment of the flight.";
pub const HINT_SERIES: &str = "Throwing 20 times with small changes in speed and angles.";
pub const HINT_SERIES_DONE: &str = "Every line in the flight record is one of the 20 throws.";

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
                Obstacle::Wall => "the wall behind the thrower",
                Obstacle::Ceiling => "the ceiling",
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

    use super::*;
    use crate::throw_stage::settings::ReleaseAngles;

    #[test]
    fn every_class_has_a_sentence_and_all_but_a_clean_glide_a_tip() {
        let classes = [
            FlightClass::CleanGlide,
            FlightClass::StallRecovered,
            FlightClass::Stalled,
            FlightClass::RepeatedStalls,
            FlightClass::NoseDive,
            FlightClass::Tumble,
            FlightClass::Spiral,
            FlightClass::Hit(Barrier::Ceiling),
            FlightClass::Hit(Barrier::Wall),
            FlightClass::FoldedUp,
        ];
        for class in classes {
            assert!(sentence(class).ends_with('.'), "{class:?}");
            assert_eq!(tip(class).is_none(), class == FlightClass::CleanGlide, "{class:?}");
        }
        assert_eq!(most_often(14, 20, FlightClass::CleanGlide), "14 of 20: glided steadily.");
    }

    #[test]
    fn the_thrown_values_are_named_with_their_sides() {
        let degrees = Angle::from_degrees;
        let angles =
            ReleaseAngles { elevation: degrees(12.2), heading: degrees(-1.4), tilt: degrees(5.0), bank: degrees(2.3) };
        assert_eq!(
            thrown(&ThrowSettings { speed: 9.31, angles }),
            "Thrown at 9.3 m/s, 12° up, 1° left, nose 5° up, banked 2° right."
        );
        let level =
            ReleaseAngles { elevation: degrees(0.2), heading: degrees(0.3), tilt: degrees(0.0), bank: degrees(-0.4) };
        assert_eq!(thrown(&ThrowSettings { speed: 5.0, angles: level }), "Thrown at 5.0 m/s, level.");
        assert_eq!(direction(degrees(0.4)), "straight");
        assert_eq!(direction(degrees(-7.0)), "7° left");
    }

    #[test]
    fn a_throw_that_cannot_start_says_why_and_what_to_do() {
        let fast = cannot_start(&SimulationError::OutOfRange { quantity: Quantity::Speed, value: 80.0 });
        assert_eq!(fast, "This throw cannot be flown: the speed must be 0 to 60 m/s. Change the throw.");
        let low = cannot_start(&SimulationError::StartsOutsideHall { obstacle: Obstacle::Ceiling, depth: 0.4 });
        assert_eq!(low, "The plane does not fit between the thrower's hand and the ceiling. Change the plane.");
        assert!(cannot_fly(&ModelError::Empty).contains("fold it again"));
        assert_eq!(range(18.21, 23.14), "18.2 to 23.1 m");
        assert_eq!(cut_off(40.0), "Still in the air after 40.0 s. The flight was stopped there.");
    }
}
