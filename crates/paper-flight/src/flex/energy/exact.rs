//! The energy of the mesh with exact angles and lengths (D105), its first
//! derivative (the forces of the springs) and its second derivative at any
//! shape (the tangent stiffness). Test builds only: a flight uses
//! [`Springs::stiffness`], the second derivative in the stiff shape, and
//! never this.
//!
//! - **Stretch:** Green's strain of each triangle, as [`Springs::energy`]
//!   has it. The derivatives are worked out by hand.
//! - **Hinges:** `k (θ − θ₀)² / 2` with the real angle `θ` between the two
//!   triangles. Its first derivative is [`dihedral_gradient`]; its second
//!   comes from [`Dual`] numbers.
//! - **Ties** of loose layers: the height of the point above the plane of
//!   the triangle under it, along that triangle's normal as it is now. A
//!   turn of the whole stack by any angle stretches no tie.
//!   [`Springs::energy`] measures along the normal of the stiff shape, which
//!   is the same to first order.

mod strains;

use paper_geom::{DMat3, DVec3};

use super::dual::{Dual, DualVec};
use super::{Hinge, Springs, Stretch, TIE_STIFFNESS, Tie, dihedral, dihedral_gradient, wrap};
use crate::flex::Layers;
use crate::flex::sparse::BlockMatrix;
use crate::linalg::outer;

/// The mesh has glued layers. The exact tie is built for loose layers only:
/// every case of D105 has them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GluedLayers;

/// The springs of a mesh with their exact energy.
pub(crate) struct ExactSprings<'a> {
    springs: &'a Springs,
    /// The stretch stiffness `E·t` of the paper is multiplied by this.
    stretch_factor: f64,
    /// Per point: the points it shares a spring with, itself among them,
    /// ascending. The pattern of the tangent's blocks.
    pattern: Vec<Vec<usize>>,
    /// Per tie: the height of its point above the layer under it in the
    /// stiff shape, metres.
    tie_rest: Vec<f64>,
}

impl<'a> ExactSprings<'a> {
    pub fn new(springs: &'a Springs) -> Result<ExactSprings<'a>, GluedLayers> {
        if !springs.ties.is_empty() && springs.layers == Layers::Glued {
            return Err(GluedLayers);
        }
        let mut pattern: Vec<Vec<usize>> = (0..springs.rest.len()).map(|i| vec![i]).collect();
        let mut join = |points: &[usize]| {
            for &i in points {
                pattern[i].extend_from_slice(points);
            }
        };
        springs.stretch.iter().for_each(|s| join(&s.corners));
        springs.hinges.iter().for_each(|h| join(&h.points));
        springs.ties.iter().for_each(|t| join(&tie_points(t)));
        for row in &mut pattern {
            row.sort_unstable();
            row.dedup();
        }
        let tie_rest = springs.ties.iter().map(|t| tie_height(t, &springs.rest).value).collect();
        Ok(ExactSprings { springs, stretch_factor: 1.0, pattern, tie_rest })
    }

    /// The same springs with the stretch stiffness `E·t` of the paper
    /// multiplied by `factor`: `STRETCH_MODULUS` is the one stiffness of
    /// the mesh that no measurement of the owner's sheet gives (D105).
    pub fn with_stretch_times(self, factor: f64) -> ExactSprings<'a> {
        ExactSprings { stretch_factor: factor, ..self }
    }

    /// The stiff shape, in which the springs store no energy.
    pub fn rest(&self) -> &[DVec3] {
        &self.springs.rest
    }

    /// The columns of the deformation gradient of a triangle at `x`.
    fn columns(s: &Stretch, x: &[DVec3]) -> [DVec3; 2] {
        [0, 1].map(|a| s.corners.iter().zip(&s.gradients).map(|(&i, g)| x[i] * g[a]).sum::<DVec3>())
    }

    /// Green's strain of a triangle (Voigt order, twice the shear) and the
    /// stress `C ε`, N/m.
    fn strain(&self, f: [DVec3; 2]) -> ([f64; 3], [f64; 3]) {
        let e = [(f[0].dot(f[0]) - 1.0) / 2.0, (f[1].dot(f[1]) - 1.0) / 2.0, f[0].dot(f[1])];
        let c = &self.springs.membrane;
        let stress = [0, 1, 2].map(|a| self.stretch_factor * (c[a][0] * e[0] + c[a][1] * e[1] + c[a][2] * e[2]));
        (e, stress)
    }

    /// The derivative of each entry of Green's strain by the place of corner
    /// `k` of the triangle.
    fn strain_rows(s: &Stretch, f: [DVec3; 2], k: usize) -> [DVec3; 3] {
        let g = s.gradients[k];
        [f[0] * g.x, f[1] * g.y, f[0] * g.y + f[1] * g.x]
    }

    fn ties(&self) -> impl Iterator<Item = (&Tie, f64)> {
        self.springs.ties.iter().zip(self.tie_rest.iter().copied())
    }

    /// The energy with the points at `x`, joules.
    pub fn energy(&self, x: &[DVec3]) -> f64 {
        let stretch: f64 = self
            .springs
            .stretch
            .iter()
            .map(|s| {
                let (e, stress) = self.strain(Self::columns(s, x));
                s.area / 2.0 * (e[0] * stress[0] + e[1] * stress[1] + e[2] * stress[2])
            })
            .sum();
        let hinges: f64 = self.springs.hinges.iter().map(|h| h.stiffness * turn(h, x).powi(2) / 2.0).sum();
        let ties: f64 =
            self.ties().map(|(t, rest)| TIE_STIFFNESS * (tie_height(t, x).value - rest).powi(2) / 2.0).sum();
        stretch + hinges + ties
    }

    /// The derivative of the energy by the place of every point, newtons:
    /// the force that holds the mesh in the shape `x`.
    pub fn gradient(&self, x: &[DVec3]) -> Vec<DVec3> {
        let mut out = vec![DVec3::ZERO; x.len()];
        for s in &self.springs.stretch {
            let f = Self::columns(s, x);
            let (_, stress) = self.strain(f);
            for (k, &i) in s.corners.iter().enumerate() {
                let rows = Self::strain_rows(s, f, k);
                out[i] += (rows[0] * stress[0] + rows[1] * stress[1] + rows[2] * stress[2]) * s.area;
            }
        }
        for h in &self.springs.hinges {
            let g = dihedral_gradient(h.points.map(|i| x[i]));
            let moment = h.stiffness * turn(h, x);
            for (k, &i) in h.points.iter().enumerate() {
                out[i] += g[k] * moment;
            }
        }
        for (t, rest) in self.ties() {
            let height = tie_height(t, x);
            let force = TIE_STIFFNESS * (height.value - rest);
            for (k, &i) in tie_points(t).iter().enumerate() {
                out[i] += height.gradient(k) * force;
            }
        }
        out
    }

    /// The second derivative of the energy at the shape `x`, N/m: the
    /// tangent stiffness.
    pub fn tangent(&self, x: &[DVec3]) -> BlockMatrix {
        let mut blocks = Blocks::new(&self.pattern);
        let c = &self.springs.membrane;
        for s in &self.springs.stretch {
            let f = Self::columns(s, x);
            let (_, stress) = self.strain(f);
            for i in 0..3 {
                for j in 0..3 {
                    let (ri, rj) = (Self::strain_rows(s, f, i), Self::strain_rows(s, f, j));
                    let (gi, gj) = (s.gradients[i], s.gradients[j]);
                    // The stress times the second derivative of the strain.
                    let geometric =
                        stress[0] * gi.x * gj.x + stress[1] * gi.y * gj.y + stress[2] * (gi.x * gj.y + gi.y * gj.x);
                    let mut block = DMat3::IDENTITY * (geometric * s.area);
                    for a in 0..3 {
                        for b in 0..3 {
                            if c[a][b] != 0.0 {
                                block += outer(ri[a], rj[b]) * (self.stretch_factor * c[a][b] * s.area);
                            }
                        }
                    }
                    blocks.add(s.corners[i], s.corners[j], block);
                }
            }
        }
        for h in &self.springs.hinges {
            let p = h.points.map(|i| x[i]);
            let g = dihedral_gradient(p);
            let moment = h.stiffness * turn(h, x);
            // An unloaded hinge has no term of the angle's second derivative.
            let second = (moment != 0.0).then(|| dihedral_dual(p));
            for a in 0..4 {
                for b in 0..4 {
                    let curved = second.as_ref().map_or(DMat3::ZERO, |angle| angle.hessian(a, b) * moment);
                    blocks.add(h.points[a], h.points[b], outer(g[a], g[b]) * h.stiffness + curved);
                }
            }
        }
        for (t, rest) in self.ties() {
            let points = tie_points(t);
            let height = tie_height(t, x);
            let gap = height.value - rest;
            for a in 0..4 {
                for b in 0..4 {
                    let block = outer(height.gradient(a), height.gradient(b)) + height.hessian(a, b) * gap;
                    blocks.add(points[a], points[b], block * TIE_STIFFNESS);
                }
            }
        }
        blocks.finish()
    }
}

/// How far a hinge is turned from its rest angle at `x`, radians.
fn turn(hinge: &Hinge, x: &[DVec3]) -> f64 {
    wrap(dihedral(hinge.points.map(|i| x[i])) - hinge.rest)
}

/// [`dihedral`] with its derivatives by the four points.
fn dihedral_dual(p: [DVec3; 4]) -> Dual {
    let [a, b, c, d] = [0, 1, 2, 3].map(|k| DualVec::point(p[k], k));
    let e = b - a;
    let first = e.cross(c - a);
    let second = (d - a).cross(e);
    let y = e.dot(second.cross(first)) * e.dot(e).sqrt().recip();
    Dual::atan2(y, first.dot(second))
}

/// The points of a tie: its point, then the corners of the triangle under it.
fn tie_points(tie: &Tie) -> [usize; 4] {
    [tie.point, tie.under[0], tie.under[1], tie.under[2]]
}

/// The height of a tie's point above the plane of the triangle under it at
/// `x`, along the triangle's normal, with its derivatives by the four points
/// of [`tie_points`].
fn tie_height(tie: &Tie, x: &[DVec3]) -> Dual {
    let points = tie_points(tie);
    let [a, u0, u1, u2] = [0, 1, 2, 3].map(|k| DualVec::point(x[points[k]], k));
    let normal = (u1 - u0).cross(u2 - u0);
    let place = u0.times(tie.weights[0]) + u1.times(tie.weights[1]) + u2.times(tie.weights[2]);
    (a - place).dot(normal) * normal.dot(normal).sqrt().recip()
}

/// A matrix of 3×3 blocks with a fixed pattern, filled by adding blocks.
struct Blocks<'a> {
    pattern: &'a [Vec<usize>],
    values: Vec<Vec<DMat3>>,
}

impl<'a> Blocks<'a> {
    fn new(pattern: &'a [Vec<usize>]) -> Blocks<'a> {
        Blocks { pattern, values: pattern.iter().map(|row| vec![DMat3::ZERO; row.len()]).collect() }
    }

    fn add(&mut self, i: usize, j: usize, block: DMat3) {
        let at = self.pattern[i].binary_search(&j).expect("the pattern holds every pair of points of a spring");
        self.values[i][at] += block;
    }

    fn finish(self) -> BlockMatrix {
        let rows = self.pattern.iter().zip(self.values).map(|(columns, values)| columns.iter().copied().zip(values));
        BlockMatrix::from_sorted_rows(rows.map(Iterator::collect).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FlightModel;
    use crate::flex::checks::{preset, wobble};
    use crate::flex::model::MeshModel;
    use crate::flex::{Kind, MESH_EDGE};
    use crate::structure::StiffnessParams;

    fn dart(layers: Layers) -> MeshModel {
        let plane = preset("classic_dart");
        let model = FlightModel::new(&plane).unwrap();
        MeshModel::new(&plane, model.center_of_mass(), &StiffnessParams::default(), layers, MESH_EDGE).unwrap()
    }

    /// In the stiff shape the exact energy is zero and its tangent is the
    /// stiffness matrix that the flight's modes come from. Without the ties
    /// the two agree to rounding. A tie of the exact energy measures along
    /// the normal of the triangle under it and the build's along the normal
    /// of the panel; where a point sits on a joint the two differ a little.
    #[test]
    fn in_the_stiff_shape_the_exact_tangent_is_the_stiffness_of_the_build() {
        let mesh = dart(Layers::Loose);
        let exact = ExactSprings::new(&mesh.springs).unwrap();
        let rest = mesh.rest();
        assert!(exact.energy(&rest).abs() < 1e-18, "the stiff shape stores no energy");
        // The rounding of the strains, 10⁻¹⁶, times `E·t` and a mesh edge
        // leaves forces of 10⁻¹² N; a point of the mesh weighs 10⁻⁴ N.
        let left = exact.gradient(&rest).iter().map(|g| g.length()).fold(0.0, f64::max);
        assert!(left < 1e-9, "the stiff shape holds itself: {left} N");
        let (v, w) = (wobble(rest.len(), 1, 1.0), wobble(rest.len(), 2, 1.0));
        let (built, mine) = (mesh.stiffness.form(&v, &w), exact.tangent(&rest).form(&v, &w));
        assert!((built - mine).abs() < 1e-4 * built.abs(), "{built} against {mine}");
        // The stretch and the hinges alone: a sheet without layers on each other.
        let sheet = crate::flex::checks::flat_sheet(0.0, 0.08, 0.04, 2.6e-4, 0.01);
        assert_eq!(sheet.springs.tie_count(), 0);
        let exact = ExactSprings::new(&sheet.springs).unwrap();
        let (v, w) = (wobble(sheet.rest().len(), 1, 1.0), wobble(sheet.rest().len(), 2, 1.0));
        let (built, mine) =
            (sheet.springs.stiffness(|k| k != Kind::Tie).form(&v, &w), exact.tangent(&sheet.rest()).form(&v, &w));
        assert!((built - mine).abs() < 1e-10 * built.abs(), "{built} against {mine}");
    }

    /// In a bent shape the gradient is the derivative of the energy and the
    /// tangent the derivative of the gradient, by central differences along
    /// two random directions. Every point is moved by up to 2 mm from the
    /// stiff shape, far more than paper stretches under any load of a plane.
    #[test]
    fn the_gradient_and_the_tangent_are_the_derivatives_of_the_exact_energy() {
        let mesh = dart(Layers::Loose);
        let rest = mesh.rest();
        let n = rest.len();
        let (v, w) = (wobble(n, 1, 1.0), wobble(n, 2, 1.0));
        for factor in [1.0, 4.0] {
            let exact = ExactSprings::new(&mesh.springs).unwrap().with_stretch_times(factor);
            let bent: Vec<DVec3> = rest.iter().zip(wobble(n, 3, 2e-3)).map(|(x, d)| *x + d).collect();
            let step = 1e-7;
            let moved = |a: f64| -> Vec<DVec3> { (0..n).map(|i| bent[i] + v[i] * (a * step)).collect() };
            let slope = (exact.energy(&moved(1.0)) - exact.energy(&moved(-1.0))) / (2.0 * step);
            let gradient: f64 = exact.gradient(&bent).iter().zip(&v).map(|(g, v)| g.dot(*v)).sum();
            assert!((gradient - slope).abs() < 1e-6 * gradient.abs(), "{gradient} against {slope}");
            let (up, down) = (exact.gradient(&moved(1.0)), exact.gradient(&moved(-1.0)));
            let curve: f64 =
                up.iter().zip(&down).zip(&w).map(|((p, m), w)| (*p - *m).dot(*w)).sum::<f64>() / (2.0 * step);
            let tangent = exact.tangent(&bent).form(&v, &w);
            assert!((tangent - curve).abs() < 1e-6 * tangent.abs(), "{tangent} against {curve}");
        }
    }

    /// The exact tie is not built for glued layers, and says so.
    #[test]
    fn glued_layers_have_no_exact_energy() {
        let mesh = dart(Layers::Glued);
        assert_eq!(ExactSprings::new(&mesh.springs).err(), Some(GluedLayers));
    }
}
