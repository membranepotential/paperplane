# Flight: the physics simulation

A folded plane is thrown and flies as one rigid body. This page defines how mass, air forces and motion are computed, what the model leaves out, and how we check it.

Decisions on this page:

- [D10: One rigid body with forces per strip](#d10-one-rigid-body-with-forces-per-strip)
- [D11: Normal force with a moving centre of pressure](#d11-normal-force-with-a-moving-centre-of-pressure)
- [D12: Fixed-step integration](#d12-fixed-step-integration)
- [D13: Validation before tuning](#d13-validation-before-tuning)
- [D17: Structural stiffness in two steps](#d17-structural-stiffness-in-two-steps)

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

A lattice is used up to 60° from its direction, far beyond the small angles it is exact for. This is acceptable because the lattice only carries the attached part of the flow ([D11](#d11-normal-force-with-a-moving-centre-of-pressure)). A surface that meets the air at more than about 20° is stalled, and its force comes from the plate model, which does not depend on the lattice. What the blend adds at large angles is the attached force on surfaces that lie edge-on to the air, for example the keel of a plane that falls flat.

Alternatives we rejected: one lattice for air from the nose, faded out toward other directions (a plane that flies backwards or sideways would have no attached flow at all), and a new lattice for the current direction at every step (exact, but it needs a matrix solve per evaluation, which is far too slow).

Known limit: the weights follow the velocity of the centre of mass. On a plane that spins fast while its centre of mass hardly moves, the air meets different parts from different directions, and the model still uses one blend for the whole plane. If the centre of mass is at rest in the air, the forward lattice is used.

### Strips

For each lattice and each surface:

1. Project the lattice direction into the plane of the surface. This is the **flow direction** of the surface in this lattice.
2. Lay strips of equal width along the flow direction: 12 on the widest surface, strips of about the same width on the others, at least 2.
3. Cut the centre line of each strip with the outlines. Each chord becomes one rectangle of the strip's width. A tapered or swept outline becomes a staircase of rectangles.

A surface that is tilted by more than 30° against the lattice direction carries no vortices in that lattice. Its strips lie across its longer side and feel only the plate model.

Paper that lies on a larger surface feels no air of its own. A strip or a vortex whose centre lies above or below a larger surface, at most 2 mm from it, is left out. The gap is thinner than the boundary layer, which is 1 to 3 mm thick on a paper plane (`5 · √(ν x / u)` for 5 to 20 cm of chord at 3 to 10 m/s, our calculation). Without this rule, two sheets that almost touch would each carry vortices, and the lattice would load them against each other without bound: in a test with random planes, two sheets that almost touched pushed against each other with 130 N at 26 m/s, on a plane of 2.6 g, and the plane gained energy. Two surfaces of the same area, such as the two sides of an open keel, both keep their vortices, so a mirror-symmetric plane stays symmetric.

### The air at a strip

For the middle `r` of a strip's chord (body frame):

```text
u   = R(q)ᵀ · (wind − v) − ω × r          air velocity relative to the strip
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

Each strip is divided into 4 panels along its chord. Each panel carries a **horseshoe vortex**: a bound piece on the quarter-chord line of the panel, two legs along the edges of the strip back to the strip's trailing edge, and from there two straight lines to infinity, away from the lattice direction. The **control point** of a panel lies on the strip's centre line at three quarters of the panel's chord.

The strengths `Γ` of the vortices follow from one condition per control point: no air flows through the paper.

```text
Σ_j  A_ij · Γ_j = −n_i · (air − ω × r_i)
```

`A_ij` is the velocity along the normal `n_i` that vortex `j` of unit strength induces at control point `i` (Biot–Savart law). `air` is the air velocity at the centre of mass in the body frame. The right-hand side is linear in the six numbers of the motion, `air` and `ω`. The system is therefore solved once, when the plane is built, for six right-hand sides. After that each `Γ` is a row of six numbers times the motion.

The force on a piece `l` of a vortex in the air stream `u = air − ω × r` is `ρ Γ u × l` (Kutta–Joukowski). We keep the part along the normal:

```text
F = ρ · Γ · u · (l × n)          along n, acting at the middle of the piece
```

Only the pieces on the paper carry force: the bound piece and the two legs. The legs carry force when the air comes from the side, and this is where the roll of a flat wing in sideslip comes from. `Γ` and `u` are both linear in the motion, so the force on a strip is a quadratic function of the motion with fixed coefficients. Each strip stores these coefficients. The cost per time step grows with the number of strips only, not with the number of panels along the chord.

Details that matter on folded shapes:

- **Free ends.** At an end of a surface where no other surface continues the paper, the lattice ends a quarter of a strip width before the edge (Hough's rule, quoted by Mason). With it the lift converges with few strips. At a joint, for example between wing and keel, the lattice runs to the edge: with the inset at a joint, the lift slope of a wing made of two joined halves came out 26 to 30 % low in our prototype.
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

With 12 strips the rectangles are within 0.4 % and the deltas within 2 % of the converged values. The staircase of a delta wing converges more slowly than a rectangle. With 4 panels along the chord, a wing that pitches about its mid-chord line feels almost no pitching moment from the pitching, as thin-airfoil theory demands: 5 % of the moment that the same lift would give at the quarter chord. The number of panels along the chord does not change the cost per time step.

What the lattice reproduces, as unit tests of `paper-flight` (`lattice.rs`):

| Effect | Lattice | Reference |
|---|---|---|
| Lift slope of rectangular wings, `AR` 0.5, 1, 2 | 0.771, 1.455, 2.466 | measured 0.831, 1.59, 2.59 (Torres and Mueller, [note 06](../research/06-aerodynamic-data.md)); Helmbold 0.773, 1.483, 2.603 |
| Lift slope of delta wings, `AR` 0.5, 1, 1.5, 2, 3 | 0.728, 1.332, 1.834, 2.257, 2.923 | 0.85, 1.35, 1.9, 2.25, 2.85, read from Polhamus' chart of `K_p` (reading error about 0.05) |
| Roll moment per sideslip and lift of a flat rectangular wing, `C_lβ / C_L`, `AR` 1 and 2 | −0.831, −0.396 | classic theory (Weissinger) −0.75, −0.375; measured values are about half of that (Linehan and Mohseni 2018) |
| Lift of a wing of `AR` 20 that pitches about its mid-chord line | 0.0447 | thin-airfoil theory 0.0471; the lattice gives the same wing held at the equivalent angle the same lift within 1 % |
| Wing that flies backwards | same lift as forwards | symmetry |

The measured lift slopes lie 5 to 9 % above the lattice for `AR` 0.5 to 2. The lattice gives the value of linear theory; the measured fit contains part of the vortex lift, see [Vortex lift](#vortex-lift-not-in-this-step).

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
α_s  = the stall angle of the surface, larger for a narrow surface (see "Narrow surfaces")
```

1. The angle of attack `α` at mid-chord.
2. The angle at which the air meets the edge of the strip that turns against it: `atan2(|u_n| + ½ c |ω_s|, |u_t|)`. The lattice assumes a steady wake. That holds only while the plane turns slowly, with `ω c / 2u` far below 1; AVL names 0.03 as the limit for good accuracy. A plate that tumbles sheds its flow at the edges.
3. The angle at which a plate in plane flow would carry the load that the lattice puts on the strip: `asin(|N_att| / (π ρ |u|² A))`, from `C_N = 2π sin α`. On a single wing in a steady glide this stays below `α`, because a finite span lowers the load. It is larger where other surfaces close by load a strip far beyond what its own angle explains. Such a load is an artefact of the linear lattice, and the strip is counted as stalled.

In a steady glide the first angle decides. Changed 2026-12-09: the second and third angle are new.

**The attached loads never put in more energy than they take out.** (Added 2026-12-09.) A lattice solves for all of its strips together. Only all of its loads together are certain to take energy out of the motion: a strip in the upwash of another strip is pushed along, and the other strip pays for it with its drag. The blend then drops the load of each stalled strip on its own. If it drops the strips that pay and keeps the strips that gain, the plane gains energy from still air. The model therefore adds up the power `F · v + τ · ω` of the attached loads of all strips, separately for the loads that put energy into the motion (`P₊`) and for those that take energy out (`P₋`). If `P₊ > P₋`, every load of the first kind is multiplied by `P₋ / P₊`. In a glide the attached loads take energy out as a whole, through the drag due to lift, and nothing is scaled. The rule acts on planes that tumble or spin fast. The case that showed the error: an A4 sheet folded along its diagonal and opened by 10°, thrown tail first at 4 m/s with a spin of 31 rad/s about its normal. Its energy rose by 2.8 % of the kinetic energy at release within 30 ms; with all strips attached or all strips stalled it did not rise at all.

### Which part of the centre of pressure is geometry, which is measurement

The lattice puts the attached force of a strip near its quarter chord, and it moves the centre of pressure of the whole plane with the planform: sweep, taper, a keel and a tail all shift it. That part is geometry.

A real thin plate does not keep its centre of pressure at the quarter chord. As the angle of attack grows toward stall, a separation bubble forms behind the sharp leading edge and the centre moves back. This is a viscous effect that no lattice contains. We add it as a named correction from measurement: the attached force of each strip is moved back along the chord by

```text
min(3.5 · α², 0.5)          chords, α in radians
```

after Li et al. (2022), whose fit for the attached range is `0.3 − 3.5 · α²` chords ahead of mid-chord. We keep the slope and drop the constant, because the lattice already sets the position at small angles. The moving centre is what makes a flat plate stable in pitch, so this correction decides where a flat glider trims.

### Friction

```text
F_friction = ½ ρ · |u| · C_f · A · u_t
C_f        = 2 × 1.328 / √Re + extra
```

`C_f` is the skin friction of both sides of the strip in laminar flow (Blasius, verified in note 06), with the Reynolds number of the strip's chord, plus a constant. The constant is 0.008: thin plates measured at Re 8e4 have a smallest drag coefficient of 0.0175, and the laminar formula gives 0.0094 there (note 06). The difference comes from blunt edges and from flow that is not laminar everywhere.

The friction is written with `|u| · u_t`, not with `|u|² · u_t / |u_t|`. Both agree in a glide, where the air moves almost along the surface. Only the first goes to zero as the in-plane flow vanishes.

### Narrow surfaces

Added 2026-12-09. Before, every surface stalled at 14° and carried no vortex lift. Both are right for a wing that is wider than its chord. The wings of most folded planes are narrower: aspect ratios of 0.6 to 1.2 for the eight presets.

**Aspect ratio of a surface.** `AR = b² / A`, with `b` the extent of the surface across the flow direction of the lattice and `A` its area. A surface that goes on beyond an end in nearly the same plane makes a wider wing: the two halves of a wing with dihedral, or two halves with a keel between them. The model adds the extent and the area of such a neighbour, weighted by the cosine of the angle by which the paper turns at the joint, and by zero if it turns by more than 90°. Two halves in one plane then get the aspect ratio of the whole wing, a keel or a winglet at a right angle adds nothing, and the value changes smoothly with the dihedral. A neighbour counts if it comes closer to the end than the joint distance of the lattice or than half a strip width. No rule names a wing or a keel.

Three things follow from `AR`:

| What | Rule | Source |
|---|---|---|
| Stall angle | `α_s · t(AR) / 14°`, with `t` from the table below, a straight line between the rows | Torres and Mueller (2004), thin rectangular plates at Re 7e4 to 1e5; values read from their figure 6 by Ortiz et al. (2015); [note 06](../research/06-aerodynamic-data.md). Second-hand: we did not open Torres and Mueller |
| Vortex lift of the side edges | an extra normal force `½ ρ K_v A u_n |u_n|`, which is `C_N = K_v sin² α`, with `K_v = π` up to `AR` 2 and `2π / AR` beyond; it acts at mid-chord of each strip and is part of the attached load | Torres and Mueller fitted their plates of `AR` 0.5 to 2 with the constant π (note 06). A free-wake lattice with wakes from the side edges gives the same from the geometry alone ([note 11](../research/11-flow-solvers.md), section 4). Larson's `π / (1 + AR/2)`, which we used first, lies 6 % to 20 % below the measured fit. Beyond `AR` 2 there is no measurement: the force of each side edge stays what it is at `AR` 2 (our assumption) |
| Share of the rotational lift | `s = AR / (2 + √(AR² + 4))`, as before, now with the same `AR` | Helmbold |

| `AR` | up to 0.5 | 0.75 | 1.0 | 1.25 | 1.5 | 1.75 and more |
|---|---|---|---|---|---|---|
| `t`, stall angle | 35° | 33° | 28° | 20° | 15° | 14° |

The width of the transition `δ` stays 6°; we found no measurement of how it changes with `AR`.

**Compared with measurements and with the free-wake lattice of note 11.** Normal force coefficient of rectangular plates against the fit of Torres and Mueller, `K_p sin α cos α + π sin² α` with their `K_p`, up to their stall angle:

| `AR` | Angles | Before 2026-12-09 (note 11) | Now |
|---|---|---|---|
| 0.5 | 2° to 30° | −15 % to −42 % | −3 % to −7 % (−23 % at 35°, where the blend has begun) |
| 1 | 2° to 20° | −14 % to −45 % | −6 % to −8 % (−15 % at 25°) |
| 2 | 2° to 10° | −9 % to −26 % | −5 % to −12 % |

The rest is the lift slope of the lattice, which is 5 % to 9 % below the measured one. A delta wing of `AR` 1 lies within 1 % of Polhamus' formula (`K_p` 1.35, `K_v` 3.2) up to 20° and 27 % below it at 30° (16 % to 42 % below before).

**What this changed.** Released 3° off, `nakamura_lock` and `the_basic` no longer swing out at 10 and 15 m/s: their noses stay within 11° and 17° of the flight direction (64° to 80° before). Which rule did it differs: with the stall angle of its wing set back to 14°, `the_basic` swings out again (nose 70° off at 10 m/s), so its narrow wing (`AR` 0.56) needs the later stall; `nakamura_lock` stays straight in the same test, so there the vortex lift decides. The wide dart of the corpus reaches 0.80, 0.76 and 0.78 of the lift that Ng et al. measured at 5°, 15° and 20° (0.69, 0.60, 0.61 before).

**No separate rule for swept leading edges.** Polhamus' suction analogy gives a delta wing `K_v` of 3.14 to 3.45 at any aspect ratio below 4 (NASA TN D-3767, 1966). That is the π of the side-edge rule within 10 %, so one constant serves both edges, and the model does not need to decide which folded edge is a side edge and which a swept leading edge. Note 11 proposes a constant per free edge from the suction of the lattice; a coarse lattice gives that suction unreliably (Mason), and the table above does not ask for it. What stays open: the wide dart with its keel and its layers still has less lift than Ng et al. measured, see the row in [D13](#d13-validation-before-tuning), and a wing wider than `AR` 2 with swept edges gets less vortex lift here than Polhamus gives it.

### Parameters

| Parameter | Meaning | Value | Origin |
|---|---|---|---|
| `α_s` | stall angle of a surface with `AR` 1.75 or more; narrower surfaces stall later, see [Narrow surfaces](#narrow-surfaces) | 14° | Li et al.; Torres and Mueller for the change with `AR` |
| `δ` | width of the transition | 6° | Li et al. |
| `C_R` | rotational lift in separated plane flow; a surface with ends keeps the share `s` of it | 1.1 | Pomerenk and Ristroph; Andersen et al. 1.0 to 1.4; `s` from Helmbold's lift slope |
| centre shift | rearward move of the attached force | 3.5 chords per rad² | Li et al. |
| extra friction | constant added to the laminar friction | 0.008 | plates at Re 8e4, note 06 |
| `C_90` | plate across the flow | from the shape, 1.15 to 2.0 | ESDU, note 06 |
| lattice | 12 strips, 4 panels, inset 0.25, core 0.1, cover 2 mm | fixed | convergence study and sources above |

The first five are fields of `AeroParams`. The others are constants of the crate.

## Yaw and roll

The sideways behaviour comes out of the lattice and the plate model. There is no yaw damper and no term for dihedral.

- **Dihedral.** Each wing half has its own normal. In sideslip the half that leads meets the air at a larger angle. A plane with dihedral and a fin, released with 5° of bank, rolls back: a dart with fins and 8° of dihedral is level within 0.05° after 2.5 s, a plane with a tail and 8° of dihedral within 0.6° after 4 s.
- **Flat wing in sideslip.** The legs of the horseshoe vortices carry force when the air comes from the side. A flat rectangular wing rolls away from the wind with `C_lβ / C_L` of −0.83 at `AR` 1. Known limit: this is the value of classic theory. Linehan and Mohseni (2018) measured about half of it on thin plates, because the tip vortex on the windward side rolls up over the wing. The model's roll due to sideslip of flat low-`AR` wings is therefore about twice too strong.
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

Whether a real dart with a keel of constant depth is unstable in the same way is open. Real darts fly with their keel halves slightly open and their wings bent up, and we found no measurement of the side force on a keel of a paper plane (note 06). Ng et al. (2009) name "stability in the yaw axis" as a use of the centre fold of their dart, without a measurement. The corpus plane `dart_keel_parallel` keeps this shape under test.

## What the model leaves out

| Left out | Effect | Plan |
|---|---|---|
| A vortex constant per edge | One constant serves side edges and swept edges. The wide dart reaches three quarters of the measured lift at 15° and 20°. | See [Narrow surfaces](#narrow-surfaces); note 11 proposes to fill the constants per plane from a free-wake lattice if folded shapes stay wrong |
| A free wake | Would not make the dart with a keel of constant depth stable in yaw. | See [Yaw and roll](#yaw-and-roll); note 11 decides against a free wake in the flight loop |
| Rolled-up tip vortices | Roll due to sideslip of flat short wings is about twice too strong. | Not planned |
| Flow history | Real stall is delayed and has hysteresis. A tumbling plate sheds vortices that the model replaces by formulas for a steady state. | Not planned |
| Wake shape | The vortex lines leave straight along one of six fixed directions. A tail does not see the wing's wake move up and down with the angle of attack. | Not planned |
| Ground effect | No extra lift near the floor. | Not planned |
| Structure | The plane is treated as perfectly stiff, so a floppy design flies as well as a stiff one. | [D17](#d17-structural-stiffness-in-two-steps): a stiffness check first, a flexible plane later |

## D17: Structural stiffness in two steps

Decided 2026-12-09.

Paper bends. A plane flies only because its folds make it stiff: the keel acts as a beam along the length, and the layered leading edges act as ribs in the wings. A model that treats the plane as perfectly stiff misses this. A floppy design would fly as well as a stiff one, and a hard throw would never deform the wings. A rough estimate shows the size of the effect: one layer of copy paper that sticks out 8 cm sags by about 1.5 cm under its own weight ([paper stiffness](../research/04-paper.md), unverified).

We add structure in two steps. Until step 2 exists, the flight itself stays a rigid body ([D10](#d10-one-rigid-body-with-forces-per-strip)).

### Step 1: stiffness check

A static calculation on the shaped plane, with beam formulas. It runs when the player shapes the plane and at the start of a throw.

| Part | Treated as | Stiffness | Load |
|---|---|---|---|
| Each wing | A beam fixed at its root fold, cut into strips along the span | Per strip: number of layers × `E · t³ / 12` × width. Layers are not glued, so their stiffness adds up; it does not grow with the cube of the stack height. | The air force of the force model on that strip |
| The fuselage | A beam along `x`, cut into cross-sections | Per cross-section: `E` × second moment of area of all paper cut by the section, about its horizontal axis. A keel gives the section depth, and depth enters squared. | Weight minus air force, along `x` |

`E` is the stiffness of the paper material (Young's modulus) and `t` the thickness of one layer.

The result is a report: how far each wing tip and the nose bend in a steady glide, and the **load limit**, the air load at which a wing bends by more than a set angle (start value 30°).

- The fold screen shows the report while shaping: "this wing sags 12 mm".
- In flight, a plane whose load passes the load limit folds up: the flight ends with the result "folded up in the air". This is the simple stand-in for what step 2 simulates.

Assumptions: small deflections, elastic paper, no buckling. `E` and the 30° limit are entries in the tunable parameters.

### Step 2: flexible plane

The plane becomes a mesh of springs, the bar-and-hinge model that Origami Simulator uses for folding ([research](../research/03-folding.md#physical-fold-simulation)):

- The panels are split into triangles. Corners are points with mass.
- Every edge is a stiff bar that keeps its length.
- Every pair of neighbouring triangles is joined by a bending spring. Inside a panel the spring wants the paper flat and has the bending stiffness of the sheet. Across a fold line it has the stiffness and rest angle of the crease.
- Layers that lie on each other share their points, with one set of springs per layer.
- The air forces of the strips act on the points.

One model then covers bending panels, flexing wings, the keel as a beam and a fuselage that gapes open. It replaces the earlier plan of springs at the fold lines only ([folding: crease springs](../folding/README.md#crease-springs)).

The difficulty is numerical. Paper is light and stiff, so the mesh vibrates at high frequencies, and an explicit integrator would need steps far below the 0.5 ms of [D12](#d12-fixed-step-integration). Two ways out, to be decided when the step starts: an implicit integrator for the mesh, or keeping the rigid-body motion and solving only the slowly changing shape as an equilibrium at each step.

Checks: a strip of paper fixed at one end sags as the beam formula predicts. For a stiff plane, step 2 gives the same flight as the rigid body. The sag that step 1 reports matches the sag step 2 computes.

## D12: Fixed-step integration

- Classic fourth-order Runge–Kutta with a fixed step of 0.5 ms.
- The quaternion is normalized after each step.
- The renderer runs at its own rate and interpolates between the last two physics states.

Why such a small step: the plane weighs 5 g and the air forces are large in comparison. A rough estimate of the fastest time constant is `M / (ρ · V · S · C)`. For 5 g, 10 m/s, 0.03 m² and a coefficient of 3 this is about 5 ms, and less at high throw speeds. Explicit Runge–Kutta needs a step well below that. The cost is small: 2000 steps per second × 4 evaluations × the strips of the lattices in use. The dart has 14 strips in its forward lattice and 22 to 24 in the others. In an optimised build on one core of a desktop machine it flies 45 times faster than real time (test `the_dart_flies_much_faster_than_real_time`). Changed 2026-12-09: before, each evaluation cut a few hundred stations anew, and the dart ran 2.8 times faster than real time.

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

**Hall.** A box with a length, a width, a height and the distance of the **throw line** from the back wall (default: 120 m, 30 m, 15 m, 2 m). The thrower stands on the throw line, at `X = 0` in the middle of the width. The hall reaches from `X = −throw line` to `X = length − throw line`.

**Input checks.** A flight starts only if every number is finite and in its range (speed 0 to 60 m/s, spin up to 100 rad/s, positive hall sizes and so on) and if every corner of the plane lies inside the hall at release. Otherwise the simulation returns an error that names the quantity or the side of the hall. A recorded flight lasts at most 600 s.

**Wind.** A function from position and time to air velocity. The first version returns zero: the scene is an indoor hall.

**Landing.** The flight ends when any corner of the plane touches the floor, a wall or the ceiling. While the centre of mass is farther from every side than the farthest corner is from the centre of mass, the corners are not looked at. The result is the horizontal distance from the throw line to the first point of contact, and the time aloft. Sliding and bouncing are not simulated.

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

**Where it enters.** The added mass counts as inertia only: it stands on the left-hand side of the [equations of motion](#equations-of-motion) and is solved together with the mass of the paper. It must not be an extra force computed from the acceleration of the last step: that is unstable as soon as the added mass exceeds the mass of the body.

The full equations for a body in an ideal fluid (Kirchhoff's equations) contain two more terms, both quadratic in the velocities: a force `−ω × P` and a torque `−v × P`, with `P` the momentum of the air. The torque is known as Munk's moment: it turns a plate broadside to its motion. We leave out both, for four reasons:

1. **Measurement.** Andersen et al. compare the ideal-fluid torque with the torque on falling plates and find it "one to two orders of magnitude larger than the measured fluid torque". They conclude that the added-mass effects of inviscid theory "play a negligible role in the plate dynamics" next to the lift terms. Li et al. drop the term for the same reason.
2. **Sharp edges.** On a thin plate the force `−ω × P` lies in the plane of the plate. Only suction at the edges could carry it, and a sharp edge carries none. The lattice leaves out edge suction for the same reason.
3. **No double counting.** The moment on the plate comes from the lattice in attached flow and from the measured centre of pressure in separated flow.
4. **Energy.** The two terms together do no work: `(−ω × P) · v + (−v × P) · ω = 0`. Leaving out both keeps the energy balance exact (below). Leaving out only one breaks it: with the force but without Munk's moment, random planes in a pure spin gained energy without bound in our tests.

**Energy.** With `W = [v_b; ω]`, the equations of motion give

```text
d/dt (½ M |v|² + ½ ω · I ω + M g · height + ½ ρ · Wᵀ M_a W) = F · v_b + τ · ω
```

The left side is the energy of the paper plus the kinetic energy of the air that moves with it. The right side is the power of the air loads of [D11](#d11-normal-force-with-a-moving-centre-of-pressure). The tests check that this energy never rises.

Friction and turning drag always take energy out, and rotational lift does no work. The plate force takes energy out at the point where it is computed, mid-chord; it acts up to 0.2 chords ahead of it, so on a strip that turns fast this is not exact. The loads of the lattice take energy out as a whole in exact linear theory without edge suction, but not strip by strip, and the blend treats each strip on its own. Since 2026-12-09 the model limits the power of the attached loads ([The blend](#the-blend)). That was the one source of energy we found. Measured: on the 11 test planes with 5 wild throws each, on 1500 random planes with random throws and on 1500 random throws of the folded planes of the corpus the energy fell in every single step. Before the limit, the largest rise in one step was 2.0e-4 of the kinetic energy at release on random planes and 1.6e-3 on a corpus plane, which gained 2.8 % in one flight. The tests allow a rise of 1e-9, which is rounding.

Known limit: sheets that lie close to each other but are not one surface each get their own added mass, although the air between them moves with both.

## D13: Validation before tuning

The model has many tunable numbers. We first make it reproduce known physics, and only then tune it for a good game. Each test is a headless program run, no graphics needed.

Changed 2026-12-09: the table lists what each test measured with the model of this page, and the rows about the lattice, about yaw and roll, and about odd shapes are new. No parameter was tuned to pass a row. A row that the model cannot pass is an ignored test with its reason and stays in the table as a known limit.

Run the table with `cargo test -p paper-flight --release -- --nocapture --include-ignored`. The ignored tests then fail and print what they measured.

| Test | Expected result | Measured | State |
|---|---|---|---|
| Throw without air (`ρ = 0`) | Exact parabola | largest deviation 2.8e-13 m | passes |
| Flat sheet falling face-down | Terminal speed where `½ ρ V² · A · C_90 = M · g` | 1.054255 m/s, formula 1.054255 m/s | passes |
| Symmetric plane, symmetric throw | Stays in the vertical plane, no roll or yaw | 1.4e-14 m sideways (dart), 9.2e-14 m (plate) | passes |
| Energy without wind, with the energy of the added mass | Never increases | falls in every step: tumbling plate, hard dart throw, glider, 11 test planes with 5 wild throws each | passes |
| Phugoid (long, slow oscillation in glide) of a plate balanced at 0.17 chords ahead of mid-chord | Period `π · √2 · V / g` | 0.979 s, formula 0.928 s at 2.05 m/s | passes |
| Phugoid of a plate balanced at 0.245 | Same | 2.48 s, formula 1.65 s at 3.63 m/s | known limit 1 |
| Plate balanced at mid-chord | Tumbling (Li et al.: at 0 and 0.08) | tumbling, 26.7 turns in 10 s | passes |
| Sink speed of that tumbling plate | 0.35 to 0.70 of `√(2 M g / (ρ A))` (Andersen et al., tables 1 and 3) | 0.37; without rotational lift 0.72 | passes |
| Descent angle of that tumbling plate | 24.4° to 37.1° (Andersen et al., table 3) | 23.3° | known limit 7 |
| Plate balanced at 0.075 | Tumbling | swinging with 1.1 turns in 10 s, pitch rate up to 53 rad/s | known limit 2 |
| Plate balanced at 0.104 | Between tumbling and gliding | unsteady, pitch rate up to 11 rad/s | passes |
| Plate balanced at 0.129 | Bounding (Li et al.: at 0.14) | steady glide, descent 16° | known limit 2 |
| Plate balanced at 0.245 | Gliding (Li et al.: at 0.24) | steady glide, descent 12° | passes |
| Plate balanced at 0.318 | Diving (Li et al.: at 0.31) | dive, descent 88° | passes |
| Glide ratio of a plain glider | Between 3 and 8 | 4.14 at 2.02 m/s | passes |
| Halving the time step | Position after 1.5 s changes by less than 1 mm | 3.6e-8 m (plate), 2.5e-6 m (dart) | passes |
| Lift slope of rectangular and delta wings | See the table in [D11](#attached-flow-the-vortex-lattice) | within 0.4 % of the converged lattice, within 0.13 of Polhamus' chart | passes |
| Roll of a flat wing in sideslip | Classic theory | −0.83 against −0.75 (`AR` 1) | passes; known limit 3 |
| Lift of a pitching wing | Thin-airfoil theory | 5 % low | passes |
| Classic dart thrown straight at 5, 15 and 35 m/s, elevation 10° | Lands within 0.10 m of the centre line | 0.4 mm | passes |
| Classic dart, released with 3° of yaw offset, 5, 15, 35 m/s | Sideslip decays | at most 0.09° after 1.5 s | passes |
| Side force on the keel of the classic dart, 3° of sideslip | Acts behind the centre of mass | 2.6 cm behind | passes |
| Lift of the wide dart of the corpus at 5°, 15°, 20° | Ng et al., water tunnel: 0.17, 0.67, 0.88 | 0.14, 0.51, 0.69: three quarters to four fifths | known limit 5; a test holds the three quarters |
| Dart with a keel of constant depth, 3° of sideslip | (no measurement) | side force 5.0 cm ahead of the centre of mass; 13° of sideslip and 46° of bank after a quarter second | known limit 4 |
| Dart with a keel of constant depth and fins, thrown straight at 5, 15, 35 m/s | Lands within 0.10 m of the centre line | below 0.1 mm | passes |
| Dart with a keel of constant depth and fins, released with 3° of yaw offset, 5, 15, 35 m/s | Sideslip decays | at most 0.02° after 2 s | passes |
| Plane with dihedral and a fin, released with 5° of bank | Rolls back toward level | 0.0° after 2.5 s (dart with fins), 0.6° after 4 s (plane with a tail) | passes |
| 11 test planes (keel, winglets, canard, tail, dihedral, open keel, lopsided), 5 wild throws each | Finite numbers, no gain of energy | all finite, energy falls in every step | passes |
| Random planes of three sheets (a wing, a sheet hinged to it at any angle, a sheet close above it), random throws | Finite numbers, no gain of energy | 1500 cases: all finite, energy falls in every step (before the power limit of the attached loads: largest rise in one step 2.0e-4) | passes |
| Folded planes of the corpus, random throws | Finite numbers, no gain of energy | 1500 cases: all finite, energy falls in every step (before: `half_diagonal_opened_slightly` gained 2.8 % of its kinetic energy) | passes |
| Mirror-symmetric planes in symmetric flow | No side force, no roll or yaw torque | at most 1.3e-16 of the air force | passes |
| Flow direction turned in steps of 0.1° | Force changes continuously | at most 0.5 % of the largest force per step | passes |
| Speed of the simulation, dart, release build | At least 40 times faster than real time | 47 times (2.8 times before 2026-12-09). The presets, with more panels: 23 to 34 times, measured on a busy machine | passes |
| Every folded plane of the corpus at 5, 10, 15 m/s, released cleanly and 3° off in yaw and roll (252 flights) | Finite numbers | all finite | passes |
| The same flights, after their highest point | Energy given up at least as fast as a glider that sinks at 0.5 m/s (record for time aloft: 29.2 s from about 15 m) | slowest: 0.54 m/s (`line_beside_corners` at 15 m/s) | passes |
| The same flights, those with more than one pitch turn | Travel at most 2.5 times the height lost after the highest point (tumbling plates: 1.3 to 2.2, Andersen et al.) | furthest: 2.34 times (`accordion_6` at 15 m/s, 1.9 turns) | passes |
| The eight presets, same throws | Nose within 30° of the flight direction while faster than 3 m/s | at most 17° (`the_basic`); 64° to 80° for two presets before the rules for narrow surfaces | passes |
| The eight presets, released 3° off | Land less than 15 % of their distance beside the line of the throw | all at 5 m/s; four presets at 10 and 15 m/s; `nakamura_lock`, `the_champ` 16 % to 21 %, `the_basic` 35 % and 44 %, `front_four` 96 % and 97 % | known limit 8 |
| Classic dart, 9 m/s at 10° | Lands after 8 to 13 m (Fold'N Fly gives 12.5 m for a ten-year-old's throw, without a speed) | 8.01 m | passes, at the lower end |
| Classic dart, nose 3° beside the velocity, 5 to 35 m/s | Lands less than 10 % of its distance beside the line | at most 1.8 % | passes |
| Record presets with a strong throw | Same order of magnitude as the real record. This is a sanity check, not a target for tuning. | not tested yet | open |

Known limits:

1. **Phugoid near the quarter chord.** A plate balanced at 0.245 chords ahead of mid-chord has its centre of mass almost where the lift of the lattice acts. It has little pitch stiffness, so its angle of attack swings with the phugoid. Lanchester's formula assumes a fixed angle of attack. The period comes out 51 % long (38 % before the vortex lift of the side edges, 2026-12-09).
2. **Borders between the flight modes.** The modes follow each other in the order Li et al. measured, but the borders lie closer to mid-chord: the model tumbles at 0, swings at 0.075 and 0.104, and glides from 0.129 on. Li et al. report tumbling up to 0.08 and bounding at 0.14. Their plates are two-dimensional and fall in water. The test plate has an aspect ratio of 3, a plate coefficient of 1.18 instead of 1.9, and a much larger ratio of its density to that of the fluid. We did not tune the stall angle or the rotational lift to move the borders.
3. **Roll due to sideslip** of flat short wings is about twice the measured value, see [Yaw and roll](#yaw-and-roll).
4. **A dart with a keel of constant depth is unstable in yaw**, see [Yaw and roll](#yaw-and-roll). Two tests state this behaviour. Whether the real plane does the same is open. The classic dart, whose keel deepens to the tail, is stable.
5. **The lift of a folded dart is still low**, see [Narrow surfaces](#narrow-surfaces). The wide dart of the corpus has a lift coefficient of 0.14, 0.51, 0.69 and 0.70 at 5°, 15°, 20° and 36°; Ng et al. (AIAA 2009-3958, water tunnel, Re 91,000) measured 0.17, 0.67, 0.88 and 1.35 (the first from their text, the others read from their Figure 8). The model's dart stalls near 25°, theirs near 36°. Its best lift-to-drag ratio is 4.1 at 8°, that of the published dart 3.3 at 10°; Ng's force balance gave about 4, with a drag they believe too high.
6. **Fast spin with little forward speed.** The blend of the six lattices follows the velocity of the centre of mass, see [Six lattices](#six-lattices).
7. **Tumbling and fluttering are right in kind only.** Andersen, Pesavento and Wang (2005) measured aluminium plates that fall in water between walls, 5 to 14 times as wide as thick. Their two tumbling plates sink at 0.35 and 0.70 of the speed scale `V = √(2 M g / (ρ A))` on paths 29.7° and 35.8° ± 1.3° below the horizon; their own computation of the second plate with an elliptical section gives 0.45 and 25.3° ± 0.9°. The test plate (aspect ratio 3, in air) sinks at 0.37 `V` on a path of 23.3°: the sink speed lies in the measured range, the path is 1° flatter than the flattest value. The row on the sink speed constrains the rotational lift: without it the plate sinks at 0.72 `V`. With `C_R` in full, as before 2026-12-09, the path was 38.5°, 1.4° steeper than the steepest value. Model plates without ends (45 times as long as wide, same paper) do not match Andersen's plates of the same dimensionless moment of inertia `I*`: at `I*` 0.48 the model plate rocks without turning over, at 0.29 it turns over slowly on a path of 11°, and it tumbles steadily only from 0.69 on (paths 22° to 34°, sink 0.23 to 0.32 `V`). Andersen's plates are thick and fall at a Reynolds number of 800, paper in air at 1e4, so we do not tune toward them. We read the paper in the copy from the address in note 06.
8. **Gliders thrown hard and a little off land far beside the line.** `front_four` and `the_basic` glide at about 4 m/s. Thrown at 10 or 15 m/s with 5° of angle of attack they pull up with several times their weight; thrown cleanly they zoom or loop, and with 3° of bank that lift pulls them sideways and they spiral (`front_four` lands 11.7 m beside the line after a throw at 10 m/s). `nakamura_lock` and `the_champ` drift 16 % to 21 % of their distance at 10 and 15 m/s. All presets stay within 15 % at 5 m/s. Real gliders do the same in kind: in Stengel's simulation of a paper glider faster launches give larger swings and a loop, and Fold'N Fly tags The Basic as acrobatic ([note 08](../research/08-planes-and-throws.md)). We have no measured side drift of a real plane for a given release error, so the 15 % is a bound of ours and these flights are listed in the test, not fixed. A throw range per plane would say it to the player: up to about 5 m/s for `front_four` and `the_basic`, 7 m/s for `nakamura_lock`, 9 m/s for `the_champ`; the two slender darts and `the_stable` take any throw.
9. **Flat planes without a bend have no glide.** Four presets (`heavy_nosed`, `nakamura_lock`, `suzanne`, `the_champ`) balance at zero lift, as the classic dart did before it got its bend: released high, they dive at 12 to 17 m/s. In a hall they fly as thrown darts. A real plane of these designs is trimmed by bending the trailing edge up. See [Trim of the classic dart](#trim-of-the-classic-dart).

### Trim of the classic dart

The published classic dart with both rear corners of its wings bent up (a triangle of 40 mm along the trailing edge and 15 mm along the wing tip, as a `Bend` of the fold program), measured 2026-12-09:

| Bend | Glides at | Glide ratio | 9 m/s at 10° lands after | Released 3° off: beside the line |
|---|---|---|---|---|
| 0° | no glide, dives at 14 m/s | - | 8.0 m | below 3 % up to 35 m/s |
| 2° | 11.7 m/s | 0.85 | 8.4 m | below 10 % up to 35 m/s |
| 4° | 9.7 m/s | 1.4 | 9.3 m | below 10 % up to 20 m/s, 12 % at 25 m/s |
| 6° | 8.2 m/s | 1.9 | 10.1 m | below 10 % up to 15 m/s, 13 % at 20 m/s |
| 8° | 7.3 m/s | 2.1 | 10.3 m | below 10 % up to 12 m/s, 11 % at 15 m/s |
| 12° | 6.3 m/s | 2.3 | 9.7 m | 34 % at 15 m/s |

The preset has the 4° bend (added at the merge of the flight fixes). It is the smallest of these with which the dart glides at the speed of a firm throw. No bend gives the glide ratio of about 5 at 4.9 m/s that Ng et al. report for their dart: the best lift-to-drag ratio of this dart in the model is 3.3, and with a bend it glides at 2.3 at most. Ng's dart is the wide one (span 0.16 m), and their number is the distance of hand throws over the launch height, which is not a steady glide.

## Tunable parameters

The numbers of the force model that have a measured range live in one `AeroParams` struct: stall angle, width of the transition, rotational lift, shift of the centre of pressure, extra friction. Their start values and sources are in the table of [D11](#parameters). The flight screen can show them in a debug panel, so the effect of each one can be explored. The layout of the lattice is fixed in the crate, because it follows from the convergence study and not from measurement.

Changed 2026-12-09: `C_90`, the number of strips and the number of stations are no longer parameters. `C_90` follows from the shape of each surface, and the lattice replaced the stations.
