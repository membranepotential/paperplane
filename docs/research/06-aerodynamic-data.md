# Research: aerodynamic data for the force model

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them. Numbers marked **our calculation** were computed by us from formulas or data in the cited sources.*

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

Torres and Mueller measured thin rectangular flat-plate wings with `AR` 0.5 to 2 in a wind tunnel at Re about 7e4 to 1e5. They fitted `C_L = K_p · sin α · cos² α + π · cos α · sin² α`, with the vortex constant fixed at π, and `C_D = C_D0 + K · C_L²`. The table comes from Ortiz, Rival and Wood (2015), who read the values off the figures of Torres and Mueller. `α_m` is the highest angle for which the fit holds, close to the stall angle.

| AR | Stall angle `α_m` | `K_p` measured | `K_p` Helmbold (our calculation) | `K` measured | `1/K_p` Helmbold (our calculation) |
|---|---|---|---|---|---|
| 0.5 | 35° | 0.831 | 0.773 | 0.67 | 1.29 |
| 0.75 | 33° | 1.26 | 1.139 | 0.565 | 0.88 |
| 1.0 | 28° | 1.59 | 1.483 | 0.53 | 0.67 |
| 1.25 | 20° | 1.85 | 1.802 | 0.483 | 0.56 |
| 1.5 | 15° | 2.10 | 2.094 | 0.417 | 0.48 |
| 1.75 | 14° | 2.35 | 2.361 | 0.409 | 0.42 |
| 2.0 | 13° | 2.59 | 2.603 | 0.374 | 0.38 |

Findings:

- Helmbold's formula matches the measured `K_p` within 1 % for `AR` 1.5 to 2 and within 11 % down to `AR` 0.5.
- The stall angle grows steeply below `AR` 1.5. The 2D stall angle of 14° in the Li et al. model fits only `AR` of about 1.5 to 2.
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
| `C_Dmin` of Pelletier and Mueller | about 0.0175 | `AR` 3 flat plate, Re 8e4, thickness 2.6 % |
| `C_Dmin` of Shields and Mohseni | about 0.04, judged less accurate by Ananda et al. | `AR` 3 flat plate, Re 8e4 |
| Aerodynamic centre `x_ac` | 0.20 to 0.27 at low angles; moves to about 0.5 as the angle approaches stall | rectangular, `AR` 2 to 5, Re 1e5 |
| Hysteresis | none observed | all wings |

Ananda et al. also quote Oswald factors `e0`, the efficiency factor in `C_D = C_Dmin + C_L²/(π · e0 · AR)`, from Pelletier and Mueller at Re 1.4e5: 0.39, 0.34 and 0.22 for `AR` 2, 3 and 6. For a plate whose force is normal to its surface, `e0 = K_p / (π · AR)`. With Helmbold this gives 0.41, 0.36 and 0.24 (our calculation). The match confirms the normal-force assumption of [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure): the model needs no separate induced-drag term. Traub (2023) states the same rule: for thin sharp-edged plates `C_D − C_Dmin = C_L · tan α`.

### Very low aspect ratios (Mizoguchi, Kajikawa and Itoh 2016)

Rectangular flat plates, chord 90 mm, thickness 1 mm, `AR` 0.5 to 1.5 in steps of 0.1, Re 5.2e4, turbulence 1.4 %.

- `AR` 1.3 to 1.5: maximum lift at about 20°, no hysteresis.
- `AR` 1.2: maximum lift at 28°; it rises further toward `AR` 1.0. Maximum lift grows strongly as `AR` falls toward 1.
- Stall hysteresis appears for `AR` 0.7 to 1.2 and is widest at `AR` 1.0.
- Share of vortex lift at 5°: 5 % of total lift for `AR` 1.5, 13 % for `AR` 1.0, 25 % for `AR` 0.5.
- `K_p` and `K_v` agree with data at Re 1.1e4 (Okamoto and Azuma) and 1e5 (Torres and Mueller). The authors conclude that both are not sensitive to Re at low `AR`.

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
| Wikipedia table | 1.98 to 2.05 | long plate, 2D |
| Su et al. (2025) | 2.0 | `AR` 6 with end plate, close to 2D |
| Li et al. (2022) | 1.9 | 2D plate in water tunnel, Re 2e3 to 4e3 |

The value 1.9 holds only for a plate that is effectively infinite. A paper plane wing has `AR` between about 0.5 and 5, so `C_D90` is 1.15 to 1.2. The flight docs' guess of "about 1.2 for square plates" is right; the 1.9 for "long plates" is wrong for any real wing. Hoerner's full table of `C_D90` against `AR` was not found; the claim that `C_D90` rises toward 2 only above `AR` of about 10 comes from Fail et al.'s abstract and is otherwise **unverified**.

## Vortex lift on delta wings and low-aspect-ratio wings

Polhamus' leading-edge suction analogy splits lift into a potential part and a vortex part:

```text
C_L  = K_p · sin α · cos² α + K_v · cos α · sin² α
ΔC_D = K_p · sin² α · cos α + K_v · sin³ α          (Polhamus 1971)
C_N  = K_p · sin α · cos α  + K_v · sin² α           (normal force, = C_L / cos α)
```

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

Leading-edge vortex constants for sharp delta wings, from the Polhamus formula and Helmbold's `K_p` (our calculation; `AR = 4 / tan Λ`):

| Sweep `Λ` | AR | `K_p` | `K_v` |
|---|---|---|---|
| 60° | 2.31 | 2.87 | 3.47 |
| 65° | 1.87 | 2.48 | 3.38 |
| 70° | 1.46 | 2.04 | 3.31 |
| 75° | 1.07 | 1.58 | 3.24 |
| 80° | 0.71 | 1.08 | 3.19 |

For a dart with `AR` about 1, vortex lift adds about 19 % to the lift at 5° and about 38 % at 10° (our calculation from the table). Polhamus' own charts of `K_p` and `K_v` were found but not readable as text; the table above is not cross-checked against them.

### Does it hold at Re 1e4 to 1e5?

- **Rectangular plates: yes.** Mizoguchi et al. and Traub find `K_p` and `K_v` insensitive to Re from about 1e4 to 1e5 and beyond.
- **Delta wings: likely, not shown for forces.** Ol and Gharib (2003) measured flow fields on 50° and 65° delta wings at Re 6e3 to 1.5e4. Both wings carry stable leading-edge vortices down to 2.5°. The 65° wing matches known slender-wing behaviour qualitatively. We found no force measurements on sharp delta wings below Re 1e5, so the size of `K_v` at paper-dart Reynolds numbers is **unverified**.

## Measurements of real paper planes

| Source | Plane | Re | Result |
|---|---|---|---|
| Tokuhiro, Kawashima, Ohtake, Nihon University (2017) | Kent paper, span 330 mm, mass 11.5 g, length 300 mm, wing incidence 1.5°, cambered wing with thickened leading edge (max thickness 3.7 % at 24 % chord), mean chord 35.1 mm | 1.23e4 (wind 5.11 m/s) | Lift linear from −10° to 5°, slope 0.133 per degree. Lift flattens between 7° and 10° with little drag change (gentle stall). `C_Dmin` = 0.0685. Maximum `L/D` = 8.82 at α = 2°. Minimum sink 0.497 m/s at α = 2°. Free flight: 5.04 m/s at α = 5.5°. |
| Li et al. (2022) | flat plates | 2e3 to 4e3 | maximum `L/D` 3 to 4 (see [aerodynamics](02-aerodynamics.md)) |
| Wikipedia | origami planes | | glide ratio "often not better than 7.5" (secondary source) |

The lift slope of 0.133 per degree is 7.6 per radian, more than 2π. The paper does not state the reference area. Most likely it is the wing area alone while the fuselage and tail also carry lift; this is **unverified**. With span 330 mm and mean chord 35.1 mm the wing has `AR` of about 9.4 (our calculation), far above a typical dart. We found no wind-tunnel data from Ken Blackburn or other paper-plane studies with numbers.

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

Pomerenk and Ristroph (2025) and Andersen et al. (2005) use, for a thin plate of chord `l` per unit span: `m_normal = π · ρ · l² / 4`, `m_edgewise = 0`, and added moment of inertia `π · ρ · l⁴ / 128` about mid-chord, plus `m_normal · d²` for an offset `d` of the centre of mass. This confirms the 2D value in the flight docs. A factor for finite span was not found in a source we could read. The values `C_A` = 0.58 (`AR` 1), 0.76 (`AR` 2), 1.0 (`AR` ∞), relative to `π ρ c² b / 4`, are from memory of DNV-RP-C205 and are **unverified**.

### Rotational drag

Andersen et al. motivate their drag model by local normal-force strips: `dF = ½ ρ C_D90 |v_n| v_n dr`, with `v_n` including `r · θ̇`. Our station model already does this, so rotational damping needs no extra term.

### Dynamic stall and hysteresis

Ananda et al. found no hysteresis for `AR` 2 to 5. Mizoguchi et al. found stall hysteresis for `AR` 0.7 to 1.2 at Re 5.2e4. Torres and Mueller found none at `AR` 1. Dynamic stall under fast motion was not researched further.

### Is there a better model than Li et al.?

No. Pomerenk and Ristroph (2025) call the Li et al. model "the current state of the art". They keep its coefficients and add one term: a torque from rotational lift, `τ_RL = ½ ρ l C_R ω v_x (ℓ_CM − ℓ_CRL)`, with the point of action `ℓ_CRL` at mid-chord. They assume all coefficients independent of Re from 1e2 to 1e5. Their later paper (Pomerenk and Ristroph 2025, flapping) uses the same structure with lift slope 5, stall at 15°, stall width 5°, edge drag 0.1, skin friction `1.3 / √Re`, and `C_D90` = 1.8.

## Effects the model ignores

### Dihedral and lateral stability

- **Dihedral.** Our model gives each wing its own normal. In sideslip `β`, a wing tilted up by the dihedral angle `Γ` sees its angle of attack change by about `β · sin Γ`. This rolls the plane level, so the model already produces the dihedral effect without extra terms (our derivation).
- **Roll due to sideslip of a flat wing.** Linehan and Mohseni (2018) measured flat-plate wings at Re 7.5e4. For rectangular low-`AR` wings, the roll moment per sideslip per lift, `C_lβ / C_L`, is about half the value that classic vortex theory (Weissinger, Queijo) predicts. The tip vortex that rolls up over the windward wing reduces lateral stability. Our model gives zero roll moment for a flat, unswept wing in sideslip, because the force at each station depends only on the local velocity.
- **Wing rock.** Free-to-roll tests on low-`AR` wings show roll oscillations before stall, driven by lag in tip-vortex strength (Gresham et al., cited by Linehan and Mohseni).
- **Keel and interference.** We found no study of the keel of a paper plane, or of the interference between wing and keel, at these Reynolds numbers. Classic aircraft data on wing-body interference was not researched.

### Ground effect

Ground effect reduces induced drag when the wing is within about one span of the floor. Prandtl and Wieselsberger give an influence factor as a function of height over span `h/b`. McCormick's textbook formula `φ = (16 h/b)² / (1 + (16 h/b)²)` exists in a first and a corrected version; we could not read the correction. Mantle (2016) quotes `σ = 1 − 1.32 (h/b) / (1.05 + 7.4 h/b)`; its exact use is **unverified**. For a paper plane with a span of 0.2 m, the effect is limited to the last 20 cm of the flight.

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

How our model would treat an elevator today: the bent strip is a separate surface with its own leading edge. Its force for a deflection `η` is about `2π · E · η` (with lift slope 2π), acting near its own quarter chord. For `E` = 0.1 this gives a lift change of `0.63 · η` instead of `2.49 · η`, a quarter of the theory, and a pitching moment of `−0.42 · η` instead of `−0.54 · η`, about 80 % of the theory (our calculation). The pitch trim is roughly right; the lift change is far too small.

For a curved sheet with parabolic camber of height `h` (fraction of chord), the same theory gives zero lift at `α = −2h` and `C_m,c/4 = −π · h` (our calculation from the general thin-airfoil formulas). Pelletier and Mueller found cambered plates better than flat ones, with flow attached to higher angles. Measured flap effectiveness at these Reynolds numbers was not found.

## Proposed changes to the force model

Ordered by expected benefit.

| # | Change | Evidence | Expected effect on flights | Confidence |
|---|---|---|---|---|
| 1 | Set `C_90` from the lifting group's aspect ratio: `C_90 = 1.11 + 0.02 · (AR + 1/AR)`, about 1.15 to 1.21 for `AR` 1 to 5, instead of 1.9. | ESDU 70015 via Ortiz et al.; Fail et al.; Imperial College; 1.9 to 2.0 only for 2D plates. | Less drag and lift above stall: about 40 % less normal force in the separated part. Faster falling and tumbling, higher speed after a stall, higher lift-to-drag in steep throws. | High for 90°; medium for the shape between stall and 90° |
| 2 | Make the stall angle `α_s` depend on `AR`: 35° (0.5), 28° (1.0), 20° (1.25), 15° (1.5), 13° (2), about 10° to 12° for `AR` 2 to 5. | Torres and Mueller; Mizoguchi et al.; Ananda et al. | Low-`AR` planes (darts, wide-body gliders) keep lift and stay controllable at high angles; moderate-`AR` gliders stall slightly earlier than now. Shifts trim and the onset of stalls in a throw. | High for `AR` ≤ 2; medium above |
| 3 | Add vortex lift to the attached-flow normal force for lifting groups with `AR` below about 2: `C_N,att = a · sin α · cos α + K_v · sin² α`. Use Purvis' side-edge `K_v` for straight edges; for a swept leading edge add Polhamus' `K_v = (a − a²/(π·AR)) / cos Λ`. | Traub; Torres and Mueller; Mizoguchi et al.; Polhamus. | 13 % to 25 % more lift at 5° for `AR` 1 to 0.5, more at 10°. Darts glide flatter at higher angles. | Medium for rectangular plates; low for delta wings at low Re |
| 4 | Raise the zero-lift drag: keep `2.656/√Re` for friction, and set the constant for edges so that a clean wing gets about 0.02 at Re 8e4. Check the whole plane against `C_Dmin` ≈ 0.07 at Re 1.2e4. | Ananda et al.; Pelletier and Mueller; Nihon University. | Glide ratio of a plain glider drops toward 8 to 9; flight times fall. | Medium |
| 5 | Model a small bent trailing edge (elevator) in the same lifting group as camber of the main strips: add `τ(E) · η` to the angle of attack of each strip that crosses the flap, and add the moment `C_m,c/4(η)`, instead of a separate surface with its own leading edge. | Thin-airfoil theory (ERAU textbook); our comparison above. | Correct lift change from elevator trim: about four times the current value. Trimmed planes fly slower and at lower angles for the same elevator. | Medium (theory only; viscous losses at low Re not measured) |
| 6 | Add rotational lift: a normal force `½ ρ |u| · C_R · ω_pitch · c²` per unit span, acting at mid-chord, with `C_R` = 1.1 as start value (π in theory). | Andersen et al.; Pomerenk and Ristroph; our calculation of the three-quarter-chord difference. | Changes pitch damping and the shape of tumbling and of the first moments after the throw. Little effect on steady glides. | Medium |
| 7 | Keep Helmbold's lift slope; expose the 2D slope `C_lα` as a parameter (start 2π; 5.2 to reproduce Li et al.). | Ananda et al.; Traub; Torres and Mueller. | None by default; allows tuning at low Re. | High |
| 8 | Added mass with a finite-span factor. | 2D value verified; span factor unverified. | Fast motions only, as the flight docs already state. | Low for the factor |
| 9 | Ground effect on induced drag within one span of the floor. | Prandtl and Wieselsberger; exact form unverified. | Slightly longer final glide near the floor. | Low |

## Open questions

- **Separated normal force between stall and 90° for finite plates.** Ananda et al. see post-stall lift about constant at 0.55 to 0.7 up to 30°. `C_90 · sin α` with `C_90` = 1.2 gives a lift of only 0.47 at 20° for `AR` 3 (our calculation). A curve that rises faster than `sin α` may be needed. A formula `C_N = C_D90 · sin α / (0.56 + 0.44 · sin α)`, attributed to Lindenburg, would fit, but is **unverified** (from memory). The data in Ortiz et al., figure 4c, could settle it.
- **Centre of pressure of the vortex lift.** Traub states that the side-edge vortex contribution moves aft as α grows, but gives no numbers. For delta wings the vortex lift acts further aft than the potential lift; we have no value.
- **`K_v` for delta wings at Re 1e4 to 1e5.** No force data found.
- **Centre of pressure for low `AR`.** Li et al.'s `ℓ(α)` is 2D. Whether its shift should stretch with the larger stall angles of low-`AR` wings is open.
- **Hoerner's table of `C_D90` against `AR`.** Not found as text.
- **Wing-keel interference and roll due to sideslip of the planform.** No paper-plane data; low-`AR` flat wings give about half the classic prediction.
- **Flap effectiveness at low Re.** Thin-airfoil `τ` is an upper bound; measured values were not found.
- **Lift slope of the Nihon plane.** 7.6 per radian needs its reference area.
- **Torres and Mueller's own paper.** All their numbers here come through Ortiz et al., Ananda et al. and Mizoguchi et al.; the original was behind a paywall.

## Failed downloads

Pages and PDFs that did not load (HTTP 403, an HTML error page instead of the PDF, or a paywall). A retry with a real browser may get them.

| URL | What we wanted from it |
|---|---|
| <https://apps.dtic.mil/sti/pdfs/ADA397533.pdf> | Torres and Mueller, Notre Dame final report: lift slope, stall angle, `C_Lmax`, `C_Dmin`, centre of pressure for flat plates `AR` 0.5 to 2, first hand |
| <https://scispace.com/pdf/aerodynamics-of-low-aspect-ratio-wings-at-low-reynolds-4puhe92oc5.pdf> | Mirror of the same report |
| <https://typeset.io/pdf/aerodynamic-measurements-at-low-raynolds-numbers-for-fixed-bxpo2mcyza.pdf> | Mueller, aerodynamic measurements for fixed-wing micro air vehicles: flat-plate data at Re 1e5 |
| <https://www.scribd.com/document/90758138/ND-paper> | Possibly Pelletier and Mueller 2000 full text (page was truncated): lift slope, `C_Dmin`, `C_m` per `AR` |
| <https://arc.aiaa.org/doi/pdf/10.2514/1.439> | Torres and Mueller, AIAA Journal 2004, original paper (paywall) |
| <https://cambridge.org/core/journals/journal-of-mechanics/article/aerodynamic-investigations-of-lowaspectratio-thin-plate-wings-at-low-reynolds-numbers/9099066D94CDB704D93C86F0752B3427> | Liu and Hsiao 2012: lift curves, stall angle and vortex lift for `AR` 1 to 3 at Re 1e4 to 1e5 (paywall) |
| <https://ntrs.nasa.gov/archive/nasa/casi.ntrs.nasa.gov/19670003842.pdf> | Polhamus, NASA TN D-3767 (1966): `K_p` and `K_v` for delta wings and comparison with data |
| <https://ntrs.nasa.gov/api/citations/19710012498/downloads/19710012498.pdf> | Loaded, but the `K_p` and `K_v` charts are images; a reader must take the values off the charts |
| <https://www.princeton.edu/~maelabs/hpt/mechanics/mecha_54.htm> | `C_D90` of plates normal to the flow against aspect ratio |
| <https://reports.aerade.cranfield.ac.uk/handle/1826.2/3689> | Fail, Lawford and Eyre, R&M 3120: `C_D90` against `AR` up to 20 (no PDF link found on the page) |
| <http://www.vibrationdata.com/tutorials/Lift.pdf> | Hoerner's figure of `C_D90` against `AR` (not tried; text extraction in search was garbled) |
| <https://core.ac.uk/download/32571419.pdf> | Phillips and Hunsaker, ground effect: the corrected McCormick formula |
| <https://apps.dtic.mil/sti/pdfs/AD0737203.pdf> | Added mass of thin rectangular plates against aspect ratio |
| <https://home.hvl.no/ansatte/gste/ftp/MarinLab_files/Litteratur/DNV/rp-c205.pdf> | DNV-RP-C205 table of added mass of flat rectangular plates (to verify 0.58, 0.76 for `AR` 1, 2) |

## Sources

- Ananda, Sukumar, Selig, measured aerodynamics of flat-plate wings `AR` 2 to 5, Aerospace Science and Technology 2015: <https://m-selig.ae.illinois.edu/pubs/AnandaSukumarSelig-2015-AeroSciTech-LowReWings.pdf>
- Ananda, Sukumar, Selig, AIAA 2012-3026 (earlier version of the same tests): <https://m-selig.web.engr.illinois.edu/pubs/AnandaSukumarSelig-2012-AIAA-2012-3026.pdf>
- Ortiz, Rival, Wood, forces and moments on flat plates of small aspect ratio, Energies 2015 (contains the Torres and Mueller table and ESDU 70015): <https://www.mdpi.com/1996-1073/8/4/2438>
- Traub, lift components of low-aspect-ratio rectangular flat plates, Aerospace 2023: <https://www.mdpi.com/2226-4310/10/7/597>
- Mizoguchi, Kajikawa, Itoh, low-aspect-ratio wings at Re 5.2e4, Trans. JSASS 2016: <https://www.jstage.jst.go.jp/article/tjsass/59/2/59_T-15-28/_pdf>
- Mizoguchi and Itoh, effect of aspect ratio at Re 1e4, AIAA Journal 2013 (abstract only): <https://bvbvf1.bib-bvb.de/vufind/PrimoRecord/cdi_proquest_miscellaneous_1417868686>
- Pelletier and Mueller, Journal of Aircraft 2000 (abstract only): <https://typeset.io/papers/low-reynolds-number-aerodynamics-of-low-aspect-ratio-thin-2jtrp6hdzi>
- Liu and Hsiao, low-aspect-ratio thin plates `AR` 1 to 3, Journal of Mechanics 2012 (abstract only): <https://cambridge.org/core/journals/journal-of-mechanics/article/aerodynamic-investigations-of-lowaspectratio-thin-plate-wings-at-low-reynolds-numbers/9099066D94CDB704D93C86F0752B3427>
- Su, Fan, Onoue, Vejdani, Breuer, quasi-steady model at Re 2e4 to 5e4: <https://arxiv.org/abs/2302.09602>
- Pomerenk and Ristroph, equilibria and stability of plates: <https://arxiv.org/abs/2408.08864>
- Pomerenk and Ristroph, quasi-steady flapping: <https://arxiv.org/abs/2508.19899>
- Andersen, Pesavento, Wang, unsteady aerodynamics of fluttering and tumbling plates, JFM 2005: <https://dragonfly.tam.cornell.edu/publications/2005_JFM_Andersen_Pesavento_Wang_a.pdf>
- Polhamus, charts for vortex lift, NASA 1971: <https://ntrs.nasa.gov/api/citations/19710012498/downloads/19710012498.pdf>
- Ol and Gharib, leading-edge vortices on nonslender delta wings at low Re (abstract): <https://resolver.caltech.edu/CaltechAUTHORS:OLMaiaaj03>
- Linehan and Mohseni, roll moment due to sideslip of thin low-`AR` wings: <https://par.nsf.gov/servlets/purl/10097585>
- Tokuhiro, Kawashima, Ohtake, Nihon University, measurement of a model paper airplane (Japanese): <https://www.cst.nihon-u.ac.jp/research/gakujutu/61/pdf/K3-57.pdf>
- Imperial College, drag of fractal and square plates (Fail et al. values): <https://www.imperial.ac.uk/media/imperial-college/research-centres-and-groups/turbulence-mixing-and-flow-control-group/FDR-Fractal_Plates.pdf>
- Fail, Lawford, Eyre, R&M 3120 (abstract): <https://reports.aerade.cranfield.ac.uk/handle/1826.2/3689?show=full>
- Wikipedia, drag coefficient table: <https://en.wikipedia.org/wiki/Drag_coefficient>
- ERAU, Introduction to Aerospace Flight Vehicles, classic airfoil theory (flap formulas): <https://eaglepubs.erau.edu/introductiontoaerospaceflightvehicles/chapter/classic-airfoil-theory>
- Mantle, induced drag of wings in ground effect (abstract): <https://www.cambridge.org/core/journals/aeronautical-journal/article/abs/induced-drag-of-wings-in-ground-effect/841FD97490FA9CD15DA0F01921C4E6EF>
- Wikipedia, paper plane: <https://en.wikipedia.org/wiki/Paper_plane>
