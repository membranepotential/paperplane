# The flight model, step by step

This page describes how the program gets from a folded shape to a flight and to the report on that flight. It follows the order in which the computation runs and gives the mathematics of each step. It describes the model as the code has it. The reasons for each choice are in the decision records of [the flight page](README.md); this page links to them and does not repeat them.

Every formula names the file and function that holds it. All paths are relative to `crates/paper-flight/src/` unless the text says otherwise. One plane serves as the worked example throughout: the preset `classic_dart` (`crates/paper-fold/presets/classic_dart.ron`), folded from an A4 sheet of 80 g/m². [How the numbers and figures were made](#how-the-numbers-and-figures-were-made) gives the commands.

Decisions on this page: none. This page describes the model; every decision is on [the flight page](README.md).

Related pages: [flight decisions](README.md), [the crate's own README](../../crates/paper-flight/README.md), research notes [02 aerodynamics](../research/02-aerodynamics.md), [06 aerodynamic data](../research/06-aerodynamic-data.md), [07 paper structure](../research/07-paper-structure.md), [08 planes and throws](../research/08-planes-and-throws.md), [11 flow solvers](../research/11-flow-solvers.md).

## The model at a glance

Once per plane the program computes the mass, inertia and added mass of the folded paper, the surfaces the air sees, and six vortex lattices whose solve leaves a load table per strip; for a plane whose paper can bend it also builds a mesh of springs and its lowest bending shapes. Every step of 0.5 ms, four times for RK4, it sums the loads of all strips, lets the energy guard scale down a group of them that would add energy, adds the force of the turning air under the same guard, and advances the rigid body and, for a bendable plane, the shape coordinates. The player switches one thing, "Paper bends" ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)), which lets the bending act on the flight; the parameters are fixed in the program.

Paths are relative to `crates/paper-flight/src/`. The rows follow the order in which a force is built. A strip term carries its name in the code in parentheses: a field of `AirLoad` (`aero/mod.rs`), the load on one strip term by term, which `strip_load` computes and `AirLoad::groups` sums into the two groups of the energy guard.

| Part | What it does | State | Decision | Code | Text |
|---|---|---|---|---|---|
| Mass and inertia | mass, centre of mass and inertia tensor from the triangles of the panels | core | [D10](README.md#d10-one-rigid-body-with-forces-per-strip) | `model.rs`, `mass_properties`; `mass.rs` | [§2](#2-mass-properties) |
| Added mass | the air a plate must move when it speeds up or turns, a 6 × 6 matrix added to the plane's own | core | [added mass](README.md#added-mass) | `added_mass.rs`, `added_mass`; `sim/mod.rs`, `total_inertia` | [§8](#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll) |
| Surfaces | panels in one plane grouped into one plate each | core | [D10](README.md#d10-one-rigid-body-with-forces-per-strip) | `surface.rs`, `build_surfaces` | [§3](#3-from-panels-to-surfaces-sheets-lattices-and-strips) |
| Sheets and strips | surfaces that meet at a small angle form one sheet, cut into strips along the air; a kink in a strip is a bent facet | core | [D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface), [D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way), [D30](README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) | `lattice/sheet.rs`, `lattice/strips.rs` | [§3](#3-from-panels-to-surfaces-sheets-lattices-and-strips), [§7](#bent-facets-a-kink-in-a-strip) |
| Six lattices and their solve | horseshoe vortices on the strips, solved once per direction of the air; the result is a table of the attached load per strip; the six are blended by the direction of the air | core | [D10](README.md#d10-one-rigid-body-with-forces-per-strip), [D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings) | `lattice/mod.rs`, `Lattice::new`; `lattice/load.rs`, `AttachedLoad`; `aero/mod.rs`, `lattice_weights` | [§5](#5-attached-flow-the-vortex-lattice) |
| The air at a strip | the air relative to the strip's centre, its angle of attack and speed | core | [D10](README.md#d10-one-rigid-body-with-forces-per-strip) | `aero/strip.rs`, `strip_load` | [§4](#4-the-air-at-a-strip) |
| Lattice force (`lattice`) | the attached force and torque from the table, times the air density | core | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure) | `strip_load` | [§5](#5-attached-flow-the-vortex-lattice) |
| Centre-of-pressure shift (`centre_shift`) | moves the attached force back as the stall comes closer, later on a narrow surface | attached | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure), [D23](README.md#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) | `strip_load` | [§7](#the-centre-of-pressure-and-how-it-moves) |
| Edge vortices (`edge_vortices`) | the lift of the vortices along the side edges of a narrow surface, `K_v sin² α` | attached | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure), [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) | `strip_load`; `lattice/span.rs`, `FiniteSpan` | [§5](#5-attached-flow-the-vortex-lattice) |
| Separated flow (`separated`) | the normal force of a plate in stalled flow, ahead of mid-chord | core | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure) | `strip_load` | [§6](#6-separated-flow-the-plate-model) |
| Blend into stall (`attached_fraction`) | weighs attached against separated flow by the strip's angle; a narrow surface stalls later | core | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure), [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) | `aero/strip.rs`, `attached_fraction`; `FiniteSpan::new` | [§7](#the-blend), [stall angle](#the-stall-angle-depends-on-the-aspect-ratio) |
| Rotational lift (`rotational_lift`) | the force on a plate that turns in separated flow, across the air | attached | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure) | `strip_load` | [§6](#6-separated-flow-the-plate-model) |
| Turning drag (`turning_drag`) | the plate drag of the turning alone, which brakes a spin | attached | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure) | `strip_load` | [§6](#6-separated-flow-the-plate-model) |
| Friction (`friction`) | laminar skin friction on both sides plus a measured extra, not blended | core | [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure) | `strip_load` | [§7](#friction) |
| The sum | weights every strip by its lattice and its share, and sums two groups: attached loads and the rest | core | [D10](README.md#d10-one-rigid-body-with-forces-per-strip) | `aero/strip.rs`, `AirLoad::groups`; `aero/mod.rs`, `strip_parts`, `air_load_and_kept`; `aero/guard.rs`, `group_sums`; the whole load with the force of the turning air: `aero/plane.rs`, `plane_air_load` | [§9](#forces-and-moments) |
| Energy guard | scales a group of strip loads down while it would add energy; acts in 2 of 270 corpus flights | attached | [D11](README.md#the-blend) | `aero/guard.rs`, `EnergyGuard`, `kept` | [§9](#the-energy-guard) |
| Force of the turning air | `−ω × p`, the momentum of the air that moves with the plane turned with it; Munk's moment stays out | attached | [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) | `aero/plane.rs`, `PlaneAirLoad::of_strips`, `plane_air_load` | [§8](#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll) |
| Its guard | keeps of that force at most what the strip loads take out | attached | [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) | `PlaneAirLoad::of_strips`, `kept` | [§9](#the-energy-guard) |
| Equations of motion | gravity and the turning terms added; force and torque divided by the mass matrix with the added mass | core | [D10](README.md#d10-one-rigid-body-with-forces-per-strip) | `Equations::motion_rate`, `Equations::rate` | [§9](#forces-and-moments) |
| Integrator | classic RK4 with a fixed step of 0.5 ms | core | [D12](README.md#d12-fixed-step-integration) | `sim/integrator.rs`, `rk4_step` | [§9](#integrator-and-step) |
| Throw | the state at release from speed, angles, spin and height | core | [throw](README.md#throw-wind-and-landing) | `throw.rs`, `ThrowParams::release` | [§9](#the-throw) |
| Hall and landing | the flight ends where a corner first touches the hall | core | [D93](README.md#d93-one-hall-for-the-flight-and-the-picture) | `sim/hall.rs`, `first_contact`, `check_start` | [§9](#landing-and-wall-contact) |
| Bending model | a mesh of springs (12 mm) and its lowest modes, at most 8 below 250 Hz, built once per bendable plane | switch | [D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), [D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane), [D62](flexible-plane.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement), [D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated) | `flex/model.rs`, `FlexModel::new` | [flexible plane](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) |
| Air on the bent plane | the strips turn with the paper under them, never in pitch; the change of the lattice loads is solved anew every step | switch | [D48](flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice), [D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending), [D69](flexible-plane.md#d69-the-air-does-not-see-bending-inside-a-chord) | `flex/air.rs`, `bent_load`; `flex/run.rs`, `Flexing::renew` | [D48](flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice) |
| Coupling | shape coordinates and rigid body in one RK4 state; the flight starts in the shape that balances the release load | switch | [D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), [D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load) | `sim/mod.rs`, `Equations::flexible_rate`, `Bending::advance`; `flex/run.rs`, `balance` | [D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load) |
| Fold-up | a part turned beyond 45° for 0.04 s ends the flight; with the switch off the shape follows the air beside the stiff flight without acting back | attached | [D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches), [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) | `sim/paper.rs`, `PaperFlight::new`; `Equations::watched_rate`, `Bending::fold_up`; `sim/fold_up.rs` | [§10](#10-the-stiffness-check-and-folding-up-in-the-air) |
| Stiffness check | static beam check of each member; its `Structure` is built in the program as the base of the bending model | tests only | [D17](README.md#d17-structural-stiffness-in-two-steps), [D21](README.md#d21-folded-up-in-the-air) | `structure/`, `Structure::check`, `report`; `sim/checked.rs` | [§10](#10-the-stiffness-check-and-folding-up-in-the-air) |
| Handling values | trim, glide, stall, the speeds a plane takes, what a release error does; once per plane, on the stiff shape | read-out | [D20](README.md#d20-a-flight-report-from-the-trajectory-and-the-model), [D24](README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag), [D25](README.md#d25-what-a-small-error-of-the-release-does) | `handling/steady.rs`, `FlightModel::handling`; `handling/phugoid.rs` | [§11](#handling-values) |
| Flight report | class, events, numbers and one tip, from the path and the handling values | read-out | [D20](README.md#d20-a-flight-report-from-the-trajectory-and-the-model), [D26](README.md#d26-the-report-names-the-cause), [D36](README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise) | `report.rs`, `FlightReport::new` | [§11](#reading-a-flight) |
| Polar | lift and drag over the angle of attack, split by cause | tests only | [D13](README.md#what-the-model-can-reach) | `polar.rs`, `FlightModel::polar`; `aero/mod.rs`, `StripAirLoads::force_parts` | [§11](#steady-glide-and-trim) |

| State | Meaning |
|---|---|
| core | Runs in every flight of every plane; without it no plane flies as paper |
| attached | Runs in every flight (fold-up: of every bendable plane), on top of the core: a correction for a named effect that changes the result only in some motions, or a safety net |
| switch | Acts on the flight only while "Paper bends" is on (`PaperMode::Bending`, `Simulation::flexible`) |
| read-out | Computed by the program from the model, outside the flight, for the throw screen and the result card |
| tests only | The code exists; nothing outside `#[cfg(test)]` and `tests/` calls it |

A plane whose bending model cannot be built flies `Simulation::new` with either switch and never folds up. `paper-cli` flies as the throw screen does, and `--stiff` flies `Simulation::new`.

**Tried, and not in the model; planned, and not built.**

| What | State | Why | Text |
|---|---|---|---|
| The stiffness check ends the flight (`CheckedFlight`) | tests only | one fold-up rule from the bending model replaced it | [D21](README.md#d21-folded-up-in-the-air), [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) |
| Strips that pitch with the bending | dropped, no code | their air stiffness made a dart's trailing edges flutter from 17 m/s | [D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending) |
| Bent lattice loads renewed every 4th step | dropped | the largest turn of a hard throw depended on the step | [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) |
| A mesh of 8 mm in flight | dropped | two checks of [D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) fail on it | [D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated) |
| Glued layers | tests only (`flex::Layers::Glued`) | the program picks loose layers; glued bends only a little less | [open decisions](flexible-plane.md#open-decisions) |
| Munk's moment and the braking torque of Andersen and others (E4) | on the branch `experiment/e4` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)) | no plate tumbled any more, five presets of eight changed | [E4](next-model.md#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm) |
| A lattice with 8 to 16 panels along the chord | dropped, no code on `main` | the speed from which a mode grows fell with every refinement: an artefact | [D107](next-model.md#d107-the-air-still-does-not-see-bending-inside-a-chord) |
| The mesh solved with exact angles | tests only (`flex/energy/exact.rs`) | the reference for bending in the tests; far too slow for a flight | [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) |
| Coupled bending shapes, with two exact shapes (candidate 1 of [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)) | the coupled shapes in `paper-lab` (`bending/coupled.rs`), the candidate's test on the branch `experiment/e2` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)) | missed one row of 17 of its test: 16 % too soft against 15 % | [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet), [E2](next-model.md#e2-the-coupled-modes-with-two-exact-shapes) |
| Terms left out one at a time for the blank sheet | on the branch `experiment/sheet-terms` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)) | an investigation; nothing tuned | [one term at a time](blank-sheet.md#one-term-at-a-time) |
| The mesh stepped in time (candidate 2 of [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)) | planned, not chosen | 3 to 500 times over the budget, and the air has no load per triangle | [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) |
| The force as named terms, summed in one function for every caller | built in part (round RF-B) | the terms of a strip are `AirLoad`, the whole load of the air for stiff and bending flight is `plane_air_load`, the switches for terms became a `Terms` value in `Flow`, which went to a branch with [D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch); the loads per surface, the polar and the handling still sum the strips on their own, until rounds C and D | [ROADMAP, row 6a](../ROADMAP.md#the-order-from-here), [research 19](../research/19-flight-code-structure.md#3-a-proposed-target-structure) |

Effects that the model leaves out with no plan to add them, such as wind, ground effect and camber, are in [§14](#14-what-the-model-leaves-out).

**What the validation says.** The model is held against the validation table of [D13](README.md#d13-validation-before-tuning): exact mechanics, plain wings and plates from the literature, and a few whole planes ([§13](#13-validation)); no parameter was tuned to pass a row. Mechanics holds to rounding, the lift slopes of rectangles are 5 % to 9 % low, the sideways derivatives within 8 %, plates tumble and glide in the right order. The corpus of 32 expectations from books and physics hits 22, misses 8 and leaves 2 open ([corpus](corpus.md#counts)); five of the misses are book planes at the trim rule's first balanced rise. Known to be off: glides are steeper and shorter than real ones, three presets roll off, the greatest lift of a wide dart is a fifth low ([§13, where the model is weak](#where-the-model-is-weak); [weaknesses](../WEAKNESSES.md#the-list) rows 68, 69, 34), the blank sheet ([blank-sheet.md](blank-sheet.md), row 27), and the linear bending shapes bend too far in hard throws (row 138). The owner's measurements of real paper are planned in [measurements.md](measurements.md#steps-for-the-next-round); the first, on 2026-12-11, changed no value ([D85](measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper)).

## Contents

1. [Symbols and units](#symbols-and-units)
2. [The computation at a glance](#the-computation-at-a-glance)
3. [Input: the folded plane, frames and signs](#1-input-the-folded-plane-frames-and-signs)
4. [Mass properties](#2-mass-properties)
5. [From panels to surfaces, sheets, lattices and strips](#3-from-panels-to-surfaces-sheets-lattices-and-strips)
6. [The air at a strip](#4-the-air-at-a-strip)
7. [Attached flow: the vortex lattice](#5-attached-flow-the-vortex-lattice)
8. [Separated flow: the plate model](#6-separated-flow-the-plate-model)
9. [The blend, the centre of pressure, friction, bent facets](#7-the-blend-the-centre-of-pressure-friction-bent-facets)
10. [Rotation: damping, rotational lift, added mass, yaw and roll](#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll)
11. [Equations of motion, the throw, landing](#9-equations-of-motion-the-throw-landing)
12. [The stiffness check and folding up in the air](#10-the-stiffness-check-and-folding-up-in-the-air)
13. [The flight report](#11-the-flight-report)
14. [All tunable parameters](#12-all-tunable-parameters)
15. [Validation](#13-validation)
16. [What the model leaves out](#14-what-the-model-leaves-out)
17. [The model against the measurements](#15-the-model-against-the-measurements)
18. [How the numbers and figures were made](#how-the-numbers-and-figures-were-made)

## Symbols and units

All quantities are in SI units; angles are in radians inside the formulas and in degrees in the text and the figures. Vectors are bold. A hat marks a unit vector.

| Symbol | Meaning | Unit |
|---|---|---|
| $m$, $W = m g$ | mass and weight of the plane | kg, N |
| $\sigma$, $t$ | mass per area and thickness of the paper | kg/m², m |
| $\mathbf{c}$ | centre of mass in the plane frame | m |
| $\mathbf{I}$ | inertia tensor about the centre of mass, body axes | kg·m² |
| $\mathbf{x}$, $\mathbf{v}$ | position and velocity of the centre of mass, world axes | m, m/s |
| $\mathbf{q}$ | orientation: the unit quaternion that turns body axes into world axes | – |
| $\mathbf{v}_b$ | velocity of the centre of mass in body axes | m/s |
| $\boldsymbol{\omega}$ | angular velocity in body axes | rad/s |
| $\mathbf{U} = -\mathbf{v}_b$ | velocity of the air relative to the plane at the centre of mass, body axes (`air` in the code) | m/s |
| $\mathbf{u}$ | velocity of the air relative to the paper at one point | m/s |
| $V$ | speed of the plane through the air | m/s |
| $\rho$, $\nu$, $g$ | density and kinematic viscosity of the air, gravity | kg/m³, m²/s, m/s² |
| $\bar{q} = \tfrac12 \rho V^2$ | dynamic pressure | Pa |
| $\alpha$, $\beta$ | angle of attack and sideslip | rad |
| $\gamma$ | descent angle: the angle of the flight path below the horizon | rad |
| $\theta$ | path angle above the horizon (so $\theta = -\gamma$ in a glide) | rad |
| $\phi$ | bank: the angle of the right wing tip below the horizon | rad |
| $L$, $D$, $N$ | lift (across the path), drag (along the air), normal force (across the paper) | N |
| $C_L$, $C_D$, $C_N$ | the same divided by $\bar{q} S$ | – |
| $S$, $b$, $\ell$ | plan area, span and length of the plane | m², m, m |
| $\mathit{AR}$ | aspect ratio of a sheet: extent across the flow squared over area | – |
| $c$, $w$, $A = c\,w$ | chord, width and area of a strip | m, m, m² |
| $\mathbf{r}$ | position of a strip's centre relative to the centre of mass | m |
| $\hat{\mathbf{n}}$, $\hat{\mathbf{e}}$, $\hat{\mathbf{s}} = \hat{\mathbf{n}} \times \hat{\mathbf{e}}$ | a strip's normal, its upstream direction, its direction across the flow | – |
| $\Gamma$ | circulation of a vortex | m²/s |
| $f$ | attached fraction: the weight of the attached flow in the blend, 0 to 1 | – |
| $\alpha_b$ | blend angle: the angle that $f$ is computed from | rad |
| $\alpha_0$, $\delta$ | stall angle and stall width of a wide wing (`stall_angle`, `stall_width`) | rad |
| $\Delta$ | how much later a narrow sheet stalls (`stalls_later`) | rad |
| $\eta$ | share of the two-dimensional circulation that a finite sheet keeps (`circulation_share`) | – |
| $K_v$ | vortex lift constant of the side edges (`vortex_lift`) | – |
| $C_{90}$ | drag coefficient of the sheet held across the flow (`plate_coefficient`) | – |
| $C_R$, $k_{cp}$, $C_{f0}$ | `rotational_lift`, `pressure_centre_shift`, `extra_friction` | – |
| $\mathbf{M}_a$ | added mass matrix per unit air density | m³, m⁴, m⁵ |
| $\Delta t$ | time step (`PHYSICS_DT`) | s |
| $x_{cm}$, $x_{np}$, $K_n$ | centre of mass and neutral point behind the nose, static margin | m, m, – |
| $V_g$, $V_1$ | glide speed and level speed | m/s |
| $G$ | glide ratio $L/D$ in the steady glide | – |
| $p$, $d$ | `pull_up` and `drag_from_lift` of the phugoid with drag | – |
| $B$ | bending stiffness of one layer of paper per unit width | N·m |
| $k_c$ | stiffness of a crease per unit length and layer (`crease_stiffness`) | N |
| $\varphi$, $\varphi_{max}$ | turn of a member at its root, and the fold limit | rad |

## The computation at a glance

The work splits into three parts: a model built once per plane, a step repeated 2000 times per second of flight, and a report written once per flight.

```mermaid
flowchart TD
    G[PlaneGeometry panels and paper] --> MP[Mass properties]
    G --> SU[Surfaces and joints]
    SU --> SH[Sheets]
    SH --> LA[Six lattices with strips and vortices]
    SU --> AM[Added mass matrix]
    LA --> LT[Load table per strip]
    MP --> FM[FlightModel]
    LT --> FM
    AM --> FM
    G --> ST[Structure parts and halves]
    FM --> HA[Handling values]
    TH[ThrowParams] --> SIM[Simulation steps]
    FM --> SIM
    ST --> FX[FlexModel bending patterns]
    FX --> SIM
    SIM --> FU[Fold check of the parts every step]
    FU --> TR[Trajectory and ending]
    TR --> RE[FlightReport class events numbers]
    HA --> RE
    RE --> TIP[Tip]
```

*Diagram 1: the pipeline. Read it from top to bottom: everything above `FlightModel` runs once per plane, `Simulation steps` and the fold check run during the flight, the report runs once at its end. `FlexModel` exists only for a plane whose paper can bend; it is built from the `Structure` and the flight model ([flexible-plane.md](flexible-plane.md)). The fold check is the rule of [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending): it runs in every flight of a bendable plane, with the switch "Paper bends" off or on.*

```mermaid
flowchart LR
    subgraph ONCE[Once per plane]
        A1[Mass centre inertia]
        A2[Surfaces joints sheets]
        A3[Six lattices and their strips]
        A4[Solve the vortex system for six unit motions]
        A5[Load table per strip 21 by 6 numbers]
        A6[Added mass matrix]
        A7[Handling values]
    end
    subgraph STEP[Per step four times for RK4]
        B1[Air and turn rate in body axes]
        B2[Weights of the six lattices]
        B3[Per strip attached load from the table]
        B4[Per strip plate model friction blend]
        B5[Energy guard]
        B6[Solve six equations for the accelerations]
    end
    subgraph CHECK[Every step of a bendable plane]
        C1[Turn of each part from the shape coordinates]
        C2[Past 45 degrees for 0.04 s: folded up]
    end
    ONCE --> STEP --> CHECK
```

*Diagram 2: what is computed once and what per step. The linear system of the vortex lattice is solved once; a step only multiplies and adds.*

## 1. Input: the folded plane, frames and signs

**What comes in.** The fold engine hands over a `PlaneGeometry` (`crates/paper-fold/src/geometry.rs`): the `Paper` (sheet size, mass per area $\sigma$, thickness $t$) and a list of `Panel`s. A panel is one flat, convex piece of one layer of paper, placed in space. Two layers that lie on each other are two panels; a panel's `stack_rank` says which place it has in its stack. The panels of a plane folded from a whole sheet together have the area of the sheet, because paper does not stretch.

**Frames.** Three right-handed frames are in use (`lib.rs`, module comment; [Frames](README.md#frames)):

| Frame | Origin | Axes |
|---|---|---|
| Plane frame | arbitrary, set by the fold engine | $+x$ to the nose, $+y$ up, $+z$ to the right wing |
| Body frame | the centre of mass | the axes of the plane frame |
| World frame | on the floor below the point of release | $+X$ down the hall, $+Y$ up, $+Z$ to the thrower's right |

![Three views of the classic dart with the body axes](figures/frames.svg)

*Figure 1: the classic dart from the right side, from above and from behind, with the body axes at its centre of mass. See the keel below the wing, the two wing halves that are one sheet, and the sizes: 312 mm long, 108 mm span, keel 58 mm deep.*

**Signs.** The right-hand rule fixes the sense of every rotation:

| Quantity | Positive means |
|---|---|
| $\omega_x$, torque $\tau_x$ (roll) | the right wing goes down |
| $\omega_y$, torque $\tau_y$ (yaw) | the nose turns to the left |
| $\omega_z$, torque $\tau_z$ (pitch) | the nose goes up |
| angle of attack $\alpha$ | the air meets the plane from below |
| sideslip $\beta$ | the plane slips toward its right wing, the air comes from the right |
| bank $\phi$ | the right wing is down |
| heading of a throw | to the thrower's right |

The world frame is an inertial frame. The hall has no wind: the code has no term for moving air (`Equations::flow` in `sim/mod.rs`).

**Units.** The flight crate computes in SI units with 64-bit floats. Angles are radians inside; `ThrowParams` and the reports state which fields are degrees.

**The classic dart as input.** 18 panels, paper of 80 g/m² and 0.1 mm, so $\sigma$ = 0.08 kg/m² and $t$ = 1·10⁻⁴ m.

## 2. Mass properties

**What it computes and why.** The equations of motion need the mass $m$, the centre of mass $\mathbf{c}$ and the inertia tensor $\mathbf{I}$. The paper has no thickness for this purpose: each panel is a thin flat plate with mass per area $\sigma$.

**Mathematics.** `mass_properties` in `model.rs` cuts every panel into triangles with corners $\mathbf{p}_1, \mathbf{p}_2, \mathbf{p}_3$ (plane frame). For one triangle:

$$m_\triangle = \sigma \cdot \tfrac12 \left| (\mathbf{p}_2-\mathbf{p}_1) \times (\mathbf{p}_3-\mathbf{p}_1) \right| \tag{1}$$

*In words: the mass of a triangle is the mass per area times its area.*

$$m = \sum m_\triangle, \qquad \mathbf{c} = \frac{1}{m} \sum m_\triangle \, \frac{\mathbf{p}_1+\mathbf{p}_2+\mathbf{p}_3}{3} \tag{2}$$

*In words: the centre of mass is the mass-weighted mean of the triangle centroids.*

The inertia needs the second moment $\mathbf{C} = \int \mathbf{r}\mathbf{r}^{T}\,dm$. A point of the triangle is $\mathbf{r} = \zeta_1\mathbf{p}_1 + \zeta_2\mathbf{p}_2 + \zeta_3\mathbf{p}_3$ with weights $\zeta_i \ge 0$ that add up to 1. For a uniform triangle the mean of $\zeta_i\zeta_j$ is $1/6$ for $i = j$ and $1/12$ otherwise. Multiplying out $\mathbf{r}\mathbf{r}^T$ and inserting these means gives, with $\mathbf{s} = \mathbf{p}_1+\mathbf{p}_2+\mathbf{p}_3$:

$$\mathbf{C}_\triangle = \frac{m_\triangle}{12} \left( \mathbf{p}_1\mathbf{p}_1^T + \mathbf{p}_2\mathbf{p}_2^T + \mathbf{p}_3\mathbf{p}_3^T + \mathbf{s}\mathbf{s}^T \right) \tag{3}$$

*In words: the second moment of a thin triangle follows from its three corners alone; $\mathbf{s}$ is the sum of the corners.*

$$\mathbf{I}_O = \operatorname{tr}(\mathbf{C})\,\mathbf{1} - \mathbf{C}, \qquad \mathbf{I} = \mathbf{I}_O - m\left( |\mathbf{c}|^2\,\mathbf{1} - \mathbf{c}\mathbf{c}^T \right) \tag{4}$$

*In words: the inertia about the origin follows from the summed second moment $\mathbf{C}$; the parallel-axis rule moves it to the centre of mass. $\mathbf{1}$ is the unit matrix.*

**Assumptions and limits.** The layers of a stack are counted at the places the fold engine gives them. Glue, tape and paper clips do not exist. The result does not depend on where the plane frame has its origin.

**Code and tests.** `mass_properties` in `model.rs`, with the sums of `Moments` in `mass.rs`. Tests in the same file: `flat_sheet_has_the_textbook_inertia` (an unfolded sheet gives $m(a^2+b^2)/12$ about its normal), `total_mass_equals_the_mass_of_the_panels`, `inertia_does_not_depend_on_where_the_plane_frame_has_its_origin`. Decision record: [Mass properties](README.md#mass-properties).

**The classic dart.**

| Quantity | Value |
|---|---|
| $m$ | 4.9896 g (the whole A4 sheet: 0.210 m × 0.297 m × 80 g/m²) |
| $\mathbf{c}$ in the plane frame | (−11.95, −6.99, 0) mm |
| nose and tail from the centre of mass | +151.4 mm and −160.3 mm, so $\ell$ = 311.7 mm and $x_{cm}$ = 52.4 % of $\ell$ behind the nose |
| $I_{xx}$ (roll) | 1.928·10⁻⁶ kg·m² |
| $I_{yy}$ (yaw) | 3.102·10⁻⁵ kg·m² |
| $I_{zz}$ (pitch) | 3.041·10⁻⁵ kg·m² |
| $I_{xy}$ | −1.12·10⁻⁶ kg·m²; $I_{xz} = I_{yz} = 0$ by symmetry |

The roll inertia is 16 times smaller than the other two: a dart is long and narrow. That ratio returns in the [sideslip stiffness](#handling-values).

## 3. From panels to surfaces, sheets, lattices and strips

**What it computes and why.** The air does not see panels. It sees areas of paper, and it flows along them. This step turns the panels into the pieces on which the forces are computed. Four terms, each built from the one before:

| Term | What it is | Code |
|---|---|---|
| **Surface** | All panels that the air sees as one flat plate: parallel layers that lie on each other or touch in one plane | `Surface`, `surface.rs` |
| **Joint** | A line along which the paper goes on from one surface into another, with a turn of less than a right angle | `joint`, `surface.rs` |
| **Sheet** | Surfaces that are joined by turns of at most the parting angle, 20° to 40° (see below). The air flows across such a line without leaving the paper | `Sheet`, `lattice/sheet.rs` |
| **Strip** | A band of a sheet along the flow, a few millimetres wide. Each strip gets one force | `Strip`, `lattice/mod.rs` |

**Surfaces.** `group_by_plane` puts two panels into one surface if their normals differ by at most 0.5° (`PARALLEL_TOLERANCE`), their planes lie at most a stack gap apart (`stack_gap`: 1 mm, or 1.5 paper thicknesses if that is more), and their outlines touch or overlap. A stack of any height is one surface. The surface keeps the outlines that are not covered by another one, measures its area with 256 strips (`AREA_STRIPS`) so that overlapping layers count once, and gets two axes in its plane: the first is $+x$ projected into the plane (or $+y$ if that projection is shorter than 0.5).

**Joints and what "paper that goes on across a line is one surface" means.** A wing whose trailing edge is bent up by a few degrees is, as a set of planes, two surfaces. To the air it is one wing with a kink. The same holds for the two wing halves that meet over the keel. So the model follows the paper across the line ([D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface)):

1. `joint` looks for the longest line along which an edge of one surface touches the other surface. It must be at least twice as long as the joint's reach (the larger of the stack height and $\sqrt{\text{smaller area}}/24$) and lie along the line in which the two planes cut each other (cosine at least 0.98).
2. The joint stores the **continuity**: the cosine of the angle by which the paper turns there. A turn of 6° has 0.995; a right angle has 0 and is no joint.
3. `connect` carries the continuity on across several joints: the continuity between two surfaces is the largest product of cosines along any chain of joints.
4. Every size that the formulas below need is then taken across the joints. The **effective extent** of a surface is its extent widened by the joined paper, each piece weighted by its continuity; the **effective area** is the sum of continuity times area (`effective_extent`, `effective_area`). The aspect ratio and the plate coefficient of a wing with a bent corner are those of the whole wing.
5. A **sheet** is a set of surfaces joined by turns of at most the **parting angle**. One lattice of vortices spans a sheet, so the lift of the wing does not drop to zero at the kink and start again behind it.

Geometrically: unfold the smaller surface about the joint into the plane of the larger one. The strips are laid on this flattened sheet. Each small panel of a strip then takes the normal that the real paper has under it, so the kink still deflects the air ([Bent facets](#bent-facets-a-kink-in-a-strip)).

**Six lattices.** The direction of the flow decides which edge of a sheet is its leading edge. The model prepares six sets of strips, one for the air coming from each of $+x, -x, +y, -y, +z, -z$ in body axes (`DIRECTIONS` in `lattice/mod.rs`; [Six lattices](README.md#six-lattices)). In a set, a sheet is **lifting** if its largest surface is tilted against the direction by at most the parting angle ($\arcsin |\hat{\mathbf{n}} \cdot \hat{\mathbf{d}}| \le \theta$). A lifting sheet gets vortices. A sheet that stands more across the flow gets strips for the plate model only. The flow direction on a sheet is the direction $\hat{\mathbf{d}}$ projected into the plane of its largest surface.

**The parting angle is a band** ([D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way)). One angle $\theta$ decides both rules above. It is not one number: each lattice is the mean of the lattices for all $\theta$ in the band from 20° to 40° (`PARTING`), weighted by the smooth step

$$P(a) = 3t^2 - 2t^3, \qquad t = \operatorname{clamp}\!\left(\frac{a - 20^\circ}{40^\circ - 20^\circ}, 0, 1\right) \tag{3a}$$

*In words: $P(a)$ is the share of the parting angles below $a$. A joint that turns by $a$ is parted in that share of the lattices, and a sheet tilted by $a$ carries no vortices in it.*

The turns and tilts that lie inside the band cut it into pieces (`changes`). All $\theta$ of a piece give the same sheets, so `Lattice::new` builds one lattice per piece, at the middle of the piece (`parted_at`), and each of its strips carries the weight of the piece, $P(\text{upper end}) - P(\text{lower end})$, as its `share`. Every load of the strip is multiplied by it. Neighbouring pieces with the same sheets are one; a piece of weight below $10^{-9}$ (`LEAST_SHARE`) is left out. A plane with no turn and no tilt in the band has one lattice per direction, as before; each turn or tilt in the band adds at most one.

**Strips.** `SheetCut` (`lattice/strips.rs`) cuts every sheet into strips along the flow:

- The widest lifting sheet gets 12 strips (`STRIPS_ACROSS`). Every other sheet gets strips of about the same width, at least 2 (`MIN_STRIPS`).
- A strip's **chord** $c$ is the length of paper along its centre line, its **width** $w$ the extent of the sheet divided by the number of strips.
- The strip stores its centre $\mathbf{r}$, its normal $\hat{\mathbf{n}}$, its upstream direction $\hat{\mathbf{e}}$, the plate coefficient $C_{90}$ of its surface and three numbers of its sheet's aspect ratio (`FiniteSpan`, [section 7](#the-stall-angle-depends-on-the-aspect-ratio)).
- A strip is left out where a larger surface of another sheet lies within 2 mm of it (`COVER`): paper pressed onto other paper feels no air on its own.

On a lifting sheet each strip is cut into 4 panels along the chord (`PANELS_ALONG`), the **stations** of the vortex lattice. [Section 5](#5-attached-flow-the-vortex-lattice) puts one vortex on each.

![The lattice of the classic dart seen from above and from the side](figures/lattice.svg)

*Figure 2: the lattice for air from the nose on the classic dart. The wing sheet has 12 strips of 4 panels, the keel 7 strips of 4 panels. Each panel carries the bound piece of a vortex at a quarter of its length and a control point at three quarters. The strips run from the leading edge to the trailing edge, so their chords differ: 65 mm at the tip, 282 mm at the root.*

**Assumptions and limits.** Between 20° and 40° a joint is a blend of a kink in one wing and a line between two sheets; the values of the plane pass from one to the other smoothly, over the 20°. Two rules still switch at one value: a strip or vortex within 2 mm under a larger surface is left out (`COVER`), which makes the loads jump where a wing closes on the keel: past 137° to 138° of the shape screen's hinge slider on the classic dart, past 126° to 127° on `the_basic`, and the strip count is rounded up. Surfaces that meet in one point and cannot all be laid flat are unfolded about one joint each, and the rest gapes by fractions of a millimetre. The aspect ratio of an L-shaped sheet is still extent squared over area. The README lists these in [D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface).

**Code and tests.** `surface.rs` (`group_by_plane`, `surface`, `joint`, `connect`, `effective_extent`, `effective_area`, `joined`), `lattice/` (`Sheet::new`, `Lattice::new`, `parted_at`). The unit tests of both files check single rules. `tests/robustness.rs` holds the two properties that matter most: `a_bend_along_any_line_changes_the_air_load_in_proportion_to_its_angle` (no jump when a flat sheet gets a small bend) and `the_air_force_changes_continuously_with_the_direction_of_the_flow` (no jump between the six lattices).

**The classic dart.** 5 surfaces: two wing halves of 86.4 cm² each, two rear wedges of 4.6 cm² bent up by 6°, and the keel of 87.7 cm². 2 sheets: the wing (both halves and both wedges) and the keel. The lattice for air from the nose has 19 strips (12 on the wing, 7 on the keel) and 76 vortices. The lattices for air from above, below, left and right have 24 strips each, 12 of them lifting, and 48 vortices. A load evaluation touches at most 67 strips. The wing strips are 8.9 mm wide. The plan area (the wing strips projected onto the $x$-$z$ plane, `plan_area` in `polar.rs`) is $S$ = 189.4 cm².

## 4. The air at a strip

**What it computes and why.** Every force formula starts from the velocity of the air relative to the paper at the strip. This step gets it from the motion of the body.

**Mathematics.** The simulation turns the velocity of the centre of mass into body axes and takes its negative (`Equations::flow` in `sim/mod.rs`):

$$\mathbf{U} = -\,\mathbf{q}^{-1}\,\mathbf{v}\,\mathbf{q} \tag{5}$$

*In words: seen from the plane, still air moves backward with the plane's own speed. $\mathbf{q}^{-1}\mathbf{v}\,\mathbf{q}$ is the world vector $\mathbf{v}$ expressed in body axes.*

A strip at $\mathbf{r}$ also moves because the plane turns. The air at the strip is (`strip_load` in `aero/strip.rs`):

$$\mathbf{u} = \mathbf{U} - \boldsymbol{\omega} \times \mathbf{r} \tag{6}$$

*In words: the air at a strip is the air at the centre of mass minus the strip's own velocity from the rotation.*

The strip splits it into the part through the paper and the part along it:

$$u_n = \mathbf{u} \cdot \hat{\mathbf{n}}, \qquad \mathbf{u}_t = \mathbf{u} - u_n \hat{\mathbf{n}}, \qquad \alpha = \operatorname{atan2}\left( |u_n|, |\mathbf{u}_t| \right) \tag{7}$$

*In words: the local angle of attack $\alpha$ of a strip is the angle between the air and the plane of the paper, between 0° and 90°. The sign of $u_n$ says which face the air meets.*

For the whole plane, the angle of attack and the sideslip are defined from the velocity in body axes (`Steady::load` in `handling/steady.rs`, `Moment` in `report.rs`):

$$\mathbf{v}_b = V \left( \cos\alpha\cos\beta,\; -\sin\alpha\cos\beta,\; \sin\beta \right), \qquad \alpha = \operatorname{atan2}\left( -v_{b,y},\, v_{b,x} \right) \tag{8}$$

*In words: at a positive angle of attack the plane moves forward and, in its own axes, downward; at a positive sideslip it also moves toward its right wing.*

The **dynamic pressure** $\bar{q} = \tfrac12 \rho V^2$ is the pressure that air of speed $V$ exerts when it is brought to rest. All air forces scale with it. The **Reynolds number** $\mathit{Re} = |\mathbf{u}|\,c/\nu$ compares inertia with viscosity in the flow along a chord; it enters only the friction ([section 7](#friction)).

![Angle of attack and descent angle from the side, sideslip from above](figures/angles.svg)

*Figure 3: the angles. Left, from the side: the angle of attack $\alpha$ lies between the plane's $x$ axis and its velocity, the descent angle $\gamma$ between the velocity and the horizon. Right, from above: the sideslip $\beta$ lies between the velocity and the plane's plane of symmetry.*

**Which lattice.** `lattice_weights` in `aero/mod.rs` blends the six sets of strips by the direction the air comes from, $-\hat{\mathbf{U}}$ with $\hat{\mathbf{U}} = \mathbf{U}/|\mathbf{U}|$:

$$\psi_k = \frac{\max\left( -\hat{\mathbf{U}} \cdot \hat{\mathbf{d}}_k - 0.5,\; 0 \right)^2}{\sum_j \max\left( -\hat{\mathbf{U}} \cdot \hat{\mathbf{d}}_j - 0.5,\; 0 \right)^2} \tag{9}$$

*In words: a lattice counts once the air comes from within 60° of its direction $\hat{\mathbf{d}}_k$; the weights add up to 1 and change smoothly. At most three are non-zero.*

In a glide only the lattice for air from the nose is in use. Between 30° and 60° of angle of attack the lattice for air from below takes over ([Figure 5](#the-blend), lower panel).

**Assumptions and limits.** The weights follow the velocity of the centre of mass. A plane that spins fast while its centre of mass hardly moves meets the air from different sides at different places, and the model still uses one blend ([Six lattices](README.md#six-lattices), known limit). The air is still: no wind, no gusts, no wake of the thrower.

**Code and tests.** `Equations::flow` (`sim/mod.rs`), `strip_load` and `lattice_weights` (`aero/strip.rs`, `aero/mod.rs`). Test: `the_air_force_changes_continuously_with_the_direction_of_the_flow` (`tests/robustness.rs`). Decision record: [The air at a strip](README.md#the-air-at-a-strip).

**The classic dart** in its glide: $V$ = 6.95 m/s, $\bar{q}$ = 29.6 Pa. The Reynolds number is 3.1·10⁴ on the tip strip (chord 65 mm) and 1.3·10⁵ on the root strip (chord 282 mm).

## 5. Attached flow: the vortex lattice

**What it computes and why.** At small angles the air follows both faces of the paper. This is **attached flow**, and the force it makes on a wing of finite span depends on the whole wing: air escapes around the side edges, and each part of the wing changes the flow at every other part. A **vortex lattice** computes this. It replaces the wing by a grid of line vortices and asks one thing of them: no air may pass through the paper. The model uses the lattice for the lifting sheets of each of the six flow directions ([D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure), [Attached flow: the vortex lattice](README.md#attached-flow-the-vortex-lattice)).

Three terms:

- A **vortex** is air that circles a line. Its strength is the **circulation** $\Gamma$: the speed of the air along a closed path around the line, summed over the path, in m²/s.
- A **horseshoe vortex** is one vortex line bent into a U. Its middle piece, the **bound piece**, lies on the wing across the flow. Its two **legs** run back along the flow to the trailing edge and on to infinity. A vortex line cannot end in the air, so the legs are needed.
- A **control point** is the point of a panel at which the rule "no air through the paper" is enforced.

![One horseshoe vortex on its panel, and the geometry of the Biot-Savart law](figures/horseshoe.svg)

*Figure 4: left, one horseshoe vortex of the lattice: the bound piece at a quarter of the panel, the control point at three quarters, the legs along the strip edges and then straight back. Right, the geometry of formula (10): a straight piece from $A$ to $B$ and the point $P$ at which it moves the air.*

**The geometry of one vortex** (`StripChain::vortex` in `lattice/strips.rs`). On every panel of a lifting strip:

- the bound piece joins the points at a quarter of the panel's length on the two edges of the strip;
- the control point lies on the centre line at three quarters of the panel's length;
- each leg runs along its strip edge on the paper to the trailing edge, then as a straight ray in the direction of the flow of this lattice ($-\hat{\mathbf{d}}$);
- the panel's normal is the mean normal of the paper under the panel ([Bent facets](#bent-facets-a-kink-in-a-strip)).

The quarter and three-quarter points are the standard choice of vortex lattices, because they give a flat plate in plane flow its exact lift. One vortex $\Gamma$ at the quarter chord induces the velocity $\Gamma / (2\pi \cdot c/2)$ at the three-quarter point; setting it equal to the onset flow through the plate, $V \sin\alpha$, gives $\Gamma = \pi c V \sin\alpha$ and the lift $\rho V \Gamma$ per span, which is $C_l = 2\pi \sin\alpha$, the result of thin-airfoil theory. The code cites Mason, *Applied Computational Aerodynamics*, [chapter 6](https://archive.aoe.vt.edu/mason/Mason_f/CAtxtChap6.pdf), for formulas (10) and (11) (his 6-48 and 6-42; the equation numbers were not checked again for this page).

**Where a strip edge ends** (`StripChain::ends_at` in `lattice/strips.rs`). The leading and trailing end of the paper on a strip edge come from the **edge walk**: four lines along the flow between the centre line and the edge (`EDGE_STEPS`), the last 1 % of half a strip width inside the edge (`EDGE_INSET`). The ends move from line to line with the outline. A move as steep as an edge swept by more than 82° is a step in the outline, such as the side of a body under a wing, and the strip keeps the end of its centre line there; up to 80° the end follows the outline; between, it follows part of the way, by the smooth step of (3a) over the sweep angle (`STEEPEST_EDGE`). Paper that stops on the way is a step as well, unless the gap is narrower than the reach of a joint: that is the seam between two members of the sheet, and the walk takes the paper at its near side (`SEAM_BISECTIONS`). Before [D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) both rules switched at one value, and the pitch moment jumped where the outline or a seam passed them.

At a free side edge the lattice ends a quarter of a strip width inside the edge (`TIP_INSET`, after Hough): the vortex strips have the width $\text{extent} / (\text{count} + 0.25 \cdot \text{free ends})$. The strips of the plate model keep the width extent over count.

**The velocity a vortex induces.** The **Biot-Savart law** gives the velocity that a piece of a vortex line causes at a point $P$. For a straight piece from $A$ to $B$ with $\mathbf{r}_0 = B - A$, $\mathbf{r}_1 = P - A$, $\mathbf{r}_2 = P - B$ (`segment` in `lattice/vortex.rs`):

$$\mathbf{v}_{AB}(P) = \frac{\Gamma}{4\pi}\; \frac{\mathbf{r}_1 \times \mathbf{r}_2}{|\mathbf{r}_1 \times \mathbf{r}_2|^2 + \epsilon^2 |\mathbf{r}_0|^2}\; \mathbf{r}_0 \cdot \left( \frac{\mathbf{r}_1}{|\mathbf{r}_1|} - \frac{\mathbf{r}_2}{|\mathbf{r}_2|} \right) \tag{10}$$

*In words: the air circles the piece; the velocity falls with the distance and is largest beside the middle of the piece. $\epsilon$ is a core radius that keeps the formula finite on the line itself.*

For a ray that starts at $A$ and runs to infinity along the unit vector $\hat{\mathbf{t}}$ (`ray`):

$$\mathbf{v}_{ray}(P) = \frac{\Gamma}{4\pi}\; \frac{\hat{\mathbf{t}} \times \mathbf{r}_1}{|\hat{\mathbf{t}} \times \mathbf{r}_1|^2 + \epsilon^2} \left( 1 + \frac{\hat{\mathbf{t}} \cdot \mathbf{r}_1}{|\mathbf{r}_1|} \right) \tag{11}$$

*In words: the same law for a line with one end at infinity.*

The core $\epsilon$ is zero between vortices of one sheet and 0.1 strip widths between vortices of different sheets (`CORE`), where a control point can lie close to a foreign vortex line.

**The linear system.** Let $\mathbf{v}_{ij}$ be the velocity that vortex $j$ with $\Gamma_j = 1$ induces at control point $i$ (the sum of (10) over its pieces on the paper and (11) for its two rays, `induced`). The onset flow at control point $i$ is $\mathbf{U} - \boldsymbol{\omega} \times \mathbf{r}_i$ by (6). No flow through the paper means:

$$\sum_j \left( \mathbf{v}_{ij} \cdot \hat{\mathbf{n}}_i \right) \Gamma_j = -\left( \mathbf{U} - \boldsymbol{\omega} \times \mathbf{r}_i \right) \cdot \hat{\mathbf{n}}_i = -\hat{\mathbf{n}}_i \cdot \mathbf{U} + \left( \mathbf{r}_i \times \hat{\mathbf{n}}_i \right) \cdot \boldsymbol{\omega} \tag{12}$$

*In words: the vortices together must cancel the part of the onset flow that would pass through the paper at every control point. One equation per control point, one unknown $\Gamma_j$ per vortex.*

The right-hand side is linear in the six numbers of the motion, $\boldsymbol{\xi} = (U_x, U_y, U_z, \omega_x, \omega_y, \omega_z)$. So `circulations` solves the system once for six unit motions, by Gaussian elimination with row pivoting, and every circulation is then $\Gamma_j = \sum_k H_{jk}\, \xi_k$.

**From circulations to forces.** A vortex line of circulation $\Gamma$ in a flow $\mathbf{u}$ feels the **Kutta-Joukowski force** $\rho\,\Gamma\,\mathbf{u} \times \mathbf{l}$ on a piece $\mathbf{l}$. A thin sheet with sharp edges can only carry pressure, which acts along its normal, so `attached_load` keeps the part along the paper's normal $\hat{\mathbf{n}}_p$:

$$\mathbf{F}_{piece} = \rho\; s\; \Gamma \left[ \mathbf{u} \cdot \left( \mathbf{l} \times \hat{\mathbf{n}}_p \right) \right] \hat{\mathbf{n}}_p, \qquad \mathbf{u} = \mathbf{U} - \boldsymbol{\omega} \times \mathbf{r}_{mid} \tag{13}$$

*In words: each piece of vortex on the paper pushes the paper along its normal, in proportion to its circulation and to the air that crosses it. $s$ is 1 for a bound piece and ½ for a piece of a leg (`LEG_SHARE`); $\mathbf{r}_{mid}$ is the middle of the piece.*

The force acts at $\mathbf{r}_{mid}$, which also gives its torque $\mathbf{r}_{mid} \times \mathbf{F}_{piece}$. The sum over the pieces of a strip is the strip's attached load. Because the bound pieces lie near the front of each panel, the force of a flat wing at a small angle acts near the quarter chord: the centre of pressure of attached flow comes out of the geometry and needs no parameter.

Two consequences of formula (13) matter later:

1. **No suction at the leading edge.** Thin-airfoil theory has a forward force at a rounded leading edge that cancels the drag of a wing in plane flow. A sharp edge of paper does not carry it. With the force along the normal, a wing at the angle $\alpha$ has the drag $N \sin\alpha$. This is the largest single cost in the glide ratio of the model ([D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)).
2. **Half the force on the legs.** A leg lies along the flow and feels force only in sideslip. With the full force a flat wing rolled out of a sideslip twice as hard as measured; in a real flow only the lee-side edge vortex stays over the wing (Linehan and Mohseni, [D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings)).

**Computed once, used per step.** $\Gamma$ is linear in $\boldsymbol{\xi}$ and $\mathbf{u}$ is linear in $\boldsymbol{\xi}$, so every force (13) is a quadratic form in $\boldsymbol{\xi}$. Six numbers have 21 different products $\xi_k \xi_l$. For each strip the model stores the force and the torque per unit density for each product: a table of 21 × 6 numbers (`AttachedLoad`). A step computes the 21 products once and takes

$$\mathbf{F}_{lat} = \rho \sum_{k \le l} \xi_k \xi_l\, \mathbf{f}_{kl}, \qquad \boldsymbol{\tau}_{lat} = \rho \sum_{k \le l} \xi_k \xi_l\, \mathbf{t}_{kl} \tag{14}$$

*In words: the attached load of a strip is a fixed quadratic function of the plane's velocity and turn rate. $\mathbf{f}_{kl}$ and $\mathbf{t}_{kl}$ are the stored table entries.*

No linear system is solved during the flight. The wake is fixed: the legs leave straight along one of six directions and do not follow the air.

**The vortex lift of the side edges.** On a narrow wing the air that escapes around the side edges rolls up into two vortices above the wing, and their suction adds lift that grows with the square of the angle. A lattice with a fixed flat wake does not have it. `strip_load` adds it per strip:

$$N_{v} = \tfrac12\,\rho\,K_v\,A\,u_n |u_n|, \qquad K_v = \pi \cdot \min\left( \frac{2}{\mathit{AR}},\, 1 \right) \tag{15}$$

*In words: a normal force coefficient $K_v \sin^2\alpha$, spread evenly over the sheet. $K_v$ is $\pi$ for sheets up to an aspect ratio of 2 and falls beyond.*

It acts at the centre of the strip. The form $K_v \sin^2\alpha$ is Polhamus' suction analogy; the size for side edges follows Lamar and the measurements of Torres and Mueller ([note 06, vortex lift](../research/06-aerodynamic-data.md#vortex-lift-on-delta-wings-and-low-aspect-ratio-wings); [Narrow surfaces](README.md#narrow-surfaces)).

**Assumptions and limits.** Linear potential flow with a flat, fixed wake; one constant $K_v$ for side edges and swept leading edges; no thickness; the lattice of one flow direction does not know the angle of attack. The lattice result is used only while the flow is attached ([section 7](#the-blend)).

**Code and tests.** `lattice/`: `Lattice::new` (`mod.rs`), `parted_at` (`strips.rs`), `segment`, `ray`, `induced`, `circulations`, `attached_load` (`vortex.rs`), `AttachedLoad::at` (`load.rs`). The unit tests in `mod.rs` compare lift slopes and moments of plain wings with published values; `tests/derivatives.rs` (`plain_wings`, `keels_and_fins`, and the six tests named after one derivative each) does the same for roll and yaw. [Section 13](#13-validation) has the numbers.

**The classic dart.** The wing sheet has $\mathit{AR}$ = 0.63, so $K_v = \pi$. In the glide at 5.0° the lattice gives a lift coefficient of 0.061 and the side-edge vortices 0.021 (`polar` in `polar.rs`).

## 6. Separated flow: the plate model

**What it computes and why.** At large angles the air leaves the paper at the edges and the upper face lies in a wake. This is **separated flow**. No simple theory gives its force, so the model uses a formula fitted to measurements of flat plates, per strip ([Separated flow: the plate model](README.md#separated-flow-the-plate-model)). It serves the strips of sheets that stand across the flow, stalled wings, tumbling and falling flat.

**The normal force.** With $u_n$ and $\alpha$ from (7) (`strip_load` in `aero/strip.rs`):

$$N_{sep} = \tfrac12\,\rho\,C_{90}\,A\,|\mathbf{u}|^2\; \frac{u_n}{0.56\,|\mathbf{u}| + 0.44\,|u_n|} \qquad\Longleftrightarrow\qquad C_{N,sep} = C_{90}\,\frac{\sin\alpha}{0.56 + 0.44 \sin\alpha} \tag{16}$$

*In words: the normal force of a stalled plate rises steeply at small angles and levels off toward its value across the flow, $C_{90}$. The constants 0.56 and 0.44 are Lindenburg's (`LINDENBURG`).*

The shape is Lindenburg's fit ([note 06](../research/06-aerodynamic-data.md#normal-force-between-stall-and-90-lindenburg-source-opened)). The value across the flow comes from the shape of the sheet (`plate_coefficient` in `surface.rs`):

$$C_{90} = \min\left( 1.11 + 0.02\,\frac{e_1^2 + e_2^2}{\text{area}},\; 2.0 \right) \tag{17}$$

*In words: a square plate across the flow has a drag coefficient of 1.15, a long narrow one more, up to the 2.0 of a plate without ends. $e_1$ and $e_2$ are the effective extents of the surface along its two axes; for a rectangle the fraction is $\mathit{AR} + 1/\mathit{AR}$ (ESDU 70015 through Ortiz et al., note 06).*

**Where it acts.** The measured centre of pressure of a stalled plate lies ahead of mid-chord and moves to mid-chord as the plate turns across the flow. The force (16) acts at the distance

$$x_{sep} = 0.2 \left( 1 - \frac{\alpha}{90^\circ} \right) c \tag{18}$$

*In words: ahead of mid-chord by up to a fifth of the chord, on the side the air comes from (`SEPARATED_CENTRE`); at 90° at mid-chord.*

**Two terms for a turning plate.** With $\omega_s = \boldsymbol{\omega} \cdot \hat{\mathbf{s}}$ the turn rate of the strip about its own span axis:

$$\mathbf{F}_{rot} = -\rho\,\Gamma_R\,w\,\left( \hat{\mathbf{s}} \times \mathbf{u} \right), \qquad \Gamma_R = \tfrac12\,C_R\,\eta\,c^2\,\omega_s \tag{19}$$

*In words: **rotational lift**. A plate that pitches while it moves carries a circulation $\Gamma_R$ in proportion to its turn rate; the force acts at mid-chord across the air stream and does no work. $C_R$ = 1.1 is fitted to falling plates (Pomerenk and Ristroph); $\eta$ is the share a finite span keeps, formula (22).*

$$\boldsymbol{\tau}_{turn} = -\frac{\rho\,C_{90}}{64}\,c^4\,w\;\omega_s |\omega_s|\;\hat{\mathbf{s}} \tag{20}$$

*In words: **turning drag**. A plate that spins about its mid-chord in still air pushes air with both halves; the plate drag of that motion brakes the spin.*

Formula (20) follows from the drag $\tfrac12\rho C_{90}(\omega_s x)^2$ per area at the distance $x$ from mid-chord: its moment is $2 w \int_0^{c/2} \tfrac12 \rho C_{90}\,\omega_s^2 x^3\,dx = \rho C_{90}\, w\, c^4 \omega_s^2 / 64$.

**Assumptions and limits.** The formulas hold for a steady state. A real stalled plate sheds vortices and its force swings; real stall has hysteresis. The strips do not influence each other here. The measurements behind (16) cover aspect ratios of 2.5 to 3.6 ([note 06](../research/06-aerodynamic-data.md#normal-force-between-stall-and-90-lindenburg-source-opened)).

**Code and tests.** `strip_load` in `aero/strip.rs`, `plate_coefficient` in `surface.rs`. Unit tests in `aero/mod.rs`, among them `a_plate_that_turns_across_the_flow_keeps_the_rotational_lift_of_its_span`. Whole-flight tests in `tests/validation.rs`: `a_flat_sheet_falling_face_down_reaches_the_terminal_speed`, `a_tumbling_plate_sinks_as_slowly_as_measured`.

**The classic dart.** $C_{90}$ = 1.229 for the wing halves and 1.327 for the keel. In the glide the separated share of the wing strips is $1 - f \approx 3 \cdot 10^{-6}$ by (21): the plate model plays no part there. It carries the plane above about 45° ([Figure 5](#the-blend)).

## 7. The blend, the centre of pressure, friction, bent facets

**What it computes and why.** Sections 5 and 6 give two loads for a strip of a lifting sheet: one for attached flow, one for separated flow. A real wing passes from one to the other as its angle grows: it **stalls**. This step decides how much of each load a strip carries, moves the point at which the attached force acts, and adds friction. The result is the total load of the strip (`strip_load` in `aero/strip.rs`).

### The blend

Each strip gets an **attached fraction** $f$ between 0 and 1. The total load of a strip is

$$\mathbf{F} = f \left( \mathbf{F}_{lat} + N_v \hat{\mathbf{n}} \right) + (1 - f) \left( N_{sep} \hat{\mathbf{n}} + \mathbf{F}_{rot} \right) + \mathbf{F}_{fric} \tag{21}$$

*In words: attached load times $f$, separated load times $1-f$, friction in full. The torque is blended the same way, with the turning drag (20) in the separated part. A strip of a sheet that carries no vortices has $f = 0$.*

$f$ is a smooth step in the **blend angle** $\alpha_b$ (`attached_fraction`):

$$f = \frac{1}{1 + \exp\left( \dfrac{2\left( \alpha_b - (\alpha_0 + \Delta) \right)}{\delta} \right)} \tag{22}$$

*In words: the flow is attached below the angle $\alpha_0 + \Delta$ and separated above it; the change takes a few multiples of $\delta$. $\alpha_0$ = 14° (`stall_angle`) and $\delta$ = 6° (`stall_width`) are those of a wide wing; $\Delta$ (`stalls_later`) is the extra angle of a narrow sheet, formula (24).*

The blend angle is the largest of three angles at which the lattice stops being valid:

$$\sin\alpha_b = \min\left( \max\left( \frac{u_e}{\sqrt{u_e^2 + |\mathbf{u}_t|^2}},\; \frac{|N_{lat}|}{\pi\,\rho\,|\mathbf{u}|^2 A} \right),\; 1 \right), \qquad u_e = |u_n| + \tfrac12\,c\,|\omega_s| \tag{23}$$

*In words: the first term is the angle at which the air meets the edge that turns against it; without rotation it is the strip's angle of attack (7). The second is the angle at which a plate in plane flow, $C_N = 2\pi\sin\alpha$, would carry the load $N_{lat}$ that the lattice puts on this strip; it grows where other surfaces close by load the strip. In a steady glide the first decides.*

![Normal force coefficient of the classic dart against the angle of attack, and the weights of the lattices](figures/normal_force.svg)

*Figure 5: the normal force coefficient of the classic dart at its glide speed against the angle of attack. Upper panel: the attached load alone ($f = 1$) rises to 1.55 near 41°, the separated load alone ($f = 0$) is the plate curve (16), and the blend follows the first up to about 35° and the second from about 50°. Beyond 45° the lattice for air from below takes over, in which the wing stands across the flow and has no attached load, so all three curves meet. Marked: the trim at 5.0° and the greatest lift at 36.5°. Lower panel: the weights (9) of the lattices for air from the nose and from below; they cross at 45°.*

### The stall angle depends on the aspect ratio

A narrow wing keeps its flow attached to a much larger angle than a wide one, because the vortices of its side edges feed fast air onto the upper face. The sheet's aspect ratio sets three numbers (`FiniteSpan::new` in `lattice/span.rs`; [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), [Narrow surfaces](README.md#narrow-surfaces)):

| $\mathit{AR}$ | ≤ 0.5 | 0.75 | 1.0 | 1.25 | 1.5 | 1.75 | 2.0 | > 2 |
|---|---|---|---|---|---|---|---|---|
| attached up to (`ATTACHED_UP_TO`) | 35° | 33° | 28° | 20° | 15° | 14° | 13° | $5^\circ + 8^\circ \cdot 2/\mathit{AR}$ |

$$\Delta = \alpha_{att}(\mathit{AR}) - 5^\circ, \qquad \eta = \frac{\mathit{AR}}{2 + \sqrt{\mathit{AR}^2 + 4}}, \qquad K_v = \pi \cdot \min\left( \frac{2}{\mathit{AR}},\, 1 \right) \tag{24}$$

*In words: $\Delta$ is the table value (linear between its columns) less the 5° of a wing without ends. $\eta$ is Helmbold's lift slope divided by $2\pi$: the share of the two-dimensional circulation that a finite span keeps. $K_v$ is the vortex lift constant of (15).*

With (22) the middle of the blend lies at $\alpha_0 + \Delta = \alpha_{att} + 9^\circ$. At the table angle itself $f$ is 0.95. The table values are the angles up to which the fit of attached flow holds on flat plates, not measured stall angles (Torres and Mueller, as Ortiz et al. read them; Mizoguchi et al.; Ananda et al.; [note 06](../research/06-aerodynamic-data.md#lift-slope-stall-angle-induced-drag-torres-and-mueller-2004)).

The aspect ratio of a sheet is its effective extent across the flow squared over its effective area ([section 3](#3-from-panels-to-surfaces-sheets-lattices-and-strips)), so a wing with a bent corner or a kink over the keel counts as one wing.

![The middle of the blend against the aspect ratio, and the attached fraction against the blend angle](figures/blend.svg)

*Figure 6: left, the angle at which half of the flow is attached, against the aspect ratio, with the measured stall angles plus 9° as points. The wing of the classic dart ($\mathit{AR}$ 0.63) sits at 43°. Right, the attached fraction (22) for three aspect ratios: a narrow sheet stalls later and no more sharply.*

### The centre of pressure and how it moves

The **centre of pressure** is the point at which the summed air force acts, so that it has the right torque. It decides the balance: a plane glides steadily at the angle at which the centre of pressure lies at the centre of mass ([section 11](#steady-glide-and-trim)). In the model its place is the sum of four things:

| Part | Where its force acts | Source |
|---|---|---|
| Lattice load | near the quarter chord of each sheet, from the geometry of the vortices | (13) |
| Shift toward the stall | the lattice load moved back by $x_{cp}$, formula (25) | measured on wide plates (Li et al.) |
| Side-edge vortex lift | the centre of each strip, mid-chord | (15) |
| Separated load | 0.3 chords behind the edge that meets the air at small angles, mid-chord at 90° | (18) |

$$x_{cp} = \min\left( k_{cp}\,\alpha'^2,\; 0.5 \right) c, \qquad \alpha' = \alpha\,\frac{\alpha_0}{\alpha_0 + \Delta} \tag{25}$$

*In words: the lattice load of a strip moves back by a share of the chord that grows with the square of the angle. $k_{cp}$ = 3.5 per rad² (`pressure_centre_shift`). A narrow sheet reaches each stage of its approach to the stall later, in the ratio of the two stall angles, so its angle is scaled down first ([D23](README.md#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)).*

The torque of the attached part is then $\boldsymbol{\tau}_{lat} - (x_{cp}\,\hat{\mathbf{e}}) \times \mathbf{F}_{lat} + \mathbf{r} \times N_v\hat{\mathbf{n}}$. Which of these parts is geometry and which is a fitted number is discussed in [the README](README.md#which-part-of-the-centre-of-pressure-is-geometry-which-is-measurement).

![The centre of pressure against the angle of attack for two plates and for the classic dart](figures/centre_of_pressure.svg)

*Figure 7: left, the centre of pressure of rectangular plates of aspect ratio 1 and 3 in chords behind the leading edge, with the measured points of Wadlin et al. for aspect ratio 1. It starts near the quarter chord and moves back with the angle. Right, the classic dart: the centre of pressure in per cent of the length behind the nose. It crosses the centre of mass (52.4 %) at 5.0°: that is the trim. Below the trim it lies ahead, above it behind, which is what makes the trim stable.*

On the classic dart the centre of pressure lies at 30 % of the length at 2°, 52.4 % at 5°, 57.5 % at 10°, 61.3 % at 20° and 65.4 % from 60° on. The steep part below 5° comes from the bent-up trailing edge: it pushes the tail down with a force that hardly changes with the angle, so at small angles, where the wing's own force is small, the sum acts far forward.

### Friction

The air also drags along both faces. The model takes the friction of a laminar boundary layer on a flat plate (Blasius) and adds a constant (`strip_load`):

$$\mathbf{F}_{fric} = \tfrac12\,\rho\,|\mathbf{u}|\,C_f\,A\,\mathbf{u}_t, \qquad C_f = \frac{2 \cdot 1.328}{\sqrt{\mathit{Re}}} + C_{f0}, \qquad \mathit{Re} = \frac{|\mathbf{u}|\,c}{\nu} \tag{26}$$

*In words: a force along the air's path over the paper. The factor 2 counts both faces. $C_{f0}$ = 0.008 (`extra_friction`) stands for what a real sheet adds to the ideal value: edges of finite thickness, small separations.*

Measured thin plates have a least drag of 1.5 to 2 times the laminar value ([note 06](../research/06-aerodynamic-data.md#laminar-skin-friction-2--1328--re-verified-but-too-low-as-total-drag); [Friction](README.md#friction)). Friction is not blended: it acts in attached and in separated flow alike.

### Bent facets: a kink in a strip

A strip that crosses a joint has paper of two directions under it. The lattice handles this through the normals of its panels: a panel under the bent part gets the normal of the bent paper, so equation (12) asks for a different circulation there, and the load of the whole strip changes. This is how a bent-up trailing edge works as an elevator: it changes the lift of the wing ahead of it, not only its own.

The air follows a gentle kink and separates from a sharp one. So each panel's normal is turned from the strip's normal toward the paper's normal by a reduced angle (`followed` in `lattice/sheet.rs`):

$$\vartheta_{eff} = \vartheta\,\left( 1 + \left( \frac{\vartheta_{kink}}{16^\circ} \right)^4 \right)^{-1/4} \tag{27}$$

*In words: a panel on paper that is turned by $\vartheta$ deflects the air by $\vartheta_{eff}$. $\vartheta_{kink}$ is the sharpest turn under the strip. Small kinks count in full; beyond 16° (`KINK_FOLLOWED`) the deflection stops growing.*

![A strip across a bent trailing edge, and the angle the air follows against the angle of the kink](figures/kink.svg)

*Figure 8: left, a strip that crosses a trailing edge bent up along a line; the panels behind the line have a tilted normal. Right, formula (27): the deflection follows the kink up to about 10° and levels off at 16°. The points are flap effectiveness values from Torenbeek for comparison. The wedges of the classic dart, bent by 6°, count as 5.97°.*

The limit of 16° rests on data for airfoils with flaps, not for paper ([D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface), [D30](README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart)).

**Assumptions and limits of this section.** The blend is a formula for a steady state: no delay of the stall under fast pitching, no hysteresis. The shift (25) is fitted to wide plates and scaled to narrow ones by an argument, not by a measurement. The side-edge vortex lift acts at mid-chord of each strip; on a real slender wing it acts further back, which is the largest known error in the model's centre of pressure ([D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)).

**Code and tests.** `strip_load`, `attached_fraction` (`aero/strip.rs`); `FiniteSpan::new` (`lattice/span.rs`), `followed` (`lattice/sheet.rs`). Tests: the unit tests of `aero/mod.rs` and `lattice/mod.rs`; `tests/validation.rs` (`the_lift_of_a_wide_dart_reaches_five_sixths_of_the_water_tunnel`); `tests/trim.rs` (`a_bend_of_the_rear_edge_keeps_both_sides_alike_and_moves_the_trim`); `tests/handling.rs` (`a_plate_balances_only_with_weight_in_front`).

## 8. Rotation: damping, rotational lift, added mass, yaw and roll

**What it computes and why.** A plane that turns meets the air differently at each of its parts, and it has to move air when it speeds up. Three mechanisms cover this. None of them is a term for one axis: pitch, roll and yaw all come from the same formulas applied to every strip.

**Damping comes from the air at each strip.** By (6) a strip at $\mathbf{r}$ sees the air $\mathbf{U} - \boldsymbol{\omega} \times \mathbf{r}$. A wing that rolls to the right moves its right half down, which raises the angle of attack there and lowers it on the left half; the difference in lift opposes the roll. The same holds for the tail in a pitch and for the keel in a yaw. In attached flow the lattice carries this exactly: $\boldsymbol{\omega}$ stands on the right-hand side of (12) and in the force (13), and the control point at three quarters of each panel makes a pitching wing feel the turn rate as thin-airfoil theory says. In separated flow the plate formula (16) uses the local $\mathbf{u}$, and (19) and (20) add what a turning plate adds.

**Yaw and roll have no terms of their own.** The side force of the keel, the roll from dihedral, the roll of a flat wing in sideslip and the yaw of a fin all follow from the strips and vortices of the sheets concerned, mostly through the lattices for air from the nose and from the sides. Whether the results are right is a question of validation: [section 13](#13-validation) compares eight sideways derivatives with published values ([D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings), [Yaw and roll](README.md#yaw-and-roll)).

**Added mass.** A plate that accelerates across its own plane must accelerate air with it. The air acts like extra mass, the **added mass**, which is large for a body as light as paper: by formula (29) a sheet of A4 that accelerates face-on moves about 8.5 g of air, 1.7 times its own mass. `added_mass` in `added_mass.rs` builds a 6 × 6 matrix $\mathbf{M}_a$ per unit air density, so that the momentum and the angular momentum of the air are $\rho\,\mathbf{M}_a\,(\mathbf{v}_b, \boldsymbol{\omega})$.

Each surface is cut into 24 strips along each of its two axes. A strip of chord $c$ and width $w$ counts as a piece of a plate without ends in plane flow:

$$m_e = \frac{\pi}{4}\,c^2\,w, \qquad I_e = \frac{\pi}{128}\,c^4\,w \tag{28}$$

*In words: per unit air density, the air moved by a strip that accelerates along its normal, and by a strip that spins up about its span axis (the classic values for a flat plate; Andersen et al., Pomerenk and Ristroph, [note 06](../research/06-aerodynamic-data.md#added-mass)).*

Each of the two families of strips overestimates a plate of finite span: the air also escapes around the ends. With $m_1$ and $m_2$ the summed strip masses of the two families, the plate gets

$$m_p = \left( m_1^{-1.27} + m_2^{-1.27} \right)^{-1/1.27} \tag{29}$$

*In words: a mean of the two estimates that stays below the smaller one. It gives 0.58 of the strip value for a square and 0.76 for a plate twice as long as wide.*

Each family then enters the matrix scaled by its share of $m_p$, with the vector $(\hat{\mathbf{n}},\, \mathbf{r} \times \hat{\mathbf{n}})$ for the motion through the paper and $(\mathbf{0}, \hat{\mathbf{s}})$ for the spin:

$$\mathbf{M}_a = \sum_{\text{strips}} \mu \left[ m_e \begin{pmatrix} \hat{\mathbf{n}} \\ \mathbf{r} \times \hat{\mathbf{n}} \end{pmatrix} \begin{pmatrix} \hat{\mathbf{n}} \\ \mathbf{r} \times \hat{\mathbf{n}} \end{pmatrix}^T + I_e \begin{pmatrix} \mathbf{0} \\ \hat{\mathbf{s}} \end{pmatrix} \begin{pmatrix} \mathbf{0} \\ \hat{\mathbf{s}} \end{pmatrix}^T \right] \tag{30}$$

*In words: every strip adds mass for motion along its normal, seen from the centre of mass, and inertia for spin about its span axis. $\mu$ is the scale of the strip's family: $\mu_k = m_p\, m_k^{-1.27} / \left( (m_1^{-1.27} + m_2^{-1.27})\, m_k \right)$.*

The added mass enters the equations of motion twice: as inertia, on the left of formula (31), and through the force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)), below.

**The force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)).** The air that moves with the plane has the momentum

$$\mathbf{p} = \rho \left[ \mathbf{M}_a \begin{pmatrix} \mathbf{v}_b \\ \boldsymbol{\omega} \end{pmatrix} \right]_{1..3} \tag{30a}$$

*In words: the first three rows of the added mass times the motion, so the momentum along each body axis that the air carries. The rows hold $\mathbf{r} \times \hat{\mathbf{n}}$, so a plane that turns about its centre of mass carries air as its strips move, not as its centre of mass moves.*

Like the plane's own momentum $m\,\mathbf{v}_b$, $\mathbf{p}$ is written in the body axes, and they turn with $\boldsymbol{\omega}$. A momentum that stays the same in the world changes in turning axes by $-\boldsymbol{\omega} \times \mathbf{p}$. Kirchhoff's equations for a body in an ideal fluid therefore contain the force $-\boldsymbol{\omega} \times \mathbf{p}$ and, in the torque, Munk's moment $-\mathbf{v}_b \times \mathbf{p}$ and $-\boldsymbol{\omega} \times \mathbf{L}$, with $\mathbf{L}$ the last three rows. The model keeps the force and leaves out both torques, for the reasons and the run below:

$$\mathbf{F}_{\text{turn}} = -\boldsymbol{\omega} \times \mathbf{p} \tag{30b}$$

*In words: a plate that falls face-on and pitches at the same time carries air along its normal; the turn swings that momentum toward the chord, and the plate feels a push along its chord. For a plate that swings like a falling leaf the push turns each swing back before the plate can turn over.*

The sign and frame follow Li et al. (2022), equations (4.1) and (4.2): their plate in plane flow has the terms $+m_{22}\,\omega\,v_y^{CV}$ along the chord and $-m_{11}\,\omega\,v_x^{CV}$ across it. With $\boldsymbol{\omega} = \omega\,\hat{\mathbf{z}}$ and $\mathbf{p} = (m_{11} v_x, m_{22} v_y, 0)$, (30b) gives $(m_{22}\,\omega\,v_y, -m_{11}\,\omega\,v_x, 0)$, the same terms. Their velocity is that of the centre of volume, $\mathbf{v}^{CV} = \mathbf{v}_b + \boldsymbol{\omega} \times \mathbf{r}_{CV}$; (30a) holds the same through its rows $\mathbf{r} \times \hat{\mathbf{n}}$. Their equations (4.7) and (4.8) are the same equations written with the velocity of the centre of mass.

Munk's moment stays out because the lattice carries it in attached flow: the lift of a plate at a small angle acts at its quarter chord, which is the place where Munk's moment of the ideal fluid puts it. In separated flow the moment comes from the measured centre of pressure ([D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure)). Adding Munk's moment would count it twice. The reasons of [Added mass](README.md#added-mass) hold for Munk's moment and are kept there. No share of it is added. Where (30b) would put in more energy than the strip loads take out at the same moment, (30c) below cuts the force back instead (since 2026-12-12).

**The torque $-\boldsymbol{\omega} \times \mathbf{L}$ stays out, by an experiment.** Kirchhoff's torque row is $\boldsymbol{\tau} - \boldsymbol{\omega} \times (\mathbf{I}\boldsymbol{\omega} + \mathbf{L}) - \mathbf{v}_b \times \mathbf{p}$, with $\mathbf{L} = \rho\,[\mathbf{M}_a (\mathbf{v}_b, \boldsymbol{\omega})]_{4..6}$ the angular momentum of the air that moves with the plane. The reasons above speak against Munk's moment only. $-\boldsymbol{\omega} \times \mathbf{L}$ does no work, since $(\boldsymbol{\omega} \times \mathbf{L}) \cdot \boldsymbol{\omega} = 0$. It is zero in plane flow, where $\boldsymbol{\omega}$ and $\mathbf{L}$ both stand normal to the plane, which is why Li et al. have no such term. It acts when the plane turns about two axes at once: a wing that rolls and pitches gets a yaw torque. No measurement we know speaks against it. Review R20 (2026-12-11) asked for it to be decided by a run. The rule was set before the run: the term goes in if no class changes, no validation target is lost and the energy does not rise; it stays out if something measured gets worse. Nothing was tuned. The program was flown with the term and without it:

| Case | Without $-\boldsymbol{\omega} \times \mathbf{L}$ (the program) | With it |
|---|---|---|
| The eight presets thrown clean at 6, 8 and 10 m/s, stiff: distance, time, class | | The same in every digit printed: a mirror-symmetric plane that only pitches has $\boldsymbol{\omega} \times \mathbf{L} = 0$ |
| The 120 drops of an A4 sheet, the plates without ends, Li's plates, the tumbling plate (0.74 `V`, 36.8°) | | The same |
| The energy tests: the energy above its value at release, every test plane, the folded sheet, the flaps, the proptest cases | Never above | Never above |
| `Handling::bank_after_error`, released 3° off: `heavy_nosed`, `the_basic`, `the_champ`, `the_stable` | 30.0°, 25.7°, 16.1°, 30.1° | 24.2°, 20.8°, 13.8°, 30.1° |
| The 24 preset throws released 3° off (`tests/corpus_flights.rs`): bank beyond 30° | 11 | 11 |
| The same: landing more than 15 % of the distance beside the line | 11 | 13: `nakamura_lock` at 15 m/s and `the_champ` at 10 m/s join |
| The same, single throws: bank of `front_four` and `the_basic` at 15 m/s | 36°, 53° | 50°, 58°: past their listed bounds of 40° and 55° |
| The same: `heavy_nosed` at 15 m/s, bank and landing beside the line | 70°, 13.6 m | 42°, 7.4 m |
| Flights of the corpus in which the guard on the power of the air loads acts | 2 | 0 |

No class of a clean throw changes and the energy does not rise. But a measured target gets worse: two more throws break the rule of [known limit 8](README.md#d13-validation-before-tuning) on where a plane released 3° off lands, and two listed throws bank past their bounds, while `heavy_nosed` and `the_champ` improve. So by the rule the term stays out. The model's equations are Kirchhoff's with two named omissions: Munk's moment (measured plates break with it) and $-\boldsymbol{\omega} \times \mathbf{L}$ (this run). The run is not repeatable from the tests: it used a temporary switch in the code, removed after the run, and its logs are not kept in the repository.

`PlaneAirLoad::of_strips` in `aero/plane.rs` adds (30b) for every flight: the stiff flight, the watched flight and the bending flight. The bending flight takes $\mathbf{M}_a$ of the stiff plane, as it takes the stiff plane's inertia ([D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)). That is an approximation: a wing turned up by $\theta$ turns its normals by $\theta$, and the share $\sin^2\theta$ of its added mass along $y$ moves to $z$, 3 % at 10° (our arithmetic from (30), not measured in the model).

**What the force does to the energy.** Its power $P_{\text{turn}} = -(\boldsymbol{\omega} \times \mathbf{p}) \cdot \mathbf{v}_b = \boldsymbol{\omega} \cdot (\mathbf{v}_b \times \mathbf{p})$ is not zero. With Munk's moment the two together do no work, $-(\boldsymbol{\omega} \times \mathbf{p}) \cdot \mathbf{v}_b - (\mathbf{v}_b \times \mathbf{p}) \cdot \boldsymbol{\omega} = 0$; alone the force can raise the energy of plane and air, or lower it. Since 2026-12-12 the energy guard of [section 9](#the-energy-guard) judges the force as one more group of loads:

$$\mathbf{F}_{\text{turn}} = -\chi_{\text{turn}}\,\boldsymbol{\omega} \times \mathbf{p}, \qquad \chi_{\text{turn}} = \begin{cases} \min\left(1,\; \dfrac{0.98\,\max(-P_{\text{strips}}, 0)}{P_{\text{turn}}}\right) & P_{\text{turn}} > 0 \\ 1 & \text{else} \end{cases} \tag{30c}$$

*In words: while the force puts energy in, it keeps at most 98 % of the power that the strip loads take out at the same moment (`GUARD_MARGIN`, as in (33)). $P_{\text{strips}}$ is the power of the strip loads after the guard of (33). Where the strip loads take out enough, $\chi_{\text{turn}} = 1$ and (30b) acts in full; no moment is added.*

(30c) is a safety net, not physics, like (33): it keeps the sum of the air's powers from feeding the plane, so the energy of plane and air never rises above its value at release, which no flow of real air allows (the flow without vortices has the least kinetic energy; review R31). It was added on 2026-12-12 for a random throw of the corpus test (`fold_and_unfold_back`, which flies as a blank A4 sheet): nearly edge-on to its path at 4.9 m/s, spun at 33 rad/s about its long axis. Without (30c) the force, 7 times the sheet's weight, put in 1.61 W at release while the strip loads took out 1.48 W, and the energy rose to 9.4·10⁻³ of the kinetic energy at release above its value at release within 12 ms. The gain was the same to four digits at a half, a quarter and an eighth of the step (not the integrator) and on the blank sheet (not the crease); without spin the force took energy out.

What is wrong there, the energy cannot say. At release the strips' torque pays 57 % of the force's power, their drag 35 %, and 8 % stays open (review R31). The force may be too large, the losses too small, or a moment missing. Andersen, Pesavento and Wang (2005) measured the push of the added mass at the turning points of a tumbling plate at about half the ideal value, and the torque 10 to 100 times below the ideal one; that speaks for "the force is too large". The model makes no such correction; (30c) only cuts the force back where it would break the energy.

Where (30c) acts: wherever a plate turns edge-on to its path at 5° to 30° with $\omega c / V$ near 1 or above, also in natural tumbling (review R31). Without it the energy rose above its value at release by up to 4.8 % of the kinetic energy at release in 2000 random draws (review R31). Measured with (30c) as built:

- In the corpus of test flights in 10 of 270 flights: all six throws of `half_horizontal_kept_folded` (1.8 % to 13.4 % of their steps, $\chi_{\text{turn}} \geq 0.88$), `half_diagonal_opened_slightly` at 10 m/s released 3° off (2.2 % of its steps, $\chi_{\text{turn}}$ down to 0.071), and three throws of `line_beside_corners` (at most 0.5 % of their steps, $\chi_{\text{turn}} \geq 0.99$). Where $\chi_{\text{turn}}$ is small, the model is wrong in that flight and (30c) hides it. The counts and their test: [README, "The guard on the force of the turning air"](README.md#the-guard-on-the-force-of-the-turning-air).
- In Li's plates for 15 s in 0.13 % to 6.4 % of the steps (the most with one fold), $\chi_{\text{turn}} \geq 0.77$.
- Not at all in the 120 drops of an A4 sheet of `tests/turning_air.rs` or in the presets' throws (review R31).

What the energy does in the tests:

- In the 120 drops of an A4 sheet from 2 m (`tests/turning_air.rs`), the energy of plane and air never rises above its lowest value before; the test holds it to 0.1 mm of height. With twice the force it rises by 8 mm (review R20), so the test also catches a doubled force. The air experiments measured the energy of the centre of mass alone, without the air and the spin, and saw it rise by at most 0.043 m of height; that energy also changes when the plane hands energy to the air that moves with it.
- No step raises the energy by more than rounding (10⁻⁹ of the kinetic energy at release), and the energy never rises above its value at release by more: the 11 test planes with 5 wild throws each (`every_test_plane_flies_with_finite_numbers_and_without_gaining_energy` in `tests/robustness.rs`, which prints the largest rises), the random planes and the random throws of the folded planes of the corpus (proptest), the throw above (`a_sheet_that_tumbles_fast_gains_no_energy_from_the_force_of_the_turning_air`), the folded sheet that spins (it ends 2.3·10⁻³ of its kinetic energy below) and the flaps that open together (7.5·10⁻⁴ below). Without (30c) a single step of the 11 test planes raised the energy by up to 1.7·10⁻³ of the kinetic energy at release (the weighted plate thrown tail first).
- `without_wind_the_mechanical_energy_never_increases` in `tests/validation.rs` still subtracts the work of (30b) from each step; it was not tightened.

Before [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) the flight page gave a fourth reason to leave the force out: with the force but without Munk's moment, random planes in a pure spin had gained energy without bound in a test. That run is not recorded; the throw above is such a case, and (30c) is what holds it.

**Assumptions and limits.** The two table values 0.58 and 0.76 behind the exponent 1.27 are quoted from memory in the code and are **unverified** ([note 06](../research/06-aerodynamic-data.md#added-mass)). The sum runs surface by surface, so it steps when a bend cuts a wing in two: by 0.5 % (classic dart) to 12 % (The Stable) in the largest force entry (`added_mass.rs`, module comment; ignored test `added_mass_at_a_bend` in `tests/trim.rs`). Stacked sheets that are not one surface each get their own added mass.

**Code and tests.** `added_mass.rs`; `strip_load` in `aero/strip.rs`; `PlaneAirLoad::of_strips` in `aero/plane.rs`. Tests: `a_rectangle_damps_its_roll_as_polhamus_says` and `a_fin_behind_the_centre_of_mass_turns_the_nose_into_the_wind_and_damps_the_yaw` (`tests/derivatives.rs`), `a_tumbling_plate_is_carried_by_the_lift_from_turning` and `the_plates_fly_lis_four_modes_in_his_order` (`tests/validation.rs`), `a_folded_sheet_that_spins_about_its_normal_gains_no_energy` (`tests/robustness.rs`); for (30b) the three tests of `tests/turning_air.rs`: 120 drops of an A4 sheet, plates without ends, and `front_four` over a band of speeds.

**The classic dart.** The largest entries of $\rho\,\mathbf{M}_a$ at $\rho$ = 1.225 kg/m³:

| Motion | Added | Of the paper's own value |
|---|---|---|
| along $y$ (through the wing) | 0.58 g | 12 % of $m$ |
| along $z$ (through the keel) | 0.29 g | 6 % of $m$ |
| along $x$ | 0.0001 g | 0 % |
| roll about $x$ | 3.9·10⁻⁷ kg·m² | 20 % of $I_{xx}$ |
| pitch about $z$ | 3.5·10⁻⁶ kg·m² | 12 % of $I_{zz}$ |

## 9. Equations of motion, the throw, landing

**What it computes and why.** The plane is one rigid body. Its state has 13 numbers (`RigidState` in `lib.rs`): position $\mathbf{x}$ and velocity $\mathbf{v}$ of the centre of mass in world axes, the orientation $\mathbf{q}$, and the angular velocity $\boldsymbol{\omega}$ in body axes. This step turns the loads of sections 5 to 8 into the change of the state and advances it in time ([D10](README.md#d10-one-rigid-body-with-forces-per-strip), [Equations of motion](README.md#equations-of-motion), [D12](README.md#d12-fixed-step-integration)).

### Forces and moments

`Equations::rate` in `sim/mod.rs` sums the loads of all strips of the active lattices, weighted by (9), into one force $\mathbf{F}$ and one torque $\boldsymbol{\tau}$ about the centre of mass, both in body axes. Gravity in body axes is $\mathbf{g}_b = \mathbf{q}^{-1} (0, -g, 0)\, \mathbf{q}$. Newton's and Euler's equations in the turning body frame, with the added mass on the left and the momentum $\mathbf{p}$ of the air (30a) on the right:

$$\left( \begin{pmatrix} m\,\mathbf{1} & \mathbf{0} \\ \mathbf{0} & \mathbf{I} \end{pmatrix} + \rho\,\mathbf{M}_a \right) \begin{pmatrix} \dot{\mathbf{v}}_b \\ \dot{\boldsymbol{\omega}} \end{pmatrix} = \begin{pmatrix} \mathbf{F} + m\,\mathbf{g}_b - \boldsymbol{\omega} \times \left( m\,\mathbf{v}_b + \chi_{\text{turn}}\,\mathbf{p} \right) \\ \boldsymbol{\tau} - \boldsymbol{\omega} \times \mathbf{I}\,\boldsymbol{\omega} \end{pmatrix} \tag{31}$$

*In words: mass times acceleration equals air force plus weight; inertia times angular acceleration equals air torque. The terms with $\boldsymbol{\omega} \times$ appear because the axes turn with the body; they turn the momentum of the air as well as the plane's own, which is the force (30b), scaled by $\chi_{\text{turn}}$ of (30c) where the energy guard cuts it back. The air adds $\rho\,\mathbf{M}_a$ to the mass and inertia. The model inverts the 6 × 6 matrix once per plane.*

The state itself changes by

$$\dot{\mathbf{x}} = \mathbf{v}, \qquad \dot{\mathbf{v}} = \mathbf{q} \left( \dot{\mathbf{v}}_b + \boldsymbol{\omega} \times \mathbf{v}_b \right) \mathbf{q}^{-1}, \qquad \dot{\mathbf{q}} = \tfrac12\,\mathbf{q} \otimes (0, \boldsymbol{\omega}) \tag{32}$$

*In words: the velocity moves the position; the acceleration is turned back into world axes; the angular velocity turns the orientation. $\otimes$ is the quaternion product and $(0, \boldsymbol{\omega})$ the quaternion with zero real part.*

### The energy guard

In still air the air can only take energy from the plane. Each part of the force model obeys this alone, but the blend of two models and of six lattices is not guaranteed to. `EnergyGuard::new` in `aero/guard.rs` enforces it. It splits the loads into two groups, all attached loads and all others, and computes the power each feeds into the body, $P = \mathbf{F} \cdot \mathbf{v}_b + \boldsymbol{\tau} \cdot \boldsymbol{\omega}$. A group that feeds power ($P > 0$) is scaled by

$$\chi = \min\left( 1,\; \frac{0.98\, \max\left( -P_{other},\, 0 \right)}{P} \right) \tag{33}$$

*In words: the group's loads are multiplied by $\chi$, so a group may hand the plane at most 98 % of the power that the other group takes away at the same moment (`GUARD_MARGIN` 0.02).*

The same rule judges the force of the turning air (30b) against all strip loads as (33) left them: (30c) in [section 8](#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll). `kept` in `aero/guard.rs` is the one rule of both.

The guard is a safety net, not physics. In the corpus of test flights (33) acts in 2 of 270 flights, both of `guides_and_folds_along_creases`, and never scales a group below 0.32; (30c) acts in 10 and keeps as little as 0.071 of the force (the counts and their test: [README, "How often the guard acts"](README.md#how-often-the-guard-acts)). In a glide it does nothing.

### Integrator and step

`rk4_step` advances the state with the classical fourth-order Runge-Kutta rule at a fixed step $\Delta t$ = 0.5 ms (`PHYSICS_DT`) and normalises $\mathbf{q}$ after every step. Each step evaluates the loads four times. A fixed step makes a flight reproducible to the last bit on one machine. Halving the step moves the classic dart after 1.5 s by 2.5·10⁻⁶ m ([D13](README.md#d13-validation-before-tuning)). A flight ends after 600 s at the latest (`MAX_FLIGHT_TIME`).

### The throw

`ThrowParams` (`throw.rs`) describes the release; `ThrowParams::release` turns it into the first state.

![The parameters of a throw in the world frame](figures/throw.svg)

*Figure 9: the throw. The velocity leaves the hand at the release height with the given speed, raised by the elevation above the horizon. The nose points above the velocity by the pitch offset, which is the angle of attack at release.*

| Field | Meaning | Default | Allowed |
|---|---|---|---|
| `speed` | $V$ at release | 5 m/s | up to 60 m/s |
| `heading` | direction of the velocity, positive to the right | 0° | |
| `elevation` | angle of the velocity above the horizon | 0° | |
| `pitch_offset` | nose above the velocity | 5° | |
| `bank` | right wing down | 0° | |
| `yaw_offset` | nose to the right of the velocity | 0° | |
| `spin` | angular velocity at release, body axes | 0 | up to 100 rad/s |
| `release_height` | height of the centre of mass above the floor | 1.8 m | |

With $R_x, R_y, R_z$ the rotations about the world axes:

$$\mathbf{q}_w = R_y(-\text{heading})\,R_z(\text{elevation}), \qquad \mathbf{v} = V\,\mathbf{q}_w \hat{\mathbf{x}}, \qquad \mathbf{q} = \mathbf{q}_w\,R_x(\text{bank})\,R_y(-\text{yaw offset})\,R_z(\text{pitch offset}) \tag{34}$$

*In words: first turn to the direction of the throw, then bank, yaw and pitch the plane relative to its velocity. The position is $(0, \text{release height}, 0)$.*

`check_input` refuses values outside their ranges and `check_start` a plane that touches the hall at release.

**The error of the hand** is not part of the flight crate. The throw screen of the app adds it before it calls the simulation (`released` in `crates/paper-app/src/throw_stage/settings.rs`; [D25](README.md#d25-what-a-small-error-of-the-release-does)):

- The player charges a throw between the gentlest toss and 25 m/s (`FASTEST`); the speed is $V = V_{min} \left( 25 / V_{min} \right)^{charge}$, with $V_{min}$ the plane's slowest speed held between 2 and 3 m/s.
- A direction error of at most 0.5° (gentlest toss) to 4.0° (hardest throw), linear in the charge, in a random direction. It is split into elevation and heading.
- A bank error of at most 1.0° to 6.0°, never smaller than a quarter of its bound, to a random side.
- Speed and pitch offset are exact. The app sets no yaw offset and no spin.
- The random numbers come from a generator seeded with the count of the throw, the aim and the charge, so the same throw repeats exactly.

The size of these errors is the project's choice; no measurement of the release errors of a hand was found ([note 08](../research/08-planes-and-throws.md#throwing-data)).

### Landing and wall contact

The hall is the one the picture draws (`HALL` in `paper-geom`, [D93](README.md#d93-one-hall-for-the-flight-and-the-picture)): the back wall at $X = -9$ m, the far wall at $X = 111$ m, side walls at $Z = \pm 15$ m up to the eaves at 4 m, above them a roof that is half an ellipse with the semi-axes 15 m across and 11 m up, an arch every 6 m (0.55 m deep, 0.24 m wide) and six purlins (0.3 m deep, 0.18 m wide). The thrower stands at $X = 0$. `first_contact` in `sim/hall.rs` checks after each step whether a corner of the plane has passed a surface:

1. If the centre of mass is farther from every surface than the plane's reach (the distance of its farthest corner), nothing can touch. Its distance to the side walls and the roof is at least $(1 - \sqrt{g})\,\min(w, r)$, where $g = (z/w)^2 + (\max(y - h, 0)/r)^2$ is the outline's level ($w$ half width, $h$ eaves, $r$ rise); beams count with their depth.
2. Otherwise every corner moves on a straight line from its place before the step to its place after it. For the floor and the end walls it touches at the fraction (depth before) / (depth before − depth after) of the step. For a side wall the line meets a plane; for the roof it meets the ellipse, a quadratic equation in the fraction, solved in closed form with the root formula that loses no digits. Arches (a slab across the hall outside the outline made smaller by the arch's depth) and purlins (a box along the hall) are clipped as intersections of half-spaces.
3. The earliest contact of all corners and surfaces ends the flight. The `Landing` holds the time, the point, the distance along $X$ and the `Obstacle`: `Floor`, `BackWall`, `FarWall`, `SideWall`, `Roof` or `RoofBeam`.

The straight line per step is the only approximation: a corner moves at most 3 cm in a step, and the true path leaves that chord by at most $a\,\Delta t^2 / 8$, under 0.05 mm.

There is no bounce and no slide: the first contact is the end.

**Assumptions and limits.** One rigid body: with the switch "Paper bends" off the paper does not flex during the flight; the fold check of [section 10](#10-the-stiffness-check-and-folding-up-in-the-air) only watches whether it would fold up. With the switch on the paper bends ([flexible-plane.md](flexible-plane.md)). The hall is empty and its air is still. Contact is tested at the corners of the panels, which is exact for flat surfaces; an edge of the plane can touch the curved roof between two corners a little before a corner does.

**Code and tests.** `sim/` (`Equations::rate` in `mod.rs`, `rk4_step` in `integrator.rs`, `first_contact` and `check_start` in `hall.rs`, `check_input` in `input.rs`), `throw.rs` (`ThrowParams::release`), `aero/guard.rs` (`EnergyGuard`). Tests in `tests/validation.rs`: `without_air_the_centre_of_mass_flies_an_exact_parabola`, `a_symmetric_plane_thrown_symmetrically_stays_in_the_vertical_plane`, `without_wind_the_mechanical_energy_never_increases`; in `tests/robustness.rs`: `every_test_plane_flies_with_finite_numbers_and_without_gaining_energy`, `the_dart_flies_much_faster_than_real_time`; in `tests/frame.rs`: `a_dart_whose_frame_is_written_as_turned_flies_like_the_preset`.

**The classic dart.** Three throws from 1.8 m with a pitch offset of 5°:

| Throw | Lands after | Time | Highest point | Report |
|---|---|---|---|---|
| 7 m/s, level | 8.12 m | 1.43 s | 1.80 m | glided; 6.0 m/s and 28° below the horizon at the end |
| 12 m/s, 10° up | 13.99 m | 2.67 s | 4.48 m | glided |
| 4 m/s, level | 3.73 m | 0.92 s | 1.80 m | tip: throw faster, above 6.0 m/s |

![Three flights of the classic dart: paths and speed over time](figures/trajectory.svg)

*Figure 10: the three throws of the table. Upper panel: the paths. The throw at 7 m/s is close to the glide speed and comes down on a nearly straight line. The fast throw climbs, slows down and comes back to the glide. The slow throw drops its nose and speeds up. Lower panel: the speed over time; each flight moves toward the glide speed of 6.9 m/s, and the two that start far from it swing past it.*

## 10. The stiffness check and folding up in the air

**What it computes and why.** Real paper bends, and a plane thrown too hard folds its wings up. The stiffness check, step 1 of [D17](README.md#d17-structural-stiffness-in-two-steps), asks for the loads of one moment: by what angle would each part of the plane turn if the paper could give way? It changes neither the shape nor the flight. It gives two things: the report `Structure::report`, which only tests read, and the `Structure` with its members, which the bending model of [flexible-plane.md](flexible-plane.md) is built from. No flight ends by this check. A flight folds up by the rule of [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending), described under "During the flight" below.

**Members.** The check looks at two kinds of **members** (`structure/parts.rs`):

- A **part** is the paper on the lighter side of a fold line between two plates, for example a wing that hangs on the fold between wing and keel. If both sides weigh the same, each is a part. A part is a beam that is held at the fold line by a **hinge**: the crease, which resists turning like a weak spring.
- A **half** is the whole plane on one side of a cut through the centre of mass: nose, tail, left and right. A half is a beam held at the cut, without a hinge. It catches a plane that bends in the middle of a plate where no fold line is.

![A wing as a beam that hangs on its fold line, and three layers loose and glued](figures/beam.svg)

*Figure 11: left, a part as a beam: the air load on the stations beyond a cut bends the paper there; the crease at the root turns as a hinge; both add up to the sag of the tip and the turn $\varphi$. Right, the two bounds for layers that lie on each other: three loose layers are 3 times as stiff as one, three glued layers 27 times.*

**The load on a member** (`structure/response.rs`). The flight hands over three numbers per surface: the force along its normal and its two first moments about the surface's centre. `PressureFit` turns them into a pressure that is linear across the surface, $p = F/A + \nabla p \cdot (\mathbf{y} - \bar{\mathbf{y}})$ with $\mathbf{y}$ the place in the surface and $\bar{\mathbf{y}}$ its centre, sampled at load points about 3 mm apart (`POINT_SPACING`). A point under $n$ layers gives each layer $1/n$ of its load.

The plane is free, so a load does not only bend it, it also accelerates it. `Relief` subtracts that (**inertial relief**): with $\mathbf{a} = \mathbf{F}/m$ and $\dot{\boldsymbol{\omega}} = \mathbf{I}^{-1} \boldsymbol{\tau}$ the accelerations that the total air load gives the rigid plane, every piece of paper of mass $m_i$ at $\mathbf{r}_i$ carries

$$\mathbf{f}_i = \mathbf{f}_{i,air} - m_i \left( \mathbf{a} + \dot{\boldsymbol{\omega}} \times \mathbf{r}_i \right) \tag{35}$$

*In words: what bends the paper is the air load on a piece less the force needed to accelerate that piece along with the plane. The loads $\mathbf{f}_i$ sum to zero force and zero torque. Gravity accelerates every piece alike and bends nothing.*

**The beam** (`Beam::response` in `structure/response.rs`, sections in `structure/section.rs`). Along a member's length the check takes 48 stations (`STATIONS`). At a station at the distance $x$ from the root it sums the moment $\mathbf{M}(x)$ of all loads (35) beyond the station about the centroid of the cross-section there. Euler-Bernoulli beam theory (plane sections stay plane, small deflections) gives the curvature and from it the turn and the sag of the tip:

$$\boldsymbol{\kappa}(x) = \mathbf{K}(x)^{-1}\,\mathbf{M}(x), \qquad \varphi_{beam} = \left| \int_0^{l} \boldsymbol{\kappa}\,dx \right|, \qquad \text{sag} = \int_0^{l} \left( \boldsymbol{\kappa} \times \hat{\mathbf{t}} \right) (l - x)\,dx \tag{36}$$

*In words: the bending moment divided by the bending stiffness $\mathbf{K}$ of the cross-section is the curvature; curvature summed along the beam is the angle by which the tip has turned; each bit of curvature moves the tip by its lever $l - x$. $\hat{\mathbf{t}}$ is the direction of the beam and $l$ its length.*

**The stiffness of a cross-section.** The cut through the member at a station is a set of thin **walls**, one per panel it crosses. A wall of length $l_w$, thickness $t$, direction $\hat{\mathbf{l}}$, normal $\hat{\mathbf{n}}_w$, at the place $\mathbf{y}$ from the centroid of its chain adds to the second moment of area

$$\mathbf{J}_w = t\,l_w\,\mathbf{y}\mathbf{y}^T + \frac{t\,l_w^3}{12}\,\hat{\mathbf{l}}\hat{\mathbf{l}}^T + \frac{l_w\,t^3}{12}\,\hat{\mathbf{n}}_w\hat{\mathbf{n}}_w^T, \qquad \mathbf{K} = \sum_{\text{chains}} [\hat{\mathbf{t}}]_\times \left( \sum_{\text{walls}} E\,\mathbf{J}_w \right) [\hat{\mathbf{t}}]_\times^T \tag{37}$$

*In words: the usual second moment of a thin-walled section: the distance of each wall from the centroid counts most, then its own length, then its thickness. $E$ is the bending modulus of the paper along the beam; $[\hat{\mathbf{t}}]_\times$ is the cross-product matrix that turns the second moment into a stiffness against bending.*

A **chain** is a set of walls joined across the cut by a fold. A folded section, such as the V of wing and keel, is one chain and is far stiffer than its flat layers, because its walls lie far from their common centroid. What layers that merely lie on each other do is not known, so the check computes two bounds:

| Bound | Layers on each other | Stiffness of $n$ flat layers of width $w$ |
|---|---|---|
| loose | slip freely; each bends about its own middle | $n\,B\,w$ |
| glued | bend as one thick wall | $n^3\,B\,w$ |

**The hinge.** A part also turns in its crease. With $M_{fold}$ the moment of the part's loads about the fold line and $L_c$ the length of crease summed over all layers that the fold line crosses:

$$\varphi_{hinge} = \frac{M_{fold}}{k_c\,L_c} \tag{38}$$

*In words: a crease is a spring; its stiffness grows with its length. $k_c$ = 0.015 N is the moment per radian and per metre of crease for one layer (`crease_stiffness`).*

**The paper values** (`StiffnessParams` in `structure/input.rs`, from [note 07](../research/07-paper-structure.md#material-data-for-copy-paper)):

| Quantity | Value | Source |
|---|---|---|
| Bending stiffness $B$ along the machine direction | 3.7·10⁻⁴ N·m | data sheets of 80 g/m² copy paper, [note 07](../research/07-paper-structure.md#bending-stiffness-from-data-sheets) |
| $B$ across the machine direction | 1.8·10⁻⁴ N·m | the same |
| Bending modulus $E = 12 B / t^3$ | 4.44 GPa and 2.16 GPa for $t$ = 0.1 mm | derived |
| Machine direction | along the long side of the sheet | usual for cut copy paper |
| At an angle $\vartheta_m$ to the machine direction | $1/\sqrt{E(\vartheta_m)} = \cos^2\vartheta_m/\sqrt{E_1} + \sin^2\vartheta_m/\sqrt{E_2}$ | Huber's rule for orthotropic plates, [note 07](../research/07-paper-structure.md#material-data-for-copy-paper) |
| Crease stiffness $k_c$ | 0.015 N | [note 07](../research/07-paper-structure.md#moment-angle-law) |
| Fold limit $\varphi_{max}$ of this check | 30° | the project's choice; the flights use 45° (`flex::FOLD_LIMIT`, [D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)) |

**The verdict for a member.** The turn $\varphi$ of a member is the turn of its beam plus that of its hinge, computed once with the loose and once with the glued stiffness:

| State | Rule |
|---|---|
| `Holds` | the larger of the two turns is at most $\varphi_{max}$ |
| `FoldsUp` | the smaller of the two turns exceeds $\varphi_{max}$ |
| `Undecided` | $\varphi_{max}$ lies between the two |

The turn of a member is linear in the loads, so `Structure::new` computes the answer of every member to each load number of each surface once per plane, and a check of `CheckedFlight` (`Structure::assess`) only multiplies. All air loads grow with $V^2$, and so does the turn. `report` therefore computes the loads at 10 m/s once and scales: a member with the turn $\varphi_{10}$ at 10 m/s reaches the limit at $V = 10\,\text{m/s} \cdot \sqrt{\varphi_{max}/\varphi_{10}}$. The report states this speed for the loose bound (`holds_below`) and for the glued bound (`folds_above`), and the matching load factors, the air force over the weight.

**During the flight** (`PaperFlight::new` in `sim/paper.rs`, [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending)). One function chooses the flight, for the app and for `paper-cli`:

| Plane | Paper | Flight | Folds up |
|---|---|---|---|
| `Plane::Bendable` (it has a `FlexModel`) | `PaperMode::Stiff` (switch "Paper bends" off, `paper-cli` by default) | `Simulation::stiff_watched`: the rigid body flies bit for bit as `Simulation::new`, and the shape coordinates follow the air load beside it without acting back | yes |
| `Plane::Bendable` | `PaperMode::Bending` (switch on, `paper-cli --bending`) | `Simulation::flexible`: the paper bends and the air sees it | yes |
| `Plane::Unbendable` (no `FlexModel`) | either | `Simulation::new` | never |

The fold check runs at every physics step (`Bending::fold_up` in `sim/mod.rs`). The shape coordinates turn each part of the `Structure`. A part whose turn exceeds `flex::FOLD_LIMIT` = 45° for `FOLD_TIME` = 0.04 s without a break ends the flight with `Ending::FoldedUp`, which records the time, the place, the part and the load factor; of several such parts it names the one that turned furthest. A shorter stretch adds a `Strain` event to the report: a peak load that passes faster than the paper can move does not fold the plane. `paper-cli --stiff` flies `Simulation::new` and never folds up.

The older rule of this section, `CheckedFlight` in `sim/checked.rs`, ends a stiff flight when a member of this check is in the state `FoldsUp` at every check, every 10 steps (`STIFFNESS_CHECK_STEPS`), for `FOLD_TIME`. Only tests fly it ([D21](README.md#d21-folded-up-in-the-air)).

**Assumptions and limits.** The check is linear and static: small deflections, no buckling, no flutter, no change of the air load by the deflection. The truth lies between the loose and the glued bound, and the two can be far apart for thick stacks. The crease stiffness is one number for all creases, fresh or worn. The fold limits (30° here, 45° in the flights) and the fold time are the project's choices. No published study of the structure of paper planes was found to compare with ([note 07](../research/07-paper-structure.md#paper-airplanes-specifically)).

**Code and tests.** `structure/mod.rs` (`Structure`, `report`), `structure/input.rs` (`StiffnessParams`), `structure/condition.rs` (`FlightCondition`), `structure/members.rs` (`MemberState`, `Verdict`), `structure/parts.rs`, `structure/section.rs`, `structure/response.rs`; `PaperFlight` in `sim/paper.rs`, `FOLD_TIME` and `FoldUp` in `sim/fold_up.rs`, `CheckedFlight` in `sim/checked.rs`. Tests in `tests/structure.rs`: `gravity_alone_bends_nothing`, `a_flat_sheet_keeps_its_shape_under_a_linear_pressure`, `cutting_panels_into_smaller_ones_changes_nothing`, `every_preset_holds_in_its_own_glide_with_a_margin`; in `tests/fold_up.rs`: `a_plane_that_holds_flies_exactly_as_a_stiff_one`, `a_load_that_passes_sooner_than_the_fold_time_strains_the_plane_and_does_not_end_the_flight`, `a_plane_that_folds_up_for_the_fold_time_ends_its_flight_there` (these three fly `CheckedFlight`); in `tests/flex_flight.rs`: `the_basic_thrown_at_fifteen_metres_per_second_folds_up`, `a_watched_stiff_flight_flies_as_the_stiff_flight_bit_for_bit`; in `sim/paper.rs`: `each_paper_flies_the_way_of_d68`.

**The classic dart.** In its glide the wing parts sag by 2.1 mm at the tip and turn by 2.4° with loose layers and by 1.5° with glued ones; 1.4° of either is the turn of the crease. The wings are the member that limits the plane: by this check they hold below 24.3 m/s (12 times the weight) and fold up above 31.3 m/s (20 times the weight). The flights fold by the rule of [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending), with its limit of 45°: thrown at 30 m/s with bending, the dart turns its wings by 29° and lands; since [D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending) and [D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load) no throw of it folds up (`tests/flex_flight.rs`). `the_basic` folds up when thrown at 15 m/s.

## 11. The flight report

**What it computes and why.** A trajectory is a list of states. The player needs to know what happened and what to change. The report has two sources ([D20](README.md#d20-a-flight-report-from-the-trajectory-and-the-model)):

- **Handling values** describe the plane, before any throw: where it balances, how fast it glides, which throw speeds it takes. `FlightModel::handling` in `handling/steady.rs` computes them once per plane from the force model.
- **The flight report** describes one flight: its class, its events, its numbers and one tip. `report.rs` reads them from the trajectory and from the handling values.

### Steady glide and trim

A **steady glide** is a flight on a straight line at constant speed, without rotation. Three conditions hold in it: the pitching moment is zero, and the air force balances the weight in two directions.

![The forces on the classic dart in its glide, and the pitching moment against the angle of attack](figures/trim.svg)

*Figure 12: left, the forces in the steady glide of the classic dart. Lift $L$ stands across the path, drag $D$ along it, and their sum is equal and opposite to the weight $W$. The path descends by $\gamma$ = 21.8°; the nose points 5.0° above the path. Right, the pitching moment about the centre of mass against the angle of attack. It falls through zero at 5.0°: a larger angle gives a nose-down moment and a smaller one a nose-up moment, so the plane returns to this angle.*

**Loads at a fixed attitude.** `Steady::load` holds the plane at the angle of attack $\alpha$ and sideslip $\beta$ in a steady stream of speed $V$, formula (8), and returns force and torque in body axes. Lift and drag are the parts of the force across and along the stream:

$$L = \mathbf{F} \cdot (\sin\alpha,\, \cos\alpha,\, 0), \qquad D = -\mathbf{F} \cdot (\cos\alpha,\, -\sin\alpha,\, 0) \tag{39}$$

*In words: drag is the part of the air force along the air's direction, lift the part across it, in the plane of symmetry.*

**Stall angle.** `stall` scans $\alpha$ from 0° to 45° in steps of 0.5° at 5 m/s and takes the first angle after which the lift falls. A plane whose lift never rises has no stall angle.

**Trim angle.** The **trim** is the angle of attack at which the plane balances. `trim_angle` looks for the angles between −15° and the stall angle at which the pitching moment $\tau_z$ falls through zero as $\alpha$ grows, and refines each by 40 bisections. Of several it takes the smallest one at or above 0°, or else the one closest below 0°.

**Glide.** Air forces scale with $V^2$ at a fixed attitude. Let $L_5$ and $D_5$ be lift and drag at the trim angle at the reference speed of 5 m/s. The glide speed is the speed at which the air force equals the weight, and the path descends at the angle at which the force points straight up (`glide`):

$$V_g = 5\,\text{m/s} \cdot \sqrt{\frac{W}{\sqrt{L_5^2 + D_5^2}}}, \qquad \tan\gamma = \frac{D}{L} \tag{40}$$

*In words: scale the speed until the air force carries the weight; the path is as steep as the drag is large against the lift.*

This follows from the force balance of Figure 12, $L = W\cos\gamma$ and $D = W\sin\gamma$. Friction (26) depends on the speed beyond $V^2$, so `trim` repeats the computation four times, each at the glide speed of the pass before. Three values follow:

$$G = \frac{L}{D} = \cot\gamma, \qquad \text{sink} = V_g \sin\gamma, \qquad V_1 = \frac{V_g}{\sqrt{\cos\gamma}} \tag{41}$$

*In words: the **glide ratio** $G$ is the distance covered per height lost; the sink is the speed of descent; the **level speed** $V_1$ is the speed at which the lift at the trim angle alone equals the weight.*

![Lift and drag of the classic dart against the angle of attack, and its polar](figures/polar.svg)

*Figure 13: left, the lift coefficient of the classic dart against the angle of attack. Middle, its drag coefficient, stacked by cause. At small angles nearly all drag is friction; the lattice and the edge vortices carry the drag of the lift up to the stall, and the separated flow carries it beyond. Right, the polar: lift against drag. A line from the origin to a point of the polar has the slope $L/D$. The trim point (5.0°, $L/D$ 2.5) lies below the best point (9.5°, $L/D$ 3.46): this dart balances at a smaller angle than the one at which it would glide best.*

![Glide ratio and sink of the classic dart against the glide speed](figures/glide.svg)

*Figure 14: each angle of attack belongs to one glide speed by (40). Left: the glide ratio against that speed, with the angle of attack marked along the curve. Right: the sink. The classic dart is trimmed for 6.9 m/s, where it sinks at 2.6 m/s. Balanced for a larger angle it would glide best at 4.4 m/s and sink least, 0.96 m/s, at 2.4 m/s.*

**The classic dart in its glide** (`paper-cli`, lines `balance` and `trim`; `dart_handling.json`):

| Quantity | Value |
|---|---|
| Stall angle | 36.5° |
| Trim angle | 5.02° |
| Glide speed $V_g$, level speed $V_1$ | 6.95 m/s, 7.21 m/s |
| Descent angle $\gamma$, glide ratio $G$ | 21.8°, 2.50 |
| Sink | 2.58 m/s |
| Weight, lift, drag | 48.9 mN, 45.4 mN, 18.2 mN |
| $\bar{q}$, $C_L$, $C_D$ | 29.6 Pa, 0.081, 0.032 |
| $C_D$ by cause | friction 0.017, upright surfaces 0.008, lattice 0.006, edge vortices 0.002 |

### Handling values

| Value (name in `handling/`) | Definition | Classic dart |
|---|---|---|
| Neutral point `neutral_point` | The point on the $x$ axis about which the pitching moment does not change with $\alpha$: its place on the body's $x$ axis is $\Delta\tau_z / \Delta F_y$ (negative: behind the centre of mass), with the differences taken over ±1°. `Balance` takes it at 0° and 5 m/s, `Trim` at the trim | 56.4 % of $\ell$ behind the nose |
| Static margin `static_margin` | $K_n = (x_{np} - x_{cm}) / \ell$ with both measured behind the nose: positive if the centre of mass lies ahead of the neutral point, which makes the trim stable | +0.040 |
| Stall speed `stall_speed` | $5\,\text{m/s} \cdot \sqrt{W / L_{max,5}}$: the slowest speed of level flight | 1.94 m/s |
| Lift in use `lift_in_use` | $(\text{stall speed} / V_1)^2$: the share of the greatest lift that the glide uses | 7.2 % |
| Yaw stiffness `yaw_stiffness` | $n_\beta = -\Delta\tau_y / (2\beta\,\bar{q})$ over ±$\beta$ at the trim, in m³: positive if a sideslip turns the nose into the wind | +1.78·10⁻⁴ m³ |
| Sideslip stiffness `sideslip_stiffness` | $s_\beta = n_\beta \cos\alpha - (I_{yy}/I_{xx})\,l_\beta \sin\alpha$, with the roll slope $l_\beta = \Delta\tau_x / (2\beta\,\bar{q})$ | +2.18·10⁻⁴ m³ |
| Offsets `roll_offset`, `yaw_offset`, `lift_offset` | $\tau_x / (\lvert\mathbf{F}\rvert\, b)$, $-\tau_y / (\lvert\mathbf{F}\rvert\,\ell)$ and $\Delta\tau_x / (\Delta F_y\, b)$ in the symmetric glide. The plane is `lopsided` if one exceeds 0.002 | 0, 0, 0 |
| `pull_up`, `drag_from_lift` | $p$ and $d$ of the phugoid with drag, formulas (44) and (45) | 0.605, 0.179 |
| Speeds it takes `throw_speeds` | slowest, fastest, and the speed above which it loops, [below](#the-phugoid-with-drag-and-the-speeds-a-plane-takes) | 6.05 to 8.72 m/s, loops above 31.9 m/s |
| `bank_after_error` | the largest bank after a release 3° off, [below](#what-a-small-error-of-the-release-does) | 5.3° |
| `yaw_stability` | `Restoring` if $s_\beta > 0$ and the bank after the error stays below 30°, else `Diverging` | `Restoring` |

**Why the sideslip stiffness has this form.** A sideslip dies down in two ways. The nose can turn into the wind, which the yaw stiffness $n_\beta$ measures. Or the plane can roll out of it: a plane that flies at an angle of attack $\alpha$ and rolls about its own $x$ axis swings its velocity sideways in its own axes, at the rate $\omega_x \sin\alpha$. A sideslip that rolls the plane the right way ($l_\beta < 0$, the **dihedral effect**) therefore removes itself. Roll is quick where the roll inertia is small, hence the factor $I_{yy}/I_{xx}$, which is 16 for the dart. The sign of $s_\beta$ says whether a small sideslip swings back or grows ([D25](README.md#d25-what-a-small-error-of-the-release-does); test `the_sign_of_the_sideslip_stiffness_says_whether_a_sideslip_grows`).

**The balance verdict** (`Balance::verdict`) says whether the plane is nose-heavy, tail-heavy or balanced. Every tip about the balance rests on it.

```mermaid
flowchart TD
    A{Lift rises with the angle somewhere below 45 degrees} -- no --> NH1[Nose heavy]
    A -- yes --> B{Pitching moment falls through zero below the stall angle}
    B -- no --> TH1[Tail heavy]
    B -- yes --> C{A glide exists at the trim angle}
    C -- no --> NH2[Nose heavy]
    C -- yes --> D{Descent angle below 30 degrees}
    D -- yes --> BAL[Balanced]
    D -- no --> E{tan of trim angle above half of tan of descent angle}
    E -- yes --> TH2[Tail heavy]
    E -- no --> NH3[Nose heavy]
```

*Diagram 3: the balance verdict. A plane that glides flatter than 30° is balanced. A steeper glide is the fault of too large an angle (tail-heavy: it mushes down) or of too small a one (nose-heavy: it dives).*

### The phugoid with drag and the speeds a plane takes

**The phugoid.** A plane released faster than its glide speed has more lift than weight. It climbs, loses speed, sinks, gains speed, and so on. This slow swing between height and speed is the **phugoid**. A throw is nothing else than a start far from the glide, so the phugoid decides which throw speeds end in a glide and which in a stall or a loop ([D24](README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)).

**Lanchester's result.** Take a point that keeps its angle of attack, so that its lift is $W (V/V_1)^2$, and has no drag. Across the path, $m V \dot\theta = L - W\cos\theta$; along it, $\dot V = -g \sin\theta$. For small swings about level flight, $V = V_1 + v'$ and $\theta$ small, these become $\dot\theta = 2 g v' / V_1^2$ and $\dot{v}' = -g\theta$, so $\ddot\theta = -2 (g/V_1)^2\,\theta$: a swing with the period

$$T = \pi \sqrt{2}\; \frac{V_1}{g} \tag{42}$$

*In words: the period of the phugoid depends on the speed alone: 3.3 s for the dart at 7.2 m/s. (Lanchester 1908; see [Phugoid](https://en.wikipedia.org/wiki/Phugoid).)*

**The model's version.** `Point::rate` in `handling/phugoid.rs` keeps the full angles and adds two things: drag, and the fact that a plane which pitches does not hold its angle of attack. In units of $V_1$ for speeds and $V_1/g$ for times, with $v = V/V_1$:

$$\lambda = p + (1 - p)\,\frac{\cos\theta}{v^2}, \qquad \frac{dv}{dt} = -\sin\theta - \frac{v^2}{G} \left( 1 - d + d\,\lambda^2 \right), \qquad \frac{d\theta}{dt} = \frac{\lambda v^2 - \cos\theta}{v} \tag{43}$$

*In words: $\lambda v^2$ is the lift over the weight. The speed changes by gravity along the path and by drag; the path turns by the lift that is left after the weight. $G$ is the glide ratio (41), $p$ and $d$ are explained next. The position follows from $dx/dt = v\cos\theta$, $dy/dt = v\sin\theta$.*

**The pull-up factor $p$.** While the path curves upward at the rate $\dot\theta$, the plane pitches at that rate. Its pitch damping then holds the nose back: the angle of attack settles where the moment from the angle cancels the moment from the rate, $M_\alpha \Delta\alpha + M_q \dot\theta = 0$. The lift changes by $(L_q - L_\alpha M_q / M_\alpha)\,\dot\theta$, where the subscripts mean the slope of lift or pitching moment per angle and per pitch rate. `response` measures the four slopes at the glide (over ±1° and over ± the pitch rate $0.2\,g/V_g$) and sets

$$T_p = -\frac{L_q - L_\alpha M_q / M_\alpha}{W}, \qquad p = \frac{1}{1 + \max\left( g\,T_p / V_g,\; 0 \right)} \tag{44}$$

*In words: $T_p$ is the lift lost per unit of pitch rate, as a share of the weight. Inserting it into $m V \dot\theta = L - W\cos\theta$ gives the first formula of (43): the plane turns its path with only the share $p$ of the excess lift. A plane without pitch stiffness ($M_\alpha \ge 0$) gets $p = 1$.*

**The share $d$ of the drag that comes from lift.** Part of the drag grows with the square of the lift and the rest does not. `response` takes the slope $k_D = \Delta D / \Delta (L^2)$ over ±1° at the glide and sets

$$d = \operatorname{clamp}\left( \frac{k_D\,L^2}{D},\; 0,\; 1 \right) \tag{45}$$

*In words: the share of the glide's drag that scales with $\lambda^2$ in (43). In a pull-up with twice the lift this share is four times as large.*

**The speeds a plane takes** (`speed_multiples`). The point is released level ($\theta = 0$) at the speed $v$ and flown with the midpoint rule in steps of 0.01 for 6.7 time units, about one and a half phugoid periods. A throw is **gentle** if the path never climbs or dives more steeply than 30° (`STEEP`). The path has gone **over the top** if $\theta$ reaches 120° (`OVER_THE_TOP`).

| Value | Rule |
|---|---|
| `slowest` | the lowest $v$ between 0.2 and 1 whose throw is gentle, by 24 bisections |
| `fastest` | the highest $v$ between 1 and 8 whose throw is gentle |
| `loops_above` | the lowest $v$ up to 8 whose path goes over the top |
| none | if the throw at $v = 1$ is not gentle, the plane takes no speed |

The three values times $V_1$ are the speeds in m/s. `Handling::reach` flies the same point from the release height to the floor and returns the distance; the tips use it to promise "further" only where the point really flies further.

![Paths of the phugoid with drag for five throw speeds, and the steepest climb and dive against the speed](figures/phugoid.svg)

*Figure 15: left, the paths of the point for five level throws of the classic dart. At 7.2 m/s, its level speed, the path bends smoothly into the glide. At 6.0 and 8.7 m/s the path swings by 30°: these are the slowest and fastest speeds the dart takes. At 20 m/s it rears up steeply; at 33 m/s it goes over the top. Right, the steepest climb and the steepest dive against the throw speed; the band between 6.0 and 8.7 m/s is where both stay within 30°.*

### What a small error of the release does

No hand releases a plane exactly straight. `bank_after_error` asks the full simulation what a small error grows into ([D25](README.md#d25-what-a-small-error-of-the-release-does)):

1. Release the plane in its glide: at the fastest speed it takes (or the glide speed, or 5 m/s, whichever exists first), with the elevation $-\gamma$ and the trim angle as pitch offset.
2. Add an error of 3° in bank and 3° in yaw offset (`RELEASE_ERROR`).
3. Fly for 1.5 s (`ERROR_TIME`) in open air and record the largest bank, $\lvert \arcsin(\hat{\mathbf{z}}_{body} \cdot \hat{\mathbf{Y}}) \rvert$. Counting stops at 30° (`ROLLED_OFF`).

![Bank over time after a release 3° off, for six presets](figures/release_error.svg)

*Figure 16: the bank after a release with 3° of bank and yaw offset. Left: three presets whose error dies down; the classic dart stays within 5.3°. Right: three presets whose error grows past 30° within the 1.5 s that the model looks at. The model calls the first group `Restoring` and the second `Diverging`.*

### Reading a flight

`report.rs` looks at the trajectory every 5 ms (`LOOK_EVERY`) and derives events from it. The definitions:

| Event | Rule |
|---|---|
| Stalled | $\lvert\alpha\rvert$ exceeds the plane's stall angle (14° if it has none) while it is faster than 0.5 m/s. The stall ends when $\lvert\alpha\rvert$ falls below the larger of the stall angle less 6° and half the stall angle |
| Turned over | The plane's "up" has gone three quarters of a turn about the pitch axis in one direction; every further full turn counts again |
| Loop or tumble | A turn-over is a tumble if the plane flew tail first ($\lvert\alpha\rvert > 90^\circ$) for more than a quarter of the way, else a loop |
| Rolled over | The bank has passed a quarter turn |
| Turned away | The course has turned by 45° from the line of the throw, or the plane ends more than 15 % of the flown distance and more than 1 m beside that line |
| Carried | $1 - 2\,(y_0 - y_1 + v_{y0} T) / (g T^2)$: the share of the weight that the air carried over the flight of length $T$; 0 for a free fall |
| Dived | The path at the end points more than 60° down, or more than 30° down while carried is below 0.5 |

The **flight class** is the first rule that applies, in this order (`class` and `trouble` in `report.rs`):

```mermaid
flowchart TD
    A{Folded up in the air} -- yes --> C1[Folded up]
    A -- no --> B{Ended at the roof or a beam}
    B -- yes --> C2[Hit the ceiling]
    B -- no --> C{Tumbled at least as often as looped and at least once}
    C -- yes --> C3[Tumble]
    C -- no --> D{Looped}
    D -- yes --> C4[Loop]
    D -- no --> E{First stall more than a tenth of a second before the first swerve}
    E -- yes --> S{How many stalls}
    E -- no --> F{Rolled over}
    F -- yes --> C5[Rolled over]
    F -- no --> G{Course turned away}
    G -- yes --> C6[Turned away]
    G -- no --> H{Any stall}
    H -- yes --> S
    H -- no --> I{Ended far beside the line}
    I -- yes --> C6
    I -- no --> J{Ended at a wall}
    J -- yes --> C7[Hit a wall]
    J -- no --> K{Dived}
    K -- yes --> C8[Dive]
    K -- no --> C9[Glide]
    S -- one and flying again at the end --> C10[Stall and recovery]
    S -- one and stalled at the end --> C11[Stall and drop]
    S -- more than one --> C12[Repeated stalls]
```

*Diagram 4: the flight class. A swerve is a roll-over or a turn of the course. A stall that comes first names the flight, because the swerve is then its consequence.*

The report also holds numbers (`FlightNumbers`): time aloft, distance along $X$, distance beside the line, path length, greatest height, speed, angle of attack and climb angle at release and at the end, and the glide ratio from the highest point.

### Tips

A flight gets at most one tip (`tip` in `report.rs`; [Tips](README.md#tips), [D26](README.md#d26-the-report-names-the-cause), [D36](README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)). Six building blocks:

| Block | Rule |
|---|---|
| too fast, too slow | the release speed lies above `fastest` or below `slowest` of the speeds the plane takes |
| mend | "put more weight into the nose" if the verdict is tail-heavy; "bend the trailing edge up" if nose-heavy; nothing if balanced or if the plane has no lift |
| faster and further | "throw faster, above `slowest`" if the throw was too slow and `reach` at `slowest` exceeds both the distance flown and `reach` at the thrown speed |
| slower and further | "throw slower, below `fastest`", by the same test at `fastest` |
| flatter | "throw closer to level" if the release pointed more than 30° up or down |
| general(tip) | the given tip, unless it moves the balance against the verdict, in which case the mend replaces it; a plane without lift gets no tip about its balance |

Two compound blocks answer the two ways a flight goes wrong:

```mermaid
flowchart TD
    subgraph NOSE[Nose up block for stalls loops tumbles]
        N1{Verdict tail heavy} -- yes --> T1[Put more weight into the nose]
        N1 -- no --> N2{Thrown too fast}
        N2 -- yes --> T2[Throw slower below the fastest speed]
        N2 -- no --> N3{Release steeper than 30 degrees}
        N3 -- yes --> T3[Throw closer to level]
        N3 -- no --> T4[No tip from this block]
    end
    subgraph SIDE[Sideways block for rolls and turns]
        S1{Plane is lopsided} -- yes --> U1[Even out the two sides]
        S1 -- no --> S2{Small error grows}
        S2 -- yes --> U2[Add upright area at the tail]
        S2 -- no --> S3{Thrown too fast}
        S3 -- yes --> U3[Throw slower below the fastest speed]
        S3 -- no --> U4[Throw straighter]
    end
```

*Diagram 5: the two compound blocks. Both look at the plane first and at the throw second.*

The tip per class is the first entry that yields one:

| Class | Tried in this order |
|---|---|
| Glide | mend; faster and further; slower and further; else no tip |
| Dive | mend; "more weight into the nose" if balanced but the plane takes no speed; faster and further; slower and further; flatter; else general("bend the trailing edge up") |
| Stall and recovery, stall and drop, repeated stalls | nose-up block; "throw faster" if too slow; else general("more weight into the nose") |
| Loop | nose-up block; else general("throw slower") |
| Tumble | nose-up block; else general("more weight into the nose") |
| Rolled over, turned away | sideways block |
| Hit the ceiling | flatter; "throw slower" if too fast; else "throw closer to level" |
| Hit a wall | sideways block if the flight left the line of the throw; for the wall behind the thrower the nose-up block, else general("throw slower"); otherwise no tip |
| Folded up | "throw slower", with the fastest speed if the throw was above it |

**Assumptions and limits.** The handling values describe a steady state and small departures from it; the phugoid point has no pitch dynamics of its own beyond $p$, no stall and no sideways motion. Its speed range misses the largest dip and climb of the full simulation by 0° to 2° up to twice the level speed ([D24](README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)). The bounds of the classes (30°, 45°, 60°, 15 %, 0.5) are the project's choices.

**Code and tests.** `handling/`, `report.rs`, `polar.rs`. `tests/handling.rs` checks the handling values against flights (`a_plane_released_in_its_glide_stays_in_it`, `the_stall_speed_is_the_slowest_speed_of_level_flight`, `the_path_of_a_preset_swings_by_30_degrees_at_the_ends_of_its_speed_range`, `a_preset_thrown_at_a_speed_it_takes_glides_and_gets_no_tip`). `tests/report_rules.rs` has one test per rule of the classes and tips, on synthetic trajectories; `tests/report_grid.rs` and `tests/report.rs` check them over grids of real throws (`no_tip_over_a_grid_of_throws_contradicts_the_balance_verdict`).

## 12. All tunable parameters

Every number that the model does not derive from the geometry, in one place. "Choice" means that the project set the value without a measurement. The first two groups are fields of structs that a caller can change (`Environment`, `AeroParams` in `lib.rs`; `StiffnessParams` in `structure/input.rs`). All others are constants of the crate. The README has the shorter table of the five fields of `AeroParams` under [Parameters](README.md#parameters) and [Tunable parameters](README.md#tunable-parameters).

**The air** (`Environment::default`, `lib.rs`)

| Symbol | Name in code | Value | Unit | Source |
|---|---|---|---|---|
| $\rho$ | `density` | 1.225 | kg/m³ | standard atmosphere at sea level, 15 °C |
| $\nu$ | `viscosity` | 1.4607·10⁻⁵ | m²/s | the same |
| $g$ | `gravity` | 9.80665 | m/s² | standard gravity |

**The force model** (`AeroParams::default`, `lib.rs`)

| Symbol | Name in code | Value | Unit | Source or tuning |
|---|---|---|---|---|
| $\alpha_0$ | `stall_angle` | 14 | ° | Li et al. (2022), plates in plane flow; not tuned |
| $\delta$ | `stall_width` | 6 | ° | Li et al.; not tuned |
| $C_{f0}$ | `extra_friction` | 0.008 | – | set so that a clean plate at Re 8·10⁴ has the measured least drag, [note 06](../research/06-aerodynamic-data.md#laminar-skin-friction-2--1328--re-verified-but-too-low-as-total-drag) |
| $k_{cp}$ | `pressure_centre_shift` | 3.5 | chords/rad² | fitted to the measured centre of pressure of Li et al. ([D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure), [D23](README.md#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)) |
| $C_R$ | `rotational_lift` | 1.1 | – | Pomerenk and Ristroph (2025); Andersen et al. have 1.0 to 1.4; theory gives $\pi$ ([note 06](../research/06-aerodynamic-data.md#rotational-lift)) |

**Surfaces and joints** (`surface.rs`)

| Name in code | Value | Unit | Meaning | Source |
|---|---|---|---|---|
| `STACK_GAP`, `STACK_GAP_LAYERS` | 1 mm, 1.5 | m, – | layers closer than this are one plate | choice |
| `PARALLEL_TOLERANCE` | 0.5 | ° | panels of one surface | choice |
| `AREA_STRIPS` | 256 | – | strips that measure an area | numerical |
| `SHORTEST_JOINT` | 2 | reaches | least length of a joint | choice |
| `JOINT_ALIGNMENT` | 0.98 | – | cosine between contact line and the cut of the planes | choice |
| `JOINT_GAP` | 1/24 | – | reach of a joint as a share of $\sqrt{\text{area}}$ | choice |
| `PLATE_COEFFICIENT_BASE`, `_SLOPE`, `_MAX` | 1.11, 0.02, 2.0 | – | $C_{90}$, formula (17) | ESDU 70015 through Ortiz et al., [note 06](../research/06-aerodynamic-data.md#drag-of-a-plate-across-the-flow-c_d90-corrected) |

**The lattice** (`lattice/`)

| Name in code | Value | Unit | Meaning | Source |
|---|---|---|---|---|
| `PARTING` | 20 to 40 | ° | band of the parting angle: largest turn inside one sheet, largest tilt of a lifting sheet, formula (3a) | choice: 30° in the middle as before; 20° wide spreads the change over ten slider steps ([D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way)) |
| `SAME_TURN` | 1e-9 | rad | turns and tilts closer than this are one | rounding of mirror halves |
| `LEAST_SHARE` | 1e-9 | – | a piece of the band with less weight is left out | choice: a turn exactly on an end of the band adds no lattice |
| `STRIPS_ACROSS`, `MIN_STRIPS` | 12, 2 | – | strips on the widest sheet, least number | convergence study: within 0.4 % for rectangles, 2 % for deltas ([D13](README.md#d13-validation-before-tuning)) |
| `PANELS_ALONG` | 4 | – | panels along a strip | the same |
| `TIP_INSET` | 0.25 | strip widths | the lattice ends inside a free edge | Hough |
| `LEG_SHARE` | 0.5 | – | share of the force on a leg | Linehan and Mohseni ([D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings)) |
| `CORE` | 0.1 | strip widths | vortex core between sheets | choice |
| `KINK_FOLLOWED` | 16 | ° | how far the air follows a kink, formula (27) | airfoil flap data ([D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface)) |
| `COVER` | 2 | mm | a strip this close under a larger surface is left out | choice |
| `STEEPEST_EDGE` | 80 to 82 | ° | sweep of an edge between two lines of the edge walk: up to 80° the strip end follows it, from 82° it is a step, a smooth step between | choice: 80° as before; the presets have none between 79.2° and 82.0° ([D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way)) |
| `EDGE_STEPS`, `EDGE_INSET` | 4, 0.01 | –, half strip widths | lines of the edge walk; the last lies this far inside the strip edge | choice; 0.01 keeps the last line off the seam between members of a sheet ([D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way); 0.001 before) |
| `SEAM_BISECTIONS` | 24 | – | halvings that find the side of a seam narrower than a joint's reach | choice |
| `ATTACHED_UP_TO` | 35° to 13°, table in [section 7](#the-stall-angle-depends-on-the-aspect-ratio) | ° | stall angle against aspect ratio | Torres and Mueller; Mizoguchi et al.; Ananda et al. ([D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)) |
| in `FiniteSpan::new` | $K_v = \pi \min(2/\mathit{AR}, 1)$ | – | side-edge vortex lift | Polhamus; Lamar; fitted to plates in [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) |

**The strip loads** (`aero/strip.rs`, `GUARD_MARGIN` in `aero/guard.rs`)

| Name in code | Value | Unit | Meaning | Source |
|---|---|---|---|---|
| `LINDENBURG` | 0.56, 0.44 | – | shape of the plate curve (16) | Lindenburg, [note 06](../research/06-aerodynamic-data.md#normal-force-between-stall-and-90-lindenburg-source-opened) |
| `SEPARATED_CENTRE` | 0.2 | chords | separated force ahead of mid-chord, formula (18) | measured centre of pressure of stalled plates ([README](README.md#which-part-of-the-centre-of-pressure-is-geometry-which-is-measurement)) |
| `MAX_CENTRE_SHIFT` | 0.5 | chords | cap of the shift (25) | choice |
| `BLASIUS` | 1.328 | – | laminar friction of one face | Blasius |
| `TURNING_DRAG` | 1/64 | – | formula (20) | derived |
| `GUARD_MARGIN` | 0.02 | – | energy guard (33), guard on the force of the turning air (30c) | choice |
| in `lattice_weights` | 0.5 | – | a lattice counts within 60° of its direction, formula (9) | choice |

**Added mass** (`added_mass.rs`)

| Name in code | Value | Meaning | Source |
|---|---|---|---|
| `STRIPS` | 24 | strips per surface and direction | numerical |
| `BLEND_EXPONENT` | 1.27 | formula (29) | fitted to 0.58 and 0.76 for plates of 1:1 and 2:1, values quoted from memory: **unverified** |

**Time stepping and the throw** (`lib.rs`, `throw.rs`, `sim/`)

| Name in code | Value | Unit | Meaning | Source |
|---|---|---|---|---|
| `PHYSICS_DT` | 0.0005 | s | step $\Delta t$ | halving it moves the dart by 2.5·10⁻⁶ m in 1.5 s ([D12](README.md#d12-fixed-step-integration)) |
| `MAX_FLIGHT_TIME` | 600 | s | longest flight | choice |
| `MAX_THROW_SPEED`, `MAX_THROW_SPIN` | 60, 100 | m/s, rad/s | input limits | choice; record throws are near 27 to 30 m/s ([note 08](../research/08-planes-and-throws.md#release-speeds)) |
| `ThrowParams::default` | 5 m/s, pitch offset 5°, height 1.8 m | | default throw | [note 08](../research/08-planes-and-throws.md#throw-parameter-ranges-and-defaults) |
| `HALL` (`paper-geom`) | back wall −9, far wall 111, half width 15, eaves 4, ridge 15, arch every 6 | m | the hall | the drawn hall ([D93](README.md#d93-one-hall-for-the-flight-and-the-picture)) |

**Stiffness** (`StiffnessParams::default` in `structure/input.rs`; `FOLD_TIME` in `sim/fold_up.rs`; `STIFFNESS_CHECK_STEPS` in `sim/checked.rs`; `POINT_SPACING` and `STATIONS` in `structure/response.rs`)

| Symbol | Name in code | Value | Unit | Source |
|---|---|---|---|---|
| $E_1$ | `modulus_machine` | 4.44·10⁹ | Pa | $12 B / t^3$ with $B$ = 3.7·10⁻⁴ N·m, [note 07](../research/07-paper-structure.md#bending-stiffness-from-data-sheets) |
| $E_2$ | `modulus_cross` | 2.16·10⁹ | Pa | the same with $B$ = 1.8·10⁻⁴ N·m |
| | `machine_direction` | long side | – | usual for cut sheets |
| $k_c$ | `crease_stiffness` | 0.015 | N | [note 07](../research/07-paper-structure.md#moment-angle-law) |
| $\varphi_{max}$ | `fold_limit` | 30 | ° | choice; at most 45 (`LARGEST_FOLD_LIMIT`) |
| | `FOLD_TIME` | 0.04 | s | choice ([D21](README.md#d21-folded-up-in-the-air)); used by every fold check |
| | `STIFFNESS_CHECK_STEPS` | 10 | steps | choice; `CheckedFlight` only |
| | `POINT_SPACING`, `STATIONS` | 3 mm, 48 | | numerical |

**Bending** (constants of `flex/`, [flexible-plane.md](flexible-plane.md)). This group lists every constant of the bending model; none is a field a caller can change. The crease stiffness and the paper of the mesh come from `StiffnessParams` and `Paper` above.

| Name in code | Value | Unit | File | What it sets |
|---|---|---|---|---|
| `MAX_SHAPE_COORDINATES` | 8 | | `flex/mod.rs` | the most bending patterns a flight carries ([D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) |
| `MODE_CAP` | 250 | Hz | `flex/mod.rs` | patterns above this frequency are left out ([D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) |
| `FOLD_LIMIT` | 45 | ° | `flex/mod.rs` | the turn of a part beyond which it folds up ([D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)) |
| `MESH_EDGE` | 0.012 | m | `flex/mesh.rs` | the edge of the triangles of the mesh ([D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)) |
| `CLEARANCE` | 0.45 | mesh edges | `flex/mesh.rs` | numerical: the least distance of an inner point from the outline |
| `STRETCH_MODULUS` | 4·10⁹ | Pa | `flex/energy.rs` | Young's modulus in the plane of the paper ([D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) |
| `POISSON_RATIO` | 0.3 | | `flex/energy.rs` | Poisson's ratio of the paper ([D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) |
| `HINGE_MESH_POISSON_RATIO` | 1/3 | | `flex/energy.rs` | the Poisson's ratio with which a mesh of hinge springs bends; not a property of the paper |
| `TIE_STIFFNESS` | 1000 | N/m | `flex/energy.rs` | one tie between layers ([D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) |
| `TIE_REACH` | 0.001 | m | `flex/energy.rs` | how far from a layer a point is tied to it ([D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) |
| `PAPER_DAMPING` | 0.03 | | `flex/run.rs` | the damping ratio `ζ` of the paper ([D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) |
| `BALANCED`, `BALANCE_ROUNDS`, `BALANCE_STEP` | 10⁻⁶ m, 200, 0.3 | | `flex/run.rs` | the search for the shape at release ([D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) |
| `CONVERGED`, `MOST_ROUNDS`, `DEPENDENT` | 10⁻⁶, 60, 10⁻⁸ | | `flex/modes.rs` | numerical, of the search for the modes |
| `PARALLEL`, `SEARCH_SLACK` | 0.8, 0.024 m | | `flex/air.rs` | numerical: which paper a strip of the lattice sits on |
| `MASS_MATCH` | 10⁻⁶ | | `flex/model.rs` | numerical: how well mesh and flight model must agree on the mass |
| `BENT_REACH` | 2.0 | | `sim/mod.rs` | bound: no corner of the bent plane lies further from the centre of mass than this many times the reach of the stiff plane |

**Handling values** (`handling/`)

| Name in code | Value | Unit | Meaning |
|---|---|---|---|
| `REFERENCE_SPEED` | 5 | m/s | speed of the scans |
| `SCAN_STEP`, `LARGEST_STALL_ANGLE`, `LOWEST_TRIM_ANGLE` | 0.5, 45, −15 | ° | scan for stall and trim |
| `SLOPE_ANGLE` | 1 | ° | half width of every slope |
| `TRIM_PASSES` | 4 | – | passes of the glide computation |
| `STEEP` | 30 | ° | a gentle throw stays below it; also the bound of the balance verdict |
| `OVER_THE_TOP` | 120 | ° | the path has looped |
| `SPEED_MULTIPLES` | 0.2 to 8 | $V_1$ | range searched for the speeds |
| `SWING_STEP`, `SWING_TIME`, `BISECTIONS` | 0.01, 6.7, 24 | $V_1/g$, $V_1/g$, – | integration of (43) |
| `RELEASE_ERROR`, `ERROR_TIME`, `ROLLED_OFF` | 3°, 1.5 s, 30° | | the release error test |
| `LOPSIDED` | 0.002 | – | bound of the three offsets |

All values of this group are choices; [D24](README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag) and [D25](README.md#d25-what-a-small-error-of-the-release-does) give the reasons.

**Report** (`report.rs`)

| Name in code | Value | Meaning |
|---|---|---|
| `LOOK_EVERY` | 5 ms | sampling of the trajectory |
| `STILL` | 0.5 m/s | below it no angle of attack is read |
| `TURNED_OVER`, `ROLLED_OVER` | ¾ turn, ¼ turn | loop or tumble; roll-over |
| `TURNED_AWAY` | 45° | turn of the course |
| `DRIFT`, `SHORTEST_DRIFT` | 0.15, 1 m | ended beside the line |
| `SAME_SWERVE` | 0.1 s | a stall this long before a swerve is the cause |
| `CARRIED`, `NOSE_DOWN` | 0.5, 60° | the dive rule |

All are choices ([D20](README.md#d20-a-flight-report-from-the-trajectory-and-the-model), [D36](README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)).

**The hand** (`crates/paper-app/src/throw_stage/settings.rs`)

| Name in code | Value | Meaning |
|---|---|---|
| `Strength` | 5, 9, 25 m/s | toss, firm throw, hard throw |
| `GENTLEST`, `SLOWEST_HAND` | 3, 2 m/s | bounds of the gentlest toss |
| `DIRECTION` | 0.5° to 4.0° | bound of the direction error, gentlest to hardest |
| `BANK` | 1.0° to 6.0° | bound of the bank error |
| `LEAST` | 0.25 | least share of the bank bound |

All are choices. The speeds lean on [note 08](../research/08-planes-and-throws.md#release-speeds).

## 13. Validation

**What is checked and how.** The model is held against three kinds of evidence: exact results of mechanics, published theory and wind-tunnel measurements of plain wings and plates, and what sources say about real paper planes. No parameter was tuned to pass a row ([D13](README.md#d13-validation-before-tuning)). The numbers below are those the README records for the model that this page describes; each row names the test that holds it. Tests marked *ignored* print a table and are run by hand; they are known limits, not passes.

### Mechanics and numerics

| Check | Expected | Model | Test |
|---|---|---|---|
| Throw without air | a parabola | within 2.8·10⁻¹³ m | `without_air_the_centre_of_mass_flies_an_exact_parabola` |
| Flat sheet falling face-down | terminal speed $\sqrt{2W/(\rho\,C_{90}\,S)}$ | 1.054255 m/s, equal to the formula | `a_flat_sheet_falling_face_down_reaches_the_terminal_speed` |
| Symmetric plane, symmetric throw | stays in the vertical plane | within 5.6·10⁻¹⁶ m | `a_symmetric_plane_thrown_symmetrically_stays_in_the_vertical_plane` |
| Energy in still air | never rises (with the energy of the added mass) | holds | `without_wind_the_mechanical_energy_never_increases`, `every_test_plane_flies_with_finite_numbers_and_without_gaining_energy`, `a_sheet_that_tumbles_fast_gains_no_energy_from_the_force_of_the_turning_air` |
| Half the time step | same flight | the dart moves by 2.5·10⁻⁶ m after 1.5 s | recorded in [D13](README.md#d13-validation-before-tuning) |
| A plane written in a turned frame | same flight | holds | `a_dart_whose_frame_is_written_as_turned_flies_like_the_preset` |
| Inertia of a flat sheet | $m(a^2 + b^2)/12$ | holds | `flat_sheet_has_the_textbook_inertia` |
| Strip under uniform pressure | beam formulas | holds | `a_strip_under_uniform_pressure_bends_as_the_beam_formulas_say` |

### Lift and stall of plain wings

| Quantity | Reference | Model | Result |
|---|---|---|---|
| Lift slope per radian, rectangles of $\mathit{AR}$ 0.5, 1, 2 | measured at 0°: 0.73, 1.59, 2.91; their fitted factor `K_p`: 0.831, 1.59, 2.59 (Torres and Mueller, [research 14](../research/14-dart-aerodynamics.md)); Helmbold's formula 0.773, 1.483, 2.603 | 0.771, 1.455, 2.466 | 5 % to 9 % below `K_p` |
| Lift slope, delta wings of $\mathit{AR}$ 0.5 to 3 | Polhamus' chart: 0.85, 1.35, 1.9, 2.25, 2.85 | 0.728, 1.288, 1.778, 2.195, 2.855 | 0 % to 14 % low |
| Lift coefficient of a rectangle of $\mathit{AR}$ 1 at 10°, 15°, 20°, 30° | measured 0.37, 0.60, 0.85, 1.10 (Mizoguchi et al.) | 0.34, 0.55, 0.78, 1.17 | within 8 % |
| Greatest lift and its angle, rectangle $\mathit{AR}$ 0.5 | measured 1.13 at 38°, 1.15 at 43° | 1.10 at 36.5° | right |
| the same, $\mathit{AR}$ 1 | 1.2 at 37°, 1.26 at 38° | 1.19 at 32° | lift right, angle 5° low |
| the same, $\mathit{AR}$ 2 | 0.79 at 19°, and 0.72 | 0.89 at 20° | 13 % high |
| the same, $\mathit{AR}$ 6 | 0.72 | 0.85 at 15° | 18 % high |
| the same, delta wing $\mathit{AR}$ 1 | 1.21 at 36° | 1.12 at 32.5° | 7 % low |
| the same, delta wing $\mathit{AR}$ 2 | 1.25 at 32° | 0.83 at 21° | a third low |
| Best $L/D$ of plain plates, $\mathit{AR}$ 0.5, 1, 1.5, 2 | measured 2.8 to 3.6, 4.2 to 4.4, 5.4, 6.2 | 3.9, 4.7, 5.4, 5.9 | at or above the measurement |

Sources of the measured values: [note 06](../research/06-aerodynamic-data.md#thin-flat-plates-and-low-aspect-ratio-wings-at-re-1e4-to-2e5); the rows are from [D13](README.md#d13-validation-before-tuning) and [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide). The lattice tests are unit tests in `lattice/mod.rs` and `plain_wings` in `tests/derivatives.rs`.

### Sideways derivatives

A **derivative** here is the change of a force or moment coefficient per radian of sideslip or per unit of turn rate. All references are published theory or measurement for plain wings ([D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings)).

| Derivative | Reference | Model | Result |
|---|---|---|---|
| Roll per sideslip per radian of dihedral, rectangles $\mathit{AR}$ 1 to 4 | −0.16, −0.31, −0.45, −0.58 (Weissinger's method, Bird 1950) | −0.161, −0.314, −0.444, −0.552 | within 5 % |
| Roll per sideslip of a flat wing per lift coefficient, $\mathit{AR}$ 1 and 2 | −0.375, −0.188 (Linehan and Mohseni: $-3/(8\,\mathit{AR})$; measured −0.37 at $\mathit{AR}$ 1) | −0.38, −0.19 at 2°; −0.35, −0.18 at 5° ([D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings), [D13](README.md#d13-validation-before-tuning); measured 2026-12-10, command in [D13](README.md#d13-validation-before-tuning)) | 2 % large at 2°, 6 % to 7 % low at 5° |
| the same with sweep, three wings | −0.310, −0.400, −0.306 | −0.288, −0.369, −0.309 | within 8 % |
| Roll damping, rectangles $\mathit{AR}$ 1 to 4 | −0.097, −0.185, −0.262, −0.325 (Polhamus 1949) | −0.103, −0.193, −0.269, −0.333 | within 6 % |
| Side force of a keel below a wing, three depths | −0.62, −1.21, −1.74 (Helmbold for twice the keel's aspect ratio) | −0.58, −1.14, −1.60 | 6 % to 8 % low |
| Yaw moment of a fin on a boom, two arms | +0.076, +0.119 | +0.074, +0.117 | right |
| Yaw damping of that fin | −0.107, −0.254 (Campbell and McKinney 1951) | −0.110, −0.268 | within 6 % |
| Lift of a pitching wing per pitch rate | 0.0471 | 0.0447 | 5 % low |

Tests: `tests/derivatives.rs` (`dihedral_rolls_a_rectangle_out_of_a_sideslip`, `a_flat_wing_at_lift_rolls_out_of_a_sideslip_and_sweep_adds_to_it`, `a_rectangle_damps_its_roll_as_polhamus_says`, `a_keel_below_a_wing_carries_the_side_force_of_a_plate_twice_as_deep`, `a_fin_behind_the_centre_of_mass_turns_the_nose_into_the_wind_and_damps_the_yaw`).

### Centre of pressure

| Quantity | Reference | Model |
|---|---|---|
| Rectangle of $\mathit{AR}$ 1 at 5°, 10°, 15°, 20°, 25°, in chords behind the leading edge | measured 0.20, 0.25, 0.29, 0.33 at 5° to 20° (Wadlin et al.); 0.21 to 0.32 (Lamar) | 0.23, 0.28, 0.32, 0.35, 0.39 |
| Neutral point of a rectangular wing | near the quarter chord, wherever the weight is | holds (`the_neutral_point_of_a_rectangular_wing_lies_near_its_quarter_chord_wherever_the_weight_is`) |

The model's centre of pressure lies 0.02 to 0.03 chords behind the measured one ([D23](README.md#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)). On a plane 300 mm long that is 6 to 9 mm, about a fifth of the classic dart's static margin of 12.5 mm.

### Free flight of plates

| Behaviour | Reference | Model | Result |
|---|---|---|---|
| Phugoid period of a plate balanced 0.17 chords ahead of mid-chord | $\pi\sqrt2\,V/g$ = 0.816 s at 1.80 m/s | 0.841 s | 3 % long (`the_phugoid_period_matches_lanchester`) |
| the same, balanced at 0.245 | 1.45 s | 2.23 s | 54 % long; known limit 1, ignored test |
| Plate balanced at mid-chord | tumbles (Li et al.) | tumbles | right (`a_plate_balanced_at_mid_chord_tumbles`) |
| Sink of that tumbling plate, in units of $\sqrt{2W/(\rho S)}$ | 0.35 to 0.70 (Andersen et al.) | 0.38 | inside the range (`a_tumbling_plate_sinks_as_slowly_as_measured`) |
| Its descent angle | 24.4° to 37.1° | 23.3° | 1° outside; known limit 7 |
| Borders between tumbling, unsteady flight and gliding | tumbling up to 0.08, bounding at 0.14 (Li et al.) | tumbling at 0, unsteady at 0.075 and 0.104, gliding from 0.129 | right order, borders closer to mid-chord; known limit 2 |
| Glide ratio of a plain glider | 3 to 8 | 3.62 at 1.71 m/s | inside (`a_plain_glider_has_a_glide_ratio_between_3_and_8`) |

### Whole planes

| Check | Reference | Model | Result |
|---|---|---|---|
| Lift coefficient of a wide dart at 5°, 15°, 20° | water tunnel at Re 91 000: 0.17, 0.67, 0.88 (Ng et al.; the 0.17 is their flight value matched to 5°, their tunnel curve gives 0.20) | 0.155, 0.57, 0.80 | 9 % to 15 % low (`the_lift_of_a_wide_dart_reaches_five_sixths_of_the_water_tunnel`) |
| Greatest lift of that dart | Ng et al.: 1.36 near 37°, wing area 0.023 m²; Schlüter, same lab: 1.55 (LES) to 1.66 (tunnel, uncorrected), area 0.020 m²; the two agree when scaled to the same area | 1.07 near 29° | a fifth low; known limit 5 |
| Classic dart thrown straight | lands on the line | within 0.4 mm (`the_dart_thrown_symmetrically_at_5_and_15_metres_per_second_lands_on_the_centre_line`) | right |
| Classic dart with 3° of yaw offset | the nose turns into the wind | 0.09° left after 1.5 s (`the_dart_released_with_a_yaw_offset_turns_into_the_wind`) | right in kind; no measurement |
| Classic dart at 9 m/s, 10° up | 12.5 m in 1.4 s for a ten-year-old's throw (Fold'N Fly) | 11.2 m in [D13](README.md#d13-validation-before-tuning); 10.6 m in 2.0 s from 1.3 m with the CLI | right order (`the_classic_dart_flies_as_far_and_as_straight_as_the_published_one`) |
| A plane released in its `Handling` glide | stays in it | speed within 1 %, angle within 0.2°, path within 0.6° over 3 s (`a_plane_released_in_its_glide_stays_in_it`) | the handling values and the simulation agree |
| The speeds a plane takes | the full simulation swings by 30° at both ends | within 0° to 2° (`the_path_of_a_preset_swings_by_30_degrees_at_the_ends_of_its_speed_range`) | right |
| Speed of the computation | faster than real time | 37 times on one core, measured 2026-12-10 on a busy machine; the numbers and the command are in [D12](README.md#d12-fixed-step-integration) (`the_dart_flies_much_faster_than_real_time`) | depends on the machine |

### Where the model is weak

The README keeps ten known limits with their numbers ([D13](README.md#d13-validation-before-tuning)). In the order of what they cost a flight of a paper plane:

1. **Presets that roll off** when released 3° off: three of eight at speeds they take (limit 8). [Section 14](#the-roll-off-of-three-presets) discusses it.
2. **Float times** of the sources are out of reach, and the lift of folded darts at large angles is low (limits 5 and 9). [Section 14](#flight-times).
3. **Record throws** cannot be repeated with a stiff plane (limit 10); whether the bending plane can has not been measured.
4. **Tumbling and the borders between flight modes** are right in kind only (limits 2 and 7): the model has no bounding, and a flat A4 sheet tumbles where a real one swings back and forth (14.12).
5. **The phugoid of a plane with little pitch stiffness** is too slow (limit 1).
6. **Fast spin with little forward speed** uses one blend of lattices (limit 6).

No row of this section is a free-flight measurement of a folded paper plane with a known shape, trim and throw. The project found none ([note 06](../research/06-aerodynamic-data.md#measurements-of-real-paper-planes), [note 08](../research/08-planes-and-throws.md#throwing-data)). The model is validated part by part against plates and wings, and as a whole only against descriptions.

## 14. What the model leaves out

This section takes every effect that the model leaves out or simplifies and asks four questions: what is it, do real paper planes show it, how large is it at the scale of a paper plane, and in which direction would it move the results. Then it holds the model's results against the measurements that the research notes contain and says which of the effects could explain each gap.

Every statement about size carries one of three marks:

- **[measured]**: a published measurement, or a number computed by the program itself for the stated case.
- **[estimated]**: a calculation on this page from measured or computed numbers and a stated formula.
- **[guess]**: a judgement without a number behind it, or an estimate whose inputs are themselves guesses.

### The scale

All estimates use these numbers. They come from the program (`paper-cli`, sections 2 to 11) unless marked.

| Quantity | Classic dart | Range over the eight presets |
|---|---|---|
| Mass | 5.0 g | 5.0 g (one A4 sheet of 80 g/m²) |
| Span $b$, length $\ell$, mean chord $S/b$ | 108 mm, 312 mm, 175 mm | chords of about 30 to 280 mm |
| Wing loading $W/S$ | 2.6 N/m² | |
| Glide speed | 6.9 m/s | 2.4 to 7.2 m/s |
| Trim angle of attack | 5.0° | 5° to 15° |
| Lift coefficient in the glide | 0.08 | 0.08 to about 0.6 |
| Reynolds number $V c / \nu$ | 3·10⁴ (tip) to 1.3·10⁵ (root) | 2·10⁴ to 1.3·10⁵ |
| Throw speeds | | 3 to 10 m/s by an ordinary thrower, 27 to 30 m/s for record throws ([note 08](../research/08-planes-and-throws.md#release-speeds)) |
| Flight time | 1.4 s | 1 to 3 s from a hand throw |

![Six effects the model leaves out, as small pictures](figures/left_out.svg)

*Figure 17: six of the effects of this section. Top row: wings that bend up under load; the vortices over the leading edges of a slender wing; a curved sheet (camber). Bottom row: the floor under a wing; a thick folded edge with a separation bubble behind it; layers that open.*

### 14.1 The wings flex under load

**What it is.** The lift bends each wing up about the fold at its root and bends the paper itself. The wings then stand at a larger dihedral angle. A thin trailing edge can also twist or flatten under its load.

**Real planes.** Yes. Notes for a paper-plane simulation at Princeton take 5 m/s as the launch speed above which the wings deform much, for soft paper ([note 08](../research/08-planes-and-throws.md#release-speeds), a model assumption). Flexible wings of 13 to 46 cm span change how small aircraft fly: Ifju et al. (2002) report that such a wing "reduces adverse effects of gusty wind conditions" and gives "desirable flight stability" ([abstract](https://ntrs.nasa.gov/citations/20020024082); the mechanism is not in the abstract, and the paper was not opened). No published study of the structure of paper planes was found ([note 07](../research/07-paper-structure.md#paper-airplanes-specifically)).

**In the model.** With the switch "Paper bends" off a bendable plane flies stiff, and the fold check of section 10 watches its bending only for the verdict "folded up". With the switch on `Simulation::flexible` flies a plane that bends ([flexible-plane.md](flexible-plane.md)). In a flexible flight each strip of section 3 moves up and down, rolls and yaws with the paper under it, and the vortices of section 5 move with their strip; the air sees the bent plane through these strips. A strip never pitches with the bending ([D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending)): a pitch inside a strip's chord, read as the pitch of a flat piece, drove the bending the wrong way. So a crease inside a strip, such as a trailing edge that the air presses flatter, and the lengthwise bend of a wing are not seen by the air **[measured: computed]**. The classic dart thrown at 20 m/s, nose 5° above the path, turns its wings by 20° and flies within 0.2 m of the rigid dart **[measured: computed by the program]**.

**Size.** The check gives the size itself. The classic dart's wings turn by 1.5° to 2.4° about their root fold in the glide and sag 2 mm at the tip **[measured: computed by the program]**. The turn grows with the load. A level throw at 12 m/s meets $(12/7.2)^2 = 2.8$ times the lift of level flight at the trim angle, so the wings turn by 4° to 7°; the limit of 30° is reached at 12 to 20 times the weight **[estimated]**. Wider planes are softer: `the_basic`, which the check of step 1 folds from 13.5 m/s ([D21](README.md#d21-folded-up-in-the-air)), turns by about $30^\circ \cdot (5/13.5)^2 = 4^\circ$ at 5 m/s **[estimated]**. The check has no measurement behind it, so these numbers have the uncertainty of the loose and glued bounds, a factor of 1.6 for the dart.

**Direction.**

| Result | Change | Size |
|---|---|---|
| Roll stability | better: the roll moment per sideslip grows in proportion to the dihedral, by −0.16 per radian at $\mathit{AR}$ 1 to −0.55 at $\mathit{AR}$ 4 ([section 13](#sideways-derivatives)) | 2.4° more dihedral add −0.007 at $\mathit{AR}$ 1, about 5 % of The Stable's −0.127 **[estimated]** |
| Glide ratio | the lift tilts inward by the dihedral: a loss of $1 - \cos^2$ of the angle | below 1 % at 5° **[estimated]** |
| Trim | unknown: a swept wing that bends up lowers the angle of its tips, which moves the lift forward; a trailing edge that flattens under load loses its effect as an elevator | unknown: it needs the deflected shape and its air load together. The [flexible plane](flexible-plane.md) does not see either: its strips do not pitch with the bending ([D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending)) |
| Hard throws | probably flatter: bends that flatten under 10 to 30 times the weight pull the plane up less | unknown **[guess]**; this is the README's guess for the record throws (known limit 10) |

### 14.2 The leading-edge vortex

**What it is.** On a slender wing with swept, sharp leading edges the air separates at the edge already at a few degrees and rolls up into a stable vortex over each half of the wing. The low pressure under the vortices adds lift that grows with the square of the angle, and the wing keeps lifting to 30° and more.

**Real planes.** Yes: a dart is such a wing. Ol and Gharib measured stable leading-edge vortices on 50° and 65° delta wings at Reynolds numbers of 6·10³ to 1.5·10⁴ down to 2.5° ([note 06](../research/06-aerodynamic-data.md#does-it-hold-at-re-1e4-to-1e5)). The dart of Ng et al. reached a lift coefficient of 1.36 near 37° in a water tunnel; Schlüter measured 1.55 to 1.66 on the same dart in the same lab, at a smaller reference area ([research 14](../research/14-dart-aerodynamics.md)).

**In the model.** Partly. Formula (15) adds vortex lift with $K_v = \pi$, close to Polhamus' 3.2 for sharp delta wings ([note 06](../research/06-aerodynamic-data.md#vortex-lift-on-delta-wings-and-low-aspect-ratio-wings)). Three things are missing: one constant serves side edges and swept edges; the force acts at mid-chord of every strip and not where the vortices lie; and the stall follows the table for rectangular plates.

**Size.** The wide dart of the corpus has 0.91, 0.85 and 0.91 of the measured lift at 5°, 15° and 20°, and a greatest lift of 1.07 against 1.36. A delta wing of $\mathit{AR}$ 2 reaches two thirds of the measured greatest lift **[measured, section 13]**.

**Direction.**

| Result | Change | Size |
|---|---|---|
| Glide speed | slower: 9 % to 15 % more lift at an angle lets the plane fly 4 % to 7 % slower at that angle | **[estimated]** from $V \propto 1/\sqrt{C_L}$ |
| Glide ratio | slightly better: the extra lift brings its own drag $N \sin\alpha$, but the friction is shared by more lift. For the classic dart, 10 % more lift at 5° raises $L/D$ from 2.5 to 2.7 | **[estimated]** from $C_D = 0.025 + C_L \tan\alpha$ |
| Slowest flight | 11 % slower with a greatest lift of 1.36 in place of 1.07, at $L/D \approx \cot 37^\circ = 1.3$ | **[estimated]**; it helps a flare, not a glide |
| Trim | nose-down: the vortex lift of a real slender wing acts behind mid-chord ([D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)) | unknown |
| Roll stability | at moderate angles the vortices make a slender wing roll out of a sideslip more strongly; near the stall they can drive a roll oscillation (wing rock, [note 06](../research/06-aerodynamic-data.md#dihedral-and-lateral-stability)) | unknown |

### 14.3 Curved paper as camber, and the bent trailing edge

**What it is.** **Camber** is the curvature of a wing's section. A sheet that is curved along the chord lifts at zero angle of attack. Paper is rarely flat: single layers curl with handling and humidity and bulge between folds under load. A trailing edge bent along a line is the limiting case and works as an elevator.

**Real planes.** Yes, and builders use it. The only wind-tunnel test of a paper plane in the notes is of a plane with a cambered wing: lift coefficient 0.55 at 0°, greatest $L/D$ 8.82, least sink 0.50 m/s (Nihon University, [note 06](../research/06-aerodynamic-data.md#measurements-of-real-paper-planes)) **[measured]**. Pelletier and Mueller found plates with 4 % camber better than flat ones at Reynolds numbers of 6·10⁴ to 2·10⁵, with flow attached to higher angles ([note 06](../research/06-aerodynamic-data.md#pelletier-and-mueller-2000-primary-source-opened-this-pass)) **[measured]**.

**In the model.** A `Panel` is flat by construction. Curvature exists only as kinks along the lines that the fold program bends, and the lattice follows a kink through the normals of its four panels per strip (formula (27)). A smooth curl of a facet cannot be put in.

**Size.** For a sheet curved like a parabola with the height $h_c$, thin-airfoil theory puts the zero-lift angle at $-2h_c/c$ radians and adds a nose-down moment coefficient of $\pi h_c / c$ about the quarter chord ([note 06](../research/06-aerodynamic-data.md#camber-and-a-bent-trailing-edge)). A camber of 1 % (1 mm on a chord of 100 mm) shifts the zero-lift angle by 1.15°. With the classic dart's lift slope near 1.15 per radian that is a change of 0.023 in the lift coefficient, more than a quarter of the 0.081 it glides with **[estimated]**. So a camber that the eye hardly sees is as strong as the 6° wedge that trims the preset. How much camber a folded plane has in the air is **unknown**: no measurement was found.

**Direction.**

| Result | Change | Size |
|---|---|---|
| Trim | positive camber (hollow side down) pushes the nose down and needs more bend at the trailing edge; edges that curl up do the opposite | first order, sign depends on the curl |
| Lift at a given angle | up with positive camber | 0.023 per 1 % for the dart **[estimated]** |
| Glide ratio and sink | better with positive camber: the front of the sheet meets the air at a smaller local angle, so less of the force leans back. This is the one effect in this section that can raise $L/D$ and the usable lift together | from a flat plate's 4 to 6 toward the 8.8 of the Nihon plane, for a wing built for it **[measured for that plane]**; unknown for a folded dart |
| Elevator | the model follows thin-airfoil theory for a kink (Figure 8). At these Reynolds numbers a real bend may do less; measured flap effectiveness was not found (note 06) | unknown |

### 14.4 Ground effect

**What it is.** Close to the floor the air under the wing cannot move down freely. The drag that comes with the lift falls and the lift rises a little.

**Real planes.** Every wing shows it within about half a span of the ground ([Ground effect](https://en.wikipedia.org/wiki/Ground_effect_(aerodynamics))).

**In the model.** Absent. The floor only ends the flight.

**Size.** Phillips and Hunsaker (2013, *J. Aircraft* 50(4), 1226–1233) fit lifting-line solutions of wings near the ground. Their fit for an elliptic wing (Eq. 10) leaves 0.51 of the drag due to lift at $h/b$ = 0.1, 0.77 at 0.25 and 0.91 at 0.5, with $h$ the height and $b$ the span: it removes 49 %, 23 % and 9 %. Hoerner and Borst's older formula gives 0.51, 0.81 and 0.92. The lift at the same angle rises by their Eq. 11 to 1.51, 1.23 and 1.09 times for an aspect ratio of 1.28, but that lies outside the range of their fit (aspect ratio 4 to 20), and lifting-line theory needs a span several times the chord, which a dart does not have. So for a dart these are orders of magnitude ([research 14, section 3](../research/14-dart-aerodynamics.md#3-phillips-and-hunsaker-ground-effect-from-lifting-line-theory)). The classic dart has $b$ = 108 mm: it loses a quarter of its drag due to lift in the last 27 mm of height, which it crosses in 0.01 s at its sink of 2.6 m/s. In its glide 0.18 of the drag grows with the lift (`Handling::drag_from_lift`, [D24](README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)), so its whole drag falls by about 4 % at a quarter span and 9 % at a tenth. It crosses the last half span, 54 mm of height, on about 0.14 m of floor; a glide 4 % to 9 % flatter there gains below 1 cm. A glider of 200 mm span with a glide ratio of 4, half of whose drag grows with the lift, crosses its last 0.1 m of height on 0.4 m of floor and loses on average about a quarter of that drag there, an eighth of its whole drag: at most about 5 cm, if its path flattened at once, which it does not, since the path turns at the pace of the phugoid. **Our estimate with the elliptic fit of Phillips and Hunsaker above; the rise of the lift is left out because their fit does not cover aspect ratios near 1. The model's drag due to lift is mostly the tilt of the plate force, $C_L \tan\alpha$, not the induced drag of lifting-line theory, so the ratios hold for it as orders of magnitude only ([research 14](../research/14-dart-aerodynamics.md#3-phillips-and-hunsaker-ground-effect-from-lifting-line-theory)).** The earlier "of the order of 10 cm" came from McCormick's factor with a misprint and is withdrawn.

**Direction.** A slightly longer and flatter end of the glide: below 1 % of distance and time for every preset **[estimated]**. Trim and roll stability change in the stabilising direction by amounts that small.

### 14.5 Low Reynolds numbers: bubbles, blunt folded edges, friction

**What it is.** At Reynolds numbers of 2·10⁴ to 1.3·10⁵ the layer of slowed air on the paper is laminar and separates easily. On a thin flat plate it separates at the leading edge at any angle and comes back onto the surface behind a **separation bubble** that grows with the angle. A folded edge is not sharp: it is round and 0.2 to 1 mm thick. Folds and layer edges are steps in the surface.

**Real planes.** Yes, all of it.

**In the model.** The behaviour of clean thin plates at these Reynolds numbers is inside the data that the model is fitted to: lift slope, stall angle and vortex lift come from plates measured at 5·10⁴ to 2·10⁵, and the measurements find them insensitive to the Reynolds number from 10⁴ to 10⁵ for rectangular plates ([note 06](../research/06-aerodynamic-data.md#does-it-hold-at-re-1e4-to-1e5)). Friction is formula (26). Not modelled: the shape of the folded edge, the steps, and any change of the stall with the Reynolds number.

**Size.**

- *Friction.* At Re 8.4·10⁴ the laminar value for both faces is 0.0092 and the model uses 0.0172. A fully turbulent layer would have $2 \cdot 0.074 / \mathit{Re}^{0.2}$ = 0.015 (the usual flat-plate formula; **unverified** here). Measured thin plates have 1.5 to 2 times the laminar value (note 06). So the model sits at the upper end of the plausible range. With purely laminar friction on the wing the classic dart's drag coefficient in the glide would fall from 0.032 to 0.024 and its glide ratio would rise from 2.5 to 3.3; with the keel's faces counted too, to 0.021 and 3.9 **[estimated]**. [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) counts 0.7 to 1.2 of glide ratio for this constant across the presets.
- *Suction at a round edge.* A round leading edge can carry part of the forward suction that formula (13) leaves out. With full suction the drag due to lift falls from $C_L \tan\alpha$ to about $C_L^2 / (\pi\,\mathit{AR})$. For the classic dart that is 0.0033 in place of 0.0071: 13 % more glide ratio. For a glider at a lift coefficient of 0.3 and $\mathit{AR}$ 1.3 it is 0.022 in place of 0.043: over 40 % more **[estimated; upper bounds]**. Measured thin plates do not show this gain: their best $L/D$ lies at or below the model's ([section 13](#lift-and-stall-of-plain-wings)) **[measured]**. Whether a folded edge of 1 % of the chord behaves differently from the 2 % elliptical edges of those plates is unknown.
- *Blunt edges and steps.* The Nihon plane has a least drag coefficient of 0.0685 at Re 1.2·10⁴, four times that of a clean plate ([note 06](../research/06-aerodynamic-data.md#measurements-of-real-paper-planes)) **[measured]**; note 06 attributes it to thick folded edges, the fuselage and the low Reynolds number. The model's dart has 0.025 at zero lift.

**Direction.** Unknown in sign. Round edges could cut the drag due to lift; steps, blunt edges and bubbles add drag. The one whole-plane measurement points to more drag than the model has, not less.

### 14.6 The fuselage or keel as a body

**What it is.** The keel of a folded plane is a stack of layers held together only by the folds at the nose. Behind the nose its halves spring apart. It is a body with thickness: it has frontal area and a blunt rear, and a side force that a flat plate does not have.

**Real planes.** Yes. The README notes that real darts fly with their keel halves slightly open and that no measurement of the side force on the keel of a paper plane was found ([Yaw and roll](README.md#yaw-and-roll)). Blackburn writes that the fuselage "acts like the vertical stabilizer" ([D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings)).

**In the model.** The keel is one flat surface. It carries side force from its lattice and friction on its two outer faces; on the classic dart the upright surfaces cost 0.008 of the drag coefficient of 0.032.

**Size.** A keel 58 mm deep that gapes by 10 mm at the tail has a blunt rear of about 3 cm², 1.5 % of the plan area **[guess for the gap]**. With a base drag of 0.2 to 1 times the dynamic pressure on that area **[guess; no source opened]** the drag coefficient rises by 0.003 to 0.015: the glide ratio of the dart falls by 9 % to 32 %. Drag that acts at the tail also turns the nose into the wind. A drag area $S\,\Delta C_D$ at the distance $x_t$ behind the centre of mass adds a yaw stiffness of $S\,\Delta C_D\,x_t$: with $\Delta C_D$ = 0.01 and $x_t$ = 0.16 m that is 3·10⁻⁵ m³ **[estimated from the guess]**, a fifth of the 1.5·10⁻⁴ m³ that The Stable lacks. Two keel walls standing 10° or 30° apart as thin plates were tried in the model and change little (README, Yaw and roll).

**Direction.** More drag: a lower glide ratio and shorter flights. More yaw stiffness: better roll and yaw behaviour, by an amount that is too small alone to turn the three diverging presets around.

### 14.7 Gaps and layers that open in flight

**What it is.** The layers of a folded plane are not glued. Air gets into pockets that face the flow, leaks through gaps between layers, and can make a loose flap flutter.

**Real planes.** Yes for any plane without tape. Note 07 estimates flutter of loose flaps at 9 to 15 m/s with low confidence ([note 07](../research/07-paper-structure.md#paper-airplanes-specifically)).

**In the model.** Layers within 1 mm are one plate with two outer faces. A strip within 2 mm under a larger surface is left out. No air flows between layers.

**Size.** Unknown: no measurement was found, and it depends on the folder's hands. For the order of magnitude: a pocket 2 mm high and 50 mm wide that faces the flow has 1 cm² of frontal area; with a drag coefficient near 1 it adds 0.005 to the dart's drag coefficient, 16 % **[guess]**.

**Direction.** More drag, so a lower glide ratio and shorter flights. If the two sides open differently, the plane turns (14.9).

### 14.8 Unsteady effects at release

**What it is.** The air needs time to follow a change. After a sudden start a wing has half of its steady lift and about 90 % after it has travelled 7 chords (Wagner's function in R. T. Jones' approximation, $1 - 0.165\,e^{-0.0455 s} - 0.335\,e^{-0.3 s}$ with $s$ in half chords; [source](https://arxiv.org/pdf/2104.15122)). A wing that pitches up fast stalls later than a steady one (dynamic stall). The release itself is a short push with a turning wrist.

**Real planes.** The first two are general results for wings; for the third no measurement was found ([note 08](../research/08-planes-and-throws.md#throwing-data)).

**In the model.** The forces follow the motion of the same instant (quasi-steady), plus the added mass. `ThrowParams` has a `spin`, and the app sets none.

**Size.** Seven mean chords of the classic dart are 1.2 m, or 0.18 s at 7 m/s. If the lift were 20 % low over that time, the plane would end 3 cm lower than computed ($\tfrac12 \cdot 0.2\,g \cdot t^2$) **[estimated; an upper bound, because the plane already moves through the air in the hand]**. For the phugoid the reduced frequency is 0.03, far inside the range where quasi-steady forces hold ([note 06](../research/06-aerodynamic-data.md#when-quasi-steady-holds)). In the pull-up after a throw at 12 m/s the path turns at about 1.5 rad/s, a reduced pitch rate of 0.01: also quasi-steady **[estimated]**. Tumbling is not quasi-steady; the plate formulas there are fitted to tumbling plates. What the hand does to the plane in the last tenth of a second is unknown.

**Direction.** A few centimetres of height at the start. No effect on the glide ratio or the trim. A real stall at the top of a steep throw may come later and end more softly than the model's; size unknown.

### 14.9 Spin and asymmetry from uneven folds

**What it is.** No hand folds two equal halves. One wing has a little more incidence, one rear edge a little more bend, the keel a curve. The plane then rolls or turns steadily.

**Real planes.** Always. Most trimming advice of the sources is about curing a turn ([note 08](../research/08-planes-and-throws.md#trimming-rules-as-cause-and-effect)).

**In the model.** The model computes an asymmetric plane correctly if the fold program describes one, and `Handling` flags it as `lopsided` (offsets above 0.002). But the presets are mirror images to rounding error (offsets near 10⁻¹⁶), and the hand error of the app tilts the release, not the plane.

**Size.** Take the classic dart with 1° more incidence on one wing half than on the other. Each half then carries $\pm\tfrac12 \bar{q} S\, C_{L\alpha} \cdot 0.5^\circ$ at about a sixth of the span from the centre: a roll moment coefficient of $1.15 \cdot 0.0087 / 6 = 1.7 \cdot 10^{-3}$. Against a roll damping near −0.07 to −0.10 ([section 13](#sideways-derivatives)) the plane settles at $\omega_x b/(2V) \approx 0.02$, a roll rate of 2 to 3 rad/s at 7 m/s: more than 100° per second if nothing else opposed it **[estimated]**. The roll offset of that plane is 0.02, ten times the bound of `lopsided`. So an error of 1° in the fold outweighs the 3° release error of section 11 within a few tenths of a second.

**Direction.** A turn or a spiral: less distance along the line, landing beside it, sometimes a roll-over. Glide ratio and trim hardly change.

### 14.10 Air that is not still

**What it is.** Drafts from ventilation and warm surfaces, the wake of the thrower's arm, and outdoors wind and gusts.

**Real planes.** Always. Comfort standards for rooms allow air speeds around 0.15 to 0.2 m/s ([CBE](https://escholarship.org/content/qt99q2f4cf/qt99q2f4cf.pdf), [Designing Buildings](https://www.designingbuildings.co.uk/wiki/Indoor_air_velocity)), so air of that speed is normal indoors.

**In the model.** None. The air is at rest (`Equations::flow`).

**Size.** A draft of 0.2 m/s across the path changes the angle of the air by $0.2/V$: 1.6° at 7 m/s and 3.8° at 3 m/s, as much as the 3° release error and a third of a slow glider's trim angle **[estimated]**. Rising or sinking air of 0.1 to 0.2 m/s is 4 % to 8 % of the dart's sink and 10 % to 20 % of a floater's 1 m/s: the flight time changes by that share **[estimated]**. Outdoors the wind is as fast as the plane.

**Direction.** Both ways, at random. It explains scatter between throws, not a steady difference. In the robot-launcher study that note 08 cites, the same design did not always fall into the same class of flight ([note 08](../research/08-planes-and-throws.md#glide-speeds-and-sink-rates)).

### 14.11 Smaller items

The README lists five more simplifications of the flow model itself ([What the model leaves out](README.md#what-the-model-leaves-out)): one vortex constant for all edges (covered in 14.2), a wake that does not move with the angle of attack, no knowledge of which side edge loses its vortex in sideslip, no flow history (stall delay and hysteresis), and no free wake. For none of them does a number exist for a paper plane; the README judges that a free wake would not change the yaw behaviour of a keel of constant depth ([note 11](../research/11-flow-solvers.md#the-keel-question-a-thin-plate-of-ar-01-in-sideslip)).

### 14.12 Fluttering or tumbling of a light sheet

**What it is.** A light flat sheet that falls either swings from side to side like a leaf (fluttering) or turns over and over (tumbling). Which one it does depends on how heavy it is against the air it moves, the dimensionless moment of inertia `I*`.

**Real planes.** An unfolded sheet, or a plane that loses its trim. The owner sees a real sheet swing back and forth "like a feather" and never turn over ([request 74](../REQUESTS.md#r74)). Li et al. find plates in water at `I*` about 0.2 flutter, and paper planes in air at `I*` about 2 tumble; an A4 sheet has `I*` 0.19 to 0.26 by their definition.

**In the model.** It has every term of Li et al.'s model but the added-mass force. An A4 sheet released level (`paper-cli --plane flat-sheet`) swoops up, stalls, slides back and then tumbles: 5.3 turns in 16.2 s from 14 m. Three terms are smaller than theirs: the turning drag (0.62 of theirs), the added mass (0.48 of the plane-flow value) and the rotational lift (0.17) ([research 16](../research/16-flight-modes.md#a-flat-a4-sheet-released-level)). Which of them moves the sheet from tumbling to fluttering is open. Known limit 7 of the README has the model's plates without ends, which rock at `I*` 0.48 and tumble from 0.69.

**Size.** It decides the whole path of a sheet that has no trim. For a trimmed plane in its glide it does nothing.

**Direction.** A model that flutters where real sheets do would fall more slowly and land closer to the point below the release. The experiment "Ten drops of a blank sheet" on [measurements.md](measurements.md#steps-for-the-next-round) measures it.

**The thrown sheet, 2026-12-12.** Thrown at 5.8 to 8 m/s, the stiff sheet climbs, stops twice and ends in a dive along its own plane; [the blank sheet](blank-sheet.md#question-1-why-the-stiff-sheet-ends-vertical) follows that flight in numbers. The term that decides is the lift and the torque of attached flow on a sheet that turns: with it the path of 5 g of paper turns almost as fast as the sheet, and the sheet flies as if on a rail; without it the model's sheet stops every 0.2 to 0.5 s and sinks at 1.5 m/s. A drop of a real sheet on edge tests it ([what to measure](blank-sheet.md#what-to-measure)).

### All effects side by side

"+" means the real plane would do better than the model in that respect, "−" worse, "±" either way, "0" no change worth naming.

| Effect | Glide ratio | Flight time | Trim | Roll stability | Size known? |
|---|---|---|---|---|---|
| Wings flex | 0 | ± on hard throws | ± | + | bending estimated by the program; effect on the flight unknown |
| Leading-edge vortex | + up to 8 % | + (slower flight) | nose-down | ± | lift deficit measured: 9 % to 15 %, more near the stall |
| Camber | + | + | first order, ± | 0 | per 1 % of camber estimated; the camber itself unknown |
| Ground effect | + below 1 % | + below 1 % | 0 | 0 | estimated |
| Friction below the model's | + 33 % to 55 % at most | + | 0 | 0 | bound estimated; measured plates say no |
| Suction at round edges | + 13 % to 40 % | + | 0 | 0 | bound estimated; measured plates say no |
| Blunt edges, steps | − | − | 0 | 0 | one measurement: four times the clean drag |
| Keel as a body | − 9 % to 32 % | − | 0 | + | guess |
| Layers that open | − | − | ± | − if uneven | guess |
| Unsteady release | 0 | 0 | 0 | 0 | estimated: centimetres |
| Uneven folds | − | − | 0 | − | estimated: decisive at 1° |
| Moving air | ± | ± 4 % to 20 % | ± | ± | estimated |
| Fluttering instead of tumbling (14.12) | 0 for a trimmed plane | + for a sheet without trim | 0 | 0 | open; measured only in water |

## 15. The model against the measurements

The research notes hold few numbers for real planes, and none comes with shape, trim and throw all known. This part goes through the three gaps one by one.

### The glide ratio

**The numbers.**

| Source | Value | Kind |
|---|---|---|
| The eight presets | 2.50 (classic dart) to 4.16 (The Champ) in the steady glide (all eight, with the command: [README, What the model can reach](README.md#what-the-model-can-reach)) | **[measured: computed by the program]**, checked by a release in the glide from 10 m: 25.1 m and 41.6 m |
| Ng et al., A4 darts thrown by hand | "about 5" at a mean speed of 4.9 m/s, with a lift coefficient of 0.17 and a drag coefficient of 0.03 ([note 08](../research/08-planes-and-throws.md#glide-speeds-and-sink-rates)) | distance of hand throws over the launch height, by the README's reading ([What the model can reach](README.md#what-the-model-can-reach)) |
| Ng et al., force balance on the same dart | about 4, with a drag the authors believe too high (README, known limit 5) | **[measured]** |
| Plain flat plates, $\mathit{AR}$ 0.5 to 2 | best $L/D$ 2.8 to 6.2 ([section 13](#lift-and-stall-of-plain-wings)) | **[measured]** |
| Blackburn's record plane | about 3.5 at its least sink ([note 08](../research/08-planes-and-throws.md#glide-speeds-and-sink-rates)) | derived in note 08 from his numbers |
| Princeton simulation of a paper plane | 5.2 | a model, not a measurement |
| Nihon University plane, cambered wing | 8.82 | **[measured]** in a wind tunnel |

**First finding: "about 5" is not a steady glide ratio, and the model reproduces it.** Distance over launch height counts the speed of the throw as if it were height. A throw at 7 m/s carries $V^2/2g$ = 2.5 m of height in its speed, more than the 1.8 m it starts from. The model's classic dart thrown level at 7 m/s from 1.8 m lands after 8.12 m: 4.5 times its launch height. Thrown at 10 m/s from 1.3 m it lands after 12.0 m: 9.3 times **[measured: `paper-cli`]**. Its steady glide ratio is 2.5 in both cases. By the method of the source the model has no deficit.

**Second finding: at equal lift the model has more drag than Ng's coefficients say.** To glide at 4.9 m/s the classic dart needs a lift coefficient of 0.17, the value Ng et al. report. There, at 8.3°, the model's drag coefficient is 0.050 ($L/D$ 3.4), of which 0.025 is friction and upright area and 0.025 the drag of the lift, $C_L \tan\alpha$. A drag coefficient of 0.03 at that lift needs both friction near the laminar value and most of the leading-edge suction. The two measurements that do not depend on a throw, the force balance (about 4) and the plain plates (at or below the model), do not support that. The shapes also differ: Ng's dart is the wide one.

**Which effects could explain a real glide ratio above the model's:**

| Effect | Could it? | Reason |
|---|---|---|
| Camber | yes | the only effect that raises lift and $L/D$ together; shown by the Nihon plane. The camber of a folded dart is unknown |
| Suction at round folded edges | possible, unlikely | large by its upper bound; measured thin plates do not show it |
| Friction lower than the model's | possible, unlikely | +0.8 to +1.4 for the dart at most; the constant is fitted to measured plates |
| Leading-edge vortex | a little | +8 % at most |
| Ground effect, unsteady release, flexing | no | below 1 %, or no effect on a steady glide |
| Moving air | no | no steady direction |
| Keel body, open layers, blunt edges, uneven folds | no | they lower the glide ratio |

**Conclusion.** The gap between 2.5 to 4.2 and "about 5" is mostly a difference of definition **[measured for the model's side, the README's reading for the source's side]**. What remains is within the spread of the sources. If real folded planes do glide better than flat-plate physics allows, camber is the first candidate **[guess]**.

### Flight times

**The numbers.** Fold'N Fly gives a distance and a time per design, "thrown by a 10yr old"; the method is not stated ([The trim of the presets](README.md#the-trim-of-the-presets)). A child throws at 3 to 8 m/s (note 08). The model's nearest throws up to 8 m/s, from 1.3 m **[measured: `paper-cli`, see the commands at the end]**:

| Plane | Source | Model | Throw |
|---|---|---|---|
| Heavy-nosed | 7.4 m, 2.4 s | 7.9 m, 1.9 s | 8 m/s, 20° up |
| The Stable | 5.5 m, 2.5 s | 6.2 m, 1.9 s | 8 m/s, 30° up |
| Classic dart | 12.5 m, 1.4 s | 12.0 m, 1.8 s | 10 m/s, 10° down |
| The Basic | 2.6 m, 4.0 s | 2.5 m, 1.9 s | 8 m/s, 60° up |

The two gliders stay up 20 % to 25 % shorter than their sources say. The Basic stays up half as long. The dart's 12.5 m in 1.4 s is a mean ground speed of 8.9 m/s, so its throw was faster than a child's 8 m/s whoever threw it.

**An energy bound.** A plane released at the height $y_0$ with the speed $V$ has the energy height $y_0 + V^2/2g$. In a steady glide this height falls at the sink rate, and faster in every other state. So the time aloft is at most (energy height) / (least sink). For The Basic at 8 m/s from 1.3 m: (1.3 + 3.3) m / 0.95 m/s = 4.8 s **[estimated; 0.95 m/s is its sink in the model's glide]**. The source's 4.0 s is inside the bound, but only for the hardest throw of a child, a climb without loss and a glide at the least sink from the top. The model's Basic loses most of that: it stalls at the top and comes down at 77° (class "stalled once and recovered"). From a gentle toss at 3 m/s it stays up 1.2 s, and 4.0 s would need a sink of 0.4 m/s.

**What would let a real plane float longer.** The least sink is $\sqrt{2W/(\rho S)} \cdot C_D / C_L^{1.5}$: slow flight needs a high lift coefficient at a good $L/D$. Blackburn's numbers for his record plane are a lift coefficient of 0.7 at $L/D$ 3.5 (note 08). The model's planes reach 0.7 only near their stall, where a flat plate without suction has $L/D$ below $\cot 19^\circ = 2.9$ **[estimated]**; the model's Champ has its least sink at a lift coefficient of 0.34 (README, known limit 9).

| Effect | Could it explain the missing 20 % to 50 %? | Reason |
|---|---|---|
| Camber | yes | raises the lift at a given angle and $L/D$ at high lift; a cambered paper plane sinks at 0.50 m/s (Nihon) |
| Leading-edge vortex | partly, for darts | more lift near the stall, at $L/D$ near 1.4: a slower fall, not a glide |
| Unknown method of the source, moving air | yes | a time for the best of several throws, or a throw upward in a hall with drafts, is 10 % to 20 % longer **[guess]** |
| Stall at the top of the climb | possibly | a real stall may end with less loss of height than the model's; unknown |
| Wings flex | unknown | acts on hard throws |
| Ground effect, unsteady release | no | below 1 %, or centimetres |
| Keel body, open layers, uneven folds | no | they shorten flights |

**Conclusion.** The times of the gliders are short by an amount that camber or the method of the source could each explain alone; the notes cannot decide between them **[guess]**. The 4.0 s of The Basic are out of reach for any flat-plate model, as [D29](README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)'s hand estimate also found.

### The roll-off of three presets

**The numbers.** Released with 3° of bank and yaw offset, The Stable, The Basic and the Heavy-Nosed Plane pass 30° of bank within 1.5 s in the model, at speeds they take (Figure 16; README, known limit 8) **[measured: computed by the program]**. The cause in the model is a negative yaw stiffness: the side force of the keel acts ahead of the centre of mass, so a sideslip turns the nose away from the wind (`yaw_stiffness` of The Stable: −1.5·10⁻⁴ m³). The linearised motion of The Stable doubles every 0.14 s ([D28](README.md#d28-the-sideways-derivatives-checked-on-plain-wings)).

**What is measured about the real planes: nothing.** No source gives a bank angle or a drift for a known release error (README, known limit 8). What exists are words. Fold'N Fly names The Stable for its stability, and says of it: "If it has a tendency to flip upside down during flight, bend the wings so they make a Y shape". Blackburn "rarely witnessed any Dutch roll problems". So the real Stable does roll over in some builds, and the source's cure is dihedral.

**What the model's own parts say.** The dihedral effect, the roll damping, the side force of a keel and the yaw moment of a fin each match published values within 8 % (section 13). The place of the side force on a slender plate matches measurements (README, Yaw and roll). So the divergence does not come from one wrong derivative that is known.

| Effect | Could it keep the real plane straight? | Reason |
|---|---|---|
| Wings flex: more dihedral | no, by the model's own tests | 5° to 20° of built-in dihedral do not stop the divergence of The Stable (README, Yaw and roll); flexing adds 2° to 4° |
| Keel as a body: drag at the tail, open halves | partly | adds yaw stiffness of the right sign; the estimate reaches a fifth of what is missing, from a guessed drag |
| Leading-edge vortices in sideslip | unknown | they change roll and yaw moments of slender wings at an angle; no number |
| A trim at a larger angle of attack | no, by the model's own tests | the sideslip stiffness turns positive from about 8° on and the plane still rolls off (README) |
| A short flight | no | 1 s holds seven doublings |
| Uneven folds, moving air | no | they disturb more |
| Ground effect, unsteady release, camber, friction | no | no effect on the sideways motion worth naming |

**Conclusion.** None of the omitted effects explains the gap with numbers. Two readings remain, and the notes cannot decide between them **[guess]**: the real planes of these shapes do roll off unless the builder trims them, and "stable" describes their pitch behaviour; or a real keel gives more yaw stiffness than a flat plate in potential flow, through its thickness, its open halves and the separated flow behind it. A measurement would decide it: the yaw moment of a folded plane with a keel in a small sideslip, or a filmed release with a known bank.

### Record throws

The model cannot repeat record flights: Suzanne thrown level at 20 m/s climbs to 10 m, stalls and lands after 15 m, against 69.14 m (README, known limit 10) **[measured: computed]**. A rigid plane at three times its glide speed has nine times the lift it needs. Of the effects above only flexing acts in the right direction and at this size: the stiffness check itself says that wings turn by tens of degrees at these loads (14.1). The [flexible plane](flexible-plane.md) changes the shape in the flight; whether it lets a preset fly a record throw has not been measured **[guess]**.

### What this means for the owner's question

Does the model miss physics of real paper planes? By this analysis:

1. **Yes, and it matters: camber and flexing.** Both change the shape that the air meets. The model flies the shape of the fold program, flat between its fold lines and, with the switch "Paper bends" off, rigid. Camber is first order for trim and can raise the glide ratio; flexing is first order for hard throws.
2. **Yes, but with unknown sign: the folded edges, the keel as a body, the layers.** They add drag (the one measured plane has four times the clean drag) and may add yaw stiffness.
3. **Partly modelled: the leading-edge vortex.** Its lift is 9 % to 15 % low at ordinary angles and a fifth to a third low near the stall.
4. **Missing but small: ground effect, the unsteady start.**
5. **Missing by design: uneven folds and moving air.** They are properties of one build and one room, not of the model; they decide much of what a real throw does.

The largest gap is not in the model but in the evidence: no free-flight measurement of a folded paper plane with known shape, trim and throw was found. Until one exists, the model can be shown to be right about plates and wings and cannot be shown to be right or wrong about a folded plane to better than the spread of the sources.

## How the numbers and figures were made

**The worked example.** Every number of the classic dart that the CLI prints comes from this command, run in the repository root:

```sh
cargo run --release -p paper-cli -- --program crates/paper-fold/presets/classic_dart.ron --speed 7 --elevation 0 --pitch 5
```

It prints mass and centre of mass (line `plane`), the landing, the class and the tip, and the handling values (lines `balance`, `trim`, `speeds`, `yaw`). `--report <file>` writes all of it as JSON with full precision, and `--csv <file>` writes the trajectory. The other flights of this page use the same command with other values of `--speed`, `--elevation`, `--pitch`, `--height`, `--bank` and `--yaw`; the tables state them.

**Numbers the CLI does not print.** The inertia tensor, the added mass, the surfaces, sheets and strips, the vortices of Figure 2, the sweeps over the angle of attack, the polar by cause, the paths of the phugoid point, the bank after a release error and the deflection of the wings came from a throwaway test inside the crate. It called `FlightModel::new`, `FlightModel::handling`, `FlightModel::polar`, `Steady::load`, `StripAirLoads::force_parts`, `swing`, `Simulation::new` with `Simulation::step`, and `Structure::report`, and wrote what they returned as JSON. The test is not part of the repository, because it only printed values that the code computes; the functions named are the way to get the numbers again.

**The data files** in [`figures/data/`](figures/data/) hold these numbers:

| File | Content | Made by |
|---|---|---|
| `dart_model.json` | mass properties, added mass, surfaces, sheets, lattices, vortices | the throwaway test |
| `dart_handling.json`, `presets_handling.json` | handling values of the classic dart and of all presets | the throwaway test; the same values are in `--report` |
| `dart_alpha.json`, `plate_ar1_alpha.json`, `plate_ar3_alpha.json` | force, moment and centre of pressure against the angle of attack: attached alone, separated alone, blended | the throwaway test |
| `dart_polar.json` | lift and drag by cause at the glide speed | the throwaway test, `FlightModel::polar` |
| `dart_trim_loads.json` | forces in the glide | the throwaway test |
| `dart_swing.json` | paths and swings of the phugoid point | the throwaway test, `swing` |
| `release_error.json` | bank over time after a release 3° off | the throwaway test, `Simulation` |
| `flight_7.csv`, `flight_12.csv`, `flight_4.csv` | the trajectories of Figure 10 | `paper-cli` with `--csv` |

**The figures.** One script draws all 17 from the data files. Run it in `docs/flight/figures/`:

```sh
uv run make_figures.py
```

The script declares its own dependencies (matplotlib, numpy) in its header, so `uv` needs no project around it. The curves of Figures 5 to 7, 10 and 12 to 16 are the model's own numbers. Figures 1 to 4, 8, 9, 11 and 17 are drawings; Figures 1 and 2 use the true outline and lattice of the classic dart from `dart_model.json`. The formula curves in Figures 6 and 8 are formulas (22), (24) and (27) evaluated by the script.

**Checks.** Every SVG was parsed with `xmllint` and rendered with `rsvg-convert` on a dark and on a light background and looked at. Every mermaid block of this page was rendered with the mermaid CLI (`mmdc`). Internal links and anchors were checked by a script against the headings of this page, of the README and of the research notes.
