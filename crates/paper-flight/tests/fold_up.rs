//! The ending "folded up in the air" (decision D21): a flight with the
//! stiffness check of D17 ends when a member of the plane folds up for
//! `FOLD_TIME` without a break, and only then.

mod common;

use std::sync::{Arc, OnceLock};

use common::{CorpusPlane, corpus_planes};
use paper_flight::structure::{Member, StiffnessParams, Structure};
use paper_flight::{
    AeroParams, CheckedFlight, Ending, Environment, FOLD_TIME, FlightModel, PHYSICS_DT, Simulation, ThrowParams,
    Trajectory, simulate, simulate_with_structure,
};
use paper_geom::Angle;

/// The structure of a preset plane, by the name of its file.
fn preset(name: &str) -> Arc<Structure> {
    static PRESETS: OnceLock<Vec<CorpusPlane>> = OnceLock::new();
    let presets = PRESETS.get_or_init(|| corpus_planes().into_iter().filter(|plane| plane.preset).collect());
    let plane = presets.iter().find(|plane| plane.name == name).unwrap_or_else(|| panic!("no preset {name}"));
    let model = FlightModel::new(&plane.geometry).expect("the presets fly");
    Arc::new(Structure::new(&plane.geometry, &model, StiffnessParams::default()).expect("the presets have a structure"))
}

/// A throw 10° upward with the nose 5° above the path.
fn throw(speed: f64) -> ThrowParams {
    ThrowParams {
        speed,
        elevation: Angle::from_degrees(10.0),
        pitch_offset: Angle::from_degrees(5.0),
        ..ThrowParams::default()
    }
}

fn checked(structure: &Arc<Structure>, speed: f64) -> Trajectory {
    simulate_with_structure(structure.clone(), throw(speed), Environment::default(), AeroParams::default(), 15.0)
        .expect("a valid throw")
}

fn stiff(structure: &Structure, speed: f64) -> Trajectory {
    simulate(structure.model().clone(), throw(speed), Environment::default(), AeroParams::default(), 15.0)
        .expect("a valid throw")
}

#[test]
fn a_plane_that_holds_flies_exactly_as_a_stiff_one() {
    let dart = preset("classic_dart");
    for speed in [5.0, 15.0] {
        let (checked, stiff) = (checked(&dart, speed), stiff(&dart, speed));
        assert!(checked.strains.is_empty(), "{speed} m/s: {:?}", checked.strains);
        assert_eq!(checked, stiff, "{speed} m/s");
        assert!(matches!(checked.ending, Some(Ending::Landed(_))));
    }
}

/// The plane turns its nose into the wind within a few hundredths of a
/// second of a release with the nose 5° up. No paper folds that fast, so
/// the load of that moment is recorded and the flight goes on. The Champ
/// takes throws of up to 5.8 m/s; at 15 m/s the load at release is more
/// than six times its weight.
#[test]
fn a_load_that_passes_sooner_than_the_fold_time_strains_the_plane_and_does_not_end_the_flight() {
    let the_champ = preset("the_champ");
    let (checked, stiff) = (checked(&the_champ, 15.0), stiff(&the_champ, 15.0));
    assert_eq!(checked.samples, stiff.samples);
    assert_eq!(checked.ending, stiff.ending);
    let first = checked.strains.first().expect("the release strains the plane");
    assert_eq!(first.time, 0.0);
    assert!(first.load_factor > 6.0, "{}", first.load_factor);
}

/// A strain is a load under which the check finds that a member folds up.
/// A load that the check cannot decide is none, and neither is the load of
/// a throw of 8 m/s, although a release with the nose 5° up loads a plane
/// with more than its weight.
#[test]
fn an_ordinary_throw_strains_no_preset() {
    let presets = corpus_planes().into_iter().filter(|plane| plane.preset);
    for plane in presets {
        let flight = checked(&preset(&plane.name), 8.0);
        assert!(flight.strains.is_empty(), "{}: {:?}", plane.name, flight.strains);
    }
}

#[test]
fn a_plane_that_folds_up_for_the_fold_time_ends_its_flight_there() {
    let the_basic = preset("the_basic");
    let flight = checked(&the_basic, 15.0);
    let Some(Ending::FoldedUp(fold_up)) = flight.ending else { panic!("{:?}", flight.ending) };
    // The plane gives way one fold time after the overload began that
    // lasted. The load at release had passed sooner.
    let began = flight.strains.last().expect("an overload comes before the fold").time;
    assert!((fold_up.time - began - FOLD_TIME).abs() < PHYSICS_DT, "{began} {}", fold_up.time);
    assert!(fold_up.load_factor > 3.0, "{}", fold_up.load_factor);
    match fold_up.member {
        Member::Part(part) => assert!(part < the_basic.parts().len()),
        Member::Half(_) => {}
    }
    // The record ends with the state in which the plane folded up.
    let last = flight.samples.last().expect("a release");
    assert_eq!(last.position, fold_up.position);
    assert_eq!(flight.samples.len(), (fold_up.time / PHYSICS_DT).round() as usize + 1);
    assert_eq!(flight.landing(), None);
    assert_eq!(flight.strains.first().map(|strain| strain.time), Some(0.0));
    // Thrown gently, the same plane holds.
    assert!(matches!(checked(&the_basic, 5.0).ending, Some(Ending::Landed(_))));
}

#[test]
fn a_flight_that_has_ended_stays_as_it_is() {
    let the_basic = preset("the_basic");
    let mut flight = CheckedFlight::new(the_basic, throw(15.0), Environment::default(), AeroParams::default())
        .expect("a valid throw");
    assert_eq!(flight.ending(), None, "the release alone ends nothing");
    let ending = (0..1000).find_map(|_| flight.step()).expect("the plane folds up");
    let state = *flight.simulation().state();
    assert_eq!(flight.step(), Some(ending));
    assert_eq!(flight.ending(), Some(ending));
    assert_eq!(*flight.simulation().state(), state);
    assert_eq!(flight.simulation().time(), ending.time());
}

#[test]
fn a_landing_ends_a_checked_flight_like_a_stiff_one() {
    let dart = preset("classic_dart");
    let (environment, params) = (Environment::default(), AeroParams::default());
    let mut checked = CheckedFlight::new(dart.clone(), throw(8.0), environment, params).expect("a valid throw");
    let mut stiff = Simulation::new(dart.model().clone(), throw(8.0), environment, params).expect("a valid throw");
    loop {
        let (ending, landing) = (checked.step(), stiff.step());
        assert_eq!(checked.simulation().state(), stiff.state());
        assert_eq!(ending, landing.map(Ending::Landed));
        if let Some(ending) = ending {
            assert_eq!(ending.landing(), landing);
            assert_eq!(ending.point(), landing.unwrap().point);
            break;
        }
    }
}

#[test]
fn a_checked_flight_refuses_the_throws_that_a_stiff_one_refuses() {
    let dart = preset("classic_dart");
    let (environment, params) = (Environment::default(), AeroParams::default());
    let too_fast = ThrowParams { speed: 1e6, ..ThrowParams::default() };
    let stiff = Simulation::new(dart.model().clone(), too_fast, environment, params).map(|_| ());
    let checked = CheckedFlight::new(dart, too_fast, environment, params).map(|_| ());
    assert!(stiff.is_err());
    assert_eq!(checked, stiff);
}
