# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates.

## Now

- A: Fold core — `fold()`, `shape()`, rules, dart preset in `crates/paper-fold/` — agent running in a worktree — next: verify, review, merge.
- B: Flight core — mass, force model, integrator, validation in `crates/paper-flight/`, tool in `crates/paper-cli/` — agent running in a worktree — next: verify, review, merge.
- C: Renderer — wgpu renderer and window in `crates/paper-render/`, `crates/paper-app/` — agent running in a worktree — next: verify, review, merge.
- R: Deeper research — four agents, each writes one note: `docs/research/06-aerodynamic-data.md`, `07-paper-structure.md`, `08-planes-and-throws.md`, `09-prior-art.md` — running — next: turn findings into proposed changes to the decisions.

## Done

- 2026-12-09: Research and planning docs under `docs/` (hub, four topic folders, roadmap, five research notes, decisions D1 to D17).
- 2026-12-09: Decided: D5 confirmed, no tape, long timber hall, name `paperplane`, native first, mobile browser as a target.
- 2026-12-09: Decided D17: structural stiffness in two steps (stiffness check in M2 as workstream H, flexible plane in M4).
- 2026-12-09: M0 Foundation: workspace, `paper-geom`, contracts (`Paper`, `PlaneGeometry`, fold and flight API stubs), three fixture planes, CI file.

## Next

- Verify, review and merge A, B, C as they report.
- Then M2: fold screen, throw screen, presets and tuning, look, stiffness check (see `docs/ROADMAP.md`).

## Open questions

- Hosting of the web build: decided later.
