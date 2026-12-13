//! The owner's throws of a blank A4 sheet on 2026-12-12
//! (`docs/flight/blank-sheet.md`): the stiff sheet that ends in a dive along
//! its own plane, the bending sheet that does the same tail first, and the
//! bend that neither the card nor the picture shows.
//!
//! The seven tests assert what the page states. The probes print its tables
//! and assert nothing; they are ignored. Run them with
//!
//! ```text
//! cargo test -p paper-flight --lib flex::probe::thrown_sheet -- --ignored --nocapture --test-threads 1
//! ```
//!
//! and once more for each term that `SHEET_TERMS` takes out of the model
//! (`aero/probe.rs`; the probes pass the `Terms` it names with their
//! flights and flows), and with `E4_MOMENT=munk` for Munk's moment:
//!
//! ```text
//! SHEET_TERMS=no-lattice-turning cargo test -p paper-flight --lib flex::probe::thrown_sheet::the_throws_with -- --ignored --nocapture
//! ```
//!
//! The sheet is `paper_fold::fixtures::flat_sheet`: the kept files of the
//! session fold to the same plane, and the three throws land where his
//! result cards said (the first test).

use paper_fold::Paper;
use paper_fold::fixtures::flat_sheet;
use paper_geom::{Grammage, HALL, Hall, Thickness};

use super::*;
use crate::aero::probe::{moment, terms};
use crate::aero::{EnergyGuard, WeightedAirLoad, power, strip_air_loads};
use crate::{Ending, EnergyGuardActivity, PHYSICS_DT, RigidState};

/// What every exact throw of the session's sheet shared: the heading and
/// the bank that the last aimed throw left in the panel, degrees.
const HEADING: f64 = -4.018_779_677_055_92;
const BANK: f64 = -0.698_858_501_619_071_7;

/// A throw of the owner's session `2026-12-12T20-25-04` with the blank
/// sheet, as its `thrown` and `landed` events hold it.
#[derive(Debug, Clone, Copy)]
struct OwnersThrow {
    /// The count of the throw in the session.
    number: u32,
    /// m/s.
    speed: f64,
    /// Degrees above the horizon.
    elevation: f64,
    /// Whether the switch "Paper bends" was on.
    bends: bool,
    /// Where the result card said it landed, metres from the throw line.
    distance: f64,
    /// Seconds in the air on the card.
    seconds: f64,
}

/// "18 degrees with 7.5 metres per second", stiff: the sheet that "goes
/// completely vertical".
const STIFF: OwnersThrow = OwnersThrow {
    number: 23,
    speed: 7.5,
    elevation: 17.5,
    bends: false,
    distance: 4.037_703_460_022_861,
    seconds: 2.546_094_155_304_238,
};

/// "Fourteen metres per second and three degrees", bending: the "weird dive
/// at the end".
const DIVE: OwnersThrow = OwnersThrow {
    number: 26,
    speed: 14.0,
    elevation: 3.0,
    bends: true,
    distance: 2.747_728_220_160_166,
    seconds: 0.810_749_465_275_196_2,
};

/// "15.4 metres per second and 20 degrees", bending: "it looks pretty
/// good".
const GOOD: OwnersThrow = OwnersThrow {
    number: 28,
    speed: 15.4,
    elevation: 19.5,
    bends: true,
    distance: 6.584_191_441_514_056,
    seconds: 2.275_873_815_475_601,
};

impl OwnersThrow {
    fn params(self) -> ThrowParams {
        thrown(self.speed, self.elevation, 1.8)
    }
}

/// A throw with the heading, the bank and the nose of the session's exact
/// throws: `speed` m/s, `elevation` degrees up, from `height` metres.
fn thrown(speed: f64, elevation: f64, height: f64) -> ThrowParams {
    ThrowParams {
        speed,
        heading: Angle::from_degrees(HEADING),
        elevation: Angle::from_degrees(elevation),
        pitch_offset: Angle::from_degrees(5.0),
        bank: Angle::from_degrees(BANK),
        release_height: height,
        ..ThrowParams::default()
    }
}

/// The blank sheet with everything a flight and a look at its bend need.
struct Sheet {
    model: FlightModel,
    flex: Arc<FlexModel>,
    /// The mesh that `flex` was built on: its points are those of the
    /// patterns of `flex.modes()`.
    mesh: MeshModel,
}

impl Sheet {
    /// The owner's sheet: A4 copy paper of 80 g/m².
    fn new() -> Sheet {
        Sheet::of(&flat_sheet(), StiffnessParams::default())
    }

    /// The flat sheet `plane` of paper with the stiffness `stiffness`.
    fn of(plane: &PlaneGeometry, stiffness: StiffnessParams) -> Sheet {
        let model = FlightModel::new(plane).expect("a flight model");
        let structure = Structure::new(plane, &model, stiffness).expect("a structure");
        let mesh = MeshModel::new(plane, model.center_of_mass(), structure.params(), Layers::Loose, MESH_EDGE)
            .expect("a mesh");
        let flex = Arc::new(FlexModel::new(plane, structure, Layers::Loose).expect("a bending model"));
        assert_eq!(flex.modes()[0].pattern.len(), mesh.mesh.points.len(), "the mesh of the bending model");
        Sheet { model, flex, mesh }
    }

    /// The flight of `throw` as the throw screen flies it: bending paper as
    /// `Simulation::flexible`, stiff paper as the rigid body (a sheet has no
    /// part that could fold up, so the watched flight of D68 is the same).
    /// The air sums the terms of this test process, `SHEET_TERMS`.
    fn flight(&self, throw: ThrowParams, bends: bool, environment: Environment, params: AeroParams) -> Simulation {
        match bends {
            true => Simulation::flexible_with_terms(Arc::clone(&self.flex), throw, environment, params, terms()),
            false => Simulation::new_with_terms(self.model.clone(), throw, environment, params, terms()),
        }
        .expect("a throw inside the hall")
    }

    /// How far each point of the mesh has moved from the flat sheet, body
    /// frame, metres.
    fn moved(&self, sizes: &[f64]) -> Vec<DVec3> {
        let modes = self.flex.modes();
        (0..self.mesh.mesh.points.len())
            .map(|p| modes.iter().zip(sizes).map(|(m, size)| m.pattern[p] * *size).sum())
            .collect()
    }

    /// The bend of the sheet with the mode sizes `sizes`.
    fn bend(&self, sizes: &[f64]) -> SheetBend {
        let (rest, moved) = (self.mesh.rest(), self.moved(sizes));
        let corner = |nose: f64, right: f64| {
            let reach = |p: DVec3| p.x * nose + p.z * right;
            let at = (0..rest.len()).max_by(|&a, &b| reach(rest[a]).total_cmp(&reach(rest[b]))).expect("points");
            moved[at].y
        };
        let bent: Vec<DVec3> = rest.iter().zip(&moved).map(|(r, m)| *r + *m).collect();
        SheetBend {
            largest: moved.iter().map(|m| m.length()).fold(0.0, f64::max),
            corners: [corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, -1.0), corner(-1.0, 1.0)],
            slope: largest_slope(&self.mesh, &bent),
        }
    }
}

/// How far the mesh of the sheet is bent.
#[derive(Debug, Clone, Copy)]
struct SheetBend {
    /// The longest way a point of the mesh has moved, metres.
    largest: f64,
    /// How far the corners have moved along the sheet's normal, metres:
    /// front left, front right, rear left, rear right.
    corners: [f64; 4],
    /// The largest angle between a triangle of the mesh and the flat sheet,
    /// degrees.
    slope: f64,
}

/// A hall too large to touch, for flights that are followed further than
/// the owner's hall lets them go.
fn open_air() -> Environment {
    let hall = Hall { start: -5_000.0, end: 5_000.0, half_width: 5_000.0, wall_height: 2_000.0, ..HALL };
    Environment { hall, ..Environment::default() }
}

/// The air as the sheet meets it in `state`, as `Equations::flow` (`sim/mod.rs`) has it,
/// with the terms of this test process.
fn flow_in<'a>(state: &RigidState, environment: &Environment, params: &'a AeroParams) -> Flow<'a> {
    Flow {
        air: state.orientation.inverse() * -state.velocity,
        omega: state.angular_velocity,
        density: environment.air_density,
        viscosity: environment.kinematic_viscosity,
        params,
        terms: terms(),
    }
}

/// How the sheet lies and moves, as a player reads it from the side.
#[derive(Debug, Clone, Copy)]
struct Attitude {
    /// Height of the centre of mass, metres.
    height: f64,
    /// m/s.
    speed: f64,
    /// The velocity above the horizon, degrees.
    path: f64,
    /// The nose above the horizon, degrees.
    nose: f64,
    /// The angle between the air and the sheet, degrees: 0 for air that
    /// meets the nose along the sheet, positive for air from below, ±180
    /// for air that meets the tail along the sheet.
    attack: f64,
    /// The turning rate about the span, rad/s, positive nose up.
    pitch_rate: f64,
}

impl Attitude {
    fn of(state: &RigidState) -> Attitude {
        let speed = state.velocity.length();
        let along = state.orientation.inverse() * state.velocity;
        Attitude {
            height: state.position.y,
            speed,
            path: (state.velocity.y / speed.max(1e-12)).clamp(-1.0, 1.0).asin().to_degrees(),
            nose: (state.orientation * DVec3::X).y.clamp(-1.0, 1.0).asin().to_degrees(),
            attack: (-along.y).atan2(along.x).to_degrees(),
            pitch_rate: state.angular_velocity.z,
        }
    }

    /// The angle between the velocity and the plane of the sheet, degrees,
    /// whichever edge leads: 0 to 90.
    fn off_its_plane(self) -> f64 {
        self.attack.to_radians().sin().abs().asin().to_degrees()
    }
}

/// The torque of the air about the span of the stiff sheet, by its cause,
/// N·m, positive nose up, as the guard on the power of the air loads left
/// it.
#[derive(Debug, Clone, Copy, Default)]
struct PitchTorque {
    /// Attached flow on the sheet as it moves, if it did not turn: the lift
    /// of the lattice and of the side edges, ahead of the middle.
    attached_still: f64,
    /// What the turning changes in the attached flow.
    attached_turning: f64,
    /// The plate force of separated flow, ahead of the middle on the side
    /// the air comes from.
    separated: f64,
    /// The rotational lift of separated flow. It acts at the middle of
    /// each strip: on a flat sheet it has an arm only while the air comes
    /// from the side as well, so that the lattices of other directions
    /// count.
    rotational_lift: f64,
    /// The turning drag of separated flow.
    turning_drag: f64,
    /// Skin friction.
    friction: f64,
}

impl PitchTorque {
    fn sum(self) -> f64 {
        self.attached_still
            + self.attached_turning
            + self.separated
            + self.rotational_lift
            + self.turning_drag
            + self.friction
    }
}

/// The loads of the two groups of the guard and the torque of the other
/// loads by cause, summed over the strips, before the guard.
#[derive(Debug, Clone, Copy, Default)]
struct Sums {
    attached: (DVec3, DVec3),
    rest: (DVec3, DVec3),
    separated: DVec3,
    rotational_lift: DVec3,
    friction: DVec3,
}

fn sums(model: &FlightModel, flow: &Flow) -> Sums {
    let lattices = model.lattices();
    strip_air_loads(lattices, flow, |_, _| None).fold(
        Sums::default(),
        |sum, WeightedAirLoad { lattice, strip, weight, load }| {
            let strip = &lattices[lattice].strips[strip];
            let [attached, rest] = load.groups().map(|group| group.scaled(weight));
            Sums {
                attached: (sum.attached.0 + attached.force, sum.attached.1 + attached.torque),
                rest: (sum.rest.0 + rest.force, sum.rest.1 + rest.torque),
                separated: sum.separated + rest.lever.cross(strip.normal),
                rotational_lift: sum.rotational_lift + strip.centre.cross(load.rotational_lift * weight),
                friction: sum.friction + strip.centre.cross(load.friction * weight),
            }
        },
    )
}

/// The torque about the span of the stiff sheet in `flow`, by cause, the
/// air force along the sheet's normal, N, and the shares the guard kept.
fn pitch_torque(model: &FlightModel, flow: &Flow) -> (PitchTorque, f64, EnergyGuard) {
    let moving = sums(model, flow);
    let still = sums(model, &Flow { omega: DVec3::ZERO, ..*flow });
    let guard = match flow.terms.guard {
        true => EnergyGuard::new(power(moving.attached, flow), power(moving.rest, flow)),
        false => EnergyGuard { attached: 1.0, rest: 1.0 },
    };
    let turning_drag = moving.rest.1 - moving.separated - moving.rotational_lift - moving.friction;
    let torque = PitchTorque {
        attached_still: still.attached.1.z * guard.attached,
        attached_turning: (moving.attached.1.z - still.attached.1.z) * guard.attached,
        separated: moving.separated.z * guard.rest,
        rotational_lift: moving.rotational_lift.z * guard.rest,
        turning_drag: turning_drag.z * guard.rest,
        friction: moving.friction.z * guard.rest,
    };
    let normal = moving.attached.0.y * guard.attached + moving.rest.0.y * guard.rest;
    (torque, normal, guard)
}

/// One moment of a recorded flight.
#[derive(Debug, Clone)]
struct Moment {
    time: f64,
    state: RigidState,
    /// The sizes of the bending shapes, metres; empty for a stiff flight.
    sizes: Vec<f64>,
    /// The force of the air along the sheet's normal, N, and its torque
    /// about the span, N·m, as the flight has them: on the bent sheet for a
    /// bending flight. Without the force of the turning air (D103), which
    /// lies in the sheet's plane.
    air: (f64, f64),
}

/// A flight from the release to its end, or to `longest` seconds.
struct Flown {
    moments: Vec<Moment>,
    ending: Option<Ending>,
    guard: EnergyGuardActivity,
}

fn fly(mut simulation: Simulation, longest: f64) -> Flown {
    let moment = |simulation: &Simulation| Moment {
        time: simulation.time(),
        state: *simulation.state(),
        sizes: simulation.shape().map_or(Vec::new(), |shape| shape.sizes().to_vec()),
        air: simulation
            .surface_loads()
            .iter()
            .fold((0.0, 0.0), |sum, load| (sum.0 + load.force.y, sum.1 + load.torque.z)),
    };
    let mut moments = vec![moment(&simulation)];
    let steps = (longest / PHYSICS_DT).round() as usize;
    for _ in 0..steps {
        let ended = simulation.advance().is_some();
        moments.push(moment(&simulation));
        if ended {
            break;
        }
    }
    Flown { moments, ending: simulation.ending(), guard: simulation.energy_guard() }
}

impl Flown {
    fn landing(&self) -> (f64, f64) {
        let landing = self.ending.and_then(|ending| ending.landing()).expect("the flight lands");
        (landing.distance, landing.time)
    }

    fn end(&self) -> Attitude {
        Attitude::of(&self.moments.last().expect("the release").state)
    }

    /// The last stretch of the flight in which the sheet moved within
    /// `within` degrees of its own plane, whichever edge first, on a path
    /// steeper than 60° below the horizon: how long it lasted, seconds, and
    /// the attitude at its start. `None` if the flight does not end so.
    fn dive_at_the_end(&self, within: f64) -> Option<(f64, Attitude)> {
        let dives = |moment: &Moment| {
            let attitude = Attitude::of(&moment.state);
            attitude.off_its_plane() < within && attitude.path < -60.0
        };
        let start = self.moments.iter().rposition(|moment| !dives(moment)).map_or(0, |last| last + 1);
        let first = self.moments.get(start)?;
        Some((self.moments.last()?.time - first.time, Attitude::of(&first.state)))
    }

    /// The moments at which the sheet stood still in the air: the lows of
    /// its speed below 1 m/s, seconds and the attitude there.
    fn stops(&self) -> Vec<(f64, Attitude)> {
        let speed = |moment: &Moment| moment.state.velocity.length();
        self.moments
            .windows(3)
            .filter(|w| speed(&w[1]) < 1.0 && speed(&w[1]) <= speed(&w[0]) && speed(&w[1]) < speed(&w[2]))
            .map(|w| (w[1].time, Attitude::of(&w[1].state)))
            .collect()
    }

    /// The net turn about the span over the flight, degrees.
    fn turned(&self) -> f64 {
        self.moments.iter().map(|moment| moment.state.angular_velocity.z * PHYSICS_DT).sum::<f64>().to_degrees()
    }

    fn highest(&self) -> f64 {
        self.moments.iter().map(|moment| moment.state.position.y).fold(0.0, f64::max)
    }

    /// One line on how the flight went.
    fn line(&self) -> String {
        let (end, stops) = (self.end(), self.stops());
        let landing = self
            .ending
            .and_then(|ending| ending.landing())
            .map_or("in the air".to_owned(), |l| format!("{:6.2} m in {:5.2} s", l.distance, l.time));
        let dive = self.dive_at_the_end(3.0).map_or("no dive at the end".to_owned(), |(seconds, from)| {
            format!("dive for the last {seconds:.2} s from {:.2} m", from.height)
        });
        format!(
            "{landing}; highest {:.2} m; stops {:?}; turned {:+.0}°; at the end {:.1} m/s, path {:+.0}°, nose {:+.0}°, air at {:+.1}°; {dive}; guard: strips {} steps (least {:.2}), force {} steps (least {:.2})",
            self.highest(),
            stops.iter().map(|(time, _)| (time * 100.0).round() / 100.0).collect::<Vec<f64>>(),
            self.turned(),
            end.speed,
            end.path,
            end.nose,
            end.attack,
            self.guard.strips.steps,
            self.guard.strips.least_kept,
            self.guard.turning.steps,
            self.guard.turning.least_kept,
        )
    }
}

/// The owner's three throws land where his result cards said: the probe
/// flies his throws and not similar ones. The session's log holds the
/// distance and the time of each (`landed`, throws 23, 26 and 28).
#[test]
fn the_owners_throws_of_the_blank_sheet_land_where_his_cards_said() {
    let sheet = Sheet::new();
    for throw in [STIFF, DIVE, GOOD] {
        let flight = sheet.flight(throw.params(), throw.bends, Environment::default(), AeroParams::default());
        let (distance, seconds) = fly(flight, 10.0).landing();
        println!("throw {}: {distance:.6} m in {seconds:.6} s", throw.number);
        assert!((distance - throw.distance).abs() < 1e-6 && (seconds - throw.seconds).abs() < 1e-6, "{throw:?}");
    }
}

/// Question 1: "the paper goes completely vertical". The stiff sheet ends
/// its flight nose first along its own plane: for the last 0.35 s the air
/// meets it within 1° of its plane, it does not turn (below 0.5 rad/s),
/// its path is steeper than 85°, and it speeds up to more than 5 m/s. It
/// stood still in the air twice before, each time on edge.
#[test]
fn the_stiff_sheet_ends_in_a_dive_along_its_own_plane() {
    let sheet = Sheet::new();
    let flown = fly(sheet.flight(STIFF.params(), false, Environment::default(), AeroParams::default()), 10.0);
    let (seconds, from) = flown.dive_at_the_end(1.0).expect("a dive at the end");
    println!("{}", flown.line());
    assert!(seconds > 0.35 && from.height > 1.5, "{seconds} s from {from:?}");
    let last = flown.moments.iter().filter(|moment| moment.time > STIFF.seconds - 0.35);
    for attitude in last.map(|moment| Attitude::of(&moment.state)) {
        assert!(
            attitude.attack.abs() < 1.0 && attitude.path < -85.0 && attitude.pitch_rate.abs() < 0.5,
            "{attitude:?}"
        );
    }
    assert!(flown.end().speed > 5.0);
    let stops = flown.stops();
    assert_eq!(stops.len(), 2, "{stops:?}");
    assert!(stops.iter().all(|(_, attitude)| attitude.nose.abs() > 75.0), "{stops:?}");
}

/// Question 2: the "weird dive at the end" of the bending sheet at 14 m/s.
/// It is the same motion with the other edge first: after 0.2 s the sheet
/// stands on edge at 2.5 m/s, and from 0.45 s to the floor the air meets
/// its tail within 2° of its plane on a path steeper than 69°.
#[test]
fn the_bending_sheet_thrown_hard_and_flat_ends_tail_first_along_its_plane() {
    let sheet = Sheet::new();
    let flown = fly(sheet.flight(DIVE.params(), true, Environment::default(), AeroParams::default()), 10.0);
    println!("{}", flown.line());
    let (seconds, from) = flown.dive_at_the_end(2.0).expect("a dive at the end");
    assert!(seconds > 0.35 && from.height > 1.8, "{seconds} s from {from:?}");
    for attitude in flown.moments.iter().filter(|m| m.time > 0.45).map(|m| Attitude::of(&m.state)) {
        assert!(attitude.attack.abs() > 178.0 && attitude.path < -69.0, "{attitude:?}");
    }
    assert!(flown.end().speed > 5.5);
}

/// Question 3: the bending model bends the sheet, and neither the card nor
/// the picture can show it. In the throw at 14 m/s a point of the sheet
/// moves more than 10 mm out of the flat sheet. The card's number is the
/// largest turn of a part against its fold line, and a sheet has no fold
/// line: 0°. The picture draws `FlexModel::bent`, which moves each panel as
/// one flat piece, and a sheet is one panel: its corners stay where the
/// stiff sheet has them, within a hundredth of a millimetre.
#[test]
fn the_bend_of_a_blank_sheet_reaches_neither_the_card_nor_the_picture() {
    let sheet = Sheet::new();
    let flown = fly(sheet.flight(DIVE.params(), true, Environment::default(), AeroParams::default()), 10.0);
    let most = flown
        .moments
        .iter()
        .max_by(|a, b| sheet.bend(&a.sizes).largest.total_cmp(&sheet.bend(&b.sizes).largest))
        .expect("the release");
    let bend = sheet.bend(&most.sizes);
    println!("most bent at {:.3} s: {bend:?}", most.time);
    assert!(bend.largest > 0.010, "{bend:?}");
    let sizes = &most.sizes;
    let shape = Shape::new(Coordinates::from_slice(sizes), Coordinates::zeros(sizes.len()));
    // The card: `simulate_paper` takes the largest of these turns.
    assert!(sheet.flex.part_turns(&shape).iter().all(|turn| turn.length() == 0.0));
    // The picture: the throw screen draws this plane.
    let (flat, drawn) = (flat_sheet(), sheet.flex.bent(&shape));
    let corners = |plane: &PlaneGeometry| plane.panels()[0].outline().to_vec();
    assert_eq!(drawn.panels().len(), 1);
    for (drawn, flat) in corners(&drawn).iter().zip(corners(&flat)) {
        assert!(drawn.distance(flat) < 1e-5, "a corner is drawn {} m off the flat sheet", drawn.distance(flat));
    }
}

/// Question 1, what makes the dive last: attached flow on a sheet that
/// turns. At 5 m/s the air turns the stiff sheet nose up by 1.9 mN·m per
/// degree between air and sheet, and against its turning by 1.9 mN·m per
/// rad/s. The lift of the turning alone is 0.86 of the force that turns the
/// path of 5 g of paper as fast as the sheet turns, `m V ω`. So the path
/// follows the sheet, the air stays within a degree or two of the sheet,
/// and the two torques nearly cancel.
#[test]
fn attached_flow_turns_the_path_of_the_stiff_sheet_with_the_sheet() {
    let sheet = Sheet::new();
    let params = AeroParams::default();
    let speed = 5.0;
    let held = |attack: f64, rate: f64| {
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), terms: terms(), ..flow_at(&params, speed, attack) };
        let (torque, normal, _) = pitch_torque(&sheet.model, &flow);
        (torque.sum(), normal)
    };
    let (per_degree, _) = held(1.0, 0.0);
    let (per_rate, lift_of_turning) = held(0.0, 1.0);
    println!("{:.3} mN·m per degree, {:.3} mN·m per rad/s", per_degree * 1e3, per_rate * 1e3);
    assert!((1.7e-3..2.0e-3).contains(&per_degree), "{per_degree}");
    assert!((-2.1e-3..-1.8e-3).contains(&per_rate), "{per_rate}");
    let turns_the_path = sheet.model.mass() * speed;
    println!("the lift of 1 rad/s is {:.2} of m V ω", lift_of_turning / turns_the_path);
    assert!((0.8..0.95).contains(&(lift_of_turning / turns_the_path)));
}

/// Question 1, how long the dive lasts: the stiff sheet let go in open air
/// nose down at 3 m/s, with the air 1° off its plane, falls more than 7 m
/// before its path is level; let go 10° off, less than 2.5 m. The owner's
/// sheet starts its dive 2.2 m above the floor with the air turning to
/// 0.1° off its plane.
#[test]
fn the_dive_of_the_stiff_sheet_lasts_longer_than_the_room_is_high() {
    let sheet = Sheet::new();
    let fall_to_level = |attack: f64| {
        let throw = ThrowParams {
            speed: 3.0,
            elevation: Angle::from_degrees(-88.0),
            pitch_offset: Angle::from_degrees(attack),
            release_height: 1_000.0,
            ..ThrowParams::default()
        };
        let flown = fly(sheet.flight(throw, false, open_air(), AeroParams::default()), 8.0);
        let level = flown.moments.iter().find(|moment| Attitude::of(&moment.state).path > 0.0).expect("it levels");
        1_000.0 - level.state.position.y
    };
    let (small, large) = (fall_to_level(1.0), fall_to_level(10.0));
    println!("{small:.2} m from 1°, {large:.2} m from 10°");
    assert!(small > 7.0 && large < 2.5);
}

/// Question 2, the cause of the dive: the size of the bend. The bending
/// model lets the sheet go at 14 m/s bent by more than 100 mm with paper
/// more than 60° off the flat sheet, far outside the small bends its
/// straight-line shapes are made for. Bent so, it carries less than a
/// quarter of the stiff sheet's air load. That sheet rears up: within 0.2 s
/// the air is beyond the stall angle of 35.5°. The stiff sheet in the same
/// throw keeps the air within 6° and lands beyond 8 m, and so does paper
/// ten times as stiff, which bends by less than 20 mm.
#[test]
fn the_dive_of_the_hard_throw_comes_from_the_size_of_the_bend() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let most_off = |flown: &Flown, seconds: f64| {
        let early = flown.moments.iter().take_while(|moment| moment.time <= seconds);
        early.map(|moment| Attitude::of(&moment.state).off_its_plane()).fold(0.0, f64::max)
    };
    let sheet = Sheet::new();
    let bending = fly(sheet.flight(DIVE.params(), true, environment, params), 10.0);
    let released = sheet.bend(&bending.moments[0].sizes);
    assert!(released.largest > 0.100 && released.slope > 60.0, "{released:?}");
    assert!(most_off(&bending, 0.2) > 35.5);
    // What the bend does: in the air of the release the bent sheet carries
    // less than a quarter of the stiff sheet's load, turning or not. The
    // lift of turning shrinks with it and no longer turns the path.
    for rate in [0.0, 5.0] {
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), terms: terms(), ..flow_at(&params, DIVE.speed, 5.0) };
        let lift = |sizes: &[f64]| load_at(&sheet.flex, &flow, sizes).force.y;
        let (bent, flat) = (lift(&bending.moments[0].sizes), lift(&[0.0; MAX_SHAPE_COORDINATES]));
        assert!(bent > 0.0 && bent < 0.25 * flat, "{bent} N bent, {flat} N flat, turning at {rate} rad/s");
    }
    assert!(matches!(bending.ending, Some(Ending::Landed(_))), "a sheet has no part that folds up");

    let stiff = fly(sheet.flight(DIVE.params(), false, environment, params), 10.0);
    assert!(most_off(&stiff, 0.4) < 6.0 && stiff.landing().0 > 8.0, "{}", stiff.line());

    let paper = StiffnessParams::default();
    let tenfold = StiffnessParams {
        modulus_machine: paper.modulus_machine * 10.0,
        modulus_cross: paper.modulus_cross * 10.0,
        ..paper
    };
    let stiffer = Sheet::of(&flat_sheet(), tenfold);
    let flown = fly(stiffer.flight(DIVE.params(), true, environment, params), 10.0);
    let released = stiffer.bend(&flown.moments[0].sizes);
    println!("ten times as stiff: {released:?}; {}", flown.line());
    assert!(released.largest < 0.020, "{released:?}");
    assert!(most_off(&flown, 0.4) < 6.0 && (flown.landing().0 - stiff.landing().0).abs() < 0.1);
}

/// One line per moment: where the sheet is, how it lies, the torque of the
/// air about its span by cause (for the bending sheet: on the stiff sheet
/// in the same motion), and the bend.
fn print_series(sheet: &Sheet, flown: &Flown, every: f64) {
    let (environment, params) = (Environment::default(), AeroParams::default());
    println!(
        "    t      x      y     V   path   nose    air  rate  load | torque about the span, mN·m: attached still, attached turning, separated, rotational lift, turning drag, friction, sum | kept | bend: largest mm, corners mm, slope °"
    );
    let stride = (every / PHYSICS_DT).round() as usize;
    let last = flown.moments.len() - 1;
    for (_, moment) in flown.moments.iter().enumerate().filter(|(i, _)| i % stride == 0 || *i == last) {
        let attitude = Attitude::of(&moment.state);
        let flow = flow_in(&moment.state, &environment, &params);
        let (torque, normal, guard) = pitch_torque(&sheet.model, &flow);
        let weight = sheet.model.mass() * environment.gravity;
        let bend = match moment.sizes.is_empty() {
            true => String::new(),
            false => {
                let bend = sheet.bend(&moment.sizes);
                let corners = bend.corners.map(|c| format!("{:+.1}", c * 1e3)).join(" ");
                format!(
                    " | {:5.1}, {corners}, {:4.1} | on the bent sheet: load {:+5.1}, torque {:+7.2}",
                    bend.largest * 1e3,
                    bend.slope,
                    moment.air.0 / weight,
                    moment.air.1 * 1e3
                )
            }
        };
        println!(
            "{:5.2} {:6.2} {:6.2} {:5.2} {:+6.1} {:+6.1} {:+6.1} {:+5.2} {:+5.1} | {:+7.2} {:+7.2} {:+7.2} {:+6.2} {:+7.2} {:+6.2} {:+7.2} | {:.2} {:.2}{bend}",
            moment.time,
            moment.state.position.x,
            attitude.height,
            attitude.speed,
            attitude.path,
            attitude.nose,
            attitude.attack,
            attitude.pitch_rate,
            normal / weight,
            torque.attached_still * 1e3,
            torque.attached_turning * 1e3,
            torque.separated * 1e3,
            torque.rotational_lift * 1e3,
            torque.turning_drag * 1e3,
            torque.friction * 1e3,
            torque.sum() * 1e3,
            guard.attached,
            guard.rest,
        );
    }
}

/// Questions 1 to 3: the owner's three throws in numbers over time.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_owners_throws_in_numbers() {
    let sheet = Sheet::new();
    println!(
        "the sheet: {:.2} g, {} bending shapes at {:.1?} Hz",
        sheet.model.mass() * 1e3,
        sheet.flex.coordinates(),
        sheet.flex.frequencies()
    );
    for (throw, every) in [(STIFF, 0.1), (DIVE, 0.05), (GOOD, 0.1)] {
        let paper = if throw.bends { "bending" } else { "stiff" };
        println!("\nthrow {}: {} m/s, {}° up, {paper} paper", throw.number, throw.speed, throw.elevation);
        let flight = sheet.flight(throw.params(), throw.bends, Environment::default(), AeroParams::default());
        println!("released {:?}", flight.release_shape());
        let flown = fly(flight, 10.0);
        println!("{}", flown.line());
        print_series(&sheet, &flown, every);
    }
}

/// Question 1: the stiff throw and the two bending throws flown with the
/// terms of this test process (`SHEET_TERMS`, `E4_MOMENT`), stiff and
/// bending. Run it once per term.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_throws_with_the_terms_of_this_run() {
    let sheet = Sheet::new();
    println!("{}; {}", terms().label(), moment().label());
    for throw in [STIFF, DIVE, GOOD] {
        for bends in [false, true] {
            let flight = sheet.flight(throw.params(), bends, Environment::default(), AeroParams::default());
            let paper = if bends { "bending" } else { "stiff  " };
            println!("throw {} {paper}: {}", throw.number, fly(flight, 20.0).line());
        }
    }
}

/// Question 1: the stiff throw with one number of `AeroParams` changed at a
/// time, each to half and to twice its value (the stall angle by 7° down
/// and up).
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_stiff_throw_with_one_number_changed() {
    let sheet = Sheet::new();
    let program = AeroParams::default();
    let degrees = Angle::from_degrees;
    let cases = [
        ("the program", program),
        ("stall angle 7°", AeroParams { stall_angle: degrees(7.0), ..program }),
        ("stall angle 21°", AeroParams { stall_angle: degrees(21.0), ..program }),
        ("stall width 3°", AeroParams { stall_width: degrees(3.0), ..program }),
        ("stall width 12°", AeroParams { stall_width: degrees(12.0), ..program }),
        ("centre of pressure shift 0", AeroParams { pressure_centre_shift: 0.0, ..program }),
        ("centre of pressure shift 7", AeroParams { pressure_centre_shift: 7.0, ..program }),
        ("rotational lift 0", AeroParams { rotational_lift: 0.0, ..program }),
        ("rotational lift 2.2", AeroParams { rotational_lift: 2.2, ..program }),
        ("extra friction 0", AeroParams { extra_friction: 0.0, ..program }),
        ("extra friction 0.016", AeroParams { extra_friction: 0.016, ..program }),
    ];
    println!("{}; {}", terms().label(), moment().label());
    for (name, params) in cases {
        let flown = fly(sheet.flight(STIFF.params(), false, Environment::default(), params), 20.0);
        println!("{name:<28} {}", flown.line());
    }
}

/// Question 1: is the dive a chance of this one throw? The stiff sheet
/// thrown a little slower, faster, flatter and steeper, and from higher up.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_stiff_throw_and_its_neighbours() {
    let sheet = Sheet::new();
    println!("{}; {}", terms().label(), moment().label());
    for (speed, elevation, height) in [
        (7.5, 17.5, 1.8),
        (7.0, 17.5, 1.8),
        (7.25, 17.5, 1.8),
        (7.75, 17.5, 1.8),
        (8.0, 17.5, 1.8),
        (7.5, 12.5, 1.8),
        (7.5, 15.0, 1.8),
        (7.5, 20.0, 1.8),
        (7.5, 22.5, 1.8),
        (5.8, 17.5, 1.8),
        (7.5, 17.5, 3.8),
        (7.5, 17.5, 9.8),
    ] {
        let flight =
            sheet.flight(thrown(speed, elevation, height), false, Environment::default(), AeroParams::default());
        println!("{speed:5.2} m/s {elevation:4.1}° from {height:3.1} m: {}", fly(flight, 20.0).line());
    }
}

/// Question 1: what holds the sheet in the dive. The stiff sheet let go in
/// open air nose down at 3 m/s on a path 88° below the horizon, with the
/// air a small angle off its plane: the angle, the turning rate, the load
/// and the torques over the first two seconds, then how the flight goes on.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_dive_from_a_small_angle() {
    let sheet = Sheet::new();
    let (environment, params) = (open_air(), AeroParams::default());
    println!("{}; {}", terms().label(), moment().label());
    for attack in [0.1, 1.0, 3.0, 10.0] {
        let throw = ThrowParams {
            speed: 3.0,
            elevation: Angle::from_degrees(-88.0),
            pitch_offset: Angle::from_degrees(attack),
            release_height: 1_000.0,
            ..ThrowParams::default()
        };
        let flown = fly(sheet.flight(throw, false, environment, params), 8.0);
        let level = flown.moments.iter().find(|moment| Attitude::of(&moment.state).path > 0.0);
        let stalled = flown.moments.iter().find(|moment| Attitude::of(&moment.state).off_its_plane() > 15.0);
        let fallen = |moment: &Moment| 1_000.0 - moment.state.position.y;
        println!(
            "\nlet go with the air {attack}° off the sheet: path level after {}; air more than 15° off the sheet after {}",
            level.map_or("never in 8 s".to_owned(), |m| format!("{:.2} s and {:.1} m of fall", m.time, fallen(m))),
            stalled.map_or("never in 8 s".to_owned(), |m| format!("{:.2} s and {:.1} m of fall", m.time, fallen(m))),
        );
        println!(
            "    t  fallen     V   path    air  rate  load | attached still, attached turning, separated, turning drag, sum, mN·m"
        );
        for moment in flown.moments.iter().step_by(400).take_while(|moment| moment.time <= 2.0) {
            let attitude = Attitude::of(&moment.state);
            let (torque, normal, _) = pitch_torque(&sheet.model, &flow_in(&moment.state, &environment, &params));
            println!(
                "{:5.2} {:7.2} {:5.2} {:+6.1} {:+6.2} {:+5.2} {:+5.2} | {:+7.3} {:+7.3} {:+7.3} {:+7.3} {:+7.3}",
                moment.time,
                fallen(moment),
                attitude.speed,
                attitude.path,
                attitude.attack,
                attitude.pitch_rate,
                normal / (sheet.model.mass() * environment.gravity),
                torque.attached_still * 1e3,
                torque.attached_turning * 1e3,
                torque.separated * 1e3,
                torque.turning_drag * 1e3,
                torque.sum() * 1e3,
            );
        }
    }
}

/// Question 1: the torque of the air about the span of the sheet held in a
/// stream of 5 m/s, per degree of the angle and per rad/s of turning, and
/// the angle at which the two cancel in a turn.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_torque_of_the_held_sheet_by_angle_and_turning() {
    let sheet = Sheet::new();
    let params = AeroParams::default();
    let speed = 5.0;
    let at = |attack: f64, rate: f64| {
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), terms: terms(), ..flow_at(&params, speed, attack) };
        pitch_torque(&sheet.model, &flow)
    };
    println!("air at 5 m/s; torque in mN·m, the force along the normal in weights");
    println!("angle °  rate rad/s | attached still, attached turning, separated, turning drag, sum | load");
    for (attack, rate) in
        [(1.0, 0.0), (3.0, 0.0), (5.0, 0.0), (10.0, 0.0), (20.0, 0.0), (0.0, 1.0), (0.0, 3.0), (3.0, 3.0), (5.0, 3.0)]
    {
        let (torque, normal, _) = at(attack, rate);
        println!(
            "{attack:7.1} {rate:10.1} | {:+7.3} {:+7.3} {:+7.3} {:+7.3} {:+7.3} | {:+5.2}",
            torque.attached_still * 1e3,
            torque.attached_turning * 1e3,
            torque.separated * 1e3,
            torque.turning_drag * 1e3,
            torque.sum() * 1e3,
            normal / (sheet.model.mass() * GRAVITY),
        );
    }
    let inertia = sheet.model.inertia().z_axis.z;
    let added = sheet.model.added_mass();
    println!(
        "mass {:.2} g, air that moves with it along the normal {:.2} g; inertia about the span {:.2e} kg·m², of the air {:.2e}",
        sheet.model.mass() * 1e3,
        added[1][1] * 1.225 * 1e3,
        inertia,
        added[5][5] * 1.225
    );
}

/// Question 2: the two bending throws beside the same throws of stiff
/// paper, and their neighbours in speed and angle.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_bending_throws_and_their_neighbours() {
    let sheet = Sheet::new();
    println!("{}; {}", terms().label(), moment().label());
    for (speed, elevation) in [
        (14.0, 3.0),
        (12.0, 3.0),
        (13.0, 3.0),
        (15.0, 3.0),
        (16.0, 3.0),
        (14.0, 0.0),
        (14.0, 6.0),
        (14.0, 10.0),
        (14.0, 19.5),
        (15.4, 19.5),
        (15.4, 3.0),
        (15.4, 10.0),
        (9.5, 17.5),
        (9.0, 19.5),
        (7.5, 17.5),
    ] {
        for bends in [true, false] {
            let flight =
                sheet.flight(thrown(speed, elevation, 1.8), bends, Environment::default(), AeroParams::default());
            let release = flight.release_shape();
            let flown = fly(flight, 20.0);
            let most = flown.moments.iter().map(|moment| sheet.bend(&moment.sizes).largest).fold(0.0, f64::max);
            let paper =
                if bends { format!("bending ({release:?}, up to {:.0} mm)", most * 1e3) } else { "stiff".to_owned() };
            println!("{speed:5.1} m/s {elevation:4.1}° {paper}: {}", flown.line());
        }
    }
}

/// Question 3: how far the bending model bends the sheet in the owner's two
/// bending throws: the largest way of a point, the corners along the
/// normal, the steepest triangle, and the sizes of the bending shapes.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_bend_of_the_sheet_over_the_bending_throws() {
    let sheet = Sheet::new();
    let rest = sheet.mesh.rest();
    for (k, mode) in sheet.flex.modes().iter().enumerate() {
        // Where the shape is largest, and whether it bends along the
        // sheet's length, across it, or twists it.
        let at = (0..rest.len()).max_by(|&a, &b| mode.pattern[a].length().total_cmp(&mode.pattern[b].length()));
        let at = rest[at.expect("points")];
        let bend =
            sheet.bend(&(0..sheet.flex.coordinates()).map(|i| if i == k { 0.01 } else { 0.0 }).collect::<Vec<_>>());
        println!(
            "shape {k}: {:.1} Hz, largest at x {:+.0} mm, z {:+.0} mm; at a size of 10 mm the corners stand at {:?} mm",
            mode.frequency(),
            at.x * 1e3,
            at.z * 1e3,
            bend.corners.map(|c| (c * 1e4).round() / 10.0)
        );
    }
    for throw in [DIVE, GOOD] {
        println!("\nthrow {}: {} m/s, {}° up", throw.number, throw.speed, throw.elevation);
        let flown = fly(sheet.flight(throw.params(), true, Environment::default(), AeroParams::default()), 10.0);
        println!(
            "    t      V    air | largest mm | corners mm: front left, front right, rear left, rear right | slope ° | sizes of the shapes, mm"
        );
        let last = flown.moments.len() - 1;
        for (_, moment) in flown.moments.iter().enumerate().filter(|(i, _)| i % 50 == 0 || *i == last) {
            let (attitude, bend) = (Attitude::of(&moment.state), sheet.bend(&moment.sizes));
            println!(
                "{:5.3} {:6.2} {:+6.1} | {:6.1} | {} | {:5.1} | {}",
                moment.time,
                attitude.speed,
                attitude.attack,
                bend.largest * 1e3,
                bend.corners.map(|c| format!("{:+6.1}", c * 1e3)).join(" "),
                bend.slope,
                moment.sizes.iter().map(|size| format!("{:+.1}", size * 1e3)).collect::<Vec<_>>().join(" "),
            );
        }
        let most =
            flown.moments.iter().map(|moment| sheet.bend(&moment.sizes)).max_by(|a, b| a.largest.total_cmp(&b.largest));
        println!("most bent: {:?}", most.expect("the release"));
    }
}

/// Question 2: is the size of the bend the cause of the dive? The throw at
/// 14 m/s with paper 0.3 to 1000 times as stiff as copy paper (both moduli
/// of `StiffnessParams`), beside the stiff sheet.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_hard_throw_by_the_stiffness_of_the_paper() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    let paper = StiffnessParams::default();
    for factor in [0.3, 1.0, 3.0, 10.0, 30.0, 100.0, 1000.0] {
        let stiffness = StiffnessParams {
            modulus_machine: paper.modulus_machine * factor,
            modulus_cross: paper.modulus_cross * factor,
            ..paper
        };
        let sheet = Sheet::of(&flat_sheet(), stiffness);
        let flown = fly(sheet.flight(DIVE.params(), true, environment, params), 20.0);
        let bends = flown.moments.iter().map(|moment| sheet.bend(&moment.sizes));
        let (first, most) = (sheet.bend(&flown.moments[0].sizes), bends.map(|b| b.largest).fold(0.0, f64::max));
        let rate = flown.moments.iter().map(|m| m.state.angular_velocity.z).fold(0.0, f64::max);
        let off = flown.moments.iter().take(800).map(|m| Attitude::of(&m.state).off_its_plane()).fold(0.0, f64::max);
        println!(
            "{factor:6.1} times as stiff, {} shapes from {:.1} Hz: released bent by {:.1} mm ({:.1}°), most {:.1} mm; turns at up to {rate:.1} rad/s, air up to {off:.0}° off the sheet in the first 0.4 s; {}",
            sheet.flex.coordinates(),
            sheet.flex.frequencies()[0],
            first.largest * 1e3,
            first.slope,
            most * 1e3,
            flown.line()
        );
    }
    let sheet = Sheet::new();
    let flown = fly(sheet.flight(DIVE.params(), false, environment, params), 20.0);
    let rate = flown.moments.iter().map(|m| m.state.angular_velocity.z).fold(0.0, f64::max);
    println!("stiff: turns at up to {rate:.1} rad/s; {}", flown.line());
}

/// An A4 sheet of `gsm` g/m², flat, flying along its long side: the flat
/// sheet of the fixtures in another paper. The thickness grows with the
/// weight as for the same kind of paper.
fn sheet_of(gsm: f64) -> PlaneGeometry {
    let flat = flat_sheet();
    let paper =
        Paper { grammage: Grammage::from_gsm(gsm), thickness: Thickness::from_mm(0.1 * gsm / 80.0), ..*flat.paper() };
    PlaneGeometry::new(paper, flat.panels().to_vec())
}

/// Question 1, the measurement that decides: a stiff A4 board held on edge,
/// long side upright, and let go from rest with its centre 2 m above the
/// floor, leaning by a small angle. Where the model lands it, for boards
/// of several weights. The flight ends when the lower edge touches the
/// floor, 1.85 m below where it starts; a stone falls that far in 0.61 s.
/// Run it with `SHEET_TERMS=no-lattice-turning` as well: the two tables
/// differ by more than a film from the side can miss.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn a_board_let_go_on_edge() {
    let (environment, params) = (Environment::default(), AeroParams::default());
    println!("{}; {}", terms().label(), moment().label());
    println!(
        "g/m²  leaning ° | s to the floor | landed m to the side its lower edge points to | at the floor: m/s, path °, the board ° off plumb, air ° off the board | largest air ° off the board"
    );
    // The last rows: the sheet of copy paper with its bending model.
    for (gsm, bends) in [(80.0, false), (160.0, false), (300.0, false), (600.0, false), (80.0, true)] {
        let sheet = Sheet::of(&sheet_of(gsm), StiffnessParams::default());
        for lean in [1.0, 3.0, 5.0, 10.0, 20.0] {
            // The board leans `lean` degrees off plumb and moves along its
            // own plane at 0.05 m/s, a speed the air does not feel.
            let throw = ThrowParams {
                speed: 0.05,
                elevation: Angle::from_degrees(-90.0 + lean),
                pitch_offset: Angle::ZERO,
                release_height: 2.0,
                ..ThrowParams::default()
            };
            let flown = fly(sheet.flight(throw, bends, environment, params), 20.0);
            let (last, end) = (flown.moments.last().expect("the release"), flown.end());
            let off =
                flown.moments.iter().map(|m| Attitude::of(&m.state).off_its_plane()).skip(100).fold(0.0, f64::max);
            println!(
                "{gsm:4.0}{} {lean:8.1} | {:14.2} | {:+32.2} | {:.1}, {:+.0}, {:+.0}, {:+.1} | {off:.1}",
                if bends { "b" } else { " " },
                last.time,
                last.state.position.x,
                end.speed,
                end.path,
                90.0 + end.nose,
                end.attack,
            );
        }
    }
}

/// Question 2, inside the cause: what the bend does to the air load. The
/// sheet stands in the air of the release of throw 26 (14 m/s, 5° from
/// below), bent by a share of the shape it is let go in, and turns nose up
/// at 0 to 10 rad/s. The load and the torque about the span as the bending
/// model computes them (`bent_load`), then the same for one bending shape
/// at a time.
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_load_of_the_bent_sheet_by_bend_and_turning() {
    let sheet = Sheet::new();
    let params = AeroParams::default();
    let flight = sheet.flight(DIVE.params(), true, Environment::default(), params);
    let released = flight.shape().expect("a bending flight").sizes().to_vec();
    let weight = sheet.model.mass() * GRAVITY;
    let load = |sizes: &[f64], rate: f64| {
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), terms: terms(), ..flow_at(&params, DIVE.speed, 5.0) };
        let load = load_at(&sheet.flex, &flow, sizes);
        (load.force.y / weight, load.torque.z * 1e3)
    };
    let rates = [0.0, 2.0, 5.0, 10.0];
    let row =
        |sizes: &[f64]| rates.map(|rate| load(sizes, rate)).map(|(f, t)| format!("{f:+6.1} {t:+7.1}")).join(" | ");
    println!("load in weights and torque in mN·m at {rates:?} rad/s");
    for share in [0.0, 0.03, 0.1, 0.3, 0.6, 1.0] {
        let sizes: Vec<f64> = released.iter().map(|size| size * share).collect();
        let bend = sheet.bend(&sizes);
        println!(
            "{share:4.2} of the release shape ({:5.1} mm, {:4.1}°): {}",
            bend.largest * 1e3,
            bend.slope,
            row(&sizes)
        );
    }
    for shape in 0..released.len() {
        let sizes: Vec<f64> = (0..released.len()).map(|k| if k == shape { released[k] } else { 0.0 }).collect();
        println!("shape {shape} alone at {:+6.1} mm: {}", released[shape] * 1e3, row(&sizes));
    }
}

/// Questions 2 and 3: how far the bending model bends the sheet by the
/// speed of the throw (nose 5° above the path, 10° up): at the release, at
/// the most, and for how long the steepest paper stands beyond the fold
/// limit of 45° that ends the flight of a plane with parts (D49).
#[test]
#[ignore = "prints an investigation, asserts nothing"]
fn the_bend_of_the_sheet_by_the_speed_of_the_throw() {
    let sheet = Sheet::new();
    println!("m/s | released bent by mm, steepest paper ° | most mm, ° | s beyond 45° | lands");
    for speed in [3.0, 4.0, 5.0, 6.0, 7.5, 9.0, 10.0, 12.0, 14.0, 16.0] {
        let flight = sheet.flight(thrown(speed, 10.0, 1.8), true, Environment::default(), AeroParams::default());
        let flown = fly(flight, 20.0);
        let bends: Vec<SheetBend> = flown.moments.iter().step_by(10).map(|moment| sheet.bend(&moment.sizes)).collect();
        let most = bends.iter().max_by(|a, b| a.largest.total_cmp(&b.largest)).expect("the release");
        let beyond = bends.iter().filter(|bend| bend.slope > 45.0).count() as f64 * 10.0 * PHYSICS_DT;
        let (distance, seconds) = flown.landing();
        println!(
            "{speed:4.1} | {:6.1} {:5.1} | {:6.1} {:5.1} | {beyond:5.2} | {distance:6.2} m in {seconds:5.2} s, {} stops",
            bends[0].largest * 1e3,
            bends[0].slope,
            most.largest * 1e3,
            most.slope,
            flown.stops().len()
        );
    }
}
