# paperairplane

A paper airplane simulator: fold a sheet step by step, then throw it in a physics simulation. Rust workspace, own wgpu renderer, native first, web second.

## Read first

- `docs/README.md` is the hub of the documentation. It lists every design decision (D1 to D16) with a link.
- `docs/ROADMAP.md` holds the milestones and the rules for parallel work (D16).
- `STATUS.md` is the live dashboard.

A change that departs from a decision updates the decision in the same commit, with reasons.

## Crates

| Crate | Content | Doc |
|---|---|---|
| `paper-geom` | 2D lines, rigid motions, convex polygons, unit types | `docs/architecture/README.md` |
| `paper-fold` | Fold program, packet, fold rules, shaping, `PlaneGeometry`, fixtures | `docs/folding/README.md` |
| `paper-flight` | Mass properties, air forces, integrator | `docs/flight/README.md` |
| `paper-render` | wgpu renderer | `docs/rendering/README.md` |
| `paper-app` | Window, input, the two stages; binary `paperairplane` | `docs/architecture/README.md` |
| `paper-cli` | Command-line tool without graphics | `docs/architecture/README.md` |

`paper-geom`, `paper-fold` and `paper-flight` must not depend on windows, GPUs or the browser.

## Frozen contract files

These files are the contract between crates. Change them only in the main session, never inside a workstream:

- `crates/paper-geom/src/` (all of it)
- `crates/paper-fold/src/paper.rs`, `geometry.rs`, `fixtures.rs`
- `Cargo.toml` of the workspace

## Checks

Run these before reporting work as done:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Conventions

- SI units and `f64` in geometry and physics. `f32` only in vertex data for the GPU.
- Quantities with a unit use the types in `paper_geom`: `Angle`, `Grammage`, `Thickness`.
- Geometry comparisons use `paper_geom::LENGTH_EPS` and `AREA_EPS`. No bare tolerances.
- One error enum per operation. No panics for player mistakes.
- Pure functions and plain data in the three core crates. No global state, no clocks, no randomness without a seed.
- `unsafe` is forbidden by a workspace lint.
- Comments explain why, in plain words.
- A crate adds a dependency it alone needs to its own `Cargo.toml`.
