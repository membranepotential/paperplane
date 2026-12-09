# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates. It must be functional, pretty and fun to use.

## Now

- A3: Fold core fixes and the interface for the fold screen — `crates/paper-fold/` (not the classic dart preset and fixture, which B3 holds), `docs/folding/README.md` — Fable agent in a worktree — from the review: snapping a fold line to near corners can turn it by up to 30° (confirmed), crease-pattern queries take minutes on legal files, no limit on facets, a shape a hand can make is refused; plus what the fold screen needs (fast landmarks with edge midpoints, hit test, located refusals, stable step identifiers) — next: verify, merge, then start the fold screen.
- G2: Renderer fixes — `crates/paper-render/` — agent in a worktree — two defects seen after the merge of the look (the thickness exaggeration lifts one wing about 5 mm above the other, which the owner noticed as folds visible on one side only; a rod sticks out of the dart's nose), a test that a symmetric plane is drawn symmetric, what the app shell needs (pictures for gallery cards in the browser, a second mesh for the fold preview) and the weak points of the look — next: verify from pictures, merge.
- F: Flight classes and endings — `crates/paper-flight/` (new `src/classify.rs`, the simulation's endings), `crates/paper-cli/` — Fable agent in a worktree — names what happened in a flight (the D18 table: glide, stall and recovery, dive, loop, spin, tumble, hit, folded up) from the trajectory, ends a flight when the stiffness check says the plane folds up, reports balance data for the app's balance drawing — next: verify on the corpus table, merge.
- Review of the flight fixes (B3, merged) — read-only Fable agent — checks the new rules (energy limiter, vortex lift, stall by aspect ratio, heading) and looks for the cause of the remaining drift of four presets — next: findings go to F or a fix round.
- E: Throw screen — `crates/paper-app/src/throw_stage/` — Fable agent in a worktree — the two ways to throw of D18 (aim and hold, exact), the flight with a following camera, flight record, result card with what happened and a tip, replay, "throw it 20 times" — next: verify by headless runs and pictures, review, merge.

## Done

- 2026-12-09: Research and planning docs under `docs/` (hub, topic folders, roadmap, research notes, decisions D1 to D18). Decided: no tape, long timber hall, name `paperplane`, native first with the mobile browser as a target, structural stiffness in two steps (D17).
- 2026-12-09: M0 Foundation: workspace, `paper-geom`, contracts (`Paper`, `PlaneGeometry`, fold and flight API stubs), three fixture planes, CI file.
- 2026-12-09: Research notes 06 to 09 (aerodynamic data, paper structure, planes and throws, prior art), each with a table of proposed changes.
- 2026-12-09: Browser test project `web-tests/` (Playwright: Firefox with WebGPU, Chromium for the WebGL2 path, phone profile). `trunk` installed.
- 2026-12-09: M1 workstream B merged: flight core and `paper-cli` (validation table as tests, 2 rows ignored as known limits). Reviewed: no sign, frame or integrator bug.
- 2026-12-09: Second research pass with a real browser corrected notes 06, 07 and 08 (Suzanne is folded from a portrait sheet; finite-wing drag at high angles; mesh hinge stiffness).
- 2026-12-09: M1 complete on `main`: fold core (A) and renderer with app window (C) merged; 110 tests pass, WebAssembly build passes.
- 2026-12-09: Renderer reviewed: picture not mirrored, Vulkan and OpenGL give the same pixels. Fixed: hole in the end walls, OpenGL device failure hidden by a skipped test, a shader line that Chromium rejects. The rest is listed under workstream G in the roadmap.
- 2026-12-09: Shader linting merged (L): shaders as WESL modules that wgsl-analyzer resolves, `tools/lint-shaders` (wgsl-analyzer, naga, Chromium's compiler), rule in `crates/paper-render/CLAUDE.md`. READMEs for `paper-geom` and `paper-render`.
- 2026-12-09: Fold program corpus merged (P): 7 preset planes and 45 test programs with a manifest of expectations; 6 programs marked as known engine defects for A2.
- 2026-12-09: App shell merged (S): three steps in the D18 interface, desktop and phone layout, headless runner, web build with trunk, 18 browser tests in four profiles, snapshot tests; viewer features (`--program`, preset picker, step walk-through). `cargo deny` rules for licences and advisories. 175 tests pass.
- 2026-12-09: App shell reviewed: 10 defects (2 input bugs confirmed by experiment) and a screen contract too narrow for the planned screens; all assigned to S2.
- 2026-12-09: Force model revision merged (B2): vortex lattice for attached flow, added mass, yaw and roll tests, input validation; 45 times real time for the dart (was 2.8). All 36 corpus planes fly without a crash at 5, 10 and 15 m/s. 209 tests pass, 4 ignored as known limits.
- 2026-12-09: Research note 10 on a Steam release (`docs/research/10-steam-release.md`) with 19 proposed changes.
- 2026-12-09: Fold core follow-up merged (A2): collision check on the finished shape, one panel per facet (a 1242-facet packet shapes in 40 ms instead of 42 s), typed errors instead of panics on bad files, eight presets in the app's plane menu, a fuzz test (140,000 random programs; it found and fixed three defects with features of about 1 µm). All six crates have their README. 246 tests pass.
- 2026-12-09: Corpus flight test extended with throws released 3° off: thrown cleanly every preset flies straight, released off the classic dart, the Nakamura lock and The Basic swing out. Listed as known failures.
- 2026-12-09: Flight model reviewed: sound base, nothing structural. Causes found for both behaviour findings (rotational lift of separated flow three times too large for finite spans; the classic dart preset has a keel of constant depth, the published dart's keel deepens to the tail). Assigned to B3.
- 2026-12-09: Fold core reviewed with independent checks (352,000 folds, 41,700 shapes: no physically wrong result), but not ready for free folding: one confirmed defect in line snapping and two speed problems. Assigned to A3.
- 2026-12-09: Look merged (G): paper material, shadows, workbench with a cutting mat for the Fold step, hall details, overlay line styles. Throw controls designed in D18: aim and hold (default) and exact.
- 2026-12-09: App shell follow-up merged (S2): screen contract for the fold screen, throw screen and gallery (proven with a test screen), nine review defects fixed, the window sleeps when idle, slow taps count; 338 tests pass. `docs/REQUESTS.md` lists every request of the owner with its state.
- 2026-12-09: Stiffness check merged (H, step 1 of D17): all presets hold in their own glide; not wired into the flight yet. Flow solver study done (`docs/research/11-flow-solvers.md`, prototype in `tools/flow-proto/`): keep the model's structure, replace two fitted rules by sourced formulas (with B3).
- 2026-12-09: Shell wiring merged (S3): four of five browser test profiles draw on the GTX 1650 and a test fails on a silent fall to the CPU; "About" with adapter, credits and a warning on a software renderer; the Fold step on the cutting mat. 359 tests and 47 browser tests pass.
- 2026-12-09: Flight fixes merged (B3): the classic dart folded as published with a 4° trim bend (flies straight from a crooked release, 10.8 m at 10 m/s), rotational lift scaled with the span (a loose sheet lands after 3 s instead of never), vortex lift of side edges and stall by aspect ratio from sources, energy can no longer rise, throw heading. Known-failure lists for glide and nose direction are empty; 8 hard crooked throws of four presets still drift. 378 tests pass.
- 2026-12-09: Interface design D18 (`docs/interface/`), M2 split into two steps in the roadmap.

## Next

Order set by the owner on 2026-12-09: depth before features. Every merged part gets a review and a fix round before new scope starts.

1. Presets: check each against its source by eye and in flight, and give the four that dive (heavy-nosed, Nakamura lock, Suzanne, The Champ) the trim their sources describe. Open in flight: Front Four, The Basic, Nakamura lock and The Champ drift when thrown hard and crooked (`KNOWN_NOT_STRAIGHT` in `crates/paper-flight/tests/corpus_flights.rs`).
2. Fold core (A2) and app shell follow-up (S2): verify, review, merge, fix.
3. The two screens the core loop needs: fold screen (D) and throw screen (E). Then tuning and flight classes (F).
4. Bug hunts on what exists (M3 wave 2): fold fuzz, corpus sweeps, headless app runs, browser profiles, code review per crate.
5. In parallel when there is capacity (owner, 2026-12-09: phase 1, not deferred): plane gallery (V, after S2 and A2), the Steam items after the research note. Only the story mode waits until the sandbox is tested.
6. `paper-geom` clean-up (panicking constructors, three tolerances, `Split` public fields) when no agent depends on it.
- CI (`.github/workflows/ci.yml`) has never run: the repository has no GitHub remote yet.

## Open questions

- Hosting of the web build: decided later.
- Story mode (idea): guided folding of record planes with their history, then own designs. Sketched as M5 in `docs/ROADMAP.md`; not planned yet.
- A release on Steam if the result is good: kept open by the rules in `docs/architecture/README.md` (portable native code, store services at the edge, clean licences). Named plane designs by other people need a legal check before a commercial release. The Steamworks paperwork (agreement, 100 USD fee, bank, tax, identity) takes 15 to 30 days plus waiting periods of 3 and 2 weeks; the owner can start it early. Whether a free web version may exist next to a paid Steam version is a question for Steamworks support.
