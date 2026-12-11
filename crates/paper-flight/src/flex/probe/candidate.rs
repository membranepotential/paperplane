//! Experiment E2 (`docs/flight/next-model.md`, open question 3): candidate
//! 1 of D106 and the test that D106 set for a method before it was run.
//!
//! **The candidate.** The coupled shapes of [`coupled`](super::coupled)
//! with two more shapes in their set: balanced shapes of the mesh with exact
//! angles. For the dart in the air these are its shapes under the air's
//! load at release (25 m/s, the hardest throw of the throw screen) and in
//! the glide. A held sheet and a held dart have no release and no glide;
//! there the two shapes are the exact shapes of the same case under its
//! full load and under a light one. That is the reading most in the
//! candidate's favour: it is given the shape of the very load it is then
//! tested on.
//!
//! Of an exact shape the set takes the part that bending modes can take
//! ([`bending_part`], from [`BENDING_MODES`] modes); the sliding in the
//! paper's plane that goes with a large bend is worked out by the coupling.
//!
//! **The test** (D106): within 15 % of the reference of D105 on a blank
//! sheet held at a corner and at an edge up to 30° of slope, on the coin on
//! the wing, and on the dart under the air's load at release; and a flight
//! that costs at most 0.25 s of computing per second, natively. The
//! reference is solved on the same mesh as the candidate's shapes, the
//! 12 mm of the program, so the test measures the method and not the mesh.

use std::time::Instant;

use super::coupled::{Coupled, bending_part, displacement_of, linear_sizes, with_shapes, work_on};
use super::exact_coin::{BOOKS, CoinCase};
use super::held::{HeldSheet, Hold, SHARES, bend_of};
use super::release_load::{ReleasedDart, SPEEDS};
use super::*;
use crate::flex::energy::exact::ExactSprings;
use crate::flex::run::{ExtraSpring, with_extra_spring};

/// D106: a method must lie within this of the reference.
const WITHIN: f64 = 0.15;

/// D106: seconds of computing that a second of flight may cost, natively.
const BUDGET: f64 = 0.25;

/// The bending shapes of the program, to which the candidate adds two.
const BASE_SHAPES: usize = 8;

/// The modes from which the bending part of an exact shape is taken.
const BENDING_MODES: usize = 48;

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
}

impl Row {
    fn off(&self) -> f64 {
        self.candidate / self.reference - 1.0
    }

    fn line(&self) -> String {
        let off = |value: f64| format!("{value:.2} ({:+.0} %)", (value / self.reference - 1.0) * 100.0);
        format!(
            "{} | {} | {:.2} | {} | {} | {}",
            self.case,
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
        let modes = lowest_modes(flexibility, &mesh.stiffness, BENDING_MODES);
        let base = &modes[..BASE_SHAPES];
        let extra = exact.map(|moved| bending_part(&masses, &modes, moved));
        let shapes = with_shapes(&mesh.stiffness, &masses, base, &extra);
        assert_eq!(shapes.len(), BASE_SHAPES + 2, "both exact shapes add to the set");
        Sets {
            base: Coupled::new(&springs, flexibility, base.to_vec()),
            candidate: Coupled::new(&springs, flexibility, shapes),
        }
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

/// The sheet held at `hold`, under each share of its weight up to the first
/// at which the reference slopes by [`SLOPE`]: the furthest that a point
/// moves, mm.
fn held_sheet(hold: Hold) -> Vec<Row> {
    let sheet = HeldSheet::new(hold, MESH_EDGE);
    let rest = sheet.mesh.rest();
    let reference: Vec<_> = sheet.reference(&SHARES, 1.0).into_iter().map(|b| b.expect("a balance")).collect();
    let full = reference
        .iter()
        .position(|b| bend_of(&sheet.mesh, b.shape()).slope >= SLOPE)
        .expect("the shares reach the slope of the test");
    // Three steps down the ladder of the shares is a tenth.
    let light = full.saturating_sub(3);
    let moved = |b: usize| -> Vec<DVec3> { reference[b].shape().iter().zip(&rest).map(|(x, r)| *x - *r).collect() };
    let flexibility = Flexibility::held(&sheet.mesh.stiffness, &sheet.mesh.masses(), &sheet.held).expect("held");
    let sets = Sets::new(&sheet.mesh, &flexibility, [&moved(full), &moved(light)]);
    let furthest = |moved: &[DVec3]| moved.iter().map(|u| u.length()).fold(0.0, f64::max) * 1e3;
    (0..=full)
        .map(|at| {
            let [linear, coupled, candidate] = sets.moved(&sheet.load(SHARES[at])).map(|u| furthest(&u));
            let slope = bend_of(&sheet.mesh, reference[at].shape()).slope;
            Row {
                case: format!("sheet held at {hold:?}, {} of its weight, slope {slope:.0}°", SHARES[at]),
                what: "furthest point moves, mm",
                reference: furthest(&moved(at)),
                linear,
                coupled,
                candidate,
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

/// The test of D106 on candidate 1. It fails, and the candidate stops here:
/// no shape and no factor is added to make it pass.
///
/// Run on 2026-12-11, error against the reference:
///
/// - The sheet held at a corner, at 2°, 5°, 10°, 20° and 42° of slope:
///   −1 %, −8 %, −22 %, −38 % and −52 %. The same shapes without the two
///   exact ones: −9 %, −15 %, −25 %, −40 % and −54 %.
/// - The sheet held at an edge, at 1°, 2°, 5°, 9°, 21° and 37°: −1 %, −1 %,
///   −4 %, −12 %, −33 % and −45 % (without: −2 %, −10 %, −22 %, −37 %,
///   −57 % and −67 %).
/// - The coin: −28 % at place A (20.0 against 27.7 mm), +4 % at place B.
/// - The dart at release at 10, 15, 20 and 25 m/s: −1 %, +2 %, +6 % and
///   +12 % (without: 0 %, +2 %, +4 % and +7 %).
/// - Cost: 1.17, 1.17 and 1.18 times the program's bending flight (0.100
///   against 0.086 s per second of flight, stiff 0.023 s), so 0.098 s.
///
/// So 6 of 17 rows fail, all of them too stiff and all at 10° of slope and
/// more; the dart at release, the coin at place B and the cost pass.
#[test]
#[ignore = "fails: 6 of 17 rows outside 15 % (held sheet from 10° of slope: -22 % to -52 %; coin at place A: -28 %)"]
fn candidate_1_of_d106_passes_the_test_set_for_a_method() {
    let dart = ReleasedDart::owners();
    let (sets, at_release) = dart_at_release(&dart);
    let mut rows: Vec<Row> = Hold::BOTH.into_iter().flat_map(held_sheet).collect();
    rows.extend(coin());
    rows.extend(at_release);
    println!("case | what | reference | {BASE_SHAPES} shapes of the program | the same, coupled | candidate");
    rows.iter().for_each(|row| println!("{}", row.line()));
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
    let failed: Vec<String> = rows.iter().filter(|row| row.off().abs() > WITHIN).map(Row::line).collect();
    assert!(failed.is_empty(), "{} of {} rows lie outside {WITHIN}:\n{}", failed.len(), rows.len(), failed.join("\n"));
    assert!(cost <= BUDGET, "a second of flight costs {cost} s");
}
