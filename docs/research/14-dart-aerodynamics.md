# Research: the aerodynamics of the dart, ground effect and thin plates

*Researched 2026-12-11 from papers that the owner downloaded with the rights holders' permission: six in a first pass (sections 1 to 6), then, on the same day, Ng et al., Torres and Mueller, Ismail et al. and four smaller sources (sections 7 to 10); the flight-mode paper of Li et al. from the second batch has its own [page 16](16-flight-modes.md). I read each paper in full, as text and as page images; for the four smaller sources I read enough to judge them and say so. Numbers from a figure say "read from Figure n" with the reading error. Nothing of the papers is copied here: the findings are in my own words, and the tables are my readings. A statement marked **unverified** I could not check in the paper itself; a statement marked **my conclusion** is my reasoning, not the paper's.*

Back to the [docs index](../README.md).

Used by: [aerodynamic data](06-aerodynamic-data.md), [flow solvers](11-flow-solvers.md), [to fetch](12-to-fetch.md) (items 6, 7 and 12 are now read), [flight modes](16-flight-modes.md), [flight model](../flight/model.md#14-what-the-model-leaves-out).

## Outcome

The two dart papers agree that a dart is a slender delta wing whose lift comes to a large part from the two vortices over its swept edges, that it keeps its lift up to 35° to 40°, and that its drag is close to the lift times `tan α`, the drag of a plate without suction at the leading edge. Our model gets the last point right, but it stalls a wide dart near 29° because its stall rule comes from rectangular plates; the measured dart and the flat delta of the same planform hold their lift to 40°. At the angles of a glide (5° to 10°) the sources disagree by up to 50 % on the lift, and the force balance of the water tunnel is too coarse to settle it, so our model's lift there is neither confirmed nor refuted. The keel paper finds that an open V-shaped keel gives about 0.05 more lift and 10 % more drag than a keel pressed into one flat fin, and that it keeps the nose down above 30°; it covers only those two states, not 10°, 20° or 40° of opening. Phillips and Hunsaker show that the ground-effect formula in our flight docs is the misprinted one and understates the reduction of induced drag two- to fourfold, and that Prandtl's factor on page 06 overstates it about twofold; the effect stays small for a hand-thrown flight. The thin-plate study of Liu and Hsiao confirms our stall angles by aspect ratio within 5°, shows the lift of a square plate 10 % to 15 % above our model below 20°, and shows a normal force after the stall about a quarter above our plate formula.

Of the six papers, three carry numbers we can use directly (Schlüter, Phillips and Hunsaker, Liu and Hsiao), one is a simulation without its own validation of the effect it claims (Chang et al.), and two say nothing usable about a flying sheet (Montes Gomez and Sumner: plates standing on a wall; MacIsaac: a one-paragraph review of a video).

The second batch settles the dart's greatest lift and corrects how the docs read Torres and Mueller. Ng et al. measured 1.36 near 37° on their own dart with an area of 0.023 m²; on Schlüter's smaller area of 0.020 m² that is 1.56, Schlüter's LES value, so the two papers of the same lab agree and the docs' 1.35 is a right reading of Ng. Their tunnel curve gives 0.20 at 5°, not the 0.17 the docs quote (that is the flight value). Torres and Mueller, read first-hand for the first time, confirm page 06's fit constants within 0.03, but the numbers the flight docs call the "measured lift slope" (0.831, 1.59, 2.59) are their fit constant `K_p`; their own slope at 0° is 0.73, 1.59 and 2.91 per radian, and the model lies 15 % below that at `AR` 2. Their table of angles (35° to 13°) is where their fit stops, not the stall: the greatest lift comes 4° to 9° later, and on elliptic and Zimmerman outlines it stays above 1.2 up to `AR` 1.5. They also measured where the lift acts: on every plate at 0° it lies 0.145 to 0.20 of the chord behind the leading edge, ahead of the quarter chord, and it moves back by 0.15 to 0.2 chords with the angle, like Li's law but later. Ismail et al. (a RANS study with an inconsistent table) and three of the four smaller sources carry nothing usable; Obayashi et al. add method numbers to page 08.

## Terms

- **Delta wing:** a triangular wing with swept, sharp leading edges. A dart is one.
- **Leading-edge vortex:** the vortex that rolls up over a swept sharp edge and adds suction on the upper face. Its extra lift is **vortex lift**.
- **Polhamus' analogy:** the formula `C_L = K_p sin α cos² α + K_v cos α sin² α`; `K_p` is the constant of the attached (potential) part, `K_v` the vortex-lift constant (page 06, [vortex lift](06-aerodynamic-data.md#vortex-lift-on-delta-wings-and-low-aspect-ratio-wings)). `K_p` is close to the lift slope in theory, but a fitted `K_p` is not the same number as a measured slope at 0° (section 8).
- **`h_CL`:** Torres and Mueller's centre of lift: the distance of the centre of pressure behind the leading edge of the mean chord, over the mean chord. Li et al. measure from mid-chord forward instead; `h_CL = 0.5 − ℓ_CP`.
- **Centrefold, ventral gap, keel:** the same thing in three papers' words: the V-shaped channel under the dart that the first fold makes. "Open" means the two walls stand apart in a V; "closed" means they lie together as one flat fin.
- **Influence ratio (ground effect):** a coefficient near the ground divided by the same coefficient far from it, at the same lift (drag) or the same angle (lift).
- **`h/b`:** height of the wing above the ground over its span.
- **LES, RANS:** two kinds of flow simulation. LES (large-eddy simulation) resolves the large eddies in time; RANS (Reynolds-averaged) models all turbulence and is cheaper.

## 1. Schlüter: the classic dart in a water tunnel and in LES

**Source.** J. U. Schlüter, "Aerodynamic study of the dart paper airplane for micro air vehicle application", *Proceedings of the IMechE, Part G: Journal of Aerospace Engineering* 228(4), 2014 (online 2013), pp. 567–576. DOI 10.1177/0954410013476778.

**What was done.** Water tunnel (test section 0.3 × 0.3 × 1.0 m, turbulence below 1 %) with dye flow visualisation and a three-component force balance that measured lift and drag; LES with the CDP solver (1.6 million cells, a check with 3.8 million changed lift and drag by under 4 % at 20°). Two aluminium models at half scale (p. 569, Figure 5): Model 1 is the dart with its centrefold, Model 2 a flat plate of the same outline without a fold. The pointed nose is cut off on both models (Figure 2). The paper also plots flight-test points of an earlier study by the same group (Ng et al. 2009, its reference 14).

**The shape (p. 568 and Figure 2).** A4 sheet; span `b` = 160 mm, wing area `S` = 20 000 mm², `AR` = 1.28, leading-edge sweep 75°. The simplified model: 250 mm long after a 50 mm cut at the nose, keel 35 mm deep, wings flat (no dihedral), keel walls standing open in a V. Figure 2 marks a width of 60 mm at the trailing edge, which I read as the width of the V at the top; with 35 mm depth that is an opening of about 80° (**my reading**, the text does not say it). Which area and length the coefficients use is not stated: the text gives `S` = 20 000 mm² for the full dart, and the cut trapezoid has about 23 400 mm² (**my calculation**, front width 27 mm from the sweep).

**Reynolds number and speed.** 0.6 m/s in water at half scale, chosen to match a flight speed of about 5 m/s in air (p. 569, from Ng et al.). The force data are at Re 75 000 (legend of Figures 9 and 17); this matches a length of 125 mm and water of 1·10⁻⁶ m²/s (**my check**). The dye pictures are at Re 55 000 and 28 000.

**Error of the balance.** The load cells read to ±0.1 N (p. 569). At half scale the dynamic pressure times the area is about 0.9 N (**my calculation**), so ±0.1 N is ±0.11 in `C_L`. Figure 10's error bars show that size. The author says himself that the measured lift gain of the fold is of the order of this error (p. 571), and that the measured drag is too uncertain for `L/D` (p. 574).

**Lift coefficient, read from Figures 10 and 18 (±0.02 in the reading; the balance adds ±0.1):**

| α | Dart, water tunnel | Flat delta, water tunnel | Dart, LES | Flat delta, LES | Polhamus, delta `AR` 1.28 (**my calculation**) |
|---|---|---|---|---|---|
| 5° | 0.25 | 0.22 | 0.28 | 0.22 | 0.17 |
| 10° | 0.45 | 0.42 | 0.50 | 0.37 | 0.38 |
| 15° | 0.72 | 0.58 | | | 0.61 |
| 20° | 0.98 | 0.87 | 1.03 | 0.87 | 0.86 |
| 25° | 1.29 | 1.18 | | | 1.10 |
| 30° | 1.47 | 1.34 | 1.45 | 1.33 | 1.32 |
| 35° | 1.62 | 1.42 | | | 1.51 |
| 40° | 1.66 | 1.48 | 1.55 | 1.37 | 1.65 |
| 45° | 1.56 | 1.45 | | | |
| 49° | | 1.30 | | | |

The Polhamus column uses `K_p` = 1.66 and `K_v` = 3.22, interpolated from page 06's table of Polhamus' own chart.

- **Lift slope.** Dart 0.045 per degree (2.6 per radian) from 0° to 10° in the tunnel, 0.050 per degree (2.9 per radian) in the LES; flat delta 0.042 (2.4) and 0.037 (2.1). Slender-wing theory, `π AR / 2`, gives 2.0 per radian. The curve bends upward to about 25°, as vortex lift does.
- **Greatest lift and stall.** Dart 1.66 at 40° in the tunnel, flat delta 1.48 at 40°. The author attributes the high tunnel values above 35° to the tunnel walls, which he did not correct (p. 571); the LES gives 1.55 and 1.37 at 40°, its highest angle. So both shapes hold their lift to about 40°.
- **The flat delta agrees with older data.** Figure 9 sets Model 2 beside Traub et al. (70° sweep, Re 60 000) and Wentz and Kohlman (70°, Re 1 150 000): they agree within the error bars up to 30°, with a greatest lift of 1.35 near 35° to 40° for the older data. The lift of a sharp delta hardly depends on the Reynolds number (p. 571). It also agrees with Polhamus' analogy within 0.05 from 10° to 30° (**my comparison**, table above).
- **The fold adds lift.** LES: +0.06 at 5° (+27 %), +0.13 at 10° (+35 %), +0.16 at 20° (+18 %), +0.12 at 30°, +0.18 at 40° (read from Figure 18). The flow into the channel draws the leading-edge vortex inward; at 200 mm behind the nose the vortex core of the dart lies about 3 mm further in and its peak vorticity is about 10 % higher (read from Figure 16: about 1700 against 1550 per second, ±100). The author compares it with blowing along the span, which strengthens such vortices.
- **Drag and `L/D` (LES only, read from Figures 19 and 21, ±0.2 in `L/D`).** Dart: 9.5 at 5°, 4.8 at 10°, about 2.4 to 2.8 at 20°, 1.6 to 1.9 at 30°; flat delta 9.2 and 4.6 at 5° and 10°. The two figures differ by up to 15 % at 20° and 30°. The best `L/D` lies at or below 5°, the smallest angle computed, so the paper does not give the true best angle.
- **Drag is the lift times `tan α` (my reading of Figure 19).** The LES drag of the dart is 0.03, 0.10, 0.37 and 0.76 at 5°, 10°, 20° and 30°; `C_L tan α` is 0.025, 0.088, 0.375 and 0.84. So the force stands normal to the plate, and the leading edge carries no suction. The remainder at 5°, about 0.005, is below the laminar friction of both faces (about 0.01 at this Reynolds number), so the LES drag at small angles is probably too low: its wall cells are coarse (`y+` up to 11, p. 571).
- **Flight tests (Ng et al., plotted in Figure 19).** Points between `C_L` 0.1 and 0.7, with `L/D` between about 4 and 6 (read ±1). The paper calls their uncertainty high.
- **Two inconsistencies in the paper.** Figure 20 shows the LES lift 0.84 times the values of Figure 18 at every angle. 20 000 / 23 400 = 0.85, so the two figures probably use different areas (**my conclusion**). The experimental dart points in Figure 19 (lift against drag) do not match the dart curve of Figure 10; they may be Ng's older data.
- **Not in the paper:** pitching moment, centre of pressure, neutral point, trim, the effect of dihedral or of the keel's depth or opening.

**Weight of the evidence.** One Reynolds number for forces, one model size, uncorrected wall effects at high angles, a balance error as large as the effect studied at small angles, and an LES whose friction is under-resolved. Strong on the lift curve above 15° and on the shape of the drag; weak on lift below 10° and on any drag that is not `C_L tan α`.

## 2. Chang, Feng, Zhang, Zhang and Bai: the gap of the keel

**Source.** M. Chang, X. Feng, Y. Zhang, X. Zhang and J. Bai, "Flow analysis on the ventral gap of a paper airplane", *Proceedings of the IMechE, Part C: Journal of Mechanical Engineering Science*, 2020, online first, pp. 1–10. DOI 10.1177/0954406220946076. The copy is the online-first version; the final volume and pages are not printed on it (**unverified**).

**What was done.** RANS with the k-ω SST model, 8 million cells, `y+` below 1, water at Re 75 000, to match Schlüter's tunnel. No experiment of their own: they compare their lift with Schlüter's measurements (maximum error 15 %, best from 0° to 20°).

**The two shapes (Figure 3).** "Ventral-opened" is Schlüter's dart: the keel is a V with walls standing apart, about 80° by my reading of the shared Figure 2. "Ventral-closed" is the same wing with the two walls pressed into one thin vertical fin, a T-shaped section. Their Figure 2 labels Schlüter's flat delta without a keel as the closed model, and their Figure 3 compares the closed CFD with that flat delta's data. So the "closed" validation compares two different shapes (**my reading**).

**Results.**

| Quantity | Open V | Closed fin | Source |
|---|---|---|---|
| Stall angle | 37.5° | 40° | text and abstract |
| Greatest `C_L` | 1.49 | 1.46 | text and abstract |
| `C_L` at 10°, 20°, 30°, 37.5° | 0.42, 0.87, 1.30, 1.47 | 0.37, 0.82, 1.25, 1.44 | read from Figure 4, ±0.02 |
| `C_D` at 20° (inner part + outer part) | 0.353 (0.074 + 0.278) | 0.322 (0.059 + 0.263) | Table 1 |
| `C_D` at 37.5° | 1.188 | 1.123 | Table 1 |
| `L/D` at 10°, 20°, 37.5° | 4.1, 2.45, 1.27 | 4.1, 2.55, 1.32 | read from Figure 9, ±0.05 |
| `C_m` at 20° | −0.0146 | −0.0142 | Table 2 |
| `C_m` at 37.5° | −0.0143 | +0.0140 | Table 2 |

- **Lift.** The open V gives about 0.05 more lift at every angle from 10° to 37.5° (+13 % at 10°, +6 % at 20°, +3 % at 37.5°). The gain comes mostly from the outer wing, not from the channel (Figure 4). The authors explain it by a larger local angle of attack in the V and a stronger first vortex.
- **Drag.** The open V has 0.031 more drag at 20° (+10 %) and 0.065 at 37.5° (+6 %); half to two thirds of it on the channel walls. Its `L/D` is 2 % to 4 % lower from 10° to 37.5°.
- **Pitch.** Reference point at 62.5 mm behind the nose, which they call the centre of gravity and "the centre of the root chord"; on a root chord of 250 mm that is the quarter chord, not the centre (an inconsistency in the paper). The reference length for `C_m` is not stated. The closed fin's `C_m` rises steadily above 20° and turns positive at 37.5°, which they read as a nose-up divergence. The open V's `C_m` stays negative up to 37.5°: a second vortex that flows backward in the channel before the trailing edge sucks the tail up (Figures 6 and 10).
- **Not in the paper:** any opening angle between the two states, dihedral, a neutral point, any angle below 10° for the moment, any measurement.

**What it implies for a keel open by 10°, 20° or 40° (my conclusion).** The paper does not cover these. If the effect grows smoothly with the opening, these keels lie between the fin and the 80° V: lift gains of a few hundredths, drag gains of a few per cent, at glide angles. That agrees with our model's own test, in which keel walls 10° and 30° apart "change little" ([Yaw and roll](../flight/README.md#yaw-and-roll)). The nose-down moment above 30° is the one result that could change how a plane recovers from a stall; it needs the walls to be far apart to form the backward vortex, so I would not expect it at 10° (**guess**).

**Weight of the evidence.** One RANS model, no grid study reported, no measurement of moments, a validation against a different shape for the closed case, and moment coefficients near 0.01 without a stated reference length. The force differences (0.03 to 0.06) are smaller than their own 15 % disagreement with the tunnel. Use the direction of the effects, not their size.

## 3. Phillips and Hunsaker: ground effect from lifting-line theory

**Source.** W. F. Phillips and D. F. Hunsaker, "Lifting-Line Predictions for Induced Drag and Lift in Ground Effect", *Journal of Aircraft* 50(4), 2013, pp. 1226–1233. DOI 10.2514/1.C032152. The copy is the AIAA early edition (8 pages); volume and pages from Crossref, as checked in [to fetch](12-to-fetch.md), item 7.

**What was done.** Numerical lifting-line solutions (Phillips and Snyder's method, with a mirror image of the wing under the ground) for untwisted wings without sweep or dihedral: elliptic, rectangular and linearly tapered, aspect ratio 4 to 20, taper 0.3 to 1, `h/b` above 0.07, `C_L` up to 1.2. Closed-form fits to these solutions. Theory only; no experiment.

**The older formulas they test (p. 1).** Hoerner and Borst's `33 (h/b)^1.5 / (1 + 33 (h/b)^1.5)` (their Eq. 1). McCormick's `(16 h/b)² / (1 + (16 h/b)²)` (Eq. 2) is a misprint that later printings corrected to `(16 h/(π b))² / (1 + (16 h/(π b))²)` (Eq. 3); Eq. 2 gives up to 41 % too much induced drag, Eq. 3 up to 60 % too little. Torenbeek's `1 − exp(−2.48 (2h/b)^0.768)` (Eq. 4) agrees with their elliptic-wing results within 1.5 % for `h/b` > 0.07.

**Their fits** (pp. 2, 4–6; `R_A` aspect ratio, `R_T` taper ratio):

```text
Induced drag, mean of all planforms (Eq. 5):     1 − exp(−4.01 (h/b)^0.717)
Induced drag, elliptic or tapered (Eq. 10, 12):  1 − δ_D exp(−4.74 (h/b)^0.814) − (h/b)² exp(−3.88 (h/b)^0.758)
    δ_D = 1 − 0.157 (R_T^0.775 − 0.373)(R_A^0.417 − 1.27)          (δ_D = 1 for elliptic)
Lift at the same angle (Eq. 11, 14):             1 + δ_L · 288 (h/b)^0.787 exp(−9.14 (h/b)^0.327) / R_A^0.882
    δ_L = 1 − 2.25 (R_T^0.00273 − 0.997)(R_A^0.717 + 13.6)          (δ_L = 1 for elliptic)
At high lift, multiply the drag ratio by β_D and divide the lift ratio by β_L (Eq. 16–19):
    β_D = 1 + 0.0361 C_L^1.21 / (R_A^1.19 (h/b)^1.51)
    β_L = 1 + 0.269  C_L^1.45 / (R_A^3.18 (h/b)^1.12)
```

The induced-drag ratio hardly depends on the aspect ratio at small lift; the lift ratio does, strongly. Valid for `R_A` 4 to 20, `R_T` 0.3 to 1, `h/b` > 0.07, `C_L` ≤ 1.2 (p. 7). The authors also say lifting-line theory needs a span several times the chord (p. 4), which a dart does not have.

**Induced-drag ratio, my evaluation** (1 means no ground effect; small `C_L`):

| Formula | `h/b` 0.1 | 0.25 | 0.5 |
|---|---|---|---|
| Phillips and Hunsaker Eq. 10 (any `AR`, elliptic) | 0.51 | 0.77 | 0.91 |
| Eq. 12, rectangular, `AR` 1.28 (outside the fit) | 0.50 | 0.77 | 0.91 |
| Eq. 12, rectangular, `AR` 6 | 0.55 | 0.79 | 0.91 |
| Eq. 5, mean of all planforms | 0.54 | 0.77 | 0.91 |
| Hoerner and Borst (Eq. 1) | 0.51 | 0.81 | 0.92 |
| Prandtl, `1 − σ` as page 06 reads Wieselsberger | 0.34 | 0.58 | 0.77 |
| McCormick misprint (Eq. 2), used in [model.md 14.4](../flight/model.md#144-ground-effect) | 0.72 | 0.94 | 0.98 |
| McCormick corrected (Eq. 3) | 0.21 | 0.62 | 0.87 |
| Eq. 16, elliptic, `AR` 6, `C_L` 1.0 | 0.58 | 0.80 | 0.92 |
| Eq. 16, elliptic, `AR` 1.5, `C_L` 1.0 (outside the fit) | 0.88 | 0.91 | 0.97 |

**Lift ratio at the same angle, my evaluation (Eq. 11, elliptic):**

| `AR` | `h/b` 0.1 | 0.25 | 0.5 | Inside the fit? |
|---|---|---|---|---|
| 1.28 (a wide dart) | 1.51 | 1.23 | 1.09 | no |
| 1.5 | 1.44 | 1.20 | 1.08 | no |
| 2 | 1.35 | 1.16 | 1.06 | no |
| 4 | 1.19 | 1.09 | 1.03 | yes |
| 6 | 1.13 | 1.06 | 1.02 | yes |

With the high-lift correction at `C_L` 1.0 the dart rows drop below 1 (0.58 at `AR` 1.28 and `h/b` 0.1): the fit breaks down far outside its range. For `AR` 4 to 6 the correction changes the lift ratio by under 2 %.

**Prandtl against Phillips and Hunsaker.** Prandtl's factor as page 06 applies it removes 66 %, 42 % and 23 % of the induced drag at `h/b` 0.1, 0.25, 0.5; the modern fits remove 49 %, 23 % and 9 %. Prandtl's approximation (1921) thus gives about twice the reduction. Whether page 06 reads Wieselsberger's `h` the same way (wing height, or the distance to the mirror image) I did not check again; the gap is large enough that the definition should be read once more (**unverified**).

## 4. Montes Gomez and Sumner: the wake of a plate standing on a wall

**Source.** E. Montes Gomez and D. Sumner, "The wake of a rectangular flat plate", *Fluid Dynamics Research* 54, 065504, 2022, 23 pp. DOI 10.1088/1873-7005/acabe3. Open access (CC BY 4.0).

**What was done.** Wind tunnel at 20 m/s; steel plates 31.5 mm wide and 0.76 mm thick (thickness 2.4 % of the width), standing upright on the tunnel floor in a turbulent boundary layer 36 mm thick; height over width 3, 2, 1, 0.5; Re 38 000 on the width. The plate turns about its vertical axis from 0° (across the flow) to 90° (along it). A seven-hole probe measured the mean velocity behind the plate, mostly at 6 widths downstream (velocity ±5 %, angle ±3°).

**Results.**

- **Length of the dead-water region behind a plate across the flow**, read from Figure 2 (±0.3 widths): 5.9, 5.3, 3.9 and 2.8 widths for height over width 3, 2, 1, 0.5. It follows the same curve as square prisms (Figure 3).
- **Two wake types.** For height over width 3 and 2 the mean wake holds two pairs of streamwise vortices; for 1 and 0.5 one large pair. The change lies between 2 and 1, consistent with a change between 1.4 and 1.25 that Sakamoto and Arie found for the shedding of such plates (p. 10).
- **Turned toward the flow,** the wake becomes asymmetric and ends as one tip vortex, as behind a wing. The strongest streamwise vorticity occurs at a wing angle of attack of 10° for height over width 3 and 2, 20° for 1 and 35° for 0.5 (read from the text on p. 19; the paper measures from the normal, so I converted). The smaller the plate, the larger the angle of its strongest tip vortex: the same trend as the stall angle of short wings.
- **Not in the paper:** forces, Strouhal numbers, any unsteady data, any free plate.

**Relevance.** Low. A plate on a wall inside a boundary layer as thick as the plate is wide is neither a free plate nor its mirror image. The paper says nothing about a sheet that flutters or tumbles ([request 74](../REQUESTS.md#r74)), and it has no mean force coefficients.

## 5. MacIsaac: a review of a talk by John Collins

**Source.** D. MacIsaac, "Fluid Dynamics and Paper Airplane Design: 'Aerodynamics Explained by a World Record Paper Airplane Designer' with an Introduction to the Coandă Effect", *The Physics Teacher* 58, 687, 2020 (WebSights column). DOI 10.1119/10.0002751. The page footer says December 2021; the cover page says published online 24 November 2020.

**What it is.** One paragraph in a column of web recommendations. It reviews a 17-minute WIRED video in which John Collins, who holds the distance record, folds and flies five planes and names the concepts he explains: drag, centre of lift and centre of gravity, dihedral, glide ratio, the Coandă effect, wing loading, elevators, canards, stalling, a tube plane, the boundary layer, the Reynolds number.

**Numbers:** none. No speeds, angles or trims, measured or claimed. Everything in it is a description of a talk. For Collins' own statements the video itself would have to be read, as [08](08-planes-and-throws.md) did for Toda's video.

## 6. Liu and Hsiao: thin rectangular plates of aspect ratio 1 to 3

**Source.** Y.-C. Liu and F.-B. Hsiao, "Aerodynamic Investigations of Low-Aspect-Ratio Thin Plate Wings at Low Reynolds Numbers", *Journal of Mechanics* 28(1), 2012, pp. 77–89. DOI 10.1017/jmech.2012.8.

**What was done.** Open wind tunnel (test section 1.2 × 0.914 m, turbulence below 0.3 %), three-component strain-gauge balance, smoke-wire visualisation at Re 10 000. Eleven rectangular plates of fibreglass and balsa, chord 150 mm, `AR` 1.0 to 2.0 in steps of 0.1, and one of `AR` 3; thickness 1.5 % of the chord (the text prints "1.5" without a unit, Figure 5 gives millimetres; **my reading**), leading edge rounded, trailing edge sharpened. Forces at Re 50 000 to 100 000 on the chord. The balance also measured the pitching moment, but the paper reports none.

**Lift and drag of the square plate (`AR` 1), read from Figure 8 (±0.02 in `C_L`, ±0.02 in `C_D`):**

| α | 5° | 10° | 15° | 20° | 25° | 30° | 35° | 38° | 40° | 45° |
|---|---|---|---|---|---|---|---|---|---|---|
| `C_L` | 0.17 | 0.40 | 0.62 | 0.87 | 1.05 | 1.19 | 1.28 | 1.32 | 0.87 | 0.86 |
| `C_D` | 0.03 | 0.08 | 0.17 | 0.30 | 0.45 | 0.63 | 0.82 | 0.90 | 0.77 | 0.88 |

- **Reynolds number.** From 50 000 to 100 000 the lift changes by less than 0.04 and the stall angle not at all (Figure 8). The separation always starts at the leading edge.
- **Drag.** Above about 10° the drag follows `C_L tan α`, and `L/D` lies on `cot α` for every aspect ratio (Figure 15): the force stands normal to the plate. At 20° `C_L tan α` = 0.32 against a measured 0.30.
- **After the stall** the lift falls at once from 1.32 to 0.87, the drag from 0.90 to 0.75, and both stay there to 45°. The normal force is then 1.17 at 40° and 1.23 at 45° (**my calculation** from the table).

**Stall angle and greatest lift against `AR` at Re 100 000, read from Figure 10 (±1° and ±0.02):**

| `AR` | 1.0 | 1.1 | 1.2 | 1.3 | 1.4 | 1.5 | 1.6 | 1.7 | 1.8 | 2.0 | 3.0 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Stall angle | 37° | 31° | 29° | 22° | 20° | 19° | 19° | 17° | 19° | 18° | 18° |
| Greatest `C_L` | 1.30 | 1.29 | 1.22 | 1.03 | 1.03 | 1.00 | 1.02 | 0.91 | 0.97 | 0.97 | 0.98 |
| Torres and Mueller (same figure) | 34°, 1.26 | | | 22.5°, 0.94 at 1.25 | | 20°, 0.88 | | 18°, 0.86 at 1.75 | | 18°, 0.85 | |

Below `AR` 1.6 the stall angle and the greatest lift rise steeply as the plate gets shorter; above 1.6 they hardly change. Liu and Hsiao's greatest lift is about 10 % above Torres and Mueller's, which they explain by their thinner plates with rounded edges.

**Lift slope and vortex term, read from Figure 12 (±0.05).** They fit `C_L = C_Lα α + C_DC α²` from 0° to 15° (α in radians):

| `AR` | 1.0 | 1.2 | 1.4 | 1.6 | 1.8 | 2.0 | 3.0 |
|---|---|---|---|---|---|---|---|
| `C_Lα` per radian | 1.90 | 2.17 | 2.24 | 2.44 | 2.70 | 3.47 | 4.27 |
| `C_DC` | 2.62 | 2.62 | 2.64 | 2.66 | 1.90 | 1.22 | 0.84 |
| Helmbold's slope (**my calculation**) | 1.48 | | | | | 2.60 | 3.37 |

The fitted slope lies 20 % to 30 % above Helmbold's, because a fit over 0° to 15° shares the curvature between the two terms; at 0° the curves follow Helmbold (Figure 11). The quadratic term `C_DC` is about 2.6 up to `AR` 1.6 and falls beyond: the vortex lift fades above `AR` 1.6.

**`L/D`, read from Figure 15.** Best value for `AR` 1 about 5.3 at 5° to 6°. For the other plates the best values scatter between 6 and 15 near 3° to 5° with no order by aspect ratio; at these small forces the balance (range 0.2 kg in drag) seems too coarse (**my conclusion**). Beyond 10° the curves agree with each other and with `cot α`.

**Weight of the evidence.** A careful test with many aspect ratios and stated 95 % confidence intervals, but no wall correction mentioned, no pitching moment, rounded edges unlike paper, and unreliable `L/D` near its best.

## 7. Ng, Kng, Pey and Schlüter: the dart in flight and in the water tunnel

**Source.** B. F. Ng, Q. M. Kng, Y. Y. Pey and J. U. Schlüter, "On the Aerodynamics of Paper Airplanes", 27th AIAA Applied Aerodynamics Conference, San Antonio, 22–25 June 2009, paper AIAA 2009-3958, 16 pages. Read in full on 2026-12-11 from the owner's copy; page 08 lists a web copy.

**The plane (p. 3).** The classic dart from A4 (three folds per side and small winglets), span `b` = 0.16 m, wing area `S` = 0.023 m², `AR` 1.1, leading-edge sweep 67°, mass about 5 g. Schlüter (section 1) uses the same span but `S` = 0.020 m², `AR` 1.28 and 75° of sweep with the nose cut off.

**Flight tests (p. 3, Table 1).** Five planes, three throwers, ten flights each. Speed is distance over time; `L/D` is the distance over the launch height (p. 3), so it contains the energy of the throw; `C_L` follows from the weight and the speed, `C_D` from `C_L` and `L/D`.

| Plane | Speed (m/s) | `L/D` | `C_L` | `C_D` |
|---|---|---|---|---|
| 1 | 4.48 | 4.92 | 0.19 | 0.04 |
| 2 | 4.15 | 4.88 | 0.23 | 0.05 |
| 3 | 5.65 | 4.94 | 0.12 | 0.02 |
| 4 | 4.24 | 5.44 | 0.22 | 0.04 |
| 5 | 6.00 | 5.09 | 0.11 | 0.02 |
| All | 4.90 ± 1.98 | 5.05 ± 1.0 | 0.17 | 0.03 |

Most flights lie between 3 and 6 m/s (Figure 2). The flight Reynolds number is 95 000 on the length (0.297 m at 4.9 m/s).

**Water tunnel (pp. 4–5).** The same tunnel as Schlüter's (0.3 × 0.3 × 1.0 m, up to 0.65 m/s, uniform within 2 %), a three-component balance of 20 N with an error of 0.1 N. Models folded from 0.8 mm aluminium: full scale for the dye pictures at 0.3 m/s (Re 55 000 and 28 000), and a model 0.105 m long for the forces at 0.6 m/s, Re 91 000. The drag of the holding rod was subtracted, that of the fixture was not; the authors call the measured drag too high for that reason.

**Lift of the dart, read from Figure 8 (±0.02; the error bars are about ±0.05 to ±0.08):**

| α | −6° | −1.5° | 3.9° | 7.3° | 12.0° | 14.8° | 20.3° | 29.0° | 32.3° | 36.8° | 42.2° | 45.4° | 50.3° |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `C_L` | −0.14 | 0 | 0.16 | 0.29 | 0.51 | 0.67 | 0.89 | 1.22 | 1.32 | **1.36** | 1.28 | 1.21 | 1.01 |

- At 5° the curve gives 0.20 (**my interpolation**). The text matches the flight `C_L` of 0.17 to an angle of 5°; that is where the docs' "0.17 at 5°" comes from.
- The text says the stall "occurs at about 30°"; the curve rises to 36.8° and falls after it.
- The dart agrees with the 70° deltas of Traub (Re 60 000) and of Wentz and Kohlman (Re 1.15·10⁶) in the same figure.
- **With the centrefold taped over** (Figure 9): 0 at 3°, 0.18 at 8°, 0.35 at 12°, 0.60 at 16°, 0.88 at 21.5°, 1.13 at 30°, 1.23 at 38°, greatest 1.26 at 41°, 1.10 at 47°. The tape left a blunt base; the lift is lower below 20° and the stall later.

**Lift against drag from the balance (Figure 8, right, ±0.01):** (`C_D`, `C_L`) = (0.06, 0.25), (0.085, 0.32), (0.11, 0.41), (0.175, 0.54), (0.225, 0.63), (0.27, 0.70), (0.355, 0.84), (0.47, 0.96). `L/D` is then about 4.2, 3.8, 3.7, 3.1, 2.8, 2.6, 2.4 and 2.0 (**my calculation**); the best is about 4.2 near `C_L` 0.25, about 7°. The flight points lie at `C_L` 0.05 to 0.43 with `L/D` 4 to 6.

**CFD (pp. 8–10).** Fluent, Spalart–Allmaras, 0.95 million cells, three models of the dart (A without a fold, B and C with folds of different depth), nose cut off. `C_L` about 0.30, 0.33, 0.37 at 10° and 0.62, 0.67, 0.69 at 20°; greatest about 0.93 to 0.95 at 35° to 40°; the fold adds about 5 % to the greatest lift. The CFD lies about 30 % below the tunnel at every angle. The paper does not explain this and does not give the reference area of the CFD (**unverified** cause).

**Flow pictures (pp. 6–7).** Dye shows the two leading-edge vortices; the centrefold draws them inward, as in Schlüter's LES. No burst point is given.

**Not in the paper:** pitching moment (the balance measures it, but no value is reported), neutral point, trim, any drag correction for the fixture.

**Ng against Schlüter: why 1.36 and 1.66 (my conclusion).** The two papers come from the same lab and tunnel, but use different darts and areas. Ng's dart has `S` = 0.023 m²; Schlüter's 0.020 m². Scaling Ng's greatest lift to Schlüter's area gives 1.36 × 0.023 / 0.020 = 1.56, which is Schlüter's LES value of 1.55. Schlüter's tunnel value of 1.66 has no wall correction, which he names himself. So the docs' 1.35 near 36° at Re 91 000 (model.md 14.2, known limit 5) is a right reading of Ng for Ng's shape and area. Schlüter's higher numbers do not contradict it: they come mostly from the smaller reference area and the uncorrected walls. What the docs should add is the area (0.023 m²) and that "0.17 at 5°" is the flight value matched to 5°, while the tunnel curve gives 0.20 there.

**Weight of the evidence.** The flight tests are many throws but measure distance over height, not a steady glide. The lift curve is a direct measurement with a stated balance error and a fixture whose drag is not removed; it is the best single curve for a folded A4 dart. The CFD disagrees with the tunnel by 30 % without an explanation and should not be used.

## 8. Torres and Mueller: plates of four planforms and `AR` 0.5 to 2

**Source.** G. E. Torres and T. J. Mueller, "Low-Aspect-Ratio Wing Aerodynamics at Low Reynolds Numbers", *AIAA Journal* 42(5), 2004, pp. 865–873. DOI 10.2514/1.439. Item 6 of [to fetch](12-to-fetch.md). Read in full on 2026-12-11 from the owner's copy; until now all of page 06's Torres and Mueller numbers came second-hand through Ortiz et al.

**What was done (pp. 865–867).** Notre Dame indraft wind tunnel, test section 2 × 2 ft (61 × 61 cm), turbulence below 0.05 %. Lift and drag from a platform balance; normal force and pitching moment from a sting balance at the trailing edge. Four planforms: rectangle, Zimmerman (two half ellipses joined at the quarter chord), inverse Zimmerman (joined at three quarters) and ellipse. `AR` 0.5 to 2 in steps of 0.25. Thickness 5/32 in, which is 1.96 % to 2.60 % of the root chord; the leading and trailing edges are rounded as 5:1 ellipses, not sharp, and the rectangles have flat side edges. Rectangles have a root chord of 8 in up to `AR` 1 and 6 in from 1.25 (Table 1). Re 7·10⁴ to 2·10⁵ on the root chord; the force figures are at 10⁵, the centre-of-lift figures at 1.4·10⁵. All coefficients are corrected for blockage (up to about 10 % near the stall of `AR` 2). Uncertainty about 5 % in the coefficients, ±0.5° to ±0.7° in the angle. **No hysteresis in any measurement** (p. 867); page 06 says only "none at `AR` 1".

**Lift slope against `AR` (Figure 5), rectangles.** They define `C_Lα` as the slope at 0° of a quadratic fit to the lift up to the greatest lift (p. 868). Read per degree (±0.001) and converted: 

| `AR` | 0.5 | 0.75 | 1.0 | 1.25 | 1.5 | 1.75 | 2.0 |
|---|---|---|---|---|---|---|---|
| `C_Lα` per degree | 0.0128 | 0.0217 | 0.0278 | 0.0341 | 0.0373 | 0.0445 | 0.0508 |
| `C_Lα` per radian | 0.73 | 1.24 | 1.59 | 1.95 | 2.14 | 2.55 | 2.91 |
| `K_p` (Figure 10) | 0.80 | 1.25 | 1.60 | 1.85 | 2.10 | 2.35 | 2.60 |
| Helmbold (page 06) | 0.773 | 1.139 | 1.483 | 1.802 | 2.094 | 2.361 | 2.603 |

They compare three formulas: Prandtl's lifting line with a two-dimensional slope of 5.3743 per radian measured on plates of this thickness and edge (their Eq. 1), Lowry and Polhamus (Eq. 2), and Hoerner and Borst's `C_Lα = 1 / (36.5/AR + 2 AR)` per degree (Eq. 3), which fits best (0.026 and 0.045 per degree at `AR` 1 and 2, **my evaluation**); the efficiency factors that fit are 50 % to 80 %. They say a straight line would give larger slopes and that a linear theory is of limited value for these wings (p. 868).

**The nonlinear fits (Eqs. 5, 7, 8).** `C_L = K_p sin α cos² α + K_v cos α sin² α` with `K_v` fixed at π for all planforms and `AR`; `C_D = C_D0 + K C_L²` (Lamar's drag form, their Eq. 6, fitted poorly); `(C_M)_LE = x_p K_p sin α cos α + x_e K_v sin² α` with `x_p` fixed at 0.25 of the mean chord and `x_e` fitted. The average `C_D0` of all wings is about 0.015 (p. 869). The fits hold up to the angles of Figure 6.

**Fit constants by planform, read from Figures 6, 10, 11, 12 (±0.03 in `K_p`, ±0.01 in `K` and `x_e`, ±1° in the angle):**

| `AR` | 0.5 | 0.75 | 1.0 | 1.25 | 1.5 | 1.75 | 2.0 |
|---|---|---|---|---|---|---|---|
| Fit holds up to (Figure 6) | 35° | 33° | 28° | 20° | 15° | 14° | 13° |
| `K_p`, rectangle | 0.80 | 1.25 | 1.60 | 1.85 | 2.10 | 2.35 | 2.60 |
| `K_p`, Zimmerman | 0.60 | 0.85 | 1.15 | 1.60 | 1.95 | 2.25 | 2.50 |
| `K_p`, inverse Zimmerman | 0.70 | 1.10 | 1.45 | 1.80 | 2.15 | 2.40 | 2.65 |
| `K_p`, ellipse | 0.70 | 1.10 | 1.30 | 1.70 | 2.05 | 2.35 | 2.60 |
| `K`, rectangle | 0.67 | 0.565 | 0.53 | 0.485 | 0.425 | 0.405 | 0.375 |
| `x_e`, rectangle | | 0.38 | 0.46 | 0.45 | 0.37 | 0.44 | 0.49 |
| `x_e`, Zimmerman | | 0.25 | 0.27 | 0.27 | 0.23 | 0.24 | 0.26 |
| `x_e`, inverse Zimmerman | | 0.34 | 0.33 | 0.29 | 0.26 | 0.28 | 0.36 |
| `x_e`, ellipse | | 0.29 | 0.29 | 0.28 | 0.24 | 0.30 | 0.30 |

`x_e` is where the vortex share of the lift acts, as a fraction of the mean chord behind the leading edge. On rectangles it lies at 0.37 to 0.49, near mid-chord; on the other planforms at 0.23 to 0.36. Figure 12 starts at `AR` 0.75.

**Greatest lift and its angle, read from Figures 13 and 14 (Re 10⁵; ±0.02 and ±1°):**

| `AR` | 0.5 | 0.75 | 1.0 | 1.25 | 1.5 | 1.75 | 2.0 |
|---|---|---|---|---|---|---|---|
| Rectangle | 1.33 at 44° | 1.28 at 37° | 1.25 at 34° | 0.92 at 22° | 0.89 at 20° | 0.84 at 18° | 0.82 at 18° |
| Zimmerman | 1.29 at 46° | 1.20 at 38° | 1.22 at 38° | 1.22 at 36° | 1.23 at 34° | 0.75 at 17° | 0.72 at 15° |
| Inverse Zimmerman | 1.27 at 46° | 1.33 at 40° | 1.28 at 36° | 1.13 at 29° | 0.86 at 19° | 0.74 at 15° | 0.69 at 13° |
| Ellipse | 1.33 at 46° | 1.31 at 39° | 1.25 at 37° | 1.25 at 37° | 1.25 at 34° | 0.69 at 14° | 0.67 at 13° |

The greatest lift falls in a step, not smoothly: for rectangles between `AR` 1 and 1.25, for the ellipse and Zimmerman between 1.5 and 1.75. Below the step the plate keeps its lift to 34° to 46°; above it, to 13° to 22°. The authors connect the later stall of ellipses and Zimmerman wings with their rounded leading-edge outline (p. 871). The angle of the greatest lift lies 4° to 9° above the angle up to which the fit holds (rectangles: 44° against 35°, 34° against 28°, 18° against 13°): the table of Figure 6 is not the stall.

**Lift, drag and moment of one rectangle (Figure 7, Re 10⁵, ±0.01):** `C_L` 0.21 at 5°, 0.455 at 10°, 0.70 at 15°; `C_D` 0.025 at 0°, 0.037 at 5°, 0.107 at 10°, 0.24 at 15°; `(C_M)_LE` −0.045, −0.115, −0.24 at 5°, 10°, 15°. The caption says `AR` 1.00, but its slope (0.042 per degree) and its end at 15° fit `AR` 1.5 to 1.75 in Figures 5 and 6, not `AR` 1 (0.028 per degree, fit to 28°). Which is right I cannot tell (**unverified**). From these numbers the centre of pressure lies 0.21, 0.25 and 0.33 of the chord behind the leading edge at 5°, 10°, 15° (**my calculation**, `(C_M)_LE / C_N`).

**Centre of lift `h_CL` (Figures 15 to 21, Re 1.4·10⁵).** `h_CL` is the distance of the centre of pressure behind the leading edge of the mean chord, over the mean chord; its uncertainty is 4 % to 6 %. Rectangles, read from Figures 15 to 18 (±0.01):

| α | 0° | 5° | 10° | 15° | 20° | 30° | 40° |
|---|---|---|---|---|---|---|---|
| `AR` 0.75 | 0.145 | 0.20 | 0.23 | 0.27 | 0.30 | 0.32 | 0.35 |
| `AR` 1.0 | 0.17 | 0.21 | 0.24 | 0.29 | 0.31 | 0.35 | 0.40 |
| `AR` 1.5 | 0.18 | 0.21 | 0.23 | 0.33 | 0.36 | 0.37 | 0.38 |
| `AR` 2.0 | 0.195 | 0.22 | 0.25 | 0.36 | 0.37 | 0.365 | 0.37 |
| Li et al. law (5.6), plate without ends, Re 3000 ([page 16](16-flight-modes.md#their-model)) | 0.20 | 0.23 | 0.31 | 0.38 | 0.38 | 0.37 | 0.39 |

- At 0° every plate has its centre ahead of the quarter chord: 0.145 to 0.20. The shorter the plate, the further forward.
- With the angle it moves back: steeply on short plates (`AR` 0.75 from 0.145 to 0.35), in a step on `AR` 1.5 and 2 (flat to 10°, then 0.11 back between 10° and 17°, flat again beyond 20°). The step is where these plates stall.
- The authors explain the move by the vortex lift of the side edges, which grows with the angle and acts further back (p. 872). Zimmerman and elliptic wings have their centre further forward than rectangles, which they relate to weaker tip vortices.
- **Against Li et al. (my comparison).** For `AR` 2 the curve has Li's shape: about 0.20 at 0° and about 0.37 after the stall. It moves later (at 12° to 17° against Li's 5° to 15°) because the plate stalls later. Shorter plates never reach Li's flat part below 20°. So the centre-of-pressure law of the model, which shifts Li's curve by `α · 14° / (14° + Δ)`, has the right kind of behaviour; its starting point at 0° should be about 0.20, not 0.25 (see [page 16](16-flight-modes.md#what-this-means-for-the-flight-model), point 4).

**`L/D` (Figure 4, `AR` 0.75).** The rectangle, inverse Zimmerman and ellipse beat the Zimmerman wing above 15°. The paper gives no table of the best `L/D`. With `C_D0` 0.015 and `K` of 0.38 to 0.67 the drag polar gives a best `L/D` of 0.5/√(`C_D0` `K`) = 6.7 at `AR` 2 and 5.0 at `AR` 0.5 (**my calculation**, valid only where the fits hold).

**Weight of the evidence.** The most complete single study of low-`AR` plates: four planforms, seven aspect ratios, blockage corrected, stated uncertainty, moments measured. Its plates are 2 % thick with rounded edges, unlike a sharp paper edge, and its Re (10⁵) lies at the top of a paper plane's range. The rounded edges likely delay separation and raise the greatest lift (Liu and Hsiao, thinner, find about 10 % more; Li et al. find the centre of pressure further forward on a sharp plate at Re 3000).

## 9. Ismail et al.: CFD of three paper gliders

**Source.** N. I. Ismail, Z. Mohd Ali, I. S. Ishak, R. M. Noor and R. Rabilah, "Aerodynamic Performances of Paper Planes", *Journal of Advanced Research in Fluid Mechanics and Thermal Sciences* 77(1), 2021, pp. 124–131. DOI 10.37934/arfmts.77.1.124131. Read in full.

**What was done.** ANSYS CFX, RANS with k-ω SST, about 300 000 tetrahedral cells, half model with a symmetry plane, Re 100 000 on the chord, α from −5° to 40° in steps of 2°. No experiment and no validation. Three paper planes, "Glider", "Wide Stunt Glider" and "Stunt", at 12.5, 8.6 and 11.7 m/s.

| Plane | Chord | Area | `AR` | Greatest `C_L` | `C_D,min` | Best `L/D` |
|---|---|---|---|---|---|---|
| Glider | 121 mm | 31.3 cm² | 2.79 | 1.246 at 32° | 0.0246 | 5.45 at 5° (`C_L` 0.269) |
| Wide Stunt Glider | 166 mm | 131.7 cm² | 3.79 | 1.136 at 30° | 0.0133 | 6.32 at 2° (`C_L` 0.108) |
| Stunt | 123 mm | 74.5 cm² | 3.59 | 1.067 at 25° | 0.0185 | 5.94 at 2° (`C_L` 0.138) |

**Problems.** Table 1 does not add up: 31.3 cm² with `AR` 2.79 gives a span of 9.3 cm, which with a 121 mm chord cannot have that aspect ratio (**my check**). The speeds are two to three times those of paper planes. Parts of the text speak of a "morphing MAV wing" and seem to come from another study. No grid study.

**Use.** None as data. The greatest lift near 30° for `AR` near 3 contradicts every measurement on plates of that `AR` (stall near 18°, sections 6 and 8), which points to the RANS model, not to the planes.

## 10. Smaller sources

- **Obayashi, Junge, Ilić and Hughes, "Robot designer for paper airplanes"**, *Scientific Reports* 13, 4212, 2023, DOI 10.1038/s41598-023-31395-0. Already summarised on [page 08](08-planes-and-throws.md) and [page 09](09-prior-art.md). The full text adds the method numbers: 160 g/m² paper cut to a six-cornered wing of 200 cm² that fits on A4, total mass 6 g, launched horizontally from 1.4 m by two wheels at 160 RPM, filmed by two 30 fps cameras at 1280 × 720. The landing points lie between 1 and 5 m. It still gives no launch speed in m/s. Nothing for the force model; its three behaviour classes (nose dive, glide, recovery glide) and the spread of one design over five throws are a check for the program's own spread.
- **Su, "Aerodynamics of Paper Airplanes: From Basic Physics to Biomimicry Research"**, *Highlights in Science, Engineering and Technology* 119, 2024, pp. 641–644. A short review without measurements, figures of its own or numbers. Nothing usable.
- **Lou, "Paper airplane aerodynamics analysis"** (a school report, SMA Negeri 1 Tanjung Jabung Barat, undated). Three planes of 4.2 to 4.8 g, ten throws each: 3.0 m in 1.06 s, 4.7 m in 1.76 s and 8.38 m in 3.18 s. It derives a "launch speed" as distance over time and a drag coefficient of 0.39 from weight equals drag, and estimates the lift coefficient; the physics is wrong in places (drag set equal to weight). The throw distances are plausible but carry no launch height or speed. Nothing usable.
- **Carlberg, Davis, Martinez, Thrall and Streletzky, "What Paper Airplane Flies the Farthest?"** (poster, Cleveland State University, undated). Eight designs from printer paper, two throwers: mean distances of 12 to 28 ft (3.7 to 8.5 m) with standard deviations of 1 to 8.5 ft; one thrower's distances are 1.2 to 1.9 times the other's for the same plane. No speeds, angles or masses. Its only finding we can use is the size of the spread between throwers.

## Our model beside the papers

The numbers of the model come from `paper-cli` (the release build of 2026-12-11) and from the flight docs. Run:

```sh
paper-cli --plane dart --speed 6 --elevation 0 --report dart.json
paper-cli --program crates/paper-fold/presets/classic_dart.ron --speed 6 --elevation 0 --report classic_dart_preset.json
```

`--plane dart` is the hand-made fixture: flat, without a bend at the trailing edge, so it balances at 0.0° and its report has no glide. The preset `classic_dart.ron` is the trimmed classic dart of the docs. The report holds the stall angle, the trim angle, the glide at trim, the centre of mass and the neutral point. It does **not** hold the lift slope, the lift at a given angle, the best `L/D` or the angle of the best `L/D`; for those I quote the flight docs and say where.

**The shapes differ.** Our classic dart is a narrow dart: span 108 mm, length 312 mm, wing `AR` 0.63, keel a triangle 58 mm deep at the tail with its walls together ([model.md, the scale](../flight/model.md#the-scale) and [Yaw and roll](../flight/README.md#yaw-and-roll)). Schlüter's dart is the wide dart: span 160 mm, `AR` 1.28, keel 35 mm deep and open about 80°, nose cut off. The docs' "wide dart of the corpus" is the closer match; its lift comes from the [D13](../flight/README.md#d13-validation-before-tuning) validation table.

| Quantity | Schlüter | Our model | Source of the model value |
|---|---|---|---|
| `AR`, span | 1.28, 160 mm | classic dart 0.63, 108 mm | model.md |
| Lift slope, 0° to 10° | 2.6 per radian (tunnel), 2.9 (LES) | classic dart about 1.15 per radian | model.md 14.3 (not in the report) |
| `C_L` at 5°, wide dart | 0.25 (tunnel ±0.1), 0.28 (LES) | 0.16 | [D13](../flight/README.md#d13-validation-before-tuning) validation table |
| `C_L` at 20°, wide dart | 0.98 (tunnel), 1.03 (LES) | 0.80 | [D13](../flight/README.md#d13-validation-before-tuning) validation table |
| Greatest `C_L` and its angle, wide dart | 1.55 to 1.66 at 40° | 1.07 near 29° | known limit 5 |
| Stall angle, classic dart | (wide dart: about 40°) | 36.5° | report (preset); 36.0° for the fixture |
| Best `L/D` and its angle | 9.5 at 5° or below (LES, drag likely too low); flight tests 4 to 6 | wide dart 4.1 at 8° | known limit 5 (not in the report) |
| `L/D` in the trimmed glide | not given | 2.5 (glide 6.9 m/s, 22° below the horizon) | report (preset) |
| Trim angle | not given | 5.0° (preset), 0.0° (fixture) | report |
| Neutral point | not given | 56.4 % of the length behind the nose (preset), 56.3 % (fixture); centre of mass 52.4 % | report |
| Drag due to lift | about `C_L tan α` | `C_L tan α`, no suction at the edge | model.md section 5 |
| Ng et al. (same lab, 2009; `S` 0.023 m², `AR` 1.1, 67° sweep), `C_L` at 5°, 15°, 20° | 0.20 (curve; 0.17 is the flight value matched to 5°), 0.67, 0.89 | wide dart 0.16, 0.57, 0.80 | [D13](../flight/README.md#d13-validation-before-tuning) validation table |
| Ng et al., greatest `C_L` | 1.36 at 37° (1.56 on Schlüter's area) | wide dart 1.07 near 29° | known limit 5 |
| Ng et al., `L/D` from the balance | about 4.2 at `C_L` 0.25 (7°), 3.7 at 0.41 (10°); drag too high by the authors' own account | wide dart 4.1 at 8° | known limit 5 |
| Ng et al., flight tests (distance over launch height) | 5.05 ± 1.0 at 4.9 m/s, `C_L` 0.17 | classic dart 2.5 at trim (6.9 m/s) | report (preset) |

**Against Liu and Hsiao and Torres and Mueller (plain rectangular plates):**

| Quantity | Liu and Hsiao (Re 10⁵, 1.5 % thick) | Torres and Mueller (Re 10⁵, 2 % thick, rounded edges) | Our model | Source of the model value |
|---|---|---|---|---|
| Lift slope at 0°, `AR` 0.5, 1, 2, per radian | `AR` 1: 1.90; 2: 3.47 (fit to 15°, too high at 0°) | 0.73, 1.59, 2.91 (`K_p`: 0.80, 1.60, 2.60) | 0.771, 1.455, 2.466 | model.md, lift slopes of rectangles |
| `C_L` of `AR` 1 at 10°, 15°, 20°, 30° | 0.40, 0.62, 0.87, 1.19 | fit with `K_p` 1.60: 0.36, 0.59, 0.83, (1.28 at 30°, beyond the fit's 28°) (**my evaluation**) | 0.34, 0.55, 0.78, 1.17 | model.md, [Lift and stall of plain wings](../flight/model.md#lift-and-stall-of-plain-wings) |
| Greatest `C_L`, `AR` 0.5 | | 1.33 at 44° | 1.10 at 36.5° | README, greatest lift of flat plates |
| Greatest `C_L`, `AR` 1 | 1.30 at 37° to 38° | 1.25 at 34° | 1.19 at 32° | same |
| Greatest `C_L`, `AR` 1.5 | 1.00 at 19° | 0.89 at 20° | 0.88 at 22° | same |
| Greatest `C_L`, `AR` 2 | 0.97 at 18° | 0.82 at 18° | 0.89 at 20° | same |
| Stall by `AR`: middle of the blend (`ATTACHED_UP_TO` + 9°) for `AR` 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 3 | measured stall –, –, 37°, about 25°, 19°, 18°, 18°, 18° | angle of greatest lift 44°, 37°, 34°, 22°, 20°, 18°, 18°, – | 44°, 42°, 37°, 29°, 24°, 23°, 22°, 19° | model.md, [stall by aspect ratio](../flight/model.md#the-stall-angle-depends-on-the-aspect-ratio) (table, `AR` 3 from `5° + 8° · 2/AR`) |
| Centre of pressure at 0°, behind the leading edge | | 0.145 (`AR` 0.75), 0.17 (1), 0.195 (2) | 0.223 (`AR` 3 plate; page 16) | trims of `weighted-plate`, [page 16](16-flight-modes.md#the-models-map-on-their-paper-plane) |
| Normal force after the stall, `AR` 1, at 40° and 45° | 1.17, 1.23 | (to 50° only in Figure 3, not read) | 0.88, 0.93 from the plate formula with `C_90` 1.15 | model.md formulas (16) and (17), **my evaluation** |
| `C_D0` | | about 0.015 (mean of all wings) | friction 0.016 to 0.023 at Re 10⁵ to 3·10⁴ | model.md (26) |
| `L/D` of `AR` 1, best | about 5.3 at 5° to 6° | about 5.6 from the fitted polar (`C_D0` 0.015, `K` 0.53, **my calculation**) | 4.7 | model.md, same table |

## What this means for the flight model

In order of weight. Each point says what was measured, what I conclude, and what I would change or check.

1. **A dart stalls too early in the model, because its stall rule is for rectangles.**
   - *Measured:* the wide dart and the flat delta of `AR` 1.28 hold their lift to about 40° (Schlüter, tunnel and LES), the 70° deltas of Traub and of Wentz and Kohlman to 35° to 40°, Chang's CFD to 37.5° and 40°, Ng's dart to 37°. A rectangle of the same `AR` stalls near 22° to 25° (Liu and Hsiao; Torres and Mueller 22° at `AR` 1.25). Torres and Mueller add that the outline alone moves the stall: elliptic and Zimmerman plates of `AR` 1.25 and 1.5 keep a lift of 1.22 to 1.25 up to 34° to 37°, where rectangles of the same `AR` stall at 20° to 22° with 0.9.
   - *Model:* the wide dart reaches its greatest lift of 1.07 near 29°, 0.59 below Schlüter's tunnel value and 0.48 below his LES; the delta of `AR` 2 stalls at 21° against 32° measured (model.md table). The stall rule depends on the aspect ratio only.
   - *Change:* let the stall angle of a sheet depend on the sweep and the outline of its leading edges as well, not on `AR` alone. For a swept sharp edge the flow over the wing breaks down when the vortex bursts, near 35° to 40° for 70° to 75° of sweep; take the larger of the rectangle rule and a sweep rule. *Test:* a flat plate of Schlüter's outline (75° sweep, `AR` 1.28) reaches `C_L` of at least 1.35 between 35° and 40°.

2. **The drag model is right in kind: no suction at the edge.**
   - *Measured:* Schlüter's LES drag equals `C_L tan α` within 0.01 from 10° to 30°; Liu and Hsiao's plates follow `cot α` above 10° at every `AR`; Ortiz et al. (page 06) found the same.
   - *Conclusion:* the model's choice to keep only the normal force ([model.md section 5](../flight/model.md#5-attached-flow-the-vortex-lattice), consequence 1) is supported by two more sources. A suction term should not be added. The open question is the friction at small angles, where Schlüter's LES drag (about 0.005 beyond `C_L tan α`) is too low to be trusted and the flight tests give `L/D` 4 to 6.

3. **The lift of a dart at glide angles is open by up to 50 %.**
   - *Measured:* at 5°, the wide dart has `C_L` 0.25 ± 0.11 (Schlüter's tunnel), 0.28 (LES), 0.20 (Ng's tunnel curve, read from Figure 8; the 0.17 in the docs is the flight value); Polhamus' analogy for a flat delta of `AR` 1.28 gives 0.17, and Schlüter's flat delta 0.22. On a common area of 0.020 m² Ng's 0.20 becomes 0.23. The model's wide dart has 0.16.
   - *Conclusion:* the model sits at the low end, near Polhamus, 20 % below Ng's curve and 40 % below Schlüter's LES. The balance cannot decide it: its error at 5° is as large as the lift. The LES is the best single number but has not been checked against a measurement at that angle. I would not tune to it yet.
   - *Check:* the potential part of the classic dart's lift at 5° is 0.061 (model.md) against `K_p sin α cos² α` = 0.085 for a delta of `AR` 0.63 by Polhamus (**my calculation**, `K_p` 0.98 interpolated). Half of that gap could be the bent trailing edge of the preset. A test that flies a flat delta of `AR` 0.63 and 1.28 and compares its lift at 5° and 10° with Polhamus' `K_p` would separate the two causes; model.md reports such deltas 0 % to 14 % low in slope.

4. **The square plate has 10 % to 15 % more lift below 20° than the model, and more normal force after the stall.**
   - *Measured:* Liu and Hsiao, `AR` 1: 0.40, 0.62, 0.87 at 10°, 15°, 20° and 1.30 at 37° to 38°; the model gives 15 %, 11 % and 10 % less, and 1.19 at 32°. Torres and Mueller's fit for `AR` 1 gives 0.36, 0.59, 0.83 (the model 5 % to 7 % less) and a greatest lift of 1.25 at 34°; for `AR` 0.5 their greatest lift is 1.33 at 44° against the model's 1.10 at 36.5°. After the stall the measured normal force is 1.17 to 1.23 at 40° to 45°; the plate formula gives 0.88 to 0.93. Ortiz et al. (page 06) show a peak of 1.1 to 1.25 between 35° and 45° for `AR` 0.4 to 1.0 as well.
   - *Conclusion:* two sources now put the model's lift of short plates 5 % to 15 % low below the stall; Mizoguchi et al., the model's own reference, are lower than Liu and Hsiao, whose rounded edges may add lift. The post-stall deficit at `AR` near 1 is about a quarter and is backed by two sources; page 06 judged Lindenburg's form 10 % high for `AR` 2.5 to 3.6, so the error depends on the aspect ratio.
   - *Change:* give `C_90` or the shape of formula (16) a peak for `AR` below about 1.6, fitted to Ortiz et al. and Liu and Hsiao. *Test:* a plate of `AR` 1 at 40° and 45° has a normal force of 1.1 to 1.25.

5. **The stall angles by aspect ratio agree within 5° for `AR` 1.25 to 2, and within 1° at `AR` 0.5 (Torres and Mueller), 1 (Liu and Hsiao) and 3.**
   - *Measured:* Liu and Hsiao (table above) and Torres and Mueller agree with each other within 3°. Torres and Mueller's angles of greatest lift for rectangles are 44°, 37°, 34°, 22°, 20°, 18°, 18° for `AR` 0.5 to 2. The table of their Figure 6 (35° to 13°) is the angle up to which their fit holds, 4° to 9° below these; [model.md](../flight/model.md#the-stall-angle-depends-on-the-aspect-ratio) calls it "measured stall angles", the README correctly "attached up to".
   - *Model:* the middle of the blend lies 0° to 7° late (44°, 42°, 37°, 29°, 24°, 23°, 22° against 44°, 37°, 34°, 22°, 20°, 18°, 18°), most at `AR` 1.25. Since the blend passes over several degrees, the greatest lift still comes within 2° of the measured angle for `AR` 1.5 and 2 (22° and 20°). No change needed now; `AR` 0.75 and 1.25 are the cases to check.

6. **An open keel changes little at glide angles, and may keep the nose down above 30°.**
   - *Measured (CFD only):* the 80° V has 0.05 more lift and 6 % to 10 % more drag than a fin; its `L/D` is 2 % to 4 % lower; its pitching moment stays nose-down at 37.5° where the fin's turns nose-up. Schlüter's simulation shows the open V adds 18 % to 35 % lift against no keel at all.
   - *Conclusion:* the program's keel walls at 10° to 30° and the owner's real dart with its keel open are inside the range where the force changes are a few per cent; modelling the gap as a channel would not change a glide visibly. The model has no mechanism by which a keel draws the wing's vortex inward, and none for a backward vortex in the channel; neither is measured.
   - *Check (cheap):* in the model, compare the classic dart with keel walls together and 80° apart: lift at 10° and 20° (expect +0.02 to +0.05) and the pitching moment at 30° to 40°. If the model shows no difference, that is consistent with the sizes above for lift; for the moment, a measurement would have to decide.

7. **The ground-effect text in the flight docs uses the misprinted formula.**
   - *Measured (theory):* Phillips and Hunsaker show McCormick's `(16 h/b)²` form is a misprint. Their fits remove 49 %, 23 % and 9 % of the induced drag at `h/b` 0.1, 0.25 and 0.5; model.md 14.4 uses 28 %, 6 % and 2 %; Prandtl's factor on page 06 removes 66 %, 42 % and 23 %.
   - *Conclusion:* the reduction is two to four times larger than model.md says, and still small for a flight from shoulder height: the classic dart (span 108 mm) is below a quarter span for its last 27 mm. A slow glider of `AR` 4 to 6 gains 6 % to 9 % lift at the same angle at a quarter span and 13 % to 19 % at a tenth. For a dart the fits are outside their range, and our model's drag due to lift is `C_L tan α`, not the induced drag of lifting-line theory, so the induced-drag ratio does not apply to it directly (**my conclusion**). If ground effect is modelled, it should reduce the downwash (raise the effective angle) rather than scale a drag term.
   - *Change:* correct the numbers in model.md 14.4 and page 06 (see below). Do not model it yet.

8. **The lift slope at `AR` 2 may be 15 % low, and the docs compare it with the wrong number.**
   - *Measured:* Torres and Mueller's slope at 0° (from a quadratic fit) is 0.73, 1.59 and 2.91 per radian at `AR` 0.5, 1, 2; their Polhamus constant `K_p` is 0.80, 1.60, 2.60. Liu and Hsiao's fitted slope at `AR` 2 is 3.47.
   - *Model:* 0.771, 1.455, 2.466. Against `K_p` that is 4 % to 9 % low, as the docs say; against the slope at 0° it is 6 % high, 8 % low and 15 % low.
   - *Conclusion:* the docs should name the number `K_p`. Which of the two the lattice should match depends on whether the vortex term is counted separately: the model adds `K_v sin² α` on top of the lattice, as Polhamus does, so `K_p` is the right comparison and the model is close to it. No change; correct the label.

9. **The centre of pressure at small angles lies ahead of the quarter chord on every plate measured.**
   - *Measured:* Torres and Mueller, rectangles at Re 1.4·10⁵: 0.145, 0.17, 0.18, 0.195 behind the leading edge at 0° for `AR` 0.75, 1, 1.5, 2. Li et al. (page 16): 0.20 on a plate without ends at Re 3000.
   - *Model:* 0.223 on the 5 × 15 cm plate (`AR` 3), from the trims of `weighted-plate` (page 16).
   - *Conclusion and test:* see [page 16, point 4](16-flight-modes.md#what-this-means-for-the-flight-model). A rectangle of `AR` 1 in the model should have its centre near 0.17 at 0° and move back to 0.3 by 20°.

10. **Flutter, tumbling and flight modes are now on [page 16](16-flight-modes.md).** Montes Gomez and Sumner have no forces or frequencies, and MacIsaac no numbers. The neutral point of a dart (our 56.4 %) and its trim are not in any of the papers of this page. A textbook check remains: slender-wing theory puts the centre of pressure of a flat delta at two thirds of its length; a test that flies a flat delta plate in the model and compares its neutral point with that would check the lattice on this shape (**my suggestion**, not from these papers).

## What should change on other pages

I did not edit these pages; these are the changes I proposed. The list stays as the record of what was wrong. *Made on 2026-12-11* (a later round): every change to pages 06, 08, 11 and 12 below, each marked in place on the page it corrects with "corrected 2026-12-11" or "added 2026-12-11". Two deviations: the Torres and Mueller row for the DTIC report stays in the Failed downloads of 06 (the report holds the complete data set); the Ng item proposed for page 12 is not a new item because Ng et al. is fetched and read (section 7). The changes to the flight docs (last bullet) were also made on 2026-12-11.

- **[06: aerodynamic data](06-aerodynamic-data.md):**
  - Ground effect: replace "the full paper of Phillips and Hunsaker could not be read" with the fits of section 3 and the table of ratios; note that Prandtl's factor gives about twice the reduction of the modern fits and check how Wieselsberger defines `h`. Remove the row of Phillips and Hunsaker from Failed downloads.
  - Add Liu and Hsiao to the thin-plate section (stall and greatest lift against `AR`, the post-stall normal force of `AR` 1), and to the open question "Separated normal force between stall and 90°": the peak for `AR` below 1.6 is now measured by two sources. Remove Liu and Hsiao from Failed downloads.
  - "Keel and interference": add Schlüter and Chang et al. (no longer "no study").
  - "`K_v` for delta wings at Re 1e4 to 1e5": Schlüter's flat delta at Re 75 000 matches Polhamus' constants within 0.05 from 10° to 30°.
  - "Measurements of real paper planes": add Schlüter's dart and its flight tests.
- **[08: planes and throws](08-planes-and-throws.md):** in the sources and the glide data, add Schlüter (water tunnel Re 75 000, about 5 m/s flight speed, flight-test `L/D` 4 to 6) and the geometry of the wide dart (span 160 mm, 75° sweep, keel 35 mm deep). MacIsaac adds nothing; Collins' WIRED video could be read as frames like Toda's.
- **[11: flow solvers](11-flow-solvers.md):** two flow simulations of the dart now exist (LES and RANS). Their cost (1.6 to 8 million cells, 20 flow-through times) and their spread (15 % between RANS and the tunnel; LES within the balance error) are data for the question of a reference solver ([request 67](../REQUESTS.md#r67)). The LES lift table is a reference the fast model could be tested against, with the caveats of section 1.
- **[12: to fetch](12-to-fetch.md):** items 7 (Phillips and Hunsaker) and 12 (Liu and Hsiao) are read; move them to "Left out" with a link to this page. Item 17 (McCormick) is no longer needed: Phillips and Hunsaker quote both versions. A new item: Ng, Kng, Pey et al., "On the aerodynamics of paper airplanes", 27th AIAA Applied Aerodynamics Conference, 2009 (AIAA 2009-3958), for its flight tests and its own dart lift curve; 08 lists a copy, but its numbers disagree with Schlüter's from the same tunnel.
- **06, Torres and Mueller (second batch):** the section can now cite the paper first-hand: Re 7·10⁴ to 2·10⁵ (not "7e4 to 1e5"); the plates are 2 % thick with 5:1 elliptic edges, not sharp; no hysteresis in any measurement (not only at `AR` 1); the stall-angle column is the limit of the fit, the greatest lift comes 4° to 9° later (section 8 table); `K_p` 0.80 at `AR` 0.5 by my reading against 0.831 (within the reading error), `K` 0.425 at `AR` 1.5 against 0.417. "Aerodynamic centre against `AR`" is no longer unread: the `h_CL` table of section 8. Remove both rows of Torres and Mueller from Failed downloads.
- **08: planes and throws:** add Obayashi et al.'s method numbers (section 10) to the robot row; Ng's flight tests are now read first-hand (Table 1 of section 7).
- **12: to fetch:** item 6 (Torres and Mueller) is read; the DTIC report stays open for the complete data set (Ref. 24 of the paper, Torres' thesis). The Ng item proposed below is read.
- **Flight docs (not in my scope):** the README table "Lift slope of rectangular wings" and model.md section 13 call 0.831, 1.59, 2.59 "measured lift slope": these are `K_p`; the measured slope at 0° is 0.73, 1.59, 2.91 (point 8). Model.md's line "The table values are measured stall angles" should say "angles up to which the fit of attached flow holds". The validation rows for Ng et al. should give 0.20 at 5° from the curve (or say that 0.17 is the flight value), the area 0.023 m², and 1.36 near 37°. [model.md 14.4](../flight/model.md#144-ground-effect) uses the misprinted McCormick factor; [model.md 14.2](../flight/model.md#142-the-leading-edge-vortex) and known limit 5 cite 1.35 near 36° as the dart's greatest lift, which Schlüter's same-lab data put at 1.55 (LES) to 1.66 (tunnel, uncorrected).

## What stays open

- **The lift of a dart from 0° to 10°.** No measurement with an error below 0.05 in `C_L` exists in these papers. A wind-tunnel or free-flight measurement of a paper dart would settle points 3 and 6.
- **Pitching moment and neutral point of a dart.** None of the papers measures them; Chang's simulated values lack a reference length.
- **The keel between closed and fully open.** No data for 10° to 40°.
- **Reference area of Schlüter's coefficients.** Not stated; Figures 18 and 20 differ by the ratio of the two plausible areas.
- **Ground effect for `AR` below 4.** No fit covers it; lifting-line theory does not hold there.
- **Flutter and tumbling of a sheet.** Not in these papers; see [page 16](16-flight-modes.md#what-stays-open).
- **Torres and Mueller's Figure 7.** Labelled `AR` 1, but its slope and range fit `AR` 1.5 to 1.75.
- **A plate with a sharp edge at Re 10⁴ to 10⁵.** Every low-`AR` measurement here has rounded edges and is 1.5 % to 2.6 % thick; paper is 0.1 mm thick with a square edge.
- **What I could not read:** in the second batch, the post-stall part of Torres and Mueller's Figure 3 for single aspect ratios (the symbols overlap) and their Figures 8 and 9 in detail; Ng's lift at 26.4° (two symbols overlap, about 1.11). In the first batch nothing was unreadable. The flight-test points in Schlüter's Figure 19 are too dense to read singly; I give their range. Liu and Hsiao's Figure 15 colours for `AR` 1.1 to 1.8 are hard to tell apart, so I give only the range of their best `L/D`. Chang's final volume and pages are not on the copy.

## Sources

1. J. U. Schlüter, "Aerodynamic study of the dart paper airplane for micro air vehicle application", *Proc. IMechE Part G: J. Aerospace Engineering* 228(4), 2014, pp. 567–576. DOI 10.1177/0954410013476778.
2. M. Chang, X. Feng, Y. Zhang, X. Zhang, J. Bai, "Flow analysis on the ventral gap of a paper airplane", *Proc. IMechE Part C: J. Mechanical Engineering Science*, 2020, online first, pp. 1–10. DOI 10.1177/0954406220946076.
3. W. F. Phillips, D. F. Hunsaker, "Lifting-Line Predictions for Induced Drag and Lift in Ground Effect", *Journal of Aircraft* 50(4), 2013, pp. 1226–1233. DOI 10.2514/1.C032152.
4. E. Montes Gomez, D. Sumner, "The wake of a rectangular flat plate", *Fluid Dynamics Research* 54, 2022, article 065504, 23 pp. DOI 10.1088/1873-7005/acabe3.
5. D. MacIsaac, "Fluid Dynamics and Paper Airplane Design: 'Aerodynamics Explained by a World Record Paper Airplane Designer' with an Introduction to the Coandă Effect", *The Physics Teacher* 58, 2020, p. 687. DOI 10.1119/10.0002751.
6. Y.-C. Liu, F.-B. Hsiao, "Aerodynamic Investigations of Low-Aspect-Ratio Thin Plate Wings at Low Reynolds Numbers", *Journal of Mechanics* 28(1), 2012, pp. 77–89. DOI 10.1017/jmech.2012.8.
7. B. F. Ng, Q. M. Kng, Y. Y. Pey, J. U. Schlüter, "On the Aerodynamics of Paper Airplanes", 27th AIAA Applied Aerodynamics Conference, San Antonio, 2009, AIAA 2009-3958.
8. G. E. Torres, T. J. Mueller, "Low-Aspect-Ratio Wing Aerodynamics at Low Reynolds Numbers", *AIAA Journal* 42(5), 2004, pp. 865–873. DOI 10.2514/1.439.
9. N. I. Ismail, Z. Mohd Ali, I. S. Ishak, R. M. Noor, R. Rabilah, "Aerodynamic Performances of Paper Planes", *Journal of Advanced Research in Fluid Mechanics and Thermal Sciences* 77(1), 2021, pp. 124–131. DOI 10.37934/arfmts.77.1.124131.
10. T. Obayashi, K. Junge, S. Ilić, J. Hughes, "Robot designer for paper airplanes", *Scientific Reports* 13, 4212, 2023. DOI 10.1038/s41598-023-31395-0.
11. X. Su, "Aerodynamics of Paper Airplanes: From Basic Physics to Biomimicry Research", *Highlights in Science, Engineering and Technology* 119, 2024, pp. 641–644.
12. R. T. Lou, "Paper airplane aerodynamics analysis: a study of kinematics, dynamics, rotation, and rigid body equilibrium", school report, SMA Negeri 1 Tanjung Jabung Barat, undated.
13. R. Carlberg, L. Davis, L. Martinez, T. Thrall, K. Streletzky, "What Paper Airplane Flies the Farthest?", poster, Cleveland State University, undated.
