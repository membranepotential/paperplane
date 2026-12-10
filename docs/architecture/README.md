# Architecture

The cross-cutting decisions: language, renderer, physics, and how the code is split into crates. Also the conventions that hold in every crate, the test levels, and the web build.

Decisions on this page:

- [D1: Rust](#d1-rust)
- [D2: Own renderer on wgpu](#d2-own-renderer-on-wgpu)
- [D3: No physics engine](#d3-no-physics-engine)
- [D4: Pure core and thin shell](#d4-pure-core-and-thin-shell)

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
| Web build | wasm-bindgen and trunk | Produces a static site. trunk is not installed yet (`pacman -S trunk`). |

**Versions.** We pin versions when we create the workspace, not in this document. One constraint is known: each egui-wgpu release works with exactly one wgpu major version. We therefore take the newest egui release and the wgpu version it requires, even if a newer wgpu exists.

## D4: Pure core and thin shell

The workspace has six crates. The rule: `paper-geom`, `paper-fold` and `paper-flight` know nothing about windows, GPUs or the browser. They hold all the logic and can be tested without graphics. The crates above them only draw and handle input.

```text
paper-app ─────▶ paper-render ──┐
    │                           ├──▶ paper-fold ──▶ paper-geom
    └──────────▶ paper-flight ──┘
paper-cli ─────▶ paper-flight, paper-fold
```

| Crate | Content | Depends on |
|---|---|---|
| `paper-geom` | Convex polygons in 2D and 3D: split by a line, overlap test, area, triangulation. Lines, 2D isometries, tolerances. Unit newtypes. | glam |
| `paper-fold` | `FoldProgram`, `Packet`, `fold()`, `shape()`, `PlaneGeometry`, fold rules, landmarks, FOLD export, preset files. | paper-geom |
| `paper-flight` | Mass properties, aerodynamic surfaces, force model, integrator, throw, landing, `simulate()`. | paper-fold (only for `PlaneGeometry`), paper-geom |
| `paper-render` | wgpu renderer: paper mesh, hall, shadows, lines, cameras. Draws to a window or to an image. | paper-fold, wgpu |
| `paper-app` | Event loop, the two stages, input, panels, web entry point. | all of the above, winit, egui |
| `paper-cli` | Command-line tool without graphics: fold a preset, fly it, print the result, write a trajectory file or an image. | paper-fold, paper-flight, paper-render (optional) |

`paper-cli` exists so that tests, continuous integration and coding agents can check results without a window.

## Data flow

```text
                 Fold stage                            Throw stage
player input ─▶ FoldProgram ─▶ Packet ─▶ PlaneGeometry ─┬─▶ MassProperties ─┐
                (source of truth)                       ├─▶ AeroSurfaces ───┼─▶ simulate ─▶ Trajectory
                                                        │   ThrowParams ────┘        │
                                                        └─▶ paper mesh ─▶ renderer ◀─┘
```

- The `FoldProgram` is the only stored state of a plane ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)). Packet, geometry, mass and meshes are derived and recomputed when it changes.
- `PlaneGeometry` is the one type that crosses from folding to flight and rendering ([D9](../folding/README.md#d9-shaping-opens-folds-to-hinge-angles)).
- A flight is a pure function: `simulate(plane, throw, environment, params) -> Trajectory`. The flight screen calls a stepping version of it to show the flight live. A replay is the stored trajectory.

## Application state

```rust
enum Stage {
    Fold(FoldStage),     // editing the fold program, shaping
    Throw(ThrowStage),
}

enum ThrowStage {
    Aiming { plane: FlightReady, throw: ThrowParams },
    Flying { sim: Simulation },
    Landed { result: FlightResult, trajectory: Trajectory },
}
```

`FlightReady` holds the geometry, mass properties and aerodynamic surfaces. It can only be built from a fold program that folds and shapes without error. The throw stage therefore cannot be entered with a broken plane.

The gallery is a stage of its own in the program (`state::Stage::Gallery { replacing }`). The question before the gallery replaces a changed plane is part of it, so the question ends when the player leaves the gallery and cannot block another screen.

The shell, not the core, owns the GPU. When the GPU fails, a pure rule (`graphics::faults` in `paper-app`) decides what the window does: draw again, draw with less, tell the player, or connect anew while the core keeps the plane. See the [paper-app README](../../crates/paper-app/README.md#gpu-errors).

## Code conventions

- **Units.** SI everywhere. Quantities with a unit get a newtype where confusion is likely: `Grammage`, `Thickness`, `Angle`. An `Angle` is built from degrees or radians explicitly.
- **Precision.** `f64` in geometry and physics. `f32` only in vertex data for the GPU.
- **Frames.** Defined in [flight: frames](../flight/README.md#frames). Types or names state the frame where both occur in one function.
- **Tolerances.** Geometry comparisons use one named constant in `paper-geom`. No bare `1e-9` in the code.
- **Errors.** Each crate has one error enum per operation (`FoldError`, `ShapeError`). Errors carry the data the interface needs to explain the problem, for example which facet blocks a fold. No panics for player mistakes.
- **Purity.** `paper-geom`, `paper-fold` and `paper-flight` contain pure functions and plain data. No global state, no clocks, no randomness without a seed.
- **Lints.** `cargo fmt`, `cargo clippy -- -D warnings`. `unsafe` is forbidden outside `paper-render`.

## Tests

| Level | What | Where |
|---|---|---|
| Unit | Polygon operations, single fold steps, mass of simple shapes, force on a single plate | Each crate |
| Property | Random legal fold sequences keep area and mass, keep distances on the paper, and satisfy Kawasaki and Maekawa | `paper-fold` |
| Physics validation | The table in [flight, D13](../flight/README.md#d13-validation-before-tuning) | `paper-flight` |
| Presets | Every preset folds, shapes and flies without error | `paper-fold`, `paper-cli` |
| Golden trajectories | Stored results of a few flights. A change in physics shows up as a diff that must be approved. | `paper-flight` |
| Image | The renderer draws small scenes and compares parts of each picture with each other, so the tests hold on every backend; the app draws whole screens and compares them with stored pictures within a tolerance | `paper-render` (`look_test.rs`), `paper-app` (`golden.rs`) |

Continuous integration runs format check, clippy, all tests, and the web build.

## Web

- Target `wasm32-unknown-unknown`, built with trunk into a folder of static files.
- wgpu uses WebGPU where the browser has it and WebGL2 otherwise. To keep the WebGL2 path open, the renderer uses no compute shaders and no storage buffers ([D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits)).
- The fold and physics code is identical on both targets. Only `paper-app` contains target-specific code: the start of the event loop and file access (files natively, browser storage on the web).
- **Mobile browsers** are a target. Input therefore goes through pointer events that cover mouse and touch alike, no action needs a keyboard or a right click, and the panels fit a narrow screen. The renderer has a low-detail setting for weak GPUs.
- The web build asks the browser for the high-performance GPU. On the development laptop Firefox otherwise picks the integrated GPU, which was about 15 times slower ([measurement](../research/05-technology.md#webgpu-on-this-machine)). If the browser only offers a software adapter for WebGPU, the build uses WebGL2 instead.
- Hosting: decided later. Any static host works. GitHub Pages is the obvious choice once the repo is on GitHub.

## A later release on Steam

The owner may release the program on Steam if it turns out well (noted 2026-12-09). Nothing is built for this yet. The design must not close the way, so these rules hold from now on:

- **Portable native code.** The program must build and run on Windows, Linux and macOS. No code may assume Linux: paths come from the platform's standard folders, never from fixed paths, and wgpu picks the graphics backend (Direct3D 12, Vulkan, Metal). CI builds for Windows as soon as the app shell is merged.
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
