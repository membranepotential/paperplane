# Research: flight modes of a plate by its centre of mass (Li, Goodwill, Wang and Ristroph)

*Read on 2026-12-11 from the copy the owner downloaded (with the rights holders' permission, per the owner), in full, as text and as page images, together with a SIAM News article by two of the authors. Page 02 had summarised the journal paper from its web version on 2026-12-09; this page reads the full paper and adds the experiment, the mode map in numbers, the complete model and a comparison with ours. Nothing of the papers is copied here: the findings are in my own words, the tables of figure readings are mine with their reading error, and the model equations are written in our notation with the source's equation numbers. **My conclusion** marks my reasoning; **unverified** marks what I could not check in a source.*

Back to the [docs index](../README.md).

Used by: [aerodynamics](02-aerodynamics.md#why-a-flat-sheet-can-fly-stably), [aerodynamic data](06-aerodynamic-data.md#is-there-a-better-model-than-li-et-al), [dart aerodynamics](14-dart-aerodynamics.md), [flight: validation](../flight/README.md#d13-validation-before-tuning), [flight model: the centre of pressure](../flight/model.md#the-centre-of-pressure-and-how-it-moves).

## Outcome

Li and others move the centre of mass of a thin flat plate along its chord and find five flight modes in a fixed order: fluttering, progressive fluttering, bounding, gliding and diving. In water the plate glides only while its centre of mass lies 0.22 to 0.29 chords ahead of mid-chord (21 % to 28 % of the chord behind the leading edge), glides best near the quarter chord with a glide ratio of about 3.1 (3.6 in their simulation), and dives edgewise beyond 0.29. Their quasi-steady model reproduces the map; its core is a centre of pressure that moves from 0.30 chords ahead of mid-chord at 0° to about 0.12 at 15°, measured with a torsion balance, and the decision to drop the added-mass torque, which otherwise puts the glide band off the plate. Our model already uses their stall blend, their constants 14°, 6°, 3.5 and 0.2 and their idea of a moving centre of pressure; run on their own paper-plane plate (5 cm × 15 cm) it reproduces the order of the modes, dives from 0.277 (theirs 0.29 to 0.30), glides from 0.169 (theirs 0.22) and glides better (4.7 against 3.1 to 3.6). A flat A4 sheet released level tumbles in our model, while their own argument, the ratio of the sheet's inertia to that of the air, puts an A4 sheet (`I*` 0.19 to 0.26) beside their fluttering plates in water (`I*` about 0.2): the model has all of their terms, but three of them are smaller, and which of them decides is open. Their model is two-dimensional and has nothing for sweep, folds, dihedral or a low aspect ratio, so it cannot replace ours; it is the two-dimensional limit our strips should reproduce.

## Terms

- **Chord `ℓ`:** the plate's length in the direction of flight. **Mid-chord** is its middle (the paper calls it the centre of volume, CoV).
- **`ℓ_CM`, `ℓ_CE`, `ℓ_CP`:** distances of the centre of mass, the centre of equilibrium and the centre of pressure **ahead of mid-chord**, as fractions of the chord. 0.25 is the quarter chord (a quarter of the chord behind the leading edge); 0.5 is the leading edge. The page uses this measure throughout, as the paper does; "% behind the leading edge" is `50 % − ℓ`.
- **Centre of equilibrium (CoE):** the point about which weight and buoyancy balance; `ℓ_CE = ℓ_CM · W / (W − B)`. In air it equals the centre of mass; in water it lies further out.
- **Fluttering:** the plate swings back and forth like a falling leaf and does not turn over. **Progressive fluttering:** the forward swing is longer than the backward one, so the plate drifts forward. **Bounding:** forward glides broken by soft stalls, no backward swing. **Tumbling:** the plate turns over end over end while it drifts. **Diving:** the plate falls edge first.
- **`I*`:** the plate's moment of inertia over that of the air it moves, `32 I / (π ρ ℓ⁴)` per span. Large for heavy plates (tumbling), small for light ones (fluttering).
- **Glide ratio `G`:** horizontal distance over height lost.

## The source

H. Li, T. Goodwill, Z. J. Wang and L. Ristroph, "Centre of mass location, flight modes, stability and dynamic modelling of gliders", *Journal of Fluid Mechanics* 937, A6, 2022, 26 pages. DOI 10.1017/jfm.2022.89. Open access (CC BY 4.0).

## The experiments

**1. Paper planes in air (Figure 1, p. 3).** Rectangles of copy paper, span 15 cm, chord 5 cm (6 in × 2 in), weighted with thin copper tape along the leading edge, with side fins folded up. Filmed at high speed. Centre of mass 0 tumbles, 0.08 tumbles, 0.14 swoops and bounds, 0.24 glides, 0.31 dives (measured from mid-chord). The sheets did not bend visibly in flight, per the authors.

**2. Plates in water (section 2, Figures 2 and 3).** 17 flyers laser-cut from acrylic, identical but for the place of two 1 g lead weights set into two side fins:

| Part | Size |
|---|---|
| Plate | span 20.3 cm, chord 2.54 cm, thickness 0.15 cm (thickness 6 % of the chord) |
| Fins | 6.4 cm long, 1.27 cm wide, 0.15 cm thick, one at each end |
| Weights | 2 × 1 g of lead, 17 places 1.6 mm apart from mid-chord to 2.54 cm forward (beyond the plate's edge; the fins reach that far) |
| Densities | water 1.00, acrylic 1.18, lead 11.34 g/cm³ |

Each flyer slides from rest down a ramp about 20° below the horizon into a tank 122 × 33 × 51 cm and is filmed at 30 frames per second; two markers on a fin give position and angle. Speeds 5 to 50 cm/s, Reynolds number `U ℓ / ν` 10³ to 10⁴. Repeated trials gave the same mode for each flyer.

**3. Torque on plates held in a water tunnel (section 3, Figures 4 to 6).** Stainless-steel plates 15 × 2.5 × 0.076 cm nearly spanning the 15 × 15 cm test section, so the flow is close to two-dimensional. A torsion spring with a laser lever measures the torque about a pivot; a dashpot damps the shedding. Nine plates with the pivot at 0 to 0.65 ahead of mid-chord, swept through 0° to 180°, flow 7 to 15 cm/s, Reynolds number 2000 to 4000. The torque about pivot `p` is linear in `p`: `C_τ(p, α) = C_τ0(α) − (p/ℓ) C_F(α)` (their Eq. 3.3). A line per angle gives the normal force `C_F` (slope) and the torque about mid-chord `C_τ0` (intercept); the centre of pressure is `C_τ0 / C_F` (Eq. 3.5). This method sees only pressure, not friction.

**Measured, read from Figure 5 (±0.03 in force, ±0.01 in the centre):**

| α | 0° | 5° | 12° | 18° | 30° | 45° | 60° | 75° | 90° |
|---|---|---|---|---|---|---|---|---|---|
| Normal force `C_F` | 0 | 0.45 | 0.88 (peak) | 0.83 (dip) | 1.00 | 1.25 | 1.55 | 1.80 | 1.90 |
| Lift `C_L` | 0 | 0.45 | 0.85 (peak) | 0.78 | 0.87 | 0.95 | 0.78 | 0.47 | 0 |
| Centre of pressure `ℓ_CP` | 0.30 | 0.27 | 0.16 | 0.13 | 0.13 | 0.10 | 0.07 | 0.035 | 0 |

The centre falls from 0.30 to about 0.13 between 0° and 15°, rises slightly to 0.135 near 27°, and falls on a straight line to mid-chord at 90°.

**Static equilibria (Figure 6).** With the pivot at mid-chord the plate balances only broadside (90°). As the pivot moves forward, the stable angle falls; at `p/ℓ` ≈ 0.3 it reaches 0°, and from there on the plate balances edgewise: the edgewise posture changes from unstable to stable at 0.3. Between, every pivot has a stable angle where `ℓ_CP(α) = p`, with one weakly unstable stretch near 0.13. The curve of these angles is the inverse of the centre-of-pressure curve.

## The mode map in numbers

Read from the colour bar of Figure 3 (dashed borders, ±0.005) and the 17 experimental arrowheads:

| Mode | Plates in water, experiment | Plates in water, their simulation | Paper planes in air (Figure 1 and Figure 12) |
|---|---|---|---|
| Fluttering | 0 (border at 0.017) | 0 to 0.006 | (none: tumbling at 0 and 0.08) |
| Progressive fluttering | 0.017 to 0.150 (flyers at 0.033, 0.069, 0.101, 0.134) | 0.006 to 0.148 | |
| Bounding | 0.150 to 0.219 (0.167, 0.200) | 0.148 to 0.249 | 0.14 (swoops, climbs, flips) |
| Gliding | 0.219 to 0.286 (0.236, 0.270); text: "(0.22, 0.29)" | 0.249 to 0.301 | 0.24 |
| Diving | above 0.286 (0.301 to 0.538) | above 0.301 | 0.31 |

The simulation moves only the border between bounding and gliding (0.25 against 0.22). Releasing the simulated plate at other angles and speeds ends in the same mode, so the modes are attractors (p. 20).

**Glide ratio, read from Figure 11 (±0.05; error bars of the experiment ±0.1 to ±0.15):**

| `ℓ_CE` | 0 | 0.03 | 0.07 | 0.10 | 0.13 | 0.17 | 0.20 | 0.24 | 0.27 | 0.30 | 0.34 | 0.40 | 0.47 | 0.54 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Experiment | 0 | 0.83 | 1.53 | 1.72 | 1.82 | 2.43 | 2.44 | 3.14 | 1.21 | 1.02 | 0.93 | 0.63 | 0.57 | 0.37 |
| Simulation | 0 | 0.8 | 1.2 | 1.0 | 1.8 | 2.7 | 3.2 | 3.6 (peak at 0.25) | 3.0 | 0.1 | 0 | 0 | 0 | 0 |

The best glide lies at the quarter chord: 3.1 measured, 3.6 simulated. "The maximal glide ratios are between 3 and 4" (p. 21). The diving plates still travel 0.4 to 1.0 times their fall in the experiment because the tank (51 cm deep) ends before they reach the vertical dive; the simulation, run to the end, gives 0.

**Angle of the steady glide.** The paper gives no table. Their law (5.6) gives the angle at which the centre of pressure meets the centre of mass (**my calculation**): 4.9° at 0.27, 6.8° at 0.245, 8.1° at 0.225, 9.5° at 0.20, 11.2° at 0.17, 12.4° at 0.15, 14.1° at 0.13; no angle above 0° beyond 0.30. So the glide band 0.22 to 0.29 is a band of angles from about 3° to 8.5°; bounding happens where the balance angle lies in the stall transition (10° to 20°), which the authors also note (p. 20).

## Their model

Two-dimensional, per unit span, in the frame of the plate (`x'` along the chord, `y'` across it), state `(x, y, θ, v_x, v_y, ω)`. Fluid terms use the velocity of mid-chord, `v_CV = (v_x, v_y − ω ℓ_CM)`; body terms use the centre of mass. `m` is the mass, `m'` the mass less buoyancy, `I = m (h² + ℓ²)/12 + m ℓ_CM²`.

```text
(m + m11) dv_x/dt = (m + m22) ω v_y − m22 ω² ℓ_CM + L_x + D_x − m' g sin θ        (4.7)
(m + m22) dv_y/dt = −(m + m11) ω v_x + m22 (dω/dt) ℓ_CM + L_y + D_y − m' g cos θ  (4.8)
(I + I_a) dω/dt  = τ_T + τ_R + τ_B                                                 (4.9)
```

**Added mass (p. 14).** For a plate of no thickness: `m11 = 0`, `m22 = π ρ ℓ² / 4`, `I_a = π ρ ℓ⁴ [1 + 8 (2 ℓ_CM / ℓ)²] / 128`. The force terms `m22 ω v_y` and `m22 ω² ℓ_CM` stay; the added-mass torque (Munk's moment) is **dropped** (their point iv, p. 14).

**Forces (Eqs. 4.10 to 4.13).** Lift `L_T = ½ ρ ℓ C_L(α) |v_CV| (v_y − ω ℓ_CM, −v_x)`, rotational lift `L_R = −½ ρ ℓ² C_R ω (v_y − ω ℓ_CM, −v_x)`, drag `D = −½ ρ ℓ C_D(α) |v_CV| v_CV`.

**Coefficients (Eqs. 5.1 to 5.7), α from 0 to 90°, extended by symmetry:**

```text
f(α)      = ½ [1 − tanh((α − α₀)/δ)]                               α₀ = 14°, δ = 6°
C_L(α)    = f · C_L1 sin α + (1 − f) · C_L2 sin 2α                 C_L1 = 5.2, C_L2 = 0.95
C_D(α)    = f · (C_D0 + C_D1 sin² α) + (1 − f) · C_D90 sin² α      C_D0 = 0.1, C_D1 = 5.0, C_D90 = 1.9
ℓ_CP(α)/ℓ = f · (0.3 − 3.5 α²) + (1 − f) · 0.2 (1 − α/90°)         α in radians in the square
```

In the separated part, lift and drag are the two components of a force `1.9 sin α` normal to the plate. In the attached part, `5.0 sin² α` is within 5 % of `5.2 sin α tan α`, so the attached force also stands almost normal to the plate (**my check**: 0.038 against 0.040 at 5°, 0.151 against 0.159 at 10°).

**Torques.**

```text
τ_T = −½ ρ ℓ |v_CV| [C_L v_x + C_D (v_y − ω ℓ_CM)] (ℓ_CP − ℓ_CM)                    (4.14)
τ_R = −(1/128) ρ ℓ⁴ C_D90 ω|ω| [(2ℓ_CM/ℓ + 1)⁴ ± (2ℓ_CM/ℓ − 1)⁴]                  (4.15)
τ_B = −ρ g h ℓ ℓ_CM cos θ                                                          (buoyancy)
```

`τ_T` is the normal force acting at the moving centre of pressure, about the centre of mass. `τ_R` is the plate drag of pure rotation summed over the chord about the centre of mass (plus sign while the centre of mass lies on the plate). The rotational lift has no torque term here; Pomerenk and Ristroph (2025, page 06) later add one.

**Where each constant comes from.**

| Constant | Value | Source | Fitted to |
|---|---|---|---|
| `C_L1` | 5.2 per rad | fitted | lift from the torque data, Figure 5c (theory 2π) |
| `C_L2` | 0.95 | fitted | same |
| `α₀`, `δ` | 14°, 6° | fitted | same; results "qualitatively similar" for moderate changes of `δ` |
| `C_D0` | 0.1 | Andersen et al. (2005) | not measured here (the torque method cannot see friction) |
| `C_D1`, `C_D90` | 5.0, 1.9 | fitted | drag from the torque data |
| `0.3`, `3.5`, `0.2` | centre of pressure | fitted | Figure 5d; the 0.3 is above the 0.25 of thin-airfoil theory |
| `C_R` | 1.1 | Andersen et al. | falling plates; Munk's theory gives π |
| `m22`, `I_a` | above | Sedov, as in Andersen et al. | theory for a plate without thickness |

**Non-dimensional numbers.** `ℓ_CE / ℓ` (the control parameter), the Reynolds number (10³ to 10⁴), `h/ℓ` (0.002 paper, 0.06 acrylic) and `I*` (about 2 for their paper plane in air, 0.2 for the acrylic plates in water, p. 23).

**Their check of the old model (p. 24).** The model of Andersen et al. with the centre of mass moved but the added-mass torque kept glides only for `ℓ_CE` 0.62 to 0.77, ahead of the leading edge, against 0.22 to 0.29 measured. The added-mass torque is far too large; Pesavento and Wang (2004) and Andersen et al. (2005) said the same.

## Their stability argument

A glide needs the centre of pressure at the centre of mass. It is stable only if the centre of pressure moves the right way when the angle changes: forward when the angle falls (so the nose rises again), backward when it grows. That is a negative slope of `ℓ_CP(α)`, which their measured plate has from 0° to about 15° (Figure 5d). With a fixed centre of pressure, as thin-airfoil theory gives at the quarter chord, a centre of mass at that point balances at every angle (neutral), one ahead of it is pushed nose-down at every angle above 0° and ends in a dive, and one behind it is pushed nose-up into the stall. So a fixed centre of pressure gives no stable glide (pp. 23–24). The measured plate is statically stable for small angles with `ℓ_CE` near 0.25, which Pelletier and Mueller, Okamoto and Azuma, and Shields and Mohseni had seen as a stable moment about the quarter chord; the free-flight stability of a glide is new in this paper, the authors write.

Static stability does not make a glide: the bounding flyers balance at stable angles of 10° to 20° and still oscillate. The authors compare the change from glide to bounding with a Hopf bifurcation (p. 12) and say the quasi-steady model is least accurate there, because the flow at those angles sheds vortices (p. 20): their simulated bounding has shorter bouts than the experiment.

## What they say about paper planes and a flat sheet

- A plain sheet tumbles end over end (Figure 1a); in their simulation of the paper plane with `ℓ_CE` 0 it also tumbles (Figure 12). Tumbling, not fluttering, is the base mode of paper in air because its inertia is large compared with that of the air (`I*` about 2); fluttering belongs to moderate values such as their plastic in water (`I*` 0.2), as Belmonte et al. and Andersen et al. found (p. 22).
- Their simulated glider in air takes a long time to settle into the glide because its mass and inertia are high (p. 22).
- "Just right" front weighting is, in their words, the basic reason why weighting the nose turns plain paper into a glider. No tail is needed.
- The model is for "long, thin plates" in two dimensions. A planform that is not a rectangle could be handled by blade elements; asymmetric shapes and three-dimensional motion need a new formulation (p. 23).

## The SIAM News article

H. Li and L. Ristroph, "The Unconventional Aerodynamics of Paper Airplanes", *SIAM News*, 5 December 2022, <https://www.siam.org/publications/siam-news/articles/the-unconventional-aerodynamics-of-paper-airplanes/>. Read on 2026-12-11 in the PDF the owner saved (8 pages, with figures).

What it repeats from the journal paper: the paper glider with copper tape and side tabs (its Figure 1a and 1c; the journal's Figure 1), the mode order with the centre of mass (tumbling, bounding and swooping near mid-chord, gliding near the quarter chord, diving further forward), the equations of motion (the journal's 4.7 to 4.9), and the stability argument through `τ_T`.

Its Figure 2c, read by me (±0.01): the plate's centre of pressure is 0.30 at 0°, 0.25 at 6.5°, 0.20 at 9.5°, 0.15 at 12.5° and 0.12 at 15°. That is the journal's law (5.6) within 0.005 at each angle (**my check** against my evaluation of (5.6): 0.269 at 5°, 0.190 at 10°, 0.148 at 12.5°, 0.122 at 15°). Its Figures 2a and 2b show simulated paths in air by centre of mass, red (mid-chord) to purple (near the leading edge): the plates tumble, swoop, glide (blue) and dive, as in the journal's Figure 12; no numbers can be read from them.

Where the article goes beyond the journal paper:

1. **A paper aerofoil never glides.** A sheet looped over at the front into a foil shape, weighted the same ways, tumbles, swoops or dives but never glides, in test flights and in their simulation (its Figures 1b, 1g and 2b). The journal paper has no aerofoil.
2. **The aerofoil's centre of pressure** in their simulation is 0.25 from 0° to about 11° and falls to 0.16 at 15° (Figure 2c, cyan; my reading). The article gives no source for this curve beyond thin-airfoil theory; how it was obtained is not said (**unverified**).
3. **The cause.** The article states as the explanation what the journal paper offers only as a possibility ("may reflect", p. 19): the sharp leading edge separates the flow even at small angles, the flow reattaches behind a "separation bubble", and the bubble's size changes with the angle and moves the centre of pressure (Figure 2d; it cites Smith, Pisetta and Viola 2021). Neither text shows a measurement of the bubble on their plates.
4. **Home-made test.** The leading edge is folded over and fixed with double-sided tape (Figure 1a), and the balance point is found by hand (Figure 1c); the authors offer template files on request.

**My conclusion from point 1 and 3:** the glide stability of a flat sheet rests on a viscous effect at a sharp leading edge. A leading edge folded over many times is thick and blunt (see [the test below](#a-test-the-owner-can-do-and-the-program-can-repeat)); whether it still separates like a sharp edge is open.

## Our model beside theirs

### The model's map on their paper plane

`paper-cli --plane weighted-plate` is a plate of 80 g/m² paper, 5 cm × 15 cm, with its leading edge folded over in 5 mm strips: the same plate as their paper plane (5.1 × 15 cm, 0.59 g), without side fins. Released level at 2 m/s, pitch 0, 14 m above the floor, stiff (reports in `target/library-2026-12-11/batch2/runs/`, not in git). `ℓ_CM` is from the report; the trim and the verdict are the program's own handling values.

```sh
paper-cli --plane weighted-plate --folds 12 --speed 2 --pitch 0 --height 14 --stiff --report wp_12.json
```

| Folds | `ℓ_CM` | Program: trim, glide at trim, verdict | Flight from 14 m | Li et al. |
|---|---|---|---|---|
| 0 | 0.000 | none; tail-heavy | tumbles, 86 turns in 33 s, `G` 2.3 | tumbles (air), flutters (water) |
| 1 | 0.041 | none; tail-heavy | turns back and forth while falling almost straight down: 15 turns in 24 s, 0.14 m forward | progressive fluttering (water) |
| 2 | 0.075 | none; tail-heavy | same, 17 turns in 18 s | tumbles at 0.08 (air) |
| 3 | 0.104 | 17.1°, 20° down; balanced | swings, turns over three times, ends sliding backward into the wall | progressive fluttering (water) |
| 4 | 0.129 | 15.1°, 18°; balanced | two stalls, then a steady glide at 1.46 m/s, `G` 3.0 | bounding at 0.14 (air); progressive fluttering (water) |
| 5 | 0.150 | 13.4°, 17°; balanced | one stall and recovery, then glides, `G` 3.4 | bounding (border 0.15) |
| 6 | 0.169 | 12.0°, 15°; balanced | steady glide, `G` 3.6 | bounding |
| 8 | 0.200 | 9.5°, 14°; balanced | steady glide, `G` 4.2 | bounding |
| 10 | 0.225 | 7.2°, 12°; balanced | steady glide, `G` 4.6 | glide |
| 12 | 0.245 | 4.9°, 12°, 3.2 m/s; balanced | steady glide, `G` 4.7 | glide, best (`G` 3.1 to 3.6); glide in air at 0.24 |
| 14 | 0.262 | 2.4°, 15°; balanced | glide, `G` 2.9 | glide |
| 15 | 0.270 | 0.8°, 28°, 7.8 m/s; balanced | steep glide, `G` 1.1 | glide |
| 16 | 0.277 | 0° (no lift); nose-heavy | dive | glide (border 0.29) |
| 20, 24 | 0.300, 0.318 | 0°; nose-heavy | dive | dive; dives in air at 0.31 |

The model gives the same order of modes, the same dive border within 0.01 to 0.02, a glide band that reaches 0.05 further toward mid-chord, and no bounding: where Li's plates bound (0.15 to 0.22), ours settle into a steady glide after one or two stalls. Its glide ratio is a third higher. The flight-model docs report the same for a plate of `AR` 3 ([known limit 2](../flight/README.md#d13-validation-before-tuning)).

**The model's centre of pressure on this plate.** At a trim the centre of pressure equals the centre of mass, so the trim column above is the model's `ℓ_CP(α)` for this plate, measured the way Li et al. read their Figure 6d:

| α | 0° | 2.4° | 4.9° | 7.2° | 9.5° | 12.0° | 15.1° |
|---|---|---|---|---|---|---|---|
| Ours, plate 5 × 15 cm (`AR` 3), air | 0.277 | 0.262 | 0.245 | 0.225 | 0.200 | 0.169 | 0.129 |
| Li et al., law (5.6), two-dimensional | 0.299 | 0.291 | 0.270 | 0.240 | 0.199 | 0.146 | 0.122 |

Within 0.03 everywhere; ours lies behind theirs by 0.02 to 0.03 below 5° and ahead by up to 0.02 at 12°. The slope, which decides the stability, is nearly the same. Torres and Mueller's plates of `AR` 1 to 2 move their centre of pressure the same distance but later, in step with their later stall ([page 14, section 8](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)).

### Term by term

Our model's laws are those of [model.md sections 6 to 8](../flight/model.md#6-separated-flow-the-plate-model). Numbers are **my evaluation** of both laws (script outside the repository).

| Term | Li et al. | Ours | Difference in numbers | What it changes in flight |
|---|---|---|---|---|
| Stall blend | `f = ½[1 − tanh((α − 14°)/6°)]` | the same function, written as a logistic (22); middle at `14° + Δ(AR)`, 19.3° for `AR` 3, 37° for `AR` 1 | none for a plate without ends; 5° later at `AR` 3 | our `AR` 3 plate is still 92 % attached at 12°, theirs 62 %: one reason ours glides where theirs bounds (**my conclusion**) |
| Attached lift | `5.2 sin α` | vortex lattice (2π in plane flow, Helmbold's slope with ends) plus side-edge vortex lift | 2π against 5.2 in plane flow (+21 %) | our glide ratio higher |
| Attached drag | `0.1 + 5.0 sin² α` | normal force (no edge suction) plus friction `2·1.328/√Re + 0.008`: 0.056 at Re 3000, 0.035 at 10⁴ | friction 0.1 against 0.035 to 0.056 | their best `L/D` 3.8 at 8.4° (law); ours 4.7 in flight |
| Separated normal force | `1.9 sin α` | `C_90 sin α / (0.56 + 0.44 sin α)`, `C_90` 1.15 to 1.21 for `AR` 0.7 to 5, 2.0 without ends | at 30°, 45°, 60°, 90°: theirs 0.95, 1.34, 1.65, 1.90; ours `AR` 3: 0.75, 0.96, 1.08, 1.18 (0.79, 0.71, 0.66, 0.62 of theirs); ours without ends: 1.28, 1.62, 1.84, 2.00 | the difference is the plate's ends: their plate spans the tunnel; for a finite plate page 06 and page 14 support `C_90` near 1.2 and a peak of 1.1 to 1.25 at 40° to 45° for `AR` near 1 |
| Centre of pressure, attached | `0.3 − 3.5 α²` ahead of mid-chord | lattice position (near the quarter chord, 0.25) moved back by `3.5 α'²`, `α' = α · 14°/(14° + Δ)` (25) | constant 0.25 against 0.30; same slope for a plate without ends | ours starts 0.02 to 0.05 further back; on the 5 × 15 cm plate the result is within 0.03 (table above) |
| Centre of pressure, separated | `0.2 (1 − α/90°)` | the same (18) | none | none |
| How the two are joined | the positions are blended by `f` | the loads are blended by `f`, each at its own place, so the centre is weighted by force | small where both forces are alike | none measurable here |
| Added mass | `m22 = π ρ ℓ²/4`, `m11 = 0`, `I_a = π ρ ℓ⁴/128 + m22 ℓ_CM²`, plane flow | the same per strip (28), reduced for the ends by (29): 0.84 of the plane value for the 5 × 15 cm plate, 0.48 for an A4 sheet flying along its long side | up to half | a finite sheet carries less air than theirs; its effective ratio of own to added inertia is up to twice `I*` (**my conclusion**) |
| Added-mass force `m22 ω v` | kept, without Munk's moment | kept since 2026-12-11, as `−ω × p` with `p` from the added mass of the whole plane, without Munk's moment ([D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)); before that dropped together with Munk's moment | zero in a glide (ω = 0); of the order of the lift in a tumble | changes tumbling and fluttering, not a glide. Written before [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), this cell said that the combination made our test planes gain energy without bound in a spin; the build with the force does not show that, and its tests assert that the energy never rises above its value at release ([model.md, section 8](../flight/model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll)) |
| Munk's moment | dropped (else the glide band lies at 0.62 to 0.77) | dropped | none | their result supports our reason 1 |
| Turning drag, pure rotation about the centre of mass, `x = 2 ℓ_CM/ℓ` | `C_D90 (1 + 6x² + x⁴) ρ ℓ⁴ ω²/64`, `C_D90` = 1.9 | `C_90 (1 + 4x³) ρ c⁴ ω²/64`: (20) about mid-chord plus the plate force (16) at mid-chord | ours over theirs, `AR` 3: 0.62 at `ℓ_CM` 0, 0.51 at 0.10, 0.44 at 0.15, 0.37 at 0.24 | ours damps a spin 40 % to 65 % less; favours tumbling (**my conclusion**) |
| Rotational lift | `C_R` = 1.1 in every regime, no torque | `C_R` = 1.1 times Helmbold's share `η` in separated flow, π/2 · η from the lattice in attached flow, acting at mid-chord with its torque | `η` = 0.54 at `AR` 3, 0.17 for an A4 sheet | weaker on a sheet with ends; whether that favours tumbling or fluttering is not settled by this paper |
| Buoyancy | weight less buoyancy, torque `τ_B` | none (air) | none in air | none |

## A flat A4 sheet released level

`paper-cli --plane flat-sheet` is an unfolded A4 sheet of 4.99 g, 297 mm in the direction of flight, centre of mass at mid-chord. Released level at 2 m/s with pitch 0 from 14 m (heading 180°, so that the backward swing does not hit the near wall), stiff:

- 0 to 0.6 s: the nose rises to 73°, the sheet stops (0.3 m/s) and slides backward.
- 0.6 to 1.7 s: it slides back 2 m, turns past the vertical, and the program logs "stalled" at 0.38 s and "recovered" at 1.69 s.
- Then it tumbles: 5.3 turns in 16.2 s, always in the same direction (the pitch rate changes sign once), on a path that swings between 60° up and 70° down, 33 m forward from 14 m, `G` 2.4, mean speed 2.9 m/s, sink about 0.86 m/s.
- Released from 1.8 m (the default), it lands 1.9 m **behind** the throw after 2.1 s: the first swoop and the backward slide are all there is time for.

Li et al. observe for a plate with its centre of mass at mid-chord: tumbling for their paper planes in air (`I*` about 2), fluttering for their plates in water (`I*` about 0.2). The A4 sheet has `I*` 0.19 (flying along 297 mm) or 0.26 (along 210 mm) by their definition (**my calculation**, 80 g/m², uniform sheet), close to the plates that flutter. Its first 2 s, a swoop up, a stall and a slide backward, look like the first half of a flutter cycle; then the model's sheet turns over instead of swinging back.

## The three answers

**(a) Would our model, given a uniform flat sheet with its centre of mass at mid-chord, flutter or tumble as their experiment says it should?**

It tumbles. For a small, heavy plate (their paper plane, `I*` about 1 to 2) that is what they observe and simulate. For an A4 sheet (`I*` 0.2 to 0.26) their own reasoning points to fluttering, and the owner sees fluttering ([request 74](../REQUESTS.md#r74)). No term is missing outright: the model has every term of their model except the added-mass force `m22 ω v`. (Corrected 2026-12-11: since [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) the model has that force too, so it has every term of their model.) Three terms are smaller than theirs, each with a reason of its own:

1. The turning drag is 0.62 of theirs at mid-chord (`C_90` 1.15 for a finite sheet against their 1.9 for a plate without ends).
2. The added mass is 0.48 of the plane-flow value for an A4 sheet (end correction (29)), so the sheet's own inertia counts relatively twice as much: in their terms the model's A4 sheet behaves like `I*` 0.4 rather than 0.19 (**my estimate**).
3. The rotational lift is 0.17 of theirs (`η` for `AR` 0.71).

The model's own record ([known limit 7](../flight/README.md#d13-validation-before-tuning)) shows the selection is off at low `I*`: plates without ends rock without turning over at `I*` 0.48, turn over slowly at 0.29, and tumble from 0.69. (Corrected 2026-12-11: that scan was of plates 45 times as long as wide, before the force of the turning air was added, [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others). With it, plates without ends of aspect ratio 20 flutter at `I*` 0.16 and 0.19 and tumble at 0.27, 0.30, 1.0 and 2.2, as they did before it, and a stiff A4 sheet let go from 2 m no longer turns over: 0 of 120 drops. Known limit 7 now gives these numbers.) Which of the four differences moves the A4 sheet from tumbling to fluttering this paper cannot say; it only fixes the mode at two values of `I*`. The tests in "What this means" below would separate them. The paper also says nothing on the three-dimensional "falling leaf" (rolling from side to side) or on bending, both part of what the owner described.

**(b) What place of the centre of mass does their map give for a stable glide, and how does that compare with our dart and the rule behind the program's messages?**

A stable glide needs the centre of mass 0.22 to 0.29 chords ahead of mid-chord, 21 % to 28 % of the chord behind the leading edge (water, experiment; 0.25 to 0.30 in their simulation; 0.24 in air). The best glide is at the quarter chord.

The classic dart cannot be compared directly: it is a delta, not a rectangle, and its balance comes from the lattice and a bent trailing edge, not from Li's law. Its centre of mass lies at 52.4 % of the length, its neutral point at 56.4 % (page 14). For a triangle the quarter point of the mean aerodynamic chord lies at 50 % of the root chord, and the mean chord is two thirds of it (**my geometry**), so 52.4 % is 3.6 % of the mean chord behind that point, as a rectangle balanced at 0.21: just behind Li's glide border of 0.22 (**rough translation, my conclusion**).

The program's verdict ([model.md, the balance verdict](../flight/model.md#steady-glide-and-trim)) matches their map at both ends: "nose-heavy" when the only balance is at zero lift is their diving branch (theirs from 0.29 to 0.30, ours from 0.277 on the same plate), and "tail-heavy" when there is no balance below the stall is their tumbling and fluttering end (ours up to 0.075). In between, the map adds one thing the verdict lacks: a plate that balances at 10° to 20°, in the stall transition, is statically stable but bounds (their 0.15 to 0.22). The program calls such planes "balanced" and promises a glide; in the model's own flights they stall once or twice (0.129, 0.150) or turn over (0.104, balanced at 17°). [Request 89](../REQUESTS.md#r89) ("no speed makes it glide", yet it flew well) is the other end: their Figure 11 shows diving plates still covering 0.4 to 1.0 times their fall in a short tank before the edgewise dive takes over. The message is right about the steady state and the flight is the transient.

**(c) Is their model a candidate to replace part of ours?**

Not as a replacement: as a check. For a plate without ends our model already is their model in most terms (blend, constants, separated centre of pressure, plate drag of rotation, rotational lift), with a lattice in place of `5.2 sin α` and `0.3 − 3.5 α²`. Their model is no less heuristic than ours: five fitted functions, eleven constants, all from one plate shape at Re 2000 to 4000. It has nothing for:

- three dimensions: roll, yaw, sideslip, the falling-leaf motion;
- a finite span: lift slope, stall angle, `C_90`, rotational lift and added mass all for a plate without ends;
- planforms other than a rectangle: sweep, deltas, leading-edge vortices;
- folds, keels, layers, dihedral, bent trailing edges, several surfaces that interact;
- friction at the Reynolds numbers of paper in air (their `C_D0` is a value from Re about 10³).

What it can give the owner's wish for fewer separate rules ([request 71](../REQUESTS.md#r71)) is one shape for the centre of pressure from 0° to 90°, which ours already follows. The way to fewer heuristics is to test our strips against their two-dimensional limit term by term, as in the table above, and keep a rule only where a three-dimensional measurement asks for it.

## A test the owner can do and the program can repeat

Fold the leading edge of a sheet over and over in strips of width `w`, without tape. After `n` folds the chord is `c = c₀ − n w` and the front strip has `n + 1` layers; the centre of mass lies `n w (c − w) / (2 c₀)` ahead of the new mid-chord (**my calculation**, paper of uniform thickness, layers flat).

| Sheet (chord × span) | Strip | Folds `n` | Chord after | `ℓ_CM` | Li et al. predict |
|---|---|---|---|---|---|
| A4, 210 × 297 mm | 10 mm | 0 | 210 mm | 0 | flutters or tumbles |
| | | 4 | 170 | 0.090 | progressive flutter / tumble |
| | | 8 | 130 | 0.176 | bounding |
| | | 11 | 100 | 0.236 | glide |
| | | 12 | 90 | 0.254 | glide, near the best |
| | | 14 | 70 | 0.286 | glide border / dive |
| A4, 210 × 297 mm | 20 mm | 3 | 150 | 0.124 | progressive flutter / bounding |
| | | 6 | 90 | 0.222 | glide border |
| | | 7 | 70 | 0.238 (the most a 20 mm strip gives) | glide |
| A4 turned, 297 × 210 mm | 20 mm | 8 | 137 | 0.230 | glide |
| | | 9 | 117 | 0.251 | glide, near the best |
| | | 11 | 77 | 0.274 | glide |
| A4 cut lengthwise to 105 × 297 mm | 10 mm | 6 | 45 | 0.222 | glide border |
| | | 7 | 35 | 0.238 | glide |
| Program's weighted plate, final chord 50 mm | 5 mm | 12 | 50 (sheet 110 mm) | 0.245 | glide |

Folding over only moves the centre of mass forward if a large share of the sheet ends up in the nose: to reach the quarter chord, about half of the sheet's length must be folded into the front strip. A few broad folds do not get there (a 30 mm strip on A4 reaches 0.19 at most). The program's `weighted-plate` (`paper-fold/src/fixtures.rs`) is this test with 5 mm strips, and the scan above is its model answer. The fold engine can fold the A4 rows as well; the same sheet should tumble or flutter with no fold and glide with 11 to 12 folds of 10 mm.

Where a folded edge differs from their taped plate:

- **Thickness and shape of the nose.** Twelve folds of 0.1 mm paper make a stack 1.3 mm thick and 10 mm deep, square-edged: 1.4 % of a 90 mm chord. Their copper tape is a thin layer on a sharp edge. The SIAM article finds that a rounded, looped nose never glides; a thick folded nose lies between the two. The test therefore also tests their explanation (**my conclusion**).
- **Stiffness.** The stack is stiff along the span; the rest of the sheet is a single layer, which bends more on an A4 sheet than on their 5 cm chord.
- **Side fins.** Their flyers had fins at both ends to keep the flight in one plane; without fins a sheet also rolls and yaws. Fold 1 cm fins up at both ends to match.
- **Reynolds number.** An A4-sized glider at 3 m/s has Re about 2·10⁴ on a 90 mm chord, their plates 10³ to 10⁴; the separation bubble behind the leading edge shrinks with Re, so the move of the centre of pressure may be smaller (Torres and Mueller at 1.4·10⁵ show a flatter curve below 10°, page 14).
- **Inertia.** The nose stack raises `I*` above that of a plain sheet, toward tumbling for the lightly folded rows.

## What this means for the flight model

Each point: what the paper measured, what I conclude, the size of the difference, and what I would change or test. In order of weight.

1. **The flat sheet tumbles where the evidence says it should flutter ([request 74](../REQUESTS.md#r74)).**
   - *Measured:* plates of `I*` 0.2 flutter (Li et al. in water), plates of `I*` about 2 tumble (their paper in air). An A4 sheet has `I*` 0.19 to 0.26.
   - *Model:* the A4 sheet tumbles (5.3 turns in 16 s); plates without ends at `I*` 0.29 turn over (known limit 7). Corrected 2026-12-11: since [D103](../flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) the program adds the force `−ω × P`, and a stiff A4 sheet let go from 2 m does not turn over in 120 drops; plates without ends of aspect ratio 20 tumble from `I*` 0.27 and flutter at 0.16 and 0.19.
   - *Conclusion:* the selection between fluttering and tumbling is off at low `I*`. Four candidates: the turning drag (0.62 of theirs), the added-mass end factor (0.48), the rotational lift share (0.17), the missing added-mass force `m22 ω v`.
   - *Test, one at a time on the A4 sheet and on a plate without ends at `I*` 0.2 to 0.5:* `C_90` 1.9 in the turning drag only; the plane-flow added mass; the full `C_R`; the force `−ω × P` with an energy check (Li et al. keep this force without Munk's moment, the combination that gained energy in our spin tests, so it needs the check). Record which one makes the sheet swing back instead of turning over. Compare with Andersen, Pesavento and Wang (2005a), which maps fluttering and tumbling against `I*` (to fetch, below). Bending (the flexible plane) is a separate cause that the owner also named.

2. **A balance in the stall transition is not a glide.**
   - *Measured:* their plates balanced at 10° to 20° bound instead of gliding; borders at 0.15 and 0.22.
   - *Model:* the same plate glides from 0.169 after one or two stalls; the program calls planes balanced at 13° to 17° "balanced".
   - *Change (interface and handling, not physics):* when the trim lies where the attached fraction `f` is below about 0.9, say that the plane swoops and stalls rather than that it glides. *Test:* the weighted plate with 4 to 8 folds; the model should at least not promise a steady glide there.

3. **The turning drag about an offset centre of mass is too small.**
   - *Measured/derived:* Li's blade-element sum gives `(1 + 6x² + x⁴)`; ours `(1 + 4x³)` because the plate force acts at mid-chord of a strip of full chord.
   - *Size:* 0.59 of theirs at `ℓ_CM` 0.24 before the `C_90` factor.
   - *Change:* integrate the plate drag of rotation over the chord about the centre of mass, as (4.15) does, in place of (20) plus the force at mid-chord. Cheap; it changes only tumbling and turning flight.

4. **The attached centre of pressure starts at 0.25, theirs at 0.30.**
   - *Measured:* Li 0.30 ahead of mid-chord at 0° (2D, Re 3000, sharp edges); Torres and Mueller 0.145 to 0.20 behind the leading edge (0.30 to 0.355 ahead of mid-chord) at 0° for `AR` 0.75 to 2 (rounded edges, Re 1.4·10⁵); Ananda et al. 0.20 to 0.27 behind the leading edge (page 06).
   - *Model:* on the 5 × 15 cm plate within 0.03 of Li everywhere; dive border 0.277 against 0.29.
   - *Conclusion:* all three sources put the centre at small angles ahead of the quarter chord. Ours is 0.277 on the `AR` 3 plate, 0.02 to 0.03 behind Li and Torres and Mueller's `AR` 2. A forward shift of 0.02 to 0.03 chords at 0° would move the dive border and the trims of flat planes by the same amount. Not before a measurement on folded planes: on folded planes the lattice and the bent trailing edge decide.

5. **The glide ratio of flat plates is a third higher than theirs.**
   - *Measured:* 3.1 (experiment), 3.6 (simulation) at Re 10³ to 10⁴.
   - *Model:* 4.7 at Re about 10⁴ in air.
   - *Conclusion:* mostly friction (their 0.1 against our 0.04) and the higher lift slope; a higher Reynolds number justifies part of it. No change; this is the open question of friction on page 14.

6. **Munk's moment stays out.** Their check (glide band at 0.62 to 0.77 with it) is the strongest evidence yet for our decision ([Added mass](../flight/README.md#added-mass), reason 1).

7. **The verdicts "nose-heavy" and "tail-heavy" match their map at both ends.** No change; [request 89](../REQUESTS.md#r89) is a wording question (the transient of a diving plate covers distance).

## What should change on other pages

I did not edit these pages when I wrote this list. The list stays as the record of what was wrong. *Made on 2026-12-11* (a later round): the changes to pages 02, 06 and 12 below (on page 02: the centre-of-pressure sentence and the water map; on page 06: the note on Li's 1.9 and on rotational drag and the link to this page; on page 12: the six items, as the section "Asked for by page 16"). The changes to `flight/README.md` and `flight/model.md` were also made on 2026-12-11.

- **[02: aerodynamics](02-aerodynamics.md):** the table "0 and 0.08 tumbling ... 0.31 diving" is right for paper in air; add the water map with its borders and a link here. The sentence "at large angles it moves back toward mid-chord" should read "at large angles it lies 0.12 to 0.13 chords ahead of mid-chord and reaches mid-chord at 90°". The model limits listed there are confirmed.
- **[06: aerodynamic data](06-aerodynamic-data.md):** "Is there a better model than Li et al.?" can link here; the separated normal force table should note that Li's 1.9 is for a plate spanning the tunnel. "Rotational drag" says our strips need no extra term: true about mid-chord, not about an offset centre of mass (point 3).
- **[flight README](../flight/README.md), [D13](../flight/README.md#d13-validation-before-tuning) and known limits 2 and 7:** add the water borders (0.017, 0.15, 0.22, 0.29) beside the air points, the weighted-plate scan above, and the A4 sheet. Known limit 2 should say "no bounding: the model glides after one or two stalls where Li's plates bound".
- **[model.md 14](../flight/model.md#14-what-the-model-leaves-out):** add the selection between fluttering and tumbling of light sheets as a known gap with [request 74](../REQUESTS.md#r74).
- **[12: to fetch](12-to-fetch.md):** add the items below.

## What stays open

- Which term makes a light sheet flutter (point 1).
- Whether a folded, thick leading edge moves its centre of pressure like a sharp one (the owner's test).
- The bounding mode: no quasi-steady model reproduces it well (their own words).
- The move of the centre of pressure at Reynolds numbers of 10⁴ to 10⁵ on a sharp paper edge: Li's data are at 2000 to 4000, Torres and Mueller's at 1.4·10⁵ with rounded edges.
- **To fetch**, in this order:
  1. A. Andersen, U. Pesavento and Z. J. Wang, "Analysis of transitions between fluttering, tumbling and steady descent of falling cards", *J. Fluid Mech.* 541, 91–104, 2005: the map of fluttering and tumbling against `I*` and thickness, which decides point 1. (The companion paper 541, 65–90, from which Li et al. take `C_D0`, `C_R`, the added mass and the form of `τ_R`, is already read: [Added mass](../flight/README.md#added-mass).)
  2. U. Pesavento and Z. J. Wang, "Falling paper: Navier–Stokes solutions, model of fluid forces, and center of mass elevation", *Phys. Rev. Lett.* 93, 144501, 2004: computed forces and torques on a falling plate, the evidence that the added-mass torque is too large.
  3. W. Huang, H. Liu, F. Wang, J. Wu and H. P. Zhang, "Experimental study of a freely falling plate with an inhomogeneous mass distribution", *Phys. Rev. E* 88, 053008, 2013: the only other experiment on plates with a moved centre of mass.
  4. J. A. Smith, G. Pisetta and I. M. Viola, "The scales of the leading-edge separation bubble", *Phys. Fluids* 33, 045101, 2021: how the bubble's size depends on the angle and the Reynolds number, for the cause in the SIAM article.
  5. A. Belmonte, H. Eisenberg and E. Moses, "From flutter to tumble: inertial drag and Froude similarity in falling paper", *Phys. Rev. Lett.* 81, 345, 1998: paper strips in a tank, the flutter-to-tumble border with measurements.
  6. M. A. Jones and M. J. Shelley, "Falling cards", *J. Fluid Mech.* 540, 393–425, 2005, and L. Mahadevan, W. S. Ryu and A. D. T. Samuel, "Tumbling cards", *Phys. Fluids* 11, 1–3, 1999: cited by the SIAM article; inviscid theory and the tumbling rate of cards. Lower value for us.
- **What I could not read:** the simulated trajectories of Figure 12 and of SIAM Figures 2a and 2b carry no scale; Figure 10's time series I read only for their character. The tank experiments' glide speed and angle are not given as numbers.

## Sources

1. H. Li, T. Goodwill, Z. J. Wang, L. Ristroph, "Centre of mass location, flight modes, stability and dynamic modelling of gliders", *J. Fluid Mech.* 937, A6, 2022. DOI 10.1017/jfm.2022.89.
2. H. Li, L. Ristroph, "The Unconventional Aerodynamics of Paper Airplanes", *SIAM News*, 5 December 2022. <https://www.siam.org/publications/siam-news/articles/the-unconventional-aerodynamics-of-paper-airplanes/>
3. G. E. Torres, T. J. Mueller, "Low-Aspect-Ratio Wing Aerodynamics at Low Reynolds Numbers", *AIAA Journal* 42(5), 2004, pp. 865–873. DOI 10.2514/1.439 (read for [page 14](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)).
