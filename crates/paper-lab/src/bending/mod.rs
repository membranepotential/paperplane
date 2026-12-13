//! The measurements behind D60 and D61 (`docs/flight/flexible-plane.md`,
//! "How far the paper bends, checked") and the targets of the reference for
//! bending (D105), and the experiments on bending inside a part (D106). The
//! investigations print and assert nothing; they are ignored. Run them with
//! `cargo test --release -p paper-lab bending -- --ignored --nocapture --test-threads 1`.
//! The targets of D105 that assert, and the sheets, darts and holds they
//! are built on, are in `paper-flight` (`flex/targets/`); this crate reaches
//! them through the feature `lab` (D131).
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
//! - [`coupling`]: three couplings of the air to the modes, and the hinge
//!   moment of the tab.
//! - [`chordwise`]: corrections by thin aerofoil theory for the bending
//!   inside a strip's chord.
//! - [`thrown_sheet`]: the owner's throws of a blank sheet on 2026-12-12,
//!   in numbers (`docs/flight/blank-sheet.md`).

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

use paper_flight::flex::targets::*;
use paper_flight::flex::{FlexModel, Layers, MAX_SHAPE_COORDINATES, ReleaseShape, Shape};
use paper_flight::lab::*;
use paper_flight::structure::{MemberState, StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Ending, Environment, FlightModel, PHYSICS_DT, RigidState, Simulation, SurfaceLoad, ThrowParams,
};
use paper_fold::PlaneGeometry;
use paper_geom::{Angle, DMat3, DQuat, DVec3};

fn dart() -> (PlaneGeometry, FlexModel) {
    dart_of(StiffnessParams::default())
}

fn dart_of(params: StiffnessParams) -> (PlaneGeometry, FlexModel) {
    let plane = preset("classic_dart");
    let flex = flex_of(&plane, params, Layers::Loose);
    (plane, flex)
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
