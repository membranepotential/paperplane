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
5. **Reports are claims.** Until 2026-12-11 the main session ran the acceptance commands after each report and started a review agent on every diff. This no longer holds since 2026-12-11 ([request 73](REQUESTS.md#how-to-work)). The rule now: an agent runs `tools/check --changed`; the main session merges the branches that have reported as one **bundle** and runs all checks of `tools/check` once on it; a failed check is run alone per branch to find the cause. One review per bundle, for what a player sees and for what changes physics or saving; a refactoring that proves unchanged results (a byte-identical dump, unchanged pictures) gets none.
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

This is the plan. It replaces the milestones of the first plan, which are [in the archive](archive/roadmap-milestones-2026-12-09.md); every item of them that is not built and still wanted is in a step below or under [Later](#later-wanted-but-in-no-step-yet). The owner set the aims on 2026-12-11 ([request 122](REQUESTS.md)) and left the order to Claude. The plan was revised on the evening of the same day ([request 135](REQUESTS.md)), after his requests 123 to 134, and its order again on the evening of 2026-12-12 ([request 178](REQUESTS.md)), after his test of bundle 11. The aims now:

- Polish the product that exists before adding to it: work through the owner's tests of 2026-12-11 ([rows 74 to 110](REQUESTS.md#the-owners-test-of-2026-12-11)) and of the evening of 2026-12-12 ([rows 159 to 177](REQUESTS.md#the-owners-test-of-2026-12-12-evening)).
- One way to handle all three screens (requests 162, 165, 166): what a player changes, he changes on the plane in the view by dragging, with the result shown at once; a press on the paper acts, a press beside it moves the camera. While the design still changes, the panels stay the complete way to set everything ([request 181](REQUESTS.md)): a control in the view is a second handle on a value the panel also holds, and is added only where the interaction is settled.
- Use the research he fetched ([pages 13 to 17](README.md#research)), add planes from it, and test whether the flight model holds for planes it was not set up on (request 128).
- Make the paper bend in flight, so that a blank sheet falls as a real one does, by a model that also holds for folded planes. The owner on 2026-12-12 ([requests 186, 187](REQUESTS.md)): the aim is a realistic model for all kinds of folded shapes, and larger changes to the flight model are allowed for it; bending paper is on by default at the end and is drawn; the order is docs first, then his measurements, then the model.
- Fold as with real paper (request 134): the squash fold and the fold lines of all seven axioms are added, each correct by how it is built, without a solver. Tape, cuts and a weight are not decided ([step 6](#step-6-more-folds)).
- The look of the interface comes last, after quality and release work, in design passes ([step 8](#step-8-the-look-of-the-interface)); low priority (request 136).

Each step names what it closes, which paths it owns and how it is checked. The step numbers are names; the order of the work is in [The order from here](#the-order-from-here). The rules of [D16](#d16-contracts-first-and-one-owner-per-file) hold: one owner per file, at most four agents that build at the same time, branches merge in bundles after one full run of `tools/check`, and each bundle gets one review and a fix round. The live state of each round is in [STATUS.md](../STATUS.md).

### Where the project stands

State on 2026-12-12, 17:00, after bundle 11.

**On `main`**, which is what the owner runs: the gallery, the fold screen and the throw screen, as a native program and in the browser. Eight planes are built in. The flight is a stiff plane by default, with a switch for bending paper. One hall for flight and picture, a replay, saving.

- Since bundle 5 (9868640): "Throw again" puts the plane back into the hand and "Repeat the throw" throws once more; the throw screen turns and zooms its own view in every phase; nothing moves under the pointer; the top speed is 25 m/s. In the flight, the air pushes a turning plate sideways (D103) and its loads on the bending shapes are renewed every step (D104).
- Since the fold bundle (ba980fe): the fold engine has fold lines from two alignments (D108), the squash fold as two steps (D109) and a rule that reads from the paper where the tip of a reverse fold opens (D110). Below a smallest size one message replaces the screens (D111).
- Layers hang on each other at their creases (9e67bdc, D102).
- Since the flight bundle (2026-12-12): the mesh solved with exact angles is the tests' reference for bending (D105), and experiments E2, E3 and E4 are reported in [flight/next-model.md](flight/next-model.md); no flight changed. `tools/check` runs its tests side by side: 22 minutes on a quiet machine against 65 to 80 before ([request 147](REQUESTS.md)).
- Since bundle 7 (2026-12-12): `paper-cli` writes the crease pattern of a plane as a FOLD file; the corpus of 14 unseen planes was flown as a blind test ([flight/corpus.md](flight/corpus.md)).
- Since bundle 8 (73a052a, 2026-12-12): the fold screen has the tool "Align" for fold lines from two alignments, the squash fold and the choice where a tip opens (D112, D113), with the advanced tools behind one button and each tool's key on its button. In the flight, the energy guard also judges the force of the turning air, after a random throw gained energy (weakness 132: fast tumbles are not validated). The flow simulation of experiment E1 is in `tools/flow-sim/`, with its results written up as [research page 18](research/18-flow-simulation.md).
- Since bundle 9 (7a6391c, 2026-12-12): the points that the fold tools' fix round had found in its own work are fixed: with "Mirror" on, the second fold of a pair made with "Align" comes from a search of its own; a reverse-fold step that no longer fits after an edit says so and can be placed again; the list "What the line does" lies in columns on a low screen (weaknesses 129, 139 to 141 stay).
- Since bundle 10 (25d4705, 2026-12-12): in the Shape step the corner bend is marked on the plane in its shape (D114); a keel opened and set back no longer shows "changed"; the mirror line shows on the plane; a tap on an off button says why. On the throw screen the line under the speed slider names no speed above the slider's top, and a stiff plane that folds up is drawn folded up. The arrows for weight, lift and drag are designed (D115), not built.
- Since bundle 11 (95353b2, 2026-12-12): the Zero Fighter, Takuo Toda's record plane of 29.2 s, is a fold program of the corpus, folded from A5 in 29 steps ([folding/zero-fighter.md](folding/zero-fighter.md)); the program opens it with `--program`. It is no plane of the gallery yet, and its nose lock is an approximation (weaknesses 145 to 148).
- Checks: all ten parts of `tools/check` passed on each merge, the last with 1,538 tests, 950 of them again on OpenGL, and the browser tests, in 24 minutes on a quiet machine.

**The owner's test of this state** (evening of 2026-12-12, [requests 159 to 177](REQUESTS.md#the-owners-test-of-2026-12-12-evening)): he likes the flight of the dart. He wants the controls on the plane in the view in the Shape step and on the throw screen, no bottom bar, a fold made by dragging a corner onto a crease, and the system's file dialog. A stiff blank sheet thrown at 18° and 7.5 m/s ends vertical, which he finds unreal; with bending paper the fall looks better to him, but no bend is seen. [The order from here](#the-order-from-here) is built on these remarks.

**On `main`, but not repaired:**

| Round | What it changes | State |
|---|---|---|
| The flow simulation (experiment E1) | A tool, `tools/flow-sim`, that computes the air around a falling plate section | On `main` since 2026-12-12 as it was run, with its state in [its README](../tools/flow-sim/README.md): three of its results hold, three do not, and the tool fails three checks of its review. Its runs (3.2 GB) are in `tools/flow-sim/out/`, which git ignores; the key tables are in `tools/flow-sim/results/tables.txt`. The repairs come before any further run |

No row of rank 1A is left in [the ranked list](WEAKNESSES.md); one row of rank 1C stays (how paper bends inside a part).

**Not known yet:**

- Whether the flight model holds for planes it was not set up on. The corpus (14 planes, 32 expectations) was flown on 2026-12-12 as a blind test: 22 hits, 8 misses, 2 not decided ([flight/corpus.md](flight/corpus.md)). It does not decide the question. The 18 entries about our own changes to the dart (16 hits) check that the code follows the first-order physics it implements. Of the 14 entries about book planes, 6 hit, and seven of the other eight hang on the trim rule: three book planes are nose-heavy in the model, and at the first elevator rise that balances them they glide 27° steep. No entry is a measurement; a measured flight of an unseen plane (the Very Easy) would decide.
- How paper bends inside a part (the one row of rank 1C). No method is chosen: experiment E2 passed 16 of its 17 rows and E3 missed on two presets, so D106 stays open and the program keeps its linear shapes ([flight/next-model.md](flight/next-model.md)).
- Whether a dropped flat sheet turns over. The flow simulation says yes in 4 of 5 runs, the owner's memory says no; his experiment 6 decides it.
- What a thick folded front edge does to the air. The model sees every surface as a thin plate (request 131).
- Which of the books' squash folds the two steps of D109 cover on real planes: the list is in [folding/fold-moves.md](folding/fold-moves.md#the-squash-folds-of-real-planes); one of these planes, the Zero Fighter, is folded as a corpus program to its last step (bundle 11), with one step as an approximation.
- The owner's measurements 1 to 7 ([flight/measurements.md](flight/measurements.md)) are open; the model's paper values and the keel's rest angle wait for them.
- The CI workflow has never run: the remote exists since 2026-12-11, and nothing is pushed until the owner says so. A bending flight in the browser costs about three times its budget.

### The order from here

Revised on the evening of 2026-12-12 ([request 178](REQUESTS.md)), after the owner's test of bundle 11 ([requests 159 to 177](REQUESTS.md#the-owners-test-of-2026-12-12-evening)). The five items that stood first before are done: bundles 4 to 11 are on `main` ([Where the project stands](#where-the-project-stands)). What they left open is in the rows below.

Three rules set the order:

- **Landing comes before building.** A crate or a screen's folder with an unmerged branch gets no new building round. A branch that has had its review and its fix round and waits only for its bundle's check counts as landed for this rule: the next round builds on top of it. Designs, research and measurements may run beside it.
- **What the owner asked for last comes first**, where a player sees it in normal use. His evening test asks for one thing in all three screens: the controls sit on the plane in the view, and a press means the same everywhere (on the paper it acts, beside it it moves the camera).
- **A change to the flight waits for its cause, and a constant waits for its measurement** ([How the plan chooses its work](#how-the-plan-chooses-its-work)). The owner measures on 2026-12-13 ([request 177](REQUESTS.md)).

**Three phases** (owner, 2026-12-12, [request 188](REQUESTS.md)). They say where the main effort is, not what may run: the lanes below own different folders, so work of a later phase starts beside an earlier one whenever its lane is free and it waits for nothing.

| Phase | What | Rows of the order |
|---|---|---|
| 1. Interface (now) | The tools, widgets and animations of the three screens and what the scene shows; a little rendering | 1, 1a, 3, 3a, 4, 5, 8, 9 |
| 2. The flight model | The model on one page, the code brought into the model's shape, the owner's measurements, then the model refined for all kinds of folded shapes, with what has not been tried yet (the flow simulation's findings among it); at its end the bend is drawn and bending is the default | 6a, 7, 10, 11, 6 |
| 3. Aesthetics | The hall as a cozy place, sound, then the look of the interface | 12a, 13 |

Quality and release (row 12) lies between phases 2 and 3. Three things of phases 2 and 3 do not wait for phase 1: the flight docs and the refactoring's first round (row 6a) start at the usage reset beside the interface rounds; the owner's measurements come when he makes them; the hall waits only for his target pictures.

**Lanes.** A lane is one folder that only one builder may change at a time. Inside a lane the rounds run one after the other; the lanes run side by side, with at most four builders at once. The names (T4, S8 and so on) are the rounds of [STATUS.md](../STATUS.md).

| Lane | First | Then | After that |
|---|---|---|---|
| Throw screen (`throw_stage/`, the shell's layout) | T4: the throw's controls in the view, no bottom bar | T5: what the flight shows (the bend drawn, the arrows for weight, lift and drag) | The camera views ([Later](#later-wanted-but-in-no-step-yet)) |
| Fold and shape screen (`fold_stage/`) | S8: the fold screen's four remarks | S9: handles in the view of the Shape step | S10: one fold gesture in place of the line tools; the Zero Fighter in the gallery; then the fold animation with bending paper |
| Flight (`paper-flight`) | P1: the blank sheet, an investigation | Tests for the gaps of the mutation run | What the owner's measurements decide |
| Saving (`storage/`) | F1: the system's file dialog | | |
| Designs and docs (no code) | D4: [TRY-IT.md](TRY-IT.md) rewritten as a guide to what the program can do (request 179), when bundle 12 is on `main` | The design of the fold animation with bending paper | The page of all stored pictures, the rest of the docs audit |

**The order.** A row starts when its lane is free and the rows it names are done.

| # | Work | Requests and weakness rows | Why here | Done when |
|---|---|---|---|---|
| 1 | Bundle 12: rounds T4, S8 and F1 | Requests 159 to 161, 165 to 168, 173, 175, 176; weaknesses 11, 13, 31 | The owner's newest remarks, each seen in normal use; three lanes, so they are built side by side | Each round has had its review and its fix round; all ten checks pass; the owner has new builds and [TRY-IT.md](TRY-IT.md) says what to try |
| 1a | D4: [TRY-IT.md](TRY-IT.md) rewritten as a whole | Request 179 | The owner tests from this page, and three rounds change what it describes; one writer after they land, not three beside each other | The page is ordered by screen and feature, explains each feature, and its list of what is new names bundle 12 |
| 2 | P1: why the stiff sheet ends vertical, why the bending sheet dives at 14 m/s, why no bend is seen | Requests 170 to 172 | It changes no screen and runs beside row 1; its answer decides rows 4 and 6 | **Done 2026-12-12** ([requests 170 to 172](REQUESTS.md)): the stiff sheet dives along its own plane because the lift of a turning sheet turns its path with its nose; the bending sheet is let go bent by 126 mm, far outside the range of the linear shapes; a bend inside a part reaches neither the card nor the picture. Nothing is tuned. The page `docs/flight/blank-sheet.md` lands with bundle 12 |
| 3 | S9: hinge angles and bends are dragged on the plane in the Shape step; a key for "Bend a corner" | Requests 162 to 164 | The owner's largest remark on the Shape step; it waits for S8 only because both change `fold_stage/` | A drag on a handle changes the plane at once; a picture lets the owner decide about the left panel (request 164) |
| 3a | S10: one fold gesture. Paper is taken at a corner or an edge and laid onto a corner, a crease or an edge; a second tool draws a line; the tool "Align" goes, its folds are reached by the gesture | Requests 180, 173, 160; weakness 13 | The owner did not understand "Align"; the tools are named for the geometry of the line, not for what the hand does. A design with pictures first, because it changes the tool row and the keys | The owner has seen the pictures and agreed; then built in the fold lane after row 3; every preset folds from a blank sheet by the gesture alone |
| 3b | Moves: the program stores a mirrored pair and a squash as one group | Requests 194, 195 | The program stores flat steps, so the app works out again which steps were made as one move (`fold_stage/reopen.rs` recognises a squash by rebuilding its hinge). The owner wants the group stored, and no group that contradicts itself to be writable | **Design first, types before code, together with S10's design** (a gesture makes a move): a group holds what generates its steps (one step of a mirrored pair, the hinge of a squash), and its steps are derived, so no illegal group can be written; a decision record; what the step list, undo, "Delete this step" and the refusal texts do with a group. **Then the build:** `FoldProgram` holds moves, the flat steps are derived where the engine and the exports need them, the plane file's format becomes 2 and reads 0 and 1 by taking each step as a group of one, session logs likewise. Every preset and every stored program folds to the same packet as before |
| 4 | T5: what the flight shows. The bend of the paper is drawn; the arrows for weight, lift and drag ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does)) | Requests 172, 82; weakness 33 | Both draw on the flying plane, in the folder that T4 frees; the bend needs P1's answer first | The card names how far the paper bends inside a part; a section "Simulation" in the left panel, closed at the start, holds the few switches for trying things (first "Paper bends" and the paper's stiffness; [request 186](REQUESTS.md)); the arrows are as D115 says. The bend drawn inside a panel is not in this round: it changes `PlaneGeometry` (D9) and comes with the method of D106 (row 6) |
| 5 | One review of what a player sees, on the built program, across the three screens; with it the random player's long hunt and the Firefox run | | Depth before features ([request 125](REQUESTS.md)): all three screens change how a press is read | The review's findings are fixed, one fix round per screen |
| 6 | The flight model, refined: a realistic flight for all kinds of folded shapes. The blank sheet, the trim rule that most book planes miss on, how paper bends inside a part (D106); then the bend is drawn and bending is on by default | Requests 187, 186, 170, 171, 74, 128 | After rows 6a and 7, in the owner's order. Larger changes are allowed; an approach with a breaking weakness is replaced, not patched | The owner's two throws are tests with targets from a source; the validation table and the corpus flights are not worse; the darts he likes fly as before or the change is stated |
| 6a | The flight model on one page, and the code in the model's shape | Requests 184, 185, 188 | The owner reads six pages and cannot tell what the model is: the stiff core, what is attached to it, what is only planned. Approved in principle on 2026-12-12, with fewer steps than the nine of [research page 19](research/19-flight-code-structure.md). Docs first, because that needs no measurement | **Docs:** `model.md` starts with one table of every part of the model and its state; `next-model.md` and `flexible-plane.md` hold only what is open, their built parts are in `model.md` and their history in the archive. **Code, four rounds, each proved by a dump of all flights that stays byte-identical:** (A) the dump tool, beside the docs (built: `crates/paper-flight/tests/flight_dump.rs`, see the crate's README, "The flight dump"); (B) the air's force in one place: one type with a field per term, one function that sums it for stiff and bending flight, switches for terms as a value in place of the test-only hooks; (C) the derivative without side effects, per-surface loads from the force model, the kinds of flight as one type (this changes the crate's interface, so `paper-app` and `paper-cli` change with it), and one rule for derivatives ([request 189](REQUESTS.md)): a function and its derivative are returned together, and one test helper checks every such pair against central differences; (D) the files moved into modules named after the parts of `model.md`, and the experiment code moved out of the flight crate as [request 191](REQUESTS.md) settles: experiments that only use the model into a crate of their own, `paper-lab`, with the flight crate's inside opened by a feature that changes visibility only; experiments that change the model onto git branches `experiment/<name>`, E4 first; a decision record for the new crate. B, C and D follow each other, because they change the same files; they run beside the other lanes |
| 7 | The owner's measurements, read and used | Request 177; [measurements](flight/measurements.md) 1 to 7 | They decide what no run of the model can: whether a dropped sheet turns over, whether the model holds for the Very Easy, the paper's stiffness, the keel's rest angle (slice 4d) | Each measurement is written up with what it changes |
| 8 | The fold animation with bending paper: the flap curves while it turns, the turn-over looks like a page turned | Requests 174, 9, 101 | Asked for as "nice to have"; a design first, because how a flap of several layers bends and what the renderer pays for it is open | The design has passed a review; then it is built in the fold lane after row 3 |
| 9 | The Zero Fighter as a plane of the gallery | Weaknesses 145, 146 | The first record plane; its fold screen part needs the fold lane after row 3 | It is in the gallery and its click list folds by hand |
| 10 | Tests for the ten gaps of the flight mutation run | | Cheap, files of its own; whenever the flight lane is free | The gaps the report names are caught |
| 11 | The flow simulation's repairs, then its findings used | Requests 127, 149, 188 | They need a rented machine, which the owner decides. Repaired, the tool is a reference where nobody measured: lift, drag and moment of stiff shapes held at fixed angles, a plate with a folded front edge | The tool passes the three checks of its review; its first use against the model is reported |
| 12 | Quality and release | | Before any work on the look; see [step 7](#step-7-quality-and-release), with the page of all stored pictures and the rest of the docs audit | See step 7 |
| 12a | The hall as a cozy place, and sound | Requests 182, 183, 11 | The owner drives it himself: [the proposal with renders](aesthetics/README.md) is written; he makes target pictures and example sounds from it. It waits for those, not for the rows above; it owns `paper-render`, a lane of its own | The same views rendered again look like the chosen target; the whoosh and the thud play natively and in the browser |
| 13 | The look of the interface | Request 136 | Last: the interface is functional, which is what it has to be now | See [step 8](#step-8-the-look-of-the-interface) |

In the night to 2026-12-13 rows 1 and 2 run. Row 3 starts when S8 hands back. Row 4 and the design of row 8 start if the weekly usage allows it (the owner's budget for the night is 98 %; the reset is Sunday 12:00). The rest follows after the reset.

### How the plan chooses its work

The owner's rule of 2026-12-11 ([request 125](REQUESTS.md)): weaknesses are ranked by importance and by how feasible a fix is, and solved in that order as far as they can be; no model is fitted to its tests; and the work does not hold on to one model that has a breaking weakness.

**Ranking weaknesses.** Every known weakness of the program is one row of [the ranked list](WEAKNESSES.md), whatever found it: the owner's test, a review, an audit, a known limit of a model. Importance is what a player sees or what it blocks: 1 = wrong or broken in normal use, 2 = visible in normal use but the program still does its job, 3 = seen only in rare cases or by a reader of the code. Feasibility is the size and the risk of the fix: A = a round of one agent with a known cause, B = several rounds or an unknown cause, C = needs a new method or a measurement that does not exist. Order: 1A first, then 1B and 2A, then the rest; a 1C is not left alone but gets an experiment that turns it into a B or shows that it stays. A row leaves the list when its fix is on `main` and checked.

**Choosing a model** (flight, bending, folding):

1. A target comes from a measurement or a source, not from what the model gives today. Targets are split: some a model may be tuned on, the others it must meet without tuning. A model that meets only the first kind is fitted, not right.
2. A constant without a source is named as a fit, with the cases it was fitted on. More fitted constants than fitted targets is a warning.
3. Each approach states beforehand the test that would break it. When that test fails, the approach is replaced or cut back to where it holds; it is not patched with one more special rule.
4. Before a slice builds on an approach, a cheap experiment in the real program checks its main claim. The first design of the next flight model was written without a build and failed its review on three points ([step 3](#step-3-the-flight-model-designed-before-it-is-built)).
5. At least one other approach stays described well enough to switch to, with what it would cost.

### Step 1: land what is running

Done. Bundles 1 to 3 are on `main` (b386dfb, 8551b01, 27acd35): one hall for flight and picture, the plane's look (the keel's gap, the tail, shadows), the measurement page for the owner's experiments, research pages 14 and 16, the session log, the library.

### Step 2: the owner's test, the interface

Each round has its own folder of `paper-app` or its own paths.

| Round | Does | Rows | Owns | State |
|---|---|---|---|---|
| Plane page and saving | One main button on a plane's page, the step tabs open the shown plane, saving asks for a name, rename in the normal view, a quit button | 90 to 94 | `gallery/`, `core/`, `storage/` | On `main` (f636207) |
| Fold screen tools | Tools as free buttons over the view, the four line tools on the keys 1 to 4, Enter folds, reverse fold and tuck can be found, the crease pattern can be magnified, the plane shows which fold a slider moves | 95 to 100, 102 | `fold_stage/` | On `main` (f636207) |
| Throw loop | Set up, fly, timeline and "throw again" in one place; a button that repeats the last throw; turn and zoom the camera; the camera no longer makes a climbing plane look faster; the rule that no control moves under the pointer, written into [interface](interface/README.md); "balanced" reworded | 78, 81, 83, 84, 86 to 89, 104 | `throw_stage/` | Built; bundle 5 |
| Layers that meet | The keel's two walls touch, and wing and keel stay joined at the tail | 105, 106 | `paper-render/src/mesh/` | On `main` (9e67bdc) |
| Throw controls in the scene (round T4) | A press on the plane throws, a press beside it moves the camera; an arrow at the plane sets angle and strength by dragging and replaces the blue line; Shift and drag scrubs the replay; no bottom bar in any screen, the timeline floats over the view | 85, 165 to 168, 175 | `throw_stage/`, `core/screens.rs`, `ui/layout.rs` | In work since 2026-12-12, 21:10 |
| The fold screen after the evening test (round S8) | One key press per mirrored pair in "Folded step by step"; "Other folds" explains itself; the "Advanced" list opens at its button; a corner dragged onto a crease or an edge folds | 159 to 161, 173 | `fold_stage/` without the Shape step | In work since 2026-12-12, 21:10 |
| Handles in the Shape step (round S9) | Hinge angles and bends are dragged on the plane, with the result shown at once; a key for "Bend a corner"; a recommendation on the left panel | 162 to 164 | `fold_stage/shaping.rs`, `bench.rs` | After S8 |
| The system's file dialog (round F1) | "Save to a file" and opening a file ask the system for its dialog in the native program | 176 | `storage/`, `core/saving.rs` | In work since 2026-12-12, 21:10 |
| What the flight shows (round T5) | Arrows for weight, lift and drag on the flying plane and in the replay; the bend of the paper is drawn (request 172) | 82, 172 | `throw_stage/`, one function in `paper-flight` | After T4. The arrows are designed ([D115](interface/README.md#d115-arrows-for-weight-lift-and-drag-show-why-the-plane-flies-as-it-does), bundle 10), not built; the renderer needs no change |
| The bend picked on the plane | The corner bend of the Shape step is marked on the plane in its shape | 103 | `fold_stage/` | On `main` (bundle 10, 25d4705; [D114](interface/README.md#d114-a-bend-line-is-marked-on-the-shaped-plane)) |
| A page of all stored pictures | One docs page that shows the 65 pictures the tests compare, as the base for mock-ups (request 134) | 134 | `docs/interface/` | Not built; bundle 4 redrew many of the pictures |

Check: each round replays a recorded session and adds a test per remark; each bundle gets a review and a fix round; after bundle 5 one review of what a player sees, on the built program. After each bundle the owner gets a native build, a web build and a new [TRY-IT.md](TRY-IT.md).

Not in this step: the turn-over animation as a page turn (row 101, [Later](#later-wanted-but-in-no-step-yet)) and a tutorial for the direction of a crease (row 95, in step 7).

### Step 3: the flight model, designed before it is built

Done. The design is [flight/next-model.md](flight/next-model.md) (D103 to D107), written from a review and from two rounds of experiments in the real model, after a first design without a build had failed its review ([archive](archive/next-model-first-design-2026-12-11.md)). It decides what the runs proved: one force of the air on a turning plate (D103), the air's loads renewed every step (D104), an exact solver as the reference of the tests (D105). It leaves open how paper bends inside a part (D106), with the test a method must pass, and states that the air does not see bending inside a chord (D107).

Still open from the design's questions: whether a fold gets a second stiffness for closing and where its rest angle comes from ([page 13](research/13-paper-stiffness.md); waits for the owner's measurement), and the browser's budget: a bending flight costs about 0.6 s per second of flight against a budget of 0.2 s ([interface, D73](interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)). The owner allowed more compute for realism natively (row 123); the browser keeps its budget until slice 4e has measured it.

### Step 4: the flight model, built in slices

Each slice is one round, merges alone or in a bundle, and brings the tests of its target. No slice merges if a preset that flew well flies worse without a stated reason.

| Slice | Does | Rows | State |
|---|---|---|---|
| N1 | The air's force on a turning plate ([D103](flight/next-model.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)): a dropped blank sheet no longer turns over | 65, 67, 74 in part | Built, reviewed, fixed; bundle 5 |
| N2 | Hard throws do not depend on the step: the air's loads on the bending shapes are renewed every step. The mesh stays 12 mm ([D70](flight/flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated)) | 80 | Built, reviewed, fixed; bundle 5 |
| N3 | The mesh solved with exact angles as the reference of the tests (D105) | 113 | Next, after bundle 5 |
| E1 to E3 | Experiments before 4c. E1: a falling and a thrown sheet in a flow simulation in two dimensions, against the model ([request 127](REQUESTS.md)). E2, E3: the two candidate methods of D106 against its test | 74, 75 | E1 runs; E2 and E3 after N3 |
| 4c | Paper bends inside a part: waits until a method passes the test of [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet) | 74, 75 | Waits for E1 to E3 |
| 4a | The paper's values (bending stiffness along and across the fibres, fibre direction, fold stiffness) become optional fields of `paper` in the fold program file; the default is the premium paper | 116 | Not started; small |
| 4d | Folds: a second stiffness for closing, the rest angle | 111 | Waits for the owner's measurement |
| 4e | A cheaper air model for bending flight in the browser | | After 4c |
| 4f | The throw screen flies with bending paper by default and without a switch in the normal panel (owner, [request 186](REQUESTS.md)); the bend is drawn inside a panel; trim of the presets again | 47, 186 | Last: it needs 4c, because a hard throw of a blank sheet bends outside the range of today's shapes, and 4e for the browser |

Open inside this step, each with a row in [the ranked list](WEAKNESSES.md): the torque of the carried air on a turning plate is left out (it changes nothing in plane flow; on sloppy throws it moves the bank both ways, and the bands it is held against are the model's own, so a measurement must decide); the distance of a hard throw near 25 m/s changes by metres within 1 m/s; a tumbling plate sinks faster than measured (0.74 of its speed against 0.35 to 0.70).

### Step 5: planes

| Part | Needs | When |
|---|---|---|
| A corpus that tests whether the model holds for planes it was not set up on ([request 128](REQUESTS.md)): planes from the books that played no part when the constants were chosen, each with what its source says about its flight (kind of flight, speed, time, distance, trim); constructions of our own whose answer physics gives (weight moved forward, more dihedral, a longer or shorter wing, the rear bottom corner of the keel pushed in with a reverse fold of 10, 20 and 30 mm, request 132). The test is written before the planes are flown, and a miss is reported, not tuned away. Each plane is listed with the thickness of its front edge and the number of layer steps on its wing, so that a miss that grows with them shows (request 131) | The survey is done: 56 planes, 21 fold today. Very Easy and Javelin (Collins) are in the first batch | After bundle 5 and N3 |
| Lift, drag and moment of stiff planes from a flow simulation, held at fixed angles, as a reference for shapes nobody measured ([request 127](REQUESTS.md)): first the dart, against the measurement of Schlüter and Ng. Before that, as a section in two dimensions: a plate with its front folded over two, four and eight times against a plain plate, for lift, drag and where the force acts ([request 131](REQUESTS.md)) | Experiment E1 must work on plates first; larger runs need a rented machine, which the owner decides | After E1 |
| Suzanne corrected: the wing fold ends where Collins's rule puts it, the dihedral varies along the wing ([page 15](research/15-books.md)) | A real Suzanne folded once to confirm the 57 mm | With the corpus |
| The weighted sheet: a sheet with its leading edge folded over many times, the test plane of Li and others (the test fixture `weighted-plate` exists; on A4 it takes 11 to 12 folds of 10 mm); the model's simplest test and a first plane for a player | N1 on `main` | After bundle 5 |
| The classic dart's keel stands open as a real one does | The rest angle from the owner's measurement | After the measurement |
| The Zero Fighter and the Sky King, the record planes | The squash fold (step 6); for the Sky King also what its source says about tape | The Zero Fighter folds in the engine to its last step (bundle 11, 2026-12-12; [folding/zero-fighter.md](folding/zero-fighter.md)), with its nose lock as an approximation (weakness 147). Not yet a plane of the gallery (weakness 146), and the fold screen cannot make three of its steps by hand (weakness 145). The Sky King: not started |
| The Zip Dart: only with its mini-wing fold or a real one to compare | A real one | Open |

### Step 6: more folds

<a id="step-6-decide-on-more-folds-tape-and-cuts"></a>The owner decided on 2026-12-11 ([request 134](REQUESTS.md)): the squash fold is added; the fold lines of the other axioms come as folding aids, from as few principles as possible; no solver. Folding in the program is folding as with real paper, so each step is correct by how it is built, and the steps are to be as universal as that allows. The fold engine's part is on `main` since 2026-12-12 (ba980fe); the fold screen and the export are not built.

| Part | Does | Owns | State |
|---|---|---|---|
| Fold lines from alignments | One type in place of a variant per axiom: a fold line has two degrees of freedom, and an alignment uses up one or two of them (a point onto a point, a line onto a line; a point onto a line, a line onto a point, a line onto itself, a point on the fold). The pairs are the seven axioms of Huzita and Justin; Lang proves that there are no others ("Origami and Geometric Constructions", pp. 43 to 45, in the library). Axiom 6 needs the roots of a cubic | `paper-fold` | Built in the engine ([D108](folding/aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)) |
| The squash fold | Two steps that the engine has: a reverse fold of the flap on a line through the hinge's point, then a fold over the hinge. The first design, a step of its own, was given up for it after its review. The real squash folds of the books are listed with it | `paper-fold` | Built in the engine ([D109](folding/fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)) |
| The fold screen | The extra constructions and the free line behind one button for advanced tools; every tool has a number key, shown in a corner of its button; the squash fold; a choice where a line or a tip has several candidates | `fold_stage/` | Built (bundle 8, 2026-12-12): [D112](folding/aligned-lines.md) and [D113](folding/fold-moves.md); reviewed (R30) with a fix round; two more fix rounds (F32, F33, with review R32; bundle 9) for the mirrored aligned pair, the sentence of a stale reverse-fold step, and the moves list on a low screen. Left: weaknesses 129, 130, 139 to 141 |
| The crease pattern from the command line | `paper-cli` reads a fold program and writes the crease pattern as a FOLD file; the engine writes that format already | `paper-cli` | Built (2026-12-12): `paper-cli --preset <plane> --export-fold <file>`, see the [crate's README](../crates/paper-cli/README.md). The writer leaves out fields the format recommends (`faces_edges`, `edges_faces`, `faceOrders`) |
| An outside solver as a check | A test tool, not a part of the program: Flat-Folder computes every flat-folded state of a crease pattern; the engine's layer order must be among them. Runs on this machine only. Its licence and its input format are not checked yet | `tools/` | Not started; it needs the layer order (`faceOrders`) in the FOLD file first |

Rejected by the owner: one general step whose layer order is found by search (request 133). It would also have been the way to read a crease pattern from a FOLD file; that import stays under [Later](#later-wanted-but-in-no-step-yet).

What the survey of 56 planes says: 21 fold today; 14 need a squash fold (the Zero Fighter, the Sky King, eight designs of Collins, two of Toda among them), 2 a rabbit ear, 1 a waterbomb collapse; 3 need tape, 1 a cut. Which of these the two steps cover, and which stay out with the reason, is in [fold-moves.md](folding/fold-moves.md#the-squash-folds-of-real-planes).

Not decided:

| Addition | Opens | Cost |
|---|---|---|
| Tape, as "these layers are held together" | Suzanne as flown (16 strips), a keel held shut, which the record planes rely on | Small in the structure model; a new tool on the fold screen |
| A weight (a paper clip) | Trim without folding, the taped glider of Li and others | Small |
| Cuts | Elevators and flaps cut into the trailing edge | Large: the sheet stops being one convex piece per part |

Claude's recommendation: tape after the squash fold, because the record planes need both; then the weight; cuts last.

### Step 7: quality and release

- Reviews still owed: G3, P2, A4, E4, B6, D3.
- The owner tests in the browser; the interface's share of a browser frame (request 62).
- Throwing by a flick on touch and with the mouse (request 54).
- A short tutorial for the first fold (row 95).
- A newer Rust with `rust-toolchain.toml` (request 66).
- A GitHub remote, so that CI runs for the first time ([request 37](REQUESTS.md#open-with-the-owner)). Its jobs include a Windows build and the check of dependency licences, advisories and sources (`deny.toml`); neither has run on GitHub. The licence check also runs in `tools/check` on this machine.
- Hosting of the web build ([request 36](REQUESTS.md#open-with-the-owner)).
- The Steam release, later, when the owner says it is relevant ([architecture: a later release on Steam](architecture/README.md#a-later-release-on-steam), [request 38](REQUESTS.md#open-with-the-owner)): store services behind the platform interface, controller input, sound, display settings.

### Step 8: the look of the interface

Not started, and last in the order. The owner on 2026-12-11 (requests 134, 136): the interface is grey and blocky and is to be improved in design passes, but it is functional, as it should be; the look has low priority and comes after everything else, quality included. Until then the stored pictures serve as mock-ups. A design pass takes the page of all stored pictures (step 2) as its base, changes one thing across all screens (the type, the colours, the shape of buttons and panels, the spacing), and shows before and after side by side for the owner to choose. The direction that exists is in [interface](interface/README.md). The passes start after step 7.

### Later: wanted, but in no step yet

Items that are not built and that the owner still wants. None has a step; each gets one when the steps above leave room.

| Item | What it needs | Rows |
|---|---|---|
| Camera views on the throw screen, and a calmer follow camera: the thrower's own view, a follow view that does not react to every small move, a view fixed at the place of the throw, a view that waits where the plane lands; more slow motion. Low priority (owner, 2026-12-11) | The throw loop on `main` (it adds zoom and turning); then one round in `throw_stage/camera.rs` that measures and tries the algorithms of [research page 17](research/17-camera.md) on recorded throws | 129, 130 |
| Bending paper in the fold animation: the flap curves as real paper while it turns, and the turn-over looks like a page turned from its corner. Asked for again on 2026-12-12 (request 174): it is row 8 of [the order](#the-order-from-here) now, with a design first | The owner's view: a bending model of its own, made to look right, apart from the flight's ([folding, D5](folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) names a spring mesh) | 9, 101, 174 |
| An air model for thick folded fronts | First the two measurements of step 5 (the corpus listed by front thickness; the folded plate in the flow simulation); a model only if they show a miss that grows with thickness | 131 |
| Ground effect: more lift and less drag near the floor | A formula with a source ([research page 14](research/14-dart-aerodynamics.md) reads Phillips and Hunsaker) | |
| Wind and an outdoor scene | Wind in the flight model, a second scene in the renderer | |
| FOLD import (export exists) | A reader for the FOLD format in `paper-fold` (`fold_file.rs` only writes); a FOLD file holds a crease pattern, not the steps of a fold program, so the reader must find the steps or refuse the file | |
| Wind tunnel view: the plane held in an air stream, with streamlines drawn from the velocity field of the vortex lattice. Not essential to the game for now (owner, 2026-12-10) | The velocity at a point from `paper-flight`, drawing in `paper-render` and `paper-app` | 22, 42 |

### Story mode: an idea, not planned

The owner's idea of 2026-12-09 for turning the sandbox into a game, once folding and flight work well ([request 28](REQUESTS.md#interface-and-game)): a guided mode that leads the player through a few planes with some background story, for example how the world records improved over time. The player folds each record plane with guidance, throws it, and later designs planes of their own.

What it needs, measured against `main`:

- **Guided folding reuses the fold program.** A lesson is a fold program plus a text per step and a goal for the throw, in a file of its own. The fold screen then needs one more ability: show the next step of a given program as a target and check the player's fold against it. Fold lines by landmarks ([D7](folding/README.md#d7-fold-lines-are-defined-by-landmarks)) already allow that check.
- **Goals reuse the flight result.** Distance, time aloft and the flight class are computed for every throw.
- **Record planes need more fold operations.** Reverse folds and tucks exist ([D43 to D45](folding/tucks-and-reverse-folds.md)). The Sky King and the Zero Fighter need the squash fold, which is in design; Suzanne needs tape, which is not decided ([step 6](#step-6-more-folds)).
- **The history is researched.** [Research: records](research/01-records.md) and [planes and throws](research/08-planes-and-throws.md) hold the record holders, dates and distances.
- **Named designs by other people** need the same legal check as a [release on Steam](architecture/README.md#a-later-release-on-steam), more so when they carry a story.

### What the owner does

The one list of what waits for the owner, written at the close of the session of 2026-12-12 ([request 158](REQUESTS.md)) and revised that evening after his test.

**To test**

1. The builds of the night to 2026-12-13 (bundle 12 and what lands after it): [TRY-IT.md](TRY-IT.md) names the items once the bundle is on `main`. The builds of bundles 9 to 11 he tested on the evening of 2026-12-12.

**To measure or to make**

2. Experiment 6 of [flight/measurements.md](flight/measurements.md): does a dropped flat sheet turn over? The flow simulation says yes in 4 of 5 runs, the owner's memory says no.
3. Measurement 1 of [the corpus page](flight/corpus.md#what-the-owner-can-measure): the elevator's rise and the glide of a real Very Easy or Javelin ([request 128](REQUESTS.md)). It is the first measured flight of a plane the model has not seen.
4. A free flight filmed from behind, for the sideways motion (weakness 134); it also decides whether the left-out term of weakness 133 comes back.
5. Experiments 2 (the coin at place B) and 5 with a camera.
6. A real Zero Fighter folded from the book, with a photo of the nose after step 9.2 and after step 9.3 (weakness 147).
7. A real Suzanne folded once, to confirm the 57 mm of the wing fold; an A4 sheet with its front edge folded over 0, 8, 11 and 14 times.

Also to make, for the look: target pictures of the hall, made with an image generator from the renders of [aesthetics](aesthetics/README.md#making-the-target-pictures), into `docs/aesthetics/targets/`; example sounds into `docs/aesthetics/sounds/` ([request 183](REQUESTS.md)).

**To decide**

8. Whether the "Advanced" tools stay a list ([request 161](REQUESTS.md)). (Decided on 2026-12-13: the Shape step keeps its left panel with the sliders, without the list of steps, [request 164](REQUESTS.md).)
9. Whether anything is pushed. `main` is ahead of `origin/main` (5122dbc) by more than 350 commits; the CI workflow has never run. The reports in `.claude/reports/`, the library and `tools/flow-sim/out/` (3.2 GB) exist on the laptop only: whether the flow simulation's runs get a backup.
10. Five minutes, and it decides the stiff sheet's dive ([request 170](REQUESTS.md)): let a real A4 sheet go on edge, hanging plumb from the middle of a short edge with its middle 2.00 m up, filmed from the side, five times; then five times with the lower edge about 25 mm out of plumb; the same with a stiff A4 card, weighed. The model says the leaning sheet reaches the floor on edge after 0.65 s, 0.39 m to the side. If the real one turns flat and takes a second or more, a term of the model is too strong or one is missing. Also worth a film: the sheet thrown hard and flat. The steps are on `docs/flight/blank-sheet.md`, "What to measure", once bundle 12 is on `main`.
11. Whether a machine is rented again: the deciding runs of the flow simulation's repairs and the rest of the flight mutation run need one.
12. Whether `PaperStiffness` takes the plate value (1.7 against 1.9·10⁻⁴ N·m).
13. Where our own calculation scripts go: `library/scripts/` (291 files, 25 MB, none in git) moves to `tools/` by the rule of [request 149](REQUESTS.md); which of their outputs go into git.
14. Whether the OpenGL part of `tools/check` may be limited to the tests that draw; it repeats 950 tests and is half of the check's time (a proposal of the main session, not started).
15. Tape, a weight and cuts ([step 6](#step-6-more-folds)); hosting of the web build; the Steam paperwork.
16. The storage bucket of the rented machine on AWS (about 0.29 USD a month, [request 157](REQUESTS.md)): kept unless the owner says otherwise.

### Models and usage

Set by the owner on the evening of 2026-12-11 (request 136): for the night to 2026-12-12 the work runs until the weekly limit stops it, and he then spends a reset; the cap of 85 to 90 % that he had set in the morning does not hold for that night. Most of the usage was to be Fable's; later that evening he narrowed it (request 143): Fable only for hard reasoning and experiments, not for routine work or for building a settled design. He also offers a cloud machine for the night; it takes the work that needs only processors (builds, lints, the fold and flight tests, the flow simulation), while the picture tests and the browser tests stay on his machine, where the stored pictures were drawn. The usage reading is in [STATUS.md](../STATUS.md).

| Work | Model |
|---|---|
| Hard reasoning and experiments: a design whose answer is open, the review of a design, a physics experiment, a cause not yet known (owner, requests 136 and 143) | Fable |
| Building a settled design, fix rounds, code reviews of a diff | Opus |
| Planes of step 5, sorting, renames, routine research, measurements that only run a tool, drafting table rows | Sonnet |

## Milestones

<a id="m4-depth"></a>The first plan (milestones M0 to M4, written 2026-12-09 and 2026-12-10) is history: [archive](archive/roadmap-milestones-2026-12-09.md). Its open items are in [the plan from 2026-12-11](#the-plan-from-2026-12-11).
