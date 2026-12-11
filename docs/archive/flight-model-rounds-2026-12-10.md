# Flight model: the measurements of the rounds of 2026-12-09 and 2026-12-10

Written on 2026-12-09 and 2026-12-10 in [flight/README.md](../flight/README.md); moved here on 2026-12-11. It is history: each section holds the before-and-after numbers of one round of the stiff flight model, and the rule of `CheckedFlight` that [D68](../flight/flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) replaced for every flight. Most numbers belong to a model that has changed since. The current decisions are on [flight/README.md](../flight/README.md); the model as it is now is [model.md](../flight/model.md).

Back to the [archive](README.md).

## D22: the lift by bend angle

Measured on the classic dart at 10 m/s, by the bend of the rear corners of its wings: the normal force at 3° of angle of attack and the strips of the forward lattice.

| Bend | Before | Now |
|---|---|---|
| 0° | 0.0543 N, 36 strips | 0.0651 N, 19 strips |
| 0.2° | 0.0584 N, 54 strips | 0.0647 N, 19 strips |
| 4° | | 0.0564 N |
| 8° | | 0.0479 N |
| 12° | | 0.0402 N |
| 29° | | 0.0222 N (before D55) |
| 31° | | 0.0406 N (before D55) |

The lift of the unbent dart rose by 20 %. 12 % come from the two wing halves, which are now one wing across the keel between them; before, each half ended in a free tip at the keel. A property test bends a sheet along any line, oblique ones included, and checks that force and torque change in proportion to the bend angle from the flat sheet on, in both directions.

1. **A jump remained at 30°** until [D55](../flight/README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way). At 29° the corner was a flap of the wing, at 31° a surface of its own, tilted too far to carry vortices (table above). 30° was the angle from which a tilted surface carried no vortices before, so the sheet rule added no second number. D55 spreads both rules over 20° to 40°.

## D22: a joint across a pile

**A joint across a pile (added 2026-12-10).** The fold engine gives every flat facet one height: that of the highest pile of layers under it. A bend cuts a facet in two, and each part gets its own height. On The Champ the wing lies on the rolled-up nose, the bent corner does not, and the two are 1.6 mm apart at the bend line. The search for joints reached 1 mm or a twenty-fourth of the root of the smaller area, so it found no joint there: the corner was a surface of its own, and a bend of 0.01° moved the angle at which The Champ balances from 4.1° to 7.4° (Suzanne: from 1.8° to 0.2°). The search now reaches as far as the highest pile of the plane is thick, `(largest stack rank + 1) × thickness`, if that is more. After the change The Champ balances at 4.2°, 4.2° and 4.3° for bends of −0.01°, 0° and 0.01°. The unbent Suzanne balances at 0.1°; the 1.8° were the fault. The fold engine no longer makes this step: the parts of a bent facet share one height ([D30](../flight/README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart)). The longer reach of the search stays; steps of a paper thickness or two at a joint remain.

## D55: the scan before and after

Measured before and after, at 7 m/s and 5° of angle of attack, `cargo test --release -p paper-flight --test shaping -- --ignored scan` (`SCAN_ONLY`, `SCAN_KNOB` select):

| Preset, slider | Step | Lift before | Lift after |
|---|---|---|---|
| `classic_dart`, both wing hinges | 74° → 76° | +13 % | +5.9 % |
| `classic_dart`, both wing hinges | 104° → 106° | −21 % | −7.4 % |
| `heavy_nosed`, both wing hinges | 75° → 77° | +38 % | +11 % |
| `the_stable`, both wing hinges | 72° → 76° | +27 % | +17 % |
| `classic_dart`, both bends | 29° → 31° | +95 % | +6.0 % |
| `the_stable`, both bends | −32° → −31° | −241 % | −10 % |
| `the_basic`, both wing hinges | 30° → 31° | 0.0020 → 0.0253 N | 0.0131 → 0.0154 N |
| `classic_dart`, one wing hinge, pitch moment | 77° → 79° | −5.9e-5 → 3.2e-5 N m | 3.9e-5 → 3.3e-5 N m |

What the presets do now (`paper-cli --stiff`, 5 and 10 m/s): `heavy_nosed` has its neutral point at 46.1 % (46.2 %), balances at 6.3° (6.2°) and takes 4.3 to 8.2 m/s (4.4 to 8.2); `nakamura_lock` balances at 5.9° (5.8°); `the_champ` goes over the top above 19.5 m/s (19.6). Landings move by 0.04 m at most. No balance verdict, no class of a flight and no glide speed to 0.1 m/s changed; no preset needs a new trim. These moves come from the inset of the edge walk. One corpus flight changed its measure: `heavy_nosed` at 15 m/s ([D13](../flight/README.md#d13-validation-before-tuning), validation table).

## D11: the guard before D30

Measured 2026-12-10: the guard acts in 4 of the 264 corpus flights, all of `paired_flaps_open_together` (5 and 15 m/s thrown cleanly, 5 and 10 m/s released 3° off). These are the 4 flights whose energy rises without it. It acts for 0.9 % to 3.1 % of their time in the air and moves their landings by 0.02 m, 5.67 m, 1.07 m and 0.49 m; no other landing moves. In 20000 random throws of the corpus planes it acts in 193: in 182 the two powers add up to a gain at the start of a step, in 11 to a loss within the 2 %. Without it the energy rises in 182. Three tests hold the rule: `paired_flaps_open_together` thrown at 5 m/s and released 3° off gains no energy (without the guard it gains 3.3e-4 of its kinetic energy in one step); along a path of motions that crosses the onset of the guard the load has no step (between neighbours of 3000 steps it changes by at most 8.6e-4 of the load, half as much as at twice the distance); and the factor itself for given powers. The 2 % are needed because the powers are balanced at the start of a step and the integration over the step adds an error: with 0 %, 11 of 6000 random throws gained up to 2.5e-8 of their kinetic energy in a step.

**Measured again after D30 ([D36](../flight/README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)).** `Simulation::energy_guard` now counts the steps in which the guard acts and the smallest share of a group of loads it keeps. The guard acts in 3 of the 264 corpus flights (3 of 270 after the corpus grew; `the_guard_on_the_power_of_the_air_loads_acts_rarely_and_lightly`), all of `guides_and_folds_along_creases` (15 m/s thrown cleanly, 10 and 15 m/s released 3° off), a plane that turns over in pitch and flies tail first. It acts in 0.92 %, 1.26 % and 0.35 % of their steps and keeps at least 0.26 of a group. `paired_flaps_open_together` no longer trips it; the 4 flights above are from before D30. `tests/corpus_flights.rs` lists the 3 flights with a bound on the share of steps each, and requires that the guard keeps at least 0.2 of a group in every flight.

## D23: the text of the morning

Decided 2026-12-10. Since [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) the factor of this section is the ratio of the two stall angles, `α_s / α_s(AR)`, in place of `1 / stall_delay`; the table below has a column for it. The text of the morning follows. The shift of the last section is a fit to a plate in two-dimensional flow, which stalls near 14°. A narrow surface stalls later, by the factor `stall_delay` of [Narrow surfaces](../flight/README.md#narrow-surfaces): at 35° for an aspect ratio of 0.5. It got the full shift at the same angles all the same, so at 20° its attached force stood half a chord behind the place the lattice gives it. Measured plates show no such move. The shift now counts the angle of attack divided by the stall delay of the strip's sheet:

```text
min(3.5 · (α / stall_delay)², 0.5)          chords, α in radians
```

`stall_delay` of the text above is the ratio `α_s(AR) / α_s`; the code has no field of that name.

## D23: the centre of pressure before and after

The centre of pressure behind the leading edge, as a share of the chord (of the root chord for the delta). "Before" and "D23" are the model, from `cargo test --release -p paper-flight --test trim -- --ignored --nocapture --exact plates`; the last column is the model without any shift.

| Plate | Angle | Measured | Before | D23 | D23 with D29 | No shift |
|---|---|---|---|---|---|---|
| Rectangle, aspect ratio 1 | 5° | 0.20 (Wadlin) | 0.25 | 0.23 | 0.23 | 0.23 |
| | 10° | 0.25 (Wadlin), 0.21 (Lamar) | 0.34 | 0.28 | 0.28 | 0.26 |
| | 15° | 0.29 (Wadlin), 0.25 (Lamar) | 0.44 | 0.33 | 0.32 | 0.29 |
| | 20° | 0.33 (Wadlin), 0.29 (Lamar) | 0.55 | 0.38 | 0.35 | 0.32 |
| | 25° | 0.32 (Lamar) | 0.55 | 0.41 | 0.39 | 0.34 |
| Rectangle, aspect ratio 0.25 | 5° | 0.24 (Wadlin) | 0.27 | 0.26 | 0.26 | 0.26 |
| | 10° | 0.32 (Wadlin), 0.27 to 0.30 (Lamar, 0.2 to 0.4) | 0.37 | 0.34 | 0.33 | 0.33 |
| | 20° | 0.36 (Wadlin), 0.30 to 0.33 (Lamar) | 0.50 | 0.41 | 0.41 | 0.39 |
| Delta, aspect ratio 1, sharp edges | 2° to 20° | 0.61 falling to 0.58 (Snyder and Lamar) | 0.62 rising to 0.76 | 0.62 rising to 0.67 | 0.61 rising to 0.66 | 0.62 rising to 0.64 |

## Narrow surfaces: compared with measurements before D28 and D29

**Compared with measurements and with the free-wake lattice of note 11.** (The numbers of this paragraph and the next are from before D28 and D29; D29 has the lift of plates up to their greatest lift.) Normal force coefficient of rectangular plates against the fit of Torres and Mueller, `K_p sin α cos α + π sin² α` with their `K_p`, up to their stall angle:

| `AR` | Angles | Before 2026-12-09 (note 11) | Now |
|---|---|---|---|
| 0.5 | 2° to 30° | −15 % to −42 % | −3 % to −7 % (−23 % at 35°, where the blend has begun) |
| 1 | 2° to 20° | −14 % to −45 % | −6 % to −8 % (−15 % at 25°) |
| 2 | 2° to 10° | −9 % to −26 % | −5 % to −12 % |

The rest is the lift slope of the lattice, which is 5 % to 9 % below the measured one. A delta wing of `AR` 1 lies within 1 % of Polhamus' formula (`K_p` 1.35, `K_v` 3.2) up to 20° and 27 % below it at 30° (16 % to 42 % below before).

**What this changed.** Released 3° off, `nakamura_lock` and `the_basic` no longer swing out at 10 and 15 m/s: their noses stay within 11° and 17° of the flight direction (64° to 80° before). Which rule did it differs: with the stall angle of its wing set back to 14°, `the_basic` swings out again (nose 70° off at 10 m/s), so its narrow wing (`AR` 0.56) needs the later stall; `nakamura_lock` stays straight in the same test, so there the vortex lift decides. The wide dart of the corpus reaches 0.80, 0.76 and 0.78 of the lift that Ng et al. measured at 5°, 15° and 20° (0.69, 0.60, 0.61 before).

## Yaw and roll: a keel of constant depth, examined by shape

**A keel of constant depth, examined by shape (2026-12-10).** The question: is the negative yaw stiffness of such a keel physically right, and what does the model lack if a real plane with such a keel flies straight? Three results.

1. *Where the side force acts agrees with measurements.* A plate of 171 mm × 42 mm on edge (aspect ratio 0.25) in the model: the side force acts at 14 % of the length behind the front edge at 1° of sideslip, at 28 % at 5° and at 37 % at 10°. What moves it back is the vortex lift of the free lower edge, which the model has since 2026-12-09 ([Narrow surfaces](../flight/README.md#narrow-surfaces)). Measured on plates of aspect ratio 0.25 and 0.2: 16 % at 2°, 23 % at 4° to 5°, 27 % at 6°, 30 % at 8°, 32 % at 10°, 36 % at 20° ([Wadlin, Ramsen and Vaughan 1955, NACA Report 1246](https://ntrs.nasa.gov/api/citations/19930092248/downloads/19930092248.pdf), figure 23, towing tank), and 22 % to 25 % from 5° to 8°, 27 % at 10°, 32 % at 20° ([Lamar 1974, NASA TR R-428](https://ntrs.nasa.gov/api/citations/19740026346/downloads/19740026346.pdf), figure 17a, from the moment about the quarter chord). No source we read shows it behind 45 % below 30°. The values are our readings from scanned figures, ±0.02 to ±0.04. The plates are single plates at Reynolds numbers of 3e5 and more, not a keel of paper under a wing: **unverified** for paper planes. A centre of mass at 35 % to 54 % of the length lies behind this point, so the yaw stiffness is negative. These data do not support moving the force further back: from 5° on the model already has it further back than both plates.

2. *The shape of the keel decides the yaw stiffness.* A hand-built plane, 171 mm long and 132 mm wide, with an arrow-shaped wing, 5° of dihedral, the same weight in its nose and a keel of the same area in three shapes, released in its glide 3° off in yaw and bank:

   | Keel | Yaw stiffness, m³ | Largest bank |
   |---|---|---|
   | 42 mm deep along its whole length | −1.5e-4 | 52° |
   | 21 mm at the nose, 63 mm at the tail | +2.1e-4 | 6° |
   | Triangle, 84 mm at the tail | +6.2e-4 | 4° |

   Two keel walls that stand apart at the wings change little: 10° apart −2.2e-4 and 32° of bank, 30° apart −1.4e-4 and 28°.

3. *The angle of attack decides whether the plane with the keel of constant depth rolls off.* A sideslip also rolls the plane, and at an angle of attack this roll takes the sideslip out again (the [sideslip stiffness](../flight/README.md#handling-values)). The same plane with the keel of constant depth and a flap of 25 mm along its trailing edge:

   | Flap bent up | Balances at | Glides at | Sideslip stiffness, m³ | Largest bank |
   |---|---|---|---|---|
   | 0° | 4.9° | 5.9 m/s | −0.3e-4 | 52° |
   | 3° | 9.1° | 4.5 m/s | +1.9e-4 | 26° |
   | 6° | 11.7° | 4.0 m/s | +3.7e-4 | 13° |
   | 9° | 13.7° | 3.8 m/s | +5.2e-4 | 11° |

   The yaw stiffness is −1.5e-4 in every row. With 15° of dihedral the bank stays at 26° at 5.9° of angle of attack and at 13° at 10.1°; without dihedral it reaches 47°, 32° and 27° at 4.5°, 8.7° and 11.2°. In the model the border lies near 7° to 9° of angle of attack.

**The Stable.** Fold'N Fly names this plane for its stability ([its page](https://www.foldnfly.com/2.html), read 2026-12-10). The preset has its keel of constant depth of 42 mm and rolls off at every speed when released 3° off (known limit 8); 15° of dihedral alone do not change that. The cause is result 3. The preset balances at 1.3° and glides at 11.0 m/s, 37° below the horizon: it flies as a dart, and thrown at 5 m/s it lands after 4.2 m and 0.9 s. The real plane does not fly so. Fold'N Fly measured 5.5 m in 2.5 s for it and 12.5 m in 1.4 s for its [Basic Dart](https://www.foldnfly.com/1.html) ("Average Distance Thrown by a 10yr old", "Average Time Aloft"): it covers the ground at a quarter of the dart's speed. The page also says: "If it has a tendency to flip upside down during flight, bend the wings so they make a Y shape", and "If you slightly bend up some flaps at the rear edge, you can get it to do flips and tricks."

With both in the model (15° of dihedral; on each wing a triangle from the wing fold to 30 mm at the tip, bent up by 12° to 16°, in place of the corner of 40 mm × 15 mm bent by 2°) the plane balances at 9.5° to 10.9°, glides at 4.9 to 4.6 m/s and takes throws of 3.0 to 6.8 m/s. Released 3° off at 5 m/s it banks by 26° to 20°, its sideslip stays at 3° to 4°, and it lands after 5.3 m (5.4 to 5.5 m thrown cleanly). With that bend and the 5° of dihedral of the preset the bank reaches 41° to 45°. At 10 m/s this plane is thrown above its speeds and does not fly straight.

So we found no force that the model lacks for such a keel and that a source supports. What the preset lacks is the trim of the real plane. We did not change the model and added no rule against the divergence. Open: the triangle has to be bent by 12° or more, which is more than "slightly"; and the plane then still glides at twice the speed that Fold'N Fly's numbers suggest. Two things in the model may add to that: the lift of folded planes is low (known limit 5), and the limit on how far the air follows a kink ([D22](../flight/README.md#d22-paper-that-goes-on-across-a-line-is-one-surface)) rests on data for airfoils. Real darts also fly with their keel halves slightly open, and we found no measurement of the side force on a keel of a paper plane (note 06). Ng et al. (2009) name "stability in the yaw axis" as a use of the centre fold of their dart, without a measurement. The preset file is unchanged; the corpus plane `dart_keel_parallel` keeps the shape under test.

## D17: step 1 as planned on 2026-12-09

- Planned, not built: the fold screen shows the report while shaping, for example "this wing sags 12 mm". Today the throw screen marks the speed from which the plane "can fold up", and `paper-cli` prints the report.
- In flight, a plane whose load passes the load limit folds up: the flight ends with the result "folded up in the air". This is the simple stand-in for what step 2 simulates. [D21](../flight/README.md#d21-folded-up-in-the-air) says when exactly the flight ends.

## D17: step 2 as planned on 2026-12-09

The design of this step is on its own page: [flexible-plane.md](../flight/flexible-plane.md) (D46 to D49, 2026-12-10; D60 to D62 after FX3; D68 to D70 after FX4). Measurements on a real dart and the owner's steps for them are on [measurements.md](../flight/measurements.md) (D84, D85). It is built: `Simulation::flexible` flies a plane whose paper bends ([the crate README](../../crates/paper-flight/README.md#the-flexible-plane-flight)); the app does not use it yet. It keeps the mesh below but does not integrate it in flight: the mesh is solved once per plane for its bending patterns, and the flight carries at most 8 shape coordinates beside the rigid body. The classic dart thrown at 20 m/s turns its wings by 20°, as step 1 says. The paragraphs below are the plan as it stood before that design.

The plane becomes a mesh of springs, the bar-and-hinge model that Origami Simulator uses for folding ([research](../research/03-folding.md#physical-fold-simulation)):

- The panels are split into triangles. Corners are points with mass.
- Every edge is a stiff bar that keeps its length.
- Every pair of neighbouring triangles is joined by a bending spring. Inside a panel the spring wants the paper flat and has the bending stiffness of the sheet. Across a fold line it has the stiffness and rest angle of the crease.
- Layers that lie on each other share their points, with one set of springs per layer.
- The air forces of the strips act on the points.

One model then covers bending panels, flexing wings, the keel as a beam and a fuselage that gapes open. It replaces the earlier plan of springs at the fold lines only ([folding: crease springs](../folding/README.md#crease-springs)).

The difficulty is numerical. Paper is light and stiff, so the mesh vibrates at high frequencies, and an explicit integrator would need steps far below the 0.5 ms of [D12](../flight/README.md#d12-fixed-step-integration). Two ways out, to be decided when the step starts: an implicit integrator for the mesh, or keeping the rigid-body motion and solving only the slowly changing shape as an equilibrium at each step.

Checks: a strip of paper fixed at one end sags as the beam formula predicts. For a stiff plane, step 2 gives the same flight as the rigid body. The sag that step 1 reports matches the sag step 2 computes.

## D21: the rule of `CheckedFlight`

Decided 2026-12-10. This is the "in flight" half of [step 1 of D17](../flight/README.md#step-1-stiffness-check). For the throw screen, [D68](../flight/flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) (FX4) replaces this rule by the fold rule of the flexible plane, with and without bending, once the bending switch is built; `CheckedFlight` stays for the report, the command line and the corpus.

A flight with the stiffness check ends when the air folds the plane up. `CheckedFlight` (and `simulate_with_structure`, which records one) flies the rigid body of [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) and asks the `Structure` of the plane, built once per plane, what the air loads of the moment do to each member.

**The rule.** The flight ends when one member has been in the state `FoldsUp` at every check for `FOLD_TIME` = 0.04 s without a break. The ending is `Ending::FoldedUp` with the time, the position, the member and the load factor (air force over weight). Nothing else ends a flight early:

- A member that folds up for a shorter time is recorded as a `Strain`: the first check at which a member folds up under the load of the moment. The flight goes on. The report lists it as an event. Changed 2026-12-10 ([D26](../flight/README.md#d26-the-report-names-the-cause)): a member whose state is `Undecided` (it folds with loose layers and holds with glued ones) is no strain any more. Such a state was recorded at twice the weight of a plane, in throws the plane takes.
- A landing in the same step has priority.
- Until the ending the plane flies exactly as a stiff one. What the folded paper does afterwards is not simulated.


**How often.** One check costs 17 to 34 µs, a physics step 32 to 80 µs (release build, the presets): 0.4 to 0.5 of a step, 0.9 for the plane with the most members (70). The flight checks at release and after every tenth step, 5 ms apart. That is an eighth of `FOLD_TIME` and short against the 15 ms of a release, and it adds about 5 % to the cost of a flight (9 % at most). A test must not depend on the clock, so these numbers are measured by hand and not asserted.

**What it does to hard throws of the presets**, measured 2026-12-10 after D23 and with the trimmed presets, with throws 10° upward, the nose 5° above the path, in steps of 0.5 m/s up to 40 m/s:

| Preset | Speeds it takes ([D24](../flight/README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)) | First strain at | With a load of | Folds up from |
|---|---|---|---|---|
| `classic_dart` | none (nose-heavy) | 29.5 m/s | 20 times its weight | never |
| `front_four` | 2.1 to 3.3 m/s | 28 m/s | 38 | 39.5 m/s |
| `heavy_nosed` | 4.2 to 7.9 m/s | 19 m/s | 7.6 | 19.5 m/s |
| `nakamura_lock` | 4.0 to 8.0 m/s | 19 m/s | 11 | 28.5 m/s |
| `suzanne` | 5.5 to 10.1 m/s | 25.5 m/s | 12 | 32 m/s |
| `the_basic` | none (swings too far) | 13 m/s | 6.1 | 13.5 m/s |
| `the_champ` | 2.8 to 5.8 m/s | 12 m/s | 6.2 | 22 m/s |
| `the_stable` | 4.3 to 8.0 m/s | 19 m/s | 8.0 | 20 m/s |

Every preset but the classic dart now folds up somewhere below 40 m/s, where before only The Basic did. A plane that is trimmed to glide keeps its wings loaded: it balances at 5° to 13°, so released with the nose 5° up it does not turn into the wind as a dart does. Each folds up at 2.4 times its fastest speed or more (The Basic at 4 times the speed at which its lift carries it); Fold'N Fly asks for "a gentle toss, not a hard throw" for The Basic, and a student's video analysis found it at 5.6 to 6.1 m/s in a gym ([note 08](../research/08-planes-and-throws.md)). A test holds that the check ends no flight of a preset that is thrown within its speeds, and another that a throw of 8 m/s strains no preset.

The record throws of note 08 are out of reach of the trimmed presets ([The trim of the presets](../flight/README.md#the-trim-of-the-presets)): The Champ thrown at 27 m/s and 80° upward folds up after 0.04 s if its nose is 5° above the path (31 times its weight at release) and is strained with 11 times its weight if the nose is 2° above it. The classic dart at 30 m/s and 40° is strained with 21 times its weight and holds.

Of the 216 flights of the other corpus programs (5, 10 and 15 m/s, clean and 3° off), 77 fold up, 17 of them at 5 m/s (63 and 11 before D23: more of these shapes now stay at a large angle of attack). These are sheets folded once or twice, accordions and half-open folds: shapes with a wide flap of one layer and nothing that stiffens it. Note 08 quotes 5 m/s as the hand launch above which the wings of soft paper deform much, so this is right in kind.

Limits: the load is the static load of the moment and the time is one number for every member, although a longer flap is slower; the check knows no buckling ([assumptions in the crate README](../../crates/paper-flight/README.md#assumptions)); a plane that is strained but does not fold flies on unchanged, although real wings would bend up and change the flight. Step 2 of D17 replaces all of this.

## Known limit 5 before D29

Known limit 5 of [D13](../flight/README.md#d13-validation-before-tuning) read so on 2026-12-10, with numbers from before D22 and D29: the wide dart of the corpus had a lift coefficient of 0.14, 0.51, 0.69 and 0.70 at 5°, 15°, 20° and 36°, after D22 0.16, 0.56 and 0.74 at 5°, 15° and 20°. The model's dart stalled near 25°. Its best lift-to-drag ratio was 4.1 at 8°, that of the published dart 3.3 at 10°.

## Known limit 9 before D29

From known limit 9 of [D13](../flight/README.md#d13-validation-before-tuning), measured before D29: the presets glide at 4.0 to 7.2 m/s when trimmed as their sources describe (`front_four` and `the_basic`: 2.6 and 3.1 m/s). Fold'N Fly's times for its planes need about half of that: 5.5 m in 2.5 s for The Stable. To glide at 3 m/s The Stable needs a lift coefficient of 0.6; the model's Stable had that only at 16° (it stalled at 22.5°), where its glide ratio had fallen to 3. Ng et al. measured a greatest lift coefficient of 1.35 at 36° on their dart (1.36 near 37° by [research 14](../research/14-dart-aerodynamics.md)); the model's wide dart reached 0.70. The time in the air of the presets stayed 20 % to 25 % short of the sources at the throw speeds of a child.

## The trim of the presets: before and after

**Before and after.** "Before" is the state of 2026-12-10 in the morning: the model without D23 and D24, the presets with corner bends only. The throws are those of the corpus test, 10° upward; "3° off" is the same throw released with 3° of yaw and of bank.

| Preset | Balances at | Glide speed, glide ratio | 5 m/s lands after | 10 m/s lands after | 3° off at 5 m/s: bank, beside | Speeds it takes |
|---|---|---|---|---|---|---|
| `classic_dart` | 2.4° → 2.4° | 10.0 m/s, 1.4 → 9.8 m/s, 1.5 | 4.5 m, 1.0 s → 4.6 m, 1.0 s | 11.5 m, 1.7 s → 11.7 m, 1.8 s | 7°, 0.1 m → 7°, 0.2 m | 6.8 to 14.8 → none (nose-heavy) |
| `front_four` | 8.6° → 13.3° | 3.4 m/s, 4.1 → 2.6 m/s, 3.4 | 9.6 m, 3.1 s → 6.7 m, 2.8 s (two stalls) | 16.3 m, 5.5 s (tumbled) → 2.0 m, 2.0 s (looped) | 21°, 1.4 m → 45°, 2.2 m | 2.1 to 4.6 → 2.1 to 3.3 |
| `heavy_nosed` | 2.4° → 6.5° | 8.8 m/s, 2.1 → 5.6 m/s, 3.3 | 4.5 m, 1.0 s → 5.7 m, 1.3 s | 12.8 m, 1.9 s → 10.7 m, 2.4 s | 22°, 0.1 m → 21°, 0.3 m | 5.7 to 12.4 → 4.2 to 7.9 |
| `nakamura_lock` | 4.6° → 5.5° | 6.1 m/s, 3.1 → 5.5 m/s, 3.3 | 5.5 m, 1.3 s → 6.0 m, 1.5 s | 11.8 m, 2.5 s → 11.2 m, 2.5 s | 11°, 0.2 m → 11°, 0.3 m | 3.9 to 8.3 → 4.0 to 8.0 |
| `suzanne` | 1.7° → 5.1° | 12.6 m/s, 1.3 → 7.2 m/s, 3.0 | 4.4 m, 1.0 s → 5.1 m, 1.1 s | 12.2 m, 1.6 s → 13.3 m, 2.4 s | 4°, 0.1 m → 5°, 0.2 m | 8.7 to 18.9 → 5.5 to 10.1 |
| `the_basic` | 10.6° → 12.8° | 3.7 m/s, 3.1 → 3.1 m/s, 3.0 | 6.1 m, 1.9 s → 5.4 m, 1.9 s | the wall behind the thrower → 4.2 m, 0.7 s (dived) | 34°, 1.6 m → 34°, 1.5 m | 2.3 to 5.0 → none (swings too far) |
| `the_champ` | 5.6° → 6.9° | 4.6 m/s, 4.0 → 4.0 m/s, 4.1 | 6.8 m, 1.8 s → 7.0 m, 2.0 s | 10.7 m, 2.6 s → 9.3 m, 2.5 s (both stalled once) | 13°, 0.5 m → 14°, 0.6 m | 2.9 to 6.2 → 2.8 to 5.8 |
| `the_stable` | 1.3° → 6.1° | 11.0 m/s, 1.3 → 5.7 m/s, 3.2 | 4.2 m, 0.9 s → 5.5 m, 1.3 s | 10.9 m, 1.5 s → 10.5 m, 2.4 s | 52°, 0.6 m → 44°, 0.4 m | 7.6 to 16.5 → 4.3 to 8.0 |

`front_four` and `the_basic` changed without a new bend (`front_four`) or beyond it: with D23 their lift acts further forward at their large angles, so they balance at larger angles and fly slower. The table after D28 and D29 is in [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), the three bends that were set anew after it in [D30](../flight/README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart).

## The trim of the presets: the flights of the sources before D28 and D29

**Against the flights of the sources.** (Measured before D28 and D29; D29 has the same table after them.) Fold'N Fly gives a distance and a time per plane, "thrown by a 10yr old"; the method is not stated. A child throws at 3 to 8 m/s ([note 08](../research/08-planes-and-throws.md)). The throw that comes closest, from 1.3 m, found by `fit` of the trim tool over speeds of 3 to 12 m/s and elevations of −10° to 60°:

| Preset | Source | Nearest throw up to 8 m/s | Nearest throw up to 12 m/s |
|---|---|---|---|
| `heavy_nosed` | 7.4 m, 2.4 s | 8 m/s, 20° up: 7.7 m, 1.9 s | 12 m/s, 20° up: 7.3 m, 2.4 s |
| `the_stable` | 5.5 m, 2.5 s | 8 m/s, 30° up: 6.4 m, 1.9 s | 12 m/s, 40° up: 5.8 m, 2.5 s, with a loop |
| `classic_dart` | 12.5 m, 1.4 s | 8 m/s, 20° up: 8.2 m, 1.5 s | 12 m/s, level: 12.8 m, 1.5 s |
| `the_basic` | 2.6 m, 4.0 s | 8 m/s, 50° up: 2.2 m, 1.9 s, stalled | none comes closer |

Read: the distances fit at a child's hardest throw for the two gliders. The times are 20 % to 25 % short there and fit at 12 m/s, where The Stable loops as its page says. The dart's 12.5 m in 1.4 s is a mean speed of 8.9 m/s over the ground, so its throw was faster than 8 m/s whoever threw it; at 12 m/s the model lands within 0.3 m and 0.1 s. The 4 s of The Basic are out of reach: no throw of the model's Basic stays up longer than about 2 s from 1.3 m. Wooster (Miller 2021, video analysis in a gym) found speeds in flight of 4.7 to 6.6 m/s for The Basic, 8.4 to 9.5 m/s for the Basic Dart and 5.4 to 6.8 m/s for The Stable. The model's glide speeds are 3.1, 9.8 and 5.7 m/s.

## What the model can reach: best glide before D28 and D29

**Best glide of each preset at any trim.** (Measured before D28 and D29. After them a sweep of wedges bent by 0° to 20° gives best glide ratios of 2.95, 3.05, 3.33, 3.52, 3.31, 2.98, 4.07 and 3.24 in the order of the rows, and D29 has the drag budget.) The trim tool bent wedges of 20 and 40 mm by −9° to 15°:

| Preset | Best glide ratio | at | Least sink | at |
|---|---|---|---|---|
| `classic_dart` | 2.9 | 5.0 m/s (40 mm, 10°) | 1.5 m/s | 4.4 m/s |
| `front_four` | 3.4 | 2.6 m/s (as folded) | 0.73 m/s | 2.6 m/s |
| `heavy_nosed` | 3.4 | 5.6 m/s (40 mm, 6°) | 1.4 m/s | 4.5 m/s |
| `nakamura_lock` | 3.5 | 4.9 m/s (20 mm, 8°) | 1.2 m/s | 3.8 m/s |
| `suzanne` | 3.3 | 5.9 m/s (40 mm, 8°) | 1.5 m/s | 4.9 m/s |
| `the_basic` | 3.3 | 3.8 m/s (40 mm, −9°) | 0.95 m/s | 2.8 m/s |
| `the_champ` | 4.3 | 4.1 m/s (40 mm, 2°) | 0.84 m/s | 3.2 m/s |
| `the_stable` | 3.2 | 5.6 m/s (20 mm, 8°) | 1.5 m/s | 4.6 m/s |

## The corpus, read: what moved after D26

What moved against the reading before (28 and 32 glides, no dive of a preset, 48 tumbles of the others), and why:

- **38 glides became dives.** Most are throws of the darts of the corpus, `classic_dart` among them: planes that are nose-heavy by the new verdict, take no speed, and arrive 30° to 45° below the horizon. Before, the report called such a flight a glide and gave no tip; now it says "dived" and "bend the trailing edge up" ([D26](../flight/README.md#d26-the-report-names-the-cause)).
- **12 flights that ended at a wall are named after what the plane did** (8 tumbles, 2 roll-overs, a loop, a stall). 2 more are now dives of `the_basic`, which no longer turns back over the thrower. One `HitWall` is left.

- **34 more tumbles of the other planes.** 8 are the wall flights above; of the rest most were stalls before (20). These are accordions, sheets folded once or twice and half-open folds. With D23 the lift of a narrow surface at a large angle acts further forward, so less holds the nose down once such a shape has reared up. We have no measurement that says which is right for these shapes; the tumbling plates of the [validation table](../flight/README.md#d13-validation-before-tuning) are wide and fly as before. Open.

## D26: the classic dart at 27 m/s, with the bend of 1 mm

**The classic dart at 27 m/s** (with its bend of 1 mm; since D29 it has a bend of 2.1 mm, is balanced and takes 6.0 to 8.7 m/s) still reads "dived", with the tip to bend the trailing edge up, after 27.6 m. Both are right by the rules: it arrives 50° below the horizon, and its glide at trim is 34° steep, so the plane is nose-heavy. It has no speed band any more and so no promise of a loop. The class names how the flight ended, not how far it went; the distance stands beside it. Blackburn gives the same advice for pointed darts ("a tiny amount of up elevator").

## D29: what moved in the tests

**What moved in the tests.** One validation bound: the tumbling plate without the lift from turning sinks at 0.66 of its speed scale (0.72 before), below the bound of 0.70 that the test had. That bound was the upper end of Andersen's measured range, not a measurement of a plate without that lift. The test now asks what the source says, that the lift from turning carries the plate: without it the plate sinks at least half again as fast (0.66 against 0.38). The plate of aspect ratio 3 of the other validation rows keeps its lift 5° longer and its centre of pressure moves back later, so it balances at 12° in place of 9° and glides at 1.7 m/s with a ratio of 3.6 (2.0 m/s and 4.1 before); all its rows pass with their bounds. The bound on the lift of the wide dart rose from three quarters to five sixths.

## D29: the presets before and after

**The presets after D28 and D29.** "Before" is the state of the morning (the table in [The trim of the presets](../flight/README.md#the-trim-of-the-presets)). Throws as there: 10° upward, from 1.8 m.

| Preset | Balances at | Glide speed, glide ratio | 5 m/s lands after | 10 m/s lands after | 3° off at 5 m/s: bank, beside | Speeds it takes | Bank after a release error |
|---|---|---|---|---|---|---|---|
| `classic_dart` | 2.4° → 5.0° | 9.8 m/s, 1.5 → 7.0 m/s, 2.5 | 4.6 m, 1.0 s → 5.2 m, 1.2 s | 11.7 m, 1.8 s → 12.4 m, 2.3 s | 7°, 0.2 m → 7°, 0.2 m | none → 6.0 to 8.7 | 3° → 5° |
| `front_four` | 13.3° → 15.4° | 2.6 m/s, 3.4 → 2.4 m/s, 3.1 | 6.7 m, 2.8 s → 5.9 m, 2.7 s | 2.0 m, 2.0 s (looped) → the wall behind the thrower, 2.2 s | 45°, 2.2 m → 12°, 3.3 m | 2.1 to 3.3 → 2.2 to 2.7 | 16° → 7° |
| `heavy_nosed` | 6.5° → 6.3° | 5.6 m/s, 3.3 → 5.8 m/s, 3.2 | 5.7 m, 1.3 s → 5.6 m, 1.3 s | 10.7 m, 2.4 s → 11.0 m, 2.4 s | 21°, 0.3 m → 23°, 0.2 m | 4.2 to 7.9 → 4.4 to 8.2 | 30° → 30° |
| `nakamura_lock` | 5.5° → 6.0° | 5.5 m/s, 3.3 → 5.2 m/s, 3.4 | 6.0 m, 1.5 s → 6.2 m, 1.6 s | 11.2 m, 2.5 s → 10.7 m, 2.5 s | 11°, 0.3 m → 11°, 0.4 m | 4.0 to 8.0 → 3.7 to 7.5 | 13° → 13° |
| `suzanne` | 5.1° → 5.4° | 7.2 m/s, 3.0 → 6.9 m/s, 3.1 | 5.1 m, 1.1 s → 5.2 m, 1.2 s | 13.3 m, 2.4 s → 13.1 m, 2.4 s | 5°, 0.2 m → 4°, 0.2 m | 5.5 to 10.1 → 5.2 to 9.8 | 4° → 3° |
| `the_basic` | 12.8° → 13.2° | 3.1 m/s, 3.0 → 3.0 m/s, 3.0 | 5.4 m, 1.9 s → 5.2 m, 1.9 s | 4.2 m, 0.7 s (dived) → the same | 34°, 1.5 m → 36°, 1.6 m | none → none | 30° → 30° |
| `the_champ` | 6.9° → 6.1° | 4.0 m/s, 4.1 → 4.3 m/s, 4.1 | 7.0 m, 2.0 s → 7.0 m, 2.0 s | 9.3 m, 2.5 s → 11.0 m, 2.7 s | 14°, 0.6 m → 13°, 0.6 m | 2.8 to 5.8 → 2.9 to 6.3 | 15° → 17° |
| `the_stable` | 6.1° → 6.4° | 5.7 m/s, 3.2 → 5.5 m/s, 3.2 | 5.5 m, 1.3 s → 5.7 m, 1.3 s | 10.5 m, 2.4 s → 10.2 m, 2.4 s | 44°, 0.4 m → 43°, 0.4 m | 4.3 to 8.0 → 4.1 to 7.8 | 30° → 30° |

A bank of 30° means "30° or more". Only the classic dart has a new bend; the other rows moved with the model. The rows of `nakamura_lock`, `suzanne` and `the_champ` have moved once more since: [D30](../flight/README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart). The budget table above has their rows as they are after it.

## D29: the corpus planes that tumble more since D23

**The corpus planes that tumble more since D23.** Of the 216 flights of the other corpus planes 48 tumbled before D23, 82 after it and 77 now. Five planes that tumble in all six flights now (1, 1, 3, 3 and 4 of six before D23, in the order of the table), with their centre of mass and neutral point as shares of the length behind the nose (`tests/handling.rs`):

| Plane | What it is | Centre of mass | Neutral point | Balances at | Right? |
|---|---|---|---|---|---|
| `half_vertical_opened_flat`, `fold_and_unfold_back` | The flat sheet | 50.0 % | 16.6 % | nowhere: tail-heavy | Yes. A flat plate balanced at mid-chord tumbles (Li et al.; validation table) |
| `accordion_6` | A flat wing with six pleats of 10 mm at its leading edge | 39.8 % | 18.5 % | 27°, 5° below its stall, 1.2 m/s | In kind. Thrown at 5 to 15 m/s, 4 to 13 times its glide speed, it rears up and goes over |
| `line_beside_corners` | Corners to the centre, top folded down, no keel | 38.8 % | 19.1 % | 24°, 1.3 m/s | The same |
| `glider_layered_leading_edge` | A straight wing with a leading edge rolled three times and a keel of 15 mm | 40.8 % | 17.1 % | 32°, 3° below its stall | The same. A straight wing balanced at 41 % of its chord is tail-heavy |

All five have their centre of mass 20 % to 33 % of the length behind the neutral point. Before D23 the centre of pressure of the model moved half a chord back by 20°, which held such sheets in a glide; measured plates do not show that move (D23). We have no flight of a real sheet of these shapes to compare with.

## D30: the three presets with and without the step

Planes without bends are the same as before, and so are the polars of the unbent presets. Three presets have a bend line across the edge of a pile: `nakamura_lock`, `suzanne` and `the_champ`. Their bent rear had stood a step off the wing, and in the flight model that worked like a larger bend. This is measured; by which way the step entered the model was not traced (the step itself is taken out when the sheet is laid flat, [D22](../flight/README.md#d22-paper-that-goes-on-across-a-line-is-one-surface)). With the fix and the old angles they balance 1.6° to 3.3° lower and fly faster and steeper:

| Preset | Bend | Balances at | Glide speed, glide ratio | Speeds it takes |
|---|---|---|---|---|
| `nakamura_lock` | corners, 2°, with the step | 6.0° | 5.2 m/s, 3.4 | 3.7 to 7.5 m/s |
| | corners, 2°, without it | 2.7° | 7.8 m/s, 2.4 | 6.6 to 10.4 |
| | corners, 10° (now) | 5.8° | 5.4 m/s, 3.4 | 3.8 to 7.8 |
| `suzanne` | wedge, 4°, with the step | 5.4° | 6.9 m/s, 3.1 | 5.2 to 9.8 |
| | wedge, 4°, without it | 3.6° | 8.6 m/s, 2.6 | 7.0 to 11.6 |
| | wedge, 8° (now) | 5.2° | 7.2 m/s, 3.1 | 5.4 to 10.2 |
| `the_champ` | corners, 2°, with the step | 6.1° | 4.3 m/s, 4.1 | 2.9 to 6.3 |
| | corners, 2°, without it | 4.5° | 5.1 m/s, 4.0 | 3.2 to 8.0 |
| | corners, 6° (now) | 6.3° | 4.3 m/s, 4.2 | 2.9 to 6.3 |

## D30: the same throws before and after

The same throws as in the table of D29, 10° upward from 1.8 m:

| Preset | 5 m/s lands after | 10 m/s lands after | 3° off at 5 m/s: bank, beside | Bank after a release error |
|---|---|---|---|---|
| `nakamura_lock` | 6.2 m, 1.6 s → 6.1 m, 1.5 s | 10.7 m, 2.5 s → 10.8 m, 2.5 s | 11°, 0.4 m → 11°, 0.3 m | 13° → 14° |
| `suzanne` | 5.2 m, 1.2 s → 5.1 m, 1.1 s | 13.1 m, 2.4 s → 13.6 m, 2.4 s | 4°, 0.2 m → 4°, 0.2 m | 3° → 3° |
| `the_champ` | 7.0 m, 2.0 s → 7.1 m, 2.0 s | 11.0 m, 2.7 s → 9.9 m, 2.6 s | 13°, 0.6 m → 14°, 0.6 m | 17° → 17° |

The other five presets keep their numbers but `heavy_nosed`, which balances 0.1° lower (6.2°). Three flights left the lists of `tests/corpus_flights.rs`, none joined them: `heavy_nosed` at 15 m/s keeps its nose within 30° of its path (23°; 35° before), and `nakamura_lock` at 15 m/s and `the_champ` at 10 m/s, released 3° off, land near the line (0.2 m beside it after 8.4 m, 1.4 m after 11.9 m).
