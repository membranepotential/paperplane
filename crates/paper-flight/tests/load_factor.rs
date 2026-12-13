//! Gap 13 of `docs/architecture/test-quality.md`: the load factor that a
//! strain and a fold-up report (D49, D68) is, by its definition, the air
//! force on the whole plane divided by its weight, `|F| / (m g)`, in the
//! state the flight is in when the strain begins. The tests compute it a
//! second way, from the loads per surface that the view draws
//! ([`Simulation::surface_loads`]), and compare.

mod common;

use std::sync::Arc;

use common::{flex_model, preset};
use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::StiffnessParams;
use paper_flight::{AeroParams, Ending, Environment, Simulation, SimulationError, ThrowParams};
use paper_geom::{Angle, DVec3};

/// The Basic thrown hard, 15 m/s and 10° up: it strains and folds up in
/// both kinds of flight (see `tests/flex_flight.rs`).
fn throw() -> ThrowParams {
    ThrowParams {
        speed: 15.0,
        elevation: Angle::from_degrees(10.0),
        yaw_offset: Angle::from_degrees(3.0),
        bank: Angle::from_degrees(3.0),
        ..ThrowParams::default()
    }
}

/// The air force on the plane in its present state over its weight, from
/// the sum of the loads per surface.
fn load_factor_of_surfaces(flight: &Simulation, environment: &Environment) -> f64 {
    let force: DVec3 = flight.surface_loads().iter().map(|load| load.force).sum();
    force.length() / (flight.model().mass() * environment.gravity)
}

/// Flies to the end and checks the load factor of every strain when it
/// begins and of the fold-up. Returns how many it checked.
fn check_load_factors(
    start: fn(Arc<FlexModel>, ThrowParams, Environment, AeroParams) -> Result<Simulation, SimulationError>,
) -> usize {
    let plane = preset("the_basic");
    let flex = Arc::new(flex_model(&plane, StiffnessParams::default(), Layers::Loose).expect("a flexible model"));
    let environment = Environment::default();
    let mut flight = start(flex, throw(), environment, AeroParams::default()).expect("a valid throw");
    let mut checked = 0;
    // Strains of the release are recorded before the first step.
    let mut known = flight.strains().len();
    loop {
        let ending = flight.advance();
        let expected = load_factor_of_surfaces(&flight, &environment);
        let reported = match ending {
            Some(Ending::FoldedUp(fold_up)) => Some(fold_up.load_factor),
            _ if flight.strains().len() > known => flight.strains().last().map(|strain| strain.load_factor),
            _ => None,
        };
        known = flight.strains().len();
        if let Some(reported) = reported {
            println!("{:.3} s: reported {reported:.4}, from the surfaces {expected:.4}", flight.time());
            assert!(reported > 1.5, "a strain needs more than the weight: {reported}");
            assert!((reported / expected - 1.0).abs() < 0.01, "{reported} against {expected}");
            checked += 1;
        }
        if ending.is_some() {
            assert!(matches!(ending, Some(Ending::FoldedUp(_))), "{ending:?}");
            return checked;
        }
    }
}

#[test]
fn a_bending_flight_reports_the_air_force_over_the_weight_as_its_load_factor() {
    assert!(check_load_factors(Simulation::flexible) >= 2);
}

#[test]
fn a_watched_stiff_flight_reports_the_air_force_over_the_weight_as_its_load_factor() {
    assert!(check_load_factors(Simulation::stiff_watched) >= 2);
}
