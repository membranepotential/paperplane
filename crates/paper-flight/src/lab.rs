//! The internals that the experiments of `paper-lab` use, opened by the
//! feature `lab` (D131). The feature changes visibility only: it adds this
//! module and the test code of `flex::targets`, and no computed number. The
//! program builds without it.
//!
//! Keep this list to what an experiment needs. An experiment that has to
//! change the model does not belong in `paper-lab`; it lives on a branch
//! `experiment/<name>` (D131).

pub use crate::air::guard::{EnergyGuard, power};
pub use crate::air::lattice::Lattice;
pub use crate::air::lattice::vortex::{KeptVortex, PaperMotion, PieceVortices};
pub use crate::air::{Flow, WeightedAirLoad, strip_air_loads};
pub use crate::flex::air::{
    Bend, BentAir, Footprint, LatticeChanges, Load, ModeMotion, bent_load, closest_on_triangle,
};
pub use crate::flex::energy::balance::{Balance, HeldMesh, NoBalance};
pub use crate::flex::energy::exact::ExactSprings;
pub use crate::flex::mesh::MESH_EDGE;
pub use crate::flex::model::{MeshModel, PartRegions};
pub use crate::flex::modes::{Flexibility, Mode, lowest_modes, mass_dot, supports};
pub use crate::flex::motion::{RigidMotion, Weighted, fit};
pub use crate::flex::run::balance;
pub use crate::flex::shape::Coordinates;
pub use crate::flex::sparse::{BlockMatrix, HeldAxes};
pub use crate::linalg::{Factors, symmetric_eigen};

use paper_fold::PlaneGeometry;
use paper_geom::DVec3;

use crate::FlightModel;
use crate::flex::{FlexError, FlexModel, Layers, Shape};
use crate::structure::Structure;

/// What the experiments read of a [`FlexModel`] beyond its public interface.
/// A trait, so that the public type keeps its interface with the feature on.
pub trait FlexModelLab: Sized {
    /// [`FlexModel::new`] on a mesh with the edge `edge`, metres, with at
    /// most `modes` modes.
    fn on_mesh(
        plane: &PlaneGeometry,
        structure: Structure,
        layers: Layers,
        edge: f64,
        modes: usize,
    ) -> Result<Self, FlexError>;
    fn modes(&self) -> &[Mode];
    fn air(&self) -> BentAir<'_>;
    fn air_mass(&self) -> &[f64];
    fn first_modes(&self, count: usize) -> Self;
    fn panel_motions(&self) -> &[Vec<RigidMotion>];
}

impl FlexModelLab for FlexModel {
    fn on_mesh(
        plane: &PlaneGeometry,
        structure: Structure,
        layers: Layers,
        edge: f64,
        modes: usize,
    ) -> Result<FlexModel, FlexError> {
        FlexModel::on_mesh(plane, structure, layers, edge, modes)
    }

    fn modes(&self) -> &[Mode] {
        self.modes()
    }

    fn air(&self) -> BentAir<'_> {
        self.air()
    }

    fn air_mass(&self) -> &[f64] {
        self.air_mass()
    }

    fn first_modes(&self, count: usize) -> FlexModel {
        self.first_modes(count)
    }

    fn panel_motions(&self) -> &[Vec<RigidMotion>] {
        &self.panel_motions
    }
}

/// What the experiments read of a [`FlightModel`] beyond its public
/// interface.
pub trait FlightModelLab {
    fn lattices(&self) -> &[Lattice; 6];
    fn corners(&self) -> &[DVec3];
}

impl FlightModelLab for FlightModel {
    fn lattices(&self) -> &[Lattice; 6] {
        self.lattices()
    }

    fn corners(&self) -> &[DVec3] {
        self.corners()
    }
}

/// A [`Shape`] from its sizes and rates.
pub trait ShapeLab {
    fn new(sizes: Coordinates, rates: Coordinates) -> Self;
}

impl ShapeLab for Shape {
    fn new(sizes: Coordinates, rates: Coordinates) -> Shape {
        Shape::new(sizes, rates)
    }
}
