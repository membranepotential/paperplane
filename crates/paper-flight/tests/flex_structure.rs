//! The structure of the flexible plane through its public interface: the
//! rows of the table "Checks" in `docs/flight/flexible-plane.md` that need no
//! look inside the mesh. The others are unit tests in `src/flex/checks.rs`.

mod common;

use std::time::Duration;

use common::{corpus_planes, flex_model, presets};
use paper_flight::FlightModel;
use paper_flight::flex::{FlexError, FlexModel, Layers, MAX_SHAPE_COORDINATES, MODE_CAP};
use paper_flight::structure::{StiffnessParams, Structure};

/// The bent plane at rest is the stiff plane to rounding (D46), metres.
const SAME_PLANE: f64 = 1e-9;

/// The flexible model of `plane`, or why it has none.
#[test]
fn every_preset_has_modes_and_its_plane_at_rest_is_the_stiff_plane() {
    for preset in presets() {
        for layers in [Layers::Loose, Layers::Glued] {
            let flex = flex_model(&preset.geometry, StiffnessParams::default(), layers).expect("a flexible model");
            let frequencies = flex.frequencies();
            println!("{} {layers:?}: {:.1?} Hz", preset.name, frequencies);
            assert!((1..=MAX_SHAPE_COORDINATES).contains(&flex.coordinates()), "{}", preset.name);
            assert_eq!(frequencies.len(), flex.coordinates());
            assert!(
                frequencies.windows(2).all(|w| w[0] <= w[1]) && frequencies.iter().all(|&f| f > 0.0 && f < MODE_CAP)
            );
            let rest = flex.at_rest();
            assert!(rest.sizes().iter().chain(rest.rates()).all(|&x| x == 0.0));
            assert!(flex.part_turns(&rest).iter().all(|t| *t == paper_geom::DVec3::ZERO));
            let bent = flex.bent(&rest);
            assert_eq!(bent.panels().len(), preset.geometry.panels().len());
            for (moved, stiff) in bent.panels().iter().zip(preset.geometry.panels()) {
                assert_eq!(moved.paper_points(), stiff.paper_points());
                assert_eq!(moved.stack_rank(), stiff.stack_rank());
                for (a, b) in moved.outline().iter().zip(stiff.outline()) {
                    assert!(a.distance(*b) < SAME_PLANE, "{}: {a} vs {b}", preset.name);
                }
            }
        }
    }
}

#[test]
fn paper_ten_thousand_times_stiffer_gives_no_shape_coordinates() {
    // The frequencies grow a hundredfold, above the cap of 250 Hz.
    let base = StiffnessParams::default();
    let stiff = StiffnessParams {
        modulus_machine: base.modulus_machine * 1e4,
        modulus_cross: base.modulus_cross * 1e4,
        crease_stiffness: base.crease_stiffness * 1e4,
        ..base
    };
    let dart = presets().into_iter().find(|p| p.name == "classic_dart").expect("the dart");
    let flex = flex_model(&dart.geometry, stiff, Layers::Loose).expect("a flexible model");
    assert_eq!(flex.coordinates(), 0);
    assert!(flex.frequencies().is_empty());
    let bent = flex.bent(&flex.at_rest());
    assert_eq!(bent.panels().len(), dart.geometry.panels().len());
}

/// The processor time `FlexModel::new` may take for the dart in a test
/// build. D46 allows 0.5 s in a native release build. Tests build this crate
/// with `opt-level = 3` but with debug assertions; ten runs on 2026-12-12,
/// on a machine with a load of 20 to 35, took 0.128, 0.138, 0.135, 0.128,
/// 0.133, 0.139, 0.128, 0.228, 0.247 and 0.136 s. Even the processor time
/// varies under load (shared caches, a lower clock rate), so the limit is
/// five times the largest, 0.247 s. It catches a cost that grows several
/// times over; it is not D46's budget itself, which a quiet release run
/// judges.
const BUILD_TIME: Duration = Duration::from_millis(1250);

#[test]
#[cfg_attr(not(unix), ignore = "the processor time of a thread is read through rustix, on unix only")]
fn the_dart_builds_its_modes_in_time() {
    let dart = presets().into_iter().find(|p| p.name == "classic_dart").expect("the dart");
    let model = FlightModel::new(&dart.geometry).unwrap();
    let structure = Structure::new(&dart.geometry, &model, StiffnessParams::default()).unwrap();
    let start = thread_time();
    let flex = FlexModel::new(&dart.geometry, structure, Layers::Loose).unwrap();
    let used = thread_time() - start;
    println!("classic_dart: {} modes in {:.3} s of processor time", flex.coordinates(), used.as_secs_f64());
    assert!(used < BUILD_TIME, "{used:?} of processor time, the limit is {BUILD_TIME:?}");
}

/// The processor time this thread has used so far. `FlexModel::new` works
/// on the calling thread alone, so this is all of its work; other programs
/// on a busy machine, and the time the thread waits for a processor, do
/// not count, as they would on the clock on the wall.
#[cfg(unix)]
fn thread_time() -> Duration {
    let used = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    Duration::new(used.tv_sec.unsigned_abs(), used.tv_nsec.unsigned_abs() as u32)
}

/// Never called: the one test that asks is ignored where rustix is missing.
#[cfg(not(unix))]
fn thread_time() -> Duration {
    unreachable!("the processor time of a thread is read on unix only")
}

#[test]
fn every_corpus_plane_gets_modes_or_flies_stiff_for_a_known_reason() {
    let (mut built, mut no_mesh) = (0, Vec::new());
    for plane in corpus_planes() {
        match flex_model(&plane.geometry, StiffnessParams::default(), Layers::Loose) {
            Ok(_) => built += 1,
            Err(FlexError::Mesh { panel }) => no_mesh.push(format!("{} (panel {panel})", plane.name)),
            Err(other) => panic!("{}: {other}", plane.name),
        }
    }
    println!("{built} planes with modes; no mesh: {no_mesh:?}");
    assert!(built > 0);
}

/// A recorded session replays a bending flight exactly only if the same
/// plane always gets the same modes: nothing in the build may depend on the
/// order in which a hash map hands out its entries.
#[test]
fn the_same_plane_builds_the_same_modes_bit_for_bit() {
    for name in ["classic_dart", "the_basic"] {
        let plane = presets().into_iter().find(|p| p.name == name).expect("the preset").geometry;
        let build = || {
            format!("{:?}", flex_model(&plane, StiffnessParams::default(), Layers::Loose).expect("a flexible model"))
        };
        let first = build();
        for _ in 0..2 {
            assert!(build() == first, "{name}: two builds of the model differ");
        }
    }
}
