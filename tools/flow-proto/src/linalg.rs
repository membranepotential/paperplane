//! Dense linear solve, enough for a few hundred unknowns.

/// Solves `a x = b` in place by Gaussian elimination with row pivoting.
/// `a` is row-major, `n × n`. Returns `x`.
pub fn solve(a: &mut [f64], b: &mut [f64], n: usize) -> Vec<f64> {
    for col in 0..n {
        let mut pivot = col;
        let mut best = a[col * n + col].abs();
        for row in col + 1..n {
            let v = a[row * n + col].abs();
            if v > best {
                best = v;
                pivot = row;
            }
        }
        if pivot != col {
            for k in 0..n {
                a.swap(col * n + k, pivot * n + k);
            }
            b.swap(col, pivot);
        }
        let d = a[col * n + col];
        let d = if d.abs() < 1e-14 { 1e-14_f64.copysign(d) } else { d };
        for row in col + 1..n {
            let f = a[row * n + col] / d;
            if f == 0.0 {
                continue;
            }
            for k in col..n {
                a[row * n + k] -= f * a[col * n + k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let mut s = b[row];
        for k in row + 1..n {
            s -= a[row * n + k] * x[k];
        }
        let d = a[row * n + row];
        let d = if d.abs() < 1e-14 { 1e-14_f64.copysign(d) } else { d };
        x[row] = s / d;
    }
    x
}

/// Solves `a x = b` for several right-hand sides at once.
pub fn solve_multi(a: &mut [f64], bs: &mut [Vec<f64>], n: usize) -> Vec<Vec<f64>> {
    for col in 0..n {
        let mut pivot = col;
        let mut best = a[col * n + col].abs();
        for row in col + 1..n {
            let v = a[row * n + col].abs();
            if v > best {
                best = v;
                pivot = row;
            }
        }
        if pivot != col {
            for k in 0..n {
                a.swap(col * n + k, pivot * n + k);
            }
            for b in bs.iter_mut() {
                b.swap(col, pivot);
            }
        }
        if a[col * n + col].abs() < 1e-14 {
            a[col * n + col] = 1e-14_f64.copysign(a[col * n + col]);
        }
        let d = a[col * n + col];
        for row in col + 1..n {
            let f = a[row * n + col] / d;
            if f == 0.0 {
                continue;
            }
            for k in col..n {
                a[row * n + k] -= f * a[col * n + k];
            }
            for b in bs.iter_mut() {
                b[row] -= f * b[col];
            }
        }
    }
    bs.iter()
        .map(|b| {
            let mut x = vec![0.0; n];
            for row in (0..n).rev() {
                let mut s = b[row];
                for k in row + 1..n {
                    s -= a[row * n + k] * x[k];
                }
                x[row] = s / a[row * n + row];
            }
            x
        })
        .collect()
}

/// Solves a 6×6 system.
pub fn solve6(a: [[f64; 6]; 6], b: [f64; 6]) -> [f64; 6] {
    let mut flat: Vec<f64> = a.iter().flatten().copied().collect();
    let mut rhs = b.to_vec();
    let x = solve(&mut flat, &mut rhs, 6);
    [x[0], x[1], x[2], x[3], x[4], x[5]]
}
