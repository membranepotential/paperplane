# Research: how stiff 80 g/m² copy paper and its creases are

*Researched on 2026-12-11 (round I), after the owner's first measurement by hand. Every number below comes from a source opened in this round, unless it is marked **search summary only** (read in a search result, not in the source) or **unverified**. Numbers marked **our calculation** were computed here from the cited inputs; the scripts are in the folder `library/scripts/` of the checkout, which git ignores (see [Our calculations](#our-calculations)).*

*Second pass, same day: the owner fetched four papers that the first pass could not reach (Pradier et al. 2016, Thiria and Adda-Bedia 2011, Yoshihara and Yoshinobu 2014, and Liu and Hsiao 2012). They were read first-hand; values marked **read from figure** were taken off a plot rendered at 200 to 300 dpi, with the reading error given. The copies lie in the folder `library/` of the checkout, which git ignores.*

*Third pass, 2026-12-11: the owner fetched the first two items of the second pass's list "To fetch", Grey, Scarpa and Schenk (2020) and Fellers (1997). Both were read first-hand, text and figures; figures were rendered at 200 to 400 dpi and read by eye, with the reading error given. The copies lie in the folder `library/` of the checkout, which git ignores. What changed against the second pass is listed at the end of the outcome.*

Back to the [docs index](../README.md).

Used by: [measurements](../flight/measurements.md#the-papers-bending-stiffness), [flexible plane: the literature on `κ` and `D`](../flight/flexible-plane.md#how-far-the-paper-bends-checked), [D47](../flight/flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane), [D62](../flight/flexible-plane.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement). Extends [paper structure](07-paper-structure.md).

Terms used below:

- **`D`**: the bending stiffness of the sheet per unit width, in N·m. A strip of width `b` bends with `D·b`; for a uniform sheet `D = E t³/12`, with `E` the elastic modulus and `t` the thickness.
- **MD** (machine direction): the direction in which the paper ran through the paper machine. Most fibres lie along it, so the paper is stiffer when bent along it. **CD** (cross direction) is the direction across it.
- **Long grain**: MD runs along the long side of the sheet (the 297 mm side of A4). **Short grain**: MD runs along the short side.
- **Bending resistance**: the force a standard test reads when it bends a strip through a fixed angle (ISO 2493-1, in mN). It is a force, not a stiffness; the strip's length and width turn it into `D`.
- **`κ`**: the stiffness of a pressed fold (a crease), as torque per radian per metre of fold, in N. A crease of length `ℓ` resists with `κ·ℓ·(φ − φ₀)`, where `φ₀` is its **rest angle**, the angle it settles at when nothing holds it.

## Outcome

The sources give `D` of 80 g/m² copy paper between 2.5 and 4.9·10⁻⁴ N·m along the fibres (MD) and between 1.2 and 2.3·10⁻⁴ N·m across them (CD); named brands give typical values of 3.5 to 4.7 and 1.5 to 2.2·10⁻⁴ N·m, and MD is 2.0 to 2.9 times CD. The model's 3.7·10⁻⁴ and 1.8·10⁻⁴ N·m sit in the middle of these ranges. The owner's 1.9 to 3.0·10⁻⁴ N·m along the long side is plausible for either grain: it lies at the low end of the MD range (an economy paper whose data sheet guarantees only 2.5·10⁻⁴ N·m) and at the high end of the CD range. The conversion in our docs is right: data sheets read the force on a strip 10 mm long, and the formula holds at their 15° to within 1 %; with a test length of 50 mm every value would be 25 times larger, which no paper reaches. So the conversion does not explain why the owner's paper looks softer. A tensile test of Ricoh copy paper (Yoshihara and Yoshinobu 2014), read first-hand in the second pass, gives 4.4 and 2.4·10⁻⁴ N·m when scaled to 80 g/m², which confirms the data sheets.

For creases, Pradier et al. (2016), now read first-hand, is the one measurement on real paper: a thumbnail-pressed fold in 120 g/m² paper resists opening with 0.026 N per radian between 90° and 113° and 0.039 to 0.046 N between 113° and 160°. Scaled to 80 g/m² that is about 0.017 N and 0.025 to 0.030 N. So **`κ` = 0.015 N, as built, is best supported for folds opened from about 90° to 115°**, which is the range of a dart's wing fold opened by lift (a coin on the wing closes the fold instead, a direction not measured); 0.025 N fits folds opened further; 0.045 N is the unscaled value of the thicker paper and is not supported for 80 g/m². A pressed fold opens again by itself: within seconds it stands at 36° or more, then it opens further with the logarithm of time (Farain 2019); a fold held at one angle loses the force that pushes it back on a time scale of about a day for paper (Thiria and Adda-Bedia 2011). A free dart's keel that stands wide open agrees with all of this.

**Third pass.** Grey, Scarpa and Schenk (2020) measured folds in 300 g/m² card, cut with a perforated fold line and worked through five cycles. Their numbers do not test `κ` = 0.015 N: scaled to 80 g/m², their opening stiffness is 5 to 20 times below Pradier's, because their fold is a different kind of fold (half of the fold line is cut away). What carries over is the shape of the curve. A fold that was folded shut and then opened resists further opening with a nearly constant stiffness from about 67° to 140° (within ±20 %), so a linear spring is fair for a wing fold opened by lift. Closing the fold from the same angle takes 3 to 5 times that stiffness at 90°, and the moment on the two paths differs by more than the spring part over a whole radian (hysteresis). If this holds for a pressed crease in copy paper, the model's single `κ` makes a wing fold that a coin closes too soft by that factor, and the coin's sag 1.5 to 1.9 times too large. A fold folded shut rests at about 52° (47° to 57°), a fold flattened again at about 158°; the rest angle depends on how the fold was worked. They warn that a linear spring with one stiffness misses the force of a folded paper structure by a factor of up to 2.5. Fellers (1997) reports no stiffness values at all, only the spread between and within 13 laboratories. It confirms first-hand the formula our docs use to turn a data sheet's bending resistance into `D`, and the test length of 10 mm for 80 g/m² paper; at 80 g/m² the data sheets' method (L&W, 15°) agrees between laboratories to about ±10 %.

**What changed against the second pass:** the conversion from mN to `D` is now confirmed in the source that defines it, not only by inference; the spread between laboratories (±10 %) is new; for `κ` there is a new, unverified-for-copy-paper factor of 3 to 5 between closing and opening near 90°, a measured hysteresis, and measured rest angles of a worked fold. **What did not change:** `D` 3.7 and 1.8·10⁻⁴ N·m, `κ` 0.015 N for opening (still resting on Pradier et al.), and the account of the keel.

## 1. `D` of 80 g/m² office paper

### Conversion, once per kind of source

| Kind of source | Formula | Factor |
|---|---|---|
| Bending resistance, ISO 2493-1, L&W tester, 15°, strip 38 mm wide, bending length 10 mm | `D = F l² / (3 b α)` (beam theory; see [question 2](#2-is-the-conversion-in-our-docs-right)) | `D` = 3.35·10⁻³ m × `F` |
| Taber stiffness (ISO 2493-2, TAPPI T489), in Taber units | One Taber unit is the bending moment of 1/5 g at 5 cm on a specimen 1½ inch (38.1 mm) wide, bent to 15°, so 0.098067 mN·m (AZoM page on the Taber V-5 tester). With the moment `M = F l` at `l` = 50 mm: `D = M l / (3 b α)` | `D` = 1.64·10⁻⁴ N·m per Taber unit (**our calculation**) |
| Tensile modulus | `D = E t³/12`; from a specific modulus `E/ρ` and the grammage `w`: `D = (E/ρ)·w·t²/12` | — |

### Data sheets: bending resistance in mN

All values are ISO 2493 or ISO 2493-1 "stiffness" in mN. No sheet states the bending length; the reasons for 10 mm are under [question 2](#2-is-the-conversion-in-our-docs-right). `D` is **our calculation** with 3.35·10⁻³ m.

| Paper | Thickness | MD | CD | `D` MD | `D` CD | MD/CD | Source |
|---|---|---|---|---|---|---|---|
| MMBLOOM Premium, MM Kwidzyn (extract 2024-03-04) | 108 ± 3 µm | 124 mN, −15 % | 56 mN, −15 % | 4.2·10⁻⁴ N·m | 1.9·10⁻⁴ N·m | 2.2 | Data sheet, opened |
| Navigator "Everyday Office Economy" (FTP-PAP-0473, 2024-12-19) | 98 µm (91 to 105) | ≥ 75 mN | ≥ 35 mN | ≥ 2.5·10⁻⁴ N·m | ≥ 1.2·10⁻⁴ N·m | 2.1 | Data sheet in a public tender (mtender.gov.md), opened |
| Lomax Copy Paper 80, IP Basic, MMBLOOM Excellent, Navigator Universal | 104 to 112 µm | 100 to 140 mN | 35 to 65 mN | 3.4 to 4.7·10⁻⁴ N·m | 1.2 to 2.2·10⁻⁴ N·m | 2.0 to 2.9 | Read in round 07 ([paper structure](07-paper-structure.md#bending-stiffness-from-data-sheets)), not re-read |
| Propac COPY80 | — | 110 ± 10 mN | 45 ± 5 mN | 3.7·10⁻⁴ N·m | 1.5·10⁻⁴ N·m | 2.4 | **Search summary only** (the PDF returned 403) |
| REY Copy | — | 105 ± 10 mN | 50 ± 5 mN | 3.5·10⁻⁴ N·m | 1.7·10⁻⁴ N·m | 2.1 | **Search summary only** |
| Photocopy paper, three grades (Global Sources) | 102 to 109 µm | 122.5 to 145 mN | 55 to 68 mN | 4.1 to 4.9·10⁻⁴ N·m | 1.8 to 2.3·10⁻⁴ N·m | 2.1 to 2.2 | Read in round 07 |

### Taber stiffness

| Paper | MD | CD | `D` MD | `D` CD | Source |
|---|---|---|---|---|---|
| Indian Standard IS 14490:1997, plain copier paper, 75 g/m² (an amendment adds 80 g/m²), thickness 100 µm ± 5 % | ≥ 2.0 | ≥ 1.0 | ≥ 3.3·10⁻⁴ N·m | ≥ 1.6·10⁻⁴ N·m | Standard, clause 4 table, opened (law.resource.org) |
| Neeraj Paper, test report for copier paper 75/80 g/m², thickness ≥ 103 µm | ≥ 2.3 | ≥ 1.5 | ≥ 3.8·10⁻⁴ N·m | ≥ 2.5·10⁻⁴ N·m | Manufacturer's web page, opened |

The Taber values are minimums, not typical values. They agree with the L&W values in size, which is an independent check of the conversion: the Taber test bends at 50 mm and reads a moment, the L&W test bends at 10 mm and reads a force.

### Tensile moduli

| Paper | `E` or `E/ρ`, MD / CD | `D` MD / CD | Source |
|---|---|---|---|
| "Reflex" copy paper, 80 g/m² | Specific modulus 6.9 ± 0.3 / 4.4 ± 0.2 kN·m/g (the table header says kN·m/kg, the axis of Fig. 5.12 kN·m/g; only kN·m/g gives a modulus of paper) | 4.6 to 5.6 / 2.9 to 3.6·10⁻⁴ N·m for an assumed thickness of 100 to 110 µm (**our calculation**; the thesis gives no thickness) | Monash thesis, chapter 5, Table 5.1, opened |
| Copy paper "Just", 65 g/m², 85 µm (JSEM 2009) | 6.6 / 2.6 GPa | 3.4 / 1.3·10⁻⁴ N·m at 65 g/m²; 6.3 / 2.5·10⁻⁴ N·m scaled to 80 g/m² with the same density (**our calculation**) | Read in round 07 |
| Ricoh Type 6200 copy paper, 71.2 ± 0.5 g/m², 95 ± 1 µm, 745 kg/m³, at 20 °C and 65 % relative humidity (Yoshihara and Yoshinobu 2014) | 4.3 to 4.4 / 2.3 to 2.4 GPa, the dog-bone specimens and the straight specimens with grips 100 to 180 mm apart (**read from figure**, Fig. 6, ±0.1 GPa) | 3.1 / 1.7·10⁻⁴ N·m at 71 g/m²; 4.4 / 2.4·10⁻⁴ N·m scaled to 80 g/m² with the same density, `D` ∝ grammage³ (**our calculation**); MD/CD 1.85 | Paper, opened (second pass) |
| Arjowiggins Conqueror CX22, 120 g/m² nominal, measured 116.2 g/m², 129 µm (Pradier et al. 2016) | About 4 to 5 / 2 to 2.5 GPa, initial slope of the tensile curves (**read from figure**, Fig. 1, ±30 %) | — (a writing paper, not copy paper) | Paper, opened (second pass) |

Yoshihara and Yoshinobu also show why older tensile values scatter: with a straight strip whose grips are closer than 100 mm, the modulus along the fibres reads up to a fifth too low, because of the stress near the grips (Fig. 6 and its text, p. 5). Their values were measured at 65 % relative humidity, which makes them a little low against the 50 % of the data sheets.

The Ricoh value scaled to 80 g/m² lies inside the data sheets' range along the fibres (3.5 to 4.7·10⁻⁴ N·m) and 10 % above it across them (1.5 to 2.2·10⁻⁴ N·m), so the first-hand tensile test confirms the size of the data sheets' `D`. The other tensile moduli give a higher `D` than the bending tests, by about 1.3 to 1.7 along the fibres. Ham, Youn and Lee (2020) name one reason: the "apparent thickness, i.e. caliper" is used in `E t³/12`, and it "is usually greater than the true thickness due to the surface roughness" (p. 9202, opened). With `t³` in the formula, a few per cent of roughness count three times. So the bending tests are the better source for `D`; the tensile values are an upper bound.

### Direct bending measurements of office paper

None found. Searches for cantilever ("heavy elastica"), Peirce-type bending-length and resonance tests on office paper found methods (a cantilever re-evaluation for aged papers in *Restaurator* 2018, **search summary only**; Valmet's lab module) and a round robin of 13 mill laboratories at 80 to 380 g/m² (Fellers 1997). The third pass read Fellers first-hand: it publishes only the spread of the results, not the results, so it gives no `D` in N·m either (see [Fellers 1997, first-hand](#fellers-1997-first-hand)).

### What the ranges say

- Along the fibres: 2.5·10⁻⁴ N·m (an economy paper's guaranteed minimum) to 4.9·10⁻⁴ N·m (the stiffest data sheet). Typical values of named brands: 3.5 to 4.7·10⁻⁴ N·m.
- Across the fibres: 1.2 to 2.3·10⁻⁴ N·m; typical values of named brands 1.5 to 2.2·10⁻⁴ N·m.
- MD/CD: 2.0 to 2.9 from bending tests (most sheets 2.0 to 2.2); 1.6 (Reflex), 1.85 (Ricoh) and 2.5 (JSEM) from tensile moduli; the two Taber minimums set 2.0 and 1.5.
- The model's 3.7·10⁻⁴ and 1.8·10⁻⁴ N·m are typical values. The owner's 1.9 to 3.0·10⁻⁴ N·m along the long side fits a long-grain economy paper (MD ≥ 2.5·10⁻⁴) or a short-grain paper, whose long side is CD (1.2 to 2.3·10⁻⁴); it does not fit a typical brand bent along its fibres.
- A whole sheet hanging over a table bends as a plate, a strip as a strip. A plate is stiffer than a strip by `1/(1 − ν_MD ν_CD)`; with the Poisson ratios of JSEM 2009 (0.38 and 0.13) that is 1.05 (**our calculation**). The owner's sheet test therefore reads about 5 % above the strip value of the data sheets, which is small against his spread.

## 2. Is the conversion in our docs right?

Yes, for a bending length of 10 mm, which is the length the data sheets must use.

**The test.** ISO 2493:1973 (sample pages, opened) defines the bending force as the force "necessary to deflect a rectangular test piece, clamped at one end, through a bending angle of 15°", with the force normal to the plane through the clamp's edge and the line of force; bending length 50 mm, test piece 38 ± 0.2 mm wide. ISO 2493-1:2010 keeps 15° and 50 mm and allows 10 mm "for samples having a bending resistance that is too low to measure with a bending length of 50 mm" (read in round 07). Valmet's paper lab module for bending stiffness cuts specimens 15 mm wide with a bending length of 10 mm, for "approximately 50–150 g/m²", names copying paper as a typical use, offers 5°, 7.5° and 15°, and reports "Stiffness (Taber) S = FL³/3db", with `d` the deflection (Valmet data sheet D07693, opened).

**The formula.** A strip clamped at one end and pushed at distance `l` by a force `F` deflects there by `δ = F l³ / (3 D b)` (beam theory; the same as Valmet's `S = F L³/(3 d b)`). The clamp turns by `α`, so `δ = l α` for a small angle, and

```text
D = F l² / (3 b α)
  = F · (0.010 m)² / (3 · 0.038 m · 0.2618)  =  3.35·10⁻³ m · F      (l = 10 mm, 15°)
  = F · (0.050 m)² / (3 · 0.038 m · 0.2618)  =  8.38·10⁻² m · F      (l = 50 mm, 15°)
```

This is the formula `S_b = 60 F l² / (π φ b)` of the L&W data sheet that round 07 used. One slip in our docs: [flexible-plane.md](../flight/flexible-plane.md#how-far-the-paper-bends-checked) writes the factor as `3.35·10⁻³ m²·F`; the unit is m, not m², since N × m gives N·m. *State on 2026-12-11:* not yet made in `flexible-plane.md`; the pages of `docs/flight/` are corrected in a later round.

**The large angle.** At 15° the strip is no longer a small deflection. We solved the elastica (the exact equation of a bent strip) for the test: the clamp turned by 15°, the force normal to the chord, the knife at radial distance `l`. The force is 0.778 `D b / l²` against 0.785 from the formula, so the formula gives `D` 0.9 % too low (**our calculation**, `elastica15.py`; at 5° the error is 0.1 %). The strip's slope at the knife is 22.5°.

**Which test length the data sheets use.** Three checks, two of them new:

| Check | Result |
|---|---|
| Scope of ISO 2493:1973, at 50 mm: "most commonly within the range 20 to 10 000 mN (corresponding to a range of grammage of approximately 150 to 1 500 g/m²) but, on some instruments, down to about 2 mN (approximately 60 g/m² grammage)" | At 50 mm an 80 g/m² paper reads a few mN, not 100 mN |
| Valmet's module for copy paper | Bending length 10 mm |
| Our numbers: `D` = 3.7·10⁻⁴ N·m at 50 mm | 4.4 mN, below the 20 mN range of ISO 2493-1 (**our calculation**) |
| The data sheets' 100 to 110 mN read as 50 mm | `D` = 8.4 to 9.2·10⁻³ N·m, which needs `E` near 90 GPa at 105 µm, about half the modulus of steel; no paper has it |
| The two Taber minimums (50 mm by definition) | 3.3 to 3.8·10⁻⁴ N·m along the fibres, the same size as the L&W values at 10 mm |
| Fellers 1997 (third pass, first-hand): thin papers are tested at a bending length of 10 mm to raise the force; the round robin's 80 and 115 g/m² papers were tested at 10 mm (p. 43) | 10 mm confirmed for 80 g/m² paper in a source from the field |

So the data sheets' 100 to 110 mN become 3.4 to 3.7·10⁻⁴ N·m along the fibres, and 35 to 55 mN become 1.2 to 1.8·10⁻⁴ N·m across them (1 % more with the elastica). A wrong test length would change them by the factor 25, not by the factor 1.2 to 1.9 that separates the owner's paper from the model. The conversion is not the reason.

### Fellers 1997, first-hand

**What was tested.** 13 European paper and board mill laboratories tested the same set of paper and board grades, 80 to 380 g/m², at 23 °C and 50 % relative humidity, 10 test pieces per mean (p. 42). The paper does not name the grades; its figures show about eleven, one of them at 80 g/m² and one at 115 g/m² (**read from figure**). Methods:

| Method | What it reads | Instruments | Tested at 80 g/m² |
|---|---|---|---|
| Resonance (ISO 5629) | The length at which a strip resonates at 25 Hz; `D` goes with that length to the fourth power and with the grammage | Lhomargy, RM01, L&W Code 17 | Yes |
| L&W two-point bending resistance (ISO 2493), 7.5° and 15° | Force at 7.5° or 15°; 10 mm bending length for thin papers | L&W testers 16, 16 D, 10-1, creasability tester SE 015 | Yes |
| Taber, 7.5° and 15° | Moment | Taber 150-B, 150-D | No; the figures start at about 180 g/m² |
| From tensile stiffness and thickness (Eq. 2, `S = E^b t²/12`) | — | Described, not tested | — |

**The formula.** Fellers' Eq. 1 is `S^b = F_B · l² · 60 / (b · φ · π)` with `φ` in degrees (p. 43). With `α = φ π/180` in radians this is `F l² / (3 b α)`, the formula on this page, term for term (**our calculation**: both give 1.2732 for 15°). It is the "apparent" bending stiffness: it assumes the strip bends elastically.

**The angle.** "In the two-point method a typical value of maximum allowable bending is 7,5° if a true bending stiffness value is to be obtained" (p. 43). At 15° the paper may be plasticized, so the stiffness "may be underrated", mainly for papers and boards of high grammage (p. 42 and Discussion). For 80 g/m² paper this does not show in the figures; if it acts, it makes the data sheets' `D` slightly low, in the same direction as the 0.9 % of the elastica above.

**The thickness.** For Eq. 2 the paper stresses that the "structural thickness" must be used, which standard methods cannot measure (p. 43); the same point Ham, Youn and Lee make about caliper, and the reason the tensile values above run high.

**The results: spread only.** Coefficient of variation (standard deviation over mean, in %) at 80 g/m², **read from figure**, ±1 point:

| Method | Within one laboratory, MD / CD | Between laboratories, MD / CD | Figures |
|---|---|---|---|
| Resonance | 6.5 / 9 | 6 / 9.5 | 1, 6 |
| L&W, 7.5° | 9 / 7.5 | 18 / 18 | 2, 7 |
| L&W, 15° | 7 / 12.5 | 10.5 / 10 | 3, 8 |

The spread grows as the grammage falls; above 200 g/m² it is 3 to 8 % for most methods. Bending to 15° gives less spread than 7.5°, because a fixed error in finding the start angle weighs less against a larger angle (Discussion). Taber spreads most.

**What it says for this page.** Fellers gives no bending stiffness in mN·m or N·m, no ratio MD to CD and no comparison of the methods' absolute values; what the second pass wanted from it (the 80 g/m² sample by three methods) is not in the paper. It confirms the conversion: the same formula, and 10 mm for 80 g/m² paper. It also says how far a data sheet can be trusted: the method of the data sheets (L&W, 15°) gives the same paper's `D` to within about ±10 % from one laboratory to the next at 80 g/m². So two brands whose data sheets differ by less than about 20 % may not differ at all. The model's 3.7 and 1.8·10⁻⁴ N·m lie in the middle of the data sheets' range; Fellers neither moves them nor places them.

## 3. Which way the fibres run in an A4 sheet

| Finding | Source |
|---|---|
| Canon "Yellow Label Standard" 80 g/m², 104 µm: "A4 [210×297 mm] with Long Grain", "A3 [297×420 mm] with Short Grain" | Canon data sheet via Offix, edited 2025-03-18, opened |
| "Most A4 paper is long grain" | University of Brighton book arts worksheet (read in round 07) |
| "Most plain paper for copying is long grain, some is short grain" | Brother printer manual (read in round 07) |
| IGEPA data sheets for 80 g/m² A4 copy paper name "Schmalbahn" (German for long grain: MD along the long side) | **Search summary only** (the IGEPA data sheet link returned 404) |
| Most data sheets (Suzano Report, MMBLOOM, Navigator) do not state the grain | Opened |

So long grain is the rule for A4 cut-size paper, and A3 from the same mills is short grain, because an A3 sheet is two A4 sheets side by side. No source surveys reams; one brand can differ from another, and the grain of a given ream is printed on few packs.

**Tests by hand** (lacourart.com, "Paper grain", opened; quoted words theirs):

1. Bend without folding: a sheet "will be stiffer perpendicular to the grain direction than with the grain". In the terms of this page: a strip cut along MD is the stiffer strip.
2. Fold: a fold "will also be harder and less even if done against the grain than with it". The clean fold runs along MD.
3. Tear: "Tearing the paper should also be noticeably easier with the grain than against it." A tear along MD runs straighter.
4. Wet one face: "spray the paper on one side with water, and it will curl with the grain". The curl's axis runs along MD.

The owner's hanging test, repeated with the sheet turned by 90°, is the same as test 1 and gives `D` in both directions at once.

## 4. How much humidity and brand change `D`

| What | Change | Source |
|---|---|---|
| Brand: typical values of six named 80 g/m² copy papers | MD 3.5 to 4.7·10⁻⁴ N·m, a spread of ±15 % about the middle; with the economy minimum, 2.5 to 4.7·10⁻⁴ N·m, a factor of 1.9 | Data sheets above |
| One brand's own tolerance | ±15 mN on 110 mN, ±14 % (Lomax); −15 % (MMBLOOM) | Data sheets |
| Containerboard, 50 % to 90 % relative humidity | Tensile stiffness kept 65 to 70 % (MD, virgin fibres), 50 to 60 % (MD, recycled), 50 to 55 % (CD) | Strömberg, Karlstad University master thesis 2016, section 4.1, opened |
| Packaging papers, 50 % to 90 % relative humidity | Specific modulus kept roughly 40 to 85 % | Back 1985 (round 07; table partly garbled, **unverified**) |
| Elastic modulus against moisture content | About 7 % less per 1 % more moisture content above about 5 % | USDA Forest Products Laboratory, 1990 (**search summary only**; the PDF returned 502) |
| Handsheets, 32 % to 94 % relative humidity | Bending stiffness and modulus fall as moisture rises, reversibly for low fines content; numbers only in figures | Ham, Youn, Lee, *BioResources* 15(4), 2020, Fig. 6, opened (figures not read) |

Spread linearly over 50 % to 90 % relative humidity, the containerboard data lose 0.75 to 1.25 % of stiffness per per cent of relative humidity (**our calculation**; real curves are not linear and fall faster at high humidity). Between a dry heated room in winter (30 %) and a humid summer room (60 %), that would be 20 to 40 % in stiffness at most, and less where the curve is flat at low humidity. Dry winter air makes paper stiffer, not softer, so it does not explain the owner's soft reading. No source gave a number for office paper between 30 % and 60 %. Brand and grain matter more: grain a factor of 2, brand up to 1.9.

## 5. The stiffness of a crease

No measurement of `κ` on 80 g/m² copy paper exists in what we found. The nearest is Pradier et al. (2016), read first-hand in the second pass; it gets its own subsection below. The table converts everything to N (N·m per radian per metre of fold).

| Source | Material | `κ` | What it is | How read |
|---|---|---|---|---|
| Lechenault, Thiria, Adda-Bedia, PRL 2014 | Mylar 0.13 mm | 0.029 ± 0.007 N | Pressed crease, linear after one load cycle | Round 07 and FX4 |
| Pradier et al., J. Mech. Des. 2016 | Woodfree writing paper, 116 g/m² measured, 129 µm | 0.026 N (90° to 113°), 0.039 to 0.046 N (113° to 160°); scaled to 80 g/m²: about 0.017 N and 0.025 to 0.030 N | Pressed with the thumbnail and a 5 kg roller, then opened once by weights | Paper, opened (second pass); slopes **read from figure** (Fig. 8) |
| Grey, Scarpa, Schenk, Mech. Res. Commun. 2020 | Card 300 g/m², **perforated fold line** (half the line cut away), fifth cycle | Opening from the folded rest: 0.013 to 0.018 N (67° to 140°); closing from flat: 0.017 N (120°) to 0.057 N (90°) and 0.13 N (60°); their model value 0.067 N. Scaled to 80 g/m²: 0.0007 to 0.0034 N opening, 0.003 to 0.011 N closing at 90° | Opened and closed in a testing machine, 1 mm/s | Paper, opened (third pass); **read from figure** (Fig. 3b) |
| Yasuda et al. 2013 | Paper, 0.27 mm | 0.106 N | Cycled | Second-hand (Filipov et al. 2017) |
| Kaufmann and Li 2020, arXiv 2008.07421 | Drawing paper 150 g/m², perforated crease | 0.047 ± 0.011 N | Holes cut by a plotter | Round 07 and FX4 |
| arXiv 2604.12711 (tubular origami) | **Laser-cut cardboard with a perforation pattern at each crease** | 0.03 N ("bending stiffness per unit length obtained from experimental tests on crease specimens") | Perforated, not pressed | HTML version, opened. Corrects our docs, which list this 0.03 N without its material: it is no paper crease (state on 2026-12-11: not yet made in `flexible-plane.md`; a later round corrects the pages of `docs/flight/`) |
| Princeton, Resch pattern, IJMS 2023 | "Ice paper", 320 g/m² | 0.102 N/rad, neutral angle about 104° | Unit per length unclear | **Search summary only** (the PDF returned 404) |

### Pradier et al. 2016, first-hand

**What they measured.** Strips of Arjowiggins Conqueror CX22, sold as 120 g/m², measured at 116.2 g/m² and 129 µm (section 2.1), 100 mm long and folded in the middle, with folds 30, 40 and 50 mm long, along MD, across MD and at 45°: 43 specimens, 611 points (p. 6). Each fold was pressed with the thumbnail from its middle to both ends, unfolded with a 5 kg roller and folded again with the roller (p. 3). One face hung from a tape hinge; weights on the other face, 50 mm from the fold, opened the fold step by step, and a protractor read the opening angle `α` to 1° (Fig. 2). `α` is the angle between the two faces: 0° is closed, 180° flat. The torque is `t = m g L_p cos(α/2)`. 20.5 to 21.5 °C, 38 to 47 % relative humidity.

**What they found.**

- The torque is proportional to the fold length within 2 to 3.4 % (Tables 1 and 2), so a torque per metre of fold is meaningful. Their function `k(α)`, plotted in N in Fig. 8, is that torque per length: torque in N·mm divided by length in mm.
- The fold's direction to the fibres hardly matters: "Fold orientation appears to have only a second order influence" (Conclusions), although the tensile tests differ by a factor of about 2 between MD and CD (Fig. 1).
- The scatter between specimens is large, much larger than the reading error (p. 3, Fig. 3); its standard deviation over all specimens is 0.289 N·mm (p. 6), about 0.007 N per metre of fold for a 40 mm fold (**our calculation**).
- `k(α)` for all directions together (**read from figure**, Fig. 8, ±0.002 N): 0.017 N at 65°, 0.0175 N at 90°, 0.028 N at 113°, 0.048 N at 138°, 0.063 N at 160°.

**Converted to our `κ`** (the slope `dk/dα`, **our calculation**):

| Opening angle | Slope, 120 g/m² | Scaled to 80 g/m² |
|---|---|---|
| 65° to 90° | 0.001 N (flat) | 0.001 N |
| 90° to 113° | 0.026 N | 0.015 to 0.020 N |
| 113° to 138° | 0.046 N | 0.027 to 0.035 N |
| 138° to 160° | 0.039 N | 0.023 to 0.029 N |
| Secant 90° to 160° | 0.037 N | 0.024 N |

The scaling uses `κ ∝ t²` (from `κ = D/L*` with `L*` proportional to the thickness, as in round 07) and a copy paper 98 to 112 µm thick: a factor of 0.58 to 0.75. The 0.042 N that Filipov et al. list for this paper lies inside the slopes above 113°. The paper is a writing paper, not copy paper; its tensile moduli (about 4 to 5 and 2 to 2.5 GPa, Fig. 1) are close to those of copy paper.

**How far its conditions are from a dart.** Four differences:

1. The test opens the fold once, monotonically, by weights. The slope on that path includes the fold giving way, not only its spring. Loading back, or the cycles of a flight, may be stiffer (Lechenault et al. found Mylar linear and reversible only after one cycle). The flat part between 65° and 90° is such a giving way: the torque stays at about 0.017 N while the fold opens by 25°.
2. The fold was pressed twice with a 5 kg roller, harder than a fold pressed by hand.
3. A wing fold of a dart stands near 90° in flight. Lift opens it further, into the range of 90° to 115° measured here. A coin on the wing's corner pushes the wing down and closes the fold below 90°; that direction was not measured.
4. The rest angle was not measured: the lightest weight already held the folds at 65° to 105° (Fig. 3).

**What it says for the model.** For a wing fold opened by lift from 90° to about 115°, the first-hand slope scaled to 80 g/m² is 0.015 to 0.020 N. So **0.015 N, as built, is the best supported of the three values**, at the low end. 0.025 N fits folds opened beyond about 115°, or a secant over 90° to 160°. 0.045 N is the slope of the thicker paper at large angles without scaling, and is not supported for 80 g/m². The fold also stiffens as it opens, which D62 already names as a candidate for later. Grey, Scarpa and Schenk (2020), read in the third pass, do not check the value (their fold is perforated card), but they add the closing direction; see the next subsection.

### Grey, Scarpa and Schenk 2020, first-hand

**What they tested** (section 2, p. 2 to 4 of the pre-proof).

- Material: Canford card of 300 g/m², an artist's card, with a tensile modulus of 6.1 GPa along the grain and 2.3 GPa across it (Poisson ratios 0.4 and 0.17, ASTM D828-16). The thickness is not given.
- Samples: 60 × 30 mm, cut by laser, with a perforated fold line: 2 mm of material removed every 2 mm, so half the line is card. The fold is 30 mm long and splits the sample into two squares. The fold was not pressed by force or roller; the perforation and the cycles make it. Five samples with the fold along the grain, five across.
- Test: aluminium stiffeners make the faces about 100 times stiffer in bending, so only the fold turns. The faces hang from hinges of 0.025 mm Kapton film in a Shimadzu testing machine with a 10 N load cell, moved at 1 mm/s. Each sample went five times from flat (180°) to shut (0°) and back. `θ` is the angle between the faces, the same as Pradier's `α`. The moment follows from the force (Eq. 1); the stiffness is the slope of the mean moment over a window of ±5°. Ten further samples gave the rest angles. Temperature and humidity are not stated; no test at another speed, at a held angle, or over time.

**What they found.**

- The grain direction has no significant effect on the fold's stiffness, although the tensile modulus differs by a factor of 2.7 (p. 3). Pradier et al. found the same.
- The first cycle is different. Closing the fresh fold takes about 12 N·mm over most of the range (**read from figure**, inset of Fig. 3a, ±1.5 N·mm), about 10 times the fifth cycle at 90°, and its scatter is largest. From the third cycle on the curves repeat. Opening already follows nearly the same curve in the first cycle as in the fifth.
- The fold has two paths, one for closing and one for opening, far apart (hysteresis). The authors read it as a "plastic" deformation from damage in the fold (p. 3).
- Rest angles: a fold closed and released rests at about 52° (scatter over five cycles 47° to 57°); a fold flattened and released rests at about 158° (153° to 164°) (bars in Fig. 3). "The rest angles are strongly dependent on the deformation history of the fold" (p. 3). The angles at which the measured moment is zero lie elsewhere (about 38° on the opening path, about 115° on the closing path); the authors put this down to the machine not reaching 0° and 180°.

The fifth cycle, mean of all samples (**read from figure**, Fig. 3a and 3b; moment ±0.2 N·mm, stiffness ±0.3 N·mm/rad, more where the curves are steep). A positive moment pushes the fold open. The values are for the whole 30 mm fold.

| `θ` | Moment, closing | Moment, opening | Stiffness, closing | Stiffness, opening |
|---|---|---|---|---|
| 160° | −0.7 N·mm | −1.4 N·mm | 2.0 N·mm/rad | falls below zero |
| 140° | −0.3 | −1.3 | 1.1 | 0.5 |
| 120° | 0.0 | −1.15 | 0.5 | 0.4 |
| 90° | 0.6 | −1.0 | 1.7 | 0.4 |
| 70° | 1.4 | −0.8 | 3.0 | 0.5 |
| 60° | 2.0 | −0.7 | 4.0 | 0.8 |
| 50° | 2.7 | −0.6 | 5.5 | 2.2 |
| 40° | 3.8 | 0.0 | 8 | 4.5 |
| 30° | 5.6 | 1.5 | 12.5 | 11 |

**Converted to our `κ`** (**our calculation**). `κ` = stiffness / fold length: 1 N·mm/rad on 30 mm is 0.033 N.

| Path and angle | Card, as tested | Scaled to 80 g/m² |
|---|---|---|
| Opening, 67° to 140° (0.4 to 0.55 N·mm/rad) | 0.013 to 0.018 N | 0.0007 to 0.0034 N |
| Closing, 120° (0.5) | 0.017 N | 0.0009 to 0.0031 N |
| Closing, 90° (1.7) | 0.057 N | 0.003 to 0.011 N |
| Closing, 60° (4.0) | 0.13 N | 0.007 to 0.025 N |
| Their model value, 2 N·mm/rad | 0.067 N | 0.004 to 0.013 N |

The scaling assumes, as on the rest of this page, `κ ∝ t²`, and that card and copy paper have the same density within ±15 %, so the thickness goes with the grammage: a factor of (80/300)² = 0.071, or 0.054 to 0.094. The perforation adds a second unknown: if only the uncut half of the line carries the fold, `κ` per metre of real crease is twice the value per metre of line. Both together give a factor of 0.054 to 0.19. Scaled this way, Grey's opening stiffness lies 5 to 20 times below Pradier's 0.015 to 0.020 N. That says the fold is a different kind, perforated and worked five times, not that Pradier is wrong; Grey's absolute values do not test 0.015 N.

**What carries over: the shape, as ratios.**

- On the opening path, from about 67° to 140°, the stiffness stays at 0.4 to 0.55 N·mm/rad: constant within ±20 %. A linear spring describes that path well. Pradier's fresh fold, opened once, stiffened above 113° instead; the two sources disagree there.
- Closing is stiffer than opening at the same angle: 1.2 times at 120°, 3 to 5 times at 90°, about 6 times at 70°. The closing path here starts from flat, not from a fold that was opened to 90° and then turned back; a turn back from the middle of the opening path was not measured.
- At 90° the two paths differ by 1.6 N·mm, 0.053 N·m per metre of fold (**our calculation**). The opening stiffness would need about 3.6 rad to make up that moment. So which path a fold came from matters more than the spring part of its moment over the whole range a wing turns.

**The cautionary tale** (sections 3 and 4). They model a tube of Miura-ori (a standard origami pattern; ten cells of 30 mm, cell angle 60°) as rigid faces joined by linear springs of 2 N·mm/rad, with rest angles, both as rigid origami and with finite elements. The two models agree with each other, but not with the tubes they built from the same card. Compressed by 10 mm (Fig. 6, **read from figure**): the tube that rested extended needs 0.8 N, the linear models give 2.0 to 2.1 N, 2.5 times too much; with the measured, angle-dependent stiffness (their Eq. 6) 1.6 N, still twice too much. The tube that rested compressed needs 0.12 N; the linear models give 0.07 N (40 % too little), the angle-dependent one 0.195 N (60 % too much). The first millimetre agrees. Rest angles that do not fit together put the tube under stress at rest; that changes its stiffness by up to 50 % for their cell and by more than 500 % for a cell angle of 75° (Fig. 7b and p. 7), but little for the rest angles they measured. Their advice: do not use paper to check an origami model by numbers, because a fold's stiffness depends on its angle, the direction of folding and its history; use polymer sheets, whose folds respond more linearly.

**What it means for a dart** (**our calculation** where numbers are new).

1. A wing fold of a dart was folded shut and then opened to about 90° by the player. It sits on the opening path. Lift opens it further along that path, where Grey's stiffness is constant within ±20 % and Pradier's is 0.015 to 0.020 N for 80 g/m². So the linear spring with 0.015 N stays the best supported choice for the glide.
2. A coin on the wing closes the fold: the load turns back along the path. If the closing stiffness of a crease in copy paper is 3 to 5 times its opening stiffness near 90°, as in Grey's card, the model's 0.015 N is that much too soft for the coin. The coin's sag goes with about `κ^−0.39` ([the owner's measurement](../flight/flexible-plane.md#the-owners-measurement)), so the model's sag would be 1.5 to 1.9 times too large. This fits the first reading of the owner's coin test, which found the dart "not softer than the model, and may be stiffer at the fold" ([measurements](../flight/measurements.md)). It is unverified for pressed creases in copy paper.
3. In a flight of a few seconds the rest angle does not drift: at Farain's rate of about 6° per tenfold of time, a 3 s flight five minutes after folding moves it by 0.02°. What matters is the rest angle at the throw, which the folding history and the time since folding set; the model takes the angle the player sets.
4. The hysteresis takes energy out of every swing of a fold that moves back and forth, so it acts as damping. Grey gives no rate for small swings.

A better model that stays simple: a linear spring about the rest angle with two stiffnesses, `κ` for opening and about 3 `κ` for closing (a bilinear spring). This keeps every fold a spring, but the structure is then no longer linear in the load. A cheaper step that keeps the structure linear is to give each crease the stiffness of the direction in which the case at hand loads it: opening for lift in the glide, closing for the coin test.

### How pressing sets the rest angle

Farain (arXiv 1905.09220, opened in full; Mylar strips 15 × 25 mm, pressed for 3 s between hinged plates):

- The angle between the two leaves 3 s after release falls with the logarithm of the pressing force per unit fold length and thickness, `F/(L h)`, until it reaches a minimum angle; more force does not fold further (Fig. 2, 3).
- The minimum angle is a property of the material: about 50° for Mylar, "∼ 36, 118, 0 degrees in the case of printing paper, polyethylene sheets and aluminum foils" (p. 3). The grammage of the printing paper is not given.
- A longer press lowers the angle with the logarithm of the pressing time (Fig. 4).
- After release the fold opens as `θ = a log(t − t₀) + b` over several decades of time (Fig. 1, up to 10⁵ s). `a` does not depend on force or thickness: 0.098 to 0.124 for Mylar, in radians per unit of the logarithm (Fig. 1 and 2 plot `θ` in rad), and 5.7 ± 1.5 for printing paper (p. 3). The paper does not state the unit for paper or the base of the logarithm; 5.7 rad per decade is impossible, so the unit is probably degrees (**unverified**).

So for paper: pressing harder or longer closes a fold further, but only down to about 36° at 3 s. If `a` is 5.7° per decade of time, a fold opens by about 6° from 3 s to 30 s and by about 11° to 5 minutes (**our calculation** on an unverified unit). Whether the stiffness `κ` changes with pressing was not measured on paper; on Mylar, plasticity changes the rest angle, not the stiffness (Jules et al. 2020, round 07).

### How a held fold forgets: Thiria and Adda-Bedia 2011, first-hand

**What they measured.** Sheets 18 cm × 14 cm of Mylar 0.35 mm and of printing paper 0.1 and 0.2 mm thick (Fig. 6 caption) were folded in two under a constant load for 10 to 20 min, clamped by both edges to plates, and held at a fixed spacing; a dynamometer read the force with which the fold pushes the plates apart, and a camera read the fold's angle (Fig. 2).

**What they found.**

- After a fast first phase, the force falls with the logarithm of time; the angle follows it (Fig. 3, Mylar). Without a crease the same sheet showed negligible flow, so the relaxation sits in the crease (p. 3).
- Fitted from the time of folding, all runs fall on one line, `F = −|a*| log(t/τ)`: the force that is left at time `t` is proportional to `log(τ/t)`. `τ` is a property of the material: "approximately equal to a month for a Mylar sheet and a day for paper" (p. 4). From the paper line of Fig. 6(b) we read `τ` ≈ 0.9 days (**read from figure**, natural logarithm).
- A free Mylar fold, held at one side only, opened from 1.4 to 1.83 rad (80° to 105°) in 30 min, fitted by `θ = 0.055 log t + 1.392` (Fig. 1); with the natural logarithm, which the fit's numbers require, that is 7.3° per decade of time (**our calculation**). The constants "are very dependent on the folding protocol" (p. 2).

**What it means for a fold in paper** (**our calculation** with `τ` = 1 day): the force left in a held fold is proportional to `ln(τ/t)`: 9.1 units at 10 s, 6.8 at 100 s, 4.5 at 1000 s, 2.2 at 3 hours, 0 at a day. So a fold held at one angle loses half its push-back between 10 s and about 15 minutes, and after a day its rest angle has moved to where it was held. These are 0.1 mm sheets pressed for 10 to 20 min; a dart's folds are pressed for seconds, which per Farain leaves them more open at the start.

### What `κ` is now

0.015 N as built is best supported for folds opened by lift; see the Pradier subsection. Grey, Scarpa and Schenk (2020), read in the third pass, neither confirm nor refute the value: their fold is perforated card. They show that a fold that was folded shut opens with a nearly constant stiffness, which supports a linear spring for lift, and that closing the same fold near 90° takes 3 to 5 times that stiffness, which the model does not have. For a closing load such as the coin, `κ` near 0.045 to 0.075 N would follow from that ratio (**our calculation**, unverified for copy paper).

## 6. How far the keel of a free dart opens

No source measures the keel of a paper dart. The nearest facts:

| Fact | Source |
|---|---|
| A single fold in printing paper cannot be pressed below about 36° open, measured 3 s after release | Farain, arXiv 1905.09220, p. 3 |
| After release the fold opens with the logarithm of time, probably by several degrees per decade | Farain (unit **unverified**, see above) |
| Folds in Mylar left to relax stand at 30° to 40°, whatever the thickness | Lechenault et al. 2014 (round 07) |
| A free Mylar fold opened from 80° to 105° in 30 min, about 7° per decade of time | Thiria and Adda-Bedia 2011, Fig. 1 |
| A fold held at one angle loses its push-back on a time scale of about a day for paper; half of it is gone between 10 s and about 15 min | Thiria and Adda-Bedia 2011, Fig. 6 and p. 4 (**our calculation** for the times) |
| Paper folds pressed with a thumbnail and a 5 kg roller already stood at 65° to 105° under the lightest weight of the test | Pradier et al. 2016, Fig. 3 |
| Folds in 300 g/m² card, closed to about 0° and released, rest at about 52° (47° to 57°) over five cycles; flattened and released, at about 158°. The rest angle depends on how the fold was worked last | Grey, Scarpa and Schenk 2020, Fig. 3 and p. 3 (third pass) |

So the two layers of a single hard fold do not touch after release: the fold springs open at once to 36° or more, then opens further, by several degrees per tenfold of time, over minutes to hours. How the dart is kept also counts: a fold that is held shut, for example pinched or pressed in a pile, slowly takes that shape as its rest angle, and one left open takes the open shape, on a time scale of hours to a day. A keel that the owner pinched shut and that stands wide open on the table agrees with this; pinching for a few seconds does not reset it. The keel of a dart is more than one fold: the wing folds and the layers folded under the wings push on it too, so its angle need not equal a single fold's rest angle. Nothing in the sources says how much. A photo of the free dart from behind, with a protractor, and the time since folding, would give the number. The third pass adds one measured rest angle of a fold closed and released, 52° in card, but neither its time nor its humidity; it does not change this account.

## 7. Friction of a coin on paper

| Pair | `μ_s` | Slope at which it slides | Source |
|---|---|---|---|
| Penny on paper (tilted board, student measurement) | 0.29 | 16.1° | The Physics Factbook, "Coefficients of friction for paper", 2005, opened |
| Nickel (the US coin) on paper | 0.28 | 15.6° | The same |
| Paper on cast iron, clean and dry | 0.20 (static or sliding not stated) | 11° | Engineering ToolBox, friction table, opened |

`μ_s` is the coefficient of static friction; a coin on a plane begins to slide at the slope `arctan μ_s`. The sources give 11° to 16°; the owner's 25° to 30° would need 0.47 to 0.58 (**our calculation**). The sources are weak (one student table, one table without its conditions), and a coin's face has relief, so this does not disprove 25° to 30°. It does say that the slope of the wing under the coin may be smaller than the slope from the keel to the corner: the owner saw the wings curve along their width, and the coin sat at the corner with its rim on both edges, which also holds it. A direct check is simple: lay the coin on a flat sheet of the same paper on a book, tilt the book until the coin slides, and measure the height of the raised end.

## 8. Measured flights of paper darts

Lowest priority; one search. It found a study of five designs with two video cameras (College of Wooster, 2021), which [planes and throws](08-planes-and-throws.md) already cites, a flapping paper plane at an APS meeting (2023), and a conference paper on paper gliders without measured speeds (Atlantis Press 2026, opened, no numbers). Nothing new with speed, glide angle or wing bending of a classic dart.

## Open items

1. The owner's grain: repeat the hanging test with the sheet turned by 90°, or use the four tests of [question 3](#3-which-way-the-fibres-run-in-an-a4-sheet). That decides between "long grain, economy paper" and "short grain".
2. In the half-overhang test the fold to the middle of the sheet lay on the table's edge. A crease there is a hinge of stiffness `κ` with its own rest angle, which adds a kink at the root: with `κ` = 0.015 to 0.045 N, the weight of half a sheet turns the root by 0.2 to 0.6 rad (**our calculation**, moment `w L²/2` = 8.7·10⁻³ N·m/m). A crease that is flattened again behaves differently from one near its rest angle, so this is a size, not a correction. A sheet without a crease removes the question.
3. The unit of Farain's relaxation constant for paper (degrees or radians, log base 10 or e). Thiria and Adda-Bedia give no free-opening rate for paper, only for Mylar.
4. `κ` and the rest angle of a pressed crease in 80 g/m² copy paper, measured; the nearest source (Pradier et al.) is a 116 g/m² writing paper, opened once, without its rest angle. The closing direction, which the coin test loads, is now measured only on perforated card (Grey et al.: 3 to 5 times the opening stiffness near 90°), and only from flat, not as a turn back from a fold opened to 90°.
7. Whether a fold's opening stiffness stays flat above 113° (Grey et al., worked card) or rises (Pradier et al., fresh paper). It matters for strong lift, which opens wing folds beyond 115°.
8. Damping of a fold by its hysteresis in small swings: no rate in any source read.
5. The friction of a 1-cent coin on the owner's paper (the tilt test above).
6. Humidity between 30 % and 60 % for office paper: no source with numbers.

## To fetch

These add to [12: to fetch](12-to-fetch.md). Its items 8 (Pradier et al. 2016), 14 (Yoshihara and Yoshinobu 2014) and 15 (Thiria and Adda-Bedia 2011) are now read, and so is its item 12, which the owner fetched with them: Liu and Hsiao 2012, "Aerodynamic investigations of low-aspect-ratio thin plate wings at low Reynolds numbers", *Journal of Mechanics* 28(1), 77–89 (lift and drag of flat plates with aspect ratio 1 to 3 at Re 10⁴ to 10⁵). It serves the force model ([06](06-aerodynamic-data.md)), not this page, and was only identified here.

The third pass read the second pass's items 1 (Grey, Scarpa and Schenk 2020) and 2 (Fellers 1997); they are under [Sources](#sources). The list below keeps what is still wanted and adds three items that those two papers point to.

| # | Item | What we need from it | Tried |
|---|---|---|---|
| 1 | Grey, Scarpa, Schenk, the data set of the 2020 paper, University of Bristol data repository (data.bris), DOI 10.5523/bris.3gzjg4hdyg4te2t5148ulmh5a7 (named in the paper's acknowledgements) | The moment–angle data of Fig. 3 as numbers, every cycle and sample; perhaps the card's thickness. Would replace our readings off the figure | Not tried |
| 2 | K. C. Francis, J. E. Blanch, S. P. Magleby, L. L. Howell, "Origami-like creases in sheet materials for compliant mechanism design", *Mechanical Sciences* 4, 371–380, 2013, DOI 10.5194/ms-4-371-2013 (cited by Grey et al.; open access per the journal, **unverified**) | Crease stiffness in sheet materials, perhaps paper, with an L-shaped cantilever | Not tried |
| 3 | C. Fellers, L. Carlsson, "Bending stiffness, with special reference to paperboard", in R. E. Mark (ed.), *Handbook of physical and mechanical testing of paper and paperboard*, vol. 1, 323–347, Marcel Dekker, 1983 (cited by Fellers 1997) | Measured `D` of papers by several methods, and how far 15° plasticizes thin paper | Not tried; a book |
| 4 | ISO 5628:2019, "Paper and board — Determination of bending stiffness — General principles for two-point, three-point and four-point methods" | The formula from bending force to bending stiffness and its stated limits | Not tried; ISO sells it. Item 16 of page 12 (ISO 2493-1) is now less needed: its scope and the Valmet module settle the test length |
| 5 | Ham, Youn, Lee, *BioResources* 15(4), 9197–9211, 2020 (open access; the PDF loads) | Read the values off Fig. 6: bending stiffness against moisture content | Opened; figures not read in this round |
| 6 | USDA Forest Products Laboratory, "Effect of moisture and temperature on the mechanical properties of paper", 1990 (<https://www.fpl.fs.usda.gov/documnts/pdf1990/caulf90a.pdf>; author and title from the file name and a search summary, **unverified**) | The modulus against moisture content and relative humidity | HTTP 502 |

## Our calculations

Three short Python scripts, kept in `library/scripts/` of the checkout (not in the repository; the folder is ignored; listed in `library/README.md`):

- `grey_convert.py` (third pass): Grey's stiffness per fold to `κ`, the scaling to 80 g/m², the hysteresis gap, the effect of a closing stiffness on the coin's sag, and the check that Fellers' Eq. 1 equals ours.

- `elastica15.py`: the two-point bending test as an elastica (the strip clamped, the chord turned by `α`, the force normal to the chord at radial distance `l`). Result: `F l²/(D b)` = 0.2615, 0.3918 and 0.7780 at 5°, 7.5° and 15°, against 3α = 0.2618, 0.3927 and 0.7854.
- `convert.py`: every conversion on this page from mN, Taber units and specific moduli to N·m, and the friction angles.

## Sources

- ISO 2493:1973, sample pages (definitions 3.2 to 3.5, scope, apparatus: 15°, 50 mm, 38 mm, "down to about 2 mN (approximately 60 g/m²)"): <https://cdn.standards.iteh.ai/samples/7415/31ba4ff116ad4a1595d186da209e2988/ISO-2493-1973.pdf>
- Valmet Paper Lab, Bending Stiffness modules, data sheet D07693 V1.2 (width 15 mm, bending length 10 mm, 50–150 g/m², `S = FL³/3db`): <https://paperlabmultimedia.valmet.com/pdf/Datasheet-Bending-Stiffness-modules_D07693EN_V1.0.pdf>
- AZoM, Taber V-5 Stiffness Tester (definition of the Taber unit, 0.098067 mN·m): <https://www.azom.com/equipment-details.aspx?EquipID=9146>
- MMBLOOM Premium data sheet (124/56 mN, ISO 2493-1, 108 µm): <https://mm.group/wp-content/uploads/MMBLOOM-Premium_ENG.pdf>
- Navigator "Everyday Office Economy" data sheet, in a Moldovan public tender (≥ 75/≥ 35 mN, 98 µm): <https://storage.mtender.gov.md/get/a82c436a-99ab-4b75-82e1-745761a9e784-1762156547618>
- Propac COPY80 data sheet (search summary only; 403): <https://www.propac.it/it/img/cms/Schede%20tecniche/COPY80_F01779%20scheda%20tecnica.pdf>
- Indian Standard IS 14490:1997, plain copier paper (Taber ≥ 2.0 MD, ≥ 1.0 CD; amendment for 80 g/m²): <https://law.resource.org/pub/in/bis/S02/is.14490.1997.pdf>
- Neeraj Paper, test report for copier paper (Taber ≥ 2.3 MD, ≥ 1.5 CD): <https://www.neerajpaper.in/finished_paper.html>
- Monash University thesis, chapter 5 (Reflex copy paper, Table 5.1): <https://users.monash.edu.au/~batchelo/Thesis/Derricks_Thesis_Chapter5.pdf>
- Ham, Youn, Lee 2020, bending stiffness of paper and humidity (caliper against true thickness, p. 9202): <https://bioresources.cnr.ncsu.edu/wp-content/uploads/2020/10/BioRes_15_4_9197_Ham_Youn_Lee_Infl_Fiber_Compos_Drying_Condition_17883.pdf>
- Strömberg 2016, humidity and stiffness of containerboard (section 4.1): <https://www.diva-portal.org/smash/get/diva2:942509/FULLTEXT01.pdf>
- Canon Yellow Label Standard data sheet via Offix (A4 long grain, A3 short grain): <https://media.offix.ch/datasheets/8713878092269_01_owiba_en.pdf>
- Suzano Report Office Paper data sheet (no grain, no stiffness): <https://www.paper.co.uk/wp-content/uploads/2026/08/P0325-Report-Copier-Data-Sheet_V5.pdf>
- Grain tests by hand: <https://lacourart.com/paper/grain.html>
- Farain, "A relaxation constant in the folding of thin viscoelastic sheets", arXiv 1905.09220v2 (read in full): <https://arxiv.org/pdf/1905.09220>
- Tubular origami with perforated cardboard creases, arXiv 2604.12711 (HTML version): <https://arxiv.org/html/2604.12711>
- The Physics Factbook, coefficients of friction for paper: <https://hypertextbook.com/facts/2005/paper.shtml>
- Engineering ToolBox, friction coefficients: <https://www.engineeringtoolbox.com/friction-coefficients-d_778.html>
- Atlantis Press paper on paper gliders (no measured numbers): <https://www.atlantis-press.com/article/126021487.pdf>
- Second pass, copies fetched by the owner (not in the repository):
  - C. Pradier, J. Cavoret, D. Dureisseix, C. Jean-Mistral, F. Ville, "An experimental study and model determination of the mechanical stiffness of paper folds", *Journal of Mechanical Design* 138(4), 041401, 2016, DOI 10.1115/1.4032629 (accepted manuscript; sections 2.1 to 2.3, Fig. 1, 3 and 8, Tables 1 and 2, Discussion read)
  - B. Thiria, M. Adda-Bedia, "Relaxation mechanisms in the unfolding of thin sheets", *Physical Review Letters* 107, 025506, 2011, DOI 10.1103/PhysRevLett.107.025506 (all four pages; Fig. 1, 3 and 6)
  - H. Yoshihara, M. Yoshinobu, "Effects of specimen configuration and measurement method of strain on the characterization of tensile properties of paper", *Journal of Wood Science* 60(4), 287–293, 2014, DOI 10.1007/s10086-014-1398-y (materials, Fig. 6 and its text)
  - Y.-C. Liu, F.-B. Hsiao, "Aerodynamic investigations of low-aspect-ratio thin plate wings at low Reynolds numbers", *Journal of Mechanics* 28(1), 77–89, 2012, DOI 10.1017/jmech.2012.8 (identified only; for page 06)
- Third pass, copies fetched by the owner (not in the repository):
  - S. W. Grey, F. Scarpa, M. Schenk, "Mechanics of paper-folded origami: A cautionary tale", *Mechanics Research Communications* 107 (2020) 103540, DOI 10.1016/j.mechrescom.2020.103540 (journal pre-proof, all pages; Fig. 3, 6 and 7 read off the figure; page numbers are those of the pre-proof's own footer)
  - C. Fellers, "Bending stiffness of paper and paperboard – a round robin study", *Nordic Pulp and Paper Research Journal* 12(1), 42–45, 1997, DOI 10.3183/npprj-1997-12-01-p042-045 (all four pages; Eq. 1 and 2, Fig. 1 to 3 and 6 to 8)
- Round 07's sources (Lomax, IP Basic, MMBLOOM Excellent, Navigator Universal, JSEM 2009, Back 1985, Lechenault et al. 2014, Filipov et al. 2017, Kaufmann and Li 2020, Brighton, Brother) are listed in [paper structure](07-paper-structure.md#sources).
