# Status

## Goal

A paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer, native and web. Plan in `docs/`, start at `docs/README.md`.

## Now

- Nothing is running. M0 is committed. The three M1 workstreams are ready to start.

## Done

- 2026-12-09: Research and planning docs under `docs/` (hub, four topic folders, roadmap, five research notes, decisions D1 to D16).
- 2026-12-09: Decided: D5 confirmed, no tape, long timber hall, name `paperplane`, native first, mobile browser as a target.
- 2026-12-09: M0 Foundation: workspace, `paper-geom`, contracts (`Paper`, `PlaneGeometry`, fold and flight API stubs), three fixture planes, CI file.

## Next

- Start M1 in one message, each agent (`implementer-high`) in its own worktree, see `docs/ROADMAP.md`, section M1:
  - A: Fold core — `crates/paper-fold/` without the frozen files.
  - B: Flight core — `crates/paper-flight/`, `crates/paper-cli/`.
  - C: Renderer — `crates/paper-render/`, `crates/paper-app/`.
- Register each in `Now` before it starts. Verify, review and merge each as it reports.
- Then M2: fold screen, throw screen, presets and tuning, look.

## Open questions

- Hosting of the web build: decided later.
- Do the user's browsers support WebGPU? The user checks.
