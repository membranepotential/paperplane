//! The small dense linear algebra of the crate: products of 3-vectors as
//! matrices, the 6×6 matrices that act on a motion `(v, ω)`, the
//! eigenproblem of a small symmetric matrix, and a square matrix factored
//! once for many right-hand sides.

use paper_geom::{DMat3, DVec3};

/// The matrix `u vᵀ`.
pub(crate) fn outer(u: DVec3, v: DVec3) -> DMat3 {
    DMat3::from_cols(u * v.x, u * v.y, u * v.z)
}

/// The matrix of `v ×`.
pub(crate) fn skew(v: DVec3) -> DMat3 {
    DMat3::from_cols(v.cross(DVec3::X), v.cross(DVec3::Y), v.cross(DVec3::Z))
}

pub(crate) fn trace(m: DMat3) -> f64 {
    m.x_axis.x + m.y_axis.y + m.z_axis.z
}

/// A matrix that acts on the six numbers of a motion: the velocity of the
/// centre of mass and the angular velocity, both in the body frame.
pub(crate) type Mat6 = [[f64; 6]; 6];

/// `matrix · motion`.
pub(crate) fn apply(matrix: &Mat6, motion: &[f64; 6]) -> [f64; 6] {
    matrix.map(|row| row.iter().zip(motion).map(|(a, b)| a * b).sum())
}

/// The inverse of a symmetric, positive definite matrix, by Gauss–Jordan
/// elimination. The mass matrix of a body is such a matrix.
pub(crate) fn inverse(matrix: &Mat6) -> Mat6 {
    let mut left = *matrix;
    let mut right = [[0.0; 6]; 6];
    (0..6).for_each(|i| right[i][i] = 1.0);
    for col in 0..6 {
        let pivot = (col..6).max_by(|&i, &j| left[i][col].abs().total_cmp(&left[j][col].abs())).unwrap_or(col);
        left.swap(col, pivot);
        right.swap(col, pivot);
        let scale = 1.0 / left[col][col];
        left[col].iter_mut().for_each(|x| *x *= scale);
        right[col].iter_mut().for_each(|x| *x *= scale);
        for row in (0..6).filter(|&row| row != col) {
            let factor = left[row][col];
            for k in 0..6 {
                left[row][k] -= factor * left[col][k];
                right[row][k] -= factor * right[col][k];
            }
        }
    }
    right
}

/// Jacobi rotations stop when the entries off the diagonal are below this
/// share of the matrix.
const JACOBI_DONE: f64 = 1e-15;

/// Eigenvalues, ascending, and eigenvectors of the symmetric `n × n` matrix
/// `a` (row-major), by cyclic Jacobi rotations. Vector `k` is column `k` of
/// the second result, row-major.
pub(crate) fn symmetric_eigen(a: &[f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut a = a.to_vec();
    let mut v = vec![0.0; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    let size: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    for _ in 0..100 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i * n + j].powi(2))
            .sum::<f64>()
            .sqrt();
        if off <= JACOBI_DONE * size {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = a[p * n + q];
                if apq == 0.0 {
                    continue;
                }
                let theta = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k * n + p], a[k * n + q]);
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p * n + k], a[q * n + k]);
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k * n + p], v[k * n + q]);
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| a[i * n + i].total_cmp(&a[j * n + j]));
    let values = order.iter().map(|&i| a[i * n + i]).collect();
    let vectors = (0..n * n).map(|k| v[(k / n) * n + order[k % n]]).collect();
    (values, vectors)
}

/// A pivot smaller than this fraction of the largest matrix entry is raised to
/// it, so that the solution stays finite for any geometry.
const SINGULAR: f64 = 1e-10;

/// A square matrix factored by Gaussian elimination with row pivoting,
/// `P A = L U`, so that each further right-hand side costs `n²` (D48).
#[derive(Debug, Clone)]
pub(crate) struct Factors {
    n: usize,
    /// Row by row: `U` on and above the diagonal, the multipliers of `L`
    /// below it. The rows are in their order after all swaps.
    lu: Vec<f64>,
    /// The row that elimination step `k` swapped with row `k`.
    swaps: Vec<usize>,
}

impl Factors {
    /// `matrix` holds `n × n` numbers row by row.
    pub(crate) fn new(mut matrix: Vec<f64>, n: usize) -> Factors {
        debug_assert_eq!(matrix.len(), n * n);
        let floor = SINGULAR * matrix.iter().fold(0.0, |largest: f64, x| largest.max(x.abs()));
        let mut swaps = Vec::with_capacity(n);
        for col in 0..n {
            let pivot_row = (col..n)
                .max_by(|&i, &j| matrix[i * n + col].abs().total_cmp(&matrix[j * n + col].abs()))
                .unwrap_or(col);
            swaps.push(pivot_row);
            if pivot_row != col {
                for k in 0..n {
                    matrix.swap(col * n + k, pivot_row * n + k);
                }
            }
            if matrix[col * n + col].abs() < floor {
                matrix[col * n + col] = floor;
            }
            let (upper, lower) = matrix.split_at_mut((col + 1) * n);
            let pivot = &upper[col * n..];
            for row in lower.chunks_exact_mut(n) {
                let factor = row[col] / pivot[col];
                row[col] = factor;
                if factor != 0.0 {
                    row[col + 1..].iter_mut().zip(&pivot[col + 1..]).for_each(|(x, p)| *x -= factor * p);
                }
            }
        }
        Factors { n, lu: matrix, swaps }
    }

    /// Solves `A x = rhs` in place for the `C` columns of `rhs` at once.
    /// Every entry sees the same operations in the same order as in an
    /// elimination that carries the right-hand side along, so the strengths
    /// of the stiff lattice are what they were before the factors were
    /// kept, bit for bit.
    pub(crate) fn solve<const C: usize>(&self, rhs: &mut [[f64; C]]) {
        let n = self.n;
        debug_assert_eq!(rhs.len(), n);
        for (col, &swap) in self.swaps.iter().enumerate() {
            rhs.swap(col, swap);
        }
        for col in 0..n {
            let (upper, lower) = rhs.split_at_mut(col + 1);
            let solved = &upper[col];
            for (k, row) in lower.iter_mut().enumerate() {
                let factor = self.lu[(col + 1 + k) * n + col];
                if factor != 0.0 {
                    row.iter_mut().zip(solved).for_each(|(x, p)| *x -= factor * p);
                }
            }
        }
        for col in (0..n).rev() {
            let (upper, lower) = rhs.split_at_mut(col + 1);
            let row = &mut upper[col];
            for (k, solved) in lower.iter().enumerate() {
                let factor = self.lu[col * n + col + 1 + k];
                row.iter_mut().zip(solved).for_each(|(x, s)| *x -= factor * s);
            }
            let pivot = self.lu[col * n + col];
            row.iter_mut().for_each(|x| *x /= pivot);
        }
    }
}

/// The one check of a derivative worked out by hand against the function
/// it belongs to (request 189): `along(s)` is the function on a line through
/// the point, `s` the distance along it, and `slope` the hand-derived
/// derivative at `s = 0` in the line's direction. Panics, naming `what`, if
/// the central difference `(along(step) − along(−step)) / 2 step` differs
/// from `slope` by `allowed` or more; returns the central difference.
#[cfg(test)]
pub(crate) fn assert_slope(what: &str, along: impl Fn(f64) -> f64, step: f64, slope: f64, allowed: f64) -> f64 {
    let difference = (along(step) - along(-step)) / (2.0 * step);
    assert!((slope - difference).abs() < allowed, "{what}: {slope} by hand, {difference} by central differences");
    difference
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jacobi_finds_the_eigenpairs_of_a_small_matrix() {
        let a = [4.0, 1.0, 0.5, 1.0, 3.0, 0.2, 0.5, 0.2, 1.0];
        let (values, vectors) = symmetric_eigen(&a, 3);
        assert!(values.windows(2).all(|w| w[0] <= w[1]));
        for k in 0..3 {
            for i in 0..3 {
                let av: f64 = (0..3).map(|j| a[i * 3 + j] * vectors[j * 3 + k]).sum();
                assert!((av - values[k] * vectors[i * 3 + k]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn the_solver_survives_a_singular_matrix() {
        let mut solved = vec![[1.0; 6], [2.0; 6]];
        Factors::new(vec![1.0, 2.0, 2.0, 4.0], 2).solve(&mut solved);
        assert!(solved.iter().flatten().all(|x| x.is_finite()));
        let mut solved = vec![[3.0; 6], [5.0; 6]];
        Factors::new(vec![2.0, 1.0, 1.0, 3.0], 2).solve(&mut solved);
        assert!((solved[0][0] - 0.8).abs() < 1e-12 && (solved[1][5] - 1.4).abs() < 1e-12);
    }
}
