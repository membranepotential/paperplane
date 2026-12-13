# Paperplane documentation

Paperplane is a paper airplane simulator. It starts in a gallery with eight preset planes and a blank A4 sheet. On the fold screen the step Fold folds the sheet step by step, tucks and reverse folds included, and the step Shape opens the wings and the keel and bends corners. On the throw screen a physics simulation flies the plane; with the switch "Paper bends" the paper gives way under the air, and a card reports the flight and names its cause. It runs as a native program and in the browser, also on a phone. Planes can be saved and opened again, and every session keeps a log of what the player did. How to start it and what to try: [TRY-IT.md](TRY-IT.md).

This folder describes the program as it is on `main`: why it is built the way it is and how each part works. What comes next is in [the plan from 2026-12-11](ROADMAP.md#the-plan-from-2026-12-11); history is in [archive/](archive/README.md).

## Start here

| Document | Read it for |
|---|---|
| [Design decisions](#design-decisions) | Every decision record, from [D1](architecture/README.md#d1-rust) to the last row of the table, each kept with the topic it shapes; some numbers were never used. A change that departs from a decision updates the decision in the same commit, with reasons. |
| [architecture/](architecture/README.md) | Language, renderer, crates, data flow, conventions, tests, web build. The session log: [design](architecture/logging.md), [where it is and how to read it](architecture/session-log.md). What the tests do not notice: [test quality](architecture/test-quality.md), a mutation testing run. |
| [folding/](folding/README.md) | The plane model: fold steps, rules, layers, thickness, creases, preset planes. How the engine computes it, with the mathematics: [folding/model.md](folding/model.md). Toda's Zero Fighter step by step: [folding/zero-fighter.md](folding/zero-fighter.md). |
| [flight/](flight/README.md) | The physics: mass, air forces, integration, validation. How the model computes a flight, with the mathematics, and what it leaves out: [flight/model.md](flight/model.md). Measurements on real paper, with the steps for the owner: [flight/measurements.md](flight/measurements.md). The planes for the generalisation test, what their sources expect of them, and their flights of 2026-12-12 (22 hits, 8 misses, 2 not decided of 32): [flight/corpus.md](flight/corpus.md). Why a blank sheet dives when the stiff model throws it, rears up when it bends, and why its bend is not seen: [flight/blank-sheet.md](flight/blank-sheet.md). |
| [rendering/](rendering/README.md) | The look and the renderer. How a frame is made, with the equations: [rendering/model.md](rendering/model.md). |
| [interface/](interface/README.md) | Screens, layout, colours, type, fold and throw gestures, wording. Saving, the plane files and the system's file dialog: [interface/saving.md](interface/saving.md). |
| [aesthetics/](aesthetics/README.md) | A proposal, not built: the hall as a cozy place and the program's sound, with renders of the hall as it is, as the base for the owner's target pictures. |
| [ROADMAP.md](ROADMAP.md) | The plan from 2026-12-11 in seven steps, and the rules of parallel work ([D16](ROADMAP.md#d16-contracts-first-and-one-owner-per-file)). |
| [REQUESTS.md](REQUESTS.md) | Every request and idea of the owner, with its state and where it is written down or built. |
| [WEAKNESSES.md](WEAKNESSES.md) | Every known weakness of the program, ranked by importance and by how feasible a fix is; the weaknesses that more work on the same approach will not remove; the next fix rounds. |
| [TRY-IT.md](TRY-IT.md) | How to start the program natively, in the browser and on a phone; what to try first; what is known to be weak. |
| [archive/](archive/README.md) | History: plans, designs and evaluations that no longer describe the program. |
| [research/](#research) | The facts the design rests on, with sources. |

Outside this folder: [STATUS.md](../STATUS.md) is the live dashboard of the work and holds the open questions.

Reading order for a first pass: this page, then [folding](folding/README.md), [flight](flight/README.md), [architecture](architecture/README.md), [ROADMAP.md](ROADMAP.md).

## How the parts connect

```text
research/ ──────▶ decisions in the topic folders ──────▶ ROADMAP.md ──────▶ STATUS.md
(facts, sources)  (what is built and why)                (the plan, rounds)    (what runs now)

folding/ ── PlaneGeometry ──▶ flight/ ── Trajectory ──▶ rendering/
    └────────── PlaneGeometry ─────────────────────────────▲
architecture/ defines the crates that hold each of them
```

## Design decisions

Each decision lives with the topic it shapes. The numbers are stable, so code comments and commit messages can cite them, for example "[D8](folding/README.md#d8-the-fold-operation-enforces-the-rules)".

| # | Decision | Home |
|---|---|---|
| [D1](architecture/README.md#d1-rust) | Rust | [architecture/](architecture/README.md) |
| [D2](architecture/README.md#d2-own-renderer-on-wgpu) | Own renderer on wgpu | [architecture/](architecture/README.md) |
| [D3](architecture/README.md#d3-no-physics-engine) | No physics engine | [architecture/](architecture/README.md) |
| [D4](architecture/README.md#d4-pure-core-and-thin-shell) | Pure core and thin shell | [architecture/](architecture/README.md) |
| [D5](folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) | Step-by-step folds with physical behaviour on top | [folding/](folding/README.md) |
| [D6](folding/README.md#d6-the-fold-program-is-the-only-stored-state) | The fold program is the only stored state | [folding/](folding/README.md) |
| [D7](folding/README.md#d7-fold-lines-are-defined-by-landmarks) | Fold lines are defined by landmarks | [folding/](folding/README.md) |
| [D8](folding/README.md#d8-the-fold-operation-enforces-the-rules) | The fold operation enforces the rules | [folding/](folding/README.md) |
| [D9](folding/README.md#d9-shaping-opens-folds-to-hinge-angles) | Shaping opens folds to hinge angles | [folding/](folding/README.md) |
| [D10](flight/README.md#d10-one-rigid-body-with-forces-per-strip) | One rigid body with forces per strip | [flight/](flight/README.md) |
| [D11](flight/README.md#d11-normal-force-with-a-moving-centre-of-pressure) | Normal force with a moving centre of pressure | [flight/](flight/README.md) |
| [D12](flight/README.md#d12-fixed-step-integration) | Fixed-step integration | [flight/](flight/README.md) |
| [D13](flight/README.md#d13-validation-before-tuning) | Validation before tuning | [flight/](flight/README.md) |
| [D14](rendering/README.md#d14-stylized-papercraft) | Stylized papercraft | [rendering/](rendering/README.md) |
| [D15](rendering/README.md#d15-forward-renderer-within-webgl2-limits) | Forward renderer within WebGL2 limits | [rendering/](rendering/README.md) |
| [D16](ROADMAP.md#d16-contracts-first-and-one-owner-per-file) | Contracts first and one owner per file | [ROADMAP.md](ROADMAP.md) |
| [D17](flight/README.md#d17-structural-stiffness-in-two-steps) | Structural stiffness in two steps (both are built) | [flight/](flight/README.md) |
| [D18](interface/README.md#d18-one-notebook-style-interface-for-all-screens) | One notebook-style interface for all screens | [interface/](interface/README.md) |
| [D19](folding/README.md#d19-mirrored-folds-are-defined-on-the-sheet) | Mirrored folds are defined on the sheet | [folding/](folding/README.md) |
| [D20](flight/README.md#d20-a-flight-report-from-the-trajectory-and-the-model) | A flight report from the trajectory and the model | [flight/](flight/README.md) |
| [D21](flight/README.md#d21-folded-up-in-the-air) | Folded up in the air (replaced by [D68](flight/model.md#d68-one-fold-up-rule-with-and-without-bending) on 2026-12-10) | [flight/](flight/README.md) |
| [D22](flight/README.md#d22-paper-that-goes-on-across-a-line-is-one-surface) | Paper that goes on across a line is one surface | [flight/](flight/README.md) |
| [D23](flight/README.md#d23-on-a-narrow-surface-the-centre-of-pressure-moves-back-later) | On a narrow surface the centre of pressure moves back later | [flight/](flight/README.md) |
| [D24](flight/README.md#d24-the-speeds-a-plane-takes-from-the-phugoid-with-drag) | The speeds a plane takes, from the phugoid with drag | [flight/](flight/README.md) |
| [D25](flight/README.md#d25-what-a-small-error-of-the-release-does) | What a small error of the release does | [flight/](flight/README.md) |
| [D26](flight/README.md#d26-the-report-names-the-cause) | The report names the cause | [flight/](flight/README.md) |
| [D27](folding/README.md#d27-what-the-fold-screen-decides-for-the-player) | What the fold screen decides for the player | [folding/](folding/README.md) |
| [D28](flight/README.md#d28-the-sideways-derivatives-checked-on-plain-wings) | The sideways derivatives, checked on plain wings | [flight/](flight/README.md) |
| [D29](flight/README.md#d29-narrow-wings-keep-their-lift-to-a-larger-angle-and-what-limits-the-glide) | Narrow wings keep their lift to a larger angle, and what limits the glide | [flight/](flight/README.md) |
| [D30](flight/README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) | A bent facet has one height, a turned frame, sides one paper thickness apart | [flight/](flight/README.md) |
| [D31](rendering/README.md#d31-a-flat-stack-stands-on-its-lowest-face) | A flat stack stands on its lowest face | [rendering/](rendering/README.md) |
| [D32](rendering/README.md#d32-panels-move-on-the-gpu) | Panels move on the GPU | [rendering/](rendering/README.md) |
| [D33](rendering/README.md#d33-soft-shadows-from-levels-of-the-shadow-map-without-noise) | Soft shadows from levels of the shadow map, without noise | [rendering/](rendering/README.md) |
| [D34](rendering/README.md#d34-gpu-errors-are-values) | GPU errors are values | [rendering/](rendering/README.md) |
| [D35](rendering/README.md#d35-low-quality-is-the-same-look) | Low quality is the same look | [rendering/](rendering/README.md) |
| [D36](flight/README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise) | The class reads the path, the verdict decides every tip, a speed tip keeps its promise | [flight/](flight/README.md) |
| [D37](interface/README.md#d37-a-floating-card-is-never-cut-the-sheet-makes-room) | A floating card is never cut; the sheet makes room | [interface/](interface/README.md) |
| [D40](folding/README.md#d40-a-plane-that-does-not-fold-says-so-first) | A plane that does not fold says so first | [folding/](folding/README.md) |
| [D43](folding/tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) | A tuck lands against the paper it hangs on | [folding/](folding/tucks-and-reverse-folds.md) |
| [D44](folding/tucks-and-reverse-folds.md#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways) | A reverse fold turns the two halves of a flap opposite ways | [folding/](folding/tucks-and-reverse-folds.md) |
| [D45](folding/tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows) | Tucks and reverse folds pair and open like folds where paper allows | [folding/](folding/tucks-and-reverse-folds.md) |
| [D46](flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) | The flexible plane is the rigid body plus a few shape coordinates | [flight/](flight/model.md) |
| [D47](flight/model.md#d47-the-structure-is-a-mesh-of-springs-that-is-solved-once-per-plane) | The structure is a mesh of springs that is solved once per plane | [flight/](flight/model.md) |
| [D48](flight/model.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice) | The air sees the bent plane through turned strips on the fixed lattice | [flight/](flight/model.md) |
| [D49](flight/model.md#d49-folded-up-is-a-state-that-the-bending-reaches) | Folded up is a state that the bending reaches | [flight/](flight/model.md) |
| [D50](interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program) | A plane file is a versioned envelope around the fold program | [interface/](interface/saving.md) |
| [D51](interface/saving.md#d51-a-saved-plane-is-an-id-in-a-small-store) | A saved plane is an id in a small store | [interface/](interface/saving.md) |
| [D52](interface/saving.md#d52-the-plane-in-work-is-kept-by-itself) | The plane in work is kept by itself | [interface/](interface/saving.md) |
| [D53](rendering/README.md#d53-the-window-holds-the-gpu-in-one-state) | The window holds the GPU in one state | [rendering/](rendering/README.md) |
| [D55](flight/README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way) | The parting angle is a band, and an end of the paper follows a steep edge part of the way | [flight/](flight/README.md) |
| [D56](interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills) | A fold line makes a fold, a tuck or a reverse fold, from a list the engine fills | [interface/](interface/README.md) |
| [D57](interface/README.md#d57-paper-that-goes-under-paper-is-previewed-as-a-dashed-outline-without-ghost) | Paper that goes under paper is previewed as a dashed outline, without ghost | [interface/](interface/README.md) |
| [D60](flight/model.md#d60-strips-do-not-pitch-with-the-bending) | Strips do not pitch with the bending | [flight/](flight/model.md) |
| [D61](flight/model.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load) | The flight starts in the shape that balances the release load | [flight/](flight/model.md) |
| [D62](flight/model.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement) | The crease stiffness stays at 0.015 N (the owner's measurement did not change it, [D85](flight/measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper)) | [flight/](flight/model.md) |
| [D63](architecture/logging.md#d63-one-journal-per-session-in-three-layers) | One journal per session in three layers | [architecture/](architecture/logging.md) |
| [D64](architecture/logging.md#d64-the-input-record-holds-every-call-into-the-core) | The input record holds every call into the core | [architecture/](architecture/logging.md) |
| [D65](architecture/logging.md#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself) | The journal stays on the machine and cleans up after itself | [architecture/](architecture/logging.md) |
| [D66](rendering/README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face) | The shade inside a fold lies where its flap hangs over the face | [rendering/](rendering/README.md) |
| [D67](rendering/README.md#d67-the-halls-shadow-map-lies-on-the-floor) | The hall's shadow map lies on the floor | [rendering/](rendering/README.md) |
| [D68](flight/model.md#d68-one-fold-up-rule-with-and-without-bending) | One fold-up rule with and without bending | [flight/](flight/model.md) |
| [D69](flight/model.md#d69-the-air-does-not-see-bending-inside-a-chord) | The air does not see bending inside a chord | [flight/](flight/model.md) |
| [D70](flight/model.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated) | The flight keeps the 12 mm mesh, with its offset stated | [flight/](flight/model.md) |
| [D71](folding/README.md#d71-a-fold-line-keeps-a-hundredth-of-a-millimetre-from-guide-lines) | A fold line keeps a hundredth of a millimetre from guide lines | [folding/](folding/README.md) |
| [D73](interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending) | A switch "Paper bends", off at the start, flies the same throw stiff or bending | [interface/](interface/README.md) |
| [D75](rendering/README.md#d75-the-planes-shadow-map-moves-with-the-plane) | The plane's shadow map moves with the plane | [rendering/](rendering/README.md) |
| [D76](rendering/README.md#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own) | What a turning fold changes lies in a vertex buffer of its own | [rendering/](rendering/README.md) |
| [D77](interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at) | The mark "can fold up" is the slowest speed a test throw folds up at | [interface/](interface/README.md) |
| [D78](architecture/logging.md#d78-no-file-of-a-session-holds-the-home-folder) | No file of a session holds the home folder | [architecture/](architecture/logging.md) |
| [D80](interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps) | What the scan shows moves nothing, and the random player's frames last as long as their steps | [interface/](interface/README.md) |
| [D81](architecture/logging.md#d81-the-browser-keeps-its-event-log-in-pieces) | The browser keeps its event log in pieces | [architecture/](architecture/logging.md) |
| [D82](rendering/README.md#d82-the-paper-tests-its-shadow-across-its-stack-and-off-it-by-the-levels-texels) | The paper tests its shadow across its stack and off it by the level's texels | [rendering/](rendering/README.md) |
| [D83](rendering/README.md#d83-the-planes-shadow-is-checked-against-rays-cast-on-the-cpu) | The plane's shadow is checked against rays cast on the CPU | [rendering/](rendering/README.md) |
| [D84](flight/measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places) | The coin test holds the keel between two books and loads two places | [flight/](flight/measurements.md) |
| [D85](flight/measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper) | The readings of 2026-12-11 change neither the crease stiffness nor the paper | [flight/](flight/measurements.md) |
| [D86](interface/README.md#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown) | A plane's page has one main action, and its step tabs open the plane shown | [interface/](interface/README.md) |
| [D87](interface/saving.md#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept) | Saving asks for a name, and quitting says what is kept | [interface/](interface/saving.md) |
| [D88](interface/README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view) | The fold tools are free buttons at the top of the view | [interface/](interface/README.md) |
| [D89](interface/README.md#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there) | Tucks and reverse folds are reached from a button that is always there | [interface/](interface/README.md) |
| [D90](interface/README.md#d90-throw-again-puts-the-plane-back-into-the-hand-repeat-the-throw-throws-it-once-more-and-the-timeline-stays) | "Throw again" puts the plane back into the hand, "Repeat the throw" throws it once more, and the timeline stays | [interface/](interface/README.md) |
| [D91](interface/README.md#d91-the-throw-screen-turns-and-zooms-its-own-view-the-right-button-in-every-phase) | The throw screen turns and zooms its own view, the right button in every phase | [interface/](interface/README.md) |
| [D92](interface/README.md#d92-nothing-moves-under-the-pointer) | Nothing moves under the pointer | [interface/](interface/README.md) |
| [D93](flight/README.md#d93-one-hall-for-the-flight-and-the-picture) | One hall for the flight and the picture | [flight/](flight/README.md) |
| [D94](rendering/README.md#d94-a-panel-rests-on-the-paper-under-it) | A panel rests on the paper under it | [rendering/](rendering/README.md) |
| [D102](rendering/README.md#d102-stacks-hang-on-each-other-at-their-creases) | Stacks hang on each other at their creases | [rendering/](rendering/README.md) |
| [D103](flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) | The air pushes a turning plate sideways (the added-mass force of Li and others) | [flight/](flight/README.md) |
| [D104](flight/model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) | Built in part: the air's loads on the bending shapes are renewed every step ([D48](flight/model.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice)); the 8 mm mesh is withdrawn ([D70](flight/model.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)) | [flight/](flight/model.md) |
| [D105](flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) | The mesh solved with exact angles is the reference for bending (built as code for tests; no flight uses it) | [flight/](flight/model.md) |
| [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) | How paper bends inside a part is not chosen yet | [flight/](flight/next-model.md) |
| [D107](flight/model.md#d107-the-air-still-does-not-see-bending-inside-a-chord) | The air still does not see bending inside a chord | [flight/](flight/model.md) |
| [D108](folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each) | A fold line is fixed by two alignments of one equation each (the fold screen offers it as "Align", [D112](interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)) | [folding/](folding/aligned-lines.md) |
| [D109](folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) | The squash fold is two steps that the engine has (the fold screen offers it in "Other folds", [D113](interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)) | [folding/](folding/fold-moves.md) |
| [D110](folding/tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) | The tip of a reverse fold opens at one place between its layers | [folding/](folding/tucks-and-reverse-folds.md) |
| [D111](interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) | Below the smallest size one message replaces the screens, and changes nothing | [interface/](interface/README.md) |
| [D112](interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments) | One tool "Align" makes every other fold line from two alignments | [interface/](interface/README.md) |
| [D113](interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which) | The squash fold is a move of the list, and a tip that opens at several folds asks which | [interface/](interface/README.md) |
| [D114](interface/README.md#d114-a-bend-line-is-marked-on-the-shaped-plane) | A bend line is marked on the shaped plane | [interface/](interface/README.md) |
| [D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does) | Not built: arrows for weight, lift and drag show why the plane flies as it does | [interface/](interface/README.md) |
| [D116](interface/README.md#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats) | No bar at the bottom; the hint stands under the tools and the timeline floats | [interface/](interface/README.md) |
| [D117](interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view) | A press on the plane throws and a press beside it turns the view | [interface/](interface/README.md) |
| [D118](interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw) | An arrow at the plane sets the throw | [interface/](interface/README.md) |
| [D119](interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight) | Shift and a drag sideways scrub the flight | [interface/](interface/README.md) |
| [D120](interface/README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs) | "Other folds" opens without a line and says what each fold needs | [interface/](interface/README.md) |
| [D121](interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it) | A point dragged onto an edge or a crease lands on it | [interface/](interface/README.md) |
| [D127](interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog) | Natively a plane file goes through the system's file dialog | [interface/](interface/saving.md) |
| [D128](interface/README.md#d128-a-dot-by-each-fold-and-bend-of-the-shaped-plane-sets-its-angle) | A dot by each fold and bend of the shaped plane sets its angle | [interface/](interface/README.md) |
| [D130](folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps) | A program stores moves and derives its steps (a design, not built; step [B2](ROADMAP.md#step-b2) builds it) | [folding/](folding/README.md) |
| [D131](architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch) | Experiments live in paper-lab or on a branch | [architecture/](architecture/README.md) |
| [D132](interface/fold-gesture.md#d132-a-drag-lays-paper-on-a-target-and-two-taps-draw-a-line) | A drag lays paper on a target and two taps draw a line (a design, not built; step [B3](ROADMAP.md#step-b3) builds it) | [interface/](interface/README.md) |
| [D133](architecture/threads.md#d133-the-flight-runs-on-its-own-thread-and-talks-to-the-screen-by-messages) | The flight runs on its own thread and talks to the screen by messages (a design, not built; step [Q4](ROADMAP.md#step-q4) builds it) | [architecture/](architecture/README.md) |

Numbers without a row: D95 to D101 belong to a first design of the next flight model that was given up; they are in [the archive](archive/next-model-first-design-2026-12-11.md) as history. Never used: D38, D39, D41, D42, D54, D58, D59, D72, D74, D79 and D122 to D126. D129 is unused. The next free number is D134.

## How to find things

Four lists hold what is known and wanted. Each row has a number that never changes and an anchor, and every page names a row by that number with a link to it.

| What | Written as | Where the row is | Anchor |
|---|---|---|---|
| A design decision | `D23` | Under its heading on the page of its topic; the table under [Design decisions](#design-decisions) lists all | The heading's |
| A request, an idea or a rule of the owner | `request 173` | [REQUESTS.md](REQUESTS.md), in the order they came | `#r173` |
| A known weakness | `weakness 13` | [WEAKNESSES.md](WEAKNESSES.md), ranked | `#w13` |
| A step of the plan | `step B3` | [ROADMAP.md, the order](ROADMAP.md#the-order-from-here) | `#step-b3` |

- **From a step to what it serves:** the step's row in the order names its requests and weaknesses.
- **From a request to its plan:** the state of a row that is not finished names its step.
- **Everything about one row:** search `docs/` for its anchor, for example `grep -rn "#r173" docs`, or for a decision `grep -rn "\bD23\b" docs crates`.
- **All rows of one kind:** `grep -n "| Planned" docs/REQUESTS.md`; `grep -n "step-b3" docs/REQUESTS.md`.
- **Adding a row or a reference costs one command:** write the row with its bare number, write references in the forms above, then run `tools/link-ids`. It gives new rows their anchors and turns every reference into a link; `tools/link-ids --check` says whether a page is out of step. `jumanji check docs` then proves that every link resolves.

Requests are written "[request 173](REQUESTS.md#r173)" and not "R173", because many pages name reviews R13 to R38. The archive is history and keeps its text as it was written.

## Topics

| Folder | Topic | Decisions | Crates |
|---|---|---|---|
| [architecture/](architecture/README.md) | Stack, crates, data flow, conventions, tests, web | [D1](architecture/README.md#d1-rust) to [D4](architecture/README.md#d4-pure-core-and-thin-shell), [D63](architecture/logging.md#d63-one-journal-per-session-in-three-layers) to [D65](architecture/logging.md#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself), [D78](architecture/logging.md#d78-no-file-of-a-session-holds-the-home-folder), [D81](architecture/logging.md#d81-the-browser-keeps-its-event-log-in-pieces), [D131](architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch) | all |
| [folding/](folding/README.md) | Fold program, packet, fold rules, shaping, thickness, crease springs, presets | [D5](folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) to [D9](folding/README.md#d9-shaping-opens-folds-to-hinge-angles), [D19](folding/README.md#d19-mirrored-folds-are-defined-on-the-sheet), [D27](folding/README.md#d27-what-the-fold-screen-decides-for-the-player), [D40](folding/README.md#d40-a-plane-that-does-not-fold-says-so-first), [D43](folding/tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) to [D45](folding/tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows), [D71](folding/README.md#d71-a-fold-line-keeps-a-hundredth-of-a-millimetre-from-guide-lines), [D108](folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each) to [D110](folding/tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) | `paper-geom`, `paper-fold` |
| [flight/](flight/README.md) | Mass properties, force model, structural stiffness, integrator, throw and landing, validation | [D10](flight/README.md#d10-one-rigid-body-with-forces-per-strip) to [D13](flight/README.md#d13-validation-before-tuning), [D17](flight/README.md#d17-structural-stiffness-in-two-steps), [D20](flight/README.md#d20-a-flight-report-from-the-trajectory-and-the-model) to [D26](flight/README.md#d26-the-report-names-the-cause), [D28](flight/README.md#d28-the-sideways-derivatives-checked-on-plain-wings) to [D30](flight/README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart), [D36](flight/README.md#d36-the-class-reads-the-path-the-verdict-decides-every-tip-a-speed-tip-keeps-its-promise), [D46](flight/model.md#d46-the-flexible-plane-is-the-rigid-body-plus-a-few-shape-coordinates) to [D49](flight/model.md#d49-folded-up-is-a-state-that-the-bending-reaches), [D55](flight/README.md#d55-the-parting-angle-is-a-band-and-an-end-of-the-paper-follows-a-steep-edge-part-of-the-way), [D60](flight/model.md#d60-strips-do-not-pitch-with-the-bending) to [D62](flight/model.md#d62-the-crease-stiffness-stays-at-0015-n-until-the-owners-measurement), [D68](flight/model.md#d68-one-fold-up-rule-with-and-without-bending) to [D70](flight/model.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated), [D84](flight/measurements.md#d84-the-coin-test-holds-the-keel-between-two-books-and-loads-two-places), [D85](flight/measurements.md#d85-the-readings-of-2026-12-11-change-neither-the-crease-stiffness-nor-the-paper), [D93](flight/README.md#d93-one-hall-for-the-flight-and-the-picture), [D103](flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others), [D104](flight/model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm) (in part), [D105](flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending) (test code), [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) (design) | `paper-flight`, `paper-cli` |
| [rendering/](rendering/README.md) | Look, render passes, paper mesh and shader, cameras | [D14](rendering/README.md#d14-stylized-papercraft), [D15](rendering/README.md#d15-forward-renderer-within-webgl2-limits), [D31](rendering/README.md#d31-a-flat-stack-stands-on-its-lowest-face) to [D35](rendering/README.md#d35-low-quality-is-the-same-look), [D53](rendering/README.md#d53-the-window-holds-the-gpu-in-one-state), [D66](rendering/README.md#d66-the-shade-inside-a-fold-lies-where-its-flap-hangs-over-the-face), [D67](rendering/README.md#d67-the-halls-shadow-map-lies-on-the-floor), [D75](rendering/README.md#d75-the-planes-shadow-map-moves-with-the-plane), [D76](rendering/README.md#d76-what-a-turning-fold-changes-lies-in-a-vertex-buffer-of-its-own), [D82](rendering/README.md#d82-the-paper-tests-its-shadow-across-its-stack-and-off-it-by-the-levels-texels), [D83](rendering/README.md#d83-the-planes-shadow-is-checked-against-rays-cast-on-the-cpu), [D94](rendering/README.md#d94-a-panel-rests-on-the-paper-under-it), [D102](rendering/README.md#d102-stacks-hang-on-each-other-at-their-creases) | `paper-render`, `paper-app` |
| [interface/](interface/README.md) | Steps, layout, the three drawings, colour, type, gestures, wording | [D18](interface/README.md#d18-one-notebook-style-interface-for-all-screens), [D37](interface/README.md#d37-a-floating-card-is-never-cut-the-sheet-makes-room), [D50](interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program) to [D52](interface/saving.md#d52-the-plane-in-work-is-kept-by-itself), [D56](interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills), [D57](interface/README.md#d57-paper-that-goes-under-paper-is-previewed-as-a-dashed-outline-without-ghost), [D73](interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending), [D77](interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at), [D80](interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps), [D86](interface/README.md#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown) to [D92](interface/README.md#d92-nothing-moves-under-the-pointer), [D111](interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) to [D116](interface/README.md#d116-no-bar-at-the-bottom-the-hint-stands-under-the-tools-and-the-timeline-floats), [D120](interface/README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs), [D121](interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it), [D127](interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog), [D128](interface/README.md#d128-a-dot-by-each-fold-and-bend-of-the-shaped-plane-sets-its-angle) | `paper-app` |

## Research

Cite these notes from the topic pages. Do not argue against them without new evidence.

| Note | Covers |
|---|---|
| [01: records](research/01-records.md) | The full history of the distance and time-aloft records from 1975 to 2026: every record with place, thrower, designer and plane, the record planes, the Guinness rules and how they changed, the people and their methods, other record categories, and numbers that check the flight model. |
| [02: aerodynamics](research/02-aerodynamics.md) | Flow regime, why a flat sheet flies stably, the force model of Li et al., finite and swept wings. |
| [03: folding](research/03-folding.md) | Flat-fold theorems, simple folds, fold axioms, the FOLD format, spring simulation of folding, crease stiffness. |
| [04: paper](research/04-paper.md) | Sizes, thickness, mass. |
| [05: technology](research/05-technology.md) | wgpu and egui versions, the local toolchain, WebGPU browser support. |
| [06: aerodynamic data](research/06-aerodynamic-data.md) | Measured lift, drag and stall data for thin plates at paper plane Reynolds numbers, checks of three formulas, vortex lift, elevator, unsteady effects. Ends with proposed changes to the force model. |
| [07: paper structure](research/07-paper-structure.md) | Stiffness of copy paper along and across the grain, stacked layers, creases, buckling, simulation methods for a flexible plane. Ends with proposed changes to [D17](flight/README.md#d17-structural-stiffness-in-two-steps). |
| [08: planes and throws](research/08-planes-and-throws.md) | Fold sequences of classic and record planes, which fold operations they need, throw speeds and angles, the Guinness rules, trimming advice. |
| [09: prior art](research/09-prior-art.md) | Existing paper plane simulators and build-then-fly games, glider design research, folding software, paper rendering. Ends with a table of ideas. |
| [10: Steam release](research/10-steam-release.md) | What a release on Steam takes: steps, cost and waiting times, technical requirements per operating system, Rust bindings for Steamworks, Steam Deck, sound and gamepad libraries, a web build next to a Steam build, questions for a lawyer. Ends with a table of proposed changes. |
| [11: Flow solvers](research/11-flow-solvers.md) | Whether a mesh with a solver for the air would be a better flight model: grid and particle solvers, vortex methods with a free wake, tables per plane, what X-Plane and other flight simulators do, and what a prototype measured (`tools/flow-proto/`). Ends with a recommendation and a table of proposed changes. |
| [12: to fetch](research/12-to-fetch.md) | Books, papers and rule sets that the research could not read online, most valuable first, with verified bibliographic data and the open item each one closes: a list for the library. |
| [13: paper stiffness](research/13-paper-stiffness.md) | The bending stiffness `D` of 80 g/m² copy paper along and across the fibres from data sheets, Taber limits and tensile moduli, a check of the conversion from bending resistance, which way the fibres run in A4, humidity and brand, crease stiffness and rest angle, coin friction. Checks the owner's measurement of 2026-12-11; ends with a list to fetch. |
| [14: dart aerodynamics](research/14-dart-aerodynamics.md) | Six papers the owner fetched: the classic dart in a water tunnel and in LES (Schlüter), the open and closed keel (Chang et al.), ground effect from lifting-line theory (Phillips and Hunsaker), thin plates of `AR` 1 to 3 (Liu and Hsiao), and two of little use. Lift, drag, stall and ground-effect numbers beside the model's, and what they mean for it. |
| [15: books](research/15-books.md) | Six paper airplane books read on 2026-12-11 (Collins, Toda and Dewar, Dewar, Ita, Ita and Frasco, Smith): Suzanne's full fold, tape and dihedral scheme from Collins' own book compared with page 08 and the preset, the fold sequence of Toda's Zero Fighter (29.2 s record), designs worth a preset, advice on keel, dihedral, trim, throw and paper across the books. Ends with proposed changes and corrections to pages 01, 08 and 12. |
| [16: flight modes](research/16-flight-modes.md) | Li, Goodwill, Wang and Ristroph (2022) read in full, with their SIAM News article: the flight mode of a plate against the place of its centre of mass (flutter, bounding, glide, dive) in numbers, their measured centre of pressure and their whole model beside ours term by term, the model's own map on the same plate, why a flat A4 sheet tumbles in the model, a fold-over test for the owner, and a list to fetch. |
| [17: camera](research/17-camera.md) | Keren, "Scroll Back" (2015), read in full: why a camera looks hectic (the background's motion changes), the techniques that keep it still (window, snap, region, zoom to fit), the follow camera of the throw screen in those terms, and what the camera round should try and measure |
| [18: flow simulation](research/18-flow-simulation.md) | Experiment E1 (2026-12-11) and its review R27: a plate section falling in a viscous flow (`tools/flow-sim/`), against three measured plates of Andersen and others, a stiff and a bending A4 section dropped and thrown, beside the fast model. Two plates hold, three checks fail; what survives for the flight model (a gap in the moment; a thrown flat sheet cannot keep its shape), the repairs and the runs that need a rented machine. No number of it is used in the flight model. |
| [19: flight code structure](research/19-flight-code-structure.md) | How nine flight simulation codes and two textbooks split state, derivative, forces, integrator and analyses (read 2026-12-12), and `paper-flight` held against that split: the force on the plane is summed in four places, the integrator and the build-once model fit. Marks its own conclusion, and lists what could not be verified. |
| [20: flight profile](research/20-flight-profile.md) | Where the flight's time goes (measured 2026-12-13 on the owner's machine, nothing changed): a stiff flight step costs 10 to 11 µs, a bending or watched one 30 to 48 µs; one dense solve per lattice takes 19 to 27 % of those; the bending model's build wastes time in two stop tests. The candidates ranked by gain for the effort, what a pool of threads would save, and the sizes that would cross between threads. Marks its own conclusions, and lists what could not be measured. |

## Conventions for this folder

- One folder per topic, with a `README.md` as its entry page. A topic that grows gets more files in its folder, listed in its `README.md`.
- Each topic page starts with a summary, the list of its decisions, and links to related pages and research.
- A new decision gets the next free number and a row in the table above; the line under the table names the next free number and is raised with it.
- A reference to a decision, a request, a weakness or a step is a link to its row ([How to find things](#how-to-find-things)); `tools/link-ids` writes the links.
- Links point to the heading they mean, not only to the page.
- **Every page describes the program as it is on `main`.** A change to the program changes its pages in the same commit. What runs now or comes next is in [STATUS.md](../STATUS.md) and [ROADMAP.md](ROADMAP.md), not in a topic page.
- **A design that is not built says so in its first lines:** the date, that it is not built, and which step of the roadmap builds it. When a part of it is built, that part's text moves into the page that describes the program, in the same commit, and the design keeps one line with a link. When all of it is built or given up, the design page moves to [archive/](archive/README.md).
- **A decision that no longer holds keeps its number and its heading**, with one line under it: the date and the decision that replaced it. Its long text moves to the archive if it would mislead a reader.
- **History lives in [archive/](archive/README.md):** finished plans, designs that were built, evaluations that a later measurement replaced. Each archived page starts with a line that says when it was written and where the current text is. A page outside the archive links into it only as history.
- **Research pages are dated notes on sources.** A sentence in one that says what our program does carries its date, and is corrected in place when the program changes.
