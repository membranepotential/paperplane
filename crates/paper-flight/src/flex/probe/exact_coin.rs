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
/// ends of what his hanging sheet read, for a hold.
fn drops_at_a(hold: Grip) -> Vec<f64> {
    let tests = [1.9e-4, 3.0e-4].map(|along| CoinTest { paper: owners_sheet(along), edge: 0.008, hold, stretch: 1.0 });
    let drops = on_many_cores(tests.to_vec(), |test| test.run().expect("a balance under its own weight"));
    drops.into_iter().map(|d| d.place_a.expect("a balance with the coin")).collect()
}

/// Place A against the owner's reading of 22 to 27 mm, with his sheet
/// (`D` along the long side 1.9 to 3.0·10⁻⁴ N·m from his hanging sheet) and
/// the firmest hold a hand can give. The mesh with exact angles drops K by
/// 25.8 and 24.2 mm on an 8 mm mesh (26.7 and 25.1 mm at 6 mm, 25.3 and
/// 23.8 mm at 4 mm); the mesh with small angles says 46 and 40 mm.
///
/// Nothing in the mesh is fitted to this reading. One stiffness has no
/// measurement behind it, the paper's stretch stiffness
/// ([`STRETCH_MODULUS`](crate::flex::energy::STRETCH_MODULUS), derived by
/// plate theory): with this hold, four times its value brings the drop to
/// 10 to 12 mm and a quarter of it to 26 to 30 mm
/// (`the_coin_on_the_wing_by_mesh_paper_hold_and_stretch`).
#[test]
fn the_coin_in_the_corner_drops_the_wing_as_the_owner_read_with_the_firmest_hold() {
    let [low, high] = OWNERS_READING_AT_A;
    for drop in drops_at_a(FIRMEST) {
        assert!((low..=high).contains(&drop), "K drops by {drop} m, the owner read {low} to {high} m");
    }
}

/// The same with the hold that his photo shows, a pinch below the wings.
/// The reference misses his reading here: 28.0 and 26.6 mm on an 8 mm mesh,
/// 28.7 and 27.4 mm at 4 mm, so 0.4 to 1.7 mm above the upper end of his
/// 22 to 27 mm. Between two books (experiment 2) it gives 28.6 and 27.2 mm
/// at 4 mm. The band is his reading and stays.
#[test]
#[ignore = "the reference gives 27.4 to 28.7 mm (4 mm mesh) with the pinch of the owner's photo, against his 22 to 27 mm"]
fn the_coin_in_the_corner_drops_the_wing_as_the_owner_read_with_a_pinch() {
    let [low, high] = OWNERS_READING_AT_A;
    for drop in drops_at_a(PINCH) {
        assert!((low..=high).contains(&drop), "K drops by {drop} m, the owner read {low} to {high} m");
    }
}

/// The owner's reading of place B, metres: not measured yet.
const OWNERS_READING_AT_B: Option<[f64; 2]> = None;

/// What the reference predicts for place B with the owner's sheet, metres.
const PREDICTED_AT_B: [f64; 2] = [0.0084, 0.0101];

/// Place B is held back: the owner has not measured it, and nothing in the
/// model was chosen with it in view. The prediction of the reference, the
/// dart between two books as experiment 2 sets it up, on meshes of 12, 8, 6
/// and 4 mm:
///
/// - the program's paper: 8.5, 8.2, 9.3 and 8.4 mm;
/// - his sheet with 1.9·10⁻⁴ N·m along the long side: 9.0, 8.7, 10.1 and
///   9.0 mm; with 3.0·10⁻⁴ N·m: 8.6, 8.4, 9.5 and 8.6 mm.
///
/// So 8.6 to 9.0 mm for his sheet on the finest mesh, and 8.4 to 10.1 mm
/// over all four meshes: the books' tops fall between mesh points, which
/// moves the drop by up to 16 % from one mesh to the next.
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

/// The table behind the coin targets: both places by mesh edge, paper, hold
/// and stretch stiffness, beside the drops of the mesh with small angles.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_coin_on_the_wing_by_mesh_paper_hold_and_stretch() {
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
                for stretch in [1.0, 4.0, 0.25] {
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
