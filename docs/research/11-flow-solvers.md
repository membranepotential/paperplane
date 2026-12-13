# Research: flow solvers for the flight model

Researched 2026-12-09. A claim marked **unverified** comes from the report of a search helper or from a search summary; I did not open the source myself. Everything else I read at the cited source or in a downloaded copy of it. Numbers marked "prototype" come from a program written for this note, see [section 4](#4-what-the-prototype-measured).
Back to the [docs index](../README.md).

Summary: a mesh of the geometry with a solver for the air is not the best flight model for this project. A grid solver that resolves the flow of a thin plate at our Reynolds number needs millions of cells and about 100 000 time steps per second of flight; the one phone with published numbers is short of that by a factor of about 2000. The method between the present model and a grid solver is a vortex lattice with a wake that moves freely. We built it. It computes the vortex lift of side edges and the side force of a keel from the geometry alone, within 11 % of the measured fit for a square plate up to 25°. It does not compute stall, it gives forces 2 to 3 times too high in deep stall, it was not stable with separation at the leading edge, and it costs 35 to 800 times more than the present model. The present structure ([D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip), [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure)) should stay. The gain lies in two better rules inside it: vortex lift per free edge and a stall angle that depends on the aspect ratio. The prototype is useful as a reference for folded shapes, outside the flight loop.

## 1. The question

The owner asks whether a mesh of the folded plane and a finite element solver, or something more advanced, would be the most general and most exact flight model.

"Exact" has to be judged against what the flow of a paper plane is:

- A thin sheet with sharp edges at Reynolds numbers of about 1e4 to 2e5 ([note 02](02-aerodynamics.md): 3e4 in a gentle glide, 1.7e5 in a hard throw). The flow separates at every sharp edge at some angle. Lift, stall and the centre of pressure depend on where the separated flow goes.
- Short wings. Darts have an aspect ratio `AR` of 0.5 to 2. Their lift above 10° comes to a large part from edge vortices ([note 06](06-aerodynamic-data.md)).
- All angles. A plane that stalls or is thrown badly flutters and tumbles. The model must give a sensible force for air from any direction.
- A light body. The plane weighs 5 g, so the air forces change its motion within milliseconds ([D12](../flight/README.md#d12-fixed-step-integration)), and the air that moves with it counts as extra mass ([Added mass](../flight/README.md#added-mass)). Force and motion must be solved together.
- Real time in a browser on a phone, on one thread. The present model takes 2000 steps per second of flight and runs 45 to 48 times faster than real time natively ([validation table](../flight/README.md#d13-validation-before-tuning)).

The present model's known errors are listed in [What the model leaves out](../flight/README.md#what-the-model-leaves-out): no vortex lift, stall at 14° for every aspect ratio, and a keel force that makes the flat dart unstable in yaw. *As of 2026-12-11 (written 2026-12-09/10):* the first two are built since 2026-12-09/10, vortex lift on narrow surfaces and a stall angle by aspect ratio ([D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)); the keel force is not re-checked here.

## 2. The options

"Cost" is seconds of computing on one desktop core for one second of flight of a plane with about 50 panels, unless stated otherwise.

| Option | Generality | Accuracy in this regime | Cost per second of flight | Risk | Fit for the browser |
|---|---|---|---|---|---|
| Present model: six fixed lattices plus a plate model, blended ([D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure)) | Any folded shape, any direction of the air | Prototype comparison, square plate: 14 % to 45 % below the measured normal force between 2° and 25°; in deep stall 3 % to 11 % below Lindenburg's fit | 0.022 s (measured, [validation table](../flight/README.md#d13-validation-before-tuning)) | None, it exists | Runs now |
| Same structure, plus vortex lift per free edge and stall by aspect ratio ([2.4](#24-better-rules-inside-the-present-structure)) | Same; needs a rule for which edges shed | Formula with the lattice's lift slope and a vortex constant of π: 5 % to 7 % below the measured fit for a square plate up to 25° (our calculation) | About the same: the vortex lift is quadratic in the motion like the rest | Low to medium: folded shapes have no measurement | Runs as now |
| Blade elements with section tables, as in X-Plane and in our first model ([section 3](#3-what-flight-simulators-do)) | Wings with a clear span and chord; each interaction needs its own rule | Depends on the tables and corrections; no geometry-based answer for `AR` below 1, a keel under a wing or stacked layers | Very low | Low | Runs anywhere |
| Table per plane, filled once by a better solver ([2.3](#23-tables-computed-once-per-plane)) | As general as the solver that fills it | As good as that solver; a table over the flow direction alone loses the rotation | Lookup below 0.004 ms per object (OmniAD); filling the table costs minutes | Medium: needs the better solver first | Lookup runs anywhere; filling at fold time is the problem |
| Free-wake lattice, wake from trailing and side edges ([2.2](#22-vortex-methods-on-the-surface-mesh)) | Any shape while the flow stays attached at leading edges | Prototype: +4 % to +11 % against the measured fit for `AR` 1 up to 25°, +18 % to +29 % for `AR` 0.5, ±2 % for `AR` 2 up to 10°. No stall: the force keeps rising | Prototype: 0.8 s with one chord of wake, 17 s with eight chords | High: diverged in free flight after 1.7 s | Not in real time on one thread |
| Free-wake lattice with separation at leading edges, or vortex particles | In principle everything a sharp-edged plate does | Prototype: not stable below 50°; 2.6 to 3.3 instead of 1.15 at 50° to 90°. Literature: stall onset needs a constant fitted per case | Same or higher | Very high: open research in 3D | No |
| Grid solver for the air: finite volumes, finite elements, lattice Boltzmann ([2.1](#21-solvers-on-a-grid-or-with-particles)) | Everything | Good only when the grid resolves the shear layers: 4.7 to 7.5 million cells in a published case | About 100 000 steps on millions of cells: minutes to hours | Very high | No: about 2000 times short on a phone, and no compute shaders without WebGPU |
| Particles for the air (SPH) | Everything | Published 2D case: lift within 7 %, drag off by 18 % to 30 % near stall (**unverified**) | Millions of particles | Very high | No |

### 2.1 Solvers on a grid or with particles

A finite element or finite volume solver for the air computes the flow in the whole space around the plane. The plane's own mesh is the smallest part of that; the cells of air are the cost.

What a correct solution takes, from published cases:

| Case | Reynolds number | Grid | Time step | Source |
|---|---|---|---|---|
| Flat plates of low `AR`, direct simulation | 300 to 500 | 125×55×80 to 200×88×128 cells, smallest cell 0.025 chord | not noted | [Taira and Colonius 2009](https://authors.library.caltech.edu/14450/1/Taira2009p1347J_Fluid_Mech.pdf) |
| Thin flat plates of `AR` 0.5, 2 and 5 at 30° to 90°, large-eddy simulation | 7.5e4 to 1.5e5, our range | 4.71, 6.37 and 7.51 million cells | 1e-5 s | [Shademan and Naghib-Lahouti 2020](https://link.springer.com/article/10.1186/s42774-020-00038-7); "good agreement" at 30° and 50°, 7 % difference at 90° |
| Wing with a NACA 0012 section, direct simulation | 1e4 | 26.5 million cells | not noted | [Smith and Taira 2024](https://arxiv.org/pdf/2408.04801), Table 1 |
| Freely falling plate in 2D, direct simulation | 412 to 1770 (**unverified**) | 512×1024 | not noted | [Andersen, Pesavento and Wang 2005](https://dragonfly.tam.cornell.edu/publications/2005_JFM_Andersen_Pesavento_Wang_a.pdf) |

The number of cells grows steeply with the Reynolds number: about `Re^(9/4)` for a direct simulation, `Re^1.86` for a large-eddy simulation that resolves the wall and `Re^1.0` with a wall model (Choi and Moin, through [Yang and Griffin 2021](https://arxiv.org/pdf/2010.15307); **unverified**).

What hardware delivers. FluidX3D is a fast lattice Boltzmann solver for graphics processors. Its [README](https://github.com/ProjectPhysX/FluidX3D/blob/master/README.md) lists the throughput in million cell updates per second, with compressed storage: 11 091 on an RTX 4090, 758 on the graphics unit of an Apple M1, 621 on an Intel Iris Xe, 230 on the Mali-G72 of a Samsung S9+.

Our calculation from these two tables: the large-eddy case needs about 5 million cells × 100 000 steps = 5e11 cell updates per second of flight. That is 45 s of computing on an RTX 4090, 11 minutes on an M1 and 36 minutes on the phone (a model of 2018; newer phones were not in the list), and it assumes that a cell of a uniform lattice Boltzmann grid is worth a cell of a stretched grid, which it is not. Turned around: at 7 m/s with 16 cells per chord of 0.1 m and the usual lattice speed of 0.1, a lattice Boltzmann solver takes about 11 000 steps per second of flight. Real time on the phone then allows about 20 000 cells, a box of 27 cells per side. Taira and Colonius needed 40 cells per chord at a Reynolds number 100 times lower.

What games and graphics research do with coarse grids:

- Microsoft Flight Simulator has an experimental flow simulation of "20 x 20 x 20 cubic voxels" that runs "100 times per second" ([SDK documentation](https://docs.flightsimulator.com/html/Developer_Mode/Aircraft_Editor/Debug/Debug_Aircraft_CFD.htm)). The flight forces do not come from it alone; they come from the surface model in [section 3](#3-what-flight-simulators-do).
- [Li et al. 2020](https://www.cs.columbia.edu/~cxz/publications/lbm-solid.pdf) couple rigid bodies to a lattice Boltzmann solver at Re 80 000 on a 640×720×640 grid with four graphics processors: "each frame required 139 sec".
- We found no paper that measures the lift and drag error of a coarse real-time solver, and no browser demo of a 3D lattice Boltzmann solver with a stated grid and frame rate.

Particles (SPH) are no cheaper. A solver published in 2026 reaches "300+ FPS with one million particles" on an RTX 5090 and reports the lift of a 2D airfoil at Re 1.8e5 within 7 % of reference data ([Chen, Shao and Sugiyama 2026](https://ir.library.osaka-u.ac.jp/repo/ouka/all/104610/ComputPhysCommun_322_110081.pdf)); that case used 8 million particles and the drag was off by 18 % to 30 % near stall (**unverified**).

The browser adds a second limit. A grid solver needs compute shaders. WebGL2 has none ([Chrome documentation](https://developer.chrome.com/docs/web-platform/webgpu/from-webgl-to-webgpu), **unverified**), so the planned fallback for browsers without WebGPU ([note 05](05-technology.md)) could not fly a plane at all.

A grid solver would also need a grid that moves with the plane over a flight of 10 to 60 m, and a rule for a sheet 0.1 mm thick inside cells of several millimetres.

Conclusion: not for the flight loop, on any device we target. Not as an offline reference either, unless someone runs an existing solver (OpenFOAM) for a few shapes by hand: writing our own is a project of its own.

### 2.2 Vortex methods on the surface mesh

These methods put vortices on the surface mesh only. The air needs no cells. A wake of vortex rings leaves the edges and moves with the flow.

| Step up | What it adds | What the literature says |
|---|---|---|
| Wake from the trailing edge only | Unsteady lift, downwash with a delay | Standard for attached flow. |
| Wake from side edges and swept leading edges, fixed by hand | Vortex lift of short and delta wings | Elzebda's thesis (Virginia Tech, method of Konstadinopoulos, Mook and Nayfeh) computes a square plate: `C_N` 0.332, 0.543 and 0.790 at 10°, 15° and 20° with 6 rows of panels, not yet converged (3 rows give 0.256, 0.455, 0.689). He names the troubles: wake lines "may curve sharply and penetrate the surface of the wing", "The choice of cutoff length can affect the results", and the wake is kept at least 0.05 chord above the wing. [Thesis](https://vtechworks.lib.vt.edu/server/api/core/bitstreams/9071b00c-e667-410f-8f0c-4f16d95c971e/content). |
| Separation at the leading edge when a criterion says so (LESP: a limit on the suction at the leading edge) | Stall, dynamic stall | The limit is not computed. It is "found by calibration" per airfoil and Reynolds number: 0.16 for one wing at Re 1e4 ([Bird et al. 2021](https://arxiv.org/pdf/2104.06091)); 0.14 in another case ([arXiv 2206.11597](https://arxiv.org/pdf/2206.11597), **unverified**). So this step brings a fitted constant back in. |
| Vortex particles instead of rings | Robust wakes that roll up and cross | Costly: 140 core-hours for 10 rotor revolutions ([Alvarez and Ning](https://arxiv.org/pdf/2206.03658)); 100 to 140 ns per particle and evaluation on an RTX 4080 ([arXiv 2610.29867](https://arxiv.org/pdf/2610.29867)). |

Freely falling plates are the hardest test, and the literature on them is 2D only:

- [Jones and Shelley 2005](https://math.nyu.edu/~shelley/papers/JS2004.pdf) compute only the start of the fall. Their method works while new wake points move away from the edge: "no algorithm has yet been proposed to deal with such circumstances adequately".
- Michelin and Llewellyn Smith 2009 ([Springer](https://link.springer.com/article/10.1007/s00162-009-0096-7)) get further with point vortices, but "The integration eventually breaks down at an unfavorable shedding event".
- [Loo and Alben 2025](https://arxiv.org/abs/2503.22606) report that "for the first time large-amplitude fluttering and tumbling are observed in inviscid simulations". This is 2D, from 2025, with a new smoothing rule. The transition between flutter and tumbling lies where experiments put it (at a moment of inertia ratio of about 0.3; the value is **unverified**).

We found no 3D vortex method for a freely falling plate and no measured force data for a fin or keel of `AR` 0.1 to 0.5.

Our prototype is this method. Section 4 gives its results.

### 2.3 Tables computed once per plane

The idea: compute the forces of the finished plane for many flow directions once, at fold time, and look them up in flight.

- OmniAD ([Martin, Umetani and Bickel 2015](https://la.disneyresearch.com/wp-content/uploads/OmniAD-Data-driven-Omni-directional-Aerodynamics-Paper.pdf)) stores force and torque over the flow direction as spherical harmonics. A lookup "takes less than 0.004 ms". Against a simulation of a plate it "deviates 13% with drag coefficient and 16% with lift coefficient". The table has no rotation in it; damping is added separately (**unverified**).
- [Selig 2010](https://m-selig.web.engr.illinois.edu/pubs/Selig-2010-AIAA-2010-7635-FullEnvelopeAeroSim.pdf) flies model aircraft through stall and spins with tables over ±180° per strip: "upward of 250 tables can be interpolated in realtime while running the simulation at 300 Hz". He fills them from wind tunnel data and formulas, not from a flow solver: "the computational resources needed to cover a typical flight envelope in a reasonable period of time exceed current-day capabilities".
- We found no simulator that fills a table over all directions from a vortex lattice or a grid solver.

For this project the answer is short. The present model already is a table per plane: the six lattices are solved once when the plane is built, and each step only evaluates a quadratic form of the motion ([Six lattices](../flight/README.md#six-lattices)). It keeps the rotation, which a table over the direction alone loses. A table can not be better than the solver that fills it, and section 4 shows that we have no solver that is right in stall. A table of the edge vortex forces from the free-wake lattice is possible later; see the proposed changes.

### 2.4 Better rules inside the present structure

Two rules of the present model are fitted more coarsely than the data allows ([note 06](06-aerodynamic-data.md), proposed changes 2 and 3):

- **Vortex lift.** The suction analogy of Polhamus and Lamar adds `K_v · sin² α` to the normal force. The constant comes from the suction that the edge would carry in attached flow, so the lattice can supply it per edge. The term is quadratic in the motion, like every other force of the six lattices. It fits their data structure without a new solver.
- **Stall by aspect ratio.** Measured plates of `AR` 0.5, 1 and 2 stall at 35°, 28° and 13° (Torres and Mueller, through note 06). The model blends to the plate model at 14° for all.

What the prototype adds to note 06:

- The open question "Purvis against Larson" for the side-edge constant: the lattice's lift slope plus Larson's `π/(1+AR/2)` lies 10 % to 20 % below the measured fit for `AR` 1, 9 % to 16 % below for `AR` 0.5 and 6 % to 13 % below for `AR` 2. With a constant of π, which Torres and Mueller used themselves, it lies 4 % to 7 % below for all three (our calculation; the rest is the lattice's lift slope, which is 5 % to 9 % below the measured one). The free-wake lattice lies above the fit. Use π for straight side edges.
- The flight doc had a section "Vortex lift: not in this step" when this note was written (the vortex lift of the edges is in the model since 2026-12-09, see [Narrow surfaces](../flight/README.md#narrow-surfaces)). That section named the missing piece: which edges of a folded shape shed a vortex and where its force acts. The free-wake lattice answers this for any shape at moderate angles (section 4, keel). It can be the reference that the decision asked for.

Limits that the literature states: the analogy matches delta wings of `AR` 0.5 to 2 up to about 25° (Polhamus, NASA TN D-3767, **unverified**), and a lattice version for `AR` 0.2 and 1.0 put the side-edge force "somewhat too far aft" ([NASA CR-3764](https://ntrs.nasa.gov/api/citations/19840009063/downloads/19840009063.pdf), **unverified**).

### 2.5 The paper itself: shell elements or bars and hinges

This is where finite elements belong: in the sheet, not in the air. [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) plans a bar-and-hinge mesh for step 2. [Note 07](07-paper-structure.md) holds the material data and the stiffness formulas.

| | Bar-and-hinge mesh (planned) | Shell finite elements |
|---|---|---|
| What it gets right | Folding at creases, bending of panels, global shape | Also in-plane shear, local buckling, stress |
| Known errors | Shear stiffness too high, Poisson's ratio fixed by the mesh at 1/3 or 1/4 ([Filipov et al., 6OSME](https://public.websites.umich.edu/~filipov/journal_papers/2016/6OSME.pdf), **unverified**). A kirigami study reports shape within 5 % and stiffness within 10 %, about 10 times faster than finite elements ([Khawale et al. 2026](https://arxiv.org/pdf/2608.13770), **unverified**). | Thin shells lock unless the element is built with care; "computationally expensive" ([Liu and Paulino 2017](https://pmc.ncbi.nlm.nih.gov/articles/PMC5666233), **unverified**) |
| Cost | Small; runs in Origami Simulator in a browser ([note 03](03-folding.md)) | Much higher per step; stiff in time |

Coupling to the air is the same for both. A lattice gives a force per panel; the usual scheme spreads each panel's force to the nodes next to it and moves the lattice nodes with the structure (Murua's thesis, [Imperial College](https://spiral.imperial.ac.uk/handle/10044/1/9756), **unverified**). The present lattice already computes the force per strip. For a plane that bends slowly, the six lattices can be rebuilt every few steps instead of once.

The error of the flight model comes from the air (14 % to 45 % in the table of section 4), not from the sheet model (5 % to 10 %). Shell elements would refine the smaller error at the higher price. Keep the bar-and-hinge plan.

## 3. What flight simulators do

The owner names X-Plane as a reference. The page that describes its method, ["How X-Plane Works"](https://www.x-plane.com/desktop/how-x-plane-works/), is official and promotional. The manuals and the developer blog are official; forum posts are not and are marked.

### X-Plane: blade elements

| Step | What X-Plane does | Source |
|---|---|---|
| Elements | Splits each wing, stabiliser and propeller blade into strips. "Ten elements per side per wing or stabilizer is the maximum". | How X-Plane Works |
| Air velocity per element | From the plane's linear and angular velocity and the element's position. "Downwash, propwash, and induced angle of attack from lift-augmentation devices are all considered". | same |
| Downwash on surfaces behind | Not computed from the flow: from the aspect ratio, taper and sweep of the wing and the distance of the tail, "going to an empirical look-up table to get the degrees of downwash generated per coefficient of lift". | same |
| Section forces | From 2D airfoil tables. "X-Plane is not a computational fluid dynamics program. Instead, X-Plane uses pre-defined airfoils". The tables cover −180° to +180°; only ±20° are set by parameters, the rest is a fixed shape (**unverified** beyond the heading in the manual). | [Plane Maker manual](https://developer.x-plane.com/manuals/planemaker/), [Airfoil Maker manual](https://developer.x-plane.com/manuals/airfoil_maker/) |
| Finite wing | Corrections on top of the 2D data: "finite wing lift-slope reduction, finite-wing CLmax reduction, finite-wing induced drag, and finite-wing moment reduction". | How X-Plane Works |
| Rate | "run over again at least 15 times per second". | same |
| Short and delta wings | A special case since version 12 for wings with "a leading edge sweep of about 45 to 75 degrees with a very low aspect ratio"; tuned with an F-4 pilot. Version 11 "didn't understand the difference between a delta wing and any other wing". | [X-Plane 12 flight model report](https://developer.x-plane.com/article/x-plane-12-flight-model-report), developer blog |
| Delay of the downwash | Tracking the wake was judged "completely NON-feasible for memory and CPU reasons". Version 11.40 adds the delay by algebra, from the rate of change of the angle of attack. Version 12 has "an ~25% or so increase in downwash". | [11.40 note](https://developer.x-plane.com/2019/09/experimental-flight-model-changes-in-x-plane-11-40/), X-Plane 12 report |

Stall and spins come out of the tables: each strip has its own angle of attack, so one wing can stall before the other. The page claims this as the advantage over other simulators and says of Microsoft Flight Simulator that it "cannot do this"; that sentence is marketing and predates the 2020 version. We found no statement of X-Plane on a fin next to a wing or on surfaces stacked closely.

### Three other simulators

| Simulator | Method | Source |
|---|---|---|
| JSBSim | Coefficient build-up: each force is a sum of terms, each from a lookup table over angle of attack and other states. The data comes from flight tests, textbooks or DATCOM (**unverified**), not from the geometry. Default step 1/120 s (`FGFDMExec.cpp`). | [Reference manual](https://jsbsim-team.github.io/jsbsim-reference-manual/user/concepts/forces-and-moments/) |
| FlightGear YASim | Builds the model from the geometry plus two performance points (approach and cruise): "The solver will generate an aircraft that matches these settings." Stall is given per wing: angle, width and "The height of the lift peak, relative to the post-stall secondary lift peak at 45 degrees." Induced drag has a multiplier that "isn't constrained well by the solution process, and may require tuning". | [README.yasim](https://sourceforge.net/p/flightgear/fgdata/ci/next/tree/Docs/README.yasim) |
| Microsoft Flight Simulator 2020 and 2024 | Forces at sample points on the surfaces ("two rows of green surface sensors" on the fuselage, the same on wings). The surface parameters are then fitted to performance targets: "the aircraft is run through a virtual wind tunnel in real time and the simulation performs 100 adjustment iterations". The figure of 1000 surface points appears only in forums (**unverified**). | [Geometry](https://docs.flightsimulator.com/html/mergedProjects/How_To_Make_An_Aircraft/Contents/Files/Flight_Model/Geometry.htm), [Basic aerodynamics](https://docs.flightsimulator.com/msfs2024/retail/samples-tutorials/tutorials/tuning-the-flight-model/basic-aerodynamics/) |

All four fit their model to a known aircraft: with airfoil tables, with flight test data or with performance targets. None computes the flow.

### What this means for this project

**What is the same.** Our first flight model was a blade element model. It laid strips along the flow at every step and computed `C_N = f·a·sin α + (1−f)·C_90·sin α` per strip, with Helmbold's lift slope per group of surfaces and a weight along the chord for the centre of pressure (`docs/flight/README.md` at commit `24d37e8`). Helmbold's slope played the role of X-Plane's finite-wing corrections, and the plate formula the role of its airfoil tables. The present model still has strips, local air velocity with rotation, and a full-angle section rule.

**What the lattice gains for folded paper planes.** We replaced the first model on 2026-12-09 for the reasons in [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip); X-Plane's descriptions show the same gaps:

- Very short surfaces. Blade elements start from 2D data and correct for the finite wing. For `AR` below 1 the correction is the whole answer. X-Plane added delta wings as a special case in version 12. The lattice computes the lift slope of any planform.
- A keel under a wing, winglets, dihedral. Each needs a rule in a blade element model; X-Plane's downwash table covers a tail behind a wing only. The lattice computes how every surface changes the flow at every other one.
- Layers close together. The lattice treats them through the same influence matrix.
- No airfoil data. A folded plane has no catalogue section. The only section is a flat plate, and for that one formula over all angles replaces the table.

**What blade elements do better.**

- Robust. A table lookup can not diverge. A fixed lattice is as robust; a free wake is not (section 4).
- Full-angle data from measurement. The tables hold measured stall and post-stall behaviour of the section. Our plate model does the same for the flat plate.
- Cost. 15 cycles per second with at most 10 elements per surface.

**What to adopt.**

- Full-angle section data for the separated share: we have it. The plate model is the flat plate's table over 360° in one formula with measured constants. Selig's correction of the plate drag by aspect ratio is the same kind of rule as our `C_90`.
- The downwash table: no. The lattice computes the downwash from the geometry, which a table per wing type can not do for folded shapes.
- The delay of the downwash: a candidate for later. Our lattices are steady, so the downwash of a wing reaches a tail at once. X-Plane's algebraic delay costs nothing. It matters for planes with a tail or canard; most paper planes have neither.
- The fitting to performance targets (YASim, Microsoft): no. We have no flight data per folded plane.

## 4. What the prototype measured

The prototype is an unsteady vortex lattice after Konstadinopoulos, Mook and Nayfeh: vortex rings on the panels, the no-flow condition at the panel centres, wake rings that leave marked edges and move with the local air. The force is the Kutta–Joukowski force on each bound segment plus the term from the rate of change of the circulation. It has three settings for the edges that shed a wake: the trailing edge only, the trailing and side edges, all edges.

Conditions for all tables unless stated: 8 panels along the chord and square panels (8 × 8 for `AR` 1), core radius a quarter panel, 12 chords of travel, the wake kept for 8 chords, mean over the last 40 % of the steps. "Present" is `paper-flight` at commit `2769b5e`, called through `Simulation::surface_loads()`. "Measured fit" is the fit of Torres and Mueller from note 06, written as normal force `K_p·sin α·cos α + π·sin² α` with their `K_p`, up to their stall angle. Beyond stall the reference is Lindenburg's fit from note 06.

### Rectangular plate, `AR` 1, normal force coefficient

| α | Measured fit or Lindenburg | Present | Lattice, trailing edge only | Free wake, trailing and side edges | All edges | All edges, first wake piece in the plane |
|---|---|---|---|---|---|---|
| 5° | 0.162 | 0.128 | 0.126 | 0.169 | diverges | 0.140 |
| 10° | 0.367 | 0.262 | 0.250 | 0.387 | diverges | 0.266 |
| 15° | 0.608 | 0.409 | 0.369 | 0.651 | diverges | 0.430 |
| 20° | 0.879 | 0.543 | 0.480 | 0.957 | diverges | 0.63 ± 0.11 |
| 25° | 1.170 | 0.649 | 0.582 | 1.298 | diverges | 0.97 ± 0.14 |
| 30° | stall at 28° | 0.737 | 0.674 | 1.668 | diverges | 1.24 ± 0.12 |
| 45° | 1.04 | 0.933 | 0.875 | 2.881 | diverges | 4.7 ± 2.7 |
| 60° | 1.13 | 1.058 | 0.951 | 4.082 | 2.9 ± 0.8 | diverges |
| 90° | 1.18 | 1.150 | 0.790 | 5.486 | 2.6 ± 1.4 | diverges |

"Diverges" means that the force grew beyond 100 within the run. The ± is the standard deviation over time.

Findings:

- **Side-edge vortex lift comes out of the geometry.** With a wake from the side edges the lattice lies 4 % to 11 % above the measured fit up to 25°. The present model lies 21 % to 45 % below. The result holds when the numerics change: at 20° it is 0.944 to 1.002 for a core radius of 0.1 to 0.5 panel, 0.942 for half the time step and 0.941 for 16 × 16 panels.
- **No stall.** The force of the side-edge setting keeps rising to 5.5 at 90°. The real plate stalls at 28° because the flow leaves the leading edge. The method has no rule for when that happens.
- **Separation at the leading edge was not stable.** With a wake from all edges the run diverges below 50°. Cause: a wake node released from the leading edge into still air lands on the next lattice line after one step, and the matrix becomes ill-conditioned. Side edges are safe because their wake rises off the surface. Elzebda's remedy, a first wake piece fixed in the plane of the plate and a least height of 0.05 chord above it, makes the runs stable up to 35°, but the values are 27 % to 29 % low at 10° to 20°, there is still no stall, and the runs diverge above 45°. For `AR` 2 the same setting gives 0.37 at 2°, where 0.094 is measured.
- **Deep stall is 2 to 3 times too high.** At 50° to 90° the all-edge runs give 2.6 to 3.3 with large swings; 1.15 to 1.18 is measured. Nearly all of the force is the term from the growing circulation. Ideal vortex sheets keep the vortex behind the plate together; a real wake loses it to turbulence. Fixing this needs a fitted decay rate. The present model's plate formula is 3 % below Lindenburg's fit at 90° and 11 % below at 45°.

### Other aspect ratios

Deviation from the measured fit, over the range of angles up to stall:

| `AR` | Angles | Present | Free wake, trailing and side edges | Lattice slope plus Larson's side-edge constant | Lattice slope plus π |
|---|---|---|---|---|---|
| 0.5 | 2° to 35° | −15 % to −42 % | +18 % to +29 % | −9 % to −16 % | −4 % at 20° |
| 1 | 2° to 25° | −14 % to −45 % | +4 % to +11 % | −10 % to −20 % | −5 % to −7 % |
| 2 | 2° to 10° | −9 % to −26 % | −2 % to +1 % | −6 % to −13 % | −4 % at 10° |

The free wake is too strong for `AR` 0.5. One likely reason: the two side-edge vortices lie close together over a narrow plate, and the lattice has too few panels across the span (4) to place them.

### Centre of pressure, `AR` 1, in chords behind the leading edge

| α | Present | Lattice, trailing edge only | Free wake, trailing and side edges | Li et al. (2D plate) |
|---|---|---|---|---|
| 2° | 0.181 | 0.141 | 0.157 | 0.206 |
| 10° | 0.291 | 0.144 | 0.211 | 0.310 |
| 20° | 0.371 | 0.154 | 0.244 | 0.378 |
| 30° | 0.368 | 0.175 | 0.261 | 0.370 |

The prototype's values carry a forward error of about a quarter panel (0.03 chord at 8 rows), because its rings lie on the panel outlines. Beyond that the free wake keeps the load 0.05 to 0.10 chord further forward than the present model. The present model moves the centre back with a measured 2D rule; the lattice has no separation at the leading edge and so no such shift. We have no measured centre of pressure for `AR` 1 to say which is right (note 06, open questions).

### Delta wing, `AR` 1

| α | Polhamus (note 06: `K_p` 1.35, `K_v` 3.2) | Present | Lattice, trailing edge only | Wake from the swept edges | Same, first wake piece in the plane |
|---|---|---|---|---|---|
| 5° | 0.142 | 0.119 | 0.132 | 1.08 | 0.091 |
| 10° | 0.327 | 0.252 | 0.262 | 1.46 | 0.196 |
| 15° | 0.552 | 0.421 | 0.386 | 3.1 | 0.35 ± 0.15 |
| 20° | 0.808 | 0.585 | 0.502 | diverges | 1.0 ± 1.3 |
| 30° | 1.385 | 0.806 | 0.704 | diverges | diverges |

The vortex over a swept leading edge is the case the suction analogy was made for, and the prototype failed at it. Single runs with other time steps held 0.87 to 0.92 at 20° for a while and then drifted between 1.2 and 2.9. The present model is 16 % to 42 % below Polhamus between 5° and 30°.

### The keel question: a thin plate of `AR` 0.1 in sideslip

16 panels along the length, 2 across the depth. The formula in the last column is slender-wing theory plus Larson's side-edge constant: `(π/2)·AR·sin β·cos β + π/(1+AR/2)·sin² β`.

| β | `C_N` present | `C_N` rear edge only | `C_N` rear and long edges | `C_N` formula | Acts at: present | Acts at: rear edge only | Acts at: rear and long edges |
|---|---|---|---|---|---|---|---|
| 2° | 0.007 | 0.005 | 0.014 | 0.009 | 0.12 | 0.03 | 0.17 |
| 5° | 0.022 | 0.012 | 0.053 | 0.036 | 0.18 | 0.03 | 0.27 |
| 10° | 0.096 | 0.023 | 0.151 | 0.117 | 0.29 | 0.03 | 0.30 |
| 20° | 0.562 | 0.044 | 0.429 | 0.400 | 0.35 | 0.04 | 0.31 |
| 30° | 0.837 | 0.060 | 0.817 | 0.816 | 0.37 | 0.06 | 0.34 |

"Acts at" is the distance behind the front edge as a share of the length. For `AR` 0.2 the picture is the same.

A dart in sideslip at 15 m/s without angle of attack: a flat delta wing of 0.28 m × 0.16 m with a keel 25 mm deep along the centre line (24 panels along the length, 8 across the wing span, 3 across the keel depth). Side force in newtons and where it acts as a share of the length:

| β | Present | Free wake, keel sheds at the rear only | Free wake, keel sheds at the rear and along its bottom edge |
|---|---|---|---|
| 1° | 0.0055 at 0.28 | 0.0050 at 0.15 | 0.0070 at 0.20 |
| 3° | 0.0175 at 0.30 | 0.0148 at 0.15 | 0.0297 at 0.19 |
| 5° | 0.0324 at 0.32 | 0.0246 at 0.15 | 0.0769 at 0.36 |
| 10° | 0.109 at 0.38 | 0.0486 at 0.15 | 0.175 at 0.38 |
| 20° | 0.530 at 0.42 | 0.0926 at 0.16 | 0.436 at 0.45 |
| 30° | 0.783 at 0.43 | 0.129 at 0.19 | 0.661 at 0.49 |

Findings:

- **Most of the keel force is edge vortex force.** With a wake along the bottom edge the side force at 3° to 10° is 1.6 to 2.4 times that of the present model. The present model catches up at 20° only because its plate model takes over at 14°.
- **The force acts further back, but not behind the centre of mass.** The linear force acts at the front (0.15). The vortex force moves the total to 0.36 to 0.49 of the length from 5° up. The centre of mass of the fixture dart lies at 54 % of the length ([Yaw and roll](../flight/README.md#yaw-and-roll)). So a free wake does not make the flat dart stable in yaw; it makes the keel's force larger and still ahead of the centre of mass. The cure is the shape of the keel, not the solver.
- **Limits of these numbers.** The point of action at 3° is not converged: 0.11, 0.19 and 0.27 for 20, 24 and 30 panels along the length. The force is: 0.203, 0.178 and 0.175 N at 10° for 20 panels with 4 and 8 strips across the wing and for 30 panels. With 10 panels it was 0.338 N, because one step of travel was longer than the keel is deep. A check of the joint: a keel under a wide flat wing must feel the same coefficient as a free plate of twice the depth. The prototype gives 0.202 against 0.198 with 16 strips across the wing, and 0.160 with 8. There is no measurement for this shape.

### A plate in free flight

The weighted plate of the validation tests (5 cm × 15 cm, thrown at 3 m/s with the nose 10° up), coupled to the lattice with the added mass on the left-hand side of the equations of motion:

| Plate | Edges that shed | Result | Present model |
|---|---|---|---|
| 12 folds at the front (glides) | Trailing and side edges | Climbs, loses speed to 0.36 m/s, drops, swoops twice; the force diverges after 1.66 s | Glides at 12° |
| 12 folds | All, first wake piece in the plane | Diverges after 1.03 s | Glides at 11° |
| No folds (tumbles) | All, first wake piece in the plane | Diverges after 0.34 s | Tumbles: 4.4 turns in 1.5 s |

No run reached the 5 s that the classification of the validation test needs. The prototype can not say anything about flutter and tumbling. The climb of the gliding plate fits the two findings above: no stall and a centre of pressure further forward.

### Cost

A wing of 8 × 4 panels plus a keel of 8 × 2 panels: 48 panels, at 5 m/s. One air step moves the plane by one panel length, which gives 200 air steps per second of flight. One thread, release build. The machine was busy with other jobs during the measurement: the program received 59 % of the wall time as processor time. The last column corrects for that.

| Wake length in rows (chords) | Rows that move freely | Wake segments | Milliseconds per air step, wall | Computing per second of flight, wall | Corrected for the load |
|---|---|---|---|---|---|
| 8 (1) | 8 | 520 | 6.6 | 1.3 s | 0.8 s |
| 16 (2) | 16 | 1040 | 17.4 | 3.5 s | 2.1 s |
| 32 (4) | 32 | 2080 | 51.6 | 10.3 s | 6.1 s |
| 64 (8) | 64 | 4160 | 147 | 29.4 s | 17 s |
| 128 (16) | 128 | 8320 | 813 | 163 s | 96 s |
| 64 (8) | 16 | 4160 | 58.8 | 11.8 s | 7 s |
| 32 (4) | 0 (wake fixed to the path) | 2080 | 6.1 | 1.2 s | 0.7 s |

- The present model needs 0.022 s per second of flight. The free-wake lattice needs 35 times that with one chord of wake and 800 times that with the eight chords that the tables above used.
- The cost grows by a factor of 2.6 to 3 for each doubling of the wake up to 64 rows, and by 5.5 for the last doubling. The algorithm is quadratic in the wake length: each wake node feels each wake segment. How the cost grows with the number of panels was not measured; by the algorithm, a longer edge sheds a wider wake, so the growth is between linear and quadratic.
- Even the cheapest row is at the limit of real time on one desktop core. A browser on a phone is several times slower (not measured). A tree code or a graphics processor could lower the cost; the method would still lack stall.

## 5. Recommendation

**Now:** keep the structure of [D10](../flight/README.md#d10-one-rigid-body-with-forces-per-strip) and [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) and replace two fitted rules by better-founded ones: vortex lift per free edge after Polhamus and Lamar with a constant of π for straight side edges, and a stall angle by aspect ratio. Reason: these are the two largest known errors (14 % to 45 % of the normal force of short wings), the fix is a formula with a source, it costs nothing at run time, and the prototype confirms it from the geometry alone. Keep the prototype's free-wake lattice with side-edge wakes as a reference for folded shapes at angles up to about 25°; it answers which edges carry vortex force and where it acts. **Later:** when the plane becomes flexible ([D17](../flight/README.md#d17-structural-stiffness-in-two-steps) step 2), use the planned bar-and-hinge mesh and feed it the lattice's force per strip (*as of 2026-12-11:* the flexible plane is built as a mesh of springs solved once per plane for a few modes, [D46](../flight/flexible-plane.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) to [D49](../flight/flexible-plane.md#d49-folded-up-is-a-state-that-the-bending-reaches), and the air sees the bent plane through turned strips on the fixed lattice, [D48](../flight/flexible-plane.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)); consider the delay of the downwash for planes with a tail; consider filling the edge vortex constants per plane from the free-wake lattice at fold time. **Never, for this project:** a grid or particle solver for the air in the flight loop (about 2000 times too slow on a phone, and no compute shaders in the WebGL2 fallback); a free wake with separation at leading edges in the flight loop (not stable here, 2 to 3 times off in deep stall, open research in 3D, and it needs a fitted constant for stall anyway); shell finite elements for the sheet (they refine the smaller error). The "most general and exact" model on paper is not the most exact one we can run: for thin sharp-edged plates in stall, measured formulas beat every inviscid method we tested and every viscous method we can afford.

## Proposed changes

| # | Idea | Comes from | Affects | Effort | Confidence | On `main` (2026-12-11) |
|---|---|---|---|---|---|---|
| 1 | Add vortex lift per free edge to the attached share: `K_v · sin² α` with the suction from the lattice; use π for straight side edges, Polhamus' constant for swept leading edges. Carries out change 3 of note 06 and settles its open question on the constant. | Section 2.4; prototype tables for `AR` 0.5, 1, 2 | [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) (the section "Vortex lift: not in this step" that this row once linked to is gone), [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) | Medium | High for rectangles of `AR` 0.5 to 2; medium for folded shapes | Built in part: vortex lift on narrow surfaces, with `K_v = π · min(2/AR, 1)` ([D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide)); not per free edge from the lattice suction. |
| 2 | Make the angle of the blend depend on the aspect ratio of the surface group (change 2 of note 06). Without it, change 1 adds lift that the blend removes again at 14°. | Section 2.4; note 06 | [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure), [The blend](../flight/README.md#the-blend) | Medium | High | Built: [D29](../flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide). |
| 3 | Check the keel after changes 1 and 2 against the prototype's dart table: side force 0.030 N at 3° and 0.175 N at 10° (15 m/s), acting at 0.36 to 0.38 of the length from 5° up. | Section 4, keel | [Yaw and roll](../flight/README.md#yaw-and-roll), validation table | Low | Medium: no measurement, point of action not converged at 3° | Not checked on 2026-12-11. |
| 4 | Move the prototype into the repository as a reference tool (a crate or an example outside the flight loop), with the plate tables of section 4 as its tests. *As of 2026-12-11:* the prototype is in git at `tools/flow-proto/` (commit 976034e), outside the flight loop; what remains of this change is the plate tables as tests, which was not checked here. | Section 4 | New tool; [D13](../flight/README.md#d13-validation-before-tuning) gains a reference for folded shapes | Medium | High that it is useful up to 25°; none beyond stall | The prototype is in the repository (`tools/flow-proto/`); tables as tests not checked. |
| 5 | State in "What the model leaves out" that a free wake does not cure the yaw instability of the flat dart, and why. | Section 4, keel | `docs/flight/README.md` | Low | Medium | Not checked on 2026-12-11. |
| 6 | Add a delay to the downwash on surfaces behind others, by algebra as in X-Plane 11.40, when planes with tails or canards matter. | Section 3 | [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) | Low to medium | Low: size of the effect for paper planes unknown | Not checked on 2026-12-11. |
| 7 | Later: fill the edge vortex constants per plane from the free-wake lattice at fold time, if changes 1 and 2 leave folded shapes wrong. A fill takes minutes natively today: one case of the plate sweeps took 11 to 15 s. | Sections 2.3 and 4 | Fold-to-flight step | High | Low | Not checked on 2026-12-11. |
| 8 | Record as decided: no grid or particle solver for the air, no free wake in the flight loop, bar-and-hinge instead of shell elements. | Sections 2.1, 2.2, 2.5 | `docs/flight/README.md`, [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) | Low | High | Not checked on 2026-12-11. |

## Not verified or not found

- Torres and Mueller's data reached us through note 06 (read off figures by others) on 2026-12-10, and all "measured fit" columns inherit that. *Corrected 2026-12-11:* the paper is read first-hand and confirms note 06's fit constants within 0.03 ([page 14, section 8](14-dart-aerodynamics.md#8-torres-and-mueller-plates-of-four-planforms-and-ar-05-to-2)).
- *Added 2026-12-11, from [page 14](14-dart-aerodynamics.md#what-should-change-on-other-pages):* two flow simulations of the dart now exist as data for the question of a reference solver (REQUESTS row 67). Schlüter's LES uses 1.6 million cells (a check with 3.8 million changed lift and drag by under 4 % at 20°); Chang et al.'s RANS uses 8 million cells; Ng et al.'s CFD uses 0.95 million. Their spread: Chang's RANS lies within 15 % of the water tunnel; Ng's CFD lies about 30 % below the tunnel; Schlüter's LES agrees with its tunnel within the balance error of ±0.1 N. Schlüter's LES lift table is a reference that the fast model could be tested against, with the caveats of page 14, section 1.
- No measured force data for a fin or keel of `AR` 0.1 to 0.5, and none for a keel under a wing. The keel numbers are computed, with the limits stated there.
- No measured centre of pressure for plates of `AR` 0.5 to 1 beyond small angles.
- No 3D vortex-method simulation of a falling plate, and no run times for the 2D ones.
- The cost table was measured on a busy machine. Measure again before quoting it elsewhere.
- Cost in the browser and on a phone was not measured.
- The claims marked **unverified** in the text.

## Sources

Read at the source or in a downloaded copy:

- Taira and Colonius 2009, low-aspect-ratio plates: <https://authors.library.caltech.edu/14450/1/Taira2009p1347J_Fluid_Mech.pdf>
- Shademan and Naghib-Lahouti 2020, large-eddy simulation of thin plates: <https://link.springer.com/article/10.1186/s42774-020-00038-7>
- Smith and Taira 2024, Table 1: <https://arxiv.org/pdf/2408.04801>
- Andersen, Pesavento and Wang 2005 (grid size only): <https://dragonfly.tam.cornell.edu/publications/2005_JFM_Andersen_Pesavento_Wang_a.pdf>
- FluidX3D README: <https://github.com/ProjectPhysX/FluidX3D/blob/master/README.md>
- Li et al. 2020, lattice Boltzmann with rigid bodies: <https://www.cs.columbia.edu/~cxz/publications/lbm-solid.pdf>
- Chen, Shao and Sugiyama 2026, SPH on graphics processors (abstract and performance section): <https://ir.library.osaka-u.ac.jp/repo/ouka/all/104610/ComputPhysCommun_322_110081.pdf>
- Martin, Umetani and Bickel 2015, OmniAD: <https://la.disneyresearch.com/wp-content/uploads/OmniAD-Data-driven-Omni-directional-Aerodynamics-Paper.pdf>
- Selig 2010, full-envelope simulation: <https://m-selig.web.engr.illinois.edu/pubs/Selig-2010-AIAA-2010-7635-FullEnvelopeAeroSim.pdf>
- Elzebda, thesis, Virginia Tech (sections 2.6 and the table for `AR` 1): <https://vtechworks.lib.vt.edu/server/api/core/bitstreams/9071b00c-e667-410f-8f0c-4f16d95c971e/content>
- Bird, Ramesh, Ōtomo and Viola 2021: <https://arxiv.org/pdf/2104.06091>
- Alvarez and Ning, reformulated vortex particle method: <https://arxiv.org/pdf/2206.03658>
- Vortex particles on graphics processors with a tree code: <https://arxiv.org/pdf/2610.29867>
- Jones and Shelley 2005: <https://math.nyu.edu/~shelley/papers/JS2004.pdf>
- Michelin and Llewellyn Smith 2009 (downloaded copy; the publisher's page needs a login): <https://link.springer.com/article/10.1007/s00162-009-0096-7>
- Loo and Alben 2025 (abstract): <https://arxiv.org/abs/2503.22606>
- X-Plane, "How X-Plane Works" (official, promotional): <https://www.x-plane.com/desktop/how-x-plane-works/>
- X-Plane Plane Maker manual: <https://developer.x-plane.com/manuals/planemaker/>
- X-Plane Airfoil Maker manual (headings): <https://developer.x-plane.com/manuals/airfoil_maker/>
- X-Plane 12 flight model report (developer blog): <https://developer.x-plane.com/article/x-plane-12-flight-model-report>
- X-Plane 11.40 flight model changes (developer blog): <https://developer.x-plane.com/2019/09/experimental-flight-model-changes-in-x-plane-11-40/>
- JSBSim reference manual, forces and moments: <https://jsbsim-team.github.io/jsbsim-reference-manual/user/concepts/forces-and-moments/>
- FlightGear, README.yasim: <https://sourceforge.net/p/flightgear/fgdata/ci/next/tree/Docs/README.yasim>
- Microsoft Flight Simulator SDK, geometry: <https://docs.flightsimulator.com/html/mergedProjects/How_To_Make_An_Aircraft/Contents/Files/Flight_Model/Geometry.htm>
- Microsoft Flight Simulator SDK, basic aerodynamics: <https://docs.flightsimulator.com/msfs2024/retail/samples-tutorials/tutorials/tuning-the-flight-model/basic-aerodynamics/>
- Microsoft Flight Simulator SDK, flow simulation debug window: <https://docs.flightsimulator.com/html/Developer_Mode/Aircraft_Editor/Debug/Debug_Aircraft_CFD.htm>

Opened by a search helper only, or not opened (**unverified**):

- Yang and Griffin 2021, grid point requirements: <https://arxiv.org/pdf/2010.15307>
- Chrome documentation, from WebGL to WebGPU: <https://developer.chrome.com/docs/web-platform/webgpu/from-webgl-to-webgpu>
- Leading-edge suction limit of 0.14: <https://arxiv.org/pdf/2206.11597>
- NASA CR-3764, suction analogy in a lattice: <https://ntrs.nasa.gov/api/citations/19840009063/downloads/19840009063.pdf>
- Polhamus, NASA TN D-3767: through note 06.
- Filipov et al., bar and hinge models (6OSME): <https://public.websites.umich.edu/~filipov/journal_papers/2016/6OSME.pdf>
- Liu and Paulino 2017: <https://pmc.ncbi.nlm.nih.gov/articles/PMC5666233>
- Khawale et al. 2026: <https://arxiv.org/pdf/2608.13770>
- Murua, thesis, Imperial College: <https://spiral.imperial.ac.uk/handle/10044/1/9756>

The prototype and its result tables were outside the repository when this note was written, in a scratch folder of the session. *As of 2026-12-11* they are in git in `tools/flow-proto/` (`src/` is the program, `results/` the tables, `tables.py` prints the comparisons); see proposed change 4.
