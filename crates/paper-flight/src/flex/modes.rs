//! The modes of the mesh (D46): `K φ = ω² M φ` with `Σ m φ = 0` and
//! `Σ m X × φ = 0`, the lowest few, by subspace iteration.
//!
//! The mesh of a free plane has six motions that cost no energy, the rigid
//! ones, so `K` has no inverse. [`Flexibility::free`] holds six unknowns at
//! three points, which is just enough to stop the rigid motions and adds no
//! force to a load that does not accelerate the plane (a statically
//! determinate support). A load is first relieved of the part that only
//! accelerates the plane as a whole, as the stiffness check relieves it
//! (`Relief` in `structure/response.rs`); the answer is then freed of its
//! rigid part. That is the flexibility of the free mesh in mean axes, and
//! its eigenvalues are exactly `1/ω²` of the modes.
//!
//! Subspace iteration (Bathe): multiply a block of vectors by the
//! flexibility, then find the best combinations of them (Rayleigh–Ritz),
//! until the lowest frequencies stop changing.

use paper_geom::DVec3;

use super::sparse::{BlockMatrix, HeldAxes, NotPositive, Skyline};
use crate::linalg::symmetric_eigen;

/// The iteration stops when no wanted `ω²` changes by more than this share
/// between two rounds. The presets get there in about 8 rounds; past it the
/// slowest wanted mode creeps on for hundreds of rounds by less than this
/// share per round.
const CONVERGED: f64 = 1e-6;

/// The iteration gives up after this many rounds and keeps what it has.
const MOST_ROUNDS: usize = 60;

/// A vector that loses all but this share of its length to the others in
/// the orthogonalisation is replaced by a new one.
const DEPENDENT: f64 = 1e-8;

/// One mode of the mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Mode {
    /// `ω²`, rad²/s².
    pub stiffness: f64,
    /// The displacement of every point per metre of the mode's size, body
    /// frame. The point that moves most moves by 1 (D46).
    pub pattern: Vec<DVec3>,
    /// `Σ m |φ|²`, kg.
    pub mass: f64,
}

impl Mode {
    /// Hz.
    pub fn frequency(&self) -> f64 {
        self.stiffness.max(0.0).sqrt() / std::f64::consts::TAU
    }
}

/// The flexibility of the mesh: the displacement under a load.
#[derive(Debug, Clone)]
pub struct Flexibility {
    factor: Skyline,
    mass: Vec<f64>,
    /// For a free mesh: the six rigid motions, orthonormal in the mass.
    rigid: Option<[Vec<DVec3>; 6]>,
}

impl Flexibility {
    /// The flexibility of the free mesh in mean axes. `rest` are the places
    /// of the points, `mass` their masses.
    pub fn free(stiffness: &BlockMatrix, mass: &[f64], rest: &[DVec3]) -> Result<Flexibility, NotPositive> {
        let total: f64 = mass.iter().sum();
        let centre = rest.iter().zip(mass).map(|(x, m)| *x * *m).sum::<DVec3>() / total;
        let mut rigid: [Vec<DVec3>; 6] = [
            vec![DVec3::X; rest.len()],
            vec![DVec3::Y; rest.len()],
            vec![DVec3::Z; rest.len()],
            rest.iter().map(|x| DVec3::X.cross(*x - centre)).collect(),
            rest.iter().map(|x| DVec3::Y.cross(*x - centre)).collect(),
            rest.iter().map(|x| DVec3::Z.cross(*x - centre)).collect(),
        ];
        for k in 0..6 {
            let (done, rest_of) = rigid.split_at_mut(k);
            let v = &mut rest_of[0];
            for _ in 0..2 {
                for r in done.iter() {
                    let along = mass_dot(mass, r, v);
                    v.iter_mut().zip(r).for_each(|(a, b)| *a -= *b * along);
                }
            }
            let norm = mass_dot(mass, v, v).sqrt();
            v.iter_mut().for_each(|a| *a /= norm);
        }
        let held = supports(rest, centre);
        let factor = Skyline::factor(stiffness, &held)?;
        Ok(Flexibility { factor, mass: mass.to_vec(), rigid: Some(rigid) })
    }

    /// The flexibility of the mesh with the unknowns in `held` held at zero.
    #[cfg(any(test, feature = "lab"))]
    pub fn held(stiffness: &BlockMatrix, mass: &[f64], held: &[HeldAxes]) -> Result<Flexibility, NotPositive> {
        Ok(Flexibility { factor: Skyline::factor(stiffness, held)?, mass: mass.to_vec(), rigid: None })
    }

    /// The displacement under `load`, newtons per point, body frame. A free
    /// mesh answers only the part of the load that does not accelerate it as
    /// a whole, and its answer has no rigid part (mean axes).
    #[cfg(any(test, feature = "lab"))]
    pub fn deflection(&self, load: &[DVec3]) -> Vec<DVec3> {
        self.deflections(std::slice::from_ref(&load.to_vec())).swap_remove(0)
    }

    /// The displacement under each of `loads`, as `deflection` gives it,, with one pass
    /// over the factor for all of them.
    pub fn deflections(&self, loads: &[Vec<DVec3>]) -> Vec<Vec<DVec3>> {
        let relieved: Vec<Vec<DVec3>> = loads.iter().map(|load| self.relieved(load)).collect();
        let mut answers = self.factor.solve_each(&relieved);
        answers.iter_mut().for_each(|answer| self.remove_rigid(answer));
        answers
    }

    /// `load` less the part that only accelerates a free mesh as a whole.
    pub fn relieved(&self, load: &[DVec3]) -> Vec<DVec3> {
        let mut relieved = load.to_vec();
        if let Some(rigid) = &self.rigid {
            for r in rigid {
                // The share of the load that accelerates along `r`, and the
                // inertial load of that acceleration, `−M r a`.
                let acceleration: f64 = r.iter().zip(load).map(|(a, b)| a.dot(*b)).sum();
                relieved.iter_mut().zip(r).zip(&self.mass).for_each(|((f, r), m)| *f -= *r * (m * acceleration));
            }
        }
        relieved
    }

    /// Takes the rigid part out of a displacement, for a free mesh.
    pub fn remove_rigid(&self, displacement: &mut [DVec3]) {
        if let Some(rigid) = &self.rigid {
            for r in rigid {
                let along = mass_dot(&self.mass, r, displacement);
                displacement.iter_mut().zip(r).for_each(|(a, b)| *a -= *b * along);
            }
        }
    }

    pub fn mass(&self) -> &[f64] {
        &self.mass
    }
}

/// `Σ m a·b`.
pub fn mass_dot(mass: &[f64], a: &[DVec3], b: &[DVec3]) -> f64 {
    mass.iter().zip(a).zip(b).map(|((m, a), b)| m * a.dot(*b)).sum()
}

/// Six unknowns at three points that stop the rigid motions and nothing
/// else: every unknown of the point nearest the centre of mass, two of the
/// point furthest from it (across the line between them), one of the point
/// furthest from that line (around it).
pub fn supports(rest: &[DVec3], centre: DVec3) -> Vec<HeldAxes> {
    let nearest = |key: &dyn Fn(DVec3) -> f64| {
        (0..rest.len()).max_by(|&i, &j| key(rest[i]).total_cmp(&key(rest[j]))).unwrap_or(0)
    };
    let a = nearest(&|x| -x.distance(centre));
    let b = nearest(&|x| x.distance(rest[a]));
    let line = (rest[b] - rest[a]).normalize_or_zero();
    let off_line = |x: DVec3| {
        let d = x - rest[a];
        (d - line * d.dot(line)).length()
    };
    let c = nearest(&off_line);
    let largest = |v: DVec3| (0..3).max_by(|&i, &j| v[i].abs().total_cmp(&v[j].abs())).unwrap_or(0);
    let mut held = vec![HeldAxes::default(); rest.len()];
    held[a] = HeldAxes::ALL;
    let along = largest(line);
    for axis in (0..3).filter(|&axis| axis != along) {
        held[b].0[axis] = true;
    }
    held[c].0[largest(line.cross(rest[c] - rest[a]))] = true;
    held
}

/// The `count` lowest modes of the mesh by subspace iteration with
/// `flexibility`, the flexibility of the same `stiffness`. Fewer if the mesh
/// has fewer unknowns.
pub fn lowest_modes(flexibility: &Flexibility, stiffness: &BlockMatrix, count: usize) -> Vec<Mode> {
    let mass = flexibility.mass();
    let points = mass.len();
    // Bathe's rule for the size of the block.
    let width = (2 * count).min(count + 8).min(3 * points);
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut random_vector = |flexibility: &Flexibility| {
        let mut v: Vec<DVec3> = (0..points)
            .map(|_| {
                DVec3::from_array([(); 3].map(|_| {
                    // A linear congruential generator: the same start every time.
                    seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5
                }))
            })
            .collect();
        flexibility.remove_rigid(&mut v);
        v
    };
    let mut block: Vec<Vec<DVec3>> = (0..width).map(|_| random_vector(flexibility)).collect();
    let mut values = vec![f64::INFINITY; width];
    for _ in 0..MOST_ROUNDS {
        let loads: Vec<Vec<DVec3>> = block.iter().map(|v| v.iter().zip(mass).map(|(x, m)| *x * *m).collect()).collect();
        let mut next = flexibility.deflections(&loads);
        orthonormalise(&mut next, mass, &mut random_vector, flexibility);
        let products: Vec<Vec<DVec3>> = next.iter().map(|v| stiffness.times(v)).collect();
        let reduced: Vec<f64> = (0..width * width)
            .map(|k| {
                let (i, j) = (k / width, k % width);
                next[i].iter().zip(&products[j]).map(|(a, b)| a.dot(*b)).sum()
            })
            .collect();
        let (new_values, vectors) = symmetric_eigen(&reduced, width);
        block = (0..width)
            .map(|column| {
                (0..points).map(|p| (0..width).map(|i| next[i][p] * vectors[i * width + column]).sum()).collect()
            })
            .collect();
        let settled =
            new_values.iter().zip(&values).take(count).all(|(new, old)| (new - old).abs() <= CONVERGED * new.abs());
        values = new_values;
        if settled {
            break;
        }
    }
    block.into_iter().zip(values).take(count).map(|(pattern, value)| mode(pattern, value, mass)).collect()
}

/// A mode scaled so that the point that moves most moves by 1, along the
/// positive direction of its largest component.
fn mode(pattern: Vec<DVec3>, stiffness: f64, mass: &[f64]) -> Mode {
    let largest = pattern.iter().copied().max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(DVec3::X);
    let axis = (0..3).max_by(|&i, &j| largest[i].abs().total_cmp(&largest[j].abs())).unwrap_or(0);
    let scale = largest[axis].signum() / largest.length();
    let pattern: Vec<DVec3> = pattern.into_iter().map(|v| v * scale).collect();
    let modal_mass = mass_dot(mass, &pattern, &pattern);
    Mode { stiffness, pattern, mass: modal_mass }
}

/// Gram–Schmidt in the mass, twice. A vector that has nothing left of its
/// own is replaced by a new one.
fn orthonormalise(
    block: &mut [Vec<DVec3>],
    mass: &[f64],
    fresh: &mut impl FnMut(&Flexibility) -> Vec<DVec3>,
    flexibility: &Flexibility,
) {
    for k in 0..block.len() {
        loop {
            let before = mass_dot(mass, &block[k], &block[k]).sqrt();
            for _ in 0..2 {
                let (done, rest) = block.split_at_mut(k);
                let v = &mut rest[0];
                for u in done.iter() {
                    let along = mass_dot(mass, u, v);
                    v.iter_mut().zip(u).for_each(|(a, b)| *a -= *b * along);
                }
            }
            let norm = mass_dot(mass, &block[k], &block[k]).sqrt();
            if norm > DEPENDENT * before && norm > 0.0 {
                block[k].iter_mut().for_each(|a| *a /= norm);
                break;
            }
            block[k] = fresh(flexibility);
        }
    }
}
