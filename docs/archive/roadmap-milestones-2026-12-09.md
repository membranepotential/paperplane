# Roadmap: the first plan, milestones M0 to M4

Written on 2026-12-09, with the owner's order for M4 added on 2026-12-10; moved here on 2026-12-11. It is history: M0 to M3 and most of M4 are built. The current plan is [the plan from 2026-12-11](../ROADMAP.md#the-plan-from-2026-12-11), which also holds every item of this page that is not built and still wanted. The rules of parallel work are [D16](../ROADMAP.md#d16-contracts-first-and-one-owner-per-file); how a brief looks today is in the project skill `agent-round` (`.claude/skills/agent-round/SKILL.md`, "The brief").

Back to the [archive](README.md).

What became of it, checked against `main` on 2026-12-11:

| Part | On `main` | Open items, now in the plan |
|---|---|---|
| M0, M1, M2 | Built | None |
| M3 waves 1 and 2 | Built: saving (D50 to D52), the fuzz test, the random player, browser tests in five profiles | None |
| M3 wave 3 | Built: the test guide [TRY-IT.md](../TRY-IT.md), the licence check (`deny.toml`, run by `tools/check`), the interface checked at 1280 by 800 | Hosting, a first CI run with the Windows build, the browser's frame cost: [step 7](../ROADMAP.md#step-7-quality-and-release) |
| M4 | Built: the flexible plane (D46 to D49), tucks and reverse folds (D43 to D45, D56), vortex lift, a bent trailing edge as camber (D22) | Steam: [step 7](../ROADMAP.md#step-7-quality-and-release). Bending paper in the fold animation, ground effect, wind and an outdoor scene, FOLD import, the wind tunnel view: [Later](../ROADMAP.md#later-wanted-but-in-no-step-yet) |
| M5, story mode | Not built | [Story mode](../ROADMAP.md#story-mode-an-idea-not-planned) |
| Risks | The layer-height risk came true | Round "layers that meet", [step 2](../ROADMAP.md#step-2-the-owners-test-the-interface) |

## Milestones

```text
M0 Foundation ─▶ M1 Core (3 parallel) ─▶ M2 Game (3, then 6 parallel) ─▶ M3 Test, polish, release ─▶ M4 Depth (independent items)
```

### M0: Foundation (main session, not parallel)

| Step | Result |
|---|---|
| Create the workspace and the six crates | `cargo build` passes |
| Pin dependencies | Newest egui release and the wgpu version it requires |
| Set up continuous integration | Format, clippy, tests, web build |
| Write `paper-geom` | Small and needed by everything else, so it is built first: convex polygon split, overlap, area, triangulation, line, 2D isometry, tolerance, unit newtypes. Unit and property tests pass. |
| Write the contracts | Public types of `paper-fold` (`FoldProgram`, `Step`, `LineSpec`, `Packet`, `PlaneGeometry`, errors), `paper-flight` (`ThrowParams`, `AeroParams`, `Simulation`, `Trajectory`), `paper-render` (`Renderer`, `Scene`, `Camera`) |
| Write three hand-made `PlaneGeometry` fixtures | Flat sheet, flat plate with a weighted edge, simple dart. Flight and rendering use them before folding exists. |

M0 ends with a commit on `main` that every M1 worktree starts from.

### M1: Core (three workstreams in parallel)

| Workstream | Owns | Builds | Acceptance |
|---|---|---|---|
| **A: Fold core** | `crates/paper-fold/` | `fold()` with cut, flap search, rules, move. `Crease` steps and landmarks. `shape()` with hinge angles and layer heights. Classic dart preset. FOLD export. | Property tests: area, mass and paper distances preserved, Kawasaki and Maekawa hold. Each rule has a test that triggers its error. The dart preset gives the same total mass and centre of mass as the dart fixture, within 1 mm. |
| **B: Flight core** | `crates/paper-flight/`, `crates/paper-cli/` | Mass properties, aerodynamic surfaces, strips and stations, force model, integrator, landing. Command-line tool that flies a fixture and prints distance, time and a trajectory file. | The validation table in [flight, D13](../flight/README.md#d13-validation-before-tuning), except the preset rows. |
| **C: Renderer** | `crates/paper-render/`, `crates/paper-app/` | Window, the four passes ([D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits)), paper mesh and shader on the fixtures, hall, orbit camera, drawing to an image. Web build with WebGL2 fallback. Orbit camera by mouse and by touch. | Native window shows the dart fixture in the hall. Image test passes. The web build loads in a browser. |

The three do not touch each other's files. A and B meet only at `PlaneGeometry`, B and C only at `Trajectory`, both fixed in M0.

Notes for the three briefs:

- The fold and flight signatures in `packet.rs` and `paper-flight/src/lib.rs` are targets. An agent may refine them and reports every deviation. The frozen files listed in `CLAUDE.md` are not negotiable.
- The dart fixture has no upward bend at the trailing edge, so it has no trim and flies like a thrown dart. The flight validation therefore rests on the flat sheet and the weighted plate.
- The renderer agent checks its work by drawing to an image and looking at the image, not by opening windows.
- Agents do not install tools. A missing tool (for example trunk for the web build) is reported.
- Each agent commits on its own branch and does not merge.

### M2: Game (two steps)

M2 starts when M1 is merged.

**Step 1: revise and prepare** (three workstreams in parallel, disjoint crates)

| Workstream | Owns | Builds | Acceptance |
|---|---|---|---|
| **B2: Force model revision** | `crates/paper-flight/` | The corrections from [research: aerodynamic data](../research/06-aerodynamic-data.md) and the limits found in M1: the centre of pressure follows the measured curve without a cap, `C_90` and the stall angle depend on the aspect ratio, rotational lift and added mass so that a sheet balanced at mid-chord tumbles, a start value for edge drag. | Every row of the [validation table](../flight/README.md#d13-validation-before-tuning) passes without an ignored test. |
| **S: App shell and interface kit** | `crates/paper-app/` | The stage switch with the three steps, the theme and shared widgets of [D18](../interface/README.md#d18-one-notebook-style-interface-for-all-screens), the layout for desktop and phone with empty panels, the web build with `trunk`, the first browser test. | The app starts natively and in the browser, shows the dart, and switches between the three steps. The browser test passes in Firefox (WebGPU) and Chromium (WebGL2), at desktop and phone size. |
| **A2: Fold core follow-up** | `crates/paper-fold/` | Fixes from the review of M1, the classic presets that straight folds can express, a fuzz test over random fold programs. | Each preset folds, shapes and passes its test. The fuzz test finds no panic. |

**Step 2: the screens** (six workstreams in parallel)

`paper-app` is split by module so that three agents can work in it. All of them use the widgets and words of [interface](../interface/README.md) and do not style anything themselves.

| Workstream | Owns | Builds | Acceptance |
|---|---|---|---|
| **D: Fold screen** | `crates/paper-app/src/fold_stage/` | The four fold tools with snapping and preview, flap choice, valley or mountain, fold animation, undo and redo, hints for refused folds that mark the blocking facet, the crease pattern drawing, the steps list, shaping with sliders. | A scripted input sequence folds the classic dart from a blank sheet with the mouse, and again by touch at phone size. |
| **E: Throw screen** | `crates/paper-app/src/throw_stage/` | Throw controls, live flight, chase and side cameras, trail, the flight record drawing, the result card with the flight class and tip, "Throw again", "Throw it 20 times", replay with a time slider and force arrows, a debug panel for `AeroParams`. | A scripted input sequence throws a preset, reads distance and time, and replays the flight, with the mouse and by touch. |
| **F: Tuning and flight classes** | `crates/paper-flight/tests/`, `crates/paper-flight/src/classify.rs` | Tune `AeroParams` against the validation table and the measured paper plane data. Classify a trajectory into the flight classes of [interface: throwing](../interface/README.md#throwing). The balance values for the balance drawing. Golden trajectories for every preset. | Each preset's flight has the expected class. Golden trajectories are recorded. |
| **H: Stiffness check** | `crates/paper-flight/src/structure/` | Step 1 of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps): bending of wings and fuselage from beam formulas with the values of [research: paper structure](../research/07-paper-structure.md), the report, the load limit, and the flight ending "folded up in the air". | A strip fixed at one end sags as the beam formula says. The dart is stiffer along its length than the flat sheet by a large factor. A flat sheet thrown hard folds up; the dart thrown gently does not. |
| **V: Plane gallery** | `crates/paper-app/src/gallery/` | A start screen that shows every preset plane as a rendered picture with its name, kind and one-line description; choosing one opens it. Each plane can be walked through step by step in the fold screen and turned freely in the shape view, so a person can check a preset by eye. | The gallery shows every preset at desktop and phone size. A headless script opens each plane and steps through its folds without an error. |
| **G: Look** | `crates/paper-render/` | Paper grain, translucency, crease shading, soft shadows, cutting mat, hall details, fold previews and snap marks in the interface colours. | Image tests updated. The main session approves the look from screenshots. |

G also closes the open findings of the review of the M1 renderer:

- Draw the overlay lines at the end of the scene pass and resolve there, so the multisampled colour and depth are not stored and loaded again (about 48 bytes per pixel each way, costly on phones). Cap the render resolution on high pixel densities. Redraw only when something changed.
- Without float render targets (some WebGL2 devices) the scene is stored in 8 bits and clips before the exposure is applied: apply the exposure in the scene shaders or use a 10-bit format.
- Thickness exaggeration thickens each layer but does not spread the stack; rims of stacked layers then overlap.
- Shadow offsets are fixed (1 cm on the floor, 3 mm on paper), large for a 30 cm plane: scale them with the shadow map's texel size.
- Gaps against [D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits): the hall casts no shadow, translucency ignores the layer count, no darkening between close layers, crease caps are built per panel.
- Tests: cover layers above the first, panels facing down, crease flags and the edge distance in the mesh; a test that mirrors the picture must fail.
- Types: `Camera` and `Pose.rotation` have public fields that carry an invariant; material codes travel as `f32` and are compared with thresholds.

The main session fixes three contracts before step 2 starts, so that the workstreams can run at the same time: the type of the stiffness report (D shows what H computes), the type of the flight class and balance values (E and D show what F computes), and the entry points of the two screens in the app shell.

### M3: Test, polish, release

The goal of this milestone: a person can test the program as a native app and in the browser, and most bugs have already been found. It has three waves.

**Wave 1: finish the product** (parallel, owned paths by module as in M2)

- Save and load fold programs, natively and in the browser.
- Interface polish: one visual theme, consistent spacing and wording, empty and error states, a layout that fits a phone screen.

**Wave 2: hunt bugs** (parallel, each agent reads only and reports; the main session fixes or assigns fixes)

| Hunt | How |
|---|---|
| Fold engine | Property tests with many more cases, plus a fuzz run over random fold sequences that checks every invariant and must never panic. |
| Flight | The validation table, golden trajectories, and a sweep over throw parameters for every preset: no NaN, no energy gain, no flight that ends outside the hall. |
| End to end without graphics | `paper-cli` folds and flies every preset; results are compared with stored ones. |
| Native app | Scripted input drives the fold and throw screens. A screenshot at each step is compared with a stored one and looked at by the agent. |
| Browser | The web build is driven in a real browser: load, fold a plane, throw it, replay. Console errors fail the test. Run with WebGPU and with the WebGL2 fallback, at desktop and at phone size with touch input. |
| Code review | A review agent per crate, looking for bugs first, then for breaks of the conventions in `CLAUDE.md`. |

**Wave 3: release**

- Performance check, native and web.
- A written test guide for the person who tests: how to start both builds and what to try.
- Publish the web build once hosting is decided.
- Keep the way to a [later release on Steam](../architecture/README.md#a-later-release-on-steam) open: a Windows build in CI, a check of the dependency licences, the interface tested at 1280 by 800.

### M4: Depth

Independent items. Each is one workstream and can run in parallel with the others if the owned paths differ.

Order set by the owner on 2026-12-10: the flexible plane and tucks and reverse folds are the important items and are built first. The wind tunnel view is not essential to the game for now. The Steam release comes later, when it is relevant.

| Item | Crate | Reference |
|---|---|---|
| Flexible plane: spring mesh with bending panels and crease springs | `paper-fold`, `paper-flight` (run alone, touches both) | Step 2 of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps) |
| Tucks, reverse folds | `paper-fold`, then fold screen | [folding: what step-by-step folds cannot do](../folding/README.md#what-step-by-step-folds-cannot-do-yet) |
| Bending paper in the fold animation | `paper-render` | [folding, D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) |
| Vortex lift for low aspect ratios and swept wings, a bent trailing edge as camber, ground effect | `paper-flight` | [research: aerodynamic data](../research/06-aerodynamic-data.md#proposed-changes-to-the-force-model) |
| Wind and an outdoor scene | `paper-flight`, `paper-render` | |
| FOLD import | `paper-fold` | |
| Wind tunnel view: the plane held in an air stream, with streamlines or smoke trails drawn from the velocity field that the vortex lattice already gives, to show why a plane behaves as it does (owner's pointer on 2026-12-09 to the well-known picture of a cow in a flow simulation) | `paper-flight` (velocity at a point), `paper-render`, `paper-app` | [flight, D11](../flight/README.md) |
| Steam release: store services behind the platform interface, controller input, sound, display settings | `paper-app` | [architecture: a later release on Steam](../architecture/README.md#a-later-release-on-steam) |

## What an agent receives

Each agent gets a brief with the same five parts:

1. **Objective** in one or two sentences.
2. **Read first:** the docs and contract files that define the task.
3. **Owned paths** and the statement that all other paths are read-only.
4. **Acceptance commands**, for example `cargo test -p paper-fold` and `cargo clippy -p paper-fold -- -D warnings`.
5. **Report format:** what was built, what deviates from the docs and why, which acceptance commands pass, open questions.

## Risks

| Risk | Effect | Response |
|---|---|---|
| The force model gives unrealistic flights | The game is not fun, tuning takes long | The validation table catches this in M1, before any interface exists. The debug panel in M2 makes tuning fast. |
| Layer heights for partly overlapping facets are harder than expected | Workstream A runs long | Thickness can fall back to one height per facet for M1; exact heights move to M4. |
| The record planes need tucks or tape (tape is left out) | Fewer famous presets at first | The first release ships the planes that work and names the missing operations. |
| WebGL2 fallback restricts the look | Shadows or multisampling differ on the web | Workstream C tests the fallback from the start, not at the end. |
| A contract from M0 turns out wrong | Agents block | The agent stops and reports. The main session changes the contract and informs the other agents. |

## Order of the first session

1. Confirm the open questions in `STATUS.md`.
2. Run M0 in the main session.
3. Start workstreams A, B and C in one message, each in its own worktree.
4. Verify, review and merge each as it reports.
