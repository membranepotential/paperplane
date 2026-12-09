//! Text of the throw screen (D18 "Words").

use super::ThrowTab;

pub const THROW: &str = "Throw";
pub const FLIGHT: &str = "Flight";
pub const FLIGHT_RECORD: &str = "Flight record";
pub const SPEED: &str = "Speed";
pub const ANGLE: &str = "Angle";
pub const TILT: &str = "Tilt";
pub const DISTANCE: &str = "Distance";
pub const TIME: &str = "Time";
pub const ANGLE_OF_ATTACK: &str = "Angle of attack";
pub const REPLAY: &str = "Replay";
/// A value that does not exist yet, such as the distance before a throw.
pub const NO_VALUE: &str = "–";
pub const HEIGHT_AXIS: &str = "height";
pub const DISTANCE_AXIS: &str = "distance";
pub const NOT_YET: &str = "Throwing comes with the flight screen.";

pub fn tab(tab: ThrowTab) -> &'static str {
    match tab {
        ThrowTab::Throw => THROW,
        ThrowTab::Flight => FLIGHT,
    }
}
