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
3. **Force model.** For a given motion, the air force and torque on each surface.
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
M · v̇ = M · g + R(q) · F
I · ω̇ = τ − ω × (I · ω)
q̇ = ½ · q ⊗ (0, ω)
```

`F` and `τ` are the total air force and torque in the body frame. `R(q)` rotates from body to world.

## Aerodynamic surfaces

The air does not see single layers. A stack of 8 layers is one surface. An **aerodynamic surface** is a group of panels that lie in the same plane, for example the left wing, the right wing, the fuselage (the folded keel below the wings), or a winglet.

Two panels belong to the same surface if they are parallel (within 0.5°), their planes lie at most 1 mm apart (1.5 paper thicknesses for paper thicker than that), and their outlines touch or overlap when seen along the normal. A surface is a set of panels connected by this rule, directly or through other panels. A stack of any height is therefore one surface, because each layer lies on the next, and the result does not depend on the order of the panels. Changed 2026-12-09: before, a panel joined a surface if it lay within 5 mm of the surface's first panel, so a stack thicker than 5 mm split in two and the air counted its area twice.

For each surface we store its plane and the outlines of its panels in that plane. We do not compute the union of the outlines. [Strips and stations](#strips-and-stations) shows why this is not needed.

## D10: One rigid body with forces per strip

The model follows [Li et al. (2022)](../research/02-aerodynamics.md#why-a-flat-sheet-can-fly-stably) in its formulas and [Selig and Khan](../research/02-aerodynamics.md#how-flight-simulators-handle-the-full-range-of-angles) in its structure: split the plane into parts and compute the force on each part from the local air velocity. It is quasi-steady: forces depend only on the current motion.

### Strips and stations

At every time step, for each surface:

1. Compute the air velocity relative to the surface at its centroid. Split it into the part along the surface normal and the part in the plane. The in-plane part defines the **flow direction** `t`.
2. Lay `N` lines parallel to `t` across the surface, evenly spaced. Each line stands for a **strip** of the surface.
3. Intersect each line with every panel outline. Each convex outline gives one interval. The union of these 1D intervals is the part of the line that lies on the surface. Its upstream end is the leading edge, its downstream end the trailing edge, its length the local **chord**.
4. Place `K` **stations** along each chord.

Working with intervals on lines replaces a 2D polygon union with a 1D interval union. It works for any flow direction, including backward and sideways flow. Paper has sharp edges all around, so any edge can act as a leading edge.

### Force at one station

At a station with position `r` (body frame):

```text
u   = R(q)ᵀ · (wind − v) − ω × r          air velocity relative to the station
u_n = u · n                               part along the surface normal
u_t = u − u_n · n                         part in the plane
α   = atan2(|u_n|, |u_t|)                 angle of attack, 0° … 90°
```

Because `u` contains `ω × r`, a rotating plane feels a different air velocity at each station. Damping of pitch, roll and yaw results from this without extra terms.

The force has two parts:

```text
normal force   dF_n = ½ ρ |u|² · C_N(α) · w(ξ, α) · dA · sign(u_n) · n
friction       dF_t = ½ ρ |u| · C_f · dA · u_t
```

`dA` is the area the station stands for. `ξ` is the station's position along the chord, 0 at the leading edge and 1 at the trailing edge.

The friction is written with `|u| · u_t`, not with `|u|² · u_t / |u_t|` (changed 2026-12-09). Both agree in a glide, where the air moves almost along the surface. Only the first goes to zero as the in-plane flow vanishes. The second keeps its full size in a direction that rounding picks, which pushes a plate that falls flat sideways.

## D11: Normal force with a moving centre of pressure

The air force on a sharp-edged plate acts along its normal. Its size and the point where it acts both change with the angle of attack. The moving point is what makes a paper plane stable, so the model reproduces it explicitly.

### The normal force coefficient

```text
f(α)   = ½ · [1 − tanh((α − α_s) / δ)]            1 = attached flow, 0 = separated flow
C_N(α) = f · a · sin α + (1 − f) · C_90 · sin α
```

| Parameter | Meaning | Start value | Origin |
|---|---|---|---|
| `α_s` | stall angle | 14° | Li et al. |
| `δ` | width of the transition | 6° | Li et al. |
| `a` | lift slope for attached flow | `2π·AR / (2 + √(AR² + 4))` | Helmbold, unverified. Li et al. measured 5.2 for a nearly 2D plate. |
| `C_90` | force coefficient of a plate held across the flow | 1.9 for long plates, about 1.2 for square ones | 1.9 from Li et al. The low aspect ratio value is from memory and unverified. |

`AR` is the aspect ratio, span² / area. Both wings together form one wing, so the aspect ratio is computed for a **lifting group**: surfaces that are joined by a hinge and tilted against each other by less than 45°.

A plate with sharp edges has no suction at the leading edge. The air force is therefore normal to the plate. Lift is `C_N · cos α` and the drag caused by lift is `C_N · sin α`. This is why the model needs no separate formula for induced drag.

### The moving centre of pressure

The weight `w(ξ, α)` distributes the normal force along the chord. It decides where the centre of pressure lies, and that decides whether the plane is stable.

```text
w_att(ξ) = (2/π) · √((1 − ξ) / ξ)        load of a thin plate in attached flow
w(ξ, α)  = 1 + λ(α) · (w_att(ξ) − 1)
λ(α)     = clamp(4 · ℓ(α), 0, 1)
```

- `w_att` is the result of thin-airfoil theory. Its centre lies at 25 % of the chord.
- A uniform load, `w = 1`, has its centre at 50 % of the chord.
- `λ` blends the two. The centre of pressure then lies at `0.5 − 0.25 · λ` of the chord.
- `ℓ(α)` is the measured centre of pressure from Li et al., see [research: why a flat sheet can fly stably](../research/02-aerodynamics.md#why-a-flat-sheet-can-fly-stably).

The stations are spaced by `ξ = (1 − cos φ) / 2` with even steps in `φ`. With this spacing the infinite peak of `w_att` at the leading edge integrates exactly.

### Friction

`C_f` is the skin friction of both sides of the plate. The laminar flat-plate value is `2 × 1.328 / √Re`, with the Reynolds number of the local chord. This gives about 0.015 at Re = 3e4. A constant is added for the blunt folded edges and tuned against glide ratios. The laminar formula is from memory and unverified.

## What the model leaves out

| Left out | Effect | Plan |
|---|---|---|
| Added mass | The air that the plane must accelerate weighs about as much as the plane itself. Example: wing chord 0.15 m, span 0.2 m gives about 4 g of added mass against 5 g of paper. It does not change a steady glide. It changes fast motions such as tumbling and the first moments after the throw. | Second version, see [Added mass](#added-mass) |
| Vortex lift on swept wings | Darts with a delta shape produce more lift at high angles than the model predicts. | Evaluate [Polhamus' formula](../research/02-aerodynamics.md#finite-wings-and-swept-wings) against data, then decide |
| Interaction between surfaces | The wing changes the flow at the fuselage and the other way round. | Not planned |
| Flow history | Real stall is delayed and has hysteresis. | Not planned |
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

Why such a small step: the plane weighs 5 g and the air forces are large in comparison. A rough estimate of the fastest time constant is `M / (ρ · V · S · C)`. For 5 g, 10 m/s, 0.03 m² and a coefficient of 3 this is about 5 ms, and less at high throw speeds. Explicit Runge–Kutta needs a step well below that. The cost is small: 2000 steps per second × 4 evaluations × a few hundred stations.

## Throw, wind and landing

**Throw.** The player sets:

| Parameter | Meaning |
|---|---|
| Speed | 2 to 35 m/s |
| Elevation | angle of the velocity above the horizon |
| Pitch offset | angle of the nose above the velocity: the angle of attack at release |
| Yaw offset | angle of the nose to the right of the velocity: the air meets the plane from the left at this angle |
| Bank | roll to the right about the velocity |
| Spin | initial angular velocity |
| Release height | default 1.8 m |

The attitude is built in this order: pitch offset, yaw offset, then bank. The bank turns the whole plane about the direction of the velocity. It therefore changes neither the angle of attack nor the sideslip (the sideways angle between the velocity and the plane's centre plane). Changed 2026-12-09: before, the bank rolled the plane about its nose, so a pitch offset of 5° with 30° of bank gave an angle of attack of only 4.33° and a sideslip of 2.5°.

**Hall.** A box with a length, a width, a height and the distance of the **throw line** from the back wall (default: 120 m, 30 m, 15 m, 2 m). The thrower stands on the throw line, at `X = 0` in the middle of the width. The hall reaches from `X = −throw line` to `X = length − throw line`.

**Input checks.** A flight starts only if every number is finite and in its range (speed 0 to 60 m/s, spin up to 100 rad/s, positive hall sizes and so on) and if every corner of the plane lies inside the hall at release. Otherwise the simulation returns an error that names the quantity or the side of the hall. A recorded flight lasts at most 600 s.

**Wind.** A function from position and time to air velocity. The first version returns zero: the scene is an indoor hall.

**Landing.** The flight ends when any corner of the plane touches the floor, a wall or the ceiling. The result is the horizontal distance from the throw line to the first point of contact, and the time aloft. Sliding and bouncing are not simulated.

## Added mass

Planned for the second version of the flight model ([roadmap, M4](../ROADMAP.md#m4-depth)).

Each surface gets an added mass `m_a = k · π/4 · ρ · c² · b` for motion along its normal, with mean chord `c`, span `b` and a factor `k` below 1 for short spans. In the body frame this gives a 6×6 added-mass matrix that couples force and torque. The equations of motion become:

```text
(M_rigid + M_added) · [v̇; ω̇] = right-hand side
```

The added mass must be on the left-hand side and solved together with the rigid-body mass. If it is computed as an extra force from the last step's acceleration, the integration is unstable as soon as the added mass exceeds the body mass. Li et al. drop the added-mass torque because it overpredicts measurements; we follow them.

## D13: Validation before tuning

The model has many tunable numbers. We first make it reproduce known physics, and only then tune it for a good game. Each test is a headless program run, no graphics needed.

| Test | Expected result |
|---|---|
| Throw without air (`ρ = 0`) | Exact parabola |
| Flat sheet falling face-down | Terminal speed where `½ ρ V² · A · C_90 = M · g` |
| Symmetric plane, symmetric throw | Stays in the vertical plane, no roll or yaw |
| Energy without wind | Kinetic plus potential energy never increases |
| Long, slow oscillation in glide (phugoid) | Period close to `π · √2 · V / g`, which is 2.3 s at 5 m/s |
| Flat plate with shifted centre of mass | Tumbling, bounding, gliding, diving in the order Li et al. measured, near centre of mass positions 0.08, 0.14, 0.24, 0.31 |
| Glide ratio of a plain glider | Between 3 and 8 |
| Halving the time step | Result changes by less than a set tolerance |
| Record presets with a strong throw | Same order of magnitude as the real record. This is a sanity check, not a target for tuning. |

## Tunable parameters

All numbers of the force model live in one `AeroParams` struct with the start values above. The flight screen can show them in a debug panel, so the effect of each one can be explored. This is the part of the project where there is the most to learn, and the most uncertainty.
