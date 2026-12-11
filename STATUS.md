# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates. It must be functional, pretty and fun to use.

## Now

- Order for the night of 2026-12-10 (requests 47 to 49, 55; the owner tests on 2026-12-11): RF-app; a review of the late merges (W4, W5, J3 and the refactorings) and its fix round; renew stored pictures, tune the Zip Dart, a long hunt by the random player, a full Firefox run; `docs/TRY-IT.md` true; then one ntfy. Reports of every round and review: the session's scratchpad `reports/`.
- Reviews R13 (throw screen), R14 (session journal), R15 (the refactorings) are in; reports in `.claude/reports/`. Their fix rounds: F1 (done), F4-render, F4-fold, F2, F3.
- F4-render: R15 finding 1 (a stale stacking survives up to 4° of opening: add an angle limit and a test) and the import cycles in `mesh/` and `renderer/` — `crates/paper-render/`, `docs/rendering/` — implementer-high, worktree, build slot 2 — next: verify, merge.
- F4-fold: reported (no import cycle left in `paper-fold`, public interface and engine dump identical); merged in `.claude/worktrees/verify` as be06cae, full check runs — next: move `main` forward.
- F2: Throw screen fixes from R13 (the mark "can fold up" and the card's sentences must not contradict the plane's own throws; no frozen frame on a plane's first visit; texts true for bending paper; `Stepper::new` calls `PaperFlight::new`) — `crates/paper-app/src/throw_stage/`, `docs/interface/` — implementer-high, worktree on b841230, build slot 4 — next: verify, merge.
- F3: Journal fixes from R14 (a missing line no longer marks right pictures unreliable; `--at` by clock time across midnight; kept files the log never names; names for shelf actions, values for the Shape step; no home path in the record; true doc sentences) — `crates/paper-app/src/journal/`, `docs/architecture/session-log.md`, `logging.md` — implementer-high, worktree on b841230, build slot 5 — next: verify, merge.

## Done

- Up to 2026-12-10 morning, merged, details in the git log: research and planning docs, M0, M1 (fold core, flight core with `paper-cli`, renderer, app window), shader linting, corpus, app shell (S to S4), vortex lattice (B2), look (G), gallery (V), flight classes (D20, D21), preset corrections (P2), fold screen (D), flight fixes (B4, D22), throw screen (E2).
- 2026-12-10, earlier (details in the git log and the decisions named): preset trim (P3, D23 to D26), fold screen fixes (D2 to D4, D27, D40), flight work (B5, D28 to D30), throw screen (E3, E4), renderer fixes (G3, D31 to D35), fold engine and flight report fixes (A4, B6, D36), the random player (H2), shell fixes (S5), three model references (W1 to W3), the flexible plane's design (X1, D46 to D49), kit fixes (K1, D37), GPU error fixes (S6, D53).
- 2026-12-10, merged before the evening (details in the git log and the decisions named there): tucks and reverse folds in the fold engine and on the fold screen (T1 to T3, D43 to D49), saving and loading (P4, P4b, D50 to D52), the lift jump (B7, D55), the folding docs (DF), the renderer round G4 (D66, D67), the session journal parts 1 and 2 (J1, J2, D63 to D65).
- 2026-12-09: Interface design D18 (`docs/interface/`), M2 split into two steps in the roadmap.
- 2026-12-10: Fix rounds merged. Saving (P4d, from R9): failures name what failed, a plane another window deleted is reported, a damaged record is set aside byte for byte, a failed background write is retried. Fold engine (T4, from R8 and R9, D71): no jump at 180°, a touched slider leaves the plane unchanged, a fold line a hair beside a guide line is refused, the Maekawa defect of the random runs is gone. Review R12 of the renderer round: looks better, two regressions (to G5).
- 2026-12-10: Flexible plane correction round merged (FX4, from R11, D68 to D70): the coin measurement corrected and checked (in `docs/TRY-IT.md`), one fold-up rule for stiff and bending flights (`Simulation::stiff_watched`), the bending model builds bit for bit the same; coupling a bending tab to the air failed (a mode grows from 7 m/s) and is not in the flight.
- 2026-12-10: Switch "Paper bends" merged (W4, D73): the throw screen flies the same throw with stiff or bending paper, off at the start; the journal and `paper-cli --bending` know the paper; `docs/TRY-IT.md` says how to compare.
- 2026-12-10: Renderer fix round and refactoring pass merged (G5, from R12, D75, D76): a turning fold is cheap again, the shadow of a high plane keeps its darkness while the plane moves, a bending plane is analysed once; `mesh.rs` and `renderer.rs` split into modules, no pixel changed.
- 2026-12-10: Refactoring pass of `paper-fold` merged (RF-fold): `split.rs`, `packet.rs` and `shape.rs` split into modules with one job each, duplicates merged, behaviour byte-identical, shaping The Champ 22 % cheaper.
- 2026-12-10: Merged: refactoring of `paper-flight` (RF-flight: `sim.rs` and `lattice.rs` split, a flight step allocates nothing, results bit for bit); one fold-up rule for stiff and bending throws (W5, D68); the session journal's fix round (J3, from R10: rows as the player sees them, every notice, the build's commit, an `ended` event, a diverged replay refused). `jumanji check` on the docs is part of every merge's checks (requests 56 to 58).
- RF-small merged (63562d3): `paper-geom` and `paper-cli` refactored; `paper-cli` is split into `args`, `request`, `flight`, `words`, `files`, `error`.
- Build setup codified (requests 63, 64): `tools/build-slots`, `tools/agent-env`, `tools/check`, the skill `agent-round`; dependencies without debug information; sccache on.
- RF-app and F1 merged (3c9f93b; 1205 tests, 779 on OpenGL, browser tests pass): `throw_stage/` and `throw_stage/flight/` are folders of modules, the crate README explains each screen's code, journal format 3; `PaperFlight::new` in `paper-flight`, and the command line flies the screen's papers (the review's three stiff throws flown again by the main session: same endings as the screen). Owed from RF-app: split `ui/widgets.rs` (2049 lines), `fold_stage/folding.rs`, `core.rs`; a second pass after F2 and F3.

## Next

Plan of 2026-12-10 (the owner left the order to Claude; requests 42 and 44 set what matters). Every merged part still gets a review and a fix round.

1. Request 47, in order: the fix rounds and refactoring passes in `Now`, tune the Zip Dart, a long hunt by the random player, a full Firefox run; then ntfy the owner, who tests.
2. Older reviews still owed: G3, P2, A4, E4, B6, D3.
3. After the owner's test: his findings first. Then throwing by a flick on touch and with the mouse (request 54), a clearer preview of a reverse fold, `check_thickness` as written in its doc comment, the Zip Dart as a preset if it flies.
4. Flexible plane: whether the throw screen flies flexible (W4) is decided after the owner's test (request 47) and his measurement (a coin on a dart's wing, steps in `docs/flight/flexible-plane.md`). Then new trim (W5), `COVER` as a blend, camber of the paper. To investigate in that round (request 65, from review R13): the bending Basic folds up on a slow toss (5 m/s, 45° up: at 1.51 s, at only 3.6 m/s and 4 times its weight, a part bends 55°) while stiff paper holds, and its bend does not grow steadily with speed (10 m/s at 30° up folds, 12 and 14 m/s hold); sweep of every plane and speed in `.claude/reports/r13-sweep.txt`.
5. Bending flight in the browser: it costs about 0.6 s per second of flight against a budget of 0.2 s; RF-flight found that restructuring cannot close this, it needs a cheaper air model for the bending part or fewer strips (a design round).
6. Leftovers across crates from the refactoring reports: `Line2::transformed` at four places in `paper-fold`; bare tolerances that restate `LENGTH_EPS` or `AREA_EPS` (`paper-fold` motion.rs and geometry.rs, `paper-render` edges.rs and hall.rs, `paper-flight` energy.rs); helpers written several times (distance to a segment, bounding box); newtypes for the fold engine's indices; one constructor for the ways to fly; `simulate_bending` into `paper-flight`. Older leftovers: fold screen (changing an earlier step's line, the stiffness check in the Shape step, the measure card and `hint_fits` into the kit), one engine call that shapes a packet once per slider frame (`paper-fold`, after T1), dark wedges beside pressed creases, roll-off of three presets (waits for the owner's trial and the flexible plane), `paper-geom` clean-up. Later: wind tunnel view, Steam, story mode.
- CI (`.github/workflows/ci.yml`) has never run: the repository has no GitHub remote yet.

## Open questions

- Browser tests in Firefox: `requestDevice` fails with "Not enough memory left" while a native test program of another agent is on the graphics card (measured 2026-12-10). Not a fault of the program; run the Firefox profile only while no agent runs render tests. Full run on 6308fa6 with the card free: 20 pass, 3 skipped, 1 fails (the lost-device test; cause found by R5, fix in S6).
- Hosting of the web build: decided later.
- Story mode (idea): guided folding of record planes with their history, then own designs. Sketched as M5 in `docs/ROADMAP.md`; not planned yet.
- A release on Steam if the result is good: kept open by the rules in `docs/architecture/README.md` (portable native code, store services at the edge, clean licences). Named plane designs by other people need a legal check before a commercial release. The Steamworks paperwork (agreement, 100 USD fee, bank, tax, identity) takes 15 to 30 days plus waiting periods of 3 and 2 weeks; the owner can start it early. Whether a free web version may exist next to a paid Steam version is a question for Steamworks support.
