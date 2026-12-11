#![doc = include_str!("../README.md")]

mod hall;
mod isometry;
mod line;
mod polygon;
mod units;

pub use glam::{DMat2, DMat3, DQuat, DVec2, DVec3};
pub use hall::{Beam, HALL, Hall};
pub use isometry::Isometry2;
pub use line::{Line2, Side};
pub use polygon::{ConvexPolygon, PolygonError, Split};
pub use units::{Angle, Grammage, Thickness};

/// Two points closer than this, in metres, count as the same point.
///
/// A sheet of paper is about 0.3 m across, so this is far above the rounding
/// error of `f64` and far below anything a player can see or fold.
pub const LENGTH_EPS: f64 = 1e-9;

/// A polygon with less area than this, in m², counts as empty.
pub const AREA_EPS: f64 = 1e-12;

/// A line and an edge count as parallel if the sine of the angle between
/// them is below this.
///
/// Across a sheet 0.3 m wide, two such lines drift apart by less than a
/// picometre, far below [`LENGTH_EPS`], so treating them as parallel loses
/// nothing; and a crossing point computed from a smaller sine would lie
/// farther away than any length the crate handles.
pub const PARALLEL_EPS: f64 = 1e-12;
