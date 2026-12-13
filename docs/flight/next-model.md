# Flight: the next model

**This page is a design. [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) is built, [D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) in part, and [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) as code for tests (the reference solver; no flight uses it); all three have moved to the program's pages. Nothing else on it is built.** The program on `main` flies as [model.md](model.md) and [flexible-plane.md](flexible-plane.md) say. As a slice of this page is built, its text moves to those pages, and when all of it is built or dropped this page goes to the [archive](../archive/README.md).

Written on 2026-12-11 for step 3 of [the plan](../ROADMAP.md#step-3-the-flight-model-designed-before-it-is-built). Back to the [flight page](README.md) or the [documentation hub](../README.md).

It rests on runs in the real model, not on derivation alone:

- A first design was written without a build ([archive](../archive/next-model-first-design-2026-12-11.md), D95 to D101). Its review found three of its parts not fit to build from (report `.claude/reports/r15-next-model-review.md`).
- The **air experiments** flew plates, sheets and the presets with each candidate change of the air law (report `.claude/reports/f2-air-experiments.md`, branch `experiments/air-r16`).
- The **bending experiments** solved the mesh with exact angles and compared three ways to bend paper (report `.claude/reports/f3-bending-experiments.md`, branch `worktree-agent-a08e16c47b5f75154`).
- The **flow simulation** (experiment E1) computed a plate section falling in a viscous flow (report `.claude/reports/e1-flow-simulation.md`, review `.claude/reports/r27-flow-simulation-review.md`). The tool is in `tools/flow-sim/`, its runs in `tools/flow-sim/out/` (not in git); [research 18](../research/18-flow-simulation.md) has the results and what the review left of them.

The reports are not in git; the raw outputs of the air and bending experiments are in `library/scripts/next-model/`. The main session reran three key rows of each report and got the same numbers.

The page follows the plan's rule for choosing a model ([How the plan chooses its work](../ROADMAP.md#how-the-plan-chooses-its-work)): each decision names what its constants rest on, which cases it was chosen on and which it then met without tuning, and the test that would break it.

## The outcome

| Question of step 3 | Answer | State |
|---|---|---|
| A sheet that falls as a real one | One force of the air that the model left out, taken from a measured law without a new constant, stops a dropped stiff A4 sheet from turning over ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | built, slice N1 |
| The thrown sheet | Still turns over once with every air law that keeps the measured plates. Whether bending prevents that in a real sheet is not known ([open questions](#open-questions-and-the-experiments-that-answer-them)) | open |
| Hard throws that give different results at different step sizes | Two numeric causes: the renewal every 4th step is removed; the 12 mm mesh stays, with its offset ([D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)) | built in part, slice N2 |
| The owner's coin and hanging sheet | Solved on the mesh with exact angles, the coin gives 24 to 30 mm with his sheet where he read 22 to 27 mm. The two overlap; which hold and which stretch stiffness his test had is not decided. That solver is the reference of the tests ([D105](#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)) | built as test code, slice N3 |
| Paper that bends inside a part | No method tried is both accurate for large bends and fast enough. The program keeps its bending shapes with the renewal every step of [D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm). Both experiments are run (2026-12-11): at release the dart bends less than `main` says ([E3](#e3-the-dart-under-the-airs-load-at-release)), and the first candidate for a better method misses its test in one row of 17, the sheet held at a corner at 30° of slope, by 16 % against 15 % ([E2](#e2-the-coupled-modes-with-two-exact-shapes)). What follows from that is the owner's to decide ([D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)) | not chosen |
| Air that sees bending inside a wing | Not built. The finer lattice that was to make it stable does not ([D107](#d107-the-air-still-does-not-see-bending-inside-a-chord)) | rejected for now |
| The paper's values in the file | As the plan says ([request 116](../REQUESTS.md#r116)), with the default derived from the thickness | slice 4a, unchanged |

## D103: The air pushes a turning plate sideways: the added-mass force of Li and others

Built in slice N1 on 2026-12-11. The decision, its cases and its numbers now live in [the flight page, D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), its derivation in [model.md, section 8](model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll).

## D104: The air's loads on the bending shapes are renewed every step, and the mesh is 8 mm

Built in part in slice N2 on 2026-12-11. The renewal every step is in the program; its reason, its convergence table and its test are in [flexible-plane.md, D48](flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice). The 8 mm mesh is withdrawn ([D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)): this design missed the two checks of [D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) for which [D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated) had kept 12 mm, and on 8 mm they fail again. The limit of 25 m/s on the throw screen stays: at 27 m/s the 12 mm mesh turns the owner's dart by 50.5°, 10 % above the finer meshes, and past 45° the bending shapes are not shapes paper can take.

## D105: The mesh solved with exact angles is the reference for bending

Built in slice N3 on 2026-12-11 as code for tests and probes; no flight uses it. The decision, the solver, its targets with their sources and its numbers now live in [flexible-plane.md, D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending).

The design named the test that would break it: the hanging sheet must converge to the elastica as the mesh gets finer, and it took "6 mm is within 4 %" as the sign. Run on finer meshes, that statement was wrong in one point and the decision stands:

- A strip that is narrow against its curl does not converge steadily: by the number of triangles across it, it is off the elastica with `D` by −6.5 % to +3.4 % from 3 triangles on (+13 % with 2), and the mesh with small angles is off the beam formula by the same amounts. Against the elastica with the stiffness that each mesh shows with small angles, every mesh is within 0.5 %. So the solver is right, and narrow strips are a weakness of the mesh.
- The whole sheet does not. It converges to the elastica with the stiffness of a plate, 12.5 % above `D` for the mesh's material: 2.6 % off at 2 mm, and 8.2 % below the strip's elastica. At 6 mm it was passing the strip's elastica on its way there. Plate theory says a wide sheet must do this.
- So the mesh with the `D` that the owner's hanging sheet gave (1.9·10⁻⁴ N·m, through the strip's elastica) drops 13.7 to 13.9 mm at 74 mm, not 15 mm. That this is inside his reading of 13 to 17 mm is a check of consistency and no target met, because the `D` comes from that reading.

The coin at place B ([measurements, experiment 2](measurements.md#experiment-2-the-coin-on-the-wing)) stays held back. The prediction is wider than the design's 8.2 to 8.5 mm, which came from two meshes: 8.2 to 9.9 mm with the program's paper and 8.4 to 10.8 mm with the owner's sheet on meshes of 12 to 4 mm. The books' tops fall between mesh points, and the paper's stretch stiffness, which is not measured for his sheet, moves place B by 0.5 to 0.7 mm.

## D106: How paper bends inside a part is not chosen yet

**Decision.** The program keeps its bending shapes (linear modes about the stiff shape) with the renewal every step of [D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) and the 12 mm mesh. The mesh is chosen again with the method. No better method is built until one passes the test below. The plan's slice 4c waits for that.

**What was tried**, each against the reference of [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending):

| Method | Error against the reference | Cost per second of flight, native | Shape of a bent sheet |
|---|---|---|---|
| Linear modes (`main`) | within 10 % only up to 0.6° of slope; 28 to 130 % too soft beyond; coin 45 to 56 mm | 0.060 s | a dome, which paper cannot take |
| Modes with a fourth-order coupling for the stretching (8, 16, 24 modes) | within 10 % up to 2.5° (8 modes) or 5° (24); 20 to 47 % too stiff from 10° to 57°; coin 14 to 21 mm | 0.082 s with 8 modes; 16 fit the budget, 24 do not | one curl, roughly right |
| The mesh itself, stepped in time with implicit steps | the reference in shape | 0.7 to 2 s at 30 mm, 33 to 113 s at 12 mm | one curl |

The coupled modes add no constant and are nearer than the linear ones everywhere, but they failed the test that was set for them before the runs (within 15 % of the reference on a held sheet and on the coin). The stepped mesh is right and 3 to 500 times over the budget, and the air has no load for it.

**The test a method must pass.** Within 15 % of the reference of [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) on: a blank sheet held at a corner and at an edge up to 30° of slope, the coin on the wing, and the dart under the air's load at release. And a flight that costs at most 0.25 s per second natively.

**The two candidates**, in the order they are tried:

1. The coupled modes with two more shapes in their set: the exact balanced shapes at release and in the glide. The idea was that most of the stiffness error comes from shapes the linear modes cannot combine into. **Run on 2026-12-11, and again after review R23** ([experiment E2](#e2-the-coupled-modes-with-two-exact-shapes)): 16 of 17 rows of the test lie within 15 %. The one that does not is the sheet held at a corner at 30° of slope, the end of the tested range: 16 % too soft. Beyond the range the error grows (21 % and 32 % at 37° and 42°). The idea is confirmed up to about 20° of slope, where every row is within 7 %. It is not built, and it gets no further shapes or factors to pass the last row.
2. The mesh stepped in time for planes without folds, natively only. It needs an air load per triangle and a faster assembly: an estimated two to three rounds, and a second code path, which the owner would decide on.

## D107: The air still does not see bending inside a chord

**Decision.** As on `main` ([flexible-plane.md](flexible-plane.md), [D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending) and [D69](flexible-plane.md#d69-the-air-does-not-see-bending-inside-a-chord)): the air's load follows how a strip as a whole moves and turns, not how the paper curves between its leading and trailing edge.

**Why.** The review proposed a lattice with 8 to 12 panels along the chord and panel edges on the creases, so that a mode of the dart would no longer grow. The run: the hinge moment of a small rear tab gets the right sign, but its size falls with every refinement (30 to 74 % of thin-aerofoil theory), and the speed from which a mode grows falls too: 14.5, 7, 4 and 2 m/s with 4, 8, 12 and 16 panels. A real flutter speed stays put when the lattice is refined. This one is an artefact.

**What would reopen it.** A case with a measured threshold through the same code: the held plate of Eloy and others (2008). That needs an air model with the wake's lag, which the lattice lacks.

**Consequence.** No model here lets a bent sheet change the moment the air puts on it. See the first open question.

## Targets

A target comes from a measurement or a source. "Tuned on" means a constant was chosen with the case in view; with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) to [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) nothing is tuned, so every target below is met without tuning or is still open.

| Target | Source | State with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) to [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) |
|---|---|---|
| A dropped blank A4 sheet swings and does not turn over | the owner ([request 74](../REQUESTS.md#r74)); counts will come from [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet) | met in the runs (0 of 120) |
| A thrown blank A4 sheet does not turn over | the same | **not met**: one turn-over, 6.3 m |
| Li's plates: tumble, unsteady, glide, dive by the place of the centre of mass | Li and others 2022 | met, as on `main`; the second plate turns over without net progress |
| Plates without ends flutter below and tumble above an inertia of about 0.2 to 0.27 | Li; Andersen and others 2005 | met |
| A tumbling plate descends at about 36° | Andersen and others 2005 | **not met** (13° for the paper plate of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)'s test; 26.7° for the plate as measured, [E4](#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm)); see [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) |
| The presets keep their class, and their distance within 15 % | the program on `main` | met for seven; `front_four` gets a new test |
| The hanging sheet at 74 mm drops about 15 mm (13 to 17 mm) | the owner, 2026-12-11 | a check of consistency, not a target: the `D` of the reference comes from this reading. The reference drops 13.7 to 13.9 mm on meshes of 2 and 3 mm (the 14.3 mm of the design was a 6 mm mesh) |
| The coin at the wing's corner: he read 22 to 27 mm | the owner, 2026-12-11 | not decided: the reference gives 24 to 30 mm over the holds, `D` and the stretch stiffness. With the firmest hold it overlaps his reading; with the pinch of his photo it gives 28.0 and 26.6 mm at 8 mm, one of two inside |
| The coin at place B | the owner, not yet measured | held back: 8.4 to 10.8 mm predicted for his sheet |
| A hard throw gives one result | convergence | independent of the step up to 27 m/s (within 2 %); the 12 mm mesh's offset remains, 10 % at 27 m/s |

## Open questions and the experiments that answer them

1. **Does bending keep a thrown sheet from turning over?** A small real sheet that stays flat does tumble (Li's 5 cm sheet), and the stiff A4 lies near the border between fluttering and tumbling, so the likely reason a real A4 sheet stays upright is that it bends. No model here can show it ([D107](#d107-the-air-still-does-not-see-bending-inside-a-chord)).
   - The measurement: the owner's [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet), the sheet beside a stiff board of the same size, dropped and thrown, filmed from the side. If the board turns over and the sheet does not, bending is what is missing.
   - The computation: a section of the sheet in the vertical plane. The chord as about 12 segments with exact angles, the air on the bent chord from thin-aerofoil theory below the stall and the plate law with the force of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) above it. It needs one assumption with a source: where the load sits on a stalled bent chord.
   - The flow simulation, [experiment E1](../research/18-flow-simulation.md) (2026-12-11), took the place of that computation ([request 126](../REQUESTS.md#r126)). It does not answer the question. Its bending section turns over in 4 of 5 runs where the owner remembers that a real sheet does not, its trust is low (review R27), and it shows that a flat sheet thrown at 10 m/s folds within tens of milliseconds. Its gap in the moment against the fast model is real; its cause is not known. No number of it is used in the flight model.
2. **Does a tumbling plate descend as measured?** A filmed drop of a small stiff card ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)). [Experiment E4](#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm) of 2026-12-12 tried the moment of the paper that measured the plates in place of the model's. It fails: no plate tumbles, and five presets of eight change. The question stays open. The plate as measured descends at 26.7° in the program; the 13° belong to another plate.
3. **Can the coupled modes pass with exact shapes in their set?** Nearly. Answered by [experiment E2](#e2-the-coupled-modes-with-two-exact-shapes) on 2026-12-11: candidate 1 of [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) is within 15 % on the coin, on the dart at release, in cost, and on the held sheet up to 21° of slope. At 30° it is 13 % (edge) and 16 % (corner) too soft, so one row fails.
4. **How does the dart bend at release?** Answered for the method by [experiment E3](#e3-the-dart-under-the-airs-load-at-release) on 2026-12-11: under the same load the coupled modes are within 7 % of the exact mesh on the owner's dart, and the program's linear shapes are 5 % to 67 % too soft. On the presets (2026-12-12) the coupled shapes are within 15 % in 83 of 107 rows and in 14 of the 25 rows beyond 25° of turn; they miss on `front_four` and `the_basic`. How far the dart really turns stays open: the two loads differ by 1.5 to 1.7 times, so its turn at 25 m/s is 14.8° or 22.5°, and nothing here says which load is nearer to the air.
5. **Which bending stiffness does `PaperStiffness` mean, the strip's or the plate's?** For the owner to decide.
   - A whole sheet over a table's edge bends as a plate, which is stiffer than a narrow strip of the same paper: by about 5 % for paper ([research 13](../research/13-paper-stiffness.md)) and by 12.5 % for the program's mesh, whose hinges have a Poisson's ratio of 1/3.
   - His hanging sheet gives 1.9·10⁻⁴ N·m when it is read through the elastica of a strip, which is how the measurements page reads it, and about 1.7·10⁻⁴ N·m when it is read through the program's mesh. The mesh given 1.9·10⁻⁴ N·m is therefore 12.5 % stiffer than the sheet he measured.
   - Today `PaperStiffness` is the strip's value: the hinges get `D / (1 − 1/9)` so that a narrow strip of the mesh matches the beam formula.
   - If it should mean what a whole hanging sheet reads, the measurements page must turn a drop into `D` through the mesh or through a plate's elastica, and the program's own 3.7 and 1.8·10⁻⁴ N·m must be checked against how their sources measured them. The size of the effect: the coin between two books drops the corner 0.3 to 0.4 mm further and place B 0.1 mm further with 1.69 instead of 1.9·10⁻⁴ N·m.

### E3: the dart under the air's load at release

Run 2026-12-11 with the reference of [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending). It is an experiment: the probe `the_owners_dart_under_the_air_at_release` in `crates/paper-lab/src/bending/release_load.rs` prints the table and asserts nothing, and nothing in the program changed.

**The case.** The owner's dart (`tests/fixtures/owners_dart.ron`) at the moment of release, thrown as he threw it (16.8° up, the nose 2° above the path) at 10, 15, 20 and 25 m/s, on the flight's 12 mm mesh (580 points). The number is the largest turn of a part against the paper across its fold line, the program's measure ([D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)).

**Where the load comes from.** Two loads, both taken from the stiff dart and then frozen: they keep their size and direction while the paper bends. Each is put on the mesh less the part that only accelerates the plane as a whole.

- Load 1: the stiff model's air load at release (`Simulation::surface_loads` at time 0), spread over the mesh as a pressure that is linear across each surface.
- Load 2: the load that the program's bending shapes get, from the strips of the lattice ([D48](flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)): the work of the lattice's load on the program's 8 shapes at zero bend, put on the mesh as the load that does this work on each shape and none on any other motion.

**What that leaves out.**

- A wing that turns up meets the air at a smaller angle and carries less. The program's own balance at release has this relief ([D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)); a frozen load does not. The last column shows it: the relief takes 3 %, 9 %, 18 % and 29 % off the program's bend at the four speeds.
- How the load is spread inside a surface (load 1: linear) or inside a shape (load 2: by the masses) is an assumption, not the air's.
- The two loads do not agree: load 2 bends the dart 1.5 to 1.7 times as far as load 1. The lattice's strips put more work on the bending shapes than the stiff model's surface loads spread as a pressure. This experiment does not say which is nearer to the air.
- The mesh is the flight's 12 mm for the reference and the shapes alike; a finer mesh is stiffer by 10 % to 20 %.

**Result.** Largest turn of a part in degrees; in brackets the error against the exact mesh.

| Load | Speed | Lift over weight | Exact mesh | The program's 8 shapes (linear) | The same 8 shapes, coupled | 24 shapes, coupled | The program's own balance, the load following the bend |
|---|---|---|---|---|---|---|---|
| 1 | 10 m/s | 0.6 | 3.4 | 3.6 (+5 %) | 3.4 (−1 %) | 3.4 | |
| 1 | 15 m/s | 1.3 | 6.8 | 8.1 (+20 %) | 6.9 (+2 %) | 7.0 | |
| 1 | 20 m/s | 2.2 | 10.6 | 14.4 (+36 %) | 11.1 (+4 %) | 11.3 | |
| 1 | 25 m/s | 3.4 | 14.8 | 22.6 (+53 %) | 15.7 (+7 %) | 16.3 | |
| 2 | 10 m/s | 0.6 | 5.5 | 6.0 (+9 %) | 5.4 (−2 %) | 5.5 | 5.8 |
| 2 | 15 m/s | 1.3 | 10.7 | 13.5 (+26 %) | 10.8 (+1 %) | 10.9 | 12.3 |
| 2 | 20 m/s | 2.2 | 16.6 | 24.0 (+45 %) | 17.0 (+2 %) | 17.2 | 19.7 |
| 2 | 25 m/s | 3.4 | 22.5 | 37.5 (+67 %) | 23.4 (+4 %) | 24.2 | 26.7 |

The mesh with small angles and all its unknowns gives 3.7, 8.3, 14.7 and 23.0° under load 1: the 8 shapes are within 3 % of it, so the error of the linear shapes is the small angles, not the number of shapes. More coupled shapes do not come nearer (16 and 24 are 0 to 4 % above 8). The exact balances took 11 to 34 Newton steps, and the holds that keep the dart from drifting carry at most 0.5 % of the load.

**Which is nearer.** On the owner's dart the coupled modes: under the same frozen load they are within 7 % of the exact mesh at every speed, and the program's linear shapes are 5 % to 67 % too soft, more with every step of speed.

What that means for the question's two ranges: the program's balance on `main` gives 19.7° at 20 m/s and 26.7° at 25 m/s, with the relief. The exact mesh gives 16.6° and 22.5° under the program's own load without the relief, so with it the dart would bend less than that. `main` bends the dart at release too far, by about 19 % at 20 and 25 m/s. That number is no lower bound. A frozen load keeps its direction, while the air's pressure follows the surface and so bends a wing that has turned by 20° about 6 % further (review R23's estimate, not computed here). The relief is larger than that, so the sign holds.

**On every preset.** Run on 2026-12-12 for review R23, which asked: do the coupled shapes stay within 15 % of the exact mesh beyond about 25° of turn? The probe is `the_presets_under_the_air_at_release` in the same file. It asserts nothing.

- Each of the 8 presets under both loads, at 10, 15, 20 and 25 m/s, or up to the speed from which the program's flight of the preset folds up. Only `the_basic` folds up below 25 m/s, from 15 m/s.
- Each preset is thrown in two ways: as the owner threw his dart, which is the throw of the table above, and as the presets' tables and the hard throws of the tests throw (10° up, the nose 5° above the path), which bends every plane further.
- A cell gives the turn of the exact mesh, then the error of the program's 8 shapes (linear), then the error of the same shapes coupled, in bold where it is beyond 15 %.
- "In parts": the solver found no balance with the load of this speed put on from the speed before, and found one with the difference put on in 50 equal parts, where a part that fails is put on with the next ones. Such a balance lies beyond a jump of the mesh, and which balance that is depends on the size of the parts.
- "No balance": the solver found none in either way. The speeds after it were not run. The brackets give the turns of the linear and of the coupled shapes.

Thrown as the owner threw his dart (16.8° up, the nose 2° above the path):

| Preset | Load | 10 m/s | 15 m/s | 20 m/s | 25 m/s |
|---|---|---|---|---|---|
| `classic_dart` | 1 | 1.9°: −2 %, −3 % | 4.1°: 0 %, −3 % | 7.1°: +4 %, −5 % | 10.6°: +8 %, −8 % |
| `classic_dart` | 2 | 1.0°: −1 %, −1 % | 2.2°: +1 %, 0 % | 3.8°: +5 %, +1 % | 5.7°: +9 %, +1 % |
| `front_four` | 1 | 2.3°: −11 %, −14 % | 6.0°: −24 %, **−29 %** | 14.0°: −42 %, **−48 %** | 31.5°: −60 %, **−65 %** |
| `front_four` | 2 | 2.4°: +9 %, −8 % | 5.1°: +15 %, −10 % | 8.6°: +21 %, −10 % | 12.6°: +29 %, −9 % |
| `heavy_nosed` | 1 | 1.3°: +20 %, **−21 %** | 2.6°: +39 %, **−30 %** | 4.3°: +51 %, **−38 %** | 6.3°: +60 %, **−40 %** |
| `heavy_nosed` | 2 | 3.4°: +14 %, −1 % | 7.3°: +23 %, −1 % | 12.1°: +33 %, +2 % | 17.2°: +47 %, +8 % |
| `nakamura_lock` | 1 | 4.8°: +1 %, 0 % | 10.5°: +4 %, −2 % | 17.7° in parts: +9 %, −5 % | 25.4°: +19 %, −7 % |
| `nakamura_lock` | 2 | 2.9°: +3 %, 0 % | 6.4°: +6 %, −1 % | 11.1°: +9 %, −4 % | 16.8°: +13 %, −6 % |
| `suzanne` | 1 | 2.6°: 0 %, 0 % | 5.9°: −1 %, −2 % | 10.5°: −1 %, −3 % | 16.2°: −1 %, −3 % |
| `suzanne` | 2 | 2.2°: 0 %, 0 % | 4.9°: −1 %, −1 % | 8.8°: −2 %, −2 % | 13.7°: −2 %, −3 % |
| `the_basic` | 1 | 13.6°: +12 %, **−20 %** | 26.4°: +29 %, **−34 %** | beyond its fold-up speed |  |
| `the_basic` | 2 | 13.5°: +13 %, −14 % | 26.3°: +30 %, **−26 %** | beyond its fold-up speed |  |
| `the_champ` | 1 | 6.0°: −5 %, −5 % | 13.6°: −6 %, −6 % | 23.2°: −2 %, −6 % | no balance (35.5°, 32.2°) |
| `the_champ` | 2 | 1.9°: +3 %, −1 % | 4.5°: −1 %, +2 % | 8.4°: −6 %, −1 % | 13.8°: −10 %, −4 % |
| `the_stable` | 1 | 1.3°: +2 %, −7 % | 2.6°: +17 %, **−19 %** | 4.2°: +30 %, **−30 %** | 6.0°: +40 %, **−30 %** |
| `the_stable` | 2 | 2.4°: −1 %, −3 % | 5.5°: +1 %, −3 % | 9.4°: +5 %, −1 % | 14.1°: +10 %, +2 % |

Thrown as in the presets' tables (10° up, the nose 5° above the path):

| Preset | Load | 10 m/s | 15 m/s | 20 m/s | 25 m/s |
|---|---|---|---|---|---|
| `classic_dart` | 1 | 9.0°: +13 %, −3 % | 17.6°: +29 %, −9 % | no balance (40.5°, 23.2°) | not run (63.2°, 30.2°) |
| `classic_dart` | 2 | 7.7°: +16 %, 0 % | 14.9°: +34 %, −3 % | 22.8°: +56 %, −7 % | 30.3°: +84 %, −8 % |
| `front_four` | 1 | 7.5°: −27 %, **−34 %** | 27.8°: −55 %, **−62 %** | 53.5°: −59 %, **−67 %** | 58.5°: −41 %, **−55 %** |
| `front_four` | 2 | 5.7°: +23 %, −7 % | 11.0°: +43 %, −1 % | 16.4°: +71 %, +9 % | 21.0°: +109 %, **+24 %** |
| `heavy_nosed` | 1 | 12.4°: +8 %, +7 % | 25.1°: +20 %, +13 % | no balance (53.6°, 46.3°) | not run (83.8°, 64.7°) |
| `heavy_nosed` | 2 | 8.0°: +11 %, +4 % | 17.1°: +17 %, +5 % | 27.4°: +28 %, +8 % | 36.6°: +50 %, **+16 %** |
| `nakamura_lock` | 1 | 15.1°: +8 %, −4 % | 29.2° in parts: +25 %, −8 % | 40.3°: +62 %, −6 % | 47.2°: +116 %, +2 % |
| `nakamura_lock` | 2 | 11.3° in parts: +9 %, −3 % | 23.0°: +20 %, −7 % | 33.7° in parts: +46 %, −6 % | 41.4°: +86 %, −1 % |
| `suzanne` | 1 | 7.7°: −1 %, −2 % | 17.2°: −1 %, −2 % | 28.1°: +8 %, +4 % | 36.9°: +28 %, **+18 %** |
| `suzanne` | 2 | 6.8°: −2 %, −1 % | 15.3°: −2 %, −2 % | 25.3°: +6 %, +2 % | 34.0°: +23 %, +14 % |
| `the_basic` | 1 | 25.9° in parts: +26 %, **−34 %** | 41.7°: +75 %, **−40 %** | beyond its fold-up speed |  |
| `the_basic` | 2 | 24.6°: +27 %, **−25 %** | 40.6°: +74 %, **−31 %** | beyond its fold-up speed |  |
| `the_champ` | 1 | 19.3°: −6 %, −7 % | no balance (40.6°, 36.8°) | not run (72.1°, 57.3°) | not run (112.6°, 77.6°) |
| `the_champ` | 2 | 10.4°: −17 %, −7 % | 23.4°: −17 %, −7 % | no balance (34.3°, 36.8°) | not run (53.6°, 52.6°) |
| `the_stable` | 1 | 14.4°: +3 %, +1 % | no balance (33.3°, 30.5°) | not run (59.1°, 47.7°) | not run (92.4°, 64.1°) |
| `the_stable` | 2 | 8.7°: +3 %, 0 % | 18.7°: +8 %, 0 % | 29.0°: +23 %, +6 % | 37.9°: +46 %, +15 % |


**What the presets say.** Of the 120 rows, 107 have a reference, 5 of them found in parts.

- Over all 107 rows the coupled shapes are within 15 % in 83 and the linear shapes in 56. The coupled shapes are the nearer of the two in 68.
- Beyond 25° of turn there are 25 rows. The coupled shapes are within 15 % in 14 of them, the linear shapes in 2.
  - Not within: `front_four` under load 1 at 28° to 59° (−55 % to −67 %), `the_basic` at 26° to 42° (−26 % to −40 %), `heavy_nosed` at 37° (+16 %) and `suzanne` at 37° (+18 %).
  - Within: `nakamura_lock` at 25° to 47° (−8 % to +2 %), `classic_dart` at 30° (−8 %), `heavy_nosed` at 25° and 27°, `suzanne` at 25° to 34°, `the_stable` at 29° and 38° (+6 % and +15 %).
  - `the_champ` has no reference beyond 25°.
- Below 25° the coupled shapes leave 15 % on four presets: `front_four` under load 1 from 6° of turn, `the_basic` from 14°, and `heavy_nosed` and `the_stable` under load 1 with the owner's throw, where the parts turn by only 1° to 6° (−19 % to −40 %). In these last rows the mesh with small angles and all its unknowns is off as well, by up to +65 %. A likely reason is that the paper bends more inside its parts than the parts turn; this was not examined.
- `the_basic` is the one preset whose flight folds up. At its 15 m/s the exact mesh turns a part by 26° under both loads with the owner's throw, the linear shapes by 34°, the coupled shapes by 17° and 20°.
- `front_four` under load 1 gives way far more than any small-angle model says: the mesh with small angles and all its unknowns is as far off as the 8 shapes (−59 % and −60 % at 25 m/s). Its turn grows as 2.3°, 6.0°, 14.0° and 31.5° while the load grows as 1, 2.3, 4 and 6.3. Which part gives way was not examined.
- 13 rows have no reference, because at 6 loads the solver found no balance in either way. Whether the plane has no balance there, which would mean that it folds up, or the solver cannot reach it is not known. The linear shapes turn by 33° to 54° at these loads.

So the answer to the review's question is: on five presets yes, on two no, on one unknown. Beyond 25° of turn the coupled shapes stay within 15 % on `nakamura_lock` up to 47° and on four more presets up to about 35°, two of which pass 15 % at 37°. They miss by 26 % to 67 % on `front_four` and on `the_basic`, the only preset whose flight folds up. They are nearer than the linear shapes in 19 of the 25 rows.

### E2: the coupled modes with two exact shapes

Run on 2026-12-11, and run again the same day after review R23 found two faults in the first run. It is an experiment: the code was test code (`crates/paper-flight/src/flex/probe/candidate.rs` and `coupled.rs`), it is not wired into the throw screen, and no default changed.

**Where the code is.** The candidate flies with a spring between its shapes that the flight model does not have, so it changes the model and lives on the local branch `experiment/e2`, at commit `6e52139` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)). The coupled shapes it is built from use the model without changing it: `crates/paper-lab/src/bending/coupled.rs`. The test is `candidate_1_of_d106_passes_the_test_set_for_a_method`; it is ignored with its result.

**The candidate.** The program's 8 bending shapes with the stretching they cause (the fourth-order coupling of [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)'s table), and two more shapes in the set: balanced shapes of the mesh with exact angles. For the dart in the air these are its shapes under the air's load at release at 25 m/s and in the glide. A held sheet and a held dart have no release and no glide. There the two shapes are the exact shapes of the same case under the largest load of the test and under a light one: for the sheet the load at which it slopes by 30° and a tenth of it, for the coin the dart with the coin at place A and under its own weight.

**How the set takes an exact shape.** A large bend also slides the paper in its own plane. With the small angles of the program's shapes that sliding would stretch the paper, so the set cannot take an exact displacement as it is. It takes the *bending part* of the displacement, a term of this experiment: the shape of the mesh with small angles that has the same turn at every hinge, the same strain in every triangle and the same gap between loose layers as the exact shape has. The coupling works the sliding out again. For a flat sheet the bending part is the exact displacement across the sheet; the two give results within 1 % of each other.

**The test** ([D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)): within 15 % of the reference of [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) on a blank sheet held at a corner and at an edge up to 30° of slope, on the coin on the wing, and on the dart under the air's load at release; and a flight that costs at most 0.25 s per second natively. The reference is solved on the same 12 mm mesh as the shapes, so the test measures the method and not the mesh. The sheet is loaded with rising shares of its weight up to the share at which the reference slopes by 30°. The next share beyond it is printed and not counted.

**Result.** Error against the reference; a row fails beyond 15 %.

| Case | Reference | The program's 8 shapes (linear) | The same, coupled | The candidate, first run (exact shapes cut to 48 modes) | The candidate, run again (bending part) |
|---|---|---|---|---|---|
| Sheet held at a corner, slope 2° | 11.3 mm | +18 % | −9 % | −1 % | 0 % |
| The same, 5° | 27.0 mm | +23 % | −15 % | −8 % | 0 % |
| The same, 10° | 52.1 mm | +28 % | −25 % | −22 % | +1 % |
| The same, 20° | 98.9 mm | +35 % | −40 % | −38 % | +7 % |
| The same, 30° | 146.9 mm | +45 % | −48 % | not run | **+16 %** |
| The same, 42°, beyond the range | 202.9 mm | +64 % | −54 % | −52 % | +32 % |
| Sheet held at a short edge, slope 1° | 3.8 mm | +23 % | −2 % | −1 % | 0 % |
| The same, 2° | 9.2 mm | +28 % | −10 % | −1 % | 0 % |
| The same, 5° | 17.7 mm | +32 % | −22 % | −4 % | 0 % |
| The same, 9° | 34.3 mm | +37 % | −37 % | −12 % | 0 % |
| The same, 21° | 80.4 mm | +46 % | −57 % | −33 % | +7 % |
| The same, 30° | 114.3 mm | +55 % | −63 % | not run | +13 % |
| The same, 37°, beyond the range | 142.1 mm | +65 % | −67 % | −45 % | +21 % |
| Coin at the wing's corner (place A), two books | 27.7 mm | +51 % | −32 % | −28 % | −9 % |
| Coin at place B, two books | 8.5 mm | +24 % | −6 % | +4 % | +5 % |
| Dart at release, 10 m/s (load 1 of E3) | 3.4° | +5 % | −1 % | −1 % | −1 % |
| The same, 15 m/s | 6.8° | +20 % | +2 % | +2 % | +2 % |
| The same, 20 m/s | 10.6° | +36 % | +4 % | +6 % | +4 % |
| The same, 25 m/s | 14.8° | +53 % | +6 % | +12 % | +6 % |

For the held sheet the number is how far its furthest point moves, for the coin the drop of the reading point, for the dart the largest turn of a part.

Cost, the owner's throw at 10 m/s, three times in one job on the rented machine: the stiff flight 0.023 s per second of flight, the program's bending flight 0.085 s, the candidate 0.149 to 0.151 s. That is 1.77, 1.75 and 1.77 times the program's bending flight, or 0.147 s on a quiet machine: inside the 0.25 s. The first run's shapes cost 1.17 times. The two further shapes of the dart in the air now swing at 1.0 and 7.9 kHz, against 12 to 53 Hz for the program's 8; why they cost more was not examined.

**What it says.** 16 of 17 rows pass. The candidate fails by one row: the sheet held at a corner at 30° of slope, 16 % too soft.

- The kind of failure: accuracy at the end of the tested range, too soft, growing with the slope on both sheets (+7 % at 20°, +13 % and +16 % at 30°, +21 % and +32 % beyond the range). A set that lacks a shape comes out too stiff, and this set holds the bending part of the exact shape under the 30° load itself. So the error is in the energy that the coupling gives a shape, not in the set. The coupling keeps the stretching to the fourth power of the bend and drops what lies beyond.
- The failing row lies on the bound: 15.5 % with the bending part, 14.7 % when the two shapes of the sheet are the exact displacements across the sheet. The verdict "fails" therefore rests on half a percent. That the error passes 15 % near 30° and keeps growing does not.
- The idea behind the candidate is confirmed up to about 20° of slope. There the two exact shapes take the coupled shapes from −40 % and −57 % to +7 %, and on the coin at the wing's corner from −32 % to −9 %.
- On the dart at release the two further shapes change nothing (the same turn to three digits as the 8 coupled shapes alone). What the exact shape of the dart in the air has beyond the 8 shapes is stretching of the paper, which hardly moves a part.

**The first run and review R23.** The first run reported 6 of 17 rows outside 15 %, all too stiff, and named the coupling as the likely cause. Both statements were wrong, and the review found why:

- The first run took of each exact shape only what the 48 lowest modes hold of it. That cut is what made the candidate too stiff. Run again for this page with the first run's shapes: cut, the first run's column above comes out again; with the exact displacement across the sheet, the corner-held sheet is 0 %, 0 %, 0 %, +5 % and +31 % off at 2° to 42°, and the edge-held sheet −1 %, 0 %, 0 %, 0 %, +5 % and +19 % at 1° to 37°. These are the review's numbers.
- The first run counted the rows at 42° and 37°, which lie beyond the range that [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) tests.

**The folded dart, which the review's run did not cover.** "Across the sheet" has no meaning on a folded plane, so the exact shape had to be taken in another way. Three were tried, in this order, and the third is the one the test uses. It was chosen after the first two were seen to miss on the coin, so the coin's row is not a blind result:

1. The nearest displacement, weighed by mass, that stretches no paper and parts no layers to first order. On a flat sheet this is the displacement across the sheet. On the dart it leaves out 80 % and 86 % of the two exact shapes, and the coin at the wing's corner stays 29 % too stiff (19.6 mm): held between two books, the dart does stretch its paper and part its layers when the coin bends it.
2. The nearest displacement that stretches the paper to first order as much as the exact shape stretches it with exact lengths: 31 % too stiff (19.2 mm).
3. The bending part as defined above: 9 % too stiff (25.3 mm).

**What follows.** Nothing is built. [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) stands: the program keeps its linear shapes, and the candidate gets no further shape and no factor to pass its last row. What the result is worth is the owner's to decide: the candidate is within 7 % up to 20° of slope and within 9 % on the folded dart, and it needs exact shapes computed beforehand for each plane and each load case.

### E4: the moment of Andersen and others in place of the lift's arm

Run 2026-12-12 on the branch `e4-lift-arm`. It is an experiment: the probes in `crates/paper-flight/src/sim/probe.rs` print and assert nothing, the switch in `crates/paper-flight/src/aero/probe.rs` existed only in builds for tests, and nothing in the program changed.

**Where the code is.** On the local branch `experiment/e4`, at commit `6e52139` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)): the experiment changes the model, so `main` carries no switch for it. The commands under "To repeat" run there. **Outcome: the test fails. With the paper's moment no plate tumbles.**

**The question.** Andersen, Pesavento and Wang (2005) filmed aluminium plates that fall in water and worked out the torque of the water on them. They found that the water's force acts within about 1 % of the chord from the plate's centre, and that a lift placed a quarter chord ahead of the centre gives 2 to 4 times the measured torque. The fast model places its attached lift there; this page calls that distance the **lift's arm**. Their second paper writes the water's torque with two terms and none for the lift:

- **Munk's moment**: the couple that a fluid without friction puts on a body which moves at an angle to its own axes, `−v × p`, where `p` is the momentum of the added mass ([model.md, section 8](model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll)). The fast model leaves it out.
- A **braking torque** against the turning, `π ρ a⁴ (μ1 U/a + μ2 |ω|) ω` per length of span, with the half chord `a`, the turning rate `ω` and a speed scale `U` from the plate's weight. The paper sets both constants to 0.2 so that its solutions swing at the right pace. They are the paper's fit, not a measurement.

Does the fast model reproduce the measured plates when its moment is this one: no lift's arm, Munk's moment in full, the paper's braking torque?

**The test, fixed before any run.** It was committed with the switch before the first flight (commit `594a5ee`). Speeds in cm/s, turning rates in rad/s, from the paper's tables 1 and 3 and its section 4.1:

| Plate (thickness over chord) | Must come out as | Sideways | Descent | Turning rate | Other |
|---|---|---|---|---|---|
| 1/14 | flutters: swings from side to side and never turns over | 19.8 | 9.0 | 6.8 | frequency 9.8 rad/s |
| 1/5 | tumbles: turns over and over in one direction | 14.2 | 8.1 | 25.5 | descent angle 29.7° |
| 1/8 | tumbles | 15.9 | 11.5 | 14.5 | descent angle 35.8° |

Pass: the kind of motion is right from every start angle for all three plates, and every number, averaged over the start angles, is within 15 % of the measurement. For the 1/14 plate the paper averages the sizes of the sideways speed and of the turning rate, for the tumbling plates the values themselves; the probe does the same. The paper states a descent angle for the 1/8 plate only; the 29.7° are the angle of the two speeds of the 1/5 plate.

Each plate is let go at rest with its nose 10°, 30°, 45° and 60° up and falls for 30 s. The first 5 s are left out, and the rest is cut to whole swings or whole turns. A plate tumbles if it makes at least 3 turns and its net turn is at least 0.9 of all its turning. It flutters if its upper face never points down and its sideways speed reverses at least 4 times. Anything else is "other".

**The plates in the model.** Aluminium, 2.7 times as dense as the water, 19 cm long, 0.81 mm thick (1/14 and 1/8) or 1.62 mm (1/5 and 1/6); water of 1000 kg/m³ and a viscosity of 0.0089 cm²/s. The model has no buoyancy, so gravity is scaled by `1 − 1/2.7`. The model's plates have their moment of inertia without dimension (the paper's `I*`) at 0.164, 0.458 and 0.286 where the paper states 0.16, 0.48 and 0.29: the model's sheet has no thickness in its inertia. The motion stays in its plane (the speed out of it stays below 1e-9 m/s), and a flight at half the time step gives the same averages for every regular motion.

**The switch.** The environment variable `E4_MOMENT` names the parts; `paper` turns on all three.

| Part | What it does |
|---|---|
| `centred` | Every strip's force, attached and separated, acts at the strip's mid-chord. That removes the lift's arm, and with it the moment of a bent-up trailing edge and the lattice's own damping of pitching. |
| `munk` | Munk's moment in full, from the model's own added mass. |
| `paper-damping` | The paper's braking torque in place of the model's turning drag. |

One check of the switch: for a flat plate without ends at a small angle, Munk's moment equals the lift times a quarter chord. On three presets at 5° Munk's couple is 25 % more (`classic_dart`), 4 % less (`suzanne`) and 10 % less (`the_stable`) than the moment that `centred` takes away.

**Result.** The mean over the four start angles; a range in brackets where the starts differ; the error against the measurement behind it. "Program" is the fast model as it is; rerun on 2026-12-12 with the guard on the force of the turning air ([README, "Added mass"](README.md#the-guard-on-the-force-of-the-turning-air)), which moved the 1/14 descent from 12.8 to 12.9 and the 1/5 and 1/6 numbers by up to 0.9 and kept every kind. The two variants below ran before it.

| Plate | Number | Measured | Program | The paper's moment |
|---|---|---|---|---|
| 1/14 | kind | flutters | flutters, 4 of 4 | flutters from 45° and 60°; from 10° and 30° it falls face down (flat, its face to the flow) without a swing |
| | sideways | 19.8 | 31.6, +60 % | 6.3 (0.5 to 12.2), −68 % |
| | descent | 9.0 | 12.9, +43 % | 9.1 (4.4 to 13.7), +1 % |
| | turning rate | 6.8 | 5.5, −19 % | 7.3 (1.8 to 12.8), +7 % |
| | frequency | 9.8 | 7.4, −25 % | 20.8 in the two falls that swing, +113 % |
| 1/5 | kind | tumbles | other, 4 of 4: turns over both ways, 4 to 5 net turns in 25 s | falls face down, 4 of 4, and trembles (0.7 cm/s at 93 rad/s) |
| | sideways | 14.2 | 0.9 (0.5 to 1.5), −94 % | 0.0, −100 % |
| | descent | 8.1 | 10.9 (10.2 to 11.2), +34 % | 18.5, +128 % |
| | turning rate | 25.5 | 1.1 (0.9 to 1.2), −96 % | 0.0, −100 % |
| | descent angle | 29.7° | 85.2° | 90.0° |
| 1/8 | kind | tumbles | tumbles, 4 of 4 | none tumbles: face down and trembling from 10°, 30° and 45°, a wide flutter from 60° |
| | sideways | 15.9 | 25.0, +57 % | 0.0, −100 % |
| | descent | 11.5 | 12.5, +9 % | 11.0 (6.3 to 12.6), −4 % |
| | turning rate | 14.5 | 10.8, −25 % | 0.0, −100 % |
| | descent angle | 35.8° | 26.7°, −26 % | 90.0° |

Neither moment passes. The program has the kind right for two plates of three and one number of twelve within 15 %. The paper's moment has the kind right for no plate from every start; the three numbers it has within 15 % are means over falls of different kinds.

**The two further variants.** Both were named with their reasons in the probe before their runs (commit `b9d0369`).

1. `centred,munk`: the paper's moment with the model's own turning drag. Reason: the two constants of the braking torque are the paper's fit, so this run says whether they or the form of the moment make the test fail.
2. `paper-damping`: the program's moment with the paper's braking torque. Reason: it is the only part that leaves a glide its moment.

| Plate | Measured: sideways, descent, turning rate, other | Variant 1: Munk's moment, the model's turning drag | Variant 2: the program's moment, the paper's braking torque |
|---|---|---|---|
| 1/14 | flutters; 19.8, 9.0, 6.8, 9.8 rad/s | flutters from 3 starts of 4 (from 30° its upper face points down once); 28.1 (+42 %), 9.1 (+1 %), 7.1 (+4 %), 9.0 rad/s (−8 %) | flutters from every start, in two different ways: 11.5 (1.3 to 14.9), 7.6 (5.6 to 13.6), 5.6 (1.4 to 7.0), 18.2 rad/s (+86 %) |
| 1/5 | tumbles; 14.2, 8.1, 25.5, 29.7° | other: turns over both ways; 0.5, 9.7 (+20 %), 0.8, 87° | small swings face down (from 10° and 30°) or turns over both ways; 1.6, 14.9 (+84 %), 0.6, 82° |
| 1/8 | tumbles; 15.9, 11.5, 14.5, 35.8° | tumbles; 12.8 (−19 %), 3.3 (−71 %), 26.9 (+86 %), 14.5° (−60 %) | flutters, does not tumble; 0.0, 7.7, 0.0, 90° |

Both fail. A third combination needs no run: with every force at mid-chord and without Munk's moment, only a braking torque acts about the span of a flat plate, so the plate keeps the angle it was let go at.

**Beside the test.**

- The 1/6 plate, which the paper calls apparently chaotic (sizes 15.2 and 16.1, descent 16.2): the program turns it over both ways without a pattern (18.6, 17.2, descent 12.9); with the paper's moment it falls face down.
- Every plate with a span of 50 chords, which the model takes as a plate without ends: the same kinds with both moments. The program's 1/8 plate then descends at 29.5°.
- The 13° that [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and the [targets](#targets) hold against the measured 35.8° are not the aluminium plate's. They belong to the plate of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)'s own test, a sheet of paper 50 mm by 1 m in air with `I*` 0.30, which this harness puts at 14.0°. A sheet of paper with the 1/8 plate's own proportions (span 29.3 chords, `I*` 0.286) descends at 22.9°, the aluminium plate in water at 26.7°. So the program misses the measured plate by 26 %, not by 64 %, and its descent angle grows with the span of the plate.

**The presets with the paper's moment.** From the probe `the_presets_with_this_moment`: where a preset balances (the angle of attack at which the air's moment is zero), and how far it flies thrown 10° up from 1.8 m at 6, 8 and 10 m/s.

| Preset | Balance angle: program | forces at mid-chord only | the paper's moment | Distance in m: program | the paper's moment | Class |
|---|---|---|---|---|---|---|
| `classic_dart` | 5.0° | 1.3° | 7.8° | 6.7, 9.9, 12.4 | 7.3, 8.8, 8.7 (−30 % at 10 m/s) | changes at 10 m/s: a stall |
| `front_four` | 15.4° | 0.0° | 24.7° | 3.4, 3.4, −9.0 | −0.2, −1.8, 0.7 | changes at every speed |
| `heavy_nosed` | 6.3° | 2.4° | 6.7° | 7.2, 9.8, 11.1 | 7.4, 9.4, 10.2 (−8 %) | the same |
| `nakamura_lock` | 5.9° | 0.9° | 7.6° | 7.7, 9.8, 10.9 | 7.5, 8.1, 7.5 (−31 %) | changes at 10 m/s: a stall |
| `suzanne` | 5.2° | 0.6° | 4.7° | 6.8, 10.6, 13.6 | 6.5, 10.3, 13.8 (−5 %) | the same |
| `the_basic` | 13.2° | −1.0° | 19.4° | 5.8, 8.3, 4.2 | −0.9, −2.1, −7.4 | changes at every speed |
| `the_champ` | 6.3° | 0.5° | 13.4° | 8.3, 9.9, 10.6 | 7.5, 8.1, −2.1 | changes at 6 and 8 m/s: stalls and a turn-over |
| `the_stable` | 6.4° | 2.2° | 5.9° | 7.3, 9.4, 10.3 | 7.0, 9.5, 10.6 (−3 %) | the same |

Three presets keep their class and their distance within 15 %; five do not. With every force at mid-chord and nothing else, no preset glides: the air's force then acts 13 % to 24 % of the plane's length behind the centre of mass at every angle (three presets looked at), the plane balances near the angle at which it carries no lift, and all eight dive. Munk's couple then takes the place of the lift's arm, and a glider is stable because the force at the centre of the wing's area lies behind the centre of mass by more than that couple pushes the nose up. But the couple and the arm agree only for a flat plate without ends. On a folded plane they differ by −10 % to +25 % at the balance angle, the balance is the small difference of two large moments, and the moment of the bent-up trailing edge is gone, so the balance angle moves by up to 9°. In a preset's glide the turning rate times the length over the speed is 0.012 to 0.037, and a change that only acted on a turning plane would vanish there. This one does not, because it changes the moment of a plane that does not turn.

**The existing tests with the paper's moment.** The crate's tests outside `src/` link the library without the switch. For this one run the four `#[cfg(test)]` marks of the switch were removed in the working tree, the whole suite was run, and the marks were restored; that edit is not committed. Without `E4_MOMENT` all 252 tests pass but one, which fails only because of the edit itself: the test of the module cycles sees the probe. With `E4_MOMENT=paper`, 53 change, all from pass to fail:

| Tests | With the paper's moment |
|---|---|
| Li's plates (`the_plates_fly_lis_four_modes_in_his_order`) | all 25 plates dive; none tumbles and none glides |
| The plates without ends (`plates_without_ends_flutter_when_light_and_tumble_when_heavy`) | fails at all six inertias: none flutters at 0.16 and 0.19, none tumbles at 0.27 to 2.2 |
| The tumbling plate of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) (`a_tumbling_plate_descends_at_the_measured_angle`, `a_tumbling_plate_is_carried_by_the_lift_from_turning`) | falls face down, 90° |
| The 120 drops of an A4 sheet (`a_dropped_a4_sheet_swings_down_and_never_turns_over`) | passes as before |
| `front_four` (`front_four_stalls_and_lands_in_front_at_every_speed_from_5_5_to_6_5`) | fails: repeated stalls, lands 1.0 m behind the thrower at 5.5 m/s |
| The presets (`corpus_flights`: 5 of 8; `report_grid`: 1 of 2; `handling`: 9 of 18) | the classic dart misses its published distance at 9 m/s; `the_basic` and `the_stable` turn their noses more than 30° from the path |
| Plain gliders (`validation`: the glide ratio, the phugoid, the plate balanced near the quarter chord) | glide ratio 0.15 where 3 to 8 is asked; the neutral point of a rectangular wing at 8 % of the chord |
| The air adds no energy (`robustness`: 4 of 9) | fail: Munk's moment is outside the guard on the power of the air loads |
| The rest | 9 unit tests, 3 of `derivatives`, 3 of `lateral`, 4 of `flex_flight`, 1 of `fold_up`, 5 examples of the crate's README |

**What it shows.**

1. The paper's moment does not make the fast model reproduce the measured plates. It is further off than the program's moment: the program tumbles the 1/8 plate and flutters the 1/14 plate, the paper's moment tumbles none.
2. The reason is Munk's moment in full. It turns a plate face down and holds it there. The experiment paper says so itself: in its section 6.4 the torque of the fluid without friction is 10 to 100 times the torque it measured. That is further off than the lift's arm, which it puts at 2 to 4 times. The second paper keeps the term all the same, in equations that it offers for the kind of motion, not for the numbers: by its own map of solutions (its figure 4b, read off, not run here) they flutter for every `I*` it draws below 1.2 in its measure (from about 0.2), and the two measured plates that tumble have 0.34 and 0.54 in that measure.
3. The two fitted constants are not what fails. With the model's own turning drag in their place (variant 1) the 1/8 plate tumbles, but at 14.5° and with 1.9 times the measured turning rate, and the 1/5 plate turns both ways. The paper's braking torque alone (variant 2) is 3.4 to 4.1 times the model's turning drag at the measured turning rates of the two tumbling plates (by the two formulas, for fully separated flow), and with it no plate tumbles.
4. The moment of a glider cannot be exchanged this way. Five presets of eight change, Li's plates and the plates without ends fail, and the plain gliders stop gliding.
5. The program's moment fails the test as well, by the numbers in the table. Open question 2 stays open, with a better number: the plate as measured descends at 26.7° in the program, not at 13°.

**What it does not show.**

- It does not show that the lift's arm is right for a turning plate. The measurement stands: the torque on these plates is small. No law with a source was found here that makes it small in a turning plate and leaves a glide alone.
- It does not test the second paper's equations as a whole. Only the moment was exchanged; the forces stayed the model's (the lattice, the plate law, a rotational lift of 1.1 where the paper's equations use π, the force of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)). Whether the paper's own equations give the three plates within 15 % was not run.
- The model's plates have ends. The 19 cm span gives a plate coefficient of 1.45 to 1.70 where the paper works with 2.0. The run with 50 chords of span gives the same kinds.
- Buoyancy is a scaled gravity. That is exact for the weight of a body of one material.
- The run of the existing tests cannot be repeated from the committed code without removing the four marks again.

**To repeat.** On the branch `experiment/e4`, from the repository's root:

```text
cargo test -p paper-flight --lib sim::probe -- --ignored --nocapture --test-threads 1
E4_MOMENT=paper cargo test -p paper-flight --lib sim::probe -- --ignored --nocapture --test-threads 1
E4_MOMENT=centred,munk cargo test -p paper-flight --lib sim::probe -- --ignored --nocapture --test-threads 1
E4_MOMENT=paper-damping cargo test -p paper-flight --lib sim::probe -- --ignored --nocapture --test-threads 1
```

## Slices

Each slice is one round, merges alone and brings its tests. They replace slices 4b and 4c of [the plan's step 4](../ROADMAP.md#step-4-the-flight-model-built-in-slices); 4a, 4d, 4e and 4f stand.

| Slice | Builds | Owns | Its test |
|---|---|---|---|
| N1 | [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others): the force, the 120 drops as a test, the presets' new values, the new test of `front_four` | the stiff model in `crates/paper-flight` (`aero/`, `sim/`, its tests) | the held-back cases of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), as tests |
| N2 | [D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) in part: renewal every step; the 8 mm mesh withdrawn ([D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)); the cost measured on a quiet machine before the merge | `crates/paper-flight/src/flex/` | the largest turn at a quarter step within 2 % at 25 and 27 m/s |
| N3 | [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending): the exact solver as test code, the targets of the hanging sheet and the coin, the predictions on the measurements page computed anew. Built 2026-12-11 | `crates/paper-flight/src/flex/energy/`, the probes | a narrow strip within 1 % of the elastica with the stiffness its mesh shows, on six meshes; the whole sheet within 5 % of the plate's elastica at 3 mm (the design's "the elastica within 4 % at 6 mm" did not hold, see [D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)) |
| 4a | The paper's values as optional fields of `paper` in the fold program file; the default derived from the thickness, so that today's presets (0.1, 0.11 and 0.125 mm) keep their values | `paper-fold`'s file format, `StiffnessParams` | every preset flies as before |
| E1 to E3 | The experiments of open questions 1 (the section), 3 and 4; each ends with a report, not with a merge. All three are run; the tool of E1 is on `main` in `tools/flow-sim/` as it was run, with its review's findings ([research 18](../research/18-flow-simulation.md)) | a branch each | |
| E4 | The experiment of open question 2 with the moment of Andersen and others; run, the test failed | the branch `e4-lift-arm` | its own, fixed before the runs |

What a larger native budget buys was ranked by the review before any run. After the runs: a renewal every step is taken and a finer mesh (8 mm) is withdrawn ([D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)); a stiffness that couples the modes is the first candidate of [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet); a finer lattice for bending air is rejected ([D107](#d107-the-air-still-does-not-see-bending-inside-a-chord)); air with memory is the likely answer to open question 2 and has not been costed.
