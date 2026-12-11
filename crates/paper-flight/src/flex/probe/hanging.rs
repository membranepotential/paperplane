//! The hanging sheet on the mesh with exact angles (D105): a flat sheet held
//! level on a table, part of it beyond the table's edge, in balance under
//! its own weight, against the heavy elastica of [`sheet`](super::sheet).

use std::time::Instant;

use super::sheet::{HangingSheet, WEIGHT_80};
use super::*;
use crate::flex::checks::{beam_sag, flat_sheet, holding, weight};
use crate::flex::energy::balance::HeldMesh;
use crate::flex::energy::exact::ExactSprings;

/// The length of sheet that lies held on the table behind its edge, metres.
const ON_THE_TABLE: f64 = 0.030;

/// A sheet `width` wide of bending stiffness `d` with `overhang` beyond the
/// table's edge, on a mesh of `edge`, all in metres and N·m.
#[derive(Debug, Clone, Copy)]
struct Hanging {
    width: f64,
    overhang: f64,
    d: f64,
    edge: f64,
    /// The stretch stiffness of the paper is multiplied by this.
    stretch: f64,
}

/// What the mesh of a [`Hanging`] sheet did in balance.
struct Hung {
    points: usize,
    /// The mean drop of the points of the free edge, metres.
    drop: f64,
    /// The drop of the middle of the free edge, where the owner reads it.
    middle: f64,
    /// The same by the stiffness matrix of the build, with small angles.
    linear: f64,
    factors: usize,
    seconds: f64,
}

impl Hung {
    /// The bending stiffness that the mesh shows with small angles, as a
    /// share of the `d` it was built with: the beam formula's drop over the
    /// drop of the stiffness matrix.
    fn stiffness_shown(&self, hanging: &Hanging) -> f64 {
        beam_sag(WEIGHT_80, hanging.overhang, hanging.d) / self.linear
    }
}

impl Hanging {
    /// `None` if the mesh finds no balance.
    fn hang(self) -> Option<Hung> {
        let mesh = flat_sheet(ON_THE_TABLE, self.overhang, self.width, self.d, self.edge);
        let held = holding(&mesh, |x| x.x <= 1e-9);
        let (rest, load) = (mesh.rest(), weight(&mesh));
        let end: Vec<usize> = (0..rest.len()).filter(|&i| rest[i].x > self.overhang - 1e-9).collect();
        let middle = end
            .iter()
            .copied()
            .min_by(|&a, &b| (rest[a].z - self.width / 2.0).abs().total_cmp(&(rest[b].z - self.width / 2.0).abs()))
            .expect("a free edge");
        let linear = Flexibility::held(&mesh.stiffness, &mesh.masses(), &held).expect("held").deflection(&load);
        let springs = ExactSprings::new(&mesh.springs).expect("one layer").with_stretch_times(self.stretch);
        let held = HeldMesh::new(&springs, held);
        let clock = Instant::now();
        let balance = held.balance(&held.unloaded(), &load).ok()?;
        let mean = |y: &dyn Fn(usize) -> f64| -end.iter().map(|&i| y(i)).sum::<f64>() / end.len() as f64;
        Some(Hung {
            points: rest.len(),
            drop: mean(&|i| balance.shape()[i].y),
            middle: -balance.shape()[middle].y,
            linear: mean(&|i| linear[i].y),
            factors: balance.factors,
            seconds: clock.elapsed().as_secs_f64(),
        })
    }
}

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

// ---------------------------------------------------------------------------
// The targets of D105 for the hanging sheet.
//
// The elastica. A strip that cannot stretch, held level at one end, hanging
// under its own weight `w` per length, with `θ(s)` its angle below level at
// the length `s` from the hold: the moment at `s` balances the weight of the
// part beyond it, `D θ''(s) = −w (L − s) cos θ`, `θ(0) = 0`, `θ'(L) = 0`
// (the heavy elastica; Rohde, "Large deflections of a cantilever beam with
// uniformly distributed load", Quarterly of Applied Mathematics 11 (1953),
// 337 to 338, is the usual reference for the problem). The number here
// comes from `HangingSheet`, which shoots on `θ'(0)` with Runge-Kutta steps
// and is itself checked against the beam formula and the balance of moments.
//
// Which `D`. `D` is the stiffness of a narrow strip, whose cross-section is
// free to curl the other way. A sheet that is wide against `√(R t)` (`R` the
// radius of its bend, `t` its thickness) cannot curl so and bends as a
// cylinder, with the stiffness of a plate, `D / (1 − ν²)` (Timoshenko and
// Woinowsky-Krieger, "Theory of Plates and Shells", article 1; the change
// from one to the other with `b² / (R t)` is Searle's, "Experimental
// Elasticity", 1908, and Ashwell's, J. R. Aeronaut. Soc. 54, 1950). The mesh
// has a Poisson's ratio of 1/3 (D47), so its wide sheet is stiffer than its
// strip by 9/8. For paper 0.1 mm thick bent to a radius of 90 mm, `√(R t)`
// is 3 mm: a strip of 2 mm is narrow, the owner's sheet of 210 mm is wide.

/// Poisson's ratio of the mesh of hinges (D47).
const MESH_POISSON: f64 = 1.0 / 3.0;

/// The drop of the free edge over the elastica's, less one.
fn off_the_elastica(hanging: Hanging, d_of_the_elastica: f64) -> f64 {
    let hung = hanging.hang().expect("a balance");
    hung.drop / HangingSheet::new(WEIGHT_80, hanging.overhang, d_of_the_elastica).drop() - 1.0
}

/// A strip narrower than its curl hangs as the elastica (see above) with
/// the bending stiffness that the same mesh shows with small angles.
///
/// The mesh of a narrow strip is not the strip: with small angles it is off
/// the beam formula by up to 7 %, by how many triangles lie across it, and
/// with exact angles it is off the elastica with `D` by as much. That
/// scatter does not shrink as the mesh gets finer; it is a weakness of the
/// mesh and says nothing about the solver. What the solver adds is the step
/// from small angles to exact ones. So the test takes the stiffness from
/// the mesh itself, as the beam formula reads it off the stiffness matrix,
/// and holds the exact drop against the elastica with that stiffness, on
/// meshes with 3, 4, 5 and 6 triangles across.
///
/// Two cases: a quarter of the long side over the edge with the `D` the
/// owner's sheet read there (the elastica drops 15.0 of 74 mm), and half of
/// it with the `D` of his other reading (98 of 148.5 mm, the free end 70°
/// below level).
#[test]
fn a_narrow_hanging_strip_follows_the_elastica_of_its_meshs_stiffness() {
    for (overhang, d, meshes) in [(0.074, 1.9e-4, &[3, 4, 5, 6][..]), (0.1485, 3.0e-4, &[4, 5][..])] {
        for &across in meshes {
            let strip = Hanging { width: 0.002, overhang, d, edge: 0.002 / f64::from(across), stretch: 1.0 };
            let hung = strip.hang().expect("a balance");
            let elastica = HangingSheet::new(WEIGHT_80, overhang, d * hung.stiffness_shown(&strip)).drop();
            let off = hung.drop / elastica - 1.0;
            assert!(off.abs() < 0.01, "{overhang} m over the edge, {across} triangles across: {off:+.4}");
        }
    }
}

/// The owner's hanging sheet, the whole width of 210 mm over the table's
/// edge, hangs as the elastica with the stiffness of a plate (see above),
/// nearer to it as the mesh gets finer, and not as the elastica with `D`.
///
/// A quarter of the long side (74 mm) with `D` = 1.9·10⁻⁴ N·m: the plate's
/// elastica drops 13.4 mm, the strip's 15.0 mm. The mesh drops 14.28, 14.03,
/// 13.90 and 13.74 mm at 6, 4, 3 and 2 mm: +6.6 %, +4.7 %, +3.8 % and
/// +2.6 % off the plate's. Half of the long side (148.5 mm, a drop of
/// 110 mm) at 6 mm: −0.2 %.
///
/// So the "within 4 % of the elastica at 6 mm" of the bending experiments
/// (14.3 against 15.0 mm) was a mesh on its way past the strip's elastica,
/// not a mesh that had arrived.
///
/// The owner read "about 1.5 cm" at 74 mm, which the page of measurements
/// takes as 13 to 17 mm; `D` = 1.9·10⁻⁴ N·m is his reading turned into a
/// stiffness with the strip's elastica. That the mesh with that `D` drops
/// inside his reading is therefore a check of consistency and no target
/// met: it says that the mesh and the strip's elastica lie less than 13 %
/// apart.
#[test]
fn a_wide_hanging_sheet_follows_the_elastica_of_a_plate() {
    let plate = |d: f64| d / (1.0 - MESH_POISSON * MESH_POISSON);
    let d = 1.9e-4;
    let quarter = |edge: f64| Hanging { width: 0.210, overhang: 0.074, d, edge, stretch: 1.0 };
    let elastica = |d: f64| HangingSheet::new(WEIGHT_80, 0.074, d).drop();
    let read = quarter(0.003).hang().expect("a balance").drop;
    let (coarse, fine) = (off_the_elastica(quarter(0.006), plate(d)), read / elastica(plate(d)) - 1.0);
    assert!(fine.abs() < 0.05, "a quarter over the edge: {fine:+.4} off the plate's elastica");
    assert!(fine.abs() < coarse.abs(), "{fine:+.4} on the finer mesh, {coarse:+.4} on the coarser");
    let strips = read / elastica(d) - 1.0;
    assert!(strips < -0.05, "and {strips:+.4} off the strip's elastica");
    assert!((0.013..=0.017).contains(&read), "his reading gave this `D`, and the mesh with it drops {read} m");
    let half = Hanging { width: 0.210, overhang: 0.1485, d, edge: 0.006, stretch: 1.0 };
    let off = off_the_elastica(half, plate(d));
    assert!(off.abs() < 0.02, "half over the edge: {off:+.4} off the plate's elastica");
}
