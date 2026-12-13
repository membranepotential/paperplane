# Flight: the physics simulation

A folded plane is thrown and flies as one rigid body, or, with the switch "Paper bends" on, as a rigid body whose paper bends ([flexible-plane.md](flexible-plane.md)). This page defines how mass, air forces and motion are computed, what the model leaves out, and how we check it.

This page holds the decisions and their reasons, grouped by topic: the force model first, then structure, integration, validation and the flight report. [model.md](model.md) describes the model as it is now, in the order the computation runs, with the mathematics, figures, all parameters, and an analysis of what the model leaves out. [next-model.md](next-model.md) is the design of what comes next ([D105](flexible-plane.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) to [D107](next-model.md#d107-the-air-still-does-not-see-bending-inside-a-chord)); [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) came from it and is built, below, and [D104](next-model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) is built in part ([flexible-plane.md, D48 and D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)). [corpus.md](corpus.md) holds the planes for the generalisation test, what their sources expect of them, and their flights of 2026-12-12: 22 of 32 expectations hit, 8 miss, 2 are not decided. [blank-sheet.md](blank-sheet.md) follows three throws of a blank sheet by the owner in numbers: why the stiff sheet ends in a dive along its own plane, why the bending sheet rears up and slides back at 14 m/s, and why its bend of up to 161 mm shows neither on the card nor in the picture.

Decisions on this page:

- [D10: One rigid body with forces per strip](#d10-one-rigid-body-with-forces-per-strip)
- [D11: Normal force with a moving centre of pressure](#d11-normal-force-with-a-moving-centre-of-pressure)
- [D12: Fixed-step integration](#d12-fixed-step-integration)
- [D13: Validation before tuning](#d13-validation-before-tuning)
- [D17: Structural stiffness in two steps](#d17-structural-stiffness-in-two-steps)
- [D20: A flight report from the trajectory and the model](#d20-a-flight-report-from-the-trajectory-and-the-model)
- [D21: Folded up in the air](#d21-folded-up-in-the-air)
- [D22: Paper that goes on across a line is one surface](#d22-paper-that-goes-on-across-a-line-is-one-surface)
- [D23: On a narrow surface the centre of pressure moves back later](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)
- [D24: The speeds a plane takes, from the phugoid with drag](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)
- [D25: What a small error of the release does](#d25-what-a-small-error-of-the-release-does)
- [D26: The report names the cause](#d26-the-report-names-the-cause)
- [D28: The sideways derivatives, checked on plain wings](#d28-the-sideways-derivatives-checked-on-plain-wings)
- [D29: Narrow wings keep their lift to a larger angle, and what limits the glide](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)
- [D30: A bent facet has one height, a turned frame, sides one paper thickness apart](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart)
- [D36: The class reads the path, the verdict decides every tip, a speed tip keeps its promise](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)
- [D93: One hall for the flight and the picture](#d93-one-hall-for-the-flight-and-the-picture)
- [D55: The parting angle is a band, and an end of the paper follows a steep edge part of the way](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way)
- [D103: The air pushes a turning plate sideways: the added-mass force of Li and others](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)

Related: the input is the `PlaneGeometry` from [folding, D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles). The crate is `paper-flight`, see [architecture, D4](../architecture/README.md#d4-pure-core-and-thin-shell). The decision to use no physics engine is [D3](../architecture/README.md#d3-no-physics-engine).
Research: [aerodynamics](../research/02-aerodynamics.md), [records](../research/01-records.md).
Back to the [docs index](../README.md).

## Overview

The simulation has four parts:

1. **Mass properties.** Mass, centre of mass and inertia tensor, computed from the folded paper.
2. **Aerodynamic surfaces.** The flat areas of the plane that the air acts on.
3. **Force model.** For a given motion, the air force and torque on each surface, from a vortex lattice for attached flow and a plate model for separated flow.
4. **Integrator.** Advances position, velocity, orientation and rotation in small time steps.

All physics uses SI units and 64-bit floats. The simulation is deterministic: the same plane and the same throw always give the same flight.

## Frames

- **World frame**: `+X` points down the hall in the throw direction, `+Y` up, `+Z` to the thrower's right. Right-handed.
- **Body frame**: origin at the centre of mass, `+x` toward the nose, `+y` up, `+z` toward the right wing.

## Mass properties

Every panel of the plane is a thin plate with mass `grammage × area`. Stacked layers are separate panels, so a nose of 16 layers has 16 times the mass per area. Nothing else is needed to get the nose-heavy balance that makes a plane fly.

Each panel is split into triangles. For a triangle with corners `a`, `b`, `c` and mass `m`:

```text
centroid       = (a + b + c) / 3
second moment  C = m/12 · (a aᵀ + b bᵀ + c cᵀ + s sᵀ)     with s = a + b + c
```

Summing over all triangles gives the total mass `M`, the centre of mass, and the total second moment `C`. The inertia tensor about the origin is `I = trace(C) · 1 − C`. The parallel-axis theorem moves it to the centre of mass.

Tests: total mass equals sheet mass. A flat rectangular sheet gives the textbook values `M·(w² + h²)/12` and so on.

## Equations of motion

State of the plane:

| Symbol | Meaning | Frame |
|---|---|---|
| `p` | position of the centre of mass | world |
| `v` | velocity of the centre of mass | world |
| `q` | orientation, a unit quaternion that rotates body to world | |
| `ω` | angular velocity | body |

```text
ṗ = v
(M_b + ρ · M_a) · [v̇_b; ω̇] = [F + M · g_b − ω × (M · v_b);  τ − ω × (I · ω)]
v̇ = R(q) · (v̇_b + ω × v_b)
q̇ = ½ · q ⊗ (0, ω)
```

`v_b = R(q)ᵀ · v` is the velocity in the body frame, `g_b` is gravity in the body frame, and `v̇_b` is the rate of the body-frame components of the velocity. `M_b` is the 6×6 mass matrix of the paper: the mass `M` three times on the diagonal, then the inertia tensor `I`. `M_a` is the added mass per unit of air density, see [Added mass](#added-mass). `F` and `τ` are the total air force and torque in the body frame. `R(q)` rotates from body to world.

Changed 2026-12-09: the added mass joined the left-hand side. Before, the two equations for `v̇` and `ω̇` were separate.

## Aerodynamic surfaces

The air does not see single layers. A stack of 8 layers is one surface. An **aerodynamic surface** is a group of panels that lie in the same plane, for example the left wing, the right wing, the fuselage (the folded keel below the wings), or a winglet.

Two panels belong to the same surface if they are parallel (within 0.5°), their planes lie at most 1 mm apart (1.5 paper thicknesses for paper thicker than that), and their outlines touch or overlap when seen along the normal. A surface is a set of panels connected by this rule, directly or through other panels. A stack of any height is therefore one surface, because each layer lies on the next, and the result does not depend on the order of the panels. Changed 2026-12-09: before, a panel joined a surface if it lay within 5 mm of the surface's first panel, so a stack thicker than 5 mm split in two and the air counted its area twice.

For each surface we store its plane and the outlines of its panels in that plane. We do not compute the union of the outlines. A line across the surface is cut with every outline; each convex outline gives one interval, and the union of these 1D intervals is the part of the line that lies on the surface. Each such part is one **chord**.

## D10: One rigid body with forces per strip

Changed 2026-12-09. The plane is one rigid body, and the air forces come from a **lattice**: a set of strips and vortices on the surfaces, laid out once when the plane is built, fixed in the body frame.

Before, the strips were laid anew at every time step, along the flow over each surface, and each effect had its own formula: Helmbold's lift slope for a group of surfaces with one aspect ratio, a weight along the chord for the centre of pressure, and so on. We rejected that approach for three reasons:

- **Each formula holds for one shape.** The lift slope needs an aspect ratio. A folded plane with a keel, swept edges, dihedral and winglets has no single one. The lift of delta wings, the roll of a flat wing in sideslip, the downwash of a wing on a tail and the keel under a wing would each have needed a formula of its own and a rule for when it applies.
- **Surfaces did not act on each other.**
- **It was slow.** Cutting the strips at every evaluation took most of the time: the dart ran 2.8 times faster than real time.

The lattice computes these effects from the geometry. The model stays quasi-steady: forces depend only on the current motion.

### Six lattices

A vortex lattice needs one direction from which the air comes: its strips lie along that direction, and its vortex lines leave the plane along it. A lattice for air from the nose holds only for small angles; AVL, a standard program of this kind, states the same limit. A paper plane also slides sideways, flies backwards and tumbles. The model therefore holds six lattices, one for each of the directions `+x`, `−x`, `+y`, `−y`, `+z`, `−z` of the body frame, and blends them:

```text
w_k = max(0, cos θ_k − 0.5)²          then divided by the sum of all six
```

`θ_k` is the angle between direction `k` and the direction from which the air meets the centre of mass.

- Within 30° of a lattice direction no other lattice takes part. A normal flight uses the forward lattice alone.
- From any direction at least one lattice lies within 55°.
- The weights and their first derivatives are continuous, so the force changes smoothly with the flow direction. Test: turned once around in pitch and in yaw in steps of 0.1°, the force on each of 11 test planes changes by at most 0.5 % of its largest value per step.

A lattice is used up to 60° from its direction, far beyond the small angles it is exact for. This is acceptable because the lattice only carries the attached part of the flow ([D11](#d11-normal-force-with-a-moving-centre-of-pressure)). A surface that meets the air beyond its stall angle is stalled (14° for a wide wing, up to 35° for a narrow one, see [Narrow surfaces](#narrow-surfaces)), and its force comes from the plate model, which does not depend on the lattice. What the blend adds at large angles is the attached force on surfaces that lie edge-on to the air, for example the keel of a plane that falls flat.

Alternatives we rejected: one lattice for air from the nose, faded out toward other directions (a plane that flies backwards or sideways would have no attached flow at all), and a new lattice for the current direction at every step (exact, but it needs a matrix solve per evaluation, which is far too slow).

Known limit: the weights follow the velocity of the centre of mass. On a plane that spins fast while its centre of mass hardly moves, the air meets different parts from different directions, and the model still uses one blend for the whole plane. If the centre of mass is at rest in the air, the forward lattice is used.

### Strips

Changed 2026-12-10 ([D22](#d22-paper-that-goes-on-across-a-line-is-one-surface)): strips are laid on sheets, not on single surfaces. A **sheet** is a set of surfaces that are joined along lines where the paper turns by at most the parting angle. A flat wing is a sheet of one surface. Since [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) the parting angle is a band from 20° to 40°, and each lattice is the mean of the lattices over the band; before it was 30°.

For each lattice and each sheet:

1. Lay the sheet flat in the plane of its largest surface and project the lattice direction into that plane. This is the **flow direction** of the sheet in this lattice.
2. Lay strips of equal width along the flow direction: 12 on the widest sheet, strips of about the same width on the others, at least 2.
3. Cut the centre line of each strip with the outlines. Each chord becomes one rectangle of the strip's width, put back onto the paper. A tapered or swept outline becomes a staircase of rectangles. A strip that crosses a joint has a kink there.

A sheet whose largest surface is tilted by more than the parting angle against the lattice direction carries no vortices in that lattice. Its strips lie across its longer side and feel only the plate model.

Paper that lies on a larger surface feels no air of its own. A strip or a vortex whose centre lies above or below a larger surface, at most 2 mm from it, is left out. The gap is thinner than the boundary layer, which is 1 to 3 mm thick on a paper plane (`5 · √(ν x / u)` for 5 to 20 cm of chord at 3 to 10 m/s, our calculation). Without this rule, two sheets that almost touch would each carry vortices, and the lattice would load them against each other without bound: in a test with random planes, two sheets that almost touched pushed against each other with 130 N at 26 m/s, on a plane of 2.6 g, and the plane gained energy. Two surfaces of the same area, such as the two sides of an open keel, both keep their vortices, so a mirror-symmetric plane stays symmetric.

### D22: Paper that goes on across a line is one surface

Decided 2026-12-10. Before, every flat piece of the folded plane was a surface with strips, an aspect ratio and a stall angle of its own. A corner bent up by any angle, even 0.2°, became such a piece: on the classic dart the lift at 3° of angle of attack changed by 8 % and the strips of the forward lattice went from 36 to 54 at the moment the corners were bent. A real sheet with a slight bend is one wing whose camber line has a kink.

The rule, for any two surfaces:

- **Joint.** Two surfaces are joined where an edge of one runs along the other for a stretch, along the line in which their planes cut each other, and closer than 1/24 of the size of the smaller surface. The two halves of a wing are joined across the thickness of the keel between them. Corners that only touch are not joined.
- **Turn.** The angle by which the paper turns at the joint: 0° for two halves in one plane, the bend angle for a bent corner, twice the dihedral for two wing halves, 90° for a keel or a winglet.
- **Sheet.** Surfaces joined with a turn of at most the parting angle form one sheet, also over several joints. The parting angle is a band from 20° to 40° ([D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way)). The lattice lays its strips on the sheet laid flat ([Strips](#strips)). Each panel of a strip takes the direction of the paper under it, so a bend is camber: a corner bent up pushes the trailing edge down, and the load changes in proportion to the bend angle.
- **How far the air follows a kink.** Air does not follow a sharp kink of any angle. A panel is turned away from the mean direction of its strip by its geometric angle `δ` at small angles and by `δ / (1 + (k / 16°)⁴)^¼` in general, with `k` the largest turn that the strip crosses. This is our fit to the lift that plain flaps add per degree, as a share of the value at small angles: 0.98 at 10°, 0.72 at 20°, 0.55 at 30°, 0.48 at 40° (Torenbeek 1982, as plotted by Olson, "Semi-Empirical Prediction of Aircraft Low-Speed Aerodynamic Characteristics", AIAA 2015, figure 3a, read from the figure; the fit gives 0.97, 0.74, 0.52, 0.40). The data are for airfoils of aircraft. We found none for bent paper: **unverified** for paper.
- **Aspect ratio, stall angle and plate coefficient** of a strip come from all the paper that continues its surface, over any number of joints: each further surface adds its extent and its area, weighted by the product of the cosines of the turns on the way to it ([Narrow surfaces](#narrow-surfaces)). The weight falls smoothly from 1 for paper in the same plane to 0 at a right angle.
- **Beyond the band** the two surfaces get strips of their own. A winglet or a keel at 90° stays a surface of its own. A test keeps both ends: surfaces at a right angle keep their own strips, surfaces at a small angle share theirs.

Three details keep a mirror-symmetric plane symmetric (the loads of the seven symmetric presets are symmetric to 3e-14 of the air force; `suzanne`, one layer of which lies a paper thickness beside its mirror image ([D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart)), to 5e-5):

- Surfaces lie in the middle of their stack of layers, so two joined surfaces can stand a paper thickness or two apart at the joint. This step is taken out when the sheet is laid flat.
- A sheet is laid flat in rounds. Each round lays the largest surfaces not yet laid, all of the same area at once, each about its joint with the surface that it continues best. Both halves of a symmetric plane are then laid in the same way.
- The slope of a panel is the mean direction of the paper under its centre line, weighted by length.

With this rule the lift of the unbent classic dart rose by 20 %: the two wing halves are one wing across the keel, where each half had ended in a free tip. A property test bends a sheet along any line, oblique ones included, and checks that force and torque change in proportion to the bend angle from the flat sheet on, in both directions. The lift by bend angle, before and after, is in the [archive](../archive/flight-model-rounds-2026-12-10.md#d22-the-lift-by-bend-angle).

Limits:

1. **A jump at 30°.** Closed by [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way), which spreads the sheet rule and the tilt rule over a band from 20° to 40°.
2. **Corners that cannot be laid flat.** Four surfaces that meet in a point, with bends between them, cannot all lie in one plane. Each surface is laid about one joint; the other joints then gape by a fraction of a millimetre, and the strips do not see that.
3. **The aspect ratio of an L-shaped sheet** is still extent squared over area, which fits a wing and is rough for an L.
4. **The added mass** is still computed per surface and steps when a corner is bent: by up to 12 % of its largest entry for a force and 28 % for a torque, measured on the presets ([Added mass](#added-mass)).
5. **The load per surface** that the interface can show credits a whole strip to the surface with the longest piece of it.

**A joint across a pile.** The search for joints reaches 1 mm or a twenty-fourth of the root of the smaller area, and at least as far as the highest pile of the plane is thick, `(largest stack rank + 1) × thickness`. So a step of a paper thickness or two at a joint does not part two surfaces. Why, with the numbers of The Champ: [archive](../archive/flight-model-rounds-2026-12-10.md#d22-a-joint-across-a-pile).

### D55: The parting angle is a band, and an end of the paper follows a steep edge part of the way

Decided 2026-12-10. The loads of the stiff model jumped where a shaping slider passed one angle. On the classic dart the lift at 7 m/s and 5° rose by 13 % between 74° and 76° of the hinge slider, and the trim moved from 4.8° to 5.3°, the glide from 8.1 m/s and a ratio of 2.0 to 7.2 m/s and 2.4 (before this decision). A scan of every slider of every preset in steps of 1° found 252 such steps. Three rules caused them:

1. **The sheet rule of [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface).** Two wing halves that turn by 30° against each other (hinge slider at 75° or 105°) became two sheets. Of the 13 %, about 9 % come from the split itself: each half then ends in a free tip at the keel. The rest comes from the strips, which went from 19 to 36.
2. **The tilt rule** of [Strips](#strips). A sheet tilted by more than 30° against the lattice direction lost its vortices. Bent corners at about 32° to 39° flipped between carrying vortices and not: `the_stable` lost 241 % of its lift between bends of 32° and 31° down.
3. **The edge walk.** Where a strip edge ends is found on four lines between its centre line and its edge ([model, section 5](model.md#5-attached-flow-the-vortex-lattice)). An end that moved as an edge swept by more than 80° was a step and was dropped, and paper that stopped on the last line was a step too. The last line lay 5 µm inside the strip edge, and the seam between two members of a sheet, a gap of 5 to 100 µm left by laying them flat, lay on it. As one wing of the dart moved past 78° the line fell into the seam or onto the paper beyond it by turns, and the pitch moment jumped by a third of its range.

None of the three is in the air. Air does not stop following a kink at one angle: the lift that a plain flap adds per degree falls steadily, from 0.98 of its small-angle value at 10° to 0.48 at 40° (the flap data of [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface)), and the model already has that in `KINK_FOLLOWED`. A vortex-lattice program such as AVL builds a bent wing as one sheet of vortices through sections placed in space, with no angle at which it cuts the wing in two ([AVL User Primer](https://web.mit.edu/drela/Public/web/avl/AVL_User_Primer.pdf); we read no statement of the primer for or against a limit). A parametric vortex-lattice study of winglets finds their effect growing steadily with the cant angle ([NASA, 1977](https://ntrs.nasa.gov/api/citations/19770026168/downloads/19770026168.pdf), read in a search summary, not opened). We found no source for a change at 30°.

The rule:

- **One parting angle, spread over a band.** One angle `θ` decides both rules: a joint that turns by at most `θ` joins, and a sheet tilted by at most `θ` carries vortices. `θ` is not one number. Each lattice is the mean of the lattices for all `θ` from 20° to 40° (`PARTING`), weighted by the smooth step `3t² − 2t³` ([model, formula 3a](model.md#3-from-panels-to-surfaces-sheets-lattices-and-strips)). The turns and tilts in the band cut it into pieces with one lattice each; the strips of a piece carry its weight as a share of every load. A joint that passes through the band moves its weight from one lattice to the other over 20°, ten steps of the hinge slider.
- **An end follows a steep edge part of the way.** Up to a sweep of 80° the end of a strip follows the outline as before; from 82° on the move is a step; between, it follows a share that falls smoothly (`STEEPEST_EDGE`). The edges of the presets are swept by at most 79.2° or by at least 82.0°, so they keep their ends.
- **A seam is not a stop.** The last line of the walk lies 1 % of half a strip width inside the edge (`EDGE_INSET`, 0.1 % before). Where it still finds no paper and the gap is narrower than the reach of a joint, it takes the paper at the near side of the gap.

Why a band, and why this one. A smooth weight between "one sheet" and "two sheets" keeps both ends of [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface): at 0° to 20° nothing changed, and from 40° on two surfaces keep their own strips. One lattice whose geometry follows the angle would need a model of how far the split side vortex of a kink reaches, for which we found no data. 30° stays in the middle. The width is our choice: the two lattices on either side differ by a tenth of the lift of a wing and much more for a flap, and 20° spread that over ten slider steps. As they are folded, the presets have no turn and no tilt of the forward lattice in the band (their turns lie at 0° to 20° and from 80° on), so their glides stay as they were, but for the inset (table below).

The steps of the lift before and after this decision are in the [archive](../archive/flight-model-rounds-2026-12-10.md#d55-the-scan-before-and-after).

The changes after are the slope of the blend: the loads still change by up to 15 % of their range per degree inside the band, without a step. A test scans every slider of every preset in whole degrees, hinges from 25° to 125° and bends over their whole range, and holds each of lift, drag, pitch moment and roll moment per sideslip to at most 0.2 of its largest value on the slider per degree (`every_slider_of_every_preset_moves_the_loads_without_a_jump` in `tests/shaping.rs`). Largest steps: 0.10, 0.07, 0.15, 0.10 (measured 2026-12-10, not rerun). 0.2 lies above the steepest smooth change and below every jump the scan found.


Cost. Each turn or tilt in the band adds a lattice to the mean. The presets cost what they did (496 000 to 912 000 strip loads per second of flight); `dart_elevators_unequal`, with one elevator bent up 30°, costs 1 208 000, and the bound of the test rose from 1 to 1.25 million.

Limits:

1. **Paper that covers paper still switches.** A strip or vortex within 2 mm under a larger surface is left out (`COVER`), at one distance. Where a wing closes onto the keel, the root strip drops out at once: the lift of the dart falls by 14 % and its pitch moment by half between 137° and 138° of the hinge slider, `the_basic` between 126° and 127°, and from about 150° on the presets step several times. The property test therefore ends at 125°. A graded cover needs the strips in the circulation solve to fade out as well, a second blend like the one above; open.
2. **Small steps of the pitch moment while the wings lie almost flat.** Below 25° on the hinge slider the pitch moment of some presets changes by up to a quarter of its range per degree, at a few hundredths of a millinewton metre. The scan found no rule of the forward lattice that switches there; open.
3. **The blend keeps the split side.** Between 20° and 40° part of the weight lies on two sheets with free tips at the joint. That lowers the lift of a wing with a strong dihedral, as the sheet rule did above 30°. Whether a kink of 35° should already let the air escape at the root is not known; we found no measurement.
4. **A keel that joins a wing in a T.** From about 20° to 40° of the hinge slider the keel turns by 30° against the wing and joins its sheet in part of the band. Laid flat, a T cannot lie in one plane without overlap; the lattice of that piece is unsound, and the blend only fades it in.

### The air at a strip

For the middle `r` of a strip's chord (body frame):

```text
u   = −R(q)ᵀ · v − ω × r                   air velocity relative to the strip (no wind)
u_n = u · n                               part along the surface normal
u_t = u − u_n · n                         part in the plane
α   = atan2(|u_n|, |u_t|)                 angle of attack, 0° … 90°
```

Because `u` contains `ω × r`, a rotating plane feels a different air velocity at each strip. Damping of roll and yaw results from this without extra terms.

## D11: Normal force with a moving centre of pressure

Changed 2026-12-09. The force on a strip is a blend of two models: attached flow from the vortex lattice, separated flow from a plate model. Friction is added.

```text
F_strip = f · F_attached + (1 − f) · F_separated + F_friction
```

The air force on a sharp-edged plate acts along its normal, because a sharp edge carries no suction. Lift is the normal force times `cos α`, and the drag caused by lift is the normal force times `sin α`. The model therefore needs no separate formula for induced drag. This holds for both parts.

### Attached flow: the vortex lattice

Each strip is divided into 4 panels along its chord. Each panel carries a **horseshoe vortex**: a bound piece that joins the quarter-chord points of the panel on the two edge lines of the strip, two legs along the edges of the strip back to the trailing edge of the paper on each line, and from there two straight lines to infinity, away from the lattice direction. Where the outline of the paper runs on from the centre line of a strip to its edge line without a step, the quarter points and the trailing ends are taken on the edge line: the bound pieces of a swept wing are swept, and the legs end at its trailing edge. At a step in the outline, such as the body beside a wing, the strip keeps the ends of its centre line ([D28](#d28-the-sideways-derivatives-checked-on-plain-wings)). The **control point** of a panel lies on the strip's centre line at three quarters of the panel's chord.

The strengths `Γ` of the vortices follow from one condition per control point: no air flows through the paper.

```text
Σ_j  A_ij · Γ_j = −n_i · (air − ω × r_i)
```

`A_ij` is the velocity along the normal `n_i` that vortex `j` of unit strength induces at control point `i` (Biot–Savart law). `air` is the air velocity at the centre of mass in the body frame. The right-hand side is linear in the six numbers of the motion, `air` and `ω`. The system is therefore solved once, when the plane is built, for six right-hand sides. After that each `Γ` is a row of six numbers times the motion.

The force on a piece `l` of a vortex in the air stream `u = air − ω × r` is `ρ Γ u × l` (Kutta–Joukowski). We keep the part along the normal:

```text
F = ρ · Γ · u · (l × n)          along n, acting at the middle of the piece
```

Only the pieces on the paper carry force: the bound piece and the two legs. The legs carry force when the air comes from the side, and this is where the roll of a flat wing in sideslip comes from. A leg carries half of that force ([D28](#d28-the-sideways-derivatives-checked-on-plain-wings)). `Γ` and `u` are both linear in the motion, so the force on a strip is a quadratic function of the motion with fixed coefficients. Each strip stores these coefficients. The cost per time step grows with the number of strips only, not with the number of panels along the chord.

Details that matter on folded shapes:

- **Free ends.** At an end of a surface where no other surface continues the paper, the lattice ends a quarter of a strip width before the edge (Hough's rule, quoted by Mason). With it the lift converges with few strips. A vortex strip is therefore narrower than a plate-model strip of the same sheet: its width is `extent / (count + 0.25 per free end)`, that of the plate model `extent / count`. At a joint, for example between wing and keel, the lattice runs to the edge: with the inset at a joint, the lift slope of a wing made of two joined halves came out 26 to 30 % low in our prototype.
- **Vortex core.** A control point of one surface can lie on a vortex line of another. The velocity next to a line has no bound, so a vortex seen from another surface gets a core radius of 0.1 strip widths. Within one surface no control point lies on a line, and a core would only distort the result. AVL does the same.
- **Pivot floor.** The matrix is solved by Gaussian elimination with row pivoting. A pivot smaller than 1e-10 of the largest entry is raised to that value, so the result stays finite for any geometry.

Convergence study (our calculation). The lift slope `K_p` per radian, for the number of strips across the span, with 4 panels along the chord. "Converged" is the value that finer lattices of the same layout approach, from a prototype of the lattice.

| Wing | 8 strips | 12 strips | Converged |
|---|---|---|---|
| Rectangle, `AR` 0.5 | 0.770 | 0.771 | 0.773 |
| Rectangle, `AR` 1 | 1.452 | 1.455 | 1.459 |
| Rectangle, `AR` 2 | 2.460 | 2.466 | 2.472 |
| Rectangle, `AR` 6 | 4.171 | 4.193 | 4.21 |
| Delta, `AR` 1 | 1.356 | 1.332 | 1.31 |
| Delta, `AR` 2 | 2.299 | 2.257 | 2.22 |

With 12 strips the rectangles are within 0.4 % and the deltas within 2 % of the converged values. The staircase of a delta wing converges more slowly than a rectangle. The delta rows are from the lattice before [D28](#d28-the-sideways-derivatives-checked-on-plain-wings), whose bound pieces lay across the strips; with the swept bound pieces 12 strips give 1.288 and 2.195, and we did not repeat the study. With 4 panels along the chord, a wing that pitches about its mid-chord line feels almost no pitching moment from the pitching, as thin-airfoil theory demands: 5 % of the moment that the same lift would give at the quarter chord. The number of panels along the chord does not change the cost per time step.

What the lattice reproduces, as unit tests of `paper-flight` (`lattice/mod.rs`):

| Effect | Lattice | Reference |
|---|---|---|
| Lift slope of rectangular wings, `AR` 0.5, 1, 2 | 0.771, 1.455, 2.466 | measured at 0°: 0.73, 1.59, 2.91 (Torres and Mueller, [note 06](../research/06-aerodynamic-data.md)); their fitted factor `K_p` is 0.831, 1.59, 2.59 ([research 14](../research/14-dart-aerodynamics.md)); Helmbold 0.773, 1.483, 2.603 |
| Lift slope of delta wings, `AR` 0.5, 1, 1.5, 2, 3 | 0.728, 1.288, 1.778, 2.195, 2.855 | 0.85, 1.35, 1.9, 2.25, 2.85, read from Polhamus' chart of `K_p` (reading error about 0.05) |
| Roll moment per sideslip and lift of a flat rectangular wing, `C_lβ / C_L`, `AR` 1 and 2 | −0.38, −0.19 at 2° (−0.35, −0.18 at 5°) | −0.375, −0.188 (Linehan and Mohseni 2019, who measured −0.37 at `AR` 1); classic theory has twice that. See [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) |
| Lift of a wing of `AR` 20 that pitches about its mid-chord line | 0.0447 | thin-airfoil theory 0.0471; the lattice gives the same wing held at the equivalent angle the same lift within 1 % |
| Wing that flies backwards | same lift as forwards | symmetry |

The fitted factors `K_p` lie 5 to 9 % above the lattice for `AR` 0.5 to 2. The lattice gives the value of linear theory; the measured fit contains part of the vortex lift, see [Narrow surfaces](#narrow-surfaces).

Sources for the method: Mason, "Applied Computational Aerodynamics", chapter 6 (horseshoe vortex formulas 6-42 and 6-48, the quarter and three-quarter chord rule, Hough's inset, the suction analogy), and the AVL user primer (trailing legs along `x`, limits for angles and rates, core only across surfaces, spacing rules). We opened and read both. We did not find a free copy of Katz and Plotkin, and we did not open NASA SP-405 or Lamar's TR R-428; statements about them would be **unverified** and we make none.

### Separated flow: the plate model

A stalled strip is a flat plate with a wake. Its normal force follows Lindenburg's fit, as quoted in [note 06](../research/06-aerodynamic-data.md):

```text
N_sep = ½ ρ · C_90 · A · |u|² · sin α / (0.56 + 0.44 · sin α)          in the direction of u_n
C_90  = 1.11 + 0.02 · (AR + 1/AR)          at most 2.0
```

`C_90` is the force coefficient of a plate held across the flow (ESDU, note 06): 1.15 to 1.21 for aspect ratios 1 to 5. Changed 2026-12-09: before, 1.9 for every plate, which is the value of a plate without ends. For an outline that is not a rectangle, `AR + 1/AR` is taken as `(a² + b²) / area` of the surface, with `a` and `b` its extents along its two axes.

The force acts ahead of mid-chord, toward the edge that meets the air:

```text
0.2 · (1 − α / 90°)          chords ahead of mid-chord
```

This is the centre of pressure that Li et al. (2022) measured on plates from stall to 90°. Lindenburg gives a fit of his own, `(1 − a) · (0.175 + 0.13 · (1 − a))` with `a = α / 90°`, made for 45° to 90°. In that range the two agree within 0.02 chords. Below 45° Lindenburg's fit is an extrapolation and lies up to 0.06 chords further forward than the measurements of Li et al. and of Su et al. (note 06). With it, a plate balanced at 0.17 chords ahead of mid-chord has a second, stalled trim at 31° that the measured curve does not have. We use the measured line.

A strip that turns about its span axis at the rate `ω_s` feels two more loads (Andersen, Pesavento and Wang 2005; Pomerenk and Ristroph 2025 as quoted in note 06):

```text
Γ_R    = ½ · C_R · s · c² · ω_s                circulation from turning, per span
s      = AR / (2 + √(AR² + 4))                 share that a finite span keeps
F_R    = ρ · Γ_R · width · (u × ŝ)             rotational lift, acts at mid-chord
τ_drag = −ρ · C_90 · c⁴ · ω_s · |ω_s| / 64     per span, about ŝ
```

`ŝ` is the span axis of the strip and `c` its chord. `C_R = 1.1` is the value Pomerenk and Ristroph fitted; Andersen et al. found 1.0 to 1.4 (their table 4). The rotational lift is perpendicular to the air stream at mid-chord and does no work.

Changed 2026-12-09: the **span factor** `s` is new. Both fits of `C_R` are for plates in plane flow: Andersen's plates fall between walls. On a surface with ends, vortices leave the ends and lower the circulation. `s` is Helmbold's lift slope over the `2π` of plane flow ([note 06](../research/06-aerodynamic-data.md), verified there), with `AR` the square of the surface's extent along `ŝ` over its area: 0.24 for a square, 0.54 at `AR` 3, 1 without ends. We use the factor of the lift slope because the cause is the same: the flow through the surface, from an angle of attack or from turning, sets the circulation, and the vortices from the ends reduce it. The lattice has the same factor built in. This is our reasoning; we found no measurement of `C_R` on plates with ends. Before, `C_R` acted in full on every surface, and a rocking sheet was carried by a force that costs no energy: an A4 sheet with two folded strips, thrown at 5 m/s from 1.8 m, was still in the air after 15 s. `½ ρ C_R c² · width` of that sheet is 7.95 g against a mass of 4.99 g; with `s = 0.21` (its aspect ratio is 0.89) it is 1.7 g, and the sheet lands after 2.7 s. We also tried flat sheets up to 0.42 m × 0.59 m at 60 g/m², thrown from 30 m at 5 to 15 m/s: none sinks more slowly than 0.67 m/s. A drag for the rotational lift, which we had planned as a second step, was therefore not needed. Because it acts at mid-chord, it gives a torque about a centre of mass that lies elsewhere. `τ_drag` is the plate drag `½ ρ C_90 |ω_s x| ω_s x` of each point at the distance `x` from mid-chord, times `x`, summed over the chord (Andersen et al., their equation 6.11). We opened Andersen et al. and checked the terms there.

The attached part needs no extra term for turning: the lattice takes the air velocity at the three-quarter chord points, which is how thin-airfoil theory gets the lift of a pitching plate. In the notation above the lattice gives `C_R = π/2` times a factor for the finite span. The other half of Munk's value `π` belongs to the added mass.

### The blend

```text
f(θ) = ½ · [1 − tanh((θ − α_s) / δ)]          1 = attached flow, 0 = separated flow
θ    = the largest of three angles
α_s  = the stall angle of the surface, larger for a surface with ends (see "Narrow surfaces" and D29)
```

1. The angle of attack `α` at mid-chord.
2. The angle at which the air meets the edge of the strip that turns against it: `atan2(|u_n| + ½ c |ω_s|, |u_t|)`. The lattice assumes a steady wake. That holds only while the plane turns slowly, with `ω c / 2u` far below 1; AVL names 0.03 as the limit for good accuracy. A plate that tumbles sheds its flow at the edges.
3. The angle at which a plate in plane flow would carry the load that the lattice puts on the strip: `asin(|N_att| / (π ρ |u|² A))`, from `C_N = 2π sin α`. On a single wing in a steady glide this stays below `α`, because a finite span lowers the load. It is larger where other surfaces close by load a strip far beyond what its own angle explains. Such a load is an artefact of the linear lattice, and the strip is counted as stalled.

In a steady glide the first angle decides. Changed 2026-12-09: the second and third angle are new.

**All air loads together never put energy into the motion.** The air around a plane at rest has no energy to give, so the air loads together must take energy out of the motion or do no work. The loads of the lattice do not always: the vortex force of a panel acts at its quarter chord and follows the flow at its three-quarter chord, the wake lies fixed in the plane of each strip, and the blend keeps the load of one strip while it drops that of another. On a sheet with parts at an angle that tumbles and spins at once, the attached loads can push the motion along. A single flat plate did not gain energy in a random search. The model adds up the power `F · v + τ · ω` of two groups of loads over the whole plane: the attached loads, and all other loads (plate force, friction, turning drag, rotational lift). A group that takes energy out is never changed. A group that puts energy in is multiplied by `min(1, 0.98 · L / P)`, with `P` its power and `L` the power that the other group takes out (zero if that group puts energy in as well). In a glide both groups take energy out and nothing is scaled.

The factor depends on the two sums only. It is continuous, and it leaves 1 where the two powers begin to add up to less than a loss of 2 % of `L`. No load is switched by its own sign. A rule that scales each strip that puts energy in would act far too often: tried on 2026-12-09, it acted in 52 of the 264 corpus flights although the energy would rise in only 4, and a strip changed sides when its power changed sign.

Three tests hold the rule: `paired_flaps_open_together` thrown at 5 m/s and released 3° off gains no energy (without the guard it gains 3.3e-4 of its kinetic energy in one step); along a path of motions that crosses the onset of the guard the load has no step (between neighbours of 3000 steps it changes by at most 8.6e-4 of the load, half as much as at twice the distance); and the factor itself for given powers. The 2 % are needed because the powers are balanced at the start of a step and the integration over the step adds an error: with 0 %, 11 of 6000 random throws gained up to 2.5e-8 of their kinetic energy in a step.

<a id="how-often-the-guard-acts"></a>**How often the guard acts.** `Simulation::energy_guard` counts the steps in which the guard acts and the smallest share of a group of loads it keeps, as `strips` for the two groups of strip loads and as `turning` for the force of the turning air ([Added mass](#the-guard-on-the-force-of-the-turning-air), which holds the counts of `turning`). On the strip loads the guard acts in 2 of the 270 corpus flights, both of `guides_and_folds_along_creases` (15 m/s thrown cleanly, 10 m/s released 3° off), a plane that turns over in pitch and flies tail first. It acts in 0.69 % and 1.56 % of their steps and keeps at least 0.32 of a group (measured 2026-12-12; on 2026-12-10 it was 3 flights and 0.26). `KNOWN_GUARDED` in `tests/corpus_flights.rs` lists the flights with a bound on the share of steps each, and `LEAST_KEPT` requires that the guard keeps at least 0.2 of a group in every flight (`the_guard_on_the_power_of_the_air_loads_acts_rarely_and_lightly`). This paragraph is the one place for the counts of `strips`. The counts before [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) are in the [archive](../archive/flight-model-rounds-2026-12-10.md#d11-the-guard-before-d30).

### Which part of the centre of pressure is geometry, which is measurement

The lattice puts the attached force of a strip near its quarter chord, and it moves the centre of pressure of the whole plane with the planform: sweep, taper, a keel and a tail all shift it. That part is geometry.

A real thin plate does not keep its centre of pressure at the quarter chord. As the angle of attack grows toward stall, a separation bubble forms behind the sharp leading edge and the centre moves back. This is a viscous effect that no lattice contains. We add it as a named correction from measurement: the attached force of each strip is moved back along the chord by

```text
min(3.5 · α², 0.5)          chords, α in radians
```

after Li et al. (2022), whose fit for the attached range is `0.3 − 3.5 · α²` chords ahead of mid-chord. We keep the slope and drop the constant, because the lattice already sets the position at small angles. The moving centre is what makes a flat plate stable in pitch, so this correction decides where a flat glider trims.

### D23: On a narrow surface the centre of pressure moves back later

Decided 2026-12-10; the factor is the ratio of the stall angles of [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide). The shift of the last section is a fit to a plate in two-dimensional flow, which stalls near 14°. A narrow surface stalls later ([Narrow surfaces](#narrow-surfaces)): at 35° for an aspect ratio of 0.5. With the full shift at the same angles its attached force stood half a chord behind the place the lattice gives it at 20°. Measured plates show no such move. The shift therefore scales the angle of attack by the ratio of the stall angle of a plate without ends, `α_s`, to the stall angle of the strip's sheet, `α_s(AR)`. In the code `FiniteSpan::stalls_later` (`lattice/span.rs`) is `α_s(AR) − α_s`, and `aero/strip.rs` computes `α · α_s / (α_s + stalls_later)`:

```text
min(3.5 · (α · α_s / α_s(AR))², 0.5)          chords, α in radians
```

A narrow surface reaches each stage of its approach to the stall as much later as it stalls later. The rule names no kind of plane and adds no number.

The centre of pressure behind the leading edge, as a share of the chord (of the root chord for the delta). "Model" is the model with [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) and [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), from `cargo test --release -p paper-flight --test trim -- --ignored --nocapture --exact plates` (measured 2026-12-10, not rerun); the last column is the model without any shift. The same table with the model before [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) and with [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) alone is in the [archive](../archive/flight-model-rounds-2026-12-10.md#d23-the-centre-of-pressure-before-and-after).

| Plate | Angle | Measured | Model | No shift |
|---|---|---|---|---|
| Rectangle, aspect ratio 1 | 5° | 0.20 (Wadlin) | 0.23 | 0.23 |
| | 10° | 0.25 (Wadlin), 0.21 (Lamar) | 0.28 | 0.26 |
| | 15° | 0.29 (Wadlin), 0.25 (Lamar) | 0.32 | 0.29 |
| | 20° | 0.33 (Wadlin), 0.29 (Lamar) | 0.35 | 0.32 |
| | 25° | 0.32 (Lamar) | 0.39 | 0.34 |
| Rectangle, aspect ratio 0.25 | 5° | 0.24 (Wadlin) | 0.26 | 0.26 |
| | 10° | 0.32 (Wadlin), 0.27 to 0.30 (Lamar, 0.2 to 0.4) | 0.33 | 0.33 |
| | 20° | 0.36 (Wadlin), 0.30 to 0.33 (Lamar) | 0.41 | 0.39 |
| Delta, aspect ratio 1, sharp edges | 2° to 20° | 0.61 falling to 0.58 (Snyder and Lamar) | 0.61 rising to 0.66 | 0.62 rising to 0.64 |

Sources, read 2026-12-10: Wadlin et al., NACA Report 1246 (1955), Figure 23; Lamar, NASA TR R-428 (1974), Figure 17(d); Snyder and Lamar, NASA TN D-6994 (1972). The values are read off their figures to about 0.01. For wide plates Ananda et al. (2015, aspect ratios 2 to 5, Reynolds number 10⁵) find the centre at 0.20 to 0.27 of the chord before the stall and moving to mid-chord up to the greatest lift, which is what the shift of Li et al. says for a wide plate.

What remains: the model's centre lies 0.02 to 0.07 chords behind the measured one at aspect ratio 1, and most of that is not the shift ([D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)). No shift at all would fit these plates to 0.03. We keep the shift all the same: wide plates need it (Li et al., Ananda et al.), and we have no source for an aspect ratio below which it ends. Scaling it with the stall angle uses a number the model has already.

What it does for folded planes: the lift of a plane at a higher angle of attack acts further forward than with the full shift. With the full shift, the further the angle rose, the further back the lift moved and pushed the nose down again, so the presets balanced at 1° to 5° however their trailing edges were bent, and flew as darts. With [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) a bend of the trailing edge that a hand can make sets the angle ([The trim of the presets](#the-trim-of-the-presets)).

### Friction

```text
F_friction = ½ ρ · |u| · C_f · A · u_t
C_f        = 2 × 1.328 / √Re + extra
```

`C_f` is the skin friction of both sides of the strip in laminar flow (Blasius, verified in note 06), with the Reynolds number of the strip's chord, plus a constant. The constant is 0.008: thin plates measured at Re 8e4 have a smallest drag coefficient of 0.0175, and the laminar formula gives 0.0094 there (note 06). The difference comes from blunt edges and from flow that is not laminar everywhere.

The friction is written with `|u| · u_t`, not with `|u|² · u_t / |u_t|`. Both agree in a glide, where the air moves almost along the surface. Only the first goes to zero as the in-plane flow vanishes.

### Narrow surfaces

Added 2026-12-09. Before, every surface stalled at 14° and carried no vortex lift. Both are right for a wing that is wider than its chord. The wings of most folded planes are narrower: aspect ratios of 0.6 to 1.2 for the eight presets.

**Aspect ratio of a surface.** `AR = b² / A`, with `b` the extent of the surface across the flow direction of the lattice and `A` its area. A surface that goes on beyond an end in nearly the same plane makes a wider wing: the two halves of a wing with dihedral, or two halves with a keel between them. The model adds the extent and the area of such a neighbour, weighted by the cosine of the angle by which the paper turns at the joint, and by zero if it turns by more than 90°. Since 2026-12-10 this goes on over any number of joints, with the product of the cosines on the way ([D22](#d22-paper-that-goes-on-across-a-line-is-one-surface)). Two halves in one plane then get the aspect ratio of the whole wing, a keel or a winglet at a right angle adds nothing, and the value changes smoothly with the dihedral. Which surfaces are joined is decided once per plane by the joint rule of [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface). No rule names a wing or a keel.

Three things follow from `AR`:

| What | Rule | Source |
|---|---|---|
| Stall angle | Since [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide): `α_s + t(AR) − 5°`, with `t` from the table below, a straight line between the rows. `t` is the angle up to which the flow stays attached, and the middle of the blend lies 9° above it. Until [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide): `α_s · t(AR) / 14°`, which took `t` for the middle of the blend | Torres and Mueller (2004), thin rectangular plates at Re 7e4 to 1e5; values read from their figure 6 by Ortiz et al. (2015); [note 06](../research/06-aerodynamic-data.md). Second-hand: we did not open Torres and Mueller |
| Vortex lift of the side edges | an extra normal force `½ ρ K_v A u_n |u_n|`, which is `C_N = K_v sin² α`, with `K_v = π` up to `AR` 2 and `2π / AR` beyond; it acts at mid-chord of each strip and is part of the attached load | Torres and Mueller fitted their plates of `AR` 0.5 to 2 with the constant π (note 06). A free-wake lattice with wakes from the side edges gives the same from the geometry alone ([note 11](../research/11-flow-solvers.md), section 4). Larson's `π / (1 + AR/2)`, which we used first, lies 6 % to 20 % below the measured fit. Beyond `AR` 2 there is no measurement: the force of each side edge stays what it is at `AR` 2 (our assumption) |
| Share of the rotational lift | `s = AR / (2 + √(AR² + 4))`, as before, now with the same `AR` | Helmbold |

| `AR` | up to 0.5 | 0.75 | 1.0 | 1.25 | 1.5 | 1.75 | 2 | beyond 2 |
|---|---|---|---|---|---|---|---|---|
| `t`, attached up to | 35° | 33° | 28° | 20° | 15° | 14° | 13° | `5° + 8° · 2 / AR` (our assumption) |
| Middle of the blend, `α_s(AR)` | 44° | 42° | 37° | 29° | 24° | 23° | 22° | 18° at `AR` 4, 14° without ends |

The width of the transition `δ` stays 6°; we found no measurement of how it changes with `AR`.

**Compared with measurements.** [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) compares the plates of the model with measured ones up to their greatest lift. The comparison of 2026-12-09 against the fit of Torres and Mueller and the free-wake lattice of note 11, and what these rules changed for the presets then, are in the [archive](../archive/flight-model-rounds-2026-12-10.md#narrow-surfaces-compared-with-measurements-before-d28-and-d29).

**No separate rule for swept leading edges.** Polhamus' suction analogy gives a delta wing `K_v` of 3.14 to 3.45 at any aspect ratio below 4 (NASA TN D-3767, 1966). That is the π of the side-edge rule within 10 %, so one constant serves both edges, and the model does not need to decide which folded edge is a side edge and which a swept leading edge. Note 11 proposes a constant per free edge from the suction of the lattice; a coarse lattice gives that suction unreliably (Mason), and the table above does not ask for it. What stays open: the wide dart with its keel and its layers still has less lift than Ng et al. measured, see the row in [D13](#d13-validation-before-tuning), and a wing wider than `AR` 2 with swept edges gets less vortex lift here than Polhamus gives it.

### Parameters

| Parameter | Meaning | Value | Origin |
|---|---|---|---|
| `α_s` | middle of the change from attached to separated flow on a surface without ends; a surface with ends keeps its flow attached longer, see [Narrow surfaces](#narrow-surfaces) and [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) | 14° | Li et al.; Torres and Mueller for the change with `AR` |
| `δ` | width of the transition | 6° | Li et al. |
| `C_R` | rotational lift in separated plane flow; a surface with ends keeps the share `s` of it | 1.1 | Pomerenk and Ristroph; Andersen et al. 1.0 to 1.4; `s` from Helmbold's lift slope |
| centre shift | rearward move of the attached force | 3.5 chords per rad² | Li et al. |
| extra friction | constant added to the laminar friction | 0.008 | plates at Re 8e4, note 06 |
| `C_90` | plate across the flow | from the shape, 1.15 to 2.0 | ESDU, note 06 |
| lattice | 12 strips across the widest sheet (`STRIPS_ACROSS`), 4 panels along (`PANELS_ALONG`), inset 0.25 strip widths at a free end (`TIP_INSET`), core 0.1 (`CORE`), cover 2 mm (`COVER`) | fixed | convergence study and sources above |
| leg share | share of the vortex force that a leg carries: 0.5 (`LEG_SHARE`) | fixed | Linehan and Mohseni, [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) |
| kink followed | largest angle by which the air turns at a kink: 16° (`KINK_FOLLOWED`) | fixed | fit to flap data, [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface) |
| parting angle | band 20° to 40° (`PARTING`): largest turn inside one sheet and largest tilt of a lifting sheet; each lattice is the mean over the band | fixed | our choice, [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) |
| steepest edge | band 80° to 82° (`STEEPEST_EDGE`): sweep up to which a strip end follows an edge, and from which it is a step | fixed | our choice, [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) |
| edge walk | 4 lines (`EDGE_STEPS`), the last 0.01 of half a strip width inside the edge (`EDGE_INSET`) | fixed | our choice, [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) |

The first five are fields of `AeroParams`. The others are constants of the crate.

## Yaw and roll

The sideways behaviour comes out of the lattice and the plate model. There is no yaw damper and no term for dihedral.

- **Dihedral.** Each wing half has its own normal. In sideslip the half that leads meets the air at a larger angle. A plane with dihedral and a fin, released with 5° of bank, rolls back: a dart with fins and 8° of dihedral is level within 0.05° after 2.5 s, a plane with a tail and 8° of dihedral within 0.6° after 4 s.
- **Flat wing in sideslip.** The legs of the horseshoe vortices carry force when the air comes from the side. A flat rectangular wing rolls away from the wind with `C_lβ / C_L` of −0.38 at `AR` 1 and 2° of angle of attack (−0.35 at 5°); Linehan and Mohseni (2019) measured −0.37 on a thin plate. Until [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) the legs carried their full force and the model had −0.83, the value of classic theory, twice the measured one.
- **Fin.** A surface behind the centre of mass that stands across the sideslip turns the nose into the wind. A dart with two fins near the wing tips, released with a yaw offset of 3°, loses its sideslip at 5, 15 and 35 m/s (at most 0.02° after 2 s) and lands on the centre line.

**The keel decides whether a dart is stable in yaw.** A keel is a slender surface, so the side force on it acts near a quarter of its length when its depth is constant, and further back when it deepens to the tail. The centre of mass of a dart lies at 52 to 54 % of the length.

- **The classic dart** (the dart of the fixtures and the preset since 2026-12-09, folded as Fold'N Fly publishes it) has a keel that is a triangle: nothing at the nose, 58 mm deep at the tail. At 15 m/s with 3° of sideslip and no angle of attack the side force on the keel is 0.069 N and acts 2.6 cm behind the centre of mass. The torque of +1.8e-3 N·m turns the nose into the wind. Released with a yaw offset of 3° at 5, 15 and 35 m/s, the dart loses its sideslip within half a second (below 0.2° after that). Thrown exactly straight it lands within 0.4 mm of the centre line at 5, 15 and 35 m/s.
- **A dart with a keel of constant depth** (wing folds parallel to the centre fold, as in the fixture and the preset before 2026-12-09, and in the hand-made dart of the tests) is unstable in yaw. With the same flow the side force is 0.020 N and acts 5.0 cm ahead of the centre of mass. The torque of −0.90e-3 N·m turns the nose further away from the wind. The size of the force fits slender-wing theory with the wing as an end plate (our calculation). Nothing on a flat dart acts against it at a small angle of attack: the roll due to sideslip helps only in proportion to the angle of attack, which is below 1° in a fast throw. Released with a yaw offset of 3° at 15 m/s, this dart reaches 13° of sideslip and 46° of bank within a quarter of a second, and 8° of dihedral do not prevent it (14° and 70°). Before the rules for [narrow surfaces](#narrow-surfaces) its wing stalled on the way and the sideslip reached 45°. Two fins near the wing tips do: with them it lands within 0.1 mm of the centre line at all three speeds.

**A better flow solver does not change this.** Note 11 computed a flat delta wing of 0.28 m × 0.16 m with a keel 25 mm deep at 15 m/s with a free-wake lattice that sheds a wake along the bottom edge of the keel. Side force and where it acts, as a share of the length behind the nose:

| Sideslip | Model before 2026-12-09 | Model now | Free-wake lattice |
|---|---|---|---|
| 3° | 0.017 N at 0.30 | 0.023 N at 0.37 | 0.030 N at 0.19 (not converged) |
| 5° | 0.032 N at 0.32 | 0.046 N at 0.41 | 0.077 N at 0.36 |
| 10° | 0.109 N at 0.38 | 0.132 N at 0.48 | 0.175 N at 0.38 |
| 20° | 0.530 N at 0.42 | 0.416 N at 0.56 | 0.436 N at 0.45 |

The model now has three quarters of the free-wake force at 3° and 10° and puts it 0.05 to 0.10 of the length further back from 5° on, because its vortex force acts at mid-chord of each strip. In both, the force acts ahead of the centre of mass (54 % of the length) at small angles. The cure for a dart that swings out is the shape of its keel, not the solver. These numbers are computed, not measured.

**A keel of constant depth.** A search on 2026-12-10, before [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) and [D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag), found three things. Where the side force on such a keel acts agrees with measurements. The shape of the keel decides the yaw stiffness: a keel that deepens toward the tail is stable in yaw, one of constant depth is not. And it found no force that the model lacks for such a keel and that a source supports, so the model was not changed. The account, with its numbers from before [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later), is in the [archive](../archive/flight-model-rounds-2026-12-10.md#yaw-and-roll-a-keel-of-constant-depth-examined-by-shape).

**The Stable.** Fold'N Fly names this plane for its stability ([its page](https://www.foldnfly.com/2.html), read 2026-12-10). The preset has a keel of constant depth of 42 mm. With the centre of pressure of [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) the preset is trimmed with a wedge of 20 mm at each wing tip bent up by 8° ([The trim of the presets](#the-trim-of-the-presets)). It balances at 6.1° and glides at 5.7 m/s, and it still rolls off: released 3° off it banks by 44° at 5 m/s and by 89° at 10 m/s (measured 2026-12-10, not rerun). Two cures that the search found before [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) do not work any more:

- **Dihedral.** 5°, 10°, 15° and 20° of dihedral were tried on the trimmed plane (`DIH=5,10,15,20` of the trim tool). None keeps the bank below 30° (44° to 53° at 5 m/s). Above 15° of dihedral the two wing halves were no longer one sheet (more than 30° between them, [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface)), which made a step in every value between 15° and 20°; since [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) the values pass smoothly from 10° to 20° of dihedral.
- **A higher angle of attack.** The sideslip stiffness of the plane turns positive from a trim of about 8° on (larger bends), and the plane rolls off all the same, with 38° to 51° of bank at 5 m/s and 74° to 84° at 9 m/s. A positive sideslip stiffness is needed for a small error to die down, and it is not enough ([D25](#d25-what-a-small-error-of-the-release-does)).

The derivatives and the modes of this plane are in [D28](#d28-the-sideways-derivatives-checked-on-plain-wings), which also says why dihedral does not cure it. So the claim of known limit 4, that such a plane keeps straight from 9° of angle of attack on, is withdrawn. What the real plane does is described by its source in words only: "If it has a tendency to flip upside down during flight, bend the wings so they make a Y shape". The model reproduces the tendency and not the cure.

## What the model leaves out

| Left out | Effect | Plan |
|---|---|---|
| A vortex constant per edge | One constant serves side edges and swept edges. The wide dart reaches 0.85 of the measured lift at 15° and 0.91 at 20°; a delta of `AR` 2 reaches two thirds of the measured greatest lift ([D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)). | See [Narrow surfaces](#narrow-surfaces); note 11 proposes to fill the constants per plane from a free-wake lattice if folded shapes stay wrong |
| A free wake | Would not make the dart with a keel of constant depth stable in yaw. | See [Yaw and roll](#yaw-and-roll); note 11 decides against a free wake in the flight loop |
| Which side edge loses its vortex in sideslip | Every leg of a vortex carries half its force ([D28](#d28-the-sideways-derivatives-checked-on-plain-wings)). On a wing in sideslip the lee edge carries all and the windward edge none (Linehan and Mohseni); the sum is the same, the place differs. | Not planned |
| Flow history | Real stall is delayed and has hysteresis. A tumbling plate sheds vortices that the model replaces by formulas for a steady state. | Not planned |
| Wake shape | The vortex lines leave straight along one of six fixed directions. A tail does not see the wing's wake move up and down with the angle of attack. | Not planned |
| Ground effect | No extra lift and less induced drag near the floor. For a wing of span `b` at a height `h` above the floor, a lifting-line fit removes about half of the induced drag at `h/b` 0.1, a quarter at 0.25 and a tenth at 0.5 ([model.md, 14.4](model.md#144-ground-effect)). | Not planned |
| Structure, with the switch "Paper bends" off | The plane flies stiff, so a floppy design flies as well as a stiff one until it folds up ([D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending)). With the switch on the paper bends ([flexible-plane.md](flexible-plane.md)). | Built: [D17](#d17-structural-stiffness-in-two-steps), step 2 |

## D17: Structural stiffness in two steps

Decided 2026-12-09.

Paper bends. A plane flies only because its folds make it stiff: the keel acts as a beam along the length, and the layered leading edges act as ribs in the wings. A model that treats the plane as perfectly stiff misses this. A floppy design would fly as well as a stiff one, and a hard throw would never deform the wings. A rough estimate shows the size of the effect: one layer of copy paper that sticks out 8 cm sags by about 1.5 cm under its own weight ([paper stiffness](../research/04-paper.md), unverified).

We add structure in two steps, and both are built. Step 1 is a static check with beam formulas. Step 2 is the flexible plane: a rigid body ([D10](#d10-one-rigid-body-with-forces-per-strip)) plus a few bending patterns of the paper.

### Step 1: stiffness check

A static calculation on the shaped plane, with beam formulas. It runs when the player shapes the plane and at the start of a throw. The rules, assumptions and parameters are in the [crate README](../../crates/paper-flight/README.md#stiffness-check); here is the outline. Nothing in the check names a wing or a keel; the members follow from the folds.

| Member | Treated as | Stiffness | Load |
|---|---|---|---|
| Each part | The paper on one side of a fold line, hanging from the line like a shelf from a wall. It turns about the line against the stiffness of the creases and bends as a beam that runs away from the line | Per station of 48: the section of the thin walls that the cut makes through the paper, bent about its own centroid. Separate sections add. Loose layers give `n · D`, glued layers `n³ · D`, with `D = E · t³ / 12`. A keel gives a section depth, and depth enters squared | The air force of the force model on each surface, as a pressure that is linear across it, less the inertial load of the paper's own mass |
| Each half (nose, tail, left, right) | A beam along `x` or `z`, held at the section through the centre of mass | The same sections | The same loads, beyond that section |

Each member is worked out twice, once with loose layers (the softest) and once with glued layers (the stiffest). `E` is the stiffness of the paper material (Young's modulus) and `t` the thickness of one layer. Gravity bends nothing: it pulls every gram alike, as the inertial load in a free fall does.

The result is a report: how far the far end of each member bends in a steady glide, and the **load limit**, the air load at which a member turns by more than the fold limit (start value 30°), with loose and with glued layers.

No screen and no command shows this report: `Structure::report` is read by the tests in `tests/structure.rs`. The `Structure` itself goes on: it is an input of the bending model, `FlexModel::new` ([D47](flexible-plane.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane)). No flight ends at the load limit. Every flight that can fold up watches the bending mesh instead ([D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending)), and the mark "can fold up" of the throw screen is the slowest speed at which a test throw folds up ([D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)).

Assumptions: small deflections, elastic paper, no buckling. `E` and the fold limit of 30° are entries of `StiffnessParams` (`structure/input.rs`). The fold limit of the flights is another number, 45° (`flex::FOLD_LIMIT`, [D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches)).

### Step 2: flexible plane

Step 2 is on its own page: [flexible-plane.md](flexible-plane.md) ([D46](flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) to [D49](flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches), [D60](flexible-plane.md#d60-strips-do-not-pitch-with-the-bending) to [D62](flexible-plane.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement), [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) to [D70](flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)). Measurements on a real dart and the owner's steps for them are on [measurements.md](measurements.md) ([D84](measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places), [D85](measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper)). `Simulation::flexible` flies a plane whose paper bends ([the crate README](../../crates/paper-flight/README.md#the-flexible-plane-flight)). The app flies it when the switch "Paper bends" is on ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)), `paper-cli` with `--bending`. The mesh is solved once per plane for its bending patterns, and the flight carries at most 8 shape coordinates beside the rigid body. The plan for this step as it stood on 2026-12-09, a mesh integrated in flight, is in the [archive](../archive/flight-model-rounds-2026-12-10.md#d17-step-2-as-planned-on-2026-12-09).

## D21: Folded up in the air

Replaced on 2026-12-10 by [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending): every flight of the app and of `paper-cli` that can fold up watches the bending mesh (both since 2026-12-11).

The flight of this decision, `CheckedFlight` (and `simulate_with_structure`, which records one), still exists in `paper-flight`. Only tests fly it: `tests/fold_up.rs`, `tests/report.rs`, `tests/flex_flight.rs` (`table_of_folding_up`, which compares it with the [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) rule) and one test of the app (`throw_stage/tests/bending.rs`). It ends a stiff flight when one member of the step 1 check has folded up beyond the fold limit of 30° at every check, every 10th physics step, for `FOLD_TIME`. Its rule, its cost and what it did to the presets are in the [archive](../archive/flight-model-rounds-2026-12-10.md#d21-the-rule-of-checkedflight).

The time `FOLD_TIME` = 0.04 s (`sim/fold_up.rs`) that [D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending) keeps comes from this decision:

**Why a time.** The check is static: it says how far a load bends a member that has had time to give way. Paper has mass. A flap 6 cm deep that turns about its crease swings with a period of `2π · √(m L³ / 3k)` = 0.12 s (`k` the crease stiffness of 0.015 N per metre of crease, 80 g/m²); the air that moves with it stretches that to about 0.16 s. A quarter of the period, the time to swing from flat to the far point, is 0.04 s. A plane released with its nose above its path turns into the wind faster than that: the overloads at the release of the dart-like presets last 5 to 16 ms. Without the time, those first milliseconds would decide the flight: `nakamura_lock` and `heavy_nosed` are strained at release from 8 and 9 m/s on, inside the speeds they take, and no real dart folds up in the hand. The 0.04 s is an estimate from one flap size and not a measurement; it is the one number of this decision to tune if hard throws of real planes turn out to fold sooner or later.

## D12: Fixed-step integration

- Classic fourth-order Runge–Kutta with a fixed step of 0.5 ms.
- The quaternion is normalized after each step.
- The renderer runs at its own rate and interpolates between the last two physics states.

Why such a small step: the plane weighs 5 g and the air forces are large in comparison. A rough estimate of the fastest time constant is `M / (ρ · V · S · C)`. For 5 g, 10 m/s, 0.03 m² and a coefficient of 3 this is about 5 ms, and less at high throw speeds. Explicit Runge–Kutta needs a step well below that. The cost is small: 2000 steps per second × 4 evaluations × the strips of the lattices in use. The dart of the speed test (the fixture dart) has 65 strips per load, counted over all the lattices that take part (`FlightModel::strips_per_load`); `classic_dart` has 67. In an optimised build on one core of a desktop machine it flies 37 times faster than real time (measured 2026-12-10 on a busy machine, load average 42: 36 and 37 times, 53 ns per strip load; command in [D13](#d13-validation-before-tuning), "Speed of the simulation").

The added mass does not make the step harder: it stands on the left-hand side of the [equations of motion](#equations-of-motion) and only makes the plane heavier.

## Throw, wind and landing

**Throw.** The player sets:

| Parameter | Meaning |
|---|---|
| Speed | 2 to 35 m/s |
| Heading | horizontal direction of the throw: 0 along the hall, positive to the right (`+Z`) |
| Elevation | angle of the velocity above the horizon |
| Pitch offset | angle of the nose above the velocity: the angle of attack at release |
| Yaw offset | angle of the nose to the right of the velocity: the air meets the plane from the left at this angle |
| Bank | roll to the right about the velocity |
| Spin | initial angular velocity |
| Release height | default 1.8 m |

The heading turns the whole throw about the vertical axis, the velocity and the plane together (added 2026-12-09 for the throw controls, where the pointer aims across the hall). A throw at heading `h` is the throw at heading 0 turned by `h`; a test checks this in open air. The distance of a landing stays the distance along the hall.

The attitude is built in this order: pitch offset, yaw offset, then bank. The bank turns the whole plane about the direction of the velocity. It therefore changes neither the angle of attack nor the sideslip (the sideways angle between the velocity and the plane's centre plane). Changed 2026-12-09: before, the bank rolled the plane about its nose, so a pitch offset of 5° with 30° of bank gave an angle of attack of only 4.33° and a sideslip of 2.5°.

**Hall.** The hall the picture draws ([D93](#d93-one-hall-for-the-flight-and-the-picture)): from the back wall at `X = −9 m` to the far wall at `X = 111 m`, side walls 15 m from the centre line and 4 m high, a roof that is half an ellipse up to 15 m, and the arches and purlins under it. The thrower stands on the **throw line**, at `X = 0` in the middle of the width.

**Input checks.** A flight starts only if every number is finite and in its range (speed 0 to 60 m/s, spin up to 100 rad/s, the back wall behind the throw line and the far wall in front of it, walls and roof deeper than the arches, and so on) and if every corner of the plane lies inside the hall at release. Otherwise the simulation returns an error that names the quantity or the side of the hall. A recorded flight lasts at most 600 s.

**Wind.** There is none. The air is at rest in the hall, and the code has no term for moving air (`Equations::flow` in `sim/mod.rs`). A wind would be a function from position and time to air velocity that enters the air velocity of each strip; it is not built.

**Landing.** The flight ends when any corner of the plane touches the floor, a wall, the roof or a beam under it ([D93](#d93-one-hall-for-the-flight-and-the-picture)). While the centre of mass is farther from every surface than the farthest corner is from the centre of mass, the corners are not looked at. The result is the horizontal distance from the throw line to the first point of contact, and the time aloft. Sliding and bouncing are not simulated.

## D93: One hall for the flight and the picture

Decided 2026-12-11, after the owner's test of that day (requests [76](../REQUESTS.md#r76) and [77](../REQUESTS.md#r77) in [REQUESTS.md](../REQUESTS.md)): a strong throw flew through the roof of the drawn hall, and a throw that "hit the wall behind the throw line" ended in the open, 2 m behind the thrower, where the picture shows no wall.

**The cause.** The flight and the picture each had their own hall. The flight's hall was a box: 120 m long from 2 m behind the throw line, 30 m wide, a flat ceiling at 15 m (`Hall` in `paper-flight`). The picture's hall (`HallShape` in `paper-render`) stands from 9 m behind the throw line to 111 m in front of it, has walls 4 m high and a roof that is half an ellipse up to 15 m, and its arches and purlins hang up to 0.55 m below the roof. So the flight ended 7 m in front of the drawn back wall, and in the corners of the box above the walls it flew on where the picture shows roof.

**The decision.** There is one hall, `HALL` in `paper-geom` (module `hall`): the back wall at −9 m, the far wall at 111 m, the side walls 15 m from the centre line and 4 m high, a roof rise of 11 m, an arch every 6 m (0.55 m deep, 0.24 m wide) and six purlins (0.3 m deep, 0.18 m wide). The drawn hall is the reference; its look did not change. The renderer builds its mesh, its shader constants and its shadow map from `HALL`; the flight's `Environment::hall` is `HALL` by default.

Why `paper-geom`: it is the only crate that both `paper-flight` and `paper-render` depend on, and neither of these two may depend on the other ([D4](../architecture/README.md#d4-pure-core-and-thin-shell)). The renderer needs the hall as a constant, for its WGSL constants and its shadow map, so the app could not hand the flight's value to it. The hall is plain numbers and geometry, the kind of thing `paper-geom` already holds.

**What ends a flight.** A corner of the plane that reaches the floor, the back wall, the far wall, a side wall (up to the eaves), the roof, an arch or a purlin. `Obstacle` names which: `Floor`, `BackWall`, `FarWall`, `SideWall`, `Roof` or `RoofBeam`. An arch below the eaves stands against the side wall like a column; a hit there is a `SideWall`. The report counts `Roof` and `RoofBeam` as `HitCeiling` and the walls as `HitWall`, by a match that names every obstacle. The app's card and event list and `paper-cli` name the surface, in front of the throw line as behind it.

The beams are obstacles of their own, not a margin below the roof. A margin of 0.55 m would end a flight in the open air between two arches; as obstacles, the flight ends where the picture shows wood. An arch is the slab of its width across the hall, outside the outline of the hall made smaller by the arch's depth (the same eaves, half width and rise less 0.55 m); the drawn arch lies within 2 cm of that. A purlin is the box the picture draws, along the whole hall.

**How a contact is found.** In each step, every corner moves on a straight line from its place before the step to its place after it. For the floor and the end walls the crossing is the fraction (depth before) / (depth before − depth after) of the step, as before. For the cross-section of walls and roof the crossing is solved in closed form: the side wall is a plane, and the roof's ellipse with a straight line is a quadratic equation, solved with the root formula that loses no digits when the two roots are far apart. Arches and purlins are intersections of half-spaces (slab and box clipping). The earliest crossing of all corners and surfaces ends the flight. The error of the straight line: a corner moves at most 3 cm per step (60 m/s, 0.5 ms); along it the true path leaves the chord by at most a·Δt²/8, under 0.05 mm for a corner 0.15 m from the centre of mass that turns at 100 rad/s. The test `a_corner_that_crosses_the_roof_stops_on_the_ellipse` checks the crossing at three places of the roof to 10⁻⁹ of the step.

While the centre of mass is farther from every surface than the farthest corner, the corners are not looked at (`near_hall`). Its distance to walls and roof is bounded from below by (1 − √level) · min(half width, rise), where level is the ellipse's equation at that point; beams count with their depth. A test checks that this quick check never skips a corner that touches.

**How it is checked.** A test in `paper-app` (`the_flight_ends_on_the_hall_that_is_drawn`) flies the dart straight, without air or gravity, in 13 directions: at the back wall, the far wall, both side walls, the roof at several places, an arch from below and from the side and a purlin. Every contact lies on a triangle that `paper_render::hall_triangles()` draws, within 2 cm: the roof is drawn with 40 straight pieces, up to 1.2 cm inside the ellipse. The test fails when a flight ends in open air, away from everything that is drawn. Each throw also names the obstacle it must end on, and the three throws at an arch from below, an arch's column and a purlin must end within 25 cm of the point of the face they were aimed at: a flight that passed through drawn wood would end on the roof or the wall behind it and fail there. A new kind of obstacle does not compile until the test lists it. After a hit on a beam the app's rest animation drops the plane back from it, as from a wall; after a hit on the roof it slides along the hall and inward only. A throw at 30 m/s straight back ends at the drawn back wall, −9 m (`a_throw_straight_back_ends_at_the_drawn_back_wall`).

**What changed.** The stored flights (the dump of every gallery plane in each way of flying) are the same to the bit except 28 records of 8 throws, each of which reached a wall of the old box. 5 records only rename the side wall (`Wall` → `SideWall`, same place and time). In 22 the plane flew on where the old box ended it, 2 m behind the throw line, and now lands on the floor or at the drawn back wall at −9 m. In one (`the_champ`, bending, 25 m/s) the plane met the old side wall 6.4 m up, where the picture shows roof; it now hits the roof 0.2 s earlier. The Stable at 25 m/s now loops and lands 2.08 m behind the throw line after 2.27 s, instead of stopping after 1.19 s. The app's camera keeps inside the drawn hall, from −9 to 111 m, and under the roof and its beams: near the eaves it stays as low as the roof there.

## Added mass

Changed 2026-12-09: implemented. Before, this section was a plan.

A plate that speeds up or turns must also speed up the air around it. For a paper plane this air weighs as much as the paper: an A4 sheet of 5 g that moves face-on carries 8.5 g of air with it (our calculation from the formulas below).

For a strip of a plate in plane flow, with chord `c` and width `w` (Andersen, Pesavento and Wang 2005, their equations 6.1 to 6.4, for a plate of no thickness):

```text
m_a = π/4 · ρ · c² · w          for motion along the normal
I_a = π/128 · ρ · c⁴ · w        for turning about the span axis of the strip
```

Motion in the plane of the plate moves no air. A plate of finite span moves less air than the strips say, because air escapes around the ends. Each surface is therefore cut into strips twice, once along each of its two axes. Each cut gives an estimate of the plate's added mass, `m₁` and `m₂`, and the model joins them:

```text
m = (m₁^−p + m₂^−p)^(−1/p)          p = 1.27
```

A long plate gets the value of its short strips, a square plate 0.58 of it, a plate twice as long as wide 0.76. These two factors are the table values for rectangular plates as we remember them. We did not open a source for them: **unverified**.

Summed over all strips of all surfaces, this gives a symmetric 6×6 matrix `M_a` per unit of air density, about the centre of mass. It couples force and torque, because the strips do not lie at the centre of mass. It is built once per plane.

**Where it enters.** The added mass counts as inertia: it stands on the left-hand side of the [equations of motion](#equations-of-motion) and is solved together with the mass of the paper. It must not be an extra force computed from the acceleration of the last step: that is unstable as soon as the added mass exceeds the mass of the body.

Changed 2026-12-11 ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)): the full equations for a body in an ideal fluid (Kirchhoff's equations) contain two more terms, both quadratic in the velocities: a force `−ω × P` and a torque `−v × P`, with `P` the momentum of the air. The model now keeps the force, the force of the turning air; its derivation, its check against Li et al. (2022) and what it does to the energy are in [the model, section 8](model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll). Without it a dropped A4 sheet turned over in 24 of 120 drops; with it in none, as a real sheet swings down ([request 74](../REQUESTS.md#r74)). The torque is known as Munk's moment: it turns a plate broadside to its motion. We leave it out, for three reasons:

1. **Measurement.** Andersen et al. compare the ideal-fluid torque with the torque on falling plates and find it "one to two orders of magnitude larger than the measured fluid torque". They conclude that the added-mass effects of inviscid theory "play a negligible role in the plate dynamics" next to the lift terms. Li et al. drop this torque for the same reason and keep the force.
2. **No double counting.** The moment on the plate comes from the lattice in attached flow, whose lift at the quarter chord gives a plate Munk's moment about its middle, and from the measured centre of pressure in separated flow.
3. **Sharp edges.** Before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) a fourth reason held the force out: on a thin plate `−ω × P` lies in the plane of the plate, where only suction at the edges could carry it. The drops of the A4 sheet and Li et al.'s fit to their plates say the force acts all the same; the flow that sheds from the edges carries it, which the ideal fluid does not show.

The two terms together do no work: `(−ω × P) · v + (−v × P) · ω = 0`. With the force alone the energy balance is no longer exact: its power can be positive.

<a id="the-guard-on-the-force-of-the-turning-air"></a>**The guard on the force of the turning air.** Changed 2026-12-12. The guard on the power of the air loads ([The blend](#the-blend)) judges the force as one more group of loads. While the force puts energy in, it keeps at most 98 % of the power that the strip loads, as the guard left them, take out at the same moment; `GUARD_MARGIN` is the same quantity for the same reason. No moment is added. Like the guard on the strip loads, it is a safety net, not physics: it limits the sum of the air's powers, so that the energy with the added mass never rises above its value at release. No flow of real air allows that rise: the flow without vortices has the least kinetic energy (Kelvin's minimum energy theorem; review R31).

Why it is needed. A random throw of the corpus test (`fold_and_unfold_back`, which flies as a blank A4 sheet), nearly edge-on to its path at 4.9 m/s and spun at 33 rad/s about its long axis, gained 9.4·10⁻³ of its kinetic energy at release within 12 ms. The gain was the same to four digits at a half, a quarter and an eighth of the step, so the integrator does not cause it, and the same on a blank sheet, so the crease does not. At release the force puts in 1.61 W, and as a force it is 7 times the sheet's weight; the strip loads take out 1.48 W. Of the force's power their torque pays 57 %, their drag 35 %, and 8 % stays open (review R31). The energy cannot say which part of the model is wrong there: the force too large, the losses too small, or a moment missing. Andersen and others (2005) measured the push of the added mass at the turning points at about half the ideal value, and the torque 10 to 100 times below the ideal one; that speaks for "the force is too large".

Where it acts. Not only in fast spins at release: also in natural tumbling, wherever a plate turns edge-on to its path at 5° to 30° with turning rate × chord / speed near 1 or above (review R31). Without the guard the energy rose above its value at release by up to 4.8 % of the kinetic energy at release in 2000 random draws (review R31). Measured 2026-12-12 with the guard as built:

- The corpus flights (`tests/corpus_flights.rs`, 270 flights): it acts in 10, all of three sheets. `half_horizontal_kept_folded` in all six of its throws, in 1.8 % to 13.4 % of their steps, keeping at least 0.88 of the force; `half_diagonal_opened_slightly` at 10 m/s released 3° off, in 2.2 % of its steps, keeping as little as 0.071; `line_beside_corners` in three throws, in at most 0.5 % of their steps. The test lists these flights (`KNOWN_TURNING_GUARDED`) and holds the force to at least 0.06 (`LEAST_TURNING_KEPT`). That bound lies far below the 0.2 that the guard on the strip loads must keep, on purpose: where the guard removes most of the force, the model is wrong in that flight, and the guard only hides it.
- Li's plates of [D13](#d13-validation-before-tuning) for 15 s: in 0.63 % of the steps of the plate without folds, 6.4 % with one fold, 2.7 % with two, 0.13 % with three; it keeps at least 0.77 of the force.
- The throw above: in 23 steps of its first second, keeping at least 0.90 of the force. Its energy falls from the first step on.
- Not at all in the 120 drops of an A4 sheet or the presets' throws (review R31: the condition never holds there).

What it changes, against the model before (360 landings of the 45 corpus planes, 6 to 15 m/s, clean and released 3° off): 10 landings move, all of the three sheets above, and nothing else moves by a bit. `half_horizontal_kept_folded` moves by up to 3.07 m (at 10 m/s it lands 1.33 m behind the throw line where it landed 1.74 m ahead), `half_diagonal_opened_slightly` at 10 m/s released 3° off by 0.04 m, `line_beside_corners` at 15 m/s by 2 mm. The verdicts of the corpus page do not change. Code: `kept` in `aero/guard.rs`, used for the force in `PlaneAirLoad::of_strips` (`aero/plane.rs`; until 2026-12-13 in `Simulation::motion_rate`); counted in `Simulation::energy_guard` as `turning`. Tests: `a_sheet_that_tumbles_fast_gains_no_energy_from_the_force_of_the_turning_air` and the energy tests of `tests/robustness.rs`, which hold that no step raises the energy; `the_guard_on_the_force_of_the_turning_air_acts_in_the_known_flights` in `tests/corpus_flights.rs`.

Before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) a fourth reason stood here: with the force but without Munk's moment, random planes in a pure spin had gained energy without bound in a test. That run is not recorded; the throw of 2026-12-12 is such a case.

**Energy.** With `W = [v_b; ω]`, the equations of motion give

```text
d/dt (½ M |v|² + ½ ω · I ω + M g · height + ½ ρ · Wᵀ M_a W) = F · v_b + τ · ω − χ (ω × P) · v_b
```

The left side is the energy of the paper plus the kinetic energy of the air that moves with it. The right side is the power of the air loads of [D11](#d11-normal-force-with-a-moving-centre-of-pressure) and, since [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), the power of the force of the turning air, with `χ` the share of it that the guard keeps ([above](#the-guard-on-the-force-of-the-turning-air); 1 where it does not act). The tests check that this energy never rises above its value at release and that no step raises it.

Friction and turning drag always take energy out, and rotational lift does no work. The plate force takes energy out at the point where it is computed, mid-chord; it acts up to 0.2 chords ahead of it, so on a strip that turns fast this is not exact. The loads of the lattice take energy out as a whole in exact linear theory without edge suction, but the lattice of this model is not exact for a plane that tumbles and spins ([The blend](#the-blend) says why). Since 2026-12-10 a guard on the power of all air loads together keeps them from putting energy in; since 2026-12-12 it also judges the force of the turning air. Measured 2026-12-10, before that force: on the 11 test planes with 5 wild throws each, on 1500 random planes with random throws and on 20000 random throws of the folded planes of the corpus no step raised the energy. Without the guard 182 of the 20000 throws gain energy, on 12 of the corpus planes, by up to 2.2 % of the kinetic energy at release in one step; 150 of them are throws of `paired_flaps_open_together` and `flying_wing_dihedral`. The tests allow a rise of 1e-9, which is rounding. From [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) to 2026-12-12 single steps of planes that spin fast raised the energy by up to 1.7·10⁻³ of their kinetic energy, by the work of the force of the turning air (the weighted plate thrown tail first), and the tests allowed that. Since the guard judges that force, no step of the energy tests of `tests/robustness.rs` may raise the energy by more than 1e-9, and the energy may not rise above its value at release by more than 1e-9 (`every_test_plane_flies_with_finite_numbers_and_without_gaining_energy` prints the largest rises). The 120 drops of an A4 sheet never raise it by more than 0.1 mm of height.

Known limit: sheets that lie close to each other but are not one surface each get their own added mass, although the air between them moves with both.

Known limit, measured 2026-12-10: the sum runs surface by surface, so it steps when a bend cuts a wing in two. For a wedge 20 mm deep at each wing tip bent by 0.01°, the largest entry for a force per acceleration falls by 0.5 % (`classic_dart`) to 12 % (`the_stable`) and the largest entry for a torque per angular acceleration by 1 % to 28 % (`cargo test --release -p paper-flight --test trim -- --ignored --nocapture --exact added_mass_at_a_bend`). The steady glide does not depend on the added mass; the flights of The Stable and the Heavy-Nosed Plane from a toss and a firm throw change by 0.01 s at most across the step. A continuous sum needs the sheets of [D22](#d22-paper-that-goes-on-across-a-line-is-one-surface) in place of single surfaces; that is open.

## D103: The air pushes a turning plate sideways: the added-mass force of Li and others

Decided 2026-12-11 in [the next model](next-model.md), built in slice N1 the same day.

**Decision.** The flight model has one more force: $-\boldsymbol{\omega} \times \mathbf{p}$, where $\mathbf{p}$ is the momentum of the air that moves with the plane, the first three rows of $\rho\,\mathbf{M}_a\,(\mathbf{v}, \boldsymbol{\omega})$ ([model.md, section 8](model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll) builds $\mathbf{M}_a$ and derives the force). It is the force of Li and others (2022, equations 4.1 and 4.2, the same as 4.7 and 4.8 written about the centre of mass; [research 16](../research/16-flight-modes.md)) at factor 1. The stiff, the watched and the bending flight all take it, in one place (`PlaneAirLoad::of_strips` in `aero/plane.rs`, which `plane_air_load` calls for the stiff plane and the bending flight calls with its own strip loads); the bending flight takes the added mass of the stiff plane. The matching moment of ideal theory (Munk's moment, $-\mathbf{v} \times \mathbf{p}$) is **not** added: the lattice already carries it in attached flow, so adding it would count it twice, and measurements on tumbling plates find the ideal moment far too large (Andersen and others 2005; [Added mass](#added-mass)). Changed 2026-12-12: where the force puts in more energy than the strip loads take out, the guard on the power of the air loads cuts it back ([The guard on the force of the turning air](#the-guard-on-the-force-of-the-turning-air)); it is a safety net, not physics, and adds no moment.

**What it rests on.** No new constant. The added masses are the model's own. The factor 1 is Li's.

**Cases.** Chosen on: the A4 sheet released at 2 m/s from 14 m in both directions, six single drops, the owner's first logged throw, Li's six plates, plates without ends at two values of the inertia, the presets at 6 and 10 m/s. Held back and opened only after the choice: 120 drops of the A4 sheet from 2 m with drawn release errors, the owner's second throw, plates without ends at five more values, the presets at 8 m/s. The air experiments ran these on a branch with a switch; the build reran them as tests (`tests/turning_air.rs`, `tests/validation.rs`).

| Held-back case | Before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) | With [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), air experiments | With [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), the build's tests |
|---|---|---|---|
| 120 drops of a stiff A4 sheet from 2 m: drops with a turn-over | 24 | 0 | 0 (21 with the force taken out of the build) |
| The same: landings beyond 1 m | 29 | 0 in the experiments' own draw (furthest 0.99 m) | 2 of 120, at 1.01 and 1.04 m, both in the series with the hand's assumed errors; the gentle and hard series stay within 1 m, as the test holds. The test draws its drops anew, so its draw differs from the experiments' (below) |
| Plates without ends at inertia 0.16 / 0.19 / 0.27 / 0.30 / 1.0 / 2.2: flutter, flutter, tumble, tumble, tumble, tumble | met | met | met |
| Presets at 8 m/s, largest change of the distance | | +8.8 % (The Basic) | +8.9 % (The Basic), `front_four` aside |

**How the drops are drawn.** Three series of 20 drops for the sheet along each of its sides, each with a fixed seed, from the generator of the throw screen's dice (SplitMix64), and with the form of its `released`: a tilt of random size up to its bound in a random direction, and a bank between a quarter of its bound and the whole, to a random side. The gentle series takes the bounds of the gentlest toss (0.5° and 1°), the hard series those of the hardest throw (4° and 6°), and the hand series adds what the air experiments assumed for a sheet let go by hand: the nose up to 10° up or down and up to 0.3 m/s along the sheet. The test holds no turn-over in all 120 drops and no landing beyond 1 m in the 80 drops with the throw screen's bounds. The hand series lands at up to 0.99 m in the experiments' draw and up to 1.04 m in the test's: 1 m is the tail of that series, not a bound it keeps, and choosing a seed that passes would be fitting.

Li's four modes of a plate with a shifted centre of mass (tumble, unsteady, glide, dive) keep their order; the borders move (known limit 2 of [D13](#d13-validation-before-tuning)): the plate at 0.104 chords now glides, where it flew unsteadily. One case is met neither before nor with the force: at inertia 0.48 the model's plate without ends flutters over the top without net turning, where the measured plate of Andersen and others tumbles.

**The test that would break it.** A tumbling plate must also descend as measured. The test plate of [D13](#d13-validation-before-tuning) (aspect ratio 3) now descends at 36.8°, inside the 24.4° to 37.1° of Andersen and others (23.3° before), but it sinks at 0.74 of their speed scale, above their 0.35 to 0.70 (0.38 before; known limit 7). The plate without ends at inertia 0.3 descends at about 13° below the horizon with the force (9° before, air experiments), where Andersen and others measured 35.8° on plates one eighth of their chord thick, in water. That is a warning and not yet a verdict, because their plate is thick and ours thin. A filmed drop of a small stiff card in air (turning rate and descent angle) is the clean test; if the model fails it, the missing part is most likely the wake's memory, and the approach of strips without memory is at its limit for tumbling.

**What guards the factor 1.** Review R20 flew the tests with the force at 0, 0.5 and 2 times its value. Without the force the drops fail (21 turn-overs against 0), and so does `front_four`'s class over 5.5 to 6.5 m/s. At half the force only the 1 m bound of the drops fails (the hard series lands at 1.13 m), along with `front_four` at 6.5 m/s. That bound is the experiments' own result, not a source. At twice the force the drops pass; the energy test of the drops catches it (a rise of 8 mm of height against the 0.1 mm the test allows), and the plates test fails at `I*` 0.27. So a halved force is caught by one check only, and that check has no source behind it.

**What the model still leaves out.** The torque $-\boldsymbol{\omega} \times \mathbf{L}$ of Kirchhoff's equations, by a run on 2026-12-11: with it, two more preset throws released 3° off land beyond 15 % of their distance beside the line ([model.md, section 8](model.md#8-rotation-damping-rotational-lift-added-mass-yaw-and-roll) has the table).

**What changes for a player.** A blank sheet that is dropped swings down and lands within about a metre. The presets keep their class at 6, 8 and 10 m/s (10° up, nose 5° above the path, from 1.8 m); seven of eight change their distance by less than 9 %:

| Preset | 6 m/s | 8 m/s | 10 m/s | Class at 6, 8, 10 m/s |
|---|---|---|---|---|
| `classic_dart` | 6.70 → 6.74 m | 9.85 → 9.90 m | 12.38 → 12.43 m | glide, glide, glide |
| `front_four` | 1.28 → 3.35 m | 6.58 → 3.44 m | −3.13 → −9.00 m | stalls once, tumbles, stalls twice |
| `heavy_nosed` | 7.19 → 7.24 m | 9.74 → 9.80 m | 10.99 → 11.08 m | glide, glide, glide |
| `nakamura_lock` | 7.64 → 7.71 m | 9.74 → 9.84 m | 10.75 → 10.92 m | glide, glide, glide |
| `suzanne` | 6.76 → 6.79 m | 10.55 → 10.59 m | 13.55 → 13.60 m | glide, glide, glide |
| `the_basic` | 5.37 → 5.78 m | 7.65 → 8.33 m | 4.16 → 4.16 m | stalls once, stalls once, dive |
| `the_champ` | 8.11 → 8.28 m | 9.58 → 9.94 m | 9.84 → 10.64 m | glide, glide, stalls once |
| `the_stable` | 7.20 → 7.25 m | 9.33 → 9.40 m | 10.21 → 10.33 m | glide, glide, glide |

`the_basic` changes one handling value: after a release error 3° off it now banks by 26° instead of 30°, so `Handling` says that a small error dies down, where it said that it grows ([known limit 8](#d13-validation-before-tuning)). Its throws released 3° off at 5, 10 and 15 m/s still turn away or roll over, and their tip is now "release the plane straighter", where it was "give the plane more upright area at the tail".

**The guard that went.** The preset `front_four` at 6 m/s is thrown at three times the speeds it takes (2.2 to 2.7 m/s): it rears up and stalls, and where it then lands jumps with the speed. Before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) a throw of 5.7, 6.0 and 6.2 m/s landed at +2.4 m, +1.3 m and behind the thrower; with [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) the landing jumps from 6.1 m to 3.4 m between 5.9 and 6.0 m/s. A test that pinned its distance within 15 % would guard nothing. `front_four_stalls_and_lands_in_front_at_every_speed_from_5_5_to_6_5` holds instead what the report's tip "throw slower" rests on: every throw from 5.5 to 6.5 m/s in steps of 0.1 m/s stalls, once or more, and lands in front of the thrower. Before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) the throws from 6.3 m/s on tumbled and landed 2.6 to 3.1 m behind the thrower, which this test catches.

**Rejected, each by a run in the real model.**

- The first design's sum of the drag along the chord (D95): it turns Li's tumbling plate and the long plate at inertia 0.30 into fluttering ones.
- A lift that follows the angle with a delay of 1 to 2 chords: no source in the library; 14 to 17 turn-overs in 120 drops remain; it breaks the border between fluttering and tumbling at two points.
- The force together with Munk's moment at a fitted fraction: any fraction below 1 is a fit, and already 0.05 moves two presets by 15 to 20 %.
- The vortex lift moved to 43 % of the chord: it raises the balance angle of The Basic by 8° and of `front_four` by 3.5°, and both then fail.
- A stall angle that follows the sweep of the leading edge: changes nothing in a throw (the presets fly below it). It stays a candidate for the dart's greatest lift, which needs a test of a held wing first.

## D13: Validation before tuning

The model has many tunable numbers. We first make it reproduce known physics, and only then tune it for a good game. Each test is a headless program run, no graphics needed.

Changed 2026-12-09: the table lists what each test measured with the model of this page, and the rows about the lattice, about yaw and roll, and about odd shapes are new. No parameter was tuned to pass a row. A row that the model cannot pass is an ignored test with its reason and stays in the table as a known limit.

Run the table with `cargo test -p paper-flight --release -- --nocapture --include-ignored`. The ignored tests then fail and print what they measured.

| Test | Expected result | Measured | State |
|---|---|---|---|
| Throw without air (`ρ = 0`) | Exact parabola | largest deviation 2.8e-13 m | passes |
| Flat sheet falling face-down | Terminal speed where `½ ρ V² · A · C_90 = M · g` | 1.054255 m/s, formula 1.054255 m/s | passes |
| Symmetric plane, symmetric throw | Stays in the vertical plane, no roll or yaw | 8.3e-16 m sideways (dart), 1.2e-13 m (plate) | passes |
| Energy without wind, with the energy of the added mass | Never increases by more than the work of the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), [Added mass](#added-mass)) | with that work subtracted, falls in every step: tumbling plate, hard dart throw, glider, 11 test planes with 5 wild throws each; without subtracting it the tumbling plate gained up to 2.3e-5 of its energy in one step, a figure from before 2026-12-12 not rerun; with the guard on the force ([Added mass](#the-guard-on-the-force-of-the-turning-air)) no step of the three flights rises (largest −1.6e-7) | passes |
| Phugoid (long, slow oscillation in glide) of a plate balanced at 0.17 chords ahead of mid-chord | Period `π · √2 · V / g` | 0.831 s, formula 0.784 s at 1.73 m/s | passes |
| Phugoid of a plate balanced at 0.245 | Same | 2.23 s, formula 1.45 s at 3.20 m/s | known limit 1 |
| Plate balanced at mid-chord | Tumbling (Li et al.: at 0 and 0.08) | tumbling, 29.2 turns in 10 s | passes |
| Sink speed of that tumbling plate | 0.35 to 0.70 of `√(2 M g / (ρ A))` (Andersen et al., tables 1 and 3) | 0.74; without rotational lift 1.30 (measured 2026-12-11 with `cargo test --release -p paper-flight --test validation -- --nocapture --include-ignored a_tumbling_plate`). Before the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)): 0.38, and 0.66 without rotational lift. A test still holds that the rotational lift carries the plate: without it the plate sinks more than half again as fast | known limit 7 |
| Descent angle of that tumbling plate | 24.4° to 37.1° (Andersen et al., table 3) | 36.8° (23.3° before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | passes |
| Plate balanced at 0.075 | Tumbling | swinging with 0.8 turns in 10 s, pitch rate up to 39 rad/s | known limit 2 |
| Plate balanced at 0.104 | Between tumbling and gliding | steady glide, descent 20°, pitch rate up to 4.1 rad/s (unsteady before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | known limit 2 |
| Plate balanced at 0.129 | Bounding (Li et al.: at 0.14) | steady glide, descent 18° | known limit 2 |
| Plate balanced at 0.245 | Gliding (Li et al.: at 0.24) | steady glide, descent 12° | passes |
| Plate balanced at 0.318 | Diving (Li et al.: at 0.31) | dive, descent 88° | passes |
| Plates balanced at 0 to 0.318, 25 fold counts | Li et al.'s four modes in their order: tumbling, unsteady, gliding, diving | tumbling at 0 and 0.041, unsteady at 0.075, gliding from 0.104 to 0.262, sinking at 0.270, diving from 0.277 | passes |
| Glide ratio of a plain glider | Between 3 and 8 | 3.62 at 1.71 m/s: the plate of aspect ratio 3 balances at 12°, past its best glide | passes |
| Halving the time step | Position after 1.5 s changes by less than 1 mm | 3.6e-8 m (plate), 2.5e-6 m (dart) | passes |
| Lift slope of rectangular and delta wings | See the table in [D11](#attached-flow-the-vortex-lattice) | within 0.4 % of the converged lattice, within 0.13 of Polhamus' chart | passes |
| Roll of a flat wing in sideslip | Linehan and Mohseni: `−3 / (8 · AR)` | −0.38 against −0.375 (`AR` 1), −0.19 against −0.19 (`AR` 2), at 2°; at 5° −0.35 and −0.18. Measured 2026-12-10 with `cargo test --release -p paper-flight --test derivatives -- --nocapture a_flat_wing_at_lift` (5°; the 2° values from a copy of that test with `at(2.0)`) | passes |
| Lift of a pitching wing | Thin-airfoil theory | 5 % low | passes |
| Classic dart thrown straight at 5, 15 and 35 m/s, elevation 10° | Lands within 0.10 m of the centre line | 0.4 mm | passes |
| Classic dart, released with 3° of yaw offset, 5, 15, 35 m/s | Sideslip decays | at most 0.04° after 1.5 s | passes |
| Side force on the keel of the classic dart, 3° of sideslip | Acts behind the centre of mass | 2.6 cm behind | passes |
| Lift of the wide dart of the corpus at 5°, 15°, 20° | Ng et al., water tunnel: 0.17, 0.67, 0.88. The 0.17 is their flight value, matched to 5°; their tunnel curve gives 0.20 | 0.16, 0.57, 0.80: 0.91, 0.85 and 0.91 of the measured | known limit 5; a test holds five sixths |
| Dart with a keel of constant depth, 3° of sideslip | (no measurement) | side force 5.0 cm ahead of the centre of mass; 13° of sideslip and 46° of bank after a quarter second | known limit 4 |
| Dart with a keel of constant depth and fins, thrown straight at 5, 15, 35 m/s | Lands within 0.10 m of the centre line | below 0.1 mm | passes |
| Dart with a keel of constant depth and fins, released with 3° of yaw offset, 5, 15, 35 m/s | Sideslip decays | at most 0.01° after 1.5 s | passes |
| Plane with dihedral and a fin, released with 5° of bank | Rolls back toward level | 0.0° after 2.5 s (dart with fins), 1.7° after 3.5 s (plane with a tail) | passes |
| 11 test planes (keel, winglets, canard, tail, dihedral, open keel, lopsided), 5 wild throws each | Finite numbers, no gain of energy | all finite, energy falls in every step | passes |
| Random planes of three sheets (a wing, a sheet hinged to it at any angle, a sheet close above it), random throws | Finite numbers, no gain of energy | 1500 cases: all finite, energy falls in every step (before the power limit of the attached loads: largest rise in one step 2.0e-4) | passes |
| Folded planes of the corpus, random throws | Finite numbers, no gain of energy | all finite, no step raises the energy (20000 throws measured 2026-12-10; without the guard on the power of the air loads 182 of them gain, up to 2.2 % of the kinetic energy in one step) | passes |
| `paired_flaps_open_together`, 5 m/s at 10°, released 3° off | No gain of energy | none (without the guard 3.3e-4 of the kinetic energy in one step) | passes |
| Motions along a path that crosses the onset of the guard | The load has no step | at most 8.6e-4 of the load between neighbours of 3000 steps, half as much as at twice the distance | passes |
| A sheet bent along any line by up to 1° | Force and torque change in proportion to the bend angle, from the flat sheet on ([D22](#d22-paper-that-goes-on-across-a-line-is-one-surface)) | holds for random lines, angles of attack and sideslip | passes |
| Mirror-symmetric planes in symmetric flow | No side force, no roll or yaw torque | at most 1.3e-16 of the air force | passes |
| Flow direction turned in steps of 0.1° | Force changes continuously | at most 0.5 % of the largest force per step | passes |
| Every slider of the shape screen of every preset, in whole degrees: hinges from 25° to 125°, bends from −45° to 45° ([D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way)) | Lift, drag, pitch moment and roll moment per sideslip change by at most 0.2 of their largest value on the slider per degree | at most 0.10, 0.07, 0.15, 0.10 (before [D55](#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way): 0.60, 0.57, 1.23, 1.05) | passes |
| Speed of the simulation, dart, release build | At least 40 times faster than real time | 37 times, measured 2026-12-10 on a busy machine; numbers and command in [D12](#d12-fixed-step-integration). Earlier records on quieter machines: 42 to 46 times; three runs on the busy machine gave 44, 35 and 37 times | passes, not reliably |
| Every folded plane of the corpus at 5, 10, 15 m/s, released cleanly and 3° off in yaw and roll (264 flights) | Finite numbers | all finite | passes |
| The same flights, after their highest point | Energy given up at least as fast as a glider that sinks at 0.5 m/s (record for time aloft: 29.2 s from about 15 m) | slowest: 0.55 m/s (`dart_narrow_nose` at 5 m/s). Before the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) `flying_wing_dihedral` at 5 and 10 m/s, a single sheet that tumbles, sank at 0.46 and 0.48 m/s and was listed in the test; it now sinks at 0.65 and 0.72 m/s | passes |
| The same flights, those with more than one pitch turn | Travel at most 2.5 times the height lost after the highest point (tumbling plates: 1.3 to 2.2, Andersen et al.) | furthest: 1.44 times (`fold_and_unfold_back` and `half_vertical_opened_flat` at 15 m/s, 1.3 turns; 2.34 times before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | passes |
| The eight presets, same throws | Nose within 30° of the flight direction while faster than 3 m/s | at most 30°. Before the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) `heavy_nosed` thrown at 15 m/s, twice what it takes, climbed to a stop, slid back tail first and passed 3 m/s with its nose 136° off its path; it was listed in the test. With it the nose stays within 8° | passes |
| The eight presets, released 3° off | Bank stays below 30° while faster than 3 m/s | 13 of 24 flights. All 11 that roll off, but 4, are throws faster than the plane takes; the 4 are `the_basic` at 5 m/s and `the_stable` at every speed | known limit 8 |
| The eight presets, released 3° off | Land less than 15 % of their distance beside the line of the throw | 13 of 24 flights. All 11 that land beside, but 3, are throws faster than the plane takes | known limit 8 |
| The presets of which `Handling` says that a small error dies down, released 3° off at the slowest, the level and the fastest speed they take | Bank stays below 30°, the flight neither rolls over nor turns away | 6 presets, all pass (5 before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others); `the_basic`, which takes no speed, at its glide speed) | passes |
| The presets, thrown level at the ends of their speed range, in open air | The path stays within 35° of the horizon; well outside the range it leaves 30° | 7 presets, all pass | passes |
| Classic dart, 9 m/s at 10° | Lands after 8 to 13 m (Fold'N Fly gives 12.5 m for a ten-year-old's throw, without a speed) | 11.3 m with the bend of 2.1 mm (10.0 m with the bend of 1 mm, before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | passes |
| Classic dart, nose 3° beside the velocity, 5 to 35 m/s | Lands less than 10 % of its distance beside the line | 2.9 %, 4.0 % and 6.1 % at 5, 9 and 15 m/s. The test ends at 15 m/s since the dart has the bend of 2.1 mm: at 25 m/s it rears up and lands 23 % beside | passes |
| Neutral point of a rectangular wing of aspect ratio 3, weight at three places | Near the quarter chord, the same for every weight | 23 % of the chord, equal to 1e-9 m | passes |
| Planes released in the glide that `Handling` gives (two plates, a glider, a plane with a tail) | Stay in it | speed within 1 %, angle of attack within 0.2°, path within 0.6° over 3 s | passes |
| Planes released in their glide with 3° of sideslip | The sideslip grows if the sideslip stiffness is negative and dies down if it is positive ([D20](#handling-values)) | more than 10° after 0.2 s (delta with a keel in front); below 0.5° after 0.4 s (the same with fins, and the folded dart) | passes |
| Plate thrown level at the ends of its speed range and at 1.2 times its looping speed | Glides; rears up ([D20](#handling-values)) | path at most 30° up at both ends; beyond 45° above | passes |
| Reports of made-up flights and of all corpus flights, recorded 2 and 10 times as coarsely | Same class, tip and events ([D20](#classes)) | equal | passes |
| The eight presets with the stiffness check of `CheckedFlight`, thrown within their speeds | No flight ends folded up ([D21](#d21-folded-up-in-the-air)) | none | passes |
| Record presets with a strong throw | Same order of magnitude as the real record. This is a sanity check, not a target for tuning. | no test; the stiff model cannot fly them (known limit 10) | open |
| Roll due to sideslip per dihedral of rectangles, `AR` 1 to 4 ([D28](#d28-the-sideways-derivatives-checked-on-plain-wings)) | Weissinger's method (Bird 1950): −0.16, −0.31, −0.45, −0.58 per rad² | −0.161, −0.314, −0.444, −0.552 | passes |
| Roll damping of rectangles, `AR` 1 to 4 | Polhamus (1949): −0.097, −0.185, −0.262, −0.325 | −0.103, −0.193, −0.269, −0.333 | passes |
| Roll due to sideslip at lift of flat swept wings, (`AR`, sweep) = (2, 30°), (2, 45°), (4, 45°) | Linehan and Mohseni (2019): −0.310, −0.400, −0.306 | −0.288, −0.369, −0.309 | passes |
| Side force of a keel below a wing, 20, 40, 60 mm deep on a chord of 100 mm, over its own area | Helmbold's slope for twice its aspect ratio: −0.62, −1.21, −1.74 | −0.58, −1.14, −1.60, acting at 0.14 to 0.19 of its length | passes |
| Yaw moment and yaw damping of a fin on a boom, arm 0.62 and 0.98 of the span | Side force times arm: +0.076, +0.119; `2 (l/b)² C_Yβ` with the arm to the three-quarter point: −0.107, −0.254 | +0.074, +0.117; −0.110, −0.268 | passes |

Known limits:

1. **Phugoid near the quarter chord.** A plate balanced at 0.245 chords ahead of mid-chord has its centre of mass almost where the lift of the lattice acts. It has little pitch stiffness, so its angle of attack swings with the phugoid. Lanchester's formula assumes a fixed angle of attack. The period comes out 54 % long (51 % before [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), 38 % before the vortex lift of the side edges, 2026-12-09).
2. **Borders between the flight modes.** The modes follow each other in the order Li et al. measured, but the borders lie closer to mid-chord: the model tumbles at 0 and 0.041, swings at 0.075, and glides from 0.104 on (before the force of the turning air, [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), it swung at 0.104 too and glided from 0.129). So [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) moved `a_plate_balanced_between_tumbling_and_gliding_flies_unsteadily` (0.104, Li et al.: between tumbling at 0.08 and bounding at 0.14) from passing to ignored: the plate now glides at 20° with pitch rates up to 4.1 rad/s, where it flew unsteadily with up to 7 rad/s. It is ignored and not failing for the reason of limit 7. Since 2026-12-12 the guard on the force of the turning air ([Added mass](#the-guard-on-the-force-of-the-turning-air)) acts in the plates at 0 to 0.104, in 0.13 % to 6.4 % of their steps; the program prints the same modes as before, and at 0.075 a descent of 85° where the test's ignore reason said 86°. A test holds the order over 25 positions from 0 to 0.318 (`the_plates_fly_lis_four_modes_in_his_order`). Li et al. report tumbling up to 0.08 and bounding at 0.14; in water their plates flutter at 0, flutter while moving forward from 0.017 to 0.15, bound from 0.15 to 0.22, glide from 0.22 to 0.29 and dive beyond. The model has no bounding: where Li's plates bound, it glides after one or two stalls. A scan before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) with `paper-cli --plane weighted-plate`, their paper plane of 5 cm × 15 cm, gives the same order of modes, the dive border at 0.277 (theirs 0.29 to 0.30), a glide from 0.169 (theirs 0.22) and a glide ratio of 4.7 against their 3.1 to 3.6 ([research 16](../research/16-flight-modes.md#the-models-map-on-their-paper-plane)). Their plates are two-dimensional and fall in water. The test plate has an aspect ratio of 3, a plate coefficient of 1.18 instead of 1.9, and a much larger ratio of its density to that of the fluid. We did not tune the stall angle or the rotational lift to move the borders.
3. **Roll due to sideslip** of flat short wings was about twice the measured value. Closed by [D28](#d28-the-sideways-derivatives-checked-on-plain-wings): the model has −0.38 at `AR` 1 and 2° against a measured −0.37 (the value falls with the angle of attack: −0.35 at 5°, −0.30 at 10°).
4. **A dart with a keel of constant depth is unstable in yaw**, see [Yaw and roll](#yaw-and-roll). Two tests state this behaviour. Whether the real plane does the same is open. The classic dart, whose keel deepens to the tail, is stable. Examined by shape on 2026-12-10: the side force acts where measurements on slender plates put it. The finding of that day, that such a plane keeps straight if it balances at an angle of attack of 9° or more, did not survive [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) and is withdrawn ([Yaw and roll](#yaw-and-roll), "The Stable, measured again").
5. **The greatest lift of a folded dart is still low**, see [Narrow surfaces](#narrow-surfaces). The wide dart of the corpus has lift coefficients of 0.16, 0.57 and 0.80 at 5°, 15° and 20° and a greatest lift of 1.07 near 29° ([D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)). Ng et al. (AIAA 2009-3958, water tunnel, Re 91 000, wing area 0.023 m²) measured 0.67 and 0.88 at 15° and 20° and a greatest lift of 1.36 near 37° (read from their Figure 8); at 5° their tunnel curve gives 0.20, and their text gives 0.17 from a flight. Schlüter measured the same dart in the same lab, at a wing area of 0.020 m²: 1.55 in a large-eddy simulation and 1.66 in the tunnel without corrections. Scaled to the same area the two agree ([research 14](../research/14-dart-aerodynamics.md)). Ng's force balance gave a best lift-to-drag ratio of about 4, with a drag they believe too high. The account of this item before [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) is in the [archive](../archive/flight-model-rounds-2026-12-10.md#known-limit-5-before-d29).
6. **Fast spin with little forward speed.** The blend of the six lattices follows the velocity of the centre of mass, see [Six lattices](#six-lattices).
7. **Tumbling and fluttering are right in kind only.** Andersen, Pesavento and Wang (2005) measured aluminium plates that fall in water between walls, 5 to 14 times as wide as thick. Their two tumbling plates sink at 0.35 and 0.70 of the speed scale `V = √(2 M g / (ρ A))` on paths 29.7° and 35.8° ± 1.3° below the horizon; their own computation of the second plate with an elliptical section gives 0.45 and 25.3° ± 0.9°. Since the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), measured 2026-12-11) the test plate (aspect ratio 3, in air) comes down on a path of 36.8°, inside the measured range, and sinks at 0.74 `V`, 0.04 `V` faster than the faster measured plate. Before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) it sank at 0.38 `V` on a path of 23.3°, 1° flatter than the flattest value. The rotational lift still carries it: without it the plate sinks at 1.30 `V`. So [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) moved `a_tumbling_plate_sinks_as_slowly_as_measured` from passing to ignored, and `a_tumbling_plate_descends_at_the_measured_angle` from ignored to passing. It is ignored and not failing because [D13](#d13-validation-before-tuning) keeps a measured target that the untuned model misses as a known limit; with `--include-ignored` it runs and fails. The air experiments' descent of about 9° before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) and 13° with it is a different plate: a plate without ends of aspect ratio 20 at `I*` 0.3, against Andersen's 35.8° for that `I*`. The test plate has ends and an aspect ratio of 3. An A4 sheet let go from 2 m swings down and does not turn over since [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), as the owner sees a real sheet do ([request 74](../REQUESTS.md#r74)): none of 120 drops with drawn errors turns over (`tests/turning_air.rs`), where 24 of 120 turned over before ([research 16](../research/16-flight-modes.md#a-flat-a4-sheet-released-level) describes the sheet before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)). Plates without ends of aspect ratio 20 flutter at `I*` 0.16 and 0.19 and tumble at 0.27, 0.30, 1.0 and 2.2, with [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) as before it; at 0.48 they flutter over the top without turning over, where Andersen's plates of that `I*` tumble. An earlier scan of plates 45 times as long as wide, before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), found them rocking at 0.48, turning over slowly at 0.29 and tumbling steadily from 0.69 on. Andersen's plates are thick and fall at a Reynolds number of 800, paper in air at 1e4, so we do not tune toward them. We read the paper in the copy from the address in note 06.
8. **Presets that roll off or land far beside the line when released 3° off.** Two rules judge the 24 preset flights that are released 3° off in yaw and bank at 5, 10 and 15 m/s. The bank stays below 30° while the plane is faster than 3 m/s, and the plane lands less than 15 % of its distance beside the line. Measured 2026-12-10 after [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) with the trimmed presets: 12 flights break the first rule and 13 the second (after [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart): 12 and 11; since the force of the turning air, [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), 11 and 11). Both lists are in `tests/corpus_flights.rs` with their numbers; a flight that starts to pass fails the test until it is taken off its list. Largest bank at 5, 10 and 15 m/s:

   | Preset | Bank | Speeds it takes | `Handling` says that a small error |
   |---|---|---|---|
   | `classic_dart` | 7°, 6°, 6° | 6.0 to 8.7 m/s | dies down |
   | `front_four` | 12°, 41°, 36° | 2.2 to 2.7 m/s | dies down |
   | `heavy_nosed` | 22°, 43°, 70° | 4.4 to 8.2 m/s | grows |
   | `nakamura_lock` | 11°, 16°, 19° | 3.8 to 7.8 m/s | dies down |
   | `suzanne` | 4°, 4°, 6° | 5.4 to 10.2 m/s | dies down |
   | `the_basic` | 33°, 69°, 53° | none (swings too far) | dies down (grew before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) |
   | `the_champ` | 13°, 29°, 69° | 2.9 to 6.3 m/s | dies down |
   | `the_stable` | 43°, 90°, 87° | 4.1 to 7.8 m/s | grows |

   The table was measured 2026-12-11 with the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)); `tests/corpus_flights.rs` prints it.

   Two different things happen:
   - **Thrown too fast.** Every flight of the lists but four is a throw faster than the plane takes. The plane rears up with several times its weight, and with 3° of bank that lift pulls it sideways; most of these flights stall on the way. `front_four` takes 2.2 to 2.7 m/s, so all three test speeds are too fast for it. Real gliders do the same in kind: in Stengel's simulation of a paper glider faster launches give larger swings and a loop ([note 08](../research/08-planes-and-throws.md)). The advice of the sources covers these throws: "a gentle toss, not a hard throw" (Fold'N Fly on The Basic), "toss it gently" (Exploratorium on the Nakamura lock).
   - **A small error grows.** `the_stable` rolls off at every speed, also at 5 m/s, which it takes. `the_basic` takes no speed gently and rolls off from 5 m/s on. `heavy_nosed` stays at 22° at 5 m/s and reaches 30° to 36° at its fastest speed. For `the_stable` and `heavy_nosed` `Handling` says that a small error grows ([D25](#d25-what-a-small-error-of-the-release-does)), and the report gives the tip "more fin at the tail". For `the_basic` it said so too until [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others); since that force its glide in `Handling` turns a small error back, and only the throws at 5 m/s and faster, which are all too fast for it, roll off. No advice of a source covers the roll-off of The Stable at a gentle throw; Fold'N Fly names its cure, a Y shape of the wings, which does not cure it in the model ([Yaw and roll](#yaw-and-roll); [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) says why).

   A test holds the other direction: the presets of which `Handling` says that a small error dies down stay below 30° of bank at the slowest, the level and the fastest speed they take, released 3° off; `the_basic`, which takes no speed gently, at its glide speed.

   We have no measured drift or bank of a real plane for a given release error, so both bounds are ours, and these flights are listed in the test, not fixed. No rule was added to the model against the divergence.
9. **The planes cannot float as slowly as the times of their sources ask.** Since [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) the greatest lift of plain plates matches measured ones (1.19 at `AR` 1 against 1.2 to 1.26), and [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) shows by a hand estimate that no flat plate of these aspect ratios floats for the 4 s of The Basic. Fold'N Fly's times for its planes need about half the glide speed of the presets: 5.5 m in 2.5 s for The Stable. The wide dart reaches a greatest lift of 1.07, Ng et al.'s 1.36 (known limit 5). The account of this item before [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) is in the [archive](../archive/flight-model-rounds-2026-12-10.md#known-limit-9-before-d29).
10. **A stiff plane cannot be thrown like a record plane.** The Champ and Suzanne are thrown at three to five times their glide speed. The stiff model pulls them up with 10 to 30 times their weight: Suzanne thrown level at 20 m/s climbs to 10 m, stalls and lands after 15 m (the record: 69.14 m), and The Champ thrown at 27 m/s and 80° upward turns back over the thrower. Collins says of the real Suzanne that it "climbs on its own by generating lift, and really flies the last third of the flight". Our guess, not verified: the real wings and bends flex flat under the load of the launch. The flexible plane of [D17, step 2](#step-2-flexible-plane) carries such bending; whether it lets a preset fly a record throw has not been measured.

### The trim of the presets

Measured 2026-12-10 with `tests/trim.rs` (the trim tool: it bends the rear of both wings and prints balance, glide, speeds and flights for each setting).

**What the sources say about trim.** No source gives an angle or a width. Blackburn ([paperplane.org/paero.htm](https://web.archive.org/web/2013/http://www.paperplane.org/paero.htm), archived 2013-01-03): "Most 'square' paper airplanes have plenty of weight in the nose, and require some up elevator", and "I like to add a tiny amount of up elevator to the classic pointed nose paper airplanes". Fold'N Fly on The Basic ([page](https://www.foldnfly.com/0.html)): "If it tends to fly sharply upwards, stall, and then drop straight down, try bending the back of the wings down just a little bit". On The Stable ([page](https://www.foldnfly.com/2.html)): "likes to fly in big wide loops". The Exploratorium on the Nakamura lock: "bend up the back of the wings. A little bend goes a long way." 10PaperAirplanes on The Champ: "If it dives, slightly angle the rear of the wings up". Collins trims Suzanne at the trailing edge and gives its dihedral, 165° at the nose and 155° at mid-wing (Make, "World's Best Paper Airplane", archived 2025-01-08).

**The bend.** A hand bends the rear of a wing up along a line from the body to the tip. In a fold program this is a `Bend` along the line from the rear end of the wing fold to a point some way ahead of the rear corner of the wing tip: a wedge that is widest at the tip. Both wings get the same wedge, so the plane stays mirror-symmetric. `front_four` cannot be bent this way: the line would cross the fold of its winglet.

**The choice per preset.** Angle and width are ours in every row; the reason is the flight the source describes.

| Preset | Bend in the preset | The tip of the edge moves | Reason |
|---|---|---|---|
| `classic_dart` | Wedge of 20 mm, 6° up | 2.1 mm up | The smallest bend of this width with which the plane is balanced and takes a range of speeds. With the bend of 1 mm it dived from every throw ([D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)) |
| `front_four` | None | | Glides as folded |
| `heavy_nosed` | Wedge of 20 mm, 8° up | 2.8 mm up | Blackburn's "some up elevator" for a square plane with a heavy nose. It then glides at the speed of an easy throw |
| `nakamura_lock` | Rear corners of 40 mm by 15 mm, 10° up | 2.4 mm up | It then glides at 5.4 m/s, the speed of an easy throw (the Exploratorium: toss it gently first). 10° gives the balance it had with 2° while the fold engine set the bent corner a step off the wing |
| `suzanne` | Wedge of 20 mm, 8° up | 2.8 mm up | Its glide speed, 7.2 m/s, is then close to the mean speed of the record flight, 7.7 m/s (69.14 m in 9 s by Collins' account). 8° gives the balance it had with 4° while the fold engine set the bent edge a step off the wing |
| `the_basic` | Wedge of 40 mm, 6° down | 4.2 mm down | As folded it balances at 17°, near its stall, climbs out of a toss and drops: what its page describes. The smallest bend in steps of 2° with which a toss of 5 m/s glides to the floor |
| `the_champ` | Rear corners of 40 mm by 15 mm, 6° up | 1.5 mm up | In steps of 2° the bend with the best glide ratio, 4.2. Its sink of 1.0 m/s lies in the range Blackburn gives for the planes he builds (0.9 to 1.2 m/s); the 0.76 m/s of his record plane are out of reach |
| `the_stable` | Wedge of 20 mm, 8° up | 2.8 mm up | As `heavy_nosed` |

The flights of the presets with these bends are in [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) and [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart). The bends before [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) and [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) and the flights before and after [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) are in the [archive](../archive/flight-model-rounds-2026-12-10.md#the-trim-of-the-presets-before-and-after).

The flights of the sources against the model are in [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), "The flights of the sources".

The record flights are out of reach, see known limit 10.

### What the model can reach

The answer to "does the model lack lift, has it too much drag, or does it balance wrongly": it balanced wrongly ([D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)). Lift and drag at small angles are what a flat plate can do. The greatest lift was low for aspect ratios of 1 to 1.5 until [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), which also has the drag budget per preset.

**Best glide of each preset at any trim.** A sweep of wedges bent by 0° to 20° gives best glide ratios of 2.95 (`classic_dart`), 3.05 (`front_four`), 3.33 (`heavy_nosed`), 3.52 (`nakamura_lock`), 3.31 (`suzanne`), 2.98 (`the_basic`), 4.07 (`the_champ`) and 3.24 (`the_stable`), measured 2026-12-10 after [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) and [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) and not rerun. [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) has the drag budget. The table of this sweep before [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) and [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), with the least sink, is in the [archive](../archive/flight-model-rounds-2026-12-10.md#what-the-model-can-reach-best-glide-before-d28-and-d29).

Blackburn computes a least sink of 0.76 m/s for his record plane, at 2.6 m/s with a lift coefficient of about 0.7, and says that the planes he builds typically sink at 0.9 to 1.2 m/s ([note 08](../research/08-planes-and-throws.md)). His numbers give a glide ratio of about 3.5 there (derived in note 08). The model's Champ sinks at 0.84 m/s at 3.2 m/s and at 1.0 m/s as trimmed (4.3 m/s, glide ratio 4.2, measured 2026-12-10; the first two numbers are from before [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart)): within his range. Its lift coefficient at least sink is about 0.34, not 0.7 (known limit 9).

Ng et al. report a glide ratio of about 5 at 4.9 m/s for their dart. That number is the distance of hand throws over the launch height, which is not a steady glide, and their dart is the wide one. The model's `classic_dart` glides at 2.5 at its trim (6.9 m/s) and reaches 3.5 at its best angle of 9.5°.

**The glide ratio at trim of the eight presets**, measured 2026-12-10: 2.50 (`classic_dart`), 3.05 (`front_four`), 3.22 (`heavy_nosed`), 3.44 (`nakamura_lock`), 3.11 (`suzanne`), 2.98 (`the_basic`), 4.16 (`the_champ`), 3.24 (`the_stable`). Command, per preset: `cargo run --release -p paper-cli -- --program crates/paper-fold/presets/<name>.ron --speed 5 --elevation 10 --report <file>.json`; the ratio is `1 / tan` of `handling.balance.trim.glide.descent` (degrees) in the file. Older numbers in this page come from earlier states of the model and say so where they stand. The lift of the wide dart against their water tunnel is in known limit 5: 8 % to 16 % low up to 20°, and half of theirs at 36°.

**The polar of the unbent planes.** `polars` of the trim tool prints lift, drag and the centre of pressure of each preset without its bends, with the share of each cause. At 5 m/s:

| Preset | Best lift over drag | at | Drag at zero lift: friction, upright surfaces | Drag at 8°: lattice, edge vortices, friction, upright surfaces |
|---|---|---|---|---|
| `classic_dart` | 3.4 | 10° | 0.019, 0.009 | 0.017, 0.009, 0.018, 0.009 |
| `front_four` | 4.4 | 6° to 8° | 0.020, 0.007 | 0.035, 0.009, 0.020, 0.007 |
| `heavy_nosed` | 4.0 | 8° | 0.022, 0.009 | 0.031, 0.008, 0.021, 0.009 |
| `nakamura_lock` | 3.9 | 8° | 0.020, 0.008 | 0.026, 0.008, 0.020, 0.008 |
| `suzanne` | 3.6 | 8° | 0.021, 0.011 | 0.023, 0.008, 0.020, 0.011 |
| `the_basic` | 3.3 | 10° | 0.018, 0.011 | 0.015, 0.008, 0.018, 0.011 |
| `the_champ` | 4.4 | 6° to 8° | 0.020, 0.003 | 0.029, 0.008, 0.019, 0.003 |
| `the_stable` | 4.0 | 8° | 0.022, 0.010 | 0.033, 0.008, 0.022, 0.010 |

The coefficients refer to the plan area. No single term stands out: at the best glide about half of the drag is the drag of the lift (a plate without suction at its leading edge leans its force back by the angle of attack), a third is friction on both faces, and the keel adds a tenth.

**A hand estimate for a flat plate wing.** A thin plate without leading-edge suction has the drag `C_D = C_D0 + C_L · tan α ≈ C_D0 + C_L² / a`, with `a` its lift slope. Its best glide ratio is `1 / (2 · √(C_D0 / a))`. For a bare rectangular plate of aspect ratio 1.3 at a Reynolds number of 3.4 · 10⁴: `a` = 1.9 per radian (Helmbold's formula), `C_D0` = 2 · 1.328 / √Re = 0.014 (laminar friction on both faces, Blasius), best glide ratio 5.7. A folded plane has more wetted paper than a bare wing: the model counts `C_D0` = 0.023 to 0.032 with the keel and the outer faces of the layers, and its lift slope with the vortex lift of the side edges is 2.1 per radian (The Stable, from 0° to 8°), which gives 4.1 by the same formula; the model's polar has 4.0. So the model's glide follows from its friction and its lift slope by plate theory, and it lies a third below the bare plate because of the keel and layers. The bend that trims the plane costs a fifth of that again (The Stable: 4.0 unbent, 3.2 trimmed). The estimate is ours; we found no measured glide ratio of a folded paper plane at a known trim to hold against it.

## D20: A flight report from the trajectory and the model

Decided 2026-12-10.

After a throw the interface says in one sentence what happened and gives one tip ([interface, D18](../interface/README.md)). The flight crate delivers that as typed data, without words, for any folded plane. Two values:

- `Handling`, from `FlightModel::handling`, once per plane: what the force model says about the plane in steady, straight air.
- `FlightReport`, from `FlightReport::new(&trajectory, &handling, &params)`, once per flight: one class, the events with their times, the numbers, and one tip or none.

Every rule reads the trajectory and the force model. No rule names a kind of plane or a part of one ([D10](#d10-one-rigid-body-with-forces-per-strip), [D11](#d11-normal-force-with-a-moving-centre-of-pressure)): a tip follows from a condition such as "a sideslip of this plane grows", not from "this is a dart".

### Handling values

All are read off the same force model that flies the plane, at zero rotation.

| Value | How it is found | Limits |
|---|---|---|
| Stall angle | The angle of attack of the first peak of the lift, by a scan from 0° in steps of 0.5° at 5 m/s: the scan stops at the first step where the lift falls, and at 45° | None if nothing lifts. A lift counts only above `1e-9 · q · s²` (`q` the dynamic pressure, `s` the size of the plane), the one tolerance for rounding of all handling values ([D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)) |
| Trim | The angle of attack between −15° and the stall angle at which the pitching moment about the centre of mass falls through zero. If there are several, the smallest one at or above 0°; if none lies at or above 0°, the one closest below 0°. Worked out again at the glide speed it gives, because the friction depends on the speed | None if there is no such angle: the plane is tail-heavy |
| Glide at trim | Speed and path angle at which lift and drag at the trim angle balance the weight, at the final trim angle | None if the plane has no lift at its trim. A test releases planes in this glide: speed stays within 1 %, the angle of attack within 0.2° |
| Stall speed | The speed at which the greatest lift equals the weight | Level flight; a plane that sinks steeply is carried by its drag |
| Neutral point | Where the extra lift of a small change of the angle of attack acts, near zero angle and at the trim angle | See below. None for a plane without lift |
| Balance verdict | Nose-heavy without lift; tail-heavy without a trim; balanced if the glide at trim is flatter than 30° below the horizon; otherwise tail-heavy if the trim lies on the slow side of the best glide, nose-heavy if on the fast side ([D26](#d26-the-report-names-the-cause), [D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)) | Follows from the trim, not from the static margin. A balanced plane can still take no speed gently |
| Pull-up and drag from lift | `Handling::pull_up`: the share of the turn of its path that the plane reaches when its lift pulls it up, 0 to 1. `Handling::drag_from_lift`: the share of the drag of the glide that grows with the square of the lift ([D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)) | From small changes about the trim |
| Speeds the plane takes | From the glide at trim and the two values above ([D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)) | None for a plane without a glide and for one whose path dips by more than 30° from a level throw at any speed |
| Yaw stiffness and sideslip stiffness | The yaw torque per radian of sideslip; and the same counting the roll, see below | The first half second after a sideslip. A slow spiral over seconds is not in it |
| Bank after a release error | The largest bank within 1.5 s of a release with 3° of yaw and 3° of bank, flown in open air at the fastest speed the plane takes ([D25](#d25-what-a-small-error-of-the-release-does)) | One release error at one speed; stops counting at 30°. `BankAfterError::NotFlown` if the simulation refuses that release, for example a glide faster than the fastest throw |
| Yaw stability | A small error dies down if the sideslip stiffness is positive and the bank after a release error stays below 30°; it grows otherwise, and also when no flight was flown ([D25](#d25-what-a-small-error-of-the-release-does)) | |
| Lopsided | The air force of straight flight, or the extra lift of a small change of the angle of attack, acts more than 0.2 % of the width beside the centre (or turns the nose with 0.2 % of the length as the arm) | A symmetric plane has a millionth from rounding, the least uneven plane of the corpus a hundredth |

**The balance value and where it is valid.** `Balance` is the value behind the balance drawing of the interface: nose, tail, centre of mass, neutral point, stall angle and trim, as positions along the plane. The neutral point is an idea of linear theory: one point at which the lift of any small change of angle acts. On a thin plate with sharp edges that point moves. Near zero angle of attack the vortex lattice sets it (23 % of the chord for a rectangular wing of aspect ratio 3, wherever the weight is; a test holds this). With a growing angle the separation bubble moves the lift back ([D11](#which-part-of-the-centre-of-pressure-is-geometry-which-is-measurement)), so a plane whose centre of mass lies behind the neutral point of small angles can still balance and glide: the plate of Li et al. does, and so do `front_four` and `the_basic`. The drawing should therefore show the verdict and the trim, and the neutral point only as "where the lift acts at small angles". Beyond the stall angle no neutral point describes the plane.

**The speeds a plane takes.** `SpeedRange` holds the slowest and the fastest speed of a level throw whose path stays within 30° of the horizon, and the speed above which the plane goes over the top. How they are found: [D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag). Until 2026-12-10 they came from Lanchester's phugoid without drag, which gave every plane 0.62 to 1.34 times its level speed and a loop from 1.73 times on.

**Sideslip stiffness.** The static yaw torque alone misjudges slender planes. A plane at an angle of attack `α` that rolls also changes its sideslip, so the sideslip `β` follows `β̈ = −q β · (N cos α − (I_yy / I_xx) · L sin α) / I_yy`, with `q` the dynamic pressure, `N` the yaw torque per radian of sideslip, `L` the roll torque per radian of sideslip (positive if it lowers the wing the plane slips toward) and `I` the moments of inertia about the roll and yaw axes. The bracket is the sideslip stiffness; a sideslip grows if it is negative. Tests release planes with 3° of sideslip in their glide: with a negative stiffness the sideslip reaches more than 10° in 0.2 s, with a positive one it falls below 0.5° in 0.4 s. `front_four` has a negative yaw stiffness and a positive sideslip stiffness: its wings roll it back. The stiffness is not the whole answer: `the_basic` had a positive one and banked by 34° to 86°. The yaw stability therefore also asks a flight ([D25](#d25-what-a-small-error-of-the-release-does)).

### Classes

A flight has exactly one class: the first of this list whose rule holds. The rules look at the flight every 5 ms and at its last sample, so the report does not depend on how finely the flight was recorded (a property test on made-up flights and a test on all corpus flights keep every second and every tenth sample: same class, tip and events).

| Class | Rule | Why this bound |
|---|---|---|
| `FoldedUp` | The flight ended because the plane folded up ([D21](#d21-folded-up-in-the-air)) | |
| `HitCeiling` | The flight ended at the roof or at a beam under it | The roof stops a climb before it becomes anything else |
| `Tumble { turns }` | The plane turned over at least once, and at least as often tail first as nose first | "Up", seen from the plane, has gone three quarters of the way around the pitch axis in one direction; every further whole turn counts once more. A bound of a whole turn would cut through every loop that ends level. Tail first: the angle of attack was beyond 90° for more than a quarter of the way round. A plane that turns over in a steady stream of air flies tail first for half the turn, one that follows its path around never does |
| `Loop { loops }` | The plane turned over nose first | |
| `RolledOver { direction }` | The flight swerved, and the plane rolled over | Rolled over: "up" has gone a quarter turn around the roll axis; the plane stands on a wing tip and its wings carry none of its weight. Swerved: rolled over or turned away, unless a stall began more than 0.1 s before. In 0.1 s a plane flies a few of its own lengths; a stall closer to the swerve than that is part of it |
| `TurnedAway { direction, turn }` | The flight swerved without a roll-over; or the plane never stalled and ended more than 15 % of its distance, and more than 1 m, beside the line of the throw | Turned away: the course over the floor has turned 45° from the line of the throw, so the plane flies more across than along. The 15 % is the bound of the corpus test for the presets; 1 m keeps a sheet that drops at the thrower's feet out. `turn` is the furthest the course turned; a full circle or more is a spiral |
| `RepeatedStalls { stalls }` | Stalled twice or more | Stalled: the angle of attack left the range between plus and minus the stall angle of this plane. Over: it came back inside by the width of the stall transition (6°) or to half the stall angle, whichever is larger (`recovery_angle` in `report.rs`), so a plane that hovers at its stall angle stalls once |
| `StallAndRecovery` | Stalled once and flew nose first again | |
| `StallAndDrop` | Stalled once and was still stalled at the end | |
| `HitWall` | The flight ended at a wall and none of the above holds. In the code (`FlightClass` in `report.rs`) it is tested after the stalls, the swerves and the drift beside the line, just before `Dive`, as this order says | A plane that loops, swerves or stalls and then meets a wall is named after what it did: the wall is where that took it, and the event `Touched` names it ([D26](#d26-the-report-names-the-cause)) |
| `Dive` | The path at the end was steeper than 30° below the horizon and the air carried less than half the weight on average over the flight; or the path at the end was steeper than 60° | The path alone decides, not the speeds the plane takes ([D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise), which also has the history of the rule) |
| `Glide` | None of the above | |

Directions that cannot be followed are not guessed: slower than 0.5 m/s a plane has no direction of flight, and an angle around an axis is followed only while the direction stands 30° or more away from that axis.

The events are `Stalled`, `Recovered`, `Looped`, `TumbledOver`, `RolledOver`, `TurnedAway` (the last two at most once per flight), `Strained`, and as the last one `Touched` or `FoldedUp`. The numbers are the time in the air, the distance along the hall, how far beside the line of the throw the flight ended (positive to the right), the greatest height, speed, angle of attack and path angle at release and at the end, and the glide ratio from the highest point. `Strained` is recorded only when a member folds up under the load of the moment ([D26](#d26-the-report-names-the-cause)).

### Tips

One tip per flight, or none. The class says what went wrong, the handling values say why.

| Class | Tip, first condition that holds |
|---|---|
| `Glide` | The mend of the verdict if the plane is tail-heavy or nose-heavy; `ThrowFaster` if the throw was slower than the plane takes and a throw at its slowest speed carries further; `ThrowSlower` if it was faster than the plane takes and a throw at its fastest speed carries further; else none ([D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise)) |
| `RolledOver`, `TurnedAway` | `EvenOutTheSides` if the plane is lopsided; `AddFinAtTail` if a small error of its release grows; `ThrowSlower` if it was thrown above its fastest speed; else `ThrowStraighter` |
| `Tumble` | `MoveWeightForward` if the plane is tail-heavy; `ThrowSlower` above its fastest speed; `ThrowFlatter` if the throw pointed more than 30° up or down; else `MoveWeightForward` |
| `Loop` | The same three; else `ThrowSlower` without a speed |
| The three stall classes | The same three; `ThrowFaster` below its slowest speed; else `MoveWeightForward`: the plane balances so close to its stall that a throw it should take stalls it |
| `Dive` | The mend of the verdict (`BendTrailingEdgeUp` if nose-heavy, `MoveWeightForward` if tail-heavy); `MoveWeightForward` if it is balanced and takes no speed; `ThrowFaster` and `ThrowSlower` as for a glide, only where the named speed carries further; `ThrowFlatter`; else `BendTrailingEdgeUp` |
| `FoldedUp` | `ThrowSlower`, with the fastest speed the plane takes if the throw was above it |
| `HitCeiling` | `ThrowFlatter` for a steep throw, `ThrowSlower` above the fastest speed, else `ThrowFlatter` |
| `HitWall` | The tip of a swerve if the flight ended far beside the line of the throw; the tip of a loop if it ended behind the throw line; else none |

**The order of the tips.** One rule for every class ([D26](#d26-the-report-names-the-cause)):

1. The plane before the throw, if a handling value blames the plane: lopsided, a small error grows, tail-heavy, nose-heavy. A fault of the plane spoils every throw, and a tip about the throw would send the player to try again in vain.
2. Then the throw: its speed before its direction. The speeds a plane takes are a property of the plane, so a throw outside them fails however it is aimed.
3. If neither the plane nor the throw is to blame by these values, the tip that mends the class in general: weight forward for a stall or a tumble, the trailing edge up for a dive.

Since [D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise) no tip moves the balance against the verdict: a general tip that would (weight forward on a nose-heavy plane, the trailing edge up on a tail-heavy one) gives way to the verdict's own mend, and a plane without lift gets no tip about its balance.

No rule of the model leads to "throw steeper", so there is no such tip. "More fin at the tail" means area that stands upright behind the centre of mass; the tests of [Yaw and roll](#yaw-and-roll) show that it turns a diverging dart into a stable one.

### What the interface has to do

The throw screen maps `FlightClass`, `FlightEvent` and `Tip` to words. The table of [D18](../interface/README.md#d18-one-notebook-style-interface-for-all-screens) has no row yet for a loop, for a stall without recovery, or for a plane that rolls over or turns away without spiralling; its "spiral" is a `TurnedAway` whose `turn` is a full circle or more. To report on a flight it stepped itself, the screen builds a `Trajectory` from the states it kept (a fixed interval apart, the state at the ending as the last one) and steps the flight that `PaperFlight::new` chooses ([D68](flexible-plane.md#d68-one-fold-up-rule-with-and-without-bending); `Stepper::new` in `paper-app`, `throw_stage/flight/in_flight.rs`).

Since 2026-12-10 ([D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag) to [D26](#d26-the-report-names-the-cause)) the screen has to allow for four things. No variant of an enum was added or removed.

- **A balanced plane can have no speeds.** `throw_speeds()` is `None` for `the_basic`, which is `Balanced`. Words such as "no speed range: not balanced" are wrong for it; the reason is that its path dips by more than 30° from every level throw.
- **A glide can carry a tip.** A `Glide` from a throw below the slowest speed has `ThrowFaster`.
- **The yaw words.** `YawStability::Restoring` now means "a small error of the release dies down", `Diverging` "it grows". "A sideslip dies down" says less than the value now checks.
- **No throw without an error.** A plane whose small errors grow must not be shown flying straight from a perfect throw ([D25](#d25-what-a-small-error-of-the-release-does)): every throw of the screen carries a small error of the hand (see [D25](#d25-what-a-small-error-of-the-release-does) for its size).

Since [D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise) four more, again without a new variant:

- **A glide can say "throw slower"**, and a glide of a tail-heavy or nose-heavy plane carries the verdict's mend.
- **A dive is a fall, not a steep end.** "Dived" should say the plane came down steeply and fast; a flight that ends 30° to 60° down after a long glide is a glide now.
- **A tail-heavy plane can have a trim and a glide.** One balanced close to its stall (`glider_layered_leading_edge`) is tail-heavy with a glide 33° steep. Words such as "tail-heavy: balances nowhere" are wrong for it.
- **`Handling` has two new fields**: `gravity`, and `bank_after_error` is a `BankAfterError` in place of an `Angle`.

### The corpus, read

`cargo test -p paper-flight --test report -- --nocapture --test-threads 1` prints one row per flight: every corpus plane at 5, 10 and 15 m/s, thrown 10° upward, cleanly and with 3° of yaw offset and bank. Read again 2026-12-10 after [D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise), 264 flights (in brackets the reading after [D26](#d26-the-report-names-the-cause), before [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) to [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) and [D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise); we did not split the change between them):

| Class | Presets, stiff | Others, stiff | Presets, with the stiffness check | Others, with the stiffness check |
|---|---|---|---|---|
| `Glide` | 25 (12) | 27 (5) | 25 (12) | 27 (5) |
| `Dive` | 2 (13) | 26 (46) | 1 (12) | 26 (46) |
| `RolledOver` | 8 (6) | 42 (42) | 5 (3) | 27 (21) |
| `TurnedAway` | 3 (6) | 5 (5) | 3 (6) | 4 (5) |
| `HitWall` | 0 (0) | 0 (1) | 0 (0) | 0 (0) |
| `StallAndRecovery` | 6 (5) | 7 (8) | 6 (5) | 6 (6) |
| `Tumble` | 1 (2) | 77 (82) | 1 (2) | 41 (42) |
| `Loop` | 1 (2) | 21 (17) | 1 (2) | 8 (10) |
| `RepeatedStalls` | 2 (2) | 6 (5) | 2 (2) | 3 (3) |
| `StallAndDrop` | 0 (0) | 5 (5) | 0 (0) | 2 (1) |
| `FoldedUp` | 0 (0) | 0 (0) | 4 (4) | 72 (77) |

The dives of the presets that were throws outside their speeds are glides now: they came down 31° to 45° steep after a flight in which the air carried most of the weight.

What the presets do in this reading:

- **The presets**: thrown cleanly within the speeds they take they glide. `front_four` takes 2.1 to 3.3 m/s, so all three throws are too fast for it (two stalls, a loop, a tumble). `the_champ` at 10 and 15 m/s stalls once and recovers. `heavy_nosed` at 15 m/s loops, `the_stable` at 15 m/s tumbles, `nakamura_lock` at 10 m/s arrives at 31° and is a dive by one degree. The tip is "throw slower" with the fastest speed in each of these.
- `suzanne` thrown at 5 m/s, below the 5.5 m/s it takes, is a dive with the tip "throw faster, above 5.5 m/s".
- `the_basic` glides from 5 m/s and dives from 10 and 15 m/s, with the tip "more weight in front": it is balanced and takes no speed.

### The presets: balance, speeds and what a small error does

Read 2026-12-10 with `cargo test --release -p paper-flight --test handling -- --nocapture corpus`, after [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) to [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) and with the trimmed presets ([The trim of the presets](#the-trim-of-the-presets) has the same table before and after). Positions are shares of the length behind the nose. The last two columns come from a flight and were read again on 2026-12-11 with the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)), from `paper-cli --report`; the other columns do not depend on it.

| Preset | Centre of mass | Neutral point, small angles | Stall | Trim | Glide at trim | Share of its lift in use | Verdict | Speeds it takes | Goes over the top above | Pull-up | Drag from lift | Bank after a release error | A small error |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `classic_dart` | 52.4 % | 56.4 % | 36.5° | 5.0° | 7.0 m/s, 22° down | 7 % | balanced | 6.0 to 8.7 m/s | 31.9 m/s | 0.60 | 0.18 | 5° | dies down |
| `front_four` | 31.3 % | 19.6 % | 31.0° | 15.4° | 2.4 m/s, 18° | 51 % | balanced | 2.2 to 2.7 | 7.5 | 0.60 | 0.80 | 6° | dies down |
| `heavy_nosed` | 35.4 % | 46.2 % | 28.0° | 6.2° | 5.8 m/s, 17° | 16 % | balanced | 4.4 to 8.2 | 17.8 | 0.78 | 0.28 | 30° | grows |
| `nakamura_lock` | 41.6 % | 43.1 % | 33.0° | 5.8° | 5.4 m/s, 16° | 13 % | balanced | 3.8 to 7.8 | 19.5 | 0.59 | 0.31 | 13° | dies down |
| `suzanne` | 41.2 % | 42.6 % | 34.5° | 5.2° | 7.2 m/s, 18° | 11 % | balanced | 5.4 to 10.2 | 24.4 | 0.70 | 0.25 | 3° | dies down |
| `the_basic` | 52.5 % | 40.1 % | 36.0° | 13.2° | 3.0 m/s, 19° | 33 % | balanced | none | | 0.44 | 0.65 | 26° (30° before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) | dies down (grew before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) |
| `the_champ` | 33.3 % | 32.4 % | 31.0° | 6.3° | 4.3 m/s, 14° | 17 % | balanced | 2.9 to 6.3 | 19.6 | 0.38 | 0.42 | 16° | dies down |
| `the_stable` | 43.4 % | 51.7 % | 27.5° | 6.4° | 5.5 m/s, 17° | 17 % | balanced | 4.1 to 7.8 | 16.5 | 0.80 | 0.29 | 30° | grows |

The speeds are data: `Handling::throw_speeds` gives them for any plane, and the interface can show them or set the default throw from them. A bank of 30° means "30° or more": the count stops there.

Which presets roll off, at which throws, and what the sources say to it: [known limit 8](#d13-validation-before-tuning).

**What a player should be told about each preset**, from these values and the flights above:

| Preset | Throw | What happens outside it |
|---|---|---|
| `classic_dart` | A firm level throw, 6 to 9 m/s: it flies 6 to 11 m | A toss falls short. Thrown harder it climbs first and comes down steeply after 12 to 15 m |
| `front_four` | A push, 2 to 2.7 m/s, level | Faster it rears up, stalls or loops, and leaves the line |
| `heavy_nosed` | An easy throw, 4 to 8 m/s | From 15 m/s it loops. Released crooked at 8 m/s or more it rolls off |
| `nakamura_lock` | An easy throw, 4 to 8 m/s | Faster it climbs and stalls |
| `suzanne` | A firm throw, 5 to 10 m/s | Slower it falls short. Much faster it climbs steeply and stalls |
| `the_basic` | A gentle toss, 3 to 5 m/s, level | Faster it dives or folds up (from 13.5 m/s). It rolls off easily: release it with level wings |
| `the_champ` | A gentle throw, 3 to 6 m/s | Faster it climbs, stalls and recovers |
| `the_stable` | An easy throw, 4 to 8 m/s, with level wings | It rolls off from a crooked release at every speed. From 15 m/s it tumbles |

## D24: The speeds a plane takes, from the phugoid with drag

Decided 2026-12-10. It replaces the drag-free bounds of [D20](#d20-a-flight-report-from-the-trajectory-and-the-model).

**What was wrong.** [D20](#d20-a-flight-report-from-the-trajectory-and-the-model) gave every plane the same band, 0.62 to 1.34 times its level speed, and a loop from 1.73 times on: Lanchester's phugoid of a point without drag that keeps its angle of attack. The flights did not keep that promise. The Champ thrown at 9 m/s and Suzanne at 27 m/s, both above the speed at which they should loop, did not loop. The classic dart thrown at 27 m/s flew 27.8 m and never looped, although its band said it loops above 19.1 m/s. A real plane differs from that point in three ways, and the model has all three:

- **Drag.** It damps the swing, and at a steep glide it is a large share of what carries the plane.
- **The plane gives way when its lift pulls it up.** While the path curves up the plane turns with it. The air then meets its tail from above, and it balances at a smaller angle of attack with less lift. `Handling::pull_up` is the share of the turn that is left, `1 / (1 + g · b / v)`, with `b` the lift lost per pitch rate over the weight: from the pitching moment and the lift per pitch rate and per angle of attack at the trim (the pull-up with a fixed elevator of flight mechanics). It is 0.39 for `the_champ` and 0.82 for `the_stable`: a plane whose centre of mass lies close to its neutral point gives way most.
- **Drag that depends on the lift.** `Handling::drag_from_lift` is the share of the drag of the glide that grows with the square of the lift, from a fit `D = D₀ + k L²` to the forces a little above and below the trim angle. A plane that flies faster than its glide needs less of its lift and loses that much of this drag.

**The rule.** In units of the level speed `v₁` (the speed at which the lift at trim equals the weight) and of `v₁ / g`, a point thrown level at `v` times the level speed follows

```text
λ      = pull_up + (1 − pull_up) · cos θ / v²                lift over v² times the lift of level flight
dv/dt  = −sin θ − v² / ratio · (1 − drag_from_lift + drag_from_lift · λ²)
dθ/dt  = (λ v² − cos θ) / v
```

with `θ` the path angle and `ratio` the glide ratio at trim. It is followed for 6.7 units of time (one and a half swings of the drag-free phugoid, which last `π √2` each) or until the path has gone over the top at 120°. A point that has lost its speed falls. A throw is gentle if its path neither climbs nor dips by more than 30°. `SpeedRange::slowest` and `fastest` are the ends of the gentle throws about the level speed, by bisection; `loops_above` is the speed from which the path goes over the top, searched up to 8 times the level speed. A plane whose throw at its level speed is not gentle has no range.

**How well the point describes the flights.** A test throws each preset level in open air at both ends of its range (the path stays within 35° of the horizon), at 0.8 times its slowest and 1.25 times its fastest speed (it leaves 30°) and at 1.15 times `loops_above` (it climbs steeper than 60°). Measured against the flights of the eight presets, the point misses the largest dip and climb by 0° to 2° up to twice the level speed (`front_four`: 2° to 5°). Further up it is rough:

- `the_champ` goes over the top at 4.3 times its level speed by the point. The flight climbs to 80° there, stands still and falls back; it does not loop at 5 times either.
- `suzanne` loops in flight at 3.0 times its level speed; the point says 3.4.

So `loops_above` says "from here the plane stands on its tail or goes over": the report gives "throw slower" for both. `the_basic` has no range: its path dips by 31° to 32° from a throw at its level speed, because it gives way most to its lift (0.44) and pays most for it (0.64). It glides from a toss all the same; the report then gives no tip.

**Limits.** The point keeps the trim values of the glide at every speed and angle, so it knows no stall: a plane thrown below its slowest speed may stall where the point only dips, and the report names the stall. The release of the point is at the trim angle of attack; a hand releases at any angle.

## D25: What a small error of the release does

Decided 2026-12-10.

**What was wrong.** `Handling::yaw_stability` said "a sideslip dies down" for `the_basic`, from a sideslip stiffness that was positive by a hair, and the plane banked by 34° to 86° when released 3° off. The stiffness describes the first tenths of a second after a sideslip. A plane can pass that and still bank further and further in the turn that follows.

**The rule.** `Handling::bank_after_error` is the largest bank within 1.5 s of a release with 3° of yaw and 3° of bank. The plane is released in its glide attitude at the fastest speed it takes (at its glide speed if it has no range, at 5 m/s if it has no glide), in open air, so that no floor ends the flight. The count stops at 30°. `yaw_stability` is `Restoring` if the sideslip stiffness is positive and that bank stays below 30°, and `Diverging` otherwise. The numbers are ours: 3° is the error of the corpus test, 30° its bound and ten times the error, and the presets that roll off pass 30° within 0.2 to 0.7 s at their fastest speed, while those that come back have less than half of their largest bank left after 1 s.

A test holds the promise for the presets: where the handling says that a small error dies down, a release 3° off at the slowest, the level and the fastest speed the plane takes keeps the bank below 30°, and the flight is neither `RolledOver` nor `TurnedAway`. Five presets pass it; `heavy_nosed`, `the_basic` and `the_stable` are diverging.

**A perfect throw of a diverging plane.** `the_stable` thrown cleanly at 15 m/s was `RolledOver` after 2.1 s. Where the asymmetry comes from: the loads of a mirror-symmetric plane are mirror-symmetric to rounding, about 1e-15 of the air force, and so is its mass. After half a second of flight seven of the presets are 1e-14 m beside their plane of symmetry and banked by 1e-12° (a test holds 1e-9 m and 1e-6°). On a diverging plane that grows: on The Stable tenfold every 0.1 s, so after 1.5 to 2 s it is a bank one can see. Which way the plane goes is decided by the last bit of a sum.

We do not remove this: a pencil on its tip falls too. The fault is the perfect throw, which no hand makes. **The game must not throw without an error.** The throw screen adds a small error of the hand to every throw, so that a diverging plane always shows what it does, and the report then says why ("more fin at the tail"). This is for the throw screen; the flight crate takes the throw it is given. Changed 2026-12-10: the decision said "a small fixed error"; the screen does something else, and this text now says what it does (`release_error` and `released` in `crates/paper-app/src/throw_stage/settings.rs`, with the values in the [interface page](../interface/README.md#throwing)). The error is random, not fixed: it grows with the charge of the throw, because a harder throw is less exact ([D18](../interface/README.md#d18-one-notebook-style-interface-for-all-screens)). The direction is off by 0.5° at the gentlest toss to 4° at a hard throw, in a random direction around the aim. The bank is 1° to 6° and never less than a quarter of that bound, so the wings are never exactly level. There is no yaw offset: the nose stays along the path sideways. The error comes from a seeded generator (the count of throws, the aim and the charge), so the same actions give the same throw on every machine.

`suzanne` is the eighth preset: its folded geometry is not mirror-symmetric (its largest handling offset is 8.9e-6 of its size, against 1e-9 and less for the others). After half a second it is 0.3 mm beside the line and banked by 0.02°. The cause is one layer that lies a paper thickness beside its mirror image, as in the real plane; the flight model counts such a plane as one with two like sides ([D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart)).

## D26: The report names the cause

Decided 2026-12-10. Six calls of the report on preset flights were wrong or said nothing. Each rule below is general and has a test in `tests/report_rules.rs`, `tests/handling.rs` or `tests/fold_up.rs`.

| What was reported | What was wrong | The rule now |
|---|---|---|
| "Glided steadily", no tip, for four presets thrown at 5 m/s, below the slowest speed they take | The plane fell on a steep path to the floor | A path that ends steeper than 30° is a `Dive` unless the plane takes the speed of the throw; 45° for a throw it takes. A `Glide` from a throw below the slowest speed gets `ThrowFaster` |
| "Balanced: should glide" beside "glides at 10.0 m/s, 35° down" | The verdict asked for a glide ratio of 1 | `Balanced` needs a glide flatter than 30°: a glide ratio above 1.73. It holds whatever the trim numbers become. The classic dart is nose-heavy by it |
| "Dived" with `BendTrailingEdgeUp` for a throw slower than the plane takes | The plane was balanced; the throw was too slow | The order of the tips ([Tips](#tips)): the plane only if a handling value blames it, then the speed of the throw. The rule "uses less than a quarter of its lift" is gone |
| "Hit the wall" at −2.0 m for `front_four` | The wall behind the thrower came after a loop | A wall names the flight only if the plane did nothing else. The event `Touched` still names the wall |
| "Strained by 2 times its weight" in ordinary flights | The check recorded every member that was `Undecided` | A strain is recorded when a member folds up under the load of the moment. The lowest such load on a preset is 6 times its weight (`the_champ` at 12 m/s); no preset is strained at 8 m/s |
| A speed band that promised a loop which the flight did not make | The band came from a point without drag | [D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag) |


## D28: The sideways derivatives, checked on plain wings

Decided 2026-12-10. The Stable rolls off in the model, and 5° to 20° of dihedral do not help. On real planes dihedral is the standard cure, so we checked whether a sideways derivative of the model is wrong or missing. `tests/derivatives.rs` builds plain test wings (no paper plane) and holds the results as tests.

**Words.** The **sideslip** `β` is the angle by which the air comes from the side; it is positive while the wing moves toward its right tip. A **derivative** is the change of a force or moment coefficient per radian of `β`, or per unit of a turn rate made dimensionless as `p b / 2V` (roll) or `r b / 2V` (yaw). Forces are divided by `q S`, moments by `q S b` (`q` the dynamic pressure, `S` the plan area, `b` the span). `C_Y` is the side force, `C_l` the roll moment (positive lowers the right tip), `C_n` the yaw moment (positive turns the nose to the right). `Γ` is the dihedral angle. All values are in the axes of the body.

| Derivative | Test wing | Model | Source | Result |
|---|---|---|---|---|
| Lift slope | Rectangles, `AR` 1, 2, 3, 4 | 1.51, 2.51, 3.16, 3.60 | Helmbold: 1.48, 2.60, 3.36, 3.88 | 3 % to 7 % low from `AR` 2 on |
| Roll per sideslip and dihedral, `C_lβ / Γ` | Rectangles with 10° of dihedral, `AR` 1, 2, 3, 4 | −0.161, −0.314, −0.444, −0.552 | Weissinger's method with 15 points: −0.16, −0.31, −0.45, −0.58 (Bird 1950, figure 9, read to ±0.03 to 0.05). Strip theory, `−C_Lα / 4`: −0.38, −0.63, −0.79, −0.90 | Right, and in proportion to the dihedral up to 20° (−0.315 at 5°, −0.312 at 20°, `AR` 2). Strip theory is 1.6 to 2.4 times too large at these aspect ratios |
| Roll per sideslip of a flat wing at lift, `C_lβ / C_L` | Rectangles, `AR` 1, 1.5, 2, 3, at 2° | before −0.77, −0.50, −0.37, −0.25; now −0.38, −0.25, −0.19, −0.125 | Linehan and Mohseni (2019): `−3 / (8 · AR)`, and measured on thin plates at Re 75 000: −0.37, −0.265, (no value), −0.10. Classic theory (Queijo, Weissinger): `−3 / (4 · AR)` | **Was twice too large. Fixed** |
| The same with sweep | Constant chord, (`AR`, sweep) = (2, 30°), (2, 45°), (4, 45°), at 5° | before −0.34, −0.33 and no change with sweep; now −0.29, −0.37, −0.31 | Linehan and Mohseni, equation 11: −0.31, −0.40, −0.31 | **Sweep had no effect. Fixed** |
| Roll damping, `C_lp` | Rectangles, `AR` 1, 2, 3, 4 | −0.103, −0.193, −0.269, −0.333 | Polhamus (1949), equation 15: −0.097, −0.185, −0.262, −0.325. Bird's figure 5c: −0.10, −0.19, −0.26, −0.32 | Right |
| Yaw damping of a flat wing, `C_nr` | Rectangles | −0.006, friction only | With full suction at the leading edge Toll and Queijo (1948, NACA TN 1581) have −0.02 to −0.05 times `C_L²`; a thin plate has no such suction | Small either way |
| Side force of a keel, over the keel's own area | A plate 20, 40, 60 mm deep below a wing of `AR` 2 and chord 100 mm | −0.58, −1.14, −1.60; it acts at 0.14 to 0.19 of the keel's length | Helmbold's slope for twice the keel's aspect ratio (the wing closes the upper edge): −0.62, −1.21, −1.74 | 6 % to 8 % low |
| Yaw moment of a fin, `C_nβ` | A fin of 4 cm × 4 cm on a boom, arm 0.62 and 0.98 of the span | +0.074, +0.117 | Its side force times its arm: +0.076, +0.119 | Right: the nose turns into the wind |
| Yaw damping of that fin, `C_nr` | The same | −0.110, −0.268 | `2 · (l/b)² · C_Yβ` (Campbell and McKinney 1951, equation 29), with one arm taken to the three-quarter point of the fin: −0.107, −0.254 | Right |
| Yaw damping of an upright plate about its middle | Plates with depth over length of 0.1 to 0.6 | −0.056 to −0.216 | Slender-wing theory, `−π/4 · AR`: −0.079 to −0.471; it holds only as `AR` goes to zero | 0.7 of it at 0.1, 0.46 at 0.6. With 12 panels along the chord in place of 4: −0.068 to −0.243. We read no value of lifting-surface theory for this: **unverified** |

Sources, read 2026-12-10: Bird, NACA Report 969 (1950); Polhamus, NACA TN 1862 (1949); Campbell and McKinney, NACA TN 2409 (1951); Toll and Queijo, NACA TN 1581 (1948); Linehan and Mohseni, "Theoretical Prediction of Roll Moment due to Sideslip for Thin Low-Aspect-Ratio Wings", AIAA Journal 57(4), 2019, DOI 10.2514/1.J057160. We did not open Etkin, Nelson or DATCOM.

**The answer on dihedral.** The dihedral of the model was right before this decision and is unchanged: it matches Weissinger's method within 5 %. Two other derivatives were wrong, and both are fixed in the lattice, for every plane:

1. *The legs of a horseshoe vortex carry half their force.* A leg lies along the flow and carries force only in sideslip. With the full force a flat wing rolled out of a sideslip twice as hard as measured (known limit 3 until today). Linehan and Mohseni explain the measured half: of the two vortices along the side edges only the one on the lee side stays over the wing and carries force. A fixed lattice does not know which leg that is, so every leg carries half. For a wing with two sides that is the same roll moment. **Our choice:** half on every leg, in place of all on the lee side.
2. *The bound pieces follow the sweep.* The bound piece of a panel lay across its strip at a right angle, and the legs ended on a staircase, so a swept wing rolled no more than a straight one. Now the bound piece joins the quarter points on the two edge lines of the strip (see [the lattice](#attached-flow-the-vortex-lattice)). The lift slopes of rectangles are unchanged, those of deltas fall by 3 % (0.728, 1.288, 1.778, 2.195, 2.855 at `AR` 0.5 to 3; Polhamus' chart: 0.85, 1.35, 1.9, 2.25, 2.85).

Neither fix makes The Stable fly straight. The reason is below.

**The modes of The Stable.** `modes` of the trim tool linearises the sideways motion about the glide: four states (sideways speed, roll rate, yaw rate, bank), a matrix from simulation steps of perturbed releases, and its four roots. A root with a negative real part is a motion that dies down, one with a positive real part grows; a pair of complex roots is a swing.

| The Stable | Balances at | Roots, 1/s | Reading |
|---|---|---|---|
| As published (5° of dihedral), before the fixes | 6.1° | −33.9, −20.6, +5.1 ± 3.1i | |
| As published, now | 6.4° | −33.0, −19.6, +4.9 ± 2.8i | Roll rate halves in 0.02 s; a swing that doubles in 0.14 s |
| No dihedral, before the fixes | | two real roots, +3.2 and +8.1 | Two motions that grow without a swing |
| 20° of dihedral, before the fixes | | +5.0 ± 5.2i | |
| 15° of dihedral and the wedge bent by 26° | 12.2° | +1.05 ± 7.7i | Doubles in 0.66 s |
| 25° of dihedral and the wedge bent by 26° | 13.2° | +0.93 ± 7.9i | Doubles in 0.74 s; banks by 28° after a release 3° off |

The derivatives of the published plane at its glide: `C_Yβ` −0.44, `C_lβ` −0.127, `C_nβ` −0.080, `C_lp` −0.23, `C_nr` −0.17. By surface, measured before the fixes: each wing half gives `C_lβ` −0.095 and `C_nβ` +0.009; the keel gives `C_Yβ` −0.37, `C_lβ` +0.05 and `C_nβ` −0.10, because its side force acts 35 mm ahead of the centre of mass and 19 mm below it.

So the model has the dihedral effect (`C_lβ` is negative and grows with the dihedral). What it lacks is yaw stiffness: `C_nβ` is negative. The usual three sideways modes of an aircraft (roll subsidence, spiral, Dutch roll) presuppose that the nose turns into the wind. Here it turns away. Dihedral rolls the plane out of the sideslip, and the bank then pulls the path toward the slip, which works against the growth: the two real growing roots become a swing, and with much dihedral and a slow glide the swing grows five times more slowly. Within what we tried it does not stop growing. Dihedral cures a spiral; this is not a spiral.

The keel's side force acts at 22 % of its length; the centre of mass lies at 43 % of the plane's length. Measured slender plates put the force there too ([Yaw and roll](#yaw-and-roll): Wadlin et al., Lamar), and the keel below a test wing agrees with lifting-surface values (table above). The yaw stiffness of the presets, `C_nβ`: `suzanne` +0.155 and `classic_dart` +0.087 (keels that deepen toward the tail), `the_champ` −0.004, `nakamura_lock` −0.013, `front_four` −0.016, `heavy_nosed` −0.028, `the_stable` −0.080, `the_basic` −0.238. The three for which `Handling` said that a small error grows are the last three; since [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) `the_basic` banks by 26° after the release error, below the bound of 30°, and its verdict is "dies down" although its yaw stiffness is the most negative.

**What saves the real plane** we do not know. We found no measurement of the yaw moment of a paper plane with a keel. Blackburn writes that the fuselage "acts like the vertical stabilizer" and that he "rarely witnessed any Dutch roll problems" ([paperplane.org/paero.htm](https://web.archive.org/web/2013/http://www.paperplane.org/paero.htm)); Fold'N Fly says of The Stable itself that it may "flip upside down" and names the Y shape. Candidates without a source: a keel whose two layers stand apart (tried in the model, it changes little, see Yaw and roll), paper that twists under the load, a throw that is over before the swing has doubled a few times. **Unverified**, and no rule was added for it. The preset keeps its shape.

**Tests moved by the two fixes.** The lattice test of the flat wing in sideslip now expects `−3 / (8 · AR)`. The test of the guard on the power of the air loads has a new motion (a sheet of two squares raised by 75°): with half the force on the legs the old motion no longer gains energy. Two corpus flights are listed as slower than paper sinks, and the lists of the preset flights changed by four entries (`tests/corpus_flights.rs` has the numbers).

## D29: Narrow wings keep their lift to a larger angle, and what limits the glide

Decided 2026-12-10. Two questions: is the greatest lift of the model right (known limit 9), and what costs the glide ratio.

**The stall angles of Torres and Mueller, read again.** Ortiz et al. (2015, table 1) give the angles of Torres and Mueller as the highest angle for which the equations of attached flow are valid. We had used them as the middle of the blend, the angle at which half of the attached lift is gone. A plate of aspect ratio 1 then lost its lift from 20° on and reached a lift coefficient of 0.90 at 26°; measured plates reach 1.2 at 37°. Now the angle of the table is the one up to which the flow is attached: the blend has 95 % attached flow there, and its middle lies 1.5 widths (9°) higher. For a plate without ends the same point is 14° − 9° = 5°, so

```text
α_s(AR) = α_s + t(AR) − 5°          the middle of the blend for a surface of aspect ratio AR
```

with `t` from the table in [Narrow surfaces](#narrow-surfaces). The table goes on to `AR` 2 (13°, from the same source). Beyond 2 there is no value; `t` falls toward 5° as `5° + 8° · 2 / AR` (**our assumption**). The shift of the centre of pressure ([D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)) counts the angle of attack times `α_s / α_s(AR)`. No number was fitted to a plate or a plane.

**Greatest lift of flat plates**, model against measurements at Reynolds numbers of 10 000 to 100 000 (`plate_polars` of the trim tool, Re 52 000):

| Plate | Model before | Model now | Measured |
|---|---|---|---|
| Rectangle, `AR` 0.5 | | 1.10 at 36.5° | 1.13 at 38° (Mizoguchi et al. 2016); 1.15 at 43° (Okamoto and Jinba) |
| Rectangle, `AR` 1 | 0.90 at 26° | 1.19 at 32° | 1.2 at 37° (Mizoguchi); 1.26 at 38° (Okamoto and Jinba) |
| Rectangle, `AR` 1.5 | 0.58 | 0.88 at 22° | 0.88 at 20° (Mizoguchi) |
| Rectangle, `AR` 2 | | 0.89 at 20° | 0.79 at 19° (Okamoto and Jinba); 0.72 (Mueller) |
| Rectangle, `AR` 3 | | 0.84 at 17.5° | about 0.8 at 20° (Shields and Mohseni) |
| Rectangle, `AR` 4 | | 0.83 | 0.81 (Okamoto and Jinba); 0.60 to 0.63 (Ananda et al.) |
| Rectangle, `AR` 6 | | 0.85 at 15° | 0.72 (Mueller) |
| Delta, `AR` 1 | | 1.12 at 32.5° | 1.21 at 36° (Okamoto and Jinba) |
| Delta, `AR` 2 | | 0.83 at 21° | 1.25 at 32° (Okamoto and Jinba) |

Up to `AR` 1.5 the model is within 6 % of the measured greatest lift and reaches it up to 6° early. From `AR` 2 on it is 2 % to 24 % high, and a third above Ananda et al. at `AR` 4: the table's own 13° at `AR` 2 and our rule beyond it err on the high side. The delta of `AR` 2 reaches two thirds: a swept edge of a wide wing gets too little vortex lift ([Narrow surfaces](#narrow-surfaces) says so already). The lift below the stall, `AR` 1 at 10°, 15°, 20°, 30°: model 0.34, 0.55, 0.78, 1.17; Mizoguchi 0.37, 0.60, 0.85, 1.10. **How we know the measured values:** a research pass read them off the figures of the papers on 2026-12-10, to about ±0.05; we read Ortiz et al. and Mizoguchi et al. in text copies and did not check each figure a second time. Torres and Mueller (2004) itself, Pelletier and Mueller (2000) and Okamoto and Azuma (2011) were not opened: nothing here rests on them directly.

The wide dart of the corpus against the water tunnel of Ng et al.: [known limit 5](#d13-validation-before-tuning).


**The centre of pressure, the rest of [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later).** With the new stall angles the centre of a rectangle of `AR` 1 lies at 0.28, 0.32, 0.35 of the chord at 10°, 15°, 20° (measured 0.21 to 0.25, 0.25 to 0.29, 0.29 to 0.33; table in [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)): 0.02 to 0.07 too far back, 0.03 to 0.09 before. Without any shift the model has 0.26, 0.29, 0.32, so two thirds of what remains is not the shift: the vortex lift of the side edges acts at mid-chord of each strip, and we have no source for another place. What the shift costs in trim: without it the presets that balance at 5° to 6° balance 0.1° to 0.6° higher, with glide ratios within 0.05; `the_basic` (13°) balances 2.5° higher and `front_four` (15°) 6° higher, with glide ratios of 2.7 and 2.3 in place of 3.0 and 3.1 (`budget` of the trim tool, last two lines per plane). So the rest matters for the two presets that fly at a large angle, in the direction of an earlier stall, and hardly for the others.

**What limits the glide ratio.** `budget` of the trim tool sets a hand estimate beside the model for each preset. The hand estimate is a flat plate of the preset's aspect ratio at its Reynolds number: friction of both faces, `2 · 1.328 / √Re + 0.008` (laminar flow plus the measured excess, see [Friction](#friction)); the same friction on the area of the upright surfaces as seen from the side; an edge as thick as all layers of the sheet over the whole span with a drag coefficient of 1 (more than any preset has); and the drag that comes with the lift of a plate without suction at its leading edge, `C_L · tan α = C_L² / a` with Helmbold's lift slope `a`. That is a **span efficiency** (the `e` in `C_L² / (π · AR · e)`) of `a / (π · AR)`: 0.46 to 0.49 for these planes. The best glide ratio is then `½ · √(a / C_D0)`.

| Preset | `AR`, Re | By hand: plate alone | By hand: with the upright area (and the edge) | Model, no bends | Model without the drag of the upright surfaces | Model with laminar friction alone | Model as published, best | Where it balances |
|---|---|---|---|---|---|---|---|---|
| `classic_dart` | 0.61, 84 000 | 3.7 | 3.1 (3.0) | 3.6 | 4.3 | 4.8 | 3.5 | 2.5 at 5.0° |
| `front_four` | 1.06, 22 000 | 3.9 | 3.5 (3.4) | 3.9 | 4.6 | 4.7 | 3.9 | 3.1 at 15.4° |
| `heavy_nosed` | 1.27, 41 000 | 4.7 | 3.9 (3.7) | 4.1 | 4.8 | 5.2 | 3.7 | 3.2 at 6.3° |
| `nakamura_lock` | 0.96, 50 000 | 4.2 | 3.6 (3.5) | 3.9 | 4.6 | 5.0 | 3.8 | 3.4 at 5.8° |
| `suzanne` | 0.93, 63 000 | 4.3 | 3.5 (3.4) | 3.8 | 4.6 | 4.9 | 3.7 | 3.1 at 5.2° |
| `the_basic` | 0.54, 41 000 | 3.2 | 2.5 (2.4) | 3.1 | 3.8 | 3.8 | 3.2 | 3.0 at 13.2° |
| `the_champ` | 1.11, 44 000 | 4.4 | 4.1 (4.0) | 4.3 | 4.7 | 5.5 | 4.2 | 4.2 at 6.3° |
| `the_stable` | 1.28, 39 000 | 4.6 | 3.8 (3.6) | 4.1 | 4.9 | 5.2 | 3.6 | 3.2 at 6.4° |

Read: the model glides 0.2 to 0.6 better than the hand estimate with the upright area, because the vortex lift of the side edges adds lift slope. Plain plates in the model glide as measured ones do: best lift over drag 3.9, 4.7, 5.4, 5.9 at `AR` 0.5, 1, 1.5, 2, against 2.8 to 3.6, 4.2 to 4.4, 5.4 and 6.2 (Mizoguchi; Okamoto and Jinba). So the glide ratio of 3 to 4 is what flat plates of these shapes do. The terms, one at a time:

- **No suction at the leading edge.** This is the largest term and it is measured: the drag of Mizoguchi's plate of `AR` 1 follows `C_L · tan α`. It caps a bare plate of `AR` 1 near 4.5.
- **The friction beyond laminar flow** (0.008) costs 0.7 to 1.2 of glide ratio. It is the measured drag of thin plates at zero lift, 0.015 to 0.03 at these Reynolds numbers.
- **The upright surfaces** (keel, winglets) carry friction only, 0.004 to 0.012 on the plan area, and cost 0.35 (`the_champ`) to 0.8. Nothing counts a keel as a plate across the flow while the plane does not slip.
- **The bends** cost up to 0.5, and a plane that balances below its best angle loses up to 1.0 more (`classic_dart`: 2.5 at 5°, 3.5 at 9.5°).
- **The blend** costs nothing at the best glide: with the flow attached at every angle the numbers are the same to two digits.
- **The vortex lift** has its force along the normal of the plate, like the rest of the lift, so it brings its drag. Dropping that drag would give 4.5 to 5.2, at angles of 10° to 27°; no measured plate does that.
- **Inner layers** carry no friction: a layer within 2 mm of a larger one is covered.
- **The shift of [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later)** moves the balance, not the polar (see above).

Ng et al. report "about 5" for their dart. That is the distance of hand throws over the launch height, which contains the energy of the throw; their balance gave 3.6 to 4. The float times of Fold'N Fly are out of reach of any flat plate: The Basic has a wing loading of 2.1 N/m², and to stay up 4 s from a child's throw it would have to sink at about 0.5 m/s. By hand its least sink is 1.4 to 1.6 m/s; the model has 1.0 m/s, at a lift coefficient of 0.5. The method behind the 4 s is not stated on the page: **unverified**.

**The presets after [D28](#d28-the-sideways-derivatives-checked-on-plain-wings) and [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)** fly as in the table of [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) for `nakamura_lock`, `suzanne` and `the_champ`, and as in the [archive](../archive/flight-model-rounds-2026-12-10.md#d29-the-presets-before-and-after) for the other five, whose numbers [D30](#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) did not change.

**The classic dart.** Its corners were bent by 4°, a rise of 1 mm, which no hand would call a bend. The model called it nose-heavy, it had no range of speeds, and every throw read "dived". Now the trailing edge of each wing is bent up by 6° along the line from the rear end of the wing fold to the point 20 mm ahead of the rear corner of the tip, the same wedge as on the other presets; the edge rises by 2.1 mm at the tip (theirs: 1.4 to 2.8 mm). It is the smallest bend of this width, in steps of 1°, with which the plane is balanced and takes a range of speeds; at 7° and 8° a level throw at 9 m/s already ends in a dive. Clean throws from 1.5 m (`throws` of the trim tool), measured again 2026-12-11 with the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)), which moves them by 0.1 m at most:

| Throw | 6 m/s | 7 m/s | 8 m/s | 9 m/s | 10 m/s | 12 m/s |
|---|---|---|---|---|---|---|
| Level | 5.9 m, 1.1 s, glided | 7.6 m, 1.3 s, glided | 9.4 m, 1.6 s, glided | 11.2 m, 1.9 s, glided | 12.8 m, 2.1 s, glided | 14.9 m, 2.5 s, glided |
| 10° down | 4.8 m, 0.8 s, glided | 6.1 m, 1.0 s, glided | 8.0 m, 1.2 s, glided | 10.3 m, 1.5 s, glided | 12.5 m, 1.9 s, glided | 15.5 m, 2.4 s, glided |

Above 9 m/s the flights end 33° to 38° below the horizon after a climb; the throw is faster than the plane takes. The table read "dived" there until the class rule of [D36](#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise) read the path alone; on average the air carries at least half of the weight in these flights, so they are glides by that rule, before [D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) as after it. Fold'N Fly's 12.5 m in 1.4 s: the distance is met at 10 m/s, the time is not (1.9 to 2.1 s), because the bent dart climbs and slows down where the unbent one flew an arc. No bend gives both: a flight of 12.5 m in 1.4 s has a mean speed of 8.9 m/s, above the speeds a dart takes that glides from a firm throw. We chose the flight a person calls good from a firm throw, and keep the distance.

**The flights of the sources**, the throw that comes closest from 1.3 m (`fit` of the trim tool; the column up to 8 m/s with `SPEEDS=3,4,5,6,7,8`), measured again 2026-12-11 with the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)):

| Preset | Source | Nearest throw up to 8 m/s | Nearest throw up to 12 m/s |
|---|---|---|---|
| `heavy_nosed` | 7.4 m, 2.4 s | 8 m/s, 20° up: 8.0 m, 1.9 s | 11 m/s, 30° up: 6.7 m, 2.3 s, stalled once |
| `the_stable` | 5.5 m, 2.5 s | 8 m/s, 30° up: 6.3 m, 1.9 s, dived | 12 m/s, 40° up: 5.0 m, 2.4 s, with a loop |
| `classic_dart` | 12.5 m, 1.4 s | 8 m/s, level: 9.0 m, 1.5 s | 10 m/s, 10° down: 12.0 m, 1.8 s |
| `the_basic` | 2.6 m, 4.0 s | 8 m/s, 50° up: 2.9 m, 1.9 s, stalled once | none comes closer |

**Corpus planes with the centre of mass far behind the neutral point** (20 % to 33 % of the length) tumble since [D23](#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later), where they glided before: the model's centre of pressure no longer moves half a chord back by 20°, which held such sheets in a glide, and measured plates do not show that move. We have no flight of a real sheet of these shapes to compare with. The five planes and their flights are in the [archive](../archive/flight-model-rounds-2026-12-10.md#d29-the-corpus-planes-that-tumble-more-since-d23).

**`suzanne` is not mirror-symmetric**, by 0.13 mm (`mirror_error` of the trim tool; all other presets: 1e-15 m). The numbers of the preset are symmetric. The cause is the fold: its two nose flaps (steps 2 and 3) reach across the centre line and overlap, and the second lies on the first. After the centre fold one half has that layer one paper thickness (0.125 mm) further from the plane of symmetry than the other. A real Suzanne has the same step. The fold engine stacks the layers as paper does; nothing is wrong in it or in the preset.

## D30: A bent facet has one height, a turned frame, sides one paper thickness apart

Three things that the fold side brought up, 2026-12-10. None changes the force model.

**A bent facet has one height.** The fold engine gives every facet the height of the highest pile under it. A bend line cuts a facet in two parts, and each part got a height of its own: where the wing lies on the folded nose and its bent rear does not, the rear stood a step beside the wing at the bend line, 1.6 mm on The Champ ([D22](#d22-paper-that-goes-on-across-a-line-is-one-surface), "A joint across a pile"). The fold agent wrote the fix: the parts of one facet share its height, and a facet lies on another if a part of it lies on a part of the other (`levels_of_parts` in `paper-fold/src/shape/stack.rs`). It is applied here with one change. The patch looked every pair of facets up in a growing list, so shaping a packet of 1242 facets took 69 s (the timing test of `paper-fold` allows 1 s); with a table of the pairs it takes 40 ms. A test in `stack.rs` holds the rule: a sheet whose left half lies on a pile, cut in the middle, has one height.

Three presets have a bend line across the edge of a pile: `nakamura_lock`, `suzanne` and `the_champ`. Their bent rear had stood a step off the wing, and in the flight model that worked like a larger bend.

So the angles of their bends had been chosen on geometry that was wrong. They are set anew by one rule: the angle, in steps of 2°, with which the plane balances nearest to where it balanced with the step, so that the planes fly as they did when their trim was chosen and their flights were judged. Angle and width stay our choice, and the lines of the bends are the same. The reasons of the first choice ([The trim of the presets](#the-trim-of-the-presets)) still hold. `nakamura_lock`: 10° at the corner (4°: 3.7° and 6.7 m/s; 8°: 5.2°, and a throw at 9 m/s dives; 12°: 6.4°). `suzanne`: 8° (6°: 4.5° and 7.75 m/s, which is nearer to the 7.7 m/s of the record flight but 0.9° off the old balance; 10°: 5.9°). `the_champ`: 6° at the corner, which is also the bend with the best glide ratio (4.12, 4.16, 4.15 at 4°, 6°, 8°); a small error of the release dies down again (at 2° without the step it grew). The edges now rise by 2.4, 2.8 and 1.5 mm, which a hand can make; the 0.5 mm of the 2° bends were not what the plane flew with.

The same throws as in the table of [D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide), 10° upward from 1.8 m, measured again 2026-12-11 with the force of the turning air ([D103](#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others); `tests/corpus_flights.rs` prints them):

| Preset | 5 m/s lands after | 10 m/s lands after | 3° off at 5 m/s: bank, beside | Bank after a release error |
|---|---|---|---|---|
| `nakamura_lock` | 6.2 m, 1.5 s | 10.9 m, 2.5 s | 11°, 0.3 m | 13° |
| `suzanne` | 5.1 m, 1.1 s | 13.6 m, 2.4 s | 4°, 0.2 m | 3° |
| `the_champ` | 7.2 m, 2.0 s | 10.6 m, 2.7 s | 13°, 0.6 m | 16° |


**A frame written as turned.** A program names the plane frame by an axis and a direction for up. For a plane folded by hand the fold screen writes the frame it finds as `Up::Turned { pitch, roll }` ([folding](../folding/README.md)). The flight model has no part in this: its body axes are the plane frame of the `PlaneGeometry`, it reads the corners of the panels in that frame and nothing of the orientation of a program. `tests/frame.rs` holds it from end to end. The classic dart with its frame written in three more ways (the same axis and up turned by a quarter turn; the axis from nose to tail and the nose pitched over the top or under by half a turn) has the same balance and glide and lands where the preset lands, to 1e-6 m, from a clean throw and from one released 3° to the right; that throw ends on the right. With the keel up the same dart has no glide.

**Sides one paper thickness apart.** `suzanne` is not mirror-symmetric by 0.13 mm ([D29](#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)): its two nose flaps overlap, and the later one lies on the earlier one, as with real paper. The flight model has to count such a plane as one with two like sides. It does: `Handling::lopsided` asks whether the air force of straight flight acts more than 0.002 of the width beside the centre (or of the length, for the yaw). `suzanne` has 8.9e-6. A test sets a whole wing half of a dart one paper thickness higher, further out, and both: the largest offset is 1.3e-4 on a dart of 28 cm and 6.4e-4 on one of 5.6 cm, a tenth to a fifth of the step's share of the width. The bound stays as it is; the test and a note at the constant hold the case.

## D36: The class reads the path, the verdict decides every tip, a speed tip keeps its promise

Decided 2026-12-10, after a review of the flight report ([D20](#d20-a-flight-report-from-the-trajectory-and-the-model), [D26](#d26-the-report-names-the-cause)). Five rules.

**1. A dive is read off the path.** A flight is a `Dive` if its path at the end is steeper than 30° below the horizon and the air carried less than half of its weight on average over the flight; or if its path at the end is steeper than 60°. The share carried is

```
carried = 1 − 2 · (y₀ − y₁ + v₀ · T) / (g · T²)
```

with `y₀` and `y₁` the heights at release and at the end, `v₀` the upward speed at release, `T` the time in the air and `g` gravity. It is one less the steady downward acceleration, over `g`, that takes a stone thrown the same way to the same height in the same time. A stone without drag has 0, a steady glide 1, a plane that pitches into the floor less than 0.

Why: until now a path that ended 30° to 45° down was a dive if the throw lay outside the speeds the plane takes and a glide if inside. The class then flipped with the throw speed where the path did not change: the classic dart was a glide at 8.70 m/s and a dive at 8.75 m/s. The end angle and the share carried both change smoothly with the throw, so the new class changes only where one of them crosses its bound.

The bounds are our choice. 30° is the bound of a gentle swing and of a balanced glide (`STEEP` in `handling/mod.rs`, one constant for the three rules). 0.5 is read from the presets: thrown at 3 m/s, below the speeds they take, five presets carry 31 % to 58 %; thrown within their speeds they carry 50 % and more, the least on a lob 25° up. The bound lies where the two meet, so such lobs are close calls (see below). 60°: the steepest end of a glide of the presets is 45°; a plane that noses over out of a fast throw ends at 70° to 90°.

Tests: `tests/report_rules.rs` has made-up flights on both sides of each bound and shows that the class no longer depends on the speeds the plane takes. `tests/report_grid.rs` throws each preset at 3 to 15 m/s in steps of 0.05 m/s, 10° up. Between neighbours the class may change from glide to dive or back only where the path crosses a bound of this rule, and no class changes between two throws whose distance, time and end angle agree within 1 cm, 5 ms and 0.1°. The sweep has 5 such changes, each at a bound. Any bound on a measure that changes smoothly must flip between some pair of neighbours; the test asks that the flip lies where the path changes, not that there is none.

The cells near the bound of 0.5 are close calls (presets, speed and elevation, share carried, class): `classic_dart` 3 m/s level, 0.50, dive; `classic_dart` 5 m/s 25° up, 0.49, dive; `heavy_nosed` 5 m/s 25° up, 0.50, dive; `the_stable` 5 m/s 25° up, 0.51, glide; `suzanne` 7 m/s 25° up, 0.53, glide; `nakamura_lock` 3 m/s 10° up, 0.54, glide.

**2. A speed tip keeps its promise.** For a `Glide` or a `Dive`, "throw faster" or "throw slower" names a speed only if the plane's own numbers carry a throw at that speed further than this flight went. The numbers are the point of Lanchester's phugoid with drag that stands for the plane in the speed range ([D24](#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag)), flown to the floor from the same height and elevation (`Handling::reach`). "Further" means further than both the flight and the point at the speed of the throw; a point that goes over the top has no reach. A glide can now get "throw slower" as well as "throw faster".

In the point model a faster throw carries further until it goes over the top. So "throw slower" is given for a glide or a dive only where the point at the throw speed goes over the top. In the grid of the presets at 3 to 15 m/s and 0°, 10° and 25° up no glide gets it. The classic dart thrown at 9 to 15 m/s was a dive with "throw slower than 8.7 m/s" after 11 to 17 m; by its own numbers a throw at 8.7 m/s carries it no further. It is a glide without a tip now. The other classes keep their speed tips unchecked: there the speed names the cause of a stall or a loop, not a longer flight.

**3. The verdict reads the side of the best glide.** A plane without lift is nose-heavy: it glides no flatter than it falls. Without a trim it is tail-heavy. With a glide flatter than 30° it is balanced. Otherwise it is tail-heavy if it balances on the slow side of its best glide and nose-heavy if on the fast side. The side test is `tan α_trim > tan γ / 2` for tail-heavy, with `α_trim` the trim angle and `γ` the glide angle. It rests on the textbook result that at the best glide the drag that grows with the lift equals the drag that does not (for example Anderson, *Introduction to Flight*, the conditions for the greatest `L/D`; not checked for this page). On a thin plate the part that grows with the lift is the tilt of the normal force, `tan α`, so at the best glide `tan γ = 2 tan α`. A test checks the side against the polar of every corpus plane; it agrees wherever the trim lies more than 1° from the best glide (the polar is read in steps of 0.5°).

Why: a rule that calls every steep glide nose-heavy gives the tip "bend the trailing edge up", which pushes a plane trimmed close to its stall further toward it. The new rule changes one verdict of the 44 corpus planes: `glider_layered_leading_edge`, trimmed at 31.8°, stall 35°, best glide at 8.5°, glide 32.9° steep, from nose-heavy to tail-heavy.

**4. The verdict decides every tip.** `Tip::contradicts` says which tip contradicts which verdict: weight forward on a nose-heavy plane, the trailing edge up on a tail-heavy one. The rule and the tests use that one function. In a glide and a dive the verdict's mend comes first ([D26](#d26-the-report-names-the-cause)); in every class a general tip that contradicts the verdict gives way to the mend. The review found 223 contradictions on its grid. `tests/report_grid.rs` throws every corpus plane at 8 speeds (2 to 20 m/s), 5 elevations (−20° to 45°) and 3 pitches (0°, 5°, 15°), 5280 throws, and requires none.

**5. Smaller fixes.**

- One tolerance for rounding (`ROUNDING` in `handling/steady.rs`, `1e-9 · q · s²`) decides whether a force is lift: in the stall scan, the neutral point, the glide and the lift check. Without it, rounding gave an upright panel a stall at 2°. A plane without lift has no stall, neutral point, trim, glide or speeds, its numbers are finite, and the report gives it no tip about its balance.
- `Handling::bank_after_error` is `BankAfterError::Flown(angle)` or `BankAfterError::NotFlown`. A yaw verdict without a flight is now a value of its own; `NotFlown` counts as "a small error grows".
- `Balance::static_margin` is `None` for a plane without length.
- The glide of the trim belongs to the final trim angle; before, it could be the glide of the angle of the pass before.
- `Simulation::energy_guard` counts the steps in which the guard of [D11](#the-blend) acts. The counts are in [D11](#d11-normal-force-with-a-moving-centre-of-pressure), "How often the guard acts".

What stays open: the speed tips of the stall, loop and tumble classes are not checked against the plane's numbers; the bound 0.5 rests on the eight presets; the grid tests add about two minutes to `cargo test -p paper-flight` (measured 2026-12-10, not rerun).

## Tunable parameters

The numbers of the force model that have a measured range live in one `AeroParams` struct: stall angle, width of the transition, rotational lift, shift of the centre of pressure, extra friction. Their start values and sources are in the table of [D11](#parameters). The flight screen can show them in a debug panel, so the effect of each one can be explored. The layout of the lattice is fixed in the crate, because it follows from the convergence study and not from measurement.

Changed 2026-12-09: `C_90`, the number of strips and the number of stations are no longer parameters. `C_90` follows from the shape of each surface, and the lattice replaced the stations.
