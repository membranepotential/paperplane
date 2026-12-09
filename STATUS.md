# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates.

## Now

- A: Fold core — `fold()`, `shape()`, rules, dart preset in `crates/paper-fold/` — agent running in a worktree — next: verify, review, merge.
- B: Flight core — `crates/paper-flight/`, `crates/paper-cli/` — agent done, acceptance commands pass (2 validation tests ignored: no tumbling, phugoid 24 % long near the quarter chord), review agent running — next: fix findings, merge.
- C: Renderer — wgpu renderer and window in `crates/paper-render/`, `crates/paper-app/` — agent running in a worktree — next: verify, review, merge.
- R2: Second research pass — three agents retry the failed downloads of notes 06, 07, 08 with a real browser and correct the notes — running — next: commit.
- Force model revision — main session turns the proposals of note 06 and the limits found by B into changes to D10/D11 — after B is merged.

## Done

- 2026-12-09: Research and planning docs under `docs/` (hub, four topic folders, roadmap, five research notes, decisions D1 to D17).
- 2026-12-09: Decided: D5 confirmed, no tape, long timber hall, name `paperplane`, native first, mobile browser as a target.
- 2026-12-09: Decided D17: structural stiffness in two steps (stiffness check in M2 as workstream H, flexible plane in M4).
- 2026-12-09: M0 Foundation: workspace, `paper-geom`, contracts (`Paper`, `PlaneGeometry`, fold and flight API stubs), three fixture planes, CI file.
- 2026-12-09: Research notes 06 to 09 (aerodynamic data, paper structure, planes and throws, prior art), each with a table of proposed changes.
- 2026-12-09: Browser test project `web-tests/` (Playwright: Firefox with WebGPU, Chromium for the WebGL2 path, phone profile). `trunk` installed.

## Next

- Verify, review and merge A, B, C as they report.
- Then M2: fold screen, throw screen, presets and tuning, look, stiffness check (see `docs/ROADMAP.md`).

## Open questions

- Hosting of the web build: decided later.
