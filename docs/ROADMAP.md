# Roadmap and build plan

This plan splits the work into milestones and, inside each milestone, into **workstreams** that separate subagents build in parallel. A workstream is one task for one agent with its own files.

Decisions on this page:

- [D16: Contracts first and one owner per file](#d16-contracts-first-and-one-owner-per-file)

The current plan is [the plan from 2026-12-11](#the-plan-from-2026-12-11).

Related: the crates named here are defined in [architecture, D4](architecture/README.md#d4-pure-core-and-thin-shell). The live state of the work is in [STATUS.md](../STATUS.md).
Back to the [docs index](README.md).

## D16: Contracts first and one owner per file

1. **Contracts first.** Before a parallel wave starts, the main session writes the public types and function signatures of every crate involved, with `todo!()` bodies, and commits them. Agents implement behind these signatures. An agent that needs a contract changed stops and reports; it does not change it.
2. **One owner per file.** Each workstream owns a set of paths. No two running agents own the same path. Shared files (`Cargo.toml` of the workspace, `STATUS.md`, the docs) belong to the main session.
3. **Isolation.** Each agent works in its own git worktree on its own branch. The main session merges.
4. **Acceptance by test.** Every workstream has acceptance criteria that a command can check. "Done" means these commands pass.
5. **Reports are claims.** The main session runs the acceptance commands itself after each report, then starts a review agent on the diff.
6. **Registered work.** Each workstream gets a line in `STATUS.md` before its agent starts and moves to `Done` when merged.

### Agents

| Work | Agent |
|---|---|
| Workstreams with design choices: fold core, force model, renderer | `implementer-high` |
| Clearly specified workstreams: geometry helpers, command-line tool, preset files | `implementer` |
| Review of each merged workstream | `code-reviewer-high`, with this plan and the matching doc as the spec |
| Research, such as finding the fold sequences of the record planes | general-purpose agent on Sonnet |

## The plan from 2026-12-11

This is the current plan. It replaces the order of the milestones below for everything after M3's first two waves; the milestones stay as the record of what was planned at the start. The owner set the aims on 2026-12-11 ([request 122](REQUESTS.md)) and left the order to Claude:

- Polish the product that exists before adding to it: work through the owner's test of 2026-12-11 ([rows 74 to 110](REQUESTS.md#the-owners-test-of-2026-12-11)).
- Use the research he fetched ([pages 13 to 16](README.md)), and add planes from it.
- Make the paper bend in flight, so that a blank sheet falls as a real one does, by a model that also holds for folded planes.
- More kinds of fold, tape and cuts: not now, but decided on this page ([step 6](#step-6-decide-on-more-folds-tape-and-cuts)).

Each step names what it closes, which paths it owns and how it is checked. The rules of [D16](#d16-contracts-first-and-one-owner-per-file) hold: one owner per file, at most four agents that build at the same time, branches merge in bundles after one full run of `tools/check`, and every merged round gets a review and a fix round. The live state of each step is in [STATUS.md](../STATUS.md).

### Step 1: land what is running

| Part | Closes | Check |
|---|---|---|
| Bundle 1: the throw screen keeps its rows (L1), the session log (L2), the split of `paper-flight` (RF-flight2), the Zip Dart's note (Z) | Requests 68, 69 in part | All ten checks of `tools/check`, then `main` moves |
| Round "hall": one hall for flight and picture, a hit is visible | Rows 76, 77, 80 | A flight ends on the hall that is drawn; the owner's throws 25 to 28 replayed |
| Round "plane look": the keel's gap, the overlap at the tail, light through the keel's tip, shadows of a falling plane | Rows 105 to 108 | Pictures against a ray-cast reference |
| Round "measurement": the owner's dart against the model; the page of steps with drawings for his next experiments | Rows 111, 113 to 115 | [flight/measurements.md](flight/measurements.md) reads as a manual; the coin case computed with his paper |
| Research: pages 14 (Ng 2009, Torres and Mueller 2004) and 16 (Li and others 2022); the earlier downloads sorted into `library/` | Rows 117, 118, 120, 121 | Spot checks against the sources |

These merge as bundle 2. After it the owner gets a new native build and a new web build.

### Step 2: the owner's test, the interface

Three rounds in parallel, each with its own folder of `paper-app`, then a fourth:

| Round | Does | Rows | Owns |
|---|---|---|---|
| Throw loop | Set up, fly, timeline and "throw again" in one place; a button that repeats the last throw; throw controls in the view; turn and zoom the camera; "Exact values" renamed; the wording of "No speed makes it glide"; the camera no longer makes a climbing plane look faster; the rule that no control moves under the pointer, written into [interface](interface/README.md) | 78, 81, 83 to 89 | `throw_stage/` |
| Plane page and saving | One main button on a plane's page, the step tabs open the shown plane, saving asks for a name, rename in the normal view, a quit button | 90 to 94 | `gallery/`, `core/`, `storage/` |
| Fold screen tools | Tools as free buttons over the view instead of the bottom bar, Enter folds, fold modes that can be found (reverse fold and tuck), the crease pattern can be magnified, "balanced" reworded, the corner bend on a shaped plane | 95 to 100, 103, 104 | `fold_stage/` |
| Flight insight | Arrows for lift and drag on the flying plane | 82 | `throw_stage/` after the throw loop, `paper-render` after "plane look" |
| Layers that meet | The keel's two walls touch where only two layers lie between them, and wing and keel stay joined at the tail: a facet gets its height per region of the stack, and stacks that share a crease are lifted together (causes found by round "plane look") | 105, 106 | `paper-fold` layer heights, `paper-render/src/mesh/pile.rs` |

Check: each round replays the owner's two recorded sessions and adds a test per remark; then one review of what a player sees, on the built program, and a fix round. These merge as bundle 3, with a new build and a new [TRY-IT.md](TRY-IT.md) for the owner.

Not in this step: the turn-over animation as a page turn (row 101, an idea) and a tutorial for the direction of a crease (row 95, in step 7).

### Step 3: the flight model, designed before it is built

One design, written as a new page in [flight](flight/README.md), before any code changes. It starts now, beside steps 1 and 2, because it needs no build. It must answer:

1. **The air on a thin plate.** Today separate rules give the stall angle, the force after the stall, the vortex lift and the centre of pressure. The research gives measured laws to hold them against: how the centre of pressure moves with the angle (Li and others, page 16; our strips already follow it within 0.03 of the chord), where a swept edge stalls (Schlüter and Ng, page 14: about 40°, the model says 29°), the force on short plates (Liu and Hsiao, Torres and Mueller). The design says which rules one law can replace (requests 65, 67, 71) and which stay.
2. **A sheet that falls as a real one.** Today a blank A4 sheet released flat tumbles end over end in the model, where the data of Li and others point to fluttering for a sheet of its weight and size ([page 16](research/16-flight-modes.md#a-flat-a4-sheet-released-level)). Four terms of the turning plate differ from theirs; the design finds which one decides.
3. **Paper that bends inside a part.** Today a plane turns only at its folds, so a blank sheet is a rigid board (rows 74, 75). The design says how a part bends, what it costs per step, and how the bent shape feeds back into the air forces.
4. **Folds.** Whether a fold gets a second stiffness for closing ([page 13](research/13-paper-stiffness.md), third pass) and where its rest angle comes from.
5. **Targets, written as tests before the code.** A blank sheet released flat flutters and does not glide. The same sheet with its leading edge folded over, so that it balances near a quarter of its depth, glides, and it bounds or dives where the measured map says so ([page 16](research/16-flight-modes.md#the-mode-map-in-numbers)). The dart keeps its lift to about 40°. The owner's hanging sheet and coin come out within the error of his readings. The presets that fly well today still fly well.
6. **The browser.** Bending flight costs 0.6 s per second of flight against a budget of 0.2 s.

Check: an independent review of the design; then a decision brief for the owner if the design leaves a real choice.

### Step 4: the flight model, built in slices

Each slice is one round, merges alone, and brings the tests of its target. No slice merges if a preset that flew well flies worse without a stated reason.

| Slice | Does | Rows |
|---|---|---|
| 4a | The paper's values (bending stiffness along and across the fibres, fibre direction, fold stiffness) become optional fields of `paper` in the fold program file; the default is the premium paper | 116 |
| 4b | The plate law of the design on rigid planes: centre of pressure, stall of swept edges, short plates; the ground effect text in [flight/model.md](flight/model.md) corrected | 65, 67, 71 in part |
| 4c | Paper bends inside a part | 74, 75 |
| 4d | Folds as the design says | 111 |
| 4e | A cheaper air model for bending flight in the browser | |
| 4f | The throw screen flies with bending paper by default, if 4c to 4e allow it; trim of the presets again | 47 |

### Step 5: planes

| Part | Needs | When |
|---|---|---|
| Suzanne corrected: the wing fold ends where Collins's rule puts it, the dihedral varies along the wing ([page 15](research/15-books.md)) | A real Suzanne folded once to confirm the 57 mm | With step 2; flight check after 4b |
| Very Easy and Javelin (Collins): straight folds only | Nothing new | With step 2 |
| The weighted sheet: a sheet with its leading edge folded over many times, the test plane of Li and others (the test fixture `weighted-plate` exists; on A4 it takes 11 to 12 folds of 10 mm); it is the model's simplest test and a first plane for a player | Nothing new | With 4b |
| The classic dart's keel stands open as a real one does | The rest angle from the owner's next measurement | After the measurement |
| The Zip Dart: only with its mini-wing fold or a real one to compare | A real one | Open |

### Step 6: decide on more folds, tape and cuts

Not built now. The owner's view on 2026-12-11: probably not now, polish first. This table is what the decision will be made from, after steps 2 to 5:

| Addition | Opens | Cost |
|---|---|---|
| Squash fold (a pocket opened and pressed flat) | The Zero Fighter (the 29.2 s record plane), the Sky King, 8 designs of Collins and 2 of Toda | A new fold operation in the engine and on the fold screen |
| Tape, as "these layers are held together" | Suzanne as flown (16 strips), a keel held shut, which the record planes rely on | Small in the structure model; a new tool on the fold screen |
| Cuts | Elevators and flaps cut into the trailing edge | Large: the sheet stops being one convex piece per part |
| A weight (a paper clip) | Trim without folding, the taped glider of Li and others | Small |

Claude's recommendation when the time comes: the squash fold first, then tape, then the weight; cuts last.

### Step 7: quality and release

- Reviews still owed: G3, P2, A4, E4, B6, D3.
- The owner tests in the browser; the interface's share of a browser frame (request 62).
- Throwing by a flick on touch and with the mouse (request 54).
- A short tutorial for the first fold (row 95).
- A newer Rust with `rust-toolchain.toml` (request 66).
- A GitHub remote, so that CI runs; hosting of the web build; the Steam release later.

### What the owner does

1. The next experiments, from [flight/measurements.md](flight/measurements.md), when the page is merged.
2. A test of the new builds after step 1 and after step 2.
3. The decision of step 3, if the design leaves one, and the decision of step 6.

### Models and usage

Set by the owner on 2026-12-11: usage may go up to 85 to 90 % of the weekly limit until the reset on Sunday 2026-12-13 at 12:00; he is likely away from Saturday 13:00. Claude reads this as the overall weekly limit (45 % at 14:12 on 2026-12-11; the Fable share was 12 %). No new round starts above 85 %; running rounds finish.

| Work | Model |
|---|---|
| The design of step 3 and its review; slices 4b and 4c | Fable |
| Interface rounds of step 2, slices 4a, 4d to 4f, reviews | Opus (`implementer-high`, `code-reviewer-high`) |
| Presets of step 5, sorting, renames, routine research | Sonnet |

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
| **B: Flight core** | `crates/paper-flight/`, `crates/paper-cli/` | Mass properties, aerodynamic surfaces, strips and stations, force model, integrator, landing. Command-line tool that flies a fixture and prints distance, time and a trajectory file. | The validation table in [flight, D13](flight/README.md#d13-validation-before-tuning), except the preset rows. |
| **C: Renderer** | `crates/paper-render/`, `crates/paper-app/` | Window, the four passes ([D15](rendering/README.md#d15-forward-renderer-within-webgl2-limits)), paper mesh and shader on the fixtures, hall, orbit camera, drawing to an image. Web build with WebGL2 fallback. Orbit camera by mouse and by touch. | Native window shows the dart fixture in the hall. Image test passes. The web build loads in a browser. |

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
| **B2: Force model revision** | `crates/paper-flight/` | The corrections from [research: aerodynamic data](research/06-aerodynamic-data.md) and the limits found in M1: the centre of pressure follows the measured curve without a cap, `C_90` and the stall angle depend on the aspect ratio, rotational lift and added mass so that a sheet balanced at mid-chord tumbles, a start value for edge drag. | Every row of the [validation table](flight/README.md#d13-validation-before-tuning) passes without an ignored test. |
| **S: App shell and interface kit** | `crates/paper-app/` | The stage switch with the three steps, the theme and shared widgets of [D18](interface/README.md#d18-one-notebook-style-interface-for-all-screens), the layout for desktop and phone with empty panels, the web build with `trunk`, the first browser test. | The app starts natively and in the browser, shows the dart, and switches between the three steps. The browser test passes in Firefox (WebGPU) and Chromium (WebGL2), at desktop and phone size. |
| **A2: Fold core follow-up** | `crates/paper-fold/` | Fixes from the review of M1, the classic presets that straight folds can express, a fuzz test over random fold programs. | Each preset folds, shapes and passes its test. The fuzz test finds no panic. |

**Step 2: the screens** (six workstreams in parallel)

`paper-app` is split by module so that three agents can work in it. All of them use the widgets and words of [interface](interface/README.md) and do not style anything themselves.

| Workstream | Owns | Builds | Acceptance |
|---|---|---|---|
| **D: Fold screen** | `crates/paper-app/src/fold_stage/` | The four fold tools with snapping and preview, flap choice, valley or mountain, fold animation, undo and redo, hints for refused folds that mark the blocking facet, the crease pattern drawing, the steps list, shaping with sliders. | A scripted input sequence folds the classic dart from a blank sheet with the mouse, and again by touch at phone size. |
| **E: Throw screen** | `crates/paper-app/src/throw_stage/` | Throw controls, live flight, chase and side cameras, trail, the flight record drawing, the result card with the flight class and tip, "Throw again", "Throw it 20 times", replay with a time slider and force arrows, a debug panel for `AeroParams`. | A scripted input sequence throws a preset, reads distance and time, and replays the flight, with the mouse and by touch. |
| **F: Tuning and flight classes** | `crates/paper-flight/tests/`, `crates/paper-flight/src/classify.rs` | Tune `AeroParams` against the validation table and the measured paper plane data. Classify a trajectory into the flight classes of [interface: throwing](interface/README.md#throwing). The balance values for the balance drawing. Golden trajectories for every preset. | Each preset's flight has the expected class. Golden trajectories are recorded. |
| **H: Stiffness check** | `crates/paper-flight/src/structure/` | Step 1 of [D17](flight/README.md#d17-structural-stiffness-in-two-steps): bending of wings and fuselage from beam formulas with the values of [research: paper structure](research/07-paper-structure.md), the report, the load limit, and the flight ending "folded up in the air". | A strip fixed at one end sags as the beam formula says. The dart is stiffer along its length than the flat sheet by a large factor. A flat sheet thrown hard folds up; the dart thrown gently does not. |
| **V: Plane gallery** | `crates/paper-app/src/gallery/` | A start screen that shows every preset plane as a rendered picture with its name, kind and one-line description; choosing one opens it. Each plane can be walked through step by step in the fold screen and turned freely in the shape view, so a person can check a preset by eye. | The gallery shows every preset at desktop and phone size. A headless script opens each plane and steps through its folds without an error. |
| **G: Look** | `crates/paper-render/` | Paper grain, translucency, crease shading, soft shadows, cutting mat, hall details, fold previews and snap marks in the interface colours. | Image tests updated. The main session approves the look from screenshots. |

G also closes the open findings of the review of the M1 renderer:

- Draw the overlay lines at the end of the scene pass and resolve there, so the multisampled colour and depth are not stored and loaded again (about 48 bytes per pixel each way, costly on phones). Cap the render resolution on high pixel densities. Redraw only when something changed.
- Without float render targets (some WebGL2 devices) the scene is stored in 8 bits and clips before the exposure is applied: apply the exposure in the scene shaders or use a 10-bit format.
- Thickness exaggeration thickens each layer but does not spread the stack; rims of stacked layers then overlap.
- Shadow offsets are fixed (1 cm on the floor, 3 mm on paper), large for a 30 cm plane: scale them with the shadow map's texel size.
- Gaps against [D15](rendering/README.md#d15-forward-renderer-within-webgl2-limits): the hall casts no shadow, translucency ignores the layer count, no darkening between close layers, crease caps are built per panel.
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
- Keep the way to a [later release on Steam](architecture/README.md#a-later-release-on-steam) open: a Windows build in CI, a check of the dependency licences, the interface tested at 1280 by 800.

### M4: Depth

Independent items. Each is one workstream and can run in parallel with the others if the owned paths differ.

Order set by the owner on 2026-12-10: the flexible plane and tucks and reverse folds are the important items and are built first. The wind tunnel view is not essential to the game for now. The Steam release comes later, when it is relevant.

| Item | Crate | Reference |
|---|---|---|
| Flexible plane: spring mesh with bending panels and crease springs | `paper-fold`, `paper-flight` (run alone, touches both) | Step 2 of [D17](flight/README.md#d17-structural-stiffness-in-two-steps) |
| Tucks, reverse folds | `paper-fold`, then fold screen | [folding: what step-by-step folds cannot do](folding/README.md#what-step-by-step-folds-cannot-do-yet) |
| Bending paper in the fold animation | `paper-render` | [folding, D5](folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) |
| Vortex lift for low aspect ratios and swept wings, a bent trailing edge as camber, ground effect | `paper-flight` | [research: aerodynamic data](research/06-aerodynamic-data.md#proposed-changes-to-the-force-model) |
| Wind and an outdoor scene | `paper-flight`, `paper-render` | |
| FOLD import | `paper-fold` | |
| Wind tunnel view: the plane held in an air stream, with streamlines or smoke trails drawn from the velocity field that the vortex lattice already gives, to show why a plane behaves as it does (owner's pointer on 2026-12-09 to the well-known picture of a cow in a flow simulation) | `paper-flight` (velocity at a point), `paper-render`, `paper-app` | [flight, D11](flight/README.md) |
| Steam release: store services behind the platform interface, controller input, sound, display settings | `paper-app` | [architecture: a later release on Steam](architecture/README.md#a-later-release-on-steam) |

### M5: Story mode (idea, not planned yet)

The owner's idea (2026-12-09) for turning the sandbox into a game, once folding and flight work well: a guided mode that leads the player through a few planes with some background story, for example how the world records improved over time. The player folds each record plane with guidance, throws it, and later designs planes of their own.

Nothing is built for this now. What it means for work that is done earlier:

- **Guided folding reuses the fold program.** A lesson is a fold program plus a text per step and a goal for the throw, in a file of its own. The fold screen then needs one more ability: show the next step of a given program as a target and check the player's fold against it. The fold screen's preview and the engine's fold lines by landmarks ([D7](folding/README.md#d7-fold-lines-are-defined-by-landmarks)) already work this way, so no change is needed now.
- **Goals reuse the flight result.** Distance, time aloft and the flight class are computed for every throw anyway.
- **Record planes need more fold operations.** Sky King needs a squash fold and a reverse fold, Suzanne needs tape. The M4 item "tucks, reverse folds" gains weight, and tape may come back as a question.
- **The history is researched.** [Research: records](research/01-records.md) and [planes and throws](research/08-planes-and-throws.md) hold the record holders, dates and distances. The fold sequences of the 2022 and 2025 record planes are not published.
- **Named designs by other people** need the same legal check as for a [release on Steam](architecture/README.md#a-later-release-on-steam), more so when they carry a story.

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
