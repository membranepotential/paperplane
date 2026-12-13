//! A blank A4 sheet of the program's paper, held level at a corner or at the
//! middle of a short edge, under a share of its own weight, on the mesh with
//! exact angles (D105). A share below 1 stands for air that carries part of
//! the weight. No measurement and no closed form exists for this case; it is
//! the case in which paper must bend in one direction only, and the one that
//! a method for bending inside a part is tested on (D106).

use super::*;
use paper_flight::flex::targets::held::*;

/// The held sheet by hold, mesh edge, stretch stiffness and load: the mesh
/// with exact angles beside the mesh with small angles.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_held_sheet_by_mesh_and_load() {
    let mut cases = Vec::new();
    for hold in Hold::BOTH {
        for (edge, stretch) in [(0.012, 1.0), (0.012, 4.0), (0.012, 0.25), (0.008, 1.0), (0.006, 1.0), (0.004, 1.0)] {
            cases.push((hold, edge, stretch));
        }
    }
    println!(
        "hold | edge mm | E·t × | points | share of the weight | moved mm | slope ° | two-way sr | linear: moved mm | slope ° | two-way sr | factors"
    );
    // A row is printed as soon as it is known: the finest meshes take minutes.
    on_many_cores(cases, |(hold, edge, stretch)| {
        let sheet = HeldSheet::new(hold, edge);
        let head = format!("{hold:?} | {:.0} | {stretch} | {}", edge * 1e3, sheet.mesh.rest().len());
        for (share, balance) in SHARES.iter().zip(sheet.reference(&SHARES, stretch)) {
            let linear = bend_of(&sheet.mesh, &sheet.linear(*share));
            match balance {
                Ok(balance) => {
                    let bend = bend_of(&sheet.mesh, balance.shape());
                    println!(
                        "{head} | {share} | {:.1} | {:.1} | {:.4} | {:.1} | {:.1} | {:.4} | {}",
                        bend.moved * 1e3,
                        bend.slope,
                        bend.two_way,
                        linear.moved * 1e3,
                        linear.slope,
                        linear.two_way,
                        balance.factors
                    );
                }
                Err(why) => println!("{head} | {share} | {why:?}"),
            }
        }
    });
}
