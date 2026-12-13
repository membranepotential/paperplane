# Architecture

The cross-cutting decisions: language, renderer, physics, and how the code is split into crates. Also the conventions that hold in every crate, the test levels, and the web build.

Decisions on this page:

- [D1: Rust](#d1-rust)
- [D2: Own renderer on wgpu](#d2-own-renderer-on-wgpu)
- [D3: No physics engine](#d3-no-physics-engine)
- [D4: Pure core and thin shell](#d4-pure-core-and-thin-shell)
- [D131: Experiments live in paper-lab or on a branch](#d131-experiments-live-in-paper-lab-or-on-a-branch)

Threads have their own page, a design that is not built: [threads.md](threads.md), [D133](threads.md#d133-the-flight-runs-on-its-own-thread-and-talks-to-the-screen-by-messages).

Related: [folding](../folding/README.md), [flight](../flight/README.md), [rendering](../rendering/README.md), [roadmap](../ROADMAP.md).
Research: [technology](../research/05-technology.md).
Back to the [docs index](../README.md).

## D1: Rust

Rust, edition 2024, toolchain 1.95 or newer.

- Strong types for geometry and units. Many fold and unit mistakes become compile errors.
- One code base compiles to native code and to WebAssembly for the browser.

## D2: Own renderer on wgpu

We write a small renderer on wgpu and use no game engine. The renderer itself is described in [rendering](../rendering/README.md).

- The scene is small: one plane, one hall, some lines. A custom paper shader matters more than engine features.
- Writing the renderer is part of what we want to learn.
- wgpu runs natively and in the browser. The native build is the primary target, for full performance; the browser build comes second, with WebGL2 as a fallback where WebGPU is missing ([research](../research/05-technology.md)).

**Rejected: Bevy.** Bevy would give us rendering, input and asset loading at once. It also changes its API about every four months, and its renderer would hide the part we want to learn. Because the folding and physics crates do not depend on the renderer ([D4](#d4-pure-core-and-thin-shell)), a move to Bevy stays possible later.

**Rejected: TypeScript with three.js.** The fastest way to a good-looking result, but with weaker types for the geometry and less to learn.

## D3: No physics engine

We write the flight physics ourselves, see [flight](../flight/README.md).

A general engine such as Rapier solves contacts and joints between many bodies. We have one body and no contacts until the flight ends. The difficult part is the air force, and no engine provides that.

## The rest of the stack

| Part | Choice | Reason |
|---|---|---|
| Window and input | winit | The standard companion of wgpu. Works natively and in the browser. |
| Interface panels | egui with egui-wgpu and egui-winit | Buttons, sliders and debug panels without writing a UI system. Restyled to fit the look. |
| Vector maths | glam (`DVec2`, `DVec3`, `DQuat`) | Small, fast, 64-bit types available. |
| Files | serde, with RON for fold programs | Readable text files for presets and saved planes. |
| Tests | built-in test harness, proptest for property tests | Fold rules and conservation laws suit property tests well. |
| Web build | wasm-bindgen and trunk | Produces a static site. `mise.toml` pins the trunk version; `mise install` fetches it. |

**Versions.** Rust crate versions are pinned in `Cargo.toml` and `Cargo.lock`, tools such as trunk, node and cargo-deny in `mise.toml`, not in this document. One constraint is known: each egui-wgpu release works with exactly one wgpu major version. We therefore take the newest egui release and the wgpu version it requires, even if a newer wgpu exists.

## D4: Pure core and thin shell

The workspace has six crates of the program and one for experiments, `paper-lab` ([D131](#d131-experiments-live-in-paper-lab-or-on-a-branch)). The rule: `paper-geom`, `paper-fold` and `paper-flight` know nothing about windows, GPUs or the browser. They hold all the logic and can be tested without graphics. The crates above them only draw and handle input.

```text
paper-app ─────▶ paper-render ──┐
    │                           ├──▶ paper-fold ──▶ paper-geom
    └──────────▶ paper-flight ──┘
paper-cli ─────▶ paper-flight, paper-fold
paper-lab ─────▶ paper-flight (feature lab), paper-fold, paper-geom
```

| Crate | Content | Depends on |
|---|---|---|
| `paper-geom` | Convex polygons in 2D: split by a line, overlap test, area, triangulation. Lines, 2D isometries, tolerances. Unit newtypes. | glam, serde |
| `paper-fold` | `FoldProgram`, `Packet`, `fold()`, `shape()`, `PlaneGeometry`, fold rules, landmarks, FOLD export, preset files. | paper-geom |
| `paper-flight` | `FlightModel` (mass properties and aerodynamic surfaces of one plane), force model, integrator, throw, landing, `simulate()`. | paper-fold (only for `PlaneGeometry`), paper-geom |
| `paper-render` | wgpu renderer: paper mesh, hall, shadows, lines, cameras. Draws to a window or to an image in memory. | paper-geom, paper-fold, wgpu, egui-wgpu |
| `paper-app` | Event loop, the two stages, input, panels, web entry point. | all of the above, winit, egui |
| `paper-cli` | Command-line tool without graphics: fly a fixture plane or a plane folded from a fold program file, print the result, write a trajectory (CSV) and a report (JSON); or fold a plane without flying it and write its crease pattern as a FOLD file (`--export-fold`). | paper-geom, paper-fold, paper-flight |

`paper-cli` exists so that tests, continuous integration and coding agents can check results without a window.

## D131: Experiments live in paper-lab or on a branch

Decided 2026-12-13 on [request 191](../REQUESTS.md#r191). The owner: "ideally the main crates should only have code that is actually used and not some code corpses", and "keep experiments separate from it. Either by using Git or Git branches or separate modules for experiments that you reuse the code from the main crate."

**The rule.**

- (a) An experiment that only uses the flight model lives in its own crate, `crates/paper-lab`, which depends on `paper-flight`. Where it needs internals, the feature `lab` of `paper-flight` opens them. The feature changes visibility only, never a computed number.
- (b) An experiment that changes the model lives on a git branch `experiment/<name>`. `main` carries no switch for it.
- (c) Every experiment keeps its text in `docs/flight/`: what was asked, what was found, and a line that says where its code is.
- (d) `paper-flight` holds only code that the program or its own tests use.

**Why.** Until this decision the experiments sat inside `paper-flight` as test code: 6 083 lines in `aero/probe.rs`, `sim/probe.rs` and `flex/probe/`, most of it ignored tests that print. Three of them changed the model through switches read in the flight's own code: the moment of E4 (`E4_MOMENT`, read in `AirLoad::groups`, `Equations::motion_rate` and `Steady::load_turning`), the spring between bending shapes of E2 (a thread-local `ExtraSpring` in `flex/run.rs`) and the terms that the blank sheet left out one at a time (`SHEET_TERMS`, a `Terms` value carried in every `Flow`). A reader of the model had to tell the model from the hooks, and every flight carried a value that only a probe ever changed. A crate of its own keeps the experiments compiled and runnable against the current model without putting them in its way. A branch keeps an experiment that changes the model exactly as it ran, which a switch on `main` does only as long as the code around it does not move.

**What was built.**

- `crates/paper-lab`, a library without public interface: its experiments are ignored tests in `src/bending/`. It depends on `paper-flight` with the feature `lab`, on `paper-fold` and on `paper-geom`. The new arrow:

```text
paper-lab ─────▶ paper-flight (feature lab), paper-fold, paper-geom
```

- The feature `lab` of `paper-flight` adds the module `paper_flight::lab`, which re-exports the internal items the experiments use, and three traits there (`FlexModelLab`, `FlightModelLab`, `ShapeLab`) give them internal methods of public types without widening those types' interface. It also compiles `flex::targets`, the reference for bending ([D105](../flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)) and the blank sheet's flights, which the experiments build on. Items on the way became `pub` inside modules that stay private to the crate. `paper-app` and `paper-cli` build without the feature; the flight dump stayed byte-identical.
- The tests of the model that sat in probe files stay in `paper-flight`, in `flex/targets/`: the targets of [D105](../flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending), the elastica of the hanging sheet, the places of the owner's coin and the seven tests of the thrown sheet.
- The experiments that change the model are on local branches at commit `6e52139`: `experiment/e4`, `experiment/e2` and `experiment/sheet-terms`. Their pages say so ([E4](../archive/next-model-experiments-2026-12-12.md#e4-the-moment-of-andersen-and-others-in-place-of-the-lifts-arm), [E2](../archive/next-model-experiments-2026-12-12.md#e2-the-coupled-modes-with-two-exact-shapes), [one term at a time](../flight/blank-sheet.md#one-term-at-a-time)).

**Rejected.** Experiments as modules of `paper-flight` behind a feature: the code would still sit in the crate of the model, against (d). Deleting closed experiments: their pages cite numbers that a reader may want to reproduce.

## Data flow

```text
                 Fold stage                              Throw stage
player input ─▶ FoldProgram ─▶ Packet ─▶ PlaneGeometry ─┬─▶ FlightModel ─┐
                (source of truth)                       │   ThrowParams ─┼─▶ simulate ─▶ Trajectory
                                                        │   Environment ─┘        │
                                                        └─▶ paper mesh ─▶ renderer ◀─┘
```

- The `FoldProgram` is the only stored state of a plane ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)). Packet, geometry, flight model and meshes are derived and recomputed when it changes.
- `PlaneGeometry` is the one type that crosses from folding to flight and rendering ([D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles)).
- `FlightModel::new(&PlaneGeometry)` computes what does not change during a flight: mass, centre of mass, inertia, aerodynamic surfaces and their vortex lattices.
- A flight is a pure function: `simulate(model, throw, environment, params, max_time) -> Result<Trajectory, SimulationError>`. The flight screen steps a `Simulation` itself to show the flight live. A replay is the stored trajectory. A plane that bends in flight goes through `simulate_paper` instead.

## Application state

```rust
enum Stage {
    Gallery,          // the start screen, before the three steps
    Fold(FoldView),   // Flat: the Fold step; Shaped: the Shape step
    Throw(ThrowStage),
}

struct ThrowStage {
    plane: FlightReady,
    session: Result<Box<Session>, ModelError>, // the throwing, or why the plane cannot fly
}
```

The `Session` holds a `Phase` that says what the throw screen is doing: aiming, flying, landed, replay, or a series of throws and its result. The table of phases is in the [paper-app README](../../crates/paper-app/README.md). The plane in work and the state of each screen (`FoldState`, `ThrowState`) live outside `Stage`, so they stay when the player changes the step.

`FlightReady` holds the shaped `PlaneGeometry`. It can only be built from a fold program that folds and shapes without error (`Plane::flight_ready`). The throw stage therefore cannot be entered with a broken plane. The `FlightModel` is built later, inside the `Session`; a plane that the model refuses (`ModelError`) gets a stage whose screen says why.

The gallery is a stage of its own. The question before it replaces a changed plane is one of the shell's questions, which share one slot (`Shell::asking` in `paper-app`): one question at a time, asked on the gallery.

The shell, not the core, owns the GPU. When the GPU fails, a pure rule (`graphics::faults` in `paper-app`) decides what the window does: draw again, draw with less, tell the player, or connect anew while the core keeps the plane. See the [paper-app README](../../crates/paper-app/README.md#gpu-errors).

## Code conventions

- **Units.** SI everywhere. Quantities with a unit get a newtype where confusion is likely: `Grammage`, `Thickness`, `Angle`. An `Angle` is built from degrees or radians explicitly.
- **Precision.** `f64` in geometry and physics. `f32` only in vertex data for the GPU.
- **Frames.** Defined in [flight: frames](../flight/README.md#frames). Types or names state the frame where both occur in one function.
- **Tolerances.** Geometry comparisons use one named constant in `paper-geom`. No bare `1e-9` in the code.
- **Errors.** Each crate has one error enum per operation (`FoldError`, `ShapeError`). Errors carry the data the interface needs to explain the problem, for example which facet blocks a fold. No panics for player mistakes.
- **Purity.** `paper-geom`, `paper-fold` and `paper-flight` contain pure functions and plain data. No global state, no clocks, no randomness without a seed.
- **Lints.** `cargo fmt`, `cargo clippy -- -D warnings`. `unsafe` is forbidden in every crate (`unsafe_code = "forbid"` in the workspace lints).

## Tests

| Level | What | Where |
|---|---|---|
| Unit | Polygon operations, single fold steps, mass of simple shapes, force on a single plate | Each crate |
| Property | Random legal fold sequences keep area and mass, keep distances on the paper, and satisfy Kawasaki and Maekawa | `paper-fold` |
| Physics validation | The table in [flight, D13](../flight/README.md#d13-validation-before-tuning) | `paper-flight` |
| Presets | Every preset folds, shapes and flies without error | `paper-fold`, `paper-flight` |
| Image | The renderer draws small scenes and compares parts of each picture with each other, so the tests hold on every backend; the app draws whole screens and compares them with stored pictures within a tolerance | `paper-render` (`look_test.rs`), `paper-app` (`golden.rs`) |

Continuous integration ([`ci.yml`](../../.github/workflows/ci.yml)) has four jobs. `check` runs the format check, clippy (native and for wasm), all tests and the shader lint. `dependencies` runs `cargo deny`. `windows` builds and tests the workspace on Windows. `web` runs the trunk build and the Playwright browser tests.

## Web

- Target `wasm32-unknown-unknown`, built with trunk into a folder of static files.
- wgpu uses WebGPU where the browser has it and WebGL2 otherwise. To keep the WebGL2 path open, the renderer uses no compute shaders and no storage buffers ([D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits)).
- The fold and physics code is identical on both targets. Only `paper-app` contains target-specific code: the start of the event loop and file access (files natively, browser storage on the web).
- **Mobile browsers** are a target. Input therefore goes through pointer events that cover mouse and touch alike, no action needs a keyboard or a right click, and the panels fit a narrow screen. The renderer has a low-detail setting for weak GPUs.
- The web build asks the browser for the high-performance GPU. On the development laptop Firefox otherwise picks the integrated GPU, which was about 15 times slower ([measurement](../research/05-technology.md#webgpu-on-this-machine)). If the browser only offers a software adapter for WebGPU, the build uses WebGL2 instead.
- Hosting: decided later. Any static host works. The repository has no remote; the CI file is written for GitHub Actions and has never run, so GitHub Pages would fit once the repository is on GitHub.

## A later release on Steam

The owner may release the program on Steam if it turns out well (noted 2026-12-09). Nothing is built for this yet. The design must not close the way, so these rules hold from now on:

- **Portable native code.** The program must build and run on Windows, Linux and macOS. No code may assume Linux: paths come from the platform's standard folders, never from fixed paths, and wgpu picks the graphics backend (Direct3D 12, Vulkan, Metal). CI builds and tests the workspace on Windows (job `windows`).
- **Platform services stay at the edge.** Saving, sharing planes, achievements and the like go through small interfaces in `paper-app`. The core crates never know about a store. A Steam build then adds one implementation; the web build has another.
- **Sharing fits the data model.** A plane is its fold program ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)), a small text file. That is what a shared plane on a workshop page would contain, and what a cloud save would hold.
- **Controller and small screen.** The Steam Deck has a 1280 by 800 screen and a controller. The interface is tested at that size, and every action must stay reachable without a keyboard, as the phone layout already requires. Controller input is a later item.
- **Licences are kept clean.** Every dependency, font and other asset must allow commercial distribution. `cargo deny check` tests this for the dependencies, together with known security advisories and the sources of all crates; its rules are in `deny.toml`. State on 2026-12-09: all 399 packages in `Cargo.lock` offer a permissive licence (MIT, Apache 2.0, BSD, Zlib, ISC, Unicode, Boost). Two offer a copyleft licence only as one choice among others (`self_cell`, `r-efi`); we take the permissive one. The interface font B612 is under the SIL Open Font License (egui's built-in fonts are not compiled in); a release needs a credits page with its notice.
- **Plane designs by other people.** The presets include designs that have names and authors, such as Suzanne by John Collins. For a commercial release their use needs checking with a person who knows the law: the names, and how close our instructions are to published ones. Until then each preset records its source, and the program can run without them.

What a release takes is researched in [research: Steam release](../research/10-steam-release.md). Its main points for the design: a build does not have to call the Steamworks library, so the first Steam build can be the plain native build; files of the Steamworks SDK are never committed to this repository; a `steam` cargo feature (off by default) adds the store services later; gamepad input through `gilrs` and sound through `kira` are the proposed libraries, each to be tried in the browser first. Open for later: full-screen and display settings, crash reports.

## Repository layout

The project and its program are called `paperplane`. The crates keep the shorter prefix `paper-`.

```text
Cargo.toml            workspace
crates/
  paper-geom/
  paper-fold/
    presets/          fold programs as .ron files
  paper-flight/
  paper-render/
    shaders/          .wesl and .wgsl modules, constants.wgsl generated from Rust
  paper-app/
  paper-cli/
docs/                 this documentation, start at docs/README.md
STATUS.md             current state of the work
```
