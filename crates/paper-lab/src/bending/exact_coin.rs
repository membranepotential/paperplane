//! The owner's coin test (`docs/flight/measurements.md`, experiment 2) on
//! the mesh with exact angles (D105): the classic dart right side up, held
//! at its keel, in balance under its own weight, then with a 1-cent coin on
//! a wing. Place A is the wing's rear corner K, which the owner loaded on
//! 2026-12-11; place B is the point C on the line 106 mm in front of the
//! tail, read at the edge E beside it, which he has not measured yet.
//!
//! A drop is that of the reading point against the keel's lowest point,
//! along the vertical, from the shape under the dart's own weight: what a
//! ruler beside the wing reads.

use super::*;
use paper_flight::flex::targets::coin::{Grip, HOLDS};
use paper_flight::flex::targets::exact_coin::*;

/// The hold of experiment 2: the keel's rear 180 mm between two upright
/// books, their tops 25 mm below the wing folds.
const BOOKS: Grip = HOLDS[0].1;

/// Both places by mesh edge, paper and hold for each of `stretches` (the
/// stretch stiffness as a share of the program's), beside the drops of the
/// mesh with small angles.
fn coin_table(stretches: &[f64]) {
    let papers = [
        ("owner's sheet, 1.9e-4 along", owners_sheet(1.9e-4)),
        ("owner's sheet, 3.0e-4 along", owners_sheet(3.0e-4)),
        ("program's paper", StiffnessParams::default()),
    ];
    let holds = [("pinch", PINCH), ("firmest", FIRMEST), ("books", BOOKS)];
    let mut cases = Vec::new();
    for edge in [0.012, 0.008, 0.006, 0.004] {
        for (paper_name, paper) in papers {
            for (hold_name, hold) in holds {
                for &stretch in stretches {
                    cases.push((paper_name, hold_name, CoinTest { paper, edge, hold, stretch }));
                }
            }
        }
    }
    let drops = on_many_cores(cases.clone(), |(_, _, test)| test.run());
    println!(
        "edge mm | paper | hold | E·t × | points | A: drop of K mm | A: linear mm | A: largest slope ° | B: drop of E mm | B: linear mm | factors"
    );
    for ((paper, hold, test), drops) in cases.iter().zip(drops) {
        let head = format!("{:.0} | {paper} | {hold} | {}", test.edge * 1e3, test.stretch);
        match drops {
            Ok(d) => println!(
                "{head} | {} | {} | {:.2} | {} | {} | {:.2} | {}",
                d.points,
                mm(&d.place_a),
                d.linear[0] * 1e3,
                d.slope_a.map_or("-".to_owned(), |s| format!("{s:.1}")),
                mm(&d.place_b),
                d.linear[1] * 1e3,
                d.factors
            ),
            Err(why) => println!("{head} | no balance under its own weight: {why:?}"),
        }
    }
}

/// The table behind the coin targets: the program's stretch stiffness, four
/// times and a quarter of it.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_coin_on_the_wing_by_mesh_paper_hold_and_stretch() {
    coin_table(&[1.0, 4.0, 0.25]);
}

/// The same table with the stretch stiffness that plate theory gives the
/// owner's sheet from its bending ([`STRETCH_BY_HIS_BENDING`]).
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_coin_on_the_wing_with_the_stretch_stiffness_of_his_bending() {
    coin_table(&[STRETCH_BY_HIS_BENDING]);
}

/// Review R23, finding 6: the coin at place A put on in 50 equal parts
/// ([`HeldMesh::balance_in_parts`]), where the solver with the coin in one
/// load reports no balance (the owner's sheet on the 12 mm mesh with the
/// firmest hold and between two books), and on cases beside them. Per case:
/// the drop of K with the coin in one load, with the coin put on in parts,
/// the parts that found no balance alone and were put on with the next
/// ones, and the three largest steps of the drop per part with the share of
/// the coin at which they end. A part without a jump moves K by about a
/// fiftieth of the drop.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_coin_in_the_corner_put_on_in_fiftieths() {
    const PARTS: usize = 50;
    let cases = vec![
        ("owner's sheet 1.9e-4, firmest, 12 mm", owners_sheet(1.9e-4), FIRMEST, 0.012),
        ("owner's sheet 1.9e-4, books, 12 mm", owners_sheet(1.9e-4), BOOKS, 0.012),
        ("owner's sheet 1.9e-4, firmest, 8 mm", owners_sheet(1.9e-4), FIRMEST, 0.008),
        ("owner's sheet 1.9e-4, firmest, 6 mm", owners_sheet(1.9e-4), FIRMEST, 0.006),
        ("program's paper, books, 12 mm (the reference of E2)", StiffnessParams::default(), BOOKS, 0.012),
    ];
    let rows = on_many_cores(cases, |(name, paper, hold, edge)| {
        let case = CoinCase::new(paper, edge, hold);
        let springs = ExactSprings::new(&case.dart.mesh.springs).expect("loose layers");
        let held = HeldMesh::new(&springs, case.held.clone());
        let own = held.balance(&held.unloaded(), &case.own).expect("a balance under its own weight");
        let (coin, read) = case.place_a();
        let full = case.with_coin(coin);
        let drop = |balance: &Balance| case.drop(own.shape(), balance.shape(), read);
        let at_once = held.balance(&own, &full).map(|balance| drop(&balance));
        // The share of the coin and the drop at every balance on the way.
        let mut way = vec![(0.0, 0.0)];
        let in_parts = held.balance_in_parts(&own, &full, PARTS, |share, balance| way.push((share, drop(balance))));
        let per_part = |pair: &[(f64, f64)]| (pair[1].1 - pair[0].1) / ((pair[1].0 - pair[0].0) * PARTS as f64);
        let over: Vec<String> = way
            .windows(2)
            .filter(|pair| (pair[1].0 - pair[0].0) * PARTS as f64 > 1.5)
            .map(|pair| format!("{:.2} to {:.2}", pair[0].0, pair[1].0))
            .collect();
        let mut steps: Vec<(f64, f64)> = way.windows(2).map(|pair| (per_part(pair), pair[1].0)).collect();
        steps.sort_by(|a, b| b.0.total_cmp(&a.0));
        let largest: Vec<String> =
            steps.iter().take(3).map(|(step, share)| format!("{:.2} mm at {share:.2}", step * 1e3)).collect();
        format!(
            "{name} | {} | {} | {} | {} | {:.2}",
            mm(&at_once),
            mm(&in_parts.map(|balance| drop(&balance))),
            if over.is_empty() { "none".to_owned() } else { over.join(", ") },
            largest.join(", "),
            way.last().expect("the start").1 * 1e3 / PARTS as f64
        )
    });
    println!(
        "case | in one load, mm | in {PARTS} parts, mm | parts stepped over | the largest steps of the drop per part | a fiftieth of the drop, mm"
    );
    rows.iter().for_each(|row| println!("{row}"));
}

/// The coin at place A put on in parts, the owner's sheet, 6 mm mesh: the
/// drop of K by the share of the coin's weight, for the pinch and the
/// firmest hold. It shows whether the wing gives way at some load.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_coin_in_the_corner_put_on_in_parts() {
    let shares = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.25, 1.5];
    let cases = vec![("pinch", PINCH, 1.0), ("firmest", FIRMEST, 1.0), ("firmest", FIRMEST, 4.0)];
    let rows = on_many_cores(cases, |(name, hold, stretch)| {
        let case = CoinCase::new(owners_sheet(1.9e-4), 0.006, hold);
        let springs = ExactSprings::new(&case.dart.mesh.springs).expect("loose layers").with_stretch_times(stretch);
        let held = HeldMesh::new(&springs, case.held.clone());
        let own = held.balance(&held.unloaded(), &case.own).expect("a balance under its own weight");
        let (coin, read) = case.place_a();
        let full = case.with_coin(coin);
        let mut last = own.clone();
        let mut row = format!("{name}, E·t × {stretch}");
        for share in shares {
            let load: Vec<DVec3> =
                case.own.iter().zip(&full).map(|(own, full)| *own + (*full - *own) * share).collect();
            match held.balance(&last, &load) {
                Ok(balance) => {
                    row += &format!(" | {:.2}", case.drop(own.shape(), balance.shape(), read) * 1e3);
                    last = balance;
                }
                Err(why) => {
                    row += &format!(" | {why:?}");
                    break;
                }
            }
        }
        row
    });
    println!("hold | drop of K in mm at {shares:?} of the coin");
    rows.iter().for_each(|row| println!("{row}"));
}

/// The rows of `measurements.md`, "How sharp each experiment is", on the
/// exact mesh: both places held between the books of experiment 2, by the
/// crease stiffness `κ`, by the paper's `D` and by where the books' tops
/// lie.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_predictions_for_the_coin_between_two_books() {
    let base = StiffnessParams::default();
    let paper = |crease: f64, machine: f64, cross: f64| StiffnessParams {
        crease_stiffness: crease,
        modulus_machine: base.modulus_machine * machine,
        modulus_cross: base.modulus_cross * cross,
        ..base
    };
    let books = |tops: f64, length: f64| Grip::Hand { below: [tops, f64::INFINITY], from_tail: [0.0, length] };
    let mut cases = Vec::new();
    for edge in [0.008, 0.004] {
        for crease in [0.015, 0.025, 0.045, 0.075] {
            for (name, machine, cross) in [
                ("program's paper", 1.0, 1.0),
                ("both × 0.81", 0.81, 0.81),
                ("both × 0.51", 0.51, 0.51),
                ("owner's sheet, 1.9e-4 along", 1.9 / 3.7, 1.0),
                ("owner's sheet, 1.69e-4 along (his quarter reading through a plate 9/8 as stiff)", 1.69 / 3.7, 1.0),
                ("owner's sheet, 3.0e-4 along", 3.0 / 3.7, 1.0),
            ] {
                let test = CoinTest { paper: paper(crease, machine, cross), edge, hold: BOOKS, stretch: 1.0 };
                cases.push((format!("κ {crease} N | {name} | books as in the steps | 1"), test));
            }
        }
        for (tops, length) in [(0.024, 0.18), (0.026, 0.18), (0.025, 0.15), (0.025, 0.22)] {
            let test = CoinTest { paper: base, edge, hold: books(tops, length), stretch: 1.0 };
            let hold = format!("tops {:.0} mm below the folds, books {:.0} mm long", tops * 1e3, length * 1e3);
            cases.push((format!("κ 0.015 N | program's paper | {hold} | 1"), test));
        }
    }
    let drops = on_many_cores(cases.clone(), |(_, test)| test.run());
    println!("edge mm | κ | paper | hold | E·t × | A: drop of K mm | A: slope ° | B: drop of E mm | A, B linear mm");
    for ((name, test), drops) in cases.iter().zip(drops) {
        match drops {
            Ok(d) => println!(
                "{:.0} | {name} | {} | {} | {} | {:.2}, {:.2}",
                test.edge * 1e3,
                mm(&d.place_a),
                d.slope_a.map_or("-".to_owned(), |s| format!("{s:.1}")),
                mm(&d.place_b),
                d.linear[0] * 1e3,
                d.linear[1] * 1e3
            ),
            Err(why) => println!("{:.0} | {name} | no balance under its own weight: {why:?}", test.edge * 1e3),
        }
    }
}
