//! Experiment E2 (`docs/flight/next-model.md`, open question 3): candidate
//! 1 of D106 and the test that D106 set for a method before it was run.
//!
//! **The candidate.** The coupled shapes of [`coupled`](super::coupled)
//! with two more shapes in their set: balanced shapes of the mesh with exact
//! angles. For the dart in the air these are its shapes under the air's
//! load at release (25 m/s, the hardest throw of the throw screen) and in
//! the glide. A held sheet and a held dart have no release and no glide.
//! There the two shapes are the exact shapes of the same case under the
//! largest load of the test and under a light one: for the sheet the load
//! at which it slopes by 30° and a tenth of it, for the coin the dart with
//! the coin at place A and under its own weight.
//!
//! Of an exact shape the set takes its [`bending_part`]: the shape with
//! small angles that has the same hinge turns and strains. The sliding in
//! the paper's plane that goes with a large bend is worked out by the
//! coupling.
//!
//! **The test** (D106): within 15 % of the reference of D105 on a blank
//! sheet held at a corner and at an edge up to 30° of slope, on the coin on
//! the wing, and on the dart under the air's load at release; and a flight
//! that costs at most 0.25 s of computing per second, natively. The
//! reference is solved on the same mesh as the candidate's shapes, the
//! 12 mm of the program, so the test measures the method and not the mesh.
//!
//! **The first run** (2026-12-11, before review R23) took of each exact
//! shape only what the 48 lowest modes hold of it. That cut made the
//! candidate 22 % to 52 % too stiff on a held sheet from 10° of slope, and
//! the run counted rows beyond 30°. The review found both;
//! `docs/flight/next-model.md` has the two results side by side.

use std::time::Instant;

use super::coupled::{Coupled, bending_part, displacement_of, linear_sizes, with_shapes, work_on};
use super::exact_coin::{BOOKS, CoinCase};
use super::held::{HeldSheet, Hold, SHARES, bend_of};
use super::release_load::{ReleasedDart, SPEEDS};
use super::*;
use crate::flex::energy::balance::Balance;
use crate::flex::energy::exact::ExactSprings;
use crate::flex::run::{ExtraSpring, with_extra_spring};

/// D106: a method must lie within this of the reference.
const WITHIN: f64 = 0.15;

/// D106: seconds of computing that a second of flight may cost, natively.
const BUDGET: f64 = 0.25;

/// The bending shapes of the program, to which the candidate adds two.
const BASE_SHAPES: usize = 8;

/// The slope up to which D106 tests a held sheet, degrees.
const SLOPE: f64 = 30.0;

/// One comparison with the reference.
struct Row {
    case: String,
    /// What is compared, with its unit.
    what: &'static str,
    reference: f64,
    /// The program's bending shapes, each on its own spring.
    linear: f64,
    /// The same shapes with the coupling, without the two further shapes.
    coupled: f64,
    candidate: f64,
    /// Inside the range that D106 tests. A row beyond it is printed and not
    /// counted.
    counted: bool,
}

impl Row {
    fn off(&self) -> f64 {
        self.candidate / self.reference - 1.0
    }

    fn line(&self) -> String {
        let off = |value: f64| format!("{value:.2} ({:+.0} %)", (value / self.reference - 1.0) * 100.0);
        format!(
            "{}{} | {} | {:.2} | {} | {} | {}",
            self.case,
            if self.counted { "" } else { " (beyond the range of the test, not counted)" },
            self.what,
            self.reference,
            off(self.linear),
            off(self.coupled),
            off(self.candidate)
        )
    }
}

/// The three sets of shapes of one case: the program's, the same coupled,
/// and the candidate's.
struct Sets {
    base: Coupled,
    candidate: Coupled,
}

impl Sets {
    /// `exact` are the displacements of the two exact shapes of the case.
    fn new(mesh: &MeshModel, flexibility: &Flexibility, exact: [&[DVec3]; 2]) -> Sets {
        let masses = mesh.masses();
        let springs = ExactSprings::new(&mesh.springs).expect("loose layers");
        let base = lowest_modes(flexibility, &mesh.stiffness, BASE_SHAPES);
        let extra = exact.map(|moved| bending_part(mesh, flexibility, moved));
        let shapes = with_shapes(&mesh.stiffness, &masses, &base, &extra);
        assert_eq!(shapes.len(), BASE_SHAPES + 2, "both exact shapes add to the set");
        Sets { base: Coupled::new(&springs, flexibility, base), candidate: Coupled::new(&springs, flexibility, shapes) }
    }

    /// The displacement under `load` by the program's shapes, by the same
    /// coupled, and by the candidate.
    fn moved(&self, load: &[DVec3]) -> [Vec<DVec3>; 3] {
        let coupled = |set: &Coupled| set.displacement(&set.balance(&work_on(set.shapes(), load)));
        let shapes = self.base.shapes();
        let linear = displacement_of(shapes, &linear_sizes(shapes, &work_on(shapes, load)));
        [linear, coupled(&self.base), coupled(&self.candidate)]
    }
}

/// The share of its weight under which the reference of `sheet` slopes by
/// [`SLOPE`], found between two of [`SHARES`] by halving eight times, and
/// the balance there. It slopes by at most [`SLOPE`].
fn at_the_slope(sheet: &HeldSheet) -> (f64, Balance) {
    let at = |share: f64| sheet.reference(&[share], 1.0).swap_remove(0).expect("a balance");
    let slope = |balance: &Balance| bend_of(&sheet.mesh, balance.shape()).slope;
    let above =
        SHARES.iter().position(|&share| slope(&at(share)) > SLOPE).expect("the shares pass the slope of the test");
    let (mut low, mut high) = (SHARES[above - 1], SHARES[above]);
    let mut found = at(low);
    for _ in 0..8 {
        let middle = (low * high).sqrt();
        let balance = at(middle);
        if slope(&balance) > SLOPE {
            high = middle;
        } else {
            (low, found) = (middle, balance);
        }
    }
    (low, found)
}

/// The sheet held at `hold`: the furthest that a point moves, mm, under the
/// shares of its weight up to the one at which the reference slopes by
/// [`SLOPE`], which D106 tests, and under the next share beyond it, which
/// is printed and not counted.
fn held_sheet(hold: Hold) -> Vec<Row> {
    let sheet = HeldSheet::new(hold, MESH_EDGE);
    let rest = sheet.mesh.rest();
    let moved = |balance: &Balance| -> Vec<DVec3> { balance.shape().iter().zip(&rest).map(|(x, r)| *x - *r).collect() };
    let (full, at_full) = at_the_slope(&sheet);
    let light = sheet.reference(&[full / 10.0], 1.0).swap_remove(0).expect("a balance");
    let flexibility = Flexibility::held(&sheet.mesh.stiffness, &sheet.mesh.masses(), &sheet.held).expect("held");
    let sets = Sets::new(&sheet.mesh, &flexibility, [&moved(&at_full), &moved(&light)]);
    let furthest = |moved: &[DVec3]| moved.iter().map(|u| u.length()).fold(0.0, f64::max) * 1e3;
    let inside = SHARES.iter().copied().filter(|&share| share < full);
    let beyond = SHARES.iter().copied().find(|&share| share > full);
    let shares: Vec<f64> = inside.chain([full]).chain(beyond).collect();
    let reference = sheet.reference(&shares, 1.0);
    shares
        .iter()
        .zip(reference)
        .map(|(&share, exact)| {
            let exact = exact.expect("a balance");
            let [linear, coupled, candidate] = sets.moved(&sheet.load(share)).map(|u| furthest(&u));
            let slope = bend_of(&sheet.mesh, exact.shape()).slope;
            Row {
                case: format!("sheet held at {hold:?}, {share:.4} of its weight, slope {slope:.0}°"),
                what: "furthest point moves, mm",
                reference: furthest(&moved(&exact)),
                linear,
                coupled,
                candidate,
                counted: share <= full,
            }
        })
        .collect()
}

/// The coin on the wing of the dart between two books (experiment 2 of the
/// measurements), the program's paper: the drop at place A and at place B,
/// mm. The two exact shapes are the dart under its own weight and with the
/// coin at place A.
fn coin() -> Vec<Row> {
    let case = CoinCase::new(StiffnessParams::default(), MESH_EDGE, BOOKS);
    let mesh = &case.dart.mesh;
    let rest = mesh.rest();
    let springs = ExactSprings::new(&mesh.springs).expect("loose layers");
    let held = crate::flex::energy::balance::HeldMesh::new(&springs, case.held.clone());
    let places = [("A", case.place_a()), ("B", case.place_b())];
    let own = held.balance(&held.unloaded(), &case.own).expect("a balance under its own weight");
    let moved = |shape: &[DVec3]| -> Vec<DVec3> { shape.iter().zip(&rest).map(|(x, r)| *x - *r).collect() };
    let loaded: Vec<Vec<DVec3>> = places
        .iter()
        .map(|(_, (coin, _))| {
            moved(held.balance(&own, &case.with_coin(*coin)).expect("a balance with the coin").shape())
        })
        .collect();
    let flexibility = Flexibility::held(&mesh.stiffness, &mesh.masses(), &case.held).expect("held");
    let sets = Sets::new(mesh, &flexibility, [&loaded[0], &moved(own.shape())]);
    let before = sets.moved(&case.own);
    places
        .iter()
        .zip(&loaded)
        .map(|((name, (coin, read)), exact)| {
            let after = sets.moved(&case.with_coin(*coin));
            let [linear, coupled, candidate] = [0, 1, 2].map(|k| case.drop(&before[k], &after[k], *read) * 1e3);
            Row {
                case: format!("coin at place {name}, dart between two books"),
                what: "drop of the reading point, mm",
                reference: case.drop(&moved(own.shape()), exact, *read) * 1e3,
                linear,
                coupled,
                candidate,
                counted: true,
            }
        })
        .collect()
}

/// The shapes of the candidate for the owner's dart in the air, and the
/// rows of the dart under the air's load at release: the largest turn of a
/// part, degrees.
fn dart_at_release(dart: &ReleasedDart) -> (Sets, Vec<Row>) {
    let mut loads: Vec<Vec<DVec3>> = SPEEDS.iter().map(|&speed| dart.load_at_release(speed)).collect();
    let exact: Vec<_> = dart.reference(&loads).into_iter().map(|b| b.expect("a balance").moved).collect();
    loads.push(dart.load_in_the_glide());
    let glide = dart.reference(&loads[SPEEDS.len()..]).swap_remove(0).expect("a balance in the glide").moved;
    let sets = Sets::new(&dart.mesh, &dart.flexibility, [&exact[SPEEDS.len() - 1], &glide]);
    let rows = SPEEDS
        .iter()
        .zip(&loads)
        .zip(&exact)
        .map(|((speed, load), exact)| {
            let [linear, coupled, candidate] = sets.moved(load).map(|u| dart.turn(&u));
            Row {
                case: format!("the owner's dart under the air at release, {speed} m/s"),
                what: "largest turn of a part, °",
                reference: dart.turn(exact),
                linear,
                coupled,
                candidate,
                counted: true,
            }
        })
        .collect();
    (sets, rows)
}

/// What a second of a bending flight of the program costs on the rented
/// machine when nothing else runs on it, seconds of computing (measured by
/// the main session before this round, on the machine of that hour). The
/// machine is shared, so a cost measured here counts only against the
/// program's bending flight measured in the same job; this number turns
/// that ratio into seconds.
const BENDING_ON_A_QUIET_MACHINE: f64 = 0.083;

/// Seconds of computing per second of flight of the owner's throw at
/// `speed`, three times in turn: the stiff model, the program's bending
/// shapes, and the candidate's shapes with their coupling.
fn costs(dart: &ReleasedDart, candidate: Coupled, speed: f64) -> [[f64; 3]; 3] {
    let throw = ReleasedDart::throw(speed);
    let flown = |mut flight: Simulation| {
        let clock = Instant::now();
        while flight.advance().is_none() && flight.time() < 12.0 {}
        clock.elapsed().as_secs_f64() / flight.time()
    };
    let fly = |flex: &Arc<FlexModel>| {
        flown(
            Simulation::flexible(flex.clone(), throw, Environment::default(), AeroParams::default()).expect("a flight"),
        )
    };
    let stiff = || Simulation::new(dart.model().clone(), throw, Environment::default(), AeroParams::default());
    let bending = Arc::new(dart.flex(BASE_SHAPES));
    let flex = Arc::new(dart.flex_of_shapes(candidate.shapes().to_vec()));
    let candidate = std::rc::Rc::new(candidate);
    [0, 1, 2].map(|_| {
        let (force, balance) = (candidate.clone(), candidate.clone());
        let spring = ExtraSpring {
            force: Box::new(move |sizes| force.stretch_force(sizes)),
            balance: Box::new(move |work| balance.balance(work)),
        };
        [flown(stiff().expect("a flight")), fly(&bending), with_extra_spring(spring, || fly(&flex))]
    })
}

/// The test of D106 on candidate 1. One row fails, and the candidate stops
/// here: no shape and no factor is added to make it pass.
///
/// Run on 2026-12-11 after review R23, error against the reference:
///
/// - The sheet held at a corner, at 2°, 5°, 10°, 20° and 30° of slope: 0 %,
///   0 %, +1 %, +7 % and **+16 %** (169.7 against 146.9 mm). Beyond the
///   range, at 42°: +32 %. The same shapes without the two exact ones: −9 %,
///   −15 %, −25 %, −40 %, −48 % and −54 %.
/// - The sheet held at an edge, at 1°, 2°, 5°, 9°, 21° and 30°: 0 %, 0 %,
///   0 %, 0 %, +7 % and +13 %. Beyond the range, at 37°: +21 % (without:
///   −2 %, −10 %, −22 %, −37 %, −57 %, −63 % and −67 %).
/// - The coin: −9 % at place A (25.3 against 27.7 mm), +5 % at place B
///   (without: −32 % and −6 %).
/// - The dart at release at 10, 15, 20 and 25 m/s: −1 %, +2 %, +4 % and
///   +6 %, the same as without the two exact shapes.
/// - Cost: 1.77, 1.75 and 1.77 times the program's bending flight (0.150
///   against 0.085 s per second of flight, stiff 0.023 s), so 0.147 s. The
///   two further shapes of the dart in the air swing at 1.0 and 7.9 kHz.
///
/// So 1 of 17 rows fails, at the end of the range and too soft: the
/// coupling holds the energy of stretching to the fourth power of the bend
/// and no further, and the error grows with the slope on both sheets (+7 %
/// at 20°, +13 % and +16 % at 30°, +21 % and +32 % beyond). The failing row
/// lies on the bound: 15.5 % here, and 14.7 % when the two shapes of the
/// sheet are the exact displacements across the sheet instead of their
/// [`bending_part`].
#[test]
#[ignore = "fails: 1 of 17 rows outside 15 % (sheet held at a corner at 30° of slope: +16 %, too soft)"]
fn candidate_1_of_d106_passes_the_test_set_for_a_method() {
    let dart = ReleasedDart::owners();
    let (sets, at_release) = dart_at_release(&dart);
    let mut rows: Vec<Row> = Hold::BOTH.into_iter().flat_map(held_sheet).collect();
    rows.extend(coin());
    rows.extend(at_release);
    println!("case | what | reference | {BASE_SHAPES} shapes of the program | the same, coupled | candidate");
    rows.iter().for_each(|row| println!("{}", row.line()));
    let hertz: Vec<String> = sets.candidate.shapes().iter().map(|mode| format!("{:.0}", mode.frequency())).collect();
    println!("the candidate's shapes for the dart in the air swing at {} Hz", hertz.join(", "));
    let costs = costs(&dart, sets.candidate, 10.0);
    for [stiff, bending, candidate] in costs {
        println!(
            "computing per second of flight: stiff {stiff:.3} s, {BASE_SHAPES} shapes of the program {bending:.3} s, candidate {candidate:.3} s, {:.2} times the program's",
            candidate / bending
        );
    }
    let mut ratios = costs.map(|[_, bending, candidate]| candidate / bending);
    ratios.sort_by(f64::total_cmp);
    let cost = ratios[1] * BENDING_ON_A_QUIET_MACHINE;
    println!("the candidate on a quiet machine: {cost:.3} s per second of flight (the middle ratio of three)");
    let counted: Vec<&Row> = rows.iter().filter(|row| row.counted).collect();
    let failed: Vec<String> = counted
        .iter()
        .filter(|row| row.off().abs() > WITHIN)
        .map(|row| format!("{}: too {}", row.line(), if row.off() > 0.0 { "soft" } else { "stiff" }))
        .collect();
    assert!(
        failed.is_empty(),
        "{} of {} rows lie outside {WITHIN}:\n{}",
        failed.len(),
        counted.len(),
        failed.join("\n")
    );
    assert!(cost <= BUDGET, "a second of flight costs {cost} s");
}
