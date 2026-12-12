# Flight: the next model

**This page is a design. D103 is built and D104 in part; both have moved to the program's pages. Nothing else on it is built.** The program on `main` flies as [model.md](model.md) and [flexible-plane.md](flexible-plane.md) say. As a slice of this page is built, its text moves to those pages, and when all of it is built or dropped this page goes to the [archive](../archive/README.md).

Written on 2026-12-11 for step 3 of [the plan](../ROADMAP.md#step-3-the-flight-model-designed-before-it-is-built). Back to the [flight page](README.md) or the [documentation hub](../README.md).

It rests on runs in the real model, not on derivation alone:

- A first design was written without a build ([archive](../archive/next-model-first-design-2026-12-11.md), D95 to D101). Its review found three of its parts not fit to build from (report `.claude/reports/r15-next-model-review.md`).
- The **air experiments** flew plates, sheets and the presets with each candidate change of the air law (report `.claude/reports/f2-air-experiments.md`, branch `experiments/air-r16`).
- The **bending experiments** solved the mesh with exact angles and compared three ways to bend paper (report `.claude/reports/f3-bending-experiments.md`, branch `worktree-agent-a08e16c47b5f75154`).

The reports are not in git; their raw outputs are in `library/scripts/next-model/`. The main session reran three key rows of each report and got the same numbers.

The page follows the plan's rule for choosing a model ([How the plan chooses its work](../ROADMAP.md#how-the-plan-chooses-its-work)): each decision names what its constants rest on, which cases it was chosen on and which it then met without tuning, and the test that would break it.

## The outcome

| Question of step 3 | Answer | State |
|---|---|---|
| A sheet that falls as a real one | One force of the air that the model left out, taken from a measured law without a new constant, stops a dropped stiff A4 sheet from turning over ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | built, slice N1 |
| The thrown sheet | Still turns over once with every air law that keeps the measured plates. Whether bending prevents that in a real sheet is not known ([open questions](#open-questions-and-the-experiments-that-answer-them)) | open |
| Hard throws that give different results at different step sizes | Two numeric causes: the renewal every 4th step is removed; the 12 mm mesh stays, with its offset ([D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)) | built in part, slice N2 |
| The owner's coin and hanging sheet | Solved on the mesh with exact angles, the coin gives 26 to 30 mm where he read 22 to 27 mm. That solver becomes the reference of the tests ([D105](#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)) | decided, slice N3 |
| Paper that bends inside a part | No method tried is both accurate for large bends and fast enough. The program keeps its bending shapes with the renewal every step of D104; the choice of a better method waits for two experiments ([D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)) | not chosen |
| Air that sees bending inside a wing | Not built. The finer lattice that was to make it stable does not ([D107](#d107-the-air-still-does-not-see-bending-inside-a-chord)) | rejected for now |
| The paper's values in the file | As the plan says (request 116), with the default derived from the thickness | slice 4a, unchanged |

## D103: The air pushes a turning plate sideways: the added-mass force of Li and others

Built in slice N1 on 2026-12-11. The decision, its cases and its numbers now live in [the flight page, D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), its derivation in [model.md, section 8](model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll).

## D104: The air's loads on the bending shapes are renewed every step, and the mesh is 8 mm

Built in part in slice N2 on 2026-12-11. The renewal every step is in the program; its reason, its convergence table and its test are in [flexible-plane.md, D48](flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice). The 8 mm mesh is withdrawn ([D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)): this design missed the two checks of D46 for which D70 had kept 12 mm, and on 8 mm they fail again. The limit of 25 m/s on the throw screen stays: at 27 m/s the 12 mm mesh turns the owner's dart by 50.5°, 10 % above the finer meshes, and past 45° the bending shapes are not shapes paper can take.

## D105: The mesh solved with exact angles is the reference for bending

**Decision.** A solver for the mesh's balance with exact angles and lengths (Newton's method with a new tangent stiffness at every step, the load halved where a step fails) becomes part of `paper-flight` as code for tests and probes. It does not run in a flight. The targets of bending (the hanging sheet, the coin on the wing, a held sheet) are checked against it, and the predictions for the owner's measurements come from it.

**Why.** The mesh with small angles, which the program uses for its bending shapes, is 10 % off at 0.6° of slope and 28 to 130 % too soft beyond. The exact solver agrees with the elastica within 2 to 4 % on a 6 mm mesh, and it moves the coin at the wing's corner from 31 to 34 mm to 26 to 30 mm (the owner read 22 to 27 mm), without building a curve into the wing. The first design's cheaper iteration (one kept factor) fails in every row.

**What it rests on.** The mesh's own stiffnesses. One of them is not measured for the owner's sheet: how easily the paper stretches in its plane (`STRETCH_MODULUS`, derived from the bending stiffness by plate theory). With the firmest hold, four times that value halves the coin's drop. So the coin test is a check of the solver, not a fit of it.

**Cost.** 30 ms per Newton step at 12 mm, 95 to 170 ms at 8 mm; a plane's own weight takes 8 to 12 steps. That is too slow for a flight and fine for a test.

**The test that would break it.** The hanging sheet must converge to the elastica as the mesh gets finer (it does: 6 mm is within 4 %). The owner's coin at place B ([measurements, experiment 2](measurements.md#experiment-2-the-coin-on-the-wing)) is held back: the solver predicts 8.2 to 8.5 mm with the program's paper.

## D106: How paper bends inside a part is not chosen yet

**Decision.** The program keeps its bending shapes (linear modes about the stiff shape) with the renewal every step of D104 and the 12 mm mesh. The mesh is chosen again with the method. No better method is built until one passes the test below. The plan's slice 4c waits for that.

**What was tried**, each against the reference of D105:

| Method | Error against the reference | Cost per second of flight, native | Shape of a bent sheet |
|---|---|---|---|
| Linear modes (`main`) | within 10 % only up to 0.6° of slope; 28 to 130 % too soft beyond; coin 45 to 56 mm | 0.060 s | a dome, which paper cannot take |
| Modes with a fourth-order coupling for the stretching (8, 16, 24 modes) | within 10 % up to 2.5° (8 modes) or 5° (24); 20 to 47 % too stiff from 10° to 57°; coin 14 to 21 mm | 0.082 s with 8 modes; 16 fit the budget, 24 do not | one curl, roughly right |
| The mesh itself, stepped in time with implicit steps | the reference in shape | 0.7 to 2 s at 30 mm, 33 to 113 s at 12 mm | one curl |

The coupled modes add no constant and are nearer than the linear ones everywhere, but they failed the test that was set for them before the runs (within 15 % of the reference on a held sheet and on the coin). The stepped mesh is right and 3 to 500 times over the budget, and the air has no load for it.

**The test a method must pass.** Within 15 % of the reference of D105 on: a blank sheet held at a corner and at an edge up to 30° of slope, the coin on the wing, and the dart under the air's load at release. And a flight that costs at most 0.25 s per second natively.

**The two candidates**, in the order they are tried:

1. The coupled modes with two more shapes in their set: the exact balanced shapes at release and in the glide. The idea is that most of the stiffness error comes from shapes the linear modes cannot combine into; it has not been run.
2. The mesh stepped in time for planes without folds, natively only. It needs an air load per triangle and a faster assembly: an estimated two to three rounds, and a second code path, which the owner would decide on.

## D107: The air still does not see bending inside a chord

**Decision.** As on `main` ([flexible-plane.md](flexible-plane.md), D60 and D69): the air's load follows how a strip as a whole moves and turns, not how the paper curves between its leading and trailing edge.

**Why.** The review proposed a lattice with 8 to 12 panels along the chord and panel edges on the creases, so that a mode of the dart would no longer grow. The run: the hinge moment of a small rear tab gets the right sign, but its size falls with every refinement (30 to 74 % of thin-aerofoil theory), and the speed from which a mode grows falls too: 14.5, 7, 4 and 2 m/s with 4, 8, 12 and 16 panels. A real flutter speed stays put when the lattice is refined. This one is an artefact.

**What would reopen it.** A case with a measured threshold through the same code: the held plate of Eloy and others (2008). That needs an air model with the wake's lag, which the lattice lacks.

**Consequence.** No model here lets a bent sheet change the moment the air puts on it. See the first open question.

## Targets

A target comes from a measurement or a source. "Tuned on" means a constant was chosen with the case in view; with D103 to D105 nothing is tuned, so every target below is met without tuning or is still open.

| Target | Source | State with D103 to D105 |
|---|---|---|
| A dropped blank A4 sheet swings and does not turn over | the owner ([request 74](../REQUESTS.md)); counts will come from [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet) | met in the runs (0 of 120) |
| A thrown blank A4 sheet does not turn over | the same | **not met**: one turn-over, 6.3 m |
| Li's plates: tumble, unsteady, glide, dive by the place of the centre of mass | Li and others 2022 | met, as on `main`; the second plate turns over without net progress |
| Plates without ends flutter below and tumble above an inertia of about 0.2 to 0.27 | Li; Andersen and others 2005 | met |
| A tumbling plate descends at about 36° | Andersen and others 2005 | **not met** (13° for the paper plate of D103's test; 26.7° for the plate as measured, [E4](#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm)); see D103 |
| The presets keep their class, and their distance within 15 % | the program on `main` | met for seven; `front_four` gets a new test |
| The hanging sheet at 74 mm drops about 15 mm | the owner, 2026-12-11 | met by the reference (14.3 mm) |
| The coin at the wing's corner: 22 to 27 mm | the owner, 2026-12-11 | 26 to 30 mm by the reference |
| The coin at place B | the owner, not yet measured | held back: 8.2 to 8.5 mm predicted |
| A hard throw gives one result | convergence | independent of the step up to 27 m/s (within 2 %); the 12 mm mesh's offset remains, 10 % at 27 m/s |

## Open questions and the experiments that answer them

1. **Does bending keep a thrown sheet from turning over?** A small real sheet that stays flat does tumble (Li's 5 cm sheet), and the stiff A4 lies near the border between fluttering and tumbling, so the likely reason a real A4 sheet stays upright is that it bends. No model here can show it (D107).
   - The measurement: the owner's [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet), the sheet beside a stiff board of the same size, dropped and thrown, filmed from the side. If the board turns over and the sheet does not, bending is what is missing.
   - The computation: a section of the sheet in the vertical plane. The chord as about 12 segments with exact angles, the air on the bent chord from thin-aerofoil theory below the stall and the plate law with the force of D103 above it. It needs one assumption with a source: where the load sits on a stalled bent chord.
2. **Does a tumbling plate descend as measured?** A filmed drop of a small stiff card (D103). [Experiment E4](#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm) of 2026-12-12 tried the moment of the paper that measured the plates in place of the model's. It fails: no plate tumbles, and five presets of eight change. The question stays open. The plate as measured descends at 26.7° in the program; the 13° belong to another plate.
3. **Can the coupled modes pass with exact shapes in their set?** Candidate 1 of D106, against its test.
4. **How does the dart bend at release?** The dart under the release air load on the exact mesh: it says whether the 20° to 33° of `main` or the 15° to 25° of the coupled modes is nearer.

### E4: the moment of Andersen and others in place of the lift's arm

Run 2026-12-12 on the branch `e4-lift-arm`. It is an experiment: the probes in `crates/paper-flight/src/sim/probe.rs` print and assert nothing, the switch in `crates/paper-flight/src/aero/probe.rs` exists only in builds for tests, and nothing in the program changed. **Outcome: the test fails. With the paper's moment no plate tumbles.**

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

**Result.** The mean over the four start angles; a range in brackets where the starts differ; the error against the measurement behind it. "Program" is the fast model as it is.

| Plate | Number | Measured | Program | The paper's moment |
|---|---|---|---|---|
| 1/14 | kind | flutters | flutters, 4 of 4 | flutters from 45° and 60°; from 10° and 30° it falls face down (flat, its face to the flow) without a swing |
| | sideways | 19.8 | 31.6, +60 % | 6.3 (0.5 to 12.2), −68 % |
| | descent | 9.0 | 12.8, +43 % | 9.1 (4.4 to 13.7), +1 % |
| | turning rate | 6.8 | 5.5, −19 % | 7.3 (1.8 to 12.8), +7 % |
| | frequency | 9.8 | 7.4, −25 % | 20.8 in the two falls that swing, +113 % |
| 1/5 | kind | tumbles | other, 4 of 4: turns over both ways, 1 to 4 net turns in 25 s | falls face down, 4 of 4, and trembles (0.7 cm/s at 93 rad/s) |
| | sideways | 14.2 | 0.9 (0.5 to 1.2), −94 % | 0.0, −100 % |
| | descent | 8.1 | 11.8 (11.3 to 12.3), +46 % | 18.5, +128 % |
| | turning rate | 25.5 | 0.7 (0.3 to 1.0), −97 % | 0.0, −100 % |
| | descent angle | 29.7° | 85.7° | 90.0° |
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

- The 1/6 plate, which the paper calls apparently chaotic (sizes 15.2 and 16.1, descent 16.2): the program turns it over both ways without a pattern (18.6, 17.3, descent 12.8); with the paper's moment it falls face down.
- Every plate with a span of 50 chords, which the model takes as a plate without ends: the same kinds with both moments. The program's 1/8 plate then descends at 29.5°.
- The 13° that [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and the [targets](#targets) hold against the measured 35.8° are not the aluminium plate's. They belong to the plate of D103's own test, a sheet of paper 50 mm by 1 m in air with `I*` 0.30, which this harness puts at 14.0°. A sheet of paper with the 1/8 plate's own proportions (span 29.3 chords, `I*` 0.286) descends at 22.9°, the aluminium plate in water at 26.7°. So the program misses the measured plate by 26 %, not by 64 %, and its descent angle grows with the span of the plate.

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
| The tumbling plate of D103 (`a_tumbling_plate_descends_at_the_measured_angle`, `a_tumbling_plate_is_carried_by_the_lift_from_turning`) | falls face down, 90° |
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
- It does not test the second paper's equations as a whole. Only the moment was exchanged; the forces stayed the model's (the lattice, the plate law, a rotational lift of 1.1 where the paper's equations use π, the force of D103). Whether the paper's own equations give the three plates within 15 % was not run.
- The model's plates have ends. The 19 cm span gives a plate coefficient of 1.45 to 1.70 where the paper works with 2.0. The run with 50 chords of span gives the same kinds.
- Buoyancy is a scaled gravity. That is exact for the weight of a body of one material.
- The run of the existing tests cannot be repeated from the committed code without removing the four marks again.

**To repeat.** From the repository's root:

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
| N1 | D103: the force, the 120 drops as a test, the presets' new values, the new test of `front_four` | the stiff model in `crates/paper-flight` (`aero/`, `sim/`, its tests) | the held-back cases of D103, as tests |
| N2 | D104 in part: renewal every step; the 8 mm mesh withdrawn (D70); the cost measured on a quiet machine before the merge | `crates/paper-flight/src/flex/` | the largest turn at a quarter step within 2 % at 25 and 27 m/s |
| N3 | D105: the exact solver as test code, the targets of the hanging sheet and the coin, the predictions on the measurements page computed anew | `crates/paper-flight/src/flex/energy/`, the probes | the elastica within 4 % at 6 mm |
| 4a | The paper's values as optional fields of `paper` in the fold program file; the default derived from the thickness, so that today's presets (0.1, 0.11 and 0.125 mm) keep their values | `paper-fold`'s file format, `StiffnessParams` | every preset flies as before |
| E1 to E3 | The experiments of open questions 1 (the section), 3 and 4; each ends with a report, not with a merge | a branch each | |
| E4 | The experiment of open question 2 with the moment of Andersen and others; run, the test failed | the branch `e4-lift-arm` | its own, fixed before the runs |

What a larger native budget buys was ranked by the review before any run. After the runs: a renewal every step is taken and a finer mesh (8 mm) is withdrawn (D104); a stiffness that couples the modes is the first candidate of D106; a finer lattice for bending air is rejected (D107); air with memory is the likely answer to open question 2 and has not been costed.
