//! The measurements behind D60 and D61 (`docs/flight/flexible-plane.md`,
//! "How far the paper bends, checked"). They print and assert nothing. Run
//! them with
//! `cargo test --release -p paper-flight --lib flex::probe -- --ignored --nocapture --test-threads 1`.
//!
//! The classic dart, loose layers, held in a flow at 5°: how far its wings
//! turn by the number of modes, against the full mesh and step 1; the first
//! moments of a hard throw; and three ways to couple the air to the modes,
//! compared by their air stiffness, air damping and the speed from which a
//! mode of the held dart grows.
//!
//! - [`release`]: the wing turn of the held dart by `κ` and by the number
//!   of modes, the balance at the release, and a hard throw.
//! - [`coin`]: the owner's measurement, the sag of a wing under a coin.
//! - [`coupling`]: three couplings of the air to the modes, and the hinge
//!   moment of the tab.
//! - [`chordwise`]: corrections by thin aerofoil theory for the bending
//!   inside a strip's chord.

mod chordwise;
mod coin;
mod coupling;
mod release;

use std::sync::Arc;

use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DMat3, DQuat, DVec3};

use super::air::{Bend, LatticeChanges, ModeMotion, bent_load, closest_on_triangle};
use super::checks::{flex_of, preset, preset_mesh, spread};
use super::model::MeshModel;
use super::motion::Weighted;
use super::run::balance;
use super::*;
use crate::aero::Flow;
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

/// The wings: the parts that reach furthest from their fold lines.
fn wings(flex: &FlexModel) -> Vec<usize> {
    let parts = flex.structure().parts();
    let longest = parts.iter().map(|p| p.length()).fold(0.0, f64::max);
    (0..parts.len()).filter(|&i| parts[i].length() == longest).collect()
}

/// The larger turn of the two wings, degrees.
fn wing_turn(flex: &FlexModel, sizes: &[f64]) -> f64 {
    let turns = flex.part_turns(&Shape::new(Coordinates::from_slice(sizes), Coordinates::zeros(sizes.len())));
    wings(flex).iter().map(|&w| turns[w].length().to_degrees()).fold(0.0, f64::max)
}

/// Air of `speed` at 5° from below the nose, the plane not turning.
fn held_at(params: &AeroParams, speed: f64) -> Flow<'_> {
    let alpha = 5_f64.to_radians();
    Flow {
        air: DVec3::new(-alpha.cos(), alpha.sin(), 0.0) * speed,
        omega: DVec3::ZERO,
        density: 1.225,
        viscosity: 1.4607e-5,
        params,
    }
}

/// The air load of the build on the plane bent by `sizes`, standing.
fn load_at(flex: &FlexModel, flow: &Flow, sizes: &[f64]) -> air::Load {
    let rates = vec![0.0; sizes.len()];
    let bend = Bend { sizes, rates: &rates };
    bent_load(flex.air(), flow, bend, &LatticeChanges::new(flex.air(), flow, bend)).0
}
