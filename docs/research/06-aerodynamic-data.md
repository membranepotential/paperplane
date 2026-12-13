# Research: aerodynamic data for the force model

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them. Numbers marked **our calculation** were computed by us from formulas or data in the cited sources. Numbers marked **read from figure** were taken off a plot; each comes with its reading error.*

*Second pass, same day: a headless browser retried the failed downloads. Pelletier and Mueller (2000), Polhamus (1966), Lamar (1974), Lindenburg (2000), Ortiz et al. (2015), Traub (2023) and the Nihon University paper were opened in full and checked against this note. The changes are listed where they apply; what still failed is under [Failed downloads](#failed-downloads).*

*Corrected 2026-12-11 against [page 14](14-dart-aerodynamics.md#what-should-change-on-other-pages) (Torres and Mueller, Phillips and Hunsaker, Liu and Hsiao, Schlüter, Chang et al.) and [page 16](16-flight-modes.md#what-should-change-on-other-pages) (Li et al.). Each correction sits where the old statement stood and says so. The table "Proposed changes to the force model" has a new column with the state on `main` as of 2026-12-11.*

Back to the [docs index](../README.md).

Used by: [flight](../flight/README.md), mainly [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) and [what the model leaves out](../flight/README.md#what-the-model-leaves-out). Builds on [aerodynamics of paper planes](02-aerodynamics.md).

Terms used below:

- `AR` is the aspect ratio, span² / area, as in the flight docs.
- `K_p` is the **potential lift constant**: the lift slope of attached flow without vortex lift, per radian.
- `K_v` is the **vortex lift constant**: the size of the extra lift that edge vortices add at higher angles.
- `C_D90` is the drag coefficient of a plate held across the flow. The flight docs call it `C_90`.
- `x_ac` is the aerodynamic centre, as a fraction of the chord from the leading edge.

## Thin flat plates and low-aspect-ratio wings at Re 1e4 to 2e5

### Lift slope, stall angle, induced drag (Torres and Mueller 2004)

Torres and Mueller measured thin rectangular flat-plate wings with `AR` 0.5 to 2 in a wind tunnel at Re 7e4 to 2e5 on the root chord (corrected 2026-12-11, see [page 14](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)). The plates are 2 % thick with 5:1 elliptic leading and trailing edges, not sharp, and no measurement showed hysteresis (same page). They fitted `C_L = K_p · sin α · cos² α + π · cos α · sin² α`, with the vortex constant fixed at π, and `C_D = C_D0 + K · C_L²`. The table comes from Ortiz, Rival and Wood (2015), who read the values off the figures of Torres and Mueller (`α_m` from their Figure 6, `K_p` from Figure 10, `K` from Figure 11). We opened the Ortiz et al. table and it matches the numbers below. On 2026-12-11 Torres and Mueller themselves were read first-hand from the owner's copy ([page 14, section 8](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)); the table below keeps the Ortiz readings, with the two entries that differ replaced by the first-hand ones. `α_m` is the highest angle for which the fit holds. It is not the stall angle: the greatest lift comes 4° to 9° later (corrected 2026-12-11, see page 14, section 8).

| AR | Fit limit `α_m` | `K_p` fitted | `K_p` Helmbold (our calculation) | `K` measured | `1/K_p` Helmbold (our calculation) |
|---|---|---|---|---|---|
| 0.5 | 35° | 0.80 | 0.773 | 0.67 | 1.29 |
| 0.75 | 33° | 1.26 | 1.139 | 0.565 | 0.88 |
| 1.0 | 28° | 1.59 | 1.483 | 0.53 | 0.67 |
| 1.25 | 20° | 1.85 | 1.802 | 0.483 | 0.56 |
| 1.5 | 15° | 2.10 | 2.094 | 0.425 | 0.48 |
| 1.75 | 14° | 2.35 | 2.361 | 0.409 | 0.42 |
| 2.0 | 13° | 2.59 | 2.603 | 0.374 | 0.38 |

The first-hand readings (page 14, section 8; ±0.03 in `K_p`, ±0.01 in `K`) agree with the other rows within those errors. `K_p` is a fit constant, not the lift slope: the slope at 0° is 0.73, 1.59 and 2.91 per radian at `AR` 0.5, 1 and 2 (page 14, section 8; corrected 2026-12-11).

Findings:

- Helmbold's formula matches the fitted `K_p` within 1 % for `AR` 1.5 to 2 and within 11 % down to `AR` 0.5.
- The angle up to which the fit holds grows steeply below `AR` 1.5, and the greatest lift grows with it (Torres and Mueller's Figure 13: 1.33 at 44° for `AR` 0.5, 0.82 at 18° for `AR` 2). The 2D stall angle of 14° in the Li et al. model fits only `AR` of about 1.5 to 2.
- For a sharp-edged plate without leading-edge suction, drag due to lift is `C_L · tan α ≈ C_L² / K_p`. The measured `K` matches `1/K_p` for `AR` ≥ 1.5. Below that, vortex lift raises `C_L` faster than drag, so `K` is smaller.

### Moderate aspect ratios (Ananda, Sukumar and Selig 2015)

Ten flat-plate wings, `AR` 2 to 5, taper ratio 0.5 to 1, thickness 4.3 % of the chord, Re 6e4 to 1.6e5, wind tunnel at UIUC.

| Quantity | Value | Conditions |
|---|---|---|
| Maximum lift `C_Lmax` | 0.55 to 0.7, nearly independent of `AR` | all ten wings, Re 6e4 to 1.6e5 |
| Stall angle | about 10° (flow separates over the whole centre section) | `AR` 3 rectangular, Re 6e4, oil-flow pictures |
| Post-stall lift | roughly constant up to 30°, no sharp drop | all wings |
| Lift slope | follows `2π · AR/(AR+2)` for `AR` 2 and 3, Helmbold for `AR` 4 and 5; rises with Re | all wings |
| Minimum drag `C_Dmin` | 0.01 to 0.02 | Re 6e4 to 1.6e5 |
| `C_Dmin` of Pelletier and Mueller, as quoted by Ananda et al. (not re-read in the original) | about 0.0175 | `AR` 3 flat plate, Re 8e4. The original gives a thickness of 1.93 % of the chord for all flat plates, not 2.6 % as an earlier version of this note said. |
| `C_Dmin` of Shields and Mohseni | about 0.04, judged less accurate by Ananda et al. | `AR` 3 flat plate, Re 8e4 |
| Aerodynamic centre `x_ac` | 0.20 to 0.27 at low angles; moves to about 0.5 as the angle approaches stall | rectangular, `AR` 2 to 5, Re 1e5 |
| Hysteresis | none observed | all wings |

Ananda et al. also quote Oswald factors `e0`, the efficiency factor in `C_D = C_Dmin + C_L²/(π · e0 · AR)`, from Pelletier and Mueller at Re 1.4e5: 0.39, 0.34 and 0.22 for `AR` 2, 3 and 6. For a plate whose force is normal to its surface, `e0 = K_p / (π · AR)`. With Helmbold this gives 0.41, 0.36 and 0.24 (our calculation). The match confirms the normal-force assumption of [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure): the model needs no separate induced-drag term. Traub (2023) states the same rule: for thin sharp-edged plates `C_D − C_Dmin = C_L · tan α`.

### Pelletier and Mueller 2000 (primary source, opened this pass)

Aluminium flat plates, rectangular, thickness 1.93 % of the chord, 5:1 elliptical leading edge and 3° tapered trailing edge. Force balance in the Notre Dame wind tunnel, Re 6e4 to 2e5. The paper gives the **semispan** aspect ratio `sAR`; the full aspect ratio is `AR = 2 · sAR`. Models: `sAR` 0.5, 1, 1.5 (chord 8 in) and 2, 3 (chord 4 in), so `AR` 1, 2, 3, 4, 6. `AR` 1 here means `sAR` 0.5; the rest of this note uses full `AR` everywhere.

| Finding | Value | Conditions |
|---|---|---|
| 2D lift slope `a0` | 0.0938 per degree = 5.37 per radian (below the thin-airfoil value 2π) | flat plate, averaged over all Re tested |
| Finite-wing lift slope | `C_Lα = a0 / (1 + (57.3 · a0 / (π · AR)) · (1 + τ))` with `a0` in degrees⁻¹ and `τ` between 0.05 and 0.25 (Anderson's lifting-line correction) | agrees with the data "very well" per the authors |
| Lift slope, read from figure 6 | `AR` 2: 2.8, `AR` 3: 3.3, `AR` 6: 4.0 per radian, each ±0.2 | Re 6e4 to 2e5; spread between Re values is smaller than the reading error |
| Hysteresis | none | all flat plates, Re 8e4 and 1.4e5 |
| Stall | no abrupt stall for low `AR`: lift reaches a plateau or keeps rising slowly; the linear range grows and the stall angle grows as `AR` falls | `AR` 1 to 6 |
| Separation (water tunnel, hydrogen bubbles) | thin separated region at the trailing edge at low α; more than 50 % of the chord after 8°; the flow never reattaches | `AR` 1 and 2 |
| Pitching moment about the quarter chord | slightly positive slope near α = 0, so the flat plates are statically unstable there; the slope is smaller at Re 1.4e5 than at 8e4 | all flat plates |
| Drag | `AR` has little effect at Re 8e4; at Re 1.4e5 higher `AR` raises `C_D` above 5° | |

Corrections to this note: (1) the thickness is 1.93 %, not 2.6 % (see the table above); (2) the Oswald factors that Ananda et al. quote for "`AR` 2, 3 and 6" are `sAR` 1, 1.5 and 3 in Pelletier's naming, so they use full `AR` and need no change. We could not read `C_Dmin` and `C_Lmax` per `AR` off the figures reliably; the flat-plate `C_Dmin` of 0.0175 stays second-hand.

The positive moment slope at α = 0 matters for the model: the aerodynamic centre of a thin flat plate lies **ahead** of the quarter chord at very low α. This agrees with the 0.20 to 0.27 range of Ananda et al. above and with thin-airfoil theory (0.25), but it does not give a number for `AR` below 2. Torres and Mueller's aerodynamic centre against `AR` is still **unverified**.

### Very low aspect ratios (Mizoguchi, Kajikawa and Itoh 2016)

Rectangular flat plates, chord 90 mm, thickness 1 mm, `AR` 0.5 to 1.5 in steps of 0.1, Re 5.2e4, turbulence 1.4 %.

- `AR` 1.3 to 1.5: maximum lift at about 20°, no hysteresis.
- `AR` 1.2: maximum lift at 28°; it rises further toward `AR` 1.0. Maximum lift grows strongly as `AR` falls toward 1.
- Stall hysteresis appears for `AR` 0.7 to 1.2 and is widest at `AR` 1.0.
- Share of vortex lift at 5°: 5 % of total lift for `AR` 1.5, 13 % for `AR` 1.0, 25 % for `AR` 0.5.
- `K_p` and `K_v` agree with data at Re 1.1e4 (Okamoto and Azuma) and 1e5 (Torres and Mueller). The authors conclude that both are not sensitive to Re at low `AR`.

### Thin rectangular plates of `AR` 1 to 3 (Liu and Hsiao 2012)

*Added 2026-12-11, from [page 14, section 6](14-dart-aerodynamics.md#6-liu-and-hsiao-thin-rectangular-plates-of-aspect-ratio-1-to-3), read in full from the owner's copy.* Plates 1.5 % thick with a rounded leading edge, Re 50 000 to 100 000. The stall angle and the greatest lift of a rectangle fall steeply from `AR` 1 (37°, 1.30) to `AR` 1.6 (19°, 1.02) and hardly change above. Their greatest lift is about 10 % above that of Torres and Mueller. After the stall of the square plate the lift falls at once from 1.32 to 0.87 and the normal force stays near 1.2 to 45°. Drag follows `C_L tan α` above about 10°. The lift of a square plate below 20° lies 10 % to 15 % above our model (page 14, Outcome).

### 2D reference at Re 2e4 to 5e4 (Su et al. 2025)

A plate with `AR` 6 and an end plate (close to 2D), Re 2e4 to 5e4:

- Lift slope 2π below 8°.
- Maximum lift near 40°; drag rises from about 0.1 at 0° to 2.0 at 90°.
- Centre of pressure, as a fraction of the chord from the leading edge, α in degrees: `x_cp = 0.247 + 0.016 · α^0.6 + 0.026 · α · e^(−0.11 α)`. This gives 0.40 at 10° and 20°, 0.41 at 45° and 0.49 at 90° (our calculation).

The Li et al. model gives a centre of pressure of 0.31 at 10°, 0.38 at 20° and 0.40 at 45° (our calculation). Above stall the two agree within 0.03 chord. Below 10° the Su et al. fit moves aft much faster; the same paper reports a moment slope that matches thin-airfoil theory, which puts the centre near 25 % at small angles. The fit is probably poor below about 5°.

Pomerenk and Ristroph (2025) collect lift slopes from Re 1e2 to 1e5 and report values of 4 to 6 per radian with no systematic trend in Re. Stall falls between 10° and 20° in the data they cite.

### Plates far above stall (Ortiz, Rival and Wood 2015)

Thin plates, `AR` 0.4 to 9, Re 6e4 to 2e5, angles 0° to 90°.

- Drag over lift equals `1/tan α` for nearly all measurements. The force is normal to the plate at all angles, as [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) assumes.
- The centre of pressure lies closer to mid-chord than to the quarter chord in nearly all cases. Their angle steps are too coarse to resolve the attached-flow range below stall.
- The normal force fluctuates by 10 % to 20 % (root mean square) in free stream.
- For a square plate, Holmes et al. take a constant normal force coefficient of about 1.15 above 40°.
- Normal force `C_N` read from their figure 4c, for `AR` 2.5 to 3.6 (reading error ±0.05): 0.75 to 0.85 at 25°, about 0.85 at 35°, 0.95 at 45°, 1.0 at 55°, 1.05 to 1.1 at 70°, 1.05 to 1.15 at 90°. For `AR` 0.4 to 1.0 the curves show a peak of `C_N` 1.1 to 1.25 between 35° and 45°; the peak vanishes for `AR` above about 1.6.
- Their own `C_D90` is 6.9 % to 7.7 % below ESDU 70015 (values near 1.07 to 1.15), so ESDU is slightly high for this tunnel.

### Normal force between stall and 90°: Lindenburg (source opened)

Lindenburg, ECN-RX--01-004 "Stall coefficients" (2000), p. 5 to 6. The report models wind-turbine blade sections in deep stall: flow separated on the whole upper side, Re about 1e6, blades with large `AR`. It assumes that Re has little effect in deep stall. The normal-force formula below is therefore a fit to measured data from several sources, not a derivation for low Re.

```text
Cn  = Cd90 · sin α / (0.56 + 0.44 · sin α)                        2D, infinite aspect ratio
Cn  = Cd90 · ( 1/(0.56 + 0.44 · sin α) − 0.41·(1 − exp(−17/AR_eff)) ) · sin α     finite aspect ratio
AR_eff = AR · 2 / Cn(α)                                            (implicit in Cn)
Cd90 (2D, sharp edges) = 2.0     Cd90 (finite) = 2.0 − 0.82 · (1 − exp(−17/AR))
Cl = Cn · cos α − Ct · sin α      Cd = Cn · sin α + Ct · cos α      Ct = 0.5 · 0.0075 · cos α   (viscous part)
x_cp = 0.5 − (1 − α/90) · (0.175 + 0.13 · (1 − α/90))             from ESDU 79026 ellipses; fits 45° to 90°
```

The `0.56 + 0.44 sin α` form is Hoerner's: his theory value `2π sin α / (4 + π sin α)` for the front side, with the negative pressure on the rear side added. The formula we had from memory was correct for the 2D case. The finite-`AR` form is Lindenburg's own fit, found by comparing several ways to combine `AR` and α. The report states it "fits well with measured data" but shows no plot of it against plates; the stated validity is `α` from about 45° to 90° for the moment and deep stall for the force.

We evaluated the finite-`AR` form by fixed-point iteration (our calculation) and compared it with Ortiz et al. (thin plates, Re 6e4 to 2e5, `AR` 2.5 to 3.6):

| α | Lindenburg `C_N`, `AR` 2.5 to 3.6 | Ortiz et al. `C_N` (read) | `1.15 · sin α` |
|---|---|---|---|
| 25° | 0.81 to 0.83 | 0.75 to 0.85 | 0.49 |
| 35° | 0.96 to 0.99 | about 0.85 | 0.66 |
| 45° | 1.06 to 1.09 | about 0.95 | 0.81 |
| 55° | 1.12 to 1.15 | about 1.0 | 0.94 |
| 70° | 1.17 to 1.20 | 1.05 to 1.1 | 1.08 |
| 90° | 1.19 to 1.23 | 1.05 to 1.15 | 1.15 |

The formula is within about 10 % of the plate data from 25° up, high by 0.1 between 35° and 90°. A plain `C_90 · sin α` is 40 % low at 25° to 35°. At 20° and `AR` 3 the formula gives `C_N` 0.72 and `C_L` 0.68, inside the 0.55 to 0.7 of Ananda et al. At 30° it gives `C_L` 0.78 against "roughly constant" 0.55 to 0.7 in Ananda et al.: about 10 % to 40 % too high for moderate `AR`. It does not reproduce the peak at 35° to 45° of `AR` below 1.

## Three formulas the docs mark as unverified

### Helmbold's lift slope: verified

Ananda et al. (2015) give `C_Lα = C_lα · AR / (C_lα/π + √((C_lα/π)² + AR²))`, with `C_lα` the 2D lift slope. Traub (2023) gives the equivalent form `K_p = 2π / (√(1 + (2/AR)²) + 2/AR)`. With `C_lα = 2π` both reduce to the formula in the flight docs, `a = 2π·AR / (2 + √(AR² + 4))`. Measured values agree within the margins in the table above. Traub adds that Helmbold matches vortex-lattice results best for `AR` < 1.5 and drifts from them above.

### Laminar skin friction `2 × 1.328 / √Re`: verified, but too low as total drag

Ananda et al. (2015) quote laminar (Blasius) friction drag of 0.0094 at Re 8e4 and 0.0066 to 0.0108 for Re 1.6e5 to 6e4. These are exactly `2.656 / √Re`, both sides, referred to plan area (our calculation). The formula in the flight docs is therefore right.

The measured minimum drag of thin flat-plate wings is 1.5 to 2 times larger: 0.0175 against 0.0094 at Re 8e4 (Pelletier and Mueller), and 0.01 to 0.02 over Re 6e4 to 1.6e5. Laminar separation bubbles and edge thickness cause the difference. The turbulent estimate at Re 8e4 is 0.0155.

### Drag of a plate across the flow, `C_D90`: corrected

| Source | `C_D90` | Geometry |
|---|---|---|
| ESDU 70015, quoted by Ortiz et al. | `1.11 + 0.02 · (AR + 1/AR)` | rectangular plates, low `AR` |
| Same, evaluated (our calculation) | 1.15 (`AR` 1), 1.16 (2), 1.18 (3), 1.21 (5), 1.31 (10) | |
| Fail, Lawford and Eyre (1957), quoted by Imperial College | 1.12 to 1.15; aspect ratio has small effect up to `AR` 10 | square, circular and other compact plates |
| Imperial College measurement | 1.152 | 8-inch square plate, laminar stream |
| Hoerner "Fluid-Dynamic Lift" p. 21-6, quoted by Lindenburg | 1.20 (`AR` 0.2), 1.16 (`AR` 1), 1.20 (`AR` 5) | flat rectangular plates, normal to the flow |
| Lindenburg fit to Hoerner's plot (Fluid-Dynamic Drag p. 3-16) | `2.0 − 0.82 · (1 − exp(−17/AR))`: 1.18 (`AR` 1, 2 and 3), 1.23 (6), 1.33 (10) (our calculation) | rectangular plate; Hoerner's own plot was not seen |
| Fox and McDonald (1978) line, in a NASA lift-and-drag note | 1.10 for `AR` up to 2, rising linearly to 1.45 at `AR` 20 (read from figure, ±0.02) | rectangular plate, Re above 1000 |
| Wikipedia table | 1.98 to 2.05 | long plate, 2D |
| Su et al. (2025) | 2.0 | `AR` 6 with end plate, close to 2D |
| Li et al. (2022) | 1.9 | 2D plate that spans the water tunnel, Re 2e3 to 4e3 (corrected 2026-12-11, see [page 16](16-flight-modes.md#what-should-change-on-other-pages)) |

The value 1.9 holds only for a plate that is effectively infinite. A paper plane wing has `AR` between about 0.5 and 5, so `C_D90` is 1.15 to 1.2. The flight docs' guess of "about 1.2 for square plates" is right; the 1.9 for "long plates" is wrong for any real wing. Hoerner's own plot of `C_D90` against `AR` was still not seen, but three independent secondary sources (Lindenburg quoting Hoerner, ESDU via Ortiz et al., Fox and McDonald) agree: `C_D90` is 1.1 to 1.2 for `AR` up to about 5, and 1.3 to 1.45 only at `AR` 10 to 20. Lindenburg's fit tends to 2.0 only for `AR` far above 20. The correction above (1.9 is wrong for real wings) is confirmed.

## Vortex lift on delta wings and low-aspect-ratio wings

Polhamus' leading-edge suction analogy splits lift into a potential part and a vortex part:

```text
C_L  = K_p · sin α · cos² α + K_v · cos α · sin² α
ΔC_D = K_p · sin² α · cos α + K_v · sin³ α          (Polhamus 1971)
C_N  = K_p · sin α · cos α  + K_v · sin² α           (normal force, = C_L / cos α)
```

### Delta wings: values from Polhamus' own report (opened this pass)

Polhamus, NASA TN D-3767 (1966), figures 6 and 9. `K_p` comes from a modified Multhopp lifting-surface theory, `K_v` from `K_v = (K_p − K_p² · K_i) / cos Λ` (his eq. 13, with `K_i` the induced-drag factor from the same theory). The text states `K_v` rises from 3.14 at `AR` 0 to "about 3.45" at `AR` 4. It warns that this slow rise is not general: for arrow and diamond wings, where the leading-edge sweep stays fixed while `AR` changes, `K_v` varies more.

| Delta wing `AR` | 0.5 | 1 | 1.5 | 2 | 3 |
|---|---|---|---|---|---|
| `K_p`, read from figure 6 (±0.1) | 0.85 | 1.35 | 1.9 | 2.25 | 2.85 |
| `K_p` Helmbold, for comparison (our calculation) | 0.77 | 1.48 | 2.09 | 2.60 | 3.37 |
| `K_v`, from text and figure 9 (±0.1) | 3.2 | 3.2 | 3.25 | 3.3 | 3.4 |

The figure 9 values are interpolated between the two numbers in the text, 3.14 and 3.45, and the curve; read them as 3.2 to 3.4. The table of delta-wing constants further below, which used Helmbold's `K_p`, is replaced by a corrected one.

### Formulas for `K_p` and `K_v`

From Traub (2023), who compares methods by Lamar, Larson and Purvis against data for rectangular plates:

| Constant | Formula | Notes |
|---|---|---|
| `K_p` | Helmbold, or Larson: `2π·AR / (2 + √((4/3)·AR² + 4))` | Larson's form fits Lamar's vortex-lattice results |
| `K_v` at a leading edge with sweep `Λ` (Polhamus, Purvis at low α) | `(K_p − K_p² / (π·AR)) / cos Λ` | For a slender delta wing this tends to π |
| `K_v` at the side edges of a rectangular wing (Purvis) | `4.91924 · K_p² / (π · AR²) · cos² α` | The best match with data |
| `K_v` at side edges (Larson) | `π / (1 + AR/2)` | Lower than Purvis |

Traub's finding: for rectangular plates with `AR` 0.5 to 3, Purvis' method with potential lift plus side-edge vortex lift and **no** leading-edge vortex lift matches all data sets. An unswept sharp leading edge forms a separation bubble, not a lifting vortex, in steady flow. The data cover Re 3e3 to 2.16e6 and show low sensitivity to Re.

Side-edge vortex constants for rectangular wings, with `K_p` from Helmbold (our calculation):

| AR | 0.5 | 1 | 1.5 | 2 | 3 | 5 |
|---|---|---|---|---|---|---|
| `K_v` side edges, Purvis, α = 0 | 3.75 | 3.44 | 3.05 | 2.65 | 1.97 | 1.13 |
| `K_v` side edges, Larson | 2.51 | 2.09 | 1.80 | 1.57 | 1.26 | 0.90 |

Constants for sharp delta wings, interpolated from the Polhamus figure readings in the table above (`AR = 4 / tan Λ`; `K_p` ±0.15, `K_v` ±0.1). This replaces an earlier table that used Helmbold's `K_p`: Helmbold is a formula for rectangular wings and overstates the delta-wing `K_p` by 10 % to 15 % at `AR` 1 to 2. The earlier `K_v` values (3.19 to 3.47) were within 0.15 of the figure.

| Sweep `Λ` | AR | `K_p` | `K_v` |
|---|---|---|---|
| 60° | 2.31 | 2.4 | 3.3 |
| 65° | 1.87 | 2.15 | 3.3 |
| 70° | 1.46 | 1.85 | 3.25 |
| 75° | 1.07 | 1.4 | 3.2 |
| 80° | 0.71 | 1.05 | 3.2 |

For a delta dart with `AR` about 1, vortex lift adds `(K_v / K_p) · tan α`: about 20 % of the lift at 5° and 40 % at 10° (our calculation; earlier note said 19 % and 38 %, nearly unchanged because both `K_v` and `K_p` moved).

### Side-edge vortex lift of rectangular wings: Lamar (source opened)

Lamar, NASA TR R-428 (1974), figure 2, `K_v,se` of rectangular wings at Mach 0 (computed with a vortex-lattice method; the solid curve is the three-dimensional chord and span loading). Values read from the figure, ±0.1, except `AR` 1, which the report prints as a number (2.1255 for the rectangular wing with `AR` 1):

| AR | 0.5 | 1 | 1.5 | 2 | 3 |
|---|---|---|---|---|---|
| `K_v,se` Lamar (read; `AR` 1 printed) | 2.6 | 2.13 | 1.8 | 1.5 | 1.2 |
| `K_v,se` Larson, `π/(1+AR/2)` (our calculation) | 2.51 | 2.09 | 1.80 | 1.57 | 1.26 |
| `K_v,se` Purvis, α = 0 (from the table above) | 3.75 | 3.44 | 3.05 | 2.65 | 1.97 |

Lamar's limit is `K_v,se = π` at `AR` → 0 (slender-wing theory) and 0 at `AR` → ∞. The text says `K_v,se` at `AR` 2 is "approximately one-half" of its value at `AR` 0. Larson's fit follows Lamar within 0.1 (this confirms Traub's statement that Larson fitted Lamar's results). Purvis' analytic formula is 40 % to 60 % higher than Lamar and Larson. Lamar also finds that, for rectangular wings with `AR` below 2, the side-edge term is larger than the leading-edge term, and that for `AR` below 2.8 the sum `K_v,se + K_v,le` stays near π.

A check against Mizoguchi et al., who measured the vortex share of the lift at 5° (our calculation, share `= K_v/K_p · tan 5°` with Helmbold `K_p`):

| AR | 0.5 | 1.0 | 1.5 |
|---|---|---|---|
| Measured share (Mizoguchi et al., Re 5.2e4) | 25 % | 13 % | 5 % |
| Larson / Lamar `K_v,se` | 28 % | 12 % | 8 % |
| Purvis `K_v,se` | 42 % | 20 % | 13 % |

At small angles Larson and Lamar match the measured vortex share; Purvis is too high. Traub found that Purvis matches the **total** lift curves best, so the two checks disagree. We did not resolve this. Larson's `π/(1+AR/2)` is the value backed by a primary source and by the vortex share; use it first, and compare the total lift of the model against the Torres and Mueller curves before choosing.

### Does it hold at Re 1e4 to 1e5?

- **Rectangular plates: yes.** Mizoguchi et al. and Traub find `K_p` and `K_v` insensitive to Re from about 1e4 to 1e5 and beyond.
- **Delta wings: likely, not shown for forces.** Ol and Gharib (2003) measured flow fields on 50° and 65° delta wings at Re 6e3 to 1.5e4. Both wings carry stable leading-edge vortices down to 2.5°. The 65° wing matches known slender-wing behaviour qualitatively. We found no force measurements on sharp delta wings below Re 1e5, so the size of `K_v` at paper-dart Reynolds numbers is **unverified**.

## Measurements of real paper planes

| Source | Plane | Re | Result |
|---|---|---|---|
| Tokuhiro, Kawashima, Ohtake, Nihon University (2017) | Kent paper, span 330 mm, mass 11.5 g, length 300 mm, wing incidence 1.5°, cambered wing with thickened leading edge (max thickness 3.7 % at 24 % chord), mean chord 35.1 mm | 1.23e4 (wind 5.11 m/s) | Lift linear from −10° to 5°, slope 0.133 per degree. Lift flattens between 7° and 10° with little drag change (gentle stall). `C_Dmin` = 0.0685. Maximum `L/D` = 8.82 at α = 2°. Minimum sink 0.497 m/s at α = 2°. Free flight: 5.04 m/s at α = 5.5°. |
| Li et al. (2022) | flat plates | 2e3 to 4e3 | maximum `L/D` 3 to 4 (see [aerodynamics](02-aerodynamics.md)) |
| Schlüter (2014) and Ng et al. (2009), added 2026-12-11 ([page 14, sections 1 and 7](14-dart-aerodynamics.md#1-schlüter-the-classic-dart-in-a-water-tunnel-and-in-les)) | A4 classic dart, span 160 mm, sweep 67° (Ng) or 75° with the nose cut off (Schlüter) | 75 000 to 91 000 in the water tunnel; about 95 000 in flight | Greatest lift 1.36 near 37° (Ng, area 0.023 m²), 1.66 at 40° (Schlüter, tunnel, area 0.020 m², uncorrected walls), 1.55 in LES. Flight tests: speed 4.9 m/s, `L/D` about 5, flight-test points at `L/D` 4 to 6. |
| Wikipedia | origami planes | | glide ratio "often not better than 7.5" (secondary source) |

We read the paper itself (2 pages, Japanese; the numbers above were confirmed). Wind-tunnel test: open-jet tunnel, 500 × 500 mm test section, three-component balance, α from −17° to 15° in 1° steps, wind 5.11 m/s. The paper defines Re with the mean aerodynamic chord 35.1 mm and does not state the reference area. Read from figures 4 and 5 (±0.05 in `C_L`, ±0.01 in `C_D`):

| Quantity | Value |
|---|---|
| `C_L` at α = 0 | about 0.55 (cambered wing with 1.5° incidence) |
| `C_L` at α = 7° | about 1.3 (maximum) |
| `C_L` at α = 15° | about 1.2 (plateau from 8° to 15°) |
| `C_D` minimum | 0.0685 (printed), at α about −2° to 0° |
| `C_D` at α = 15° | about 0.5 |
| `C_D` at α = −17° | about 0.32 |
| Curve of figure 6 | maximum `L/D` 8.82 printed, at α = 2° |

The lift slope of 0.133 per degree is 7.6 per radian, more than 2π, and the paper plots a line of slope 2π that the data lie above. The reference area is still unknown. If it is span times mean chord (330 × 35.1 mm = 116 cm², our guess from how the paper defines Re), the wing has `AR` of about 9.4, and the fuselage and tail must raise `C_L` above a wing-only value; this is **unverified**. For comparison, Helmbold at `AR` 9.4 gives 5.1 per radian, so the measured 7.6 per radian is 50 % higher.

A weight check points to a smaller reference area (our calculation, air density 1.2 kg/m³). In the free flight at 5.04 m/s and α = 5.5° the plane carries its weight, `W` = 0.0115 kg · 9.81 = 0.113 N, and the dynamic pressure is 15.2 Pa. Figure 4 gives `C_L` of about 1.25 at 5.5°. Then `S = W / (q · C_L)` = 59 cm², about half of 330 × 35.1 mm. With the larger area, `C_L` would have to be 0.64. So the reference area of the figures is probably near 60 cm² (about the wing without the fuselage strip, or an effective area), and the model should compare forces in newtons, not coefficients, until the area is known. This is **unverified**. We found no wind-tunnel data from Ken Blackburn or other paper-plane studies with numbers.

The Nihon plane is the best validation target we have: a model of it should glide near 5 m/s with `L/D` near 8 to 9. The `C_Dmin` of 0.0685 for the whole plane is 4 times the value of a clean plate wing at Re 8e4. Thick folded edges, the fuselage, and the low Re add drag.

## Unsteady effects for a 5 g plane

### When quasi-steady holds

The reduced frequency `k = ω · c / (2V)` compares the time of a motion with the time air takes to pass the chord (our calculation, `c` = 0.1 m):

| Motion | Frequency | `V` | `k` |
|---|---|---|---|
| Phugoid | 0.43 Hz (period 2.3 s) | 5 m/s | 0.03 |
| Assumed fast pitch oscillation | 3 Hz | 5 m/s | 0.19 |
| Same | 3 Hz | 10 m/s | 0.09 |

The phugoid is clearly quasi-steady. Fast pitch motions and tumbling are not. The pitch frequency of 3 Hz is an assumption, not a measurement.

### Rotational lift

Andersen, Pesavento and Wang (2005) model the circulation of a falling plate as a translational part plus a rotational part `½ · C_R · l² · θ̇`, with `l` the chord. Theory for a pitching plate gives `C_R = π` (Munk). Pomerenk and Ristroph (2025) use `C_R = 1.1`, fitted to experiments and simulations, and let the rotational lift act at mid-chord.

Our station model includes rotation through `ω × r`, but the attached-flow weight `w_att` samples the normal velocity at its centroid, the quarter chord. Thin-airfoil theory samples it at the three-quarter chord. The difference in lift is `π · ω · c / V`, which is exactly the rotational lift with `C_R = π` (our calculation). Our model therefore misses rotational lift.

### Added mass

Pomerenk and Ristroph (2025) and Andersen et al. (2005) use, for a thin plate of chord `l` per unit span: `m_normal = π · ρ · l² / 4`, `m_edgewise = 0`, and added moment of inertia `π · ρ · l⁴ / 128` about mid-chord, plus `m_normal · d²` for an offset `d` of the centre of mass. This confirms the 2D value in the flight docs.

**Finite span (Gracey, NACA Report 707, opened on 2026-12-11).** Gracey writes the added mass of a flat plate of chord `c` and span `b`, moving normal to its surface, as `m_a = k · π · ρ · c² · b / 4` (his equation 2), so `k` is the finite-span factor on the 2D value. His Figure 9 plots `k` against `b/c`, which is `AR` for a rectangular plate, for swinging-plate tests (NACA 1933, NACA 1940, German 1930 and 1937, British) and for the theory of elliptic plates. The report has no table; the values below are **measured from the figure** by us, to about ±0.03:

| `b/c` | NACA 1933, rectangular plates | Theory, elliptic plates | German 1937, rectangular plates |
|---|---|---|---|
| 1 | 0.55 | 0.64 | 0.73 |
| 2 | 0.73 | 0.82 | 0.88 |
| 4 | 0.87 | 0.93 | 1.04 |
| 8 | 0.93 | 0.97 | 1.17 |

Gracey judges the 1937 German values "erroneously high on the basis of theoretical considerations"; his own 1940 tests lie a little above the 1933 NACA curve and below the German one. The NACA 1933 curve matches the values we had from memory of DNV-RP-C205 (`C_A` 0.58 at `AR` 1, 0.76 at `AR` 2) within 0.03, so those values now have a source. For a paper plane (`AR` 1 to 2) the factor is about 0.55 to 0.75. Gracey's Figure 8 gives the same kind of factor `k'` for the added moment of inertia; we did not read it.

### Rotational drag

Andersen et al. motivate their drag model by local normal-force strips: `dF = ½ ρ C_D90 |v_n| v_n dr`, with `v_n` including `r · θ̇`. Our station model already does this about mid-chord, so rotational damping needs no extra term there; it does not hold for a centre of mass offset from mid-chord (corrected 2026-12-11, see [page 16, point 3](16-flight-modes.md#what-this-means-for-the-flight-model)).

### Dynamic stall and hysteresis

Ananda et al. found no hysteresis for `AR` 2 to 5. Mizoguchi et al. found stall hysteresis for `AR` 0.7 to 1.2 at Re 5.2e4. Torres and Mueller found none in any of their measurements (corrected 2026-12-11, see [page 14, section 8](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)). Dynamic stall under fast motion was not researched further.

### Is there a better model than Li et al.?

No. Pomerenk and Ristroph (2025) call the Li et al. model "the current state of the art". They keep its coefficients and add one term: a torque from rotational lift, `τ_RL = ½ ρ l C_R ω v_x (ℓ_CM − ℓ_CRL)`, with the point of action `ℓ_CRL` at mid-chord. They assume all coefficients independent of Re from 1e2 to 1e5. Their later paper (Pomerenk and Ristroph 2025, flapping) uses the same structure with lift slope 5, stall at 15°, stall width 5°, edge drag 0.1, skin friction `1.3 / √Re`, and `C_D90` = 1.8.

*Added 2026-12-11:* the full paper of Li et al. is read on [page 16](16-flight-modes.md), with their model beside ours.

## Effects the model ignores

*Note of 2026-12-10, from the check of the flight docs against the code. This section and the table of proposed changes below describe the model of 2026-12-09. The model has moved past four statements; the text below stays as it was written.*

- *"Zero roll moment for a flat, unswept wing in sideslip."* The legs of the horseshoe vortices now carry half their force, so a flat wing rolls out of a sideslip about as measured by Linehan and Mohseni ([D28](../flight/README.md#d28-the-sideways-derivatives-checked-on-plain-wings)).
- *"The bent strip is a separate surface", with a lift change "a quarter of the theory".* A bent strip is now part of the surface of the paper that continues past the bend, and the air follows the kink by a fit to flap data ([D22](../flight/README.md#d22-paper-that-goes-on-across-a-line-is-one-surface)).
- *Rotational lift as a proposal (change 6).* The model has it, with `C_R` = 1.1 and a span factor ([D11, Parameters](../flight/README.md#parameters)).
- *`K_v = π / (1 + AR/2)` (change 3).* The code uses `K_v = π · min(2/AR, 1)`, fitted to plain plates ([D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)); the stall angle depends on the aspect ratio by a table of [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) (change 2).

### Dihedral and lateral stability

- **Dihedral.** Our model gives each wing its own normal. In sideslip `β`, a wing tilted up by the dihedral angle `Γ` sees its angle of attack change by about `β · sin Γ`. This rolls the plane level, so the model already produces the dihedral effect without extra terms (our derivation).
- **Roll due to sideslip of a flat wing.** Linehan and Mohseni (2018) measured flat-plate wings at Re 7.5e4. For rectangular low-`AR` wings, the roll moment per sideslip per lift, `C_lβ / C_L`, is about half the value that classic vortex theory (Weissinger, Queijo) predicts. The tip vortex that rolls up over the windward wing reduces lateral stability. Our model gave zero roll moment for a flat, unswept wing in sideslip on 2026-12-09, because the force at each station depended only on the local velocity; since 2026-12-10 it rolls out of a sideslip about as measured (see the note under "Effects the model ignores" and [D28](../flight/README.md#d28-the-sideways-derivatives-checked-on-plain-wings)).
- **Wing rock.** Free-to-roll tests on low-`AR` wings show roll oscillations before stall, driven by lag in tip-vortex strength (Gresham et al., cited by Linehan and Mohseni).
- **Keel and interference.** Two studies of the keel of a dart exist (corrected 2026-12-11, see [page 14](14-dart-aerodynamics.md#what-should-change-on-other-pages)): Schlüter's water-tunnel and LES study ([section 1](14-dart-aerodynamics.md#1-schlüter-the-classic-dart-in-a-water-tunnel-and-in-les)) and the RANS study of Chang et al. ([section 2](14-dart-aerodynamics.md#2-chang-feng-zhang-zhang-and-bai-the-gap-of-the-keel)). They compare an open V-shaped keel with a closed fin; they do not cover states between. We found no study of the interference between wing and keel of a glider. Classic aircraft data on wing-body interference was not researched.

### Ground effect

Ground effect reduces induced drag when the wing is within about one span of the floor. Prandtl and Wieselsberger give an influence factor as a function of height over span `h/b`. McCormick's textbook formula `φ = (16 h/b)² / (1 + (16 h/b)²)` is a misprint; later printings give `φ = (16 h/(π b))² / (1 + (16 h/(π b))²)`. The misprint gives up to 41 % too much induced drag, the corrected one up to 60 % too little (Phillips and Hunsaker, Eqs. 2 and 3; corrected 2026-12-11, see [page 14, section 3](14-dart-aerodynamics.md#3-phillips-and-hunsaker-ground-effect-from-lifting-line-theory)). Mantle (2016) quotes `σ = 1 − 1.32 (h/b) / (1.05 + 7.4 h/b)`; its exact use is **unverified**. Phillips and Hunsaker (J. Aircraft 2013) was read in full on 2026-12-11. It warns that the influence ratios for induced drag and lift are not unique functions of `h/b`; they also depend on planform, aspect ratio and lift coefficient, so a single `h/b` formula is an approximation. It gives closed-form fits for aspect ratio 4 to 20, for example the mean over all planforms `1 − exp(−4.01 (h/b)^0.717)` for the induced-drag ratio. These fits remove 49 %, 23 % and 9 % of the induced drag at `h/b` 0.1, 0.25 and 0.5; Prandtl's factor below removes about twice as much (66 %, 42 %, 23 %). Neither covers the aspect ratio of a paper plane (below 4), so the effect stays an estimate.

**Prandtl's factor (Wieselsberger, NACA TM-77, opened on 2026-12-11 as page images of the scan).** Wieselsberger (1921, translated 1922) gives the change of drag near the ground as `D' = −σ · A² / (π · q · b²)` (his equation 3), where `A` is the lift, `q` the dynamic pressure, `b` the span and `h` the height above the ground. For an elliptic lift distribution `A² / (π · q · b²)` is the induced drag in free air, so the induced drag near the ground is `(1 − σ)` times its free-air value (our reading). Prandtl's approximation, valid for `h/b` from 1/15 to 1/2 (his equation 4):

```text
σ = (1 − 0.66 · h/b) / (1.05 + 3.7 · h/b)
```

Our evaluation: `σ` = 0.66 at `h/b` = 0.1, 0.42 at 0.25, 0.23 at 0.5. The report assumes that the lift near the ground equals the lift higher up. Its Figure 3 plots `σ` against `h/b`; we did not read values from it. For a paper plane with a span of 0.2 m, `h/b` = 0.5 is 10 cm above the floor. Mantle's formula above has different constants and its use is still **unverified**; Prandtl's is the one with a primary source, but it gives about twice the reduction of the modern fits. Whether `h` in Wieselsberger's text is the height of the wing or the distance to its mirror image was not checked again (**unverified**, see [page 14, section 3](14-dart-aerodynamics.md#3-phillips-and-hunsaker-ground-effect-from-lifting-line-theory)). For a paper plane with a span of 0.2 m, the effect is limited to the last 20 cm of the flight.

### Camber and a bent trailing edge

Thin-airfoil theory for a plate with a flap that starts at `x_f` (fraction of chord from the leading edge) and is deflected by `η` (radians, positive down), from the ERAU textbook:

```text
θ_f    = arccos(1 − 2 · x_f)
C_l    = 2π · α + 2 · η · (π − θ_f + sin θ_f)
C_m,c/4 = (η / 4) · (sin 2θ_f − 2 · sin θ_f)
```

The flap effectiveness `τ = (π − θ_f + sin θ_f) / π` is the change in effective angle of attack per unit flap deflection (our calculation):

| Flap chord `E = 1 − x_f` | 0.05 | 0.10 | 0.15 | 0.20 | 0.30 |
|---|---|---|---|---|---|
| `τ` | 0.28 | 0.40 | 0.48 | 0.55 | 0.66 |
| `dC_m,c/4 / dη` | −0.41 | −0.54 | −0.61 | −0.64 | −0.64 |

*As of 2026-12-11 the next paragraph describes the model of 2026-12-09. Since [D22](../flight/README.md#d22-paper-that-goes-on-across-a-line-is-one-surface) (2026-12-10) paper that goes on across a line is one surface, a bend is camber, and an elevator bends the panels of the same strip; change 5 below is built.*

How our model would treat an elevator on 2026-12-09: the bent strip is a separate surface with its own leading edge. Its force for a deflection `η` is about `2π · E · η` (with lift slope 2π), acting near its own quarter chord. For `E` = 0.1 this gives a lift change of `0.63 · η` instead of `2.49 · η`, a quarter of the theory, and a pitching moment of `−0.42 · η` instead of `−0.54 · η`, about 80 % of the theory (our calculation). The pitch trim is roughly right; the lift change is far too small.

For a curved sheet with parabolic camber of height `h` (fraction of chord), the same theory gives zero lift at `α = −2h` and `C_m,c/4 = −π · h` (our calculation from the general thin-airfoil formulas). Pelletier and Mueller found cambered plates better than flat ones, with flow attached to higher angles. Measured flap effectiveness at these Reynolds numbers was not found.

## Proposed changes to the force model

Ordered by expected benefit.

| # | Change | Evidence | Expected effect on flights | Confidence | On `main` (2026-12-11) |
|---|---|---|---|---|---|
| 1 | Set `C_90` from the lifting group's aspect ratio: `C_90 = 1.11 + 0.02 · (AR + 1/AR)`, about 1.15 to 1.21 for `AR` 1 to 5, instead of 1.9. Between stall and 90° use Lindenburg's shape `C_N = C_D90 · sin α / (0.56 + 0.44 · sin α)` corrected for `AR` (formula in the Lindenburg section; it is 10 % above Ortiz et al.'s plate data, so scale it to the measured `C_D90`), not `C_90 · sin α`. | ESDU 70015 via Ortiz et al.; Fail et al.; Imperial College; Hoerner via Lindenburg (1.16 to 1.20); Fox and McDonald (1.10 to 1.2). 1.9 to 2.0 only for 2D plates. Lindenburg's formula: source opened, compared with Ortiz et al. `C_N` at 25° to 90°. | Less drag and lift above stall: about 40 % less normal force at 90°. Faster falling and tumbling, higher speed after a stall, higher lift-to-drag in steep throws. Plain `C_90 · sin α` would make the normal force 40 % too low at 25° to 35°. | High for 90°; medium for the shape between stall and 90° (checked against `AR` 2.5 to 3.6 only; no peak at 35° to 45° for `AR` below 1) | Built: the separated normal force uses `C_90` and Lindenburg shape (`crates/paper-flight/src/aero/strip.rs`, [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure)). |
| 2 | Make the stall angle `α_s` depend on `AR`: 35° (0.5), 28° (1.0), 20° (1.25), 15° (1.5), 13° (2), about 10° to 12° for `AR` 2 to 5. | Torres and Mueller; Mizoguchi et al.; Ananda et al. | Low-`AR` planes (darts, wide-body gliders) keep lift and stay controllable at high angles; moderate-`AR` gliders stall slightly earlier than now. Shifts trim and the onset of stalls in a throw. | High for `AR` ≤ 2; medium above | Built: [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide). The angles listed here are the limits of Torres and Mueller fits, not stall angles (see the note under the table of their constants). |
| 3 | Add vortex lift to the attached-flow normal force for lifting groups with `AR` below about 2: `C_N,att = a · sin α · cos α + K_v · sin² α`. Use Larson's side-edge `K_v = π / (1 + AR/2)` for straight edges (changed from Purvis: Lamar's primary values and Mizoguchi's measured vortex share agree with Larson, Purvis is 40 % to 60 % higher); for a swept leading edge add Polhamus' `K_v = (a − a²/(π·AR)) / cos Λ`, about 3.2 for sharp delta wings of `AR` 0.7 to 2. | Lamar (opened); Polhamus (opened); Traub; Torres and Mueller; Mizoguchi et al. | 12 % to 28 % more lift at 5° for `AR` 1 to 0.5, more at 10°. Darts glide flatter at higher angles. | Medium for rectangular plates (Traub prefers Purvis for total lift; unresolved); low for delta wings at low Re | Built in part: a side-edge vortex normal force `C_N = K_v sin² α` with `K_v = π · min(2/AR, 1)`, fitted to plain plates, not Larson formula ([D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)). |
| 4 | Raise the zero-lift drag: keep `2.656/√Re` for friction, and set the constant for edges so that a clean wing gets about 0.02 at Re 8e4. Check the whole plane against `C_Dmin` ≈ 0.07 at Re 1.2e4. | Ananda et al.; Pelletier and Mueller; Nihon University. | Glide ratio of a plain glider drops toward 8 to 9; flight times fall. | Medium | Built in part: friction `2 · 1.328 / √Re` plus a constant `extra_friction` (`crates/paper-flight/src/lib.rs`). Whether the whole plane meets the check against `C_Dmin` was not re-measured here. |
| 5 | Model a small bent trailing edge (elevator) in the same lifting group as camber of the main strips: add `τ(E) · η` to the angle of attack of each strip that crosses the flap, and add the moment `C_m,c/4(η)`, instead of a separate surface with its own leading edge. | Thin-airfoil theory (ERAU textbook); our comparison above. | Correct lift change from elevator trim: about four times the current value. Trimmed planes fly slower and at lower angles for the same elevator. | Medium (theory only; viscous losses at low Re not measured) | Built: [D22](../flight/README.md#d22-paper-that-goes-on-across-a-line-is-one-surface). |
| 6 | Add rotational lift: a normal force `½ ρ |u| · C_R · ω_pitch · c²` per unit span, acting at mid-chord, with `C_R` = 1.1 as start value (π in theory). | Andersen et al.; Pomerenk and Ristroph; our calculation of the three-quarter-chord difference. | Changes pitch damping and the shape of tumbling and of the first moments after the throw. Little effect on steady glides. | Medium | Built: `C_R` = 1.1 with a span factor (`aero/strip.rs`, [D11 parameters](../flight/README.md#parameters)). |
| 7 | Keep Helmbold's lift slope; expose the 2D slope `C_lα` as a parameter (start 2π; 5.2 to 5.4 reproduces Li et al. and Pelletier and Mueller's measured 5.37 per radian). | Ananda et al.; Traub; Torres and Mueller; Pelletier and Mueller (opened). | None by default; allows tuning at low Re. | High | Not taken: the attached flow comes from a vortex lattice, not from Helmbold ([D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip)); the code has no 2D slope parameter. |
| 8 | Added mass with a finite-span factor. | 2D value verified; span factor `k` from Gracey's Figure 9 (measured from the figure). | Fast motions only, as the flight docs already state. | Low for the factor | Built: `crates/paper-flight/src/added_mass.rs` ([added mass](../flight/README.md#added-mass)). |
| 9 | Ground effect on induced drag within one span of the floor. | Prandtl's `σ(h/b)` from Wieselsberger, NACA TM-77, for `h/b` 1/15 to 1/2; planform dependence (Phillips and Hunsaker, read 2026-12-11: fits for `AR` 4 to 20 only). | Slightly longer final glide near the floor. | Low | Not built: "Not planned" in [what the model leaves out](../flight/README.md#what-the-model-leaves-out). |

## Open questions

- **Separated normal force between stall and 90° for finite plates (mostly answered).** Lindenburg's formula was confirmed and compared with Ortiz et al. (see the Lindenburg section). It is 10 % high from 35° to 90° and at 30° it gives `C_L` 0.78 for `AR` 3 where Ananda et al. measure 0.55 to 0.7. Still open: a version fitted to low-Re thin plates (`C_90` 1.1, lower between 35° and 55°). *Corrected 2026-12-11 ([page 14](14-dart-aerodynamics.md#what-should-change-on-other-pages)):* the peak for `AR` below 1.6 is now measured by two sources, Torres and Mueller and Liu and Hsiao ([section 6](14-dart-aerodynamics.md#6-liu-and-hsiao-thin-rectangular-plates-of-aspect-ratio-1-to-3): after the stall of the square plate the normal force is about a quarter above our plate formula).
- **Centre of pressure of the vortex lift.** Traub states that the side-edge vortex contribution moves aft as α grows, but gives no numbers. For delta wings the vortex lift acts further aft than the potential lift; we have no value.
- **`K_v` for delta wings at Re 1e4 to 1e5.** One force measurement found (corrected 2026-12-11, see [page 14, section 1](14-dart-aerodynamics.md#1-schlüter-the-classic-dart-in-a-water-tunnel-and-in-les)): Schlüter's flat delta at Re 75 000 matches Polhamus' constants within 0.05 in `C_L` from 10° to 30°. It is one planform (sweep 75°) and one Reynolds number.
- **Centre of pressure for low `AR`.** Li et al.'s `ℓ(α)` is 2D. Whether its shift should stretch with the larger stall angles of low-`AR` wings is open.
- **Hoerner's own plot of `C_D90` against `AR`.** Still not seen; three secondary sources agree on 1.1 to 1.2 for `AR` up to 5.
- **Purvis against Larson for the side-edge vortex constant.** They differ by 40 % to 60 %. Larson fits Lamar and Mizoguchi's vortex share; Purvis fits the total lift curves per Traub. Decide by running the model against Torres and Mueller's curves.
- **Aerodynamic centre against `AR` for `AR` below 2.** Pelletier and Mueller show that it lies ahead of the quarter chord near α = 0 for `AR` 1 to 6, but give no value. Torres and Mueller's values are read (corrected 2026-12-11): at 0° the centre of lift lies 0.145 to 0.20 of the chord behind the leading edge for `AR` 0.75 to 2 and moves back by 0.15 to 0.2 chords with the angle ([page 14, section 8](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)).
- **Wing-keel interference and roll due to sideslip of the planform.** No paper-plane data; low-`AR` flat wings give about half the classic prediction.
- **Flap effectiveness at low Re.** Thin-airfoil `τ` is an upper bound; measured values were not found.
- **Lift slope of the Nihon plane.** 7.6 per radian needs its reference area. The paper does not give it; the weight balance suggests about 60 cm² (see above), unverified. Ask the authors or rebuild the plane from the dimensions in the paper.
- **Torres and Mueller's own paper (read 2026-12-11).** The AIAA paper was read first-hand from the owner's copy ([page 14, section 8](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)). Open: the DTIC report, which holds the complete data set ([to fetch](12-to-fetch.md), item 6).
- **Added-mass span factor and ground-effect formula (mostly answered, 2026-12-11).** The span factor comes from Gracey's Figure 9 and the ground-effect factor from Wieselsberger (see [Added mass](#added-mass) and [Ground effect](#ground-effect)). Phillips and Hunsaker is read (corrected 2026-12-11, see [page 14, section 3](14-dart-aerodynamics.md#3-phillips-and-hunsaker-ground-effect-from-lifting-line-theory)): its fits cover `AR` 4 to 20 only, so the dependence on planform and lift coefficient is known there and not for a paper plane. Still open: `k` below `AR` 1, where Gracey's curves are steep and hard to read.

## Failed downloads

Still failed after the second pass with a real browser (Firefox and Chromium). Every other URL of the first list now loads or was replaced; see [Sources](#sources). *Corrected 2026-12-11:* three rows are removed because the owner's copies were read first-hand: Torres and Mueller (AIAA paper), Liu and Hsiao, and Phillips and Hunsaker ([page 14](14-dart-aerodynamics.md), sections 8, 6 and 3). The DTIC report of Torres and Mueller stays in the table because it holds the complete data set.

| URL | What we wanted | What we tried |
|---|---|---|
| <https://apps.dtic.mil/sti/pdfs/ADA397533.pdf> | Torres and Mueller, Notre Dame final report: stall angle, lift slope, `C_Lmax`, aerodynamic centre against `AR` for flat plates `AR` 0.5 to 2 | DTIC redirects every PDF URL to a maintenance page (`/landingpage/maint.html`): the `sti/pdfs`, `dtic/tr/fulltext/u2/a397533.pdf` and `sti/tr/pdf` forms; two Wayback Machine URLs returned 404 |
| <https://scispace.com/pdf/aerodynamics-of-low-aspect-ratio-wings-at-low-reynolds-4puhe92oc5.pdf> (also `typeset.io/pdf/...`) | Mirror of the same report | Firefox: HTTP 202 with an empty page; Chromium: HTTP 403 (Cloudflare) |
| <https://typeset.io/pdf/aerodynamic-measurements-at-low-raynolds-numbers-for-fixed-bxpo2mcyza.pdf> | Mueller, flat-plate data at Re 1e5 | Not retried (same host as the line above, which fails) |
| <https://reports.aerade.cranfield.ac.uk/handle/1826.2/3689> | Fail, Lawford and Eyre, R&M 3120: `C_D90` against `AR` up to 20 | HTTP 502 |
| <https://apps.dtic.mil/sti/pdfs/AD0737203.pdf> | Added mass of thin rectangular plates against `AR` (Leibowitz, NSRDC Report 2976C, 1971, per a search snippet) | DTIC maintenance page; HTTP 403 on 2026-12-11. No longer needed: Gracey's Figure 9 answers the question. |
| <https://home.hvl.no/ansatte/gste/ftp/MarinLab_files/Litteratur/DNV/rp-c205.pdf> | DNV-RP-C205 added-mass table of rectangular plates | HTTP 404; Wayback Machine 404; NREL heave-plate compilation (`nrel.gov/docs/fy24osti/87275.pdf`) failed with a certificate error in Firefox and loaded no text in Chromium; Brennen's review at Caltech authors returned 404 |

Retried on 2026-12-11 (round H, plain HTTP; the headless browser could not start). Two items load now and are used above: Wieselsberger, NACA TM-77 (ground effect) and Gracey, NACA Report 707 (added mass, Figure 9). Everything else in the table still fails: DTIC and the AIAA site answer HTTP 403, SciSpace 403, Cambridge shows the abstract only, Cranfield AERADE answers HTTP 502 ("down for maintenance"), CORE 403, the Utah State PDF 403, the DNV and NREL copies do not load. Library details for the papers that matter are in [to fetch](12-to-fetch.md).

Loaded this pass and used: Pelletier and Mueller 2000 (via a Scribd copy of the journal paper), Polhamus NASA TN D-3767 (`ntrs.nasa.gov/api/citations/19670003842/downloads/19670003842.pdf`), Lamar NASA TR R-428, Lindenburg ECN-RX--01-004, Ortiz et al. (PDF), Traub (PDF), the Nihon University paper, the vibrationdata copy of a NASA lift-and-drag note, the Princeton page (a Munson, Young and Okiishi plot of `C_D` against Re; no aspect-ratio data, so not cited).

## Sources

- Ananda, Sukumar, Selig, measured aerodynamics of flat-plate wings `AR` 2 to 5, Aerospace Science and Technology 2015: <https://m-selig.ae.illinois.edu/pubs/AnandaSukumarSelig-2015-AeroSciTech-LowReWings.pdf>
- Ananda, Sukumar, Selig, AIAA 2012-3026 (earlier version of the same tests): <https://m-selig.web.engr.illinois.edu/pubs/AnandaSukumarSelig-2012-AIAA-2012-3026.pdf>
- Ortiz, Rival, Wood, forces and moments on flat plates of small aspect ratio, Energies 2015 (contains the Torres and Mueller table and ESDU 70015): <https://www.mdpi.com/1996-1073/8/4/2438>
- Traub, lift components of low-aspect-ratio rectangular flat plates, Aerospace 2023: <https://www.mdpi.com/2226-4310/10/7/597>
- Mizoguchi, Kajikawa, Itoh, low-aspect-ratio wings at Re 5.2e4, Trans. JSASS 2016: <https://www.jstage.jst.go.jp/article/tjsass/59/2/59_T-15-28/_pdf>
- Mizoguchi and Itoh, effect of aspect ratio at Re 1e4, AIAA Journal 2013 (abstract only): <https://bvbvf1.bib-bvb.de/vufind/PrimoRecord/cdi_proquest_miscellaneous_1417868686>
- Pelletier and Mueller, Journal of Aircraft 37(5), 2000, full text (Scribd copy; abstract at <https://typeset.io/papers/low-reynolds-number-aerodynamics-of-low-aspect-ratio-thin-2jtrp6hdzi>): <https://www.scribd.com/document/90758138/ND-paper>
- Liu and Hsiao, low-aspect-ratio thin plates `AR` 1 to 3, Journal of Mechanics 2012 (abstract on the page; read in full on 2026-12-11 from the owner copy, page 14, section 6): <https://cambridge.org/core/journals/journal-of-mechanics/article/aerodynamic-investigations-of-lowaspectratio-thin-plate-wings-at-low-reynolds-numbers/9099066D94CDB704D93C86F0752B3427>
- Torres and Mueller, low-aspect-ratio wing aerodynamics at low Reynolds numbers, AIAA Journal 42(5), 2004, DOI 10.2514/1.439 (read in full on 2026-12-11 from the owner copy, page 14, section 8)
- Su, Fan, Onoue, Vejdani, Breuer, quasi-steady model at Re 2e4 to 5e4: <https://arxiv.org/abs/2302.09602>
- Pomerenk and Ristroph, equilibria and stability of plates: <https://arxiv.org/abs/2408.08864>
- Pomerenk and Ristroph, quasi-steady flapping: <https://arxiv.org/abs/2508.19899>
- Andersen, Pesavento, Wang, unsteady aerodynamics of fluttering and tumbling plates, JFM 2005: <https://dragonfly.tam.cornell.edu/publications/2005_JFM_Andersen_Pesavento_Wang_a.pdf>
- Polhamus, a concept of the vortex lift of sharp-edge delta wings based on a leading-edge-suction analogy, NASA TN D-3767, 1966: <https://ntrs.nasa.gov/api/citations/19670003842/downloads/19670003842.pdf>
- Lamar, extension of leading-edge-suction analogy to wings with separated flow around the side edges, NASA TR R-428, 1974: <https://ntrs.nasa.gov/api/citations/19740026346/downloads/19740026346.pdf>
- Lindenburg, stall coefficients, ECN-RX--01-004, 2000 (the `StC` model): <https://publicaties.ecn.nl/PdfFetch.aspx?nr=ECN-RX--01-004>
- Phillips and Hunsaker, lifting-line predictions for induced drag and lift in ground effect, J. Aircraft 2013 (abstract on the page; read in full on 2026-12-11 from the owner copy, page 14, section 3): <https://digitalcommons.usu.edu/mae_facpub/81>
- Wieselsberger, "Wing Resistance Near the Ground", NACA Technical Memorandum 77, April 1922, translated from Zeitschrift für Flugtechnik und Motorluftschiffahrt 1921, No. 10 (read as page images, pages 4 and 5): <https://ntrs.nasa.gov/api/citations/19930081293/downloads/19930081293.pdf>
- Gracey, "The additional-mass effect of plates as determined by experiments", NACA Report 707, 1941 (equation 2 and Figure 9 read as page images): <https://ntrs.nasa.gov/api/citations/19930091785/downloads/19930091785.pdf>
- NASA note "Aerodynamic lift and drag coefficients" with the Fox and McDonald plot of `C_D` of a normal plate against `AR`: <http://www.vibrationdata.com/tutorials/Lift.pdf>
- Polhamus, charts for vortex lift, NASA 1971 (not opened this pass): <https://ntrs.nasa.gov/api/citations/19710012498/downloads/19710012498.pdf>
- Ol and Gharib, leading-edge vortices on nonslender delta wings at low Re (abstract): <https://resolver.caltech.edu/CaltechAUTHORS:OLMaiaaj03>
- Linehan and Mohseni, roll moment due to sideslip of thin low-`AR` wings: <https://par.nsf.gov/servlets/purl/10097585>
- Tokuhiro, Kawashima, Ohtake, Nihon University, measurement of a model paper airplane (Japanese): <https://www.cst.nihon-u.ac.jp/research/gakujutu/61/pdf/K3-57.pdf>
- Imperial College, drag of fractal and square plates (Fail et al. values): <https://www.imperial.ac.uk/media/imperial-college/research-centres-and-groups/turbulence-mixing-and-flow-control-group/FDR-Fractal_Plates.pdf>
- Fail, Lawford, Eyre, R&M 3120 (abstract): <https://reports.aerade.cranfield.ac.uk/handle/1826.2/3689?show=full>
- Wikipedia, drag coefficient table: <https://en.wikipedia.org/wiki/Drag_coefficient>
- ERAU, Introduction to Aerospace Flight Vehicles, classic airfoil theory (flap formulas): <https://eaglepubs.erau.edu/introductiontoaerospaceflightvehicles/chapter/classic-airfoil-theory>
- Mantle, induced drag of wings in ground effect (abstract): <https://www.cambridge.org/core/journals/aeronautical-journal/article/abs/induced-drag-of-wings-in-ground-effect/841FD97490FA9CD15DA0F01921C4E6EF>
- Wikipedia, paper plane: <https://en.wikipedia.org/wiki/Paper_plane>
