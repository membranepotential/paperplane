# Flight: the flexible plane

This page describes step 2 of [D17](README.md#d17-structural-stiffness-in-two-steps) as built: a plane whose paper bends in flight. It says what the model does, with which numbers, and how it is checked. The app flies it when the switch "Paper bends" is on ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)), `paper-cli` with `--bending`. The throwaway prototypes before the build, the build plan and the attempts of the rounds W1 to W3 and FX3 that were dropped are in the [archive](../archive/flexible-plane-rounds-2026-12-10.md).

**The recommendation.** Keep the rigid body of [D10](README.md#d10-one-rigid-body-with-forces-per-strip) and [D12](README.md#d12-fixed-step-integration) as it is, and add at most 8 numbers that say how far the plane is bent. Each number is the size of one bending pattern of the plane. The patterns come from a mesh of springs that is built once per plane. The same integrator advances the 8 numbers with the same step of 0.5 ms. The air model sees the bent plane because the directions of its strips turn with the paper.

| Question | Answer | Where it comes from |
|---|---|---|
| Cost in flight | 0.035 to 0.046 s of computing per second of flight for the classic dart on top of the stiff model, one thread, native; 0.07 to 0.09 s in WebAssembly. Measured before the air was renewed at every step ([D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)); since then measured once, on the rented machine: 0.085 s per second of flight for the bending flight (experiment E2) | [Cost](#cost), measured in the build |
| Cost once per plane | 0.19 s for the mesh and its bending patterns of the classic dart, native; 0.65 to 0.75 s in WebAssembly | [Checks](#checks), measured in the build |
| How much the classic dart bends in its glide | The parts turn by up to 5.0° (layers loose) or 4.8° (glued) against their fold lines, on the flight's 12 mm mesh; about 10 % less on a converged mesh ([D70](#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)) | [Size of the effect](#size-of-the-effect-for-the-classic-dart), mesh of the build |
| How much in a hard throw | At 20 m/s the wings turn by 20° with 8 modes, 22° with the first mode alone; at 30 m/s by 29°, and the dart lands. Step 1 says 20° at 20 m/s, the prototype 19.5° | [Hard throws, flown](#size-of-the-effect-for-the-classic-dart), flights of the build after [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load) |
| Is that how real paper bends | Not known: no measurement of a paper plane bending was found. Hand calculation, step 1 and the mesh agree within a factor of two once everything but the wing is held; the free mesh bends three times more. The owner's first coin test on 2026-12-11 changed neither the crease stiffness nor the paper ([D85](measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper)); the next round tells the hold of the keel from the crease ([D84](measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places)) | [How far the paper bends, checked](#how-far-the-paper-bends-checked), [the owner's measurement](#the-owners-measurement) |
| What it changes | Throws up to 10 m/s change by 0.1 to 0.3 m. Three of the 48 corpus throws of the presets fold up, all of `the_basic`: at 15 m/s, and at 10 m/s 3° off. The prototype's other claims (roll out of a sideslip, a worse glide) were not measured in the build | [What changes](#what-changes-in-the-flights-of-the-presets) |
| What it does not explain | The gap between the glide ratios of the model (2.5 to 4.2) and of real planes (about 5) | [What bending cannot explain](#what-bending-cannot-explain) |

Each range has two numbers, the two bounds for stacked layers: layers that slip on each other (soft) and layers glued into one (stiff). In the build the two bounds lie close together: the glued dart turns its parts by 4.8° in the glide against 5.0° loose (FX4), and swings at 13.2 Hz against 12.9 Hz. Which bound is closer to a real plane is an [open decision](#open-decisions) that matters little for that reason.

Where the build measured a number, this page gives the build's number. A number of the prototypes is kept only where the build has none, and is marked as the prototype's.

Decisions on this page:

- [D46: The flexible plane is the rigid body plus a few shape coordinates](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)
- [D47: The structure is a mesh of springs that is solved once per plane](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)
- [D48: The air sees the bent plane through turned strips on the fixed lattice](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)
- [D49: Folded up is a state that the bending reaches](#d49-folded-up-is-a-state-that-the-bending-reaches)
- [D60: Strips do not pitch with the bending](#d60-strips-do-not-pitch-with-the-bending)
- [D61: The flight starts in the shape that balances the release load](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)
- [D62: The crease stiffness stays at 0.015 N until the owner's measurement](#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement)
- [D68: One fold-up rule with and without bending](#d68-one-fold-up-rule-with-and-without-bending)
- [D69: The air does not see bending inside a chord](#d69-the-air-does-not-see-bending-inside-a-chord)
- [D70: The flight keeps the 12 mm mesh, with its offset stated](#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)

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

- Buckling and creasing in the air. A plane that bends beyond a limit ends its flight as "folded up" ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)), as in [D21](README.md#d21-folded-up-in-the-air).
- Contact between layers. Layers that lie on each other are tied together along their normal, so they neither pass through each other nor lift off. A keel that gapes open in flight is not modelled.
- Springback. The stiff shape is the rest shape: the shaping sliders describe the plane as it lies free on the table, as [crease springs](../folding/README.md#crease-springs) already says. A fold that slowly opens after the release is not modelled.
- Flutter of a free edge at high speed. The modes above 250 Hz are dropped, and the air model has no unsteady part that could feed a flutter.
- Large bending inside one panel. The display moves every panel as a flat piece, and the result card counts only the turn of a part at its fold. A blank sheet is one panel without a fold: thrown at 14 m/s the model bends it by up to 161 mm, the card says 0.0° and the picture is flat. It can also never fold up, because folding up is read at fold lines ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)). The numbers, and what a builder must change, are on [the blank sheet](blank-sheet.md#question-3-why-no-bend-is-seen).
- A crease that runs across a strip of the flight model, such as a trailing edge bent up: the air does not see it. A strip moves up and down, rolls and yaws with the paper under it, but it never pitches with the bending ([D60](#d60-strips-do-not-pitch-with-the-bending)). The trailing edge pressed flatter, the lengthwise bend of a wing and a separate surface that twists are therefore invisible to the air.
- The change of the moments of inertia by bending. The modes do not move the centre of mass, and the moments of inertia change with the square of the bending only.

**What the player sees and feels:**

- At the release the wings already stand higher, and they sink back as the plane slows: by 8° at 10 m/s and 15° at 15 m/s for the classic dart in the build. The flight path hardly changes.
- In a gentle throw little is visible: at 5 m/s the parts of the dart turn by 3° to 5°.
- Planes that roll off after a crooked release do so more slowly, some of them ([measured for two presets](#released-crooked)).
- A plane with soft wings, thrown too hard, folds its wings up and falls. The HUD can say how far the wings are bent.

## What was measured

The numbers in this section were measured on the built model (W1 to W3 and FX4, December 2026; one thread, native, release build) unless they are marked as the prototype's. Since [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) (2026-12-11) the bending flight takes the force of the turning air as the stiff flight does; since [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) (the same day) the air on the bent plane is renewed at every step ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)). [The table of the presets](#measured-in-the-build), the fold-up rows of [D49](#d49-folded-up-is-a-state-that-the-bending-reaches) and [D68](#d68-one-fold-up-rule-with-and-without-bending) and the hard throws of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) were measured again with both; the other flights on this page are older and marked with their round. The cost after both is not measured yet. The prototypes were throwaway programs outside the repository, built on commit 0745510 of the flight model ([archive](../archive/flexible-plane-rounds-2026-12-10.md)).

### Time scales

![Periods of the motions of the classic dart, from 1 µs to 3 s](figures/flexible/time-scales.svg)

The figure is the prototype's; it was not redrawn. The build has 12.9 Hz loose and 13.2 Hz glued.

The bending of the classic dart is slow. Its lowest mode swings at 12.9 Hz with loose layers and 13.2 Hz with glued layers (build, FX4, 12 mm mesh; a converged mesh is about 10 % faster, [D70](#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)). The 8 modes kept lie below 59 Hz (build). The physics step of 0.5 ms resolves the fastest of them with 34 steps per swing.

| Preset (mesh edge 12 mm, build, FX4) | First mode, loose | First mode, glued |
|---|---|---|
| `classic_dart` | 12.9 Hz | 13.2 Hz |
| `the_champ` | 6.9 Hz | 7.2 Hz |
| `suzanne` | 17.0 Hz | 17.3 Hz |
| `nakamura_lock` | 12.3 Hz | 12.5 Hz |
| `heavy_nosed` | 11.2 Hz | 11.3 Hz |
| `the_stable` | 12.1 Hz | 12.2 Hz |
| `the_basic` | 7.9 Hz | 8.9 Hz |
| `front_four` | 5.2 Hz | 5.3 Hz |


What makes a full mesh hard is not this bending. It is the stretching of the paper: a point of 8.6 mg on a bar of stiffness 4·10⁵ N/m swings at about 34 kHz. An explicit integrator must resolve that and needs steps of 1 to 10 µs (our estimate from the rule of Origami Simulator, `dt < 1/(2π·ω_max)`, [Ghassaei et al. 2018](https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf)). That is 50 to 500 times below the physics step. The stretching itself is of no interest: paper does not stretch visibly under flight loads.

The air damps the bending strongly. A wing that moves up meets the air at a smaller angle and loses lift. For the first mode of the dart this gives a damping ratio of about 0.067 per m/s of flight speed (the prototype's estimate from the strip forces, not from the lattice). In the build (after [D60](#d60-strips-do-not-pitch-with-the-bending)), at 15 m/s with the nose 5° above the path, the air damps the first mode by `∂Q/∂q̇` = −0.020 N·s/m against 0.0014 N·s/m of the paper's own damping, so about 14 times as much. With the air that moves with the mode (64 % of its mass, [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) this is a damping ratio of about 0.33 at 15 m/s and 0.15 in the glide (our arithmetic from the build's numbers). A damping ratio of 1 means the swing dies without one full oscillation; at 0.33 a swing shrinks to a tenth in each period of about 0.1 s. Released in the stiff shape at 20 m/s, the wings of the build overshoot to 28° within 40 ms and settle by 90 ms; released in balance ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) they do not overshoot. The shape therefore neither follows the load instantly nor rings for long: the model needs the dynamics of the shape, with the air damping in it.

### Three methods on the same mesh

The prototypes compared three ways to move the mesh in flight: the modes of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), an XPBD solver and an implicit step. The costs that decided against the other two are in the table "Rejected" of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates); the full comparison is in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#three-methods-on-the-same-mesh).

### Size of the effect for the classic dart

The stiff dart balances at 5.02°, glides at 6.95 m/s and has a glide ratio of 2.50. The air loads of the flight model at that state were put on the mesh, and the mesh was solved as a free body: the loads bend it, and its own inertia holds against them.

![The mesh of the classic dart from above, and its bending in the glide seen from behind](figures/flexible/mesh-and-bending.png)

| State | Load | Wings turn up, loose | Wings turn up, glued |
|---|---|---|---|
| Glide, build (FX4): largest part turn | 1.0 | 5.0° | 4.8° |

The prototype split the bending in the glide into three parts: the wings turn up about the keel, each wing bends along its length, and the bent trailing edge is pressed flatter. The build did not split it again; the prototype's numbers are in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#size-of-the-effect-the-prototypes-rows).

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

The lift of the rows at 0° to 10° and at 30° holds today. The rows at 14° and 16° were measured before [D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way), when the lift of the flight model jumped by 10 % between them; today the lift is 0.834 at 14° and 0.787 at 16° and falls smoothly in between, and the other columns of these two rows were not measured again ([Findings in the flight model](#findings-in-the-flight-model)).

**What the two smaller parts change.** A lengthwise bend of the wings by 1° (rear half trailing edge down) raises the lift at the stiff glide by 11 % and moves the balance from 5.02° to 3.92°: the dart then glides at 7.74 m/s with a glide ratio of 2.20. A trailing edge bent up by 5.4° instead of 6° gives 4.68°, 7.21 m/s and 2.40. The trim reacts more to half a degree of lengthwise bend than to 5° of wing turn.

**Hard throws, flown.** The build flew the dart from 1.8 m, 10° upward, nose 5° above the path, with the first mode alone and with all 8 modes, loose layers (`one_mode_turns_the_wings_as_all_modes_do` in `src/flex/run.rs`), after [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load). Wing: the largest turn of the two wings against their fold lines over the flight.

![A throw at 20 m/s: the path of the stiff and of the flexible dart, and the wing angle over time](figures/flexible/hard-throw.svg)

The figure shows the prototype's flight with one coordinate; it was not redrawn.

| Throw speed, nose 5° above the path | Stiff: distance, top (FX4, before [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | Build, first mode: distance, top, wing | Build, 8 modes: distance, top, wing |
|---|---|---|---|
| 7 m/s | 8.3 m, 2.1 m | 8.3 m, 2.1 m, 4.3° | 8.3 m, 2.1 m, 4.1° |
| 10 m/s | 12.4 m, 3.3 m | 12.5 m, 3.3 m, 8.2° | 12.5 m, 3.3 m, 7.8° |
| 15 m/s | 15.0 m, 6.4 m | 15.3 m, 6.3 m, 15.1° | 15.3 m, 6.4 m, 14.3° |
| 20 m/s | 13.4 m, 9.7 m | 14.2 m, 9.5 m, 21.0° | 14.1 m, 9.5 m, 19.9° |
| 25 m/s | 18.0 m, 12.6 m | 14.7 m, 12.2 m, 25.4° | 13.0 m, 12.4 m, 24.1° |
| 30 m/s | hits the ceiling after 6.6 m | 6.3 m, 14.0 m, 28.9° | 9.2 m, 14.7 m, 28.0° |

The build's columns are measured on 2026-12-11 with the force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) and the bent air renewed at every step ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)); FX4's columns, with the hinges corrected ([D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)), differed by up to 0.9 m in distance and 0.2° in wing turn. The first mode and all 8 modes agree within 6 % on the wing turn up to 25 m/s, and within 0.1 m on the distance up to 20 m/s; at 25 m/s one mode flies 1.7 m (13 %) further. The test asserts 15 % on the wing turn and, since [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), 10 % on the distance up to 20 m/s only ([D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) says why). Up to 20 m/s the flexible dart flew as far as the stiff one, within 0.2 m, in FX4. The landing at 25 m/s, 4 m short of the stiff 18.0 m, flips with small changes: before the hinges were corrected, the two columns read 11.7 and 11.8 m.


### Released crooked

Only the prototype flew presets released crooked with bending: wings that turn up slowed the roll-off of `heavy_nosed` and not that of `the_stable`. Its flights are in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#released-crooked-the-prototypes-flights); the build's corpus throws 3° off are in [Measured in the build](#measured-in-the-build).

### How far the paper bends, checked

FX3 (December 2026) asked why the build's dart turned its wings by 55° at 20 m/s when the prototype said 19.5°. The answer: the paper of the mesh is not too soft; the air of [D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice) as first built pushed the wrong modes. The probes were in `src/flex/probe/` (ignored tests that print); they are in `crates/paper-lab/src/bending/` now ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)).

**Hand calculation, without the mesh.** One wing of the classic dart carries half the air force. As a triangle with legs of 302 mm along the fold and 54 mm across it, its pressure acts 18 mm from the fold line (one third of 54 mm). The dart weighs 4.99 g, so a wing at load 1 carries 0.0245 N, and its moment about the fold is 0.44 mN·m per unit of load. The fold of the wing is 4 creases of 302 mm (the layers of the dart), each `κ` = 0.015 N (`StiffnessParams`, from [research 07](../research/07-paper-structure.md)): 0.018 N·m per radian. The crease alone therefore turns by 1.39° per unit of load. A wing that turned by `θ` meets the air at a smaller angle; the hand calculation lets its moment fall with `cos θ`. The load per row is the stiff dart's at the release, nose 5° above the path, from the flight model.

| Throw, nose 5° above the path | Load | Hand: crease, `κ` 0.015 / 0.025 N | Step 1: wing (crease) | Mesh, keel held, linear | Mesh, free, linear | Flexible, held in the flow, 8 modes | Flexible, flown |
|---|---|---|---|---|---|---|---|
| Glide, 6.95 m/s | 1.00 | 1.4° / 0.8° | 2.4° (1.4°) | 1.6° | 4.9° | 4.1° | 4.1° (7 m/s) |
| 10 m/s | 2.04 | 2.8° / 1.7° | 5.0° (2.8°) | 3.2° | 10.2° | 7.8° | 7.8° |
| 15 m/s | 4.57 | 6.3° / 3.8° | 11.3° (6.4°) | 7.2° | 22.9° | 14.3° | 14.3° |
| 20 m/s | 8.09 | 11.1° / 6.7° | 20.1° (11.4°) | 12.7° | 40.8° | 19.9° | 19.9° |
| 30 m/s | 18.12 | 23.2° / 14.6° | undecided (beyond 30°) | 28.4° | 91.8° | 27.4° | 28.1° |

- Step 1 is `Structure::bending` with the same loads; it adds the bending of the plate to the crease.
- Mesh, keel held: the wing's fold line held, 1.57° per unit of load (the two wings 1.53° and 1.60°) (`the_wings_of_the_dart_held_at_their_fold_lines` in `src/flex/checks.rs`), times the load.
- Mesh, free: the whole mesh under the loads spread as step 1 spreads them, its inertia holding against them.
- Held in the flow: the dart standing in air of that speed at 5°, all 8 modes in balance with the air of the build, which relieves itself as the wings turn (`balance` in `src/flex/run.rs`). Flown: the largest wing turn of the hard throws above, 10° upward.

What the table says:

1. Where the wing is held at its fold, hand, step 1 and mesh agree within a factor of two: the crease alone gives 1.4°, crease and plate 1.6° to 2.4°.
2. The free mesh turns the wings three times further, 4.9° per unit of load. FX3 said four fifths of that come from the keel giving way; FX4 checked it with the hinges corrected ([D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) and the glide load relieved: free 5.0°, the keel clamped between rulers up to the wing folds 3.9°, every point outside the wing held 1.5° (12 mm mesh; 4.5°, 3.5° and 1.7° on a 6 mm mesh). So the keel walls give about a fifth of the free turn. Most of the rest is paper that the last hold fixes and the rulers do not: the layers folded under the wing, which turn with it in a real dart. Step 1 cannot see either. The [owner's measurement](#the-owners-measurement) clamps the keel as the rulers do.
3. In flight the relief matters most. The linear turn at 20 m/s (41°) falls to 20° in balance, because the air force on a turned wing falls faster than `cos θ`: the load of the dart drops from 8.1 to 6.6. At 30 m/s the balance is 27°, not 92°.
4. The flights follow the held balance within 0.7° (FX4; the held and flown columns are both with the hinges corrected, [D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)): the shape settles faster than the load changes.

**One mode against eight.** Before [D60](#d60-strips-do-not-pitch-with-the-bending) the first mode alone turned the wings by 24° at 20 m/s, all 8 modes by 55°. Linear, without the relief of the air, they agree: 38° with one mode, 40° with 8, 43° for the full mesh (the dart held at 20 m/s, 5°, before [D60](#d60-strips-do-not-pitch-with-the-bending)). So the modes were not cut off too early, and no mode was used outside its range. The difference came from the air: modes 2 and 3 (25 and 28 Hz) mostly turn the trailing-edge tabs (parts 1 and 3, 18 mm deep, 1.4° to 1.6° per mm against 0.25° on the wings). With the strip pitched by the tab, the air pressed the tabs down by about 10 mm, which raised the lift of the dart; the load at 20 m/s rose from 8.1 to 8.2 instead of falling to 6.8, and the wings turned twice as far. With [D60](#d60-strips-do-not-pitch-with-the-bending) and the hinges corrected (FX4), 1, 2, 4 and 8 modes in balance give 21.0°, 19.8°, 19.8° and 19.9°.

A limit on the turn or a non-linear crease would have hidden the 55° without fixing its cause, so neither was added. A non-linear crease is still a candidate for later: paper folds stiffen as they open (Pradier et al. 2016, below), which would lower the turns of hard throws.

**The growing mode at 42 Hz.** W3 coupled the air to the modes more finely, and a mode near 42 Hz grew. The cause is the pitch of a strip or vortex with the bending inside its chord: a quasi-steady lattice reads it as the pitch of a rigid flat piece and gets an air stiffness of the wrong sign (on the dart's tab `∂M/∂δ` = +6.8·10⁻⁴ N·m/rad). With the strips pitching a mode of the held dart grows from 17 m/s, with the panel or the points as coupling from 6.0 m/s; without pitch ([D60](#d60-strips-do-not-pitch-with-the-bending)) only a static divergence remains, from 35.5 m/s (`three_couplings_of_the_air_to_the_modes`). The checks of the four causes and the couplings are in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#the-growing-mode-at-42-hz).

**The first moments of a throw.** The stiff dart thrown at 20 m/s, nose 5° above the path, starts at load 8.1. Within 30 ms its angle of attack falls to 3.1° and the load to 4.75; then the load falls slowly, to 4.45 at 0.1 s. Released in the stiff shape (FX3, before the hinges were corrected), the flexible wings jumped from 0° towards the balance of load 8.1 and overshot to 28° at 40 ms, then settled near 13° by 90 ms: an artificial transient, since no hand holds a loaded wing flat. Released in the shape that balances the release load ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)), the wings start at 19.9° and do not overshoot: they ease to 13.8° at 50 ms as the load falls, come back to 17° at 90 ms and then follow the falling load (8 modes, FX4; `the_first_moments_of_a_hard_throw`).

**The literature on `κ` and `D`.** Found for FX3; "second hand" marks values read in a review, not in the original.

| Source | Paper | Result |
|---|---|---|
| Pradier, Cavoret, Dureisseix, Jean-Mistral, Ville, "An experimental study and model determination of the mechanical stiffness of paper folds", J. Mech. Des. 138(4) 041401, 2016 | 116.2 g/m², 0.129 mm | The fold stiffens as it opens: the moment per metre of crease grows by 0.026 N per radian between 90° and 113° of opening and by 0.039 to 0.046 N between 113° and 160°. Scaled to 80 g/m²: 0.015 to 0.020 N and about 0.025 to 0.030 N. The 0.042 N often quoted for this paper is Filipov's listing. Torque proportional to the crease length; along and across the fibres alike. Read first-hand in the copy of [HAL hal-01276578](https://hal.archives-ouvertes.fr/hal-01276578) ([research 13](../research/13-paper-stiffness.md#pradier-et-al-2016-first-hand)) |
| Lechenault, Thiria, Adda-Bedia, "The mechanical response of a creased sheet", PRL 112, 244301, 2014 ([arXiv 1404.1243](https://arxiv.org/abs/1404.1243)) | Mylar, 0.13, 0.35 and 0.5 mm | Read in FX4 in the preprint. Page 3: `M = κ W (φ − φ₀)`, `κ` = 0.029 ± 0.007 N at 0.13 mm (0.27 N at 0.35 mm, 0.5 N at 0.5 mm), rest angles 27° to 43°; the moment is linear and reversible after one cycle of loading and unloading. Page 4 and Fig. 5: `L* = B/κ` ≈ 200 sheet thicknesses |
| Jules, Lechenault, Adda-Bedia, "Local mechanical description of an elastic fold", Soft Matter, 2019 | Mylar | 0.31 N for the crease region alone, a different quantity |
| Filipov, Liu, Tachi, Schenk, Paulino, "Bar and hinge models for scalable analysis of origami", IJSS, 2017 | Review | `κ = (L_F/L*)·E t³/(12(1−ν²))`, `L*` 25 mm for stiff folds, 80 mm for folds worked many times; lists 0.106 N for 0.27 mm (Yasuda 2013, second hand) |
| Kaufmann, Li, "Harnessing the multi-stability of Kresling origami for reconfigurable articulation in soft robotic arms", 2020, [arXiv 2008.07421](https://arxiv.org/pdf/2008.07421), appendix 2 | Daler-Rowney Canford, 150 g/m², creases perforated by a cutting plotter | Read in FX4. Appendix 2, eq. (22): `k_cf` = 0.047 ± 0.011 N/rad per unit length, five samples of 15.24 × 4.45 cm, three load cycles each, close to linear |
| [arXiv 2604.12711](https://arxiv.org/pdf/2604.12711) | Laser-cut perforated cardboard | 0.03 N; not a paper crease. Main text only |
| Data sheets: Navigator Universal 80, Lomax 1515200, IP Basic 80 | 80 g/m² | Bending resistance 100 to 110 mN along the fibres, 35 to 55 mN across (L&W, 15°). Converted with `S_b = 3.35·10⁻³ m·F`: `D` 3.7·10⁻⁴ N·m along, 1.8·10⁻⁴ N·m across. The conversion follows ISO 2493, a sample 38 mm wide and a test length of 10 mm (Fellers 1997, [research 13](../research/13-paper-stiffness.md#2-is-the-conversion-in-our-docs-right)) |

Scaled to 80 g/m² (`κ` grows with about the thickness squared), 0.015 N is best supported for a fold opened by 90° to 115°, as the wing fold of a dart is; 0.025 N fits a fold opened further; no source supports 0.045 N ([research 13, section 5](../research/13-paper-stiffness.md#5-the-stiffness-of-a-crease)). The model's `D` (3.7·10⁻⁴ and 1.8·10⁻⁴ N·m) matches the data sheets. No source reports a fold of paper whose moment stops growing; overload shows as a rest angle that drifts. A pressed fold springs open to at least 36° within seconds and then opens further with the logarithm of time (Farain); worked card rests at 52° when closed and at 158° when flattened (Grey, Scarpa and Schenk 2020); a fold held open forgets its rest angle in about a day (Thiria and Adda-Bedia 2011) ([research 13](../research/13-paper-stiffness.md#how-pressing-sets-the-rest-angle)). A linear crease is fair to 30° to 45° with the secant stiffness. No measurement of a paper plane bending in flight was found.

What another `κ` changes: the dart held in the flow, 8 modes (`the_wing_turn_by_the_crease_stiffness`; FX4, with the hinges corrected, [D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)).

| `κ` | First mode, in air | Glide | 10 m/s | 15 m/s | 20 m/s | 30 m/s |
|---|---|---|---|---|---|---|
| 0.015 N (build) | 10.0 Hz | 4.1° | 7.8° | 14.3° | 19.9° | 27.3° |
| 0.025 N | 10.9 Hz | 3.4° | 6.7° | 12.6° | 18.0° | 25.4° |
| 0.045 N | 11.6 Hz | 3.0° | 5.8° | 11.3° | 16.4° | 23.9° |

Three times the crease stiffness lowers the wing turn by a quarter only, because most of the turn of the free dart is in the keel walls and the plate, not in the wing's crease. A crease that stiffens as it opens would act the same way, more at large turns.

### Cost

| Part | When | Measured | For |
|---|---|---|---|
| Change of the air load by the bending: one solve with the stored lattice matrix per lattice | Every physics step since [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) (every 4th before) | 0.32 s per second of flight every step with 2 lattices (0.08 s every 4th step) | 67 strips, 8 coordinates |
| | | 0.87 s every step (0.22 s every 4th step) | 114 strips (`front_four`) |
| Shape coordinates on the strips: turned directions, forces on the coordinates | Every stage of every step | 0.037 s per second of flight | 67 strips, 8 coordinates |
| | | 0.072 s | 67 strips, 16 coordinates |
| Factor of the stiffness matrix as a band matrix | Once per plane | 138 ms | 1734 unknowns, half width 230 |
| One solve with it | About 120 times per plane | 2.37 ms | The same |

The first two rows were measured on synthetic arithmetic of the right size, not in the flight model; the flight solves only the lattices in use, and the bending experiments measured the whole bending flight with a renewal every step at 0.089 s per second of flight natively, against 0.060 s with a renewal every 4th step. The budget of the build is twice the native time ([Checks](#checks)).

**Measured once since [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm).** Experiment E2 of slice N3 (2026-12-11) flew the owner's dart thrown at 10 m/s three times in one job on the rented machine, with the renewal at every step: the stiff flight cost 0.023 s and the program's bending flight 0.085 s per second of flight ([next model, E2](next-model.md#e2-the-coupled-modes-with-two-exact-shapes); report `.claude/reports/f23-flight-n3-fix-round.md`). The reports do not say whether the 0.085 s hold the stiff flight's share, and the run is not the test named below. The numbers below are from before the renewal at every step. On 2026-12-11 the machine ran at a load of about 30, which doubled even the stiff flight's cost, so the cost after the change is measured on a quiet machine before the merge (`the_flexible_flight_costs_at_most_a_fifth_of_its_flight_time`, ignored, with `--ignored`).

**Measured in the build (W3)**, classic dart, loose, 8 coordinates, one thread, release build, throws at 5 to 20 m/s, 10° upward:

| What | Native | WebAssembly |
|---|---|---|
| Stiff flight, per second of flight | 0.029 to 0.032 s | 0.077 to 0.085 s |
| Flexible flight, on top of the stiff one, per second of flight | 0.035 to 0.046 s | 0.074 to 0.090 s |
| `FlexModel::new` | See [Checks](#checks) | 0.65 to 0.75 s |

FX4 measured the native cost again (`the_flexible_flight_costs_at_most_a_fifth_of_its_flight_time`): 0.063 to 0.069 s on top of a stiff flight of 0.049 to 0.050 s, both per second of flight, while the 12-core machine ran other work at a load of 42 to 47. Both are slower by the same factor of about 1.6, so the share of the bending is unchanged; the correction of the hinges ([D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) changes the numbers in the matrices, not the work per step.

The WebAssembly numbers come from the module built for `wasm32-unknown-unknown` and run in Node 26 (V8, the engine of Chrome), not in a browser tab; two runs, the first run's flexible flight at 5 m/s cost 0.16 s once. The renewal of the air load, then one solve per piece of a lattice every 4th step, and the turned strips at every stage are not timed apart. The kept factors of the lattice matrices take memory: see [Checks](#checks).

## D46: The flexible plane is the rigid body plus a few shape coordinates

Decided: the state of a flight is the state of the rigid body as before, plus one size and one rate per mode, for at most 8 modes. The rigid body moves as in [D10](README.md#d10-one-rigid-body-with-forces-per-strip) and [D12](README.md#d12-fixed-step-integration). The shape coordinates move by their own equation, in the same RK4 step.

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

In words: every strip `s` with chord `c`, width `w` and normal `n` carries its air along as far as the mode moves it along its normal. `φ_sk` is the displacement of the strip in mode `k`. As built, the strips of the lattice for air from the nose are used, each by its share. W3 added the turn of the strip about its span, `π/128 ρ c⁴ w (ψ_sk·s)(ψ_sl·s)`, the second term of the strip formula; since a strip no longer turns about its span ([D60](#d60-strips-do-not-pitch-with-the-bending)) that term is zero and was removed. For the first mode of the dart (loose) this air is 64 % of the mode's own mass and lowers the frequency from 12.9 to 10.0 Hz (FX4, with the hinges corrected; FX3 had 12.5 and 9.8 Hz, W3 66 % and 9.7 Hz, the prototype 37 % and 10.5 Hz).

**What is neglected.** The turning of the plane acts on the shape (a spinning plane stretches outward) and the shape changes the moments of inertia. Both are second order: at 10 rad/s of spin against 77 rad/s of the lowest mode the first is 2 %. The added mass that couples the rigid motion to the modes is left out too.

**Which modes are kept.** The lowest modes below 250 Hz, at most 8. A plane so stiff that no mode lies below 250 Hz has no shape coordinates and flies exactly as the stiff plane, through the same code. This is the limit of infinite stiffness. The cap also keeps the integrator honest: RK4 at 0.5 ms keeps a free swing stable up to 900 Hz, and at 88 Hz it shrinks the swing by 0.6 % per second and gets the frequency right within 0.005 % (computed from the amplification factor of RK4).

**Eight modes against sixteen.** `sixteen_modes_turn_the_parts_of_a_hard_throw_as_eight_do` (`src/flex/run.rs`) guards that the 8 modes of a flight carry the bending: the dart's hard throws turn their largest part alike with 8 modes and with 16, within 5 %. The unit tests have room for 16 shape coordinates; the program keeps 8, so a flight costs the same. Measured 2026-12-11, dart from 1.8 m, 10° upward, nose 5° above the path, loose layers:

| Speed | 8 modes: landing, largest part turn | 16 modes: landing, largest part turn | Turns apart |
|---|---|---|---|
| 20 m/s | 14.13 m, 19.9° | 14.29 m, 19.9° | 0.0 % |
| 24.5 m/s | 5.27 m, 23.7° | 10.08 m, 23.9° | 0.8 % |
| 25 m/s | 13.05 m, 24.1° | 15.94 m, 24.3° | 0.8 % |
| 25.5 m/s | 14.22 m, 24.5° | 14.51 m, 24.8° | 1.2 % |
| 27 m/s | 10.18 m, 25.5° | 8.68 m, 26.0° | 2.0 % |

The test holds 20, 25 and 27 m/s; the bound of 5 % is 2.5 times the largest gap. The rows at 24.5 and 25.5 m/s were flown once by hand. A hard throw's landing near 25 m/s swings by metres within 1 m/s of speed (5.3, 13.1 and 14.2 m with 8 modes at 24.5, 25 and 25.5 m/s): the plane climbs to 12 m, stalls and lands where the stall leaves it. So the landing says nothing about the modes, and no test holds it. The older check `one_mode_turns_the_wings_as_all_modes_do` still holds the first mode alone against all 8 on the wing turn within 15 % at every speed; it held the distance within 10 % up to 25 m/s until [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and now only prints it (at 25 m/s 14.7 m against 13.0 m; on `main` before [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) 14.5 m against 13.9 m).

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

A flight starts with all rates at zero and the shape coordinates in balance with the air load at the release ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)). W3 started them at zero, in the stiff shape.

## D47: The structure is a mesh of springs that is solved once per plane

Decided: the bar-and-hinge mesh that [D17](README.md#d17-structural-stiffness-in-two-steps) planned is built, with the stiffness values of step 1, but it is not integrated in flight. It is linearised about the stiff shape and solved once for its modes.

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

**The hinges get `D/(1 − 1/9)` (FX4).** `D_MD` and `D_CD` are the stiffness of a narrow strip, `E t³/12`, as a strip test or a data sheet measures it. A mesh of hinges bends like a plate with a Poisson ratio of 1/3, so a narrow strip of it bends with 8/9 of its hinge stiffness (review R11, finding 8). `PaperStiffness::new` therefore gives the hinges `D/(1 − 1/9)`, and a strip of the mesh now bends with `D` (15.41 mm against the beam formula's 15.45 mm at 5 mm). The price: where the paper cannot curl sideways, as next to a fold, the mesh bends with its hinge stiffness, 1.125 `D`, while paper with its Poisson ratios of 0.38 and 0.13 bends with `D/(1 − 0.38·0.13)` = 1.05 `D`. That is 7 % too stiff there, worth 2 % of the sag under the owner's coin. No single value of `D` fits both, because the mesh's Poisson ratio is not the paper's; the strip is what can be measured.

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
| Bars that keep their length, as [D17](README.md#d17-structural-stiffness-in-two-steps) planned, instead of triangles that resist stretching | A bar mesh has no defined Poisson ratio and its shear stiffness depends on the mesh. The triangles cost the same once per plane |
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

In words: the Kutta–Joukowski force of [D11](README.md#d11-normal-force-with-a-moving-centre-of-pressure), of which the part along the normal of the paper is kept, now along the normal of the bent paper. `u` is the air speed at the piece.

The push on a shape coordinate is the work of the strip loads on the mode:

$$Q_k = \sum_s \big(F_s\cdot\varphi_{sk} + T_s\cdot\psi_{sk}\big)$$

In words: the force `F_s` of each strip pushes along the displacement of the mode there, and its torque `T_s` about the strip's centre turns with the rotation of the mode.

**How it is evaluated.** The load of the stiff shape is the stored quadratic form of each strip, at every stage, as today. The change by the bending needs the vortex strengths for the turned normals, which is one solve with the stored factors of the lattice matrix. It is done at the start of every physics step for the lattices in use, and the difference to the stiff load is held through the four stages of that step. Until [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) it was done every 4th step and held for 2 ms; that made the owner's hard throw depend on the step size. The separated flow of the plate model is local to a strip and uses the turned strip at every stage.

**Renewed at every step ([D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm), built 2026-12-11).** The owner's dart thrown as he threw it at 30.5 m/s turned a part by 85°, 75° and 71° at the full, half and quarter step. The step was not the cause: a quarter step with the air still renewed every 2 ms gave the full step's result to every digit, and the full step with a renewal at every step gave the quarter step's. So the air on the bent plane is renewed at every step, and the constant `FLEX_AIR_EVERY` and its counter are gone. Largest turn of a part of the owner's dart (`tests/fixtures/owners_dart.ron`), 12 mm mesh, loose layers:

| The owner's throw | Bending experiments, before [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others): renewed every 4th step | The same: renewed every step | Build, with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others): renewed every step | The same at a quarter step |
|---|---|---|---|---|
| 25 m/s, 16.8° up | 47.7° | 46.0° | 46.1° | 45.6° |
| 27 m/s, 6.5° up | 52.6° | 50.3° | 50.5° | 49.9° |
| 30.5 m/s, 16.8° up | 84.9° | 71.2° | 75.6° | 72.9° |

The test `a_hard_throw_turns_the_parts_alike_at_a_quarter_of_the_step` (`src/sim/mod.rs`) holds the throws at 25 and 27 m/s within 2 % between the full and the quarter step (1.1 % and 1.2 %). At 30.5 m/s the two still differ by 3.6 %; that throw turns a part far past the 45° at which a flight folds up, where the bending shapes are no longer shapes paper can take, so the test leaves it out. The halved step of [Checks](#checks) moves the dart at 15 m/s by 0.002 % (15.3473 m against 15.3470 m). The cost of the renewal at every step is not measured on a quiet machine ([Cost](#cost)); the bending experiments measured 0.089 s per second of flight natively against 0.060 s before, and experiment E2 measured the program's bending flight at 0.085 s per second of flight on the rented machine ([Cost](#cost)). That the 12 mm mesh still turns the parts about 10 % further than finer meshes is [D70](#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated).

**Why this holds for large wing turns.** A wing that turns up loses lift with the square of the angle, which a first-order coupling would miss. The exact rotation of the normals keeps it. Checked on the dart: the fixed lattice with all wing normals turned, against the plane reshaped with that wing angle.

| Wing turn | Lift, reshaped | Lift, turned normals | Roll per sideslip, reshaped | Turned normals |
|---|---|---|---|---|
| 2° | 0.987 | 0.994 | 0.75 mN·m | 0.83 mN·m |
| 5° | 0.964 | 0.977 | 1.14 mN·m | 1.35 mN·m |
| 10° | 0.913 | 0.930 | 1.69 mN·m | 2.05 mN·m |
| 14° | 0.834 | 0.878 | 1.73 mN·m | 2.44 mN·m |
| 20° | 0.718 | 0.778 | 1.51 mN·m | 2.72 mN·m |
| 30° | 0.587 | 0.577 | 1.47 mN·m | 2.22 mN·m |

Measured in the build (W2, `turned_normals_lift_as_the_reshaped_wings_do` in `aero/mod.rs`), at the trim of the stiff dart, 5.02° and 6.95 m/s; lift as a share of the level wings; roll torque per radian of sideslip, in the sign of the table above. The lift agrees within 2 % up to 10° (the row of [Checks](#checks)), 5 % at 14°, 8 % at 20° and 2 % at 30°. The reshaped dart crosses the threshold of the flight model between 10° and 14° ([Findings in the flight model](#findings-in-the-flight-model)) in this build, not between 14° and 16° as in the prototype, which makes the 14° and 20° rows differ more. The roll torque per sideslip is 13 % to 21 % too large up to 10°, because the wings stay where they were and only their direction turns. The prototype's table had 0.968, 0.919, 0.869 and 0.610 for the lift with turned normals; it turned the pieces `l` of the vortices with the paper, which gives 0.940 at 10° in the build. The build keeps `l` where it was, as the formula above says. The balance with turned normals was not measured in the build.

**Does the too-large roll matter for a sloppy throw?** (FX4, review R11, "would mislead him", point 4.) `how_far_a_sloppy_throw_goes_sideways` in `tests/flex_flight.rs` flies four presets 3° off in yaw and bank, at 5, 10 and 15 m/s, stiff and flexible, and compares where they land sideways:

| Preset | Sideways, stiff, 5 / 10 / 15 m/s | Flexible | Largest part turn, flexible |
|---|---|---|---|
| `classic_dart` | 0.21 / 0.96 / 1.83 m | 0.19 / 0.96 / 1.75 m | 4° / 17° / 34° |
| `suzanne` | 0.18 / 1.00 / 1.80 m | 0.17 / 1.05 / 1.89 m | 3° / 12° / 26° |
| `the_stable` | 0.42 / 0.93 / 1.21 m | 0.34 / 1.01 / 1.39 m | 14° / 21° / 33° |
| `heavy_nosed` | 0.21 / 3.20 / 14.42 m | 0.26 / 1.92 / −3.48 m | 5° / 14° / 26° |

For the dart, `suzanne` and `the_stable` the whole bending moves the landing sideways by at most 0.18 m. The roll out of a sideslip is only part of that, so an error of a fifth in it moves these landings by a few centimetres: it does not matter. `heavy_nosed` is the exception: its stiff flight drifts 14 m sideways at 15 m/s, the flexible one lands 3.5 m to the other side. It flies at the edge of its spiral ([D24](README.md#the-presets-balance-speeds-and-what-a-small-error-does)), where any change of the roll flips the side; its sideways landing is not to be trusted in either mode, and the error of turned normals is one of several reasons.

**Rejected.**

| Alternative | Why not |
|---|---|
| Build the flight model anew from the bent shape | 10 to 30 ms per build. And the stiff model has thresholds: reshaping the dart from 14° to 16° of wing turn makes its lift jump by 10 %. A plane bending through such a threshold would jerk |
| A table of flight models over the shape | Works for one coordinate (it is how the flights above were made), not for 8 |
| First-order change of the strip loads per mode | Misses the loss of lift with the square of the wing turn, which is what limits the bending in a hard throw |
| Solve the lattice at every stage | 0.32 s per second of flight for the dart, 0.87 s for `front_four`, four times the chosen cost |

**As built (W3, changed by [D60](#d60-strips-do-not-pitch-with-the-bending)).** Every strip turns and moves with the rigid motion that fits the mesh under it best, and the vortices of the strip turn and move with it, as decided. Since [D60](#d60-strips-do-not-pitch-with-the-bending) the part of that turn about the strip's span axis is dropped: `ψ_sk` has no component along `n_s × upstream`. A strip runs along the chord, so a crease that crosses it, such as the trailing edge of the dart that is bent up by 6°, is not seen by the air. In W3 the tab turned the whole strip by a part of its turn, which drove the tab ([D60](#d60-strips-do-not-pitch-with-the-bending)). Two finer couplings were tried on the classic dart in W3 and dropped:

| Each vortex moves with | Push of the glide load on the first mode, against the mesh | Throw at 15 m/s with 8 modes |
|---|---|---|
| The strip (built) | 0.89 | Lands after 17.9 m; the air damps every mode |
| A motion fitted to the paper under the vortex, a quarter of the chord | Not measured | The mode at 42 Hz diverges, a part turns by 140° |
| The panel under the vortex | 1.00 | The air damps the mode at 42 Hz negatively, by twice the paper's own damping; a part turns by 78° |

The mesh column spreads the surface loads of the flight model over the mesh as step 1 does (linear pressure per surface); it is a reference, not the truth. W3 did not know the cause of the negative damping with the panel motion. FX3 found it, and found that the built coupling had a milder form of it: every coupling that lets a strip or a vortex pitch with bending inside its chord drives that bending. The fix is [D60](#d60-strips-do-not-pitch-with-the-bending); the measurements are in [How far the paper bends, checked](#how-far-the-paper-bends-checked).

No source was found that describes this coupling for a vortex lattice with stored load forms. The form above is our own derivation from the boundary condition, **unverified** against literature. Tools that couple a lattice to a structure exist ([ASWING](https://web.mit.edu/drela/Public/web/aswing/), [SHARPy](https://ic-sharpy.readthedocs.io/en/main/index.html), [OpenAeroStruct](https://mdolab-openaerostruct.readthedocs-hosted.com/en/latest/)); their pages do not state the coupling in a form we could compare.

## D49: Folded up is a state that the bending reaches

Decided: a flexible flight ends as `Ending::FoldedUp` when a part of the plane has turned further than the fold limit against the paper on the other side of its fold line, for longer than `FOLD_TIME` (0.04 s). The parts are those of the stiffness check (`Structure::parts`). Their turn comes from the shape coordinates. The quasi-static check of [D21](README.md#d21-folded-up-in-the-air) is not run on a flexible flight.

For the flexible plane the fold limit is 45° (`flex::FOLD_LIMIT`). In [D21](README.md#d21-folded-up-in-the-air) the limit of 30° marks where the beam formulas of step 1 stop to hold. Here the wing turn is modelled with its relief: the loose dart reaches 20° at 20 m/s and 28° at 30 m/s and comes back (build, after [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load), FX4; the prototype said 19.5° and 35°). Beyond 45° the linear structure and the fixed lattice are both far from true (the balance of the dart is off by 2° at 30° already), so the flight ends there, as [D21](README.md#d21-folded-up-in-the-air) ends it, without simulating the crumpled paper.

**Where the limit is reached.** Among the corpus throws of the presets only `the_basic` folds up: at 10 m/s 3° off, at 15 m/s clean and off, and at 20 m/s ([the table of the presets](#measured-in-the-build)), between 0.13 and 0.46 s after the release (2026-12-11, with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and the renewal every step; FX4 had 0.12 to 0.40 s and not the throw at 10 m/s). That fits step 1, which folds `the_basic` from 13.5 m/s, and the instructions of `the_basic`, which ask for a gentle toss. No other preset turns a part beyond 34° in these throws; the classic dart reaches 28° at 30 m/s and lands. The test of [D49](#d49-folded-up-is-a-state-that-the-bending-reaches) is now `the_basic_thrown_at_fifteen_metres_per_second_folds_up`. The turn at which a flight ends (50° to 90°) says only that the limit was passed. Whether 45° is the right limit is open.

**What the 45° rests on (FX4, review R11 finding 7).** On no source. It is a limit of the model, not of paper: beyond it the linear structure and the fixed lattice are far from true (the balance of the dart is off by 2° at 30° already). The sources on paper folds report a moment that keeps growing as a fold opens (Pradier et al. 2016, Lechenault et al. 2014, both in [the literature](#how-far-the-paper-bends-checked)); a fold that was overloaded shows a rest angle that has drifted, not a turn at which it gives. So a flight that "folds up" has left the range the model covers. Where a throw sits near the limit, its ending flips with small changes: `the_basic` at 10 m/s clean reaches 38°, and 3° off it folds at 53° after 0.46 s; in FX4 it reached 47° there for less than 0.04 s and landed, and before the hinges were corrected it folded. Since [D68](#d68-one-fold-up-rule-with-and-without-bending) the same limit ends a stiff flight on the throw screen, so the comparison is fair, though the limit itself is not measured.

`Structure` and its report stay. They answer a different question in the workshop: which part is the soft one, and from which speed.

## D60: Strips do not pitch with the bending

Decided (FX3): a strip of the lattice moves with the rigid motion that fits the paper under it ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)), but without the part of its turn about its own span axis (the axis across the strip, `normal × upstream`). It moves up and down, rolls and yaws with the paper; its angle of attack changes only by the speed of that motion. The vortices of the strip follow the strip. In code: `ModeMotion::of_strip` in `src/flex/air.rs`.

Why: the bending inside a strip's chord (a trailing-edge tab, a wing bending along its length, keel layers) is not a pitch of a rigid piece, but the lattice of 4 chordwise panels reads every such turn as one. Its lift then acts ahead of the axis and drives the bending. A real flap's hinge moment pushes it back. With the pitch kept, the tabs of the dart were pressed down by 10 mm, raised the lift and turned the wings twice as far as the paper allows; finer couplings made modes grow from 5.5 m/s ([How far the paper bends, checked](#how-far-the-paper-bends-checked)). Without it, the air damps every mode, no mode of the held dart grows below 34.5 m/s, and 1 and 8 modes agree.

Failing test first: `bending_relieves_the_load_of_the_held_dart` in `src/flex/run.rs`. At 20 m/s, 5°, the dart in balance with the air must carry less load than in its stiff shape, and its wing turn with 8 modes must lie within 15 % of the turn with one mode. Before [D60](#d60-strips-do-not-pitch-with-the-bending): load 1.01 of the stiff one, wings 31.6° against 16.9°. After: 0.80, 20.4° against 21.6°; with the hinges corrected (FX4) 0.81, 19.9° against 21.0°.

What it costs: the air no longer sees a real pitch of a part. A separate surface that twists in flight (an elevator that the air presses flat, a wing that washes out along a swept fold) is invisible to the air, though the display shows it. The stiff plane sees such shapes as shaped, so a bend set in the workshop still acts. The air mass term of the strip's turn ([D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) went with the pitch.

FX4 tried to give the air the bend inside a chord after all, by thin aerofoil theory per strip; it failed its acceptance, see [D69](#d69-the-air-does-not-see-bending-inside-a-chord).

Rejected:

| Alternative | Why not |
|---|---|
| Keep the pitch, couple each vortex to the paper under it (panel or point) | Modes of tabs, nose and keel layers grow from 5.5 m/s, a static divergence from 14.5 m/s |
| A finer lattice behind each crease | The stiff model would change, and with it every trim; out of scope for the flexible plane |
| A limit on the turn of a part | Hides the cause; the wing turn would still double with the number of modes |

## D61: The flight starts in the shape that balances the release load

Decided (FX3; since FX4 the caller sees the outcome, `Simulation::release_shape`, see [D68](#d68-one-fold-up-rule-with-and-without-bending)): `Simulation::flexible` starts the shape coordinates where the paper's springs balance the air load of the release state (`m ω² q = Q(q)`, the air of the bent plane renewed at each shape), with all rates at zero. `balance` in `src/flex/run.rs` finds it by a damped fixed point, at most 200 rounds of steps 0.3 of the way, until the shape changes by less than 1 µm. If it does not settle, the flight starts in the stiff shape, as before. Of 96 throws of the presets (5 to 30 m/s, 10° upward, clean and 3° off) one does not settle: `the_basic` at 30 m/s, 3° off, a plane that folds up from 15 m/s (`the_balance_at_release_of_every_preset_throw` in `crates/paper-lab/src/bending/release.rs`).

Why: the hand carries the plane up to the release speed over about a tenth of a second (our estimate, not measured), longer than a period of the first mode in air (0.1 s) and the time the air needs to damp it. The wings are therefore bent at the release. Started in the stiff shape, they jumped towards the balance of the release load and overshot it: 28° at 40 ms at 20 m/s, where the balance of the load of that moment is 13° to 20°.

Failing test first: `the_wings_start_bent_and_do_not_swing_past_their_bend_at_release` in `tests/flex_flight.rs`. At 20 m/s, 10° upward, nose 5° above the path: the largest part turn at the release is above 0.1 rad, and over the first 0.3 s it stays below 1.05 times that. Before [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load): 0° at the release, then 27.9°. After: 20.4° and 20.4°; with the hinges corrected (FX4) 19.9° and 19.9°.

What changed with it: the air on the flexible plane at the release is the air on the bent plane, not the stiff one. The test `the_air_on_a_flexible_plane_at_release_is_the_air_on_the_stiff_plane` (`tests/flex_air.rs`) asserted the opposite and was replaced by `the_bending_at_release_relieves_the_air_load_of_every_preset`: the air force on the bent preset at the release is below the stiff one (0.95 to 1.00 of it at 9 m/s). That the air of the flexible model equals the stiff air when nothing bends is still checked by `paper_that_moves_as_a_rigid_body_feels_the_air_of_the_stiff_plane` (`src/flex/air.rs`) and `a_plane_without_shape_coordinates_flies_as_the_stiff_plane_bit_for_bit`.

Rejected: start in the stiff shape and let the air damp the jump (the artificial transient above); start in the balance of the load 15 ms after the release, when the angle of attack has settled (needs a flight to find it, and the hand does not know it either).

## D62: The crease stiffness stays at 0.015 N until the owner's measurement

Decided (FX3): `StiffnessParams::crease_stiffness` stays 0.015 N. The sources found for FX3 give 0.016 to 0.028 N when scaled to 80 g/m², best value 0.025 N ([the literature](#how-far-the-paper-bends-checked)), but none measured 80 g/m² copy paper, and the scaling with the thickness squared is our assumption. Three times `κ` lowers the wing turn of the dart by a quarter only, and changing it changes step 1's report too. The owner's measurement below checks `κ` together with the paper's stiffness `D` and the hold. With its strip test for `D` and photos it can pick one of 0.015, 0.025 and 0.045 N, or say the dart lies outside them (FX4: the sag goes with about `κ^−0.39`, the measurement is good to a factor of 1.2 on `κ`). Without the strip test it can only say too soft, about right or too stiff. So `κ` changes only on a measurement with the strip test.

Since 2026-12-11: [research 13](../research/13-paper-stiffness.md#5-the-stiffness-of-a-crease) read Pradier first-hand. For folds opened by 90° to 115° it supports 0.015 N best, 0.025 N fits folds opened further, and 0.045 N has no support. The owner's first readings changed neither `κ` nor the paper ([D85](measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper)). The model's sag at place B of the new coin test goes with `κ^−0.31` and `D^−0.38` ([D84](measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places)); the exponent `κ^−0.39` and the factor 1.2 above belong to FX4's hold.

## D68: One fold-up rule with and without bending

Decided (FX4): "folded up" means the same in the app with the bending switch off and on. Both flights watch the mesh: a part that turns beyond `flex::FOLD_LIMIT` (45°) for `FOLD_TIME` (0.04 s) ends the flight ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)). With the switch off the app flies `Simulation::stiff_watched`, with it on `Simulation::flexible`.

Changed 2026-12-11: the rule holds for `paper-cli` too, and one function chooses the flight for both. `PaperFlight::new(plane, paper, throw, environment, aero)` in `paper-flight` (`sim/paper.rs`) takes a `Plane` (`Bendable` with its `FlexModel`, or `Unbendable` with its `FlightModel` alone) and a `PaperMode` (`Stiff` or `Bending`). A bendable plane flies `stiff_watched` with stiff paper and `flexible` with bending paper; an unbendable plane flies `Simulation::new` with either and never folds up. `paper-cli` flies the screen's stiff paper by default and the bending paper with `--bending`, both through this function; `--stiff` stays a stiff body that never folds up. Why: until then `paper-cli` flew `CheckedFlight` by default, so the `paper-cli` line that the session log keeps for a stiff throw did not land where the result card said (review R13, finding 2): The Stable at 25 m/s hit the wall behind the line after 1.19 s on the screen and folded up after 0.04 s in the tool; The Basic at 15 m/s dived 3.25 m in 0.42 s on the screen and folded up after 0.18 s in the tool.

`Simulation::stiff_watched(flex, throw, environment, aero)` is a stiff flight whose bending is watched. Its rigid body flies as `Simulation::new` flies it, bit for bit, and lands with the stiff plane's corners. Beside it the shape coordinates follow the air load of the bent plane as in a flexible flight, but that load does not act back on the rigid body. `shape()` returns `None`, so the plane is drawn stiff until it folds up; `watched_plane()` gives the plane bent by the watched shape, which the throw screen draws from the fold-up on ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)); `release_shape()` and `strains()` work as in a flexible flight.

Why: until FX4 the app's stiff flight was `CheckedFlight`, which ends a flight by the step-1 check of [D21](README.md#d21-folded-up-in-the-air) (30°, a linear model without the relief of a turned wing), while a flexible flight ended by the mesh at 45° with the relief. A throw could fold up in one mode and not in the other for reasons that had nothing to do with bending (review R11, "would mislead him", point 1). With one rule, what is left between the two modes is the bending's effect on the flight: a bent plane flies another path, meets other loads and may fold up where the stiff one does not, or the other way round.

How the throws of the presets end (10 to 30 m/s, 10° upward, clean and 3° off, 80 throws; `table_of_folding_up` in `tests/flex_flight.rs`), measured on 2026-12-11 with the force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) and the bent air renewed at every step ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)):

| Rule | Throws that fold up | Notes |
|---|---|---|
| Step-1 check, [D21](README.md#d21-folded-up-in-the-air) (`CheckedFlight`, flown only by tests since 2026-12-11) | 29 | `heavy_nosed`, `nakamura_lock`, `the_champ` and `the_stable` fold at 0.04 s, at the release, from 20 to 25 m/s |
| Watched stiff flight, [D68](#d68-one-fold-up-rule-with-and-without-bending) | 12 | `the_basic` from 10 m/s 3° off, clean from 25 m/s; `the_stable` 3° off from 15 m/s; `heavy_nosed` at 30 m/s 3° off |
| Flexible flight | 9 | `the_basic` only: from 10 m/s 3° off and from 15 m/s clean |

Every throw that the watched flight folds, step 1 folds too; step 1 folds 17 more. Against `main` before [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) (29, 13 and 9 throws), three endings changed: the flexible `the_basic` at 10 m/s 3° off folds after 0.46 s where it landed at 6.6 m; the watched `the_stable` at 30 m/s clean lands at −3.2 m where it folded after 1.36 s; the flexible `the_stable` at 30 m/s 3° off lands at 7.1 m where it folded at 0.04 s. FX4 had counted 26, 16 and 11; the changes between FX4 and `main` were not traced. The 45° limit is less strict than step 1's 30°, and the mesh lets the air relieve a turned wing.

Rejected:

| Option | Why not |
|---|---|
| Add the step-1 check to the flexible flight | Two rules in one flight, and the cruder one decides: step 1 folds the dart's neighbours at the release where the mesh turns them by less than 30° |
| Keep `CheckedFlight` for the stiff mode and accept the difference | The comparison the switch is for would show fold-ups that come from two models, not from bending |
| Give the flexible flight the 30° limit | The limit is not the difference: step 1 also has no relief and turns every part about a fixed fold line |

Cost: the watched flight integrates the shape coordinates as a flexible flight does, 0.035 to 0.046 s per second of flight natively, and needs the `FlexModel` (0.19 s natively, 0.65 to 0.75 s in WebAssembly) even with the switch off.

**The release shape.** A flexible or watched flight that finds no balance at the release ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) starts in the stiff shape. `Simulation::release_shape()` returns `Some(ReleaseShape::Balanced)` or `Some(ReleaseShape::Unsettled)`, and `None` for a stiff flight; before FX4 a caller could only notice the failure by shape sizes that were all exactly zero (review R11, finding 6).

**Strains.** `Simulation::strains()` records, for a flexible or watched flight, each moment from which a part turned beyond the fold limit, one record per stretch, as `CheckedFlight::strains` records the moments step 1 found a member folding. Empty for a stiff flight.

**Landing.** Since FX4 a flexible flight lands when a corner of the bent panels reaches the hall (`FlexModel::corners` inside the crate). Before, it used the stiff plane's corners; at 20° of wing turn a tip lies about 18 mm from its stiff place (review R11, "would mislead him", point 5). The dart thrown at the floor at 20 m/s, banked 60°, lands on a bent corner while no stiff corner has reached the floor (`a_flexible_flight_lands_with_the_corners_of_the_bent_plane`); in a glide the landing moves by less than a step. A watched flight lands with the stiff corners, as `Simulation::new`.

Failing tests first, in `tests/flex_flight.rs`: `a_watched_stiff_flight_flies_as_the_stiff_flight_bit_for_bit` (the dart at 10 m/s lands as the stiff flight, every state equal; `the_basic` at 15 m/s 3° off folds at 0.105 s, after a strain from 0.065 s), `the_release_shape_says_whether_the_balance_settled`, `a_flexible_flight_lands_with_the_corners_of_the_bent_plane`.

**What the app calls.** `Stepper::new` in `paper-app` (`throw_stage/flight/in_flight.rs`) calls `PaperFlight::new` with the plane of the airframe and the paper of the switch. The airframe builds the `Structure` and the `FlexModel` once (`throw_stage/flight/airframe.rs`); the `FlexModel` takes up to 0.75 s in the browser. With the switch on the app draws `flex.bent(shape)` for `simulation.shape()`; with it off `shape()` is `None` and the stiff plane is drawn. The steps by which the app moved from `CheckedFlight` to this rule are in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#d68-the-steps-for-the-app).

`CheckedFlight` and [D21](README.md#d21-folded-up-in-the-air) stay as they are, with their tests and the validation tables of [D21](README.md#d21-folded-up-in-the-air). Since 2026-12-11 no program flies them: the app and `paper-cli` fly `PaperFlight::new`, and only tests still call them: `tests/fold_up.rs`, `tests/report.rs` and the comparison in `table_of_folding_up` (`tests/flex_flight.rs`) of `paper-flight`, and one test of the app (`throw_stage/tests/bending.rs`, through `simulate_with_structure`).

## D69: The air does not see bending inside a chord

Decided (FX4): [D60](#d60-strips-do-not-pitch-with-the-bending) stays. No correction for the bend inside a strip's chord is added to the flight: not the hinge moment of a bent tab, not the lift of a wing bent along its length. The trim change of a tab pressed flat and the faster glide of a wing bent along its length (the prototype's [two smaller parts](#size-of-the-effect-for-the-classic-dart)) are therefore not in the flight.

Review R11 (finding 5) proposed to give the air what [D60](#d60-strips-do-not-pitch-with-the-bending) hides: the hinge moment of a bent tab and the lift of paper bent along a strip's chord. FX4 built two corrections offline and evaluated them on the held dart (probes in `crates/paper-lab/src/bending/coupling.rs` and `chordwise.rs`): the bend along every strip's chord, and option (a), the tabs alone. The acceptance was: the hinge moment restores and lies within 30 % of thin aerofoil theory, no mode grows below 30 m/s, the trim change is reported, the cost stays within budget. Both meet the first and fail the second, so neither is in the flight.

How the first correction was built (`a_chordwise_correction_of_thin_aerofoil_theory`): for each strip of the forward lattice and each mode, the paper's displacement along the strip's normal at 61 places along the chord, less the motion of the strip itself (which has no pitch, [D60](#d60-strips-do-not-pitch-with-the-bending)), went through a 2D lattice of 60 lumped vortices per chord. Its loads, times the strip's width and share, give an air stiffness `∂Q_k/∂q_l` (from the slope of the paper) and an air damping `∂Q_k/∂q̇_l` (from its rate), which were added to those of [D60](#d60-strips-do-not-pitch-with-the-bending) at 10 m/s and scaled with `V²` and `V`, as in [the growing mode at 42 Hz](#how-far-the-paper-bends-checked) and the rows of [D60](#d60-strips-do-not-pitch-with-the-bending).

| Check | Result |
|---|---|
| The 2D lattice against thin aerofoil theory, flaps of 15 / 25 / 30 % of the chord | Flap effectiveness `τ` 0.474 / 0.604 / 0.657, against Glauert's `1 − (θ_h − sin θ_h)/π` = 0.481 / 0.609 / 0.661 with `cos θ_h = 2E − 1`. Hinge moment `C_hδ` −0.925 / −0.957 / −0.976 on the flap chord, restoring; review R11 had −0.90 at 15 % by quadrature |
| The dart's tab turned tip up, through the strips that cross it, 10 m/s | `∂M/∂δ` = −2.9·10⁻⁴ N·m/rad: restoring, where the lattice's vortices gave +6.8·10⁻⁴ |
| Air stiffness on the modes, diagonal, 10 m/s, N/m | +0.45, +2.1, +8.6, +5.2, +2.2, +1.1, +2.0, +5.6, all driving, against `m ω²` of 2.0, 3.1, 5.7, 3.4, 4.3, 3.8, 6.8, 13.2. [D60](#d60-strips-do-not-pitch-with-the-bending) alone: −0.18 to +0.24 |
| A mode of the held dart grows from | 7.0 m/s. [D60](#d60-strips-do-not-pitch-with-the-bending) alone: 35.5 m/s. The acceptance asked for none below 30 m/s |
| Camber only: the straight line along the chord taken out of each displacement | Diagonal +0.02 to +5.7 N/m; grows from 7.5 m/s |
| Scaled by a slender wing's share of the 2D lift slope, `A/4` = 0.10 for the dart's aspect ratio of 0.42 (Jones) | Grows from 20.5 m/s with the pitch, 22.0 m/s camber only |
| Option (a) of R11: only the tabs. On the 8 strips that a tab's crease crosses, the tab's turn against the paper ahead of the crease meets the 2D air (its hinge moment and, through `τ`, its lift); that load works on the whole motion of each mode (`the_hinge_moment_and_lift_of_the_tabs_by_thin_aerofoil_theory`) | Hinge moment, strip by strip with `C_hδ(E)`: −6.0·10⁻⁴ N·m/rad for both tabs at 10 m/s, restoring; the tab of part 1 turned about its real fold line through the same 2D air: −2.9·10⁻⁴, 4 % from half of that. Air stiffness on the modes: −1.4 to +2.2 N/m, mode 7 driven. **A mode grows from 8.0 m/s** |

Why it fails: the hinge moment is right and restores; what drives a mode is the lift that the turned tab adds (`τ`), which works on the bending of the wing ahead of it. And strip theory in 2D does not fit a slender dart. Its strips run along a chord of up to 0.28 m on a wing of aspect ratio 0.42, where the 2D lift slope `2π` is ten times what slender-wing theory gives. And in quasi-steady 2D theory the air pushes every bending along the chord further, as it pushes a sail: the air stiffness of camber is positive. The tab's hinge moment alone restores; the modes that also bend the wing are driven, through the tab's lift in option (a) and through every bend in the full correction. A real dart does not flutter at 7 m/s, so the correction is wrong, not the dart.

What could work, not built in FX4: a lattice of the bent air with panel edges on the creases and several panels behind each (option (b) of R11), used only for the change of the load that `LatticeChanges` keeps, so that the stiff trim stays; or slender-wing theory per station along the chord. Both are larger than one round. The trim change of a tab bent flat is therefore not in the flight; review R11 estimated it at about 0.9° of trim for the dart at 20 m/s, from 1.6° of tab bend and the figures of [Size of the effect](#size-of-the-effect-for-the-classic-dart); that is arithmetic, not a flight.

Failing test first: none, since nothing was shipped. The two probes (`a_chordwise_correction_of_thin_aerofoil_theory`, `the_hinge_moment_and_lift_of_the_tabs_by_thin_aerofoil_theory`) stay as the record of the attempt.

Rejected:

| Option | Why not |
|---|---|
| Ship the 2D correction | A mode of the held dart grows from 7 m/s, below every throw |
| Ship it scaled by `A/4` | Still grows from 20.5 m/s; the factor is a guess, not a model of the bent air |
| Option (a) of R11: hinge moment and `τ` on the strips a crease crosses | A mode grows from 8.0 m/s |
| The hinge moment alone, without the tab's lift | It restores and cannot drive a mode, but it is half of one physical load: the same theory says the turned tab also lifts, and that half drives. Shipping one half would be a choice of the convenient term, not a model |

## D70: The flight keeps the 12 mm mesh, with its offset stated

Decided (FX4, review R11b point 6): `MESH_EDGE` stays 12 mm. The owner's measurement and its table use a 4 mm mesh, which has converged (3 mm changes the sag by less than 1 %); the flight's mesh is softer. The offset, measured on the dart: the coin sags 24 % more, the free wing turns about 10 % further in the glide (5.0° against 4.5° on 6 mm), and the first mode swings at 12.9 Hz against 13.6 Hz on 8 mm and 14.3 Hz on 4 mm ([the owner's measurement](#the-owners-measurement)). So when the owner's result picks a row of the table, the flights with that `κ` overstate the bending by about 10 % to 20 %.

Why not finer: on the 8 mm mesh `FlexModel::new` takes 0.28 to 0.33 s for the dart natively (0.18 to 0.23 s at 12 mm, on a machine with a load of 27), inside the budget, but two checks of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) fail: with 6 modes `heavy_nosed` (glued) loses more than 10 % of its largest part turn, and at 25 m/s one mode flies the dart 11.1 m against 12.9 m with eight. Those checks guard that the modes kept carry the bending; a finer mesh that fails them would trade a known offset for an unknown error. The 6 mm mesh takes 0.76 to 0.81 s natively, beyond the budget.

Rejected:

| Option | Why not |
|---|---|
| 8 mm now | The two [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) checks above fail |
| Scale `κ` and `D` of the flight to make up the offset | The coin and the glide load the mesh differently (24 % against 10 %), so one factor cannot fix both |

Reopen when: the two [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) checks are understood on 8 mm, or the owner's measurement lands where 10 % to 20 % matters.

**Tried again on 2026-12-11 (slice N2).** [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) of the design for the next model chose 8 mm for the flight and missed the checks above. The slice built it, with the force of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and the renewal at every step of [D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice), and the checks failed again:

- `six_modes_carry_the_turn_of_every_part_in_the_glide_of_every_preset`: `heavy_nosed` with glued layers, 6 modes turn its largest part by 5.94° where the full mesh turns it by 5.40°, 10.2 % against the bound of 10 %. The other 15 cases lie within 0.979 and 1.009.
- `the_basic_thrown_at_fifteen_metres_per_second_folds_up` ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)): on 8 mm `the_basic` at 15 m/s lands after 2.95 m and 1.68 s instead of folding up, and at 10 m/s 3° off it lands at 6.8 m instead of folding up. No other throw of `table_of_folding_up` changes between folding up and not.
- The second check named above, one mode against eight at 25 m/s, is no longer asserted on the distance since [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others); 8 modes against 16 on the largest part turn replaces it ([D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)). Neither was measured on 8 mm.

The owner's hard throws across meshes, renewed at every step, with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), loose layers (`the_hard_throws_on_three_meshes` in `src/sim/mod.rs`, an ignored probe that prints and asserts nothing):

| The owner's throw | 12 mm | 12 mm, quarter step | 8 mm | 8 mm, quarter step | 6 mm |
|---|---|---|---|---|---|
| 25 m/s, 16.8° up | 46.1° | 45.6° | 42.8° | 42.4° | 42.8° |
| 27 m/s, 6.5° up | 50.5° | 49.9° | 45.6° | 45.2° | 46.5° |
| 30.5 m/s, 16.8° up | 75.6° | 72.9° | 50.3° | 49.7° | 52.7° |

So the 12 mm mesh turns the parts of these throws 8 % to 11 % further than 8 and 6 mm up to 27 m/s, which agree within 2 %; at 30.5 m/s, far past the fold limit, the gap is 50 %. The build of the 8 mm shapes took 0.77 to 1.20 s natively and 0.93 to 1.72 s in WebAssembly (Node), on a machine with a load of 30 to 38 that also made the stiff flight twice as slow as usual; those numbers are not comparable with the budget.

The flight stays at 12 mm. The bending experiments found that the linear modes are 28 % to 130 % too soft beyond a few degrees of slope ([D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)); the mesh's offset of about 10 % is small against that, and a finer mesh would refine a method that is due to be replaced. The mesh is chosen again when [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) picks a method.

## D105: The mesh solved with exact angles is the reference for bending

Decided 2026-12-11 in [the design for the next model](next-model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) and built the same day (slice N3) as code for tests and probes.

**Decision.** The balance of the mesh of [D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane) under a load is solved with exact angles and lengths. That solver is the reference for bending: the hanging sheet, the coin on the wing and a held sheet are checked against sources with it, the predictions for [the owner's measurements](measurements.md) come from it, and a method for bending inside a part ([D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)) is tested against it. It does not run in a flight.

**Where it is.** `crates/paper-flight/src/flex/energy/exact.rs` (the energy, its forces and its tangent stiffness at any shape), `energy/dual.rs` (the second derivatives of a hinge's angle and of a tie's height) and `energy/balance.rs` (the solver). All three are compiled for the tests and for the experiments of `paper-lab` only, as `flex/targets/` is, behind `#[cfg(any(test, feature = "lab"))]` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)). The program builds without the feature `lab`, so no build of the program contains the solver and no flight can reach it. The targets are tests in `flex/targets/hanging.rs`, `flex/targets/held.rs` and `flex/targets/exact_coin.rs`; the tables below come from the probes in the files of the same names in `crates/paper-lab/src/bending/`.

**The energy.** The same springs as the flight's stiffness matrix, without its small-angle step:

- Stretch: Green's strain of each triangle, which a turn of any size leaves at zero.
- Hinges: `k (θ − θ₀)² / 2` with the real angle `θ` between two triangles.
- Ties of loose layers: the height of a point above the plane of the triangle under it, along that triangle's normal as it is now. The exact tie is built for loose layers only.

In the stiff shape its second derivative is the flight's stiffness matrix (to rounding without ties, within 10⁻⁴ with them), and under a load that moves the mesh by far less than the paper's thickness its balance is the answer of that matrix.

**The solver.** Newton's method with full steps and a new tangent stiffness at every step. The load is put on in one part first. Where a step fails (a tangent without a Cholesky factor, or no balance within 25 steps) the part is halved, and it is doubled again after a part that balanced. Below a part of 10⁻⁴ of the load it stops and reports that there is no balance; a shape counts as a balance only if the tangent stiffness there has a factor, so it is stable. The method has no arc-length control: it cannot follow a mesh that snaps through. Where the mesh jumps to another balance at some load, the halving walks up to that load from below and stops there with "no balance". For that case `balance_in_parts` puts the load on in parts of a fixed size, and a part that fails together with the next ones; it can step over a jump, and which balance it finds beyond depends on the size of the parts (see "Where the solver stops"). A tangent kept from the stiff shape (the first design's cheaper iteration) and a line search on the energy do not converge here.

**The targets.** Each is a test with its source in its doc comment.

| Target | Source | The reference gives | Test |
|---|---|---|---|
| A hanging strip that is narrow against its curl follows the heavy elastica with the bending stiffness that its mesh shows with small angles | The moment balance of a rod that cannot stretch (Rohde 1953 is the usual reference); the number from `HangingSheet` in `flex/targets/sheet.rs`. The stiffness is read off the mesh's stiffness matrix with the beam formula | A strip 2 mm wide with 3, 4, 5 and 6 triangles across at 74 mm (a drop of 15 mm) and with 4 and 5 across at 148.5 mm (a drop of 98 mm): −0.1 % each | within 1 % on each mesh |
| The owner's hanging sheet, 210 mm wide, follows the elastica with the stiffness of a plate, `D / (1 − ν²)` with the mesh's `ν` of 1/3 | Plate theory: a wide sheet bends as a cylinder (Timoshenko and Woinowsky-Krieger, "Theory of Plates and Shells", article 1; the change from strip to plate with `b²/(R t)` is Searle's, 1908, and Ashwell's, 1950, neither read in the original, see [Sources](#sources)) | 74 mm: +6.6, +4.7, +3.8 and +2.6 % at 6, 4, 3 and 2 mm. 148.5 mm at 6 mm: −0.2 % | within 5 % at 3 mm and nearer than at 6 mm; the half sheet within 2 % |
| The owner's reading at 74 mm, 13 to 17 mm, with the `D` of 1.9·10⁻⁴ N·m that his reading gives | [The owner, 2026-12-11](measurements.md#the-papers-bending-stiffness) | 13.9 mm at 3 mm, 13.7 mm at 2 mm | a check of consistency, not a target that is met: `D` comes from this very reading, so the row says only that the mesh and the strip's elastica lie less than 13 % apart |
| The coin at the wing's rear corner (place A), his sheet: he read 22 to 27 mm | [The owner, 2026-12-11](measurements.md#the-coin-on-the-wing) | 24 to 30 mm over the holds (firmest, pinch, two books), `D` (1.9 and 3.0·10⁻⁴ N·m), the stretch stiffness (the program's and 0.55 times it) and meshes of 8 to 4 mm | not decided. The test holds only that the reference with the firmest hold overlaps his reading (25.8, 24.2, 27.2 and 25.6 mm at 8 mm) |
| The same with the pinch that his photo shows and the program's stretch stiffness: all of the reference inside his reading | The same | 28.0 and 26.6 mm on the 8 mm mesh of the test, one of two inside; 28.7 and 27.4 mm at 4 mm | **fails**; ignored with the numbers of its mesh, the band is his reading |
| The coin at place B | The owner, not measured yet | 8.4 to 10.8 mm with his sheet, 8.2 to 9.9 mm with the program's paper (meshes of 12 to 4 mm, the program's stretch stiffness and 0.55 times it) | held back: ignored with "waits for the owner's measurement" |
| A blank A4 sheet held at a corner and at a short edge (a grip of 30 mm), loaded until it slopes by 20°, bends one way, and by the same amount whatever its stretch stiffness | Gauss's Theorema Egregium: a flat sheet bent without stretch can only curl one way; paper stretches far less easily than it bends | The area its normals cover: 0.0018 and 0.0027 sr on the 12 mm mesh, against 0.037 and 0.094 sr for the mesh with small angles, which makes a dome. Four times the stretch stiffness halves that area and moves the furthest point by 1 % | below a tenth of the small-angle mesh's area; four times the stretch stiffness: below 0.6 of the area and within 3 % in the bend. The size of the bend has no source and is not bounded |
| A balance's holds carry the load and its moment | Newton's third law on the whole mesh | Force and moment left over below 10⁻⁵ of the load | asserted |
| A small load bends the mesh as its stiffness matrix says | Plate theory: geometry counts once the deflection reaches the thickness | Every point within 10⁻³ of the largest deflection, at 0.015 mm of sag | asserted |

**What the hanging sheet showed.** The design expected the mesh to converge to the elastica with `D` and took "within 4 % at 6 mm" as the sign. It does not: the whole sheet passes the strip's elastica on its way to the plate's, which lies 10.6 % lower at 74 mm.

| Width of the sheet | `b² / (R t)` at 74 mm | Drop against the strip's elastica, 74 mm, finest mesh | Against the plate's |
|---|---|---|---|
| 1 mm | 0.1 | −1.2 % (0.25 mm mesh) | +10.4 % |
| 2 mm | 0.5 | −1.1 % (0.5 mm) | +10.6 % |
| 6 mm | 4 | −3.0 % (1 mm) | +8.4 % |
| 24 mm | 65 | −7.7 % (2 mm) | +3.2 % |
| 210 mm | 5000 | −8.2 % (2 mm) | +2.6 % |

That is what plate theory says a sheet of the mesh's material must do, and the mesh shows the change from strip to plate at the width where Searle's number says it happens. It has two consequences that this slice records and does not change:

- The `D` of the owner's sheet, 1.9·10⁻⁴ N·m, comes from the drop of a whole sheet through the strip's elastica. The mesh with that `D` drops 13.7 to 13.9 mm where the elastica drops 15.0 mm. That it is still inside his reading says little, because the `D` comes from that reading. Read through the mesh instead, the same drop means a `D` of 1.7·10⁻⁴ N·m. So every number "with his sheet" on these pages uses a wing 12.5 % stiffer than his sheet read: with 1.69·10⁻⁴ N·m the coin between two books drops the corner 0.3 to 0.4 mm further and place B 0.1 mm further. Which `D` the program's `PaperStiffness` should mean, the strip's or the plate's, is an [open question for the owner](next-model.md#open-questions-and-the-experiments-that-answer-them).
- The mesh's plate is stiffer than its strip by 12.5 %, because its hinges have a Poisson's ratio of 1/3 ([D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)). For paper the sources give about 5 % ([research 13](../research/13-paper-stiffness.md)). The hinges get `D / (1 − 1/9)` so that a narrow strip of the linear mesh matches the beam formula (FX4); a wide sheet with exact angles is then 12.5 % stiffer than `D`.

**A weakness of the mesh: narrow strips.** The rows for 1 mm and 2 mm above are one mesh each, and a narrow strip depends on its mesh. By the number of triangles across it (2, 3, 4, 5, 6, 8 and 10), a strip 2 mm wide at 74 mm is off the strip's elastica by +13.0, +3.4, −1.1, −4.3, −1.2, −1.2 and −6.5 %, and a strip 1 mm wide by +12.4, +3.0, −1.2, −4.3, −1.1, −1.0 and +1.3 %. The scatter does not shrink as the mesh gets finer. It is the mesh and not the solver: the mesh with small angles is off the beam formula by the same amounts, and against the elastica with the stiffness that each mesh shows with small angles all 21 meshes of the probe `a_narrow_hanging_strip_by_the_triangles_across_it` lie within 0.5 %. So a part of a plane that is only a few triangles wide bends with a stiffness that is off by up to 7 %, and by 13 % with two triangles across. The first form of this target (within 2 % with 4 triangles across, and nearer than with 2) tested one mesh and would have failed with 5 or 10 across; review R23 found that.

**The one stiffness without a measurement.** How easily the paper stretches in its plane is not measured for the owner's sheet. The program's value (`STRETCH_MODULUS`, 4·10⁹ Pa, so 4·10⁵ N/m for 0.1 mm) is a tensile measurement of another paper, copy paper of 65 g/m² (see "Paper values" under [D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)). Plate theory gives his sheet 2.2·10⁵ N/m from its own bending stiffness (`12 D / t²` with 1.9 and 1.8·10⁻⁴ N·m and 0.1 mm), which is 0.55 times the program's value. An earlier version of this section said that the program's value came from the bending stiffness by plate theory; that was wrong (review R23).

The coin's drop at the corner depends on the stretch stiffness, most with the firmest hold. The owner's sheet (1.9·10⁻⁴ N·m), drop of K in mm on meshes of 8 / 6 / 4 mm:

| Hold | A quarter of the program's stretch stiffness | 0.55 times, from his bending | The program's | Four times |
|---|---|---|---|---|
| Firmest | 28.6 / 29.0 / 28.9 | 27.2 / 27.9 / 27.1 | 25.8 / 26.7 / 25.3 | 11.9 / 11.6 / no balance |
| Pinch | 30.0 / 30.9 / 30.8 | 29.0 / 30.1 / 29.7 | 28.0 / 29.5 / 28.7 | 25.4 / 26.5 / 25.5 |
| Two books | 29.8 / 31.3 / 30.7 | 28.8 / 30.4 / 29.7 | 27.7 / 29.8 / 28.6 | 24.9 / 26.6 / no balance |

With the firmest hold, four times the value halves the drop, from the first tenth of the coin's weight on (1.4 against 3.4 mm): the wing is already curved by its own weight, and a curved sheet resists bending in proportion to its stretch stiffness, as a tape measure does. With a pinch or the books it changes the drop by about 10 % down and 5 % to 7 % up.

So the coin at the corner does not decide between the holds or the stiffnesses. He read 22 to 27 mm; the reference gives 24 to 30 mm. With the firmest hold it is inside his reading with the program's stretch stiffness (23.8 to 26.7 mm for both `D`) and above it with the stretch stiffness from his bending and `D` 1.9·10⁻⁴ N·m (27.1 to 27.9 mm; 25.6 to 26.3 mm with 3.0·10⁻⁴). His photo shows fingers that reach the folds; it cannot tell a pinch 5 mm below the folds from a firmer hold. Nothing in the mesh is fitted to the reading.

**Where the solver stops.** With the program's stretch stiffness and the coin put on as one load, the solver reports no balance at place A in 2 of the 36 coin cases (three papers, three holds, four meshes): the owner's sheet (1.9·10⁻⁴ N·m) on the 12 mm mesh with the firmest hold and with the books, at 0.33 and 0.11 of the coin's weight. With four times the stretch stiffness it is 9 of 36.

Both cases have a balance. With the coin put on in 50 equal parts (`balance_in_parts`, the probe `the_coin_in_the_corner_put_on_in_fiftieths`) the corner drops by 29.15 mm with the firmest hold and by 29.85 mm between the books. On the way the 12 mm mesh gives way in small jumps:

- Firmest hold: K drops by 1.6, 1.1 and 0.9 mm in the single parts that end at 0.38, 0.12 and 0.62 of the coin, where a mean part moves it by 0.6 mm.
- Two books: the part from 0.68 to 0.70 of the coin finds no balance alone and is stepped over together with the next two.
- The halving of `balance` walks up to such a jump from below, where the tangent stiffness loses its factor, and stops there.
- Review R23 found the jumps, and also that the way back differs: with the firmest hold the corner lies 0.5 to 0.6 mm lower between 0.44 and 0.60 of the coin when the coin is taken off again, so the 12 mm mesh has two stable balances at one load there. That run was not repeated here.

What follows:

- "No balance" from the solver means that it found none on its way. It does not mean that the mesh has none. An earlier version of this section concluded, from a 6 mm case that never failed, that Newton's method had failed and the wing had not given way. Both halves were wrong: the 12 mm wing does give way, in jumps of up to 1 mm.
- Numbers of the 12 mm mesh with the owner's sheet depend on how the load is put on, by up to about 0.6 mm (2 %). The 8 mm and 6 mm meshes with the firmest hold show no jump: the largest parts follow each other at the start and move K by 0.7 mm. The reference case of experiment E2 (the program's paper between two books on 12 mm) has one jump of about 0.3 mm: the part that ends at 0.66 of the coin moves K by 0.78 mm, the parts beside it by 0.44 to 0.49 mm (those two from the review's log). Its drop is the same 27.74 mm in one load and in parts.
- `balance` is unchanged. It already puts the whole load on first, so a larger first step is not what is missing. A rule that steps over a failed part would turn its "no balance" into a number on a branch that the step size picks. `balance_in_parts` does this openly, and a result found with it is marked as such. Arc-length control, which would follow the mesh through a jump, is not built.

**Cost.** One Newton step with its new factor takes about 0.02 s at 400 points, 0.1 s at 1300, 0.3 s at 2900 and 0.8 to 1.2 s at 5000 (one thread, a shared machine). A balance takes 10 to 170 steps. That is too slow for a flight and fine for a test: the tests of this decision take under a minute together.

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

/// The shape a bending flight starts in (D61; added in FX4).
pub enum ReleaseShape { Balanced, Unsettled }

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
```

**`paper-flight`, `Simulation`:**

```rust
impl Simulation {
    /// A flight of a plane that bends. With `flex.coordinates() == 0` it is the flight of `Simulation::new`.
    pub fn flexible(flex: Arc<FlexModel>, throw: ThrowParams, environment: Environment, aero: AeroParams)
        -> Result<Simulation, SimulationError>;
    /// A stiff flight whose bending is watched for folding up (D68, FX4).
    pub fn stiff_watched(flex: Arc<FlexModel>, throw: ThrowParams, environment: Environment, aero: AeroParams)
        -> Result<Simulation, SimulationError>;
    /// The bending now. `None` for a stiff flight and a watched one.
    pub fn shape(&self) -> Option<&Shape>;
    /// Whether the flight started in the balance of D61 (FX4). `None` for a stiff flight.
    pub fn release_shape(&self) -> Option<ReleaseShape>;
    /// The moments a part turned beyond `FOLD_LIMIT`, one per stretch (FX4).
    pub fn strains(&self) -> &[Strain];
    /// Advances one step. A flexible flight can end by folding up.
    pub fn advance(&mut self) -> Option<Ending>;
    /// How the flight ended; `None` while the plane is in the air.
    pub fn ending(&self) -> Option<Ending>;
}
```

The code differs from this contract in three things: `frequencies` returns a `Vec`, `bent` works in the plane frame (the frame of the `PlaneGeometry`, which the renderer takes), and `FlexError` has a third case, `Mechanism`. `Simulation::flexible` fails as `Simulation::new` fails, with a `SimulationError`: the flight model inside the `FlexModel` is built already, so a `ModelError` cannot happen there. `ending` is new.

`Simulation::step` keeps returning `Option<Landing>`, for flexible flights as well; a flexible flight that folded up returns `None` from then on. `StiffnessParams::fold_limit` keeps its meaning for the stiffness check: where the beam formulas stop to hold. The flexible flight has its own constant, `flex::FOLD_LIMIT`.

Invariants:

- A `Shape` belongs to one `FlexModel`. Its fields are private and it has no public constructor other than `FlexModel::at_rest`.
- `FlexModel::bent(&at_rest())` is the `PlaneGeometry` it was built from, within 10⁻⁹ m.
- The modes move neither the centre of mass nor the momentum of the plane: `Σ m_i φ_ik` and `Σ m_i X_i × φ_ik` are zero within 10⁻⁹ of their natural scale.

**Renderer.** Nothing new in its interface. `PlacedPlane::geometry` takes the bent `PlaneGeometry` of the frame, and `PaperMesh::follow` brings the mesh to it: the fold animation already moves panels as flat pieces and remakes the joints between them. Where two panels no longer meet exactly, because the paper bends inside them, `follow` remakes the joint in the room it has.

**App.** The throw stage builds the `FlexModel` with the airframe. When "Paper bends" is on it flies `Simulation::flexible` through `PaperFlight::new` and passes `flex.bent(sim.shape())` to the renderer every frame. A recorded flight stores the `Shape` with each sample (16 numbers). The HUD can show the largest of `part_turns`. The report, the handling values and the trim analysis keep using the stiff shape.

## Checks

Each row is a test with its number. "Prototype" is the value of the prototype where there is one; "Build" the value of the built model (W1 to W3), from the test that checks the row.

| Check | Expected | Prototype | Build |
|---|---|---|---|
| Flat strip 80 mm by 40 mm held at one end, `D` = 2.6·10⁻⁴ N·m, mesh edge 5 mm: sag under its weight | Within 2 % of 15.45 mm, the beam formula with `D` (up to FX3: 17.38 mm with `D·8/9`) | 17.50 mm against 17.38, +0.7 % | 15.41 mm, −0.2 % (FX4; before 17.34 against 17.38) |
| The same, mesh edge 10 mm | Within 8 % | 18.39 mm, +5.8 % | 16.83 mm against 15.45, +9.0 % (FX4; before 18.94 against 17.38). **Fails the 8 %**; the test allows 10 %. The mesh of the build lays its triangles differently; at 5 mm it converges |
| The same, first frequency, mesh edge 5 mm | Within 2 % of 4.984 Hz (up to FX3: 4.70 Hz) | 4.68 Hz against 4.70 | 4.989 Hz (FX4; before 4.703 against 4.70) |
| Creased strip (100 mm, walls of 25 mm at 15° from the vertical), mesh edge 4 mm: sag | 0.9 to 1.1 of the beam formula | 1.01 | 1.008 |
| Flap of 50 mm on a held crease, `κ` = 0.015 N, mesh edge 4 mm: sag against the formula of step 1 | Within 10 % | +8.5 % | +1.0 % (FX4; before +5.4 %) |
| The sag of step 1: the same flap, through `Structure::bending` and through the mesh | Within 15 % of each other | Not run through `Structure` | 1.035 (FX4; before 1.081), free flap |
| A fold opened by a torque: the crease turns by `torque / (κ · length)` and returns to its rest angle when the torque goes | Within 5 %; back within 10⁻⁶ rad | Not measured | 7.6394° against 7.6394°; back |
| Mass, centre of mass and inertia of the mesh against the `FlightModel` | Within 10⁻⁶ relative | Mass 4.990 g on both | Exact moments within 10⁻⁶. The lumped masses of the points: inertia within 3 % (0.5 % to 1.8 %), so the test allows 3 % for them |
| 6 modes against the full mesh under the glide load of every preset: largest part turn | Within 10 % | Dart 1.00; other presets 0.97 to 1.01; `front_four` 0.87 to 0.91, see the risks | Loose 0.974 to 1.009, glued 0.988 to 1.078 (`the_champ`) (FX4) |
| A plane with every stiffness times 10⁴: number of modes kept | Zero; the flight is equal to the stiff flight bit for bit | By construction | Zero; bit for bit |
| A plane with every stiffness times 25: distance of a throw at 10 m/s against the stiff plane | Within 1 % | Not measured | 12.377 m against 12.375 m, +0.02 % (FX4; before 12.425 m) |
| Turned normals against the reshaped plane, dart, wing turn 10°: lift | Within 2 % | 0.919 against 0.913 | 0.930 against 0.913, 1.9 % |
| No air, no damping, one mode plucked: energy of the mode over 1 s | Never above its start; at 88 Hz at least 0.985 of it | 0.9875 (RK4 amplification factor) | Never above; 0.99912 at 56.7 Hz, the fastest mode of the dart (FX4) |
| In air, a full flight: the energy guard of the stiff model, with the shape energy counted | Does not act more often than on the stiff flight | Not measured | Acts in no step of the dart's 6 corpus throws, stiff or flexible. A weak check |
| Halved physics step, dart thrown at 15 m/s: distance | Changes by less than 0.5 % | Not measured. The frequency of a mode at 88 Hz changes by 0.005 % | 15.3473 m against 15.3470 m, 0.002 % (with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and the renewal every step; after [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load) 15.2104 m against 15.2095 m) |
| The owner's hard throws at 25 and 27 m/s: largest turn of a part at the step and at a quarter of it ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice), [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)) | Within 2 % | | 46.1° against 45.6°, 50.5° against 49.9° |
| Cost of a flexible flight on top of the stiff one, classic dart, one thread, native | At most 0.2 s per second of flight | 0.12 s from measured parts | 0.035 to 0.046 s, before [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm); since [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) once on the rented machine, 0.085 s for the bending flight (experiment E2, [Cost](#cost)) |
| The same in the browser, WebAssembly, one thread | At most 0.4 s per second of flight | Not measured | 0.074 to 0.090 s in Node 26 (V8), not in a browser, before [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm); not measured since |
| `FlexModel::new`, classic dart, native | At most 0.5 s | 0.45 s from measured parts (138 ms and 120 solves of 2.37 ms) | 0.185 s |
| The same in the browser | At most 1.5 s | Not measured | 0.65 to 0.75 s in Node 26 |
| The factors of the lattice matrices, kept for the bent air ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)): memory | Not planned | | 0.13 to 0.46 MB per plane (`front_four`, largest piece 144 vortices) |
| The air damps every mode of the dart, 15 m/s, nose 5° above the path | Not planned; added after the per-panel coupling failed it ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)) | | `∂Q/∂q̇` from −0.00002 to −0.026 N·s/m (after [D60](#d60-strips-do-not-pitch-with-the-bending)) |
| The dart held at 20 m/s, 5°: bending relieves the load; 8 modes turn the wings within 15 % of one mode ([D60](#d60-strips-do-not-pitch-with-the-bending)) | Added in FX3 | | Load 0.81 of the stiff one; 19.9° against 21.0° (FX4) |
| Hard throws at 7 to 30 m/s: first mode against all modes, wing turn within 15 %, distance within 10 % up to 20 m/s (up to 25 m/s before [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), see [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)) | Added in FX3; replaces "within 35 % of the prototype" | | Within 6 %; distance within 0.1 m up to 20 m/s, 1.7 m (13 %) at 25 m/s, not asserted ([Hard throws, flown](#size-of-the-effect-for-the-classic-dart)) |
| Release at 20 m/s: wings bent at the release, no swing past that bend in 0.3 s ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) | Added in FX3 | | 19.9° at the release and at most (FX4) |
| The air force on every preset at the release, flexible against stiff, 9 m/s ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) | Below the stiff one | | 0.951 (`the_basic`) to 0.999 (`front_four`) (FX4) |
| A preset thrown too hard folds up ([D49](#d49-folded-up-is-a-state-that-the-bending-reaches)): `the_basic` at 15 m/s; the dart at 30 m/s lands | Added in FX3; replaces the dart folding up at 30 m/s | | `the_basic` folds after 0.40 s; dart lands at 9.2 m, 28.1° (FX4) |

## Build plan

The build ran in the workstreams W0 to W5 (2026-12-10). W0 to W4 are built. W5, flying every preset flexible and retrimming the presets for bending, was not done: the presets are trimmed as stiff planes. The plan with its risks is in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#build-plan).

## What changes in the flights of the presets

### Measured in the build

Every preset, loose layers, stiff against flexible, thrown as the corpus test throws it (10° upward, the nose 5° above the path, clean or 3° off in yaw and bank) and clean at 20 m/s (`table_of_the_presets` in `tests/flex_flight.rs`), measured again on 2026-12-11 with the force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) in both flights and the bent air renewed at every step ([D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)). Against FX4's table (before both) most distances moved by up to a few tenths of a metre; the classes that changed are those of flights already unstable when stiff, and `the_basic` at 10 m/s 3° off now folds up. Distance: of the landing point from the release along the hall; for a flight that folded up, of the place where it folded. Class: of `FlightReport`. Largest part turn: of any part against its fold line; above 45° the flight folds up if the turn lasts 0.04 s.

| Preset | Throw | Stiff: distance, time, class | Flexible: distance, time, class | Largest part turn |
|---|---|---|---|---|
| `classic_dart` | 5 m/s clean | 5.2 m, 1.20 s, glide | 5.2 m, 1.20 s, glide | 3° |
| `classic_dart` | 5 m/s sloppy | 5.2 m, 1.20 s, glide | 5.2 m, 1.19 s, glide | 4° |
| `classic_dart` | 10 m/s clean | 12.4 m, 2.33 s, glide | 12.5 m, 2.32 s, glide | 8° |
| `classic_dart` | 10 m/s sloppy | 12.4 m, 2.33 s, glide | 12.4 m, 2.31 s, glide | 17° |
| `classic_dart` | 15 m/s clean | 15.2 m, 3.01 s, glide | 15.3 m, 3.01 s, glide | 14° |
| `classic_dart` | 15 m/s sloppy | 15.1 m, 3.01 s, glide | 15.4 m, 3.01 s, glide | 34° |
| `classic_dart` | 20 m/s clean | 14.0 m, 3.34 s, stall and recovery | 14.1 m, 3.35 s, stall and recovery | 20° |
| `front_four` | 5 m/s clean | 6.5 m, 2.77 s, 2 stalls | 6.4 m, 2.76 s, 2 stalls | 2° |
| `front_four` | 5 m/s sloppy | 6.0 m, 2.89 s, stall and recovery | 5.6 m, 2.85 s, 2 stalls | 2° |
| `front_four` | 10 m/s clean | -9.0 m, 5.42 s, 2 stalls | -9.0 m, 5.42 s, 2 stalls | 5° |
| `front_four` | 10 m/s sloppy | 4.8 m, 6.09 s, turned away right 300° | 3.6 m, 5.66 s, rolled over left | 5° |
| `front_four` | 15 m/s clean | 19.5 m, 9.40 s, loop (1) | 19.8 m, 9.59 s, loop (1) | 8° |
| `front_four` | 15 m/s sloppy | 18.2 m, 9.39 s, rolled over right | 13.6 m, 9.05 s, turned away left 149° | 9° |
| `front_four` | 20 m/s clean | 24.8 m, 12.21 s, 3 stalls | 9.6 m, 9.45 s, 2 stalls | 12° |
| `heavy_nosed` | 5 m/s clean | 5.6 m, 1.30 s, glide | 5.6 m, 1.29 s, glide | 5° |
| `heavy_nosed` | 5 m/s sloppy | 5.4 m, 1.26 s, glide | 5.4 m, 1.25 s, glide | 5° |
| `heavy_nosed` | 10 m/s clean | 11.1 m, 2.44 s, glide | 11.2 m, 2.44 s, glide | 11° |
| `heavy_nosed` | 10 m/s sloppy | 11.2 m, 2.39 s, turned away right 28° | 11.3 m, 2.38 s, turned away right 19° | 14° |
| `heavy_nosed` | 15 m/s clean | 8.3 m, 2.77 s, stall and recovery | 2.5 m, 2.83 s, stall and recovery | 20° |
| `heavy_nosed` | 15 m/s sloppy | 11.9 m, 3.28 s, rolled over right | 12.3 m, 3.07 s, stall and recovery | 26° |
| `heavy_nosed` | 20 m/s clean | 16.2 m, 4.79 s, loop (1) | -9.0 m, 4.78 s, loop (1) | 28° |
| `nakamura_lock` | 5 m/s clean | 6.2 m, 1.51 s, glide | 6.1 m, 1.49 s, glide | 4° |
| `nakamura_lock` | 5 m/s sloppy | 6.1 m, 1.50 s, glide | 6.1 m, 1.48 s, glide | 4° |
| `nakamura_lock` | 10 m/s clean | 10.9 m, 2.54 s, glide | 11.1 m, 2.55 s, glide | 10° |
| `nakamura_lock` | 10 m/s sloppy | 11.0 m, 2.55 s, glide | 11.2 m, 2.56 s, glide | 17° |
| `nakamura_lock` | 15 m/s clean | 8.5 m, 2.75 s, stall and recovery | 9.7 m, 2.80 s, stall and recovery | 19° |
| `nakamura_lock` | 15 m/s sloppy | 9.2 m, 2.80 s, stall and recovery | 9.9 m, 2.81 s, stall and recovery | 34° |
| `nakamura_lock` | 20 m/s clean | 19.5 m, 5.30 s, loop (1) | 21.8 m, 5.34 s, loop (1) | 26° |
| `suzanne` | 5 m/s clean | 5.1 m, 1.12 s, glide | 5.1 m, 1.11 s, glide | 3° |
| `suzanne` | 5 m/s sloppy | 5.1 m, 1.12 s, glide | 5.1 m, 1.11 s, glide | 3° |
| `suzanne` | 10 m/s clean | 13.6 m, 2.39 s, glide | 13.7 m, 2.36 s, glide | 6° |
| `suzanne` | 10 m/s sloppy | 13.5 m, 2.39 s, glide | 13.7 m, 2.36 s, glide | 12° |
| `suzanne` | 15 m/s clean | 16.0 m, 3.09 s, glide | 17.2 m, 3.13 s, glide | 13° |
| `suzanne` | 15 m/s sloppy | 15.9 m, 3.09 s, glide | 17.1 m, 3.14 s, glide | 26° |
| `suzanne` | 20 m/s clean | 10.2 m, 3.36 s, stall and recovery | 14.4 m, 3.42 s, stall and recovery | 20° |
| `the_basic` | 5 m/s clean | 5.5 m, 1.91 s, glide | 5.5 m, 1.90 s, glide | 10° |
| `the_basic` | 5 m/s sloppy | 4.2 m, 1.80 s, turned away right 69° | 5.0 m, 1.81 s, glide | 13° |
| `the_basic` | 10 m/s clean | 4.2 m, 0.74 s, dive | 3.9 m, 2.28 s, loop (1) | 38° |
| `the_basic` | 10 m/s sloppy | 3.5 m, 0.96 s, rolled over right | 3.3 m, 0.46 s, folded up (part 2) | 53° |
| `the_basic` | 15 m/s clean | 3.2 m, 0.43 s, dive | 4.0 m, 0.42 s, folded up (part 2) | 47° |
| `the_basic` | 15 m/s sloppy | 2.8 m, 0.76 s, rolled over right | 1.7 m, 0.13 s, folded up (part 2) | 51° |
| `the_basic` | 20 m/s clean | 3.1 m, 0.32 s, dive | 3.8 m, 0.24 s, folded up (part 2) | 84° |
| `the_champ` | 5 m/s clean | 7.2 m, 2.01 s, glide | 7.2 m, 2.00 s, glide | 2° |
| `the_champ` | 5 m/s sloppy | 7.2 m, 2.01 s, glide | 7.2 m, 2.00 s, glide | 2° |
| `the_champ` | 10 m/s clean | 10.6 m, 2.65 s, stall and recovery | 10.8 m, 2.67 s, stall and recovery | 7° |
| `the_champ` | 10 m/s sloppy | 12.6 m, 2.96 s, glide | 13.3 m, 3.07 s, glide | 9° |
| `the_champ` | 15 m/s clean | 10.1 m, 2.88 s, stall and recovery | 10.3 m, 2.89 s, stall and recovery | 14° |
| `the_champ` | 15 m/s sloppy | 13.7 m, 4.10 s, turned away right 63° | 26.5 m, 6.02 s, turned away right 49° | 17° |
| `the_champ` | 20 m/s clean | 25.8 m, 6.23 s, tumble (1) | 7.6 m, 3.32 s, stall and recovery | 20° |
| `the_stable` | 5 m/s clean | 5.7 m, 1.34 s, glide | 5.6 m, 1.33 s, glide | 4° |
| `the_stable` | 5 m/s sloppy | 3.9 m, 1.09 s, rolled over left | 3.8 m, 1.06 s, rolled over left | 14° |
| `the_stable` | 10 m/s clean | 10.3 m, 2.42 s, glide | 7.1 m, 2.17 s, dive | 18° |
| `the_stable` | 10 m/s sloppy | 5.3 m, 1.05 s, rolled over right | 5.5 m, 1.06 s, rolled over right | 20° |
| `the_stable` | 15 m/s clean | 15.6 m, 3.94 s, loop (1) | 7.8 m, 2.60 s, rolled over left | 21° |
| `the_stable` | 15 m/s sloppy | 6.2 m, 1.12 s, rolled over right | 7.6 m, 1.18 s, rolled over right | 31° |
| `the_stable` | 20 m/s clean | 2.4 m, 2.66 s, loop (1) | 8.3 m, 2.95 s, rolled over left | 30° |

The presets are trimmed as stiff planes and not retrimmed for bending. What stands out:

- The classic dart at every speed, and `suzanne`, `nakamura_lock` and `heavy_nosed` up to 10 m/s, fly as the stiff planes do, within 0.3 m, with the same class.
- Only `the_basic` folds up: from 15 m/s on, and at 10 m/s 3° off after 0.46 s. In FX4's table that throw turned a part by 47° for less than the 0.04 s of the rule and landed; it folded there before the hinges were corrected ([D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)) and folds again since [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), at 53°: a throw near the limit, whose ending flips with small changes. Step 1 folds it from 13.5 m/s, and its instructions ask for a gentle toss. Before [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load), `nakamura_lock` and `the_stable` folded up at 15 m/s too, and four presets at 20 m/s.
- The flights that change their class are flights that are unstable already when stiff: tumbles, loops and rolls of `front_four`, `the_champ` and `the_stable`, and `the_basic` at 10 m/s. A few degrees of wing turn send them another way, as a few degrees of release error do.
- The largest part turn of a corpus throw (up to 15 m/s) is 34° (`classic_dart` and `nakamura_lock` thrown 3° off at 15 m/s), outside `the_basic`.

W3's table, before [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load), had the dart at 21.9 m and 55° for the clean throw at 20 m/s and seven fold-ups among the corpus throws; it is in the git history of this file.

### The turn of every preset in its glide

<a id="expected-before-the-build"></a>The build's mesh under the glide load at 5° angle of attack, largest part turn (`six_modes_carry_the_turn_of_every_part_in_the_glide_of_every_preset`, FX4). The forecasts for the dart made before the build are in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#expected-before-the-build).

| Preset | Glide, loose | Glide, glued |
|---|---|---|
| `the_champ` | 4.3° | 3.6° |
| `nakamura_lock` | 5.7° | 5.4° |
| `the_stable` | 6.6° | 6.3° |
| `heavy_nosed` | 6.4° | 6.0° |
| `suzanne` | 4.2° | 4.0° |
| `classic_dart` | 5.0° | 4.8° |
| `the_basic` | 8.9° | 8.9° |
| `front_four` | 1.2° | 1.2° |

The build reports the size of the turn, not its sign.

Every preset was trimmed as a stiff plane. With 3° to 7° more wing angle and a lengthwise bend, their balance and speeds move, by amounts like those of the dart. The bends of the presets may need new angles (W5).

### What bending cannot explain

- **The glide ratio.** The model gives 2.5 to 4.2, real planes about 5. Bending lowers the glide ratio of the dart by 6 % to 10 % (estimate). It moves the model away from the measurements, not toward them. The cause of the gap is not in the stiffness.
- **Short flights at ordinary throw speeds.** At 7 to 10 m/s the bending changes the distance of the dart by less than 0.1 m (build after [D60](#d60-strips-do-not-pitch-with-the-bending) and [D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load), 8 modes), and by 0.2 m at 15 and 20 m/s.
- **`the_stable` rolling off.** Wings that turn up by 3° or 7° per unit of load do not slow it. The cause named in the flight page stands: its nose turns away from the wind.
- **`heavy_nosed` rolling off** is slowed a lot in the prototype's flights (bank after 2 s: 3° to 17° instead of 31°); the build did not fly them again. Here bending is a real part of the answer, if real planes bend as the mesh says.

No measurement of a real paper plane bending in flight was found: nothing on wing angles in the hand against in the air, nothing on a trailing edge pressed flat. Studies treat the plane as rigid ([a CFD study of a dart](https://jurnalmekanikal.utm.my/index.php/jurnalmekanikal/article/view/550)) or use thin plastic plates ([Li et al. 2022, as reported by the NSF](https://www.nsf.gov/science-matters/cool-science-paper-airplanes-insect-wings-future-tiny-drones)). What exists is advice from people who throw them: a wing of high aspect ratio "could not withstand the launch forces" (on Blackburn's record plane, [Symscape](https://www.symscape.com/blog/paper-airplanes.html)), and a plane whose wings are not stiff enough dies in the last third of its flight (Collins, [Popular Science](https://www.popsci.com/how-to-make-best-paper-airplane/)). So every number on this page about how much a plane bends is a prediction of the model, not checked against a plane.

### Findings in the flight model

Found while measuring, not part of this design:

- **The lift no longer jumps when the wing angle passes a threshold.** Before [D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) spread the 30° rule of [D22](README.md#d22-paper-that-goes-on-across-a-line-is-one-surface) over a band from 20° to 40°, reshaping the wings in steps of 2° to 6° changed the lift at a fixed state smoothly and then by 10 % to 22 % at once: `classic_dart` between 14° and 16° of added wing angle, `the_stable` between 10° and 14°, `heavy_nosed` between 8° and 10°. Measured again on 2026-12-11 in steps of 0.5° from 0° to 30° (the lift at the stiff plane's trim angle and glide speed, the wing hinges lowered by the added angle), the lift falls without a step: the largest change per 0.5° is 0.012 of the lift of the stiff plane for `classic_dart` (near 12.5°), 0.015 for `the_stable` (near 7.5°) and 0.021 for `heavy_nosed` (near 10°), at most about 4 % per degree. The ends are the same as before: the dart keeps 0.913 at 10°, 0.834 at 14° and 0.587 at 30°; the drop that happened within 2° now spreads over the band of [D55](README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way). The force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) does not enter this measure, which is a steady state.
- **Step 1 and the mesh differ by a factor of two** on the wing turn of the dart in its glide (2.44° against 1.1° with the keel held and 5.4° with the plane free, both loose, prototype). The held keel was too stiff in the prototype because held hinge lines 0.05 mm apart lock each other (W1). In the build: 1.58° with the wing's fold line held, 5.2° free, against step 1's 2.46° ([How far the paper bends, checked](#how-far-the-paper-bends-checked)). With paper made a million times stiffer and the creases as they are, the held wing turns by 0.02° only: the stacked layers of a fold cannot turn about their own creases without bending the paper, so the mesh's crease turn is set by the paper, not by `κ` alone.

## Open decisions

The build took the pick of every row. Each is one constant or one call and can change later. The measurement in the last row is asked of the owner; its result checks the give of the dart and, with its strip test, picks `κ` among the values of the sources ([D62](#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement)).

| Decision | Options | Pick |
|---|---|---|
| How the layers of a stack hold together | **Loose**: the layers slide. **Glued**: one thick sheet. A number between | Loose. Nothing glues the layers of a plane without tape, and where a fold joins them the mesh joins them already. The prototype said glued halves every bending number; in the build glued is only a little stiffer (dart: 4.8° against 5.0° in the glide, 13.2 Hz against 12.9 Hz, FX4), so this decision matters little |
| The fold limit of a flexible flight | 30° as in [D21](README.md#d21-folded-up-in-the-air). **45°**. No limit | 45°. With 30° the loose dart would end its flight in a throw at 30 m/s (35° of wing turn), although its wings come back by themselves. Without a limit the model runs where it is wrong |
| What the display shows | **Panels moved as flat pieces** through the existing `follow`. A curved mesh of the paper | Flat pieces. No change in the renderer, and most of the bending is turning about fold lines: 60 % of the energy of the dart's first mode is in creases |
| Whether the app flies flexible by default | Yes, for every flight. **A switch** | Decided in [D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending): a switch "Paper bends", off at the start |
| Bend lines against folds | **Both are creases with `κ`**. A bend line is stiffer, which needs the kind of each joint in `PlaneGeometry` | Both the same, until a measurement says otherwise. The bent-up edge of the dart is pressed flat by 0.2° in the glide and 1.6° at 20 m/s; since [D60](#d60-strips-do-not-pitch-with-the-bending) the air does not see that |
| Report and handling values | **On the stiff shape**. On the shape bent as in the glide | Stiff shape, with the difference named in the report's limits. The second needs a fixed point of bending and trim; `balance` ([D61](#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)) is that fixed point for a frozen state |
| The crease stiffness `κ` | **0.015 N**, as research 07. 0.025 N, the best value of the sources for 80 g/m² | 0.015 N until the owner's measurement ([D62](#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement)) |
| The mesh edge of the flight (`MESH_EDGE`) | **12 mm**. 8 mm. 6 mm | 12 mm for now (FX4). It bends 10 % to 20 % more than a converged mesh ([the owner's measurement](#the-owners-measurement)). 8 mm halves that and builds in 0.3 s natively, but two checks of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) then fail (6 modes for `heavy_nosed` glued, one mode against eight at 25 m/s); 6 mm takes 0.8 s. Tried again on 2026-12-11 with the same result ([D70](#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)); the mesh waits for the method of [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) |
| A measurement of a real dart | [The owner's measurement](#the-owners-measurement): a coin on each wing, the keel clamped between rulers, photos against a scale, a strip test for `D` | Worth half an hour. It checks the give of the wing's folds and paper, which no source covers; the keel walls only in an optional step |

### The owner's measurement

**What it is for.** Nobody has measured how far a paper dart gives way. This measurement checks the flexible plane against a real classic dart: a coin on a wing, the drop of the wing read off a scale. It cannot set the crease stiffness `κ` on its own, because the paper's own bending stiffness `D` and the way the dart is held move the result too. Rewritten in FX4: the steps of FX3 put the coin at a place its table did not compute (see [corrections](#what-was-wrong-in-the-version-of-fx3)).

**The steps are on [measurements.md](measurements.md#steps-for-the-next-round)**, with drawings, and the owner's readings and their evaluation are there too. On 2026-12-11 the household steps of that page ([D84](measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places)) replaced the FX4 steps with two rulers, five binder clips and two stacks of books. What stays here is the model's analysis of the FX4 hold: the keel walls clamped between rulers whose edge lies 2 mm below the wing folds, a coin 151 mm in front of the tail, 10 mm in from the wing's edge, the edge read beside the coin at the point E. It is still the reference for how the hold and the places move the sag, and the new page's numbers come from the same probe.

**The dart.** Its wing fold runs from the nose to the tail edge and is 303 mm long. Half-way along it, 151 mm in front of the tail, the wing is 30 mm wide, measured straight across the fold. The keel is 0 mm deep at the nose and 57.9 mm at the tail; the wing's rear corner lies 45.0 mm from the fold (the probe `the_coin_in_the_rear_corner_lies_on_the_wing`).

**How to read it.** The sag is the height of E without the coin minus the height with it, averaged over the readings of one coin. Divide by the coin's mass: millimetres per gram. The two coins should give the same sag per gram within 10 %; if the 2-cent coin gives clearly more, the dart is not linear at this load. The model's values for exactly these places, rulers 2 mm from the folds (the place B of the new steps lies 45 mm further back, see [measurements.md](measurements.md#how-sharp-each-experiment-is)) (`the_sag_of_a_wing_under_a_coin` in `crates/paper-lab/src/bending/coin.rs`, mesh edge 4 mm):

| `κ` | Sag per gram | 1-cent coin | 2-cent coin | What it says |
|---|---|---|---|---|
| | above 1.35 mm/g | above 3.1 mm | above 4.1 mm | The real dart is softer than the model with the softest crease of the sources |
| 0.015 N (as built) | 1.23 mm/g | 2.8 mm | 3.8 mm | |
| 0.025 N | 0.98 mm/g | 2.3 mm | 3.0 mm | The best value of the sources |
| 0.045 N | 0.80 mm/g | 1.8 mm | 2.4 mm | The stiffest crease of the sources |
| | below 0.72 mm/g | below 1.7 mm | below 2.2 mm | The real dart is stiffer than any crease of the sources makes the model |

The coin sits on the wing: its centre lies 20.3 mm from the fold and 10.0 mm from the edge, E 30.3 mm from the fold; the probe asserts that the coin's rim lies on the paper and that E lies on the wing's edge. The 2-cent coin turns the wing by 7° at `κ` 0.015 N, where the linear model is still fair.

**How much the hold and the places change it.** `κ` 0.015 N, sag per gram at E:

| Change | Sag per gram | Against the FX4 hold |
|---|---|---|
| None (the FX4 hold) | 1.228 mm/g | |
| Rulers 1 mm / 3 mm / 5 mm from the folds | 1.220 / 1.254 / 1.300 | −0.7 % / +2.1 % / +5.9 % |
| Rulers 10 mm / 15 mm from the folds | 1.414 / 1.562 | +15 % / +27 % |
| Rulers only 25 mm wide | 1.228 | 0 |
| Two binder clips 30 mm wide, no rulers | 1.372 | +12 % |
| Line 3 mm nearer the nose / the tail | 1.157 / 1.301 | −5.8 % / +5.9 % |
| Coin 1 mm further in / out | 1.163 / 1.294 | −5.3 % / +5.4 % |
| Edge read 5 mm toward the nose of E, coin at C | 1.177 | −4.2 % |
| A coin on each wing | 1.226 per wing | −0.2 % |
| `D` × 0.8 / × 1.25 | 1.302 / 1.161 | +6.0 % / −5.5 % |
| Mesh edge 12 mm (the flight's mesh) / 8 / 6 / 4 / 3 mm | 1.528 / 1.376 / 1.299 / 1.228 / 1.234 | +24 % / +12 % / +5.8 % / 0 / +0.5 % |

The rulers sit 2 mm from the folds, not 10 mm as review R11 proposed: there a millimetre off moves the sag by 1.4 %, against 2 % at 10 mm, the sag depends a little more on `κ` and a little less on `D`, and the keel walls, whose give is a separate question, stay out of it (the FX4 steps measured them with the rulers moved to 10 mm). The place of the coin matters most: 5 % per millimetre; reading the edge beside E instead of at it, 0.8 % per millimetre. The table has converged: on a 3 mm mesh it changes by less than 1 % at every `κ` (review R11b found the same on 3 mm and 2.5 mm).

The flight flies a coarser mesh of 12 mm (`MESH_EDGE`), which is softer than the 4 mm mesh of the table: under the coin it sags 24 % more, in the glide the free dart turns its wings about 10 % further (5.0° against 4.5° on a 6 mm mesh), and its first mode is 12.9 Hz against 13.6 Hz on 8 mm and 14.3 Hz on 4 mm (R11b). So if the real dart matches a row of the table, the flights with that `κ` overstate the bending by about 10 % to 20 % and swing about 10 % slower. One factor on `κ` cannot remove this, because the coin and the glide load the mesh differently. FX4 tried the 8 mm mesh for the flight: `FlexModel::new` takes 0.28 to 0.33 s for the dart natively (0.18 to 0.23 s at 12 mm, both on a machine with a load of 27), inside the 0.5 s budget, but two checks of [D46](#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) then fail: with 6 modes `heavy_nosed` (glued) loses more than 10 % of its largest part turn, and at 25 m/s one mode flies the dart 14 % shorter than eight. The flight stays at 12 mm until those are understood (see [open decisions](#open-decisions)). A second try on 2026-12-11 failed the same way and found the owner's hard throws 8 % to 11 % less bent on 8 and 6 mm ([D70](#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)).

**What it can decide.** The sag goes with about `κ^−0.39` and `D^−0.26`: three times `κ` lowers it by 35 %. Its uncertainty, for the mean of the six readings of one coin on both wings:

| Source of error | With photos and the strip test | With a ruler read by eye, no strip test |
|---|---|---|
| Reading, ±0.2 mm (photo) or ±0.5 mm (eye) per height, on 3.0 mm | 4 % | 10 % |
| Coin placed within 1 mm, line marked within 1 mm | 4 % | 4 % |
| Edge read within 1 mm of E (the pin hole) | 1 % | 1 % |
| Rulers within 1 mm of their place | 1.5 % | 1.5 % |
| The hold: the model holds every keel point rigidly, real rulers hold by friction at three clips; two clips without rulers sag 12 % more, so we allow 3 % (our estimate) | 3 % | 3 % |
| `D` known within 10 % to 15 % (strip test) or 25 % (data sheets) | 4 % | 6.5 % |
| Total | 8 % | 13 % |
| The same as a factor on `κ` | 1.2 | 1.4 |

Neighbouring rows of the table differ by 20 % to 25 % in sag, about three times the total error with photos. With photos and the strip test the measurement picks one of the three rows, or says the dart lies outside them. With a ruler by eye it says too soft, about right or too stiff, and the neighbouring rows overlap. Neither separates `κ` from `D` without the strip test: the model with `κ` 0.025 N and 20 % softer paper sags 1.05 mm/g, close to `κ` 0.025 N with the paper as built (0.98 mm/g). What no measurement here covers: humidity changes `D` by several per cent, and how hard the creases were pressed changes `κ` and the rest angle; both vary from dart to dart.

**The strip test, worked out.** The new steps hang a whole sheet instead of a strip and read it with the heavy elastica ([measurements.md](measurements.md#the-papers-bending-stiffness)); the beam formula below is its small-drop limit. A strip held flat at one end sags under its own weight by `δ = w L⁴ / (8 D)`, the beam formula of a cantilever under an even load. `w` is the weight per area: 80 g/m² × 9.81 m/s² = 0.785 N/m², and `L` the length that sticks out. The model's paper (`StiffnessParams`, from data sheets):

| Strip | `D` of the model | `L` | Drop, beam formula | Slope at the end |
|---|---|---|---|---|
| Along the long side of the sheet (along the fibres, `D_MD`) | 3.7·10⁻⁴ N·m | 80 mm | 10.9 mm | 10° |
| Along the short side (across the fibres, `D_CD`) | 1.8·10⁻⁴ N·m | 60 mm | 7.1 mm | 9° |

Read backwards: `D = w L⁴ / (8 δ)`, with `w` scaled by the sheet's weight over 5.0 g. `L` enters to the fourth power, so 1 mm off in 60 mm is 7 % in `D`; measure it to the millimetre. Paper curls; the mean of both faces up cancels most of it. If the short-side strip droops less than the long-side strip, the fibres of this paper run along the short side; note it. The coin test depends mostly on `D_CD`: the wing bends about lines along its fold, which runs 11° from the long side. A strip of 25 mm hangs in the range where its width holds part of the sideways curl flat (Searle's parameter `b²/(R t)` about 50; above 1 a strip behaves more like a plate, [arXiv 2405.13790](https://arxiv.org/pdf/2405.13790), read in the search summary only). With the Poisson ratios of copy paper (0.38 and 0.13, [J. JSEM 2009](https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf)) that makes it at most 5 % stiffer than the beam formula assumes; we neglect it.

**The sharpest measurement the model can justify.** Each candidate with the load that keeps the wing's turn near 7°, and the difference in millimetres between the rows of `κ` 0.015 / 0.025 N and 0.025 / 0.045 N, against a reading error of 0.5 mm by eye:

| Candidate | Load | Sag at `κ` 0.015 N | Difference between rows | Verdict |
|---|---|---|---|---|
| The FX4 steps, 2-cent coin | 3.06 g | 3.8 mm | 0.76 / 0.55 mm | The base |
| The FX4 steps, 1-cent coin | 2.30 g | 2.8 mm | 0.57 / 0.41 mm | Checks that the dart is linear |
| Coins stacked, 1-cent and 2-cent | 5.36 g | 6.6 mm | 1.3 / 1.0 mm | Turns the wing by 12°: beyond the linear model. Rejected |
| A longer lever: line 106 mm in front of the tail, 1-cent coin, edge 39 mm from the fold | 2.30 g | 6.2 mm | 1.1 / 0.8 mm | 1.45 times the difference, but at 9°, and the rows differ by 18 % instead of 20 %: the errors that scale with the sag grow alike |
| Line 34 mm in front of the tail, edge 54 mm from the fold | 2.30 g | 20 mm | | 21°. Rejected |
| A photo against millimetre paper | | | | Reading error 0.2 mm instead of 0.5 mm: the largest single gain |
| Both wings loaded at once | 2 × 3.06 g | 3.8 mm each | 0.76 / 0.55 mm | Same sag per wing, two readings per load, and no twist in the clamp |
| Rulers 10 mm from the folds against 2 mm: the give of the keel walls | 3.06 g | +0.57 mm | | The only hold that separates the keel walls from the crease and wing; an optional FX4 step |
| Right side up, the wing edges on two rulers, a weight hung on the keel | 2.30 g | 3.0 mm | 0.60 / 0.44 mm | No sharper, and harder to hang a weight on a keel |

So the sharpest of the FX4 candidates was the FX4 steps: rulers 2 mm from the folds, the 2-cent coin on both wings, photos read at the pin hole, the strip test. Its difference of 0.76 mm between neighbouring rows stands against a reading error of 0.12 mm for the mean of six photographed readings. The household steps of [D84](measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places) give 1.5 mm between the rows at place B, with a hold whose keel walls are free for 25 mm.

**The crease alone, by hand.** With the coin of mass `m` at `r_coin` from the fold and the sag `s` read at `r_edge`, the wing turns by `θ = s / r_edge` under the moment `m g r_coin`. The fold's stiffness is `m g r_coin r_edge / s` in N·m per radian, and per metre of crease and per layer `κ ≈ m g r_coin r_edge / (s n L)`, with `n` = 4 layers and `L` = 0.303 m. This reads the whole give as crease, and as if the whole fold carried the coin, so it is only a rough lower bound. For the model's 1.23 mm/g it gives 0.004 N, a quarter of the model's 0.015 N. Use the table, not this formula.

**Overload.** If the rest angle of the wing folds or the sag changes by more than a fifth after a hard throw, the folds were overloaded in the throw. The sources report a drifting rest angle as the way paper folds give.

**A filmed throw.** The new steps film a throw from the side against two marks a known distance apart ([measurements.md](measurements.md#experiment-5-a-throw-filmed-from-the-side)). A film from behind in slow motion (240 frames per second) would add the angle between the wings in the first frames after the release: the model says the wings stand 8° higher than at rest at 10 m/s and 15° higher at 15 m/s; a typical hard throw of an adult is 10 to 15 m/s (our estimate).

#### What was wrong in the version of FX3

Review R11 found seven faults in FX3's version of these steps, among them a coin and a reading point at the same mesh point and sags too large by a factor of two. FX4 corrected them; the list is in the [archive](../archive/flexible-plane-rounds-2026-12-10.md#what-was-wrong-in-the-version-of-fx3).

## Sources

Read for this page, beyond research 07. "Unverified" marks what was not read in the original.

| Topic | Source | What it gives |
|---|---|---|
| Copy paper, measured | [J. JSEM 2009, special issue](https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf) | `E` 6.6 ± 0.5 GPa along, 2.6 ± 0.3 GPa across the fibres, Poisson ratios 0.378 and 0.129, for paper of 65 g/m² |
| Bending stiffness in N·m | [paperonweb, paper properties](https://www.paperonweb.com/paperpro.htm) | A table "39 / 17 mNm" whose unit is ambiguous; the ratio 2.3 of the two directions fits. No direct measurement for 80 g/m² found |
| Damping of paper | [Czibula et al. 2020](https://arxiv.org/pdf/2012.02977) | Loss factor 0.05 to 0.06 at 100 Hz, second hand, **unverified** |
| Crease stiffness | Kaufmann and Li 2020, [arXiv 2008.07421](https://arxiv.org/pdf/2008.07421), appendix 2, eq. (22) | 0.047 ± 0.011 N, perforated crease, 150 g/m²; read in FX4 |
| | [arXiv 2604.12711](https://arxiv.org/pdf/2604.12711) | States 0.03 N; the measurement behind it was not seen, **unverified** |
| | Pradier, Cavoret, Dureisseix, Jean-Mistral, Ville, J. Mech. Des. 138(4) 041401, 2016 | 0.042 N at 0.129 mm; stiffens as the fold opens; read in FX3, not re-read in FX4 (**unverified** by FX4) |
| | Lechenault, Thiria, Adda-Bedia, PRL 112, 244301, 2014, [arXiv 1404.1243](https://arxiv.org/abs/1404.1243) | 0.029 ± 0.007 N for Mylar of 0.13 mm (p. 3); linear and reversible after one load cycle (p. 3); `L*` ≈ 200 thicknesses (p. 4); read in FX4 |
| | Jules, Lechenault, Adda-Bedia, Soft Matter 2019; Filipov et al., IJSS 2017 | See [the literature on `κ` and `D`](#how-far-the-paper-bends-checked) |
| Bending resistance of 80 g/m² copy paper | Data sheets of Navigator Universal 80, Lomax 1515200, IP Basic 80 | L&W bending resistance along and across the fibres; converted to `D` with an assumed sample width, **unverified** |
| Hinge moment of a flap | The sign convention of a flap's hinge moment (it restores, `C_hδ` < 0) is textbook aerodynamics; no source was read for FX3 | Why the pitch of [D48](#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice) as first built had the wrong sign ([D60](#d60-strips-do-not-pitch-with-the-bending)) |
| Flap effectiveness and hinge moment in thin aerofoil theory | Glauert's result `τ = 1 − (θ_h − sin θ_h)/π`, `cos θ_h = 2E − 1`, as textbooks give it (Glauert 1927; Anderson, *Fundamentals of Aerodynamics*, ch. 4). FX4 found no primary text it could read: **unverified** as a citation, but FX4's 2D lattice of 60 panels reproduces it within 1.5 % ([D60](#d60-strips-do-not-pitch-with-the-bending)) | The check of the chordwise correction tried in FX4 |
| Slender wings | Jones's lift slope `π A / 2` for wings of small aspect ratio, textbook; not read in a primary source, **unverified** | The scale of the 2D correction on the dart ([D60](#d60-strips-do-not-pitch-with-the-bending)) |
| Searle's parameter `b²/(R t)` | [arXiv 2405.13790](https://arxiv.org/pdf/2405.13790) (bent crystals) gives the parameter and its two regimes; read only in a search summary. That the analysis is Searle's ("Experimental Elasticity", 1908), extended by Ashwell ("The anticlastic curvature of rectangular beams and plates", J. R. Aeronaut. Soc. 54, 708 to 715, 1950), is what the abstracts of later papers say ([the journal's page](https://resolve.cambridge.org/core/journals/aeronautical-journal/article/anticlastic-curvature-of-rectangular-beams-and-plates/143887063E5EF997C7B50F743879254A)). Neither original was read: **unverified** | Above 1 a bent strip behaves like a plate: the owner's strip test, and the hanging sheet of [D105](#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) |
| Euro coins | [ECB, common sides of the euro coins](https://www.ecb.europa.eu/euro/coins/common), read in a search summary | 1 cent: 16.25 mm, 2.30 g; 2 cent: 18.75 mm, 3.06 g |
| Friction of paper on paper | [paperonweb](https://www.paperonweb.com/paperpro.htm) | 0.50 to 0.65 static, typical values without a primary measurement |
| Explicit bar-and-hinge | [Ghassaei, Demaine, Gershenfeld 2018](https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf) | Forward Euler, the step rule, damping ratios 0.01 to 0.5 |
| Static bar-and-hinge | [Liu and Paulino 2017 (MERLIN)](https://pmc.ncbi.nlm.nih.gov/articles/PMC5666233) | Static Newton solves, 4 to 11 s per example |
| Hinge bending energy | [Grinspun et al. 2003](https://www.cs.columbia.edu/cg/pdfs/10_ds.pdf), [Bergou et al. 2006](https://cs.columbia.edu/cg/pdfs/9_QuadBend.pdf), [Grinspun et al. 2006](https://cragl.cs.gmu.edu/midedge/midedge.pdf) | The energy of [D47](#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane); a constant bending matrix for surfaces that do not stretch; the mesh dependence of hinge energies |
| Implicit cloth | [Baraff and Witkin 1998](https://www.cs.cmu.edu/~baraff/papers/sig98.pdf) | Implicit Euler with a sparse solve per step |
| XPBD | [Macklin et al. 2016](https://matthias-research.github.io/pages/publications/XPBD.pdf), [Macklin et al. 2019](https://matthias-research.github.io/pages/publications/smallsteps.pdf) | Artificial compliance when iterations stop early; substeps beat iterations |
| Projective dynamics | [Bouaziz et al. 2014](https://users.cs.utah.edu/~ladislav/bouaziz14projective/bouaziz14projective.pdf) | A constant prefactored matrix, 3.1 ms per iteration at 49 000 unknowns |
| Modes for deformation | [Hauser, Shen, O'Brien 2003](https://graphicsinterface.org/wp-content/uploads/gi2003-29.pdf) | Linear modes are good for small and moderate deformation and distort for large |
| Mean axes | [Keyes, Seiler, Schmidt 2018](https://dept.aem.umn.edu/~SeilerControl/Papers/2018/KeyesEtAl_18JA_NewtonianDevelopmentOfTheMeanAxisReferenceFrame.pdf) | The body frame in which bending has no momentum |
| Static aeroelasticity | [Virginia Tech, Introduction to aeroelasticity](https://vtechworks.lib.vt.edu/bitstream/handle/10919/102306/Ch12_Intro_to_Aeroelasticity.pdf) | Divergence: the speed at which the air twists a wing faster than it resists |
| Explicit coupling of fluid and structure | [Causin, Gerbeau, Nobile, report of 2004](https://www.ices.utexas.edu/media/reports/2004/0402.pdf) | Unstable when the air that moves with the structure outweighs it. Here it is 64 % of the mode's mass (first mode of the dart, FX4) and sits on the left side of the equation |
| Stability of RK4 | [University of Washington, lecture notes](https://atmos.uw.edu/academics/classes/2012Q2/581/lect/lect9.pdf) | Stable for a pure swing up to `ω·dt` = 2.8 |
| Flutter of sheets | [Eloy et al. 2008](https://arxiv.org/pdf/0804.0774) | Plates of Mylar in a wind tunnel; not paper planes. Its scaling gives a flutter onset of the dart's tab of order 40 m/s (FX3, rough, **unverified**) |

Not found: a direct measurement of the bending stiffness of 80 g/m² copy paper in N·m (only data sheets in mN); damping of copy paper between 1 and 100 Hz; the effective dihedral of a bent wing; any measurement of a paper plane deforming in flight.
