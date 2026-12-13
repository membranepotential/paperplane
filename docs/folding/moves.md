# Folding: the moves of a program

**A design that is partly built.** Written 2026-12-13 for [request 194](../REQUESTS.md#r194) and [request 195](../REQUESTS.md#r195). Step [B2](../ROADMAP.md#step-b2) of the roadmap builds it.

- **Built (2026-12-13), beside the flat list:** the types of [section 1](#1-the-types) and their derivation in the module `moves` of `paper-fold` (`Move`, `Unit`, `Squash`, `fold_move`, `with_mirror`, `MoveError`, the counts, `run`), `regrouped` and `ungrouped` over a list of steps, and the copies in `crates/paper-fold/tests/flat/`. The [crate README](../../crates/paper-fold/README.md) describes them. `squash` gives the Zero Fighter's stored step 19 exactly, and step 18 only up to its last digits: the free line through (0.07400000000000002, 0.09375000000000001) at 225.00000000000003°, where the file has (0.074, 0.09375) at 225.0°. The paper after both is the same within a nanometre. Grouping is exact, so `regrouped` leaves these two steps single.
- **Not built:** `FoldProgram` still stores `steps: Vec<Step>`, as [the folding page](README.md#d6-the-fold-program-is-the-only-stored-state) and [model.md](model.md#41-the-parts-of-a-program) describe it. `FoldFailure::Move`, the four edit functions, the file version 2, the rewritten presets, the fold screen and the journal are not built.

Today a fold program is a flat list of steps. Some things that the player makes in one act are several steps in that list, and nothing in the program says that they belong together:

- A fold made with "Mirror" on is two steps: the fold and its mirror image.
- A squash fold is two steps ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)), and four with "Mirror" on.

The fold screen works out again which steps belong together. For a pair it asks `symmetry`; for a squash it looks at the geometry of a free line (`fold_stage/reopen.rs`), which can be wrong ([weakness 129](../WEAKNESSES.md#w129)). The stored steps of a squash and the stored mirror image of a fold do not follow when an earlier step is edited.

This design stores **moves**. A move is what the player makes in one act. It holds what generates its steps, never the steps: a mirrored move holds the fold of one side, a squash holds its hinge. The engine works out the steps each time it folds the program. So a move cannot contradict itself: there is no second fold that could fail to be the mirror image of the first, and no reverse fold that could lie off the hinge of its squash.

The outcome in short:

- `FoldProgram` holds `moves: Vec<Move>` in place of `steps: Vec<Step>`. A move is a unit made once (`Single`) or made with its mirror image (`Mirrored`). A unit is one step or a squash.
- The engine below stays as it is: `Step`, `fold_step`, `Packet`, `shape`, `partner`, `squash`. A step is still one fold of the engine. Steps are still numbered through the whole program, and the shape still names a fold by its step number.
- The number of steps of a move follows from the move alone (1, 2 or 4). So step numbers can be counted without folding, and every existing shape stays valid as it is written.
- A file written before this design reads without a converter: a step is written exactly as the move that makes that one step. The plane file gets version 2.
- Checked on the 76 programs of the repository that parse (448 steps): the engine's mirror image of a stored fold is exactly the stored next step for 64 pairs, among them all three pairs of the classic dart. The other 15 pairs differ in how the second fold is written, not in the paper it folds; [section 5](#5-checked-against-three-programs) lists them.

Decisions on this page:

- [D130: A program stores moves and derives its steps](#d130-a-program-stores-moves-and-derives-its-steps)

Related: the fold program ([D6](README.md#d6-the-fold-program-is-the-only-stored-state)), mirrored folds ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)), the squash fold ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)) and [what is open there](fold-moves.md#what-is-open), the spine of a reverse fold ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)), what the fold screen decides ([D27](README.md#d27-what-the-fold-screen-decides-for-the-player)), the squash on the fold screen ([D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)), the plane file ([D50](../interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program)), the session log ([D63](../architecture/logging.md#d63-one-journal-per-session-in-three-layers)). Research: [books](../research/15-books.md).
Back to the [folding page](README.md) or the [docs index](../README.md).

## A move, in one example

The classic dart (`crates/paper-fold/presets/classic_dart.ron`) has eight steps today. The player who folds it with "Mirror" on makes five things: a centre crease, both corners, both slanted edges, the fold in half, both wings.

![The classic dart: five stored moves, eight derived steps, and their creases on the sheet](figures/moves-dart.svg)

The file today lists all eight steps. Steps 1 and 2 are two entries that happen to be mirror images:

```text
steps: [
    Crease(Through(((0.105, 0.0)), ((0.105, 0.297)))),
    Fold(line: EdgeOnto(moving: (((0.105, 0.297)), ((0.0, 0.297))), target: (((0.105, 0.297)), ((0.105, 0.0)))), direction: Valley, flaps: All),
    Fold(line: EdgeOnto(moving: (((0.105, 0.297)), ((0.21, 0.297))), target: (((0.105, 0.297)), ((0.105, 0.0)))), direction: Valley, flaps: All),
    ...
```

With moves the file lists five entries. The second entry is one fold, marked as mirrored:

```text
moves: [
    Crease(Through(((0.105, 0.0)), ((0.105, 0.297)))),
    Mirrored(Fold(line: EdgeOnto(moving: (((0.105, 0.297)), ((0.0, 0.297))), target: (((0.105, 0.297)), ((0.105, 0.0)))), direction: Valley, flaps: All)),
    ...
```

When the engine folds this program it makes the fold of the left corner, asks `partner` for its mirror image across the mirror line of the program, and makes that too. For the dart, `partner` returns exactly the step that the file lists today as step 2 (checked, see [section 5](#5-checked-against-three-programs)). The eight steps come out as before, and the wings are still steps 6 and 7 for the shape.

A squash works the same way. The program stores the hinge, and the engine works out the two steps:

![A squash stores its hinge; the engine works out its two steps](figures/moves-squash.svg)

Both figures are diagrams drawn by hand, not output of the engine. The coordinates of the first are those of the preset.

## Terms

These come on top of the [terms of the folding page](README.md#terms) and of the [squash fold](fold-moves.md#terms).

| Term | Meaning |
|---|---|
| **Step** | One fold of the engine: a crease, a fold, a tuck or a reverse fold (`Step`). Unchanged. |
| **Derived steps** | The steps that the engine works out from the moves of a program when it folds it. They take the place of the stored list of steps. |
| **Step number** | The position of a step among the derived steps of the whole program, from 0. Unchanged in meaning: the shape, the packet and the errors name folds by it. |
| **Unit** (new) | What a move makes on one side of the mirror line: one step, or a squash (two steps). |
| **Move** (new) | What the player makes in one act, and one row of the step list: a unit made once, or a unit made together with its mirror image. |
| **Single move**, **mirrored move** (new) | The two kinds of move. |
| **Partner** | The mirror image of a step across the mirror line, as [D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet) defines it on the sheet. Unchanged. |
| **Partners** | Two steps whose creases are mirror images, as `symmetry` finds them on the folded paper. Every mirrored move gives partners. Two single moves can be partners too: see [partners that are not a mirrored move](#partners-that-are-not-a-mirrored-move). |

## D130: A program stores moves and derives its steps

**Decision.** The stored state of a plane ([D6](README.md#d6-the-fold-program-is-the-only-stored-state)) is a list of moves. A move stores what generates its steps: a mirrored move stores the unit of one side, a squash stores the arguments of `squash`. The steps are derived when the program is folded, by the functions the engine has (`fold_step`, `partner`, `squash`). A mirrored move makes exactly twice the steps of its unit, so the number of steps of a move follows from the move alone.

**Why.** The owner asked that a program record which steps were made as one mirrored fold or one squash, and named the danger: a group that stores its members and facts about them can disagree with itself ([request 195](../REQUESTS.md#r195)). A group that stores only what generates its members has nothing to disagree with. It also closes two gaps that the flat list has today:

- The stored mirror image and the stored steps of a squash go stale when an earlier step is edited ([what is open for the squash](fold-moves.md#what-is-open)). Derived steps are built on the paper as it lies after the edit.
- The step list, undo, "Delete this step" and "Choose the place again" each need to know what belongs together. Today each works it out from the paper. With moves they read it.

What can still happen is that a move no longer folds after an earlier move changed. That is a refusal with a reason, like the refusal of any step ([D8](README.md#d8-the-fold-operation-enforces-the-rules), [D40](README.md#d40-a-plane-that-does-not-fold-says-so-first)).

The rest of this page is the design: [the types](#1-the-types), [the hard cases](#2-the-hard-cases), [who reads moves and who reads steps](#3-derived-or-stored-who-reads-what), [the file](#4-the-file), [the check against three programs](#5-checked-against-three-programs), [the alternatives](#6-alternatives-that-were-rejected), [the build plan](#7-the-build-plan-for-step-b2) and [the choices taken](#8-the-choices-taken).

## 1. The types

### What is stored

```rust
/// Everything the player decided (D6).
pub struct FoldProgram {
    pub paper: Paper,
    pub moves: Vec<Move>,     // was: steps: Vec<Step>
    pub shape: Shape,         // unchanged: a hinge names a fold by its step number
    pub mirror: MirrorLine,   // unchanged: the one mirror line of the plane (D19)
}

/// What the player makes in one act.
pub enum Move {
    /// The unit, made once.
    Single(Unit),
    /// The unit, and its mirror image across `FoldProgram::mirror`.
    Mirrored(Unit),
}

/// What a move makes on one side of the mirror line.
pub enum Unit {
    /// One step of the engine: a crease, a fold, a tuck or a reverse fold.
    Step(Step),
    /// A squash fold (D109): two steps that the engine builds from the hinge.
    Squash(Squash),
}

/// What generates a squash fold: the arguments of `squash`, and nothing else.
pub struct Squash {
    /// The hinge. The flap is the paper of the chosen flaps on its left.
    pub hinge: LineSpec,
    /// Which side of the flap is laid over the hinge: valley the upper, mountain the lower.
    pub direction: Direction,
    pub flaps: FlapChoice,
    /// Names the spine by a point of the paper on it, where the flap can open
    /// at more than one fold (D110). A file may leave it out.
    pub spine: Option<PaperPoint>,
}
```

`Step`, `LineSpec`, `FlapChoice`, `Direction`, `Shape`, `HingeAngle` and `MirrorLine` stay as they are. All fields are public, as those of `Step` are: every combination of values is a request that the engine answers, so no constructor has an invariant to guard.

### How many steps a move makes

```rust
impl Unit {
    /// 1 for a step, 2 for a squash.
    pub fn step_count(&self) -> usize;
}

impl Move {
    /// The steps of the unit for a single move, twice as many for a mirrored one: 1, 2 or 4.
    pub fn step_count(&self) -> usize;
    pub fn unit(&self) -> &Unit;
    pub fn is_mirrored(&self) -> bool;
}

impl FoldProgram {
    /// The number of derived steps of the whole program.
    pub fn step_count(&self) -> usize;
    /// The step numbers of the move at position `at`.
    pub fn steps_of(&self, at: usize) -> Option<Range<usize>>;
    /// The position of the move that makes the step `step`.
    pub fn move_of(&self, step: usize) -> Option<usize>;
}
```

These are plain arithmetic on the stored moves. Nothing is folded to answer them. This is the property that lets a step number stay a name: the step numbers of a move change only when a move before it is put in, taken out or replaced by one of another kind, and then `insert_move`, `remove_move`, `replace_move` and `truncate_moves` move the hinges of the shape along, as `insert_step` and its siblings do today.

### How the steps are derived

```rust
/// A move as it was folded.
pub struct MoveFold { /* private: one entry per step, `mv.step_count()` of them */ }

impl MoveFold {
    /// The steps the move made, in the order they were folded.
    pub fn steps(&self) -> impl Iterator<Item = &Step>;
    /// What each step did: its line, its flaps, the paper it moved, the packet after it.
    pub fn previews(&self) -> &[Preview];
    /// The packet after the whole move.
    pub fn after(&self) -> &Packet;
}

/// Folds one move on a packet. Makes all of its steps or none.
pub fn fold_move(packet: &Packet, mirror: &MirrorLine, mv: &Move) -> Result<MoveFold, MoveError>;

/// A program folded as far as it folds.
pub struct Run {
    /// The derived steps of every move before the first that is refused.
    pub steps: Vec<Step>,
    /// The packet before the first step and after each: one more than `steps`.
    pub packets: Vec<Packet>,
    /// The first move that is refused, if one is.
    pub stopped: Option<FoldFailure>,
}

pub fn run(program: &FoldProgram) -> Result<Run, PaperError>;

/// As today: the packet of the whole program, or why it does not fold.
pub fn fold(program: &FoldProgram) -> Result<Packet, FoldFailure>;
```

`run` replaces two loops that the app has today, one in `plane.rs` and one in `fold_stage/settle.rs`.

What `fold_move` does for each of the four kinds of move:

| Move | Derived steps, in order | Built by |
|---|---|---|
| `Single(Step(s))` | `s` | `fold_step`, as today |
| `Mirrored(Step(s))` | `s`, then its partner | `fold_pair`: it folds `s`, searches the partner on the paper after `s` ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)), folds it, and checks that its crease is the mirror image |
| `Single(Squash(q))` | the inside reverse fold that opens the flap, then the fold over the hinge | `squash`, as today ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)) |
| `Mirrored(Squash(q))` | the reverse fold, its partner, the fold over the hinge, its partner | the recipe of `squash`, with each of its two steps folded by `fold_pair` |

One rule covers both mirrored kinds: **a mirrored move folds every step of its unit together with that step's partner.** A step that has no partner refuses the move. So does a step that needs none, because it is its own mirror image: such a move is stored as a single move (see [the hard cases](#a-step-that-needs-no-partner)).

The mirrored squash in detail. `squash` reads the flap once, on the packet before the move: its spine, the corner where spine and hinge meet, the paper of the flap and of the side that goes over the hinge. It builds the reverse fold from that, and the mirrored move folds it as a pair. It then builds the fold over the hinge on the packet after both reverse folds: the hinge as its construction gives it there (or as a free line where it lay, by the rule of [D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)), with the flaps that hold the paper of the side. That fold is folded as a pair too. Where the flap can open in several ways ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)), a way counts if all four steps fold. This is the order in which the fold screen makes a squash with "Mirror" on today (`propose::attempt`). There is one difference. Today the screen takes both steps from `squash` on one side and then folds each as a pair, so the flaps of the fold over the hinge are counted on paper where only one side is open. Here they are counted on the paper that the fold is made on.

### The errors

```rust
/// Why a move cannot be made. One variant per kind of move.
pub enum MoveError {
    /// `Single(Step)`: the step is refused.
    Step(FoldError),
    /// `Mirrored(Step)`: the step is refused, has no partner, needs none, or its partner is refused.
    Pair(PairError),
    /// `Single(Squash)`: the flap, the reverse fold or the fold over the hinge.
    Squash(SquashError<FoldError>),
    /// `Mirrored(Squash)`: the same places; a step is refused as a pair.
    SquashPair(SquashError<PairError>),
    /// `with_mirror` of a squash: made once, one step has a partner and the
    /// other is its own mirror image, so it is neither mirrored nor single.
    PartlyMirrored { paired: SquashStep, steps: Box<[Step; 2]> },
}

impl MoveError {
    /// Which step of the move is refused, counted from 0 within the move.
    pub fn step(&self) -> usize;
}

/// Why a fold program cannot be folded.
pub enum FoldFailure {
    Paper(PaperError),
    /// The move at this position is refused. Was: `Step { step, error: FoldError }`.
    Move { at: usize, error: MoveError },
}
```

`PairError` and `NoPartner` stay as they are. `SquashError` and `StepRefused` get a type parameter for the error of a step, with `FoldError` as its default, so `squash` keeps its signature:

```rust
pub enum StepRefused<E = FoldError> { NoSuchFlaps, Refused { step: Box<Step>, error: E } }
pub enum SquashError<E = FoldError> {
    Flap(FoldError),
    Open(StepRefused<E>),
    Flatten { open: Box<Step>, refused: StepRefused<E> },
}
```

A move that is refused folds nothing, as a pair does today. The program is folded up to the move before it, and the failure names the move by its position. The step number of the refused step is `steps_of(at).start + error.step()`.

### Every state the types can hold

| State | What it means | Why it is legal |
|---|---|---|
| `moves` empty | The unfolded sheet | As an empty list of steps today |
| `Single(Step(s))`, any `s` | The step, made once | Every `Step` value is a step that a program can hold today |
| `Mirrored(Step(Crease(line)))` | A guide line and its mirror image | The partner of a crease is the crease along the mirrored construction (`partner` answers it; checked on steps 6 to 9 of the Zero Fighter) |
| `Mirrored(Step(Fold or Tuck))` | A fold and its partner | [D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet), [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows) |
| `Mirrored(Step(Reverse))`, with or without `spine` | A reverse fold and its partner | [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows); the partner names the mirror image of the spine's point (test `the_partner_of_a_named_reverse_fold_names_the_mirrored_spine`) |
| `Single(Squash(q))`, any `q` | A squash | `q` is the list of arguments of `squash`; every combination is a request it answers |
| `Squash::spine` `None` or `Some` | The paper decides where the flap opens, or the point names the fold | [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers): the name is needed only where the flap opens at several folds |
| `Squash::direction` either way | The upper or the lower side goes over the hinge | Both are squashes ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)) |
| `Mirrored(Squash(q))` | A squash on each side of the mirror line | Each of its two steps is a step with a partner |

Two different programs can fold the same paper: a mirrored move, and two single moves that are the same two steps. Both are legal. They say different things about how the plane was made, and they differ in what follows an edit: the mirrored move follows, the two single moves do not.

### Illegal states, and how the types exclude them

| Illegal state | Why it cannot be written |
|---|---|
| A mirrored pair whose second fold is not the mirror image of the first | A mirrored move stores one unit. There is no second fold in it. |
| A mirrored pair across another line than the plane's mirror line | A move holds no line of its own. The program holds the mirror line once. |
| A mirrored group with one member, or with three | `Mirrored` holds exactly one unit. |
| A squash whose reverse fold does not run halfway between spine and hinge, or does not start on the hinge | A squash stores the hinge only. The line of the reverse fold is not stored. |
| A squash whose second step is not a fold over its hinge, or is a tuck or a crease | The same: the second step is not stored. |
| Half a squash: the reverse fold without the fold over the hinge (today: "Delete this step" on the second row, [weakness 129](../WEAKNESSES.md#w129)) | A squash is one value. It is in the program whole or not at all. |
| A mirrored squash that lacks one of its four steps | The same. |
| A group inside a group, such as a mirrored pair of mirrored pairs | `Mirrored` holds a `Unit`, and a `Unit` is no `Move`. |
| An empty group | No type holds a list of members. |
| Groups that overlap, or that reach past the end of the list | Groups are not ranges of positions. The list of moves is the only list. |
| A group that says "mirror" or "squash" while its steps were made by hand to look so | The kind of a move is its variant; the steps come from it. |

### States that stay representable and are refused when folded

The types cannot exclude these, because whether they fold depends on the paper as the earlier moves leave it. Each is refused by `fold_move` with a reason.

| State | Refused as | Why that is acceptable, or how it could be removed |
|---|---|---|
| A mirrored move on paper that is not symmetric | `PairError::NoPartner(PacketNotSymmetric)` | It depends on the earlier moves. The same holds for any step: a fold line that misses the paper is refused too. |
| A mirrored move whose step has no partner on this paper (`NotAMirrorImage`, `NoSuchFlaps`, `NoneFound`) or whose partner is refused | `PairError::NoPartner`, `PairError::Partner` | The same. |
| A mirrored move whose step is its own mirror image or lies on the mirror line | `PairError::NoPartner(OnMirrorLine or OwnMirrorImage)` | Whether a crease is its own mirror image depends on the paper. Folding it alone instead would remove the refusal, at the price that the number of steps of a move would depend on the paper; see [the hard case](#a-step-that-needs-no-partner). The fold screen never writes this state. |
| A squash whose flap does not open at one spine that runs to the hinge | `SquashError::Flap(NoSpine { candidates, .. })` | It depends on the paper. The refusal lists the folds to choose from, and the screen sets `spine` ([D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)). |
| A squash whose reverse fold or fold over the hinge is refused | `SquashError::Open`, `SquashError::Flatten` | As for any step. |
| A step that the engine refuses, flaps that are not there, a spine point on no fold | `FoldError`, as today | Unchanged. |
| A mirror line whose two points coincide | `ProgramError::NoMirrorLine` when the program is validated | Unchanged. A constructor for `MirrorLine::Through` that refuses it would remove it; that is not part of this design. |
| A hinge of the shape that names a step that is a crease, or no step | `ShapeError::NotAFold` | Unchanged. Since the kind of every derived step follows from the moves alone, `FoldProgram::validate` could refuse it before anything is folded. |

## 2. The hard cases

| Case | Decision |
|---|---|
| [A mirrored squash](#a-mirrored-squash) | `Mirrored(Squash)`: four steps, each step of the squash followed by its partner |
| [A step that needs no partner](#a-step-that-needs-no-partner), a step on the mirror line | Stored as a single move. A mirrored move of such a step is refused |
| [A crease as a pair](#a-crease-as-a-pair) | Legal: two guide lines |
| [The mirror line](#the-mirror-line-belongs-to-the-program) | One per program. A move holds none |
| [A move that stops folding](#a-move-that-stops-folding-after-an-earlier-move-changed) | A refusal at that move; the paper is shown before it |
| [Delete, undo, one half of a move](#delete-undo-and-one-half-of-a-move) | A move is deleted and undone whole. One side alone: make the move single, or ungroup it |
| [Editing one member](#editing-one-member) | Editing the unit changes both sides. One side alone needs the move ungrouped first |
| [The step list and the numbers](#what-the-step-list-shows-and-how-steps-are-numbered) | One row per move. Step numbers count derived steps, as today |
| [What the shape refers to](#what-the-shape-and-everything-else-that-names-a-step-refers-to) | Step numbers, unchanged |
| [Partners that are not a mirrored move](#partners-that-are-not-a-mirrored-move) | `symmetry` stays the judge of the folded paper; the Shape step keeps using it |
| [Other moves from the books](#other-moves-from-the-books) | A further unit fits if it is a recipe of steps the engine has |
| [The one fold gesture](#what-the-one-fold-gesture-needs-from-this-type) | One gesture makes one `Move`; the engine previews a move |

### A mirrored squash

**Decision.** It is `Mirrored(Squash(q))`, and its four steps are: the reverse fold, its partner, the fold over the hinge, its partner.

The other order would be the squash of one side (two steps) and then the squash of the other side (two steps). Both orders give the same paper where the two flaps share no paper, because the steps of one side then move nothing that the other side's steps read.

**Why this order.** It needs no new search. A partner is defined for a step on paper that lies symmetric before that step ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)). In the chosen order that holds twice: before the reverse fold, and again after both reverse folds. In the other order the second squash would start on paper that is not symmetric, and the engine would need a new function "the partner of a squash" with its own search and its own failures. The chosen rule also serves every unit that may come later: a unit is a recipe that builds steps one after the other, and a mirrored move folds each of them as a pair. And it is the order of the four steps that the fold screen makes today, so squashes made with "Mirror" on in older files can be recognised.

**When it is refused.** Where a step of the squash has no partner. The nose lock of the Zero Fighter shows it: its squash opens the nose at the keel, which lies on the mirror line. The engine's answers for the two stored steps (from `engine_dump`): the reverse fold is its own mirror image, and the fold over the hinge has none (`NotAMirrorImage`), because it folds one side of the nose only. A squash at the keel is lopsided on the sheet. It is a single move, and the paper is not symmetric after it.

### A mirrored squash is folded as a pair, not as a single squash plus partners

**Rule.** `Mirrored(Squash(q))` runs `squash` once, and folds each of its two steps together with its partner as it goes. It is not `Single(Squash(q))` with a partner added after each step. Two things follow:

- The fold over the hinge is built on the packet after the reverse fold *and its partner*.
- Where the flap opens in several ways ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)), a way counts only if both of its steps fold *with their partners*. So the mirrored squash can fold where `Single(Squash(q))` is refused as ambiguous, and its steps on one side can differ from those of `Single(Squash(q))`.

**Why.** A partner is defined on paper that lies symmetric before the step ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)). After one reverse fold alone the paper is not symmetric, so the fold over the hinge must be found after both reverse folds. And a move folds all of its steps or none, so a way of opening whose partners do not fold is no way of this move.

**For stored files.** A stored `Mirrored(Squash)` derives its steps from the paired fold. A reader must not derive one side from `Single` of the same squash. `regrouped` compares the paired derivation with the stored four steps, value for value, so an older file keeps exactly its steps either way.

### A step that needs no partner

A fold along the mirror line, a fold across it at a right angle, and a fold through both halves of a sheet folded in half are symmetric alone (`NoPartner::needs_none`). With "Mirror" on, `fold_pair` folds such a step once.

**Decision.** Such a step is stored as a single move. `fold_move` refuses a mirrored move whose step needs no partner, with the reason that `partner` gives (`OnMirrorLine` or `OwnMirrorImage`).

**Why.** A mirrored move then always makes exactly twice the steps of its unit. The number of steps of a move follows from the move alone, and so does every step number. The alternative, a mirrored move that folds alone where its step needs no partner, makes the number of steps depend on the paper: an edit of an earlier move could then change how many steps a later move makes, and every hinge of the shape after it would name another fold without any error. Keeping the count fixed is what lets the shape, the packet and the errors keep their step numbers.

**What the fold screen does.** With "Mirror" on it asks the engine once per line:

```rust
/// The move that the fold screen stores for a unit made while "Mirror" is on:
/// mirrored if every step of the unit has a partner, single if every step is
/// symmetric alone. Refused otherwise, with the reason.
pub fn with_mirror(packet: &Packet, mirror: &MirrorLine, unit: Unit) -> Result<(Move, MoveFold), MoveError>;
```

So the centre fold of the dart, made with "Mirror" on, is stored as `Single`, as it is one step today.

**What can still go wrong.** An edit of an earlier move can turn the step of a mirrored move into its own mirror image. The move is then refused, and the row offers "Fold it once", which makes it single. In the 448 steps of the repository's programs this does not happen; it needs an edit.

### A crease as a pair

**Decision.** `Mirrored(Step(Crease(line)))` is legal and makes two guide lines.

`partner` answers a crease already: the crease along the mirrored construction, or "needs none" where the guide lines are their own mirror image. Guide lines are not judged for symmetry ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)), so a mirrored crease is refused only where the mirrored construction names no line. The Zero Fighter has two such pairs, lines 3 and lines 4 of the book (steps 6 to 9); for both the engine's partner is exactly the stored second crease.

### The mirror line belongs to the program

**Decision.** The program keeps one mirror line, `FoldProgram::mirror`, as today. A mirrored move holds no line; it is folded across the program's.

The owner asked that a mirror group "keep track of the mirror line", and saw that a line stored in the group could disagree with the group's steps. Here the line is tracked in one place, and every mirrored move refers to it by being mirrored. Nothing in a move can disagree with it.

**Why not a line per move.** A plane has one plane of symmetry. `symmetry`, the first shape, the nose and the upper side ([D27](README.md#d27-what-the-fold-screen-decides-for-the-player)) and the partner of a bend all read the program's line. A line per move would repeat the same line in every mirrored move of every plane, and would let a file hold a different line in each. It would serve one case: folds that are mirror images across a second line, as the four corners of a square sheet are. `partner` needs the whole packet to lie symmetric to the line it mirrors across, so that case is rare. No plane of the gallery or of the corpus has it. If a plane needs it, a move can get an optional line then; that would be a new variant, not a change of the two that exist.

**When the player changes the mirror line.** Today the line folds nothing, so changing it leaves the paper as it is. With moves, the mirrored moves of the program would be folded across the new line and most would be refused. So the fold screen ungroups the mirrored moves first (see below): each becomes its derived steps, as single moves. The paper stays as it is, and the hint line says that these folds are now single folds. Undo brings the moves back.

### A move that stops folding after an earlier move changed

**Decision.** `run` stops at the first move that is refused. The plane is shown as it lies before that move, and the row of the move says why, as a step that does not fold does today ([D40](README.md#d40-a-plane-that-does-not-fold-says-so-first)). A move folds whole or not at all, so the list never shows half a pair or half a squash.

What the row offers depends on the error:

| Error | What the row offers |
|---|---|
| A squash whose flap opens at no fold that it names, or at several (`NoSpine` with candidates) | "Choose the place again" ([D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)): the dots mark the folds, the choice sets `spine` |
| A mirrored move whose step needs no partner | "Fold it once": the move becomes single |
| A mirrored move without a partner, or whose partner is refused | "Fold one side only": the move becomes single. The refusal names the partner and the place |
| Anything else | Delete the row, or draw the line again |

To show the place where a partner is refused, the screen folds the first step for the picture, as it does today for a refused fold over a hinge.

Today's "Choose the place again" must first recognise that a reverse fold belongs to a squash and whether its mirror image follows (`reopen.rs`: `squash_hinge`, `mirror_image_follows`). That code goes: the move says both.

### Delete, undo and one half of a move

**Decision.**

- **Undo** takes back one edit of the program, as today (the screen keeps the programs before each edit). Making a move is one edit, so undo takes the whole move back.
- **"Delete this step"** deletes the row's move: both folds of a pair, both steps of a squash, all four of a mirrored squash.
- **One side only.** A mirrored move becomes single: `Mirrored(u)` is replaced by `Single(u)`. The fold of the stored side stays, its mirror image goes.
- **Ungroup.** A move is replaced by its derived steps, each as a single move:

```rust
/// The same program with the move at `at` replaced by its derived steps, as single moves.
/// The derived steps of the program, and so its paper and its step numbers, stay the same.
pub fn ungrouped(program: &FoldProgram, at: usize) -> Result<FoldProgram, FoldFailure>;
```

Ungrouping is the way to keep the mirror image and delete the stored side, or to keep the reverse fold of a squash without its fold. It is a deliberate act with a visible result: the list then shows the steps as rows of their own.

The types cannot hold "a pair with its first fold deleted" or "a squash without its second step", so the screen cannot make these states by accident, which it can today ([weakness 129](../WEAKNESSES.md#w129)).

### Editing one member

**Decision.** An edit of a move edits its unit, and both sides follow.

- **Turning a fold** ("Make it a mountain fold") flips the direction in the unit. The partner is derived again. Today `settle::turned` makes the pair again by hand through `fold_pair`; that code goes.
- **Turning a squash** flips `Squash::direction`: the other side goes over the hinge.
- **Moving the line** replaces the line in the unit: the line of the step, or the hinge of the squash.
- **Changing one side alone** is not an edit of a mirrored move. The player ungroups the move first and edits the step. The plane is then not folded as a pair there, and the program says so.

### What the step list shows and how steps are numbered

**Decision.** The step list shows one row per move.

- A mirrored fold is one row ("Valley folds, both sides"), as today. A squash is one row ("Squash"), and a mirrored squash is one row ("Squashes, both sides"). Today a squash is two rows and a mirrored squash is two rows of pairs.
- The rows are numbered from 1 in the order of the moves, as the rows are numbered today.
- A walk through the plane (arrow keys, Previous, Next) goes one row per press ([D27](README.md#d27-what-the-fold-screen-decides-for-the-player)), so one move per press. The paper after any single step is still there for the fold animation, which shows each step as the step it is ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)).
- Step numbers count the derived steps from 0, through the whole program. A mirrored move takes two numbers, a squash two, a mirrored squash four. The player never reads a step number; the shape in a file, the packet and the errors of the engine use them.
- The rows no longer need `symmetry`. Today the screen folds the program and compares all creases to find the rows; with moves a row is a move.

Programs whose pairs were written as two single moves show two rows. That is the case for files written by hand; see [the file](#reading-versions-0-and-1).

### What the shape and everything else that names a step refers to

**Decision.** A step number, as today. Nothing changes its meaning.

| What names a step | Refers to | Changes |
|---|---|---|
| `HingeAngle::step` (the shape) | The step number | None. The shape of every existing file stays valid as written. |
| `Facet::moved_by`, the packet's own record per step | Step numbers | None |
| `ShapeError::{Locked, LaidFlat, Collides, ..} { step }` | Step numbers | None |
| `Symmetry::pairs`, `Asymmetry::Step { step }` | Step numbers | None |
| `FoldFailure` | Was a step number; names the move by its position, and `MoveError::step` gives the step within it | Changed |
| The fold screen's `Apart` (pairs shaped apart), `Renumbering`, the sliders of the Shape step | Step numbers | None |
| The rows of the step list, the journal's `Row` | Were ranges of steps found by `symmetry`; are moves | Changed |
| Bends, the axis of the plane | Constructions on the paper, no step | None |

Why step numbers and not "move, and which side": the engine below the program works in steps. The packet records what each step left, a facet lists the steps that moved it, and `shape` opens the fold of a step. With the count of a move fixed, a step number is as stable a name as the position of a move: both change only when a move before them is put in or taken out, and the same four edit functions move the hinges along. Naming folds by move and side would change `Shape`, `shape`, every `ShapeError`, the Shape step of the screen, the journal and the tests of two other crates, and would gain a file that is a little easier to write by hand. It can be done later without touching `Move`; see [the alternatives](#6-alternatives-that-were-rejected).

### Partners that are not a mirrored move

Two notions stay apart:

- A **mirrored move** says how the player made two folds: in one act, the engine adding the second.
- **Partners** are what `symmetry` finds on the folded paper: two steps whose creases are mirror images.

Every mirrored move gives partners. Partners can also be two single moves. The Zero Fighter shows why both are needed: after the squash of its nose lock the paper is not symmetric, and the engine refuses every further mirrored move (`PacketNotSymmetric`, for steps 20 to 28). Its fins are folded one after the other, as two single moves, and `symmetry` still reports them as partners (steps 27 and 28), because their creases are mirror images.

**Decision.** `symmetry` stays as it is and stays the judge of the folded plane. The Shape step keeps linking the two sliders of partners by it ("Both sides alike"), the first shape keeps opening the partners that were folded while the halves lay on each other, and the gallery keeps its "Symmetric" line. Only the rows of the step list stop using it.

### Other moves from the books

The survey of the books ([the squash folds of real planes](fold-moves.md#the-squash-folds-of-real-planes), [not in scope](fold-moves.md#not-in-scope)) names further moves. A move fits this design as a further variant of `Unit`, without a new mechanism, if it is a recipe of steps that the engine has. It then needs four things: a struct that holds what generates it, a function that builds its steps one after the other on the paper as it lies, a number of steps that follows from the struct alone, and its errors. Mirroring, the file, the step list and the numbering then work for it as they are.

| Move | Fits as a unit? | Why |
|---|---|---|
| Pleat (a valley and a mountain fold side by side) | Yes | Two folds. What generates it: the first line and the width. |
| Crimp | Yes | Two reverse folds ([what stays out](tucks-and-reverse-folds.md#what-stays-out)). |
| A nose rolled up several times (The Champ rolls it eight times) | Yes | The same fold repeated; the count is stored, so the number of steps follows from the struct. |
| The waterbomb base | Yes, if wanted | The Zip Dart folds it as a fold and a mirrored pair of inside reverse folds. As a unit it would be three steps from one line. |
| Rabbit ear, petal fold | Open | [D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) lists them as not covered: the ear is a vertex of six creases that stands up before it is laid flat. Each fits if someone finds a sequence of flat steps that gives its paper, as the review of the first squash design found for the squash. This design does not look for one. |
| Sink, the second half of the Collins lock, pulled or bent layers | No | They are not sequences of flat folds ([not in scope](fold-moves.md#not-in-scope)). A unit cannot hold what the engine cannot fold. |

None of these is part of step [B2](../ROADMAP.md#step-b2). The table says only that the type does not stand in their way.

### What the one fold gesture needs from this type

The design of the one fold gesture is the other half of step [B1](../ROADMAP.md#step-b1), built in step [B3](../ROADMAP.md#step-b3) ([request 180](../REQUESTS.md#r180)): paper is taken at a corner or an edge and laid somewhere, a second tool draws a line, and tuck, reverse fold and squash are offered at the line when the paper allows them.

| The gesture needs | The type gives |
|---|---|
| One value for what one gesture makes | A `Move`. The gesture gives a line; the kind chosen gives the unit; "Mirror" gives `Single` or `Mirrored` through `with_mirror`. |
| A preview while the pointer moves | `fold_move` answers with every step, the paper each moves and the packet after it. It is the work the screen asks for today (`fold_pair`, `squash`), in one call. |
| Words for what will happen | The variant of the move. The help line reads it and does not need to recognise a squash from its lines. |
| A move that keeps how it was constructed | The unit holds the player's construction: the line of the step or the hinge of the squash. The free line of a squash's reverse fold is not stored, so a later change of the gesture, or of an earlier move, builds it anew. |
| To change a move after it is made (both sides or one, another kind, another spine) | Each is a replacement of one move: `Mirrored(u)` for `Single(u)`, another `Unit`, another `spine`. |

Two things the gesture's design must settle itself: whether "Mirror" stays a switch for the next line or becomes a choice per move in the list, and the name of the screen's own type `propose::Move` (the kind of a line: fold, tuck, reverse fold, squash), which collides with the engine's `Move` and should become the kind of a unit.

## 3. Derived or stored: who reads what

**The cost of deriving.** Deriving the steps is folding: the partner of a step is searched on the packet after that step, and a squash reads its flap on the packet before it. So the derived steps exist where the packets exist, and nothing derives them a second time. The app's `Plane` folds the whole program once per change of the moves and keeps the packet after every step, as it does today; `run` gives it the derived steps beside the packets.

- A single step costs what it costs today: about 6 ms at the limit of 2,000 facets ([running times and limits](README.md#running-times-and-limits)). The presets have 8 to 64 facets.
- A mirrored move adds the search for the partner: the creases of the packet are compared for symmetry, and one or a few candidate folds are cut. The screen pays this today once, when the pair is made, and then compares all creases again in `symmetry` whenever it lists the rows. With moves it pays the search at every fold of the program and nothing for the rows.
- Measured: the test `the_presets_fold_one_side_at_a_time` folds all eight presets pair by pair with `fold_pair`, calls `symmetry` for each and folds each once more plainly; in a release build it takes 0.01 s for all of it. A program of a plane is derived in about a millisecond.
- A squash costs its two steps for each way the flap can open, at most eight ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)).

| Reader of the list | Reads | Why |
|---|---|---|
| The step list, its rows and their numbers | Moves | A row is a move |
| Undo and redo | The program (moves) | They restore a program, as today |
| "Delete this step", turning a fold, "Choose the place again", "Fold one side only" | Moves | Each replaces or removes one move |
| Folding on after an earlier move was edited | Moves | The later moves are derived again on the new paper. This is the gain: partners and squashes follow the edit |
| Walking through the plane | Moves for where a press stops; the kept packets for the picture | One press, one row ([D27](README.md#d27-what-the-fold-screen-decides-for-the-player)) |
| The fold animation | Derived steps and their previews | It shows each step as the step it is |
| The preview of a line that waits | `fold_move` | One call for all four kinds |
| The shape: `shape`, the sliders, `settle::edited` and what it keeps after an edit | Derived steps and step numbers | A hinge opens the fold of one step; "the same paper" is judged per step |
| `symmetry`, the first shape, the nose and upper side | Derived steps, through the packet | They judge the folded paper |
| The crease pattern, the landmarks, the FOLD export (`fold_file.rs`, `paper-cli --export-fold`) | The packet | They never read the list |
| `PlaneGeometry`, flight, rendering | The packet and the shape | Unchanged ([D9](README.md#d9-shaping-opens-folds-to-hinge-angles)) |
| The presets (`preset.rs`), `parse_program`, `paper-cli --program` | Moves, as text | They read a file and fold it |
| The journal's events | Moves, with their derived steps written beside them | A reader of a log should not need the engine to see what was folded |
| `FoldProgram::validate` | Moves | Every line of every unit and every spine point is checked, and the limit of 1000 counts derived steps, hinges and bends |

## 4. The file

### Version 2

The plane file ([D50](../interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program)) keeps its envelope. `format` becomes 2, and the program inside has `moves` in place of `steps`. The classic dart as a plane file:

```text
// A paper plane folded in Paperplane. To fly it, open this file in
// Paperplane: "Open a file" in the gallery, or drop it onto the window.
(
    format: 2,
    name: "Classic dart",
    program: (
        paper: (
            size: (width: 0.21, height: 0.297),
            grammage: 80.0,
            thickness: 0.1,
        ),
        moves: [
            Crease(Through(((0.105, 0.0)), ((0.105, 0.297)))),
            Mirrored(Fold(
                line: EdgeOnto(
                    moving: (((0.105, 0.297)), ((0.0, 0.297))),
                    target: (((0.105, 0.297)), ((0.105, 0.0))),
                ),
                direction: Valley,
                flaps: All,
            )),
            Mirrored(Fold(
                line: EdgeOnto(
                    moving: (((0.105, 0.297)), ((0.0, 0.192))),
                    target: (((0.105, 0.297)), ((0.105, 0.0))),
                ),
                direction: Valley,
                flaps: All,
            )),
            Fold(
                line: Through(((0.105, 0.0)), ((0.105, 0.297))),
                direction: Valley,
                flaps: All,
            ),
            Mirrored(Fold(
                line: EdgeOnto(
                    moving: (((0.105, 0.297)), ((0.0, 0.04351))),
                    target: (((0.105, 0.297)), ((0.105, 0.0))),
                ),
                direction: Valley,
                flaps: Only([0, 1]),
            )),
        ],
        shape: (
            hinges: [
                (step: 6, angle: 90.0),
                (step: 7, angle: 90.0),
            ],
            bends: [ ... ],
            orientation: ( ... ),
        ),
    ),
)
```

The shape is the one of the preset today, unchanged. A squash, here the nose lock of the Zero Fighter, is one entry:

```text
            Squash(
                hinge: Through(((0.074, 0.09375)), ((0.062, 0.09375))),
                direction: Valley,
                flaps: All,
                spine: Some(((0.074, 0.08775))),
            ),
```

A mirrored squash is `Mirrored(Squash(...))`.

**How a move is written.** There are six words at the start of an entry: `Crease`, `Fold`, `Tuck`, `Reverse`, `Squash` and `Mirrored`.

- A single move of one step is written exactly as the step: `Fold(...)`, not `Single(Step(Fold(...)))`.
- A single squash is `Squash(...)`.
- A mirrored move is `Mirrored(...)` around the unit written the same way.

So the nesting of the Rust types does not show in the file. The text form is produced by a private enum of these six variants (and one of the first five, for the inside of `Mirrored`), which `Move` is converted to and from (serde's `from` and `into`). The compiler keeps it in step with `Step`: the conversion matches every variant. Serde can also mark single variants of an enum as untagged, which would give the same text without the private enum; whether the RON reader in use (ron 0.12.3) reads that reliably is **unverified**, so the design does not rest on it.

**Why the version goes up.** [D50](../interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program) raises the version when an older program would read a newer file as a different plane or not at all. An older program does not know the field `moves`; with `format: 2` it says "saved by a newer Paperplane" and not "not a plane". Step [B2](../ROADMAP.md#step-b2) changes the file once: the paper's new values are added to `paper` in the same step.

### Reading versions 0 and 1

**Decision.** Every step of an older file is read as a single move. Then the pairs and squashes that the engine itself would derive are grouped. Nothing is recognised by geometry.

**Step 1: reading needs no converter.** A step of an older file is written exactly as the single move of that step. So the reader takes the field `steps` as another name for `moves` (a serde alias), and a file of version 0 (a bare program) or version 1 parses as it is, every step a single move. All moves are single, so step `i` is move `i`, and the shape reads unchanged. A file with both fields is refused.

**Step 2: grouping.**

```rust
/// The same program with runs of its moves grouped, where the grouped move
/// derives exactly the steps that are there. A program that does not fold is
/// grouped up to its first refused move.
pub fn regrouped(program: &FoldProgram) -> FoldProgram;
```

It goes through the moves from the first and tries, at each position, to replace a run of single steps by one move:

1. Four steps by `Mirrored(Squash)`.
2. Two steps, an inside reverse fold along a free line with a named spine and then a fold, by `Single(Squash)`: the hinge is the fold's line, the direction the fold's direction; tried with all flaps and with the runs of flaps from the top, with the reverse fold's spine and without a name.
3. Two steps by `Mirrored(Step)` of the first.

A candidate is taken only if `fold_move` folds it and its derived steps are equal to the stored steps, value for value. If no candidate is taken, the step stays a single move.

**Why this rule.** The test is exact equality of steps, so grouping can never change what a program folds: the derived steps of the grouped program are the stored steps. That is the guarantee the owner asked for, turned around: a group is only made where the generating data reproduces the members. A plane that was folded in the app with "Mirror" on has pairs that the engine made, so they group. A file written by hand can have a second fold that folds the same paper and is written another way (see [section 5](#5-checked-against-three-programs)); it stays two single moves, which is what the file says.

**Why not in the parser.** Grouping folds the program. `parse_program` stays a reader that folds nothing and cannot fail on the paper. The app calls `regrouped` after reading a file of version 0 or 1, a stored plane of the shelf or the plane in work; the journal reader calls it for the programs of an older session. A program that the app reads this way and saves again is written as version 2.

**Why not leave old files ungrouped.** It would lose nothing either. But every plane the owner folded so far would show a mirrored fold as two rows and a squash as two rows, and "Choose the place again" would not find its squash. The recognition code of today would have to stay for old files.

### The session log

The journal ([D63](../architecture/logging.md#d63-one-journal-per-session-in-three-layers)) holds programs in two places.

- **Kept states** (`planes/NNNN-*.ron`) are bare fold programs. Older ones have `steps` and read as above. New ones are written with `moves`.
- **Events.** `fold_made`, `fold_changed` and `folds_removed` name steps and their row today, and `line_offered` and `fold_refused` carry the steps asked for. The next format of the journal writes moves: `move_made { index, move, steps }`, `move_changed`, `moves_removed`, and the move in `line_offered` and `fold_refused`, each with its derived steps beside it, so that a person reading a log sees the folds without running the engine. The journal's format is 8 on `main`, and a branch that is not merged takes 9; the moves take the next free number when step [B2](../ROADMAP.md#step-b2) merges.
- **Reading older logs.** The reader keeps the event types of formats 1 to 8; `Step` is still a type of the engine, so they parse. A replay of an older session feeds its input into today's program, which then stores moves. The check of a replay compares only what both formats write alike (`replay::compared`); the event kinds above join its list of kinds that changed.

### The presets and the corpus programs

**Decision.**

- **The eight presets are rewritten as moves**, every pair of partners that follow each other as one mirrored move. They are what the player opens, and the walk through each preset must keep the number of presses that [D27](README.md#d27-what-the-fold-screen-decides-for-the-player) lists (5 for the classic dart, 8 for the Nakamura lock, and so on).
- **The Zero Fighter** (`tests/corpus/zero_fighter.ron`) is rewritten too, with its squash as `Squash`: step [B5](../ROADMAP.md#step-b5) puts it into the gallery.
- **The other corpus programs and the fuzz findings stay as they are**, with `steps`. They are the engine's tests, no player sees their rows, and left alone they prove with every test run that a file of version 0 still reads and folds to the same paper.
- **The texts of today are kept**: a copy of the eight presets and of the Zero Fighter as they are before step [B2](../ROADMAP.md#step-b2), in `crates/paper-fold/tests/flat/`. They are the reference for the rewritten files and the stored proof that old data stays readable.

For 8 of the pairs in the presets the engine's partner is not the stored second fold, value for value (see [section 5](#5-checked-against-three-programs)). Rewritten as mirrored moves, these presets fold the same paper within a nanometre, the engine's tolerance for lengths (`LENGTH_EPS`), and not bit for bit. The test `the_presets_fold_one_side_at_a_time` shows this today for all eight presets. If a pinned number of another crate moves by it, it is pinned again in the same commit and named in the report of the round.

### The test plan

"Every stored program folds to the same packet as before" is proved in four layers.

| What is proved | How |
|---|---|
| The engine gives the same answers once `FoldProgram` holds moves and nothing else has changed | `engine_dump` (`crates/paper-fold/examples/engine_dump.rs`) prints every answer of the engine for every preset, corpus program, fuzz finding and 400 random programs, with exact numbers. It is run on `main` before the first round and after it; the two files must be equal byte for byte. The tool exists for this. |
| A file of version 0 or 1 reads as the same steps | Every file of `presets/`, `tests/corpus/`, `tests/fuzz_findings/` and `tests/flat/`: the derived steps of the program read are the steps of the text, and a property test does the same for the random programs of the fuzz test, written as text of version 0 and of version 1. |
| Grouping changes no step | For every program above and for random programs with pairs and squashes made as the fold screen makes them: the derived steps of `regrouped(p)` equal the steps of `p`; ungrouping every move of `regrouped(p)` gives `p` again; every pair and squash that the generator made is grouped. |
| A rewritten file folds the same paper | Each rewritten preset and the Zero Fighter against its text in `tests/flat/`: the same facets with the same corners within a nanometre and the same steps moving them (the comparison of `tests/mirroring.rs`), the same partners from `symmetry`, the same panels from `build` within a nanometre. Where grouping was exact, the packets are equal bit for bit. |

Beside these:

- **The file versions.** A bare program, a file of version 1 and a file of version 2 open; a file of version 3 is refused as newer; a file with `steps` and `moves` is refused; a program written and read back is the same program (every preset, every corpus program, random programs).
- **The session log.** A recorded session of format 8 (those of `crates/paper-app/tests/journal_replay.rs`) reads and replays; its kept programs open.
- **The types.** Each refusal of the table in [section 1](#states-that-stay-representable-and-are-refused-when-folded) has a test that triggers it. `step_count`, `steps_of` and `move_of` agree with the derived steps of `run` for every program that folds (property test).
- **The fuzz test** makes random programs with all four kinds of move and checks every packet as it does today.

## 5. Checked against three programs

Each program is written as moves, and the derived steps are compared with the steps stored today. The comparison uses `engine_dump`, run on the checkout of this design (commit 74c7637 of 2026-12-13, with no random programs): for every step of every program it prints `partner(packet, mirror, step)`, the engine's mirror image of that step on the paper before it. A pair can be a mirrored move without changing a bit if that answer equals the next stored step, value for value.

Over all 76 programs that parse (448 steps), exact comparison alone makes 64 mirrored moves, and the programs shrink from 448 single steps to 384 moves.

**1. The classic dart** (`presets/classic_dart.ron`), 8 steps, 5 moves, as in the example at the top.

| Move | Steps | The engine's partner of the first step |
|---|---|---|
| `Crease` (centre line) | 0 | none needed: `OnMirrorLine` |
| `Mirrored(Fold)` (corners) | 1, 2 | equal to the stored step 2 |
| `Mirrored(Fold)` (slanted edges) | 3, 4 | equal to the stored step 4 |
| `Fold` (in half) | 5 | none needed: `OnMirrorLine` |
| `Mirrored(Fold)` (wings) | 6, 7 | equal to the stored step 7: the same construction with the mirrored point, `Mountain`, `flaps: All` |

All eight derived steps equal the stored ones. The hinges (steps 6 and 7) and the bends stay as written.

**2. The Zero Fighter** (`tests/corpus/zero_fighter.ron`), 29 steps, 24 moves.

| Moves | Steps | Result |
|---|---|---|
| `Crease` | 0 | single |
| `Mirrored(Fold)` (line 1, the bottom corners) | 1, 2 | partner equal to step 2 |
| `Crease`, `Crease`, `Fold` (line 2) | 3, 4, 5 | single: each is its own mirror image |
| `Mirrored(Crease)` (lines 3) | 6, 7 | partner equal to step 7 |
| `Mirrored(Crease)` (lines 4) | 8, 9 | partner equal to step 9 |
| `Fold`, `Fold` (lines 5, by two alignments) | 10, 11 | two single moves: the partner of step 10 is the stored fold except for the last digits of the point it lands on (0.10583610299999999 against 0.105836103) |
| `Mirrored(Fold)` (refold lines 3) | 12, 13 | partner equal to step 13 |
| `Fold` (line 6), `Fold` (in half), `Crease`, `Crease` | 14 to 17 | single |
| `Squash` (the nose lock) | 18, 19 | `hinge`: line 7, the line of step 19; `direction: Valley`; `flaps: All`; `spine: Some((0.074, 0.08775))`, the point that step 18 names. Checked by hand, see below |
| `Fold`, `Fold`, `Crease`, `Crease`, `Reverse` | 20 to 24 | single |
| `Fold` × 4 (the wings, the fins) | 25 to 28 | single: the paper is not symmetric after the squash, so the engine refuses a mirrored move (`PacketNotSymmetric`). `symmetry` reports the fins as partners all the same |

The hinges (steps 25 to 28) stay as written.

The squash, by hand. Before step 18 the paper is folded in half with the right half behind, so the left half lies as on the sheet: the keel is the line x = 0.074, and line 7 runs at y = 0.09375 toward smaller x. `squash` puts the corner where the spine meets the hinge, (0.074, 0.09375). From there the spine runs toward the nose, along (0, −1), and the hinge into the paper, along (−1, 0). The reverse fold runs halfway between them, at 225°, through the corner: the stored step 18 is `Free(point: (0.074, 0.09375), direction: 225.0)`, `Inside`, and names the spine by (0.074, 0.08775), the middle of the keel between the nose (y = 0.08175) and the hinge. The stored step 19 is the fold over line 7 by its construction, `Valley`. So the two stored steps have the form that `squash` gives for this hinge. Not checked: that `squash` returns them bit for bit, with `flaps: All` for step 18 and `Only([0, 1, 2])` for step 19. `engine_dump` does not call `squash`, and this design writes no code. It is the first test of the build.

**3. The Zip Dart** (`tests/corpus/zip_dart.ron`), 12 steps, 10 moves: a program with reverse folds as a pair.

| Moves | Steps | Result |
|---|---|---|
| `Crease`, `Crease`, `Fold` | 0, 1, 2 | single |
| `Mirrored(Reverse)` (the waterbomb base) | 3, 4 | partner equal to step 4: `Inside`, the mirrored line, no spine |
| `Mirrored(Fold)` | 5, 6 | partner equal to step 6 |
| `Tuck`, `Tuck` | 7, 8 | two single moves: the partner's point is 0.05249999999999999, the file says 0.0525 |
| `Fold` (in half) | 9 | single |
| `Fold`, `Fold` (the wings) | 10, 11 | two single moves: 0.07874999999999999 against 0.07875 |

No stored program outside the Zero Fighter names a spine (searched: `spine:` occurs in that one file). The partner of a reverse fold that names its spine is covered by a test of the engine, `the_partner_of_a_named_reverse_fold_names_the_mirrored_spine`: the partner names the mirror image of the point, and the pair folds the paper of the unnamed pair.

**The pairs that do not compare equal.** `symmetry` finds 15 pairs of folds that follow each other and whose second fold is not the engine's partner value for value. They fold the same paper; the second fold is written another way.

| Why they differ | Pairs | Where |
|---|---|---|
| The last digits of one number: the mirror image of a point is computed, and the file has the round number | 9 | Front Four (7, 8), The Champ (0, 1), Zero Fighter (10, 11), Zip Dart (7, 8) and (10, 11), three corpus darts, the corpus program `long_program` |
| On paper folded in half, the file names the second wing fold by the same points as the first; the engine names it by their mirror images, which lie at the same place of the packet | 6 | Front Four (5, 6), Heavy-Nosed Plane (9, 10), Nakamura lock (9, 10), Suzanne (8, 9), The Champ (11, 12), The Stable (8, 9) |

These are files written by hand. In a plane folded on the fold screen with "Mirror" on, the second fold is the engine's partner, so it compares equal.

## 6. Alternatives that were rejected

| Alternative | What it is | Why not |
|---|---|---|
| Groups as an annotation beside the flat list | The program keeps `steps` and adds `groups`: ranges of step positions, each with a kind (mirror, squash) and its data | It holds exactly the states the owner named: a mirror group whose steps are not mirror images, a squash group whose steps were edited. It adds more: ranges that overlap, that reach past the end, that go stale when a step is put in or taken out. Every edit would have to check the groups against the steps, which is the recognition of today done in another place. Its one gain is that old programs read new files. |
| A step kind `Squash` in the engine | `Step::Squash` with its own motion | [D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) says why it was given up: its review found that it adds no paper the engine could not fold with two steps, and that it accepted a squash that tears the paper. This design keeps the engine's three motions and puts the squash one level up, as a unit that the engine builds from two steps. |
| Store both folds of a pair and check them | A pair holds the fold and its partner; the engine checks at fold time that the creases are mirror images | The illegal state is still written down, only refused later. And the stored partner does not follow an edit: its flaps are positions on the paper as it lay when it was made. |
| A flag `mirrored` on every step | `Fold { .., mirrored: bool }` and so on | The flag is restated in every kind of step, and a squash is still two steps without a tie. |
| A mirror line in every mirrored move | `Mirrored { unit, across }` | See [the mirror line](#the-mirror-line-belongs-to-the-program): the same line repeated in every move, and files that can hold a different line in each. |
| A mirrored move that folds alone where its step needs no partner | `Mirrored(u)` makes one or two steps | The number of steps would depend on the paper. A step number would then not be a stable name, see [the hard case](#a-step-that-needs-no-partner). |
| Hinges that name a move and a side | `HingeAngle { at: move, side }` | It would make a hand-written file a little easier to count. It changes `Shape`, `shape`, every shape error, the Shape step, the journal and tests of `paper-flight` and `paper-render`, and every existing file's shape would need a converter. With a fixed count per move it is not needed for correctness. It stays possible later. |
| The squash of one side, then the squash of the other | The other order of the four steps of a mirrored squash | It needs a new search for the partner of a squash on paper that is not symmetric, see [a mirrored squash](#a-mirrored-squash). |
| Recognise groups in old files by geometry | Keep today's `squash_hinge` and `symmetry` for files of version 0 and 1 | A recognition by geometry can be wrong both ways: it can take a reverse fold drawn by hand for the first half of a squash, and it misses a squash whose hinge moved ([weakness 129](../WEAKNESSES.md#w129)). The exact comparison of `regrouped` cannot be wrong: it groups only what the engine derives. |
| Keep the flat list and recognise, as today | No change | [Weakness 129](../WEAKNESSES.md#w129), and the two gaps named under [D130](#d130-a-program-stores-moves-and-derives-its-steps). |

## 7. The build plan for step B2

Step [B2](../ROADMAP.md#step-b2) runs alone in `paper-app` (the roadmap says so). Four rounds, each merged with its proof before the next starts.

| Round | What | Proof | Touches |
|---|---|---|---|
| 0, main session | Run `engine_dump` on `main` and keep the file. Copy the eight presets and the Zero Fighter to `crates/paper-fold/tests/flat/`. Land the types of [section 1](#1-the-types) in `program.rs` | The workspace builds | `paper-fold`: `program.rs`, `tests/` |
| 1 | The engine and every reader of the list, with single moves only. `FoldProgram::moves`, the counts, `fold_move` for single moves, `run`, `MoveError`, `FoldFailure::Move`, the text form with `steps` as another name, the four edit functions. Every place that read `program.steps` reads the moves or the derived steps of `run` (a search for uses of the field finds about 200 lines in `paper-app`, 40 in `paper-fold` and 16 in `paper-flight` and `paper-render`; not every one is the program's list). The app still writes single moves, so it behaves as before | `engine_dump` equal byte for byte with round 0. `tools/check` without a changed expectation. The first test of all: `squash` on the paper before step 18 of the Zero Fighter returns the stored steps 18 and 19 | `paper-fold`, `paper-app`, test code of `paper-flight` and `paper-render`, `engine_dump` |
| 2 | Mirrored moves and squashes in the engine: `fold_move` for all four kinds, `with_mirror`, `SquashError<E>`, `regrouped`, `ungrouped`. The presets and the Zero Fighter rewritten. The fuzz test makes all kinds of move | The test plan of [section 4](#the-test-plan): grouping changes no step; each rewritten file against `tests/flat/`. `tools/check`; any pinned number that moved is named | `paper-fold`, its presets, one corpus file |
| 3 | The fold screen stores moves: "Mirror" through `with_mirror`, the squash as `Squash`. One row per move; delete, turn, "Fold one side only", ungroup, "Choose the place again" on moves. `reopen.rs` loses its recognition; `settle::turned` goes. Plane file version 2, `regrouped` on opening an older file, the journal's next format | The screen's tests, among them the mirrored squash of the Boomerang and the list of clicks of the Zero Fighter; a file and a session of each older version open; a review of what the player sees | `paper-app` |
| 4, main session | The pages: [D6](README.md#d6-the-fold-program-is-the-only-stored-state), [D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet), [D27](README.md#d27-what-the-fold-screen-decides-for-the-player), [D50](../interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program), [D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has), [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which) and the crate READMEs describe the program as it is; this page's text moves into them and the page goes to the archive; [weakness 129](../WEAKNESSES.md#w129) leaves its list | `jumanji check`; the README tests | `docs/`, the `CLAUDE.md` and `README.md` of `paper-fold` and `paper-app` |

**Frozen files.** No frozen source file is touched by the moves: not `crates/paper-geom/src/`, not `geometry.rs`, not `fixtures.rs`; `program.rs` is not frozen. `paper.rs` is touched by the other half of step [B2](../ROADMAP.md#step-b2), the paper's new values, not by this design. The workspace `Cargo.toml` needs no change: no new dependency. `docs/` and `crates/paper-fold/CLAUDE.md` (its lines on the only stored state and on undo) are frozen and belong to rounds 0 and 4 of the main session.

**Left for the round that changes the file format** (named by the review of the move types):

- `FlapChoice::Only` becomes a checked, sorted set without duplicates, so that one squash has one written form; today `All`, `Only([0])` and `Only([0, 0])` can give the same steps, and `regrouped` always picks `All`.
- `FoldFailure::Move { at, error: MoveError }` replaces `RefusedMove` and `MoveFailure`; the two do not stay beside it.
- `with_mirror` folds a squash up to three times (paired, alone, then `partner` per step); before the fold screen calls it on every pointer move, it reuses the single fold or the screen keeps the result.

**The order inside round 1.** Removing the field `steps` breaks every reader at once. So the round is one branch by one agent: first the engine with a method that gives the single steps, then the readers, then the method goes.

## 8. The choices taken

The owner left the design to its author (2026-12-13). These are the places where it had a choice.

| Choice | Taken | Reason |
|---|---|---|
| What a group stores | What generates its steps, never the steps | A group then has nothing to contradict ([request 195](../REQUESTS.md#r195)) |
| The shape of the type | Two levels: a `Move` is `Single` or `Mirrored`, around a `Unit` that is a step or a squash | "Mirrored" is said once and holds for every unit, also for one added later. No nesting of groups is possible |
| The names | `Move`, `Unit`, `Single`, `Mirrored`, `Squash` | "Move" is the word of the screen's list "What the line does" and of the owner's request. `Step` keeps its meaning |
| A mirrored move whose step needs no partner | Refused; the screen stores such a step as single | The number of steps of a move follows from the move alone |
| What names a fold | The step number, as today | The engine below works in steps; with a fixed count the number is stable; every existing shape stays valid |
| The mirror line | One per program | One plane of symmetry; nothing in a move can disagree with it |
| The order of a mirrored squash | Each step followed by its partner | No new search; one rule for every unit; the order the screen makes today |
| A refused move | Folds nothing | The list never shows half a move |
| One side of a move | Make it single, or ungroup it | The types hold no half pair, so the edit is a visible replacement |
| `symmetry` | Stays, as the judge of the folded paper | Partners exist that are not mirrored moves (the Zero Fighter's fins) |
| How a move is written | A single step exactly as the step; `Squash(...)`; `Mirrored(...)` | A person reads it; an old list of steps is a valid list of moves |
| Old files | Read as single moves, then grouped where the grouped move derives exactly the stored steps | Loses nothing, changes no step, needs no converter and no recognition by geometry |
| Where grouping runs | In `regrouped`, called by the app and the journal reader, not in the parser | Grouping folds; reading does not |
| Presets and corpus | Presets and the Zero Fighter rewritten; the other corpus programs left with `steps` | Players see the presets' rows; the corpus proves that version 0 reads |
| The file version | 2, changed once in step [B2](../ROADMAP.md#step-b2) together with the paper's values | [D50](../interface/saving.md#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program) |
| Bends | Not part of this design | See below |

## What is open

- **Bends are stored as two bends.** The two elevators of a plane are two entries of `Shape::bends`, linked by `partner_bend` when they are made and by `symmetry` afterwards. That is the flat list of this page again, for the shape. A mirrored bend would be the same idea. It is left out so that the build changes one list, not two. Added later, it raises the file version once more.
- **Whether `squash` returns the stored steps of the Zero Fighter bit for bit**, see [section 5](#5-checked-against-three-programs). If it does not, the rewritten file is compared within a nanometre like the presets.
- **Whether the mirrored squashes that the screen made so far group.** The screen counts the flaps of the fold over the hinge on other paper than this design does (see [how the steps are derived](#how-the-steps-are-derived)). Where the two counts differ, `regrouped` leaves the four steps as two mirrored moves, two rows as today, and nothing is lost. Round 2 of the build measures it on the screen's test planes.
- **Pinned numbers after the presets are rewritten.** Six presets fold the same paper within a nanometre and not bit for bit. Whether a pinned value of the flight model, the renderer or the stored pictures moves is found in round 2.
- **The screen's squash of the Zero Fighter.** The fold screen offers other flaps for this squash than the program's ([its page](zero-fighter.md#fold-it-by-hand-on-the-fold-screen), item 18). Moves do not change that; it is a matter of the flaps the screen suggests.
- **A unit for the rabbit ear and the petal fold** needs a sequence of flat steps that nobody has found yet, see [other moves from the books](#other-moves-from-the-books).
