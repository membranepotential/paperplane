# CLAUDE.md

Paperplane is a paper airplane simulator: fold a sheet step by step, then throw it in a physics simulation. Rust workspace, own wgpu renderer, native first, web (desktop and mobile browsers) second.

Each crate and the `docs/` folder have their own `CLAUDE.md` with the rules that apply only there. Read the one for the folder you work in. Each crate also has a `README.md` for people who use or change it, see [Crate READMEs](#crate-readmes).

## Read first

- [docs/README.md](docs/README.md) is the hub of the documentation. It lists every design decision (D1 and up) with a link to where it is explained.
- [docs/ROADMAP.md](docs/ROADMAP.md) holds the milestones and the rules for parallel work (D16).
- [docs/REQUESTS.md](docs/REQUESTS.md) lists every request and idea of the owner with its state. When the owner wants something built or changed, has an idea, decides something or sets a rule for how to work, add a row there in the same turn, before you start work on it, and keep the row's state true. A follow-up on a topic that has a row goes into that row; a question the chat answers, a word about one session and a correction of what Claude just did get no row (the rules are at the top of that file). This is the main session's job; an agent that receives an owner request reports it instead.
- [STATUS.md](STATUS.md) is the live dashboard: what runs now, what is done, what is next, open questions.

The decisions are binding. A change that departs from a decision updates the decision in the same commit, with reasons.

## Project dashboard (STATUS.md)

- Register every workstream in `Now` before its agent starts: name, objective, state, next step.
- Move it to `Done` when it is merged.
- Keep the file under 60 lines. Prune instead of appending.

## Build and run

```sh
cargo run -p paper-app                      # the program, binary name: paperplane
cargo run -p paper-cli -- --help            # the tool without graphics
cargo test --workspace
cargo build -p paper-app --target wasm32-unknown-unknown   # web build compiles
```

Checks to run before reporting work as done:

```sh
tools/check --changed   # only the checks that the changes since main can break; tests of the changed crates and their dependents
tools/check --quick     # fmt, clippy (native and wasm), tests, docs lint
tools/check             # the same, then tests on OpenGL, shader lint, cargo deny, web build, browser tests
```

Who runs what (set on 2026-12-11, so that changes move fast): one change, or one agent, runs `tools/check --changed`. Every check runs once per bundle of changes, before `main` moves. If that run fails, the failed check alone is run on each change of the bundle to find the one that broke it.

`tools/check` prints one line per check and exits with 1 if any failed. It runs the checks side by side in three stages: the quick ones, then the tests (Vulkan and OpenGL) beside the web build, then the browser tests alone. The tests themselves run side by side, one job per processor, each long test in a job of its own; the log of a tests check names the jobs that failed at its end. CI (`.github/workflows/ci.yml`) runs the same checks with plain `cargo test`. The docs check is `jumanji check`, the linter of the owner's Markdown reader, and `tools/link-ids --check`, which fails when a reference under `docs/` is not yet a link to its row; every change to Markdown must pass both.

Several builds at the same time share the machine through three small tools:

| Tool | Job |
|---|---|
| `tools/build-slots` | Holds one pool of build slots (a GNU make jobserver) for all cargo builds, so that five builds together run about as many compilers as one |
| `. tools/agent-env <1 to 8 \| main>` | Sets a checkout's build folder (`target/slot-N`), its ports for the browser tests, the pool, sccache, and private folders for saved planes and session logs. Source it at the start of every shell command that builds, or run the command through `tools/in-slot <slot> COMMAND` |
| `tools/check` | The checks above |
| `tools/link-ids` | Links every reference to a decision (`D23`), a request (`request 173`), a weakness or a step of the order under `docs/` to its row, and gives new rows their anchors. Run it after a change to `docs/`; `--check` changes nothing |
| `tools/code-map <folder>` | Prints each Rust file of a folder with its items and line numbers: one call in place of many searches |
| `tools/contact-sheet <out.png> <pictures>` | Puts several pictures into one, to look at them in one go |
| `tools/token-report` | Says where a Claude Code session and its agents spent their tokens (turns, re-read tokens, tool results by kind) |
| `tools/api-agent NAME MODEL BUDGET WORKDIR BRIEF` | Runs one headless Claude Code agent on an API key (read from a sops file outside the repository) with a dollar cap; writes its report and one line of a spend ledger under `.claude/reports/api/` |
| `mise.toml` | The tools beside the compiler (trunk, cargo-deny, node, pnpm, wgsl-analyzer), each at one version. `mise install` gets them; `tools/agent-env` puts them on the `PATH` |

## Architecture (enforced boundaries)

```text
paper-app ─────▶ paper-render ──┐
    │                           ├──▶ paper-fold ──▶ paper-geom
    └──────────▶ paper-flight ──┘
paper-cli ─────▶ paper-flight, paper-fold
paper-lab ─────▶ paper-flight (feature lab), paper-fold, paper-geom
```

| Crate | Content | Doc |
|---|---|---|
| [paper-geom](crates/paper-geom/CLAUDE.md) | 2D lines, rigid motions, convex polygons, unit types | [architecture](docs/architecture/README.md) |
| [paper-fold](crates/paper-fold/CLAUDE.md) | Fold program, packet, fold rules, shaping, `PlaneGeometry`, fixtures | [folding](docs/folding/README.md) |
| [paper-flight](crates/paper-flight/CLAUDE.md) | Mass properties, air forces, integrator | [flight](docs/flight/README.md) |
| [paper-render](crates/paper-render/CLAUDE.md) | wgpu renderer | [rendering](docs/rendering/README.md) |
| [paper-app](crates/paper-app/CLAUDE.md) | Window, input, the two stages | [architecture](docs/architecture/README.md) |
| [paper-cli](crates/paper-cli/CLAUDE.md) | Command-line tool without graphics | [architecture](docs/architecture/README.md) |
| [paper-lab](crates/paper-lab/CLAUDE.md) | Experiments that use the flight model without changing it (D131); no public interface | [architecture](docs/architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch) |

- `paper-geom`, `paper-fold` and `paper-flight` are the core. They must not depend on windows, GPUs, the browser, clocks or the file system.
- A crate depends only on the crates the arrows above point to. A new arrow is a design decision and needs a decision record.
- `FoldProgram` is the only stored state of a plane (D6). `PlaneGeometry` is the one type that crosses from folding to flight and rendering (D9).

### Frozen contract files

These files are the contract between crates. Change them only in the main session, never inside a workstream. Frozen says who changes them, not that they stay as they are: a design that needs a contract changed or extended says so, and the main session changes it with a decision record (owner, 2026-12-13, request 205):

- `crates/paper-geom/src/` (all of it)
- `crates/paper-fold/src/paper.rs`, `geometry.rs`, `fixtures.rs`
- `Cargo.toml` of the workspace
- `CLAUDE.md` files, `STATUS.md`, `docs/`

## Conventions

- **Types.** Model the domain precisely and make illegal states unrepresentable. Constructors check invariants and return a `Result`; fields that carry an invariant are private.
- **Units.** SI units and `f64` in geometry and physics. `f32` only in vertex data for the GPU. Quantities with a unit use `paper_geom::{Angle, Grammage, Thickness}`.
- **Tolerances.** Geometry comparisons use `paper_geom::LENGTH_EPS` and `AREA_EPS`. A different tolerance is a named constant with a comment that says why.
- **Errors.** One error enum per operation, with the data the interface needs to explain the problem. No panics for player mistakes or bad files.
- **Purity.** The core crates hold pure functions and plain data. No global state, no randomness without a seed.
- **Repeatable, not at any price.** The same build on the same machine gives the same result for what a recorded session replays. That exact replay is a convenience: the session log's events must be good enough to reason one's way to a reproduction. A clearly faster algorithm may give up bit-for-bit repetition; say so in its decision record.
- **Derive, do not store.** If a value follows from others, compute it. Do not keep a second copy that can go stale.
- **Dependencies.** A crate adds a dependency it alone needs to its own `Cargo.toml`. Shared ones live in the workspace `Cargo.toml`. wgpu 30, winit 0.30 and egui 0.38 belong together; do not raise one alone.
- **`unsafe`** is forbidden by a workspace lint.
- **Comments and docs** explain why, in plain words and short sentences. Name the decision a piece of code implements, for example "D8".
- **Tests** sit next to the code. Conservation laws and fold rules get property tests (proptest). Physics is checked against the validation table (D13) before any number is tuned.

## Crate READMEs

Every crate has a `README.md`. `CLAUDE.md` holds rules for whoever changes the crate; the README explains the crate to whoever uses or reads it. `docs/` explains why the design is as it is; the README links there and does not repeat it.

A crate README contains, in this order:

1. **What the crate is for**, in two or three sentences, and where it sits among the other crates.
2. **Architecture:** the modules with one line each, the main types, and how data flows through them. A small diagram where it helps.
3. **Usage examples** that show the main entry points with real values.
4. **Reference for what the crate offers to the outside**, where it has such a surface:
   - `paper-cli`: every command and option with its unit, default and an example call with its output.
   - `paper-app`: how to start it natively and in the browser, every command-line option, controls for mouse, keyboard and touch, the headless test runner.
   - `paper-render`: the render passes, and for each shader file what it draws, its inputs (uniforms, vertex attributes, constants generated from Rust) and how to lint it.
   - `paper-fold`: the fold program file format with an example, the preset planes, the errors a fold can return.
   - `paper-flight`: the parameters with units and defaults, and how to run the validation table.
5. **How to test** the crate: the commands, and what each kind of test covers.

Rules:

- **Examples are compiled.** A library crate includes its README as crate documentation (`#![doc = include_str!("../README.md")]`), so `cargo test` compiles and runs every Rust example in it. A README example that cannot run as a doc test is marked `no_run` or `text` with a reason.
- **Command-line documentation is checked.** A test compares the options section of the README with what `--help` prints.
- **Keep it true.** A change to the public API, the command-line options, the file format, the shaders or the module layout updates the README in the same commit.
- Write as in `docs/`: plain words, short sentences, defined terms, tables for reference data.

## Parallel work

The rules are decision [D16](docs/ROADMAP.md#d16-contracts-first-and-one-owner-per-file). In short:

- The main session writes the contracts first and owns the shared files.
- Each agent owns a set of paths, works in its own worktree and branch, and commits there. It does not merge.
- An agent that needs a frozen file changed stops and reports.
- The main session reads the diff, bundles the reported branches, and has what a player sees or what changes physics or saving reviewed once per bundle.
- The main session merges the bundle in a separate worktree and moves `main` forward only when `tools/check` passes there. `main` never shows a half-finished merge.

The procedure for the main session, with the limits of the machine (memory, disk, build slots), what a brief contains and how to verify a report, is the project skill `agent-round` (`.claude/skills/agent-round/SKILL.md`). Read it before you start an agent. Reports of earlier rounds and reviews are in `.claude/reports/` (not in git).

## Committing

- Commit only when asked, or as part of a workstream on its own branch.
- Subject line in the imperative, body says why.
- `STATUS.md` is committed on `main` only.
