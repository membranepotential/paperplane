# The owner's requests and ideas

Every request, idea and decision of the project owner, in the order it came, with its state and the place where it is written down or built. This list exists so that no input gets lost between other work.

Rules:

- A new request gets a row here in the same turn in which it arrives, before any work on it starts.
- A row is never deleted. Its state changes, and the link moves to where the work is.
- The wording stays close to the owner's own words.
- [STATUS.md](../STATUS.md) says what is running now; [ROADMAP.md](ROADMAP.md) says in which order things are built. This list says what was asked.

States: **Done** (built and verified), **Partly** (some of it is on `main`), **In work** (an agent is on it), **Planned** (designed and in the roadmap, not started), **Idea** (recorded, not planned yet), **Open** (needs a decision or an action of the owner).

## The product

| # | Date | Request | State | Where |
|---|---|---|---|---|
| 1 | 2026-12-09 | A paper plane simulator with two stages, like Kerbal Space Program: fold a blank sheet by making creases, then throw it in a physical flight simulation. | Partly | Both stages work in the app: fold a plane from a blank sheet (or change a preset), shape it, throw it. Not yet tried by the owner. Open: see the rows below and [ROADMAP.md](ROADMAP.md). |
| 2 | 2026-12-09 | Real creases, with the thickness of the paper. Only logical creases are allowed. | Partly | [folding](folding/README.md), D5 to D9, [D27](folding/README.md). The engine refuses folds that paper cannot do, and the fold screen says why at the place. Tests fold all eight presets by hand through the screen, with points at a typed measure and "Turn over". Open: an earlier step's line cannot be changed; nothing can be saved. |
| 3 | 2026-12-09 | Research paper planes. Include well-known and world record models. | Done | [research](research/), eight preset planes in `crates/paper-fold/presets/`. Each preset still has to be checked by eye against its source (row 31). |
| 4 | 2026-12-09 | It should look good. Stylized papercraft look. | Partly | [rendering](rendering/README.md), [interface, D18](interface/README.md). Two look rounds are merged (G, G2): soft light, floor reflections, paper edges, exaggerated layer thickness. Not yet judged by the owner. |
| 5 | 2026-12-09 | A git repository with all documents as Markdown in `docs/`, a README as the hub, documents linked to each other. | Done | [README.md](README.md) |
| 6 | 2026-12-09 | Beautiful code. A fun project to learn from. | Ongoing | Root `CLAUDE.md`, one `CLAUDE.md` and one README per crate, a review after every merged workstream. |
| 7 | 2026-12-09 | Build with parallel subagents. The build plan is part of the documents. | Done | [ROADMAP.md, D16](ROADMAP.md#d16-contracts-first-and-one-owner-per-file) |
| 8 | 2026-12-09 | A wgpu renderer. Publishable on the web. Runs locally without a browser for full speed. Works in a mobile browser. | Partly | [architecture](architecture/README.md). Native and web builds work and are tested in four browser profiles. Hosting is open (row 36). |
| 9 | 2026-12-09 | Step-by-step folds, with the physical behaviour of paper as part of it. | Partly | The fold screen folds step by step with a preview of the moving paper and an animation ([D5](folding/README.md)). The bending of paper in the fold animation is an M4 item. |
| 10 | 2026-12-09 | No tape for now. | Done | [folding](folding/README.md). May come back with the story mode: Suzanne needs tape. |
| 11 | 2026-12-09 | The place: a long flight hall, a pretty wooden construction with much diffuse sunlight and a parquet floor. Cozy, inspires creativity. | Partly | The hall is on `main`, with separated colours and light bands on the floor (G2). Not yet judged by the owner. |
| 12 | 2026-12-09 | The style of the whole program: cozy but technical, fairly minimal, stylized but still realistic. | Partly | [D18](interface/README.md) |
| 13 | 2026-12-09 | Project name `paperplane`. Rename the parent folder. | Done | |
| 14 | 2026-12-09 | A global `CLAUDE.md` and one per crate. | Done | |
| 15 | 2026-12-09 | A plane also has structural properties: the fold in the middle builds a keel. Model that, in two steps (D17). | In work | [D17](flight/README.md#d17-structural-stiffness-in-two-steps), [D21](flight/README.md#d21-folded-up-in-the-air). The stiffness check runs during every flight: a plane whose member is overloaded for 0.04 s ends "folded up in the air" (of the presets The Basic, in a hard throw). Open: the Shape step does not show the check yet. Step 2, the flexible plane, is an M4 item. |
| 16 | 2026-12-09 | Target: a well-tested app that the owner can try standalone and in the browser, with many bugs already caught in testing, a good look and a fairly polished interface. | In work | [STATUS.md](../STATUS.md), Goal |
| 17 | 2026-12-09 | Use Playwright where a download fails. Test with Firefox and WebGPU. | Done | `web-tests/` |

## Flight

| # | Date | Request | State | Where |
|---|---|---|---|---|
| 18 | 2026-12-09 | A dart is stable because of its angled surfaces: when it yaws, one side meets the air more squarely and turns it back. Research it and fix the model. | Done | The cause was the preset: it was folded with a keel of constant depth; the published dart's keel deepens to the tail, and that makes it yaw-stable. The preset is now folded as published and flies straight when released 3° off at 5, 10 and 15 m/s. The model gained vortex lift on side edges and a stall angle by aspect ratio, both from sources. Still open: four other presets drift when thrown hard and crooked. [flight](flight/README.md) |
| 19 | 2026-12-09 | A comprehensive, general flight simulation that works with whatever model is thrown at it: a general engine, not one per plane type. | Partly | [D10, D11](flight/README.md); rule in `crates/paper-flight/CLAUDE.md`; test on all folded planes in `crates/paper-flight/tests/corpus_flights.rs`. |
| 20 | 2026-12-09 | Idea: a mesh of the geometry and a finite element solver, or something more advanced, as the most general and exact flight model. | Done (study) | [Research note 11](research/11-flow-solvers.md) with a prototype in `tools/flow-proto/`. Result: a grid solver costs about half an hour of computing per second of flight on a phone; a vortex lattice with a free wake gets the lift of short wings from the geometry but is unstable when the flow separates and 35 to 800 times slower. Recommendation: keep the present structure and replace two fitted rules by formulas with sources (vortex lift per free edge, stall by aspect ratio); both went to workstream B3. Finite elements fit the paper itself: the flexible plane of D17 step 2. |
| 21 | 2026-12-09 | Idea: X-Plane as a reference for aerodynamic solvers. | Done (study) | [Research note 11, "What flight simulators do"](research/11-flow-solvers.md#3-what-flight-simulators-do). X-Plane's blade elements are what the project's first flight model was; the lattice is more general for folded paper. One idea to take later: a delay of the downwash on surfaces behind others. |
| 22 | 2026-12-09 | Pointer: the Siemens article on the "aerodynamics of a cow" picture, as inspiration. | Idea | The article has no method or numbers. Taken from it: a wind tunnel view with streamlines over the folded plane, an M4 item in [ROADMAP.md](ROADMAP.md). Owner on 2026-12-10 (row 42): not essential to the game for now. |

## Interface and game

| # | Date | Request | State | Where |
|---|---|---|---|---|
| 23 | 2026-12-09 | A viewer in the app to look at the preset planes and see that they are good. | Done | The [plane gallery](interface/README.md#the-plane-gallery): every plane has a page with a turnable picture, five fixed views, facts, source and a walk through its fold steps. Works natively and in the browser. Not yet tried by the owner. |
| 24 | 2026-12-09 | Functional, pretty, and fun to use. | Ongoing | [STATUS.md](../STATUS.md), Goal. Screens are judged by feel as well: direct response, short loop, clear feedback. |
| 25 | 2026-12-09 | Throw controls that are good, simple and fun: an exact mode, and a "billiard" mode where the pointer sets the angle, holding charges the strength and letting go throws. | Partly | Both ways to throw are in the app ([interface: throwing](interface/README.md#throwing)): "Aim and hold" is the default and gets a small hand error, "Exact values" take typed numbers and stay exact. The gauge marks the speeds the plane takes; the release is shown in slow motion; the card names the flight and gives a tip from the flight model. Browser tests throw by mouse and by finger. Not yet tried by the owner or on a real touch device. |
| 26 | 2026-12-09 | An interaction for symmetric folds, such as the two wing folds of a dart or winglets. | Done | [interface: mirrored folds](interface/README.md#mirrored-folds), [D19](folding/README.md#d19-mirrored-folds-are-defined-on-the-sheet). With "Mirror" on, a fold is made on both sides as one step with one undo; a pair is refused together; "Set as mirror line"; the sheet panel says "Symmetric" or which fold has no partner; shaping keeps both sides alike. Not yet tried by the owner. Weak: the mirror line shows in the crease pattern only, not on the paper. |
| 27 | 2026-12-09 | The folds look visible on one side of the plane only; a plane should be folded symmetrically. (Later: in the newer screenshots both sides show creases.) | Done | The fold engine was exactly symmetric (measured). The renderer drew one wing about 5 mm higher than the other when it exaggerated the paper thickness. Fixed with a rule that uses the shaped geometry only; two tests (mesh and picture) fail if a symmetric plane is drawn asymmetric. |
| 28 | 2026-12-09 | Later, once folding and flight work well: a tutorial or story mode that goes through some models with their story, for example how the world records improved; the player builds them, then their own. Deferred until the sandbox is tested. | Idea | [ROADMAP.md, M5](ROADMAP.md#m5-story-mode-idea-not-planned-yet) |
| 29 | 2026-12-09 | If it is any good, maybe a release on Steam: it should also work as a Steam app later. | Planned | [architecture: a later release on Steam](architecture/README.md#a-later-release-on-steam), [research note 10](research/10-steam-release.md). Owner on 2026-12-10 (row 42): Steam integration comes later, when it is relevant. |
| 30 | 2026-12-09 | Plane gallery, stiffness check and the Steam items are phase 1 and can be done in parallel; only the story mode waits. | In work | Gallery: done (row 23). Stiffness check: in the flight, not yet in the Shape step (row 15). Steam items: not started (row 29). Steam items: put off by the owner on 2026-12-10 (row 42). |
| 31 | 2026-12-09 | Some planes in the plane gallery look very crooked: verify them. | Partly | The crooked look came from the renderer (one wing drawn higher) and off-centre pictures: both fixed; all 8 presets are mirror-symmetric. Every preset was compared with its published instructions (2026-12-10) and four were corrected: The Stable (wing folds parallel to the centre fold), Heavy-Nosed and Nakamura lock (slanted wing folds), The Champ (up-bend). Unsupported statements are gone from the gallery. Still open: seen from above, The Stable and Heavy-Nosed differ from the photos of their sources (wing tips too long; the nose point does not stand out); The Basic is listed as a dart though its source calls it a time-aloft plane. |

## How to work

| # | Date | Request | State | Where |
|---|---|---|---|---|
| 32 | 2026-12-09 | Work autonomously for a long time, keep the owner updated, keep going and do not stall. | Ongoing | |
| 33 | 2026-12-09 | Improve in depth instead of adding more and more features. Keep iterating on the fold engine, the flight engine and the app. | Ongoing | [STATUS.md](../STATUS.md), Next: every merged part gets a review and a fix round before new scope starts. |
| 34 | 2026-12-09 | Make sure everything is documented, especially the owner's ideas and requests. No input may get lost. | Done | This list. |
| 35 | 2026-12-09 | `serde_json`: use the newest version, as a one-time exception to the rule that a dependency must be seven days old. | Done | `Cargo.toml` |
| 39 | 2026-12-09 | Much CPU load and almost no GPU load on the owner's machine: use the GPU as much as possible for performance, and verify that the browsers use the GPU. | Done | Measured: the native app and Firefox drew on the graphics card, but three of the four Chromium test profiles drew on a software renderer. Now four of five profiles draw on the GTX 1650 (about 2 to 3 ms of the program's own work per frame, a frame every 16 to 17 ms), one profile stays on the software renderer on purpose, and `web-tests/tests/gpu.spec.ts` fails when a profile draws on another adapter than it promises. The app's "About" panel names the adapter, and a warning appears on a software renderer (there a frame takes 0.4 to 0.8 s). Most of the CPU load seen came from the agents' builds and tests. |
| 40 | 2026-12-10 | Have a subagent write documentation, especially about the mathematical and technical details of the flight and folding models, and other similar things. | Done | [flight/model.md](flight/model.md), [folding/model.md](folding/model.md), [rendering/model.md](rendering/model.md), each linked from the hub. Each formula was checked against the code by its writer and spot-checked at the merge. Still to do: correct the older docs where the writers found them out of date (STATUS, Next). |
| 41 | 2026-12-10 | The doc writers use visualizations, figures, mermaid diagrams and LaTeX formulas, to make the documents easier for the owner to understand. | Done | The three documents have 116 numbered equations, 47 drawn figures and 14 mermaid diagrams; figures are drawn from the program's own numbers. |
| 42 | 2026-12-10 | Of M4, the flexible plane and tucks and reverse folds are the important things: keep implementing them. The wind tunnel view is not essential to the game for now. Steam integration comes later, when it is relevant. | Partly | [ROADMAP.md, M4](ROADMAP.md#m4-depth) carries the order. Tucks and reverse folds: built in the fold engine ([design](folding/tucks-and-reverse-folds.md), D43 to D45); the fold screen's tools for them are in work. Flexible plane: [designed](flight/flexible-plane.md), the structure is in work. See [STATUS.md](../STATUS.md). |
| 43 | 2026-12-10 | On the realism of the flight model: the owner tries it first. Realism and fun may be separate goals. A guess: the heuristics likely miss some physics of paper planes. The owner reads the docs and tries the program. | Open | Waits for the owner's trial. For the reading: [flight/model.md](flight/model.md), sections 14 and 15, and [flight/flexible-plane.md](flight/flexible-plane.md), "What bending cannot explain". Found so far: the measured glide ratio of "about 5" is throw distance over launch height (the model's dart gives 4.5 by that method; steady glide 2.5, the source's balance 3.6 to 4); curved paper (camber) is the largest effect left out; bending matters for hard throws and for roll, not for the glide. |
| 44 | 2026-12-10 | Saving and loading planes should be built next. Claude may plan itself how to continue: in what order, and what runs in parallel. | Partly | Saving: the file format, the storage and the shelf "My planes" are on `main` ([design](interface/saving.md), D50 to D52) but not reachable yet; the menu, the gallery and the window get them in part 2, in work. The plan: [STATUS.md](../STATUS.md), Next. |

## Open with the owner

| # | Question | Since |
|---|---|---|
| 36 | Where the web build is hosted. | 2026-12-09 |
| 37 | The project has no GitHub remote, so the CI file has never run. | 2026-12-09 |
| 38 | Steam: when to start the paperwork (15 to 30 days plus waiting periods); whether a free web version may exist next to a paid Steam version (a question for Steamworks support); a legal check on named plane designs. | 2026-12-09 |
