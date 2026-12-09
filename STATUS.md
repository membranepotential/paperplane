# Status

## Goal

A paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer, native and web. Plan in `docs/`, start at `docs/README.md`.

## Now

- A: Fold core — `fold()`, `shape()`, rules, dart preset in `crates/paper-fold/` — agent running in a worktree — next: verify, review, merge.
- B: Flight core — mass, force model, integrator, validation in `crates/paper-flight/`, tool in `crates/paper-cli/` — agent running in a worktree — next: verify, review, merge.
- C: Renderer — wgpu renderer and window in `crates/paper-render/`, `crates/paper-app/` — agent running in a worktree — next: verify, review, merge.

## Done

- 2026-12-09: Research and planning docs under `docs/` (hub, four topic folders, roadmap, five research notes, decisions D1 to D16).
- 2026-12-09: Decided: D5 confirmed, no tape, long timber hall, name `paperplane`, native first, mobile browser as a target.
- 2026-12-09: M0 Foundation: workspace, `paper-geom`, contracts (`Paper`, `PlaneGeometry`, fold and flight API stubs), three fixture planes, CI file.

## Next

- Verify, review and merge A, B, C as they report.
- Then M2: fold screen, throw screen, presets and tuning, look (see `docs/ROADMAP.md`).

## Open questions

- Hosting of the web build: decided later.
- Do the user's browsers support WebGPU? The user checks.
- Structure: the model treats the plane as perfectly stiff, so the keel has no structural role. Proposal: a stiffness check when shaping (M2), then a flexible plane as a bar-and-hinge spring mesh instead of crease springs only (M4). Needs a decision.
