//! Added mass: the air that a plate must move when it speeds up or turns.
//! See `docs/flight/README.md`, section "Added mass".
//!
//! All matrices here act on the six numbers `(v, ω)`: the velocity of the
//! centre of mass and the angular velocity, both in the body frame.
//! Momentum and angular momentum of the air about the centre of mass are
//! `ρ · M · (v, ω)` with the matrix `M` that [`added_mass`] returns.
//!
//! **Known step.** The sum runs surface by surface, and each surface counts
//! as a plate of its own. A bend cuts a wing into two surfaces, and two
//! plates move less air than the one they were: the sum steps at the
//! smallest bend. Measured 2026-12-10 on the presets, for a wedge 20 mm
//! deep at each wing tip bent by 0.01° (`tests/trim.rs`,
//! `added_mass_at_a_bend`): the largest entry for a force per acceleration
//! falls by 0.5 % (classic dart) to 12 % (The Stable), the largest entry
//! for a torque per angular acceleration by 1 % to 28 %. The steady glide
//! does not depend on the added mass. The flights of The Stable and the
//! Heavy-Nosed Plane from a toss and a firm throw change by 0.01 s at
//! most across the step. Making the sum continuous needs the sheets of the
//! lattice (surfaces that meet at 30° or less, D22) in place of single
//! surfaces; that is open.

use std::f64::consts::PI;

use paper_geom::{DVec2, DVec3};

use crate::surface::Surface;

pub(crate) type Mat6 = [[f64; 6]; 6];

/// Strips per surface and direction. Only build time pays for them.
const STRIPS: usize = 24;

/// Exponent that joins the two strip estimates of a plate's added mass:
/// `m = (m₁^−p + m₂^−p)^(−1/p)`. With 1.27 a square plate gets 0.58 of the
/// strip value and a plate twice as long as wide 0.76. Those two numbers are
/// the usual table values for rectangular plates; they are quoted from
/// memory, see the section "Added mass" of the doc.
const BLEND_EXPONENT: f64 = 1.27;

/// One strip of a plate: a flat plate of infinite span in two-dimensional
/// flow, with the added mass `π/4 · c²` per span along its normal and the
/// added inertia `π/128 · c⁴` per span about its span axis.
struct Element {
    centre: DVec3,
    span_axis: DVec3,
    mass: f64,
    inertia: f64,
}

/// The added mass of a plane, per unit of air density.
pub(crate) fn added_mass(surfaces: &[Surface]) -> Mat6 {
    let mut total = [[0.0; 6]; 6];
    for surface in surfaces {
        let normal = surface.normal();
        // Strips along each of the two axes of the surface.
        let families = [(DVec2::X, surface.axes()[1]), (DVec2::Y, surface.axes()[0])].map(|(flow, span_axis)| {
            let (width, lines) = surface.strips(flow, STRIPS);
            lines
                .flat_map(|line| surface.chords(&line).into_iter().map(move |chord| (line, chord)))
                .map(|(line, (start, end))| {
                    let chord = end - start;
                    Element {
                        centre: surface.point(line.at((start + end) / 2.0)),
                        span_axis,
                        mass: PI / 4.0 * chord.powi(2) * width,
                        inertia: PI / 128.0 * chord.powi(4) * width,
                    }
                })
                .collect::<Vec<Element>>()
        });
        let masses = [&families[0], &families[1]].map(|f| f.iter().map(|e| e.mass).sum::<f64>());
        if !masses.iter().all(|&m| m > 0.0) {
            continue;
        }
        // Each family alone overestimates a plate of finite span, and the
        // family with the shorter chords is the better one. The blend gives
        // the mass of the plate, and each family carries the share of it that
        // its term has in the blend: nearly all of it for the short chords of
        // a long plate, half for a square.
        let terms = masses.map(|m| m.powf(-BLEND_EXPONENT));
        let sum: f64 = terms.iter().sum();
        let plate = sum.powf(-1.0 / BLEND_EXPONENT);
        let scales = [0, 1].map(|f| plate * terms[f] / sum / masses[f]);
        for (family, scale) in families.iter().zip(scales) {
            for element in family {
                // Velocity along the normal at the element: `through · (v, ω)`.
                let through = six(normal, element.centre.cross(normal));
                let spin = six(DVec3::ZERO, element.span_axis);
                add_outer(&mut total, &through, &through, scale * element.mass);
                add_outer(&mut total, &spin, &spin, scale * element.inertia);
            }
        }
    }
    total
}

fn six(linear: DVec3, angular: DVec3) -> [f64; 6] {
    [linear.x, linear.y, linear.z, angular.x, angular.y, angular.z]
}

fn add_outer(matrix: &mut Mat6, a: &[f64; 6], b: &[f64; 6], factor: f64) {
    for (row, x) in matrix.iter_mut().zip(a) {
        for (entry, y) in row.iter_mut().zip(b) {
            *entry += factor * x * y;
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lattice::tests::rectangle;
    use crate::surface::build_surfaces;

    fn of_rectangle(chord: f64, span: f64, centre: DVec3) -> Mat6 {
        added_mass(&build_surfaces(&rectangle(chord, span), 1e-4, centre))
    }

    #[test]
    fn a_long_plate_has_the_added_mass_of_strip_theory() {
        let (chord, span) = (0.1, 10.0);
        let added = of_rectangle(chord, span, DVec3::ZERO);
        let strip = PI / 4.0 * chord * chord * span;
        // Along the normal `y`; nothing along the plate.
        assert!((added[1][1] / strip - 1.0).abs() < 0.01, "{}", added[1][1] / strip);
        assert!(added[0][0].abs() < 1e-15 && added[2][2].abs() < 1e-15);
        // Pitching about the span axis `z`.
        let pitching = PI / 128.0 * chord.powi(4) * span;
        assert!((added[5][5] / pitching - 1.0).abs() < 0.02, "{}", added[5][5] / pitching);
    }

    #[test]
    fn a_square_plate_has_58_percent_of_the_strip_value() {
        let added = of_rectangle(0.1, 0.1, DVec3::ZERO);
        let ratio = added[1][1] / (PI / 4.0 * 0.001);
        assert!((ratio - 0.58).abs() < 0.005, "{ratio}");
    }

    #[test]
    fn the_matrix_is_symmetric_and_shifts_with_the_centre_of_mass() {
        // Seen from a point 3 cm behind the middle of the plate, the plate's
        // added mass sits 3 cm ahead: a parallel-axis term appears.
        let centred = of_rectangle(0.1, 0.3, DVec3::ZERO);
        let shifted = of_rectangle(0.1, 0.3, DVec3::new(-0.03, 0.0, 0.0));
        let pairs = (0..6).flat_map(|i| (0..6).map(move |j| (i, j)));
        assert!(pairs.into_iter().all(|(i, j)| (shifted[i][j] - shifted[j][i]).abs() < 1e-18));
        let mass = centred[1][1];
        assert!((shifted[5][5] - centred[5][5] - mass * 0.03 * 0.03).abs() < 1e-12);
    }

    #[test]
    fn the_inverse_undoes_the_matrix() {
        let mut matrix = of_rectangle(0.1, 0.3, DVec3::new(-0.03, 0.01, 0.02));
        (0..6).for_each(|i| matrix[i][i] += 0.005 * (i + 1) as f64);
        let inverse = inverse(&matrix);
        // Matrix times each column of the inverse gives a column of the unit
        // matrix.
        (0..6).for_each(|i| {
            let product = apply(&matrix, &inverse.map(|row| row[i]));
            for (j, value) in product.iter().enumerate() {
                assert!((value - if i == j { 1.0 } else { 0.0 }).abs() < 1e-9);
            }
        });
    }
}
