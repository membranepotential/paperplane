# Research: how flight simulation code is structured, and our flight crate held against it

*Written on 2026-12-12 for round H6. Part 1 reads the source trees and documentation of nine codes and two textbooks' published contents; every claim names its source, and every source was read on 2026-12-12. Part 2 reads `crates/paper-flight/src/` on `main` at commit `c465bfe` and the branch `p1-sheet-flight` at commit `44d9b4d`. Facts about our code carry that date. **My conclusion** marks my reasoning; **unverified** marks what rests on one source or on memory. This page is a proposal for the main session and the owner. It decides nothing and has no decision number.*

Back to the [docs index](../README.md).

Used by: nothing yet. It answers the owner's request of 2026-12-12 that the flight code should show the structure of the model.

## Summary

- The codes that are read agree on one split. The **state** of the body is one value. One **derivative function** maps a state to its rate of change. **Forces** are built inside that function from named parts. An **integrator** knows nothing but the state and the derivative. **Trim** and other analyses call the same force function. Decisions such as "the plane has landed" are made between steps, never inside the derivative. YASim says this last rule in a comment; nyx-space builds it into its `Dynamics` trait as a separate method.
- Our crate has the integrator and the build-once model right. The **force on the plane** is the part that is not one thing. It is summed in four places: `aero::air_load_and_kept` for stiff flight, `flex::air::bent_load` for bending flight, `aero::force_parts` for the polar, and `Simulation::motion_rate`, which adds the force of the turning air ([D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) and its guard. Analyses such as handling, the stiffness check and the test probes each reach into a different one of these places.
- Test-only hooks in the hot path are the visible sign of this. `main` already has six `#[cfg(test)]` sites in force and motion code. The probe of `p1-sheet-flight` adds three more, which read environment variables. A sum whose terms are named fields (JSBSim does this with its named aero functions) would make every term readable and switchable without hooks.
- **Proposed target:** one `AirLoad` type with one named field per physical term. One pure function `plane_air_load` that every caller uses: stiff and bent flight, handling, polar, stiffness check. A `Terms` value that says which terms count, carried as plain data the way `AeroParams` is. The guard's activity is returned as a value. The rigid motion and the bending are two implementations of the existing `Integrated` trait. Modules are named after the parts of `model.md`.
- **Do not copy:** JSBSim's global property tree and run-time XML configuration; SHARPy's shared mutable `data` object and settings dictionaries; a list of `dyn` force models. Our set of terms is fixed and known when the crate is compiled.
- **Path:** eight steps, each small enough for one agent. Step 0 commits the dump tool, which earlier refactoring rounds lost. Every later step proves itself with a byte-identical dump and the validation table.

## Terms

- **Derivative function:** the function `f` in `ẋ = f(x, t)`. It takes a state and returns its rate of change. Our code calls it the rate (`Simulation::rate`).
- **Term:** one physical part of the air's force, for example skin friction or the force of the turning air.
- **Hot path:** the code that runs four times per step of 0.5 ms (RK4), 8000 times per second of flight.
- **Hook:** a place in production code that behaves differently in tests, here `#[cfg(test)]` blocks that read a process-wide switch.
- **Dump:** a file that holds every number of a fixed set of flights, used to prove that a refactoring changed no result to the last bit (rounds RF-flight and RF-flight2).

## Part 1: what the sources do

### JSBSim

JSBSim is an open flight dynamics model in C++, used by FlightGear and others.

- **An executive runs a fixed list of models in order.** `FGFDMExec` is "the executive class through which all other simulation classes are instantiated, initialized, and run" ([FGFDMExec.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.h), class comment). The enum `eModels` lists `Propagate, Input, Inertial, Atmosphere, Winds, Systems, MassBalance, Auxiliary, Propulsion, Aerodynamics, GroundReactions, ExternalReactions, BuoyantForces, Aircraft, Accelerations, Output`, and the comment says "The order in which models are listed here determines the order of execution of the models" (same file).
- **Each model has a typed input struct, filled by the executive.** `FGFDMExec::LoadInputs` copies, for example, mass, inertia, the forces of `Aircraft` and of `GroundReactions` and the transforms of `Propagate` into `Accelerations->in` before that model runs ([FGFDMExec.cpp](https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.cpp), `case eAccelerations`). `FGPropagate` has its own `struct Inputs` ([FGPropagate.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGPropagate.h)). Beside these structs, a property tree with string names is read and written from outside: `GetPropertyValue(const std::string& property)` ([FGFDMExec.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.h)).
- **Aerodynamic forces are sums of named functions per axis.** The `<aerodynamics>` section holds `<axis name="{LIFT | DRAG | SIDE | ROLL | PITCH | YAW}">`, each with its force or moment definitions; body axes or axial-normal axes may be chosen instead, but "Systems may NOT be combined" ([FGAerodynamics.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.h), class comment). `FGAerodynamics::Run` adds the value of every function of an axis into one component, `vFnative(axis_ctr+1) += (*f)->GetValue()`, and then turns the result into body axes ([FGAerodynamics.cpp](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.cpp)). The class offers `GetAeroFunctionStrings` and `GetAeroFunctionValues`, so every term of the sum can be read by name ([FGAerodynamics.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.h)).
- **The integrator is chosen at run time, per quantity.** Four properties such as `simulation/integrator/rate/rotational` select one of `eNone, eRectEuler, eTrapezoidal, eAdamsBashforth2` to `5`, `eBuss1`, `eBuss2`, `eLocalLinearization`; the defaults are Adams-Bashforth 2 for the rates and trapezoidal for the positions ([FGPropagate.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGPropagate.h)). These methods use the derivative from earlier steps and so evaluate the forces once per step. **My conclusion:** that is why JSBSim can run its models in a fixed sequence once per frame, and why its "derivative" is not a function that an integrator can call several times per step.

### YASim (FlightGear)

YASim is FlightGear's second flight model. It builds forces from the parts of the aircraft: `Wing`, `Surface`, `Gear`, `Rotor` and engines are separate classes ([source folder](https://github.com/FlightGear/flightgear/tree/next/src/FDM/YASim)).

- **Three roles, three classes.** `RigidBody` "maintains all 'internal' state about an object, accumulates force and torque information from external sources, and calculates the resulting accelerations" ([RigidBody.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/RigidBody.hpp)). `BodyEnvironment` is the interface of objects "responsible for calculating external forces on a RigidBody object" ([BodyEnvironment.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/BodyEnvironment.hpp)). `Integrator` ties them together with "a fourth-order Runge-Kutta integration" ([Integrator.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/Integrator.hpp)). `Model` implements `BodyEnvironment::calcForces` and holds the parts ([Model.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/Model.hpp)).
- **The force function makes no decisions.** The comment on `calcForces`: "Because this method is called multiple times ('trials') as part of a Runge-Kutta integration, this is NOT the place to make decisions about anything but the forces on the object" ([BodyEnvironment.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/BodyEnvironment.hpp)).
- **What not to copy:** state in `float` arrays (`float v[3]`, `float orient[9]`, same file), and open notes such as "FIXME: need a 'chord' member for calculating moments" in [Surface.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/Surface.hpp).

### nyx-space (Rust, astrodynamics)

nyx-space is the most complete Rust code I found that documents force-model traits. The docs read are of version 2.6.0.

- **`Dynamics`** "handles and stores any equation of motion *and* the state is integrated" ([dynamics module](https://docs.rs/nyx-space/latest/nyx_space/dynamics/index.html)). Its one required method is `eom(&self, delta_t, state_vec, state_ctx, almanac) -> Result<vector, DynamicsError>`. A provided method `dual_eom` evaluates the same equations on dual numbers to get the Jacobian by automatic differentiation. A provided method `finally` makes "final adjustments after each successful integration step, such as updating a guidance mode" ([trait Dynamics](https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.Dynamics.html)). The trait is not dyn compatible; it has two implementors, `SpacecraftDynamics` and `GroundDynamics` (same page).
- **`ForceModel`** "evaluates mass-dependent forces acting on a spacecraft"; **`AccelModel`** evaluates "mass-independent accelerations acting directly on an orbit" ([dynamics module](https://docs.rs/nyx-space/latest/nyx_space/dynamics/index.html)). `ForceModel` has `eom` (the force), `gradient` (the force and its partial derivatives) and `estimation_index`. Its implementors are `Drag` and `SolarPressure` ([trait ForceModel](https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.ForceModel.html)).
- **My conclusion:** nyx separates three things: what a force is (`ForceModel`), how forces become a derivative (`Dynamics::eom`), and what happens after an accepted step (`finally`). It uses traits because its users put together different force sets for different missions. Our crate has one plane, one fixed set of terms, and no outside user who adds a term.

### Rapier (Rust, rigid-body physics)

Rapier's guide lists separate structures: `RigidBodySet` and `ColliderSet` hold the bodies, `IntegrationParameters` holds "the timestep length, solver iterations, and CCD substeps", and `PhysicsPipeline` ties "everything together" ([simulation structures](https://rapier.rs/docs/user_guides/rust/simulation_structures)). Its two extension traits, `PhysicsHooks` and `EventHandler`, act on contacts and events, not on forces (same page). **My conclusion:** a game engine does not abstract force models at all; outside forces are data on the bodies. It is evidence for not adding a force trait where one function suffices. Whether Rapier stores user forces per body I did not read (**unverified**).

### Vortex lattice and panel codes: AVL and Ptera Software

- **AVL** builds and factors the influence matrix once and reuses it: changing the Mach number "requires recomputation and re-factorization of the VL influence matrix, which consumes most of the computational effort. If the Mach number is held fixed, this computation needs to be done only once" ([avl_doc.txt](https://web.mit.edu/drela/Public/web/avl/avl_doc.txt)). It reads three plain-text input files (same document).
- **Ptera Software** (Python) separates four layers: geometry objects (`Airfoil`, `WingCrossSection`, `Wing`, `Airplane`, where wings are "automatically discretized into panels"); an `OperatingPoint` with the flow; problem objects (`SteadyProblem`, `UnsteadyProblem` and an aeroelastic and a free-flight variant) that join the two; and solvers that take a problem and `run()`. Trim is a function on top of the solvers, `analyze_steady_trim()` ([README](https://docs.pterasoftware.com/en/latest/README.html)). How its solvers split the influence matrix, the solve and the loads inside, the README does not say (**not read**).
- **XFLR5, VSPAERO and educational codes** I did not read.

### SHARPy (structure and air coupled)

SHARPy couples a beam model with an unsteady vortex lattice. Its solver `DynamicCoupled` keeps the structural solver and the aerodynamic solver apart and joins them in a loop ([source of DynamicCoupled, version rc-1.1.1](https://ic-sharpy.readthedocs.io/en/rc-1.1.1/_modules/sharpy/solvers/dynamiccoupled.html)):

- Per time step it iterates up to `fsi_substeps + 1` times: run the aerodynamic solver, map the air loads onto the structure (`map_forces`, which calls `mapping.aero2struct_force_mapping`), relax the forces, run the structural solver, test convergence on the structural coordinates.
- The interface between the two is a **mapping**: air forces on the aerodynamic grid become forces on the structural nodes, through `struct2aero_mapping`.
- All solvers share one mutable object, `self.data`, which each solver's `run()` returns and which holds `structure.timestep_info` and `aero.timestep_info`.

**My conclusion:** the useful idea is the mapping as the named interface between structure and air. Our [D48](../flight/model.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice) has the same thing (`flex::air::footprints`: which paper each strip sits on). The shared mutable `data` object and the subiteration are what we should not copy. [D46](../flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) integrates the rigid body and the shape coordinates in one RK4 state, so no subiteration is needed. ASWING I did not read.

### Textbooks and the standard for exchange

- **Stevens, Lewis and Johnson**, *Aircraft Control and Simulation*, 3rd edition (Wiley 2015). Its chapters 2 and 3 are "Modeling the Aircraft" and "Modeling, Design, and Simulation Tools" ([library record, contents](https://vufind.katalog.k.utb.cz/Record/kn-ocn923850079/TOC)). A publisher listing that a search returned puts "3.6 Steady-State Flight" and "3.7 Numerical Linearization" in chapter 3 (**unverified**, from a search snippet only). The F-16 model of its appendix A, as ported to Python by the AeroBench project, is one function `subf16_model(x, u, model)` that returns "aircraft state vector derivative for a given input". It calls one small function per coefficient (`cx`, `cy`, `cz`, `cl`, `cm`, `cn`, `dlda`, `dnda`, `dampp`, ...) and sums them ([subf16_model.py](https://github.com/stanleybak/AeroBenchVVPython/blob/master/code/aerobench/lowlevel/subf16_model.py)). **My conclusion:** this is the textbook split: one derivative function, forces from named parts. Trim and linearisation then work on that same function. That they do so in the book I take from the section titles only (**unverified**).
- **Etkin; Zipfel** (*Modeling and Simulation of Aerospace Vehicle Dynamics*): not read.
- **DAVE-ML** is "an XML grammar for exchanging aircraft simulation flight dynamic models". It follows ANSI/AIAA S-119-2011 "for simulation axes systems, variable names, and function table data descriptions", and its format supports "automatic verification" of an exchanged aero model ([daveml.org](https://daveml.org/)). How check cases are written in a file, the page does not say (**not read**). **My conclusion:** the aero model as data is a set of named variables and functions plus check cases that a second implementation must reproduce. Our validation table ([D13](../flight/README.md#d13-validation-before-tuning)) is the check cases; the named variables are what our force sum lacks.

### Practice: fixed step and the derivative

- "Fix your timestep" ([Gaffer on Games](https://gafferongames.com/post/fix_your_timestep/)): the simulation takes whole steps of a fixed `dt` from an accumulator; "the renderer produces time and the simulation consumes it in discrete dt sized steps"; the picture blends the last two states. Our app does this ([D12](../flight/README.md#d12-fixed-step-integration)); nothing to change.
- **A derivative function must be pure.** YASim's comment above and nyx's split between `eom` and `finally` say the same: an integrator calls the derivative at trial states that are never accepted, so it must not record events or change state.

### The sources side by side

| Question | JSBSim | YASim | nyx-space | Stevens and Lewis (AeroBench port) | SHARPy | Ptera Software | Our crate, 2026-12-12 |
|---|---|---|---|---|---|---|---|
| State | in `FGPropagate`, read through the property tree | `State` struct of `float` arrays | a typed `State` per dynamics | a vector of 13 numbers | `timestep_info` lists in a shared `data` object | per problem | `RigidState`; `Bent` adds the shape coordinates |
| Derivative function | none as such: models run once per frame in order | `BodyEnvironment::calcForces` | `Dynamics::eom` | `subf16_model(x, u)` | inside each solver | none (no free flight in the base solvers) | `Simulation::rate`, `flexible_rate`, `watched_rate`, private methods |
| How forces are composed | named functions summed per axis, readable by name | parts (`Wing`, `Surface`, `Gear`) add forces | one `ForceModel` value per force | one function per coefficient, summed | aero solver, then mapping | one solver per method | strips summed into two groups; [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)'s force added in `sim`; named parts exist only for the polar |
| Integrator | chosen per quantity at run time | fixed RK4 | chosen by the propagator | outside the model | inside each structural solver | per solver | one generic `rk4_step` over `Integrated` |
| Decisions between steps | the executive | outside `calcForces` by rule | `Dynamics::finally` | outside | the coupled loop | – | `step_by` and `step_flexible`, but the guard's activity leaves `rate` through a `Cell` |
| Analyses on the same force model | trim through the executive | its solver fits the model to performance numbers (**unverified**, from memory) | `gradient`, `dual_eom` | trim and linearisation by the book's section titles (**unverified**) | linear solvers | `analyze_steady_trim` | handling, polar and stiffness check, each through its own entry |
| Configuration | XML at run time, property tree | XML | Rust values | constants in code | settings dictionaries | Python objects | Rust values (`AeroParams`, `StiffnessParams`) |
| Structure and air apart | – | – | – | – | two solvers and a mapping | aeroelastic variant of a problem | `flex` with `footprints` as the mapping; one RK4 state ([D46](../flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) |

## Part 2: our crate held against it

### 1. Each part of the model and where it lives

The parts follow [model.md](../flight/model.md#contents), sections 1 to 11. Paths are under `crates/paper-flight/src/`.

| Part of the model ([model.md](../flight/model.md#the-computation-at-a-glance)) | Modules today | Remark |
|---|---|---|
| 1. Input, frames | `lib.rs` (`RigidState`, `Environment`, `AeroParams`), `throw.rs` | `AeroParams` sits in the crate root, not with the force model it tunes |
| 2. Mass properties | `mass.rs`, `model.rs` (`mass_properties`), `flex/mesh.rs` | one helper, `Moments`, used by both (RF-flight merged them) |
| 3. Surfaces, sheets, lattices, strips | `surface.rs`, `lattice/sheet.rs`, `lattice/strips.rs`, `lattice/mod.rs` | geometry and the attached-flow solve live together in `lattice/` |
| 4. The air at a strip | `aero/mod.rs` (`Flow`, `strip_parts`), `sim/mod.rs` (`Simulation::flow` builds the `Flow`), `handling/steady.rs` (builds its own `Flow`) | the `Flow` is built in two places |
| 5. Attached flow | `lattice/vortex.rs`, `lattice/load.rs`, `lattice/span.rs`, `aero/strip.rs` | |
| 6. Separated flow | `aero/strip.rs` | |
| 7. Blend, centre of pressure, friction, bent facets | `aero/strip.rs`, `lattice/span.rs` | one function, `strip_load`, holds 6, 7 and part of 8 |
| 8. Rotation: damping, rotational lift, added mass, [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) | lattice (damping), `aero/strip.rs` (rotational lift, turning drag), `added_mass.rs` (the matrix), `sim/mod.rs` (`total_inertia`; the [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) force and its guard in `motion_rate`) | **one part in four modules**; the [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) force is a force of the air but is computed in the equations of motion |
| 9. Equations of motion, guard, integrator, throw, landing | `sim/mod.rs` (`motion_rate`), `sim/integrator.rs`, `aero/guard.rs`, `flex/air.rs` (the guard again for the bent plane), `throw.rs`, `sim/hall.rs` | the guard is applied in three places: `aero::air_load_and_kept`, `flex::air::bent_load`, `Simulation::motion_rate` |
| 10. Stiffness check, folding up, bending | `structure/` (check of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) step 1), `flex/` (mesh, modes, air on the bent plane, release shape), `sim/fold_up.rs`, `sim/checked.rs`, `sim/paper.rs`, `sim/mod.rs` (`step_flexible`, `Bending`, `Coupling`) | **history:** `structure` (step 1) and `flex` (step 2) both stand; `CheckedFlight` is flown by tests only ([D68](../flight/model.md#d68-one-fold-up-rule-with-and-without-bending)) |
| 11. The report | `handling/`, `polar.rs`, `report.rs` | |
| Investigations | `aero/probe.rs`, `sim/probe.rs` (609 lines), `flex/probe/` (13 files), `flex/checks.rs`, `flex/energy/exact.rs` and siblings | test-only; they reach crate internals, so they cannot move to `tests/` |

Where one module holds several parts: `aero/strip.rs` holds sections 6, 7 and part of 8 in one function. That is fine: they are terms of one strip's load. `sim/mod.rs` (835 lines) holds the equations of motion, the [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) force, the step of three kinds of flight, the fold-up watch and the surface loads for drawing.

Where the tree follows history: `structure/` and `flex/` are steps 1 and 2 of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps), side by side. `sim/checked.rs` keeps the rule of [D21](../flight/README.md#d21-folded-up-in-the-air), which [D68](../flight/model.md#d68-one-fold-up-rule-with-and-without-bending) replaced for the app. `handling/` and `polar.rs` were built after the flight and enter the force model through their own doors. The cycles that `module_test.rs` allows, `sim`↔`structure` and `flex`→`structure`→`sim`, both come from one shortcut. `structure::condition::air_loads` builds a whole `Simulation` only to call `surface_loads()` (`structure/condition.rs`), because the per-surface loads are a method of `Simulation`, not of the force model.

### 2. The stable core and what is attached to it

**The core** is what every flight uses and what earlier rounds left unchanged:

- `FlightModel`, built once: mass properties, surfaces, six solved lattices with their load tables, added mass.
- The strip load (`aero/strip.rs`) and its sum over the lattices (`aero::strip_parts`).
- The rigid-body equations (`Simulation::motion_rate`) and `rk4_step` over the trait `Integrated`.
- Hall contact (`sim/hall.rs`) and the throw (`throw.rs`).

**The attachments** and the types through which they reach into the core:

| Attachment | Reaches the core through | Problem |
|---|---|---|
| Bending (`flex`) | `aero::strip_parts` with a `pose` closure; `aero::Pose`; `EnergyGuard`; a second rate function in `Simulation` and an `Option<Bending>` field | sums the strip loads again in `flex::air::groups` and applies the guard itself, so the bent plane has its own copy of the sum |
| Energy guard ([D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure), [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | `aero::guard::kept`, called in `aero` and in `sim::motion_rate`; its activity leaves the derivative through a `Cell<Kept>` in `step_by` and `step_flexible` | the guard is one rule in three places; a derivative function with a side output |
| Handling, polar | `aero::air_load`, `aero::force_parts` | `force_parts` sums the terms a second way, with its own copy of the guard factors; `handling::steady` builds its own `Flow` and needs its own E4 hook |
| Stiffness check | builds a `Simulation` for `surface_loads()` | the cause of both module cycles |
| Report | `Trajectory` and `Handling` only | clean: no reach into the core |
| Test probes | process-wide switches read in the hot path: `aero/strip.rs` (E4), `sim/mod.rs` `motion_rate` (E4), `handling/steady.rs` (E4), `flex/run.rs` (a thread-local `ExtraSpring`, three sites) on `main`; `aero::strip_parts`, `aero::air_load_and_kept` and `motion_rate` again (`SHEET_TERMS`) on `p1-sheet-flight` | see below |

**What the probe of `p1-sheet-flight` shows.** `aero/probe.rs` defines `Terms { lattice_turning, turning_force, guard }`, read once from the variable `SHEET_TERMS`. To take one term out it needs a hook in three functions in two modules, and it makes three private fields of `StripParts` public. **My conclusion:** the missing abstraction is a force sum whose terms are named. With it, "without the guard" or "without the force of the turning air" is a value passed in, not a hook. The polar's `Causes` and `aero::ForceParts` already name five terms (lattice, edge vortices, separated, friction, turning), but only for reading, and only for the polar. JSBSim makes the named terms the primary form and the sum derived ([FGAerodynamics.cpp](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.cpp)); we do it the other way around.

### 3. A proposed target structure

```text
src/
  lib.rs           RigidState, Environment, PHYSICS_DT, re-exports
  body/            mass.rs, added_mass.rs, linalg.rs           model.md §2, §8 (matrix)
  geometry/        surface.rs, sheets and strips               model.md §3
  air/             the force model                             model.md §4–8
    lattice/       vortices, solve once, load tables           §5
    strip.rs       the terms of one strip                       §6, §7, §8 (rotational lift)
    terms.rs       AirLoad, Terms                               new
    plane.rs       plane_air_load: sum, D103 force, guard        §8, §9 (guard)
    params.rs      AeroParams (moved from lib.rs)
  motion/          the derivative and its integration           model.md §9
    rigid.rs       rate of RigidState
    bending.rs     rate of Bent (shape coordinates), from flex/run.rs
    integrator.rs  rk4_step over Integrated
  flex/            mesh, springs, modes, footprints             model.md §10 (bending)
  flight/          Simulation, step, landing, fold-up watch,     model.md §9 (throw, landing), §10 (folding up)
                   throw.rs, hall.rs, record.rs, paper.rs
  analysis/        handling/, polar.rs, report.rs, structure/   model.md §10 (check), §11
```

The few central types:

| Type or function | What it is | Why, and its source |
|---|---|---|
| `FlightModel` | unchanged: everything built once per plane | AVL factors its influence matrix once ([avl_doc.txt](https://web.mit.edu/drela/Public/web/avl/avl_doc.txt)); [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) |
| `AirLoad` | one struct with one named field per term, each a force and torque in body axes: `lattice`, `edge_vortices`, `separated`, `friction`, `rotational_lift`, `turning_drag`, `turning_air` ([D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)); with `total()` and the guard factors that were applied | JSBSim's named functions per axis, readable by name ([FGAerodynamics.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.h)); the coefficient functions of [subf16_model.py](https://github.com/stanleybak/AeroBenchVVPython/blob/master/code/aerobench/lowlevel/subf16_model.py). A struct with fixed fields, not a `Vec<Box<dyn Term>>`: the terms are known when the crate is compiled, so a missing or doubled term cannot happen (root `CLAUDE.md`, "illegal states unrepresentable") |
| `Terms` | which terms count and whether the guard acts; `Terms::ALL` in the program | replaces the hooks. It has three callers: the program, the polar (which today needs `force_parts`), and the probes. It sits in `Flow` beside `&AeroParams`, so it needs no new parameter in any signature. It costs a few predictable branches per strip; step 3 measures that |
| `plane_air_load(model, flow, pose, terms) -> AirLoad` | **the one function** that sums the air's force on the plane, stiff or bent (`pose` is `None` for stiff), with the [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) force and the guard | "one source of truth" (root `CLAUDE.md`); handling, polar, structure check, stiff and bent flight call it |
| `Integrated` (exists) with `rate(&self, ctx) -> (Rate, Activity)` | the derivative returns the guard's activity as a value | YASim: the force function makes no decisions ([BodyEnvironment.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/BodyEnvironment.hpp)); nyx's `eom` is a pure function ([trait Dynamics](https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.Dynamics.html)); removes the `Cell` |
| `Simulation` | the step and the decisions between steps: landing, fold-up watch, guard count | nyx's `finally` ([trait Dynamics](https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.Dynamics.html)); YASim's rule above |

Data flow:

```text
PlaneGeometry ──FlightModel::new──▶ FlightModel ──Structure, FlexModel::new──▶ FlexModel (optional)

per evaluation (4 per step):
  state ──flow()──▶ Flow{air, ω, ρ, ν, &AeroParams, Terms}
        ──plane_air_load(model, flow, pose)──▶ AirLoad (named terms, guard factors)
        ──motion::rigid / motion::bending──▶ (Rate, Activity)
per step:
  rk4_step ──▶ next state ──Simulation──▶ landing? fold-up? count the guard

once per plane or flight, the same plane_air_load:
  handling, polar (AirLoad fields are the Causes), structure check (per-surface sums), report (reads Trajectory only)
```

What this does **not** add, and why:

- **No `ForceModel` trait and no list of force models.** nyx needs one because its users put together different forces ([dynamics module](https://docs.rs/nyx-space/latest/nyx_space/dynamics/index.html)). We have one fixed set, and [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) and [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) forbid terms per plane type. A trait with one implementor is the "premature generalisation" the root `CLAUDE.md` rules out.
- **No property tree, no names as strings.** JSBSim reads and writes values by string path ([FGFDMExec.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.h)). A typo becomes a run-time error, and any model may change any value. Our typed `in`-struct equivalent is the function signature. JSBSim itself fills typed `in` structs for its models ([FGFDMExec.cpp](https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.cpp)); that half is worth keeping, the tree is not. The probes' environment variables `E4_MOMENT` and `SHEET_TERMS` are a small property tree; `Terms` replaces them.
- **No configuration at run time by XML, no integrator chosen at run time.** JSBSim selects among ten integrators by property ([FGPropagate.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGPropagate.h)). [D12](../flight/README.md#d12-fixed-step-integration) fixes RK4; an option with one value is accidental complexity.
- **No shared mutable data object between solvers.** SHARPy's `self.data` is returned and reassigned by every solver ([DynamicCoupled](https://ic-sharpy.readthedocs.io/en/rc-1.1.1/_modules/sharpy/solvers/dynamiccoupled.html)). Our rigid body and shape coordinates are one RK4 state ([D46](../flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)); the mapping (`footprints`) is the only interface needed.
- **No inheritance tree of models.** JSBSim's models derive from `FGModel` with a virtual `Run` ([FGAerodynamics.h](https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.h)). Rust has no inheritance; enums cover the three kinds of flight.

### 4. The path

Step 7 is done (2026-12-13), adapted to the code after steps 1 to 6: `aero/` became `air/` with the lattice inside it (`air/lattice/`), `sim/` became `flight/` with `throw.rs` and a new `flight/equations.rs`. `body/`, `geometry/`, `motion/` and `analysis/` were not made: each would have been a folder for files that are already named after their part. The paths elsewhere in this note are those of 2026-12-12; the table at the top of [the flight model](../flight/model.md#the-model-at-a-glance) names the files of today.

Each step is one agent's work in its own worktree, with flights that do not change. The proof for every step: the dump is byte-identical to the one before the step, `tools/check --changed` passes, and the validation table ([D13](../flight/README.md#d13-validation-before-tuning)) prints the same rows. RF-flight and RF-flight2 proved their rounds this way (`.claude/reports/rf-flight.md`, `rf-flight2.md`, not in git). Their dump tool lived in a scratch folder and in `target/slot-4/rf-flight2/`; both are gone (checked 2026-12-12). So step 0 comes first.

| Step | Work | Proof | Notes |
|---|---|---|---|
| 0 | Commit the dump tool: an ignored test in `crates/paper-flight/tests/` that flies every corpus plane stiff, watched and bending at fixed throws and writes every state, every surface load, the handling values and the polar as hexadecimal floats to a file in `target/`; print its sha256 | runs twice with the same hash | RF-flight2's dump was 350 MB; a smaller set that still covers every code path is enough |
| 1 | `AirLoad` with named terms. `strip_load` returns them by name; `air_load_and_kept`, `force_parts` and `flex::air::groups` read them. The sum order of today stays | byte-identical dump | floating-point addition is not associative: keep the order term by term |
| 2 | Move the [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) force and its guard from `Simulation::motion_rate` into `air/plane.rs`; one `plane_air_load` for stiff and bent | byte-identical dump | `motion_rate` then takes an `AirLoad` total and gravity |
| 3 | `Terms` in `Flow`; replace the hooks of `SHEET_TERMS` and E4 by it; the probes pass a `Terms` value | byte-identical dump; instruction count of a stiff and a bending dart flight within 1 % (RF-flight2 measured instructions with `perf stat`, because cycle counts were too noisy) | E4 failed its test (next-model.md, E4). If it is closed, delete its code instead of porting it |
| 4 | Per-surface loads from `AirLoad` without a `Simulation`; `structure::condition` calls `plane_air_load` directly | byte-identical dump; `KNOWN_CYCLES` in `module_test.rs` loses `sim`↔`structure` | the cycle `flex`→`structure`→`sim` may also go, if `Structure::check_flight(&Simulation)` takes the state and model instead |
| 5 | The derivative returns `(Rate, Activity)`; `rk4_step` returns the worst activity; the `Cell` goes | byte-identical dump | |
| 6 | `Simulation` as an enum of three kinds of flight instead of `Option<Bending>` plus `Coupling`; one constructor (RF-flight recommended this) | byte-identical dump; public API changes, so `paper-app` and `paper-cli` change with it | needs the main session: it touches the crate's interface |
| 7 | Move files into the tree above; pure moves and renames | byte-identical dump | last, and in a quiet round: a move conflicts with every open branch in the crate |
| 8 | Probes: delete the closed investigations of `flex/probe/` and `sim/probe.rs` (their results are in the docs and reports), keep the reference solver of [D105](../flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) | the [D105](../flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) targets still pass | a cleanup the owner should approve: the code of an experiment is its record |

Steps 1 to 3 give what the owner asked for in substance: the force model reads as its terms. Steps 4 to 7 make the tree show it.

### 5. What I would not change

| Keep | Why |
|---|---|
| The lattice solved once per plane, a load table per strip, a step that only multiplies and adds | AVL does the same, for the same reason: the factoring is most of the cost ([avl_doc.txt](https://web.mit.edu/drela/Public/web/avl/avl_doc.txt)) |
| Fixed-step RK4 at 0.5 ms ([D12](../flight/README.md#d12-fixed-step-integration)) | the textbook choice and YASim's ([Integrator.hpp](https://github.com/FlightGear/flightgear/blob/next/src/FDM/YASim/Integrator.hpp)); reproducible to the bit; JSBSim's choice of integrators would cost that |
| The generic `rk4_step` over `Integrated` | it is already the split that nyx's `Dynamics` makes ([trait Dynamics](https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.Dynamics.html)), without the generality we do not need |
| Rigid body and shape coordinates in one state ([D46](../flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) | no subiteration as in SHARPy; the coupling is exact within a step |
| The strip as the unit of the force model, with no term per plane type ([D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip), [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure)) | the rule that keeps the model general; JSBSim's per-aircraft coefficient tables are what [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) rejects |
| The report reads only `Trajectory` and `Handling` | already clean: no reach into the core |
| `FlightModel` as a plain value with private fields | it is the "problem" object of Ptera Software ([README](https://docs.pterasoftware.com/en/latest/README.html)) in our terms |
| The module layering test (`module_test.rs`) | it will show each cycle that step 4 removes |

## What I could not verify

- How Stevens, Lewis and Johnson structure trim and linearisation: I have the chapter titles and, from one search snippet, two section titles. Etkin, Zipfel, ASWING, XFLR5 and VSPAERO: not read.
- DAVE-ML's check cases as a file element: the home page mentions automatic verification only.
- YASim's solver that fits the model to performance numbers: from memory, not read.
- The cost of `Terms` in the hot path: a guess of "a few branches"; step 3 measures it.

## Sources

All read on 2026-12-12.

1. JSBSim, `src/FGFDMExec.h` and `src/FGFDMExec.cpp`, branch master. <https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.h>, <https://github.com/JSBSim-Team/jsbsim/blob/master/src/FGFDMExec.cpp>
2. JSBSim, `src/models/FGAerodynamics.h` and `.cpp`. <https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.h>, <https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGAerodynamics.cpp>
3. JSBSim, `src/models/FGPropagate.h`. <https://github.com/JSBSim-Team/jsbsim/blob/master/src/models/FGPropagate.h>
4. FlightGear, YASim sources, branch next: `BodyEnvironment.hpp`, `Integrator.hpp`, `RigidBody.hpp`, `Model.hpp`, `Surface.hpp`. <https://github.com/FlightGear/flightgear/tree/next/src/FDM/YASim>
5. nyx-space 2.6.0, module `dynamics`, traits `Dynamics` and `ForceModel`. <https://docs.rs/nyx-space/latest/nyx_space/dynamics/index.html>, <https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.Dynamics.html>, <https://docs.rs/nyx-space/latest/nyx_space/dynamics/trait.ForceModel.html>
6. Rapier user guide, "Simulation structures". <https://rapier.rs/docs/user_guides/rust/simulation_structures>
7. M. Drela, H. Youngren, AVL user documentation, `avl_doc.txt`. <https://web.mit.edu/drela/Public/web/avl/avl_doc.txt>
8. Ptera Software, README of the documentation. <https://docs.pterasoftware.com/en/latest/README.html>
9. SHARPy, source of `sharpy.solvers.dynamiccoupled`, documentation version rc-1.1.1. <https://ic-sharpy.readthedocs.io/en/rc-1.1.1/_modules/sharpy/solvers/dynamiccoupled.html>
10. B. L. Stevens, F. L. Lewis, E. N. Johnson, *Aircraft Control and Simulation*, 3rd ed., Wiley 2015, contents in a library record. <https://vufind.katalog.k.utb.cz/Record/kn-ocn923850079/TOC>
11. AeroBench verification benchmark, `subf16_model.py` (the F-16 model of Stevens and Lewis, appendix A, in Python). <https://github.com/stanleybak/AeroBenchVVPython/blob/master/code/aerobench/lowlevel/subf16_model.py>
12. DAVE-ML home page. <https://daveml.org/>
13. G. Fiedler, "Fix Your Timestep!", Gaffer on Games. <https://gafferongames.com/post/fix_your_timestep/>
