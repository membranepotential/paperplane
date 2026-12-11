//! The owner's hanging sheet (`docs/flight/measurements.md`, "The hanging
//! sheet"): a sheet held flat on a table, part of it beyond the table's
//! straight edge, hangs under its own weight. Its drop gives the paper's
//! bending stiffness `D`. With `θ` the angle below level and `s` the length
//! from the edge, the sheet is the heavy elastica
//! `D θ''(s) = −w (L − s) cos θ`, `θ(0) = 0`, `θ'(L) = 0`, with `w` the
//! weight per area and `L` the overhang. For a small drop it is the beam
//! formula `w L⁴ / (8 D)`; half an A4 sheet hangs too far for that.

use std::f64::consts::FRAC_PI_2;

use super::GRAVITY;

/// Weight per area of 80 g/m² paper, N/m².
pub(super) const WEIGHT_80: f64 = 0.080 * GRAVITY;

/// Steps of the integration along the overhang.
const STEPS: usize = 2000;

/// A sheet held level at an edge, hanging under its own weight: its angle
/// below level and the rate at which the angle grows, at `STEPS + 1` equal
/// steps from the edge to the free end.
pub(super) struct HangingSheet {
    /// The length beyond the edge, metres.
    overhang: f64,
    /// `θ`, radians.
    angles: Vec<f64>,
    /// `θ'`, the curvature, 1/m.
    curvatures: Vec<f64>,
}

impl HangingSheet {
    /// The sheet of weight `weight` per area (N/m²), stiffness `bending`
    /// (N·m) and `overhang` metres beyond the edge. Shoots on the curvature
    /// at the edge: it lies between 0 and the linear beam's `w L² / (2 D)`,
    /// and the curvature at the free end grows with it.
    pub(super) fn new(weight: f64, overhang: f64, bending: f64) -> HangingSheet {
        let load = weight / bending;
        let end_curvature = |start: f64| *Self::shoot(load, overhang, start).1.last().expect("steps");
        let (mut low, mut high) = (0.0, load * overhang * overhang / 2.0);
        assert!(end_curvature(low) < 0.0 && end_curvature(high) >= 0.0, "the curvature at the edge is bracketed");
        for _ in 0..80 {
            let mid = 0.5 * (low + high);
            if end_curvature(mid) < 0.0 { low = mid } else { high = mid }
        }
        let (angles, curvatures) = Self::shoot(load, overhang, 0.5 * (low + high));
        HangingSheet { overhang, angles, curvatures }
    }

    /// `θ` and `θ'` from the edge with the curvature `start` there, by the
    /// classical Runge–Kutta method; `load` is `w / D`. A hanging sheet's
    /// angle lies between level and straight down, so the cosine takes the
    /// angle clamped to that range: the solution is the same, and a shot
    /// that goes astray cannot swing back and spoil the bracket.
    fn shoot(load: f64, overhang: f64, start: f64) -> (Vec<f64>, Vec<f64>) {
        let h = overhang / STEPS as f64;
        let bend = |s: f64, angle: f64| -load * (overhang - s) * angle.clamp(0.0, FRAC_PI_2).cos();
        let (mut angles, mut curvatures) = (vec![0.0], vec![start]);
        for i in 0..STEPS {
            let (s, th, k) = (i as f64 * h, angles[i], curvatures[i]);
            let (a1, b1) = (k, bend(s, th));
            let (a2, b2) = (k + 0.5 * h * b1, bend(s + 0.5 * h, th + 0.5 * h * a1));
            let (a3, b3) = (k + 0.5 * h * b2, bend(s + 0.5 * h, th + 0.5 * h * a2));
            let (a4, b4) = (k + h * b3, bend(s + h, th + h * a3));
            angles.push(th + h * (a1 + 2.0 * a2 + 2.0 * a3 + a4) / 6.0);
            curvatures.push(k + h * (b1 + 2.0 * b2 + 2.0 * b3 + b4) / 6.0);
        }
        (angles, curvatures)
    }

    fn step(&self) -> f64 {
        self.overhang / STEPS as f64
    }

    /// How far the free end hangs below the table top, metres.
    pub(super) fn drop(&self) -> f64 {
        trapezoid(self.angles.iter().map(|a| a.sin()), self.step())
    }

    /// The angle of the free end below level, radians.
    fn end_angle(&self) -> f64 {
        *self.angles.last().expect("steps")
    }

    /// How far each step lies beyond the edge, metres: `x(s) = ∫ cos θ`.
    fn reach(&self) -> Vec<f64> {
        let h = self.step();
        let mut reach = vec![0.0];
        for pair in self.angles.windows(2) {
            reach.push(reach.last().expect("a start") + 0.5 * h * (pair[0].cos() + pair[1].cos()));
        }
        reach
    }
}

/// The trapezoid rule over equal steps of `h`.
fn trapezoid(values: impl ExactSizeIterator<Item = f64>, h: f64) -> f64 {
    let last = values.len() - 1;
    values.enumerate().map(|(i, v)| if i == 0 || i == last { 0.5 * v } else { v }).sum::<f64>() * h
}

/// The bending stiffness, N·m, with which a sheet of `weight` per area and
/// `overhang` metres beyond the edge hangs by `drop` metres.
fn bending_for_drop(weight: f64, overhang: f64, drop: f64) -> f64 {
    let (mut low, mut high) = (1e-6_f64.ln(), 1e-1_f64.ln());
    let drop_at = |log: f64| HangingSheet::new(weight, overhang, log.exp()).drop();
    assert!(drop_at(low) > drop && drop_at(high) < drop, "a drop of {drop} m lies between the bounds");
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if drop_at(mid) > drop { low = mid } else { high = mid }
    }
    (0.5 * (low + high)).exp()
}

/// A short overhang hangs as the beam formula says: `w L⁴ / (8 D)`.
#[test]
fn a_short_overhang_hangs_as_the_beam_formula_says() {
    let (overhang, bending) = (0.030, 3.7e-4);
    let sheet = HangingSheet::new(WEIGHT_80, overhang, bending);
    let beam = WEIGHT_80 * overhang.powi(4) / (8.0 * bending);
    assert!((sheet.drop() / beam - 1.0).abs() < 2e-3, "{} m against {beam} m", sheet.drop());
    // The beam's end slope is `w L³ / (6 D)`.
    let slope = WEIGHT_80 * overhang.powi(3) / (6.0 * bending);
    assert!((sheet.end_angle() / slope - 1.0).abs() < 2e-3, "{} against {slope}", sheet.end_angle());
}

/// Half an A4 sheet of soft paper hangs far beyond the range of the beam
/// formula. The solution balances the moments: at every place, `D θ'` is
/// the moment of the weight of the paper beyond it, `w ∫ (x(σ) − x(s)) dσ`,
/// which the shooting never computes.
#[test]
fn half_a_sheet_hangs_in_balance_far_beyond_the_beam_formula() {
    let (overhang, bending) = (0.1485, 1.8e-4);
    let sheet = HangingSheet::new(WEIGHT_80, overhang, bending);
    let beam = WEIGHT_80 * overhang.powi(4) / (8.0 * bending);
    assert!(sheet.drop() < 0.7 * beam && sheet.drop() < overhang, "{} m against {beam} m", sheet.drop());
    let (reach, h) = (sheet.reach(), sheet.step());
    let moment_at = |i: usize| WEIGHT_80 * trapezoid(reach[i..].iter().map(|x| x - reach[i]), h);
    for i in [0, STEPS / 4, STEPS / 2, 3 * STEPS / 4] {
        let held = bending * sheet.curvatures[i];
        assert!((held - moment_at(i)).abs() < 1e-4 * moment_at(0), "at step {i}: {held} against {}", moment_at(i));
    }
}

/// The stiffness read back from a drop is the stiffness that made it.
#[test]
fn the_stiffness_read_back_from_a_drop_is_the_stiffness_that_made_it() {
    for (overhang, bending) in [(0.074, 1.9e-4), (0.1485, 3.0e-4)] {
        let drop = HangingSheet::new(WEIGHT_80, overhang, bending).drop();
        let back = bending_for_drop(WEIGHT_80, overhang, drop);
        assert!((back / bending - 1.0).abs() < 1e-6, "{back} against {bending}");
    }
}

/// The tables of the hanging sheet in `docs/flight/measurements.md`: the
/// owner's readings of 2026-12-11 against the model's paper, and how sharp
/// the new steps are.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_owners_hanging_sheet() {
    let mm = |x: f64| x * 1e3;
    println!(
        "-- the readings of 2026-12-11: overhang, drop by D 3.7e-4 / 1.8e-4 N·m (beam formula), measured drops and the D they give"
    );
    for (overhang, drops) in [(0.297 / 4.0, [0.013, 0.015, 0.017]), (0.297 / 2.0, [0.095, 0.0975, 0.100])] {
        let model = [3.7e-4, 1.8e-4].map(|d| {
            let sheet = HangingSheet::new(WEIGHT_80, overhang, d);
            format!(
                "{:.1} mm ({:.1} mm, end {:.0}°)",
                mm(sheet.drop()),
                mm(WEIGHT_80 * overhang.powi(4) / (8.0 * d)),
                sheet.end_angle().to_degrees()
            )
        });
        let fits = drops.map(|d| format!("{:.1} mm: {:.2e}", mm(d), bending_for_drop(WEIGHT_80, overhang, d)));
        let wider = [-0.003, 0.003].map(|e| bending_for_drop(WEIGHT_80, overhang + e, drops[1]));
        println!(
            "{:.2} mm: {} | {} | overhang 3 mm shorter / longer: {:.2e} / {:.2e}",
            mm(overhang),
            model.join(" / "),
            fits.join(", "),
            wider[0],
            wider[1]
        );
    }
    println!(
        "-- the new steps: drop by D, N·m, at overhangs of 74 and 100 mm; per cent of D per mm of drop and per mm of overhang"
    );
    for overhang in [0.074, 0.100] {
        for d in [1.2e-4, 1.8e-4, 1.9e-4, 2.5e-4, 3.0e-4, 3.7e-4, 4.9e-4] {
            let drop = HangingSheet::new(WEIGHT_80, overhang, d).drop();
            let per_drop = bending_for_drop(WEIGHT_80, overhang, drop + 0.001) / d - 1.0;
            let per_overhang = bending_for_drop(WEIGHT_80, overhang + 0.001, drop) / d - 1.0;
            println!(
                "L {:.0} mm, D {d:.1e}: drop {:.1} mm; 1 mm more drop {:+.1} %, 1 mm more overhang {:+.1} %",
                mm(overhang),
                mm(drop),
                per_drop * 100.0,
                per_overhang * 100.0
            );
        }
    }
}
