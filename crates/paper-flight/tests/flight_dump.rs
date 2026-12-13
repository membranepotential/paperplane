//! The flight dump: every number the flight model gives for a fixed set of
//! planes and throws, written bit for bit, with one hash over all of it.
//!
//! It proves that a change of the code leaves every flight as it was: the
//! dump before the change and the dump after it must be byte-identical
//! (step 0 of `docs/research/19-flight-code-structure.md`, "4. The path").
//! The dump covers every place where the air's force is summed: the stiff
//! flight (`aero::plane_air_load`, with the force of the turning air), the
//! bending flight (`flex::air::bent_load` and the same force through
//! `aero::PlaneAirLoad::of_strips`), the polar (`aero::force_parts`), the
//! handling values, and the loads per surface.
//!
//! - [`the_dump_of_every_flight`] (ignored, run on purpose) flies every
//!   corpus plane and every preset and writes the file under the build folder.
//! - [`the_small_dump_keeps_its_hash`] flies one preset briefly in each kind
//!   of flight and compares its hash with [`SMALL_DUMP_HASH`], so that the
//!   normal test run already notices a change of results.
//!
//! Floats are written as the hexadecimal of their bits; the handling values
//! as Rust's `Debug` text, which prints the shortest decimal that reads back
//! to the same bits.

mod common;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use common::{corpus_planes, power_of_the_turning_air, preset};
use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{
    AeroParams, Causes, Ending, Environment, FlightModel, PHYSICS_DT, RigidState, Simulation, ThrowParams,
};
use paper_fold::PlaneGeometry;
use paper_geom::Angle;

/// The hash of [`the_small_dump_keeps_its_hash`], FNV-1a over the bytes of
/// its dump. Renew it only when flights are meant to change: run
/// `cargo test -p paper-flight --test flight_dump the_small_dump` and copy
/// the hash the failure prints. A changed hash means that flights changed;
/// a refactoring that must keep every flight may not renew it.
const SMALL_DUMP_HASH: u64 = 0x6974_108e_1a9f_a5f6;

/// One throw of the dump: the speed in m/s, and how far off the release is
/// in yaw and in bank, degrees. The throws are those of `corpus_flights.rs`
/// (elevation 10°, the game's hall) in which that test saw the guards act:
/// `line_beside_corners@5 sloppy`, `half_horizontal_kept_folded@10`,
/// `guides_and_folds_along_creases@15`.
#[derive(Debug, Clone, Copy)]
struct Throw {
    speed: f64,
    off: f64,
}

const THROWS: [Throw; 3] =
    [Throw { speed: 5.0, off: 3.0 }, Throw { speed: 10.0, off: 0.0 }, Throw { speed: 15.0, off: 0.0 }];

/// Degrees, as in `corpus_flights.rs`.
const ELEVATION: f64 = 10.0;

/// m/s. The polar is taken at one speed: only the friction depends on it.
const POLAR_SPEED: f64 = 8.0;

/// The angles of attack of the polar, degrees: 0° to 90° by 3°, through
/// attached flow, the stall and separated flow.
fn polar_angles() -> Vec<Angle> {
    (0..=30).map(|step| Angle::from_degrees(3.0 * f64::from(step))).collect()
}

/// How much of each flight a dump writes.
#[derive(Debug, Clone, Copy)]
struct Scope {
    /// Seconds; a flight still in the air then is cut off.
    max_time: f64,
    /// The state is written after every this many steps, and after the last.
    state_every: usize,
    /// The load on every surface is written at the release and after every
    /// this many steps.
    loads_every: usize,
}

/// The full dump. Every tenth state: every state of every flight made 350 MB
/// in round RF-flight2. A change in one step moves every later state, so the
/// states between two written ones add little.
const FULL: Scope = Scope { max_time: 10.0, state_every: 10, loads_every: 500 };

/// The small dump: every state of a short flight.
const SMALL: Scope = Scope { max_time: 0.2, state_every: 1, loads_every: 100 };

/// The ways a plane flies (D68, D73).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// [`Simulation::new`].
    Stiff,
    /// [`Simulation::stiff_watched`].
    Watched,
    /// [`Simulation::flexible`].
    Bending,
}

/// What the flights of a dump reached: the proof that the dump runs through
/// every branch of the force model that the counters can see.
#[derive(Debug, Default)]
struct Reached {
    landed: u32,
    folded_up_watched: u32,
    folded_up_bending: u32,
    /// The planes that fly stiff with every paper, and why.
    stiff_planes: Vec<(String, String)>,
    /// Steps in which the guard scaled down the strip loads.
    strip_guard_steps: u64,
    /// Steps in which the guard scaled down the force of the turning air.
    turning_guard_steps: u64,
    /// Written states in which the force of the turning air (D103) does work.
    turning_air_states: u64,
    /// Polar points with a force of the edge vortices.
    edge_vortex_points: u32,
    /// Polar points with force from both attached and separated flow on the
    /// level surfaces: the stalled blend.
    blend_points: u32,
    /// Polar points with force from separated flow only.
    separated_points: u32,
}

impl Reached {
    fn add(&mut self, other: Reached) {
        self.landed += other.landed;
        self.folded_up_watched += other.folded_up_watched;
        self.folded_up_bending += other.folded_up_bending;
        self.stiff_planes.extend(other.stiff_planes);
        self.strip_guard_steps += other.strip_guard_steps;
        self.turning_guard_steps += other.turning_guard_steps;
        self.turning_air_states += other.turning_air_states;
        self.edge_vortex_points += other.edge_vortex_points;
        self.blend_points += other.blend_points;
        self.separated_points += other.separated_points;
    }
}

/// Appends the bits of each float as 16 hexadecimal digits.
fn hex(out: &mut String, values: impl IntoIterator<Item = f64>) {
    for value in values {
        write!(out, " {:016x}", value.to_bits()).expect("writing to a string");
    }
}

fn state_values(state: &RigidState) -> [f64; 13] {
    let (p, v, q, w) = (state.position, state.velocity, state.orientation, state.angular_velocity);
    [p.x, p.y, p.z, v.x, v.y, v.z, q.x, q.y, q.z, q.w, w.x, w.y, w.z]
}

/// FNV-1a, 64 bits: enough to tell two dumps apart, and no dependency.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// The bending model of `plane` with the paper `stiffness`, built as the
/// game builds it, or why it has none.
fn bending_model(
    plane: &PlaneGeometry,
    model: &FlightModel,
    stiffness: StiffnessParams,
) -> Result<Arc<FlexModel>, String> {
    let structure = Structure::new(plane, model, stiffness).map_err(|error| format!("no structure: {error}"))?;
    let flex = FlexModel::new(plane, structure, Layers::Loose).map_err(|error| format!("no bending model: {error}"))?;
    Ok(Arc::new(flex))
}

/// Paper 10⁴ times stiffer than the default: no mode lies below
/// `MODE_CAP`, so a plane of it flies stiff with every kind of flight (D46,
/// as in `flex_structure.rs`).
fn too_stiff_to_bend() -> StiffnessParams {
    let base = StiffnessParams::default();
    StiffnessParams {
        modulus_machine: base.modulus_machine * 1e4,
        modulus_cross: base.modulus_cross * 1e4,
        crease_stiffness: base.crease_stiffness * 1e4,
        ..base
    }
}

fn throw_params(throw: Throw) -> ThrowParams {
    let off = Angle::from_degrees(throw.off);
    ThrowParams {
        speed: throw.speed,
        elevation: Angle::from_degrees(ELEVATION),
        yaw_offset: off,
        bank: off,
        ..ThrowParams::default()
    }
}

/// The dump of one plane: its mass properties, polar, handling and every
/// flight of `throws` in each kind it can fly.
fn dump_plane(
    name: &str,
    plane: &PlaneGeometry,
    stiffness: StiffnessParams,
    throws: &[Throw],
    scope: Scope,
) -> (String, Reached) {
    let mut out = String::new();
    let mut reached = Reached::default();
    let (environment, params) = (Environment::default(), AeroParams::default());
    let model = FlightModel::new(plane).unwrap_or_else(|error| panic!("{name}: no flight model: {error}"));

    writeln!(out, "plane {name}").expect("writing to a string");
    out.push_str("mass");
    hex(&mut out, [model.mass()]);
    hex(&mut out, model.center_of_mass().to_array());
    hex(&mut out, model.inertia().to_cols_array());
    hex(&mut out, model.added_mass().into_iter().flatten());
    out.push('\n');

    let polar = model.polar(&environment, &params, POLAR_SPEED, &polar_angles());
    out.push_str("polar");
    hex(&mut out, [polar.speed, polar.dynamic_pressure, polar.reference_area]);
    out.push('\n');
    for point in &polar.points {
        out.push_str("point");
        hex(&mut out, [point.angle_of_attack.radians(), point.pitching_moment]);
        for causes in [point.lift, point.drag] {
            hex(&mut out, [causes.lattice, causes.edge_vortices, causes.separated, causes.friction, causes.upright]);
        }
        out.push('\n');
        // The size of each cause: of its force across and along the air
        // stream. The attached share never reaches 0 or 1 exactly, so a
        // cause counts where it carries at least a tenth of the force.
        let size = |part: fn(&Causes) -> f64| part(&point.lift).abs() + part(&point.drag).abs();
        let whole = point.lift.total().abs() + point.drag.total().abs();
        let (attached, separated) = (size(|c| c.lattice) >= 0.1 * whole, size(|c| c.separated) >= 0.1 * whole);
        reached.edge_vortex_points += u32::from(size(|c| c.edge_vortices) >= 0.01 * whole);
        reached.blend_points += u32::from(attached && separated);
        reached.separated_points += u32::from(!attached && separated);
    }

    writeln!(out, "handling {:?}", model.handling(&environment, &params)).expect("writing to a string");

    // A plane without a bending model flies stiff only; one whose model has
    // no mode flies all three constructors, which must then fly the stiff
    // plane (D46).
    let flex = bending_model(plane, &model, stiffness);
    let stiff_because = match &flex {
        Err(why) => Some(why.clone()),
        Ok(flex) if flex.coordinates() == 0 => Some("no mode below MODE_CAP".to_string()),
        Ok(_) => None,
    };
    if let Some(why) = stiff_because {
        writeln!(out, "stiff {why}").expect("writing to a string");
        reached.stiff_planes.push((name.to_string(), why));
    }
    for &throw in throws {
        let throw_params = throw_params(throw);
        let start = |kind: Kind| {
            let simulation = match (kind, &flex) {
                (Kind::Stiff, _) => Simulation::new(model.clone(), throw_params, environment, params),
                (Kind::Watched, Ok(flex)) => {
                    Simulation::stiff_watched(Arc::clone(flex), throw_params, environment, params)
                }
                (Kind::Bending, Ok(flex)) => Simulation::flexible(Arc::clone(flex), throw_params, environment, params),
                (Kind::Watched | Kind::Bending, Err(_)) => return None,
            };
            Some(simulation.unwrap_or_else(|error| panic!("{name} {throw:?}: {error}")))
        };
        for kind in [Kind::Stiff, Kind::Watched, Kind::Bending] {
            if let Some(simulation) = start(kind) {
                writeln!(out, "flight {kind:?} {throw:?}").expect("writing to a string");
                fly(&mut out, &mut reached, simulation, &environment, scope);
            }
        }
    }
    (out, reached)
}

/// Flies `simulation` to its end or to the cut-off and writes it.
fn fly(out: &mut String, reached: &mut Reached, mut simulation: Simulation, environment: &Environment, scope: Scope) {
    let steps = (scope.max_time / PHYSICS_DT).round() as usize;
    let mut write_state = |out: &mut String, step: usize, simulation: &Simulation| {
        write!(out, "state {step}").expect("writing to a string");
        hex(out, state_values(simulation.state()));
        if let Some(shape) = simulation.shape().or(simulation.watched_shape()) {
            out.push_str(" shape");
            hex(out, shape.sizes().iter().chain(shape.rates()).copied());
        }
        out.push('\n');
        let power = power_of_the_turning_air(simulation.model(), environment, simulation.state());
        reached.turning_air_states += u64::from(power != 0.0);
    };
    let write_loads = |out: &mut String, step: usize, simulation: &Simulation| {
        write!(out, "loads {step}").expect("writing to a string");
        for load in simulation.surface_loads() {
            hex(
                out,
                load.force
                    .to_array()
                    .into_iter()
                    .chain(load.torque.to_array())
                    .chain(load.centre_of_pressure.to_array()),
            );
        }
        out.push('\n');
    };
    write_state(out, 0, &simulation);
    write_loads(out, 0, &simulation);
    for step in 1..=steps {
        let ended = simulation.advance().is_some();
        if ended || step == steps || step % scope.state_every == 0 {
            write_state(out, step, &simulation);
        }
        if step % scope.loads_every == 0 {
            write_loads(out, step, &simulation);
        }
        if ended {
            break;
        }
    }
    let guard = simulation.energy_guard();
    write!(out, "end {:?} guard {} {}", simulation.ending(), guard.strips.steps, guard.turning.steps)
        .expect("writing to a string");
    hex(out, [simulation.time(), guard.strips.least_kept, guard.turning.least_kept]);
    writeln!(out, " strains {:?}", simulation.strains()).expect("writing to a string");

    reached.strip_guard_steps += u64::from(guard.strips.steps);
    reached.turning_guard_steps += u64::from(guard.turning.steps);
    match simulation.ending() {
        Some(Ending::Landed(_)) => reached.landed += 1,
        Some(Ending::FoldedUp(_)) if simulation.shape().is_some() => reached.folded_up_bending += 1,
        Some(Ending::FoldedUp(_)) => reached.folded_up_watched += 1,
        None => {}
    }
}

/// Every corpus plane and preset with the default paper, then the classic
/// dart of paper too stiff to bend. Each is dumped on a thread of its own
/// and joined in this order, so the dump does not depend on the threads.
fn full_dump() -> (String, Reached) {
    let corpus = corpus_planes();
    assert!(corpus.len() >= 30, "only {} corpus planes fold and shape", corpus.len());
    let dart = corpus.iter().find(|plane| plane.name == "classic_dart").expect("the classic dart").geometry.clone();
    let mut planes: Vec<(String, PlaneGeometry, StiffnessParams)> =
        corpus.into_iter().map(|plane| (plane.name, plane.geometry, StiffnessParams::default())).collect();
    planes.push(("classic_dart of paper too stiff to bend".to_string(), dart, too_stiff_to_bend()));
    let sections: Vec<(String, Reached)> = std::thread::scope(|scope| {
        let handles: Vec<_> = planes
            .iter()
            .map(|(name, plane, stiffness)| scope.spawn(move || dump_plane(name, plane, *stiffness, &THROWS, FULL)))
            .collect();
        handles.into_iter().map(|handle| handle.join().expect("a dump panicked")).collect()
    });
    let mut reached = Reached::default();
    let mut dump = String::new();
    for (section, plane_reached) in sections {
        dump.push_str(&section);
        reached.add(plane_reached);
    }
    (dump, reached)
}

/// The end state of one stiff flight with `params`.
fn end_state(plane: &PlaneGeometry, throw: Throw, params: AeroParams) -> RigidState {
    let model = FlightModel::new(plane).expect("a flight model");
    let mut simulation = Simulation::new(model, throw_params(throw), Environment::default(), params).expect("a throw");
    for _ in 0..(FULL.max_time / PHYSICS_DT).round() as usize {
        if simulation.advance().is_some() {
            break;
        }
    }
    *simulation.state()
}

/// Run on purpose: `cargo test -p paper-flight --release --test flight_dump
/// -- --ignored --nocapture`. Writes the dump of every corpus plane and
/// prints its path, size and hash.
#[test]
#[ignore = "writes 74 MB; run it before and after a change that must keep flights"]
fn the_dump_of_every_flight() {
    let started = Instant::now();
    let (dump, reached) = full_dump();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("flight-dump.txt");
    fs::write(&file, &dump).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    eprintln!("{reached:#?}");

    // Each branch of the force model that a counter can see is reached.
    assert!(reached.landed > 0, "no flight landed");
    assert!(reached.folded_up_watched > 0, "no watched flight folded up");
    assert!(reached.folded_up_bending > 0, "no bending flight folded up");
    assert!(!reached.stiff_planes.is_empty(), "every plane bends");
    assert!(reached.strip_guard_steps > 0, "the guard never scaled the strip loads");
    assert!(reached.turning_guard_steps > 0, "the guard never scaled the force of the turning air");
    assert!(reached.turning_air_states > 0, "the force of the turning air never did work");
    assert!(reached.edge_vortex_points > 0, "no edge vortices in a polar");
    assert!(reached.blend_points > 0, "no polar point in the stalled blend");
    assert!(reached.separated_points > 0, "no polar point in separated flow only");

    // The rotational terms act only where the flow has separated, and the
    // stall angle only through the blend: a flight that changes when either
    // changes runs through both in flight, not only in the polar.
    let plane = &corpus_planes()
        .into_iter()
        .find(|plane| plane.name == "half_horizontal_kept_folded")
        .expect("the plane")
        .geometry;
    let throw = THROWS[1];
    let flown = end_state(plane, throw, AeroParams::default());
    let without_turning = AeroParams { rotational_lift: 0.0, ..AeroParams::default() };
    assert_ne!(end_state(plane, throw, without_turning), flown, "the rotational terms do nothing");
    let stall_angle = Angle::from_radians(AeroParams::default().stall_angle.radians() + 1e-3);
    let later_stall = AeroParams { stall_angle, ..AeroParams::default() };
    assert_ne!(end_state(plane, throw, later_stall), flown, "the stall angle does nothing");

    eprintln!(
        "flight dump: {}\n{} bytes, FNV-1a {:016x}, {:.0} s; the long hash: sha256sum {}",
        file.display(),
        dump.len(),
        fnv1a(dump.as_bytes()),
        started.elapsed().as_secs_f64(),
        file.display()
    );
}

/// The Basic in each kind of flight for 0.2 s: a change of the force model,
/// the integrator, the bending or the polar changes this hash.
#[test]
fn the_small_dump_keeps_its_hash() {
    let (dump, _) = dump_plane("the_basic", &preset("the_basic"), StiffnessParams::default(), &[THROWS[2]], SMALL);
    assert!(dump.contains("flight Bending"), "the Basic has no bending flight");
    let hash = fnv1a(dump.as_bytes());
    assert_eq!(hash, SMALL_DUMP_HASH, "the small dump changed: {hash:#018x}; flights changed (see SMALL_DUMP_HASH)");
}
