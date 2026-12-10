# Status

## Goal

Paperplane: a paper airplane simulator with two stages: fold a sheet step by step, then throw it in a physics simulation. Rust, own wgpu renderer. Plan in `docs/`, start at `docs/README.md`.

Target state (set 2026-12-09): a well-tested app the user can try as a native program and in the browser, with most bugs already caught in testing, a good look and a polished interface. The work runs autonomously with parallel subagents; the user gets regular updates. It must be functional, pretty and fun to use.

## Now

- A5: Mirrored pair that ends 0.011 mm off symmetric — `crates/paper-fold/src/`, `crates/paper-fold/tests/` — the A4 implementer, resumed in its worktree — when the partner's line snaps onto a corner the first fold just made, `symmetry()` says symmetric but the next mirrored fold is refused (`PacketNotSymmetric`) — next: verify, merge.
- Review of the fold screen — read-only reviewer — `crates/paper-app/src/fold_stage/` since `7d341c7` (D2, the bench on the renderer's pile heights) — running — next: a fix round.
- Review of the shell and gallery — read-only reviewer — `crates/paper-app/src/` outside `fold_stage/` and `throw_stage/` since `5c47395` (S4, E3) — running — next: a fix round, with the shell's reactions to GPU errors.
- H2: Bug hunt by random play — implementer in a worktree — a new test module in `crates/paper-app/` that plays seeded random sequences of player actions through the headless runner and checks invariants after every frame; it reports defects, it does not fix them — running — next: fix rounds per area.

## Done

- 2026-12-09: Earlier today, all merged and reviewed: research and planning docs, M0 foundation, M1 (fold core, flight core with `paper-cli`, renderer with app window), research notes 06 to 09, the corpus flight test with crooked releases. Details: `git log` and `docs/ROADMAP.md`.
- 2026-12-09: Merged and reviewed, details in the git log: shader linting (L), fold program corpus (P), app shell (S), force model revision with the vortex lattice (B2), research note 10 on Steam, fold core follow-up (A2) and both engine reviews.
- 2026-12-09: Merged, details in the git log: look (G) and renderer fixes (G2), shell follow-up (S2) and wiring (S3), stiffness check (H), flight fixes (B3), throw screen (E).
- 2026-12-10: Merged, details in the git log: fold core fixes (A3), plane gallery (V), flight classes (F, D20, D21), preset corrections (P2), fold screen (D), flight fixes round two (B4, D22), throw screen follow-up (E2), shell and gallery fixes (S4); reviews by experiment of the app, the fold screen and the renderer, each followed by a fix round.
- 2026-12-10: Preset trim merged (P3, D23 to D26): the flight model held the centre of pressure of narrow surfaces up to 0.2 chords too far back, which kept every preset at 1° to 5° angle of attack whatever was bent; with it fixed (three NACA and NASA plate measurements) the presets take a trim, glide at 3 to 7 m/s and fly 2 to 3.4 s from a firm throw. The speed band comes from the plane's own pitch swing; the yaw verdict also flies a throw released 3° off; a report names the cause, not the wall. Open: glide ratios are low, The Stable and The Basic still roll off, the classic dart reads nose-heavy.
- 2026-12-10: Fold screen fixes merged (D2, D27): tests fold all eight presets by hand through the screen (points at a typed measure along an edge, one flap inside a stack from a list, "Turn over", an edge under another); the plane stands upright in Shape whatever the slider order; an edit of the steps keeps the angles and bends that still mean the same paper and says what it removed; keys belong to an open question; no engine calls in a frame in which nothing changed (The Champ at rest 2.3 to 0.6 ms); every control fits a finger on three phone sizes. Open: an earlier step's line cannot be changed; the measure card covers much of a small view; dragging a hinge slider of The Champ costs 10 ms.
- 2026-12-10: Flight work merged (B5, D28 to D30): sideways derivatives checked on plain wings against five sources (the dihedral effect is right within 5 %); narrow wings keep their lift to a larger angle (aspect ratio 1 reaches 1.19 at 32°, measured 1.2 to 1.26); the classic dart has a wedge bend of 6° (2.1 mm up), is balanced and glides at 6.9 m/s; a facet cut by a bend has one height (no 1.6 mm step). Open, with the cause known: The Stable's keel pushes sideways 35 mm ahead of the centre of mass, so a release error doubles in 0.14 s; no source says what keeps the real plane straight. Glide ratios stay at 2.5 to 4: a flat plate has no suction at its leading edge.
- 2026-12-10: Throw screen and shell leftovers merged (E3): a phone held sideways gets a wide hall with the panels as a sheet from the top bar; exact values can be typed; the plane is made ready to fly 0.3 s after the player's last action, so the click on Throw costs 0.3 to 3.5 ms instead of up to 270 ms; a throw by aim and hold gets a small hand error; the gallery asks before it replaces a changed plane; a software adapter gets the cheaper quality. New browser tests throw by mouse and finger; they found that no throw by aim and hold worked in any browser (the canvas never told egui that it had the focus): fixed.
- 2026-12-10: Renderer fixes merged (G3, D31 to D35): a folded packet lies on the mat with its marks on the paper; panels move on the GPU (a frame of The Champ's turning fold 21 ms → 1 ms, its hinge slider 10 ms → 0.7 ms); GPU errors come back as values (the shell still panics on them: reactions to be written); the image tests catch all 30 deliberate shading faults; clean floor shadow, thinner haze, lighter undersides; Low quality is the same look at about half the cost.
- 2026-12-10: Fold engine fixes merged (A4) from its review: one rule on the sheet decides whether a mirrored fold needs a partner (a lone fold was reported as a pair); a program reads back from its file as itself (`Angle` keeps degrees); tests for the one-height rule and for pairs (1000 random sequences); `packet_symmetry` compares a corner of each facet too.
- 2026-12-10: Throw screen fixes merged (E4) from its review: every repeat by aim and hold throws the aim the player set (the hand error no longer adds up); the thrown direction stays inside the ranges of the exact fields; the direction error is one total error of the documented size; a typed "nan" leaves a field as it was; "Throw" during a flight ends it into the record; a throw too hard for the plane says so, shows no distance and time, and the gauge marks the speed where the paper can fold up.
- 2026-12-10: Flight report fixes merged (B6, D36) from its review: a dive is read off the path alone (ends steeper than 30° and the air carried less than half the weight, or steeper than 60°), so the class no longer flips at the edge of the speed range (the classic dart at 9 to 15 m/s glides 11 to 17 m); the balance verdict decides every tip (0 contradictions in 5280 throws); a speed tip only where the plane's numbers carry the named speed further; a plane without lift gets finite numbers; the energy guard acts in 3 of 264 corpus flights.
- 2026-12-09: Interface design D18 (`docs/interface/`), M2 split into two steps in the roadmap.

## Next

Order set by the owner on 2026-12-09: depth before features. Every merged part gets a review and a fix round before new scope starts.

1. Merge what runs (A5, the two app reviews, the bug hunt H2), then a fix round per area from their findings.
2. Reviews still owed for merged work: the renderer fixes (G3), the presets against their sources (P2), the fix rounds A4, E4, B6. A full Firefox browser run while no agent tests.
3. Leftovers with a known owner area: the shell's reactions to GPU errors (now it panics), fold screen (changing an earlier step's line, saving, "turned over" in the steps list, the stiffness check in the Shape step), dark wedges beside pressed creases, roll-off of The Stable, The Basic and the Heavy-Nosed Plane.
4. Bug hunts on the whole program: random play through the headless runner, all presets in all browser profiles, a phone pass.
5. The owner tries it: `docs/TRY-IT.md`.
6. Later: Steam items, `paper-geom` clean-up (panicking constructors, three tolerances, `Split` public fields), story mode after the sandbox is tested.
- CI (`.github/workflows/ci.yml`) has never run: the repository has no GitHub remote yet.

## Open questions

- Browser tests in Firefox: `requestDevice` fails with "Not enough memory left" while a native test program of another agent is on the graphics card (bare probe page, 2026-12-10: 4 of 13 runs fail then, 0 of 11 with the card free). Not a fault of the program. Run the Firefox profile only while no agent runs render tests; a full clean run on the current tree is still owed.
- Hosting of the web build: decided later.
- Story mode (idea): guided folding of record planes with their history, then own designs. Sketched as M5 in `docs/ROADMAP.md`; not planned yet.
- A release on Steam if the result is good: kept open by the rules in `docs/architecture/README.md` (portable native code, store services at the edge, clean licences). Named plane designs by other people need a legal check before a commercial release. The Steamworks paperwork (agreement, 100 USD fee, bank, tax, identity) takes 15 to 30 days plus waiting periods of 3 and 2 weeks; the owner can start it early. Whether a free web version may exist next to a paid Steam version is a question for Steamworks support.
