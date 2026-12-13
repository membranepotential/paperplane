//! The energy of the mesh and its stiffness matrix (D47):
//! `E = E_stretch + E_bend + E_crease + E_tie`.
//!
//! `Springs::energy`, built for the tests, is the full nonlinear energy of
//! a placed mesh, zero in the stiff shape. [`Springs::stiffness`] is its second derivative
//! there, worked out by hand; a test compares the two by central differences
//! (`linalg::assert_slope`).

use std::collections::BTreeMap;

use paper_fold::Paper;
use paper_geom::{DMat3, DVec2, DVec3};

use super::Layers;
use super::mesh::Mesh;
use super::sparse::BlockMatrix;
use crate::linalg::outer;
use crate::structure::StiffnessParams;
use crate::structure::joints::Joint;
use crate::structure::panel::PanelFrame;

#[cfg(any(test, feature = "lab"))]
pub(crate) mod balance;
#[cfg(any(test, feature = "lab"))]
mod dual;
#[cfg(any(test, feature = "lab"))]
pub(crate) mod exact;

/// Young's modulus of the paper in its plane, Pa. About 4 GPa: copy paper of
/// 65 g/m² measured 6.6 GPa along and 2.6 GPa across the fibres (D47, "Paper
/// values"). The stretching stiffness `E·t` is this times the thickness of
/// the [`Paper`]: 4·10⁵ N/m for 0.1 mm. The bending of a plane depends
/// little on it; `StiffnessParams` has no value for it.
pub(crate) const STRETCH_MODULUS: f64 = 4e9;

/// Poisson's ratio of the paper (D47): 0.378 and 0.129 were measured for the
/// two directions.
pub(crate) const POISSON_RATIO: f64 = 0.3;

/// Stiffness of one tie between layers, N/m (D47, the prototype's value).
/// Stiff against the bending of a few millimetres of paper, soft against
/// its stretching.
pub(crate) const TIE_STIFFNESS: f64 = 1000.0;

/// A point is tied to a layer that lies at most this far from it along the
/// layer's normal, metres (D47).
pub(crate) const TIE_REACH: f64 = 1e-3;

/// A panel nearer than this, metres, lies in the point's own layer, not on
/// another one.
const SAME_LAYER: f64 = 1e-9;

/// Panels whose normals lie closer than this cosine lie on each other (about
/// 1.8°, the prototype's value).
const PARALLEL_LAYERS: f64 = 0.9995;

/// A tie's point must project at least this far, metres, inside the other
/// layer's panel; on its edge it is held by the crease there.
const INSIDE_LAYER: f64 = 1e-7;

/// The Poisson's ratio with which a mesh of near-equal triangles with hinge
/// springs bends (D47, "the linear mesh model"): a narrow strip of such a
/// mesh is softer than the stiffness of its hinges by `1 − (1/3)²`. Not a
/// property of the paper; [`POISSON_RATIO`] is.
const HINGE_MESH_POISSON_RATIO: f64 = 1.0 / 3.0;

/// The stiffness values of the paper, from [`StiffnessParams`] and the
/// [`Paper`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperStiffness {
    /// Bending stiffness of the hinges for bending along the machine
    /// direction (an edge across the fibres), N·m. `StiffnessParams` gives
    /// the stiffness `D` of a narrow strip, which is what data sheets
    /// measure; the hinges get `D / (1 − ν²)` with the mesh's
    /// [`HINGE_MESH_POISSON_RATIO`], so a strip of the mesh bends like a
    /// strip of the paper (D47, changed in FX4: before, the mesh was 11 %
    /// softer than the paper it was given).
    pub bending_machine: f64,
    /// The same across the machine direction, N·m.
    pub bending_cross: f64,
    /// Unit vector of the machine direction on the unfolded sheet.
    pub machine_axis: DVec2,
    /// `E·t`, N/m.
    pub stretch: f64,
    /// `κ`, torque per radian per metre of crease, N.
    pub crease: f64,
}

impl PaperStiffness {
    pub fn new(params: &StiffnessParams, paper: &Paper) -> PaperStiffness {
        let t = paper.thickness.metres();
        let strip_to_hinge = 1.0 / (1.0 - HINGE_MESH_POISSON_RATIO * HINGE_MESH_POISSON_RATIO);
        PaperStiffness {
            bending_machine: params.modulus_machine * t.powi(3) / 12.0 * strip_to_hinge,
            bending_cross: params.modulus_cross * t.powi(3) / 12.0 * strip_to_hinge,
            machine_axis: params.machine_direction.axis(paper.size),
            stretch: STRETCH_MODULUS * t,
            crease: params.crease_stiffness,
        }
    }

    /// `D(e) = D_MD sin²γ + D_CD cos²γ` for a hinge along `edge` on the sheet,
    /// with `γ` the angle between the edge and the fibres (D47). A hinge
    /// along the fibres bends them sideways: the smaller `D_CD`.
    pub fn bending_about(&self, edge: DVec2) -> f64 {
        let cos2 = (edge.normalize().dot(self.machine_axis)).powi(2);
        self.bending_machine * (1.0 - cos2) + self.bending_cross * cos2
    }

    /// The plane-stress matrix `C` of D47, N/m, for the strain `(ε_xx,
    /// ε_yy, γ_xy)`.
    fn membrane(&self) -> [[f64; 3]; 3] {
        let c = self.stretch / (1.0 - POISSON_RATIO * POISSON_RATIO);
        let nu = POISSON_RATIO;
        [[c, c * nu, 0.0], [c * nu, c, 0.0], [0.0, 0.0, c * (1.0 - nu) / 2.0]]
    }
}

/// What stores the energy of a spring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Stretch,
    /// A hinge between two triangles where the paper runs on: inside a
    /// panel, or across a joint that is flat.
    Bend,
    /// A hinge on a crease, in series with the paper (D47).
    Crease,
    Tie,
}

/// One triangle resisting stretch and shear in its plane.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    corners: [usize; 3],
    /// m², in the stiff shape.
    area: f64,
    /// `F = Σ x_i c_iᵀ` is the deformation gradient from the triangle's own
    /// flat frame in the stiff shape to space.
    gradients: [DVec2; 3],
    /// The triangle's frame in the stiff shape: the images of its two axes.
    axes: [DVec3; 2],
}

/// Two triangles that share an edge, as a hinge. Points `[a, b]` are the
/// edge, `c` and `d` the far corners of the two triangles.
#[derive(Debug, Clone, Copy)]
pub struct Hinge {
    pub points: [usize; 4],
    pub kind: Kind,
    /// N·m per radian.
    pub stiffness: f64,
    /// The angle between the triangles in the stiff shape, radians, which
    /// the energy is measured from.
    #[cfg_attr(not(test), allow(dead_code))]
    pub rest: f64,
}

/// A point held to the layer next to it, at the place under it.
///
/// The place under the point is carried along with that layer as a thin
/// plate carries a point above its middle: it moves with the layer and
/// with the layer's turn, `u_b + h·δn`, where `h` is the point's height
/// above the layer and `δn` the turn of the layer's normal. A rigid motion
/// of the whole plane then stretches no tie, glued or loose, and a glued
/// stack bends as one thick plate.
#[derive(Debug, Clone, Copy)]
struct Tie {
    point: usize,
    /// The triangle of the other layer and the weights of its corners.
    under: [usize; 3],
    weights: [f64; 3],
    /// The other layer's normal.
    normal: DVec3,
    /// The point's height above the other layer along `normal`, metres.
    height: f64,
    /// The gradient of each corner's weight in the plane of the triangle,
    /// 1/m: the normal turns by `δn = −Σ slope_i (n·u_i)`.
    slopes: [DVec3; 3],
}

impl Tie {
    /// The gap `u_a − u_b − h·δn` as a sum of matrices times the motions
    /// of the tie's four points: the point, then the corners under it.
    fn terms(&self) -> [(usize, DMat3); 4] {
        let corner = |k: usize| {
            (self.under[k], -DMat3::IDENTITY * self.weights[k] + outer(self.slopes[k], self.normal) * self.height)
        };
        [(self.point, DMat3::IDENTITY), corner(0), corner(1), corner(2)]
    }
}

/// Energy in each kind of spring, joules.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Energy {
    pub stretch: f64,
    pub bend: f64,
    pub crease: f64,
    pub tie: f64,
}

#[cfg(test)]
impl Energy {
    pub fn total(&self) -> f64 {
        self.stretch + self.bend + self.crease + self.tie
    }
}

/// Every spring of the mesh.
#[derive(Debug, Clone)]
pub struct Springs {
    /// The stiff shape, which the energy is measured from.
    #[cfg_attr(not(test), allow(dead_code))]
    rest: Vec<DVec3>,
    membrane: [[f64; 3]; 3],
    stretch: Vec<Stretch>,
    hinges: Vec<Hinge>,
    ties: Vec<Tie>,
    layers: Layers,
}

impl Springs {
    pub fn new(
        mesh: &Mesh,
        frames: &[PanelFrame],
        joints: &[Joint],
        paper: &PaperStiffness,
        layers: Layers,
    ) -> Springs {
        let rest: Vec<DVec3> = mesh.points.iter().map(|p| p.rest).collect();
        let stretch = mesh.triangles.iter().map(|t| stretch(t.corners.map(|i| rest[i]), t.corners)).collect();
        Springs {
            membrane: paper.membrane(),
            stretch,
            hinges: hinges(mesh, &rest, joints, paper),
            ties: ties(mesh, frames, &rest),
            layers,
            rest,
        }
    }

    #[cfg(test)]
    pub fn hinges(&self) -> &[Hinge] {
        &self.hinges
    }

    #[cfg(test)]
    pub fn tie_count(&self) -> usize {
        self.ties.len()
    }

    /// The energy of the mesh with its points at `x`, body frame. The
    /// checks compare [`Springs::stiffness`] with its second derivative.
    #[cfg(test)]
    pub fn energy(&self, x: &[DVec3]) -> Energy {
        let c = self.membrane;
        let stretch = self
            .stretch
            .iter()
            .map(|s| {
                let [f1, f2] =
                    [0, 1].map(|a| s.corners.iter().zip(&s.gradients).map(|(&i, g)| x[i] * g[a]).sum::<DVec3>());
                // Green's strain, Voigt order with twice the shear.
                let e = [(f1.dot(f1) - 1.0) / 2.0, (f2.dot(f2) - 1.0) / 2.0, f1.dot(f2)];
                let mut form = 0.0;
                for a in 0..3 {
                    for b in 0..3 {
                        form += e[a] * c[a][b] * e[b];
                    }
                }
                form * s.area / 2.0
            })
            .sum();
        let (mut bend, mut crease) = (0.0, 0.0);
        for h in &self.hinges {
            let turn = wrap(dihedral(h.points.map(|i| x[i])).angle - h.rest);
            let e = h.stiffness * turn * turn / 2.0;
            match h.kind {
                Kind::Crease => crease += e,
                _ => bend += e,
            }
        }
        let tie = self
            .ties
            .iter()
            .map(|t| {
                let gap = self.tie_gap(t, |i| x[i] - self.rest[i]);
                TIE_STIFFNESS * gap.length_squared() / 2.0
            })
            .sum();
        Energy { stretch, bend, crease, tie }
    }

    /// How far a tie is pulled: the motion of its point against the place
    /// under it, in the directions the tie holds.
    #[cfg(test)]
    fn tie_gap(&self, tie: &Tie, motion: impl Fn(usize) -> DVec3) -> DVec3 {
        let gap: DVec3 = tie.terms().iter().map(|&(i, m)| m * motion(i)).sum();
        self.held_directions(tie.normal) * gap
    }

    /// The directions in which a tie holds: along the normal only for loose
    /// layers, all three for glued ones.
    fn held_directions(&self, normal: DVec3) -> DMat3 {
        match self.layers {
            Layers::Loose => outer(normal, normal),
            Layers::Glued => DMat3::IDENTITY,
        }
    }

    /// The second derivative of `Springs::energy` in the stiff shape, for
    /// the springs whose kind passes `keep`, N/m. Every spring is unloaded
    /// there, so only the first derivatives of the strains and angles count.
    pub fn stiffness(&self, keep: impl Fn(Kind) -> bool) -> BlockMatrix {
        let mut blocks: Vec<(usize, usize, DMat3)> = Vec::new();
        if keep(Kind::Stretch) {
            let c = self.membrane;
            for s in &self.stretch {
                // Rows of the linear strain per point: `δε = Σ B_i u_i`.
                let rows = |i: usize| {
                    let g = s.gradients[i];
                    [s.axes[0] * g.x, s.axes[1] * g.y, s.axes[0] * g.y + s.axes[1] * g.x]
                };
                for i in 0..3 {
                    for j in 0..3 {
                        let (ri, rj) = (rows(i), rows(j));
                        let mut block = DMat3::ZERO;
                        for a in 0..3 {
                            for b in 0..3 {
                                if c[a][b] != 0.0 {
                                    block += outer(ri[a], rj[b]) * (c[a][b] * s.area);
                                }
                            }
                        }
                        blocks.push((s.corners[i], s.corners[j], block));
                    }
                }
            }
        }
        for h in self.hinges.iter().filter(|h| keep(h.kind)) {
            let g = dihedral(h.points.map(|i| self.rest[i])).gradient;
            for a in 0..4 {
                for b in 0..4 {
                    blocks.push((h.points[a], h.points[b], outer(g[a], g[b]) * h.stiffness));
                }
            }
        }
        if keep(Kind::Tie) {
            for t in &self.ties {
                let held = self.held_directions(t.normal) * TIE_STIFFNESS;
                let terms = t.terms();
                for &(a, ma) in &terms {
                    for &(b, mb) in &terms {
                        blocks.push((a, b, ma.transpose() * held * mb));
                    }
                }
            }
        }
        BlockMatrix::from_blocks(self.rest.len(), blocks)
    }
}

/// The stretch element of a triangle placed at `x`.
fn stretch(x: [DVec3; 3], corners: [usize; 3]) -> Stretch {
    let e1 = (x[1] - x[0]).normalize();
    let normal = e1.cross(x[2] - x[0]).normalize();
    let e2 = normal.cross(e1);
    let flat = x.map(|p| DVec2::new((p - x[0]).dot(e1), (p - x[0]).dot(e2)));
    let (u, v) = (flat[1] - flat[0], flat[2] - flat[0]);
    let det = u.perp_dot(v);
    // `F = [x₁ − x₀, x₂ − x₀] · [u v]⁻¹`: the rows of the inverse are the
    // weights of corners 1 and 2.
    let g1 = DVec2::new(v.y, -v.x) / det;
    let g2 = DVec2::new(-u.y, u.x) / det;
    Stretch { corners, area: det.abs() / 2.0, gradients: [-g1 - g2, g1, g2], axes: [e1, e2] }
}

/// The angle of a hinge with its derivative, from one call ([`dihedral`]),
/// so the two always belong to the same four points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Dihedral {
    /// The signed angle between the triangles `a b c` and `b a d` across
    /// the edge `a b`: zero where they lie flat, radians (D47, `θ`).
    pub angle: f64,
    /// The derivative of `angle` by the place of each of the four points,
    /// worked out by hand, 1/m. `the_dihedral_gradient_is_the_derivative_of_the_angle`
    /// (`flex/checks.rs`) holds it against central differences.
    pub gradient: [DVec3; 4],
}

/// The angle of the hinge with the points `[a, b, c, d]` and its derivative.
pub(crate) fn dihedral([a, b, c, d]: [DVec3; 4]) -> Dihedral {
    let e = b - a;
    let first = e.cross(c - a);
    let second = (d - a).cross(e);
    let angle = e.normalize().dot(second.cross(first)).atan2(first.dot(second));
    let length = e.length();
    let gc = first * (length / first.length_squared());
    let gd = second * (length / second.length_squared());
    let l2 = length * length;
    let ga = -(gc * ((b - c).dot(e) / l2) + gd * ((b - d).dot(e) / l2));
    let gb = -(gc * ((c - a).dot(e) / l2) + gd * ((d - a).dot(e) / l2));
    Dihedral { angle, gradient: [ga, gb, gc, gd] }
}

/// An angle moved into `(−π, π]`.
#[cfg(any(test, feature = "lab"))]
pub fn wrap(angle: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let wrapped = angle.rem_euclid(TAU);
    if wrapped > PI { wrapped - TAU } else { wrapped }
}

/// Every pair of triangles that shares an edge, as a hinge.
/// A triangle on an edge, and its corner off the edge.
type Side = (usize, usize);

fn hinges(mesh: &Mesh, rest: &[DVec3], joints: &[Joint], paper: &PaperStiffness) -> Vec<Hinge> {
    // Per pair of panels: whether the paper runs on flat between them.
    let flat: BTreeMap<[usize; 2], bool> = joints
        .iter()
        .map(|j| {
            let [a, b] = j.panels;
            ([a.min(b), a.max(b)], j.is_flat())
        })
        .collect();
    // Per edge: each triangle on it and the corner of that triangle off it.
    let mut sides: BTreeMap<[usize; 2], Vec<Side>> = BTreeMap::new();
    for (index, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b, far) = (t.corners[k], t.corners[(k + 1) % 3], t.corners[(k + 2) % 3]);
            sides.entry([a.min(b), a.max(b)]).or_default().push((index, far));
        }
    }
    let mut edges: Vec<([usize; 2], Vec<Side>)> = sides.into_iter().filter(|(_, s)| s.len() == 2).collect();
    edges.sort_by_key(|(edge, _)| *edge);
    edges
        .into_iter()
        .map(|([a, b], sides)| {
            let [(first, c), (second, d)] = [sides[0], sides[1]];
            let (one, two) = (&mesh.triangles[first], &mesh.triangles[second]);
            let along = mesh.points[b].paper - mesh.points[a].paper;
            let length = along.length();
            let bending = paper.bending_about(along) * length * length / (one.area() + two.area());
            let crease = one.panel != two.panel
                && !flat.get(&[one.panel.min(two.panel), one.panel.max(two.panel)]).copied().unwrap_or(false);
            let points = [a, b, c, d];
            let (kind, stiffness) = if crease {
                (Kind::Crease, 1.0 / (1.0 / bending + 1.0 / (paper.crease * length)))
            } else {
                (Kind::Bend, bending)
            };
            Hinge { points, kind, stiffness, rest: dihedral(points.map(|i| rest[i])).angle }
        })
        .collect()
}

/// Every point that lies over another layer within [`TIE_REACH`], tied to
/// the nearest such layer on each side.
fn ties(mesh: &Mesh, frames: &[PanelFrame], rest: &[DVec3]) -> Vec<Tie> {
    let mut own: Vec<Vec<usize>> = vec![Vec::new(); mesh.points.len()];
    for (panel, points) in mesh.panel_points.iter().enumerate() {
        for &p in points {
            own[p].push(panel);
        }
    }
    let mut ties = Vec::new();
    for (point, panels) in own.iter().enumerate() {
        let position = mesh.points[point].rest;
        // The nearest layer below and above: distance and panel.
        let mut nearest: [Option<(f64, usize)>; 2] = [None, None];
        for (panel, frame) in frames.iter().enumerate() {
            if panels.contains(&panel)
                || !panels.iter().any(|&p| frames[p].normal.dot(frame.normal).abs() > PARALLEL_LAYERS)
            {
                continue;
            }
            let height = (position - frame.corners[0]).dot(frame.normal);
            if height.abs() <= SAME_LAYER || height.abs() > TIE_REACH {
                continue;
            }
            let on_paper = frame.paper[0] + frame.to_paper(position - frame.corners[0]);
            if !inside(&frame.paper, on_paper, INSIDE_LAYER) {
                continue;
            }
            let side = usize::from(height > 0.0);
            if nearest[side].is_none_or(|(old, _)| height.abs() < old) {
                nearest[side] = Some((height.abs(), panel));
            }
        }
        for (_, panel) in nearest.into_iter().flatten() {
            let frame = &frames[panel];
            let q = frame.paper[0] + frame.to_paper(position - frame.corners[0]);
            let found = mesh.triangles.iter().filter(|t| t.panel == panel).find_map(|t| {
                let [a, b, c] = t.paper;
                let det = (b - a).perp_dot(c - a);
                let w1 = (q - a).perp_dot(c - a) / det;
                let w2 = (b - a).perp_dot(q - a) / det;
                let weights = [1.0 - w1 - w2, w1, w2];
                weights.iter().all(|&w| w > -1e-9).then_some((t.corners, weights))
            });
            if let Some((under, weights)) = found {
                let corners = under.map(|i| rest[i]);
                let place: DVec3 = corners.iter().zip(weights).map(|(c, w)| *c * w).sum();
                let height = (position - place).dot(frame.normal);
                let element = stretch(corners, under);
                let slopes = element.gradients.map(|g| element.axes[0] * g.x + element.axes[1] * g.y);
                ties.push(Tie { point, under, weights, normal: frame.normal, height, slopes });
            }
        }
    }
    ties
}

/// True if `p` lies inside the convex polygon at least `margin` from its edges.
fn inside(polygon: &[DVec2], p: DVec2, margin: f64) -> bool {
    let n = polygon.len();
    let turning: f64 = (0..n).map(|k| polygon[k].perp_dot(polygon[(k + 1) % n])).sum();
    (0..n).all(|k| {
        let (a, b) = (polygon[k], polygon[(k + 1) % n]);
        turning.signum() * (b - a).perp_dot(p - a) / a.distance(b) > margin
    })
}
