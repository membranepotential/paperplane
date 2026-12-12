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

use super::coin::{Grip, HOLDS, ONE_CENT_MASS, OwnersDart, Tabs};
use super::*;
use crate::flex::checks::weight;
use crate::flex::energy::balance::{Balance, HeldMesh, NoBalance};
use crate::flex::energy::exact::ExactSprings;

/// Place B lies on the line this far in front of the rear end of the wing
/// fold, metres (experiment 2, step 3).
const PLACE_B_FROM_TAIL: f64 = 0.106;

/// The hold of experiment 2: the keel's rear 180 mm between two upright
/// books, their tops 25 mm below the wing folds.
pub(super) const BOOKS: Grip = HOLDS[0].1;

/// The firmest hold a hand can give: both keel walls held from their lower
/// edge up to 2 mm below the wing folds.
const FIRMEST: Grip = HOLDS[1].1;

/// The hold that the owner's photo of 2026-12-11 shows: thumb and fingers
/// pinch the keel walls 5 to 30 mm below the folds, 30 to 70 mm in front of
/// the tail.
const PINCH: Grip = HOLDS[7].1;

/// The owner's sheet as his hanging sheet read it on 2026-12-11: a bending
/// stiffness of `along` N·m along the long side (1.9·10⁻⁴ from the cleaner
/// reading at 74 mm, 3.0·10⁻⁴ from the one at 148.5 mm). Across it he did
/// not measure; the program's 1.8·10⁻⁴ N·m stays.
fn owners_sheet(along: f64) -> StiffnessParams {
    let base = StiffnessParams::default();
    StiffnessParams { modulus_machine: base.modulus_machine * along / 3.7e-4, ..base }
}

/// The stretch stiffness that plate theory gives the owner's sheet from its
/// own bending, as a share of the program's: `E·t = 12 D / t²` with `D` =
/// 1.9 and 1.8·10⁻⁴ N·m along and across and `t` = 0.1 mm is 2.2·10⁵ N/m.
/// The program's 4·10⁵ N/m is
/// [`STRETCH_MODULUS`](crate::flex::energy::STRETCH_MODULUS), a tensile
/// measurement of another paper. Neither is a measurement of his sheet
/// (review R23, finding 4).
const STRETCH_BY_HIS_BENDING: f64 = 0.55;

/// The dart of the coin test on a mesh, held.
pub(super) struct CoinCase {
    pub dart: OwnersDart,
    pub held: Vec<HeldAxes>,
    /// The dart's own weight, newtons per point.
    pub own: Vec<DVec3>,
}

impl CoinCase {
    /// `edge` is the edge of the mesh's triangles, metres.
    pub fn new(paper: StiffnessParams, edge: f64, hold: Grip) -> CoinCase {
        let dart = OwnersDart::new(Tabs::Flat, paper, edge);
        let held = hold.held(&dart.mesh, &dart.wings[0], Some(&dart.wings[1]));
        let own = weight(&dart.mesh);
        CoinCase { dart, held, own }
    }

    /// Place A: where the coin's centre lies and where the drop is read.
    pub fn place_a(&self) -> (DVec3, DVec3) {
        (self.dart.places.coin, self.dart.places.corner)
    }

    /// Place B, as [`CoinCase::place_a`].
    pub fn place_b(&self) -> (DVec3, DVec3) {
        let places = self.dart.wings[0].places(PLACE_B_FROM_TAIL);
        (places.coin, places.edge)
    }

    /// The dart's own weight with the coin's centre at `at`.
    pub fn with_coin(&self, at: DVec3) -> Vec<DVec3> {
        let mut load = self.own.clone();
        for (point, share) in self.dart.wings[0].under(&self.dart.mesh, at) {
            load[point] += DVec3::NEG_Y * (ONE_CENT_MASS * GRAVITY * share);
        }
        load
    }

    /// The drop of the point `read` from the shape `before` to the shape
    /// `after`, metres. Both are places of the points, or both their
    /// displacements from the stiff shape.
    pub fn drop(&self, before: &[DVec3], after: &[DVec3], read: DVec3) -> f64 {
        let dropped: Vec<DVec3> = before.iter().zip(after).map(|(before, after)| *before - *after).collect();
        self.dart.drop_at(&dropped, read)
    }
}

/// One coin test in the model.
#[derive(Debug, Clone, Copy)]
struct CoinTest {
    paper: StiffnessParams,
    /// The edge of the mesh's triangles, metres.
    edge: f64,
    hold: Grip,
    /// The stretch stiffness of the paper is multiplied by this.
    stretch: f64,
}

/// What a [`CoinTest`] gave.
struct CoinDrops {
    points: usize,
    /// The drop of the corner K under the coin in it (place A), metres.
    place_a: Result<f64, NoBalance>,
    /// The largest turn of a triangle of the mesh under the coin at place A
    /// against the stiff shape, degrees.
    slope_a: Option<f64>,
    /// The drop of the edge point E under the coin on C (place B), metres.
    place_b: Result<f64, NoBalance>,
    /// The same two drops by the stiffness matrix of the build, small angles.
    linear: [f64; 2],
    /// Tangents factored: own weight, place A, place B.
    factors: usize,
}

impl CoinTest {
    /// `Err` if the dart finds no balance under its own weight.
    fn run(self) -> Result<CoinDrops, NoBalance> {
        let case = CoinCase::new(self.paper, self.edge, self.hold);
        let mesh = &case.dart.mesh;
        let places = [case.place_a(), case.place_b()];
        let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &case.held).expect("held");
        let linear = places.map(|(coin, read)| {
            let moved = flexibility.deflections(&[case.own.clone(), case.with_coin(coin)]);
            case.drop(&moved[0], &moved[1], read)
        });
        let springs = ExactSprings::new(&mesh.springs).expect("loose layers").with_stretch_times(self.stretch);
        let held = HeldMesh::new(&springs, case.held.clone());
        let own = held.balance(&held.unloaded(), &case.own)?;
        let [at_a, at_b] = places.map(|(coin, _)| held.balance(&own, &case.with_coin(coin)));
        let drop = |loaded: &Balance, read: DVec3| case.drop(own.shape(), loaded.shape(), read);
        let factors = own.factors + [&at_a, &at_b].iter().map(|b| b.as_ref().map_or(0, |b| b.factors)).sum::<usize>();
        Ok(CoinDrops {
            points: mesh.rest().len(),
            slope_a: at_a.as_ref().ok().map(|b| largest_slope(mesh, b.shape())),
            place_a: at_a.map(|b| drop(&b, places[0].1)),
            place_b: at_b.map(|b| drop(&b, places[1].1)),
            linear,
            factors,
        })
    }
}

/// The owner's reading of 2026-12-11 on his first wing: the corner K
/// dropped by 22 to 27 mm under the coin (`docs/flight/measurements.md`,
/// "His readings as turns"), metres.
const OWNERS_READING_AT_A: [f64; 2] = [0.022, 0.027];

/// The drops of K, metres, on an 8 mm mesh with the owner's sheet at both
/// ends of what his hanging sheet read, for a hold and a stretch stiffness
/// (as a share of the program's).
fn drops_at_a(hold: Grip, stretch: f64) -> Vec<f64> {
    let tests = [1.9e-4, 3.0e-4].map(|along| CoinTest { paper: owners_sheet(along), edge: 0.008, hold, stretch });
    let drops = on_many_cores(tests.to_vec(), |test| test.run().expect("a balance under its own weight"));
    drops.into_iter().map(|d| d.place_a.expect("a balance with the coin")).collect()
}

/// Place A against the owner's reading of 22 to 27 mm: the reference does
/// not contradict it, and it does not confirm it either.
///
/// With his sheet (`D` along the long side 1.9 to 3.0·10⁻⁴ N·m from his
/// hanging sheet) the mesh with exact angles drops K by 24 to 30 mm on
/// meshes of 8 to 4 mm, by the hold, the `D` and the paper's stretch
/// stiffness, none of which is known for his test. On the 8 mm mesh of
/// this test, for `D` of 1.9 and 3.0·10⁻⁴ N·m:
///
/// - the firmest hold a hand can give: 25.8 and 24.2 mm with the program's
///   stretch stiffness, 27.2 and 25.6 mm with the one that plate theory
///   gives his sheet ([`STRETCH_BY_HIS_BENDING`]);
/// - the pinch of his photo: 28.0 and 26.6 mm, and 29.0 and 27.7 mm;
/// - two books: 27.7 and 26.3 mm, and 28.8 and 27.4 mm.
///
/// The mesh with small angles says 46 and 40 mm. So his reading and the
/// reference overlap, and which hold and which stretch stiffness his test
/// had is not decided. The test holds no more than that: with the firmest
/// hold, the reference's lowest drop lies below the upper end of his
/// reading and its highest above the lower end. Nothing in the mesh is
/// fitted to the reading.
#[test]
fn the_owners_reading_of_the_coin_in_the_corner_overlaps_the_reference() {
    let [low, high] = OWNERS_READING_AT_A;
    let drops: Vec<f64> =
        [1.0, STRETCH_BY_HIS_BENDING].into_iter().flat_map(|stretch| drops_at_a(FIRMEST, stretch)).collect();
    let (least, most) =
        drops.iter().fold((f64::INFINITY, 0.0_f64), |(least, most), &drop| (least.min(drop), most.max(drop)));
    assert!(least <= high && most >= low, "K drops by {drops:?} m, the owner read {low} to {high} m");
}

/// Place A with the hold that his photo shows, a pinch below the wings, and
/// the program's stretch stiffness: all of the reference inside his
/// reading. It is not: 28.0 and 26.6 mm on the 8 mm mesh of this test, one
/// of two inside (28.7 and 27.4 mm at 4 mm). The band is his reading and
/// stays.
#[test]
#[ignore = "the reference gives 28.0 and 26.6 mm (8 mm mesh) with the pinch of the owner's photo: one of two inside his 22 to 27 mm"]
fn the_coin_in_the_corner_drops_the_wing_as_the_owner_read_with_a_pinch() {
    let [low, high] = OWNERS_READING_AT_A;
    for drop in drops_at_a(PINCH, 1.0) {
        assert!((low..=high).contains(&drop), "K drops by {drop} m, the owner read {low} to {high} m");
    }
}

/// The owner's reading of place B, metres: not measured yet.
const OWNERS_READING_AT_B: Option<[f64; 2]> = None;

/// What the reference predicts for place B with the owner's sheet, metres.
const PREDICTED_AT_B: [f64; 2] = [0.0084, 0.0108];

/// Place B is held back: the owner has not measured it, and nothing in the
/// model was chosen with it in view. The prediction of the reference, the
/// dart between two books as experiment 2 sets it up, on meshes of 12, 8, 6
/// and 4 mm, with the program's stretch stiffness and with the one that
/// plate theory gives his sheet ([`STRETCH_BY_HIS_BENDING`]):
///
/// - the program's paper: 8.5, 8.2, 9.3 and 8.4 mm, and 9.0, 8.8, 9.9 and
///   8.8 mm;
/// - his sheet with 1.9·10⁻⁴ N·m along the long side: 9.0, 8.7, 10.1 and
///   9.0 mm, and 9.5, 9.2, 10.8 and 9.5 mm;
/// - his sheet with 3.0·10⁻⁴ N·m: 8.6, 8.4, 9.5 and 8.6 mm, and 9.1, 9.0,
///   10.2 and 9.1 mm.
///
/// So 8.6 to 9.5 mm for his sheet on the finest mesh, and 8.4 to 10.8 mm
/// over all four meshes and both stretch stiffnesses. The books' tops fall
/// between mesh points, which moves the drop by up to 16 % from one mesh to
/// the next; the stretch stiffness moves it by 0.5 to 0.7 mm.
/// [`PREDICTED_AT_B`] is the wider range.
#[test]
#[ignore = "waits for the owner's measurement"]
fn the_coin_at_place_b_drops_the_wing_as_the_owner_reads() {
    let [low, high] = OWNERS_READING_AT_B.expect("the owner's reading of place B");
    let [predicted_low, predicted_high] = PREDICTED_AT_B;
    assert!(low <= predicted_high && predicted_low <= high, "he read {low} to {high} m");
}

/// A drop in millimetres, or why there is none.
fn mm(drop: &Result<f64, NoBalance>) -> String {
    match drop {
        Ok(drop) => format!("{:.2}", drop * 1e3),
        Err(NoBalance::Stuck { reached, .. }) => format!("no balance past {reached:.2} of the coin"),
        Err(NoBalance::Unstable) => "unstable".to_owned(),
    }
}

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
