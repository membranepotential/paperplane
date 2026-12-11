# Research: aerodynamics of paper planes

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them.*

Back to the [docs index](../README.md).

Used by: [flight](../flight/README.md), mainly [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) and [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure).

### Flow regime

The Reynolds number `Re = V · c / ν` compares inertia to viscosity. For a wing chord `c` of 0.1 m and air (`ν ≈ 1.5e-5 m²/s`):

| Situation | Speed | Re |
|---|---|---|
| Gentle glide | 5 m/s | about 3e4 |
| Hard throw | 25 m/s | about 1.7e5 |

At these Reynolds numbers a thin flat plate works about as well as a shaped airfoil. A measurement at Nihon University found a steady glide at about 5 m/s and 5.5° angle of attack at Re = 1.23e4.

Glide ratios are low. Li et al. (below) found a maximum between 3 and 4 for their plates. Wikipedia cites up to about 7.5 for origami planes.

## Why a flat sheet can fly stably

Source: Li, Goodwill, Wang, Ristroph, "Centre of mass location, flight modes, stability and dynamic modelling of gliders", Journal of Fluid Mechanics 937 (2022).

The authors drop thin plates with the centre of mass at different positions along the chord. The position is given as a fraction of the chord, measured from mid-chord toward the leading edge:

| Centre of mass position | Flight mode (paper in air) |
|---|---|
| 0 and 0.08 | Tumbling |
| 0.14 | Unsteady, bounding |
| 0.24 | Smooth gliding |
| 0.31 | Diving |

*Added 2026-12-11, from [page 16](16-flight-modes.md#the-mode-map-in-numbers):* the same experiment in water (acrylic plates, Re 10³ to 10⁴) gives borders at 0.017 (fluttering to progressive fluttering), 0.15 (to bounding), 0.22 (to gliding) and 0.29 (to diving). The air points above are the ones that table lists for paper.

The cause is the **centre of pressure**, the point where the total air force acts. On a thin plate it moves with the angle of attack. At small angles it sits near the quarter-chord point. At large angles it lies 0.12 to 0.13 chords ahead of mid-chord (between 15° and 30°) and reaches mid-chord at 90° (corrected 2026-12-11, see [page 16](16-flight-modes.md#the-experiments)). If the centre of mass sits near the quarter-chord point, any disturbance in angle produces a torque that turns the plate back. This is the whole stability mechanism of a paper plane, and it is why folding more layers into the nose matters.

Their force model, which reproduces all modes above:

```text
Blend between attached and separated flow (α in degrees, 0…90):
  f(α)  = ½ · [1 − tanh((α − 14°) / 6°)]

Lift:  C_L = f · 5.2 · sin α            + (1 − f) · 0.95 · sin 2α
Drag:  C_D = f · (0.1 + 5.0 · sin² α)   + (1 − f) · 1.9 · sin² α

Centre of pressure, distance from mid-chord as a fraction of the chord (α in radians):
  ℓ(α) = f · (0.3 − 3.5 · α²) + (1 − f) · 0.2 · (1 − α / (π/2))
```

Limits of this model, stated by the authors or evident from the setup:

- It is two-dimensional. The plates had side fins to keep the flow two-dimensional.
- The coefficients were fitted to water-tunnel data at Re = 2000 to 4000. Paper planes fly at Re that is 10 to 50 times higher.
- It is quasi-steady: the force depends only on the current motion, not on the wake.
- Bounding flight is reproduced only roughly.

The model also contains **added mass**: a body that accelerates through air must accelerate some air with it, which acts like extra mass. For a plate of chord `l` moving normal to its surface, the added mass per unit span is `π · ρ · l² / 4`.

## Finite wings and swept wings

Li et al. is a 2D model. Real planes need two corrections. Both are standard results; we did not read the primary sources in full.

- **Aspect ratio.** A wing with small span relative to its chord produces less lift per degree than a 2D plate. Helmbold's formula gives the lift slope `a = 2π·AR / (2 + √(AR² + 4))` with `AR = span² / area`. **Unverified** (from memory).
- **Vortex lift.** Sharp-edged swept wings, like the delta shape of a dart, gain extra lift from vortices along the leading edge. Polhamus' leading-edge suction analogy gives `C_L = K_p · sin α · cos² α + K_v · sin² α · cos α`. The formula is confirmed by the NASA reports; the values of `K_p` and `K_v` were not looked up on 2026-12-09. *As of 2026-12-11:* they are looked up in [page 06](06-aerodynamic-data.md#delta-wings-values-from-polhamus-own-report-opened-this-pass) and the formulas that give them are in [page 06](06-aerodynamic-data.md#formulas-for-k_p-and-k_v); the force model uses a side-edge vortex normal force `C_N = K_v sin² α` in `crates/paper-flight/src/aero/strip.rs`, built with [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide).

## How flight simulators handle the full range of angles

Classic simulators use stability derivatives, which only hold for small angles. For aerobatic model aircraft, Selig (2010) and Khan and Nahon (2015) split the aircraft into parts and compute a force for each part from its local air velocity, with force curves that cover all angles from 0° to 360°. We use the same approach.

## Sources

- Li et al., JFM 2022: <https://www.cambridge.org/core/product/D4983A693B836A364D19C95B4D5FFC3B/core-reader>
- NSF summary of the same study: <https://www.nsf.gov/news/scientists-experiment-paper-planes-study>
- Nihon University wind tunnel measurement: <https://www.cst.nihon-u.ac.jp/research/gakujutu/61/pdf/K3-57.pdf>
- Wikipedia, paper plane: <https://en.wikipedia.org/wiki/Paper_plane>
- Selig, full-envelope aerodynamic simulation: <https://m-selig.web.engr.illinois.edu/pubs/Selig-2010-AIAA-2010-7635-FullEnvelopeAeroSim.pdf>
- Khan, PhD thesis, McGill: <https://escholarship.mcgill.ca/downloads/dj52w7317>
- Polhamus, NASA technical note: <https://ntrs.nasa.gov/api/citations/19710012498/downloads/19710012498.pdf>
