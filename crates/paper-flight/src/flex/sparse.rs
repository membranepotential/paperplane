//! The sparse linear algebra of the mesh: a symmetric matrix of 3×3 blocks,
//! one block row per point, and its Cholesky factor in skyline storage after
//! a reverse Cuthill–McKee ordering of the points.
//!
//! A skyline (or envelope) factor keeps, for each row, the entries from the
//! first nonzero column to the diagonal. Cholesky creates no entries left of
//! that column, so the factor fits the storage. The ordering keeps the rows
//! short: points that share a spring get numbers close to each other.

use std::collections::{BTreeMap, VecDeque};

use paper_geom::{DMat3, DVec3};

/// A symmetric matrix of 3×3 blocks: row `i` holds the blocks `(i, j)` for
/// every point `j` that shares a spring with point `i`, sorted by `j`. Both
/// halves are stored.
#[derive(Debug, Clone)]
pub struct BlockMatrix {
    rows: Vec<Vec<(usize, DMat3)>>,
}

impl BlockMatrix {
    /// The sum of `blocks`, each `(i, j, block)` added at row `i` and column
    /// `j`. The caller adds both `(i, j)` and `(j, i)`.
    pub fn from_blocks(points: usize, blocks: impl IntoIterator<Item = (usize, usize, DMat3)>) -> BlockMatrix {
        let mut sums: BTreeMap<(usize, usize), DMat3> = BTreeMap::new();
        for (i, j, block) in blocks {
            *sums.entry((i, j)).or_insert(DMat3::ZERO) += block;
        }
        let mut rows = vec![Vec::new(); points];
        for ((i, j), block) in sums {
            rows[i].push((j, block));
        }
        for row in &mut rows {
            row.sort_by_key(|&(j, _)| j);
        }
        BlockMatrix { rows }
    }

    /// The matrix with these rows: per point the blocks `(column, block)`,
    /// sorted by column. The exact tangent of D105 is filled into a fixed
    /// pattern and handed over whole.
    #[cfg(any(test, feature = "lab"))]
    pub fn from_sorted_rows(rows: Vec<Vec<(usize, DMat3)>>) -> BlockMatrix {
        debug_assert!(rows.iter().all(|row| row.windows(2).all(|pair| pair[0].0 < pair[1].0)));
        BlockMatrix { rows }
    }

    pub fn points(&self) -> usize {
        self.rows.len()
    }

    pub fn row(&self, point: usize) -> &[(usize, DMat3)] {
        &self.rows[point]
    }

    /// `K x`.
    pub fn times(&self, x: &[DVec3]) -> Vec<DVec3> {
        self.rows.iter().map(|row| row.iter().map(|&(j, block)| block * x[j]).sum()).collect()
    }

    /// `xᵀ K y`.
    #[cfg(any(test, feature = "lab"))]
    pub fn form(&self, x: &[DVec3], y: &[DVec3]) -> f64 {
        x.iter().zip(self.times(y)).map(|(a, b)| a.dot(b)).sum()
    }
}

/// Which of the three unknowns of a point, its motion along `x`, `y` and
/// `z`, are held at zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HeldAxes(pub [bool; 3]);

impl HeldAxes {
    pub const ALL: HeldAxes = HeldAxes([true; 3]);
}

/// Why a matrix has no Cholesky factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotPositive {
    /// The point whose unknown had no positive pivot.
    pub point: usize,
}

/// A pivot below this share of its diagonal entry counts as zero: the
/// matrix is singular in double precision. The softest real motion of a
/// mesh, a mode of a few hertz on points of a few milligrams against the
/// stretching of paper, has a share of about 1e-7.
const PIVOT_FLOOR: f64 = 1e-12;

/// The Cholesky factor `L` of the matrix restricted to the unknowns that are
/// not held, with `K = L Lᵀ` in the order of [`reverse_cuthill_mckee`].
#[derive(Debug, Clone)]
pub(crate) struct Skyline {
    /// For every unknown of every point: its row in the factor, or `None` if
    /// it is held.
    row_of: Vec<[Option<usize>; 3]>,
    /// Per row: its first stored column.
    first: Vec<usize>,
    /// Per row: where its entries start in `values`; one more entry at the end.
    start: Vec<usize>,
    values: Vec<f64>,
}

impl Skyline {
    /// Factors `matrix` with the unknowns in `held` removed. `held` has one
    /// entry per point.
    pub fn factor(matrix: &BlockMatrix, held: &[HeldAxes]) -> Result<Skyline, NotPositive> {
        let order = reverse_cuthill_mckee(matrix);
        let mut row_of = vec![[None; 3]; matrix.points()];
        let mut rows = 0;
        for &point in &order {
            for (slot, held) in row_of[point].iter_mut().zip(held[point].0) {
                if !held {
                    *slot = Some(rows);
                    rows += 1;
                }
            }
        }
        // The first row of each point; a held point has none.
        let lowest: Vec<Option<usize>> = row_of.iter().map(|rows| rows.iter().flatten().copied().min()).collect();
        let mut first = vec![0; rows];
        for (point, rows_here) in row_of.iter().enumerate() {
            // A point with an unknown that is not held couples at least to itself.
            let Some(reach) = matrix.row(point).iter().filter_map(|&(j, _)| lowest[j]).min() else { continue };
            for &row in rows_here.iter().flatten() {
                first[row] = reach.min(row);
            }
        }
        let mut start = Vec::with_capacity(rows + 1);
        start.push(0);
        for row in 0..rows {
            start.push(start[row] + row - first[row] + 1);
        }
        let mut values = vec![0.0; start[rows]];
        for (point, rows_here) in row_of.iter().enumerate() {
            for &(j, block) in matrix.row(point) {
                for (a, row) in rows_here.iter().enumerate() {
                    for (b, column) in row_of[j].iter().enumerate() {
                        if let (Some(row), Some(column)) = (*row, *column)
                            && column <= row
                        {
                            // `col(b).a` is the entry at row `a`, column `b`.
                            values[start[row] + column - first[row]] = block.col(b)[a];
                        }
                    }
                }
            }
        }
        let point_of_row = {
            let mut point_of_row = vec![0; rows];
            for (point, rows_here) in row_of.iter().enumerate() {
                for &row in rows_here.iter().flatten() {
                    point_of_row[row] = point;
                }
            }
            point_of_row
        };
        // Row-oriented Cholesky: each entry is a dot product of two stored
        // stretches of rows.
        for row in 0..rows {
            let row_start = start[row];
            for column in first[row]..=row {
                let column_start = start[column];
                let from = first[row].max(first[column]);
                let mut sum = values[row_start + column - first[row]];
                for k in from..column {
                    sum -= values[row_start + k - first[row]] * values[column_start + k - first[column]];
                }
                if column < row {
                    values[row_start + column - first[row]] = sum / values[column_start + column - first[column]];
                } else {
                    let diagonal = values[row_start + row - first[row]];
                    if !(sum > PIVOT_FLOOR * diagonal.abs() && sum.is_finite()) {
                        return Err(NotPositive { point: point_of_row[row] });
                    }
                    values[row_start + row - first[row]] = sum.sqrt();
                }
            }
        }
        Ok(Skyline { row_of, first, start, values })
    }

    /// The stored entries of `row` left of the diagonal, from its first
    /// column on, and the diagonal entry.
    fn stored(&self, row: usize) -> (&[f64], f64) {
        let (before, diagonal) = self.values[self.start[row]..self.start[row + 1]].split_at(row - self.first[row]);
        (before, diagonal[0])
    }

    /// The solution of `K x = b` on the unknowns that are not held; held
    /// unknowns of `x` are zero, and their entries of `b` are ignored.
    #[cfg(any(test, feature = "lab"))]
    pub fn solve(&self, b: &[DVec3]) -> Vec<DVec3> {
        self.solve_each(std::slice::from_ref(&b.to_vec())).swap_remove(0)
    }

    /// The solution of `K x = b` for each `b` of `loads` at once. One pass over the
    /// factor serves them all; each sees the operations of a solve of its
    /// own, in the same order.
    pub fn solve_each(&self, loads: &[Vec<DVec3>]) -> Vec<Vec<DVec3>> {
        let (rows, count) = (self.first.len(), loads.len());
        // Row `r` of the unknowns of every load side by side.
        let mut y = vec![0.0; rows * count];
        for (point, rows_here) in self.row_of.iter().enumerate() {
            for (axis, row) in rows_here.iter().enumerate() {
                if let Some(row) = *row {
                    for (j, load) in loads.iter().enumerate() {
                        y[row * count + j] = load[point][axis];
                    }
                }
            }
        }
        // L y = b. Each sum starts as `Iterator::sum` does, at -0.
        let mut sums = vec![-0.0; count];
        for row in 0..rows {
            let (before, diagonal) = self.stored(row);
            sums.fill(-0.0);
            for (k, l) in (self.first[row]..row).zip(before) {
                for (sum, y) in sums.iter_mut().zip(&y[k * count..(k + 1) * count]) {
                    *sum += l * y;
                }
            }
            for (y, sum) in y[row * count..(row + 1) * count].iter_mut().zip(&sums) {
                *y = (*y - sum) / diagonal;
            }
        }
        // Lᵀ x = y, by columns of Lᵀ, which are the stored rows of L.
        for row in (0..rows).rev() {
            let (before, diagonal) = self.stored(row);
            let (lower, solved) = y.split_at_mut(row * count);
            let values = &mut solved[..count];
            values.iter_mut().for_each(|value| *value /= diagonal);
            for (k, l) in (self.first[row]..row).zip(before) {
                for (y, value) in lower[k * count..(k + 1) * count].iter_mut().zip(values.iter()) {
                    *y -= l * value;
                }
            }
        }
        (0..count)
            .map(|j| {
                self.row_of
                    .iter()
                    .map(|rows_here| {
                        let mut x = DVec3::ZERO;
                        for (axis, row) in rows_here.iter().enumerate() {
                            if let Some(row) = *row {
                                x[axis] = y[row * count + j];
                            }
                        }
                        x
                    })
                    .collect()
            })
            .collect()
    }
}

/// The points in reverse Cuthill–McKee order: a breadth-first numbering from
/// a point at the edge of the mesh, neighbours by rising degree, reversed.
/// Points that share a block get numbers close to each other.
fn reverse_cuthill_mckee(matrix: &BlockMatrix) -> Vec<usize> {
    let points = matrix.points();
    let degree = |p: usize| matrix.row(p).len();
    let mut seen = vec![false; points];
    let mut order = Vec::with_capacity(points);
    // Breadth-first levels from `start`, ignoring `seen`; the last level's
    // point of least degree lies far from `start`.
    let farthest = |start: usize| {
        let mut depth = vec![usize::MAX; points];
        depth[start] = 0;
        let mut queue = VecDeque::from([start]);
        let mut last = start;
        while let Some(p) = queue.pop_front() {
            if depth[p] > depth[last] || (depth[p] == depth[last] && degree(p) < degree(last)) {
                last = p;
            }
            for &(q, _) in matrix.row(p) {
                if depth[q] == usize::MAX {
                    depth[q] = depth[p] + 1;
                    queue.push_back(q);
                }
            }
        }
        last
    };
    while let Some(first) = (0..points).filter(|&p| !seen[p]).min_by_key(|&p| degree(p)) {
        let start = farthest(farthest(first));
        seen[start] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(p) = queue.pop_front() {
            order.push(p);
            let mut next: Vec<usize> = matrix.row(p).iter().map(|&(q, _)| q).filter(|&q| !seen[q]).collect();
            next.sort_by_key(|&q| (degree(q), q));
            for q in next {
                seen[q] = true;
                queue.push_back(q);
            }
        }
    }
    order.reverse();
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chain of springs between points along `x`, each point also tied to
    /// the ground, as a block matrix.
    fn chain(points: usize) -> BlockMatrix {
        let spring = DMat3::from_diagonal(DVec3::new(2.0, 1.0, 3.0));
        let mut blocks = Vec::new();
        for i in 0..points {
            blocks.push((i, i, DMat3::IDENTITY * 0.5));
            if i + 1 < points {
                blocks.extend([(i, i, spring), (i + 1, i + 1, spring), (i, i + 1, -spring), (i + 1, i, -spring)]);
            }
        }
        // Scramble the numbering so the ordering has work to do.
        let scramble = |i: usize| (i * 7) % points;
        BlockMatrix::from_blocks(points, blocks.into_iter().map(|(i, j, b)| (scramble(i), scramble(j), b)))
    }

    #[test]
    fn the_factor_solves_the_system_and_held_unknowns_stay_zero() {
        let matrix = chain(30);
        let held: Vec<HeldAxes> =
            (0..30).map(|p| if p == 4 { HeldAxes([false, true, false]) } else { HeldAxes::default() }).collect();
        let factor = Skyline::factor(&matrix, &held).unwrap();
        let b: Vec<DVec3> = (0..30).map(|i| DVec3::new(i as f64, (i * i) as f64 * 0.1, -1.0)).collect();
        let x = factor.solve(&b);
        assert_eq!(x[4].y, 0.0);
        let back = matrix.times(&x);
        for (p, (got, want)) in back.iter().zip(&b).enumerate() {
            for axis in 0..3 {
                if !held[p].0[axis] {
                    assert!((got[axis] - want[axis]).abs() < 1e-9, "point {p} axis {axis}: {got} vs {want}");
                }
            }
        }
        // A chain has a narrow skyline once ordered: about three blocks per row.
        assert!(factor.values.len() < 30 * 3 * 9, "{}", factor.values.len());
    }

    #[test]
    fn a_matrix_with_a_free_motion_has_no_factor() {
        // Without the ties to the ground the chain can move as a whole.
        let spring = DMat3::IDENTITY;
        let blocks = [(0, 0, spring), (1, 1, spring), (0, 1, -spring), (1, 0, -spring)];
        let matrix = BlockMatrix::from_blocks(2, blocks);
        assert!(Skyline::factor(&matrix, &[HeldAxes::default(); 2]).is_err());
        assert!(Skyline::factor(&matrix, &[HeldAxes::ALL, HeldAxes::default()]).is_ok());
    }
}
