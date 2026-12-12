//! Experiment code for D106 (`docs/flight/next-model.md`), not part of the
//! program: bending shapes with a fourth-order energy that couples them.
//!
//! Two shapes bent together stretch the paper by the product of their
//! slopes. An in-plane displacement per pair of shapes, solved once on the
//! mesh in its stiff shape, takes away the part of that stretch that paper
//! avoids by sliding in its plane; what is left costs energy. This is von
//! Kármán's plate theory written in the shapes. The method is that of the
//! bending experiments of 2026-12-11.
//!
//! [`with_shapes`] adds further shapes to a set of modes (candidate 1 of
//! D106).

use super::*;
use crate::flex::energy::exact::ExactSprings;
use crate::flex::modes::mass_dot;

/// Bending shapes with the energy that couples them.
pub(super) struct Coupled {
    shapes: Vec<Mode>,
    /// Every pair of shapes `(i, j)` with `i ≤ j`.
    pairs: Vec<(usize, usize)>,
    /// Per pair, how often it comes up in the sum over all `i` and `j`: 1
    /// for a shape with itself, 2 for two shapes.
    counts: Vec<f64>,
    /// Per pair: the displacement that relaxes the stretch of the two shapes
    /// bent together, per m² of their sizes.
    slaved: Vec<Vec<DVec3>>,
    /// Per pair of pairs, row-major, the counts folded in: the energy of the
    /// stretch that is left is `½ mᵀ G m` with `m` the products of the sizes
    /// of each pair.
    quartic: Vec<f64>,
}

impl Coupled {
    /// `flexibility` answers a load on the mesh of `springs` in its stiff
    /// shape, with the holds the `shapes` were found with.
    pub fn new(springs: &ExactSprings, flexibility: &Flexibility, shapes: Vec<Mode>) -> Coupled {
        let n = shapes.len();
        let pairs: Vec<(usize, usize)> = (0..n).flat_map(|i| (i..n).map(move |j| (i, j))).collect();
        let counts: Vec<f64> = pairs.iter().map(|&(i, j)| if i == j { 1.0 } else { 2.0 }).collect();
        let strains: Vec<_> =
            pairs.iter().map(|&(i, j)| springs.quadratic_strains(&shapes[i].pattern, &shapes[j].pattern)).collect();
        let loads: Vec<Vec<DVec3>> =
            strains.iter().map(|e| springs.membrane_force(e).iter().map(|f| -*f).collect()).collect();
        let slaved = flexibility.deflections(&loads);
        // The strain that sliding in the plane cannot take away.
        let left: Vec<_> = strains
            .iter()
            .zip(&slaved)
            .map(|(e, slide)| {
                let slid = springs.linear_strains(slide);
                e.iter().zip(slid).map(|(a, b)| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]).collect()
            })
            .collect();
        let count = pairs.len();
        let mut quartic = vec![0.0; count * count];
        for p in 0..count {
            for r in p..count {
                let g = springs.membrane_form(&left[p], &left[r]) * counts[p] * counts[r];
                quartic[p * count + r] = g;
                quartic[r * count + p] = g;
            }
        }
        Coupled { shapes, pairs, counts, slaved, quartic }
    }

    pub fn shapes(&self) -> &[Mode] {
        &self.shapes
    }

    fn products(&self, q: &[f64]) -> Vec<f64> {
        self.pairs.iter().map(|&(i, j)| q[i] * q[j]).collect()
    }

    /// `G m`.
    fn stretched(&self, m: &[f64]) -> Vec<f64> {
        self.quartic.chunks(m.len()).map(|row| row.iter().zip(m).map(|(g, m)| g * m).sum()).collect()
    }

    /// The energy of bending and of the stretch that is left at the sizes
    /// `q`, joules.
    fn energy(&self, q: &[f64]) -> f64 {
        let m = self.products(q);
        let stretch: f64 = self.stretched(&m).iter().zip(&m).map(|(a, b)| a * b).sum();
        let bend: f64 = self.shapes.iter().zip(q).map(|(s, q)| s.mass * s.stiffness * q * q).sum();
        0.5 * (bend + stretch)
    }

    /// The force of the stretch on each shape at the sizes `q`, newtons:
    /// what the coupling adds to the springs of the shapes.
    pub fn stretch_force(&self, q: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; q.len()];
        for (&(i, j), g) in self.pairs.iter().zip(self.stretched(&self.products(q))) {
            out[i] += g * q[j];
            out[j] += g * q[i];
        }
        out
    }

    /// The derivative of the energy by each size, newtons.
    fn force(&self, q: &[f64]) -> Vec<f64> {
        let stretch = self.stretch_force(q);
        self.shapes.iter().zip(q).zip(stretch).map(|((s, q), f)| s.mass * s.stiffness * q + f).collect()
    }

    /// The second derivative of the energy by the sizes, row-major.
    fn hessian(&self, q: &[f64]) -> Vec<f64> {
        let n = q.len();
        let mut h = vec![0.0; n * n];
        for (k, s) in self.shapes.iter().enumerate() {
            h[k * n + k] = s.mass * s.stiffness;
        }
        // The derivative of each product by each size.
        let slope = |p: usize, k: usize| {
            let (i, j) = self.pairs[p];
            (if i == k { q[j] } else { 0.0 }) + (if j == k { q[i] } else { 0.0 })
        };
        let count = self.pairs.len();
        for l in 0..n {
            let column: Vec<f64> = (0..count).map(|p| slope(p, l)).collect();
            let stretched = self.stretched(&column);
            for k in 0..n {
                h[k * n + l] += (0..count).map(|p| slope(p, k) * stretched[p]).sum::<f64>();
            }
        }
        for (&(i, j), g) in self.pairs.iter().zip(self.stretched(&self.products(q))) {
            h[i * n + j] += g;
            h[j * n + i] += g;
        }
        h
    }

    /// The displacement of every point at the sizes `q`: the shapes, and the
    /// sliding in the plane that goes with them.
    pub fn displacement(&self, q: &[f64]) -> Vec<DVec3> {
        let mut u = displacement_of(&self.shapes, q);
        for ((slide, m), count) in self.slaved.iter().zip(self.products(q)).zip(&self.counts) {
            u.iter_mut().zip(slide).for_each(|(u, s)| *u += *s * (m * count));
        }
        u
    }

    /// The sizes that balance the `work` of a load on the shapes: Newton's
    /// method on `energy − work·q` with a line search, the work put on in
    /// 20 parts.
    pub fn balance(&self, work: &[f64]) -> Vec<f64> {
        const PARTS: usize = 20;
        let n = work.len();
        let scale = work.iter().map(|w| w.abs()).fold(0.0, f64::max);
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let mut q = vec![0.0; n];
        for part in 1..=PARTS {
            let share = part as f64 / PARTS as f64;
            let total = |q: &[f64]| self.energy(q) - share * dot(q, work);
            for _ in 0..200 {
                let left: Vec<f64> = self.force(&q).iter().zip(work).map(|(f, w)| share * w - f).collect();
                if left.iter().all(|r| r.abs() <= 1e-9 * scale) {
                    break;
                }
                // A step along the curvatures of the energy; a direction of
                // negative curvature is stepped along as if it were positive.
                let (values, vectors) = symmetric_eigen(&self.hessian(&q), n);
                let floor = values.iter().fold(0.0_f64, |a, v| a.max(v.abs())) * 1e-9;
                let along: Vec<f64> = (0..n)
                    .map(|k| (0..n).map(|j| vectors[j * n + k] * left[j]).sum::<f64>() / values[k].abs().max(floor))
                    .collect();
                let step: Vec<f64> = (0..n).map(|i| (0..n).map(|k| vectors[i * n + k] * along[k]).sum()).collect();
                let before = total(&q);
                let mut length = 1.0;
                q = loop {
                    let trial: Vec<f64> = q.iter().zip(&step).map(|(q, s)| q + s * length).collect();
                    if total(&trial) <= before || length < 1e-12 {
                        break trial;
                    }
                    length *= 0.5;
                };
            }
        }
        q
    }
}

/// The work of the forces `load` per point on each shape, newtons.
pub(super) fn work_on(shapes: &[Mode], load: &[DVec3]) -> Vec<f64> {
    shapes.iter().map(|s| s.pattern.iter().zip(load).map(|(p, f)| p.dot(*f)).sum()).collect()
}

/// The sizes with which shapes without a coupling balance the `work` of a
/// load: each on its own spring, as the program's bending shapes do.
pub(super) fn linear_sizes(shapes: &[Mode], work: &[f64]) -> Vec<f64> {
    shapes.iter().zip(work).map(|(s, w)| w / (s.mass * s.stiffness)).collect()
}

/// `Σ q_k φ_k`.
pub(super) fn displacement_of(shapes: &[Mode], q: &[f64]) -> Vec<DVec3> {
    let mut u = vec![DVec3::ZERO; shapes[0].pattern.len()];
    for (shape, q) in shapes.iter().zip(q) {
        u.iter_mut().zip(&shape.pattern).for_each(|(u, p)| *u += *p * *q);
    }
    u
}

/// The bending part of the displacement `u` of the mesh with exact angles:
/// the displacement of the mesh with small angles that has, as nearly as
/// its springs allow, the same turn at every hinge, the same strain in
/// every triangle and the same gap at every tie as `u` has with exact
/// angles. `flexibility` answers a load on the mesh with small angles.
///
/// A large bend also slides the paper in its plane, to second order in the
/// bend. That sliding strains nothing with exact lengths, so the part holds
/// none of it; taken with small angles it would stretch the paper and make
/// a shape far too stiff. [`Coupled`] works the sliding out again from the
/// part. For a small `u` the part is `u`.
pub(super) fn bending_part(mesh: &MeshModel, flexibility: &Flexibility, u: &[DVec3]) -> Vec<DVec3> {
    let springs = ExactSprings::new(&mesh.springs).expect("loose layers");
    let bent: Vec<DVec3> = springs.rest().iter().zip(u).map(|(rest, u)| *rest + *u).collect();
    flexibility.deflection(&springs.pull_through_the_stiff_shape(&bent))
}

/// The modes of the mesh inside the span of `modes` and the shapes `extra`
/// (Rayleigh and Ritz): shapes that are orthogonal in the mass and in the
/// stiffness, ascending in frequency, the point that moves most moving by
/// 1. An extra shape that the others already combine into is left out.
pub(super) fn with_shapes(stiffness: &BlockMatrix, masses: &[f64], modes: &[Mode], extra: &[Vec<DVec3>]) -> Vec<Mode> {
    let mut basis: Vec<Vec<DVec3>> = modes.iter().map(|m| m.pattern.clone()).collect();
    for shape in extra {
        let mut rest = shape.clone();
        for _ in 0..2 {
            for b in &basis {
                let along = mass_dot(masses, b, &rest) / mass_dot(masses, b, b);
                rest.iter_mut().zip(b).for_each(|(r, b)| *r -= *b * along);
            }
        }
        if mass_dot(masses, &rest, &rest) > 1e-12 * mass_dot(masses, shape, shape) {
            basis.push(rest);
        }
    }
    let n = basis.len();
    // The basis is orthogonal in the mass; scaled to unit mass, the modes
    // inside its span are the eigenvectors of its stiffness.
    for b in &mut basis {
        let norm = mass_dot(masses, b, b).sqrt();
        b.iter_mut().for_each(|x| *x /= norm);
    }
    let reduced: Vec<f64> = (0..n * n).map(|at| stiffness.form(&basis[at / n], &basis[at % n])).collect();
    let (values, vectors) = symmetric_eigen(&reduced, n);
    (0..n)
        .map(|k| {
            let mut pattern = vec![DVec3::ZERO; masses.len()];
            for (j, b) in basis.iter().enumerate() {
                pattern.iter_mut().zip(b).for_each(|(p, b)| *p += *b * vectors[j * n + k]);
            }
            let most = pattern.iter().map(|p| p.length()).fold(0.0, f64::max);
            pattern.iter_mut().for_each(|p| *p /= most);
            Mode { stiffness: values[k], mass: mass_dot(masses, &pattern, &pattern), pattern }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flex::checks::{flat_sheet, holding};

    /// The force and the second derivative of the coupled energy are its
    /// derivatives, by central differences.
    #[test]
    fn the_force_and_the_curvature_are_the_derivatives_of_the_coupled_energy() {
        let mesh = flat_sheet(0.01, 0.08, 0.06, 2.6e-4, 0.01);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).unwrap();
        let springs = ExactSprings::new(&mesh.springs).unwrap();
        let coupled = Coupled::new(&springs, &flexibility, lowest_modes(&flexibility, &mesh.stiffness, 4));
        let q = [0.004, -0.003, 0.002, 0.001];
        let n = q.len();
        let moved = |k: usize, by: f64| {
            let mut moved = q;
            moved[k] += by;
            moved
        };
        let (force, hessian, step) = (coupled.force(&q), coupled.hessian(&q), 1e-7);
        for k in 0..n {
            let slope = (coupled.energy(&moved(k, step)) - coupled.energy(&moved(k, -step))) / (2.0 * step);
            assert!((force[k] - slope).abs() < 1e-6 * force[k].abs(), "{} against {slope}", force[k]);
            let (up, down) = (coupled.force(&moved(k, step)), coupled.force(&moved(k, -step)));
            for l in 0..n {
                let curve = (up[l] - down[l]) / (2.0 * step);
                assert!((hessian[l * n + k] - curve).abs() < 1e-5 * hessian[k * n + k].abs(), "{l}, {k}");
            }
        }
    }

    /// Modes with further shapes are modes again: orthogonal in the mass and
    /// in the stiffness, and they span the shape that was added.
    #[test]
    fn modes_with_a_further_shape_are_orthogonal_and_span_it() {
        let mesh = flat_sheet(0.01, 0.08, 0.06, 2.6e-4, 0.01);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let masses = mesh.masses();
        let flexibility = Flexibility::held(&mesh.stiffness, &masses, &held).unwrap();
        let modes = lowest_modes(&flexibility, &mesh.stiffness, 6);
        let extra = displacement_of(&modes, &[0.3, -0.2, 0.5, 1.0, -0.7, 0.4]);
        let set = with_shapes(&mesh.stiffness, &masses, &modes[..3], std::slice::from_ref(&extra));
        assert_eq!(set.len(), 4);
        for (k, a) in set.iter().enumerate() {
            for b in &set[..k] {
                let (mass, stiff) =
                    (mass_dot(&masses, &a.pattern, &b.pattern), mesh.stiffness.form(&a.pattern, &b.pattern));
                assert!(mass.abs() < 1e-9 * a.mass.max(b.mass), "{mass}");
                assert!(stiff.abs() < 1e-7 * a.mass * a.stiffness, "{stiff}");
            }
        }
        let left = {
            let mut left = extra.clone();
            for m in &set {
                let along = mass_dot(&masses, &m.pattern, &left) / m.mass;
                left.iter_mut().zip(&m.pattern).for_each(|(l, p)| *l -= *p * along);
            }
            mass_dot(&masses, &left, &left) / mass_dot(&masses, &extra, &extra)
        };
        assert!(left < 1e-12, "{left} of the added shape lies outside the set");
    }

    /// The bending part of a small displacement is the displacement. That of
    /// a sheet rolled to a quarter of a circle from its held edge is the
    /// roll with small angles: across the sheet as far as the curvature
    /// gives, and in the sheet's plane only by what the chords of the mesh
    /// are shorter than the arc, not by the sliding of the roll.
    #[test]
    fn the_bending_part_keeps_a_small_bend_and_drops_the_sliding_of_a_large_one() {
        let mesh = flat_sheet(0.01, 0.08, 0.06, 2.6e-4, 0.01);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let masses = mesh.masses();
        let flexibility = Flexibility::held(&mesh.stiffness, &masses, &held).unwrap();
        let modes = lowest_modes(&flexibility, &mesh.stiffness, 3);
        let small = displacement_of(&modes, &[1e-6, -2e-6, 1e-6]);
        let part = bending_part(&mesh, &flexibility, &small);
        let apart: Vec<DVec3> = part.iter().zip(&small).map(|(a, b)| *a - *b).collect();
        let off = (mass_dot(&masses, &apart, &apart) / mass_dot(&masses, &small, &small)).sqrt();
        assert!(off < 1e-4, "{off} of a small bend is lost");

        let rest = mesh.rest();
        let reach = rest.iter().map(|r| r.x).fold(0.0, f64::max);
        let radius = reach / std::f64::consts::FRAC_PI_2;
        let rolled: Vec<DVec3> = rest
            .iter()
            .map(|r| {
                let angle = r.x.max(0.0) / radius;
                DVec3::new(radius * angle.sin() - r.x.max(0.0), -radius * (1.0 - angle.cos()), 0.0)
            })
            .collect();
        let part = bending_part(&mesh, &flexibility, &rolled);
        let along = part.iter().map(|u| u.x.abs().max(u.z.abs())).fold(0.0, f64::max);
        let across = part.iter().map(|u| u.y.abs()).fold(0.0, f64::max);
        // A chord of length h on a circle is shorter than its arc by
        // (h/radius)²/24 of it; the mesh is 10 mm. The roll slides the far
        // edge by reach − radius, 280 times as far.
        let chords = reach * (0.01 / radius).powi(2) / 24.0;
        assert!(along < 1.5 * chords, "{along} m in the plane; the chords give {chords} m");
        // With small angles a curvature of 1/radius drops the far edge by
        // reach²/(2 radius), π/4 of the reach.
        let expected = reach * std::f64::consts::FRAC_PI_4;
        assert!((across / expected - 1.0).abs() < 0.02, "{across} m across the sheet, {expected} m expected");
    }
}
