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

/// Each preset, flexible, at release: bent by the air load of the release
/// (D61), and the bending relieves that load: the air force on the bent
/// plane is smaller than on the stiff one, and it acts on the same
/// surfaces.
#[test]
fn the_bending_at_release_relieves_the_air_load_of_every_preset() {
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
        let total = |loads: &[paper_flight::SurfaceLoad]| loads.iter().map(|load| load.force).sum::<DVec3>().length();
        println!("{}: air force bent / stiff {:.3}", preset.name, total(&bent) / total(&stiff));
        assert!(total(&bent) < total(&stiff), "{}", preset.name);
    }
}
