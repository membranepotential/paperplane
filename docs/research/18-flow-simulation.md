# Research: a flow simulation of a falling sheet (experiment E1)

*Written on 2026-12-12 from four sources: the experiment's report (`.claude/reports/e1-flow-simulation.md`, runs of 2026-12-11), its review R27 (`.claude/reports/r27-flow-simulation-review.md`), the section "State" of the tool's [README](../../tools/flow-sim/README.md#state) and the key tables in [`tools/flow-sim/results/tables.txt`](../../tools/flow-sim/results/tables.txt). The two reports are not in git. Where the report and the review disagree, this page gives the review's finding and says what the report claimed. Every run is in `tools/flow-sim/out/` (1,636 files, 3.2 GB, by the README), which git ignores and which exists only on the owner's laptop; the two reports name older folders for the same runs (`library/scripts/next-model/flow-simulation/` and `target/flow-simulation/`).*

Back to the [docs index](../README.md).

Used by: [the next flight model, open question 1](../flight/next-model.md#open-questions-and-the-experiments-that-answer-them), [the tool's README](../../tools/flow-sim/README.md).

## Outcome

Experiment E1 asked whether a flow simulation of a sheet's cross-section can serve as a reference for the fast flight model ([requests 126 and 127](../REQUESTS.md)). Does it reproduce plates whose fall was measured? Where does the fast model differ from it? What does a stiff or a bending A4 sheet do when it is dropped or thrown?

The answer, after review R27:

- The simulation reproduces two of the three measured plates of Andersen, Pesavento and Wang (2005) within 1 to 12 % at 128 cells per chord. The third plate, and a case the paper computed itself, come out irregular.
- Beyond those two plates the tool is weaker than its report says, and it fails three checks ([below](#three-checks-the-tool-fails)).
- A reader may rely on two results. The fast model's moment on a falling plate is far larger than the simulated one, about ten times in a glide. A flat A4 sheet thrown at 10 m/s cannot keep its shape.
- A reader may not rely on these: the cause of the moment gap; which edge of an A4 sheet, taken as the chord, makes it tumble or flutter; any distance or height of a thrown section; that a bending sheet sinks almost straight down; anything in three dimensions.

**No number of the tool is used in the flight model.** The tool is on `main` as it was run, not repaired.

## Terms

- **Section:** the sheet's cross-section in a flow in two dimensions, a plate without ends.
- **Cells:** grid cells per chord. "128 cells" is a grid with 128 cells along the chord.
- **`ut`:** the speed at which a drag coefficient of 1 on the chord carries the weight. For 80 g/m² paper it is 1.1318 m/s. **Time unit:** the chord over `ut`, 0.1855 s for a chord of 210 mm (`tables.txt`).
- **Weights:** a load divided by the section's weight. A moment is in weight × chord.
- **`I*`:** the plate's moment of inertia over that of the fluid it moves (as on [page 16](16-flight-modes.md#terms)). Heavy plates (large `I*`) tumble, light ones flutter.
- **Fast model:** the flight model of the program. The experiment used its copy in one vertical plane, `tools/flow-sim/analysis/planar_r15.py`, and for some rows `paper-cli`.
- **Border band** (a term of the review): `I*` from about 0.2 to 0.4, where the literature the review read places the border between fluttering and tumbling.

## The method

The tool's [README](../../tools/flow-sim/README.md#what-it-computes) has the rest: how to run, stop, continue and analyse a case, and the checks.

| Part | What the tool does |
|---|---|
| Solver | WaterLily.jl 1.12.0: an immersed boundary on a fixed grid of square cells. BiotSavartBCs.jl 1.2 gives still fluid at infinity, computed from the vorticity inside the grid, so a box of 5 to 6 chords is enough (report). Julia 1.13.4 |
| Grid | Moves with the body's centre of mass and does not turn. The body turns in place inside it |
| Bodies | A stiff section with three freedoms. A bending section: a chain of 24 stiff links with a bending spring at every joint; the chain has no contact with itself, so a run ends when the chord has folded to half its length. A stiff sheet with ends in three dimensions, which moves only in its plane of symmetry |
| Coupling | The added mass of the air is larger than the sheet's own mass, so a plain explicit step diverges. An estimate of the added mass stands on both sides of the body's equation. The chain adds a damping that grows with its stiffness and the time step |
| Bending stiffness | 0.017 (chord 210 mm) and 0.006 (chord 297 mm) in the solver's units, from the paper's 1.9 to 3.0·10⁻⁴ N·m. The review checked the conversion: correct |
| The A4 section | 1/32 of the chord thick (4 cells at 128), Reynolds number 4000 on `ut`. The real sheet has 16,000 to 23,000 on `ut` (report); a throw has about 36,000 on its speed in the tool and about 141,000 in reality (review) |
| Machines | Almost every run on the laptop's graphics card (GTX 1650, 4 GB), in single precision. The rented machine was lost three times and finished four small cases (report) |
| Precision | Card against processor and single against double precision: forces differ by 0.002 to 0.003 weights in the median, the place after 8 time units by 0.004 to 0.012 chord (`tables.txt`, section 6). The review calls this check sound |

## Validation against the measured plates

Andersen, Pesavento and Wang filmed aluminium plates falling in water. The review recomputed the tool's means from its series files, over whole swings or turns from 20 time units on. Speeds in cm/s, turning rates in rad/s; the per cent is the error against the measurement.

| Plate, grid | Sideways speed | Descent | Turning rate | Other |
|---|---|---|---|---|
| 1/14 thick, `I*` 0.16, flutters: measured | 19.8 ± 0.3 | −9.0 ± 0.2 | 6.8 ± 0.1 | frequency 9.8 |
| 1/14, 128 cells (4 swings) | 19.30 (−2.5 %) | −7.88 (−12.4 %) | 6.88 (+1 %) | frequency 10.79 (+10 %) |
| 1/14, 64 cells (13 to 16 swings) | 19.0 to 19.2 | −7.98 to −8.13 | 7.11 to 7.15 | frequency 11.4 (+16 %) |
| 1/5 thick, `I*` 0.48, tumbles: measured | 14.2 ± 0.1 | −8.1 ± 0.3 | 25.5 ± 0.3 | descent angle 29.7° |
| 1/5, 128 cells (7 turns) | 14.69 (+3.5 %) | −8.37 (+3.3 %) | 24.17 (−5.2 %) | descent angle 29.7° |
| 1/5, 64 cells | 15.04 to 15.10 | −7.46 to −7.57 | 23.6 to 23.8 | descent angle 26.3 to 26.7° |
| 1/8 thick, `I*` 0.29, tumbles at 35.8°: measured | 15.9 | −11.5 ± 0.5 | 14.5 | steady tumble |
| 1/8, 128 cells | 14.7 | −17.4 | 12.0 | irregular, with reversals |
| Fast model, 1/14 plate | 31.5 | −12.6 | 5.5 | flutters |
| Fast model, 1/5 plate | | | | does not tumble |

What the review found beside the table:

- **The setup is sound.** Density ratio, `I*`, `ut`, chords, viscosity and the shape match the paper.
- **The report said "3 to 12 %".** At 128 cells it is 1 to 12 %. The report's table left out the frequency row (+10 %), which `tables.txt` has. At 64 cells the worst error is 16 %.
- **The exact 29.7° is luck of the window.** Other start times give 29.9°, 30.6° and 32.1°; a fair value is 30 ± 1.5°.
- **Convergence with the grid is not shown.** From 64 to 128 cells the tumbling plate's descent moves by 12 % and passes through the measured value; there is no third grid. The fluttering plate descends 11 to 12 % too slowly on both grids.
- **The report's 64-cell row (25.8°, −7.33) cannot be reproduced.** The review found no window that gives it, and the window is not recorded. `tables.txt` still has the report's row.
- **Both plates that pass lie outside the border band** (`I*` 0.16 and 0.48). They are the easy cases.
- **The 1/8 plate** (`I*` 0.29, inside the band): the report called it "at the border between flutter and tumble". The review calls that fair but not the whole reading. Single fast half turns of the simulated plate match the measurement; the simulation mixes them with slow half turns and reversals. The paper's own computed case also comes out irregular ([check 1](#three-checks-the-tool-fails)). Both A4 chords (`I*` 0.19 and 0.26) lie in the band where the tool gets the kind of motion wrong twice.
- **The fast model's numbers in the report are correct** (review).

Two checks of the report that `tables.txt` keeps: the added mass of an ellipse is 1.096 (32 cells) and 1.057 (64 cells) times ideal theory; a held thin section has a force slope of 8.12 per radian where theory gives 6.28.

## The five conclusions and the review's verdicts

| # | The report claimed | Verdict | Why |
|---|---|---|---|
| 1 | Two plates within 3 to 12 %; the 1/8 plate is not reproduced | **Confirmed** for the two plates at 128 cells | The range is 1 to 12 %, and convergence with the grid is not shown |
| 2 | The gap to the fast model is mostly the wake's memory, in the moment: the fast model's moment is about ten times the simulated one in a glide, and has the wrong sign in the pitch-up of a turn | **Weakened:** the gap is real, its cause is not identified | The numbers come from the 64-cell runs. The sign differs in 3 of 12 phases of a turn, not in all. The "73 % of the circulation" that the report fitted is a fit to one window. A real lag of the lift (the Wagner function) applied to the simulated motion leaves the moment 7 to 15 times too large. Other causes fit as well: the flow of the earlier wake, separation at the leading edge, thickness, Reynolds number |
| 3 | The stiff A4 section: chord 210 mm tumbles in swoops, chord 297 mm flutters with swings of 3 m; thrown at 10.1 m/s it climbs 2.1 to 2.8 m and tumbles on for 7.5 to 13 m. The kind of motion holds, single numbers do not | **Weakened:** the kind of motion is not robust either | Reynolds number 1000 gives mixed motion, 16,000 a dive. Thickness and grid change the turning rate from 0.23 to 0.58 (rate × chord / speed). The throw is under-resolved. Two equal throws are 1 chord apart at 2.8 s and 9 chords at 4.6 s |
| 4 | The bending section, dropped or thrown gently, sinks almost straight down at 0.5 to 0.75 m/s and turns both ways, which is the owner's feather; trust medium | **Weakened:** trust low | The fall speed (0.51 to 0.77 m/s) is confirmed. "Almost straight down" holds in 3 of 5 runs; the other two land 1.39 m and 1.59 m to the side after 2 m. The section turns over in 4 of 5 runs, both ways; the owner says a real sheet does not turn over. One stiffness, one grid, one run per case, no measurement |
| 5 | Thrown at 10.1 m/s the bending section folds to half its length within 31 ms under 13 to 33 weights; three dimensions on a coarse grid gave no usable answer | **Confirmed in substance** | The review confirms 12.8 weights at 3 ms and 33.3 at 15 ms. "31 ms" and "half its length" belong to the chain in two dimensions, which has no contact and cannot curl across the span. The report's control run with a chain 60 times stiffer is not in the results |

## Three checks the tool fails

The report contains none of these checks. The review ran or found them.

1. **A case the paper computed comes out irregular.** Andersen and others computed an ellipse with `I*` 0.17 and got a steady tumble (15.6 cm/s sideways, −7.4 descent, 18.0 rad/s, 25.3°). The tool, on 64 cells with the tip's radius at half a cell, gives 17 reversals and a net quarter turn in 110 time units. The run is in the results but not in the report. With the 1/8 plate, the measured case in the border band, that is two irregular results where the source has a steady tumble. The tool's README names the 1/8 plate for this check; the review names the ellipse.
2. **The loads on a held section change by a factor of 2.4 between two grids.** The review held a section at a fixed angle in a stream (Reynolds number 4000):

   | Thickness, cells, angle | Lift slope per rad (theory 6.28) | Centre of pressure, chord ahead of the middle (theory 0.25) |
   |---|---|---|
   | 1/8, 32 cells, 3° | 3.22 | 0.123 |
   | 1/8, 64 cells, 3° | 7.62 | 0.092 |
   | 1/16, 64 cells, 3° | 6.67 | 0.142 |
   | 1/16, 64 cells, 1.5° | 5.88 | 0.215 |
   | 1/32, 128 cells, 3° (the tool's own check) | 8.12 | 0.183 |

   The loads neither converge nor grow in proportion to the angle. The review puts the error of a load at about 30 % at 128 cells and about a factor of 2 at 32 cells, which covers every run in three dimensions and its twin in two. So only a gap of a factor of 2 or more means something.
3. **The loads on a fast-turning section break an energy bound.** Over many turns, the mean of moment × turning rate cannot exceed drag × stream speed, so the ratio of power out to power in must stay at or below 1. The review turned a section (1/8 thick, Reynolds number 1000) at a fixed rate of 4 (rate × chord / speed) in a stream:

   | Cells | Box | Moment coefficient | Drag coefficient | Power out / power in |
   |---|---|---|---|---|
   | 32 | 5 chords | 0.10 to 0.15 | 0.68 to 0.79 | 0.5 to 0.8 |
   | 64 | 5 chords | 0.24 to 0.29 | 0.76 to 0.81 | 1.2 to 1.5 |
   | 64, time step at most 0.1 | 5 chords | 0.37 to 0.40 | 0.80 to 0.85 | 1.7 to 1.9 |
   | 64 | 10 chords | 0.28 | 0.61 to 0.84 | 1.4 to 1.8 |
   | 128 | 5 chords | 0.43 to 0.47 | 0.74 to 0.78 | 2.3 to 2.4 |

   The moment roughly doubles with each finer grid while the drag stays, so the moment is the suspect. A free tumbling section reaches rates of 2.7 to 3.5 near its turning points, and the sheet in three dimensions spun up to 4 to 6 before it was stopped, which fits this defect. Against it: the validated 1/5 plate turns only 5 % too slowly. This is the review's own test, and nobody has reviewed it.

## What the experiment says about the flight model

What survives the review:

- **The gap in the moment exists.** In the 1/14 plate's glide the moment (rms) is 0.012 simulated and 0.117 in the fast model; in an A4 swoop 0.0095 and 0.067 (the review's recomputation). The simulated force acts 0.3 to 0.6 % of the chord from the centre; the fast model puts it 5 to 7 % ahead. Andersen measured about 1 %. The gap is larger than the factor of 2 that the loads carry. On a free body the moment is small on any path, so the gap is worth only 0.2 to 2° of angle of attack at the arm of a quarter chord; "ten times" does not mean the paths are ten times off. The gap in the normal force (28 %) is within the loads' error and means nothing.
- **A thrown flat sheet cannot keep its shape.** At a throw of 10.1 m/s the dynamic pressure × chord³ is about 2300 times the paper's bending stiffness (review), so the sheet bends far before it flies. The loads at the start (13 weights at 3 ms, 33 at 15 ms) are confirmed.
- **A stiff flat sheet does not glide.** It flutters or tumbles and can travel far to the side; thrown nose-up it pitches up, climbs and stalls (review, conclusion 3).
- **Bending removes the fast edge-on glide** of a stiff section, at low trust: peak speed 2.5 to 3.0 m/s bending against 3.6 to 5.5 m/s stiff in 4 of 4 pairs (review).

What it does not show:

- What causes the moment gap, and so no rule to change the fast model by.
- Which A4 chord tumbles and which flutters.
- Any distance, height or time of a thrown section. In two dimensions a light thin section flies edge-on stably, so the section's distances overstate a real sheet's (report).
- Whether a real bending sheet turns over. The simulated one does in 4 of 5 runs; the owner remembers that a real sheet does not. His [experiment 6](../flight/measurements.md#experiment-6-ten-drops-of-a-blank-sheet) decides it.
- Anything in three dimensions.

**What the review allowed to try on the fast model, and what came of it.** One diagnostic: the fast model on Andersen's plates without the arm of a quarter chord, with the torque equation of Andersen's second paper, judged against the measurements with a tolerance of 15 % fixed before the run. [Experiment E4](../flight/next-model.md#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm) ran it on 2026-12-12 with that test, and it failed: with that moment no plate tumbles. The review ruled out the rest: the fitted 73 %, a lag of the lift as the fix, tuning anything to the simulation's loads, changing the normal force for the 28 % gap, any rule about which A4 chord tumbles, and a bending model shaped after the chain in two dimensions before the owner's experiment 6.

## The repairs the review asks for

For the tool, before it is used again:

1. State the limits and the failed checks in the README: the spin check, the held section, the ellipse, three dimensions. (The README's section "State" now lists three failed checks.)
2. `analysis/fast_model.py`: remove the absolute paths into the owner's home folder and the dependency on `planar_r15.py`, which was not in git. (`planar_r15.py` is now in `tools/flow-sim/analysis/`.)
3. Add `out/` to `.gitignore`; `remote.sh` must not be able to commit results. (`out/` is ignored, by the README.)
4. Turn the scripts in `test/` into checks with thresholds; today they print numbers. Add the spin check with the energy bound.
5. Record the exact command and window of every table row; for load rows also the run and the grid.
6. Write the machine and the number format into every series header. The report said every series has them; the series in `validation/` and `a4/` do not.
7. Make CUDA optional; today processor runs need it too.
8. `run.jl` reads its arguments with `eval` (minor).
9. Decide on purpose whether Julia, a new toolchain in a Rust repository, stays. Nobody has reviewed the code.

Before any run in three dimensions, in this order:

1. A held plate of aspect ratio 2 at Reynolds number 300 and 30° on 32, 48 and 64 cells, lift and drag against [Taira and Colonius 2009](https://authors.library.caltech.edu/14450/1/Taira2009p1347J_Fluid_Mech.pdf).
2. The spin check with the energy bound, in two and three dimensions, on two grids.
3. Only then one drop at 64 cells with its twin in two dimensions.

## Runs that need a rented machine

The laptop's card has 4 GB. The review names three runs that would decide open points, and the cost of a sheet in three dimensions:

| Run | What it decides | Why not on the laptop |
|---|---|---|
| The paper's ellipse at 128 and 256 cells for 100 time units | Whether check 1 is a grid effect | Size and time |
| The held section at 128, 192 and 256 cells, at 1.5°, 3° and 6° | Whether the loads converge (check 2) | Size and time |
| The spin check at 256 cells in a box of 20 chords, double precision | Whether the moment or the drag breaks the energy bound (check 3) | Size, and the card runs single precision |
| A sheet in three dimensions at 128 cells | Any usable number in three dimensions | 115 million cells and 17 GB, beyond the card; about 2 days on the rented machine (review) |

A sheet in three dimensions at 64 cells fits the card: about 15 million cells, 2.1 to 2.5 GB and about 50 minutes per short drop (review). Whether 64 cells are enough is not established; the section needed 128. On the rented machine (64 processors) a run in three dimensions took about 300 ns per cell and step with 16 threads, with no gain from 32 (`tables.txt`, section 7). Renting a machine is the owner's decision ([the plan, what the owner does](../ROADMAP.md#what-the-owner-does)).

## Sources

- The experiment's report, `.claude/reports/e1-flow-simulation.md`, and its review R27, `.claude/reports/r27-flow-simulation-review.md` (not in git).
- The tool: [`tools/flow-sim/README.md`](../../tools/flow-sim/README.md) and [`tools/flow-sim/results/tables.txt`](../../tools/flow-sim/results/tables.txt).
- A. Andersen, U. Pesavento, Z. J. Wang, "Unsteady aerodynamics of fluttering and tumbling plates", *J. Fluid Mech.* 541, 2005: <https://dragonfly.tam.cornell.edu/publications/2005_JFM_Andersen_Pesavento_Wang_a.pdf>. The same authors, "Analysis of transitions between fluttering, tumbling and steady descent of falling cards", *J. Fluid Mech.* 541, 2005 ([page 12, row 18](12-to-fetch.md)). The measured plates and the computed ellipse come from these two papers.
- WaterLily.jl: <https://github.com/WaterLily-jl/WaterLily.jl>; BiotSavartBCs.jl: <https://github.com/WaterLily-jl/BiotSavartBCs.jl>.
- K. Taira, T. Colonius, low-aspect-ratio plates, 2009: <https://authors.library.caltech.edu/14450/1/Taira2009p1347J_Fluid_Mech.pdf>.
- The report also read Jin and Xu 2008 (abstract only), Lau and Huang 2021 and Loo and Alben 2025 ([page 11](11-flow-solvers.md)); this page uses none of their numbers.
