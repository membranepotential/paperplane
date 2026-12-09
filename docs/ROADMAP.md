# Roadmap and build plan

This plan splits the work into milestones and, inside each milestone, into **workstreams** that separate subagents build in parallel. A workstream is one task for one agent with its own files.

Decisions on this page:

- [D16: Contracts first and one owner per file](#d16-contracts-first-and-one-owner-per-file)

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

## Milestones

```text
M0 Foundation ─▶ M1 Core (3 parallel) ─▶ M2 Game (4 parallel) ─▶ M3 Release ─▶ M4 Depth (independent items)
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

### M2: Game (five workstreams in parallel)

M2 starts when M1 is merged. `paper-app` is split by module so that three agents can work in it.

| Workstream | Owns | Builds | Acceptance |
|---|---|---|---|
| **D: Fold screen** | `crates/paper-app/src/fold_stage/` | Draw a fold line with snapping to landmarks, choose flaps, valley or mountain, fold animation, undo, error messages that point at the blocking facet, shaping with hinge sliders and trailing-edge bend. | A person folds the classic dart from a blank sheet with the mouse only, and again by touch on a phone. |
| **E: Throw screen** | `crates/paper-app/src/throw_stage/` | Aiming controls, live flight, chase and side cameras, trail, force arrows, result, replay with a time slider, debug panel for `AeroParams`. | A person throws a preset, sees distance and time, and replays the flight, with the mouse and by touch. |
| **F: Presets and tuning** | `crates/paper-fold/presets/`, `crates/paper-flight/tests/` | Research the fold sequences of the planes in [folding: preset planes](folding/README.md#preset-planes). Write the ones that straight folds can express. Tune `AeroParams` against the validation table. Record golden trajectories. | Each preset passes its test. A written note lists which record planes need tucks or tape. |
| **H: Stiffness check** | `crates/paper-flight/src/structure/` | Step 1 of [D17](flight/README.md#d17-structural-stiffness-in-two-steps): bending of wings and fuselage from beam formulas, the report, the load limit, and the flight ending "folded up in the air". | A strip fixed at one end sags as the beam formula says. The dart is stiffer along its length than the flat sheet by a large factor. A flat sheet thrown hard folds up; the dart thrown gently does not. |
| **G: Look** | `crates/paper-render/` | Paper grain, translucency, crease shading, soft shadows, cutting mat, hall details, interface theme. | Image tests updated. A person approves the look from screenshots. |

D shows the stiffness report of H while shaping. The main session fixes the type of the report before the wave starts, so D and H can work at the same time.

D and E both need small changes to the shared stage switch in `paper-app/src/main.rs`. The main session owns that file and adds the two entry points before the wave starts.

### M3: Test, polish, release

The goal of this milestone: a person can test the program as a native app and in the browser, and most bugs have already been found. It has three waves.

**Wave 1: finish the product** (parallel, owned paths by module as in M2)

- Save and load fold programs, natively and in the browser.
- A start screen with the preset planes.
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

### M4: Depth

Independent items. Each is one workstream and can run in parallel with the others if the owned paths differ.

| Item | Crate | Reference |
|---|---|---|
| Added mass | `paper-flight` | [flight: added mass](flight/README.md#added-mass) |
| Flexible plane: spring mesh with bending panels and crease springs | `paper-fold`, `paper-flight` (run alone, touches both) | Step 2 of [D17](flight/README.md#d17-structural-stiffness-in-two-steps) |
| Tucks, reverse folds | `paper-fold`, then fold screen | [folding: what step-by-step folds cannot do](folding/README.md#what-step-by-step-folds-cannot-do-yet) |
| Bending paper in the fold animation | `paper-render` | [folding, D5](folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) |
| Vortex lift for swept wings | `paper-flight` | [flight: what the model leaves out](flight/README.md#what-the-model-leaves-out) |
| Wind and an outdoor scene | `paper-flight`, `paper-render` | |
| FOLD import | `paper-fold` | |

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
