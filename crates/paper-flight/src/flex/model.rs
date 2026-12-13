//! The model of a flexible plane: its mesh, its modes, how they move the
//! panels, the parts and the strips of the lattices, and the bent plane
//! (D46 to D49).

use paper_fold::{Panel, PlaneGeometry};
use paper_geom::{Angle, DMat3, DQuat, DVec3};

use super::{
    BetweenFolds, BlockMatrix, COORDINATE_ROOM, Coordinates, FlexError, Flexibility, Layers, MAX_SHAPE_COORDINATES,
    MESH_EDGE, MODE_CAP, Mesh, Mode, PaperBend, PaperStiffness, RigidMotion, Shape, Springs, Weighted, air, fit,
    lowest_modes,
};
use crate::mass::Moments;
use crate::structure::joints::{Joint, joints};
use crate::structure::panel::PanelFrame;
use crate::structure::{FOLD_LINE_REACH, StiffnessParams, Structure};

/// The mass, centre of mass and inertia of the mesh match the flight
/// model's within this share (D47, "Checks"). The two integrate the same
/// triangles of the same panels, so only rounding separates them.
pub(super) const MASS_MATCH: f64 = 1e-6;

/// The mesh of a plane with its springs and stiffness matrix: everything
/// that the modes come from.
#[derive(Debug, Clone)]
pub struct MeshModel {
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
pub struct PartRegions {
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
    pub(crate) panel_motions: Vec<Vec<RigidMotion>>,
    /// Per part of the structure, per mode: its turn against the paper
    /// across its fold line, radians per metre of mode size.
    part_turns: Vec<Vec<DVec3>>,
    /// Per lattice of the flight model: how the paper under each strip and
    /// each vortex moves in each mode (D48).
    footprints: Vec<air::Footprint>,
    /// The air that moves with the modes, per unit of air density, m³,
    /// row-major: `a_kl` of D46.
    air_mass: Vec<f64>,
    /// How the paper tilts against its panels with each mode: the bend
    /// between the folds (weakness 161).
    between_folds: BetweenFolds,
}

impl FlexModel {
    /// `structure` holds the flight model and the stiffness values of
    /// `plane`; it is kept, so the three cannot be mixed up later.
    pub fn new(plane: &PlaneGeometry, structure: Structure, layers: Layers) -> Result<FlexModel, FlexError> {
        FlexModel::on_mesh(plane, structure, layers, MESH_EDGE, MAX_SHAPE_COORDINATES)
    }

    /// As [`FlexModel::new`], on a mesh of triangles with the edge `edge`,
    /// metres, keeping at most `modes` modes: the probe of D70 compares
    /// meshes, a test of D46 compares 8 modes with 16.
    ///
    /// # Panics
    ///
    /// If `modes` exceeds [`COORDINATE_ROOM`].
    pub(crate) fn on_mesh(
        plane: &PlaneGeometry,
        structure: Structure,
        layers: Layers,
        edge: f64,
        modes: usize,
    ) -> Result<FlexModel, FlexError> {
        assert!(modes <= COORDINATE_ROOM, "room for at most {COORDINATE_ROOM} shape coordinates");
        let built = FlexModel::mesh_of(plane, &structure, layers, edge)?;
        let (masses, rest) = (built.masses(), built.rest());
        let flexibility =
            Flexibility::free(&built.stiffness, &masses, &rest).map_err(|e| FlexError::Mechanism { point: e.point })?;
        let modes: Vec<Mode> = lowest_modes(&flexibility, &built.stiffness, modes)
            .into_iter()
            .take_while(|m| m.frequency() < MODE_CAP)
            .collect();
        Ok(FlexModel::of_shapes(plane, structure, &built, modes))
    }

    /// The mesh of `plane`, checked against the mass and inertia of the
    /// flight model.
    fn mesh_of(
        plane: &PlaneGeometry,
        structure: &Structure,
        layers: Layers,
        edge: f64,
    ) -> Result<MeshModel, FlexError> {
        let model = structure.model();
        let built = MeshModel::new(plane, model.center_of_mass(), structure.params(), layers, edge)?;
        let moments = built.mesh.exact_moments(&built.frames, plane.paper().grammage.kg_per_m2());
        if !matches_model(&moments, model.mass(), model.inertia(), reach(&built.frames)) {
            return Err(FlexError::MassMismatch);
        }
        Ok(built)
    }

    /// The model whose bending shapes are `modes`, on the mesh `built`.
    fn of_shapes(plane: &PlaneGeometry, structure: Structure, built: &MeshModel, modes: Vec<Mode>) -> FlexModel {
        let rest = built.rest();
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
        let triangles = built.mesh.triangles.iter().map(|triangle| (triangle.corners, triangle.panel));
        let between_folds = BetweenFolds::new(triangles, &rest, &modes, &panel_motions);
        FlexModel {
            structure,
            plane: plane.clone(),
            modes,
            panel_motions,
            part_turns,
            footprints,
            air_mass,
            between_folds,
        }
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
        Shape::new(Coordinates::zeros(self.coordinates()), Coordinates::zeros(self.coordinates()))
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
    pub(crate) fn corners(&self, sizes: &[f64]) -> impl Iterator<Item = DVec3> {
        let center_of_mass = self.structure.model().center_of_mass();
        self.panel_moves(sizes)
            .flat_map(move |(panel, moved)| panel.outline().iter().map(move |&corner| moved(corner - center_of_mass)))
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

    /// How far the paper is bent in `shape`: the largest turn of a part at
    /// its fold line, and the bend between the folds. The one source of
    /// both numbers for every reader (weakness 161).
    pub fn bend(&self, shape: &Shape) -> PaperBend {
        self.check(shape);
        let at_fold = (!self.part_turns.is_empty()).then(|| {
            let most = self.part_turns(shape).iter().map(|turn| turn.length()).fold(0.0, f64::max);
            Angle::from_radians(most)
        });
        PaperBend::new(at_fold, self.between_folds.steepest(shape.sizes()))
    }

    /// The entry `part` of [`FlexModel::part_turns`], without the vector.
    pub(crate) fn part_turn(&self, shape: &Shape, part: usize) -> DVec3 {
        self.check(shape);
        combine(self.part_turns[part].iter().map(|&t| (DVec3::ZERO, t)), shape.sizes()).1
    }

    fn check(&self, shape: &Shape) {
        assert_eq!(shape.sizes().len(), self.coordinates(), "a shape of another FlexModel");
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
    #[cfg(any(test, feature = "lab"))]
    pub fn first_modes(&self, count: usize) -> FlexModel {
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
pub(super) fn reach(frames: &[PanelFrame]) -> f64 {
    frames.iter().flat_map(|f| &f.corners).map(|c| c.length()).fold(0.0, f64::max)
}

/// True if the moments of the mesh (body frame) match the flight model's
/// mass and inertia, with the centre of mass at the origin.
pub(super) fn matches_model(moments: &Moments, mass: f64, inertia: DMat3, reach: f64) -> bool {
    let size = |m: DMat3| m.to_cols_array().iter().map(|x| x * x).sum::<f64>().sqrt();
    (moments.mass - mass).abs() <= MASS_MATCH * mass
        && moments.centre().length() <= MASS_MATCH * reach
        && size(moments.inertia() - inertia) <= MASS_MATCH * size(inertia)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gap 14 of `docs/architecture/test-quality.md`: the check that the
    /// mesh carries the flight model's mass must also say no. A square
    /// sheet of side `s = 0.2 m` and mass `m = 5 g` in the plane `y = 0`,
    /// centred at the origin, made of two triangles. Its inertia follows
    /// from the plate formulas: `m s² / 12` about the two axes in its plane
    /// and `m s² / 6` about its normal. Its reach is half the diagonal.
    #[test]
    fn a_mesh_that_is_off_in_mass_centre_or_inertia_does_not_match_the_model() {
        let (s, m) = (0.2, 0.005);
        let corner = |x: f64, z: f64| DVec3::new(x * s / 2.0, 0.0, z * s / 2.0);
        let square = |shift: DVec3| {
            let [a, b, c, d] =
                [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)].map(|p| p + shift);
            Moments::ZERO.plus_triangle([a, b, c], m / 2.0).plus_triangle([a, c, d], m / 2.0)
        };
        let inertia = DMat3::from_diagonal(DVec3::new(m * s * s / 12.0, m * s * s / 6.0, m * s * s / 12.0));
        let reach = s / 2.0 * 2f64.sqrt();
        let centred = square(DVec3::ZERO);
        assert!(matches_model(&centred, m, inertia, reach), "the plate formulas hold");
        // Within the tolerance it still matches.
        let near = 1.0 + 0.1 * MASS_MATCH;
        assert!(matches_model(&centred, m * near, inertia * near, reach));
        assert!(matches_model(&square(DVec3::X * 0.1 * MASS_MATCH * reach), m, inertia, reach));
        // Off by 5 %, and off by ten times the tolerance: each alone fails.
        for off in [0.05, 10.0 * MASS_MATCH] {
            assert!(!matches_model(&centred, m * (1.0 + off), inertia, reach), "mass off by {off}");
            assert!(!matches_model(&square(DVec3::X * off * reach), m, inertia, reach), "centre off by {off}");
            assert!(!matches_model(&centred, m, inertia * (1.0 + off), reach), "inertia off by {off}");
        }
    }
}
