//! The balance of a held mesh under a load, with exact angles and lengths
//! (D105): the reference for bending. Test builds only.
//!
//! Newton's method with full steps and a new tangent stiffness at every
//! step. The load is put on in one part first; where a step fails (a
//! tangent without a Cholesky factor, a force that is not finite, or no
//! balance within [`NEWTON_STEPS`]) the part is halved, and after a part
//! that balanced the next one is doubled. A tangent kept from the stiff
//! shape does not converge here, and neither does a line search on the
//! energy (the bending experiments of 2026-12-11).
//!
//! The method has no arc-length control: it follows a load that grows, and
//! cannot follow a mesh that snaps through to another shape.

use paper_geom::DVec3;

use super::exact::ExactSprings;
use crate::flex::sparse::{HeldAxes, Skyline};

/// A shape is in balance when the largest force out of balance on a point
/// lies below this share of the largest load on a point.
const BALANCED: f64 = 1e-6;

/// A Newton step that moves no point further than this, metres, has
/// arrived. The rounding of the stretch forces (`E·t` times 10⁻¹⁷ m) can lie
/// above [`BALANCED`] for a small load; a step this small says the same.
const SETTLED: f64 = 1e-10;

/// The most Newton steps at one load before the part of the load is halved.
/// Newton's method near a balance needs 4 to 8.
const NEWTON_STEPS: usize = 25;

/// A part of the load below this share is not halved again: the mesh has no
/// balance on the way that Newton's method can follow.
const SMALLEST_PART: f64 = 1e-4;

/// A mesh with some of its unknowns held where the stiff shape has them.
pub(crate) struct HeldMesh<'a> {
    springs: &'a ExactSprings<'a>,
    held: Vec<HeldAxes>,
}

/// A shape in which a [`HeldMesh`] balances a load, stably: the tangent
/// stiffness there has a Cholesky factor. Only a `HeldMesh` makes one, so
/// the shape and the load belong together.
#[derive(Debug, Clone)]
pub(crate) struct Balance {
    shape: Vec<DVec3>,
    /// The load it balances, newtons per point.
    load: Vec<DVec3>,
    /// The tangents factored on the way from the balance before, with those
    /// that had no factor: the cost.
    pub factors: usize,
}

impl Balance {
    /// The place of every point, body frame, metres.
    pub fn shape(&self) -> &[DVec3] {
        &self.shape
    }
}

/// Why a load has no [`Balance`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NoBalance {
    /// Newton's method failed with ever smaller parts of the load.
    Stuck {
        /// The share of the way to the load that balanced.
        reached: f64,
        factors: usize,
    },
    /// The forces balance, but the tangent stiffness there has no Cholesky
    /// factor: the mesh would leave the shape at the smallest push.
    Unstable,
}

impl<'a> HeldMesh<'a> {
    /// `held` has one entry per point of the mesh.
    pub fn new(springs: &'a ExactSprings<'a>, held: Vec<HeldAxes>) -> HeldMesh<'a> {
        assert_eq!(held.len(), springs.rest().len(), "one hold per point");
        HeldMesh { springs, held }
    }

    /// The stiff shape, which balances no load.
    pub fn unloaded(&self) -> Balance {
        let rest = self.springs.rest().to_vec();
        Balance { load: vec![DVec3::ZERO; rest.len()], shape: rest, factors: 0 }
    }

    /// The shape in which the mesh balances the dead `load` (newtons per
    /// point, fixed in direction), reached from the balance `from` by
    /// putting on the difference of the two loads in parts.
    pub fn balance(&self, from: &Balance, load: &[DVec3]) -> Result<Balance, NoBalance> {
        assert_eq!(load.len(), from.shape.len(), "one load per point");
        let tolerance = BALANCED * largest(load).max(largest(&from.load)).max(1e-12);
        let mut shape = from.shape.clone();
        let (mut reached, mut part, mut factors) = (0.0_f64, 1.0_f64, 0);
        while reached < 1.0 {
            let next = (reached + part).min(1.0);
            let partial: Vec<DVec3> =
                load.iter().zip(&from.load).map(|(to, from)| *from + (*to - *from) * next).collect();
            match self.newton(&shape, &partial, tolerance) {
                Ok((balanced, made)) => {
                    shape = balanced;
                    reached = next;
                    factors += made;
                    part *= 2.0;
                }
                Err(made) => {
                    factors += made;
                    part /= 2.0;
                    if part < SMALLEST_PART {
                        return Err(NoBalance::Stuck { reached, factors });
                    }
                }
            }
        }
        match Skyline::factor(&self.springs.tangent(&shape), &self.held) {
            Ok(_) => Ok(Balance { shape, load: load.to_vec(), factors: factors + 1 }),
            Err(_) => Err(NoBalance::Unstable),
        }
    }

    /// The forces on the points that the holds must supply to keep the
    /// `balance`, newtons: the springs' forces less the load, zero on every
    /// unknown that is not held.
    pub fn reactions(&self, balance: &Balance) -> Vec<DVec3> {
        let pull = self.springs.gradient(&balance.shape);
        pull.iter()
            .zip(&balance.load)
            .zip(&self.held)
            .map(|((pull, load), held)| {
                DVec3::from_array([0, 1, 2].map(|a| if held.0[a] { pull[a] - load[a] } else { 0.0 }))
            })
            .collect()
    }

    /// The load less the springs' forces at `shape`, on the unknowns that
    /// are not held.
    fn out_of_balance(&self, shape: &[DVec3], load: &[DVec3]) -> Vec<DVec3> {
        let pull = self.springs.gradient(shape);
        pull.iter()
            .zip(load)
            .zip(&self.held)
            .map(|((pull, load), held)| {
                DVec3::from_array([0, 1, 2].map(|a| if held.0[a] { 0.0 } else { load[a] - pull[a] }))
            })
            .collect()
    }

    /// Newton's method at one load from `start`. The balance and the
    /// tangents factored, or the tangents factored alone where it fails.
    fn newton(&self, start: &[DVec3], load: &[DVec3], tolerance: f64) -> Result<(Vec<DVec3>, usize), usize> {
        let mut shape = start.to_vec();
        for factors in 0..NEWTON_STEPS {
            let residual = self.out_of_balance(&shape, load);
            let out = largest(&residual);
            if out <= tolerance {
                return Ok((shape, factors));
            }
            if !out.is_finite() {
                return Err(factors);
            }
            let Ok(factor) = Skyline::factor(&self.springs.tangent(&shape), &self.held) else {
                return Err(factors + 1);
            };
            let step = factor.solve(&residual);
            shape.iter_mut().zip(&step).for_each(|(x, s)| *x += *s);
            if largest(&step) <= SETTLED {
                return Ok((shape, factors + 1));
            }
        }
        Err(NEWTON_STEPS)
    }
}

/// The largest component of any vector of `v`.
fn largest(v: &[DVec3]) -> f64 {
    v.iter().map(|v| v.abs().max_element()).fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flex::Flexibility;
    use crate::flex::checks::{flat_sheet, holding, weight};

    /// Under a load so small that the sheet moves by far less than its
    /// thickness, the exact balance is the answer of the stiffness matrix
    /// of the build: geometry starts to count when the deflection reaches
    /// the thickness (von Kármán's plate theory; Landau and Lifshitz,
    /// "Theory of Elasticity", §14). Here a strip of 80 mm by 40 mm, held at
    /// one end, under a thousandth of its weight: 0.015 mm of sag against
    /// 0.1 mm of paper.
    #[test]
    fn a_small_load_bends_the_mesh_as_its_stiffness_matrix_says() {
        let mesh = flat_sheet(0.01, 0.08, 0.04, 2.6e-4, 0.005);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let load: Vec<DVec3> = weight(&mesh).iter().map(|f| *f * 1e-3).collect();
        let linear = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap().deflection(&load);
        let springs = ExactSprings::new(&mesh.springs).unwrap();
        let held_mesh = HeldMesh::new(&springs, held);
        let balance = held_mesh.balance(&held_mesh.unloaded(), &load).expect("a balance");
        let rest = mesh.rest();
        let sag = linear.iter().map(|u| u.length()).fold(0.0, f64::max);
        assert!(sag > 1e-5 && sag < 2e-5, "{sag} m");
        for ((x, r), u) in balance.shape().iter().zip(&rest).zip(&linear) {
            assert!((*x - *r - *u).length() < 1e-3 * sag, "{} against {u}", *x - *r);
        }
    }

    /// The holds carry the load (Newton's third law on the whole mesh): at a
    /// balance with a large bend, the forces of the holds sum to the load,
    /// and their moment about any point is the moment of the load on the
    /// bent shape. Half an A4 sheet hanging from a table's edge, which
    /// drops by two thirds of its length.
    #[test]
    fn the_holds_of_a_balance_carry_the_load_and_its_moment() {
        let mesh = flat_sheet(0.03, 0.1485, 0.048, 1.9e-4, 0.012);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let load = weight(&mesh);
        let springs = ExactSprings::new(&mesh.springs).unwrap();
        let held_mesh = HeldMesh::new(&springs, held);
        let balance = held_mesh.balance(&held_mesh.unloaded(), &load).expect("a balance");
        let drop = balance.shape().iter().map(|x| -x.y).fold(0.0, f64::max);
        assert!(drop > 0.09, "the sheet hangs {drop} m");
        let reactions = held_mesh.reactions(&balance);
        let (force, moment) = balance
            .shape()
            .iter()
            .zip(reactions.iter().zip(&load))
            .fold((DVec3::ZERO, DVec3::ZERO), |(force, moment), (x, (reaction, load))| {
                (force + *reaction + *load, moment + x.cross(*reaction + *load))
            });
        let weight: f64 = load.iter().map(|f| f.length()).sum();
        assert!(force.length() < 1e-5 * weight, "{force} N left of {weight} N");
        assert!(moment.length() < 1e-5 * weight * 0.1485, "{moment} N·m left");
    }

    /// A load that the mesh cannot balance is reported, not returned as a
    /// shape: a sheet held at one corner point only can turn about it.
    #[test]
    fn a_mesh_that_can_move_freely_has_no_balance() {
        let mesh = flat_sheet(0.0, 0.06, 0.04, 2.6e-4, 0.012);
        let corner =
            (0..mesh.rest().len()).min_by(|&a, &b| mesh.rest()[a].length().total_cmp(&mesh.rest()[b].length()));
        let held: Vec<HeldAxes> = (0..mesh.rest().len())
            .map(|i| if Some(i) == corner { HeldAxes::ALL } else { HeldAxes::default() })
            .collect();
        let springs = ExactSprings::new(&mesh.springs).unwrap();
        let held_mesh = HeldMesh::new(&springs, held);
        let outcome = held_mesh.balance(&held_mesh.unloaded(), &weight(&mesh));
        assert!(matches!(outcome, Err(NoBalance::Stuck { reached, .. }) if reached == 0.0), "{outcome:?}");
    }
}
