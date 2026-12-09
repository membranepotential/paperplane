# Research: structure and mechanics of folded paper

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them. Numbers marked **own calculation** are derived here from the cited inputs.*

Back to the [docs index](../README.md).

Used by: [flight, D17](../flight/README.md#d17-structural-stiffness-in-two-steps), [folding: crease springs](../folding/README.md#crease-springs). Extends [paper](04-paper.md) and [folding: physical fold simulation](03-folding.md#physical-fold-simulation).

Terms used throughout:

- **Bending stiffness per unit width**, `D`, in N·m (N·m² per metre of width). For an isotropic sheet `D = E·t³ / (12·(1 − ν²))`. D17 uses `E·t³/12`; the factor `1 − ν²` changes it by less than 10 %.
- **Machine direction (MD)** is the direction the paper ran through the paper machine. Fibres lie mostly along it. **Cross direction (CD)** is perpendicular to it, in the sheet plane.
- **Crease stiffness** `κ`: torque per radian per metre of crease length, unit N. A crease of length `ℓ` resists with torque `κ·ℓ·(φ − φ₀)`, where `φ₀` is the **rest angle**, the angle the crease returns to when released.

## Material data for copy paper

### Bending stiffness from data sheets

Office paper data sheets report "stiffness" in mN per ISO 2493-1. This standard bends a clamped strip through a fixed angle of 15° and reports the force at a set distance, the **bending length**: 50 mm by default, 10 mm "for samples too weak" for 50 mm. Results at different bending lengths are not comparable (BSI summary of ISO 2493-1:2010). The range of the method is 20 to 10 000 mN.

| Paper | Grammage | Thickness | ISO 2493 MD | ISO 2493 CD | Source |
|---|---|---|---|---|---|
| Lomax Copy Paper 80 | 80 ± 3 g/m² | 106 ± 3 µm | 110 ± 15 mN (typical) | 55 ± 15 mN (typical) | Lomax data sheet |
| Navigator office paper (two grades) | 80 g/m² | 107 and 110 µm | ≥ 100 mN | ≥ 35 mN | Navigator data sheets via Lomax and Offix |
| Photocopy paper, three grades | 80 g/m² | 102 to 109 µm | 122.5 to 145 mN | 55 to 68 mN | Global Sources data sheet (column labels garbled, larger value taken as MD) |
| Navigator Presentation | 100 g/m² | 120 µm | ≥ 170 mN | ≥ 60 mN | Navigator data sheet |

Moisture content on these sheets is 3.5 to 5.0 %. Density follows from grammage and thickness: about 750 kg/m³ for 80 g/m² (own calculation).

**Conversion to `D`.** A clamped strip of width `b` bent at its free end at distance `l` through a small angle `α` (in radians) has, by beam theory:

```text
D = F · l² / (3 · b · α)          (α in radians)
  = 60 · F · l² / (π · α° · b)    (α° in degrees)
```

ISO 5628 holds the official formula for two-point bending; we could not read its text, so this is **own calculation** from cantilever beam theory. The test strip width `b = 38 mm` is taken from the summary of TAPPI T 556, a similar method (**unverified** for ISO 2493).

The data sheets do not state the bending length. A 50 mm length gives `D` about 9e-3 N·m for 110 mN, which needs `E` near 90 GPa, impossible for paper. A 10 mm length gives values that agree with tensile tests (below). So we assume the copy paper values are measured at 10 mm (**own inference**, consistent with the standard's rule that weak samples use 10 mm).

| Paper | `D` MD | `D` CD | Geometric mean | Apparent bending modulus `12·D/t³` MD / CD |
|---|---|---|---|---|
| Lomax 80 g/m², typical | 3.7e-4 N·m | 1.8e-4 N·m | 2.6e-4 N·m | 3.7 / 1.9 GPa |
| Navigator 100 g/m², minimum | ≥ 5.7e-4 N·m | ≥ 2.0e-4 N·m | ≥ 3.4e-4 N·m | ≥ 4.0 / 1.4 GPa |

All **own calculation**, with `l` = 10 mm, `α` = 15°, `b` = 38 mm.

Result: our current value, `E` ≈ 3 GPa and `E·t³/12` ≈ 2.5e-4 N·m, matches the geometric mean of MD and CD for 80 g/m² paper. It hides a factor of 2 between the two directions.

### Young's modulus from tensile tests

One study measured copy paper ("Just", 65 g/m², 85 µm, 765 kg/m³) at 23 °C and 50 % RH (JSEM 2009, "Orientation dependence of in-plane tensile properties of paper"):

| Direction | `E` | Poisson's ratio | Tensile strength | Strain at break |
|---|---|---|---|---|
| MD (0°) | 6.6 ± 0.5 GPa | 0.38 | 50 MPa | 1.45 % |
| 45° | 4.1 ± 0.3 GPa | 0.18 | 31 MPa | 2.5 % |
| CD (90°) | 2.6 ± 0.3 GPa | 0.13 | 23 MPa | 4.9 % |

- MD/CD ratio of `E`: 2.5 here. Paper physics sources state about 2 as typical (BioResources, Baum et al.). Data sheet bending values give 2 to 3.
- Tensile `E` (6.6 GPa MD) is higher than the apparent bending modulus from the data sheets (3.7 GPa MD). Both papers differ, so the gap is not a clean measurement. A likely reason is that measured thickness includes surface roughness, and `t³` amplifies this (**unverified**).
- An Indian standard for copier paper (IS 14490) sets minimum tensile index 40 N·m/g MD and 25 N·m/g CD, and minimum Taber stiffness 2.0 MD and 1.0 CD.

**Does the anisotropy matter for a plane?** Yes, by a factor of about 2 in sag. A cantilever's tip deflection is proportional to `1/D`. Wings bend about an axis along the plane's length, so their span-wise stiffness uses the paper direction that runs across the sheet. The keel bends about a cross axis, so its stiffness uses the direction along the sheet. Which of these is MD depends on how the sheet was cut. A4 copy paper is commonly "long grain", MD along the 297 mm side (**unverified**, from memory). Then wings use `D_CD` and the keel uses `E_MD`.

Example (own calculation): one layer sticking out 8 cm sags under its own weight by `q·L⁴/(8·D)` = 1.1 cm with `D_MD`, 1.5 cm with the mean, 2.2 cm with `D_CD` (80 g/m², `q` = 0.785 N/m per metre of width). This confirms the 1.5 cm in [paper](04-paper.md).

### Humidity

- Moisture softens paper. Tensile stiffness is more sensitive to moisture than tensile strength (Back 1985). For packaging papers, the specific modulus at 90 % RH retained roughly 40 to 85 % of its value at 50 % RH. The table is partly garbled in the text we extracted, so treat this range as **unverified**.
- A sheet test found peak tensile force falls by about 13 % from 50 % to 90 % RH (arXiv 2012.08597; this is strength, not stiffness).
- Office paper is sold at 3.5 to 5 % moisture. Normal indoor humidity changes `D` by much less than the MD/CD difference. A humidity parameter is not worth adding.

## Stacked layers

For `n` equal layers of bending stiffness `B` each (Poincloux, Chen, Audoly, Reis, PRL 2021, "What is the stiffness of a bent book?"):

```text
no friction between layers (free slip):    D_stack = n · B
no slip (glued):                           D_stack = n³ · B
real friction:                             between the two, with hysteresis
```

- With friction the stiffness is "non-additive": the stack is stiffer than the sum of its layers, and friction affects even the initial stiffness. The paper gives no simple closed formula; it treats friction as a perturbation.
- A folded edge joins two layers along one line, like the spine of a book. Tape joins them over an area. Both push a stack from `n·B` toward `n³·B`. For 8 layers the bounds differ by a factor of 64.
- **Important for the keel:** the `n` versus `n³` question only applies to bending out of the sheet plane. A keel wall bends in its own plane. Each layer then has the full depth `h` and contributes `E·s·h³/12` (with `s` the layer thickness), so loose layers add up exactly as glued ones do. The keel's stiffness does not suffer from loose layers (**own calculation**, standard beam theory).

## Creases

### Moment-angle law

A crease behaves as a torsional spring with a rest angle (Lechenault, Thiria, Adda-Bedia, PRL 2014, "Mechanical response of a creased sheet"):

```text
M = κ · W · (φ − φ₀)        M: moment, W: crease length, φ: opening angle
L* = B / κ                  length scale: crease vs. sheet stiffness
```

Measured on Mylar (PET) strips, 30 mm wide, `E` = 4 GPa, `ν` = 0.38:

| Thickness | `κ` | Rest angle `φ₀` |
|---|---|---|
| 130 µm | 0.029 ± 0.007 N | 27° |
| 350 µm | 0.27 ± 0.03 N | 43° |
| 500 µm | 0.5 ± 0.02 N | 39° |

- `L*` is "a few centimetres", and the authors fit `L* ≈ 200·h`.
- The response is linear and reversible after one loading cycle.
- Folds left to relax had rest angles of 30° to 40°, independent of thickness.

**For paper (own calculation, low confidence):** if paper follows the same scaling, `L*` ≈ 200 × 0.1 mm = 2 cm, and `κ ≈ D / L*` ≈ 2.6e-4 / 0.02 ≈ 0.013 N. No source measured a pressed crease in copy paper. Other paper values:

| Sample | `κ` | Source |
|---|---|---|
| Perforated crease (cutting plotter) in 150 g/m² drawing paper, one face reinforced | 0.047 ± 0.011 N | Kresling arm study, arXiv 2008.07421, appendix 2 |
| Soft and stiff creases of a TMP origami jumper (material not checked) | 0.019 and 0.095 (units as given in a search snippet) | arXiv 2010.13942, **unverified** |

The perforated crease is weakened by its holes, so it is not a model for a pressed crease. A range of 0.01 to 0.05 N is a reasonable start for copy paper.

### Rest angle and pressing

- Plasticity mainly changes the **rest angle**, not the stiffness (Jules, Lechenault, Adda-Bedia, PRE 2020, Mylar 500 µm). Pressing a crease harder therefore sets a smaller rest angle; the spring stays about the same.
- A minimum angle exists: however hard one presses, a fold cannot be made sharper than a certain angle within a given time (Farain, Phys. Rev. Applied 2020).
- In paperboard, a deeper crease lowers the initial folding stiffness and the residual moment (paperboard creasing literature, summaries only: Domaneschi et al. 2017; NPPRJ 2023). We found no curve of rest angle against pressing force for office paper.

### Relaxation over time

- After folding, the fold opens with a **logarithmic** law in time, both when released and when held under load. The slope does not depend on force or thickness. The "relaxation constant" is about 6 for paper and about 0.1 for Mylar (Farain 2020, abstract; the unit is not stated there). Paper creases relax far more than plastic ones.
- Under constant strain, the force in a fold relaxes with a double logarithm in time, with memory effects (Jules et al. 2020). The force needed to reopen a fold falls logarithmically in time (Thiria and Adda-Bedia, PRL 2011, abstract only).
- For the game: a flight lasts seconds, so the rest angle does not drift noticeably during a flight. The drift between folding and throwing (minutes) is a log law and is mostly done in the first seconds. A single "springback" at the end of shaping captures it.

### How a crease stiffens a beam

A crease along a strip gives it depth without adding material, like a carpenter's tape measure (Walker and Seffen, IJSS 2019, "The flexural mechanics of creased thin strips"). The second moment of area of the cross-section grows with the depth squared.

```text
One wall of depth h, thickness s, bending in its plane:      I = s · h³ / 12
V of two legs of length a, half-opening angle β from vertical,
  legs meeting at the apex:                                   I = s · a³ · cos²β / 6
Composite section (keel walls + wing roots + layers):         I = Σ (I_i + A_i · d_i²)
```

(Standard beam theory, own calculation.) Example: one wall 2 cm deep and 0.1 mm thick has `I` = 6.7e-11 m⁴. The same paper lying flat, 2 cm wide, has `I` = 1.7e-15 m⁴, which is 40 000 times less.

Limits found in the literature:

- **Flattening.** Thin creased strips flatten their cross-section under moderate bending, which lowers the stiffness. Bending that compresses the free edges ("equal sense") makes the edges buckle and the strip twist. Finally the strip forms a local fold, like a tape measure that snaps (Walker and Seffen 2019). Linear beam formulas overestimate the stiffness once this starts.
- **Curvature-induced rigidity.** A slight curvature across a sheet stiffens it along its length. An A4 sheet, 340 µm thick, clamped as a cantilever, droops strongly when flat; with a transverse curvature of 0.0035 mm⁻¹ (radius about 29 cm) at the clamp it stays almost straight (Pini et al., Sci. Rep. 2016). The effect is limited for long or heavy strips (Taffetani, Box, Neveu, Vella 2019). For a plane, this means a slightly cambered wing is much stiffer span-wise than a flat one. Beam formulas miss this; a mesh with in-plane stiffness captures it.

## Buckling and failure

Simple estimates (standard plate theory; the coefficients are from memory, **unverified**):

```text
Cantilever strip, width b, length L, axial load at the tip:   P_cr = π² · D · b / (4 · L²)
Plate with one free edge (outstand), width b, thickness s,
  compressed along the free edge, long plate:                  σ_cr ≈ 0.43 · π² · E / (12·(1 − ν²)) · (s / b)²
```

Example (own calculation): a single keel wall, 0.1 mm thick and 2 cm deep, with `E` = 3 GPa, buckles locally at `σ_cr` ≈ 29 kPa, a strain of 1e-5. A paper wall with a free edge in compression therefore wrinkles almost at once. Its depth carries load well only where the free edge is in tension, or where the edge is braced by more layers, a fold-over lip or tape. This may be one reason record designs lock or tape the keel (**hypothesis**, not found in a source).

For the load limit of D17 step 1, the relevant failure modes are: wing sag beyond the set angle (already in D17), local buckling of a compressed free edge (estimate above), and flattening of a V or creased section (Walker and Seffen). Paper also yields: tensile strain at break is 1.5 % MD and 5 % CD (JSEM 2009), far beyond the buckling strains, so buckling comes first.

## Simulation methods for step 2

### Bar-and-hinge stiffness from material data

Filipov, Tachi, Paulino (6OSME 2016) and the multi-layer origami paper (arXiv 2507.00341, citing Filipov et al. IJSS 2017):

```text
Bar (stretching):          K_S = E · A / L_S,   A = 0.36 · S · t / (C · (1 − ν)) · (h / L_S)^(1/3)   [2507.00341]
Panel bending hinge:       K_B = C_B · E·t³/(12·(1 − ν²)) · (L_B / t)^(1/3)      C_B = 0.794 [6OSME 2016]; C_B = 1 [2507.00341]
Fold hinge:                K_F = L_F / L* · E·t³/(12·(1 − ν²))                   L* chosen per material, e.g. 600·t [2507.00341]
```

`S`, `C`: area and perimeter of the triangle, `h`: its height, `L_B`: length of the panel diagonal, `L_F`: fold length. The `(L/t)^(1/3)` factor models a coarse panel (one diagonal) that bends with localised curvature near the diagonal, because its edges are held. The authors say this "has not been validated" (6OSME 2016). We did not read the final IJSS 2017 formulas; the PDF link was dead.

Origami Simulator (Ghassaei, Demaine, Gershenfeld 2018) uses the same elements but does not aim at physical values: every node has mass 1, `EA` = 20, `k_fold` = `k_facet` = 0.7, `k_face` = 0.2 in its examples. It integrates explicitly (forward Euler) with `Δt < 1 / (2π·ω_max)`, `ω_max = √(k_axial / m_min)`, and adds damping with ratio 0.01 to 0.5. Its values cannot be reused for a physical paper plane.

**Interior hinge stiffness for a fine mesh.** With a fine mesh, the bars hold the panel's in-plane shape, so the Filipov `(L/t)^(1/3)` correction is not needed. Use the discrete-shell form instead. Grinspun et al. ("Discrete Shells", SCA 2003, course notes 2008) write the bending energy per edge as:

```text
W = K_θ · (θ − θ̄)² · |ē| / h̄        h̄ = one third of the mean height of the two triangles
```

Matching it to a strip bent across the hinge gives (own calculation):

```text
k_hinge = 3 · D · |e|² / (2 · A)      A: summed area of the two triangles at edge e
torque  = k_hinge · (θ − θ̄)
```

The constant depends on the mesh, so fix it with the cantilever check that D17 already plans.

### Time step: why explicit springs fail

Own calculation for 80 g/m² paper, `E` ≈ 3 GPa, `ρ` ≈ 750 kg/m³, `D` ≈ 2.6e-4 N·m, mass per area 0.08 kg/m², mesh edge `h`:

| Mode | Formula | `h` = 1 cm | `h` = 2 cm |
|---|---|---|---|
| Bars (stretching), in-plane wave speed `c = √(E/ρ)` ≈ 2000 m/s | explicit step `< h / c` | 5 µs | 10 µs |
| Bending, highest mesh mode `ω ≈ (π/h)² · √(D / ρ_A)` | explicit step `< 2 / ω` | 0.36 ms | 1.4 ms |
| Lowest wing mode, 8 cm single-layer cantilever, `f = 1.875² / (2π·L²) · √(D/ρ_A)` | | 5 Hz | 5 Hz |

- Loose stacks scale `D` and mass per area by the same `n`, so these numbers hold for any number of loose layers.
- The bars are the problem. They are 100 times too stiff for an explicit step of 0.5 ms. Bending alone would almost fit at 0.5 ms with a 1 to 2 cm mesh.
- The lowest structural mode (5 Hz) is close to the flight dynamics. The shape cannot be treated as a fast, separate equilibrium for floppy parts; dynamics matter.

### Candidate methods

| Method | How it handles stiffness | Fit for us |
|---|---|---|
| Explicit springs (Origami Simulator) | Step limited by stiffest bar | Needs µs steps with real paper. Reject. |
| Implicit Newton, static (MERLIN, Liu and Paulino 2017) | Full tangent stiffness, arc-length solver (MGDCM), follows snap-through | Accurate for statics, includes a nonlinear fold law that stiffens near 0° and 360°. Needs a sparse solver per step; quasi-static only, no flutter. Good as an offline reference. |
| Implicit Euler (Baraff–Witkin style) | Unconditionally stable | Strong numerical damping at large steps; needs a sparse solve per step (Small Steps paper, introduction). |
| Projective dynamics (Bouaziz et al. 2014) | Local projections plus one global solve with a constant, prefactored matrix | Fast, stable. Constant matrix means fixed stiffness weights; bending with rest angles is possible but less direct. Needs a sparse Cholesky in Rust. |
| XPBD (Macklin, Müller, Chentanez 2016) | Each constraint has a compliance `α = 1/k`; the solver uses `α̃ = α / Δt²` | Stiffness independent of step and iteration count; zero compliance gives inextensible bars. Close to implicit Euler. No matrix. |
| XPBD with substeps (Macklin et al., "Small Steps in Physics Simulation", SCA 2019) | Split each step into `n` substeps with one iteration each | Less constraint error and less damping than one large implicit step; "not sensitive to matrix conditioning" or overconstrained problems. Their 150k-particle cloth runs at 13.5 ms per frame. |
| Discrete shells (Grinspun et al. 2003) | An energy, not a solver | Gives the bending energy per hinge; usable inside XPBD, implicit Euler or projective dynamics. |
| Rigid body plus a few elastic modes ("mean axes", floating frame) | Linear modes from the stiffness matrix | Standard in flexible aircraft simulation (Keyes, Seiler, Schmidt 2018; Reschke dissertation). Cheap. Linear only: cannot fold up or snap, and the modes must be recomputed when the shape changes. |

### Recommendation for step 2

Use **XPBD with substeps** on the bar-and-hinge mesh:

- Bars: distance constraints with compliance 0 (paper does not stretch at these loads).
- Hinges inside panels: dihedral-angle constraints with compliance `1 / k_hinge`, rest angle flat.
- Crease hinges: compliance `1 / (κ·ℓ)`, rest angle from shaping.
- Air forces of the strips: external forces on the nodes in the prediction step.
- Step: keep the 0.5 ms of D12 and start with 2 to 4 substeps of one iteration each. Raise substeps only if the cantilever check fails.
- Mesh: 1 to 2 cm edges, a few hundred triangles per layer.

Reasons: it stays stable with zero-compliance bars and real paper bending stiffness at any step, needs no linear solver, and is deterministic if the constraint order is fixed. Its stiffness follows from physical compliance, so the D17 checks (cantilever sag, stiff plane equals rigid body) apply directly. It also keeps the dynamics that a per-step equilibrium solve would lose, which matters because the lowest wing mode is near 5 Hz.

Risks: XPBD drops the geometric stiffness term (`K ≈ M`), which makes a stiff system converge slowly per iteration; substeps counter this. Energy loss in XPBD is numerical, so set any physical damping after measuring the numerical damping.

## Coupling a flexible sheet to quasi-steady air forces

- **Added mass.** When a light structure moves through a fluid, it must also accelerate the fluid around it. In partitioned fluid–structure schemes, an explicit treatment of this "added mass" is unstable once the added mass is large compared with the structure's mass (Banks, Henshaw, Schwendeman, Serino; arXiv 1308.5913, 1507.06041).
- Size for paper (own calculation, from the classical thin-airfoil added mass `ρ·π·c²/4` per span, **unverified** from memory): about `ρ·π·c/4` per area. For a 10 cm chord this is 0.094 kg/m², more than one layer of 80 g/m² paper (0.08 kg/m²). So added mass is not small for single-layer panels.
- **Simple stable scheme.** The quasi-steady model of D10 has no added-mass term, so it cannot cause this instability. If we add added mass later, add it to the node masses (in the direction normal to the panel), not as a force from the last step's acceleration.
- **Air damping.** The quasi-steady normal force depends on the normal velocity of each strip, so it damps bending. Treated explicitly, it needs `Δt < 2·m / c` per node: with `c = ½·ρ·V·C_Nα` per area and `C_Nα` ≈ 5.7, this gives about 2.3 ms at 10 m/s and 1.2 ms at 20 m/s (own calculation). The 0.5 ms step is inside this.
- **Flutter.** A flexible plate in axial flow flutters above a critical reduced velocity (Eloy, Lagrange, Souilliez, Schouveiler, JFM 2008):

  ```text
  U* = L · U · √(m / D)      M* = ρ · L / m      (L: length in flow direction, m: mass per area)
  measured, aspect ratio 1:  U*_c = 8.1 at M* = 0.74;  U*_c = 10.9 at M* = 1.94
  ```

  Applied to a free single-layer flap of paper 5 cm long in the flow direction (`M*` ≈ 0.75): `U_c` ≈ 9 m/s (own calculation). A 3 cm flap: about 15 m/s. Their plate was clamped at its leading edge, which is not the same as a wing panel, so this is an order of magnitude only (**low confidence**). It suggests that loose single-layer edges flutter at hard throw speeds, and step 2 should reproduce this.
- **Modal reduction.** A few bending modes on the rigid body (mean axes) is the standard flight-simulation approach for flexible aircraft. For us it would be cheap and stable, but it is linear: it cannot show a plane folding up, and the modes must be recomputed after each shaping. It is a good fit for an intermediate step between step 1 and step 2, not a replacement for step 2.

## Paper airplanes specifically

- Guinness distance rules allow one A4 sheet of at most 100 g/m², no glue, cuts or tears, and one piece of clear tape 25 mm × 30 mm (fold'n fly, seen only in a search summary, **unverified**; Guinness 2026 article confirms the A4 and 100 g/m² limits).
- Collins's Suzanne uses tape across the nose, on the underside, and across the top joining the wings (Make build guide, seen only in a search summary, **unverified**). One video summary says the tape covers seams, reinforces the structure and holds layers together. We found no source that explains its structural role in detail.
- We found no published study of paper-plane structure: keel stiffness, layered leading edges or wing flutter. The reasoning in this note (keel depth, `n` versus `n³` layers, edge buckling, flutter estimate) is our own and should be tested.

## Proposed changes

| # | Change | Step | Evidence | Confidence |
|---|---|---|---|---|
| 1 | Make `D` per layer the input instead of `E` and `t`. Defaults for 80 g/m²: `D_MD` = 3.7e-4 N·m, `D_CD` = 1.8e-4 N·m. For 100 g/m²: 5.7e-4 and 2.0e-4 N·m. | 1 and 2 | Data sheets converted with beam theory; geometric mean matches our old 2.5e-4 | Medium (bending length of data sheets inferred) |
| 2 | Add a grain direction to the sheet (default MD along the long side). Wing span-wise bending uses the stiffness across the sheet, the keel the stiffness along it. | 1 | Factor 2 to 2.5 between MD and CD in all sources | Medium for the factor, low for the default direction |
| 3 | For in-plane bending of keel walls use the tensile modulus, `E_MD` ≈ 6 GPa, `I = s·h³/12` per layer; loose layers add linearly with no loss. | 1 | JSEM 2009 tensile data; beam theory | Medium |
| 4 | Keep `n·D` for out-of-plane bending of stacks as a lower bound. Optionally raise it for taped or locked stacks, up to `n³·D`. | 1 and 2 | Poincloux et al. 2021 | High for the bounds, low for any value between |
| 5 | Add local buckling of compressed free edges and flattening of creased sections to the load limit. | 1 | Plate buckling formula (**unverified** coefficient); Walker and Seffen 2019 | Low |
| 6 | Crease stiffness default `κ` = 0.013 N, range 0.01 to 0.05 N. | 2 | Scaling `L* ≈ 200·t` from Mylar; perforated-crease value 0.047 N | Low |
| 7 | Rest angle = shaped angle, plus one springback when shaping ends; no drift during flight. | 2 | Jules et al. 2020; Farain 2020 (log relaxation) | Medium |
| 8 | Step 2 method: XPBD with 2 to 4 substeps per 0.5 ms step, inextensible bars, compliant hinges. | 2 | Macklin et al. 2016, 2019; time-step estimate above | Medium-high |
| 9 | Interior hinge stiffness `k = 3·D·|e|²/(2·A)`, calibrated by the cantilever check; not the Filipov `(L/t)^(1/3)` panel formula. | 2 | Grinspun et al. discrete shells; Filipov et al. 2016 | Medium |
| 10 | Mesh edge 1 to 2 cm. | 2 | Time-step and mode estimate above | Medium |
| 11 | Air forces as node forces, no explicit added-mass force. If added mass is wanted, add it to node masses. | 2 | FSI added-mass literature | Medium |
| 12 | Add a flutter check to the step 2 tests: a single-layer 5 cm flap should flutter near 10 m/s. | 2 | Eloy et al. 2008, scaled | Low |
| 13 | Consider rigid body plus a few linear modes as an optional step between 1 and 2. | 1.5 | Mean-axes literature | Low (not needed if step 2 works) |
| 14 | Ignore humidity. | 1 and 2 | Back 1985; normal indoor range | Medium |

## Open questions

- At what bending length do copy paper data sheets measure ISO 2493 stiffness? One measurement or the ISO 5628 text would settle the conversion.
- Is A4 copy paper long grain in general? This decides which direction the wings use.
- Crease stiffness and rest angle of pressed creases in 80 g/m² copy paper: no measurement found. A simple test (fold, hang a weight at a known distance, photograph the angle) would replace the Mylar extrapolation.
- How much do friction, folded edges and the tape strip stiffen a real stack between `n` and `n³`?
- Does the local edge buckling estimate match a real keel? A test with a weight at the nose of a folded keel would show it.
- Does XPBD with one iteration per substep reach the right sag for our stiffness-to-mass ratio, or does it need more iterations? The cantilever check answers this.

## Failed downloads

Pages and PDFs that did not load (404, 403, bot wall, timeout, or an HTML page instead of the PDF). A retry with a real browser should get them.

| URL | What we wanted |
|---|---|
| <https://paulino.princeton.edu/journal_papers/2017/IJSS_17_BarAndHingeModelsForScalable.pdf> (404) | Final bar-and-hinge stiffness formulas of Filipov et al. 2017: `K_B` constant, `K_F` and recommended `L*` range |
| <https://public.websites.umich.edu/~filipov/journal_papers/2017/IJSS_17_BarAndHingeModelsForScalable.pdf> (HTML, guessed URL) | Same as above |
| <https://paulino.princeton.edu/journal_papers/2015/PNAS_15_OrigamiTubesAssebmledInto_support.pdf> (HTML) | Panel bending stiffness `C_B` and `(L²/t)^(1/3)` scaling in the PNAS 2015 supplement |
| <https://hal.archives-ouvertes.fr/hal-01276578> (bot wall) | "An experimental study and model determination of the mechanical stiffness of paper folds": measured crease stiffness and rest angle of real paper |
| <https://www.iso.org/standard/51696.html> (403) | ISO 2493-1 scope: test strip width, bending length for thin papers |
| <https://standards.iteh.ai/catalog/standards/iso/630666ce-52b5-41c9-95b0-03fcb10dc915/iso-2493-1-2010> (empty) | ISO 2493-1 sample pages: strip width, link to ISO 5628 |
| <https://webstore.ansi.org/preview-pages/ISO/preview_ISO+5628-2019.pdf> (HTML) | ISO 5628 clause 6.3: official formula for bending stiffness from two-point bending |
| <https://webstore.ansi.org/preview-pages/ISO/preview_ISO+2493-1-2010.pdf> (not tried after the ISO 5628 preview failed) | ISO 2493-1 preview |
| <https://mm.group/news/board-paper/pruefverfahren/bending-stiffness-lw-5/> (404, redirect of mm-boardpaper.com) | L&W 5° method and conversion between bending readings |
| <https://new.abb.com/pulp-paper/abb-in-pulp-and-paper/products/lorentzen-wettre-products/laboratory-paper-testing/paper-strength-testing/l-w-bending-tester> (timeout) | L&W bending tester angles, lengths, strip width and conversion formula |
| <https://igepa.be/media/af/c3/6f/1643419285/H-7548-1_TechnischeFicheRicohProOfficeLight.pdf> (HTML) | Further copy paper data sheet (stiffness MD/CD) |
| <https://www.europapier.at/AT%20Produktdatenbl%C3%A4tter/Office/Target%20Executive_TDS_08_2024.pdf> (no text extracted) | Further copy paper data sheet |
| <https://igepa.be/media/c8/b9/3a/1740097981/02-0002-0058_TF_Global_copy.pdf> (no text extracted) | Further copy paper data sheet |
| <https://core.ac.uk/download/200998413.pdf> (HTML) | Creased strip mechanics (second source next to Walker and Seffen) |
| <https://multires.caltech.edu/pubs/DS-CDROM.pdf> (HTML) | Original Discrete Shells paper; we used the 2008 course notes instead |
| <https://diglib.eg.org/bitstreams/5ccd0aa4-edd9-48a1-8ed5-1c50d227a37a/download> (HTML) | Small Steps paper; we used the author's copy instead |
| <https://link.aps.org/doi/10.1103/PhysRevLett.107.025506> (redirect not followed) | Thiria and Adda-Bedia 2011 abstract: material and log relaxation of fold opening force |
| <https://www.dare.uva.nl/id/1f16a015-2a4d-4662-9f2a-a5a2d06fe8b6> (abstract only) | Full text of Farain 2020: unit of the relaxation constant, paper type |
| <https://link.springer.com/article/10.1007/s10086-014-1398-y> (not fetched) | Ricoh Type 6200 copy paper: MD and CD Young's modulus, grammage |
| <https://makezine.com/projects/worlds-best-paper-airplane/> (not fetched; search summary used) | Collins's tape placement and reason for it |
| <https://foldnfly.com/lounge/world-record-paper-airplanes.php> (not fetched; search summary used) | Guinness rules text: tape size |
| <https://arxiv.org/pdf/2010.13942> (not fetched; search snippet used) | Crease stiffness values, material and units of the TMP origami jumper |

## Sources

- ISO 2493-1 scope (15°, 50 mm or 10 mm, 20 to 10 000 mN): <https://knowledge.bsigroup.com/products/paper-and-board-determination-of-bending-resistance-constant-rate-of-deflection>
- Lomax Copy Paper 80 data sheet: <https://cdn.lomax.dk/image/upload/dokumenter/1515200_4.pdf>
- Navigator 80 g/m² data sheets: <https://cdn.lomax.dk/image/upload/dokumenter/70232760_1.pdf>, <https://cdn.lomax.dk/image/upload/dokumenter/70232740_1.pdf>, <https://media.offix.ch/datasheets/5609927079714_01_owiba_en.pdf>
- Photocopy paper 80 g/m² data sheet: <https://p.globalsources.com/IMAGES/PDT/SPEC/883/K1195740883.pdf>
- Navigator Presentation 100 g/m² data sheet: <https://pim.igepa.nl/Office/Kopieerpapier/Multifunctioneel/Navigator/Navigator%20Presentation%20Brand%20Datasheet.pdf>
- Copy paper tensile moduli MD/CD (JSEM 2009): <https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf>
- Orthotropic constants of paper, MD about twice CD (Baum et al.): <https://bioresources.cnr.ncsu.edu/wp-content/uploads/2022/01/1981.1.453.pdf>
- Indian standard IS 14490, plain copier paper: <https://law.resource.org/pub/in/bis/S02/is.14490.1997.pdf>
- Humidity and paper stiffness (Back 1985): <https://bioresources.cnr.ncsu.edu/wp-content/uploads/2022/04/1985.2.497.pdf>
- Humidity and sheet tensile force: <https://arxiv.org/pdf/2012.08597>
- Stack of sheets, "What is the stiffness of a bent book?": <https://arxiv.org/abs/2012.01335>
- Lechenault, Thiria, Adda-Bedia, mechanical response of a creased sheet: <https://arxiv.org/pdf/1404.1243>
- Jules, Lechenault, Adda-Bedia, plasticity and aging of folded sheets: <https://arxiv.org/pdf/2004.11825>
- Farain, relaxation constant in folding (abstract): <https://www.dare.uva.nl/id/1f16a015-2a4d-4662-9f2a-a5a2d06fe8b6>
- Thiria and Adda-Bedia 2011, unfolding relaxation (abstract via search): <https://dx.doi.org/10.1103/physrevlett.107.025506>
- Kresling arm, crease stiffness of perforated paper crease: <https://arxiv.org/pdf/2008.07421>
- TMP origami jumper crease values (search snippet only, **unverified**): <https://arxiv.org/pdf/2010.13942>
- Paperboard creasing, FE study: <https://re.public.polimi.it/retrieve/e0c31c0c-0e6a-4599-e053-1705fe0aef77/2017_Domaneschi_Perego_Pack.Techn.Science_OA.pdf>
- Walker and Seffen, flexural mechanics of creased strips: <https://ora.ox.ac.uk/objects/uuid:2fee4ddf-f9fb-41e7-9d60-1de3593e5f98/files/m1324a663e7a0446c25a6b02cdeff58ff>
- Pini et al., two-dimensional bending stiffens thin sheets: <https://arxiv.org/pdf/1606.02709>
- Taffetani et al., limits of curvature-induced rigidity: <https://arxiv.org/pdf/1907.09414>
- Filipov, Tachi, Paulino, 6OSME 2016 (panel and fold stiffness): <https://public.websites.umich.edu/~filipov/journal_papers/2016/6OSME.pdf>
- Multi-layer origami, bar-and-hinge parameters citing Filipov 2017: <https://arxiv.org/pdf/2507.00341>
- Filipov et al. 2017, bar and hinge models (record page): <https://collaborate.princeton.edu/en/publications/bar-and-hinge-models-for-scalable-analysis-of-origami/>
- Liu and Paulino, MERLIN (full text): <https://pmc.ncbi.nlm.nih.gov/articles/PMC5666233>
- Ghassaei, Demaine, Gershenfeld, Origami Simulator: <https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf>
- Grinspun et al., discrete shells (SIGGRAPH Asia 2008 course notes): <https://www.cs.princeton.edu/courses/archive/fall10/cos526/papers/grinspun08.pdf>
- XPBD: <https://matthias-research.github.io/pages/publications/XPBD.pdf>
- Small Steps in Physics Simulation: <https://mmacklin.com/smallsteps.pdf>
- Projective dynamics: <https://users.cs.utah.edu/~ladislav/bouaziz14projective/bouaziz14projective.pdf>
- Added-mass partitioned FSI: <https://arxiv.org/pdf/1308.5913>, <https://arxiv.org/pdf/1507.06041>
- Eloy et al., flutter of cantilevered plates: <https://ar5iv.arxiv.org/html/0804.0774>
- Mean axes for flexible aircraft: <https://dept.aem.umn.edu/~SeilerControl/Papers/2018/KeyesEtAl_18JA_NewtonianDevelopmentOfTheMeanAxisReferenceFrame.pdf>
- Guinness rules summary (tape size; search summary only, **unverified**): <https://foldnfly.com/lounge/world-record-paper-airplanes.php>
- Guinness 2026 article on paper plane records: <https://www.guinnessworldrecords.com/news/2026/5/evolution-of-the-paper-plane-flight-and-how-far-its-actually-possible-to-throw-one>
- Collins Suzanne build guide (search summary only, **unverified**): <https://makezine.com/projects/worlds-best-paper-airplane/>
