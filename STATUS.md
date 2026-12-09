# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates.

## Now

- B2: Force model revision — `crates/paper-flight/`, `crates/paper-cli/`, `docs/flight/README.md` — Fable agent running in a worktree — fixes the review findings; replaces the per-strip formulas for attached flow by a vortex lattice computed from the geometry (general for any folded shape: sweep, dihedral, winglets, keel); adds added mass; speeds up the simulation — next: verify, review, merge. Changes D10 and D11.
- A2: Fold core follow-up — `crates/paper-fold/`, `docs/folding/README.md` — Fable agent in a worktree — review findings (bends pass through paper, false collision refusals, panics on bad files, panel count explosion), more presets, fuzz test — next: verify, review, merge.
- S: App shell and interface kit — `crates/paper-app/`, small additions in `crates/paper-render/`, `web-tests/` — agent in a worktree — three steps, theme and widgets of D18, desktop and phone layout, headless test harness, web build with trunk, browser tests — next: verify, review, merge.
- P: Fold program corpus — `crates/paper-fold/presets/*.ron` (new files), `crates/paper-fold/tests/corpus/`, `crates/paper-fold/tests/corpus.rs` — agent in a worktree — known planes and many test programs as RON files with expectations, so folding, flight and rendering are tested on varied planes early — next: verify, merge, then A2 registers the presets.
- READMEs — every crate gets a README (rule in `CLAUDE.md`); each running agent writes its crate's, one agent writes `paper-geom`'s — next: check and commit.

## Done

- 2026-12-09: Research and planning docs under `docs/` (hub, four topic folders, roadmap, five research notes, decisions D1 to D17).
- 2026-12-09: Decided: D5 confirmed, no tape, long timber hall, name `paperplane`, native first, mobile browser as a target.
- 2026-12-09: Decided D17: structural stiffness in two steps (stiffness check in M2 as workstream H, flexible plane in M4).
- 2026-12-09: M0 Foundation: workspace, `paper-geom`, contracts (`Paper`, `PlaneGeometry`, fold and flight API stubs), three fixture planes, CI file.
- 2026-12-09: Research notes 06 to 09 (aerodynamic data, paper structure, planes and throws, prior art), each with a table of proposed changes.
- 2026-12-09: Browser test project `web-tests/` (Playwright: Firefox with WebGPU, Chromium for the WebGL2 path, phone profile). `trunk` installed.
- 2026-12-09: M1 workstream B merged: flight core and `paper-cli` (validation table as tests, 2 rows ignored as known limits). Reviewed: no sign, frame or integrator bug.
- 2026-12-09: Second research pass with a real browser corrected notes 06, 07 and 08 (Suzanne is folded from a portrait sheet; finite-wing drag at high angles; mesh hinge stiffness).
- 2026-12-09: M1 complete on `main`: fold core (A) and renderer with app window (C) merged; 110 tests pass, WebAssembly build passes.
- 2026-12-09: Renderer reviewed: picture not mirrored, Vulkan and OpenGL give the same pixels. Fixed: hole in the end walls, OpenGL device failure hidden by a skipped test, a shader line that Chromium rejects. The rest is listed under workstream G in the roadmap.
- 2026-12-09: Shader linting merged (L): shaders as WESL modules that wgsl-analyzer resolves, `tools/lint-shaders` (wgsl-analyzer, naga, Chromium's compiler), rule in `crates/paper-render/CLAUDE.md`. READMEs for `paper-geom` and `paper-render`.
- 2026-12-09: Interface design D18 (`docs/interface/`), M2 split into two steps in the roadmap.

## Next

- Fix the three contracts for M2 step 2 (stiffness report, flight class and balance values, screen entry points), then run D, E, F, G, H (see `docs/ROADMAP.md`).
- `paper-geom` clean-up found while writing its README: `ConvexPolygon::rect` and the unit constructors panic on bad input, three different tolerances are in use, `Split` has public fields. Fix in the main session when no agent depends on it.
- When S is merged: add to CI the wgsl-analyzer install (release 2026-11-02) with `tools/lint-shaders --only analyzer`, a Windows build, and Rust in the browser-test job.
- M3: test and polish waves. Test without windows wherever possible.

## Open questions

- Hosting of the web build: decided later.
- Story mode (idea): guided folding of record planes with their history, then own designs. Sketched as M5 in `docs/ROADMAP.md`; not planned yet.
- A release on Steam if the result is good: kept open by the rules in `docs/architecture/README.md` (portable native code, store services at the edge, clean licences). Named plane designs by other people need a legal check before a commercial release.
