# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates. It must be functional, pretty and fun to use.

## Now

- B4: Flight fixes from the second review — `crates/paper-flight/src/{aero,lattice,surface}.rs`, `tests/{robustness,corpus_flights}.rs` — Fable agent in a worktree — a bent corner changes lift by a jump at any bend angle (the corner becomes its own lattice surface), the energy limiter is discontinuous and untested, a test rule for planes that roll off after a crooked release (five presets with a keel of constant depth are unstable in yaw) — next: verify, merge after F.
- E2: Throw screen follow-up — `crates/paper-app/src/throw_stage/` — Fable agent in a worktree — uses the flight report, tips, speed range and folded-up ending of `paper-flight` instead of its stand-ins; fixes what its author found weak (camera far away, a drag after landing charges a throw, short flights give little to see) — next: findings of the app review, verify, merge.
- P2: Preset corrections — `crates/paper-fold/presets/`, the presets' manifest entries, `src/preset.rs`, `crates/paper-app/src/gallery/text.rs`, the preset table in `docs/folding/README.md` — agent in a worktree — the check against the sources (done 2026-12-10, all 8 read) found the keel wrong in three presets (The Stable: parallel in the source, a triangle here; Heavy-Nosed and Nakamura lock: tapered in the source, parallel here), no up-bend on The Champ, and four statements in the gallery without support — next: verify by pictures and flights, merge.
- S4: Shell and gallery fixes from the app review — `crates/paper-app/src/` without `fold_stage/` and `throw_stage/` (shell files, `ui/`, `gallery/`, `window.rs`, `web.rs`, `headless.rs`), `web-tests/` — Fable agent in a worktree — keys reach the screen behind the About panel and the menu, a screen cannot drop the player's turn of the view, Tab is stuck in the gallery grid, the fixed views cannot be found on a phone held sideways, a stale picture after a skipped frame, who asked for a frame (for the Firefox question), widget additions the screens asked for — next: verify, merge.
- D: Fold screen — `crates/paper-app/src/fold_stage/` — Fable agent in a worktree — the Fold and Shape steps as real screens: choose a fold line from landmarks, preview with the moving paper, mirrored folds as one step, undo, located refusals in words, shaping with hinge angles and bends — next: verify by pictures and tests, merge.

## Done

- 2026-12-09: Earlier today, all merged and reviewed: research and planning docs, M0 foundation, M1 (fold core, flight core with `paper-cli`, renderer with app window), research notes 06 to 09, the corpus flight test with crooked releases. Details: `git log` and `docs/ROADMAP.md`.
- 2026-12-09: Shader linting merged (L): shaders as WESL modules that wgsl-analyzer resolves, `tools/lint-shaders` (wgsl-analyzer, naga, Chromium's compiler), rule in `crates/paper-render/CLAUDE.md`. READMEs for `paper-geom` and `paper-render`.
- 2026-12-09: Fold program corpus merged (P): 7 preset planes and 45 test programs with a manifest of expectations; 6 programs marked as known engine defects for A2.
- 2026-12-09: App shell merged (S): three steps in the D18 interface, desktop and phone layout, headless runner, web build with trunk, 18 browser tests in four profiles, snapshot tests; viewer features (`--program`, preset picker, step walk-through). `cargo deny` rules for licences and advisories. 175 tests pass.
- 2026-12-09: Force model revision merged (B2): vortex lattice for attached flow, added mass, yaw and roll tests, input validation; 45 times real time for the dart (was 2.8). All 36 corpus planes fly without a crash at 5, 10 and 15 m/s. 209 tests pass, 4 ignored as known limits.
- 2026-12-09: Research note 10 on a Steam release (`docs/research/10-steam-release.md`) with 19 proposed changes.
- 2026-12-09: Fold core follow-up merged (A2): collision check on the finished shape, one panel per facet (a 1242-facet packet shapes in 40 ms instead of 42 s), typed errors instead of panics on bad files, eight presets in the app's plane menu, a fuzz test (140,000 random programs; it found and fixed three defects with features of about 1 µm). All six crates have their README. 246 tests pass.
- 2026-12-09: Flight model reviewed: sound base, nothing structural. Causes found for both behaviour findings (rotational lift of separated flow three times too large for finite spans; the classic dart preset has a keel of constant depth, the published dart's keel deepens to the tail). Assigned to B3.
- 2026-12-09: Fold core reviewed with independent checks (352,000 folds, 41,700 shapes: no physically wrong result), but not ready for free folding: one confirmed defect in line snapping and two speed problems. Assigned to A3.
- 2026-12-09: Look merged (G): paper material, shadows, workbench with a cutting mat for the Fold step, hall details, overlay line styles. Throw controls designed in D18: aim and hold (default) and exact.
- 2026-12-09: App shell follow-up merged (S2): screen contract for the fold screen, throw screen and gallery (proven with a test screen), nine review defects fixed, the window sleeps when idle, slow taps count; 338 tests pass. `docs/REQUESTS.md` lists every request of the owner with its state.
- 2026-12-09: Stiffness check merged (H, step 1 of D17): all presets hold in their own glide; not wired into the flight yet. Flow solver study done (`docs/research/11-flow-solvers.md`, prototype in `tools/flow-proto/`): keep the model's structure, replace two fitted rules by sourced formulas (with B3).
- 2026-12-09: Shell wiring merged (S3): four of five browser test profiles draw on the GTX 1650 and a test fails on a silent fall to the CPU; "About" with adapter, credits and a warning on a software renderer; the Fold step on the cutting mat. 359 tests and 47 browser tests pass.
- 2026-12-09: Flight fixes merged (B3): the classic dart folded as published with a 4° trim bend (flies straight from a crooked release, 10.8 m at 10 m/s), rotational lift scaled with the span (a loose sheet lands after 3 s instead of never), vortex lift of side edges and stall by aspect ratio from sources, energy can no longer rise, throw heading. Known-failure lists for glide and nose direction are empty; 8 hard crooked throws of four presets still drift. 378 tests pass.
- 2026-12-09: Renderer fixes merged (G2): a symmetric plane is drawn symmetric (tests on mesh and picture), cooler walls against the warm floor with light patches, readable floor numbers, darker layer edges, a low quality level (UHD 630: 6 instead of 12 ms), pictures of scenes for the interface without readback, a translucent ghost plane. 385 tests pass.
- 2026-12-09: Throw screen merged (E): aim with the pointer, hold to charge, let go to throw; an exact mode with sliders; flight in real time with a following camera and trail; result card with a tip, flight record, replay with slow motion; "Throw it 20 times". 466 tests pass. Weak: flights of 1 to 1.5 s give the camera little to show; the stand-in rule for "what happened" calls most flights a dive (F replaces it).
- 2026-12-10: Fold core fixes merged (A3): a snapped fold line stays within 0.01 mm of the line asked for, the sliver rule looks only at paper that moves, crease-pattern queries 35 times faster, a limit of 2000 facets, a shape a hand can make is no longer refused; the interface for the fold screen (landmarks with middles, hit test, preview with the moving pieces, located refusals, program editing) and mirrored folds (D19: partner of a step, pair fold, symmetry query; all presets are symmetric). 493 tests pass; 20,000 random programs keep the paper whole.
- 2026-12-10: Plane gallery merged (V): cards with pictures that also work in the browser, a page per plane (turnable picture, five fixed views, facts, source, walk through the steps, "Fold it step by step", "Throw it"), contact sheets of all presets as a command. 505 tests and 56 browser tests pass.
- 2026-12-10: Flight classes and endings merged (F, D20 and D21): a report per flight (one of 12 classes, events, numbers, a tip from the model), per plane the balance, trim, glide, the speeds it takes and whether a sideslip grows; a flight ends "folded up" only when a member is overloaded for 0.04 s (of the presets only The Basic, from 14 m/s). `paper-cli` prints all of it. 555 tests pass. Not yet used by the throw screen.
- 2026-12-10: App reviewed (throw screen, gallery, shell) by experiment: no panic, the core always lets the window sleep; 10 defects a player meets (a turned view spoils the next aim, a charge is thrown when the pointer leaves the window, keys act behind open panels, key repeat throws again and again, the Throw button out of sight on a phone) went to E2 and S4.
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

- Browser tests in Firefox: twice a test waited without end for the app to stop drawing, each time while other agents used the GPU; 28 focused repeats on a quiet machine passed. Not found yet what keeps the app drawing (suspect: a stream of window events, which the window shell answers with a frame). Check again when the machine is quiet.
- Hosting of the web build: decided later.
- Story mode (idea): guided folding of record planes with their history, then own designs. Sketched as M5 in `docs/ROADMAP.md`; not planned yet.
- A release on Steam if the result is good: kept open by the rules in `docs/architecture/README.md` (portable native code, store services at the edge, clean licences). Named plane designs by other people need a legal check before a commercial release. The Steamworks paperwork (agreement, 100 USD fee, bank, tax, identity) takes 15 to 30 days plus waiting periods of 3 and 2 weeks; the owner can start it early. Whether a free web version may exist next to a paid Steam version is a question for Steamworks support.
