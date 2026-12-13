# Research: prior art

Researched 2026-12-09. A claim marked **unverified** comes from a search summary, a store page or memory, not from a source I read in full. Everything else I read at the cited source.
Back to the [docs index](../README.md).

Summary: the closest project is Paper Planes Lab, a web simulator that tunes a paper plane and uses the same force model as our [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure). It does not fold sheets step by step. No tool or game I found combines step-by-step folding with layer stacking and a flight simulation. Most of our risk is in the fold interaction and in making failures readable, not in the layer-order algorithm. Our design avoids that algorithm, and the research confirms that this is the right choice.

## 1. Paper plane games and build-then-fly games

### Paper plane titles

| Title | What the player does | Flight model | Source and notes |
|---|---|---|---|
| Paper Planes Lab (web) | Picks one of 14 plane types or drags an outline. Changes nose folds, wing size, elevators, wing angle, paper, paper clips. No step-by-step folding. | 6-DOF, RK4 at 1000 steps per simulated second. Wings cut into thin strips, flat-plate model "from edge-on to flat-on", moving push point after Li et al. 2022, ground effect, wind. Paper bending and flutter left out. | [site](https://paperplaneslab.com/). Closest prior art. Source code not stated. |
| whatifs.fun Paper Airplane Simulator (web) | Build phase: one of 8 designs, dihedral, tail flap, optional paper clip, paper style, environment. Fly phase: slingshot throw. | Lift, drag, gravity, wind, a stall threshold on angle of attack. | [site](https://whatifs.fun/paper-airplane/). After the flight: distance, time, dotted path replay, personal best. |
| Fold & Fly (Steam, 2025) | Steers a plane through procedural worlds, collects stars. No folding on the store page. | Not described. | [store page](https://store.steampowered.com/app/3812280/Fold__Fly). 86% positive of 15 reviews. |
| Paper Sky (Steam, not released) | Adventure game. Switches between plane, ball and boat forms. | "Tight realistic physics", no detail. | [store page](https://store.steampowered.com/app/1617230/Paper_Sky). Other players' notes unlock abilities. |
| Paper Planes (Steam, early access) | Arcade team flight and battle royale with toy planes. | Arcade. | [store page](https://store.steampowered.com/app/2301500). One review. Folding not mentioned. |
| Folded Flyer (iOS) | "Plane Designer" for designs and colours, one-finger steering. | Not described. | **Unverified**: only a search summary, the store page returned HTTP 429. |

Reading: the genre splits in two. Arcade games fly a plane and add goals. Tuning simulators let the player change parameters of a fixed plane type. The gap I found is real folding with a physical result. This is **unverified as a statement about the whole market**: I searched stores and the web, not every platform. I found no player reviews with real criticism. The only complaint I saw was an unattributed itch.io comment that turning the nose felt wrong ([itch.io post](https://itch.io/post/8515486), game not named in the excerpt I saw). I cannot say what players praise or dislike in this genre.

### What Paper Planes Lab does that we should copy

All from its [site](https://paperplaneslab.com/):

- A plain verdict and a tip per design ("what to change"), next to lift, drag, balance point and gliding speed.
- "Throw it 40 times" with small random changes, to show typical distance and spread.
- A sweep of one setting over its range, and an optimizer for the longest flight.
- Pinned runs side by side, logged real test throws, and designs shared as a short code.

### Build-then-test games

- **Kerbal Space Program.** Shamus Young writes that "a great deal of the fun in KSP comes from iterative building": build, press go, watch it fail, repeat ([Young, 2013](https://www.shamusyoung.com/twentysidedtale/?p=19388)). He argues that a cost per part would replace fast iteration with slow analysis and invite save-scumming. A PC Gamer review says a player can revert to the moment of launch, and that accepting the mistake is often more fun (**unverified**, search summary of [the review](https://www.pcgamer.com/au/kerbal-space-program-review)). The official plane tutorial tells players to show the centre of mass and centre of lift and put lift slightly behind mass; one player reported that the hangar indicator did not match real flight (**unverified**, search summaries of the [wiki tutorial](https://wiki.kerbalspaceprogram.com/wiki/Tutorial:_Basic_Plane_Design) and a [Steam thread](https://steamcommunity.com/app/220200/discussions/0/2284960483106361312)).
- **Besiege.** The developer aim is "a middle ground between realistic simulation and quirky physics" (quoted by [PCGamesN](https://www.pcgamesn.com/besiege/the-broken-beyond-gravity)). Campaign of 55 levels and a level editor ([Wikipedia](https://en.wikipedia.org/wiki/Besiege_(video_game))). I found no source on its test loop or workshop.
- **SimplePlanes.** Store listings say every designer change affects flight, players can upload planes, and over 100,000 are available (**unverified**, [App Store listing](https://apps.apple.com/gb/app/simpleplanes/id823869162)). I found nothing on telemetry or flight graphs.

Takeaways for our game loop:

1. Retry must be instant and free. No cost per attempt.
2. A failed flight must say why. The KSP sources I read do not show how KSP does this, so this is our own requirement: classify the outcome (stall, nose dive, spin out, fine glide) and point at the cause.
3. Show balance before the throw, as KSP and Paper Planes Lab do.
4. Share a design as a short code. Our `FoldProgram` is small, so this is cheap.

## 2. Computational design and simulation of gliders

### Pteromys (Umetani, Koyama, Schmidt, Igarashi, SIGGRAPH 2014)

Source: [the paper](https://research.autodesk.com/app/uploads/2023/03/pteromys-interactive-design-and.pdf_recBi2ySn7hwQD2eS.pdf) (read in full text). What it is: an interactive design tool for hand-launched gliders cut from thin flat plates. The user edits a wing and fuselage outline; the tool simulates trajectories and optimises the shape while the user edits.

How the model works:

- The glider is a rigid body in 2D motion (horizontal, vertical, pitch), flying in still air. It assumes symmetric designs made of thin rigid plates.
- Force on a wing is `½ (Cd, Cl, Cm·L) ρ V² A`. The three coefficients depend on angle of attack α, Reynolds number, and two shape parameters of the planform (leading-edge and trailing-edge sweep angles). Reynolds scaling reduces the free parameters.
- Wings are cut into **wing elements** along the span. Each element gets its coefficients from the shared function and the forces are summed at a mounting point.
- The coefficient function is an interpolation with Gaussian radial basis functions. Ghost sample points enforce that `Cd` is even and `Cl`, `Cm` are odd in α. They tried other kernels, which gave unstable simulations.
- They tracked trajectories with a camera (±5 cm precision) from a launching device at 6 to 9 m/s. The data are 113 flights of 20 gliders. They fit the RBF weights by simulating each flight and minimising the distance to the tracked trajectory, adding sample points until the error converges. They used 10 centres.

Accuracy, as the paper states it: fitted and four held-out complex gliders follow the tracked paths much better than a ballistic path and better than a simpler blade-element model, shown in trajectory plots. The text I read gives no numeric error for the held-out gliders. The fitted lift curve peaks near 10° (stall) and resembles wind-tunnel data for a flat wing at Re ≈ 10⁴.

Optimisation: three costs. Pitch stability (pitching moment near zero over the flight envelope), vertical force balance (lift close to weight), and low drag. Each evaluates a force function over a speed and flight-path-angle grid, so it needs no trajectory simulation and runs interactively. In an informal study with four participants, median distances rose from 2.0 to 2.6 m (design and test only) to 6.3 to 8.6 m (with the optimiser). One participant's design (B) flipped about its long axis, and the paper's reported median for it (3.3 m) is in parentheses.

Stated limits: valid only for stable flight (large changes in the monitored quantities mean the simulation is no longer valid), symmetric thin-plate designs, no interaction between wings (a tail in the wake of a wing), no roll stability.

What we can take, and what to avoid:

| Take | Avoid |
|---|---|
| Fit a few parameters to recorded real flights. For us that is the [D13](../flight/README.md#d13-validation-before-tuning) validation: film a few real throws of a preset, track them, compare. | Their learned coefficients. They describe rigid balsa-like plates at Re ≈ 10⁴ and 6 to 9 m/s. Our model [D11](../flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) is already specific to flat sheets. |
| Cost terms as an **auto-trim hint**: find the trailing-edge bend that zeroes the pitching moment at the design speed and say so ("raise the elevator by about 3°"). | Their "stable flight only" scope as a design assumption. Paper planes stall and recover, and our game shows those flights. |
| Evaluating forces on a grid of speed and flight-path angle gives an instant "flies / does not fly" preview without a full trajectory. | Black-box learning. We have a physical model with few parameters, which is easier to explain to players. |

### Later work on paper planes

| Work | What it is | Takeaway |
|---|---|---|
| Obayashi, Junge, Ilić, Hughes (EPFL), Scientific Reports 2023 ([EPFL record](https://infoscience.epfl.ch/record/295813), [PubMed Central copy](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC10015042/)) | A robot arm cuts, folds and launches paper planes. Over 500 planes from 50 designs. A Gaussian mixture model links design parameters to behaviour groups: nose dive, glide, recovery glide. | The same design flies differently across launches ([summary of the paper via search](https://www.popsci.com/technology/paper-airplane-robot-epfl/), **unverified** beyond the abstract-level claims). So show a spread, not one number, and name the outcome classes. I did not read the full text. |
| Paper Planes Lab optimizer | Sweep and "hunt for the longest flight" ([site](https://paperplaneslab.com/)). Method not described. | The game can offer the same as a challenge mode. |
| Devpost "p a p e r a i r p l a n e s" ([page](https://devpost.com/software/p-a-p-e-r-a-i-r-p-l-a-n-e-s)) | Student project that breeds plane shapes with a genetic algorithm scored by a simple force-ratio simulation. UI not built. | Evolutionary search works with a cheap score, but the score is only as good as the model. **Unverified** details. |
| dtasada/paper ([repo](https://www.github.com/dtasada/paper)) | Open academic project: "physics engine to simulate the aerodynamics of a paper airplane and calculate the optimal shape". Folders `simulation`, `neural`, `thesis`. Unfinished, 0 stars. | Not reusable. Language and model are not documented on the page. |
| "Validation of Lift Modeling Accuracy in Python Through Paper Airplane Flight Behavior Analysis" ([EngrXiv](https://engrxiv.org/preprint/view/4696)) | Python simulation of a paper plane with lift and gravity, compared with a curve fit of the real flight. No numeric accuracy on the page, code availability not stated. | Not useful beyond showing that hobby validation is common. |

I found no reinforcement learning work on paper plane design. Only the robot study and the genetic algorithm project came up.

## 3. Folding software and the layer order

The hard problem in flat-folding software is finding the layer order for a given crease pattern. Our design does not have that problem. [D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) keeps a packet in a single stack order and updates it per fold. This section shows why that is the right call.

| Tool | What it does | Layer order | Takeaway |
|---|---|---|---|
| Flat-Folder (Ku; [repo](https://github.com/origamimagiro/flat-folder)) | Browser tool. Computes flat-folded states of a crease pattern from FOLD, SVG, OPX, CP. MIT licence. | Yes. One Boolean per pair of overlapping faces, constraints (taco-taco, taco-tortilla, tortilla-tortilla, transitivity), propagation from mountain-valley marks, split into independent components, brute-force search per component. Can show many valid states. | Use it as an offline test oracle: export our crease pattern as FOLD and check that Flat-Folder finds a valid state. |
| Akitaya, Demaine, Ku, "Computing Flat-Folded States" (OSME 2024; [paper](https://erikdemaine.org/papers/FlatFolder_OSME2024/paper.pdf)) | Theory behind it. | A facewise layer order can be **verified** in O(n³). Deciding whether a global flat-folded state exists is NP-hard. All valid states are computed in O(n³ + Σ tᵢ³ 2^tᵢ) over independent components. | Confirms that solving for layer order in general is expensive, and that verifying a given order is cheap. We store the order and could verify it in tests. |
| Rabbit Ear ([repo](https://github.com/robbykraft/Origami), [npm](https://www.npmjs.com/package/rabbit-ear)) | JavaScript origami library on the FOLD format, GPL-3.0. Has a `layer/` module that solves the face order of a folded model. | Yes. A mirror of its book shows `ear.layer.solver(graph)` takes a folded graph ([mirror](https://hn.jakechampion.name/reader/https://rabbitear.org/book/origami.html)). I did not find the algorithm described. | **Unverified** algorithm. GPL-3.0 means we cannot copy code into a non-GPL project. Read-only reference. |
| Origami Simulator (Ghassaei; [site](https://origamisimulator.org/), [repo](https://github.com/amandaghassaei/OrigamiSimulator)) | Folds all creases at once. GPU bar-and-hinge model with distance, face and angle constraints. A "fold percent" slider. | The pages say nothing about self-collision or layer order. | Fits our "later, visual only" bending animation. It does not give layer order. |
| ORIPA, Oriedita ([Oriedita](https://oriedita.github.io), [repo](https://github.com/oriedita/oriedita)) | Java crease-pattern editors. Oriedita is a fork of Orihime, simulates folding and checks flat-foldability with an extended Fushimi theorem for 4-crease vertices. | Computes the folded shape. Details **unverified** (search summary). | Crease-pattern editors, the opposite of our workflow. |
| Origami Editor 3D ([page](https://sourceforge.net/p/origamieditor3d/)) | Open-source Java "virtual paper folding", pre-alpha. Fold operations (reflect, rotate, cut) on a geometric version of the Yoshizawa-Randlett system. Saves the fold sequence. | The page does not mention layers. | The closest design to [D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) and [D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state) (a stored sequence). I did not see its interaction. |
| Tachi's tools ([page](https://origami.c.u-tokyo.ac.jp/~tachi/software/)) | Freeform Origami, Origamizer, Rigid Origami Simulator (kinematics of rigid origami). | The page does not say. | Not relevant for flat stacking. |
| Lang's TreeMaker | Not researched. | | |

### ReferenceFinder and landmark-based fold lines

[ReferenceFinder](https://langorigami.com/?p=118) (Robert Lang, GPL v2 per search summary) finds short fold sequences that place a point or line, such as one third of the edge, using the seven Huzita-Justin axioms. It returns the five best sequences, each with an error (distance to the target), a rank (number of folds) and the steps. Approximations are often better than 1 part in 1000, "roughly the limit of human folding precision".

What it teaches our [D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks):

- Landmarks come from earlier folds, so the set of reachable points grows with the number of folds. The rank (fold count) is a natural measure of how "easy" a landmark is.
- Human precision is about 1e-3 of the sheet. A snap tolerance and a test tolerance of this size are reasonable. This is my reading of the 1-in-1000 remark, not a number measured for planes.
- The program is useful offline for authoring presets that need fractional positions (Suzanne).

### Interactive folding: how a person specifies a fold

[Chang, Stuart, Plimmer, "Origami Simulator: a Multi-Touch Experience" (CHI 2009)](https://www.cs.auckland.ac.nz/~beryl/publications/CHI%202009%20Origami%20Simulator.pdf), read in full:

- They watched ten people fold three shapes and a paper plane. "Fold was universally achieved by dragging a corner to another corner, or dragging one edge to another edge." They call these point-to-point and line-to-line. A point can be a corner or an intersection of lines, a line can be an edge or a crease. This is exactly our `PointOnto` and `EdgeOnto`.
- The other frequent actions were flipping the paper over and rotating it. Most participants did not know how to tuck, and the rest tucked in many different ways.
- Their fold is one drag from a selected point or line to another, and takes effect on release. Points appear dynamically at intersections of lines.
- Nine participants folded a paper plane. All created the exact crease pattern, seven finished with the correct shape and orientation. Enjoyment scored 4.89 of 5, "the interaction felt natural" 3.67.
- They used touch size to switch modes (finger tip versus knuckle). Size detection was error prone, so they added a button mode. Users rated the button mode more intuitive but mostly used the size mode, "because it is faster". Lesson: avoid hidden modes, and make the fast path the default.
- A physics engine let tucks work by dragging the paper around fold lines, with no tuck operation. Their prototype lacked paper thickness, and the authors say that confused users about orientation and looked unnatural.

Other apps (App Store listings only, **unverified**): e Folding shows the fold line and where to put the finger per step; Origame lets the player fold with fingers toward a target shape; Origami: Learn Paper Folding animates each fold in 3D ([search result list](https://apps.apple.com/za/app/e-folding/id955285305)). I found no source that describes snapping or a drag-a-corner fold in a shipping app.

## 4. Paper thickness

| Work | Idea | Relevance |
|---|---|---|
| Tachi, thick rigid origami ([paper](https://origami.c.u-tokyo.ac.jp/~tachi/cg/ThickRigidOrigami_tachi_5OSME.pdf)) | Thicken a rigid-foldable pattern into constant or tapered plates and hinges, keeping the zero-thickness motion. | **Unverified**: I only saw a search summary. Aims at keeping rigid motion, which we do not need. |
| Offset panel technique (Edmondson, Lang, Howell, Magleby) | Offset panels or gaps keep the kinematics of the zero-thickness model through the full motion. | **Unverified**, summary only. Same remark. |
| Ku and Demaine, offset-crease folding ([paper](https://scripts.mit.edu/~jasonku/pdf/RIGID_IASS2016.pdf)) | Checks whether offset-crease foldings stay connected, with software. | Not read: certificate error. |
| "Folding Flat Crease Patterns with Thick Materials" (Ku, Demaine; [arXiv](https://arxiv.org/abs/1601.05747)) | Converts certain flat-foldable patterns into new ones with a facet-separated folded state, so thick material does not self-intersect locally. Gives conditions and a bound on the maximum thickness. No code on the page. | The only source I found with a bound on thickness. It changes the crease pattern, which our fixed fold steps cannot do. |

All of these keep rigid motion between flat and folded. Our case is simpler: paper is 0.1 mm and we only show the stack and refuse impossible folds. Our layer-height approach in [folding, Thickness](../folding/README.md#thickness) is enough. I found no interactive tool that shows realistic layer stacking. This is a negative result from searches, so it is **unverified**. The CHI 2009 prototype lacked thickness and the authors named that as a weakness.

## 5. Rendering paper

What I could verify is thin. Most sources I found describe general techniques, not paper.

| Topic | Finding | Take |
|---|---|---|
| Thin-sheet translucency | Habel, Kusternig, Wimmer shade leaves with a BSSRDF for thin slabs, stored in the Half-Life 2 basis; this is more than we need ([paper](https://www.cg.tuwien.ac.at/research/publications/2007/Habel_2007_RTT/Habel_2007_RTT-Preprint.pdf)). They compare against a "simple, yet state-of-the-art" diffuse translucency term based on a diffuse BTDF, `n · l` on the back side. | Our [D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits) translucency term (back-lit glow divided by the layer count) is the simple variant. Keep it. Do not build a thickness-aware BSSRDF. |
| Light shafts | GPU Gems 3 chapter 13: each pixel samples the rendered image along a ray toward the light's screen position, with weight and decay. One fragment pass, a fixed loop of texture reads, downsampling helps ([chapter](https://developer.nvidia.com/gpugems/gpugems3/part-ii-light-and-shadows/chapter-13-volumetric-light-scattering-post-process)). | Works without compute shaders. Limits stated there: it needs a bright source, estimates occlusion, streaks with textured occluders, breaks when the light is near or off screen. Our skylights are many windows along a ridge, not one point, so this is a weak fit. Alternative: a few additive soft cone meshes, which I did not find a source for (**unverified**). |
| Ambient occlusion | GTAO (Jimenez et al.) runs in about 0.5 ms on a PS4 at 1080p with a half-resolution buffer, and extends to directional occlusion with spherical harmonics ([Activision paper](https://www.activision.com/cdn/research/Practical_Real_Time_Strategies_for_Accurate_Indirect_Occlusion_NEW%20VERSION_COLOR.pdf)). three.js has a GTAO example that falls back to WebGL2 ([example](https://threejs.org/examples/webgpu_postprocessing_ao)). | For the hall, baked AO plus a baked sky ambient term is the common choice ([Unity forum thread](https://discussions.unity.com/t/webgl-lighting-tips/836795), weak source). For paper folds, our own layer-count darkening is cheaper than screen-space AO and sees the real stack. One source calls SSAO "a good hack for visibility, but not for irradiance". |
| Stylised paper in games | Tearaway: built every object from real paper first ([GamesBeat preview](https://gamesbeat.com/tearaway-is-a-love-letter-to-paper/), search summary). The GDC talk page does not describe the shading ([Game Developer](https://gamedeveloper.com/design/video-building-the-touchy-feely-world-of-i-tearaway-i-)). Paper Mario: Color Splash artists studied real paper textures ([Game Informer](https://gameinformer.com/b/features/archive/2016/12/28/afterwords-paper-mario-color-splash), search summary). Paper Cut Mansion: hand-drawn cutouts with a Multiply layer over a cardboard texture, modelled in Blender with a Solidify modifier for edge thickness ([Game Developer deep dive](https://gamedeveloper.com/art/deep-dive-how-paper-cut-mansion-was-made)). Lumino City: physical sets with real lights and motors (**unverified**, search summary). | Shader details for Tearaway, Origami King, Papetura and Unfolded: not found. What transfers: photograph real paper under a window and match it; show edge thickness at the stack's edge, as Solidify does. |

I could not confirm anything about the rendering of Paper Mario: The Origami King, Papetura or Unfolded. Do not cite them as technique sources.

## 6. Teaching value

| Tool | What it shows | Takeaway |
|---|---|---|
| NASA Student Airfoil Interactive (FoilSim III; [page](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/foilsimstudent/)) | Edge view with moving particles, frozen colour snapshot, streamlines, a probe with a smoke trail, surface pressure and velocity plots, drag polar, and lift and drag against each input. Ideal-flow lift, optional stall model above 10°, 2D only. Source on GitHub. The page mentions no force arrows. | Plots of a quantity against one input help a learner see cause and effect. Our sweep of one parameter in the CLI could feed such a plot. Its flow is 2D ideal flow, not ours. |
| XFLR5 | The neutral point is found from the pitching-moment curve at several CG positions; the static margin is the CG-to-neutral-point distance as a share of chord ([Deperrois guide, search summary](https://www.slideshare.net/slideshow/xflr5andstabilityanalysisforaerodynamicspdf/266665194)). | A single "static margin" number with a sign is the clearest balance measure. For paper planes: show CG, neutral point and the margin. **Unverified** for stall and dive: I found no source on how these tools explain stalls. |
| KSP centre of mass and centre of lift | A beginner rule: lift slightly behind mass ([wiki tutorial, search summary](https://wiki.kerbalspaceprogram.com/wiki/Tutorial:_Basic_Plane_Design)). | Players learn a simple rule from two markers. |
| Paper Planes Lab | Lift, drag, balance point, glide speed, a plain verdict and a tip. | Closest model for our feedback panel. |

For stalls and dives I found no source on what visualisation works. My own proposal, not verified: during a flight, draw the angle of attack as a gauge with the stall angle marked, and replay the moment of stall with the force arrows on. This is cheap with the plan in [D14](../rendering/README.md#d14-stylized-papercraft).

## Proposed changes

Ordered by value for effort. "Confidence" is my belief that the idea improves the result.

| # | Idea | Comes from | Affects | Effort | Confidence | On `main` (2026-12-11) |
|---|---|---|---|---|---|---|
| 1 | Make point-to-point and line-to-line drags the primary fold gesture. Snap to facet corners and line intersections, commit on release. Offer explicit mode buttons instead of touch-size or hidden modes. | CHI 2009 study | Folding (UI), [D7](../folding/README.md#d7-fold-lines-are-defined-by-landmarks) | Small | High | Built: the fold tools "Point to point", "Edge to edge" and "Two points" ([D56](../interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills)). |
| 2 | Balance panel before the throw: centre of mass, neutral point or centre of pressure, signed margin, a one-line verdict and a tip. | Paper Planes Lab, KSP, XFLR5 | Game loop, flight | Small | High | Built: the Balance tab on the fold screen, with a verdict line (REQUESTS row 104 asks for better wording). |
| 3 | Classify every flight (stall, nose dive, recovery glide, spin out, clean glide) and say it on the landing screen. | EPFL behaviour groups, Paper Planes Lab verdict | Game loop, flight | Small | High | Built: the class of a flight, [D20](../flight/README.md#d20-a-flight-report-from-the-trajectory-and-the-model) and [D36](../flight/README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise). |
| 4 | Instant free retry, undo of the last fold, no cost per attempt. | Young on KSP | Game loop | Small | High | Built: undo and redo on the fold screen (interface page). |
| 5 | Share a design as a short code of the `FoldProgram`. | Paper Planes Lab | Game loop, folding | Small | Medium | Not checked on 2026-12-11. |
| 6 | "Throw it N times" with small random throw changes. Show a spread, not one distance. | Paper Planes Lab, EPFL | Flight, game loop | Small | High | Built: "Throw it 20 times" (REQUESTS row 83). |
| 7 | Export FOLD with face orders and check it in Flat-Folder (MIT) in a test script. | Flat-Folder | Folding tests | Small | Medium | Built in part: FOLD export in `crates/paper-fold/src/fold_file.rs`; the check in Flat-Folder was not confirmed here. |
| 8 | Keep [D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top)'s single global stack order. Do not build a layer solver. | Akitaya, Demaine, Ku | Folding | None | High | Not checked on 2026-12-11. |
| 9 | Keep the simple translucency term (`n · l` on the back, divided by layers). No BSSRDF. | Habel et al. | Rendering | None | High | Not checked on 2026-12-11. |
| 10 | Pin runs side by side and replay with a ghost of the previous best. | Paper Planes Lab, whatifs.fun | Game loop | Medium | Medium | Not checked on 2026-12-11. |
| 11 | Auto-trim hint: suggest the trailing-edge bend that zeroes the pitching moment at the design speed. | Pteromys cost terms | Flight, game loop | Medium | Medium | Not checked on 2026-12-11. |
| 12 | Validate flight against filmed real throws of the presets, fitting only a few parameters. | Pteromys fitting | Flight ([D13](../flight/README.md#d13-validation-before-tuning)) | Medium | Medium | Not checked on 2026-12-11. |
| 13 | Use ReferenceFinder offline to author preset folds that need fractional positions. Optionally show "how to fold at 1/3" hints in the game. | ReferenceFinder | Folding, presets | Medium | Medium | Not checked on 2026-12-11. |
| 14 | Angle-of-attack gauge with the stall angle marked, plus a stall replay with force arrows. | My own proposal, FoilSim's plots for context | Teaching, rendering | Medium | Medium, unverified | Not checked on 2026-12-11. |
| 15 | Baked AO and baked sky ambient for the hall. Use layer-count darkening for the paper. Skip screen-space AO at first. | GTAO, Unity thread | Rendering | Medium | Medium | Not checked on 2026-12-11. |
| 16 | Sweep one parameter and plot distance. Offer an "optimise" challenge. | Paper Planes Lab, FoilSim | Flight, game loop | Medium | Medium | Not checked on 2026-12-11. |
| 17 | Light shafts from soft additive cones in the hall, not the screen-space radial blur. | GPU Gems 3 limits | Rendering | Medium | Low, unverified | Not checked on 2026-12-11. |
| 18 | A dedicated guided tuck step, because users cannot invent one. | CHI 2009 | Folding (later) | Large | Medium | Not checked on 2026-12-11. |
| 19 | Do not copy Pteromys' learned coefficients or Rabbit Ear code. | Pteromys scope, GPL-3.0 | Flight, folding | None | High | Not checked on 2026-12-11. |

## Sources

Read in full or in the part relevant to the claim:

- Pteromys paper, Autodesk Research: https://research.autodesk.com/app/uploads/2023/03/pteromys-interactive-design-and.pdf_recBi2ySn7hwQD2eS.pdf
- Pteromys project page: https://cgenglab.github.io/en/publication/sigg14_pteromys
- Akitaya, Demaine, Ku, Computing Flat-Folded States: https://erikdemaine.org/papers/FlatFolder_OSME2024/paper.pdf
- Flat-Folder repo: https://github.com/origamimagiro/flat-folder
- Rabbit Ear repo: https://github.com/robbykraft/Origami
- Origami Simulator site and repo: https://origamisimulator.org/ , https://github.com/amandaghassaei/OrigamiSimulator
- Chang, Stuart, Plimmer, Origami Simulator multi-touch, CHI 2009: https://www.cs.auckland.ac.nz/~beryl/publications/CHI%202009%20Origami%20Simulator.pdf
- Origami Editor 3D: https://sourceforge.net/p/origamieditor3d/
- ReferenceFinder (Lang): https://langorigami.com/?p=118
- Tachi software page: https://origami.c.u-tokyo.ac.jp/~tachi/software/
- Ku, Demaine, thick materials, arXiv abstract: https://arxiv.org/abs/1601.05747
- Paper Planes Lab: https://paperplaneslab.com/
- whatifs.fun Paper Airplane Simulator: https://whatifs.fun/paper-airplane/
- Steam pages: https://store.steampowered.com/app/3812280/Fold__Fly , https://store.steampowered.com/app/1617230/Paper_Sky , https://store.steampowered.com/app/2301500
- Shamus Young on KSP: https://www.shamusyoung.com/twentysidedtale/?p=19388
- NASA Student Airfoil Interactive: https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/foilsimstudent/
- Habel et al., translucency for leaves: https://www.cg.tuwien.ac.at/research/publications/2007/Habel_2007_RTT/Habel_2007_RTT-Preprint.pdf
- GPU Gems 3, volumetric light scattering: https://developer.nvidia.com/gpugems/gpugems3/part-ii-light-and-shadows/chapter-13-volumetric-light-scattering-post-process
- Paper Cut Mansion deep dive: https://gamedeveloper.com/art/deep-dive-how-paper-cut-mansion-was-made
- Tearaway GDC talk page: https://gamedeveloper.com/design/video-building-the-touchy-feely-world-of-i-tearaway-i-
- dtasada/paper repo: https://www.github.com/dtasada/paper
- EngrXiv Python lift validation: https://engrxiv.org/preprint/view/4696

Seen only in search results or summaries (treat as **unverified**):

- EPFL paper robot study: https://infoscience.epfl.ch/record/295813 , https://www.ncbi.nlm.nih.gov/pmc/articles/PMC10015042/ , https://www.popsci.com/technology/paper-airplane-robot-epfl/ (Nature page needs a login redirect)
- Devpost genetic algorithm project: https://devpost.com/software/p-a-p-e-r-a-i-r-p-l-a-n-e-s
- Folded Flyer and other iOS apps: https://apps.apple.com/app/479192381 , https://apps.apple.com/za/app/e-folding/id955285305
- itch.io comment: https://itch.io/post/8515486
- PC Gamer KSP review: https://www.pcgamer.com/au/kerbal-space-program-review
- KSP wiki tutorial and Steam thread: https://wiki.kerbalspaceprogram.com/wiki/Tutorial:_Basic_Plane_Design , https://steamcommunity.com/app/220200/discussions/0/2284960483106361312
- Besiege: https://www.pcgamesn.com/besiege/the-broken-beyond-gravity , https://en.wikipedia.org/wiki/Besiege_(video_game)
- SimplePlanes listing: https://apps.apple.com/gb/app/simpleplanes/id823869162
- Rabbit Ear: https://www.npmjs.com/package/rabbit-ear , https://hn.jakechampion.name/reader/https://rabbitear.org/book/origami.html
- Oriedita: https://oriedita.github.io , https://github.com/oriedita/oriedita
- Thick origami: https://origami.c.u-tokyo.ac.jp/~tachi/cg/ThickRigidOrigami_tachi_5OSME.pdf , https://scripts.mit.edu/~jasonku/pdf/RIGID_IASS2016.pdf
- XFLR5 guide: https://www.slideshare.net/slideshow/xflr5andstabilityanalysisforaerodynamicspdf/266665194
- GTAO paper and three.js example: https://www.activision.com/cdn/research/Practical_Real_Time_Strategies_for_Accurate_Indirect_Occlusion_NEW%20VERSION_COLOR.pdf , https://threejs.org/examples/webgpu_postprocessing_ao
- Unity forum, baked ambient: https://discussions.unity.com/t/webgl-lighting-tips/836795
- Tearaway and Paper Mario press: https://gamesbeat.com/tearaway-is-a-love-letter-to-paper/ , https://gameinformer.com/b/features/archive/2016/12/28/afterwords-paper-mario-color-splash
