# Flight: the next model

**This page is a design. Nothing on it is built.** The program on `main` flies as [model.md](model.md) and [flexible-plane.md](flexible-plane.md) say. As a slice of this page is built, its text moves to those pages, and when all of it is built or dropped this page goes to the [archive](../archive/README.md).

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
| A sheet that falls as a real one | One force of the air that the model leaves out today, taken from a measured law without a new constant, stops a dropped stiff A4 sheet from turning over ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | decided, slice N1 |
| The thrown sheet | Still turns over once with every air law that keeps the measured plates. Whether bending prevents that in a real sheet is not known ([open questions](#open-questions-and-the-experiments-that-answer-them)) | open |
| Hard throws that give different results at different step sizes | Two numeric causes, both cheap to remove ([D104](#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)) | decided, slice N2 |
| The owner's coin and hanging sheet | Solved on the mesh with exact angles, the coin gives 26 to 30 mm where he read 22 to 27 mm. That solver becomes the reference of the tests ([D105](#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)) | decided, slice N3 |
| Paper that bends inside a part | No method tried is both accurate for large bends and fast enough. The program keeps its bending shapes with the fixes of D104; the choice of a better method waits for two experiments ([D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)) | not chosen |
| Air that sees bending inside a wing | Not built. The finer lattice that was to make it stable does not ([D107](#d107-the-air-still-does-not-see-bending-inside-a-chord)) | rejected for now |
| The paper's values in the file | As the plan says (request 116), with the default derived from the thickness | slice 4a, unchanged |

## D103: The air pushes a turning plate sideways: the added-mass force of Li and others

**Decision.** The stiff flight model gets one more force: $-\boldsymbol{\omega} \times \mathbf{p}$, where $\mathbf{p} = \rho\,\mathbf{M}_a\,\mathbf{v}$ is the momentum of the air that moves with the plane ([model.md, section 8](model.md) builds $\mathbf{M}_a$). It is the force of Li and others (2022, equations 4.7 and 4.8; [research 16](../research/16-flight-modes.md)) at factor 1. The matching moment of ideal theory (Munk's moment, $-\mathbf{v} \times \mathbf{p}$) is **not** added: the lattice already carries it in attached flow, so adding it would count it twice, and measurements on tumbling plates find the ideal moment far too large (Andersen and others 2005).

**What it rests on.** No new constant. The added masses are the model's own. The factor 1 is Li's.

**Cases.** Chosen on: the A4 sheet released at 2 m/s from 14 m in both directions, six single drops, the owner's first logged throw, Li's six plates, plates without ends at two values of the inertia, the presets at 6 and 10 m/s. Held back and opened only after the choice: 120 drops of the A4 sheet from 2 m with drawn release errors, the owner's second throw, plates without ends at five more values, the presets at 8 m/s.

| Held-back case | Model on `main` | With the force |
|---|---|---|
| 120 drops of a stiff A4 sheet from 2 m: drops with a turn-over | 24 | 0 |
| The same: landings beyond 1 m | 29 | 0 |
| Plates without ends at inertia 0.19 / 0.27 / 1.0 / 2.2: flutter, tumble, tumble, tumble | met | met |
| Presets at 8 m/s, largest change of the distance | | +8.8 % (The Basic) |

Li's four modes of a plate with a shifted centre of mass (tumble, unsteady, glide, dive) stay as on `main`. One case is met neither on `main` nor with the force: at inertia 0.48 the model's plate flutters over the top without net turning, where the measured plate of Andersen and others tumbles.

**The test that would break it.** A tumbling plate must also descend as measured. The model's plate at inertia 0.3 descends at about 13° below the horizon with the force (9° on `main`), where Andersen and others measured 35.8° on plates one eighth of their chord thick, in water. That is a warning and not yet a verdict, because their plate is thick and ours thin. A filmed drop of a small stiff card in air (turning rate and descent angle) is the clean test; if the model fails it, the missing part is most likely the wake's memory, and the approach of strips without memory is at its limit for tumbling.

**What changes for a player.** A blank sheet that is dropped swings two to five times and lands within a metre. The presets keep their class; seven of eight change their distance by less than 9 %.

**The guard that goes.** The preset `front_four` at 6 m/s lands at +2.4 m, +1.3 m or behind the thrower for throws of 5.7, 6.0 and 6.2 m/s on `main`. A test that pins its distance within 15 % guards nothing. Slice N1 replaces it by a test of its class over a band of speeds.

**Rejected, each by a run in the real model.**

- The first design's sum of the drag along the chord (D95): it turns Li's tumbling plate and the long plate at inertia 0.30 into fluttering ones.
- A lift that follows the angle with a delay of 1 to 2 chords: no source in the library; 14 to 17 turn-overs in 120 drops remain; it breaks the border between fluttering and tumbling at two points.
- The force together with Munk's moment at a fitted fraction: any fraction below 1 is a fit, and already 0.05 moves two presets by 15 to 20 %.
- The vortex lift moved to 43 % of the chord: it raises the balance angle of The Basic by 8° and of `front_four` by 3.5°, and both then fail.
- A stall angle that follows the sweep of the leading edge: changes nothing in a throw (the presets fly below it). It stays a candidate for the dart's greatest lift, which needs a test of a held wing first.

## D104: The air's loads on the bending shapes are renewed every step, and the mesh is 8 mm

**Decision.** `FLEX_AIR_EVERY` becomes 1: the lattice's loads on the bending shapes are renewed at every step of the flight, not every fourth. The mesh the bending shapes are computed on gets a spacing of 8 mm instead of 12 mm. Both hold natively and in the browser: one throw must not have two results.

**Why.** The owner's hard throw of 30.5 m/s bent a part by 85°, 75° and 71° at the full, half and quarter step. The step is not the cause. A quarter step with the loads still renewed every 2 ms gives the full step's result to every digit, and the full step with a renewal every step gives the quarter step's. The second cause is the 12 mm mesh: its first bending shape is 5 % softer than on 8 and 6 mm, which agree within 4 %.

| Throw, largest turn of a part | 12 mm, every 4 steps (`main`) | 12 mm, every step | 8 mm, every step | 6 mm, every step |
|---|---|---|---|---|
| 25 m/s | 47.7° | 46.0° | | 42.7° |
| 27 m/s | 52.6° | 50.3° | 45.7° | 46.4° |
| 30.5 m/s | 84.9° | 71.2° | 50.4° | 52.5° |

**Cost.** 0.089 s per second of flight natively against 0.060 on `main` (one thread), inside the native budget of 0.15 to 0.25 s. The browser's cost rises in the same ratio; slice N2 measures it, and the switch "Paper bends" stays off at the start there.

**What it rests on.** No constant of the physics changes. Both are choices of resolution, and the table is their convergence test.

**The test that would break it.** At 27 m/s the largest turn must agree within 5 % between 8 and 6 mm and between a renewal every step and a quarter step. If a plane is found where it does not, the interval and the mesh are not the whole cause.

**What it does not fix.** Past about 45° the linear bending shapes are shapes paper cannot take (they would need 5 to 21 times more stretching than bending energy). The fold-up rule ends such flights. The limit of 25 m/s on the throw screen can rise to 27 m/s when this slice is on `main` and its test holds.

## D105: The mesh solved with exact angles is the reference for bending

**Decision.** A solver for the mesh's balance with exact angles and lengths (Newton's method with a new tangent stiffness at every step, the load halved where a step fails) becomes part of `paper-flight` as code for tests and probes. It does not run in a flight. The targets of bending (the hanging sheet, the coin on the wing, a held sheet) are checked against it, and the predictions for the owner's measurements come from it.

**Why.** The mesh with small angles, which the program uses for its bending shapes, is 10 % off at 0.6° of slope and 28 to 130 % too soft beyond. The exact solver agrees with the elastica within 2 to 4 % on a 6 mm mesh, and it moves the coin at the wing's corner from 31 to 34 mm to 26 to 30 mm (the owner read 22 to 27 mm), without building a curve into the wing. The first design's cheaper iteration (one kept factor) fails in every row.

**What it rests on.** The mesh's own stiffnesses. One of them is not measured for the owner's sheet: how easily the paper stretches in its plane (`STRETCH_MODULUS`, derived from the bending stiffness by plate theory). With the firmest hold, four times that value halves the coin's drop. So the coin test is a check of the solver, not a fit of it.

**Cost.** 30 ms per Newton step at 12 mm, 95 to 170 ms at 8 mm; a plane's own weight takes 8 to 12 steps. That is too slow for a flight and fine for a test.

**The test that would break it.** The hanging sheet must converge to the elastica as the mesh gets finer (it does: 6 mm is within 4 %). The owner's coin at place B ([measurements, experiment 2](measurements.md#experiment-2-the-coin-on-the-wing)) is held back: the solver predicts 8.2 to 8.5 mm with the program's paper.

## D106: How paper bends inside a part is not chosen yet

**Decision.** The program keeps its bending shapes (linear modes about the stiff shape) with the fixes of D104. No better method is built until one passes the test below. The plan's slice 4c waits for that.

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
| A tumbling plate descends at about 36° | Andersen and others 2005 | **not met** (13°); see D103 |
| The presets keep their class, and their distance within 15 % | the program on `main` | met for seven; `front_four` gets a new test |
| The hanging sheet at 74 mm drops about 15 mm | the owner, 2026-12-11 | met by the reference (14.3 mm) |
| The coin at the wing's corner: 22 to 27 mm | the owner, 2026-12-11 | 26 to 30 mm by the reference |
| The coin at place B | the owner, not yet measured | held back: 8.2 to 8.5 mm predicted |
| A hard throw gives one result | convergence | met at 27 m/s with D104 |

## Open questions and the experiments that answer them

1. **Does bending keep a thrown sheet from turning over?** A small real sheet that stays flat does tumble (Li's 5 cm sheet), and the stiff A4 lies near the border between fluttering and tumbling, so the likely reason a real A4 sheet stays upright is that it bends. No model here can show it (D107).
   - The measurement: the owner's [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet), the sheet beside a stiff board of the same size, dropped and thrown, filmed from the side. If the board turns over and the sheet does not, bending is what is missing.
   - The computation: a section of the sheet in the vertical plane. The chord as about 12 segments with exact angles, the air on the bent chord from thin-aerofoil theory below the stall and the plate law with the force of D103 above it. It needs one assumption with a source: where the load sits on a stalled bent chord.
2. **Does a tumbling plate descend as measured?** A filmed drop of a small stiff card (D103).
3. **Can the coupled modes pass with exact shapes in their set?** Candidate 1 of D106, against its test.
4. **How does the dart bend at release?** The dart under the release air load on the exact mesh: it says whether the 20° to 33° of `main` or the 15° to 25° of the coupled modes is nearer.

## Slices

Each slice is one round, merges alone and brings its tests. They replace slices 4b and 4c of [the plan's step 4](../ROADMAP.md#step-4-the-flight-model-built-in-slices); 4a, 4d, 4e and 4f stand.

| Slice | Builds | Owns | Its test |
|---|---|---|---|
| N1 | D103: the force, the 120 drops as a test, the presets' new values, the new test of `front_four` | the stiff model in `crates/paper-flight` (`aero/`, `sim/`, its tests) | the held-back cases of D103, as tests |
| N2 | D104: renewal every step, the 8 mm mesh, the cost measured natively and in WebAssembly | `crates/paper-flight/src/flex/` | the convergence test of D104 |
| N3 | D105: the exact solver as test code, the targets of the hanging sheet and the coin, the predictions on the measurements page computed anew | `crates/paper-flight/src/flex/energy/`, the probes | the elastica within 4 % at 6 mm |
| 4a | The paper's values as optional fields of `paper` in the fold program file; the default derived from the thickness, so that today's presets (0.1, 0.11 and 0.125 mm) keep their values | `paper-fold`'s file format, `StiffnessParams` | every preset flies as before |
| E1 to E3 | The experiments of open questions 1 (the section), 3 and 4; each ends with a report, not with a merge | a branch each | |

What a larger native budget buys was ranked by the review before any run. After the runs: a finer mesh (8 mm) and a renewal every step are taken (D104); a stiffness that couples the modes is the first candidate of D106; a finer lattice for bending air is rejected (D107); air with memory is the likely answer to open question 2 and has not been costed.
