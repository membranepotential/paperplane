//! The flexible plane, step 2 of decision D17: the structure. See
//! `docs/flight/flexible-plane.md`, decisions D46 to D49.
//!
//! The paper of the plane is cut into a mesh of triangles ([`mesh`]) whose
//! springs store energy when it stretches, bends, opens a crease or pulls
//! one layer from the next ([`energy`]). The mesh is linear about the stiff
//! shape and is solved once, for its lowest modes ([`modes`]). The bending
//! of the plane at any moment is a sum of these modes, each with its size,
//! the shape coordinates of a [`Shape`]. The air sees the bent plane through
//! the turned strips of the flight model's lattices ([`air`], D48), and a
//! flexible flight ([`Simulation::flexible`](crate::Simulation::flexible))
//! advances the shape coordinates with the rigid body ([`run`], D46, D49).

mod air;
mod energy;
mod mesh;
mod modes;
mod motion;
pub(crate) mod run;
mod sparse;
mod triangulate;

#[cfg(test)]
pub(crate) mod checks;
#[cfg(test)]
mod probe;

use paper_fold::{Panel, PlaneGeometry};
use paper_geom::{Angle, DMat3, DQuat, DVec3};
use serde::Serialize;

use crate::mass::Moments;
use crate::structure::joints::{Joint, joints};
use crate::structure::panel::PanelFrame;
use crate::structure::{StiffnessParams, Structure};

#[cfg(test)]
pub(crate) use energy::{Energy, Kind};
pub(crate) use energy::{PaperStiffness, Springs};
pub(crate) use mesh::{MESH_EDGE, Mesh};
pub(crate) use modes::{Flexibility, Mode, lowest_modes};
pub(crate) use motion::{RigidMotion, Weighted, fit};
pub(crate) use run::Flexing;
pub(crate) use sparse::BlockMatrix;
#[cfg(test)]
pub(crate) use sparse::Held;

/// The most shape coordinates a plane gets (D46).
pub const MAX_SHAPE_COORDINATES: usize = 8;

/// Hz. Modes above are dropped (D46): the integrator keeps them stable, and
/// a plane with none below is stiff.
pub const MODE_CAP: f64 = 250.0;

/// A part that has turned further than this for `FOLD_TIME` has folded up
/// (D49). 45°.
pub const FOLD_LIMIT: Angle = Angle::from_degrees(45.0);

/// The change of the air load by the bending is renewed every this many
/// physics steps (D48): every 2 ms. Short against the period of the fastest
/// mode kept, 4 ms at [`MODE_CAP`], and against every motion of the rigid
/// body.
pub const FLEX_AIR_EVERY: u32 = 4;

/// The mass, centre of mass and inertia of the mesh match the flight
/// model's within this share (D47, "Checks"). The two integrate the same
/// triangles of the same panels, so only rounding separates them.
const MASS_MATCH: f64 = 1e-6;

/// Joints of a part whose ends lie further than this, metres, from the
/// part's fold line are not on it. The reach within which the stiffness
/// check groups the creases of one fold line (`FOLD_LINE_REACH` in
/// `structure/parts.rs`).
const FOLD_LINE_REACH: f64 = 0.003;

/// How the layers of a stack hold together (D47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Layers {
    /// The layers slip on each other: they are tied along their normal only.
    Loose,
    /// The layers act as one thick sheet: tied in all three directions.
    Glued,
}

/// The shape in which a bending flight starts (D61).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ReleaseShape {
    /// Bent so that the modes balance the air load of the release: the hand
    /// lets go of paper that the air has already bent.
    Balanced,
    /// Stiff, because the search for the balance did not settle: the air
    /// bends the plane only after the release, with a swing that a real
    /// throw does not have. Rare: one of the 96 preset throws of D61
    /// (`the_basic` at 30 m/s, 3° off).
    Unsettled,
}

/// The sizes of the modes of one [`FlexModel`], metres, and their rates,
/// m/s. Only a `FlexModel` (and later a flight) makes one, so the length
/// always fits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    sizes: Coordinates,
    rates: Coordinates,
}

impl Shape {
    /// The size of each mode: how far the point that moves most in it has
    /// moved, metres.
    pub fn sizes(&self) -> &[f64] {
        &self.sizes
    }

    /// m/s.
    pub fn rates(&self) -> &[f64] {
        &self.rates
    }

    /// For the flight, which advances a shape of the same model. `sizes`
    /// and `rates` have one entry per mode.
    pub(crate) fn new(sizes: Coordinates, rates: Coordinates) -> Shape {
        debug_assert_eq!(sizes.len(), rates.len());
        Shape { sizes, rates }
    }

    /// The sizes and the rates.
    pub(crate) fn coordinates(&self) -> (Coordinates, Coordinates) {
        (self.sizes, self.rates)
    }
}

/// One value per shape coordinate of a plane: sizes, rates or
/// accelerations. A fixed array of [`MAX_SHAPE_COORDINATES`] entries, so
/// that the step of a flexible flight allocates nothing; it reads as a
/// slice of the plane's coordinates only.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Coordinates {
    len: usize,
    values: [f64; MAX_SHAPE_COORDINATES],
}

impl Coordinates {
    /// `len` values, `value(k)` for coordinate `k`.
    ///
    /// # Panics
    ///
    /// If `len` exceeds [`MAX_SHAPE_COORDINATES`].
    pub fn from_fn(len: usize, mut value: impl FnMut(usize) -> f64) -> Coordinates {
        assert!(len <= MAX_SHAPE_COORDINATES, "a plane has at most {MAX_SHAPE_COORDINATES} shape coordinates");
        let mut values = [0.0; MAX_SHAPE_COORDINATES];
        values[..len].iter_mut().enumerate().for_each(|(k, entry)| *entry = value(k));
        Coordinates { len, values }
    }

    pub fn zeros(len: usize) -> Coordinates {
        Coordinates::from_fn(len, |_| 0.0)
    }

    pub fn from_slice(values: &[f64]) -> Coordinates {
        Coordinates::from_fn(values.len(), |k| values[k])
    }
}

impl std::ops::Deref for Coordinates {
    type Target = [f64];

    fn deref(&self) -> &[f64] {
        &self.values[..self.len]
    }
}

impl PartialEq for Coordinates {
    fn eq(&self, other: &Coordinates) -> bool {
        **self == **other
    }
}

impl Serialize for Coordinates {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (**self).serialize(serializer)
    }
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

/// The mesh of a plane with its springs and stiffness matrix: everything
/// that the modes come from.
#[derive(Debug, Clone)]
pub(crate) struct MeshModel {
    pub frames: Vec<PanelFrame>,
    pub joints: Vec<Joint>,
    pub mesh: Mesh,
    /// The checks measure the energy of these springs.
    #[cfg_attr(not(test), allow(dead_code))]
    pub springs: Springs,
    pub stiffness: BlockMatrix,
}

impl MeshModel {
    /// The mesh of `plane` with triangles of about `edge` metres, its
    /// points in the body frame of a plane whose centre of mass lies at
    /// `center_of_mass` in the plane frame.
    pub fn new(
        plane: &PlaneGeometry,
        center_of_mass: DVec3,
        params: &StiffnessParams,
        layers: Layers,
        edge: f64,
    ) -> Result<MeshModel, FlexError> {
        let frames: Vec<PanelFrame> = plane.panels().iter().map(|p| PanelFrame::new(p, center_of_mass)).collect();
        let joints = joints(&frames);
        let mass_per_area = plane.paper().grammage.kg_per_m2();
        let mesh = Mesh::new(&frames, &joints, mass_per_area, edge).map_err(|e| FlexError::Mesh { panel: e.panel })?;
        let paper = PaperStiffness::new(params, plane.paper());
        let springs = Springs::new(&mesh, &frames, &joints, &paper, layers);
        let stiffness = springs.stiffness(|_| true);
        Ok(MeshModel { frames, joints, mesh, springs, stiffness })
    }

    /// The lumped mass of each point, kg.
    pub fn masses(&self) -> Vec<f64> {
        self.mesh.points.iter().map(|p| p.mass).collect()
    }

    /// The place of each point in the stiff shape, body frame.
    pub fn rest(&self) -> Vec<DVec3> {
        self.mesh.points.iter().map(|p| p.rest).collect()
    }

    /// The points of each panel weighted by the area of the panel's own
    /// triangles around them, m².
    pub fn panel_regions(&self) -> Vec<Vec<Weighted>> {
        let mut regions = vec![Vec::new(); self.frames.len()];
        for t in &self.mesh.triangles {
            for &point in &t.corners {
                regions[t.panel].push(Weighted { point, weight: t.area() / 3.0 });
            }
        }
        regions
    }

    /// For each part of `structure`, the paper of the part and the paper
    /// that holds it across its fold line.
    pub fn part_regions(&self, structure: &Structure) -> Vec<PartRegions> {
        let panels = self.panel_regions();
        let center_of_mass = structure.model().center_of_mass();
        let gather =
            |list: &[usize]| -> Vec<Weighted> { list.iter().flat_map(|&p| panels[p].iter().copied()).collect() };
        structure
            .parts()
            .iter()
            .map(|part| PartRegions {
                part: gather(part.panels()),
                across: gather(&across_fold(part.panels(), part.fold().map(|e| e - center_of_mass), &self.joints)),
            })
            .collect()
    }
}

/// The paper of a part and the paper across its fold line that holds it.
#[derive(Debug, Clone)]
pub(crate) struct PartRegions {
    pub part: Vec<Weighted>,
    pub across: Vec<Weighted>,
}

impl PartRegions {
    /// The turn of the part against the paper that holds it under
    /// `displacement`, radians per unit of displacement, body frame (D49).
    /// Against the mean axes if nothing holds it.
    pub fn turn(&self, rest: &[DVec3], displacement: &[DVec3]) -> DVec3 {
        let turn = |region: &[Weighted]| fit(region, rest, displacement).map_or(DVec3::ZERO, |m| m.turn);
        turn(&self.part) - turn(&self.across)
    }
}

/// The modes of one plane. Built once, immutable, cheap to share behind an
/// `Arc`.
#[derive(Debug, Clone)]
pub struct FlexModel {
    structure: Structure,
    plane: PlaneGeometry,
    /// The kept modes, ascending in frequency.
    modes: Vec<Mode>,
    /// Per panel, per mode: how the panel moves as a flat piece.
    panel_motions: Vec<Vec<RigidMotion>>,
    /// Per part of the structure, per mode: its turn against the paper
    /// across its fold line, radians per metre of mode size.
    part_turns: Vec<Vec<DVec3>>,
    /// Per lattice of the flight model: how the paper under each strip and
    /// each vortex moves in each mode (D48).
    footprints: Vec<air::Footprint>,
    /// The air that moves with the modes, per unit of air density, m³,
    /// row-major: `a_kl` of D46.
    air_mass: Vec<f64>,
}

impl FlexModel {
    /// `structure` holds the flight model and the stiffness values of
    /// `plane`; it is kept, so the three cannot be mixed up later.
    pub fn new(plane: &PlaneGeometry, structure: Structure, layers: Layers) -> Result<FlexModel, FlexError> {
        let model = structure.model();
        let built = MeshModel::new(plane, model.center_of_mass(), structure.params(), layers, MESH_EDGE)?;
        let moments = built.mesh.exact_moments(&built.frames, plane.paper().grammage.kg_per_m2());
        if !matches_model(&moments, model.mass(), model.inertia(), reach(&built.frames)) {
            return Err(FlexError::MassMismatch);
        }
        let (masses, rest) = (built.masses(), built.rest());
        let flexibility =
            Flexibility::free(&built.stiffness, &masses, &rest).map_err(|e| FlexError::Mechanism { point: e.point })?;
        let modes: Vec<Mode> = lowest_modes(&flexibility, &built.stiffness, MAX_SHAPE_COORDINATES)
            .into_iter()
            .take_while(|m| m.frequency() < MODE_CAP)
            .collect();
        let motions_of = |region: &[Weighted]| -> Vec<RigidMotion> {
            modes.iter().filter_map(|m| fit(region, &rest, &m.pattern)).collect()
        };
        let panel_motions: Vec<Vec<RigidMotion>> = built.panel_regions().iter().map(|r| motions_of(r)).collect();
        let part_turns = built
            .part_regions(&structure)
            .iter()
            .map(|regions| modes.iter().map(|m| regions.turn(&rest, &m.pattern)).collect())
            .collect();
        let lattices = structure.model().lattices();
        let footprints = air::footprints(lattices, &built.mesh, &modes);
        // The lattice for air from the nose (`DIRECTIONS[0]`) covers the
        // plane as it flies.
        let air_mass = air::air_mass(&lattices[0], &footprints[0], modes.len());
        Ok(FlexModel { structure, plane: plane.clone(), modes, panel_motions, part_turns, footprints, air_mass })
    }

    pub fn structure(&self) -> &Structure {
        &self.structure
    }

    /// 0 to [`MAX_SHAPE_COORDINATES`]. Zero: the plane is stiff and flies as
    /// `Simulation::new` flies it.
    pub fn coordinates(&self) -> usize {
        self.modes.len()
    }

    /// Frequency of each mode in still air, Hz, ascending, all below
    /// [`MODE_CAP`].
    pub fn frequencies(&self) -> Vec<f64> {
        self.modes.iter().map(Mode::frequency).collect()
    }

    /// The shape with no bending.
    pub fn at_rest(&self) -> Shape {
        Shape { sizes: Coordinates::zeros(self.coordinates()), rates: Coordinates::zeros(self.coordinates()) }
    }

    /// The plane bent by `shape`, in the plane frame of the stiff plane: the
    /// same panels in the same order, each moved as a flat piece by the
    /// rotation that the modes give it, exactly, not to first order. Every
    /// panel keeps the invariants of `Panel`.
    pub fn bent(&self, shape: &Shape) -> PlaneGeometry {
        self.check(shape);
        let center_of_mass = self.structure.model().center_of_mass();
        let panels = self
            .panel_moves(shape.sizes())
            .map(|(panel, moved)| {
                let outline = panel.outline().iter().map(|&corner| moved(corner - center_of_mass) + center_of_mass);
                Panel::new(outline.collect(), panel.paper_points().to_vec(), panel.stack_rank())
                    .expect("a rigid motion keeps a panel planar, convex and unstretched")
            })
            .collect();
        PlaneGeometry::new(*self.plane.paper(), panels)
    }

    /// The corners of every panel of the plane bent by the mode sizes
    /// `sizes`, body frame: the points of the bent plane that can touch the
    /// hall. A corner that panels share appears once per panel, since the
    /// panels move apart. Moved as in [`FlexModel::bent`].
    pub(crate) fn corners(&self, sizes: &[f64]) -> Vec<DVec3> {
        let center_of_mass = self.structure.model().center_of_mass();
        self.panel_moves(sizes)
            .flat_map(|(panel, moved)| panel.outline().iter().map(move |&corner| moved(corner - center_of_mass)))
            .collect()
    }

    /// Each panel with the rigid motion that the mode sizes `sizes` give it,
    /// as a map of body-frame points, exact in the rotation.
    fn panel_moves(&self, sizes: &[f64]) -> impl Iterator<Item = (&Panel, impl Fn(DVec3) -> DVec3)> {
        self.plane.panels().iter().zip(&self.panel_motions).map(move |(panel, motions)| {
            let (shift, turn) = combine(motions.iter().map(|m| (m.shift, m.turn)), sizes);
            // A panel without triangles of its own has no motion.
            let centre = motions.first().map_or(DVec3::ZERO, |m| m.centre);
            let rotation = DQuat::from_scaled_axis(turn);
            (panel, move |point: DVec3| centre + rotation * (point - centre) + shift)
        })
    }

    /// How far each part of `structure().parts()` has turned against the
    /// paper across its fold line: a rotation vector, radians, body frame.
    /// Linear in the sizes of the modes.
    pub fn part_turns(&self, shape: &Shape) -> Vec<DVec3> {
        (0..self.part_turns.len()).map(|part| self.part_turn(shape, part)).collect()
    }

    /// The entry `part` of [`FlexModel::part_turns`], without the vector.
    pub(crate) fn part_turn(&self, shape: &Shape, part: usize) -> DVec3 {
        self.check(shape);
        combine(self.part_turns[part].iter().map(|&t| (DVec3::ZERO, t)), shape.sizes()).1
    }

    fn check(&self, shape: &Shape) {
        assert_eq!(shape.sizes.len(), self.coordinates(), "a shape of another FlexModel");
    }

    /// The kept modes: patterns per point of the mesh, modal masses, `ω²`.
    pub(crate) fn modes(&self) -> &[Mode] {
        &self.modes
    }

    /// The lattices of the flight model with the footprints of the modes.
    pub(crate) fn air(&self) -> air::BentAir<'_> {
        air::BentAir { lattices: self.structure.model().lattices(), footprints: &self.footprints }
    }

    /// See the field.
    pub(crate) fn air_mass(&self) -> &[f64] {
        &self.air_mass
    }

    /// The same plane with only its first `count` modes.
    #[cfg(test)]
    pub(crate) fn first_modes(&self, count: usize) -> FlexModel {
        let count = count.min(self.coordinates());
        let cut = |list: &Vec<DVec3>| list[..count].to_vec();
        let lattice = &self.structure.model().lattices()[0];
        let footprints: Vec<air::Footprint> =
            self.footprints.iter().map(|strips| strips.iter().map(|modes| modes[..count].to_vec()).collect()).collect();
        FlexModel {
            modes: self.modes[..count].to_vec(),
            panel_motions: self.panel_motions.iter().map(|m| m.iter().take(count).copied().collect()).collect(),
            part_turns: self.part_turns.iter().map(cut).collect(),
            air_mass: air::air_mass(lattice, &footprints[0], count),
            footprints,
            ..self.clone()
        }
    }
}

/// `Σ q_k (shift_k, turn_k)`.
fn combine(per_mode: impl Iterator<Item = (DVec3, DVec3)>, sizes: &[f64]) -> (DVec3, DVec3) {
    per_mode.zip(sizes).fold((DVec3::ZERO, DVec3::ZERO), |(s, t), ((shift, turn), q)| (s + shift * *q, t + turn * *q))
}

/// The panels that hold a part at its fold line: those joined to one of the
/// part's panels by a joint that lies on the fold line `fold` (body frame).
/// A part whose fold line holds no such joint is held by every panel joined
/// to it.
fn across_fold(part: &[usize], fold: [DVec3; 2], joints: &[Joint]) -> Vec<usize> {
    let axis = (fold[1] - fold[0]).normalize_or_zero();
    let off_line = |p: DVec3| {
        let d = p - fold[0];
        (d - axis * d.dot(axis)).length()
    };
    let crossing = || {
        joints.iter().filter_map(|j| {
            let [a, b] = j.panels;
            match (part.contains(&a), part.contains(&b)) {
                (true, false) => Some((j, b)),
                (false, true) => Some((j, a)),
                _ => None,
            }
        })
    };
    let mut across: Vec<usize> =
        crossing().filter(|(j, _)| j.ends.iter().all(|&e| off_line(e) < FOLD_LINE_REACH)).map(|(_, p)| p).collect();
    if across.is_empty() {
        across = crossing().map(|(_, p)| p).collect();
    }
    across.sort_unstable();
    across.dedup();
    across
}

/// No corner of the panels lies further than this from the centre of mass,
/// metres.
fn reach(frames: &[PanelFrame]) -> f64 {
    frames.iter().flat_map(|f| &f.corners).map(|c| c.length()).fold(0.0, f64::max)
}

/// True if the moments of the mesh (body frame) match the flight model's
/// mass and inertia, with the centre of mass at the origin.
fn matches_model(moments: &Moments, mass: f64, inertia: DMat3, reach: f64) -> bool {
    let size = |m: DMat3| m.to_cols_array().iter().map(|x| x * x).sum::<f64>().sqrt();
    (moments.mass - mass).abs() <= MASS_MATCH * mass
        && moments.centre().length() <= MASS_MATCH * reach
        && size(moments.inertia() - inertia) <= MASS_MATCH * size(inertia)
}
