# Flexible plane: prototypes, build plan and rounds W1 to FX4

Written on 2026-12-10 in [flight/flexible-plane.md](../flight/flexible-plane.md), from the throwaway prototypes before the build and the rounds W1 to W3, FX3 and FX4; moved here on 2026-12-11. It is history: the prototype's numbers, the build plan, the forecasts made before the build and the attempts that were dropped. The flexible plane as built is described on [flexible-plane.md](../flight/flexible-plane.md); the measurements of the real dart are on [measurements.md](../flight/measurements.md).

Back to the [archive](README.md).

## State of the page on 2026-12-10

**State of this page.** The sections "What was measured" and "What changes" were written from throwaway prototypes before the build. Where the build (W1 to W3) measured a number again, the page gives the build's number and says so; the prototype's number is kept only where the build has none, and is marked as the prototype's.

## Time scales: the prototype's frequencies

The figure is the prototype's (first mode at 12.3 Hz loose, 16.7 Hz glued); it was not redrawn. The build has 12.9 and 13.2 Hz.

| Preset (mesh edge 12 mm, build, FX4) | First mode, loose | First mode, glued | Prototype, loose | Prototype, glued |
|---|---|---|---|---|
| `classic_dart` | 12.9 Hz | 13.2 Hz | 12.3 Hz | 16.7 Hz |
| `the_champ` | 6.9 Hz | 7.2 Hz | 6.3 Hz | 7.8 Hz |
| `suzanne` | 17.0 Hz | 17.3 Hz | 14.0 Hz | 16.3 Hz |
| `nakamura_lock` | 12.3 Hz | 12.5 Hz | 11.3 Hz | 13.6 Hz |
| `heavy_nosed` | 11.2 Hz | 11.3 Hz | 10.2 Hz | 10.9 Hz |
| `the_stable` | 12.1 Hz | 12.2 Hz | 10.7 Hz | 13.9 Hz |
| `the_basic` | 7.9 Hz | 8.9 Hz | 7.8 Hz | 8.3 Hz |
| `front_four` | 5.2 Hz | 5.3 Hz | 4.9 Hz | 6.0 Hz |

The prototype's glued column is wrong: its ties between the layers had an error. The prototype also gave the points of each mesh and the share of the creases in the energy of the first mode (0.60 for the dart); the build did not measure them again.

## Three methods on the same mesh

The mesh of the classic dart has 578 points, 1068 triangles, 1645 edges and 1559 bending springs, 243 of them on creases.

| Method | What it is | Stable at 0.5 ms | Cost per second of flight | Accuracy |
|---|---|---|---|---|
| Explicit integration of the mesh | Forces on every point, small steps | No. Needs 1 to 10 µs (estimate) | Not measured: 50 to 500 force evaluations per physics step | Good |
| XPBD on the mesh | Every spring is a constraint that is corrected in turn, several times per step ([Macklin et al. 2016](https://matthias-research.github.io/pages/publications/XPBD.pdf)) | Yes, always | 0.72 s per substep, measured. 16 substeps: 11.4 s | Flat strip: 10 % to 16 % too soft with 4 to 32 substeps. Creased strip: 1807 times too soft with 4 substeps, 113 times with 16, 7 times with 64 |
| Implicit step on the mesh | One linear system per step, with the stiffness matrix of the mesh | Yes | 4.73 s with a matrix that is factored once (2.37 ms per solve), 281 s with a new factor per step (138 ms) | As the mesh |
| **Shape coordinates** | The mesh is solved once for its modes. In flight only the sizes of the first 8 modes move | Yes: RK4 is stable up to 900 Hz at 0.5 ms, the modes kept lie below 250 Hz | 0.04 s for the coordinates, 0.08 s for the change of the air load ([Cost](../flight/flexible-plane.md#cost)) | 6 modes give 0.99 to 1.00 of the bending work of the full mesh under the glide load of the dart, and 1.00 of its wing turn |

![Sag of a flat strip against the mesh edge, and sag of a creased strip with XPBD against the substeps](../flight/figures/flexible/accuracy.svg)

The creased strip is the test that decides against XPBD. It is a strip of 100 mm with a crease along its length and two walls of 25 mm, standing at 15° from the vertical: a keel. The crease makes it 75 000 times stiffer than the same paper lying flat (beam formula: 0.50 µm of sag under its weight against 37.7 mm). XPBD reaches that stiffness only when its corrections have run through the mesh many times. With too few passes it leaves the strip soft, which the authors call artificial compliance ([XPBD paper](https://matthias-research.github.io/pages/publications/XPBD.pdf)). A paper plane is stiff because of exactly such creases.

![Computing time per second of flight for the methods](../flight/figures/flexible/cost.svg)

The figure shows the prototype's estimate for the shape coordinates (0.12 s). The build measures 0.035 to 0.046 s natively ([Cost](../flight/flexible-plane.md#cost)); the figure was not redrawn.

The linear mesh model, which the shape coordinates use, passes the same tests:

| Test | Mesh edge | Result |
|---|---|---|
| Flat strip, 80 mm by 40 mm, held at one end, `D` = 2.6·10⁻⁴ N·m. Beam formula: 15.45 mm of sag, 4.98 Hz | 10 mm | 18.39 mm, 4.56 Hz |
| | 5 mm | 17.50 mm, 4.68 Hz |
| Creased strip as above. Beam formula: 0.50 µm | 6.25 mm | 0.93 of the formula |
| | 4 mm | 1.01 of the formula |
| A flap of 50 mm on a crease whose other side is held, even load. Formula of step 1: turn of the crease plus bending of a plate | 12.5 mm | 15 % too soft |
| | 4 mm | 8.5 % too soft |

The flat strip sags 13 % more than the beam formula at every mesh size we could afford. This is not an error of the mesh. A mesh of equal triangles with bending springs behaves like a plate with a Poisson ratio of 1/3 (the number that says how much a sheet narrows when it is pulled). A narrow strip of such a plate is softer than `D` by the factor `1 − 1/9`. Against the formula with `D·8/9` the mesh is 0.7 % too soft at 5 mm and 5.8 % at 10 mm. The prototype and the build up to FX3 left it at that, so the mesh was 11 % softer than the paper it was given; FX4 corrects it in the hinges ([D47](../flight/flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)).

## Size of the effect: the prototype's rows

| Glide, prototype | 1.0 | 5.4° (tip rises 3.6 mm) | 2.2° (tip rises 1.4 mm), wrong |
| 10 m/s, nose 5° above the path | 2.0 | 11° | 4.5° |
| 15 m/s, nose 5° above the path | 4.6 | 25° | 10° |
| 20 m/s, nose 5° above the path | 8.1 | 45° | 18° |
| 20 m/s, nose 2° above the path | 2.5 | 5.8° | 2.1° |

These are linear answers. They do not count that a wing which turned up carries less load. The rows below the glide are the prototype's; their glued column has the same error as the glide row.

In the glide the bending has three parts:

The three parts below are the prototype's; the build did not split the bending again, and the glued column is wrong.

| Part | Size, loose | Size, glued | What it does to the air forces |
|---|---|---|---|
| Wings turn up about the keel | 5.4° | 2.2° | Less lift, more roll out of a sideslip |
| Each wing bends along its length: the rear half turns trailing edge down against the front half | 0.67° | 0.45° | More lift, the nose goes down, the plane glides faster |
| The trailing edge that was bent up by 6° is pressed flatter | 0.20° | about the same | The same direction: faster glide |

Where the wing turn comes from: with the keel and the fold lines held, the wings turn by 1.1° only. With the whole plane free they turn by 5.4°. Four fifths of the turn come from the walls of the keel and the folds below the wings giving way, not from the wing or its own fold line. Among the creases, the two wing folds open by 3.5° on average and the folds at 88° by 1.9°.

## Hard throws: the prototype's column

| Throw speed, nose 5° above the path | Stiff: distance, top (build) | Prototype, loose: distance, wing | Build, first mode: distance, top, wing | Build, 8 modes: distance, top, wing |
|---|---|---|---|---|
| 7 m/s | 8.3 m, 2.1 m | 8.2 m, 6.2° | 8.3 m, 2.1 m, 4.3° | 8.3 m, 2.1 m, 4.1° |
| 10 m/s | 12.4 m, 3.3 m | 12.3 m, 8.7° | 12.4 m, 3.3 m, 8.2° | 12.4 m, 3.3 m, 7.8° |
| 15 m/s | 15.0 m, 6.4 m | 15.5 m, 13.3° | 15.2 m, 6.4 m, 15.1° | 15.2 m, 6.4 m, 14.3° |
| 20 m/s | 13.4 m, 9.7 m | 16.0 m, 19.5° | 13.6 m, 9.5 m, 21.0° | 13.6 m, 9.6 m, 19.9° |
| 25 m/s | 18.0 m, 12.6 m | 13.7 m, 27.1° | 14.5 m, 12.3 m, 25.4° | 13.9 m, 12.5 m, 24.1° |
| 30 m/s | hits the ceiling after 6.6 m | 21.9 m, 35.1° | 6.5 m, 14.0 m, 29.1° | 9.2 m, 14.8 m, 28.1° |

Before D60 and D61 the build's column read 7.8°, 13.9°, 30.4°, 55.2° and 88.6° with 8 modes, and the dart folded up at 30 m/s; with one mode the dart looped back at 30 m/s (−1.7 m). Both came from the coupling of D48 as first built, not from the paper: see [How far the paper bends, checked](../flight/flexible-plane.md#how-far-the-paper-bends-checked).

## Released crooked: the prototype's flights

Two of the three presets that roll off ([D24 and the table of the presets](../flight/README.md#the-presets-balance-speeds-and-what-a-small-error-does)) were flown the same way: released at their glide from 5 m, banked by 3°.

| Preset | Wing turn per unit of load | Bank after 1 s | Bank after 2 s | Largest bank |
|---|---|---|---|---|
| `heavy_nosed` | 0° (stiff) | 19° | 31° | 33° |
| | 3° | 13° | 17° | 28° |
| | 7° (mesh, loose) | 8° | 3° | 23° |
| `the_stable` | 0° (stiff) | 16° | lands before | 51° |
| | 3° (mesh, glued) | 20° | lands before | 53° |
| | 7° (mesh, loose) | 49° | lands before | 55° |

These are the prototype's flights; the rows "mesh, glued" used its wrong glued value, and the build did not fly these releases again (its corpus throws off by 3° are in [Measured in the build](../flight/flexible-plane.md#measured-in-the-build)). Wings that turn up calm `heavy_nosed` and do nothing for `the_stable`. For `heavy_nosed` the reshaped models show why: 8° of wing turn make its yaw torque per sideslip change sign, from −0.68 to +0.04 mN·m per radian, so the nose starts to turn into the wind. For `the_stable` it goes from −2.53 to −1.92 mN·m per radian only. `the_basic` was not flown.

## The growing mode at 42 Hz

**The growing mode at 42 Hz.** W3 tried two finer couplings of the air to the modes, and with both a mode near 42 Hz grew. Four causes were checked:

| Cause | Check | Result |
|---|---|---|
| A wrong sign or frame of the velocity of the paper | `∂Q/∂q̇` per mode for three couplings at 10 m/s | The wings' modes (0, 1) are damped in all three. The modes of tabs, nose and keel layers (4 to 7) are driven in the two finer couplings, by 1.0 to 1.5·10⁻³ N·s/m. A sign error would drive all modes alike |
| The air load held for 4 steps (`FLEX_AIR_EVERY`) | A hold of 4 steps of 0.5 ms delays the load by 1 ms on average. Damping turns into driving where that delay is a quarter period: at 250 Hz | At 42 Hz the hold keeps `cos(ωτ)` = 0.965 of the damping. W3 also renewed every step: no change. Not the cause |
| Air mass counted twice | The air mass `a_kl` sits on the left side of the equation; the lattice's quasi-steady load has no acceleration term | Not counted twice. The strip formula's turn term (`π/128 ρ c⁴ w`) belonged to a pitch that D60 removed, so it was dropped |
| Real flutter of a plate | Eloy et al. 2008 scaling for the tab (18 mm, 80 g/m²) | Onset of order 40 m/s, our rough estimate, **unverified**. Far above the 5.5 m/s at which the finer couplings grew |

The cause is the pitch of a strip, or of a vortex, with the bending inside its chord. A quasi-steady lattice reads any such pitch as a pitch of a rigid flat piece. The lift of that piece acts at its quarter chord, ahead of the axis about which the paper turns, so it turns the piece further up: air stiffness `∂Q/∂q` positive, the wrong sign. A real flap behind a crease does the opposite: its hinge moment pushes it back. Measured on the dart's tab, turned about its fold line with the vortices under it: `∂M/∂δ` = +6.8·10⁻⁴ N·m/rad and `∂M/∂δ̇` = +3.4·10⁻⁷ N·m·s, both of the wrong sign (`the_hinge_moment_of_the_tab`). The tab has only 3 vortices, and its chordwise panel is half on the tab: the control point lies on the tab, the bound vortex ahead of the crease. The lattice of 4 panels per strip cannot resolve a flap of 18 mm. The whole wing turned about the keel has the right signs (−3.6·10⁻⁴ and −2.6·10⁻⁵).

| Each vortex moves with | `∂Q/∂q` of the tab mode 3, N/m | A mode of the held dart grows from | Wing turn in balance at 20 m/s, 1 / 8 modes |
|---|---|---|---|
| Its strip, pitching (D48 as first built) | +0.47 | 17 m/s (a pair at 17 Hz) | 17° / 32° |
| The panel under it | −0.59, but modes 5 to 7 up to +4.0 | 6.0 m/s | 16° / 25° |
| The paper at its control point and pieces | +0.26, modes 5 to 7 up to +4.4 | 6.0 m/s | 14° / 30° |
| Its strip, without pitch (D60) | −0.01 | 35.5 m/s, a static divergence | 18° / 17° |

`three_couplings_of_the_air_to_the_modes` prints the last three rows; their numbers are FX4's, with the hinges corrected (D47; before: 5.5 m/s at 37 Hz, and 34.5 m/s). The first row is W3's; that coupling no longer exists. "Grows from": the lowest speed at which a bending of the held dart grows, with the air stiffness and damping of 10 m/s scaled by `V²` and `V`, a model of frozen flow. The coupling at points is the one of aeroelastic lattice codes (downwash from the slope at the control point, work at the force point); it was written for this check from the boundary condition, **unverified** against a source.

## D68: the steps for the app

**What the app calls** (`crates/paper-app/src/throw_stage/flight.rs`, for the agent who builds the switch). Since 2026-12-11 steps 2, 3 and 7 are one call, `PaperFlight::new` (see the change above); the app's `Stepper::new` still makes the same choice itself until it calls that function:

1. Once per airframe, where `CheckedFlight` got its `Arc<Structure>`: `let flex = Arc::new(FlexModel::new(&plane, structure, Layers::Loose)?)`, with the `Structure` that `Structure::new(&plane, &model, StiffnessParams::default())` builds. `FlexModel::new` takes the `Structure` by value; build it in the background, as it takes up to 0.75 s in the browser.
2. Switch off: `Simulation::stiff_watched(flex.clone(), throw, environment, aero)` in place of `CheckedFlight::new(structure, throw, environment, aero)`.
3. Switch on: `Simulation::flexible(flex.clone(), throw, environment, aero)`.
4. Both: step with `sim.advance()`, which returns `Some(Ending)` once the flight ended, `Ending::FoldedUp` by the same rule in both; read the state with `sim.state()` and `sim.time()` where `flight.simulation()` stood; take `sim.strains()` where `flight.strains()` stood.
5. Switch on only: draw `flex.bent(shape)` for `sim.shape()`; switch off, `sim.shape()` is `None` and the stiff plane is drawn.
6. Both: if `sim.release_shape() == Some(ReleaseShape::Unsettled)`, the bending started from the stiff shape; the report may say so.
7. An airframe without a `Structure` (where the app flies `Simulation::new` today) stays as it is.

## Build plan

```mermaid
flowchart LR
    W0[W0 Contracts] --> W1[W1 Mesh and modes]
    W0 --> W2[W2 Air on turned strips]
    W1 --> W3[W3 Flexible flight]
    W2 --> W3
    W3 --> W4[W4 App and display]
    W3 --> W5[W5 Numbers of the presets]
```

| Workstream | Files it owns | Does | Accepted when |
|---|---|---|---|
| W0 Contracts (main session) | `crates/paper-flight/src/flex/mod.rs` (types and signatures only; since the refactoring also `flex/shape.rs` and `flex/model.rs`), `crates/paper-flight/src/lib.rs`, workspace `Cargo.toml`, the decision table in `docs/README.md` | Lands the types of [Contracts](../flight/flexible-plane.md#contracts) with bodies that fail. Makes `structure::joints` visible in the crate. Adds a triangulation crate if W1 is to use one (the prototype used `spade` 2) | The workspace builds |
| W1 Mesh and modes | `crates/paper-flight/src/flex/{mesh,energy,modes}.rs`, `crates/paper-flight/tests/flex_structure.rs` | Mesh from panels, stiffness matrix, band Cholesky, modes by subspace iteration, `FlexModel::new`, `bent`, `part_turns` | The structure rows of [Checks](../flight/flexible-plane.md#checks) pass |
| W2 Air on turned strips | `crates/paper-flight/src/{lattice,aero,model}.rs`, `crates/paper-flight/tests/flex_air.rs` | Keeps the factors of each lattice matrix and the vortex strengths. Evaluates the load of turned strips. No change for stiff flights | The lift row of the turned normals passes. Every existing test passes unchanged |
| W3 Flexible flight | `crates/paper-flight/src/sim/` (then `sim.rs`), `crates/paper-flight/src/flex/run.rs`, `crates/paper-flight/tests/flex_flight.rs` | The step of [D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), the energy guard, folding up | The flight, energy, step and cost rows pass |
| W4 App and display | `crates/paper-app/src/throw_stage/{flight,record,hud}.rs` | Builds the `FlexModel` with the airframe, flies flexible, passes the bent geometry, records the shape | A hard throw of the dart shows its wings rise. The frame time stays in its budget |
| W5 Numbers of the presets | `crates/paper-flight/tests/corpus_flights.rs`, the preset tables of `docs/flight/README.md` (main session) | Flies every preset flexible, updates the lists and the trim table | The lists are reviewed |

W1 and W2 touch no common file and run side by side. W3 starts when both are merged.

**Risks and the way back.**

| Risk | Sign | Way back |
|---|---|---|
| The full method was never run end to end. The prototypes tested its parts: the mesh, the modes, the turned normals, and flights with one coordinate | W3 flights disagree with the one-coordinate flights of this page | W3 first reproduces the table of hard throws with one mode before it uses 8. Done: the wing turn agrees within 32 %; the distances above 10 m/s and the 8 modes did not, until FX3 found the cause in the coupling of the air (D60) ([Hard throws, flown](../flight/flexible-plane.md#size-of-the-effect-for-the-classic-dart)) |
| The modes do not capture a load that acts on a small part, as on `front_four` (6 modes carry 0.24 of the bending work there) | The mode check fails for a preset | Add, per plane, the static answer of the mesh to its glide load as one more pattern |
| The change of the air load held for 4 steps disturbs a lightly damped mode | Energy of a mode grows in a flight | Renew every 2nd step (cost times two) or drop the modes above 60 Hz. In W3 a mode grew with a finer coupling of the vortices, not with the hold: renewing every step changed nothing (D48, as built). The hold turns damping into driving only above 250 Hz (FX3) |
| The browser is slower than twice native | The cost row fails in WebAssembly | Fewer coordinates (4 give 0.98 of the bending work of the loose dart), or renew the air load every 8th step |
| The mesh disagrees with step 1 on the presets by a factor of two | Players see a report that says "stiff" and wings that bend | Keep both, and state the range. Find the cause in W1 with the keel held |
| Mesh building fails on thin slivers of panels | `FlexError::Mesh` on a corpus plane | Fly that plane stiff. `Simulation::new` stays |

The flexible plane is switched on in one place, where the app calls `Simulation::flexible`. Calling `Simulation::new` there is the way back for everything.

## Expected before the build

### Expected before the build

For the classic dart, from the prototype's numbers above (not checked in the build):

| What | Stiff | Flexible, glued to loose | How sure |
|---|---|---|---|
| Wing angle in the glide | As shaped | 2.2° to 5.4° higher | Mesh, linear. Depends on `κ` within a factor of about two |
| Glide ratio | 2.50 | About 2.35 to 2.25 | Estimate: 2.49 to 2.46 from the wing turn, and the rest from the lengthwise bend of the wings, whose effect was measured on a crude split of the wing in two halves |
| Glide speed | 6.95 m/s | About 7.3 to 7.6 m/s | The same estimate |
| Roll torque per sideslip | 0.47 mN·m/rad | 0.8 to 1.2 mN·m/rad | Flight model, reshaped |
| Throw at 7 to 10 m/s: distance | 8.3 m, 12.4 m | Within 0.1 m of it from the wing turn. The faster glide adds a change that was not flown | Flown with one coordinate |
| Throw at 20 m/s: distance, top | 13.5 m, 9.7 m | 13.4 to 16.0 m, 9.6 to 9.3 m | Flown with one coordinate |
| Throw at 30 m/s | Hits the ceiling | Glued: hits it too. Loose: flies 21.9 m | Flown with one coordinate |

The glued numbers of this table have the error of the prototype's ties. The build's flights are in [Measured in the build](../flight/flexible-plane.md#measured-in-the-build) and [Hard throws, flown](../flight/flexible-plane.md#size-of-the-effect-for-the-classic-dart).

For the other presets, the turn in the glide (the build's mesh under the glide load at 5° angle of attack, largest part turn; `six_modes_carry_the_turn_of_every_part_in_the_glide_of_every_preset`) (FX4, with the hinges corrected) and the prototype's wing turn in a throw at 15 m/s with the nose 5° above the path (linear, without relief, wrong for glued):

| Preset | Glide, loose (build) | Glide, glued (build) | Throw at 15 m/s, loose (prototype) |
|---|---|---|---|
| `the_champ` | 4.3° | 3.6° | 69° |
| `nakamura_lock` | 5.7° | 5.4° | 45° |
| `the_stable` | 6.6° | 6.3° | 37° |
| `heavy_nosed` | 6.4° | 6.0° | 32° |
| `suzanne` | 4.2° | 4.0° | 28° |
| `classic_dart` | 5.0° | 4.8° | 25° |
| `the_basic` | 8.9° | 8.9° | No balance in the prototype's search |
| `front_four` | 1.2° | 1.2° | −11° |

The build reports the size of the turn, not its sign. The prototype's glide column (7.5° for `the_champ` and down to −0.8° for `front_four`) measured the wing alone; the build takes the largest turn of any part, so the two columns are not the same quantity.

## What was wrong in the version of FX3

Found by review R11, corrected in FX4:

- The probe put the coin and the reading point at the same mesh point on the wing's edge, because the places it computed lay off the paper (the wing's width at the tail, 54 mm, applied half-way along the fold, where the wing is 30 mm wide). Its table (2.56 / 2.14 / 1.84 mm/g) and the values with the fold held (0.82 / 0.73 mm/g) were for a load on the edge, read at the load. The lever was 30 mm, not 43.6 mm.
- The steps pinched the keel by hand along its whole length, which two hands cannot do, and said "half-way along the wing" without saying along which edge.
- The 1-cent coin was said to sag 4 to 6 mm, the 2-cent coin 6 to 8 mm. With the FX4 steps it is 1.8 to 2.8 mm and 2.4 to 3.8 mm.
- The crude formula used `r²` with the edge's lever; the moment arm is the coin's. It gave 0.006 N; correctly it gives 0.004 N for the model's sag.
- "It sets `κ` within the range of the sources" and D62's "it decides": it cannot alone, see above.
- The mesh was 11 % softer than the paper it was given ([D47, FX4](../flight/flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)), and the table came from the flight's 12 mm mesh, which sags 24 % more here than the 4 mm mesh.
- A first FX4 version of these steps (commit 99c0716) read the edge 5 mm beside E (4 % less sag), did not say which face to mark, set the rulers on books that could tip or touch the wings, and called the 4 mm mesh not converged. Review R11b found these; the FX4 steps were corrected before D84 replaced them.
