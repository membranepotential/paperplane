//! The measurements behind D60 and D61 (`docs/flight/flexible-plane.md`,
//! "How far the paper bends, checked") and the targets of the reference for
//! bending (D105). The probes print and assert nothing; they are ignored.
//! Run them with
//! `cargo test --release -p paper-flight --lib flex::probe -- --ignored --nocapture --test-threads 1`.
//! The targets of D105 in [`hanging`], [`held`] and [`exact_coin`] are
//! tests that assert and run with the others.
//!
//! The classic dart, loose layers, held in a flow at 5°: how far its wings
//! turn by the number of modes, against the full mesh and step 1; the first
//! moments of a hard throw; and three ways to couple the air to the modes,
//! compared by their air stiffness, air damping and the speed from which a
//! mode of the held dart grows.
//!
//! - [`release`]: the wing turn of the held dart by `κ` and by the number
//!   of modes, the balance at the release, and a hard throw.
//! - [`coin`]: the owner's measurement, the sag of a wing under a coin, and
//!   his reading of 2026-12-11, the drop of a wing's rear corner.
//! - [`sheet`]: the owner's hanging sheet, the heavy elastica that turns its
//!   drop into the paper's `D` (`docs/flight/measurements.md`).
//! - [`hanging`]: the hanging sheet on the mesh with exact angles, against
//!   the elastica of a strip and of a plate.
//! - [`held`]: a sheet held at a corner and at an edge, with exact angles.
//! - [`exact_coin`]: the coin on the wing with exact angles, against the
//!   owner's reading, and the prediction for the place he has not measured.
//! - [`coupled`]: bending shapes with the stretching they cause, an
//!   experiment (D106).
//! - [`release_load`]: the owner's dart under the air's load at release,
//!   with exact angles and with the bending shapes (experiment E3).
//! - [`candidate`]: candidate 1 of D106 against the test set for a method
//!   (experiment E2).
//! - [`coupling`]: three couplings of the air to the modes, and the hinge
//!   moment of the tab.
//! - [`chordwise`]: corrections by thin aerofoil theory for the bending
//!   inside a strip's chord.
//! - [`thrown_sheet`]: the owner's throws of a blank sheet on 2026-12-12,
//!   in numbers (`docs/flight/blank-sheet.md`).

mod candidate;
mod chordwise;
mod coin;
mod coupled;
mod coupling;
mod exact_coin;
mod hanging;
mod held;
mod release;
mod release_load;
mod sheet;
mod thrown_sheet;

use std::sync::Arc;

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DMat3, DQuat, DVec3};

use super::air::{Bend, LatticeChanges, ModeMotion, bent_load, closest_on_triangle};
use super::checks::{flex_of, preset, preset_mesh, spread};
use super::model::MeshModel;
use super::motion::Weighted;
use super::run::balance;
use super::*;
use crate::aero::{Flow, Terms};
use crate::lattice::PaperMotion;
use crate::linalg::symmetric_eigen;
use crate::structure::{MemberState, StiffnessParams, Structure};
use crate::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};

const GRAVITY: f64 = 9.80665;

fn dart() -> (PlaneGeometry, FlexModel) {
    dart_of(StiffnessParams::default())
}

fn dart_of(params: StiffnessParams) -> (PlaneGeometry, FlexModel) {
    let plane = preset("classic_dart");
    let flex = flex_of(&plane, params, Layers::Loose);
    (plane, flex)
}

/// The wings: the parts that reach furthest from their fold lines, within
/// the rounding of a mirrored half.
fn wings(structure: &Structure) -> Vec<usize> {
    let parts = structure.parts();
    let longest = parts.iter().map(|p| p.length()).fold(0.0, f64::max);
    (0..parts.len()).filter(|&i| parts[i].length() > longest - 1e-9).collect()
}

/// The larger turn of the two wings, degrees.
fn wing_turn(flex: &FlexModel, sizes: &[f64]) -> f64 {
    let turns = flex.part_turns(&Shape::new(Coordinates::from_slice(sizes), Coordinates::zeros(sizes.len())));
    wings(flex.structure()).iter().map(|&w| turns[w].length().to_degrees()).fold(0.0, f64::max)
}

/// Air of `speed` at 5° from below the nose, the plane not turning.
fn held_at(params: &AeroParams, speed: f64) -> Flow<'_> {
    flow_at(params, speed, 5.0)
}

/// Air of `speed` at `alpha` degrees from below the nose, the plane not
/// turning.
fn flow_at(params: &AeroParams, speed: f64, alpha: f64) -> Flow<'_> {
    let alpha = alpha.to_radians();
    Flow {
        air: DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * speed,
        omega: DVec3::ZERO,
        density: 1.225,
        viscosity: 1.4607e-5,
        params,
        terms: Terms::ALL,
    }
}

/// The air load of the build on the plane bent by `sizes`, standing.
fn load_at(flex: &FlexModel, flow: &Flow, sizes: &[f64]) -> air::Load {
    let rates = vec![0.0; sizes.len()];
    let bend = Bend { sizes, rates: &rates };
    bent_load(flex.air(), flow, bend, &LatticeChanges::new(flex.air(), flow, bend)).0
}

/// The largest angle between a triangle's normal at `x` and its normal in
/// the stiff shape, degrees.
fn largest_slope(mesh: &MeshModel, x: &[DVec3]) -> f64 {
    let rest = mesh.rest();
    let normal = |p: &[DVec3], t: &[usize; 3]| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]).normalize();
    let slope = |t: &[usize; 3]| normal(x, t).angle_between(normal(&rest, t)).to_degrees();
    mesh.mesh.triangles.iter().map(|t| slope(&t.corners)).fold(0.0, f64::max)
}

/// The most threads [`on_many_cores`] takes: the machine that runs the
/// probes is shared.
const MOST_WORKERS: usize = 16;

/// `run` on each of `cases`, on up to [`MOST_WORKERS`] cores, the results
/// in the order of the cases: the balances of D105 take seconds each.
fn on_many_cores<T: Send, R: Send>(cases: Vec<T>, run: impl Fn(T) -> R + Sync) -> Vec<R> {
    use std::sync::Mutex;
    let count = cases.len();
    let queue = Mutex::new(cases.into_iter().enumerate());
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..count).map(|_| None).collect());
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let workers = cores.min(MOST_WORKERS).min(count.max(1));
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().expect("no worker panicked").next();
                    let Some((index, case)) = next else { break };
                    let result = run(case);
                    results.lock().expect("no worker panicked")[index] = Some(result);
                }
            });
        }
    });
    results.into_inner().expect("no worker panicked").into_iter().map(|r| r.expect("every case ran")).collect()
}
