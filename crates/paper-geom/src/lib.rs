//! Plane geometry for folding paper: lines, rigid motions and convex polygons in 2D.
//!
//! Everything here is pure and uses `f64`. Lengths are metres.

mod isometry;
mod line;
mod polygon;
mod units;

pub use glam::{DMat2, DMat3, DQuat, DVec2, DVec3};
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
