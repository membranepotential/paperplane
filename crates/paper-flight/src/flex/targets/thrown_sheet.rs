//! The owner's throws of a blank A4 sheet on 2026-12-12
//! (`docs/flight/blank-sheet.md`): the stiff sheet that ends in a dive along
//! its own plane, the bending sheet that does the same tail first, and the
//! bend that neither the card nor the picture shows.
//!
//! The seven tests assert what the page states. The investigations that
//! print its tables are in `paper-lab` (`bending/thrown_sheet.rs`).
//!
//! The sheet is `paper_fold::fixtures::flat_sheet`: the kept files of the
//! session fold to the same plane, and the three throws land where his
//! result cards said (the first test).

use paper_fold::fixtures::flat_sheet;
use paper_geom::{HALL, Hall};

use super::*;
use crate::aero::{EnergyGuard, WeightedAirLoad, power, strip_air_loads};
use crate::{Ending, EnergyGuardActivity, PHYSICS_DT, RigidState};

/// What every exact throw of the session's sheet shared: the heading and
/// the bank that the last aimed throw left in the panel, degrees.
pub const HEADING: f64 = -4.018_779_677_055_92;

pub const BANK: f64 = -0.698_858_501_619_071_7;

/// A throw of the owner's session `2026-12-12T20-25-04` with the blank
/// sheet, as its `thrown` and `landed` events hold it.
#[derive(Debug, Clone, Copy)]
pub struct OwnersThrow {
    /// The count of the throw in the session.
    pub number: u32,
    /// m/s.
    pub speed: f64,
    /// Degrees above the horizon.
    pub elevation: f64,
    /// Whether the switch "Paper bends" was on.
    pub bends: bool,
    /// Where the result card said it landed, metres from the throw line.
    pub distance: f64,
    /// Seconds in the air on the card.
    pub seconds: f64,
}

/// "18 degrees with 7.5 metres per second", stiff: the sheet that "goes
/// completely vertical".
pub const STIFF: OwnersThrow = OwnersThrow {
    number: 23,
    speed: 7.5,
    elevation: 17.5,
    bends: false,
    distance: 4.037_703_460_022_861,
    seconds: 2.546_094_155_304_238,
};

/// "Fourteen metres per second and three degrees", bending: the "weird dive
/// at the end".
pub const DIVE: OwnersThrow = OwnersThrow {
    number: 26,
    speed: 14.0,
    elevation: 3.0,
    bends: true,
    distance: 2.747_728_220_160_166,
    seconds: 0.810_749_465_275_196_2,
};

/// "15.4 metres per second and 20 degrees", bending: "it looks pretty
/// good".
pub const GOOD: OwnersThrow = OwnersThrow {
    number: 28,
    speed: 15.4,
    elevation: 19.5,
    bends: true,
    distance: 6.584_191_441_514_056,
    seconds: 2.275_873_815_475_601,
};

impl OwnersThrow {
    pub fn params(self) -> ThrowParams {
        thrown(self.speed, self.elevation, 1.8)
    }
}

/// A throw with the heading, the bank and the nose of the session's exact
/// throws: `speed` m/s, `elevation` degrees up, from `height` metres.
pub fn thrown(speed: f64, elevation: f64, height: f64) -> ThrowParams {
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
pub struct Sheet {
    pub model: FlightModel,
    pub flex: Arc<FlexModel>,
    /// The mesh that `flex` was built on: its points are those of the
    /// patterns of `flex.modes()`.
    pub mesh: MeshModel,
}

impl Sheet {
    /// The owner's sheet: A4 copy paper of 80 g/m².
    pub fn new() -> Sheet {
        Sheet::of(&flat_sheet(), StiffnessParams::default())
    }

    /// The flat sheet `plane` of paper with the stiffness `stiffness`.
    pub fn of(plane: &PlaneGeometry, stiffness: StiffnessParams) -> Sheet {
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
    pub fn flight(&self, throw: ThrowParams, bends: bool, environment: Environment, params: AeroParams) -> Simulation {
        match bends {
            true => Simulation::flexible(Arc::clone(&self.flex), throw, environment, params),
            false => Simulation::new(self.model.clone(), throw, environment, params),
        }
        .expect("a throw inside the hall")
    }

    /// How far each point of the mesh has moved from the flat sheet, body
    /// frame, metres.
    pub fn moved(&self, sizes: &[f64]) -> Vec<DVec3> {
        let modes = self.flex.modes();
        (0..self.mesh.mesh.points.len())
            .map(|p| modes.iter().zip(sizes).map(|(m, size)| m.pattern[p] * *size).sum())
            .collect()
    }

    /// The bend of the sheet with the mode sizes `sizes`.
    pub fn bend(&self, sizes: &[f64]) -> SheetBend {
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
pub struct SheetBend {
    /// The longest way a point of the mesh has moved, metres.
    pub largest: f64,
    /// How far the corners have moved along the sheet's normal, metres:
    /// front left, front right, rear left, rear right.
    pub corners: [f64; 4],
    /// The largest angle between a triangle of the mesh and the flat sheet,
    /// degrees.
    pub slope: f64,
}

/// A hall too large to touch, for flights that are followed further than
/// the owner's hall lets them go.
pub fn open_air() -> Environment {
    let hall = Hall { start: -5_000.0, end: 5_000.0, half_width: 5_000.0, wall_height: 2_000.0, ..HALL };
    Environment { hall, ..Environment::default() }
}

/// How the sheet lies and moves, as a player reads it from the side.
#[derive(Debug, Clone, Copy)]
pub struct Attitude {
    /// Height of the centre of mass, metres.
    pub height: f64,
    /// m/s.
    pub speed: f64,
    /// The velocity above the horizon, degrees.
    pub path: f64,
    /// The nose above the horizon, degrees.
    pub nose: f64,
    /// The angle between the air and the sheet, degrees: 0 for air that
    /// meets the nose along the sheet, positive for air from below, ±180
    /// for air that meets the tail along the sheet.
    pub attack: f64,
    /// The turning rate about the span, rad/s, positive nose up.
    pub pitch_rate: f64,
}

impl Attitude {
    pub fn of(state: &RigidState) -> Attitude {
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
    pub fn off_its_plane(self) -> f64 {
        self.attack.to_radians().sin().abs().asin().to_degrees()
    }
}

/// The torque of the air about the span of the stiff sheet, by its cause,
/// N·m, positive nose up, as the guard on the power of the air loads left
/// it.
#[derive(Debug, Clone, Copy, Default)]
pub struct PitchTorque {
    /// Attached flow on the sheet as it moves, if it did not turn: the lift
    /// of the lattice and of the side edges, ahead of the middle.
    pub attached_still: f64,
    /// What the turning changes in the attached flow.
    pub attached_turning: f64,
    /// The plate force of separated flow, ahead of the middle on the side
    /// the air comes from.
    pub separated: f64,
    /// The rotational lift of separated flow. It acts at the middle of
    /// each strip: on a flat sheet it has an arm only while the air comes
    /// from the side as well, so that the lattices of other directions
    /// count.
    pub rotational_lift: f64,
    /// The turning drag of separated flow.
    pub turning_drag: f64,
    /// Skin friction.
    pub friction: f64,
}

impl PitchTorque {
    pub fn sum(self) -> f64 {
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
pub struct Sums {
    pub attached: (DVec3, DVec3),
    pub rest: (DVec3, DVec3),
    pub separated: DVec3,
    pub rotational_lift: DVec3,
    pub friction: DVec3,
}

pub fn sums(model: &FlightModel, flow: &Flow) -> Sums {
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
pub fn pitch_torque(model: &FlightModel, flow: &Flow) -> (PitchTorque, f64, EnergyGuard) {
    let moving = sums(model, flow);
    let still = sums(model, &Flow { omega: DVec3::ZERO, ..*flow });
    let guard = EnergyGuard::new(power(moving.attached, flow), power(moving.rest, flow));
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
pub struct Moment {
    pub time: f64,
    pub state: RigidState,
    /// The sizes of the bending shapes, metres; empty for a stiff flight.
    pub sizes: Vec<f64>,
    /// The force of the air along the sheet's normal, N, and its torque
    /// about the span, N·m, as the flight has them: on the bent sheet for a
    /// bending flight. Without the force of the turning air (D103), which
    /// lies in the sheet's plane.
    pub air: (f64, f64),
}

/// A flight from the release to its end, or to `longest` seconds.
pub struct Flown {
    pub moments: Vec<Moment>,
    pub ending: Option<Ending>,
    pub guard: EnergyGuardActivity,
}

pub fn fly(mut simulation: Simulation, longest: f64) -> Flown {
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
    pub fn landing(&self) -> (f64, f64) {
        let landing = self.ending.and_then(|ending| ending.landing()).expect("the flight lands");
        (landing.distance, landing.time)
    }

    pub fn end(&self) -> Attitude {
        Attitude::of(&self.moments.last().expect("the release").state)
    }

    /// The last stretch of the flight in which the sheet moved within
    /// `within` degrees of its own plane, whichever edge first, on a path
    /// steeper than 60° below the horizon: how long it lasted, seconds, and
    /// the attitude at its start. `None` if the flight does not end so.
    pub fn dive_at_the_end(&self, within: f64) -> Option<(f64, Attitude)> {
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
    pub fn stops(&self) -> Vec<(f64, Attitude)> {
        let speed = |moment: &Moment| moment.state.velocity.length();
        self.moments
            .windows(3)
            .filter(|w| speed(&w[1]) < 1.0 && speed(&w[1]) <= speed(&w[0]) && speed(&w[1]) < speed(&w[2]))
            .map(|w| (w[1].time, Attitude::of(&w[1].state)))
            .collect()
    }

    /// The net turn about the span over the flight, degrees.
    pub fn turned(&self) -> f64 {
        self.moments.iter().map(|moment| moment.state.angular_velocity.z * PHYSICS_DT).sum::<f64>().to_degrees()
    }

    pub fn highest(&self) -> f64 {
        self.moments.iter().map(|moment| moment.state.position.y).fold(0.0, f64::max)
    }

    /// One line on how the flight went.
    pub fn line(&self) -> String {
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
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), ..flow_at(&params, speed, attack) };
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
        let flow = Flow { omega: DVec3::new(0.0, 0.0, rate), ..flow_at(&params, DIVE.speed, 5.0) };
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
