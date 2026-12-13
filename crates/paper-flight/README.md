# paper-flight

Flies a folded plane. The crate takes a `PlaneGeometry` from `paper-fold` and a throw, and computes the flight in the air of a hall, as one rigid body or as a rigid body whose paper bends: the state every half millisecond, the air load on every surface, and where the plane lands. It also says, as typed data, how the plane handles before it is thrown, what happened in a flight with one tip, and whether the air folds the plane up. `paper-cli` and `paper-app` use it; it depends on `paper-geom` and `paper-fold` only.

The crate is pure: no I/O, no clock, no randomness. The same input gives the same flight. Why the model is built this way, with sources and known limits, is explained in [docs/flight/README.md](../../docs/flight/README.md) (decisions D10 to D13, D17, D20 to D26, D28 to D30, D36 and D55) and [docs/flight/model.md, the bending plane](../../docs/flight/model.md#the-bending-plane) (D46 to D49, D60 to D62, D68 to D70, D105). This page does not repeat it.

## Architecture

The modules follow the parts of the model in the table at the top of [docs/flight/model.md](../../docs/flight/model.md#the-model-at-a-glance), in the order in which a flight uses them.

| Module | Content |
| --- | --- |
| crate root | The input types `Environment` (with `HALL` of `paper-geom`), `AeroParams`, the state `RigidState`, and the step length `PHYSICS_DT` |
| `model` | `FlightModel`: mass, centre of mass and inertia of the paper, its aerodynamic surfaces, the vortex lattices, the added mass, and the corners that can touch the hall |
| `mass` | Mass, first and second moment of thin triangles of paper: the mass properties of the flight model and of the mesh of the flexible plane |
| `added_mass` | The 6×6 added mass of the plane |
| `surface` | Groups panels that lie on each other into aerodynamic surfaces and cuts lines across them |
| `air` | The force model, model.md's parts from "Sheets and strips" to "Its guard": `Flow`, the air as the plane meets it; `AirLoad`, the load on one strip term by term (lattice force, centre-of-pressure shift, edge vortices, separated flow, rotational lift, turning drag, friction); it blends the six lattices, sums the loads of their strips, and defines `SurfaceLoad` (`mod.rs`); the terms of one strip from attached flow, separated flow and friction, and their two groups for the guard (`strip.rs`); the guard that keeps the air from adding energy to the motion (`guard.rs`); the whole load of the air on the plane in one state, `plane_air_load`: the strip loads as the guard left them and the force of the turning air (D103) under its own guard, for the stiff and the bending flight (`plane.rs`); the vortex lattice in `lattice/`: one lattice for one direction of the air, `Strip`, `Lattice` and the pieces of the band of parting angles (`mod.rs`), the sheets of one piece cut into strips and their vortices laid and solved (`strips.rs`), the sheets and the weights of the parting angles (`sheet.rs`), the finite-span corrections (`span.rs`), horseshoe vortices, their solve and the loads on bent paper (`vortex.rs`), and the table that turns a motion into the attached force on a strip (`load.rs`) |
| `flight` | A flight in progress, model.md's parts from "Equations of motion" to "Fold-up": `Simulation` (stiff, flexible or watched), `Ending`, `GuardActivity`. Its files: `throw` (`ThrowParams` and `ThrowParams::release`, the state at the moment of release), `equations` (the equations of motion: the rates of the rigid body and of the shape coordinates), `input` (the limits, `Quantity`, `SimulationError`), `hall` (`Obstacle`, `Landing`, the first contact), `integrator` (the Runge–Kutta step), `fold_up` (`FOLD_TIME`, `FoldUp`, `Strain`), `checked` (`CheckedFlight`, the flight with the stiffness check), `record` (`Trajectory`, `simulate`, `simulate_with_structure`, `simulate_paper`), `paper` (`PaperFlight`, `PaperMode`, `Plane`: how a throw of stiff or bending paper flies), `telemetry` (`forces`, `Forces`, `Loaded`, `SMALL_AIR`: the forces of a state for the app's arrows, D115) |
| `flex` | The flexible plane, see [The flexible plane: structure](#the-flexible-plane-structure): the mesh (`mesh`, `triangulate`), its springs (`energy`), the sparse solve (`sparse`), the modes (`modes`, `motion`), `FlexModel` (`model`), `Shape` and `ReleaseShape` (`shape`), how far the paper bends between its folds, `PaperBend` (`between_folds`), the air on the bent plane (`air`) and the bending part of a flight (`run`). Built for the tests only: the structure checks (`checks`). Built for the tests and for the feature `lab`: the mesh solved with exact angles, which is the reference for bending of D105 (`energy/exact`, `energy/dual`, `energy/balance`), and `targets/`, the targets of D105 and of the blank sheet as tests, with the sheets, darts and holds they are built on |
| `structure` | The stiffness check, see [Stiffness check](#stiffness-check): `Structure` and `Part` (`mod.rs`); `StiffnessParams`, their limits and `StiffnessError` (`input.rs`); the steady flight of the check, `FlightCondition` (`condition.rs`); the members and how they fare, `Member`, `Bend`, `MemberState`, `StiffnessReport`, `Verdict` (`members.rs`); the parts, joints, sections and the answer of a member to a load (`parts.rs`, `joints.rs`, `panel.rs`, `section.rs`, `response.rs`) |
| `handling` | What the force model says about a plane before it is thrown: `Handling` with `Balance`, `Trim`, `Glide`, `SpeedRange` and `YawStability` (decision D20) in `mod.rs`; the plane in steady, straight air and `FlightModel::handling`, which reads every value off it (`steady.rs`); Lanchester's phugoid with drag for the throw speeds and the reach (`phugoid.rs`) |
| `report` | What happened in a flight: `FlightReport` with `FlightClass`, `FlightEvent`, `FlightNumbers` and `Tip` (decision D20) |
| `polar` | `Polar`, `PolarPoint` and `Causes`: lift and drag over a range of angles of attack in steady, straight air, and what they are made of |
| `linalg` | The small dense linear algebra: 3×3 helpers, 6×6 matrices of a motion, the eigenproblem of a small symmetric matrix (Jacobi), and LU factors for many right-hand sides |
| `lab` | Only with the feature `lab` (D131): the internals that the experiments of `paper-lab` use, re-exported, and three traits that give them the internal methods of `FlexModel`, `FlightModel` and `Shape` |

`model`, `air`, `flight`, `handling`, `polar` and `report` re-export their public items from the crate root; `flex` and `structure` are public modules.

The feature `lab` opens internals for the experiments of [`paper-lab`](../paper-lab/README.md) (D131). It changes visibility only and no computed number; `paper-app` and `paper-cli` build without it. An experiment that changes the model does not get a switch here: it lives on a branch `experiment/<name>`.

The modules of one folder import each other without a cycle, and between the top-level modules only two cycles stay: `flight` and `structure` (the stiffness check judges a `Simulation`, a flight reports the check), and `flex`, `structure`, `flight` (the modes build on the `Structure`, which flies a `Simulation`, which bends with a `FlexModel`). `src/module_test.rs` fails on any other cycle.

How data flows:

```text
PlaneGeometry
    │  FlightModel::new        once per plane: mass properties, surfaces,
    ▼                          six lattices solved, added mass
FlightModel ─────┐
ThrowParams ─────┤
Environment ─────┤  Simulation::new      checks every number and that the
AeroParams ──────┘      │                plane starts inside the hall
                        ▼
                   Simulation ── step() ──▶ RigidState after 0.5 ms, or the Landing
                        │        surface_loads() ──▶ one SurfaceLoad per surface
                        ▼
simulate(...) runs the same steps until the landing and records them ──▶ Trajectory

inside a step, four times (RK4):
  state ── Flow ── plane_air_load (stiff)
           or bent_load + PlaneAirLoad::of_strips (bending)
        ──▶ PlaneAirLoad ── Equations::motion_rate adds gravity and the body's turning ──▶ rates

FlightModel ── handling() ──▶ Handling          once per plane: balance, trim, glide, stall, yaw
FlightModel ── Structure::new ──▶ Structure     once per plane: the members that can bend

Structure + FlightModel ── FlexModel::new ──▶ FlexModel   once per plane: the bending patterns
Plane (Bendable or Unbendable) + PaperMode + the same inputs ── PaperFlight::new ──▶ Simulation
    (stiff_watched, flexible or new; ends Landed or FoldedUp)

Trajectory + Handling ── FlightReport::new ──▶ class, events, numbers, tip
```

Main types:

- **`FlightModel`** holds everything about a plane that does not change during a flight. Building it is the expensive part (3 ms for the dart in an optimised build); a step is cheap.
- **`ThrowParams`**, **`Environment`** (with **`Hall`**) and **`AeroParams`** are plain structs with public fields and defaults. Their fields are listed under [Parameters](#parameters).
- **`RigidState`** is position, velocity, orientation and angular velocity at one moment.
- **`Simulation`** is a flight in progress. `step` advances it by `PHYSICS_DT`.
- **`PaperFlight::new`** is the one place that chooses how a throw of stiff or bending paper (`PaperMode`) flies, for the app's throw screen and for `paper-cli` (decisions D68 and D73). See [Stiff or bending paper](#stiff-or-bending-paper).
- **`CheckedFlight`** is a `Simulation` with the stiffness check of a `Structure`: it ends at the landing, or earlier when a member of the plane folds up for `FOLD_TIME` (decision D21). Since D68 only tests fly it; `simulate_with_structure` records one.
- **`Trajectory`** is a recorded flight: the state at release and after every step, the `Ending` if there was one (`Landed` or `FoldedUp`), and the `Strain`s: the moments from which a load would have folded the plane up, had it lasted for `FOLD_TIME`.
- **`Handling`** holds what the force model says about a plane in steady, straight air: where it balances (`Balance`, the value behind the balance drawing of the interface), how it glides, when it stalls, which release speeds it takes, whether a sideslip grows, and whether its two sides differ.
- **`FlightReport`** is what happened in a flight: one `FlightClass`, the `FlightEvent`s with their times, the `FlightNumbers`, and one `Tip` or none. It carries no words; the interface words it.
- **`SurfaceLoad`** is the air force, the torque and the centre of pressure on one aerodynamic surface, for drawing arrows and for tests.
- **`SimulationError`** and **`ModelError`** say why a flight cannot start.

Frames and units:

- **World frame:** `+X` down the hall in the throw direction, `+Y` up, `+Z` to the thrower's right. The thrower stands at `X = 0`, `Z = 0`.
- **Body frame:** origin at the centre of mass, `+x` toward the nose, `+y` up, `+z` toward the right wing.
- Position and velocity of a `RigidState` are in the world frame, the angular velocity is in the body frame, and the orientation rotates body to world. A `SurfaceLoad` is in the body frame.
- Everything is SI and `f64`. Angles at the interface are `paper_geom::Angle`.

## Usage

Throw the dart of the fixtures and read where it lands:

```rust
use paper_flight::{AeroParams, Environment, FlightModel, Obstacle, ThrowParams, simulate};
use paper_fold::fixtures::dart;
use paper_geom::Angle;

let model = FlightModel::new(&dart()).unwrap();
// An A4 sheet of 80 g/m².
assert!((model.mass() - 0.00499).abs() < 1e-5);

let throw = ThrowParams { speed: 15.0, elevation: Angle::from_degrees(10.0), ..ThrowParams::default() };
let flight = simulate(model, throw, Environment::default(), AeroParams::default(), 60.0).unwrap();

// It lands on the floor after 1.69 s, 15.92 m from the throw line.
let landing = flight.landing().expect("the dart lands within a minute");
assert_eq!(landing.obstacle, Obstacle::Floor);
assert!((1.4..1.8).contains(&landing.time));
assert!((14.0..16.5).contains(&landing.distance));
// One sample at release and one after every step of 0.5 ms.
assert_eq!(flight.sample_interval, paper_flight::PHYSICS_DT);
assert_eq!(flight.samples.len(), (landing.time / flight.sample_interval).ceil() as usize + 1);
```

Step a flight yourself and look at the air loads. This is what a renderer does:

```rust
use paper_flight::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};
use paper_fold::fixtures::weighted_plate;

// A plate of 5 cm × 15 cm with its leading edge folded over 6 times.
let model = FlightModel::new(&weighted_plate(6)).unwrap();
let weight = model.mass() * Environment::default().gravity;
// The default throw: 5 m/s, level, the nose 5° above the velocity.
let mut simulation =
    Simulation::new(model, ThrowParams::default(), Environment::default(), AeroParams::default()).unwrap();

// The plate is one aerodynamic surface. At release the air pushes it up
// (+y of the body frame) with 31 mN, three times its weight of 9.4 mN.
let loads = simulation.surface_loads();
assert_eq!(loads.len(), 1);
assert!(loads[0].force.y > 2.0 * weight);
// The force acts ahead of the centre of mass and lifts the nose.
assert!(loads[0].centre_of_pressure.x > 0.0);
assert!(loads[0].torque.z > 0.0);

// Fly for a quarter of a second. The throw was too fast for this plate:
// it pulls up, from 1.8 m to 2.3 m.
for _ in 0..500 {
    simulation.step();
}
assert!((simulation.time() - 0.25).abs() < 1e-9);
assert!(simulation.landing().is_none());
assert!(simulation.state().position.y > 2.0);
```

Build a plane by hand and change the environment. Without air the centre of mass flies a parabola:

```rust
use paper_flight::{AeroParams, Environment, FlightModel, ThrowParams, simulate};
use paper_fold::{Panel, Paper, PlaneGeometry};
use paper_geom::{Angle, DVec2, DVec3};

// A flat square of 10 cm in the plane y = 0 of the plane frame. A panel has
// its corners in space and the same corners on the unfolded sheet.
let corners = [(0.0, 0.0), (0.0, 0.1), (0.1, 0.1), (0.1, 0.0)];
let outline = corners.iter().map(|&(x, z)| DVec3::new(x, 0.0, z)).collect();
let on_paper = corners.iter().map(|&(x, z)| DVec2::new(x, z)).collect();
let plane = PlaneGeometry::new(Paper::A4_80, vec![Panel::new(outline, on_paper, 0).unwrap()]);
let model = FlightModel::new(&plane).unwrap();
// The centre of mass, in the plane frame.
assert!(model.center_of_mass().distance(DVec3::new(0.05, 0.0, 0.05)) < 1e-12);

let no_air = Environment { air_density: 0.0, ..Environment::default() };
let throw = ThrowParams { speed: 10.0, elevation: Angle::from_degrees(45.0), ..ThrowParams::default() };
let flight = simulate(model, throw, no_air, AeroParams::default(), 60.0).unwrap();

// Thrown from 1.8 m at 45° with 10 m/s, the centre of mass would reach the
// floor after 11.76 m. The lowest corner of the square touches a little
// earlier.
let landing = flight.landing().unwrap();
assert!((11.6..11.76).contains(&landing.distance));
```

Ask how a plane handles, and what happened in a flight:

```rust
use paper_flight::{
    AeroParams, BalanceVerdict, Environment, FlightClass, FlightModel, FlightReport, ThrowParams, Tip, simulate,
};
use paper_fold::fixtures::weighted_plate;
use paper_geom::Angle;

let model = FlightModel::new(&weighted_plate(6)).unwrap();
let (environment, params) = (Environment::default(), AeroParams::default());

// Once per plane: how it balances and which throws it takes.
let handling = model.handling(&environment, &params);
assert_eq!(handling.balance.verdict(), BalanceVerdict::Balanced);
// It glides at 1.7 m/s on a path 15° below the horizon ...
let glide = handling.balance.trim.unwrap().glide.unwrap();
assert!((glide.speed - 1.7).abs() < 0.1 && (glide.descent.degrees() - 15.4).abs() < 1.0);
// ... and takes level throws of 1.3 to 2.4 m/s.
let speeds = handling.throw_speeds().unwrap();
assert!((speeds.slowest - 1.3).abs() < 0.1 && (speeds.fastest - 2.4).abs() < 0.1);

// The default throw has 5 m/s: too fast. The plate rears up, stalls twice
// and drifts back behind the throw line.
let flight = simulate(model.clone(), ThrowParams::default(), environment, params, 60.0).unwrap();
let report = FlightReport::new(&flight, &handling, &params).unwrap();
assert_eq!(report.class, FlightClass::RepeatedStalls { stalls: 2 });
assert_eq!(report.tip, Some(Tip::ThrowSlower { below: Some(speeds.fastest) }));

// Thrown at its glide speed it glides, and there is nothing to change.
let gentle = ThrowParams { speed: 1.7, pitch_offset: Angle::from_degrees(12.0), ..ThrowParams::default() };
let flight = simulate(model, gentle, environment, params, 60.0).unwrap();
let report = FlightReport::new(&flight, &handling, &params).unwrap();
assert_eq!((report.class, report.tip), (FlightClass::Glide, None));
```

Fly with the stiffness check. The flight ends when the air folds the plane up; a load that would fold it but passes sooner than `FOLD_TIME` only strains it:

```rust
use std::sync::Arc;

use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Ending, Environment, FlightModel, ThrowParams, simulate_with_structure};
use paper_fold::fixtures::dart;

let plane = dart();
let model = FlightModel::new(&plane).unwrap();
// Once per plane.
let structure = Arc::new(Structure::new(&plane, &model, StiffnessParams::default()).unwrap());

// 40 m/s with the nose 5° above the path: at release the wings carry 39
// times the weight of the dart.
let throw = ThrowParams { speed: 40.0, ..ThrowParams::default() };
let flight =
    simulate_with_structure(structure, throw, Environment::default(), AeroParams::default(), 60.0).unwrap();
let strain = flight.strains[0];
assert_eq!(strain.time, 0.0);
assert!((strain.load_factor - 39.0).abs() < 3.0);
// The dart turns its nose into the wind within milliseconds, sooner than
// paper folds. The flight goes on to the floor.
assert_eq!(flight.strains.len(), 1);
assert!(matches!(flight.ending, Some(Ending::Landed(_))));
```

A caller that steps a checked flight itself uses `CheckedFlight::new` and `step`, which returns the `Ending` once there is one. The app's throw screen and `paper-cli` no longer fly this check; they fly [stiff or bending paper](#stiff-or-bending-paper). To report on such a flight, put the states it kept into a `Trajectory`: the states `sample_interval` apart and, as the last sample, the state at the ending.

A flight that cannot start returns an error that names the number:

```rust
use paper_flight::{AeroParams, Environment, FlightModel, Quantity, SimulationError, ThrowParams, simulate};
use paper_fold::fixtures::dart;

let model = FlightModel::new(&dart()).unwrap();
let throw = ThrowParams { speed: 80.0, ..ThrowParams::default() };
let error = simulate(model, throw, Environment::default(), AeroParams::default(), 60.0).unwrap_err();
assert_eq!(error, SimulationError::OutOfRange { quantity: Quantity::Speed, value: 80.0 });
assert_eq!(error.to_string(), "the speed is 80; it must be 0 to 60 m/s");
```

## Parameters

Every number is checked before a flight starts. A number that is not finite or lies outside its range gives `SimulationError::OutOfRange`.

### `ThrowParams`

| Field | Meaning | Unit | Default | Range |
| --- | --- | --- | --- | --- |
| `speed` | Speed at release | m/s | 5 | 0 to 60 (`MAX_THROW_SPEED`) |
| `heading` | Horizontal direction of the throw: 0 along the hall (`+X`), positive to the right (`+Z`). The velocity and the plane turn together | `Angle` | 0° | finite |
| `elevation` | Angle of the velocity above the horizon | `Angle` | 0° | finite |
| `pitch_offset` | Angle of the nose above the velocity: the angle of attack at release | `Angle` | 5° | finite |
| `yaw_offset` | Angle of the nose to the right of the velocity: the air meets the plane from the left | `Angle` | 0° | finite |
| `bank` | Roll to the right about the velocity. It changes neither angle of attack nor sideslip | `Angle` | 0° | finite |
| `spin` | Angular velocity at release, body frame | rad/s | zero | length at most 100 (`MAX_THROW_SPIN`) |
| `release_height` | Height of the centre of mass above the floor | m | 1.8 | the whole plane inside the hall |

The velocity at release lies in the vertical plane that the heading turns away from `Z = 0`. The attitude is built in the order pitch offset, yaw offset, bank, relative to that plane and to the velocity. `Landing::distance` stays the distance along the hall (`X`), whatever the heading.

### `Environment` and `Hall`

| Field | Meaning | Unit | Default | Range |
| --- | --- | --- | --- | --- |
| `air_density` | Density of the air. Zero switches the air off | kg/m³ | 1.225 | not negative |
| `kinematic_viscosity` | Viscosity of the air | m²/s | 1.4607e-5 | above zero |
| `gravity` | Acceleration of gravity, positive | m/s² | 9.80665 | not negative |
| `hall.start` | `X` of the back wall | m | −9 | below zero |
| `hall.end` | `X` of the far wall | m | 111 | above zero |
| `hall.half_width` | Centre line to side wall; the thrower stands in the middle | m | 15 | above the arch's depth |
| `hall.wall_height` | Floor to eaves | m | 4 | above zero |
| `hall.rise` | Eaves to ridge; the roof is half an ellipse | m | 11 | above the arch's depth |
| `hall.bay`, `hall.arch`, `hall.purlin`, `hall.purlin_angles` | Arches one bay apart, their depth and width, the purlins' depth, width and places on the roof | m, ° | 6; 0.55 × 0.24; 0.3 × 0.18; 8° to 172° | positive bay wider than an arch, sizes not negative, angles 0° to 180° |

`Hall` is the type of `paper-geom`; the default is `HALL`, the hall the picture draws (D93 in [flight](../../docs/flight/README.md#d93-one-hall-for-the-flight-and-the-picture)). There is no wind. If a corner of the plane lies on or beyond a side of the hall at release, the flight does not start: `SimulationError::StartsOutsideHall`.

### `AeroParams`

The numbers of the force model that have a measured range. Their sources are in [docs/flight/README.md, Parameters](../../docs/flight/README.md#parameters).

| Field | Meaning | Unit | Default | Range |
| --- | --- | --- | --- | --- |
| `stall_angle` | Angle of attack at the middle of the change from attached to separated flow on a surface without ends. A surface with ends keeps its flow attached longer, by up to 30° at an aspect ratio of 0.5 and less | `Angle` | 14° | above zero |
| `stall_width` | Width of the transition from attached to separated flow | `Angle` | 6° | above zero |
| `extra_friction` | Added to the friction coefficient of laminar flow on both sides of the paper | none | 0.008 | not negative |
| `pressure_centre_shift` | How fast the attached force moves back along the chord as the angle of attack grows | chords per rad² | 3.5 | not negative |
| `rotational_lift` | Circulation a stalled plate in plane flow gains from turning about its span axis, `Γ = ½ · rotational_lift · c² · ω`. A surface of finite span keeps the share `AR / (2 + √(AR² + 4))` of it | none | 1.1 | not negative |

The layout of the lattice (12 strips across the widest sheet, 4 panels along each strip; a sheet is a group of surfaces that meet at less than the parting angle, a band from 20° to 40° (`PARTING`), decisions D22 and D55) and the drag coefficient of a plate across the flow are not parameters. The first follows from a convergence study, the second from the shape of each surface.

### Constants

| Constant | Value | Meaning |
| --- | --- | --- |
| `PHYSICS_DT` | 0.0005 s | Length of one step of `Simulation::step`, and the sample interval of a `Trajectory` |
| `MAX_FLIGHT_TIME` | 600 s | Largest `max_time` that `simulate` accepts. A trajectory holds 2000 samples per second |
| `MAX_THROW_SPEED` | 60 m/s | Fastest throw |
| `MAX_THROW_SPIN` | 100 rad/s | Fastest spin at release |
| `FOLD_TIME` | 0.04 s | How long a part must stay beyond its fold limit without a break before the flight ends as folded up (decisions D21 and D68) |

### Results

| Item | Content |
| --- | --- |
| `Landing` | `time` in seconds since release, `point` of first contact in the world frame, `distance` along the hall from the throw line (negative behind it), and the `obstacle`: `Floor`, `BackWall`, `FarWall`, `SideWall`, `Roof` or `RoofBeam` |
| `Ending` | `Landed(Landing)` or `FoldedUp(FoldUp)`; `time()`, `point()`, `landing()` |
| `FoldUp` | `time`, `position` of the centre of mass, the `member` that gave way (`structure::Member`) and the `load_factor` (air force over weight) at that moment |
| `Strain` | `time`, `member` and `load_factor` of a moment from which the stiffness check found that a member folds up under the load of the moment. A load that the check cannot decide is no strain |
| `Trajectory` | `sample_interval`, `samples` (the state at release and after every step; the last sample is the state at the ending), `ending` (`None` if `max_time` ran out first), `strains`; `landing()` and `duration()` |
| `Handling` | `balance` (`Balance`: `nose`, `tail`, `center_of_mass`, `neutral_point`, `stall_angle`, `trim` with its `Glide`; `static_margin()`, `verdict()`), `stall_speed`, `yaw_stiffness`, `sideslip_stiffness`, `roll_offset`, `yaw_offset`, `lift_offset`, `bank_after_error` (`BankAfterError`: the largest bank in the 1.5 s after a release 3° off, or `NotFlown` if the simulation refused that release), `pull_up` and `drag_from_lift` (how the plane answers a throw faster or slower than its glide, decision D24), `gravity`; `yaw_stability()`, `lopsided()`, `lift_in_use()`, `throw_speeds()`, `reach()` (how far the plane's own numbers carry a throw, D36). Units and limits of validity are in the doc comments and in D20, D24, D25 and D36 |
| `GuardActivity` | From `Simulation::energy_guard()`: `steps` in which the guard on the power of the air loads acted and the `least_kept` share of a group of loads (D11) |
| `FlightReport` | `class`, `events`, `numbers`, `tip`. The rules of each class are in the doc comment of `FlightClass` and in D20 |
| `ThrowParams::release()` | The `RigidState` at the moment of release, without a simulation and without checks |
| `SurfaceLoad` | `force` in newtons and `torque` about the centre of mass in N·m, both in the body frame, and `centre_of_pressure`: the mean point at which the normal forces of the surface act |
| `FlightModel` | `mass()` in kg, `center_of_mass()` in the plane frame of the geometry, `inertia()` about the centre of mass in kg·m², `added_mass()` per unit of air density, `strips_per_load()` (what one evaluation of the air force costs), `polar()` (lift, drag and centre of pressure over the angle of attack, with the share of each cause) |

The flight ends when a corner of the plane touches the floor, a wall, the roof or a beam under the roof. Sliding and bouncing are not simulated. After the landing, `step` changes nothing. A flight also ends when the plane folds up (D68); what the folded paper does after that is not simulated.

`ThrowParams`, `Landing`, `Ending`, `FoldUp`, `Strain`, `Handling` and `FlightReport` implement `serde::Serialize`; `paper-cli --report` writes the throw, the handling values and the report as JSON.

## The validation table

Decision D13 lists the physics the model must reproduce: a parabola without air, the terminal speed of a falling sheet, the phugoid period, the flight modes of a plate, lift slopes, behaviour in yaw and roll, and more. Each row is a test. Print what every row measures:

```sh
cargo test -p paper-flight --release -- --nocapture --test-threads 1
```

A row that the model cannot pass is a test marked `#[ignore]` with the reason and the measured number, and a known limit in the [table of D13](../../docs/flight/README.md#d13-validation-before-tuning). Run these as well, and see them fail with their numbers:

```sh
cargo test -p paper-flight --release -- --nocapture --test-threads 1 --include-ignored
```

Do not loosen a test or tune a parameter to pass a row without recording it in D13.

## Tests

```sh
cargo test -p paper-flight              # everything; the grids of reports alone take about two minutes (2026-12-10, not rerun)
cargo test -p paper-flight --release    # the same, and the speed target is checked
cargo test -p paper-flight --test corpus_flights -- --nocapture   # prints the table of all corpus flights
cargo test -p paper-flight --test report -- --nocapture --test-threads 1   # prints the class and tip of every corpus flight
cargo test -p paper-flight --test handling -- --nocapture corpus   # prints the handling values of every corpus plane
```

| Kind | Where | Covers |
| --- | --- | --- |
| Unit tests | `src/*.rs` | Mass properties against textbook values; surfaces from stacked panels; the lattice against lift slopes of rectangular and delta wings, roll due to sideslip and the lift of a pitching wing; the plate model across the flow; the added mass of long and square plates; input checks, the throw attitude, the landing, halving the time step |
| Validation | `tests/validation.rs` | The rows of D13 about flight in the vertical plane: parabola, terminal speed, symmetry, energy, phugoid, flight modes of a plate, glide ratio |
| Yaw and roll | `tests/lateral.rs` | Where a dart lands beside the centre line, how sideslip and bank decay or grow with and without fins and dihedral |
| Turning air | `tests/turning_air.rs` | The held-back cases of the force of the turning air (D103): 120 drops of an A4 sheet with drawn release errors, plates without ends from fluttering to tumbling, `front_four` over a band of speeds |
| Robustness | `tests/robustness.rs` | Eleven hand-built planes, random planes and the folded planes of the corpus with wild throws: finite numbers, no gain of energy beyond the work of the force of the turning air, no side force on a symmetric plane, forces that change continuously with the flow direction, and the speed of the simulation |
| Folded planes | `tests/corpus_flights.rs` | Every plane of the fold program corpus (`crates/paper-fold/presets/`, `crates/paper-fold/tests/corpus/`) at 5, 10 and 15 m/s, released cleanly and 3° off in yaw and roll: finite numbers, no plane comes down more slowly than paper can, a plane that tumbles does not glide far, the preset planes fly nose first and land near the line of the throw; the guard on the power of the air loads acts rarely and keeps most of a load (in 3 of the 270 flights, keeping at least 0.26 of a group); and the classic dart thrown at 9 m/s lands after 8 to 13 m. Flights that break a rule today are listed in the test as known failures with a bound on the rule's measure; the test fails for a new one, for a listed one that passes again, and for a listed one past its bound |
| Handling values | `tests/handling.rs` | Values with known answers: the neutral point of a rectangular wing lies near its quarter chord wherever the weight is; the plate of Li et al. balances only with weight in front; a plane released in the glide that `Handling` gives stays in it; the stall speed grows with the root of the weight; a sideslip grows or dies down as the sign of the sideslip stiffness says; a plane with unequal sides is lopsided, and one with a side that lies a paper thickness off is not (D30); a level throw at the edges of the speed range glides and one far above it rears up; every corpus plane gets consistent values. Over the presets: the path swings by 30° at the ends of the speed range; a throw at a speed the plane takes glides and gets no tip, a slower one gets the tip to throw faster; where a small error of the release is said to die down, a release 3° off does not roll the plane off at any speed it takes |
| Trim of the presets | `tests/trim.rs` | A tool more than a test (`cargo test --release -p paper-flight --test trim -- --ignored --nocapture sweep`): bends the trailing edge of each preset up and down and prints balance, glide, speeds and flights for every setting, the polar of each plane with the share of each cause, and the flights that come closest to the sources. One test runs by default: the bend it makes is mirror-symmetric and moves the trim |
| Sideways derivatives of plain wings | `tests/derivatives.rs` | Roll due to sideslip of rectangles with dihedral and of flat swept wings, roll damping, the side force of a keel below a wing, yaw moment and yaw damping of a fin, each against its source (D28). Two ignored tools print the full tables: `cargo test --release -p paper-flight --test derivatives -- --ignored --nocapture` |
| The frame of a plane | `tests/frame.rs` | The classic dart with its frame written as `Up::Turned`, from either end of its axis, has the balance and the glide of the preset and lands where it lands, from a clean throw and from one released 3° to the right; with the keel up it has no glide (D30) |
| Rules of the report | `tests/report_rules.rs` | Made-up flights, one per class and one on each side of every bound; the tips; and two property tests: class, tip and events do not change when the flight is recorded two and ten times as coarsely, and every flight has a report |
| Grids of reports | `tests/report_grid.rs` | Each preset thrown at 3 to 15 m/s in steps of 0.05 m/s: the class changes between glide and dive only where the path crosses a bound of D36. Every corpus plane at 8 speeds, 5 elevations and 3 pitches: no tip contradicts the balance verdict. About two minutes |
| Reports of the corpus | `tests/report.rs` | Every corpus plane at 5, 10 and 15 m/s, clean and 3° off, stiff and with the stiffness check: the table of classes and tips (read by a person, summary in D20), the class does not change with the sampling, the tip fits the plane, the events are in order, and the stiffness check ends no flight of a preset that is thrown within its speeds |
| Folded up | `tests/fold_up.rs` | A plane that holds flies exactly as a stiff one; a load shorter than `FOLD_TIME` strains the plane and does not end the flight; a throw of 8 m/s strains no preset; a preset thrown far too fast folds up `FOLD_TIME` after the overload began; an ended flight stays as it is |
| Flight dump | `tests/flight_dump.rs` | One preset in each kind of flight for 0.2 s, hashed and compared with a stored hash: a change of any flight fails it. The full dump of every flight is ignored, see [The flight dump](#the-flight-dump) |
| Examples | this README | Compiled and run as doc tests |

`tests/common/mod.rs` builds the test planes from flat parts: darts with and without fins and dihedral, gliders with winglets, a canard, a plane with a tail, a keel that gapes open. The random planes come from `proptest`; set `PROPTEST_CASES=3000` for a long run.

No test depends on how fast the machine runs. `tests/robustness.rs` bounds what a second of flight costs by a count: at most 1.25 million strip loads (`FlightModel::strips_per_load()` times four evaluations per step times 2000 steps). The dart costs 520 000; the planes of the corpus cost 208 000 to 912 000, and 1 208 000 for `dart_elevators_unequal` (measured 2026-12-10 with `cargo test --release -p paper-flight --test robustness -- --nocapture a_second_of_flight`). One ignored test measures the time itself: the dart flies 37 times faster than real time on one core of a desktop machine, which is 53 ns per strip load (2026-12-10, on a busy machine: 36 and 37 times; 42 to 46 times on quieter ones; `cargo test --release -p paper-flight --test robustness -- --ignored --nocapture real_time`). The workspace optimises this crate, `paper-geom` and `glam` in debug builds too (`Cargo.toml`), because the flight tests would otherwise take minutes; the debug checks of the standard library and overflow checks stay on.

### The flight dump

A change that must keep every flight as it was, such as a restructuring of the force model, proves it with the flight dump: the dump before the change and the dump after it are byte-identical. The dump writes every number the crate gives for a fixed set of flights, each float as the 16 hexadecimal digits of its bits:

- every corpus plane and preset, and the classic dart once more of paper 10⁴ times stiffer, which has no mode below `MODE_CAP` and so flies stiff in every kind of flight; each with its mass properties, its polar at 8 m/s from 0° to 90° and its handling values (as Rust's `Debug` text, which reads back to the same bits);
- three throws per plane, at an elevation of 10° in the game's hall: 5 m/s released 3° off in yaw and roll, 10 m/s and 15 m/s released cleanly;
- each throw stiff, watched and bending, for a plane that has a bending model: every tenth state and the last, with the bending coordinates; the load on every surface every 0.25 s; how the flight ended, and how often the guards acted.

The test also checks that the dump reaches what it must cover: a landing, a fold-up of a watched and of a bending flight, a plane without a bending model, both guards on the power of the air loads, the force of the turning air, the edge vortices, the stalled blend and separated flow in the polars, and the rotational terms and the stall angle in flight.

```sh
cargo test -p paper-flight --release --test flight_dump -- --ignored --nocapture
```

It flies each plane on a thread of its own and takes about 15 s (74 MB, measured 2026-12-13). It prints the path of the file (`target/…/tmp/flight-dump.txt`, under the build folder), its size and its 64-bit FNV-1a hash, and the `sha256sum` command for the long hash. To compare two commits, run it on the first, copy the file aside, run it on the second and compare the hashes; `cmp` or `diff` names the first line that differs. The hash is the same on the same build and machine. Another processor or another C library may give a different one, because `exp`, `atan2`, `sin` and the other functions of the C library may round their last bit differently; so compare two dumps made on one machine.

The small test `the_small_dump_keeps_its_hash` runs in the normal test run. Its hash is stored in the test, `SMALL_DUMP_HASH`; renew it only when flights are meant to change.

## Stiffness check

The module `structure` is step 1 of [D17](../../docs/flight/README.md#d17-structural-stiffness-in-two-steps). It is a static calculation on the shaped plane. It says how far the parts of the plane bend in flight and at which air load one of them folds up. The flight itself stays a rigid body. Nothing in the check names a kind of plane or a part of one; the members it checks follow from the folds.

### What it computes

Two kinds of **member** bend:

- **Parts.** A fold line is where the paper of two flat pieces of the plane continues into each other at an angle. The paper on one side of the line is a part: it hangs from the line like a shelf from a wall. A wing hangs from its root fold, a winglet from its tip fold, a keel from the wings if it is the lighter side.
- **Halves.** The whole plane is also a beam along its length (`x`) and across it (`z`), held at the section through its centre of mass. The nose, tail, left and right halves each bend under the load beyond that section.

Each member is worked out twice. Once the layers of every stack are free to slip against each other, the softest they can be. Once they are glued into one, the stiffest. Real stacks lie between: friction and later folds that lock a stack stiffen it. For each member the check gives a `MemberState`:

- `Holds(Bend)`: the member keeps its shape either way. `Bend` is the displacement and rotation of its far end, of the two ways the one that turns further. For a part the far end is its `tip`: the point straight across the fold line from its middle, as far out as the part reaches.
- `FoldsUp`: it turns beyond the fold limit either way.
- `Undecided`: one way it turns beyond the fold limit, the other way not. Whether it folds up depends on how firmly its layers grip, which the check cannot tell. The check is not valid there.

A member beyond the fold limit gets no numbers: the beam formulas take its shape as unchanged, which it no longer is. A report also gives each member's `Limit`: the load below which it holds for certain and the load above which it folds up for certain, as a speed at the attitude of the flight condition and as a load factor (total air force over weight).

### Rules

**Plates and fold lines.** A plate is a flat piece of paper of one aerodynamic surface: panels whose paper runs into each other, flat or folded back, or that lie on each other. Paper that runs on flat is one plate even where no surface covers it. Two panels of one surface that only touch, such as level wings meeting above a keel, are two plates. Two panels are joined where they share a stretch of edge on the unfolded sheet. Joints between two plates along one line form a fold line; it lies where its creases lie on average.

**Which side hangs.** If cutting a fold line splits the plane in two, the lighter side hangs from it. If the two plates stay joined some other way (a closed section, or a plate held by more than one fold line), the lighter of the two plates hangs, with whatever hangs from it alone. This ignores the other supports, so it overstates the bending; a small plate held by three fold lines counts as three parts. Two sides of the same mass both hang.

**Stiffness of a section.** A member is a beam that runs straight across its fold line (a part) or along `±x` or `±z` (a half). It is cut into 48 stations. At each station a plane cuts every panel of the member into a thin wall, one paper thickness thick:

- Walls whose paper runs into each other across the cut form one thin-walled section, such as an L, a T or a V. It bends about its own centroid, so depth counts with its square: a keel wall 2.5 cm deep is thousands of times stiffer than the same paper lying flat.
- Separate sections only add their stiffness. With loose layers, layers that lie on each other slip: `n` layers give `n · D` (research note 07, Poincloux et al. 2021). With glued layers, walls that lie on each other bend as one: `n³ · D`.
- A single flat layer of width `w` gives `D · w` with `D = E · t³ / 12`. `E` depends on the direction on the sheet in which the wall runs (machine or cross direction, see `modulus_machine`).
- A panel almost parallel to the cut (within 26°) is left out. A station that cuts only such panels does not bend.
- The layers of a stack turn around each other at a crease, so the fold engine places their edges up to the thickness of the stack apart, although the paper runs on. Within that distance of a station, the fullest section stands for the paper there.

**Crease.** A part also turns about its fold line as a whole: the moment of its load about the line over `crease_stiffness · ℓ`, where `ℓ` is the total length of the creases of all layers in the line.

**Load.** The air load is the force model's `SurfaceLoad` of each surface, taken as a pressure that is linear across the surface and has the surface's normal force and moment. Forces along the paper do not bend it. A point where `n` layers lie on each other carries `1/n` of its area as air load. A plane in flight is free: the air accelerates it and turns it, and every piece of paper carries the inertial load `−m · (a + α × r)` of the paper's own mass. These loads and the air load balance; only how the air load is spread against the mass bends the paper. Gravity pulls every gram alike, as the inertial load of a free fall does, so it bends nothing and does not appear in the check. In a steady glide this comes to the same as the weight of each part against its share of the lift.

**Load limit.** Bending is linear in the air load, which grows with the square of the speed at a fixed attitude. So each member reaches the fold limit at one speed with loose layers and at one with glued layers. The report's `load_limit` is the member with the lowest `holds_below`.

### Assumptions

- Small deflections and elastic paper, up to the fold limit. Beyond it the check reports only `FoldsUp` or `Undecided`.
- No buckling. A compressed free edge of paper wrinkles at very small strain (research note 07, "Buckling and failure"), so thin-walled sections are overstated where a free edge is in compression.
- Beam theory: each section stays straight, so a member bends as a whole across its width. A floppy corner of a wide plate bends more than the report says.
- No torsion, and no stiffness from curvature across a sheet.
- The pressure is linear across each surface. The peak of real pressure at a leading edge is missing. A flat sheet of even mass therefore never bends: its inertial loads are linear across it too and cancel any linear pressure.
- Only the paper's inertia counts, not the air that moves with it.

### Parameters

`StiffnessParams`, with public fields. `Structure::new` rejects a number outside its range with `StiffnessError::OutOfRange`.

| Field | Meaning | Unit | Default | Range |
| --- | --- | --- | --- | --- |
| `modulus_machine` | Apparent bending modulus `12 · D / t³` along the machine direction. With the 0.1 mm of `Paper::A4_80` it gives `D` = 3.7e-4 N·m, the value research note 07 derives from data sheets of 80 g/m² copy paper. `D` grows with the cube of the paper's thickness | Pa | 4.44e9 | above zero |
| `modulus_cross` | The same across the machine direction; `D` = 1.8e-4 N·m for 0.1 mm | Pa | 2.16e9 | above zero |
| `machine_direction` | The side of the sheet the fibres run along: `LongSide` or `ShortSide`. Research note 07: most A4 copy paper is long grain | | `LongSide` | |
| `crease_stiffness` | Torque per radian per metre of crease in one layer. Research note 07 proposes 0.015 N (range 0.01 to 0.05 N) from one measurement on paper | N | 0.015 | above zero |
| `fold_limit` | A member whose far end turns further than this folds up (D17). Beyond 45° the beam formulas say nothing | `Angle` | 30° | above 0°, at most 45° |

Between the two directions the modulus follows `1/√E(θ) = cos²θ/√E_md + sin²θ/√E_cd`. This is the usual formula for the off-axis modulus of an orthotropic sheet, with Huber's approximation for the shear modulus. For the copy paper of research note 07 it gives 3.9 GPa at 45°; the measured value there is 4.1 GPa.

Fixed numbers, not parameters: 48 stations per member, load points about 3 mm apart, and the speed of 10 m/s at which the report evaluates the air load before scaling it.

### Usage

Build the `Structure` once per plane. A report then evaluates the force model once; a check during a flight costs a few matrix products per member.

```rust
use paper_flight::structure::{FlightCondition, Member, MemberState, StiffnessParams, Structure, Verdict};
use paper_flight::{AeroParams, Environment, FlightModel, Simulation, ThrowParams};
use paper_fold::fixtures::dart;
use paper_geom::Angle;

let plane = dart();
let model = FlightModel::new(&plane).unwrap();
let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
// Each wing is lighter than the rest of the plane, so both hang from the
// keel. They reach 5.3 cm from their root folds.
assert_eq!(structure.parts().len(), 2);
assert!((structure.parts()[0].length() - 0.053).abs() < 0.001);

// The steady glide at 5° angle of attack.
let environment = Environment::default();
let aero = AeroParams::default();
let glide = FlightCondition::glide(&model, Angle::from_degrees(5.0), &environment, &aero).unwrap();
let report = structure.report(&glide, &environment, &aero).unwrap();
let wing = report.worst_part().unwrap();
let MemberState::Holds(bend) = wing.state else { panic!("{wing:?}") };
// The wing tips sag 1.6 mm. Their root folds turn by 0.9° of the 2.1° their
// tips turn.
assert!((bend.sag() - 0.0016).abs() < 0.0003);
assert!((bend.hinge.length().to_degrees() - 0.9).abs() < 0.1);
assert!((bend.angle().degrees() - 2.1).abs() < 0.2);

// Flown faster at the same attitude, a wing folds up first.
let limit = report.load_limit.unwrap();
assert!(matches!(limit.member, Member::Part(_)));
let (first, last) = (limit.limit.holds_below, limit.limit.folds_above.unwrap());
// It holds below 24.3 m/s (15 g) for certain and folds up above 35.3 m/s
// (31 g) for certain. In between it depends on how its layers grip.
assert!((first.speed - 24.3).abs() < 0.5 && (first.load_factor - 14.5).abs() < 0.5);
assert!((last.speed - 35.3).abs() < 0.5 && (last.load_factor - 30.7).abs() < 1.0);

// During a flight: does the plane keep its shape at this step?
let simulation = Simulation::new(model, ThrowParams::default(), environment, aero).unwrap();
assert_eq!(structure.check_flight(&simulation).unwrap(), Verdict::Holds);
```

`check_flight` answers for one moment. A flight that can fold up is chosen by `PaperFlight::new` and watches the bending mesh (D68, see [Stiff or bending paper](#stiff-or-bending-paper)). The older `CheckedFlight` (see [Usage](#usage)) checks every tenth step and ends the flight after a member has folded up for `FOLD_TIME`; only tests fly it.

### Tests

The unit tests in `src/structure/` check a strip under uniform pressure against the beam formulas and its crease, loose and glued layers (`3 · D` and `27 · D` for three layers), and that a keel makes a section thousands of times stiffer than flat paper. `tests/structure.rs` checks that gravity alone bends nothing, that a flat sheet keeps its shape, that the dart holds when thrown gently and folds up when thrown far too hard, that the report of the symmetric dart is symmetric, that cutting every panel in two changes no result by more than 2 %, that every preset holds in its own glide at 5° with a load limit above 1.5 g, and that every corpus plane gives a finite report. Print the numbers and the tables:

```sh
cargo test -p paper-flight --test structure -- --nocapture --test-threads 1
```

A strip of one layer of 80 g/m² paper that sticks out 8 cm, held level at its fold, sags 10.9 mm under its own weight by bending alone along the machine direction, as the formula `q · L⁴ / (8 · D)` says. Across the machine direction the formula gives 22 mm. Its crease adds 9.6° at the fold. D17 quotes "about 1.5 cm" for bending alone, unverified; that lies between the two directions.

## The flexible plane: structure

Step 2 of D17, decisions D46 to D49, D60 to D62 and D68 to D70 in [model.md, the bending plane](../../docs/flight/model.md#the-bending-plane). The module `flex` cuts the paper into a mesh, finds its lowest modes once per plane, and says how each panel and each part moves in them. `Simulation::flexible` flies a plane with these modes; see [The flexible plane: flight](#the-flexible-plane-flight).

### What it computes

- **The mesh** (`flex/mesh.rs`, `flex/triangulate.rs`). Each panel is cut into triangles with edges of about 12 mm (`MESH_EDGE`): its outline gets points every 12 mm or less, the inside gets the points of an equilateral lattice that is anchored on the sheet, and a constrained Delaunay triangulation joins them. Panels that share paper (the joints of `structure::joints`) share the points on it. Each point carries a third of the mass of its triangles. The classic dart gets 578 points and 1068 triangles.
- **The springs** (`flex/energy.rs`, D47). Each triangle resists stretching as a plate of `E·t = 4·10⁵ N/m` with Poisson's ratio 0.3. Each inner edge resists bending with `k = D(e)·|e|² / (A₁ + A₂)`, where `D(e)` mixes the bending stiffness of `StiffnessParams` along and across the machine direction by the direction of the edge. An edge on a crease adds the crease stiffness in series: `1/k = 1/k_paper + 1/(κ·|e|)`. A point of a stack is tied to the layer next to it with 1000 N/m: along the normal for loose layers, in all three directions for glued ones. The stiffness matrix is the exact second derivative of this energy at the stiff shape.
- **The modes** (`flex/modes.rs`, `flex/sparse.rs`). The free mesh is held at six unknowns that stop the rigid motions and nothing else, factored once (skyline Cholesky after a reverse Cuthill–McKee ordering), and the load of each solve is relieved by the inertia of the plane (mean axes). Subspace iteration with 16 vectors finds the lowest modes. A mode moves neither the centre of mass nor the angular momentum, and its largest point motion is 1. The model keeps the lowest 8 below 250 Hz; a plane with none flies stiff.
- **The bent plane** (`flex/motion.rs`, `flex/model.rs`). Each panel follows the rigid motion that fits its points best in each mode, so a bent panel stays flat, convex and unstretched; the turn is applied exactly. `part_turns` gives the turn of each part of `Structure::parts` against the paper across its fold line.

### Usage

```rust
use paper_flight::FlightModel;
use paper_flight::flex::{FlexModel, Layers, MODE_CAP};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_fold::fixtures::dart;

let plane = dart();
let model = FlightModel::new(&plane).unwrap();
let structure = Structure::new(&plane, &model, StiffnessParams::default()).unwrap();
let flex = FlexModel::new(&plane, structure, Layers::Loose).unwrap();
assert_eq!(flex.coordinates(), 8);
assert!(flex.frequencies().iter().all(|&f| f > 1.0 && f < MODE_CAP));

// At rest the bent plane is the stiff plane, and no part has turned.
let rest = flex.at_rest();
let bent = flex.bent(&rest);
for (moved, stiff) in bent.panels().iter().zip(plane.panels()) {
    assert!(moved.outline().iter().zip(stiff.outline()).all(|(a, b)| a.distance(*b) < 1e-9));
}
assert!(flex.part_turns(&rest).iter().all(|turn| turn.length() == 0.0));
```

### Results

The lowest frequency of each preset, loose and glued layers, is in the table of ["Time scales"](../../docs/flight/model.md#time-scales) (the classic dart: 12.9 and 13.2 Hz in still air). Every plane of the corpus gets a mesh. What `FlexModel::new` costs is in [its "Checks"](../../docs/flight/model.md#checks).

Glued layers make the planes only a little stiffer. A tie of 1000 N/m every 12 mm couples the stretching of two layers only over about 22 cm (`√(E·t / (k / area per point))`), longer than the stacks of a plane, so a glued stack bends almost as its layers bend alone. The stiffness check of step 1 treats a glued stack as one thick sheet, 27 times stiffer for three layers.

With its keel held, the dart's wing turns less in the mesh than in step 1: 1.6° against 2.5° under the glide load. The wing is four layers, each hinged on its own keel crease, and the stack gap places these creases 0.05 mm apart. A fold-back joins the first layer to the last, so the layers cannot turn about their own creases without stretching the paper: with the paper made very stiff the wing turns by 0.02°, where the four creases alone would let it turn by 1.4°. Real creases are rounded and give way there; the mesh does not.

### Tests

`src/flex/checks.rs` holds the structure rows of the table "Checks" of the design: the stiffness matrix and the angle of a hinge against central differences (`linalg::assert_slope`, the one check of every derivative worked out by hand), a flat strip (sag and first mode), a creased strip, a flap on a held crease and the same flap through the stiffness check, a fold opened by a torque, the mass and inertia of the mesh against the flight model, the momentum conditions of the modes, and six modes against the full mesh under the glide load of every preset. `tests/flex_structure.rs` checks through the public interface that every preset has modes and its plane at rest is the stiff plane, that paper 10⁴ times stiffer gives no modes, that the dart builds in time, and that every corpus plane gets a mesh. Print the numbers:

```sh
cargo test -p paper-flight --release flex -- --nocapture --test-threads 4
cargo test -p paper-flight --release --lib flex::checks::the_wings -- --ignored --nocapture
```

## The flexible plane: flight

`Simulation::flexible(flex, throw, environment, params)` takes an `Arc<FlexModel>` and flies the rigid body of `Simulation::new` together with the shape coordinates of `flex` in the same RK4 step (D46). A `FlexModel` with no coordinates (paper so stiff that no mode lies below `MODE_CAP`) flies bit for bit as `Simulation::new`.

| Item | Meaning |
| --- | --- |
| `Simulation::shape()` | The bending now: a `Shape` with `sizes()` (metres per mode) and `rates()`. `None` for a stiff flight, also for a watched one |
| `Simulation::watched_shape()` | The shape the paper of a watched flight (`Simulation::stiff_watched`) would bend to now, which decides whether it folds up and which the flight does not feel. `None` for every other flight |
| `Simulation::watched_plane()` | The plane of a watched flight bent by that shape, as a `PlaneGeometry`: after a fold-up the shape the stiff plane folded up in, which the throw screen draws. `None` for every other flight |
| `Simulation::advance()` | One step of `PHYSICS_DT`; returns the `Ending` once the flight is over: `Landed` or, for a flexible or watched flight, `FoldedUp`. `step()` returns a `Landing` only and stops silently at a fold-up |
| `Simulation::ending()` | The `Ending`, `None` while the plane is in the air |
| `FlexModel::bent(shape)` | The bent `PlaneGeometry` for the display; `part_turns(shape)` the turn of each part against its fold line |
| `FlexModel::bend(shape)` | How far the paper is bent, as a `PaperBend` (D73): `at_fold()`, the largest turn of a part against its fold line (`None` for a plane without a fold), `between_folds()`, the largest angle between a triangle of the mesh and its flat piece of paper turned to first order as the mesh is (a piece that only turns at its fold reads 0), and `largest()`, the larger of the two. The comparison is set up once with the model; a measure costs about 5 µs. The app's card, its flight panel, its journal and `paper-cli` all read this one function |
| `StiffnessParams::times(factor)` | The parameters of paper `factor` times as stiff as these: both bending moduli and the creases' stiffness scale alike. The app's slider "Stiffness" and `paper-cli --stiffness` use it |
| `flex::FOLD_LIMIT`, `FOLD_TIME` | A part turned beyond 45° (`FOLD_LIMIT`) for 0.04 s (`FOLD_TIME`, the constant of D21) ends the flight as folded up (D49) |

What the flight does:

- **The air on the bent plane** (`flex/air.rs`, D48, D60). Each strip of the lattices moves with the rigid motion that fits the paper under it, without its turn about its own span axis: the air sees the strips move up and down, roll and yaw, never pitch with the bending. A crease inside a strip, such as a bent-up trailing edge, is not seen by the air. At the start of every step one solve per lattice piece with its stored factors gives the change of the attached load (D48); the separated flow uses the turned strips at every stage.
- **The release** (`flex/run.rs`, D61). The flight starts with the shape that balances the air load of the release, rates zero (`balance`, a damped fixed point). If it does not settle the flight starts in the stiff shape.
- **The energy guard** of D11 counts the energy of the shape too. On the classic dart's 6 corpus throws it acts in no step, stiff or flexible. (On the 270 stiff corpus flights it acts in 3, see the tests above.)

Thrown 10° upward with the nose 5° above the path, the classic dart turns its wings by 8° at 10 m/s, 15° at 15 m/s, 20° at 20 m/s and 29° at 30 m/s, and lands within 0.2 m of the stiff dart up to 20 m/s. Of the presets only `the_basic` folds up, from 15 m/s and at 10 m/s released 3° off. The tables are in the design page.

### Stiff or bending paper

The throw screen's switch "Paper bends" chooses one of two papers (`PaperMode`), and both fold up by one rule, that of the bending model (D68). `PaperFlight::new(plane, paper, throw, environment, params)` is the one place that turns a plane and a paper into a flight, so the app and `paper-cli` fly a throw the same way:

| `Plane` | `PaperMode::Stiff` | `PaperMode::Bending` |
| --- | --- | --- |
| `Bendable(Arc<FlexModel>)` | `PaperFlight::Stiff` with `Simulation::stiff_watched`: the rigid body of `Simulation::new`, bit for bit, while the bending model watches for folding up | `PaperFlight::Bending` with `Simulation::flexible` and the model |
| `Unbendable(FlightModel)`, for a plane whose `Structure::new` or `FlexModel::new` failed | `PaperFlight::Stiff` with `Simulation::new`: never folds up | the same |

```rust
use std::sync::Arc;

use paper_flight::flex::{FlexModel, Layers};
use paper_flight::structure::{StiffnessParams, Structure};
use paper_flight::{AeroParams, Ending, Environment, FlightModel, PaperFlight, PaperMode, Plane, ThrowParams};
use paper_fold::fixtures::dart;

let geometry = dart();
let model = FlightModel::new(&geometry).unwrap();
// Once per plane, as the throw screen builds it.
let structure = Structure::new(&geometry, &model, StiffnessParams::default()).unwrap();
let plane = Plane::Bendable(Arc::new(FlexModel::new(&geometry, structure, Layers::Loose).unwrap()));

let throw = ThrowParams { speed: 10.0, ..ThrowParams::default() };
let flight = PaperFlight::new(plane, PaperMode::Stiff, throw, Environment::default(), AeroParams::default());
let Ok(PaperFlight::Stiff(mut simulation)) = flight else { panic!("stiff paper flies as one rigid body") };
let ending = (0..).find_map(|_| simulation.advance()).unwrap();
assert!(matches!(ending, Ending::Landed(_)));
```

`simulate_paper(plane, paper, throw, environment, params, max_time)` flies a `PaperFlight` to its end as `simulate` flies a stiff plane, and returns the `Trajectory` with its strains and, for bending paper, the most the paper bent over the flight as a `PaperBend`: each number its largest, measured at the release, every `LOOK_STEPS` steps (10, the states the app keeps) and at the end, as the app measures it. `paper-cli` flies its papers with it.

`forces(loaded, state, environment, params)` gives the weight and the air's force and torque about the centre of mass in one state, for the stiff plane (`Loaded::Stiff`) or bending paper in its shape (`Loaded::Bent`); `Simulation::forces` gives them for a flight in progress, with its own parameters (`Simulation::params`). They are the force and torque the equations of motion integrate from that state (`Equations::load_on_body`, a test holds them together). `Forces::lift`, `drag` and `acts_at` split the air's force for the app's arrows (D115); `acts_at` gives no point when the air's force is below `SMALL_AIR` (5 %) of the weight.

`CheckedFlight`, the older stiffness check of D21, is not flown by the app or `paper-cli` any more. It stays with its tests; its rule and its table of the presets are in the [archive](../../docs/archive/flight-model-rounds-2026-12-10.md#d21-the-rule-of-checkedflight).

`tests/flex_flight.rs` and `src/flex/run.rs` hold the flight rows of the design's "Checks": a plane without modes flies bit for bit, paper 25 times stiffer flies as far as the stiff plane, a plucked mode loses energy, the air damps every mode, bending relieves the load of the held dart, one mode turns the wings as all modes do, the wings start bent and do not swing past it, `the_basic` folds up at 15 m/s, the energy guard and the cost. `src/flex/targets/` holds the reference for bending of D105 at work, as tests: the hanging sheet against the heavy elastica (`sheet`, `hanging`), a held sheet (`held`) and the owner's coin on the dart (`coin`, `exact_coin`). No flight uses the exact solver. `thrown_sheet` flies the owner's throws of a blank sheet on 2026-12-12 ([the blank sheet](../../docs/flight/blank-sheet.md)): seven tests assert what that page states. The ignored investigations of FX3 and FX4, the probes that print the tables of these pages and the experiments E3 and E2 are in [`paper-lab`](../paper-lab/README.md) (D131).

```sh
cargo test -p paper-flight --release --test flex_flight table_of_the_presets -- --ignored --nocapture
cargo test -p paper-flight --release --lib flex::targets
```
