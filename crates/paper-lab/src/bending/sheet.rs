//! The owner's hanging sheet (`docs/flight/measurements.md`, "The hanging
//! sheet"): a sheet held flat on a table, part of it beyond the table's
//! straight edge, hangs under its own weight. Its drop gives the paper's
//! bending stiffness `D`. With `θ` the angle below level and `s` the length
//! from the edge, the sheet is the heavy elastica
//! `D θ''(s) = −w (L − s) cos θ`, `θ(0) = 0`, `θ'(L) = 0`, with `w` the
//! weight per area and `L` the overhang. For a small drop it is the beam
//! formula `w L⁴ / (8 D)`; half an A4 sheet hangs too far for that.

use paper_flight::flex::targets::sheet::*;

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
