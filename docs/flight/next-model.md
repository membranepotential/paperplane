# Flight: the next model

**This page is a design, not built.** Written on 2026-12-11 for step 3 of [the plan](../ROADMAP.md#step-3-the-flight-model-designed-before-it-is-built), cut down on 2026-12-13 to what is open. Step [C5](../ROADMAP.md#step-c5) of [the order](../ROADMAP.md#the-order-from-here) builds it, as slice 4c, once a method passes the test of [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet). The program on `main` flies as [model.md](model.md) says. The parts of this design that are built moved there: [D104](model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) (in part), [D105](model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) (as code for tests) and [D107](model.md#d107-the-air-still-does-not-see-bending-inside-a-chord); [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) is on [the flight page](README.md). The runs behind this page, its first outcome table and its slices are in the [archive](../archive/next-model-experiments-2026-12-12.md).

Back to the [flight page](README.md) or the [documentation hub](../README.md).

The page follows the plan's rule for choosing a model ([How the plan chooses its work](../ROADMAP.md#how-the-plan-chooses-its-work)): each decision names what its constants rest on, which cases it was chosen on and which it then met without tuning, and the test that would break it.

Decisions on this page:

- [D106: How paper bends inside a part is not chosen yet](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)

## D106: How paper bends inside a part is not chosen yet

**Decision.** The program keeps its bending shapes (linear modes about the stiff shape) with the renewal every step of [D104](model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) and the 12 mm mesh. The mesh is chosen again with the method. No better method is built until one passes the test below. The plan's slice 4c waits for that.

**What was tried**, each against the reference of [D105](model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending):

| Method | Error against the reference | Cost per second of flight, native | Shape of a bent sheet |
|---|---|---|---|
| Linear modes (`main`) | within 10 % only up to 0.6° of slope; 28 to 130 % too soft beyond; coin 45 to 56 mm | 0.060 s | a dome, which paper cannot take |
| Modes with a fourth-order coupling for the stretching (8, 16, 24 modes) | within 10 % up to 2.5° (8 modes) or 5° (24); 20 to 47 % too stiff from 10° to 57°; coin 14 to 21 mm | 0.082 s with 8 modes; 16 fit the budget, 24 do not | one curl, roughly right |
| The mesh itself, stepped in time with implicit steps | the reference in shape | 0.7 to 2 s at 30 mm, 33 to 113 s at 12 mm | one curl |

The coupled modes add no constant and are nearer than the linear ones everywhere, but they failed the test that was set for them before the runs (within 15 % of the reference on a held sheet and on the coin). The stepped mesh is right and 3 to 500 times over the budget, and the air has no load for it.

**The test a method must pass.** Within 15 % of the reference of [D105](model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) on: a blank sheet held at a corner and at an edge up to 30° of slope, the coin on the wing, and the dart under the air's load at release. And a flight that costs at most 0.25 s per second natively.

**The two candidates**, in the order they are tried:

1. The coupled modes with two more shapes in their set: the exact balanced shapes at release and in the glide. The idea was that most of the stiffness error comes from shapes the linear modes cannot combine into. **Run on 2026-12-11, and again after review R23** ([experiment E2](../archive/next-model-experiments-2026-12-12.md#e2-the-coupled-modes-with-two-exact-shapes)): 16 of 17 rows of the test lie within 15 %. The one that does not is the sheet held at a corner at 30° of slope, the end of the tested range: 16 % too soft. Beyond the range the error grows (21 % and 32 % at 37° and 42°). The idea is confirmed up to about 20° of slope, where every row is within 7 %. It is not built, and it gets no further shapes or factors to pass the last row.
2. The mesh stepped in time for planes without folds, natively only. It needs an air load per triangle and a faster assembly: an estimated two to three rounds, and a second code path, which the owner would decide on.

## Targets

A target comes from a measurement or a source. "Tuned on" means a constant was chosen with the case in view; with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) to [D105](model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) nothing is tuned, so every target below is met without tuning or is still open.

| Target | Source | State with [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) to [D105](model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) |
|---|---|---|
| A dropped blank A4 sheet swings and does not turn over | the owner ([request 74](../REQUESTS.md#r74)); counts will come from [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet) | met in the runs (0 of 120) |
| A thrown blank A4 sheet does not turn over | the same | **not met**: one turn-over, 6.3 m |
| Li's plates: tumble, unsteady, glide, dive by the place of the centre of mass | Li and others 2022 | met, as on `main`; the second plate turns over without net progress |
| Plates without ends flutter below and tumble above an inertia of about 0.2 to 0.27 | Li; Andersen and others 2005 | met |
| A tumbling plate descends at about 36° | Andersen and others 2005 | **not met** (13° for the paper plate of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)'s test; 26.7° for the plate as measured, [E4](../archive/next-model-experiments-2026-12-12.md#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm)); see [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) |
| The presets keep their class, and their distance within 15 % | the program on `main` | met for seven; `front_four` gets a new test |
| The hanging sheet at 74 mm drops about 15 mm (13 to 17 mm) | the owner, 2026-12-11 | a check of consistency, not a target: the `D` of the reference comes from this reading. The reference drops 13.7 to 13.9 mm on meshes of 2 and 3 mm (the 14.3 mm of the design was a 6 mm mesh) |
| The coin at the wing's corner: he read 22 to 27 mm | the owner, 2026-12-11 | not decided: the reference gives 24 to 30 mm over the holds, `D` and the stretch stiffness. With the firmest hold it overlaps his reading; with the pinch of his photo it gives 28.0 and 26.6 mm at 8 mm, one of two inside |
| The coin at place B | the owner, not yet measured | held back: 8.4 to 10.8 mm predicted for his sheet |
| A hard throw gives one result | convergence | independent of the step up to 27 m/s (within 2 %); the 12 mm mesh's offset remains, 10 % at 27 m/s |

## Open questions and the experiments that answer them

1. **Does bending keep a thrown sheet from turning over?** A small real sheet that stays flat does tumble (Li's 5 cm sheet), and the stiff A4 lies near the border between fluttering and tumbling, so the likely reason a real A4 sheet stays upright is that it bends. No model here can show it ([D107](model.md#d107-the-air-still-does-not-see-bending-inside-a-chord)).
   - The measurement: the owner's [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet), the sheet beside a stiff board of the same size, dropped and thrown, filmed from the side. If the board turns over and the sheet does not, bending is what is missing.
   - The computation: a section of the sheet in the vertical plane. The chord as about 12 segments with exact angles, the air on the bent chord from thin-aerofoil theory below the stall and the plate law with the force of [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) above it. It needs one assumption with a source: where the load sits on a stalled bent chord.
   - The flow simulation, [experiment E1](../research/18-flow-simulation.md) (2026-12-11), took the place of that computation ([request 126](../REQUESTS.md#r126)). It does not answer the question. Its bending section turns over in 4 of 5 runs where the owner remembers that a real sheet does not, its trust is low (review R27), and it shows that a flat sheet thrown at 10 m/s folds within tens of milliseconds. Its gap in the moment against the fast model is real; its cause is not known. No number of it is used in the flight model.
2. **Does a tumbling plate descend as measured?** A filmed drop of a small stiff card ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)). [Experiment E4](../archive/next-model-experiments-2026-12-12.md#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm) of 2026-12-12 tried the moment of the paper that measured the plates in place of the model's. It fails: no plate tumbles, and five presets of eight change. The question stays open. The plate as measured descends at 26.7° in the program; the 13° belong to another plate.
3. **Can the coupled modes pass with exact shapes in their set?** Nearly. Answered by [experiment E2](../archive/next-model-experiments-2026-12-12.md#e2-the-coupled-modes-with-two-exact-shapes) on 2026-12-11: candidate 1 of [D106](#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) is within 15 % on the coin, on the dart at release, in cost, and on the held sheet up to 21° of slope. At 30° it is 13 % (edge) and 16 % (corner) too soft, so one row fails.
4. **How does the dart bend at release?** Answered for the method by [experiment E3](../archive/next-model-experiments-2026-12-12.md#e3-the-dart-under-the-airs-load-at-release) on 2026-12-11: under the same load the coupled modes are within 7 % of the exact mesh on the owner's dart, and the program's linear shapes are 5 % to 67 % too soft. On the presets (2026-12-12) the coupled shapes are within 15 % in 83 of 107 rows and in 14 of the 25 rows beyond 25° of turn; they miss on `front_four` and `the_basic`. How far the dart really turns stays open: the two loads differ by 1.5 to 1.7 times, so its turn at 25 m/s is 14.8° or 22.5°, and nothing here says which load is nearer to the air.
5. **Which bending stiffness does `PaperStiffness` mean, the strip's or the plate's?** For the owner to decide.
   - A whole sheet over a table's edge bends as a plate, which is stiffer than a narrow strip of the same paper: by about 5 % for paper ([research 13](../research/13-paper-stiffness.md)) and by 12.5 % for the program's mesh, whose hinges have a Poisson's ratio of 1/3.
   - His hanging sheet gives 1.9·10⁻⁴ N·m when it is read through the elastica of a strip, which is how the measurements page reads it, and about 1.7·10⁻⁴ N·m when it is read through the program's mesh. The mesh given 1.9·10⁻⁴ N·m is therefore 12.5 % stiffer than the sheet he measured.
   - Today `PaperStiffness` is the strip's value: the hinges get `D / (1 − 1/9)` so that a narrow strip of the mesh matches the beam formula.
   - If it should mean what a whole hanging sheet reads, the measurements page must turn a drop into `D` through the mesh or through a plate's elastica, and the program's own 3.7 and 1.8·10⁻⁴ N·m must be checked against how their sources measured them. The size of the effect: the coin between two books drops the corner 0.3 to 0.4 mm further and place B 0.1 mm further with 1.69 instead of 1.9·10⁻⁴ N·m.
