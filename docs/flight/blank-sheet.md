# The blank sheet: the owner's throws of 2026-12-12

On 2026-12-12 the owner threw a blank A4 sheet and said three things: the stiff sheet "goes completely vertical" at the end, the bending sheet makes a "weird dive at the end" when thrown at 14 m/s, and "I don't see the paper bending". This page answers the three by experiment. It changes nothing in the program: no source and no measurement says what the right flight is, so no number was tuned.

The answers in short:

1. **"Completely vertical" is a dive along the sheet's own plane, nose first.** The stiff sheet climbs, stops in the air twice, and after the second stop, 2.2 m above the floor, it falls edge-on: the air meets it within 0.4° of its plane, it does not turn, and it reaches 5.6 m/s. Nothing holds it there. A flat sheet that moves along its own plane feels only friction, and the model's sheet leaves that state so slowly that it needs 5 to 12 m of fall; the floor comes first. The term that makes it slow is the lift and the torque of attached flow on a sheet that turns. No guard acts in these throws. Whether a stiff board of this weight really does this is not known; a real sheet is not stiff. A drop that takes five minutes decides, see [What to measure](#what-to-measure).
2. **The dive at 14 m/s is the same motion, tail first, and it starts because the bending model is far outside its range.** The model lets the sheet go bent by 126 mm, with paper standing 63° off the flat sheet. Bent so, it carries a fifth of the stiff sheet's air load. The lift that turns the stiff sheet's path with its nose shrinks to a fifth too, so the nose runs ahead of the path: the sheet rears up through the stall in 0.2 s, stops, and slides back along its own plane to the floor. The stiff sheet in the same throw flies 8.7 m, and so does paper ten times as stiff, which bends by 18 mm. The throw at 15.4 m/s and 20° rears up the same way, but 0.5 m higher and less steep, so the slide back has room to turn into an arc.
3. **The bend is large in the model and both places that could show it show nothing.** In the two bending throws the corners move by up to 161 mm. The result card prints the largest turn of a part against its fold line, and a sheet has no fold line: 0.0°. The picture moves every panel as one flat piece, and a sheet is one panel: it is drawn flat. A real sheet under these loads does not bend by millimetres either: it folds over.

Decisions on this page: none.

Related: the model in the order it computes, [model.md](model.md), with [fluttering or tumbling of a light sheet](model.md#1412-fluttering-or-tumbling-of-a-light-sheet); the bending model, [flexible-plane.md](flexible-plane.md), with [what it covers and what it leaves out](flexible-plane.md#what-the-model-covers-and-what-it-leaves-out); the next model, [next-model.md](next-model.md), with [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet); the owner's measurements, [measurements.md](measurements.md).
Research: [flight modes of a plate](../research/16-flight-modes.md), [a flow simulation of a thrown sheet](../research/18-flow-simulation.md).
Back to the [flight page](README.md).

## Terms

- **The sheet**: an unfolded A4 sheet of 80 g/m², 4.99 g, as the owner opened it: it flies along its long side, so it is 297 mm long and 210 mm wide, with its centre of mass in the middle. Its **nose** is the short edge that leads at the release, its **tail** the other short edge.
- **Stiff sheet**: the switch "Paper bends" is off; the sheet is a rigid body. **Bending sheet**: the switch is on; the bending model of [flexible-plane.md](flexible-plane.md) adds eight bending shapes of 2.6 to 11.2 Hz.
- **Angle of the air**: the angle between the air that meets the sheet and the sheet's plane. 0° is air that meets the nose along the sheet, a positive angle is air from below, ±180° is air that meets the tail along the sheet.
- **Load**: the force of the air across the sheet, in weights of the sheet (one weight is 0.049 N).
- **Stop**: a moment at which the sheet stands almost still in the air, slower than 1 m/s.
- **Dive along its plane**: the sheet moves within 3° of its own plane on a path steeper than 60° below the horizon, either edge first.
- **Turning part of the attached load**: the part of the vortex lattice's force and torque that depends on how fast the sheet turns ([model.md, section 5](model.md#5-attached-flow-the-vortex-lattice)). A sheet that turns nose up moves its tail down into the air and its nose up out of it. The air answers with a lift and with a torque against the turning.

## The throws

The session log `2026-12-12T20-25-04` holds the throws. All exact throws of the sheet share the heading −4.0°, the bank −0.7°, the nose 5° above the path and the height 1.8 m.

| Throw | Paper | Speed | Angle up | His words | The card | The model again |
|---|---|---|---|---|---|---|
| 23 (and 24) | stiff | 7.5 m/s | 17.5° | "the paper goes completely vertical" | 4.04 m in 2.55 s, "Stalled, then recovered." | 4.037703 m in 2.546094 s |
| 26 | bending | 14.0 m/s | 3.0° | "this weird dive at the end" | 2.75 m in 0.81 s, "Stalled and dropped.", bent 0.0° | 2.747728 m in 0.810749 s |
| 28 | bending | 15.4 m/s | 19.5° | "it looks pretty good" | 6.58 m in 2.28 s, "Tumbled.", bent 0.0° | 6.584191 m in 2.275874 s |

The probe flies exactly these throws: the test `the_owners_throws_of_the_blank_sheet_land_where_his_cards_said` compares distance and time with the log to a micrometre and a microsecond. `paper-cli` gives the same from the kept file of each throw.

## Question 1: why the stiff sheet ends vertical

### The flight in numbers

Throw 23. The torque is about the sheet's span axis, in mN·m, positive nose up. "Still" is the torque of attached flow on the sheet if it did not turn, "turning" is the turning part of the attached load, "separated" is the plate force of separated flow. Rotational lift, turning drag and friction stay below 0.07 mN·m in the whole flight and are left out of the table. The path and the nose are angles above the horizon.

| Time | Height | Speed | Path | Nose | Angle of the air | Turning rate | Load | Still | Turning | Separated | Sum |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.00 s | 1.80 m | 7.50 m/s | +17.5° | +22.5° | +5.0° | 0.00 rad/s | +5.1 | +20.63 | 0.00 | 0.00 | +20.63 |
| 0.10 | 2.11 | 6.18 | +37.3° | +39.4° | +2.1° | +2.92 | +2.9 | +5.96 | −7.00 | 0.00 | −1.03 |
| 0.30 | 2.86 | 3.77 | +62.6° | +65.0° | +2.4° | +1.88 | +1.2 | +2.58 | −2.74 | 0.00 | −0.16 |
| 0.60 | 3.46 | 0.50 | +81.6° | +86.8° | +10.8° | +1.42 | +0.1 | +0.19 | −0.28 | +0.01 | −0.09 |
| 0.70 | 3.46 | 0.51 | −74.1° | +78.9° | +175.5° | +1.29 | 0.0 | −0.09 | −0.25 | 0.00 | −0.34 |
| 1.00 | 2.94 | 3.02 | −63.9° | +60.8° | −176.9° | +1.43 | −0.8 | +2.06 | −1.68 | 0.00 | +0.38 |
| 1.50 | 1.92 | 3.73 | +0.5° | −5.0° | −175.5° | +3.01 | −2.1 | +4.55 | −4.35 | 0.00 | +0.19 |
| 1.80 | 2.18 | 1.11 | +43.6° | −60.6° | −163.0° | +3.29 | −0.8 | +1.33 | −1.48 | +0.18 | −0.02 |
| 1.90 | 2.21 | 0.41 | −32.7° | −79.3° | −67.8° | +3.07 | −0.2 | 0.00 | 0.00 | −0.56 | −0.56 |
| 2.00 | 2.14 | 1.34 | −76.0° | −86.3° | −10.4° | +1.44 | −0.2 | −1.31 | −0.77 | 0.00 | −2.08 |
| 2.10 | 1.96 | 2.27 | −81.5° | −83.9° | −2.4° | −0.27 | −0.3 | −0.90 | +0.23 | 0.00 | −0.67 |
| 2.20 | 1.69 | 3.13 | −85.9° | −86.4° | −0.4° | −0.43 | −0.2 | −0.32 | +0.52 | 0.00 | +0.19 |
| 2.30 | 1.33 | 3.94 | −88.0° | −88.0° | 0.0° | −0.15 | −0.1 | −0.03 | +0.23 | 0.00 | +0.20 |
| 2.40 | 0.90 | 4.67 | −88.4° | −88.3° | +0.1° | +0.01 | 0.0 | +0.10 | −0.02 | 0.00 | +0.08 |
| 2.55 | 0.15 | 5.62 | −88.0° | −87.6° | +0.1° | +0.08 | +0.1 | +0.20 | −0.18 | 0.00 | +0.02 |

The flight has three parts:

1. **0 to 0.65 s, a climb along an arc.** At the release the air pushes the nose up with 20.6 mN·m, because the lift acts ahead of the middle. Within 0.1 s the sheet turns at 2.9 rad/s and the two torques of attached flow nearly cancel. From then on the sheet climbs along its own plane with the air 2° to 5° off it. It reaches 3.46 m and stops there, standing on edge, nose 87° up.
2. **0.65 to 1.89 s, back down tail first.** It slides back along its plane, the air at its tail within 3° to 5° of the plane, turns through an arc with its upper face down (lowest point 1.92 m at 1.5 s), climbs tail first to 2.21 m and stops a second time, on edge again, nose 79° down.
3. **1.89 s to the floor, the dive.** At the stop the air is far off the sheet for a moment (68°), and the plate force takes most of the turning out. Then gravity speeds the sheet up along its plane. The angle of the air falls from 10.4° to 0.4° in 0.2 s and stays within 0.1° from 2.3 s on. The sheet does not turn (below 0.5 rad/s), carries no load (below 0.3 weights), and falls from 2.14 m to the floor in 0.55 s, on a path 88° steep.

So "vertical" is not a sheet that stands on edge and sinks slowly. It is a dive along its own plane, nose first, at up to 5.6 m/s. The test `the_stiff_sheet_ends_in_a_dive_along_its_own_plane` asserts it: for the last 0.35 s the air is within 1° of the sheet, the path is steeper than 85°, the turning rate is below 0.5 rad/s, and the sheet stood still twice before, each time more than 75° steep.

### It is not a chance of this throw

Every throw near his ends the same way, because the dive always starts 1.4 to 2.1 m above the floor and needs more room than that to end.

| Throw | Lands | Stops at | The dive at the end |
|---|---|---|---|
| 7.5 m/s, 17.5° (his) | 4.04 m, 2.55 s | 0.65 s, 1.89 s | 0.46 s, from 1.99 m, path 88° |
| 5.8 m/s, 17.5° (his throw 22) | 3.43 m, 2.27 s | 0.53, 1.72 | 0.35 s, from 1.42 m, 87° |
| 7.0 m/s, 17.5° | 3.72 m, 2.45 s | 0.62, 1.82 | 0.43 s, from 1.85 m, 88° |
| 8.0 m/s, 17.5° | 4.40 m, 2.64 s | 0.68, 1.96 | 0.49 s, from 2.13 m, 83° |
| 7.5 m/s, 12.5° | 4.17 m, 2.54 s | 0.66, 1.89 | 0.45 s, from 1.93 m, 88° |
| 7.5 m/s, 22.5° | 3.96 m, 2.56 s | 0.64, 1.89 | 0.47 s, from 2.03 m, 87° |
| his throw from 3.8 m | 4.15 m, 2.86 s | 0.65, 1.89 | 0.77 s, from 3.99 m, 86° |
| his throw from 9.8 m | 5.14 m, 3.60 s | 0.65, 1.89 | 1.52 s, from 9.99 m, 74° at the floor |

Thrown from 9.8 m, the sheet dives for 10 m and reaches 8.8 m/s. The dive ends by itself only on a much longer way.

### What holds it there

Nothing holds it. A flat sheet that moves along its own plane without turning feels friction and nothing else: no lift, no torque. The question is how fast a small angle grows, and in the model it grows slowly.

The sheet held in air of 5 m/s, from the probe `the_torque_of_the_held_sheet_by_angle_and_turning`:

| The sheet | Torque, mN·m | Load, weights |
|---|---|---|
| 1° to the air, not turning | +1.86 | 0.38 |
| 5° to the air, not turning | +9.17 | 2.28 |
| along the air, turning at 1 rad/s | −1.93 | 0.44 |
| 3° to the air, turning at 3 rad/s | −0.26 | 2.56 |

Two things follow:

- **The two torques cancel at about 1° per rad/s.** An angle pushes the nose further up (the lift acts near 17 % of the length, the centre of mass is at 50 %). The turning part of the attached load pushes back. At 5 m/s they are equal when the angle of the air is 1.04° for each rad/s of turning; at other speeds the angle is in proportion to 5 m/s over the speed.
- **The path turns with the sheet.** The paper weighs 5 g; the air that moves with it when it moves face-on weighs 8.5 g. The lift of turning alone, 0.44 weights per rad/s, is 0.85 of the force that turns the path of 5 g of paper at 1 rad/s (`m V ω`). So when the sheet turns, the path turns almost as fast, and the angle between the two stays small.

Together they make the stiff sheet fly as if on a rail: it turns, the path follows, the angle of the air stays at 1° to 5°, and the torque stays near zero. This is what the first two parts of the flight show. In the dive the same balance holds at an angle near zero. The test `attached_flow_turns_the_path_of_the_stiff_sheet_with_the_sheet` asserts the numbers of this table.

How long the dive lasts, from the probe `the_dive_from_a_small_angle`: the stiff sheet let go in open air, nose down at 3 m/s on a path 88° steep, with the air a small angle off its plane.

| Angle of the air at the start | The path is level after | The air is more than 15° off the sheet after |
|---|---|---|
| 0.1° | 2.14 s and 12.3 m of fall | 2.74 s |
| 1° | 1.63 s and 8.1 m | 2.21 s |
| 3° | 1.16 s and 4.6 m | 1.69 s |
| 10° | 0.62 s and 1.6 m | 0.97 s |

From 0.1° the angle reaches 0.2° after 1.8 m of fall, 0.3° after 6 m and 1° after 11.6 m. The owner's sheet starts its dive at 2.2 m with the angle falling to 0.1°. The test `the_dive_of_the_stiff_sheet_lasts_longer_than_the_room_is_high` asserts more than 7 m from 1° and less than 2.5 m from 10°.

### One term at a time

Each row flies throw 23 and the dive from 1° with one thing changed. The first block takes a term out of the model with the switch `SHEET_TERMS`, which existed in builds for tests only and now lives on the local branch `experiment/sheet-terms`, at commit `6e52139` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)). The second block is the switch of [experiment E4](next-model.md#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm), on the branch `experiment/e4`. The third block changes one number of `AeroParams`.

| Changed | Throw 23 lands | Stops | The end | Dive from 1°: level after |
|---|---|---|---|---|
| nothing (the program) | 4.04 m, 2.55 s | 2 | dive for 0.46 s from 1.99 m | 8.1 m |
| without the turning part of the attached load | −0.37 m, 1.88 s | 5, every 0.2 to 0.5 s | tail first, air 6° off, 2.8 m/s | the air is 15° off after 1.1 m; the sheet stops and turns back |
| without the force of the turning air ([D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | 7.96 m, 4.00 s | 3 | tail first on a path 47° steep | 8.1 m |
| without both | −0.69 m, 2.78 s | 5 | nose first, air 4° off, 2.8 m/s | 1.2 m |
| without the guard on the power of the air loads | 4.04 m, 2.55 s | 2 | the same to the last digit: the guard acts in no step | 8.1 m |
| Munk's moment added in full (`munk`) | 0.87 m, 3.10 s | 6 | dive for 0.19 s from 0.74 m | 1.7 m |
| the lift at the middle and Munk's moment (`centred,munk`) | 0.56 m, 1.84 s | 4 | dive for 0.17 s from 0.62 m | 1.1 m |
| the moment of Andersen and others (`paper`) | 0.45 m, 2.86 s | 5 | face-on at 1.1 m/s | 1.4 m |
| the braking torque of Andersen and others alone (`paper-damping`) | 0.67 m, 1.59 s | 1 | tail first dive for 0.72 s from 3.27 m | 9.9 m |
| stall angle 7° or 21° (program 14°) | 4.35 m, 3.84 m | 2 | dive for 0.50 s, 0.45 s | not run |
| stall width 3° or 12° (6°) | 4.02 m, 4.08 m | 2 | dive for 0.46 s, 0.47 s | not run |
| centre of pressure shift 0 or 7 (3.5) | 4.19 m, 3.92 m | 2 | dive for 0.49 s, 0.44 s | not run |
| rotational lift 0 or 2.2 (1.1) | 3.98 m, 4.10 m | 2 | dive for 0.46 s, 0.47 s | not run |
| extra friction 0 or 0.016 (0.008) | 5.85 m, 3.21 m | 2 | with 0: no dive, path 46° at the floor, air 1.3° off; with 0.016: dive for 0.40 s | not run |

What the table says:

- **No guard is the cause.** The guard on the power of the air loads ([weakness 132](../WEAKNESSES.md)) acts in no step of the three throws, on the strips or on the force of the turning air.
- **The stall model is not the cause.** The flow separates only at the two stops, where the sheet stands still. Half or twice the stall numbers move the landing by 0.3 m and keep the dive.
- **The turning part of the attached load is the term that decides.** Without it the sheet stops five times in 1.9 s, lands 0.4 m behind the throw line and comes down at 2.8 m/s; thrown from 9.8 m it stops 17 times in 6.7 s and sinks at 1.5 m/s on average. That looks like a sheet that flutters down. With it, the sheet flies on its rail.
- **Munk's moment ends the dive five times sooner.** The model leaves it out, by [D103](README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others). In full it was tried and rejected for other plates: with it no plate of Andersen and others tumbles (E4).
- **Friction moves the stops, not the cause.** Without the extra friction the sheet climbs higher (3.78 m) and is in the arc after the dive when the floor comes.

The runs of the `E4_MOMENT` rows are on the program of 2026-12-12, which has the guard on the force of the turning air; the runs recorded for E4 were made before that guard ([weakness 135](../WEAKNESSES.md)).

### Is it wrong

For a stiff board that weighs as little as paper: not shown, in either direction.

- The turning part of the attached load is not a fit of ours. It is what a vortex lattice gives for a wing that turns, and it agrees in size with the textbook limit of a slender wing (R. T. Jones' slender wing theory, **from memory, unverified**): that limit gives a torque of −4.7 mN·m per rad/s and a lift of 0.031 N per rad/s for this sheet at 5 m/s; the lattice gives −1.9 mN·m and 0.021 N. A sheet 210 mm wide and 297 mm long is not slender, so smaller values are expected.
- What is special about paper is its weight. The lift of turning turns the path of the paper at 0.85 of the turning rate. A board twice as heavy gets 0.43, and in the model it does not stay on the rail: let go on edge from 2 m, leaning 5°, a board of 160 g/m² turns over within the fall ([the table below](#what-to-measure)). The model's stiff sheet is on the light side of that border, and not far from it.
- No source in [research 16](../research/16-flight-modes.md) measures a plate of this shape. Li and others' plates are three times as wide as long; with the centre of mass in the middle they tumble (paper in air) or flutter (plastic in water). No number in our notes says how many of its lengths a plate falls on edge before it turns.

For a real sheet of paper: yes, it is wrong, and for a known reason. The stiff sheet is a board. At the release of throw 23 the air carries 5.1 weights on the front of the sheet. A real sheet held at one edge cannot carry one weight: the owner's sheet, 74 mm beyond a table's edge, hangs 15 mm down under its own weight ([measurements.md](measurements.md#experiment-1-the-hanging-sheet)), and the drop grows with the fourth power of the length. So the climb on the rail to 3.46 m, which sets up the stops and the dive, cannot happen with paper. [Request 74](../REQUESTS.md#r74) says the same: "this basically behaves right now as like a styrofoam sheet".

### What follows

- Nothing in the stiff model is changed. Taking the turning part of the attached load out, or adding Munk's moment, would each make the sheet come down the way the owner expects. Both would be tuning to one remark: the first removes a term that the theory of attached flow requires, the second was rejected by E4.
- The drop on edge below tests the term that decides, with a real sheet and with a card, in five minutes.
- With the switch "Paper bends" on, the same throw comes down more like the paper the owner expects: it climbs to 3.18 m, stops five times, turns by 80° in all, and lands 0.09 m in front of the throw line after 3.62 s. It gets there with a bend of up to 54 mm, which is outside the bending model's range (question 2). So this is no proof that the model has paper right.
- The dive is a property of a body the game does not need: a blank sheet that cannot bend. The way to a sheet that comes down like paper is the bending inside a part ([D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)), not a change of the air on the stiff sheet.

## Question 2: the dive of the bending sheet at 14 m/s

### The flight in numbers

Throw 26. "Load, stiff sheet" and "torque, stiff sheet" are what the stiff sheet would feel in the same motion; "bent sheet" is what the flight uses. The bend is the longest way a point of the paper has moved out of the flat sheet. The first row's values for the bent sheet are from the probe `the_load_of_the_bent_sheet_by_bend_and_turning`: before its first step the flight reports the load without the change of the lattice by the bend (15.2 weights), which no step uses.

| Time | Height | Speed | Path | Nose | Angle of the air | Turning rate | Load, stiff sheet | Load, bent sheet | Torque, stiff sheet | Torque, bent sheet | Bend |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.00 s | 1.80 m | 14.00 m/s | +3.0° | +8.0° | +5.0° | 0.00 rad/s | 17.9 | 3.4 | +71.9 mN·m | +12.8 mN·m | 126 mm |
| 0.05 | 1.86 | 12.54 | +10.0° | +16.4° | +6.5° | +5.41 | 25.5 | 4.5 | +47.4 | +7.3 | 128 |
| 0.10 | 2.03 | 10.02 | +24.9° | +37.5° | +12.6° | +9.05 | 37.4 | 5.2 | +50.2 | +4.6 | 141 |
| 0.15 | 2.25 | 6.24 | +40.3° | +66.1° | +25.8° | +10.58 | 33.9 | 5.9 | +24.4 | +1.4 | 158 |
| 0.20 | 2.38 | 2.55 | +24.3° | +84.8° | +70.9° | +7.95 | 6.0 | 4.1 | −9.3 | −6.5 | 161 |
| 0.25 | 2.38 | 2.62 | −23.1° | +64.4° | +138.7° | +6.67 | 4.5 | 3.2 | −8.4 | −4.7 | 109 |
| 0.30 | 2.30 | 3.00 | −41.4° | +54.5° | +166.8° | −0.05 | 2.8 | 3.5 | −8.0 | −8.4 | 45 |
| 0.40 | 2.04 | 3.47 | −62.9° | +65.6° | +177.3° | −2.26 | 1.2 | 0.8 | +0.6 | +0.8 | 91 |
| 0.50 | 1.69 | 4.16 | −73.7° | +74.2° | +179.4° | −0.67 | 0.4 | 0.2 | +0.4 | +1.2 | 32 |
| 0.60 | 1.25 | 4.84 | −75.5° | +75.2° | −179.8° | +0.14 | −0.1 | −0.2 | +0.1 | +0.3 | 92 |
| 0.70 | 0.75 | 5.45 | −74.5° | +73.6° | −179.2° | +0.38 | −0.6 | −0.4 | +1.0 | +0.2 | 42 |
| 0.81 | 0.14 | 6.03 | −71.4° | +70.3° | −179.0° | +0.62 | −0.9 | −0.7 | +1.3 | +0.2 | 73 |

The flight has two parts:

1. **0 to 0.3 s, the sheet rears up.** It turns nose up at up to 11 rad/s. The path does not follow: the angle of the air grows from 5° to 26° in 0.15 s, passes the stall angle of this sheet (35.5°) at 0.17 s and is 71° at 0.2 s. The sheet stands across its path and brakes from 14 m/s to 2.5 m/s in 0.2 s, at 2.38 m, 1.7 m in front of the thrower, nose 85° up.
2. **0.3 s to the floor, the slide back.** It falls back tail first along its own plane: from 0.45 s on the air meets the tail within 1.5° of the plane, the path is 69° to 76° steep, the speed grows to 6.0 m/s. This is the dive of question 1 with the other edge first. The floor comes after 0.81 s, 2.75 m from the throw line.

The test `the_bending_sheet_thrown_hard_and_flat_ends_tail_first_along_its_plane` asserts the second part.

### The cause

The ground, the hall and the guards play no part: the sheet is never higher than 2.39 m, the guard acts in no step, and a sheet has no part that could fold up, so the flight ends on the floor like any other. The switch of regime that does happen is the stall at 0.17 s; it ends the rearing, it does not start it.

The cause is the size of the bend.

| Paper | Bend at the release | Steepest paper | Largest bend | Turns at up to | Air off the sheet in the first 0.4 s | Lands |
|---|---|---|---|---|---|---|
| 0.3 times as stiff | 170 mm | 70° | 172 mm | 5.9 rad/s | 41° | 3.85 m, 1.14 s, dive tail first |
| copy paper (his throw) | 126 mm | 63° | 161 mm | 11.0 rad/s | 90° | 2.75 m, 0.81 s, dive tail first |
| 3 times as stiff | 59 mm | 42° | 62 mm | 8.0 rad/s | 5° | −0.70 m, 5.36 s, five stops |
| 10 times as stiff | 18 mm | 15° | 18 mm | 6.0 rad/s | 5° | 8.81 m, 3.44 s |
| 100 times as stiff | 2.0 mm | 1.7° | 2.0 mm | 5.9 rad/s | 5° | 8.75 m, 3.42 s |
| stiff sheet | 0 | 0 | 0 | 5.9 rad/s | 5° | 8.74 m, 3.42 s |

- The stiff sheet in this throw does what it does in question 1: it climbs on its rail to 5.66 m with the air within 5° of its plane and lands at 8.74 m.
- Paper that bends by 18 mm or less flies like the stiff sheet, within 0.1 m.
- The copy paper of the program is let go bent by 126 mm, on a sheet whose half length is 148 mm, with paper standing 63° off the flat sheet. The bending shapes are straight-line shapes: each point moves along a fixed direction in proportion to the size of the shape. They describe small bends ([flexible-plane.md, "Terms"](flexible-plane.md#terms): "every small bending of the plane is a sum of modes"), and [D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches) calls the model far from true beyond 45°. [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) measured them against the mesh solved with exact angles: within 10 % only up to 0.6° of slope, 28 to 130 % too soft beyond, and the shape they give a bent sheet is a dome, which paper cannot take. At 63° their numbers mean only that the load is more than the sheet can carry.

**What the bend does to the air.** The sheet stands in the air of the release (14 m/s, 5° from below), bent by a share of the shape it is let go in, and turns nose up. Load in weights, torque about the span in mN·m, from the probe `the_load_of_the_bent_sheet_by_bend_and_turning`:

| Bend | Steepest paper | Not turning | Turning at 5 rad/s | Turning at 10 rad/s |
|---|---|---|---|---|
| none (the stiff sheet) | 0° | 17.9, +71.9 | 23.9, +44.7 | 30.0, +17.4 |
| 0.1 of the release shape, 13 mm | 11° | 17.5, +70.3 | 23.4, +43.7 | 29.3, +17.1 |
| 0.3, 38 mm | 31° | 14.5, +58.7 | 19.5, +36.6 | 24.5, +14.4 |
| 0.6, 76 mm | 50° | 8.2, +33.2 | 11.0, +20.6 | 13.8, +8.1 |
| the release shape, 126 mm | 63° | 3.4, +12.8 | 4.5, +7.6 | 5.5, +2.4 |
| only its shape at 2.6 Hz, in which the corners move most, 84 mm | | 16.2, +65.5 | 21.8, +40.8 | 27.3, +16.0 |
| only its shape at 4.7 Hz, a bend across the width, 76 mm | | 5.1, +20.1 | 6.8, +12.3 | 8.5, +4.6 |

- The bend takes away four fifths of every air load, whether the sheet turns or not: 3.4 weights in place of 17.9. The release shape is the balance of this smaller load, which is how the bending model relieves a wing ([D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)).
- The bend across the width does it: the long edges hang 76 mm down, and the strips of the lattice beside the middle are turned about their chord by tens of degrees. The lattice keeps its places and only turns the strips ([D48](flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)), which is made for small turns.
- The lift of turning shrinks with the rest. The stiff sheet at 14 m/s gains 1.21 weights for each rad/s, 0.85 of what turns the path of the paper as fast as the sheet turns. The bent sheet gains 0.21 weights, 0.15 of it. The torque that turns the nose up stays positive. So the nose turns, the path does not follow, the angle of the air grows from 5° to 26° in 0.15 s, and the sheet stalls.

The test `the_dive_of_the_hard_throw_comes_from_the_size_of_the_bend` asserts the three rows of the first table that matter (copy paper, the stiff sheet, paper ten times as stiff) and that the bent sheet carries less than a quarter of the stiff sheet's load, turning or not.

Whether a real sheet bent like this would lose four fifths of its lift is not the question: a real sheet does not take this shape.

### The throw he liked

Throw 28, at 15.4 m/s and 19.5°, starts the same way: bent by 134 mm at the release, 161 mm at the most, rearing up to an angle of the air of 75° at 0.2 s, braked to 2.5 m/s. The differences are where it stops and how it lies there:

| | Throw 26 (14 m/s, 3°) | Throw 28 (15.4 m/s, 19.5°) |
|---|---|---|
| Stops rearing at | 2.38 m high, nose 85° up | 2.91 m high, nose 66° up |
| Slides back on a path | 69° to 76° steep | 44° to 51° steep |
| Then | the floor after 0.5 s of sliding | an arc tail first to 1.37 m, a stop at 1.31 s at 1.67 m, an arc nose first to the floor |
| Lands | 2.75 m, 0.81 s | 6.58 m, 2.28 s |

Both do the same thing. Throw 28 has 0.5 m more height and lies flatter when it starts to slide, so the slide becomes an arc before the floor. Between the two there is no border in speed; the angle up decides how steep the slide is. At 14 m/s the path at the floor is 81° steep for a throw 0° up, 71° for 3°, 60° for 6° and 34° for 10°, and at 19.5° the slide turns into an arc as in throw 28 (probe `the_bending_throws_and_their_neighbours`).

### What follows

- The bending sheet's flight at a hard throw is not a flight of paper computed by the model. It is the stiff sheet's flight with loads from a bend the model cannot describe. That its first 0.3 s look like paper (it rears up and stops within 2 m) is right in kind: [research 18](../research/18-flow-simulation.md) finds that a flat A4 sheet thrown at 10 m/s cannot keep its shape. The slide back along its plane is the stiff sheet again.
- A blank sheet can never fold up in the model. A plane folds up when a part turns more than 45° against the paper across its fold line for longer than 40 ms ([D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)). A sheet has no fold line, so it is let go with paper 63° off the flat sheet and flies on. This is a gap of the model that the two throws show.
- The fix is the bending inside a part ([D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet), not chosen yet). Until then, a rule that is cheap and honest: a flight whose paper stands more than the fold limit off its part ends as "folded up", for a sheet as for a wing. It needs the steepest paper of the mesh against each part's flat piece, which the probe already computes (`largest_slope`). It was not built tonight: it changes what the player sees for every hard throw of a sheet, and whether a sheet that curls should end the flight is the owner's choice. What it would do, from the probe `the_bend_of_the_sheet_by_the_speed_of_the_throw` (thrown 10° up, nose 5° above the path):

| Speed | Bend at the release | Steepest paper at the release | Largest bend | Time beyond 45° |
|---|---|---|---|---|
| 3 m/s | 9 mm | 8° | 24 mm | none |
| 5 m/s | 23 mm | 19° | 27 mm | none |
| 7.5 m/s | 50 mm | 37° | 55 mm | none |
| 9 m/s | 75 mm | 49° | 98 mm | 0.42 s |
| 10 m/s | 90 mm | 55° | 134 mm | 0.45 s |
| 12 m/s | 111 mm | 60° | 158 mm | 0.61 s |
| 14 m/s | 126 mm | 63° | 161 mm | 0.59 s |
| 16 m/s | 137 mm | 65° | 163 mm | 0.58 s |

With that rule every throw of the bending sheet from about 8.5 m/s would end as "folded up" 40 ms after the release. Below that the sheet would fly as it does now.

## Question 3: why no bend is seen

### How large the bend is in the model

The sheet has eight bending shapes: a twist at 2.6 Hz, two shapes at 2.6 and 4.7 Hz that move all four corners one way and the middle the other (the second is largest at the middle of a long edge), and five more up to 11.2 Hz. The corners are measured along the sheet's normal, in mm; a negative number is toward the lower face.

Throw 26 (14 m/s, 3°):

| Time | Speed | Longest way of a point | Front left | Front right | Rear left | Rear right | Steepest paper |
|---|---|---|---|---|---|---|---|
| 0.00 s | 14.0 m/s | 126 mm | −120 | −125 | −126 | −125 | 63° |
| 0.10 | 10.0 | 141 | −135 | −140 | −141 | −140 | 66° |
| 0.20 | 2.6 | 161 | −135 | −141 | −161 | −160 | 68° |
| 0.30 | 3.0 | 45 | −37 | −38 | −6 | −4 | 38° |
| 0.40 | 3.5 | 91 | +86 | +91 | +81 | +78 | 49° |
| 0.50 | 4.2 | 32 | +23 | +26 | +23 | +20 | 25° |
| 0.60 | 4.8 | 92 | −88 | −92 | −83 | −79 | 51° |
| 0.70 | 5.5 | 42 | −21 | −25 | −42 | −40 | 31° |
| 0.81 | 6.0 | 73 | +69 | +73 | +70 | +67 | 44° |

The sheet is let go bent, in the shape in which its bending balances the load of the release ([D61](flexible-plane.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)): all four corners lie 120 to 126 mm toward the lower face, like a bowl turned upside down. That is the dome of [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)'s table: a shape that paper cannot take without stretching. After the stall the load is gone and the sheet swings between +90 and −90 mm at 2.6 Hz until the floor. Throw 28 is let go bent by 134 mm (corners −128 to −134 mm, 65°) and reaches 161 mm; in its last second, at 3 m/s, it still bends by 11 to 61 mm. The stiff throw of question 1, flown with bending paper, bends by up to 54 mm.

So the model's bend is not too small to see. It is larger than anything the model can mean.

### Where the bend is lost

1. **The card.** "Bent up to" is the largest turn of a part against the paper across its fold line: `simulate_paper` in `crates/paper-flight/src/sim/record.rs`, line 98, takes the largest length of `FlexModel::part_turns` (`crates/paper-flight/src/flex/model.rs`, line 287). A blank sheet is one part and has no fold line, so the list is empty and the number is 0.0°. `paper-cli` prints the same number ("a part turned up to 0.0° against its fold line").
2. **The picture.** The throw screen draws `FlexModel::bent(shape)` (`crates/paper-app/src/throw_stage/scene.rs`, lines 87 to 90). `bent` moves each panel by one rigid motion, the best fit to the mesh under it (`panel_moves`, `crates/paper-flight/src/flex/model.rs`, line 274), because a panel of a `PlaneGeometry` is a flat polygon. A blank sheet is one panel. The best rigid motion of a sheet that bends about its own middle is no motion.

The test `the_bend_of_a_blank_sheet_reaches_neither_the_card_nor_the_picture` asserts both for the moment of the largest bend of throw 26: a point of the mesh has moved 161 mm, every part turn is zero, and each corner of the drawn sheet is within 0.01 mm of the flat sheet's corner. The test states today's defect. Whoever builds the change below turns it around.

### What a real sheet's bend would be

Not millimetres. The owner's sheet, held flat on a table with 74 mm beyond the edge, hangs 15 mm down under one weight of itself; his paper's bending stiffness is 1.9·10⁻⁴ N·m ([measurements.md](measurements.md#the-papers-bending-stiffness)). The drop of a strip grows with the fourth power of its length and in proportion to the load, as long as it is small:

| Load a flat sheet would carry | Where | A strip of 74 mm drops | A strip of 148 mm (half the sheet) drops |
|---|---|---|---|
| 1 weight | lying still, held at an edge | 15 mm | 240 mm by the rule, so it hangs straight down |
| 5 weights | release of throw 23 (7.5 m/s) | 75 mm by the rule: it folds | it folds |
| 18 to 22 weights | release of throws 26 and 28 | it folds | it folds |

"By the rule" marks numbers beyond the rule's range: a drop as large as the strip is long means that the strip hangs or folds, not that it drops this far. So a real sheet in these three throws does not keep a shape with a bend one could measure. By this estimate the front of the sheet, where the lift acts, folds up and back at once; a film of the throw from the side shows whether it does. The model's 126 to 161 mm say the same in the only way a straight-line model can: more than the sheet's half length. In size the model's paper is not far from his: its sheet bends by 126 mm under the 3.4 weights it still carries, 37 mm for each weight.

### What a builder must change

This page changes neither `paper-app` nor `paper-render`. In the order of what the player gains:

1. **The card says how far the paper bent, for a sheet too.** `paper-flight` gets a number for bending inside a part: the steepest angle between the paper of the mesh and its part's flat piece, over the flight (the probe's `largest_slope` against `panel_moves`). `FlownPaper::bent` becomes the larger of that and the turn at a fold, or the card shows both. The words on the card ("a part bent up to … at its fold", `crates/paper-app/src/throw_stage/text.rs`, line 550, and `crates/paper-cli/src/words.rs`, line 95) change with it. Owner of the number: `paper-flight`; of the words: `paper-app` and `paper-cli`.
2. **A sheet that bends beyond the fold limit folds up** (see [question 2, what follows](#what-follows-1)). The owner decides whether he wants it.
3. **The picture bends inside a panel.** `FlexModel::bent` returns a `PlaneGeometry` of flat panels, and [D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles) makes that the one type that crosses to the renderer. A bent panel needs either each panel cut into the mesh's triangles (the paper points of every corner are known, so the print and the paper's two sides stay right) or a new type beside `PlaneGeometry`. Either is a decision of the main session, because the contract between the crates changes. It must not be built on the straight-line shapes at the sizes of these throws: a point that moves 160 mm along a fixed direction stretches the drawn paper to up to 2.7 times its length (1 over the cosine of 68°). The picture needs bends that keep lengths, which is [D106](next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet).

So the honest order is: the number on the card first (small, and true at once), the rule for folding up second, the picture after the bending inside a part is chosen.

## What to measure

Five minutes, one sheet of the folding paper, one stiff card of A4 size, the phone on its stand. The drop tests the term that decides question 1 without a throw, and with real paper: a sheet that hangs plumb and falls on edge carries no load, so it stays flat while it does what the model says.

1. Stick tape on a door frame at 2.00 m. You see: a mark for the middle of the sheet.
2. Set the phone 2 to 3 m to the side, so that the picture holds the mark and the floor 2 m to each side. Start the film.
3. Hold the sheet by the middle of one short edge with two fingers, so that it hangs plumb, long side upright, its middle at the mark. Let go without a push. You see: the sheet falls.
4. Note whether it reaches the floor on edge or turns flat on the way, how far from the point below your hand it lands, and the time of the fall from the film.
5. Do step 3 and 4 five times. Then five times with the lower edge held about 5° out of plumb (the lower edge 25 mm to the side of the upper edge).
6. Weigh the card. Do steps 3 to 5 with the card.

What the model says, from the probe `a_board_let_go_on_edge`. The time runs until the lower edge touches the floor, 1.85 m below where it starts; a stone falls that far in 0.61 s. "Leaning" is how far the sheet is out of plumb; it lands on the side its lower edge points to.

| Weight | Leaning | The program: time, lands, at the floor | Without the turning part of the attached load |
|---|---|---|---|
| 80 g/m² (the sheet) | 1° | 0.64 s, 0.08 m, on edge, 4° off plumb | 0.87 s, 0.66 m, turned over |
| 80 g/m² | 5° | 0.65 s, 0.39 m, on edge, 22° off plumb | 1.12 s, 0.96 m, face-on on the way |
| 80 g/m² | 10° | 0.72 s, 0.91 m, on edge, 48° off plumb | 1.15 s, 0.98 m, face-on on the way |
| 160 g/m² | 5° | 1.03 s, 1.51 m, turned over | 0.84 s, 0.53 m, turned over |
| 300 g/m² | 5° | 0.80 s, 0.86 m, turned over | 0.78 s, 0.40 m, turned over |
| 600 g/m² | 5° | 0.71 s, 0.55 m, turned over | 0.71 s, 0.40 m, turned over |

The bending sheet of the model does the same as the stiff one in this drop, within 0.04 m and 0.04 s.

What each outcome means:

- **The sheet reaches the floor on edge in about 0.65 s, 0.1 to 0.4 m to the side.** The model's rail is real for a sheet that stays flat. Then the dive of question 1 is what a stiff board would do, and the only thing wrong with it is that paper is not a board.
- **The sheet turns flat within the 2 m and takes a second or more.** The turning part of the attached load is too strong, or a term that turns the sheet is missing (Munk's moment is the candidate). Then the stiff model is wrong for the sheet even where it stays flat, and the row "without" of the table is the closer one.
- **The card** tests the same term at a weight where the program itself says "turns over": it should land 0.5 to 1.5 m to the side after 0.7 to 1.0 s. For a card of 160 to 300 g/m² the two columns differ by a factor of two to three in the distance.

The two throws themselves are steps 15 and 16 of [experiment 6](measurements.md#experiment-6-ten-drops-of-a-blank-sheet): the sheet and a board thrown and filmed from the side. For remark B, one more throw is worth filming: the sheet thrown hard and flat. The model says it rears up within 2 m, stops at 2.4 m and is down after 0.8 s at 2.75 m.

## How to repeat

Seven tests assert what this page states and run with the tests of `paper-flight`: `crates/paper-flight/src/flex/targets/thrown_sheet.rs`, which also holds the sheet, the throws and the flights. The probes print the tables and are ignored; they use the model without changing it, so they live in `paper-lab` ([D131](../architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)): `crates/paper-lab/src/bending/thrown_sheet.rs`.

```sh
cargo test -p paper-flight --lib flex::targets::thrown_sheet
cargo test --release -p paper-lab bending::thrown_sheet -- --ignored --nocapture --test-threads 1
```

The rows of "One term at a time" that take a term out of the model, or put in the moment of E4, change the model. Their switches `SHEET_TERMS` and `E4_MOMENT` are on the local branches `experiment/sheet-terms` and `experiment/e4`, both at commit `6e52139`. There:

```sh
SHEET_TERMS=no-lattice-turning cargo test -p paper-flight --lib flex::probe::thrown_sheet -- --ignored --nocapture --test-threads 1
E4_MOMENT=munk cargo test -p paper-flight --lib flex::probe::thrown_sheet -- --ignored --nocapture --test-threads 1
```

Six of the seven tests fail when they are run with `SHEET_TERMS=no-lattice-turning`, as they should: they hold the flights that this term makes. The seventh tests the card and the picture, which do not depend on the air.

`SHEET_TERMS` takes `no-lattice-turning`, `no-turning-force` and `no-guard`, joined by commas (`crates/paper-flight/src/aero/probe.rs` on the branch). It is read once per test process. `no-guard` takes the guard off the strips of a stiff flight and off the force of the turning air; the strips of a bending flight keep theirs. With `no-turning-force` the probe counts every step as a step of the guard on that force, because the switch sets the kept share to zero; the count means nothing in that run.

The throws themselves, from the kept files of the session:

```sh
paper-cli --program planes/0041-throw-23.ron --speed 7.5 --elevation 17.5 --heading -4.01877967705592 --bank -0.6988585016190717 --yaw 0 --height 1.8 --pitch 5
paper-cli --program planes/0044-throw-26.ron --bending --speed 14 --elevation 3 --heading -4.01877967705592 --bank -0.6988585016190717 --yaw 0 --height 1.8 --pitch 5
```

`--plane flat-sheet` in place of `--program` gives the same flights.
