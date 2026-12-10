//! The air on the bent plane (D48) through the public interface. The row
//! "Turned normals against the reshaped plane" of the table "Checks" in
//! `docs/flight/flexible-plane.md` needs the lattice itself and is a unit
//! test in `src/aero.rs`; the coupling of the modes to the air is tested in
//! `src/flex/air.rs` and `src/flex/run.rs`.

mod common;

use std::sync::Arc;

use common::corpus_planes;
use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};
use paper_geom::{Angle, DVec3};

/// Each preset, flexible, at release: not bent yet, so the air sees the
/// stiff plane and puts the stiff loads on every surface.
#[test]
fn the_air_on_a_flexible_plane_at_release_is_the_air_on_the_stiff_plane() {
    let throw = ThrowParams {
        speed: 9.0,
        elevation: Angle::from_degrees(10.0),
        bank: Angle::from_degrees(3.0),
        spin: DVec3::new(0.4, -0.3, 0.8),
        ..ThrowParams::default()
    };
    for preset in corpus_planes().into_iter().filter(|p| p.preset) {
        let model = FlightModel::new(&preset.geometry).expect("a flight model");
        let structure = Structure::new(&preset.geometry, &model, StiffnessParams::default()).expect("a structure");
        let flex = Arc::new(FlexModel::new(&preset.geometry, structure, Layers::Loose).expect("a flexible model"));
        let (environment, params) = (Environment::default(), AeroParams::default());
        let stiff = Simulation::new(model, throw, environment, params).unwrap().surface_loads();
        let bent = Simulation::flexible(flex, throw, environment, params).unwrap().surface_loads();
        assert_eq!(stiff.len(), bent.len());
        let scale: f64 = stiff.iter().map(|load| load.force.length()).sum();
        for (a, b) in stiff.iter().zip(&bent) {
            assert!(a.force.distance(b.force) <= 1e-12 * scale, "{}", preset.name);
            assert!(a.torque.distance(b.torque) <= 1e-12 * scale, "{}", preset.name);
        }
    }
}
