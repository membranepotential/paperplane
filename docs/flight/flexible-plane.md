# Flight: the flexible plane

This page is the design of step 2 of [D17](README.md#d17-structural-stiffness-in-two-steps): a plane whose paper bends in flight. It says what to build, with which numbers, and how to check it. It rests on research and on throwaway prototypes whose results are in the tables below. The prototypes are not in the repository.

**The recommendation.** Keep the rigid body of [D10](README.md#d10-one-rigid-body-with-forces-per-strip) and [D12](README.md#d12-fixed-step-integration) as it is, and add at most 8 numbers that say how far the plane is bent. Each number is the size of one bending pattern of the plane. The patterns come from a mesh of springs that is built once per plane. The same integrator advances the 8 numbers with the same step of 0.5 ms. The air model sees the bent plane because the directions of its strips turn with the paper.

| Question | Answer | Where it comes from |
|---|---|---|
| Cost in flight | 0.035 to 0.046 s of computing per second of flight for the classic dart on top of the stiff model, one thread, native; 0.07 to 0.09 s in WebAssembly | [Cost](#cost), measured in the build |
| Cost once per plane | 0.19 s for the mesh and its bending patterns of the classic dart, native; 0.65 to 0.75 s in WebAssembly | [Checks](#checks), measured in the build |
| How much the classic dart bends in its glide | The parts turn by up to 5.3° (layers loose) or 5.0° (glued) against their fold lines | [Size of the effect](#size-of-the-effect-for-the-classic-dart), mesh of the build |
| How much in a hard throw | At 20 m/s the wings turn by 55° for a moment with 8 modes, 24° with the first mode alone. At 30 m/s the dart folds up | [Hard throws, flown](#size-of-the-effect-for-the-classic-dart), flights of the build |
| What it changes | Hard throws climb less steeply and fly further. Seven of the 48 corpus throws of the presets fold up. The prototype's other claims (roll out of a sideslip, a worse glide) were not measured in the build | [What changes](#what-changes-in-the-flights-of-the-presets) |
| What it does not explain | The gap between the glide ratios of the model (2.5 to 4.2) and of real planes (about 5) | [What bending cannot explain](#what-bending-cannot-explain) |

The prototype gave two numbers for each range, the two bounds for stacked layers: layers that slip on each other (soft) and layers glued into one (stiff). In the build the two bounds lie close together: the glued dart turns its parts by 5.0° in the glide against 5.3° loose, and swings at 12.9 Hz against 12.5 Hz. The prototype's glued numbers (16.7 Hz, 2.2°) came from an error in its ties between the layers. Which bound is closer to a real plane is an [open decision](#open-decisions) that matters less than this page first said.

**State of this page.** The sections "What was measured" and "What changes" were written from throwaway prototypes before the build. Where the build (W1 to W3) measured a number again, the page gives the build's number and says so; the prototype's number is kept only where the build has none, and is marked as the prototype's.

Decisions on this page:

- [D46: The flexible plane is the rigid body plus a few shape coordinates](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)
- [D47: The structure is a mesh of springs that is solved once per plane](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)
- [D48: The air sees the bent plane through turned strips on the fixed lattice](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)
- [D49: Folded up is a state that the bending reaches](#d49-folded-up-is-a-state-that-the-bending-reaches)

Related:

- [Flight: the physics simulation](README.md), above all [D17](README.md#d17-structural-stiffness-in-two-steps), [D21](README.md#d21-folded-up-in-the-air), [D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface), [added mass](README.md#added-mass) and [the trim of the presets](README.md#the-trim-of-the-presets)
- [Folding: crease springs](../folding/README.md#crease-springs) and [D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles)
- [Research 07: paper as a structure](../research/07-paper-structure.md), the source of the paper values. New sources found for this page are in [Sources](#sources).

## Terms

| Term | Meaning |
|---|---|
| Stiff plane | The plane of the flight model as it is: one rigid body in the shape that shaping gave it |
| Stiff shape | That shape. The flexible plane has it when no load acts |
| Mesh | The paper of the plane cut into small triangles. The corners are the points |
| Mode | One bending pattern of the whole plane that swings at one frequency when nothing disturbs it. Every small bending of the plane is a sum of modes |
| Shape coordinate | The size of one mode at this moment, in metres: how far the point that moves most in this mode has moved |
| Bending stiffness `D` | The torque per metre of width that bends a sheet to a curvature of 1 per metre, in N·m. A measure of how hard a sheet is to bend |
| Crease stiffness `κ` | The torque per radian and per metre of crease that opens or closes a crease, in N |
| Layers loose, layers glued | The two bounds of [step 1](README.md#step-1-stiffness-check) for paper that lies in a stack: the layers slip on each other, or they act as one thick sheet |
| Load | The air force on the plane divided by its weight. In a steady glide it is 1 |

## What the model covers and what it leaves out

**It covers** bending that is small against the size of the plane and slow against the physics step:

- Wings that turn about their fold lines when the air loads them, and swing back.
- Walls of the keel that give way, folds that open or close by a few degrees.
- Wings that bend along their length, and a bent-up trailing edge that the air presses flatter.
- The left and the right wing bending differently, which rolls the plane.
- The air forces of the bent plane: a wing that turned up lifts less and rolls the plane out of a sideslip more strongly.
- The swing of the paper after the release and its damping by the air.

**It leaves out:**

- Buckling and creasing in the air. A plane that bends beyond a limit ends its flight as "folded up" ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)), as in D21.
- Contact between layers. Layers that lie on each other are tied together along their normal, so they neither pass through each other nor lift off. A keel that gapes open in flight is not modelled.
- Springback. The stiff shape is the rest shape: the shaping sliders describe the plane as it lies free on the table, as [crease springs](../folding/README.md#crease-springs) already says. A fold that slowly opens after the release is not modelled.
- Flutter of a free edge at high speed. The modes above 250 Hz are dropped, and the air model has no unsteady part that could feed a flutter.
- Large bending inside one panel. The display moves every panel as a flat piece.
- A crease that runs across a strip of the flight model, such as a trailing edge bent up: the air sees the strip turn as one piece (D48, as built).
- The change of the moments of inertia by bending. The modes do not move the centre of mass, and the moments of inertia change with the square of the bending only.

**What the player sees and feels:**

- In a hard throw the wings rise for a moment and come back as the plane slows: by 14° at 10 m/s and 30° at 15 m/s for the classic dart in the build. The plane climbs less steeply than the stiff plane.
- In a gentle throw little is visible: at 5 m/s the parts of the dart turn by 5° to 7°.
- Planes that roll off after a crooked release do so more slowly, some of them ([measured for two presets](#released-crooked)).
- A plane with soft wings, thrown too hard, folds its wings up and falls. The HUD can say how far the wings are bent.

## What was measured

The numbers in this section come from prototypes outside the repository, built on commit 0745510 of the flight model: a mesh model with dense linear algebra, an XPBD solver, and flights of the real flight model with one added coordinate. One thread, native, release build. Numbers marked "build" were measured again on the built model (W1 to W3, December 2026).

### Time scales

![Periods of the motions of the classic dart, from 1 µs to 3 s](figures/flexible/time-scales.svg)

The figure is the prototype's (first mode at 12.3 Hz loose, 16.7 Hz glued); it was not redrawn. The build has 12.5 and 12.9 Hz.

The bending of the classic dart is slow. Its lowest mode swings at 12.5 Hz with loose layers and 12.9 Hz with glued layers (build). The 8 modes kept lie below 56 Hz (build). The physics step of 0.5 ms resolves the fastest of them with 36 steps per swing.

| Preset (mesh edge 12 mm, build) | First mode, loose | First mode, glued | Prototype, loose | Prototype, glued |
|---|---|---|---|---|
| `classic_dart` | 12.5 Hz | 12.9 Hz | 12.3 Hz | 16.7 Hz |
| `the_champ` | 6.7 Hz | 7.1 Hz | 6.3 Hz | 7.8 Hz |
| `suzanne` | 16.7 Hz | 17.1 Hz | 14.0 Hz | 16.3 Hz |
| `nakamura_lock` | 12.0 Hz | 12.2 Hz | 11.3 Hz | 13.6 Hz |
| `heavy_nosed` | 10.9 Hz | 11.0 Hz | 10.2 Hz | 10.9 Hz |
| `the_stable` | 11.8 Hz | 11.9 Hz | 10.7 Hz | 13.9 Hz |
| `the_basic` | 7.5 Hz | 8.6 Hz | 7.8 Hz | 8.3 Hz |
| `front_four` | 5.1 Hz | 5.1 Hz | 4.9 Hz | 6.0 Hz |

The prototype's glued column is wrong: its ties between the layers had an error. The prototype also gave the points of each mesh and the share of the creases in the energy of the first mode (0.60 for the dart); the build did not measure them again.

What makes a full mesh hard is not this bending. It is the stretching of the paper: a point of 8.6 mg on a bar of stiffness 4·10⁵ N/m swings at about 34 kHz. An explicit integrator must resolve that and needs steps of 1 to 10 µs (our estimate from the rule of Origami Simulator, `dt < 1/(2π·ω_max)`, [Ghassaei et al. 2018](https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf)). That is 50 to 500 times below the physics step. The stretching itself is of no interest: paper does not stretch visibly under flight loads.

The air damps the bending strongly. A wing that moves up meets the air at a smaller angle and loses lift. For the first mode of the dart this gives a damping ratio of about 0.067 per m/s of flight speed (the prototype's estimate from the strip forces, not from the lattice). In the build, at 15 m/s with the nose 5° above the path, the air damps the first mode by `∂Q/∂q̇` = −0.020 N·s/m against 0.0014 N·s/m of the paper's own damping, so about 14 times as much. A damping ratio of 1 means the swing dies without one full oscillation. So from about 15 m/s the wings do not swing at all, they creep to their new place within 10 to 30 ms. In the glide at 7 m/s they swing once or twice. The shape therefore neither follows the load instantly nor rings for long: the model needs the dynamics of the shape, with the air damping in it.

### Three methods on the same mesh

The mesh of the classic dart has 578 points, 1068 triangles, 1645 edges and 1559 bending springs, 243 of them on creases.

| Method | What it is | Stable at 0.5 ms | Cost per second of flight | Accuracy |
|---|---|---|---|---|
| Explicit integration of the mesh | Forces on every point, small steps | No. Needs 1 to 10 µs (estimate) | Not measured: 50 to 500 force evaluations per physics step | Good |
| XPBD on the mesh | Every spring is a constraint that is corrected in turn, several times per step ([Macklin et al. 2016](https://matthias-research.github.io/pages/publications/XPBD.pdf)) | Yes, always | 0.72 s per substep, measured. 16 substeps: 11.4 s | Flat strip: 10 % to 16 % too soft with 4 to 32 substeps. Creased strip: 1807 times too soft with 4 substeps, 113 times with 16, 7 times with 64 |
| Implicit step on the mesh | One linear system per step, with the stiffness matrix of the mesh | Yes | 4.73 s with a matrix that is factored once (2.37 ms per solve), 281 s with a new factor per step (138 ms) | As the mesh |
| **Shape coordinates** | The mesh is solved once for its modes. In flight only the sizes of the first 8 modes move | Yes: RK4 is stable up to 900 Hz at 0.5 ms, the modes kept lie below 250 Hz | 0.04 s for the coordinates, 0.08 s for the change of the air load ([Cost](#cost)) | 6 modes give 0.99 to 1.00 of the bending work of the full mesh under the glide load of the dart, and 1.00 of its wing turn |

![Sag of a flat strip against the mesh edge, and sag of a creased strip with XPBD against the substeps](figures/flexible/accuracy.svg)

The creased strip is the test that decides against XPBD. It is a strip of 100 mm with a crease along its length and two walls of 25 mm, standing at 15° from the vertical: a keel. The crease makes it 75 000 times stiffer than the same paper lying flat (beam formula: 0.50 µm of sag under its weight against 37.7 mm). XPBD reaches that stiffness only when its corrections have run through the mesh many times. With too few passes it leaves the strip soft, which the authors call artificial compliance ([XPBD paper](https://matthias-research.github.io/pages/publications/XPBD.pdf)). A paper plane is stiff because of exactly such creases.

![Computing time per second of flight for the methods](figures/flexible/cost.svg)

The figure shows the prototype's estimate for the shape coordinates (0.12 s). The build measures 0.035 to 0.046 s natively ([Cost](#cost)); the figure was not redrawn.

The linear mesh model, which the shape coordinates use, passes the same tests:

| Test | Mesh edge | Result |
|---|---|---|
| Flat strip, 80 mm by 40 mm, held at one end, `D` = 2.6·10⁻⁴ N·m. Beam formula: 15.45 mm of sag, 4.98 Hz | 10 mm | 18.39 mm, 4.56 Hz |
| | 5 mm | 17.50 mm, 4.68 Hz |
| Creased strip as above. Beam formula: 0.50 µm | 6.25 mm | 0.93 of the formula |
| | 4 mm | 1.01 of the formula |
| A flap of 50 mm on a crease whose other side is held, even load. Formula of step 1: turn of the crease plus bending of a plate | 12.5 mm | 15 % too soft |
| | 4 mm | 8.5 % too soft |

The flat strip sags 13 % more than the beam formula at every mesh size we could afford. This is not an error of the mesh. A mesh of equal triangles with bending springs behaves like a plate with a Poisson ratio of 1/3 (the number that says how much a sheet narrows when it is pulled). A narrow strip of such a plate is softer than `D` by the factor `1 − 1/9`. Against the formula with `D·8/9` the mesh is 0.7 % too soft at 5 mm and 5.8 % at 10 mm.

### Size of the effect for the classic dart

The stiff dart balances at 5.02°, glides at 6.95 m/s and has a glide ratio of 2.50. The air loads of the flight model at that state were put on the mesh, and the mesh was solved as a free body: the loads bend it, and its own inertia holds against them.

![The mesh of the classic dart from above, and its bending in the glide seen from behind](figures/flexible/mesh-and-bending.png)

| State | Load | Wings turn up, loose | Wings turn up, glued |
|---|---|---|---|
| Glide, build: largest part turn | 1.0 | 5.27° | 5.02° |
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

**Compared with step 1.** The stiffness check of step 1 treats each wing as a beam that hangs from its fold line. For the glide of the dart it reports a turn of 2.44° (1.38° of it in the crease) and a sag of 2.14 mm. The prototype's mesh gave 1.0 mm with the keel held and 1.4 to 3.6 mm with the plane free. On the plain flap of the table above the two agree within 15 % (build: 8.1 % on a free flap). Step 1 cannot see the keel give way, which explains the free case. Why the mesh with a held keel was stiffer than step 1 was found in W1: the hinge lines of layers that lie 0.05 mm apart were held exactly, and held lines so close together lock each other.

**What the wing turn changes in the air forces.** The flight model itself was asked, by reshaping the dart with other wing angles:

| Wings turned up by | Lift at the state of the stiff glide | Balances at | Glide speed | Glide ratio | Roll torque per radian of sideslip |
|---|---|---|---|---|---|
| 0° | 1.000 | 5.02° | 6.95 m/s | 2.50 | 0.47 mN·m |
| 2° | 0.987 | 5.04° | 6.97 m/s | 2.49 | 0.76 mN·m |
| 5° | 0.964 | 5.08° | 7.00 m/s | 2.46 | 1.15 mN·m |
| 10° | 0.913 | 5.17° | 7.10 m/s | 2.40 | 1.70 mN·m |
| 14° | 0.863 | 5.28° | 7.18 m/s | 2.35 | 2.02 mN·m |
| 16° | 0.761 | 4.77° | 8.11 m/s | 1.99 | 1.34 mN·m |
| 30° | 0.587 | 5.27° | 8.48 m/s | 1.80 | 1.48 mN·m |

Between 14° and 16° the lift of the flight model jumps by 10 %. That is a threshold of the stiff model, not physics, see [Findings in the flight model](#findings-in-the-flight-model).

**What the two smaller parts change.** A lengthwise bend of the wings by 1° (rear half trailing edge down) raises the lift at the stiff glide by 11 % and moves the balance from 5.02° to 3.92°: the dart then glides at 7.74 m/s with a glide ratio of 2.20. A trailing edge bent up by 5.4° instead of 6° gives 4.68°, 7.21 m/s and 2.40. The trim reacts more to half a degree of lengthwise bend than to 5° of wing turn.

**Hard throws, flown.** The prototype flew the dart from 1.8 m, 10° upward, with one added coordinate: the wing angle. It followed the load with the frequency (10.5 Hz in air) and the damping of the first mode, and the air forces came from a table of flight models reshaped in steps of 5°, with 5.5° (loose) of wing turn per unit of load. The build flew the same throws with the first mode alone and with all 8 modes, loose layers (`one_mode_turns_the_wings_as_the_one_coordinate_flights_did` in `src/flex/run.rs`). Wing: the larger turn of the two wings against their fold lines.

![A throw at 20 m/s: the path of the stiff and of the flexible dart, and the wing angle over time](figures/flexible/hard-throw.svg)

The figure shows the prototype's flight with one coordinate; it was not redrawn.

| Throw speed, nose 5° above the path | Stiff: distance, top (build) | Prototype, loose: distance, wing | Build, first mode: distance, top, wing | Build, 8 modes: distance, top, wing |
|---|---|---|---|---|
| 7 m/s | 8.3 m, 2.1 m | 8.2 m, 6.2° | 8.3 m, 2.2 m, 7.1° | 8.1 m, 2.1 m, 7.8° |
| 10 m/s | 12.4 m, 3.3 m | 12.3 m, 8.7° | 12.0 m, 3.5 m, 10.8° | 12.7 m, 3.0 m, 13.9° |
| 15 m/s | 15.0 m, 6.4 m | 15.5 m, 13.3° | 12.8 m, 6.8 m, 17.5° | 17.9 m, 5.5 m, 30.4° |
| 20 m/s | 13.4 m, 9.7 m | 16.0 m, 19.5° | 9.9 m, 9.8 m, 24.3° | 21.9 m, 7.1 m, 55.2° |
| 25 m/s | 18.0 m, 12.6 m | 13.7 m, 27.1° | 3.1 m, 11.4 m, 30.6° | 27.8 m, 5.3 m, 88.6° |
| 30 m/s | hits the ceiling after 6.6 m | 21.9 m, 35.1° | −1.7 m, 11.0 m, 36.1° | folds up after 1.5 m |

The first mode alone turns the wings by 3 % to 32 % more than the prototype, and the stiff column agrees with the prototype's within 0.1 m. The distances with the first mode do not agree above 10 m/s: the build's dart loops back (negative distance at 30 m/s) where the prototype's flew further. A likely cause, not checked: the first mode of the mesh also turns the trailing edges that are bent up, by about 0.4 times the wing turn, and they move the trim; the prototype's coordinate turned the wings only. With 8 modes the wings turn about twice as far as with one, the plane climbs less high and flies further; at 25 m/s a wing passes the fold limit for less than `FOLD_TIME`, at 30 m/s for longer.

### Released crooked

Two of the three presets that roll off ([D24 and the table of the presets](README.md#the-presets-balance-speeds-and-what-a-small-error-does)) were flown the same way: released at their glide from 5 m, banked by 3°.

| Preset | Wing turn per unit of load | Bank after 1 s | Bank after 2 s | Largest bank |
|---|---|---|---|---|
| `heavy_nosed` | 0° (stiff) | 19° | 31° | 33° |
| | 3° | 13° | 17° | 28° |
| | 7° (mesh, loose) | 8° | 3° | 23° |
| `the_stable` | 0° (stiff) | 16° | lands before | 51° |
| | 3° (mesh, glued) | 20° | lands before | 53° |
| | 7° (mesh, loose) | 49° | lands before | 55° |

These are the prototype's flights; the rows "mesh, glued" used its wrong glued value, and the build did not fly these releases again (its corpus throws off by 3° are in [Measured in the build](#measured-in-the-build)). Wings that turn up calm `heavy_nosed` and do nothing for `the_stable`. For `heavy_nosed` the reshaped models show why: 8° of wing turn make its yaw torque per sideslip change sign, from −0.68 to +0.04 mN·m per radian, so the nose starts to turn into the wind. For `the_stable` it goes from −2.53 to −1.92 mN·m per radian only. `the_basic` was not flown.

### Cost

| Part | When | Measured | For |
|---|---|---|---|
| Change of the air load by the bending: one solve with the stored lattice matrix per lattice | Every 4th physics step | 0.32 s per second of flight if done every step with 2 lattices, so 0.08 s | 67 strips, 8 coordinates |
| | | 0.87 s every step, so 0.22 s | 114 strips (`front_four`) |
| Shape coordinates on the strips: turned directions, forces on the coordinates | Every stage of every step | 0.037 s per second of flight | 67 strips, 8 coordinates |
| | | 0.072 s | 67 strips, 16 coordinates |
| Factor of the stiffness matrix as a band matrix | Once per plane | 138 ms | 1734 unknowns, half width 230 |
| One solve with it | About 120 times per plane | 2.37 ms | The same |

The first two rows were measured on synthetic arithmetic of the right size, not in the flight model. The budget of the build is twice the native time ([Checks](#checks)).

**Measured in the build (W3)**, classic dart, loose, 8 coordinates, one thread, release build, throws at 5 to 20 m/s, 10° upward:

| What | Native | WebAssembly |
|---|---|---|
| Stiff flight, per second of flight | 0.029 to 0.032 s | 0.077 to 0.085 s |
| Flexible flight, on top of the stiff one, per second of flight | 0.035 to 0.046 s | 0.074 to 0.090 s |
| `FlexModel::new` | See [Checks](#checks) | 0.65 to 0.75 s |

The WebAssembly numbers come from the module built for `wasm32-unknown-unknown` and run in Node 26 (V8, the engine of Chrome), not in a browser tab; two runs, the first run's flexible flight at 5 m/s cost 0.16 s once. The renewal of the air load, one solve per piece of a lattice every 4th step, and the turned strips at every stage are not timed apart. The kept factors of the lattice matrices take memory: see [Checks](#checks).

## D46: The flexible plane is the rigid body plus a few shape coordinates

Decided: the state of a flight is the state of the rigid body as before, plus one size and one rate per mode, for at most 8 modes. The rigid body moves as in D10 and D12. The shape coordinates move by their own equation, in the same RK4 step.

```mermaid
flowchart LR
    subgraph once["Once per plane"]
        P[PlaneGeometry] --> M[Mesh of springs]
        M --> E[Modes: patterns, frequencies]
        P --> L[Flight model: six lattices]
        E --> S[Per strip and mode: how far it moves and turns]
        L --> S
    end
    subgraph step["Every physics step"]
        Q[Rigid state and shape coordinates] --> A[Air forces on the turned strips]
        A --> R[Acceleration of the rigid body]
        A --> G[Forces on the shape coordinates]
        R --> Q
        G --> Q
    end
    subgraph frame["Every frame"]
        Q --> B[Bent PlaneGeometry for the renderer]
    end
    S --> A
```

The displacement of point `i` of the mesh, in the body frame:

$$u_i(t) = \sum_{k=1}^{n} q_k(t)\,\varphi_{ik}$$

In words: every point moves by the sum of the mode patterns `φ`, each multiplied by its shape coordinate `q`. A pattern is scaled so that its largest displacement is 1, so `q` is a length in metres.

The modes are the free swings of the mesh that does not hang anywhere:

$$K\,\varphi_k = \omega_k^2\,M\,\varphi_k, \qquad \sum_i m_i\,\varphi_{ik} = 0, \qquad \sum_i m_i\,X_i \times \varphi_{ik} = 0$$

In words: `K` is the stiffness matrix of the mesh, `M` holds the masses `m` of the points, `X` are their places in the stiff shape and `ω_k` is the angular frequency of mode `k`. The two sums say that a mode moves neither the centre of mass nor turns the plane as a whole. A body frame chosen like this is called a mean-axis frame. In it the equations of the rigid body keep their form, and the bending adds no momentum of its own ([Keyes, Seiler and Schmidt 2018](https://dept.aem.umn.edu/~SeilerControl/Papers/2018/KeyesEtAl_18JA_NewtonianDevelopmentOfTheMeanAxisReferenceFrame.pdf), who use it for piloted real-time simulation).

The equation of one shape coordinate:

$$\sum_{l}\left(m_k\,\delta_{kl} + a_{kl}\right)\ddot q_l \;+\; 2\,\zeta\,m_k\,\omega_k\,\dot q_k \;+\; m_k\,\omega_k^2\,q_k \;=\; Q_k$$

In words: mass times acceleration, plus damping, plus spring force, equals the push of the air on this mode. `m_k = Σ m_i |φ_ik|²` is the mass that moves with the mode. `a_kl` is the air that has to move with it ([added mass](README.md#added-mass)), `ζ` is the damping of the paper itself and `Q_k` comes from the air forces ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)). Gravity does not appear: it pulls on every point alike, and a mode does not move the centre of mass.

The added mass of the modes uses the strip formula of the stiff plane:

$$a_{kl} = \sum_{s} \frac{\pi}{4}\,\rho\,c_s^2\,w_s\,(n_s\cdot\varphi_{sk})(n_s\cdot\varphi_{sl})$$

In words: every strip `s` with chord `c`, width `w` and normal `n` carries its air along as far as the mode moves it along its normal. `φ_sk` is the displacement of the strip in mode `k`. As built, the strips of the lattice for air from the nose are used, each by its share, and the turn of the strip about its span adds `π/128 ρ c⁴ w (ψ_sk·s)(ψ_sl·s)`, the second term of the strip formula. For the first mode of the dart (loose) this air is 66 % of the mode's own mass and lowers the frequency from 12.5 to 9.7 Hz (W3; the prototype had 37 % and 12.3 to 10.5 Hz).

**What is neglected.** The turning of the plane acts on the shape (a spinning plane stretches outward) and the shape changes the moments of inertia. Both are second order: at 10 rad/s of spin against 77 rad/s of the lowest mode the first is 2 %. The added mass that couples the rigid motion to the modes is left out too.

**Which modes are kept.** The lowest modes below 250 Hz, at most 8. A plane so stiff that no mode lies below 250 Hz has no shape coordinates and flies exactly as the stiff plane, through the same code. This is the limit of infinite stiffness. The cap also keeps the integrator honest: RK4 at 0.5 ms keeps a free swing stable up to 900 Hz, and at 88 Hz it shrinks the swing by 0.6 % per second and gets the frequency right within 0.005 % (computed from the amplification factor of RK4).

**Rejected.**

| Alternative | Why not |
|---|---|
| Explicit integration of the mesh | Steps of 1 to 10 µs, 50 to 500 per physics step |
| XPBD on the mesh | 0.72 s per second of flight and substep. With 16 substeps (11.4 s) a keel is still 113 times too soft |
| Implicit step on the mesh | 4.73 s per second of flight with a matrix that is never renewed. Large turns need a renewed matrix: 281 s |
| Projective dynamics ([Bouaziz et al. 2014](https://users.cs.utah.edu/~ladislav/bouaziz14projective/bouaziz14projective.pdf)) | Not prototyped. It solves one prefactored system per iteration, so it costs at least the 4.73 s of the implicit step with a kept matrix |
| The shape as an equilibrium at each step, without dynamics | The shape does not follow the load at once: the air damps the modes so that they settle in 10 to 30 ms, as long as the release itself. An equilibrium also needs the same modes or a full solve per step |
| Springs at the fold lines only, panels rigid | Misses the lengthwise bend of the wings, which moves the trim most, and the keel giving way, which is four fifths of the wing turn of the dart |

**The step.** One physics step of a flexible plane:

1. Every 4th step, renew the change of the air load by the bending ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)): with the shape and the motion at the start of the step, solve each lattice in use once and store, per strip, the difference between the load of the bent and of the stiff shape.
2. For each of the four stages of RK4, from the state of the stage:
   1. Turn the normal and the upstream direction of every strip by the rotation that the shape coordinates give it, and add the speed of the strip from the rates of the shape coordinates to its air speed.
   2. Work out the attached load of each strip as today, add the stored change of step 1, work out the separated load with the turned strip, and blend the two as today.
   3. Sum the strip loads to the force and torque on the body, as today, and to the push `Q_k` on each shape coordinate.
   4. Solve the rigid body for its acceleration as today, and the shape coordinates for theirs with the constant matrix `m_k δ_kl + a_kl`, which is inverted once per flight (it depends on the density of the air).
3. Combine the four stages as today. The energy guard counts the energy of the shape as well.
4. Test for folding up ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)).

A flight starts with all shape coordinates and rates at zero: the hand holds the plane in its stiff shape.

## D47: The structure is a mesh of springs that is solved once per plane

Decided: the bar-and-hinge mesh that D17 planned is built, with the stiffness values of step 1, but it is not integrated in flight. It is linearised about the stiff shape and solved once for its modes.

**Points and triangles.** Every panel of the `PlaneGeometry` is cut into triangles with an edge of about 12 mm. Points on the edge of a panel are shared with the panel that the paper continues into, so the mesh is one sheet, as the paper is. Which panels are joined along which edge follows from the paper coordinates of the panels: the stiffness check already finds these joints (`structure/joints.rs`), and the mesh uses the same code. Every point has three unknowns, its displacement. The dart has 578 points.

**Mass.** Every triangle gives a third of its mass, grammage times area, to each of its corners. The mass, the centre of mass and the moments of inertia of the mesh must match those of the `FlightModel`.

**Energy.** The mesh stores energy in four ways:

$$E = E_\text{stretch} + E_\text{bend} + E_\text{crease} + E_\text{tie}$$

Stretching, per triangle `T` with area `A_T` and the strain `ε` of its plane:

$$E_\text{stretch} = \sum_T \tfrac12\,A_T\,\varepsilon_T^{\mathsf T}\,C\,\varepsilon_T, \qquad C = \frac{E\,t}{1-\nu^2}\begin{pmatrix}1 & \nu & 0\cr \nu & 1 & 0\cr 0 & 0 & \tfrac{1-\nu}{2}\end{pmatrix}$$

In words: a triangle resists being stretched or sheared in its plane, with the modulus `E`, the thickness `t` and the Poisson ratio `ν` of the paper. This is what makes a creased strip stiff: its walls would have to stretch to let it bend.

Bending, per inner edge `e` between two triangles of one panel:

$$E_\text{bend} = \sum_e \tfrac12\,k_e\,(\theta_e - \bar\theta_e)^2, \qquad k_e = \frac{D(e)\,|e|^2}{A_1 + A_2}$$

In words: the two triangles at an edge form a hinge. `θ` is the angle between them, `θ̄` the angle in the stiff shape (flat inside a panel), `|e|` the length of the edge and `A₁`, `A₂` the areas of the two triangles. This is the hinge energy of discrete shells ([Grinspun et al. 2003](https://www.cs.columbia.edu/cg/pdfs/10_ds.pdf)). The paper is stiffer along its fibres, so `D` depends on the direction of the edge:

$$D(e) = D_\text{MD}\,\sin^2\gamma + D_\text{CD}\,\cos^2\gamma$$

In words: `γ` is the angle between the edge and the fibre direction on the sheet. A hinge along the fibres bends the paper across them and gets the smaller stiffness `D_CD`.

Creases, per edge on a fold line or a bend line:

$$E_\text{crease} = \sum_e \tfrac12\,k^{c}_e\,(\theta_e - \bar\theta_e)^2, \qquad \frac{1}{k^{c}_e} = \frac{1}{k_e} + \frac{1}{\kappa\,|e|}$$

In words: at a crease the hinge of the paper and the crease act one behind the other, so their softnesses add (as in the bar-and-hinge model of Filipov et al. 2017, see [research 07, creases](../research/07-paper-structure.md#creases)). The rest angle `θ̄` is the angle that shaping set.

Ties, per point that lies on another layer within 1 mm:

$$E_\text{tie} = \sum_{(a,b)} \tfrac12\,k_t\,\big((u_a - u_b)\cdot n\big)^2$$

In words: a point `a` and the place `b` under it on the next layer keep their distance along the normal `n` of the layers. They may slide along each other: this is "layers loose". For "layers glued" the tie holds in all three directions. The prototype used `k_t` = 1000 N/m per tie and 313 ties on the dart. They carry 4 % of the energy of the first mode.

**Linear about the stiff shape.** The stiffness matrix `K` is the second derivative of `E` with respect to the displacements at the stiff shape. It is built once. The price: the model is exact for small bending only. A wing that turns about its fold line by 30° is still described well, because that motion is a rotation and the air forces use the rotation exactly ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)). A panel that curls is not.

**Contact between layers** is left out. The ties stand in for it in both directions.

**Damping of the paper.** `ζ` = 0.03. The loss factor of paper, the measure of how much of a swing turns into heat, is 0.05 to 0.06 at 100 Hz for sheets of pine fibre (second hand via [Czibula et al. 2020](https://arxiv.org/pdf/2012.02977), **unverified**, and not for copy paper). The damping ratio is half the loss factor. The value matters little: the air damps the modes 15 times more strongly in the glide of the dart.

**Paper values.** All from [research 07](../research/07-paper-structure.md#material-data-for-copy-paper) and the `StiffnessParams` of step 1, for copy paper of 80 g/m² and 0.1 mm:

| Value | Number | Source and state |
|---|---|---|
| `D_MD`, bending stiffness along the fibres | 3.7·10⁻⁴ N·m | Research 07, converted from data sheets. No direct measurement in N·m was found for 80 g/m² paper. **Not confirmed independently** |
| `D_CD`, across the fibres | 1.8·10⁻⁴ N·m | The same |
| `E·t`, stretching stiffness | 4·10⁵ N/m | From `E` about 4 GPa. Measured on copy paper of 65 g/m² and 85 µm: 6.6 GPa along and 2.6 GPa across the fibres ([J. JSEM 2009](https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf)). The bending of the plane depends little on it |
| `ν`, Poisson ratio | 0.3 | The same paper: 0.378 and 0.129 for the two directions |
| `κ`, crease stiffness | 0.015 N, range 0.01 to 0.05 N | Research 07. A second measurement gives 0.047 ± 0.011 N for a perforated crease in paper of 150 g/m² ([arXiv 2008.07421](https://arxiv.org/pdf/2008.07421), appendix 2). The dart's first mode has 60 % of its energy in creases, so this is the value the result depends on most |
| Rest angle of a crease | The angle set by shaping | [Crease springs](../folding/README.md#crease-springs). No measurement of rest angles of paper folds that were opened again was found |
| Grammage | From `Paper` | 80 g/m² for `Paper::A4_80` |

**Rejected.**

| Alternative | Why not |
|---|---|
| Bars that keep their length, as D17 planned, instead of triangles that resist stretching | A bar mesh has no defined Poisson ratio and its shear stiffness depends on the mesh. The triangles cost the same once per plane |
| A bending energy without mesh dependence (mid-edge normals, [Grinspun et al. 2006](https://cragl.cs.gmu.edu/midedge/midedge.pdf)) | More unknowns. The hinge mesh is within 6 % at a mesh edge of 10 mm on the flat strip, and the paper values are known within a factor of two only |
| Contact between layers with separation | Needs a nonlinear solve in flight. The ties keep the model linear |
| A value between loose and glued for the layers | No measurement to set it from. See [open decisions](#open-decisions) |

## D48: The air sees the bent plane through turned strips on the fixed lattice

Decided: the six lattices of the flight model keep their place and their matrices. Bending changes two things in them: the direction of every strip, and the speed of every strip. The lattice is not built anew in flight.

Every strip `s` gets, per mode `k`, a displacement `φ_sk` and a rotation vector `ψ_sk`: the motion of the paper under the strip, fitted as a rigid motion to the mesh points there. In flight the rotation of the strip is

$$\Psi_s = \sum_k q_k\,\psi_{sk}, \qquad n_s' = R(\Psi_s)\,n_s$$

In words: the shape coordinates turn the strip by the rotation vector `Ψ`, and `R(Ψ)` is the exact rotation about that vector, not its first-order form. The normal `n`, the upstream direction and the normals of the strip's vortices all turn with it.

The condition that no air flows through the paper then reads, at the control point `i` of each vortex:

$$\sum_j A_{ij}\,\Gamma_j = -\,n_i'\cdot\Big(v_\text{air} - \omega\times r_i - \sum_k \dot q_k\,\varphi_{ik}\Big)$$

In words: `A` is the matrix of the lattice as it is, `Γ` are the strengths of the vortices, and the bracket is the air speed that the paper at `r_i` meets: the air, minus the motion of the rigid body, minus the motion of the paper by bending. The last term is what damps the modes.

The force on a piece `l` of a vortex keeps its form, with the turned normal:

$$f = \rho\,\Gamma\,\big(u\cdot(l\times n')\big)\,n'$$

In words: the Kutta–Joukowski force of D11, of which the part along the normal of the paper is kept, now along the normal of the bent paper. `u` is the air speed at the piece.

The push on a shape coordinate is the work of the strip loads on the mode:

$$Q_k = \sum_s \big(F_s\cdot\varphi_{sk} + T_s\cdot\psi_{sk}\big)$$

In words: the force `F_s` of each strip pushes along the displacement of the mode there, and its torque `T_s` about the strip's centre turns with the rotation of the mode.

**How it is evaluated.** The load of the stiff shape is the stored quadratic form of each strip, at every stage, as today. The change by the bending needs the vortex strengths for the turned normals, which is one solve with the stored factors of the lattice matrix. It is done every 4th physics step for the lattices in use, and the difference to the stiff load is held until the next time. Two milliseconds are short against the fastest mode kept and against every motion of the rigid body. The separated flow of the plate model is local to a strip and uses the turned strip at every stage.

**Why this holds for large wing turns.** A wing that turns up loses lift with the square of the angle, which a first-order coupling would miss. The exact rotation of the normals keeps it. Checked on the dart: the fixed lattice with all wing normals turned, against the plane reshaped with that wing angle.

| Wing turn | Lift, reshaped | Lift, turned normals | Roll per sideslip, reshaped | Turned normals |
|---|---|---|---|---|
| 2° | 0.987 | 0.994 | 0.75 mN·m | 0.83 mN·m |
| 5° | 0.964 | 0.977 | 1.14 mN·m | 1.35 mN·m |
| 10° | 0.913 | 0.930 | 1.69 mN·m | 2.05 mN·m |
| 14° | 0.834 | 0.878 | 1.73 mN·m | 2.44 mN·m |
| 20° | 0.718 | 0.778 | 1.51 mN·m | 2.72 mN·m |
| 30° | 0.587 | 0.577 | 1.47 mN·m | 2.22 mN·m |

Measured in the build (W2, `turned_normals_lift_as_the_reshaped_wings_do` in `aero.rs`), at the trim of the stiff dart, 5.02° and 6.95 m/s; lift as a share of the level wings; roll torque per radian of sideslip, in the sign of the table above. The lift agrees within 2 % up to 10° (the row of [Checks](#checks)), 5 % at 14°, 8 % at 20° and 2 % at 30°. The reshaped dart crosses the threshold of the flight model between 10° and 14° ([Findings in the flight model](#findings-in-the-flight-model)) in this build, not between 14° and 16° as in the prototype, which makes the 14° and 20° rows differ more. The roll torque per sideslip is 13 % to 21 % too large up to 10°, because the wings stay where they were and only their direction turns. The prototype's table had 0.968, 0.919, 0.869 and 0.610 for the lift with turned normals; it turned the pieces `l` of the vortices with the paper, which gives 0.940 at 10° in the build. The build keeps `l` where it was, as the formula above says. The balance with turned normals was not measured in the build.

**Rejected.**

| Alternative | Why not |
|---|---|
| Build the flight model anew from the bent shape | 10 to 30 ms per build. And the stiff model has thresholds: reshaping the dart from 14° to 16° of wing turn makes its lift jump by 10 %. A plane bending through such a threshold would jerk |
| A table of flight models over the shape | Works for one coordinate (it is how the flights above were made), not for 8 |
| First-order change of the strip loads per mode | Misses the loss of lift with the square of the wing turn, which is what limits the bending in a hard throw |
| Solve the lattice at every stage | 0.32 s per second of flight for the dart, 0.87 s for `front_four`, four times the chosen cost |

**As built (W3).** Every strip turns and moves with the rigid motion that fits the mesh under it best, and the vortices of the strip turn and move with it, as decided. A strip runs along the chord, so a crease that crosses it, such as the trailing edge of the dart that is bent up by 6°, is not seen by the air: the tab turns the whole strip by a part of its turn. Two finer couplings were tried on the classic dart and dropped:

| Each vortex moves with | Push of the glide load on the first mode, against the mesh | Throw at 15 m/s with 8 modes |
|---|---|---|
| The strip (built) | 0.89 | Lands after 17.9 m; the air damps every mode |
| A motion fitted to the paper under the vortex, a quarter of the chord | Not measured | The mode at 42 Hz diverges, a part turns by 140° |
| The panel under the vortex | 1.00 | The air damps the mode at 42 Hz negatively, by twice the paper's own damping; a part turns by 78° |

The mesh column spreads the surface loads of the flight model over the mesh as step 1 does (linear pressure per surface); it is a reference, not the truth. The cause of the negative damping with the panel motion is not known. A quasi-steady lattice has no lag of the wake, so it may pump energy into a twisting mode, which an unsteady model would not, but this was not checked.

No source was found that describes this coupling for a vortex lattice with stored load forms. The form above is our own derivation from the boundary condition, **unverified** against literature. Tools that couple a lattice to a structure exist ([ASWING](https://web.mit.edu/drela/Public/web/aswing/), [SHARPy](https://ic-sharpy.readthedocs.io/en/main/index.html), [OpenAeroStruct](https://mdolab-openaerostruct.readthedocs-hosted.com/en/latest/)); their pages do not state the coupling in a form we could compare.

## D49: Folded up is a state that the bending reaches

Decided: a flexible flight ends as `Ending::FoldedUp` when a part of the plane has turned further than the fold limit against the paper on the other side of its fold line, for longer than `FOLD_TIME` (0.04 s). The parts are those of the stiffness check (`Structure::parts`). Their turn comes from the shape coordinates. The quasi-static check of D21 is not run on a flexible flight.

For the flexible plane the fold limit is 45° (`flex::FOLD_LIMIT`). In D21 the limit of 30° marks where the beam formulas of step 1 stop to hold. Here the wing turn is modelled with its relief: the loose dart reaches 19.5° at 20 m/s and 35° at 30 m/s and comes back. Beyond 45° the linear structure and the fixed lattice are both far from true (the balance of the dart is off by 2° at 30° already), so the flight ends there, as D21 ends it, without simulating the crumpled paper.

**As built (W3).** The flights of the build bend more than the prototype's one coordinate did, and the limit is reached in ordinary throws. With 8 modes the loose dart thrown at 30 m/s folds up 0.053 s after the release, and at 20 m/s a part turns by 55° for less than `FOLD_TIME` and the dart lands. Of the corpus throws (5, 10 and 15 m/s, 10° upward, clean and 3° off), the flexible presets fold up in seven: `nakamura_lock` and `the_stable` at 15 m/s, clean and off, and `the_basic` at 10 m/s off and at 15 m/s clean and off. Thrown clean at 20 m/s, `heavy_nosed`, `nakamura_lock`, `the_stable` and `the_basic` fold up ([the table of the presets](#measured-in-the-build)). All but one within 0.05 to 0.11 s of the release (`the_basic` at 10 m/s off: 0.34 s): a part that reaches the limit does so while the release load is largest. The turns at which these flights end (110° to 170°) are far outside the linear model; they say only that the limit was passed. Whether 45° is the right limit, and whether the release in the stiff shape (D46) is too hard a start, is open.

`Structure` and its report stay. They answer a different question in the workshop: which part is the soft one, and from which speed.

## Contracts

The existing types stay: `PlaneGeometry`, `FlightModel`, `Simulation`, `RigidState`, `Structure`, `StiffnessParams`, `Ending`, `FoldUp`. `Simulation::new` keeps its meaning: a stiff plane.

**`paper-fold` and `PlaneGeometry`: nothing is added.** The mesh needs, per panel, its outline, its paper coordinates and its place in the stack, which `Panel` has. Which panels are joined follows from the paper coordinates. The rest angle of every crease is its angle in the `PlaneGeometry`. One thing is missing and stays missing in the first build: whether a line between two panels was pressed flat (a fold) or only bent (the bend lines of `Shape::bends`). Both count as creases with the stiffness `κ`, as in step 1. If the two are to differ, `PlaneGeometry` has to carry the kind of each joint, see [open decisions](#open-decisions).

**`paper-flight`, new module `flex`:**

```rust
/// The modes of one plane. Built once, immutable, cheap to share behind an `Arc`.
pub struct FlexModel { /* private */ }

impl FlexModel {
    /// `structure` holds the flight model and the stiffness values of `plane`;
    /// it is kept, so the three cannot be mixed up later.
    pub fn new(plane: &PlaneGeometry, structure: Structure, layers: Layers) -> Result<FlexModel, FlexError>;
    pub fn structure(&self) -> &Structure;
    /// 0 to `MAX_SHAPE_COORDINATES`. Zero: the plane is stiff and flies as `Simulation::new` flies it.
    pub fn coordinates(&self) -> usize;
    /// Frequency of each mode in still air, Hz, ascending, all below `MODE_CAP`.
    pub fn frequencies(&self) -> Vec<f64>;
    /// The shape with no bending.
    pub fn at_rest(&self) -> Shape;
    /// The plane bent by `shape`, in the plane frame of the stiff plane (the frame of the
    /// `PlaneGeometry` it was built from): the same panels in the same order, each moved
    /// as a flat piece. Every panel keeps the invariants of `Panel`.
    pub fn bent(&self, shape: &Shape) -> PlaneGeometry;
    /// How far each part of `structure().parts()` has turned against the paper
    /// across its fold line: a rotation vector, radians, body frame.
    pub fn part_turns(&self, shape: &Shape) -> Vec<DVec3>;
}

/// How the layers of a stack hold together.
pub enum Layers { Loose, Glued }

/// The sizes of the modes of one `FlexModel`, metres, and their rates, m/s.
/// Only a `FlexModel` and a `Simulation` make one, so the length always fits.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape { /* private: sizes and rates, one each per mode */ }

impl Shape {
    pub fn sizes(&self) -> &[f64];
    pub fn rates(&self) -> &[f64];
}

pub enum FlexError {
    /// A panel is too small or too thin to cut into triangles.
    Mesh { panel: usize },
    /// The mass or the centre of mass of the mesh differs from the flight model's.
    MassMismatch,
    /// The mesh can move in some way other than as a whole without storing
    /// energy, at mesh point `point`: a mechanism, which has no modes.
    Mechanism { point: usize },
}

pub const MAX_SHAPE_COORDINATES: usize = 8;
/// Hz. Modes above are dropped.
pub const MODE_CAP: f64 = 250.0;
/// A part that has turned further than this for `FOLD_TIME` has folded up (D49). 45°.
pub const FOLD_LIMIT: Angle = Angle::from_degrees(45.0);
/// The change of the air load by the bending is renewed every this many physics steps.
pub const FLEX_AIR_EVERY: u32 = 4;
```

**`paper-flight`, `Simulation`:**

```rust
impl Simulation {
    /// A flight of a plane that bends. With `flex.coordinates() == 0` it is the flight of `Simulation::new`.
    pub fn flexible(flex: Arc<FlexModel>, throw: ThrowParams, environment: Environment, aero: AeroParams)
        -> Result<Simulation, SimulationError>;
    /// The bending now. `None` for a stiff flight.
    pub fn shape(&self) -> Option<&Shape>;
    /// Advances one step. A flexible flight can end by folding up.
    pub fn advance(&mut self) -> Option<Ending>;
    /// How the flight ended; `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending>;
}
```

As built (W1 to W3), three things differ from the contract planned here: `frequencies` returns a `Vec`, `bent` works in the plane frame (the frame of the `PlaneGeometry`, which the renderer takes), and `FlexError` has a third case, `Mechanism`. `Simulation::flexible` fails as `Simulation::new` fails, with a `SimulationError`: the flight model inside the `FlexModel` is built already, so a `ModelError` cannot happen there. `ending` is new.

`Simulation::step` keeps returning `Option<Landing>`, for flexible flights as well; a flexible flight that folded up returns `None` from then on. `StiffnessParams::fold_limit` keeps its meaning for the stiffness check: where the beam formulas stop to hold. The flexible flight has its own constant, `flex::FOLD_LIMIT`.

Invariants:

- A `Shape` belongs to one `FlexModel`. Its fields are private and it has no public constructor other than `FlexModel::at_rest`.
- `FlexModel::bent(&at_rest())` is the `PlaneGeometry` it was built from, within 10⁻⁹ m.
- The modes move neither the centre of mass nor the momentum of the plane: `Σ m_i φ_ik` and `Σ m_i X_i × φ_ik` are zero within 10⁻⁹ of their natural scale.

**Renderer.** Nothing new in its interface. `PlacedPlane::geometry` takes the bent `PlaneGeometry` of the frame, and `PaperMesh::follow` brings the mesh to it: the fold animation already moves panels as flat pieces and remakes the joints between them. Where two panels no longer meet exactly, because the paper bends inside them, `follow` remakes the joint in the room it has.

**App.** The throw stage builds the `FlexModel` with the airframe, flies with `Simulation::flexible`, and passes `flex.bent(sim.shape())` to the renderer every frame. A recorded flight stores the `Shape` with each sample (16 numbers). The HUD can show the largest of `part_turns`. The report, the handling values and the trim analysis keep using the stiff shape.

## Checks

Each row is a test with its number. "Prototype" is the value of the prototype where there is one; "Build" the value of the built model (W1 to W3), from the test that checks the row.

| Check | Expected | Prototype | Build |
|---|---|---|---|
| Flat strip 80 mm by 40 mm held at one end, `D` = 2.6·10⁻⁴ N·m, mesh edge 5 mm: sag under its weight | Within 2 % of 17.38 mm, the beam formula with `D·8/9` | 17.50 mm, +0.7 % | 17.34 mm, −0.2 % |
| The same, mesh edge 10 mm | Within 8 % | 18.39 mm, +5.8 % | 18.94 mm, +9.0 %. **Fails the 8 %**; the test allows 10 %. The mesh of the build lays its triangles differently; at 5 mm it converges |
| The same, first frequency, mesh edge 5 mm | Within 2 % of 4.70 Hz | 4.68 Hz | 4.703 Hz |
| Creased strip (100 mm, walls of 25 mm at 15° from the vertical), mesh edge 4 mm: sag | 0.9 to 1.1 of the beam formula | 1.01 | 1.008 |
| Flap of 50 mm on a held crease, `κ` = 0.015 N, mesh edge 4 mm: sag against the formula of step 1 | Within 10 % | +8.5 % | +5.4 % |
| The sag of step 1: the same flap, through `Structure::bending` and through the mesh | Within 15 % of each other | Not run through `Structure` | 1.081 (free flap) |
| A fold opened by a torque: the crease turns by `torque / (κ · length)` and returns to its rest angle when the torque goes | Within 5 %; back within 10⁻⁶ rad | Not measured | 7.6394° against 7.6394°; back |
| Mass, centre of mass and inertia of the mesh against the `FlightModel` | Within 10⁻⁶ relative | Mass 4.990 g on both | Exact moments within 10⁻⁶. The lumped masses of the points: inertia within 3 % (0.5 % to 1.8 %), so the test allows 3 % for them |
| 6 modes against the full mesh under the glide load of every preset: largest part turn | Within 10 % | Dart 1.00; other presets 0.97 to 1.01; `front_four` 0.87 to 0.91, see the risks | Loose 0.975 to 1.009, glued 0.990 to 1.079 (`the_champ`) |
| A plane with every stiffness times 10⁴: number of modes kept | Zero; the flight is equal to the stiff flight bit for bit | By construction | Zero; bit for bit |
| A plane with every stiffness times 25: distance of a throw at 10 m/s against the stiff plane | Within 1 % | Not measured | 12.425 m against 12.375 m, +0.4 % |
| Turned normals against the reshaped plane, dart, wing turn 10°: lift | Within 2 % | 0.919 against 0.913 | 0.930 against 0.913, 1.9 % |
| No air, no damping, one mode plucked: energy of the mode over 1 s | Never above its start; at 88 Hz at least 0.985 of it | 0.9875 (RK4 amplification factor) | Never above; 0.99926 at 55 Hz, the fastest mode of the dart |
| In air, a full flight: the energy guard of the stiff model, with the shape energy counted | Does not act more often than on the stiff flight | Not measured | Acts in no step of the dart's 6 corpus throws, stiff or flexible. A weak check |
| Halved physics step, dart thrown at 15 m/s: distance | Changes by less than 0.5 % | Not measured. The frequency of a mode at 88 Hz changes by 0.005 % | 17.8612 m against 17.8668 m, 0.03 % |
| Cost of a flexible flight on top of the stiff one, classic dart, one thread, native | At most 0.2 s per second of flight | 0.12 s from measured parts | 0.035 to 0.046 s |
| The same in the browser, WebAssembly, one thread | At most 0.4 s per second of flight | Not measured | 0.074 to 0.090 s in Node 26 (V8), not in a browser |
| `FlexModel::new`, classic dart, native | At most 0.5 s | 0.45 s from measured parts (138 ms and 120 solves of 2.37 ms) | 0.185 s |
| The same in the browser | At most 1.5 s | Not measured | 0.65 to 0.75 s in Node 26 |
| The factors of the lattice matrices, kept for the bent air (D48): memory | Not planned | | 0.13 to 0.46 MB per plane (`front_four`, largest piece 144 vortices) |
| The air damps every mode of the dart, 15 m/s, nose 5° above the path | Not planned; added after the per-panel coupling failed it (D48) | | `∂Q/∂q̇` from −0.0006 to −0.030 N·s/m |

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
| W0 Contracts (main session) | `crates/paper-flight/src/flex/mod.rs` (types and signatures only), `crates/paper-flight/src/lib.rs`, workspace `Cargo.toml`, the decision table in `docs/README.md` | Lands the types of [Contracts](#contracts) with bodies that fail. Makes `structure::joints` visible in the crate. Adds a triangulation crate if W1 is to use one (the prototype used `spade` 2) | The workspace builds |
| W1 Mesh and modes | `crates/paper-flight/src/flex/{mesh,energy,modes}.rs`, `crates/paper-flight/tests/flex_structure.rs` | Mesh from panels, stiffness matrix, band Cholesky, modes by subspace iteration, `FlexModel::new`, `bent`, `part_turns` | The structure rows of [Checks](#checks) pass |
| W2 Air on turned strips | `crates/paper-flight/src/{lattice,aero,model}.rs`, `crates/paper-flight/tests/flex_air.rs` | Keeps the factors of each lattice matrix and the vortex strengths. Evaluates the load of turned strips. No change for stiff flights | The lift row of the turned normals passes. Every existing test passes unchanged |
| W3 Flexible flight | `crates/paper-flight/src/sim.rs`, `crates/paper-flight/src/flex/run.rs`, `crates/paper-flight/tests/flex_flight.rs` | The step of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), the energy guard, folding up | The flight, energy, step and cost rows pass |
| W4 App and display | `crates/paper-app/src/throw_stage/{flight,record,hud}.rs` | Builds the `FlexModel` with the airframe, flies flexible, passes the bent geometry, records the shape | A hard throw of the dart shows its wings rise. The frame time stays in its budget |
| W5 Numbers of the presets | `crates/paper-flight/tests/corpus_flights.rs`, the preset tables of `docs/flight/README.md` (main session) | Flies every preset flexible, updates the lists and the trim table | The lists are reviewed |

W1 and W2 touch no common file and run side by side. W3 starts when both are merged.

**Risks and the way back.**

| Risk | Sign | Way back |
|---|---|---|
| The full method was never run end to end. The prototypes tested its parts: the mesh, the modes, the turned normals, and flights with one coordinate | W3 flights disagree with the one-coordinate flights of this page | W3 first reproduces the table of hard throws with one mode before it uses 8. Done: the wing turn agrees within 32 %, the distances above 10 m/s do not ([Hard throws, flown](#size-of-the-effect-for-the-classic-dart)) |
| The modes do not capture a load that acts on a small part, as on `front_four` (6 modes carry 0.24 of the bending work there) | The mode check fails for a preset | Add, per plane, the static answer of the mesh to its glide load as one more pattern |
| The change of the air load held for 4 steps disturbs a lightly damped mode | Energy of a mode grows in a flight | Renew every 2nd step (cost times two) or drop the modes above 60 Hz. In W3 a mode grew with a finer coupling of the vortices, not with the hold: renewing every step changed nothing (D48, as built) |
| The browser is slower than twice native | The cost row fails in WebAssembly | Fewer coordinates (4 give 0.98 of the bending work of the loose dart), or renew the air load every 8th step |
| The mesh disagrees with step 1 on the presets by a factor of two | Players see a report that says "stiff" and wings that bend | Keep both, and state the range. Find the cause in W1 with the keel held |
| Mesh building fails on thin slivers of panels | `FlexError::Mesh` on a corpus plane | Fly that plane stiff. `Simulation::new` stays |

The flexible plane is switched on in one place, where the app calls `Simulation::flexible`. Calling `Simulation::new` there is the way back for everything.

## What changes in the flights of the presets

### Measured in the build

Every preset, loose layers, stiff against flexible, thrown as the corpus test throws it (10° upward, the nose 5° above the path, clean or 3° off in yaw and bank) and clean at 20 m/s (`table_of_the_presets` in `tests/flex_flight.rs`). Distance: of the landing point from the release along the hall; for a flight that folded up, of the place where it folded. Class: of `FlightReport`. Largest part turn: of any part against its fold line; above 45° the flight folds up if the turn lasts 0.04 s.

| Preset | Throw | Stiff: distance, time, class | Flexible: distance, time, class | Largest part turn |
|---|---|---|---|---|
| `classic_dart` | 5 m/s clean | 5.2 m, 1.20 s, glide | 5.1 m, 1.17 s, glide | 5° |
| `classic_dart` | 5 m/s sloppy | 5.2 m, 1.20 s, glide | 5.1 m, 1.17 s, glide | 7° |
| `classic_dart` | 10 m/s clean | 12.4 m, 2.33 s, glide | 12.7 m, 2.25 s, glide | 14° |
| `classic_dart` | 10 m/s sloppy | 12.3 m, 2.32 s, glide | 12.6 m, 2.24 s, glide | 22° |
| `classic_dart` | 15 m/s clean | 15.0 m, 3.00 s, glide | 17.9 m, 3.04 s, glide | 30° |
| `classic_dart` | 15 m/s sloppy | 15.0 m, 3.00 s, glide | 17.7 m, 3.04 s, turned away right 17° | 46° |
| `classic_dart` | 20 m/s clean | 13.4 m, 3.32 s, stall and recovery | 21.9 m, 3.52 s, turned away right 21° | 55° |
| `front_four` | 5 m/s clean | 5.9 m, 2.65 s, 2 stalls | 5.8 m, 2.65 s, 2 stalls | 3° |
| `front_four` | 5 m/s sloppy | 4.8 m, 2.68 s, 2 stalls | 3.7 m, 2.68 s, 2 stalls | 3° |
| `front_four` | 10 m/s clean | -2.0 m, 2.24 s, stall and recovery | -2.0 m, 2.23 s, stall and recovery | 6° |
| `front_four` | 10 m/s sloppy | 5.0 m, 6.18 s, turned away right 316° | 11.5 m, 6.33 s, stall and recovery | 6° |
| `front_four` | 15 m/s clean | 21.7 m, 10.50 s, tumble (1) | 18.0 m, 10.36 s, tumble (1) | 7° |
| `front_four` | 15 m/s sloppy | 16.1 m, 9.36 s, rolled over right | 14.6 m, 10.23 s, rolled over right | 9° |
| `front_four` | 20 m/s clean | 19.1 m, 9.89 s, tumble (1) | -2.0 m, 1.93 s, stall and recovery | 11° |
| `heavy_nosed` | 5 m/s clean | 5.5 m, 1.29 s, glide | 5.4 m, 1.24 s, glide | 8° |
| `heavy_nosed` | 5 m/s sloppy | 5.4 m, 1.26 s, glide | 5.2 m, 1.20 s, glide | 9° |
| `heavy_nosed` | 10 m/s clean | 11.0 m, 2.44 s, glide | 11.9 m, 2.40 s, glide | 30° |
| `heavy_nosed` | 10 m/s sloppy | 11.2 m, 2.39 s, turned away right 29° | 12.3 m, 2.23 s, turned away right 20° | 34° |
| `heavy_nosed` | 15 m/s clean | 7.2 m, 2.73 s, stall and recovery | 17.1 m, 2.93 s, glide | 78° |
| `heavy_nosed` | 15 m/s sloppy | 11.4 m, 3.27 s, rolled over right | 18.1 m, 2.66 s, rolled over left | 93° |
| `heavy_nosed` | 20 m/s clean | 16.2 m, 4.82 s, loop (1) | 1.0 m, 0.06 s, folded up (part 1) | 123° |
| `nakamura_lock` | 5 m/s clean | 6.1 m, 1.50 s, glide | 5.9 m, 1.41 s, glide | 9° |
| `nakamura_lock` | 5 m/s sloppy | 6.1 m, 1.50 s, glide | 5.8 m, 1.41 s, glide | 10° |
| `nakamura_lock` | 10 m/s clean | 10.7 m, 2.52 s, glide | 13.0 m, 2.40 s, glide | 59° |
| `nakamura_lock` | 10 m/s sloppy | 10.8 m, 2.54 s, glide | 12.9 m, 2.39 s, glide | 60° |
| `nakamura_lock` | 15 m/s clean | 7.6 m, 2.73 s, stall and recovery | 1.5 m, 0.11 s, folded up (part 2) | 140° |
| `nakamura_lock` | 15 m/s sloppy | 8.3 m, 2.78 s, stall and recovery | 1.5 m, 0.11 s, folded up (part 2) | 139° |
| `nakamura_lock` | 20 m/s clean | 19.6 m, 5.37 s, loop (1) | 1.0 m, 0.06 s, folded up (part 1) | 162° |
| `suzanne` | 5 m/s clean | 5.1 m, 1.12 s, glide | 5.0 m, 1.11 s, glide | 4° |
| `suzanne` | 5 m/s sloppy | 5.1 m, 1.12 s, glide | 5.0 m, 1.11 s, glide | 5° |
| `suzanne` | 10 m/s clean | 13.5 m, 2.39 s, glide | 13.7 m, 2.36 s, glide | 12° |
| `suzanne` | 10 m/s sloppy | 13.5 m, 2.39 s, glide | 13.6 m, 2.35 s, glide | 17° |
| `suzanne` | 15 m/s clean | 15.8 m, 3.08 s, glide | 16.9 m, 3.13 s, glide | 24° |
| `suzanne` | 15 m/s sloppy | 15.8 m, 3.08 s, glide | 16.7 m, 3.13 s, turned away right 23° | 34° |
| `suzanne` | 20 m/s clean | 9.5 m, 3.38 s, stall and recovery | 17.2 m, 3.56 s, stall and recovery | 48° |
| `the_basic` | 5 m/s clean | 5.2 m, 1.85 s, glide | 5.3 m, 1.85 s, glide | 16° |
| `the_basic` | 5 m/s sloppy | 3.9 m, 1.79 s, turned away right 92° | 4.7 m, 1.79 s, turned away right 35° | 20° |
| `the_basic` | 10 m/s clean | 4.2 m, 0.74 s, dive | 4.7 m, 0.82 s, turned away left 72° | 69° |
| `the_basic` | 10 m/s sloppy | 3.4 m, 0.92 s, rolled over right | 2.6 m, 0.34 s, folded up (part 2) | 72° |
| `the_basic` | 15 m/s clean | 3.2 m, 0.42 s, dive | 1.0 m, 0.07 s, folded up (part 2) | 83° |
| `the_basic` | 15 m/s sloppy | 2.4 m, 0.70 s, rolled over right | 0.9 m, 0.07 s, folded up (part 2) | 104° |
| `the_basic` | 20 m/s clean | 3.1 m, 0.31 s, dive | 1.2 m, 0.06 s, folded up (part 0) | 122° |
| `the_champ` | 5 m/s clean | 7.1 m, 1.99 s, glide | 7.0 m, 1.94 s, glide | 6° |
| `the_champ` | 5 m/s sloppy | 7.1 m, 1.99 s, glide | 6.9 m, 1.92 s, glide | 7° |
| `the_champ` | 10 m/s clean | 9.8 m, 2.54 s, stall and recovery | 12.2 m, 2.86 s, glide | 20° |
| `the_champ` | 10 m/s sloppy | 11.9 m, 2.85 s, glide | 14.9 m, 3.24 s, glide | 20° |
| `the_champ` | 15 m/s clean | 8.3 m, 2.80 s, stall and recovery | 16.9 m, 3.40 s, stall and recovery | 36° |
| `the_champ` | 15 m/s sloppy | 12.1 m, 3.89 s, rolled over right | 27.0 m, 4.72 s, rolled over left | 37° |
| `the_champ` | 20 m/s clean | 31.1 m, 7.27 s, tumble (1) | 32.7 m, 5.25 s, rolled over right | 51° |
| `the_stable` | 5 m/s clean | 5.6 m, 1.34 s, glide | 5.4 m, 1.28 s, glide | 10° |
| `the_stable` | 5 m/s sloppy | 3.9 m, 1.09 s, rolled over left | 3.8 m, 1.04 s, rolled over left | 18° |
| `the_stable` | 10 m/s clean | 10.2 m, 2.41 s, glide | 8.8 m, 1.96 s, rolled over right | 41° |
| `the_stable` | 10 m/s sloppy | 5.4 m, 1.05 s, rolled over right | 4.5 m, 1.06 s, rolled over right | 46° |
| `the_stable` | 15 m/s clean | 15.1 m, 3.88 s, loop (1) | 0.8 m, 0.06 s, folded up (part 1) | 113° |
| `the_stable` | 15 m/s sloppy | 6.4 m, 1.11 s, rolled over right | 0.8 m, 0.06 s, folded up (part 2) | 117° |
| `the_stable` | 20 m/s clean | 1.8 m, 2.63 s, loop (1) | 0.9 m, 0.05 s, folded up (part 2) | 167° |

The flexible presets are not retrimmed (W5). Two things stand out: the glides at 5 m/s change by 0.1 to 0.2 m, while throws at 15 m/s change by metres and fold up `nakamura_lock`, `the_stable` and `the_basic`; and the flexible dart flies further at 15 and 20 m/s, because it climbs less steeply and does not stall.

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

The glued numbers of this table have the error of the prototype's ties. The build's flights are in [Measured in the build](#measured-in-the-build) and [Hard throws, flown](#size-of-the-effect-for-the-classic-dart).

For the other presets, the turn in the glide (the build's mesh under the glide load at 5° angle of attack, largest part turn; `six_modes_carry_the_turn_of_every_part_in_the_glide_of_every_preset`) and the prototype's wing turn in a throw at 15 m/s with the nose 5° above the path (linear, without relief, wrong for glued):

| Preset | Glide, loose (build) | Glide, glued (build) | Throw at 15 m/s, loose (prototype) |
|---|---|---|---|
| `the_champ` | 4.5° | 3.7° | 69° |
| `nakamura_lock` | 6.0° | 5.7° | 45° |
| `the_stable` | 6.8° | 6.5° | 37° |
| `heavy_nosed` | 6.7° | 6.3° | 32° |
| `suzanne` | 4.3° | 4.1° | 28° |
| `classic_dart` | 5.3° | 5.0° | 25° |
| `the_basic` | 9.4° | 9.5° | No balance in the prototype's search |
| `front_four` | 1.3° | 1.2° | −11° |

The build reports the size of the turn, not its sign. The prototype's glide column (7.5° for `the_champ` and down to −0.8° for `front_four`) measured the wing alone; the build takes the largest turn of any part, so the two columns are not the same quantity.

Every preset was trimmed as a stiff plane. With 3° to 7° more wing angle and a lengthwise bend, their balance and speeds move, by amounts like those of the dart. The bends of the presets may need new angles (W5).

### What bending cannot explain

- **The glide ratio.** The model gives 2.5 to 4.2, real planes about 5. Bending lowers the glide ratio of the dart by 6 % to 10 % (estimate). It moves the model away from the measurements, not toward them. The cause of the gap is not in the stiffness.
- **Short flights at ordinary throw speeds.** At 7 to 10 m/s the bending changes the distance of the dart by 0.2 to 0.3 m (build, 8 modes). Only throws from 15 m/s on change by metres.
- **`the_stable` rolling off.** Wings that turn up by 3° or 7° per unit of load do not slow it. The cause named in the flight page stands: its nose turns away from the wind.
- **`heavy_nosed` rolling off** is slowed a lot (bank after 2 s: 3° to 17° instead of 31°). Here bending is a real part of the answer, if real planes bend as the mesh says.

No measurement of a real paper plane bending in flight was found: nothing on wing angles in the hand against in the air, nothing on a trailing edge pressed flat. Studies treat the plane as rigid ([a CFD study of a dart](https://jurnalmekanikal.utm.my/index.php/jurnalmekanikal/article/view/550)) or use thin plastic plates ([Li et al. 2022, as reported by the NSF](https://www.nsf.gov/science-matters/cool-science-paper-airplanes-insect-wings-future-tiny-drones)). What exists is advice from people who throw them: a wing of high aspect ratio "could not withstand the launch forces" (on Blackburn's record plane, [Symscape](https://www.symscape.com/blog/paper-airplanes.html)), and a plane whose wings are not stiff enough dies in the last third of its flight (Collins, [Popular Science](https://www.popsci.com/how-to-make-best-paper-airplane/)). So every number on this page about how much a plane bends is a prediction of the model, not checked against a plane.

### Findings in the flight model

Found while measuring, not part of this design:

- **The lift jumps when the wing angle passes a threshold.** Reshaping the wings in small steps changes the lift at a fixed state smoothly, then by 10 % to 22 % at once: `classic_dart` between 14° and 16° of added wing angle (0.863 to 0.761; in the build of December 2026 the dart's step lies between 10° and 14°, 0.913 to 0.834, measured in steps of 2° to 6° only), `the_stable` between 10° and 14° (0.904 to 0.734), `heavy_nosed` between 8° and 10° (0.926 to 0.701). A candidate is the 30° rule of [D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface). The player meets it when a shaping slider crosses the threshold.
- **Step 1 and the mesh differ by a factor of two** on the wing turn of the dart in its glide (2.44° against 1.1° with the keel held and 5.4° with the plane free, both loose, prototype). The held keel was too stiff in the prototype because held hinge lines 0.05 mm apart lock each other (W1).

## Open decisions

State on 2026-12-10: the build starts with the pick of every row. Each is one constant or one call and can change later. The measurement in the last row is asked of the owner; its result decides between loose and glued layers and checks `κ`.

| Decision | Options | Pick |
|---|---|---|
| How the layers of a stack hold together | **Loose**: the layers slide. **Glued**: one thick sheet. A number between | Loose. Nothing glues the layers of a plane without tape, and where a fold joins them the mesh joins them already. The prototype said glued halves every bending number; in the build glued is only a little stiffer (dart: 5.0° against 5.3° in the glide, 12.9 Hz against 12.5 Hz), so this decision matters little |
| The fold limit of a flexible flight | 30° as in D21. **45°**. No limit | 45°. With 30° the loose dart would end its flight in a throw at 30 m/s (35° of wing turn), although its wings come back by themselves. Without a limit the model runs where it is wrong |
| What the display shows | **Panels moved as flat pieces** through the existing `follow`. A curved mesh of the paper | Flat pieces. No change in the renderer, and most of the bending is turning about fold lines: 60 % of the energy of the dart's first mode is in creases |
| Whether the app flies flexible by default | **Yes, for every flight.** A switch in the settings. Off until the presets are retrimmed | Yes, once W5 has retrimmed the presets. A switch doubles the flights to test |
| Bend lines against folds | **Both are creases with `κ`**. A bend line is stiffer, which needs the kind of each joint in `PlaneGeometry` | Both the same, until a measurement says otherwise. The trim depends on it: the bent-up edge of the dart is pressed flat by 0.2° in the glide and 1.6° at 20 m/s |
| Report and handling values | **On the stiff shape**. On the shape bent as in the glide | Stiff shape, with the difference named in the report's limits. The second needs a fixed point of bending and trim |
| A measurement to settle loose against glued | Hold a folded dart by its keel, load a wing tip with a known weight, measure how far it sinks | Worth ten minutes, now mostly to check `κ`, the value the model depends on most: loose and glued lie close together in the build |

## Sources

Read for this page, beyond research 07. "Unverified" marks what was not read in the original.

| Topic | Source | What it gives |
|---|---|---|
| Copy paper, measured | [J. JSEM 2009, special issue](https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf) | `E` 6.6 ± 0.5 GPa along, 2.6 ± 0.3 GPa across the fibres, Poisson ratios 0.378 and 0.129, for paper of 65 g/m² |
| Bending stiffness in N·m | [paperonweb, paper properties](https://www.paperonweb.com/paperpro.htm) | A table "39 / 17 mNm" whose unit is ambiguous; the ratio 2.3 of the two directions fits. No direct measurement for 80 g/m² found |
| Damping of paper | [Czibula et al. 2020](https://arxiv.org/pdf/2012.02977) | Loss factor 0.05 to 0.06 at 100 Hz, second hand, **unverified** |
| Crease stiffness | [arXiv 2008.07421](https://arxiv.org/pdf/2008.07421), appendix 2 | 0.047 ± 0.011 N, perforated crease, 150 g/m² |
| | [arXiv 2604.12711](https://arxiv.org/pdf/2604.12711) | States 0.03 N; the measurement behind it was not seen, **unverified** |
| | Pradier et al. 2016 | 0.042 N at 0.129 mm, still second hand, **unverified** |
| Friction of paper on paper | [paperonweb](https://www.paperonweb.com/paperpro.htm) | 0.50 to 0.65 static, typical values without a primary measurement |
| Explicit bar-and-hinge | [Ghassaei, Demaine, Gershenfeld 2018](https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf) | Forward Euler, the step rule, damping ratios 0.01 to 0.5 |
| Static bar-and-hinge | [Liu and Paulino 2017 (MERLIN)](https://pmc.ncbi.nlm.nih.gov/articles/PMC5666233) | Static Newton solves, 4 to 11 s per example |
| Hinge bending energy | [Grinspun et al. 2003](https://www.cs.columbia.edu/cg/pdfs/10_ds.pdf), [Bergou et al. 2006](https://cs.columbia.edu/cg/pdfs/9_QuadBend.pdf), [Grinspun et al. 2006](https://cragl.cs.gmu.edu/midedge/midedge.pdf) | The energy of D47; a constant bending matrix for surfaces that do not stretch; the mesh dependence of hinge energies |
| Implicit cloth | [Baraff and Witkin 1998](https://www.cs.cmu.edu/~baraff/papers/sig98.pdf) | Implicit Euler with a sparse solve per step |
| XPBD | [Macklin et al. 2016](https://matthias-research.github.io/pages/publications/XPBD.pdf), [Macklin et al. 2019](https://matthias-research.github.io/pages/publications/smallsteps.pdf) | Artificial compliance when iterations stop early; substeps beat iterations |
| Projective dynamics | [Bouaziz et al. 2014](https://users.cs.utah.edu/~ladislav/bouaziz14projective/bouaziz14projective.pdf) | A constant prefactored matrix, 3.1 ms per iteration at 49 000 unknowns |
| Modes for deformation | [Hauser, Shen, O'Brien 2003](https://graphicsinterface.org/wp-content/uploads/gi2003-29.pdf) | Linear modes are good for small and moderate deformation and distort for large |
| Mean axes | [Keyes, Seiler, Schmidt 2018](https://dept.aem.umn.edu/~SeilerControl/Papers/2018/KeyesEtAl_18JA_NewtonianDevelopmentOfTheMeanAxisReferenceFrame.pdf) | The body frame in which bending has no momentum |
| Static aeroelasticity | [Virginia Tech, Introduction to aeroelasticity](https://vtechworks.lib.vt.edu/bitstream/handle/10919/102306/Ch12_Intro_to_Aeroelasticity.pdf) | Divergence: the speed at which the air twists a wing faster than it resists |
| Explicit coupling of fluid and structure | [Causin, Gerbeau, Nobile, report of 2004](https://www.ices.utexas.edu/media/reports/2004/0402.pdf) | Unstable when the air that moves with the structure outweighs it. Here it is 37 % of the mode's mass and sits on the left side of the equation |
| Stability of RK4 | [University of Washington, lecture notes](https://atmos.uw.edu/academics/classes/2012Q2/581/lect/lect9.pdf) | Stable for a pure swing up to `ω·dt` = 2.8 |
| Flutter of sheets | [Eloy et al. 2008](https://arxiv.org/pdf/0804.0774) | Plates of Mylar in a wind tunnel; not paper planes |

Not found: a measured bending stiffness of 80 g/m² copy paper in N·m; damping of copy paper between 1 and 100 Hz; the rest angle of a paper fold that was opened again; the effective dihedral of a bent wing; any measurement of a paper plane deforming in flight.
