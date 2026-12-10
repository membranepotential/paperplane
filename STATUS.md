# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates. It must be functional, pretty and fun to use.

## Now

- Reviews before the owner's test (request 47), each a code-reviewer-high that writes only under `target/r<n>-review/`: R10 session journal (J1, J2), R12 renderer round (G4). Done: R11 (flexible plane) and R9 (saving: no path loses a plane, the nine earlier findings hold; findings go to P4d and T4) — next: one fix round per review for what is high or medium.
- P4d: Saving fix round from R9 — `crates/paper-app/src/{storage/,core/saving.rs,state.rs}`, the dialogs in `gallery/`, `docs/interface/saving.md` — implementer-high in a worktree — failures that are not saves say "could not save"; rename of a plane another window deleted fails silently; a damaged record's sentence promises too much; a dropped FIFO hangs the window; a failed background write is not retried — next: verify, merge.
- FX4: Flexible plane, correction and improvement round from R11 (request 48) — `crates/paper-flight/`, `docs/flight/` — implementer-high in a worktree — the coin measurement (probe, table, steps) corrected; the air sees a bending tab through an analytic hinge moment; a failed release balance is visible to the caller; one fold-up rule for stiff and bending flights — next: verify, merge, then tell the owner the measurement is ready.
- W4: The throw screen flies bending paper behind a switch, off at the start (request 48) — `crates/paper-app/src/throw_stage/`, its pictures and browser tests — implementer-high in a worktree, starts when the renewed pictures are committed — next: verify with pictures, merge.
- T4: Fold engine fix round from R8 — `crates/paper-fold/`, `crates/paper-app/src/fold_stage/{text.rs,shaping.rs}`, `gallery/mod.rs` (fold count) — implementer-high in a worktree, starts when J2 is committed and the pictures are renewed — the plane jumps when a slider reaches 180° (the app drops the hinge); the tests' layer check skips samples near another outline; the sliver rule must see guide lines; wording for mountain tucks — next: verify, merge.

## Done

- Up to 2026-12-10 morning, merged, details in the git log: research and planning docs, M0, M1 (fold core, flight core with `paper-cli`, renderer, app window), shader linting, corpus, app shell (S to S4), vortex lattice (B2), look (G), gallery (V), flight classes (D20, D21), preset corrections (P2), fold screen (D), flight fixes (B4, D22), throw screen (E2).
- 2026-12-10, earlier (details in the git log and the decisions named): preset trim (P3, D23 to D26), fold screen fixes (D2 to D4, D27, D40), flight work (B5, D28 to D30), throw screen (E3, E4), renderer fixes (G3, D31 to D35), fold engine and flight report fixes (A4, B6, D36), the random player (H2), shell fixes (S5), three model references (W1 to W3), the flexible plane's design (X1, D46 to D49), kit fixes (K1, D37), GPU error fixes (S6, D53).
- 2026-12-10: Tucks and reverse folds merged in the fold engine (T1, D43 to D45, `docs/folding/tucks-and-reverse-folds.md`): steps `Tuck` and `Reverse` (inside, outside), refusals `PassesThrough` and `NoSpine` with a place, 20,000 fuzzed programs; corpus plane Zip Dart (not tuned, tail-heavy). Left out: flaps with two spines, squash, sink, crimp; a reverse fold never opens in Shape.
- 2026-12-10: Saving and loading, part 1 merged (P4, D50 to D52, `docs/interface/saving.md`): the `.paperplane` file format, stores for native (XDG folder), browser (localStorage) and tests, the plane in work kept by itself, the shelf "My planes". Not reachable for a player until part 2. The random player times a frame by its thread's processor time, so a busy machine no longer fails the 1 s check.
- 2026-12-10: Lift jump fixed (B7, D55): the 30° rules of the lattice are a band of 20° to 40°, so the loads follow every shaping slider (largest step per degree 0.15 of a load's range, before 1.23); no preset's glide, class or trim changes. Open: `COVER` still switches where a wing closes on the keel (dart at 137°: lift −14 %).
- 2026-12-10: Folding docs up to date (DF): tucks and reverse folds in `docs/folding/model.md` (section 12, 8 equations, 9 figures, the Zip Dart worked through), the README corrected. Flexible plane, structure merged (FX1, `crates/paper-flight/src/flex/`): mesh and modes checked against beam formulas; glued layers are barely stiffer than loose ones (12.9 Hz against 12.5 Hz for the dart), the prototype's 16.7 Hz was an error of its ties.
- 2026-12-10: Saving and loading, part 2 merged (P4b): save entries in the menu and Ctrl+S, the plane's name in the top bar, the shelf "My planes" with rename, duplicate, delete and files, the plane in work back after a restart. Review R7 of part 1 done: nine findings on losing work (fix round P4c); no hostile file crashes or hangs the program. Flight docs corrected (DL): 14 places, numbers measured once; the speed (37 times real time) was measured on a busy machine and is measured again when it is free.
- 2026-12-10: Fold screen tools for tucks and reverse folds merged (T2, D56, D57): the list "What the line does" filled by the engine, a dashed preview for paper under paper, refusals at their place, the Zip Dart folded by hand in a test. Review R6 of the engine done: two defects (fix round T3). Flexible flight built (FX2); it bends too much (FX3).
- 2026-12-10: Session journal, part 1 merged (J1, D63 to D65, `docs/architecture/logging.md`): events, kept states and the input record; a 1041-frame session replays identically. Saving fixes merged (P4c): the nine findings of R7, each with a test; what two windows on one store are promised is written in D52; the random player reaches saving.
- 2026-12-10: Fold engine fixes merged (T3): a tuck next to a flat seam and an inside reverse fold beside other paper fold correctly; a fold opened almost flat no longer moves the whole plane; the layer check is independent code. Flexible plane fixes merged (FX3, D60 to D62): the 55° came from the air coupling; the dart's wings now turn 20° at 20 m/s; only The Basic folds up. The app still flies stiff.
- 2026-12-10: Renderer round merged (G4, D66, D67): square shadow texels in the hall, a plane's shadow softens with height up to 13 m, no dark wedge beside a pressed crease. Review R8 of the fold engine and fold screen tools done: the layer rules hold; findings go to T4 (report in the session's scratchpad, material in `target/r8-review/`).
- 2026-12-10: Session journal, part 2 merged (J2): the program writes its session log (on by default natively, in the tab in the browser), with `--journal-summary` and `--journal-pictures`; `docs/TRY-IT.md` says where it is. Requests 45 and 46 done.
- 2026-12-09: Interface design D18 (`docs/interface/`), M2 split into two steps in the roadmap.

## Next

Plan of 2026-12-10 (the owner left the order to Claude; requests 42 and 44 set what matters). Every merged part still gets a review and a fix round.

1. Request 47, in order: commit J2, renew the stored pictures, reviews R9 to R12 and T4, their fix rounds, tune the Zip Dart, a long hunt by the random player, a full Firefox run; then ntfy the owner, who tests.
2. Older reviews still owed: G3, P2, A4, E4, B6, D3.
3. After the owner's test: his findings first. Then a clearer preview of a reverse fold, `check_thickness` as written in its doc comment, the Zip Dart as a preset if it flies.
4. Flexible plane: whether the throw screen flies flexible (W4) is decided after the owner's test (request 47) and his measurement (a coin on a dart's wing, steps in `docs/flight/flexible-plane.md`). Then new trim (W5), `COVER` as a blend, camber of the paper.
6. Leftovers: fold screen (changing an earlier step's line, the stiffness check in the Shape step, the measure card and `hint_fits` into the kit), one engine call that shapes a packet once per slider frame (`paper-fold`, after T1), dark wedges beside pressed creases, roll-off of three presets (waits for the owner's trial and the flexible plane), `paper-geom` clean-up. Later: wind tunnel view, Steam, story mode.
- CI (`.github/workflows/ci.yml`) has never run: the repository has no GitHub remote yet.

## Open questions

- Browser tests in Firefox: `requestDevice` fails with "Not enough memory left" while a native test program of another agent is on the graphics card (measured 2026-12-10). Not a fault of the program; run the Firefox profile only while no agent runs render tests. Full run on 6308fa6 with the card free: 20 pass, 3 skipped, 1 fails (the lost-device test; cause found by R5, fix in S6).
- Hosting of the web build: decided later.
- Story mode (idea): guided folding of record planes with their history, then own designs. Sketched as M5 in `docs/ROADMAP.md`; not planned yet.
- A release on Steam if the result is good: kept open by the rules in `docs/architecture/README.md` (portable native code, store services at the edge, clean licences). Named plane designs by other people need a legal check before a commercial release. The Steamworks paperwork (agreement, 100 USD fee, bank, tax, identity) takes 15 to 30 days plus waiting periods of 3 and 2 weeks; the owner can start it early. Whether a free web version may exist next to a paid Steam version is a question for Steamworks support.
