# Roadmap and build plan

This page holds the plan: [the plan from 2026-12-11](#the-plan-from-2026-12-11), in seven steps, and the rules by which parallel subagents build it ([D16](#d16-contracts-first-and-one-owner-per-file)). A **round** is one task for one agent, with the paths it owns.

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

This is the plan. It replaces the milestones of the first plan, which are [in the archive](archive/roadmap-milestones-2026-12-09.md); every item of them that is not built and still wanted is in a step below or under [Later](#later-wanted-but-in-no-step-yet). The owner set the aims on 2026-12-11 ([request 122](REQUESTS.md)) and left the order to Claude:

- Polish the product that exists before adding to it: work through the owner's test of 2026-12-11 ([rows 74 to 110](REQUESTS.md#the-owners-test-of-2026-12-11)).
- Use the research he fetched ([pages 13 to 16](README.md#research)), and add planes from it.
- Make the paper bend in flight, so that a blank sheet falls as a real one does, by a model that also holds for folded planes.
- More kinds of fold, tape and cuts: not now, but decided on this page ([step 6](#step-6-decide-on-more-folds-tape-and-cuts)).

Each step names what it closes, which paths it owns and how it is checked. The rules of [D16](#d16-contracts-first-and-one-owner-per-file) hold: one owner per file, at most four agents that build at the same time, branches merge in bundles after one full run of `tools/check`, and each bundle gets one review and a fix round. The live state of each step is in [STATUS.md](../STATUS.md).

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

| Part | Closes | Check |
|---|---|---|
| Done (b386dfb): bundle 1: the throw screen keeps its rows (L1), the session log (L2), the split of `paper-flight` (RF-flight2), the Zip Dart's note (Z) | Requests 68, 69 in part | All ten checks of `tools/check`, then `main` moves |
| Round "hall": one hall for flight and picture, a hit is visible | Rows 76, 77, 80 | A flight ends on the hall that is drawn; the owner's throws 25 to 28 replayed |
| Round "plane look": the keel's gap, the overlap at the tail, light through the keel's tip, shadows of a falling plane | Rows 105 to 108 | Pictures against a ray-cast reference |
| Round "measurement": the owner's dart against the model; the page of steps with drawings for his next experiments | Rows 111, 113 to 115 | [flight/measurements.md](flight/measurements.md) reads as a manual; the coin case computed with his paper |
| Done (0422bb2, 299dd68, b1c8cb8): research pages 14 (Ng 2009, Torres and Mueller 2004) and 16 (Li and others 2022); the earlier downloads sorted into `library/` | Rows 117, 118, 120, 121 | Spot checks against the sources |

Rounds "plane look" and "measurement" merge as bundle 2, round "hall" with bundle 3. After each bundle the owner gets a new native build and a new web build.

### Step 2: the owner's test, the interface

Five rounds, each with its own folder of `paper-app` or its own paths. "Plane page and saving" and "fold screen tools" run in parallel from the start. "Throw loop" starts when round "hall" is merged, because "hall" changes four of its files. "Flight insight" follows "throw loop" and "plane look". "Layers that meet" follows bundle 2.

| Round | Does | Rows | Owns |
|---|---|---|---|
| Throw loop | Set up, fly, timeline and "throw again" in one place; a button that repeats the last throw; throw controls in the view; turn and zoom the camera; "Exact values" renamed; the wording of "No speed makes it glide"; the camera no longer makes a climbing plane look faster; the rule that no control moves under the pointer, written into [interface](interface/README.md) | 78, 81, 83 to 89 | `throw_stage/` |
| Plane page and saving | One main button on a plane's page, the step tabs open the shown plane, saving asks for a name, rename in the normal view, a quit button | 90 to 94 | `gallery/`, `core/`, `storage/` |
| Fold screen tools | Tools as free buttons over the view instead of the bottom bar, Enter folds, fold modes that can be found (reverse fold and tuck), the crease pattern can be magnified, "balanced" reworded, the corner bend on a shaped plane | 95 to 100, 103, 104 | `fold_stage/` |
| Flight insight | Arrows for lift and drag on the flying plane | 82 | `throw_stage/` after the throw loop, `paper-render` after "plane look" |
| Layers that meet | The keel's two walls touch where only two layers lie between them, and wing and keel stay joined at the tail: a facet gets its height per region of the stack, and stacks that share a crease are lifted together (causes found by round "plane look") | 105, 106 | `paper-fold` layer heights, `paper-render/src/mesh/pile.rs` |

Check: each round replays the owner's two recorded sessions and adds a test per remark; then one review of what a player sees, on the built program, and a fix round. These merge as bundle 3, with a new build and a new [TRY-IT.md](TRY-IT.md) for the owner.

Not in this step: the turn-over animation as a page turn (row 101, [Later](#later-wanted-but-in-no-step-yet)) and a tutorial for the direction of a crease (row 95, in step 7).

### Step 3: the flight model, designed before it is built

One design, written as a new page in [flight](flight/README.md), before any code changes. It needs no build, so it runs beside steps 1 and 2. Fable wrote a first design on 2026-12-11 (`docs/flight/next-model.md`, on its branch) without a build. An independent review found it not fit to build from: its sum of the air's drag along the chord stops plates from tumbling that are measured to tumble, its coupling of the air to the bending is one that an earlier round measured as unstable, and its solver for large bends diverges. A second pass runs experiments in the real model first (the air on a plate; then the bending) and rewrites the page from the review and both reports; the page merges with a head that says it is a design and not built. It must answer:

1. **The air on a thin plate.** On `main` separate rules give the stall angle, the force after the stall, the vortex lift and the centre of pressure. The research gives measured laws to hold them against: how the centre of pressure moves with the angle (Li and others, page 16; our strips already follow it within 0.03 of the chord), where a swept edge stalls (Schlüter and Ng, page 14: about 40°, the model says 29°), the force on short plates (Liu and Hsiao, Torres and Mueller). The design says which rules one law can replace (requests 65, 67, 71) and which stay.
2. **A sheet that falls as a real one.** A blank A4 sheet released flat tumbles end over end in the model, where the data of Li and others point to fluttering for a sheet of its weight and size ([page 16](research/16-flight-modes.md#a-flat-a4-sheet-released-level)). Four terms of the turning plate differ from theirs; the design finds which one decides.
3. **Paper that bends inside a part.** A plane turns only at its folds, so a blank sheet is a rigid board (rows 74, 75). The design says how a part bends, what it costs per step, and how the bent shape feeds back into the air forces.
4. **Folds.** Whether a fold gets a second stiffness for closing ([page 13](research/13-paper-stiffness.md), third pass) and where its rest angle comes from.
5. **Targets, written as tests before the code.** A blank sheet released flat flutters and does not glide. The same sheet with its leading edge folded over, so that it balances near a quarter of its depth, glides, and it bounds or dives where the measured map says so ([page 16](research/16-flight-modes.md#the-mode-map-in-numbers)). The dart keeps its lift to about 40°. The owner's hanging sheet and coin come out within the error of his readings. The presets that fly well still fly well.
6. **The browser.** A bending flight in the browser costs about 0.6 s per second of flight against a budget of 0.2 s, and the flight plays at about half the frame rate ([interface, D73](interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)). The bending model alone costs 0.074 to 0.090 s per second of flight in WebAssembly, measured in Node and not in a browser ([flexible plane, Cost](flight/flexible-plane.md#cost)); the rest of the 0.6 s lies outside it. The owner allowed more compute for realism natively (row 123); the browser keeps its budget until slice 4e has measured it.

State on 2026-12-11: the second pass is written as [flight/next-model.md](flight/next-model.md) (D103 to D107), from the review and from two rounds of experiments in the real model. It decides what the runs proved (one force of the air, two numeric fixes for hard throws, an exact solver as the reference) and leaves the method for bending inside a part open, with the test a method must pass and the experiments that come next. The first design is [in the archive](archive/next-model-first-design-2026-12-11.md).

Check: the page's claims are runs that the main session reran in part; each slice is reviewed with its bundle. A decision brief for the owner follows only if a second code path for sheets (a mesh stepped in time, natively only) becomes the candidate.

### Step 4: the flight model, built in slices

Each slice is one round, merges alone, and brings the tests of its target. No slice merges if a preset that flew well flies worse without a stated reason.

| Slice | Does | Rows |
|---|---|---|
| 4a | The paper's values (bending stiffness along and across the fibres, fibre direction, fold stiffness) become optional fields of `paper` in the fold program file; the default is the premium paper | 116 |
| N1 | The air's force on a turning plate ([D103](flight/next-model.md#d103-the-air-pushes-a-turning-plate-sideways-the-added-mass-force-of-li-and-others)): a dropped blank sheet no longer turns over; the ground effect text in [flight/model.md](flight/model.md) corrected. Replaces slice 4b, whose plate law failed its review | 65, 67, 74 in part |
| N2 | Hard throws do not depend on the step: the air's loads renewed every step. Built on its branch. The 8 mm mesh of D104 is withdrawn: two checks fail on it, as [D70](flight/flexible-plane.md#d70-the-flight-keeps-the-12-mm-mesh-with-its-offset-stated) had recorded; the mesh waits for D106 | 80 |
| N3 | The mesh solved with exact angles as the reference of the tests (D105) | 113 |
| 4c | Paper bends inside a part: waits until a method passes the test of [D106](flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet); experiments E1 to E3 of the design page come first | 74, 75 |
| 4d | Folds as the design says | 111 |
| 4e | A cheaper air model for bending flight in the browser | |
| 4f | The throw screen flies with bending paper by default, if 4c to 4e allow it; trim of the presets again | 47 |

### Step 5: planes

| Part | Needs | When |
|---|---|---|
| Suzanne corrected: the wing fold ends where Collins's rule puts it, the dihedral varies along the wing ([page 15](research/15-books.md)) | A real Suzanne folded once to confirm the 57 mm | With step 2; flight check after 4b |
| Very Easy and Javelin (Collins): straight folds only | Nothing new | With step 2 |
| The weighted sheet: a sheet with its leading edge folded over many times, the test plane of Li and others (the test fixture `weighted-plate` exists; on A4 it takes 11 to 12 folds of 10 mm); it is the model's simplest test and a first plane for a player | Nothing new | With 4b |
| The classic dart's keel stands open as a real one does | The rest angle from the owner's next measurement | After the measurement |
| The Zip Dart: only with its mini-wing fold or a real one to compare | A real one | Open |
| A corpus that tests whether the model holds for planes it was not set up on ([request 128](REQUESTS.md)): planes from the books that played no part when the constants were chosen, each with what its source says about its flight (kind of flight, speed, time, distance, trim); constructions of our own whose answer physics gives (weight moved forward, more dihedral, a longer or shorter wing, the rear bottom corner of the keel pushed in with a reverse fold of 10, 20 and 30 mm, request 132); the test is written before the planes are flown, and a miss is reported, not tuned away. Each plane is listed with the thickness of its front edge and the number of layer steps on its wing, so that a miss that grows with them shows (request 131) | A survey of the books (runs); for some planes more kinds of fold (step 6) | Survey now; the test after slices N1 to N3 |
| Lift, drag and moment of stiff planes from a flow simulation, held at fixed angles, as a reference for shapes nobody measured ([request 127](REQUESTS.md)): first the dart, against the measurement of Schlüter and Ng. Before that, as a section in two dimensions: a plate with its front folded over two, four and eight times against a plain plate, for lift, drag and where the force acts ([request 131](REQUESTS.md)) | The round "flow simulation" must work on plates first; larger runs need a rented machine, which the owner decides | After that round |

### Step 6: decide on more folds, tape and cuts

Not built. The owner's view on the morning of 2026-12-11: probably not now, polish first. In the evening (request 134) he decided three rows: the squash fold is added; the fold lines of the other axioms come as folding aids, from as few principles as possible, behind "advanced tools" on the fold screen; no solver: the engine stays correct by construction, because folding in the program is folding as with real paper, and its steps are to be as universal as that allows. The design round "fold moves" runs on these. An outside solver may check the engine's packets as a test tool. The rest of the table waits for steps 2 to 5:

| Addition | Opens | Cost |
|---|---|---|
| Squash fold (a pocket opened and pressed flat) | The Zero Fighter (the 29.2 s record plane), the Sky King, 8 designs of Collins and 2 of Toda | A new fold operation in the engine and on the fold screen |
| Tape, as "these layers are held together" | Suzanne as flown (16 strips), a keel held shut, which the record planes rely on | Small in the structure model; a new tool on the fold screen |
| Cuts | Elevators and flaps cut into the trailing edge | Large: the sheet stops being one convex piece per part |
| A weight (a paper clip) | Trim without folding, the taped glider of Li and others | Small |
| Fold lines by the axioms 4, 5 and 7 of Huzita and Justin (through a point at a right angle to a line; a point onto a line with the fold through a second point; a point onto a line at a right angle to another line), request 133 | Steps that the books give in these words, exact and with snapping, where a player now draws a free line. Axiom 6 (two points onto two lines) is left out: it needs a cubic and no plane of the survey uses it | Small: three variants of `LineSpec` with closed formulas, and their picks on the fold screen |
| One general step in place of named moves: several new creases folded at once, the layer order found by search (request 133) | Squash, rabbit ear, petal and sink folds and collapses such as the waterbomb base in one operation; the import of a crease pattern from a FOLD file | Large: a search for the layer order (the problem is NP-hard in general; [Akitaya, Demaine and Ku](research/09-prior-art.md) solve real patterns), a fold animation that is not one hinge, and the Shape step for such folds. To be designed against "squash as one more named move" before either is built |

Claude's recommendation when the time comes: the three axioms at any time, because they are small; then a design that compares the squash fold as a named move with the general step, built on whichever the comparison favours; then tape, then the weight; cuts last. Of the 56 planes of the corpus survey, 14 are out of reach for a squash fold, 2 for a rabbit ear, 1 for a waterbomb collapse; 3 need tape, 1 a cut.

### Step 7: quality and release

- Reviews still owed: G3, P2, A4, E4, B6, D3.
- The owner tests in the browser; the interface's share of a browser frame (request 62).
- Throwing by a flick on touch and with the mouse (request 54).
- A short tutorial for the first fold (row 95).
- A newer Rust with `rust-toolchain.toml` (request 66).
- A GitHub remote, so that CI runs for the first time ([request 37](REQUESTS.md#open-with-the-owner)). Its jobs include a Windows build and the check of dependency licences, advisories and sources (`deny.toml`); neither has run on GitHub. The licence check also runs in `tools/check` on this machine.
- Hosting of the web build ([request 36](REQUESTS.md#open-with-the-owner)).
- The Steam release, later, when the owner says it is relevant ([architecture: a later release on Steam](architecture/README.md#a-later-release-on-steam), [request 38](REQUESTS.md#open-with-the-owner)): store services behind the platform interface, controller input, sound, display settings.

### Later: wanted, but in no step yet

Items of the first plan that are not built and that the owner still wants. None has a step; each gets one when the steps above leave room.

| Item | What it needs | Rows |
|---|---|---|
| Bending paper in the fold animation: the flap curves as real paper while it turns, and the turn-over looks like a page turned from its corner | A spring mesh for the paper while it folds ([folding, D5](folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top)); the mesh of slice 4c may serve | 9, 101 |
| Ground effect: more lift and less drag near the floor | A formula with a source ([research page 14](research/14-dart-aerodynamics.md) reads Phillips and Hunsaker); slice 4b only corrects the text | |
| Camera views on the throw screen, and a calmer follow camera: the thrower's own view, a follow view that does not react to every small move, a view fixed at the place of the throw, a view that waits where the plane lands; more slow motion. Low priority (owner, 2026-12-11) | The throw loop round merged (it adds zoom and turning); then one round in `throw_stage/camera.rs` that measures and tries the algorithms of [research page 17](research/17-camera.md) on recorded throws | 129, 130 |
| Wind and an outdoor scene | Wind in the flight model, a second scene in the renderer | |
| FOLD import (export exists) | A reader for the FOLD format in `paper-fold` (`fold_file.rs` only writes); a FOLD file holds a crease pattern, not the steps of a fold program, so the reader must find the steps or refuse the file | |
| Wind tunnel view: the plane held in an air stream, with streamlines drawn from the velocity field of the vortex lattice. Not essential to the game for now (owner, 2026-12-10) | The velocity at a point from `paper-flight`, drawing in `paper-render` and `paper-app` | 22, 42 |

### Story mode: an idea, not planned

The owner's idea of 2026-12-09 for turning the sandbox into a game, once folding and flight work well ([request 28](REQUESTS.md#interface-and-game)): a guided mode that leads the player through a few planes with some background story, for example how the world records improved over time. The player folds each record plane with guidance, throws it, and later designs planes of their own.

What it needs, measured against `main`:

- **Guided folding reuses the fold program.** A lesson is a fold program plus a text per step and a goal for the throw, in a file of its own. The fold screen then needs one more ability: show the next step of a given program as a target and check the player's fold against it. Fold lines by landmarks ([D7](folding/README.md#d7-fold-lines-are-defined-by-landmarks)) already allow that check.
- **Goals reuse the flight result.** Distance, time aloft and the flight class are computed for every throw.
- **Record planes need more fold operations.** Reverse folds and tucks exist ([D43 to D45](folding/tucks-and-reverse-folds.md)). The Sky King and the Zero Fighter still need a squash fold, Suzanne needs tape: both are decided in [step 6](#step-6-decide-on-more-folds-tape-and-cuts).
- **The history is researched.** [Research: records](research/01-records.md) and [planes and throws](research/08-planes-and-throws.md) hold the record holders, dates and distances.
- **Named designs by other people** need the same legal check as a [release on Steam](architecture/README.md#a-later-release-on-steam), more so when they carry a story.

### What the owner does

1. The next experiments, from [flight/measurements.md](flight/measurements.md), when the page is merged.
2. A test of the new builds after step 1 and after step 2.
3. The decision of step 3, if the design leaves one, and the decision of step 6.

### Models and usage

Set by the owner on 2026-12-11: usage may go up to 85 to 90 % of the weekly limit until the reset on Sunday 2026-12-13 at 12:00. No new round starts above 85 %; running rounds finish. The usage reading is in [STATUS.md](../STATUS.md).

| Work | Model |
|---|---|
| The design of step 3 and its review; slices 4b and 4c | Fable |
| Interface rounds of step 2, slices 4a, 4d to 4f, reviews | Opus (`implementer-high`, `code-reviewer-high`) |
| Presets of step 5, sorting, renames, routine research | Sonnet |

## Milestones

<a id="m4-depth"></a>The first plan (milestones M0 to M4, written 2026-12-09 and 2026-12-10) is history: [archive](archive/roadmap-milestones-2026-12-09.md). Its open items are in [the plan from 2026-12-11](#the-plan-from-2026-12-11).
