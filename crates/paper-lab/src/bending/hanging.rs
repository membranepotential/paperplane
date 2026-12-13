//! The hanging sheet on the mesh with exact angles (D105): a flat sheet held
//! level on a table, part of it beyond the table's edge, in balance under
//! its own weight, against the heavy elastica of [`sheet`](super::sheet).

use super::*;
use paper_flight::flex::targets::hanging::*;
use paper_flight::flex::targets::sheet::{HangingSheet, WEIGHT_80};

/// The hanging sheet by width (strips and the whole sheet), overhang, paper,
/// mesh edge and stretch stiffness, against the elastica with the strip's
/// stiffness `D` and with the plate's, `D / (1 − ν²)` at the mesh's
/// Poisson's ratio of 1/3.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_hanging_sheet_by_mesh_and_width() {
    let mm = |x: f64| x * 1e3;
    let mut cases = Vec::new();
    let coarse = [0.012, 0.008, 0.006, 0.004, 0.003];
    let widths: [(f64, &[f64]); 6] = [
        (0.001, &[0.0005, 0.00033, 0.00025]),
        (0.002, &[0.001, 0.00067, 0.0005]),
        (0.004, &[0.002, 0.00133, 0.001]),
        (0.006, &[0.003, 0.002, 0.0015, 0.001]),
        (0.024, &[0.012, 0.008, 0.006, 0.004, 0.003, 0.002, 0.0015]),
        (0.210, &coarse),
    ];
    for (width, edges) in widths {
        for (overhang, d) in [(0.074, 1.9e-4), (0.100, 1.9e-4), (0.1485, 1.9e-4), (0.1485, 3.0e-4)] {
            for &edge in edges {
                for stretch in [1.0, 4.0, 0.25] {
                    if stretch == 1.0 || (width > 0.2 && edge > 0.0035) {
                        cases.push(Hanging { width, overhang, d, edge, stretch });
                    }
                }
            }
        }
    }
    let hung = on_many_cores(cases.clone(), Hanging::hang);
    println!(
        "width mm | overhang mm | D N·m | edge mm | E·t × | points | drop mm | middle mm | elastica D mm | drop / elastica | elastica 1.125 D mm | drop / that | linear mesh mm | factors | s"
    );
    for (case, hung) in cases.iter().zip(hung) {
        let strip = HangingSheet::new(WEIGHT_80, case.overhang, case.d).drop();
        let plate = HangingSheet::new(WEIGHT_80, case.overhang, case.d * 1.125).drop();
        let head = format!(
            "{:.0} | {:.1} | {:.1e} | {:.0} | {}",
            mm(case.width),
            mm(case.overhang),
            case.d,
            mm(case.edge),
            case.stretch
        );
        match hung {
            Some(h) => println!(
                "{head} | {} | {:.2} | {:.2} | {:.2} | {:.3} | {:.2} | {:.3} | {:.1} | {} | {:.2}",
                h.points,
                mm(h.drop),
                mm(h.middle),
                mm(strip),
                h.drop / strip,
                mm(plate),
                h.drop / plate,
                mm(h.linear),
                h.factors,
                h.seconds
            ),
            None => println!("{head} | no balance"),
        }
    }
}

/// Experiment 1 of `docs/flight/measurements.md` with the program's paper:
/// the whole sheet with 74 or 100 mm over the table's edge, bent along its
/// long side (direction A, 210 mm wide, 3.7·10⁻⁴ N·m) or along its short
/// side (direction B, 297 mm wide, 1.8·10⁻⁴ N·m), by mesh edge. The sheet
/// of this probe has the stiffness of the bent direction in both
/// directions; the other one acts only near the sheet's two free sides.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_programs_sheet_hanging_in_both_directions() {
    let mut cases = Vec::new();
    for (width, d) in [(0.210, 3.7e-4), (0.297, 1.8e-4)] {
        for overhang in [0.074, 0.100] {
            for edge in [0.008, 0.006, 0.004, 0.003] {
                cases.push(Hanging { width, overhang, d, edge, stretch: 1.0 });
            }
        }
    }
    let hung = on_many_cores(cases.clone(), Hanging::hang);
    println!("width mm | D N·m | overhang mm | edge mm | drop mm | strip's elastica mm | plate's elastica mm");
    for (case, hung) in cases.iter().zip(hung) {
        let elastica = |d: f64| HangingSheet::new(WEIGHT_80, case.overhang, d).drop() * 1e3;
        println!(
            "{:.0} | {:.1e} | {:.0} | {:.0} | {} | {:.2} | {:.2}",
            case.width * 1e3,
            case.d,
            case.overhang * 1e3,
            case.edge * 1e3,
            hung.map_or("no balance".to_owned(), |h| format!("{:.2}", h.drop * 1e3)),
            elastica(case.d),
            elastica(case.d / (1.0 - MESH_POISSON * MESH_POISSON))
        );
    }
}

/// A narrow strip by the number of triangles across it (review R23,
/// finding 3): the exact drop against the elastica with `D`, the stiffness
/// that the mesh shows with small angles as a share of `D`, the first over
/// the second (the review's ratio), and the exact drop against the elastica
/// with the stiffness that the mesh shows.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn a_narrow_hanging_strip_by_the_triangles_across_it() {
    let mut cases = Vec::new();
    for (width, overhang, d) in [(0.002, 0.074, 1.9e-4), (0.002, 0.1485, 3.0e-4), (0.001, 0.074, 1.9e-4)] {
        for across in [2, 3, 4, 5, 6, 8, 10] {
            cases.push((across, Hanging { width, overhang, d, edge: width / f64::from(across), stretch: 1.0 }));
        }
    }
    let hung = on_many_cores(cases.clone(), |(_, case)| case.hang());
    println!(
        "width mm | overhang mm | D N·m | across | points | drop mm | drop / elastica(D) | stiffness shown / D | their product | drop / elastica(stiffness shown)"
    );
    for ((across, case), hung) in cases.iter().zip(hung) {
        let head = format!("{:.0} | {:.1} | {:.1e} | {across}", case.width * 1e3, case.overhang * 1e3, case.d);
        match hung {
            Some(h) => {
                let shown = h.stiffness_shown(case);
                let elastica = |d: f64| HangingSheet::new(WEIGHT_80, case.overhang, d).drop();
                println!(
                    "{head} | {} | {:.2} | {:.4} | {:.4} | {:.4} | {:.4}",
                    h.points,
                    h.drop * 1e3,
                    h.drop / elastica(case.d),
                    shown,
                    h.drop / elastica(case.d) * shown,
                    h.drop / elastica(case.d * shown)
                );
            }
            None => println!("{head} | no balance"),
        }
    }
}
