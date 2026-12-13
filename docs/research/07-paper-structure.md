# Research: structure and mechanics of folded paper

*Researched on 2026-12-09, checked against primary sources on the same day (second pass). Facts marked **unverified** come from one source only or from memory. Numbers marked **own calculation** are derived here from the cited inputs. Corrections made in the second pass are listed in [Corrections after the second pass](#corrections-after-the-second-pass).*

Back to the [docs index](../README.md).

Used by: [flight, D17](../flight/README.md#d17-structural-stiffness-in-two-steps), [folding: crease springs](../folding/README.md#crease-springs). Extends [paper](04-paper.md) and [folding: physical fold simulation](03-folding.md#physical-fold-simulation).

Terms used throughout:

- **Bending stiffness per unit width**, `D`, in N·m (N·m² per metre of width). For an isotropic sheet `D = E·t³ / (12·(1 − ν²))`. [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) uses `E·t³/12`; the factor `1 − ν²` changes it by less than 10 %.
- **Machine direction (MD)** is the direction the paper ran through the paper machine. Fibres lie mostly along it. **Cross direction (CD)** is perpendicular to it, in the sheet plane.
- **Crease stiffness** `κ`: torque per radian per metre of crease length, unit N. A crease of length `ℓ` resists with torque `κ·ℓ·(φ − φ₀)`, where `φ₀` is the **rest angle**, the angle the crease returns to when released.

## Material data for copy paper

### Bending stiffness from data sheets

Office paper data sheets report "stiffness" in mN with the code ISO 2493 or ISO 2493-1. ISO 2493-1:2010 is a bending **resistance** test, a force, not a stiffness. Text of the standard (sample pages, iteh.ai):

- Two-point loading: a strip is clamped at one end and the clamp turns at 5 °/s through a bending angle of 15° (7.5° allowed for boards that deform permanently). A knife with a 16 mm edge presses on the strip at the **bending length** `l` from the clamp axis.
- Bending length: 50 mm by default; 10 mm "for samples having a bending resistance that is too low to measure with a bending length of 50 mm". "The results obtained when using different bending lengths will not be comparable."
- Range: 20 to 10 000 mN. Force accuracy ±5 % for readings up to 100 mN, ±2 % above.
- Clamp at least 38 mm wide. The test piece width is in clause 9, which the sample pages do not show. The 1992 edition of ISO 2493 (the combined predecessor) says: test pieces 38 mm ± 0.2 mm wide, at least 70 mm long, at least 10 pieces per direction; the clamp must accept 38 mm. The L&W Bending Tester data sheet (ABB) also gives "test piece width 38 mm, max thickness 3 mm". So `b` = 38 mm is confirmed for the 1992 edition and the L&W instrument; for the 2010 edition it is **likely** but not read.
- The reading is a mean force. The standard itself does not convert it to a stiffness.

Data sheets for 80 g/m² office paper (all quote ISO 2493 or ISO 2493-1 in mN, both directions; none states the bending length or angle):

| Paper | Grammage | Thickness | Bending resistance MD | CD | Standard named | Source |
|---|---|---|---|---|---|---|
| Lomax Copy Paper 80 | 80 ± 3 g/m² | 106 ± 3 µm | 110 ± 15 mN (typical) | 55 ± 15 mN | ISO 2493 | Lomax data sheet |
| International Paper "IP Basic" (extract 2017) | 80 ± 3 g/m² | 104 ± 3 µm | 106 ± 15 mN | 50 ± 15 mN | ISO 2493 (unit misprinted "m/N") | International Paper data sheet via Conrad |
| MM "MMBLOOM Excellent" (extract 2024) | 80 g/m² | 112 ± 3 µm | 140 mN, tolerance −15 % | 65 mN, −15 % | ISO 2493-1 | MM data sheet |
| Navigator Universal (Feb 2015) | 80 g/m² | 110 µm | ≥ 100 mN | ≥ 35 mN | ISO 2493 | Navigator data sheet via Igepa |
| Navigator office paper (two other grades) | 80 g/m² | 107 and 110 µm | ≥ 100 mN | ≥ 35 mN | not re-read | Navigator data sheets via Lomax and Offix (first pass) |
| Photocopy paper, three grades | 80 g/m² | 102 to 109 µm | 122.5 to 145 mN | 55 to 68 mN | not re-read | Global Sources data sheet (first pass; column labels garbled, larger value taken as MD) |
| Navigator Presentation | 100 g/m² | 120 µm | ≥ 170 mN | ≥ 60 mN | not re-read | Navigator data sheet (first pass) |

Mondi IQ data sheets (IQ Economy+, 103 µm; IQ Smooth, 98 µm) list caliper but no stiffness. Moisture content on the sheets is 3.5 to 5.0 %. Density follows from grammage and thickness: about 750 kg/m³ for 80 g/m² (own calculation).

**Conversion to `D`.** The formula comes from the L&W data sheet (ABB, "Bending stiffness (DIN)", the method of DIN 53121 and ISO 5628 at 5°):

```text
S_b = 60 · F · l² / (π · φ · b)      S_b in mN·m, F in N, l and b in mm, φ in degrees
```

Beam theory for a clamped strip, bent at distance `l` through a small angle `α` (radians), gives the same expression, so `D = S_b` in N·m per metre of width:

```text
D = F · l² / (3 · b · α)          (α in radians)
  = 60 · F · l² / (π · α° · b)    (α° in degrees)
```

Limits: L&W defines `S_b` for 5°. We apply it at 15°, where the strip rotates further and the small-angle formula is less exact; we did not quantify the error (**unverified**). Iggesund states that a conversion between bending stiffness and bending resistance "with any degree of accuracy" is not possible (search summary only).

The data sheets do not state the bending length. Two checks point to 10 mm (**own inference**, consistent with the standard's rule for weak samples):

- With `D` ≈ 3.7e-4 N·m, a 50 mm length would give `F` = 3·b·α·D/l² ≈ 4.4 mN, below the standard's 20 mN range. A 10 mm length gives 110 mN.
- Reading 110 mN as 50 mm gives `D` ≈ 9e-3 N·m, which needs `E` near 90 GPa, impossible for paper. At 10 mm the apparent bending modulus is 3.7 GPa, close to tensile moduli.

Recomputed with `l` = 10 mm, `α` = 15°, `b` = 38 mm (own calculation, recomputed in the second pass; the first-pass values did not change):

| Paper | `D` MD | `D` CD | Geometric mean | MD/CD | Apparent bending modulus `12·D/t³` MD / CD |
|---|---|---|---|---|---|
| Lomax 80 g/m², typical | 3.7e-4 N·m | 1.8e-4 N·m | 2.6e-4 N·m | 2.0 | 3.7 / 1.9 GPa |
| IP Basic 80 g/m² | 3.6e-4 N·m | 1.7e-4 N·m | 2.4e-4 N·m | 2.1 | 3.8 / 1.8 GPa |
| MMBLOOM Excellent 80 g/m² (stiff, 112 µm) | 4.7e-4 N·m | 2.2e-4 N·m | 3.2e-4 N·m | 2.2 | 4.0 / 1.9 GPa |
| Navigator Universal 80 g/m², minimum | ≥ 3.4e-4 N·m | ≥ 1.2e-4 N·m | ≥ 2.0e-4 N·m | 2.9 | ≥ 3.0 / 1.1 GPa |
| Navigator Presentation 100 g/m², minimum | ≥ 5.7e-4 N·m | ≥ 2.0e-4 N·m | ≥ 3.4e-4 N·m | 2.8 | ≥ 4.0 / 1.4 GPa |

Result: our current value, `E` ≈ 3 GPa and `E·t³/12` ≈ 2.5e-4 N·m, matches the geometric mean of MD and CD for 80 g/m² paper (2.0e-4 to 3.2e-4 over four sheets). It hides a factor of about 2 between the two directions. The spread between sheets (MD 3.4e-4 to 4.7e-4) is small against the MD/CD factor.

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

**Does the anisotropy matter for a plane?** Yes, by a factor of about 2 in sag. A cantilever's tip deflection is proportional to `1/D`. Wings bend about an axis along the plane's length, so their span-wise stiffness uses the paper direction that runs across the sheet. The keel bends about a cross axis, so its stiffness uses the direction along the sheet. Which of these is MD depends on how the sheet was cut. A4 copy paper is commonly "long grain", MD along the 297 mm side. Sources: a book-arts worksheet (University of Brighton) says "Most A4 paper is long grain", with the grain direction parallel to the long edge; a printer manual (Brother) says "most plain paper for copying is long grain, some is short grain" and that short grain is too weak for the paper transport. Xerox support says an 8.5 × 11 label means grain along the 11 inch side. These are general statements, not measurements of reams; some reams are short grain, and a ream label ("grain long") or a fold test settles a given sheet. For US Letter we found only the labelling convention, no statement that Letter copy paper is long grain in general. Then wings use `D_CD` and the keel uses `E_MD`.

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

Values `κ` and `L*` for Mylar confirmed from the paper (second pass). Filipov et al. 2017 (Appendix B, Table 1) collect `K_ℓ/L_F` (our `κ`) from nine experiments and compute `L* = L_F·k/K_ℓ` with `k = E·t³/(12·(1 − ν²))`, `ν` = 1/3. Rows for paper, read from the table image:

| Experiment | Material | `t` | `E` (assumed or given) | `κ` (initial) | `L*` | Crease and test |
|---|---|---|---|---|---|---|
| Pradier et al. 2016 | ECF woodfree uncoated paper | 0.129 mm | 4 GPa | 0.042 N | 19 mm (`L*/t` ≈ 150) | folded by hand, loaded with a weight, cycled; linear, "stiffening when fold opens" |
| Yasuda et al. 2013 | paper | 0.27 mm | 2.9 GPa (assumed) | 0.106 N | 50 mm (`L*/t` ≈ 185) | cycled |
| Nagasawa et al. 2001, 2003, 2008 | paperboard | 0.37 to 0.46 mm | 1.0 to 3.5 GPa | 0.3 to 5.4 N | 1.6 to 64 mm | die crease, first loading, elasto-plastic |
| Mentrasti et al. 2013 | paperboard | 0.4 mm | 3.5 GPa | 0.04 to 0.69 N | 30 to 667 mm | cut, dash cut, die crease |

Filipov et al. find no strong correlation of `L*` with thickness. They choose `L*` = 25 mm for stiff folds (first loading, little creasing) and 80 mm for soft cycled folds at `t` = 0.36 mm. I could not open Pradier et al. itself (HAL bot wall) on 2026-12-09, so the Pradier row is second-hand; the abstract confirms the model: a local hinge with a non-linear torsional spring. *As of 2026-12-11:* Pradier et al. is read first-hand ([page 13](13-paper-stiffness.md#pradier-et-al-2016-first-hand)); it measures 0.026 N per radian between 90° and 113° and 0.039 to 0.046 N between 113° and 160° in 120 g/m² paper, which the row's 0.042 N sits inside.

**For 80 g/m² paper (own calculation):** `L*` = 19 mm (Pradier) gives `κ = D / L*` ≈ 2.6e-4 / 0.019 ≈ 0.014 N. `L*/t` between 150 (Pradier) and 200 (Mylar) gives 0.013 to 0.018 N. These agree with the earlier scaling guess (0.013 N), now backed by one paper measurement (`L*/t` from two paper experiments: 150 and 185). Paperboard first loadings are far stiffer (0.3 to 5 N, `t` ≈ 0.4 mm) but are not reversible. Other paper values:

| Sample | `κ` | Source |
|---|---|---|
| Perforated crease (cutting plotter) in 150 g/m² drawing paper, one face reinforced | 0.047 ± 0.011 N | Kresling arm study, arXiv 2008.07421, appendix 2 |
| Soft and stiff creases of a TMP origami jumper, creased PET (polyethylene terephthalate) sheet, not paper | 0.0186 and 0.0946 N/rad per unit length (also given as 0.0011 and 0.0057 N·m/rad for the tested sample) | arXiv 2010.13942, appendix table |

The perforated crease is weakened by its holes, so it is not a model for a pressed crease. A default of 0.015 N, with a range of 0.01 to 0.05 N, is a reasonable start for copy paper.

### Rest angle and pressing

- Plasticity mainly changes the **rest angle**, not the stiffness (Jules, Lechenault, Adda-Bedia, PRE 2020, Mylar 500 µm). Pressing a crease harder therefore sets a smaller rest angle; the spring stays about the same.
- A minimum angle exists: however hard one presses, a fold cannot be made sharper than a certain angle within a given time (Farain, Phys. Rev. Applied 2020).
- In paperboard, a deeper crease lowers the initial folding stiffness and the residual moment (paperboard creasing literature, summaries only: Domaneschi et al. 2017; NPPRJ 2023). We found no curve of rest angle against pressing force for office paper.

### Relaxation over time

- After folding, the fold opens with a **logarithmic** law in time, both when released and when held under load. The slope does not depend on force or thickness. The "relaxation constant" `a = (θ_f − θ_i)/ln(t_f/t_i)` is 5.7 ± 1.5 for printing paper and 0.01 for Mylar in the arXiv preprint (1905.09220); the published abstract (Phys. Rev. Applied 13, 014031) gives about 6 and 0.1. The two versions disagree on the Mylar value by a factor 10. The angle is apparently in degrees; I did not find the unit stated. Paper creases relax far more than plastic ones. The preprint also gives a minimum fold angle of about 36° for printing paper (118° for polyethylene, 0° for aluminium foil), after pressing between plates for 3 s.
- Under constant strain, the force in a fold relaxes with a double logarithm in time, with memory effects (Jules et al. 2020). The force needed to reopen a fold at a given displacement falls logarithmically in time, an Arrhenius process, on both Mylar and paper (Thiria and Adda-Bedia, PRL 2011, abstract read; full text paywalled).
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

Simple estimates (standard plate theory; the coefficient 0.425 is confirmed by steel-structure texts, for example the NPTEL course on local buckling and Steel Australia's bk150, as seen in search summaries; the Euler cantilever factor is textbook):

```text
Cantilever strip, width b, length L, axial load at the tip:   P_cr = π² · D · b / (4 · L²)
Plate with one free edge (outstand), width b, thickness s,
  compressed along the free edge, long plate:                  σ_cr ≈ 0.425 · π² · E / (12·(1 − ν²)) · (s / b)²
```

Example (own calculation): a single keel wall, 0.1 mm thick and 2 cm deep, with `E` = 3 GPa, buckles locally at `σ_cr` ≈ 29 kPa, a strain of 1e-5. A paper wall with a free edge in compression therefore wrinkles almost at once. Its depth carries load well only where the free edge is in tension, or where the edge is braced by more layers, a fold-over lip or tape. This may be one reason record designs lock or tape the keel (**hypothesis**, not found in a source).

For the load limit of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) step 1, the relevant failure modes are: wing sag beyond the set angle (already in [D17](../flight/README.md#d17-structural-stiffness-in-two-steps)), local buckling of a compressed free edge (estimate above), and flattening of a V or creased section (Walker and Seffen). Paper also yields: tensile strain at break is 1.5 % MD and 5 % CD (JSEM 2009), far beyond the buckling strains, so buckling comes first.

## Simulation methods for step 2

### Bar-and-hinge stiffness from material data

Primary source (read in full in the second pass): Filipov, Liu, Tachi, Schenk, Paulino, "Bar and hinge models for scalable analysis of origami", Int. J. Solids Struct. 124 (2017), equations (4), (5), (7) to (11). Symbols: `E` Young's modulus, `ν` Poisson's ratio, `t` thickness, `k = E·t³/(12·(1 − ν²))` the bending stiffness per unit width (our `D`, with the factor `1 − ν²`).

```text
Bar (stretching), N5B8 panel, W × H rectangle:     K_S = E · A_e / L_e                        (4)
  A_X = t · (H² − ν·W²) / (2·H·(1 − ν²))       horizontal bars
  A_Y = t · (W² − ν·H²) / (2·W·(1 − ν²))       vertical bars
  A_D = t · ν · (H² + W²)^(3/2) / (2·H·W·(1 − ν²))   diagonal bars                            (5)
  (ν = 1/3 reproduces a homogeneous panel in shear; for a square panel A_X = 3·t·H/8, A_D ≈ 0.53·t·H)

Panel bending hinge, restrained panel, small angle:
  K_B = (0.55 − 0.42 · Σα / π) · k · (D_S / t)^(1/3)                                          (9)
  D_S: short diagonal, Σα = α1+α2+α3+α4: sum of the four corner angles at the short diagonal
  (π for a square panel, valid for π/2 < Σα < π). K_B is the torque per radian of the whole panel;
  the N5B8 model puts K_B/2 on each of its two hinges. Large angles: M = θ^(4/3) · k · (D_S/t)^(1/3).

Fold hinge:
  K_ℓ = (L_F / L*) · k                                                                        (10)
  K_m = (0.55 · k · (L_F / t)^(1/3))     (Eq. 9 with D_S → L_F and Σα = 0; 2.4·k for L_F = 30 mm, t = 0.36 mm)
  K_F = 1 / (1/K_ℓ + 1/K_m)                                                                   (11)
  L_F: fold length, L*: length scale of the crease (see Creases above)
```

What changed against the first pass: the formulas `C_B = 0.794` (6OSME 2016) and `C_B = 1` with `(L_B/t)^(1/3)` are superseded by Eq. (9), which depends on the panel shape through `Σα` and has the factor 0.55 − 0.42·Σα/π, so 0.13 for a square panel. `K_F` is not `L_F/L*·k` alone: the final paper limits it by `K_m` in series (Eq. 11). The first-pass bar area `A = 0.36·S·t/(C·(1 − ν))·(h/L_S)^(1/3)` is not in the 2017 paper. It is Eq. (11) of Tu and Filipov (arXiv 2507.00341, "multi-layered spaced origami", a later paper), for triangular panels; that paper also writes `K_B = (L_B/t)^(1/3)·k` and `L*` = 600·t (stated as "creases much more flexible than the bending hinges", citing Lechenault et al.). With inextensible bars (compliance 0) the bar areas do not matter for us.

MERLIN (Liu and Paulino, Proc. R. Soc. A 2017, read in full) gives no material-based formulas. Its rotational spring is `M = L(r)·k·(θ − θ₀)` (Eq. 2.43): `k` is the "rotational stiffness modulus per unit length along the axis", `L(r)` the hinge length, `θ₀` the neutral angle where the spring is stress-free. The user sets `k` for panels (`k_B⁰`) and folds (`k_F⁰`); the ratio `k_B⁰/k_F⁰` decides how rigid the origami is (10⁵ for rigid folding, 10 for panel bending in its examples). It adds a penalty section that stiffens the spring near 0 and 2π. So our `κ·ℓ·(φ − φ₀)` has the same form as MERLIN's law.

Origami Simulator (Ghassaei, Demaine, Gershenfeld 2018) uses the same elements but does not aim at physical values: every node has mass 1, `EA` = 20, `k_fold` = `k_facet` = 0.7, `k_face` = 0.2 in its examples. It integrates explicitly (forward Euler) with `Δt < 1 / (2π·ω_max)`, `ω_max = √(k_axial / m_min)`, and adds damping with ratio 0.01 to 0.5. Its values cannot be reused for a physical paper plane.

**Interior hinge stiffness for a fine mesh.** With a fine mesh, the bars hold the panel's in-plane shape, so the Filipov `(D_S/t)^(1/3)` correction is not needed. Use the discrete-shell form instead. Grinspun et al. ("Discrete Shells", SCA 2003, course notes 2008) write the bending energy per edge as (the form in the libuipc documentation, `E = κ·(θ − θ̄)²·L₀/h̄`, with `h̄ = A/(3·L₀)`, agrees):

```text
W = K_θ · (θ − θ̄)² · |e| / h̄        h̄ = A / (3·|e|) = one third of the mean height of the two triangles
                                      A: summed area of the two triangles at edge e
```

**Correction.** The first pass matched this to a strip and got `k = 3·D·|e|²/(2·A)`. A numerical check (own calculation, script not kept in the repository) gives a different constant. It bends a cylinder of radius 0.5 m over a 40 × 40 patch of a regular mesh, sums `(θ − θ̄)²·|e|/h̄` over the interior edges and compares the sum with the continuum energy `½·D·c²·A_total` (`c` = 1/R is the curvature):

| Mesh | `K_θ / D` | Dependence on bending direction |
|---|---|---|
| Equilateral triangles | 0.167 to 0.171 (1/6 within 3 %) | none (tested at 0°, 17°, 40°, 57°) |
| Square cells, one diagonal each | 0.17 along an axis, 0.06 to 0.09 at 17° to 57° | strong: factor 3 |

With `K_θ = D/6` and `E = ½·k_hinge·(θ − θ̄)²`:

```text
k_hinge = D · |e|² / A               (equilateral mesh; was 3·D·|e|²/(2·A), 1.5 times too stiff)
alpha   = A / (D · |e|²)             XPBD compliance of the dihedral constraint C = θ − θ̄
torque  = k_hinge · (θ − θ̄)
```

Use near-equilateral triangles. A square-cell mesh with one diagonal is up to 3 times too soft for bending about the diagonal direction. The numerical check uses the cylinder (one principal curvature), so the Poisson term is not tested. The cantilever check that [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) already plans still calibrates the constant.

**Comparison with Filipov Eq. (9).** The two do not use the same element: Eq. (9) is one hinge per whole restrained panel, our `k_hinge` is one hinge per edge of a fine mesh. For a square panel of side `s` = 3 cm, `t` = 0.1 mm, `E` = 3 GPa, a single diagonal hinge with our formula gives `k_hinge = 2·D` (`|e|² = 2·s²`, `A = s²`), and Eq. (9) gives about 1.0·`k` (own calculation: 0.13 × (42 mm / 0.1 mm)^(1/3) = 0.98, with `k` ≈ 1.1·`D` for `ν` = 0.3). They agree within a factor of 2 and scale with `D`; they are not the same formula and need not match. Filipov's panel is held by adjacent panels along its edges and bends over a ridge; a free sheet bends over its whole area.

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

### XPBD formulas, checked against the papers

XPBD (Macklin, Müller, Chentanez 2016, Eqs. 7, 9, 16, 17) and Small Steps (Macklin et al. 2019, Algorithm 1 and Eq. 2) confirm the formulas the note uses:

```text
alpha_tilde = alpha / Δt²               alpha = 1/k (compliance), Δt the step (the substep in Small Steps)
Δλ = ( −C(x_i) − alpha_tilde · λ_i ) / ( ∇C · M⁻¹ · ∇Cᵀ + alpha_tilde )        per constraint
Δx = M⁻¹ · ∇Cᵀ · Δλ                     x_pred = x_n + Δt · v_n + Δt² · M⁻¹ · f_ext
```

- Zero compliance gives a rigid constraint; the stiffness then no longer depends on step or iteration count (XPBD abstract).
- Small Steps: split a step into `n` substeps of `Δt/n` with one XPBD iteration each; this "is not sensitive to matrix conditioning nor is it to overconstrained problems". Its Figure 1: cloth with 150k particles and 896k spring constraints, 12.4 ms per frame with 1 substep and 30 iterations (visible stretching), 13.5 ms per frame with 30 substeps of 1 iteration (much less stretching). Collision detection once per frame in both cases.
- Neither paper gives a physical bending stiffness. XPBD lists "bending constraints" for its balloon cloth but no formula. The mapping from `D` to the dihedral compliance is the one derived above (discrete shells, checked numerically); it is not in an XPBD source. A phys-sim-book chapter on bending constraints (not opened: page not found) and the libuipc documentation describe dihedral constraints; libuipc gives the discrete-shell energy `κ·(θ − θ̄)²·L₀/h̄`.

### Recommendation for step 2

*Not followed, as of 2026-12-11.* Step 2 is built as a rigid body plus a few shape coordinates on a spring mesh that is solved once per plane for its modes ([D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), [D47](../flight/flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)). XPBD was measured on a prototype and not taken: a creased keel stays 113 times too soft with 16 substeps, and one second of flight costs 11.4 s ([flexible plane, prototypes](../flight/flexible-plane.md)). The text below is the recommendation of 2026-12-09, kept as the record.

Use **XPBD with substeps** on the bar-and-hinge mesh:

- Bars: distance constraints with compliance 0 (paper does not stretch at these loads).
- Hinges inside panels: dihedral-angle constraints with compliance `1 / k_hinge = A / (D·|e|²)`, rest angle flat. Use near-equilateral triangles.
- Crease hinges: compliance `1 / (κ·ℓ)`, rest angle from shaping.
- Air forces of the strips: external forces on the nodes in the prediction step.
- Step: keep the 0.5 ms of [D12](../flight/README.md#d12-fixed-step-integration) and start with 2 to 4 substeps of one iteration each. Raise substeps only if the cantilever check fails.
- Mesh: 1 to 2 cm edges, a few hundred triangles per layer.

Reasons: it stays stable with zero-compliance bars and real paper bending stiffness at any step, needs no linear solver, and is deterministic if the constraint order is fixed. Its stiffness follows from physical compliance, so the [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) checks (cantilever sag, stiff plane equals rigid body) apply directly. It also keeps the dynamics that a per-step equilibrium solve would lose, which matters because the lowest wing mode is near 5 Hz.

Risks: XPBD drops the geometric stiffness term (`K ≈ M`), which makes a stiff system converge slowly per iteration; substeps counter this. Energy loss in XPBD is numerical, so set any physical damping after measuring the numerical damping.

## Coupling a flexible sheet to quasi-steady air forces

- **Added mass.** When a light structure moves through a fluid, it must also accelerate the fluid around it. In partitioned fluid–structure schemes, an explicit treatment of this "added mass" is unstable once the added mass is large compared with the structure's mass (Banks, Henshaw, Schwendeman, Serino; arXiv 1308.5913, 1507.06041).
- Size for paper (own calculation, from the classical thin-airfoil added mass `ρ·π·c²/4` per span, **unverified** from memory): about `ρ·π·c/4` per area. For a 10 cm chord this is 0.094 kg/m², more than one layer of 80 g/m² paper (0.08 kg/m²). So added mass is not small for single-layer panels.
- **Simple stable scheme.** The quasi-steady model of [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) had no added-mass term on 2026-12-09, so it could not cause this instability. *As of 2026-12-11* the flight model has an added-mass term (`crates/paper-flight/src/added_mass.rs`, [added mass](../flight/README.md#added-mass)). The built step 2 does not add node masses, because it has shape coordinates and no node dynamics ([D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)). If we add added mass later, add it to the node masses (in the direction normal to the panel), not as a force from the last step's acceleration.
- **Air damping.** The quasi-steady normal force depends on the normal velocity of each strip, so it damps bending. Treated explicitly, it needs `Δt < 2·m / c` per node: with `c = ½·ρ·V·C_Nα` per area and `C_Nα` ≈ 5.7, this gives about 2.3 ms at 10 m/s and 1.2 ms at 20 m/s (own calculation). The 0.5 ms step is inside this.
- **Flutter.** A flexible plate in axial flow flutters above a critical reduced velocity (Eloy, Lagrange, Souilliez, Schouveiler, JFM 2008):

  ```text
  U* = L · U · √(m / D)      M* = ρ · L / m      (L: length in flow direction, m: mass per area)
  measured, aspect ratio 1:  U*_c = 8.1 at M* = 0.74;  U*_c = 10.9 at M* = 1.94
  ```

  The definitions `U*`, `M*` and the two measured points are confirmed (Eloy et al. 2008, Section 2 and Figure 4 caption: two plates with `H*` = 1, `M*` = 0.74 and 1.94, measured `U*_c` = 8.1 and 10.9; the linear theory gives 7.2 and 10.4). Another run at `M*` = 0.6 shows hysteresis: flutter starts at `U*_c` = 10.3 and stops at 8 (Figure 2). So `U*_c` is about 8 to 10 near `M*` = 0.7.

  Applied to a free single-layer flap of paper 5 cm long in the flow direction (`M*` ≈ 0.75, `D` = 2.6e-4 N·m, `m` = 0.08 kg/m²): `U_c` ≈ 9 m/s with `U*_c` = 8.1, up to 12 m/s with 10.3 (own calculation). A 3 cm flap (`M*` ≈ 0.45): about 15 m/s with `U*_c` = 8.1; no measurement exists at this `M*`, so this is an extrapolation. Their plate was clamped at its leading edge, which is not the same as a wing panel, so this is an order of magnitude only (**low confidence**). It suggests that loose single-layer edges flutter at hard throw speeds, and step 2 should reproduce this.
- **Modal reduction.** A few bending modes on the rigid body (mean axes) is the standard flight-simulation approach for flexible aircraft. For us it would be cheap and stable, but it is linear, and the modes must be recomputed after each shaping. *Corrected 2026-12-11:* the sentence "it cannot show a plane folding up" no longer holds for our build. The built step 2 is this method ([D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates)), and a flight ends as folded up when a part turns past the fold limit against the paper on the other side of its fold line ([D49](../flight/flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)). The first pass judged it "not a replacement for step 2"; it replaced the XPBD plan.

## Paper airplanes specifically

- Guinness distance rules allow one A4 sheet of at most 100 g/m², no glue, cuts or tears, and one piece of clear tape 25 mm × 30 mm (fold'n fly page, read in full; the Guinness 2026 article confirms the A4 and 100 g/m² limits).
- Collins's Suzanne uses tape. The Make build guide (read) says to cut the 25 mm-wide tape into strips 30 mm long, 3 about 2.25 mm wide and 7 about 1.5 mm wide, and to apply them in a numbered order shown in a picture; it recommends 100 g/m² A4 and says nothing about why the tape sits where it does. One video summary (search only, **unverified**) says the tape covers seams, reinforces the structure and holds layers together. We found no source that explains its structural role.
- We found no published study of paper-plane structure: keel stiffness, layered leading edges or wing flutter. The reasoning in this note (keel depth, `n` versus `n³` layers, edge buckling, flutter estimate) is our own and should be tested.

## Proposed changes

| # | Change | Step | Evidence | Confidence |
|---|---|---|---|---|
| 1 | Make `D` per layer the input instead of `E` and `t`. Defaults for 80 g/m²: `D_MD` = 3.7e-4 N·m, `D_CD` = 1.8e-4 N·m (four sheets: MD 3.4e-4 to 4.7e-4, CD 1.2e-4 to 2.2e-4). For 100 g/m²: 5.7e-4 and 2.0e-4 N·m. | 1 and 2 | Data sheets (4 of 80 g/m², all with MD and CD) converted with the L&W formula `60·F·l²/(π·φ·b)`; geometric mean matches our old 2.5e-4 | Medium (formula and 15°/50 mm/10 mm rules read in the standard; the 10 mm length of the data sheets is inferred from range and magnitude) |
| 2 | Add a grain direction to the sheet (default MD along the long side). Wing span-wise bending uses the stiffness across the sheet, the keel the stiffness along it. | 1 | Factor 2.0 to 2.9 between MD and CD on all four data sheets; "most A4 paper is long grain" (Brighton), "most plain paper for copying is long grain" (Brother) | Medium for the factor, medium-low for the default direction (general statements, no ream survey; nothing found for US Letter beyond the label convention) |
| 3 | For in-plane bending of keel walls use the tensile modulus, `E_MD` ≈ 6 GPa, `I = s·h³/12` per layer; loose layers add linearly with no loss. | 1 | JSEM 2009 tensile data; beam theory | Medium |
| 4 | Keep `n·D` for out-of-plane bending of stacks as a lower bound. Optionally raise it for taped or locked stacks, up to `n³·D`. | 1 and 2 | Poincloux et al. 2021 | High for the bounds, low for any value between |
| 5 | Add local buckling of compressed free edges and flattening of creased sections to the load limit. | 1 | Plate buckling coefficient 0.425 for one free edge (steel-structure texts, search summaries); Walker and Seffen 2019 | Medium for the coefficient, low for the effect on a paper keel |
| 6 | Crease stiffness default `κ` = 0.015 N (range 0.01 to 0.05 N); `L*` ≈ 150 to 200·t. | 2 | Pradier et al. 2016 and Yasuda et al. 2013 (`L*/t` ≈ 150 and 185, via Filipov et al. 2017 Table 1); Lechenault et al. 2014 (Mylar, `L*` ≈ 200·t); perforated crease 0.047 N | Medium-low (one measurement on paper; `E` of the paper was assumed in those studies). *As of 2026-12-11:* Pradier et al. is read first-hand ([page 13](13-paper-stiffness.md#pradier-et-al-2016-first-hand)); the default stays at 0.015 N ([D62](../flight/flexible-plane.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement)). |
| 7 | Rest angle = shaped angle, plus one springback when shaping ends; no drift during flight. | 2 | Jules et al. 2020; Farain 2020 (log relaxation, `a` = 5.7 ± 1.5 for printing paper) | Medium |
| 8 | Step 2 method: XPBD with 2 to 4 substeps per 0.5 ms step, inextensible bars, compliant hinges. | 2 | XPBD formulas and Small Steps checked in the papers; time-step estimate above | Medium-high. *Not taken (as of 2026-12-11):* a prototype left a creased keel 113 times too soft at 16 substeps; built instead: rigid body plus shape coordinates, [D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) and [D47](../flight/flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane). |
| 9 | Interior hinge stiffness `k_hinge = D·|e|²/A` (compliance `A/(D·|e|²)`) on near-equilateral triangles, calibrated by the cantilever check; not the Filipov Eq. (9) panel formula. | 2 | Discrete shells energy; constant checked numerically (own calculation); Filipov et al. 2017 for comparison | Medium (changed from `3·D·|e|²/(2·A)`) |
| 10 | Mesh edge 1 to 2 cm. | 2 | Time-step and mode estimate above | Medium |
| 11 | Air forces as node forces, no explicit added-mass force. If added mass is wanted, add it to node masses. | 2 | FSI added-mass literature | Medium |
| 12 | Add a flutter check to the step 2 tests: a single-layer 5 cm flap should flutter at 9 to 12 m/s. | 2 | Eloy et al. 2008, scaled (`U*_c` 8.1 to 10.3 at `M*` 0.6 to 0.74) | Low |
| 13 | Consider rigid body plus a few linear modes as an optional step between 1 and 2. | 1.5 | Mean-axes literature | Low (not needed if step 2 works). *Built as step 2 itself (as of 2026-12-11):* [D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates), at most 8 modes. |
| 14 | Ignore humidity. | 1 and 2 | Back 1985; normal indoor range | Medium |

## Corrections after the second pass

| What | First pass | Now | Why |
|---|---|---|---|
| Interior hinge stiffness | `k = 3·D·|e|²/(2·A)` | `k = D·|e|²/A` | Numerical check on a cylinder bent over a regular mesh gives `K_θ = D/6`; the old constant was 1.5 times too high |
| Filipov panel bending hinge | `C_B·k·(L_B/t)^(1/3)`, `C_B` = 0.794 or 1 | `(0.55 − 0.42·Σα/π)·k·(D_S/t)^(1/3)` | Read from the 2017 paper, Eq. (9) |
| Filipov fold hinge | `L_F/L*·k` | `1/(1/K_ℓ + 1/K_m)` with `K_ℓ = L_F/L*·k` | Eq. (11) caps the stiffness by the panel |
| Bar area | `0.36·S·t/(C·(1 − ν))·(h/L_S)^(1/3)`, credited to Filipov 2017 | Eq. (5): `A_X`, `A_Y`, `A_D` from `t`, `H`, `W`, `ν`; the first formula is from Tu and Filipov | Wrong attribution |
| Plate buckling coefficient | 0.43, from memory | 0.425 | Steel-structure texts |
| Relaxation constant, Mylar | about 0.1 | 0.01 (arXiv) or 0.1 (published abstract) | The two versions of Farain 2020 disagree; paper: 5.7 ± 1.5 (arXiv), about 6 (abstract) |
| TMP jumper crease values | 0.019 and 0.095, material unknown | 0.0186 and 0.0946 N/rad per length, creased PET | Table in arXiv 2010.13942 |
| Crease stiffness of paper | none; scaled from Mylar (0.013 N) | 0.015 N default with two paper experiments behind `L*/t` | Filipov et al. 2017 Table 1 |
| `b` = 38 mm | unverified for ISO 2493 | confirmed for ISO 2493:1992 and the L&W instrument; 2010 clause 9 not read | ISO 2493:1992 sample pages, ABB data sheet |
| ISO 2493-1 "bending length 10 mm for weak samples", 15°, 20 to 10 000 mN | from a BSI summary | confirmed in the standard's sample pages | iteh.ai sample PDF |
| Stiffness values `D` | 3.7e-4 / 1.8e-4 (Lomax), 5.7e-4 / 2.0e-4 (Navigator 100 g/m²) | unchanged | Formula confirmed from the L&W data sheet; arithmetic redone |

## Open questions

- At what bending length do copy paper data sheets measure ISO 2493 stiffness? Still not stated by any manufacturer. Ask a supplier, or measure one sheet. The 10 mm length rests on range and magnitude arguments.
- How large is the error of applying the 5° formula `60·F·l²/(π·φ·b)` to the 15° reading at 10 mm bending length? We did not compute the large-rotation correction.
- Is A4 and US Letter copy paper long grain in general? General statements support it for A4; no ream survey. A fold or tear test on the actual sheet settles it.
- Crease stiffness and rest angle of pressed creases in 80 g/m² copy paper: the one paper measurement (Pradier et al. 2016) is on a thicker, 129 µm sheet and was read second-hand. A simple test (fold, hang a weight at a known distance, photograph the angle) would replace the scaling.
- How much do friction, folded edges and the tape strip stiffen a real stack between `n` and `n³`?
- Does the local edge buckling estimate match a real keel? A test with a weight at the nose of a folded keel would show it.
- Does XPBD with one iteration per substep reach the right sag for our stiffness-to-mass ratio, or does it need more iterations? The cantilever check answers this.
- Does the constant `K_θ = D/6` hold for bending with both curvatures (Poisson term)? The numerical check used a cylinder only.

## Failed downloads

Still failed after retrying with a real browser (Firefox, Chromium, Wayback). Everything not listed here was read in the second pass.

| URL | What we wanted | What was tried |
|---|---|---|
| <https://hal.archives-ouvertes.fr/hal-01276578> and its PDF <https://hal.science/hal-01276578/document> | Pradier et al. 2016: measured crease stiffness and rest angle of real paper | Abstract page loads. The PDF sits behind an Anubis bot check: Firefox with 15 s wait, Chromium with 40 s wait ("Access Denied"). Values taken second-hand from Filipov et al. 2017, Table 1. |
| <https://paulino.princeton.edu/journal_papers/2017/IJSS_17_BarAndHingeModelsForScalable.pdf> | Filipov et al. 2017 | 404; Wayback gave HTML. Read instead from the Bristol repository copy (listed under Sources). |
| <https://collaborate.princeton.edu/en/publications/bar-and-hinge-models-for-scalable-analysis-of-origami/> | record page | Cloudflare 403 |
| <https://core.ac.uk/download/200998413.pdf> | Creased strip mechanics (second source) | Cloudflare 403 |
| <https://www.europapier.at/AT%20Produktdatenbl%C3%A4tter/Office/Target%20Executive_TDS_08_2024.pdf>, <https://igepa.be/media/c8/b9/3a/1740097981/02-0002-0058_TF_Global_copy.pdf>, <https://igepa.be/media/af/c3/6f/1643419285/H-7548-1_TechnischeFicheRicohProOfficeLight.pdf> | further data sheets | 404 now (first pass: no text). Replaced by IP Basic, MMBLOOM Excellent and Navigator Universal. |
| <https://trepo.tuni.fi/bitstream/10024/150235/1/Paper_bending_stiffness.pdf> | thesis on paper bending stiffness (typical values) | 403 in Chromium; "resource not found" in Firefox |
| <https://link.springer.com/article/10.1007/s10086-014-1398-y> | Ricoh Type 6200 copy paper: `E` MD and CD | Loads; the abstract and method give 71.2 g/m², 95 µm, 745 kg/m³, but `E` is only in figures, not read |
| <https://phys-sim-book.github.io/lec32.2-bending_constraints.html> | bending constraints in XPBD with physical stiffness | page not found |
| ISO 5628 preview, the L&W page on mm.group, the Caltech Discrete Shells PDF, the Eurographics Small Steps PDF | see first pass | Not retried; replaced by the iteh.ai sample PDFs of ISO 2493-1 and -2, the ABB data sheet, the author's copies of Small Steps and XPBD (read), and the 2008 course notes |
| ISO 2493-1:2010 clause 9 (test piece width) | width in the 2010 edition | Sample pages stop at clause 8; the ANSI preview PDF gives HTTP 403 |

## Sources

- ISO 2493-1:2010 sample pages (15°, 50 mm or 10 mm, clamp at least 38 mm, force accuracy): <https://cdn.standards.iteh.ai/samples/51696/27c736a7f5cc45ab801dcedd080dc1b8/ISO-2493-1-2010.pdf>; ISO page (abstract): <https://www.iso.org/standard/51696.html>
- ISO 2493:1992, test piece 38 mm wide, 70 mm long: <https://cdn.standards.iteh.ai/samples/7416/f7035dea048f440fb5a95bc1acc15b52/ISO-2493-1992.pdf>
- ISO 2493-2:2011 (Taber type, 38 mm, not comparable): <https://cdn.standards.iteh.ai/samples/52429/33e16a3ee5f9481b87b33a1ad19270e0/ISO-2493-2-2011.pdf>
- L&W Bending Tester data sheet (ABB; 38 mm width, 15° / 5° angles, bending lengths, `S_b = 60·F·l²/(π·φ·b)`): <https://library.e.abb.com/public/93a239f3777748308e186f5a68bc180e/ABB_Bending%20datasheet_20220105_03.pdf>
- BSI summary of ISO 2493-1 (first pass): <https://knowledge.bsigroup.com/products/paper-and-board-determination-of-bending-resistance-constant-rate-of-deflection>
- International Paper IP Basic 80 g/m² data sheet: <https://asset.conrad.com/media10/add/160267/c1/-/en/000885055DS01/tehnicni-podatki-885055-papir-za-brizgalnelaserske-tiskalnikekopirnike-ip-basic-din-a4-80-gm2-500-listov-88070920-international-paper.pdf>
- MMBLOOM Excellent 80 g/m² data sheet: <https://mm.group/wp-content/uploads/MMBLOOM-Excellent_ENG.pdf>
- Navigator Universal 80 g/m² data sheet: <https://pim.igepa.nl/Office/Kopieerpapier/Multifunctioneel/Navigator/Navigator%20Universal%20Brand%20Datasheet.pdf>
- Mondi IQ Economy+ data sheet (caliper only): <https://www.europapier.at/AT%20Produktdatenbl%C3%A4tter/Office/IQ/IQ%20Economy%20Plus_TDS_08_2026.pdf>
- Grain direction, "Most A4 paper is long grain" (University of Brighton): <https://blogs.brighton.ac.uk/viscommtech/bookarts/worksheets-for-bookbinders/grain-direction>
- Grain direction, "most plain paper for copying is long grain" (Brother user guide): <https://www.uvm.edu/cosmolab/om/brother/html/ug/appendix11_1_11.html>
- Grain labels, 8.5x11 means grain along 11 inch (Xerox support): <https://support.xerox.com/en-us/article/en/2121824>
- Grain definition (PrintWiki): <https://printwiki.org/Long-Grain>
- Plate buckling coefficient 0.425 for an outstand (search summary of NPTEL and Steel Australia texts): <https://archive.nptel.ac.in/content/storage2/courses/105106113/5_cold_form_steel/3_local_buckling.pdf>, <https://www.steel.org.au/getattachment/46f21e2b-188d-433d-b838-d5e67788d51f/Stiffened-and-unstiffened-compression-elements-Local-buckling_bk150.pdf>
- Lomax Copy Paper 80 data sheet: <https://cdn.lomax.dk/image/upload/dokumenter/1515200_4.pdf>
- Navigator 80 g/m² data sheets: <https://cdn.lomax.dk/image/upload/dokumenter/70232760_1.pdf>, <https://cdn.lomax.dk/image/upload/dokumenter/70232740_1.pdf>, <https://media.offix.ch/datasheets/5609927079714_01_owiba_en.pdf>
- Photocopy paper 80 g/m² data sheet: <https://p.globalsources.com/IMAGES/PDT/SPEC/883/K1195740883.pdf>
- Navigator Presentation 100 g/m² data sheet: <https://pim.igepa.nl/Office/Kopieerpapier/Multifunctioneel/Navigator/Navigator%20Presentation%20Brand%20Datasheet.pdf>
- Ricoh Type 6200 copy paper tensile tests (abstract and method read; 71.2 g/m², 95 µm): <https://link.springer.com/article/10.1007/s10086-014-1398-y>
- Copy paper tensile moduli MD/CD (JSEM 2009): <https://www.jstage.jst.go.jp/article/jjsem/9/Special_Issue/9_Special_Issue_s86/_pdf>
- Orthotropic constants of paper, MD about twice CD (Baum et al.): <https://bioresources.cnr.ncsu.edu/wp-content/uploads/2022/01/1981.1.453.pdf>
- Indian standard IS 14490, plain copier paper: <https://law.resource.org/pub/in/bis/S02/is.14490.1997.pdf>
- Humidity and paper stiffness (Back 1985): <https://bioresources.cnr.ncsu.edu/wp-content/uploads/2022/04/1985.2.497.pdf>
- Humidity and sheet tensile force: <https://arxiv.org/pdf/2012.08597>
- Stack of sheets, "What is the stiffness of a bent book?": <https://arxiv.org/abs/2012.01335>
- Lechenault, Thiria, Adda-Bedia, mechanical response of a creased sheet (κ, φ₀, L* ≈ 200h read): <https://arxiv.org/pdf/1404.1243>
- Jules, Lechenault, Adda-Bedia, plasticity and aging of folded sheets: <https://arxiv.org/pdf/2004.11825>
- Farain, relaxation constant in folding (abstract): <https://www.dare.uva.nl/id/1f16a015-2a4d-4662-9f2a-a5a2d06fe8b6>; preprint (read): <https://arxiv.org/pdf/1905.09220>
- Thiria and Adda-Bedia 2011, unfolding relaxation (abstract read, full text paywalled): <https://journals.aps.org/prl/abstract/10.1103/PhysRevLett.107.025506>
- Kresling arm, crease stiffness of perforated paper crease: <https://arxiv.org/pdf/2008.07421>
- TMP origami jumper crease values (PET sheets, appendix table, read): <https://arxiv.org/pdf/2010.13942>
- Paperboard creasing, FE study: <https://re.public.polimi.it/retrieve/e0c31c0c-0e6a-4599-e053-1705fe0aef77/2017_Domaneschi_Perego_Pack.Techn.Science_OA.pdf>
- Walker and Seffen, flexural mechanics of creased strips: <https://ora.ox.ac.uk/objects/uuid:2fee4ddf-f9fb-41e7-9d60-1de3593e5f98/files/m1324a663e7a0446c25a6b02cdeff58ff>
- Pini et al., two-dimensional bending stiffens thin sheets: <https://arxiv.org/pdf/1606.02709>
- Taffetani et al., limits of curvature-induced rigidity: <https://arxiv.org/pdf/1907.09414>
- Filipov, Tachi, Paulino, 6OSME 2016 (panel and fold stiffness): <https://public.websites.umich.edu/~filipov/journal_papers/2016/6OSME.pdf>
- Tu and Filipov, multi-layered spaced origami (bar area Eq. 11, `K_B`, `K_F`, `L*` = 600·t): <https://arxiv.org/pdf/2507.00341>
- Filipov, Liu, Tachi, Schenk, Paulino 2017, bar and hinge models (full text, Bristol repository copy; Eqs. 4 to 11, Appendix B Table 1): <https://research-information.bris.ac.uk/ws/files/113665521/IJSS2017.pdf>
- Pradier et al. 2016, paper folds (abstract only): <https://hal.archives-ouvertes.fr/hal-01276578>
- Discrete shell bending energy in libuipc documentation: <https://spirimirror.github.io/libuipc-doc/specification/constitutions/discrete_shell_bending>
- Liu and Paulino, MERLIN (full text, Eq. 2.43 and Section 2f): <https://pmc.ncbi.nlm.nih.gov/articles/PMC5666233>
- Ghassaei, Demaine, Gershenfeld, Origami Simulator: <https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf>
- Grinspun et al., discrete shells (SIGGRAPH Asia 2008 course notes): <https://www.cs.princeton.edu/courses/archive/fall10/cos526/papers/grinspun08.pdf>
- XPBD (Eqs. 7, 9, 16, 17 read): <https://matthias-research.github.io/pages/publications/XPBD.pdf>
- Small Steps in Physics Simulation (Figure 1 and Algorithm 1 read): <https://mmacklin.com/smallsteps.pdf>
- Projective dynamics: <https://users.cs.utah.edu/~ladislav/bouaziz14projective/bouaziz14projective.pdf>
- Added-mass partitioned FSI: <https://arxiv.org/pdf/1308.5913>, <https://arxiv.org/pdf/1507.06041>
- Eloy et al., flutter of cantilevered plates (definitions, Figures 2 and 4 read): <https://arxiv.org/pdf/0804.0774>
- Mean axes for flexible aircraft: <https://dept.aem.umn.edu/~SeilerControl/Papers/2018/KeyesEtAl_18JA_NewtonianDevelopmentOfTheMeanAxisReferenceFrame.pdf>
- Guinness rules summary (tape size, read): <https://foldnfly.com/lounge/world-record-paper-airplanes.php>
- Guinness 2026 article on paper plane records: <https://www.guinnessworldrecords.com/news/2026/5/evolution-of-the-paper-plane-flight-and-how-far-its-actually-possible-to-throw-one>
- Collins Suzanne build guide (read; tape strips, no rationale): <https://makezine.com/projects/worlds-best-paper-airplane/>
