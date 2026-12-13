//! Green's strain of the mesh's triangles split by its order in the
//! displacement from the stiff shape: what the coupled modes of the
//! experiments E2 and E3 are built from (`paper-lab`, `bending/coupled.rs`).

use paper_geom::DVec3;

use super::{ExactSprings, TIE_STIFFNESS, dihedral, tie_height, tie_points, turn};

/// A strain per triangle: Voigt order, twice the shear.
pub(crate) type Strains = Vec<[f64; 3]>;

impl ExactSprings<'_> {
    /// The part of Green's strain that is linear in the displacement `u`.
    pub fn linear_strains(&self, u: &[DVec3]) -> Strains {
        let strain = |s: &super::Stretch| {
            let g = Self::columns(s, u);
            [s.axes[0].dot(g[0]), s.axes[1].dot(g[1]), s.axes[0].dot(g[1]) + s.axes[1].dot(g[0])]
        };
        self.springs.stretch.iter().map(strain).collect()
    }

    /// The part of Green's strain that is quadratic in the displacement, as
    /// a symmetric form of two displacements: with `u = v`, the quadratic
    /// part of the strain of `u`.
    pub fn quadratic_strains(&self, u: &[DVec3], v: &[DVec3]) -> Strains {
        let strain = |s: &super::Stretch| {
            let (a, b) = (Self::columns(s, u), Self::columns(s, v));
            [a[0].dot(b[0]) / 2.0, a[1].dot(b[1]) / 2.0, (a[0].dot(b[1]) + a[1].dot(b[0])) / 2.0]
        };
        self.springs.stretch.iter().map(strain).collect()
    }

    /// The stress `C ε` of a strain, N/m.
    fn stress(&self, e: &[f64; 3]) -> [f64; 3] {
        let c = &self.springs.membrane;
        [0, 1, 2].map(|a| self.stretch_factor * (c[a][0] * e[0] + c[a][1] * e[1] + c[a][2] * e[2]))
    }

    /// `Σ A aᵀ C b` over the triangles, joules: twice the stretch energy for
    /// `a = b`.
    pub fn membrane_form(&self, a: &Strains, b: &Strains) -> f64 {
        let each = self.springs.stretch.iter().zip(a).zip(b);
        each.map(|((s, a), b)| {
            let stress = self.stress(b);
            s.area * (a[0] * stress[0] + a[1] * stress[1] + a[2] * stress[2])
        })
        .sum()
    }

    /// The force per point with which the stiff shape's membrane answers
    /// the strains `e`: the derivative of `Σ A ε_lin(u)ᵀ C e` by `u`.
    pub fn membrane_force(&self, e: &Strains) -> Vec<DVec3> {
        let mut out = vec![DVec3::ZERO; self.springs.rest.len()];
        for (s, e) in self.springs.stretch.iter().zip(e) {
            let stress = self.stress(e);
            for (k, &i) in s.corners.iter().enumerate() {
                let g = s.gradients[k];
                let pull = s.axes[0] * (stress[0] * g.x) + s.axes[1] * (stress[1] * g.y);
                out[i] += (pull + (s.axes[0] * g.y + s.axes[1] * g.x) * stress[2]) * s.area;
            }
        }
        out
    }

    /// The forces per point that hold, on the mesh with small angles, the
    /// strains, hinge turns and tie gaps that the mesh has at `x` with exact
    /// angles: the pull of every spring at `x`, through its lever in the
    /// stiff shape. For a small displacement it is the stiffness matrix
    /// times the displacement.
    pub fn pull_through_the_stiff_shape(&self, x: &[DVec3]) -> Vec<DVec3> {
        let rest = self.rest();
        let mut out = vec![DVec3::ZERO; x.len()];
        for s in &self.springs.stretch {
            let (_, stress) = self.strain(Self::columns(s, x));
            let lever = Self::columns(s, rest);
            for (k, &i) in s.corners.iter().enumerate() {
                let rows = Self::strain_rows(s, lever, k);
                out[i] += (rows[0] * stress[0] + rows[1] * stress[1] + rows[2] * stress[2]) * s.area;
            }
        }
        for h in &self.springs.hinges {
            let lever = dihedral(h.points.map(|i| rest[i])).gradient;
            let moment = h.stiffness * turn(h, x);
            for (k, &i) in h.points.iter().enumerate() {
                out[i] += lever[k] * moment;
            }
        }
        for (t, at_rest) in self.ties() {
            let force = TIE_STIFFNESS * (tie_height(t, x).value - at_rest);
            let lever = tie_height(t, rest);
            for (k, &i) in tie_points(t).iter().enumerate() {
                out[i] += lever.gradient(k) * force;
            }
        }
        out
    }
}
