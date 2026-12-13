//! The flexible plane, step 2 of decision D17: the structure. See
//! `docs/flight/model.md`, "The bending plane", decisions D46 to D49.
//!
//! The paper of the plane is cut into a mesh of triangles (`mesh`) whose
//! springs store energy when it stretches, bends, opens a crease or pulls
//! one layer from the next (`energy`). The mesh is linear about the stiff
//! shape and is solved once, for its lowest modes (`modes`). The bending
//! of the plane at any moment is a sum of these modes, each with its size,
//! the shape coordinates of a [`Shape`] (`shape`). [`FlexModel`]
//! (`model`) holds the modes of one plane and moves its panels, parts
//! and strips with them. The air sees the bent plane through the turned
//! strips of the flight model's lattices (`air`, D48), and a flexible
//! flight ([`Simulation::flexible`](crate::Simulation::flexible)) advances
//! the shape coordinates with the rigid body (`run`, D46); folding up
//! (D49) is part of the flight in `sim`.

pub(crate) mod air;
mod between_folds;
pub(crate) mod energy;
pub(crate) mod mesh;
pub(crate) mod model;
pub(crate) mod modes;
pub(crate) mod motion;
pub(crate) mod run;
pub(crate) mod shape;
pub(crate) mod sparse;
mod triangulate;

#[cfg(test)]
pub(crate) mod checks;
#[cfg(any(test, feature = "lab"))]
pub mod targets;

use paper_geom::Angle;
use serde::Serialize;

pub(crate) use between_folds::BetweenFolds;
pub use between_folds::PaperBend;
#[cfg(test)]
pub(crate) use energy::{Energy, Kind};
pub(crate) use energy::{PaperStiffness, Springs};
pub(crate) use mesh::{MESH_EDGE, Mesh};
pub use model::FlexModel;
pub(crate) use modes::{Flexibility, Mode, lowest_modes};
pub(crate) use motion::{RigidMotion, Weighted, fit};
pub(crate) use run::Flexing;
pub(crate) use shape::Coordinates;
pub use shape::{ReleaseShape, Shape};
pub(crate) use sparse::BlockMatrix;
#[cfg(any(test, feature = "lab"))]
pub(crate) use sparse::HeldAxes;

/// The most shape coordinates a plane gets (D46).
pub const MAX_SHAPE_COORDINATES: usize = 8;

/// The room for shape coordinates in the fixed arrays of a flight
/// ([`Coordinates`], [`air::Work`]): the most a plane gets. The unit tests
/// have room for twice as many, to check against 16 shapes that 8 carry the
/// bending (D46).
#[cfg(not(test))]
pub(crate) const COORDINATE_ROOM: usize = MAX_SHAPE_COORDINATES;
#[cfg(test)]
pub(crate) const COORDINATE_ROOM: usize = 2 * MAX_SHAPE_COORDINATES;

/// Hz. Modes above are dropped (D46): the integrator keeps them stable, and
/// a plane with none below is stiff.
pub const MODE_CAP: f64 = 250.0;

/// A part that has turned further than this for `FOLD_TIME` has folded up
/// (D49). 45°.
pub const FOLD_LIMIT: Angle = Angle::from_degrees(45.0);

/// How the layers of a stack hold together (D47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Layers {
    /// The layers slip on each other: they are tied along their normal only.
    Loose,
    /// The layers act as one thick sheet: tied in all three directions.
    Glued,
}

/// Why a plane has no [`FlexModel`]. It flies stiff instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FlexError {
    /// A panel is too small or too thin to cut into triangles.
    #[error("panel {panel} is too small or too thin to cut into triangles")]
    Mesh { panel: usize },
    /// The mass, the centre of mass or the inertia of the mesh differs from
    /// the flight model's: the structure belongs to another plane.
    #[error("the mesh does not weigh what the flight model weighs")]
    MassMismatch,
    /// The mesh can move in some way other than as a whole without storing
    /// energy, so it has no modes. Index of a point that moves so.
    #[error("the paper can move freely at mesh point {point}")]
    Mechanism { point: usize },
}
