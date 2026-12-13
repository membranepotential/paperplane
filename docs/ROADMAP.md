# Roadmap and build plan

This page holds the plan: [the plan from 2026-12-11](#the-plan-from-2026-12-11), in eight steps with the order of the work, and the rules by which parallel subagents build it ([D16](#d16-contracts-first-and-one-owner-per-file)). A **round** is one task for one agent, with the paths it owns.

Decisions on this page:

- [D16: Contracts first and one owner per file](#d16-contracts-first-and-one-owner-per-file)

Related: the crates named here are defined in [architecture, D4](architecture/README.md#d4-pure-core-and-thin-shell). The live state of the work is in [STATUS.md](../STATUS.md). The first plan, milestones M0 to M4, is history: [archive](archive/roadmap-milestones-2026-12-09.md).
Back to the [docs index](README.md).

## D16: Contracts first and one owner per file

1. **Contracts first.** Before a parallel wave starts, the main session writes the public types and function signatures of every crate involved, with `todo!()` bodies, and commits them. Agents implement behind these signatures. An agent that needs a contract changed stops and reports; it does not change it.
2. **One owner per file.** Each round owns a set of paths. No two running agents own the same path. Shared files belong to the main session: `Cargo.toml` of the workspace, `STATUS.md`, `docs/REQUESTS.md` and the `CLAUDE.md` files.
3. **Isolation.** Each agent works in its own git worktree on its own branch. The main session merges.
4. **Acceptance by test.** Every round has acceptance criteria that a command can check. "Done" means these commands pass.
5. **Reports are claims.** Until 2026-12-11 the main session ran the acceptance commands after each report and started a review agent on every diff. This no longer holds since 2026-12-11 ([request 73](REQUESTS.md#r73)). The rule now: an agent runs `tools/check --changed`; the main session merges the branches that have reported as one **bundle** and runs all checks of `tools/check` once on it; a failed check is run alone per branch to find the cause. One review per bundle, for what a player sees and for what changes physics or saving; a refactoring that proves unchanged results (a byte-identical dump, unchanged pictures) gets none.
6. **Registered work.** Each round gets a line in `STATUS.md` before its agent starts and moves to `Done` when merged.

How a brief for an agent looks, and how a bundle is merged: the project skill `agent-round` (`.claude/skills/agent-round/SKILL.md`).

### Agents

| Work | Agent |
|---|---|
| Rounds with design choices: fold core, force model, renderer | `implementer-high` |
| Clearly specified rounds: geometry helpers, command-line tool, preset files | `implementer` |
| Review of each bundle | `code-reviewer-high`, with this plan and the matching doc as the spec |
| Research, such as finding the fold sequences of the record planes | general-purpose agent on Sonnet |

## The plan from 2026-12-11

This is the plan. It replaces the milestones of the first plan, which are [in the archive](archive/roadmap-milestones-2026-12-09.md); every item of them that is not built and still wanted is in a step below or under [Later](#later-wanted-but-in-no-step-yet). The owner set the aims on 2026-12-11 ([request 122](REQUESTS.md#r122)) and left the order to Claude. The plan was revised on the evening of the same day ([request 135](REQUESTS.md#r135)), after his requests [123](REQUESTS.md#r123) to [134](REQUESTS.md#r134), and its order again on the evening of 2026-12-12 ([request 178](REQUESTS.md#r178)), after his test of bundle 11. The aims now:

- Polish the product that exists before adding to it: work through the owner's tests of 2026-12-11 ([rows 74 to 110](REQUESTS.md#the-owners-test-of-2026-12-11)) and of the evening of 2026-12-12 ([rows 159 to 177](REQUESTS.md#the-owners-test-of-2026-12-12-evening)).
- One way to handle all three screens (requests [162](REQUESTS.md#r162), [165](REQUESTS.md#r165), [166](REQUESTS.md#r166)): what a player changes, he changes on the plane in the view by dragging, with the result shown at once; a press on the paper acts, a press beside it moves the camera. While the design still changes, the panels stay the complete way to set everything ([request 181](REQUESTS.md#r181)): a control in the view is a second handle on a value the panel also holds, and is added only where the interaction is settled.
- Use the research he fetched ([pages 13 to 17](README.md#research)), add planes from it, and test whether the flight model holds for planes it was not set up on ([request 128](REQUESTS.md#r128)).
- Make the paper bend in flight, so that a blank sheet falls as a real one does, by a model that also holds for folded planes. The owner on 2026-12-12 ([requests 186, 187](REQUESTS.md)): the aim is a realistic model for all kinds of folded shapes, and larger changes to the flight model are allowed for it; bending paper is on by default at the end and is drawn; the order is docs first, then his measurements, then the model.
- Fold as with real paper ([request 134](REQUESTS.md#r134)): the squash fold and the fold lines of all seven axioms are added, each correct by how it is built, without a solver. Tape, cuts and a weight are not decided ([step 6](#step-6-more-folds)).
- The look of the interface comes last, after quality and release work, in design passes ([step 8](#step-8-the-look-of-the-interface)); low priority ([request 136](REQUESTS.md#r136)).

Each step names what it closes, which paths it owns and how it is checked. The step numbers are names; the order of the work is in [The order from here](#the-order-from-here). The rules of [D16](#d16-contracts-first-and-one-owner-per-file) hold: one owner per file, at most four agents that build at the same time, branches merge in bundles after one full run of `tools/check`, and each bundle gets one review and a fix round. The live state of each round is in [STATUS.md](../STATUS.md).

### Where the project stands

State on 2026-12-12, 17:00, after bundle 11. Since then, in the night to 2026-12-13, bundles 12 to 15 went to `main`: no bottom bar in any screen, the system's file dialog, the fold screen's four remarks, the blank sheet's causes ([flight/blank-sheet.md](flight/blank-sheet.md)), [the model at a glance](flight/model.md#the-model-at-a-glance), and the first two rounds that bring the flight code into the model's shape. [STATUS.md](../STATUS.md) has the list.

**On `main`**, which is what the owner runs: the gallery, the fold screen and the throw screen, as a native program and in the browser. Eight planes are built in. The flight is a stiff plane by default, with a switch for bending paper. One hall for flight and picture, a replay, saving.

- Since bundle 5 (9868640): "Throw again" puts the plane back into the hand and "Repeat the throw" throws once more; the throw screen turns and zooms its own view in every phase; nothing moves under the pointer; the top speed is 25 m/s. In the flight, the air pushes a turning plate sideways ([D103](flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)) and its loads on the bending shapes are renewed every step ([D104](flight/model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)).
- Since the fold bundle (ba980fe): the fold engine has fold lines from two alignments ([D108](folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)), the squash fold as two steps ([D109](folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)) and a rule that reads from the paper where the tip of a reverse fold opens ([D110](folding/tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)). Below a smallest size one message replaces the screens ([D111](interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing)).
- Layers hang on each other at their creases (9e67bdc, [D102](rendering/README.md#d102-stacks-hang-on-each-other-at-their-creases)).
- Since the flight bundle (2026-12-12): the mesh solved with exact angles is the tests' reference for bending ([D105](flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)), and experiments E2, E3 and E4 are reported in [flight/next-model.md](flight/next-model.md); no flight changed. `tools/check` runs its tests side by side: 22 minutes on a quiet machine against 65 to 80 before ([request 147](REQUESTS.md#r147)).
- Since bundle 7 (2026-12-12): `paper-cli` writes the crease pattern of a plane as a FOLD file; the corpus of 14 unseen planes was flown as a blind test ([flight/corpus.md](flight/corpus.md)).
- Since bundle 8 (73a052a, 2026-12-12): the fold screen has the tool "Align" for fold lines from two alignments, the squash fold and the choice where a tip opens ([D112](interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D113](interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)), with the advanced tools behind one button and each tool's key on its button. In the flight, the energy guard also judges the force of the turning air, after a random throw gained energy ([weakness 132](WEAKNESSES.md#w132): fast tumbles are not validated). The flow simulation of experiment E1 is in `tools/flow-sim/`, with its results written up as [research page 18](research/18-flow-simulation.md).
- Since bundle 9 (7a6391c, 2026-12-12): the points that the fold tools' fix round had found in its own work are fixed: with "Mirror" on, the second fold of a pair made with "Align" comes from a search of its own; a reverse-fold step that no longer fits after an edit says so and can be placed again; the list "What the line does" lies in columns on a low screen (weaknesses [129](WEAKNESSES.md#w129), [139](WEAKNESSES.md#w139) to [141](WEAKNESSES.md#w141) stay).
- Since bundle 10 (25d4705, 2026-12-12): in the Shape step the corner bend is marked on the plane in its shape ([D114](interface/README.md#d114-a-bend-line-is-marked-on-the-shaped-plane)); a keel opened and set back no longer shows "changed"; the mirror line shows on the plane; a tap on an off button says why. On the throw screen the line under the speed slider names no speed above the slider's top, and a stiff plane that folds up is drawn folded up. The arrows for weight, lift and drag are designed ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does)), not built.
- Since bundle 11 (95353b2, 2026-12-12): the Zero Fighter, Takuo Toda's record plane of 29.2 s, is a fold program of the corpus, folded from A5 in 29 steps ([folding/zero-fighter.md](folding/zero-fighter.md)); the program opens it with `--program`. It is no plane of the gallery yet, and its nose lock is an approximation (weaknesses [145](WEAKNESSES.md#w145) to [148](WEAKNESSES.md#w148)).
- Since the flight bundle of 2026-12-13 (1a8bb13): the flight's derivative is one pure function; experiments live in the crate `paper-lab` or on a branch ([D131](architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)); the flight docs are on one line, with the whole model in [flight/model.md](flight/model.md). No flight changed: the flight dump is byte-identical. Designs on `main` since that day, not built: stored moves ([D130](folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps)) and the fold gesture ([D132](interface/fold-gesture.md#d132-a-drag-lays-paper-on-a-target-and-two-taps-draw-a-line)).
- Checks: all ten parts of `tools/check` passed on each merge, the last with 1,538 tests, 950 of them again on OpenGL, and the browser tests, in 24 minutes on a quiet machine.

**The owner's test of this state** (evening of 2026-12-12, [requests 159 to 177](REQUESTS.md#the-owners-test-of-2026-12-12-evening)): he likes the flight of the dart. He wants the controls on the plane in the view in the Shape step and on the throw screen, no bottom bar, a fold made by dragging a corner onto a crease, and the system's file dialog. A stiff blank sheet thrown at 18° and 7.5 m/s ends vertical, which he finds unreal; with bending paper the fall looks better to him, but no bend is seen. [The order from here](#the-order-from-here) is built on these remarks.

**On `main`, but not repaired:**

| Round | What it changes | State |
|---|---|---|
| The flow simulation (experiment E1) | A tool, `tools/flow-sim`, that computes the air around a falling plate section | On `main` since 2026-12-12 as it was run, with its state in [its README](../tools/flow-sim/README.md): three of its results hold, three do not, and the tool fails three checks of its review. Its runs (3.2 GB) are in `tools/flow-sim/out/`, which git ignores; the key tables are in `tools/flow-sim/results/tables.txt`. The repairs come before any further run |

No row of rank 1A is left in [the ranked list](WEAKNESSES.md); one row of rank 1C stays (how paper bends inside a part).

**Not known yet:**

- Whether the flight model holds for planes it was not set up on. The corpus (14 planes, 32 expectations) was flown on 2026-12-12 as a blind test: 22 hits, 8 misses, 2 not decided ([flight/corpus.md](flight/corpus.md)). It does not decide the question. The 18 entries about our own changes to the dart (16 hits) check that the code follows the first-order physics it implements. Of the 14 entries about book planes, 6 hit, and seven of the other eight hang on the trim rule: three book planes are nose-heavy in the model, and at the first elevator rise that balances them they glide 27° steep. No entry is a measurement; a measured flight of an unseen plane (the Very Easy) would decide.
- How paper bends inside a part (the one row of rank 1C). No method is chosen: experiment E2 passed 16 of its 17 rows and E3 missed on two presets, so [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) stays open and the program keeps its linear shapes ([flight/next-model.md](flight/next-model.md)).
- Whether a dropped flat sheet turns over. The flow simulation says yes in 4 of 5 runs, the owner's memory says no; his experiment 6 decides it.
- What a thick folded front edge does to the air. The model sees every surface as a thin plate ([request 131](REQUESTS.md#r131)).
- Which of the books' squash folds the two steps of [D109](folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) cover on real planes: the list is in [folding/fold-moves.md](folding/fold-moves.md#the-squash-folds-of-real-planes); one of these planes, the Zero Fighter, is folded as a corpus program to its last step (bundle 11), with one step as an approximation.
- The owner's measurements 1 to 7 ([flight/measurements.md](flight/measurements.md)) are open; the model's paper values and the keel's rest angle wait for them.
- CI on GitHub fails in two jobs and is switched off since 2026-12-13 ([request 193](REQUESTS.md#r193); step [Q1](#step-q1) of [the order](#the-order-from-here)). `main` is pushed ([request 192](REQUESTS.md#r192)). A bending flight in the browser costs about three times its budget.

### The order from here

Rewritten on 2026-12-13 ([request 196](REQUESTS.md#r196)), after the night that put bundles 12 to 15 on `main` ([Where the project stands](#where-the-project-stands)) and after the owner's decisions of that morning (requests [188](REQUESTS.md#r188) to [195](REQUESTS.md#r195)). It replaces the numbered rows 1 to 13 of 2026-12-12; the table at the end of this section says where each of them went. Where a section further down ("Step 1" to "Step 8") names another order, this one holds.

Three rules set the order:

- **Landing comes before building.** A crate or a screen's folder with an unmerged branch gets no new building round. Designs, research and measurements may run beside it.
- **What a player sees is reviewed before it lands**, once per bundle, with one fix round. A change that proves unchanged results (a byte-identical flight dump, unchanged pictures) and a docs change need no review.
- **A change to the flight waits for its cause, and a constant waits for its measurement** ([How the plan chooses its work](#how-the-plan-chooses-its-work)).

**Five phases.** A phase is one aim with its steps in order. Their letters are A, B, C, Q and E: the quality phase is Q, because D with a number always names a decision. The phases say where the main effort is; they are not gates. Steps of different phases run side by side when they change different folders (the lanes below), so the flight phase starts beside the interface phase and does not wait for it.

| Phase | Aim | Done when |
|---|---|---|
| A. Interface | Every control the owner asked for in his test of 2026-12-12 is built: the throw is set on the plane, the shape is dragged on the plane, the flight shows why the plane flies as it does | The owner has tested all three screens once more and his remarks from that test are rows of a later phase or of the weakness list |
| B. The fold program | A program stores moves (a mirrored pair, a squash) as groups that cannot contradict themselves; one fold gesture replaces the line tools; folds and the turn-over are animated with bending paper | A first-time player folds the classic dart without reading; every stored plane and session of before still opens |
| C. The flight model | One model that a reader can see on one page and in the code's modules, held against the owner's measurements, and realistic for all kinds of folded shapes, the blank sheet among them; the bend is drawn and bending is the default | The validation table and the corpus pass with bending on, and the owner's measurements are rows of that table |
| Q. Quality | The program is sound and uses the machine: CI is green, saving is safe, the known weaknesses of rank 1 and 2 are gone or accepted, slow work runs beside the screen | No weakness of rank 1 or 2 is without a step or the owner's acceptance; a crash loses no fold; a run on GitHub passes |
| E. Aesthetics | The hall is a cozy place with sound; the interface has its look | The owner's target pictures are met |

**Lanes.** A lane is a set of folders that one builder may change at a time. Inside a lane the steps run one after the other; the lanes run side by side, with at most four builders at once.

| Lane | Folders | Steps in order |
|---|---|---|
| Throw screen | `crates/paper-app/src/throw_stage/`, the shell's layout | A1, A3, Q4 (the screen's side) |
| Fold and shape screen | `crates/paper-app/src/fold_stage/` | A2, B3, B4 |
| Fold engine | `crates/paper-fold/` | B2 (it changes the stored program, so it runs alone in `paper-app` too), B5 |
| Flight | `crates/paper-flight/`, `crates/paper-lab/` | C1, C4, Q4 (the profile, the flight's side), C5 |
| Designs and docs | `docs/` | B1, C2, C3, the design of B4 |
| Tools | `.github/`, `tools/`, `web-tests/` | Q1, Q3 |

**The steps.** A step starts when its lane is free and the steps it names are done. The names in brackets are the rounds of [STATUS.md](../STATUS.md).

| Step | Work | Requests and weakness rows | Waits for | Done when |
|---|---|---|---|---|
| <a id="step-a1"></a>A1 | **On `main` since 2026-12-13** ([D117](interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view) to [D119](interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight)), after a review and a fix round: a hold charges from the arrow's strength, and one set of values serves both ways to set the throw. A second review and its fix round followed the same day: the switch of the way to throw changes no value, and a press on the arrow counts where it happened, also in a slow frame. The throw arrow \[T4b\]: a press on the plane throws and a press beside it moves the camera; an arrow at the plane replaces the blue line, its shaft sets the angle and its head the strength, and the panel shows the same values; Shift and a drag scrub the replay | Requests [165](REQUESTS.md#r165), [166](REQUESTS.md#r166), [168](REQUESTS.md#r168) | Nothing | Review and fix round done, on `main`; a throw from the arrow flies with exactly the values the panel shows |
| <a id="step-a2"></a>A2 | **On `main` since 2026-12-13** ([D128](interface/README.md#d128-a-dot-by-each-fold-and-bend-of-the-shaped-plane-sets-its-angle)), after a review and a fix round: a press takes only the handle that shows, Escape gives the angle back, on a phone the dots stand apart. A second review and its fix round followed the same day: no fold loses its dot, and the dots stay on the paper while a slider is dragged. Handles in the Shape step \[S9\]: hinge angles and bends are dragged on the plane, each handle a second way to set a value the panel holds ([request 181](REQUESTS.md#r181)); a key for "Bend a corner"; the left panel keeps its sliders and loses the list of steps | Requests [162](REQUESTS.md#r162), [163](REQUESTS.md#r163), [164](REQUESTS.md#r164) | Nothing | Review and fix round done, on `main`; mouse and touch |
| <a id="step-a3"></a>A3 | **On `main` since 2026-12-13**, reviewed once with one fix round; the bend is still drawn flat (step [C5](#step-c5)). What the flight shows \[T5\]: the arrows for weight, lift and drag ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does)); the card says how far the paper bends inside a part; a small section "Simulation" in the throw panel for trying things out ("Paper bends", the paper's stiffness), kept elementary | Requests [82](REQUESTS.md#r82), [186](REQUESTS.md#r186) (the section), 172 (the card's number), 116; the former weakness row 33 (no lift and drag arrows), weakness [161](WEAKNESSES.md#w161) | A1 | On `main`, reviewed |
| <a id="step-a4"></a>A4 | One review of what a player sees across the three screens, on the built program, with the random player's long hunt and the Firefox run; then the owner's test | Requests [16](REQUESTS.md#r16), [132](REQUESTS.md#r132); the weakness rows [149](WEAKNESSES.md#w149) to [153](WEAKNESSES.md#w153); from the audit of 2026-12-13: [weakness 156](WEAKNESSES.md#w156), [weakness 45](WEAKNESSES.md#w45) | A1 to A3 | The review's defects are fixed; the owner has tested |
| <a id="step-b1"></a>B1 | **Done on 2026-12-13**: both designs are on `main` with the owner's answers. Two designs, written before any code, with pictures of the screens and with the types: the moves of a program (a group stores what generates its steps, so that no group can contradict itself; what the step list, undo and "Delete this step" do with a group; the file's version 2 and its reader for versions 0 and 1), and the one fold gesture (paper is taken at a corner or an edge and laid onto a corner, a crease or an edge; a second tool draws a line; what becomes of "Align" and of the folding aids) | Requests [194](REQUESTS.md#r194), [195](REQUESTS.md#r195), [180](REQUESTS.md#r180), [134](REQUESTS.md#r134), [133](REQUESTS.md#r133); [weakness 13](WEAKNESSES.md#w13) | Nothing | Two decision records. The moves are designed: [folding/moves.md](folding/moves.md), [D130](folding/moves.md#d130-a-program-stores-moves-and-derives-its-steps) (2026-12-13; the owner left this design to Claude, [request 200](REQUESTS.md#r200)). The fold gesture is designed: [interface/fold-gesture.md](interface/fold-gesture.md), [D132](interface/fold-gesture.md#d132-a-drag-lays-paper-on-a-target-and-two-taps-draw-a-line) (2026-12-13), with a storyboard of the classic dart. The owner answered its three questions the same day: no tool buttons by default, the line tools and "Align" in an optional row behind a setting, the line waits |
| <a id="step-b2"></a>B2 | **First round on `main` since 2026-12-13**, after a review and a fix round: the move types and their derivation beside the flat steps (85 stored programs regroup exactly); the program does not store them yet. Next: the program stores moves and the file gets version 2. The moves, built in the fold engine: `FoldProgram` holds moves, the flat steps are derived, plane files have version 2 and older ones still open, session logs likewise. The same change of the file adds the paper's values (bending stiffness along and across the fibres, fibre direction, fold stiffness) as optional fields of `paper`, so that the file's version changes once | Requests [195](REQUESTS.md#r195), [116](REQUESTS.md#r116), [94](REQUESTS.md#r94) (the version of a file); [weakness 129](WEAKNESSES.md#w129); from the audit of 2026-12-13: [weakness 39](WEAKNESSES.md#w39) | B1; no other builder in `paper-app` | Every preset and every stored program folds to the same packet as before; a file and a session of each older version open |
| <a id="step-b3"></a>B3 | The one fold gesture, built \[S10\] | Requests [180](REQUESTS.md#r180), [173](REQUESTS.md#r173), [160](REQUESTS.md#r160), [161](REQUESTS.md#r161); [weakness 13](WEAKNESSES.md#w13); from the audit of 2026-12-13: [weakness 41](WEAKNESSES.md#w41) | B1, B2 | A first-time player folds the classic dart by gestures alone; reviewed |
| <a id="step-b4"></a>B4 | The fold animation with bending paper: the flap curves while it turns, and the turn-over looks like a page turned. Design first | Requests [174](REQUESTS.md#r174), [9](REQUESTS.md#r9), [101](REQUESTS.md#r101); from the audit of 2026-12-13: [weakness 47](WEAKNESSES.md#w47), [weakness 76](WEAKNESSES.md#w76) | B3 for the build | The owner has seen it and says it reads as paper |
| <a id="step-b5"></a>B5 | Planes: the Zero Fighter in the gallery, the gallery's crooked planes verified | [Request 31](REQUESTS.md#r31); weaknesses [145](WEAKNESSES.md#w145) to [147](WEAKNESSES.md#w147); from the audit of 2026-12-13: [weakness 43](WEAKNESSES.md#w43), [weakness 44](WEAKNESSES.md#w44), [weakness 75](WEAKNESSES.md#w75), [weakness 116](WEAKNESSES.md#w116) | B2 | The planes fold from their steps and look as in the book |
| <a id="step-c1"></a>C1 | **Done on 2026-12-13**: rounds C and D are on `main`. The derivative is one pure function, and experiments live in the crate `paper-lab` or on a branch ([D131](architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch)), and the files follow the model page: the force model is `air/` with the lattice in it, the flight and the equations of motion are `flight/`. Every round left the flight dump byte-identical. The flight code in the model's shape, the two rounds that are left: (C) the derivative without side effects, per-surface loads from the force model, the kinds of flight as one type, a function returned together with its derivative and checked by one helper ([request 189](REQUESTS.md#r189)); (D) the files moved into modules named after the parts of [the model at a glance](flight/model.md#the-model-at-a-glance), and the experiment code out of the crate: a crate `paper-lab` for experiments that use the model, git branches `experiment/<name>` for those that change it, E4 first ([request 191](REQUESTS.md#r191)) | Requests [185](REQUESTS.md#r185), [188](REQUESTS.md#r188), [189](REQUESTS.md#r189), [191](REQUESTS.md#r191) | Nothing: rounds A and B are on `main` | The flight dump (`crates/paper-flight/tests/flight_dump.rs`) is byte-identical after each round; `paper-flight` holds only code that the program or its tests use |
| <a id="step-c2"></a>C2 | **Done on 2026-12-13.** The flight docs on one line: the built decisions of `flexible-plane.md` and `next-model.md` move into `model.md`, those two pages keep only what is open, history goes to the archive | [Request 184](REQUESTS.md#r184) | Nothing | A reader finds every part of the model from the table at the top of `model.md`, and no page contradicts the code |
| <a id="step-c3"></a>C3 | The owner's measurements, read and used: the coin, the hanging sheet, the drop on edge, the glide of a real plane | Requests [177](REQUESTS.md#r177), [111](REQUESTS.md#r111); [measurements](flight/measurements.md) 1 to 7; weaknesses [133](WEAKNESSES.md#w133), [134](WEAKNESSES.md#w134); from the audit of 2026-12-13: [weakness 68](WEAKNESSES.md#w68), [weakness 71](WEAKNESSES.md#w71), [weakness 75](WEAKNESSES.md#w75) | The owner's results | Each measurement is a row of the validation table with the model's number beside it |
| <a id="step-c4"></a>C4 | **The tests are on `main` since 2026-12-13**: gaps 5 and 12 to 16 of the flight mutation run and part of 17, 32 named mutants seen to fail, no defect found. Open: the triangulation's smallest angle, the unfinished mutation run, the flow simulation. What can check the model without the owner: tests for the ten gaps of the flight mutation run; the flow simulation repaired, then used where nobody measured (stiff shapes at fixed angles, a plate with a folded front edge) | Requests [126](REQUESTS.md#r126), [127](REQUESTS.md#r127), [149](REQUESTS.md#r149), [67](REQUESTS.md#r67), [131](REQUESTS.md#r131); from the audit of 2026-12-13: [weakness 107](WEAKNESSES.md#w107), [weakness 121](WEAKNESSES.md#w121) | The flow simulation waits for the owner's word on a rented machine | The tool passes the three checks of its review; its first use against the model is reported |
| <a id="step-c5"></a>C5 | The model refined for all kinds of folded shapes: the blank sheet, the trim rule that most book planes miss, how paper bends inside a part ([D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)), thick folded fronts, hard throws. At its end the bend is drawn in the flight (a change or an extension of `PlaneGeometry`, which the owner allows, [request 205](REQUESTS.md#r205); its form is decided together with the bending method after the measurements of step [C3](#step-c3); [D9](folding/README.md#d9-shaping-opens-folds-to-hinge-angles)) and bending is on by default | Requests [187](REQUESTS.md#r187), [186](REQUESTS.md#r186), [170](REQUESTS.md#r170), [171](REQUESTS.md#r171), [172](REQUESTS.md#r172), [74](REQUESTS.md#r74), [75](REQUESTS.md#r75), [128](REQUESTS.md#r128), [71](REQUESTS.md#r71), [65](REQUESTS.md#r65), [80](REQUESTS.md#r80), [19](REQUESTS.md#r19); weaknesses [27](WEAKNESSES.md#w27), [138](WEAKNESSES.md#w138), [160](WEAKNESSES.md#w160), [161](WEAKNESSES.md#w161); from the audit of 2026-12-13: [weakness 30](WEAKNESSES.md#w30), [weakness 34](WEAKNESSES.md#w34), [weakness 35](WEAKNESSES.md#w35), [weakness 37](WEAKNESSES.md#w37), [weakness 42](WEAKNESSES.md#w42), [weakness 46](WEAKNESSES.md#w46), [weakness 68](WEAKNESSES.md#w68), [weakness 69](WEAKNESSES.md#w69), [weakness 70](WEAKNESSES.md#w70), [weakness 71](WEAKNESSES.md#w71), [weakness 72](WEAKNESSES.md#w72), [weakness 73](WEAKNESSES.md#w73), [weakness 107](WEAKNESSES.md#w107), [weakness 108](WEAKNESSES.md#w108), [weakness 125](WEAKNESSES.md#w125), [weakness 132](WEAKNESSES.md#w132) | C1, C3; C4 where it applies | The validation table and the corpus pass with bending on; the owner's blank-sheet throws look right to him |
| <a id="step-q1"></a>Q1 | **Five of the seven tests are fixed on `main` (2026-12-13)**: the test harness ran one frame fewer without a graphics adapter, and saved files had `\r\n` line ends on Windows. Open: two fold-screen tests on Windows (the squash with three spines), whose cause needs a run on Windows. CI green, then switched on again: the four snapshot tests that fail without a graphics adapter, the three tests that fail on Windows | Requests [193](REQUESTS.md#r193), [66](REQUESTS.md#r66) | Nothing; small | A run passes on GitHub; the owner says it may run The workflow itself stays switched off until the owner asks for it (2026-12-13: "lets leave CI deactivated, its not necessary"); this step ends with the tests passing on Windows and without a GPU, not with CI running |
| <a id="step-q2"></a>Q2 | Saving made safe: autosave, and what a version of a plane is | [Request 94](REQUESTS.md#r94) | B2 | A crash loses no fold |
| <a id="step-q3"></a>Q3 | **Audited on 2026-12-13**: every row of rank 1 and 2 names its step; the owner accepted [weakness 36](WEAKNESSES.md#w36). Left: the fixes inside the steps, and the docs audit's rest. The weakness list worked down: every row of rank 1 and 2 fixed, planned in a step, or accepted by the owner; the docs audit's rest | Requests [125](REQUESTS.md#r125), [124](REQUESTS.md#r124), [69](REQUESTS.md#r69) | Runs beside everything | No row of rank 1 or 2 without a step |
| <a id="step-q4"></a>Q4 | **The profile is done (2026-12-13, research page 20)**: a stiff flight step costs 10 to 11 µs, a bending or watched one 30 to 48 µs. Its first three candidates are plain fixes in the flight crate: a kept inverse in place of the solve per lattice (15 to 25 % of a bending step; results change in the last bits, so it needs a decision record), the stop test of the small eigen solver, and the stop of the mode search (the Nakamura lock's bending model from about 430 to about 130 ms). A library and wider SIMD come after them. Speed (owner, 2026-12-13): first a profile of where the flight's time goes (research page 20), which gives the numbers every later round is measured against. Then the flight on a thread of its own, natively first and in the browser second (the design [D133](architecture/threads.md#d133-the-flight-runs-on-its-own-thread-and-talks-to-the-screen-by-messages)), on one flight thread without a pool of threads (owner, 2026-12-13: the scan for "can fold up" and the series of throws may take a little longer); a numerical library or SIMD where the profile points | Requests [203](REQUESTS.md#r203), [204](REQUESTS.md#r204); [weakness 35](WEAKNESSES.md#w35), [weakness 36](WEAKNESSES.md#w36), [weakness 73](WEAKNESSES.md#w73) | The profile; in the flight lane after C1, in the throw lane after A3 | The frame time of the throw screen and the time of one flight are measured before and after each round and nothing got slower; the scan and the build of the bending model no longer run on the frame |
| <a id="step-e1"></a>E1 | The hall as a cozy place, and sound: the home end at the throw line, low warm sun, a coarse outside, planes that stay, traces of use; a soft whoosh and a thud | Requests [182](REQUESTS.md#r182), [183](REQUESTS.md#r183), [11](REQUESTS.md#r11), [4](REQUESTS.md#r4), [12](REQUESTS.md#r12); from the audit of 2026-12-13: [weakness 74](WEAKNESSES.md#w74), [weakness 122](WEAKNESSES.md#w122) | The owner's target pictures and example sounds ([aesthetics](aesthetics/README.md)) | The renders match the targets to the owner's eye |
| <a id="step-e2"></a>E2 | The look of the interface, the camera's views and slow motion, the fold tools as plain buttons | Requests [136](REQUESTS.md#r136), [99](REQUESTS.md#r99), [129](REQUESTS.md#r129); from the audit of 2026-12-13: [weakness 106](WEAKNESSES.md#w106) | A4, phase Q | The owner's review |

**A release is not a phase** (owner, 2026-12-13, [request 198](REQUESTS.md#r198)): quality comes before aesthetics, and a release comes after both, if ever. It needs no planning now: hosting of the web build, the Steam paperwork and the store's services are added as steps when the owner wants them ([step 7](#step-7-quality-and-release) keeps the list). The plan orders the build steps, because those are the ones that depend on each other.

Ideas with no step: a story mode ([request 28](REQUESTS.md#r28)), a flick to throw on a touch screen ([request 54](REQUESTS.md#r54)), wind and an outdoor scene, the wind tunnel view, the FOLD import; see [Later](#later-wanted-but-in-no-step-yet).

**The next three waves.** A wave is what runs side by side until its bundles are on `main`.

| Wave | Throw lane | Fold lanes | Flight lane | Designs and docs |
|---|---|---|---|---|
| 1 | A1: finish, review, fix | A2 | C1, round C | B1 (both designs), C2 |
| 2 | A3 | B2 (its first round, which adds beside what exists, runs early; the rounds that change the stored program run alone in `paper-app`, when A1 to A3 are on `main`) | C1, part 2 of round D; C4's tests; Q4's profile | The design of B4; the design of threads ([D133](architecture/threads.md#d133-the-flight-runs-on-its-own-thread-and-talks-to-the-screen-by-messages)); C3 when the measurements are in |
| 3 | A4 (the review, then the owner's test); Q4, the flight on its own thread | B3, then B5 | C5 | Q1, Q3 |

**State of the waves on 2026-12-13, 21:45.** A3 and the tests of C4 landed in the evening, and the owner ended the day's work there; nothing runs. Next, on his word: the next round of B2, the fixes of the flight profile (Q4), A4. The state at 18:10 was: Of wave 1: B1 and C2 are done, C1 is done (rounds C and D on `main`), A1 and A2 are on `main` after two reviews and two fix rounds. Ahead of their wave: B2's first round is on `main`, Q3's audit is done, and the causes of the CI failures were looked for (the workflow stays switched off, [request 193](REQUESTS.md#r193)). New that day: step [Q4](#step-q4), speed, from requests [203](REQUESTS.md#r203) and [204](REQUESTS.md#r204). What runs at any moment is in [STATUS.md](../STATUS.md).

**Where the rows of 2026-12-12 went.** 1, 1a and 2: done (bundles 12 and 13). 3: A2. 3a: B1 and B3. 3b: B1 and B2. 4: A3, and the drawn bend to C5. 5: A4. 6: C5. 6a: rounds A and B done (bundles 14 and 15), the rest is C1 and C2. 7: C3. 8: B4. 9: B5. 10 and 11: C4. 12: phase Q, without the release. 12a: E1. 13: E2.

### How the plan chooses its work

The owner's rule of 2026-12-11 ([request 125](REQUESTS.md#r125)): weaknesses are ranked by importance and by how feasible a fix is, and solved in that order as far as they can be; no model is fitted to its tests; and the work does not hold on to one model that has a breaking weakness.

**Ranking weaknesses.** Every known weakness of the program is one row of [the ranked list](WEAKNESSES.md), whatever found it: the owner's test, a review, an audit, a known limit of a model. Importance is what a player sees or what it blocks: 1 = wrong or broken in normal use, 2 = visible in normal use but the program still does its job, 3 = seen only in rare cases or by a reader of the code. Feasibility is the size and the risk of the fix: A = a round of one agent with a known cause, B = several rounds or an unknown cause, C = needs a new method or a measurement that does not exist. Order: 1A first, then 1B and 2A, then the rest; a 1C is not left alone but gets an experiment that turns it into a B or shows that it stays. A row leaves the list when its fix is on `main` and checked.

**Choosing a model** (flight, bending, folding):

1. A target comes from a measurement or a source, not from what the model gives today. Targets are split: some a model may be tuned on, the others it must meet without tuning. A model that meets only the first kind is fitted, not right.
2. A constant without a source is named as a fit, with the cases it was fitted on. More fitted constants than fitted targets is a warning.
3. Each approach states beforehand the test that would break it. When that test fails, the approach is replaced or cut back to where it holds; it is not patched with one more special rule.
4. Before a slice builds on an approach, a cheap experiment in the real program checks its main claim. The first design of the next flight model was written without a build and failed its review on three points ([step 3](#step-3-the-flight-model-designed-before-it-is-built)).
5. At least one other approach stays described well enough to switch to, with what it would cost.

### Step 1: land what is running

History: this step is done.

Done. Bundles 1 to 3 are on `main` (b386dfb, 8551b01, 27acd35): one hall for flight and picture, the plane's look (the keel's gap, the tail, shadows), the measurement page for the owner's experiments, research pages 14 and 16, the session log, the library.

### Step 2: the owner's test, the interface

Since 2026-12-13 this is phase A of [the order](#the-order-from-here), and the fold screen's later rounds are phase B. The table keeps what each round did.

Each round has its own folder of `paper-app` or its own paths.

| Round | Does | Rows | Owns | State |
|---|---|---|---|---|
| Plane page and saving | One main button on a plane's page, the step tabs open the shown plane, saving asks for a name, rename in the normal view, a quit button | 90 to 94 | `gallery/`, `core/`, `storage/` | On `main` (f636207) |
| Fold screen tools | Tools as free buttons over the view, the four line tools on the keys 1 to 4, Enter folds, reverse fold and tuck can be found, the crease pattern can be magnified, the plane shows which fold a slider moves | 95 to 100, 102 | `fold_stage/` | On `main` (f636207) |
| Throw loop | Set up, fly, timeline and "throw again" in one place; a button that repeats the last throw; turn and zoom the camera; the camera no longer makes a climbing plane look faster; the rule that no control moves under the pointer, written into [interface](interface/README.md); "balanced" reworded | 78, 81, 83, 84, 86 to 89, 104 | `throw_stage/` | Built; bundle 5 |
| Layers that meet | The keel's two walls touch, and wing and keel stay joined at the tail | 105, 106 | `paper-render/src/mesh/` | On `main` (9e67bdc) |
| Throw controls in the scene (round T4) | A press on the plane throws, a press beside it moves the camera; an arrow at the plane sets angle and strength by dragging and replaces the blue line; Shift and drag scrubs the replay; no bottom bar in any screen, the timeline floats over the view | 85, 165 to 168, 175 | `throw_stage/`, `core/screens.rs`, `ui/layout.rs` | Partly on `main` (bundle 12: no bottom bar, the timeline floats). The arrow, the press on the plane and the scrub are on branch `t4b-throw-arrow`: step [A1](#step-a1) |
| The fold screen after the evening test (round S8) | One key press per mirrored pair in "Folded step by step"; "Other folds" explains itself; the "Advanced" list opens at its button; a corner dragged onto a crease or an edge folds | 159 to 161, 173 | `fold_stage/` without the Shape step | On `main` (bundle 12; [D120](interface/README.md#d120-other-folds-opens-without-a-line-and-says-what-each-fold-needs), [D121](interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)) |
| Handles in the Shape step (round S9) | Hinge angles and bends are dragged on the plane, with the result shown at once; a key for "Bend a corner"; a recommendation on the left panel | 162 to 164 | `fold_stage/shaping.rs`, `bench.rs` | Step [A2](#step-a2). The left panel keeps its sliders and loses the list of steps (owner, 2026-12-13) |
| The system's file dialog (round F1) | "Save to a file" and opening a file ask the system for its dialog in the native program | 176 | `storage/`, `core/saving.rs` | On `main` (bundle 12; [D127](interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)) |
| What the flight shows (round T5) | Arrows for weight, lift and drag on the flying plane and in the replay; the bend of the paper is drawn ([request 172](REQUESTS.md#r172)) | 82, 172 | `throw_stage/`, one function in `paper-flight` | Step [A3](#step-a3) (the arrows and the number of the bend); the drawn bend is at the end of step [C5](#step-c5). The arrows are designed ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does), bundle 10), not built; the renderer needs no change |
| The bend picked on the plane | The corner bend of the Shape step is marked on the plane in its shape | 103 | `fold_stage/` | On `main` (bundle 10, 25d4705; [D114](interface/README.md#d114-a-bend-line-is-marked-on-the-shaped-plane)) |
| A page of all stored pictures | One docs page that shows the 65 pictures the tests compare, as the base for mock-ups ([request 134](REQUESTS.md#r134)) | 134 | `docs/interface/` | Not built; bundle 4 redrew many of the pictures |

Check: each round replays a recorded session and adds a test per remark; each bundle gets a review and a fix round; after bundle 5 one review of what a player sees, on the built program. After each bundle the owner gets a native build, a web build and a new [TRY-IT.md](TRY-IT.md).

Not in this step: the turn-over animation as a page turn (row 101, [Later](#later-wanted-but-in-no-step-yet)) and a tutorial for the direction of a crease (row 95, in step 7).

### Step 3: the flight model, designed before it is built

Since 2026-12-13 the open questions of this step are step [C5](#step-c5) of [the order](#the-order-from-here).

Done. The design is [flight/next-model.md](flight/next-model.md) ([D103](flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others) to [D107](flight/model.md#d107-the-air-still-does-not-see-bending-inside-a-chord)), written from a review and from two rounds of experiments in the real model, after a first design without a build had failed its review ([archive](archive/next-model-first-design-2026-12-11.md)). It decides what the runs proved: one force of the air on a turning plate ([D103](flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)), the air's loads renewed every step ([D104](flight/model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)), an exact solver as the reference of the tests ([D105](flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)). It leaves open how paper bends inside a part ([D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet)), with the test a method must pass, and states that the air does not see bending inside a chord ([D107](flight/model.md#d107-the-air-still-does-not-see-bending-inside-a-chord)).

Still open from the design's questions: whether a fold gets a second stiffness for closing and where its rest angle comes from ([page 13](research/13-paper-stiffness.md); waits for the owner's measurement), and the browser's budget: a bending flight costs about 0.6 s per second of flight against a budget of 0.2 s ([interface, D73](interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)). The owner allowed more compute for realism natively (row 123); the browser keeps its budget until slice 4e has measured it.

### Step 4: the flight model, built in slices

Since 2026-12-13 the slices that are left are in phase C of [the order](#the-order-from-here): 4c, 4d, 4e and 4f are step [C5](#step-c5), 4a is part of step [B2](#step-b2) (the file changes once), E1 is step [C4](#step-c4).

Each slice is one round, merges alone or in a bundle, and brings the tests of its target. No slice merges if a preset that flew well flies worse without a stated reason.

| Slice | Does | Rows | State |
|---|---|---|---|
| N1 | The air's force on a turning plate ([D103](flight/README.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)): a dropped blank sheet no longer turns over | 65, 67, 74 in part | Built, reviewed, fixed; bundle 5 |
| N2 | Hard throws do not depend on the step: the air's loads on the bending shapes are renewed every step. The mesh stays 12 mm ([D70](flight/model.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)) | 80 | Built, reviewed, fixed; bundle 5 |
| N3 | The mesh solved with exact angles as the reference of the tests ([D105](flight/model.md#d105-the-mesh-solved-with-exact-angles-is-the-reference-for-bending)) | 113 | Next, after bundle 5 |
| E1 to E3 | Experiments before 4c. E1: a falling and a thrown sheet in a flow simulation in two dimensions, against the model ([request 127](REQUESTS.md#r127)). E2, E3: the two candidate methods of [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) against its test | 74, 75 | E1 runs; E2 and E3 after N3 |
| 4c | Paper bends inside a part: waits until a method passes the test of [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) | 74, 75 | Waits for E1 to E3 |
| 4a | The paper's values (bending stiffness along and across the fibres, fibre direction, fold stiffness) become optional fields of `paper` in the fold program file; the default is the premium paper | 116 | Not started; small |
| 4d | Folds: a second stiffness for closing, the rest angle | 111 | Waits for the owner's measurement |
| 4e | A cheaper air model for bending flight in the browser | | After 4c |
| 4f | The throw screen flies with bending paper by default and without a switch in the normal panel (owner, [request 186](REQUESTS.md#r186)); the bend is drawn inside a panel; trim of the presets again | 47, 186 | Last: it needs 4c, because a hard throw of a blank sheet bends outside the range of today's shapes, and 4e for the browser |

Open inside this step, each with a row in [the ranked list](WEAKNESSES.md): the torque of the carried air on a turning plate is left out (it changes nothing in plane flow; on sloppy throws it moves the bank both ways, and the bands it is held against are the model's own, so a measurement must decide); the distance of a hard throw near 25 m/s changes by metres within 1 m/s; a tumbling plate sinks faster than measured (0.74 of its speed against 0.35 to 0.70).

### Step 5: planes

Since 2026-12-13: the corpus and the flow simulation are step [C4](#step-c4) of [the order](#the-order-from-here), the planes of the gallery are step [B5](#step-b5), and what waits for a measurement is step [C3](#step-c3).

| Part | Needs | When |
|---|---|---|
| A corpus that tests whether the model holds for planes it was not set up on ([request 128](REQUESTS.md#r128)): planes from the books that played no part when the constants were chosen, each with what its source says about its flight (kind of flight, speed, time, distance, trim); constructions of our own whose answer physics gives (weight moved forward, more dihedral, a longer or shorter wing, the rear bottom corner of the keel pushed in with a reverse fold of 10, 20 and 30 mm, [request 132](REQUESTS.md#r132)). The test is written before the planes are flown, and a miss is reported, not tuned away. Each plane is listed with the thickness of its front edge and the number of layer steps on its wing, so that a miss that grows with them shows ([request 131](REQUESTS.md#r131)) | The survey is done: 56 planes, 21 fold today. Very Easy and Javelin (Collins) are in the first batch | After bundle 5 and N3 |
| Lift, drag and moment of stiff planes from a flow simulation, held at fixed angles, as a reference for shapes nobody measured ([request 127](REQUESTS.md#r127)): first the dart, against the measurement of Schlüter and Ng. Before that, as a section in two dimensions: a plate with its front folded over two, four and eight times against a plain plate, for lift, drag and where the force acts ([request 131](REQUESTS.md#r131)) | Experiment E1 must work on plates first; larger runs need a rented machine, which the owner decides | After E1 |
| Suzanne corrected: the wing fold ends where Collins's rule puts it, the dihedral varies along the wing ([page 15](research/15-books.md)) | A real Suzanne folded once to confirm the 57 mm | With the corpus |
| The weighted sheet: a sheet with its leading edge folded over many times, the test plane of Li and others (the test fixture `weighted-plate` exists; on A4 it takes 11 to 12 folds of 10 mm); the model's simplest test and a first plane for a player | N1 on `main` | After bundle 5 |
| The classic dart's keel stands open as a real one does | The rest angle from the owner's measurement | After the measurement |
| The Zero Fighter and the Sky King, the record planes | The squash fold (step 6); for the Sky King also what its source says about tape | The Zero Fighter folds in the engine to its last step (bundle 11, 2026-12-12; [folding/zero-fighter.md](folding/zero-fighter.md)), with its nose lock as an approximation ([weakness 147](WEAKNESSES.md#w147)). Not yet a plane of the gallery ([weakness 146](WEAKNESSES.md#w146)), and the fold screen cannot make three of its steps by hand ([weakness 145](WEAKNESSES.md#w145)). The Sky King: not started |
| The Zip Dart: only with its mini-wing fold or a real one to compare | A real one | Open |

### Step 6: more folds

Since 2026-12-13 what is left of this step is phase B of [the order](#the-order-from-here): the stored moves (steps [B1](#step-b1), [B2](#step-b2)) and the one fold gesture (step [B3](#step-b3)). Tape, a weight and cuts stay undecided.

<a id="step-6-decide-on-more-folds-tape-and-cuts"></a>The owner decided on 2026-12-11 ([request 134](REQUESTS.md#r134)): the squash fold is added; the fold lines of the other axioms come as folding aids, from as few principles as possible; no solver. Folding in the program is folding as with real paper, so each step is correct by how it is built, and the steps are to be as universal as that allows. The fold engine's part is on `main` since 2026-12-12 (ba980fe); the fold screen and the export are not built.

| Part | Does | Owns | State |
|---|---|---|---|
| Fold lines from alignments | One type in place of a variant per axiom: a fold line has two degrees of freedom, and an alignment uses up one or two of them (a point onto a point, a line onto a line; a point onto a line, a line onto a point, a line onto itself, a point on the fold). The pairs are the seven axioms of Huzita and Justin; Lang proves that there are no others ("Origami and Geometric Constructions", pp. 43 to 45, in the library). Axiom 6 needs the roots of a cubic | `paper-fold` | Built in the engine ([D108](folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)) |
| The squash fold | Two steps that the engine has: a reverse fold of the flap on a line through the hinge's point, then a fold over the hinge. The first design, a step of its own, was given up for it after its review. The real squash folds of the books are listed with it | `paper-fold` | Built in the engine ([D109](folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)) |
| The fold screen | The extra constructions and the free line behind one button for advanced tools; every tool has a number key, shown in a corner of its button; the squash fold; a choice where a line or a tip has several candidates | `fold_stage/` | Built (bundle 8, 2026-12-12): [D112](interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments) and [D113](interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which); reviewed (R30) with a fix round; two more fix rounds (F32, F33, with review R32; bundle 9) for the mirrored aligned pair, the sentence of a stale reverse-fold step, and the moves list on a low screen. Left: weaknesses [129](WEAKNESSES.md#w129), [130](WEAKNESSES.md#w130), [139](WEAKNESSES.md#w139) to [141](WEAKNESSES.md#w141) |
| The crease pattern from the command line | `paper-cli` reads a fold program and writes the crease pattern as a FOLD file; the engine writes that format already | `paper-cli` | Built (2026-12-12): `paper-cli --preset <plane> --export-fold <file>`, see the [crate's README](../crates/paper-cli/README.md). The writer leaves out fields the format recommends (`faces_edges`, `edges_faces`, `faceOrders`) |
| An outside solver as a check | A test tool, not a part of the program: Flat-Folder computes every flat-folded state of a crease pattern; the engine's layer order must be among them. Runs on this machine only. Its licence and its input format are not checked yet | `tools/` | Not started; it needs the layer order (`faceOrders`) in the FOLD file first |

Rejected by the owner: one general step whose layer order is found by search ([request 133](REQUESTS.md#r133)). It would also have been the way to read a crease pattern from a FOLD file; that import stays under [Later](#later-wanted-but-in-no-step-yet).

What the survey of 56 planes says: 21 fold today; 14 need a squash fold (the Zero Fighter, the Sky King, eight designs of Collins, two of Toda among them), 2 a rabbit ear, 1 a waterbomb collapse; 3 need tape, 1 a cut. Which of these the two steps cover, and which stay out with the reason, is in [fold-moves.md](folding/fold-moves.md#the-squash-folds-of-real-planes).

Not decided:

| Addition | Opens | Cost |
|---|---|---|
| Tape, as "these layers are held together" | Suzanne as flown (16 strips), a keel held shut, which the record planes rely on | Small in the structure model; a new tool on the fold screen |
| A weight (a paper clip) | Trim without folding, the taped glider of Li and others | Small |
| Cuts | Elevators and flaps cut into the trailing edge | Large: the sheet stops being one convex piece per part |

Claude's recommendation: tape after the squash fold, because the record planes need both; then the weight; cuts last.

### Step 7: quality and release

Since 2026-12-13 the quality items of this list are phase Q of [the order](#the-order-from-here); the release items (hosting, Steam) have no step and come after the aesthetics, if ever ([request 198](REQUESTS.md#r198)). The remote exists and `main` is pushed; CI is step [Q1](#step-q1).

- Reviews still owed, by their round names: `G3`, `P2`, `A4`, `E4`, `B6`, `D3`.
- The owner tests in the browser; the interface's share of a browser frame ([request 62](REQUESTS.md#r62)).
- Throwing by a flick on touch and with the mouse ([request 54](REQUESTS.md#r54)).
- A short tutorial for the first fold (row 95).
- A newer Rust with `rust-toolchain.toml` ([request 66](REQUESTS.md#r66)).
- A GitHub remote, so that CI runs for the first time ([request 37](REQUESTS.md#open-with-the-owner)). Its jobs include a Windows build and the check of dependency licences, advisories and sources (`deny.toml`); neither has run on GitHub. The licence check also runs in `tools/check` on this machine.
- Hosting of the web build ([request 36](REQUESTS.md#open-with-the-owner)).
- The Steam release, later, when the owner says it is relevant ([architecture: a later release on Steam](architecture/README.md#a-later-release-on-steam), [request 38](REQUESTS.md#open-with-the-owner)): store services behind the platform interface, controller input, sound, display settings.

### Step 8: the look of the interface

Since 2026-12-13 this is step [E2](#step-e2) of [the order](#the-order-from-here).

Not started, and last in the order. The owner on 2026-12-11 (requests [134](REQUESTS.md#r134), [136](REQUESTS.md#r136)): the interface is grey and blocky and is to be improved in design passes, but it is functional, as it should be; the look has low priority and comes after everything else, quality included. Until then the stored pictures serve as mock-ups. A design pass takes the page of all stored pictures (step 2) as its base, changes one thing across all screens (the type, the colours, the shape of buttons and panels, the spacing), and shows before and after side by side for the owner to choose. The direction that exists is in [interface](interface/README.md). The passes start after step 7.

### Later: wanted, but in no step yet

Items that are not built and that the owner still wants. None has a step of its own in [the order](#the-order-from-here); each gets one when the phases leave room. Two items left this list on 2026-12-13: bending paper in the fold animation is step [B4](#step-b4), and the air on thick folded fronts is part of steps [C4](#step-c4) and [C5](#step-c5). The camera's views are named in step [E2](#step-e2) and stay here with what they need.

| Item | What it needs | Rows |
|---|---|---|
| Camera views on the throw screen, and a calmer follow camera: the thrower's own view, a follow view that does not react to every small move, a view fixed at the place of the throw, a view that waits where the plane lands; more slow motion. Low priority (owner, 2026-12-11) | The throw loop on `main` (it adds zoom and turning); then one round in `throw_stage/camera.rs` that measures and tries the algorithms of [research page 17](research/17-camera.md) on recorded throws | 129, 130 |
| Ground effect: more lift and less drag near the floor | A formula with a source ([research page 14](research/14-dart-aerodynamics.md) reads Phillips and Hunsaker) | |
| Wind and an outdoor scene | Wind in the flight model, a second scene in the renderer | |
| FOLD import (export exists) | A reader for the FOLD format in `paper-fold` (`fold_file.rs` only writes); a FOLD file holds a crease pattern, not the steps of a fold program, so the reader must find the steps or refuse the file | |
| Wind tunnel view: the plane held in an air stream, with streamlines drawn from the velocity field of the vortex lattice. Not essential to the game for now (owner, 2026-12-10) | The velocity at a point from `paper-flight`, drawing in `paper-render` and `paper-app` | 22, 42 |

### Story mode: an idea, not planned

The owner's idea of 2026-12-09 for turning the sandbox into a game, once folding and flight work well ([request 28](REQUESTS.md#r28)): a guided mode that leads the player through a few planes with some background story, for example how the world records improved over time. The player folds each record plane with guidance, throws it, and later designs planes of their own.

What it needs, measured against `main`:

- **Guided folding reuses the fold program.** A lesson is a fold program plus a text per step and a goal for the throw, in a file of its own. The fold screen then needs one more ability: show the next step of a given program as a target and check the player's fold against it. Fold lines by landmarks ([D7](folding/README.md#d7-fold-lines-are-defined-by-landmarks)) already allow that check.
- **Goals reuse the flight result.** Distance, time aloft and the flight class are computed for every throw.
- **Record planes need more fold operations.** Reverse folds and tucks exist ([D43](folding/tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) to [D45](folding/tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows)). The Sky King and the Zero Fighter need the squash fold, which is in design; Suzanne needs tape, which is not decided ([step 6](#step-6-more-folds)).
- **The history is researched.** [Research: records](research/01-records.md) and [planes and throws](research/08-planes-and-throws.md) hold the record holders, dates and distances.
- **Named designs by other people** need the same legal check as a [release on Steam](architecture/README.md#a-later-release-on-steam), more so when they carry a story.

### What the owner does

The one list of what waits for the owner, written at the close of the session of 2026-12-12 ([request 158](REQUESTS.md#r158)) and revised that evening after his test.

**To test**

1. The builds of the night to 2026-12-13 (bundle 12 and what lands after it): [TRY-IT.md](TRY-IT.md) names the items once the bundle is on `main`. The builds of bundles 9 to 11 he tested on the evening of 2026-12-12.

**To measure or to make**

2. Experiment 6 of [flight/measurements.md](flight/measurements.md): does a dropped flat sheet turn over? The flow simulation says yes in 4 of 5 runs, the owner's memory says no.
3. Measurement 1 of [the corpus page](flight/corpus.md#what-the-owner-can-measure): the elevator's rise and the glide of a real Very Easy or Javelin ([request 128](REQUESTS.md#r128)). It is the first measured flight of a plane the model has not seen.
4. A free flight filmed from behind, for the sideways motion ([weakness 134](WEAKNESSES.md#w134)); it also decides whether the left-out term of [weakness 133](WEAKNESSES.md#w133) comes back.
5. Experiments 2 (the coin at place B) and 5 with a camera.
6. A real Zero Fighter folded from the book, with a photo of the nose after step 9.2 and after step 9.3 ([weakness 147](WEAKNESSES.md#w147)).
7. A real Suzanne folded once, to confirm the 57 mm of the wing fold; an A4 sheet with its front edge folded over 0, 8, 11 and 14 times.

Also to make, for the look: target pictures of the hall, made with an image generator from the renders of [aesthetics](aesthetics/README.md#making-the-target-pictures), into `docs/aesthetics/targets/`; example sounds into `docs/aesthetics/sounds/` ([request 183](REQUESTS.md#r183)).

**To decide**

8. Whether the "Advanced" tools stay a list ([request 161](REQUESTS.md#r161)). (Decided on 2026-12-13: the Shape step keeps its left panel with the sliders, without the list of steps, [request 164](REQUESTS.md#r164).)
9. When CI on GitHub is switched on again: it is off since 2026-12-13 ([request 193](REQUESTS.md#r193)) and fails in two jobs; step [Q1](#step-q1) of [the order](#the-order-from-here) repairs it. Pushing is decided: Claude pushes at its discretion ([request 192](REQUESTS.md#r192)).
10. Five minutes, and it decides the stiff sheet's dive ([request 170](REQUESTS.md#r170)): let a real A4 sheet go on edge, hanging plumb from the middle of a short edge with its middle 2.00 m up, filmed from the side, five times; then five times with the lower edge about 25 mm out of plumb; the same with a stiff A4 card, weighed. The model says the leaning sheet reaches the floor on edge after 0.65 s, 0.39 m to the side. If the real one turns flat and takes a second or more, a term of the model is too strong or one is missing. Also worth a film: the sheet thrown hard and flat. The steps are on `docs/flight/blank-sheet.md`, "What to measure", once bundle 12 is on `main`.
11. Whether a machine is rented again: the deciding runs of the flow simulation's repairs and the rest of the flight mutation run need one.
12. Whether `PaperStiffness` takes the plate value (1.7 against 1.9·10⁻⁴ N·m).
13. Where our own calculation scripts go: `library/scripts/` (291 files, 25 MB, none in git) moves to `tools/` by the rule of [request 149](REQUESTS.md#r149); which of their outputs go into git.
14. Whether the OpenGL part of `tools/check` may be limited to the tests that draw; it repeats 950 tests and is half of the check's time (a proposal of the main session, not started).
15. Tape, a weight and cuts ([step 6](#step-6-more-folds)); hosting of the web build; the Steam paperwork.
16. The storage bucket of the rented machine on AWS (about 0.29 USD a month, [request 157](REQUESTS.md#r157)): kept unless the owner says otherwise.

### Models and usage

Set by the owner on the evening of 2026-12-11 ([request 136](REQUESTS.md#r136)): for the night to 2026-12-12 the work runs until the weekly limit stops it, and he then spends a reset; the cap of 85 to 90 % that he had set in the morning does not hold for that night. Most of the usage was to be Fable's; later that evening he narrowed it ([request 143](REQUESTS.md#r143)): Fable only for hard reasoning and experiments, not for routine work or for building a settled design. He also offers a cloud machine for the night; it takes the work that needs only processors (builds, lints, the fold and flight tests, the flow simulation), while the picture tests and the browser tests stay on his machine, where the stored pictures were drawn. The usage reading is in [STATUS.md](../STATUS.md).

| Work | Model |
|---|---|
| Hard reasoning and experiments: a design whose answer is open, the review of a design, a physics experiment, a cause not yet known (owner, requests [136](REQUESTS.md#r136) and [143](REQUESTS.md#r143)) | Fable |
| Building a settled design, fix rounds, code reviews of a diff | Opus |
| Planes of step 5, sorting, renames, routine research, measurements that only run a tool, drafting table rows | Sonnet |

## Milestones

<a id="m4-depth"></a>The first plan (milestones M0 to M4, written 2026-12-09 and 2026-12-10) is history: [archive](archive/roadmap-milestones-2026-12-09.md). Its open items are in [the plan from 2026-12-11](#the-plan-from-2026-12-11).
