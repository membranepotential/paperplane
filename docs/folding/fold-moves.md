# Folding: fold lines from alignments, and the squash fold

This page is a design. Nothing on it is built. Written 2026-12-11 for request 134; [ROADMAP step 6](../ROADMAP.md#step-6-decide-on-more-folds-tape-and-cuts) decides when it is built. A probe of the squash fold exists in test code only ([the probe](#the-probe)).

The outcome in three sentences. Every fold line is fixed by alignments that use up its two degrees of freedom, so one new kind of line construction, a pair of one-equation alignments, gives the four constructions the engine lacks (Huzita–Justin axioms 4 to 7) without a variant per axiom. The squash fold is a mirror move like the others: each of the four parts of the flap moves by one or two mirrors, so the sentence "no mirror of facets gives it" in [what stays out](tucks-and-reverse-folds.md#what-stays-out) is wrong. It becomes a third motion of a flap with a spine at a line, beside the inside and outside reverse fold, with the same spine search, the same halves and the same layer rule, and without a search over layer orders. The probe folds the Sky King and the Boomerang up to and including their squash with every oracle green, and it changes D44's spine rule so that real noses with two folds on the keel line are accepted.

Decisions on this page:

- [D108: A fold line is fixed by alignments that use its two degrees of freedom](#d108-a-fold-line-is-fixed-by-alignments-that-use-its-two-degrees-of-freedom)
- [D109: The squash fold is a third motion of a flap with a spine](#d109-the-squash-fold-is-a-third-motion-of-a-flap-with-a-spine)

Related: [folding](README.md) (D7, D8), [tucks and reverse folds](tucks-and-reverse-folds.md) (D43 to D45), [model, section 4.1](model.md#41-the-parts-of-a-program), [research: folding](../research/03-folding.md), [research: books](../research/15-books.md), [research: planes](../research/08-planes-and-throws.md).

## Terms

These come on top of the [terms of the folding page](README.md#terms) and of the [tucks and reverse folds](tucks-and-reverse-folds.md#terms).

- **Alignment** (new): one condition that a fold line must meet, between features of the paper (points and lines) or between a feature and the fold line itself. It uses one or two of the line's two degrees of freedom.
- **Degree of freedom**: one number that can vary independently. A line in the plane has two, for example its angle and its distance from the origin.
- **Moving feature**: the point or line of an alignment that lies on the side of the fold line that moves.
- **Hinge** (new on this page): the line along which a flap is folded onto the paper it hangs on. A squash fold takes the step's line as its hinge.
- **Squash fold**: a flap that is folded onto itself along a spine, and lies folded over a hinge, is opened and pressed flat so that its spine lands on the hinge.

## D108: A fold line is fixed by alignments that use its two degrees of freedom

### The principle, checked against the source

A fold line has two degrees of freedom. Each alignment that a fold can make gives one or two equations for them. Lang enumerates all of them ([Lang, *Origami and Geometric Constructions*](#sources), pp. 44–45, tables 9 to 12):

| Alignment | Equations |
|---|---|
| A point onto another point | 2 |
| A line onto another line | 2 |
| A point onto a line | 1 |
| A line onto a point | 1 |
| A line onto itself (the fold is at a right angle to it) | 1 |
| A point on the fold line | 1 |

Two alignments of one equation fix a line; one alignment of two does alone. Lang's table 12 gives the pairs:

| | Point onto line | Line onto point | Line onto itself | Point on the fold |
|---|---|---|---|---|
| **Point onto line** | O6 | | | |
| **Line onto point** | O6 | O6 | | |
| **Line onto itself** | O7 | O7 | not possible | |
| **Point on the fold** | O5 | O5 | O4 | O1 |

O2 is "point onto point" alone and O3 "line onto line" alone. The pair "two lines each onto itself" has no solution unless the two lines are parallel, and then infinitely many (Lang, p. 45). So the owner's proposal holds as written, with one refinement from the source: "point onto line" and "line onto point" are two alignments, which differ in which feature moves. Lang counts these pairs to show that the seven axioms are complete. (Lucero adds an eighth operation, the fold along a line that exists, which makes no new line; [Lucero 2017](#sources). In the engine that is `Through` with two points of a crease.)

### The type

Today `LineSpec` has `Through` (O1), `PointOnto` (O2), `EdgeOnto` (O3) and `Free`. The design keeps all four, unchanged, and adds one variant for every pair of one-equation alignments that the four do not already spell:

```rust
pub enum LineSpec {
    Through(PaperPoint, PaperPoint),                                  // O1, as today
    PointOnto { moving: PaperPoint, target: PaperPoint },             // O2, as today
    EdgeOnto { moving: (PaperPoint, PaperPoint), target: (PaperPoint, PaperPoint) }, // O3, as today
    Free { point: DVec2, direction: Angle },                          // as today
    /// Two alignments of one equation each: O4 to O7.
    Aligned { pair: Alignments, which: u8 },
}

/// An alignment of one equation. A line is the line through two points of the paper.
pub enum Alignment {
    /// The fold passes through the point.
    OnFold(PaperPoint),
    /// The point moves and lands on the line, which stays.
    PointOntoLine { point: PaperPoint, line: (PaperPoint, PaperPoint) },
    /// The line moves and lands on the point, which stays.
    LineOntoPoint { line: (PaperPoint, PaperPoint), point: PaperPoint },
    /// The line lands on itself: the fold is at a right angle to it.
    LineOntoItself((PaperPoint, PaperPoint)),
}

/// Two alignments that fix a line. Built only by `Alignments::new`.
pub struct Alignments { first: Alignment, second: Alignment }
```

- **No over- or under-determined line can be stated.** A line is either one alignment of two equations (`PointOnto`, `EdgeOnto`) or exactly two of one (`Through`, `Aligned`). `Alignments` has private fields; `Alignments::new` refuses the two pairs that the other spellings or the source rule out: two points on the fold (that line is `Through`, and one line has one spelling) and two lines each onto itself (not possible). It puts the two in one order (the order of the enum, then of the points), so that one line has one value. The file reads `Alignments` through `new` (`#[serde(try_from)]`), so a file cannot hold the two forbidden pairs either.
- **Saved files load unchanged.** The four old variants keep their names and fields, and their meaning. A new file with `Aligned` does not load in an older program, as for every new step kind.
- **Which side moves.** The paper on the left of the line moves (D7). An alignment with a moving feature (a point onto a line, a line onto a point) puts that feature on the left. A pair of two such alignments must agree; a candidate line that puts the two moving features on opposite sides is no candidate (see below). O4 (a point on the fold, a line onto itself) has no moving feature: there the first point of the line onto itself lies on the left.
- **The fold screen's line tools** and the fuzz test get the new lines through this one variant; `validate` checks its points as for the others (`PointOffSheet`).

Rejected:

- **A variant per axiom** (`Perpendicular`, `PointOntoLineThrough`, ...). Four variants that each restate a pair of the same four alignments, and four solvers where one serves.
- **A list of any length** (`Aligned(Vec<Alignment>)`), refused by `validate` unless its equations sum to two. It can state three alignments or one, so the type would not say what it holds.
- **Two alignments without the moving side** (Lang's "point onto line" and "line onto point" as one). Then `Aligned` could not say which side moves, and the player could not fold the line onto the point.

### Several solutions

A pair can have more than one line: O5 up to two, O6 up to three (Lang, p. 46: a line meets the cubic curve of the alignment in at most three places), and O7 and O4 one. `EdgeOnto` today has two (the two bisectors) and chooses by geometry: it lays the moving edge on the part of the target line where the target edge lies ([D7](README.md#d7-fold-lines-are-defined-by-landmarks)). The same rule, read for alignments, is:

1. Each line given by two points is a **segment** on the paper, not an infinite line: "the corner onto the edge" means onto the edge as far as it goes. A moving point must land on the segment of its target, a moving line must pass its target point within its segment. Lines that miss are no candidates.
2. A candidate whose moving features lie on opposite sides of it is no candidate.
3. The candidates that remain are counted along the first target segment, from its first point, by where the moving feature lands. `which` names one of them, from 0. The file writes `which` only when it is not 0.

This stays true when earlier steps are edited, as far as anything can: the features are points of the paper (D7), so the order of two landings along the same segment of the paper changes only where they swap, which is where two solutions meet (a double root). On real paper the folder sees the same thing: two places on the edge where the corner can land, the nearer and the farther one from the edge's end.

No candidate: `FoldError::LineUndefined`, as for two points that coincide. Fewer candidates than `which` asks for: a new error, `FoldError::NoSuchLine { found }`, so the screen can say "this construction has 1 line here, not 2".

### Axiom 6 and its cubic

O6 (two points each onto a line) needs the roots of a cubic (Lang, pp. 46–47). The principle gives O6 at no cost in the type: it is the pair of two "point onto line" alignments, and leaving it out would need one more rule in `Alignments::new`. The cost is the solver: the three real roots of a cubic by the trigonometric method (closed form, about 40 lines), with the near-double root treated as one root where two landings lie within the finest detail (D7) of each other. No plane of the survey uses it: none of the 56 rows names a construction beyond O1 to O3 for its folds, and the folding aids the owner asked for are its use (unverified for planes outside the survey). Recommendation: build it with the others; it is the one place where the solver is longer than a formula.

### Numbers

- The constructions use the tolerances of `construction.rs` today: `PARALLEL_SINE` for parallel lines (O7 with parallel lines has no line, O4 always one), `LENGTH_EPS` for a point on a line.
- A candidate line is moved onto the corners it passes a hair away, as every line is (D7, D71), and so stays within 0.01 mm of its construction.
- O5: the moving point lies on the circle around the point on the fold; that circle meets the target line in 0, 1 or 2 points. A discriminant within the square of the finest detail counts as one point (the tangent line). O6 as above.
- **The fuzz test** draws `Aligned` lines like the others, from landmarks and creases of the packet: a pair of alignments, each feature from the landmarks and edges, and `which` from 0 to 2. Its check of the fold line ([README, the fuzz test](README.md#the-fuzz-test)) gets one more line: every alignment of the step holds on the folded packet within 0.02 mm (a moving point lies on its target segment, a point on the fold lies on the crease, a line onto itself crosses the crease at a right angle within the angle that 0.02 mm over the sheet allows).

### What the fold screen needs from the engine

The screen itself is not part of this design. It needs two answers from `paper-fold`:

```rust
/// What the player picked, in order: a landmark or a point on an edge, or an edge or crease.
pub enum Pick { Point(PaperPoint), Line(PaperPoint, PaperPoint) }

/// The alignments that the picks can mean, as the screen offers them in a list.
pub fn readings(picks: &[Pick]) -> Vec<Reading>;

/// The lines that the picks give on this packet, each with its spec, nearest to the pointer first.
pub fn candidate_lines(packet: &Packet, picks: &[Pick], pointer: DVec2) -> Vec<Candidate>;

pub struct Candidate { pub spec: LineSpec, pub line: ResolvedLine }
```

- A point pick can mean: on the fold, the moving point of "point onto line" or "point onto point", the target of "line onto point" or "point onto point". A line pick can mean: the target of "point onto line", the moving line of "line onto point", a line onto itself, or one edge of "line onto line". `readings` lists the combinations of the picks so far that fix a line (two degrees of freedom), and those that need one more pick.
- `candidate_lines` gives every line of every reading, the solutions of O5 and O6 as separate candidates with their `which`. The pointer chooses: the nearest candidate to it is the one the screen shows, and the next press of the same tool key cycles. Two picks give at most a handful of candidates, so the engine solves them all per pointer move; the fold screen already keeps answers per packet and line ([what the fold screen asks](README.md#what-the-fold-screen-asks)).
- The tools of the screen today ("Two points", "Point to point", "Edge to edge", free) stay as they are; the advanced tools are readings of the same picks.

### The test that breaks D108

The design fails, and is cut back, if any of these fails:

1. Every preset, corpus and fuzz-finding program reads back and folds bit-identically (the old variants unchanged).
2. For each of O4 to O7, a line built by hand from the source's definition (Lang, pp. 44–46) equals the engine's candidate within 1 nm, at a hundred random features; O6 against Messer's cube root of 2 (Lang, p. 46, figure 34): the corner lands at a height that divides the edge in the ratio 2^(1/3).
3. The fuzz test with `Aligned` lines finds no line that breaks its alignments by more than 0.02 mm, and no `which` that names another line after the program is written and read back.

If (2) fails for O6 only, O6 is cut and `Alignments::new` refuses two "point onto line" alignments: the one extra rule that including it saved.

## D109: The squash fold is a third motion of a flap with a spine

### The squash folds of real planes

Three readers went through the step pictures of the books and pages in the library (Toda's *Paper Airplane Book* and the Sky King photos, chapter 4 of Collins' *The New World Champion Paper Airplane Book*, Ita's and Ita and Frasco's books). Numbers are derived from the pictures and the paper size unless marked "measured" (read off a picture, about ±4 mm). `V` is where spine and hinge meet, `φ` the angle between them inside the flap.

| Plane, step | Source | Flap (layers per half) | Spine, hinge | `φ` | Result | D109 |
|---|---|---|---|---|---|---|
| Zero Fighter 9.1 | Toda | the nose tip, 4 | the keel; a crease at a right angle to it | 90° | a square diamond with the hinge as its diagonal; Toda calls the squash and folding half of it behind the lock | claimed, not probed |
| The Flyer 7, The Shooter 8 | Toda | the nose tip, 4 to 5 | as the Zero Fighter | 90° | as the Zero Fighter | claimed, not probed |
| Sky King 10 | Toda, step photos | the nose tip, 4 | the keel `y` = 105 mm; `x` = 166.55 mm | 90° | square diamond `L-P-K-E` | **probed**: folds, oracles green |
| LF-What? 10B, Locked and Loaded 8, Ultra Glide 12 | Collins | the nose tip, 3 to 5 | the keel; a crease at a right angle to it | 90° | a kite (a square for a 45° nose); Collins calls it "Toda's locking system" | claimed, not probed |
| Suzy Lock 8A | Collins | the nose tip, at least 4 | the keel; `y` ≈ 150 mm (measured) | 90° | square | **refused** by the probe, see [the probe](#the-probe) |
| Bass Ackwards 9 | Collins | the rectangular end, 2 | the centre fold; the line at right angles to it at its end | 90° | a pentagon, a square diamond after step 10A | claimed, not probed |
| Boomerang 6A–6B | Collins | the corner at the fold, 1 | the fold; a slanted line to the far corner | 68.9° | a kite with 68.9° at `V` | **probed**: folds, oracles green |
| Boomerang 15–17, Bird of Prey 4 and 6 | Collins | not determined from the pictures | not determined | – | flat | open |
| Deco Dart 9 | Ita | an ear flap, 2 | the line to the ear's tip; the centre line | about 30° | a kite symmetric about the centre line | claimed, not probed |
| UFO 8–9 | Ita | each of four frame corners | the corner's diagonal | 90° | square | claimed, not probed |
| Bat 16, Martian Cruiser 4, Deco Dart 22–23 | Ita | partly not determined | – | – | – | open |

Every squash fold the readers could fix is a squash of one flap with a spine onto a hinge, with the spine landing on the hinge. The nose lock of Toda's four planes and of Collins' Toda-lock planes is one move: the nose tip, squashed on a crease at a right angle to the keel, and then half of it folded behind along the hinge. Gremlin, Martian Fighter and Allosaurus (Ita) need no squash. The sources show the tip lying flat beyond the hinge before the squash; the probe folds it over the hinge first, which gives the same paper (see [what is open](#what-is-open)).

### Checking "no mirror of facets gives it"

The sentence in [what stays out](tucks-and-reverse-folds.md#what-stays-out) is wrong: a squash fold moves every part of the paper by mirrors. Take a flap of two layers joined at a spine `s`, lying folded over a hinge `h` onto the paper it hangs on. Call `A` the layer that lies against that paper and `B` the other one. The spine meets the hinge at `V`, at the angle `φ` inside the flap. Let `ℓ` be the bisector of `h` and `s` at `V`. On the packet, before the move:

| Part | Moves by | Why |
|---|---|---|
| `A` between `h` and `ℓ` | nothing | It stays hinged on its paper. |
| `A` beyond `ℓ` | the mirror in `ℓ` | `ℓ` bisects the angle of `h` and `s`, so this mirror puts the spine of `A` on `h`. |
| `B` between `h` and `ℓ` | the mirror in `h` | `B` turns back across the hinge and lies flat beside the paper it hangs on. |
| `B` beyond `ℓ` | the mirror in `ℓ`, then the mirror in `h` | Two mirrors are a turn about `V` by `φ`: the part keeps its face and its spine lands on `h`, beside the spine of `A`. |

`A` and `B` are cut by the same line `ℓ` on the packet: `B` lies on `A`, and its part beyond the mirrored bisector `R_h(ℓ)` after the mirror in `h` is its part beyond `ℓ` before it. Afterwards the two parts beyond `ℓ` lie side by side and face the same way, so the spine lies flat; the hinge crease of `B` lies flat too.

**At `V` on the sheet.** Before the move four creases meet at `V`: the hinge creases of `A` and `B`, the spine, and the spine's line beyond `V` in the paper the flap hangs on (two folds that cross). The sectors are `φ, φ, 180° − φ, 180° − φ`. Afterwards the spine and the hinge crease of `B` are flat, and the two halves of `ℓ` (one on `A`, one on `B`) are new. Four creases meet again, with the sectors `180° − φ`, `φ/2`, `φ`, `180° − φ/2`; the alternate sectors sum to 180° (Kawasaki) for every `φ`, and three creases of one kind meet one of the other (Maekawa). In the square base (`φ` = 90°) these are 90°, 45°, 90°, 135°.

So the owner's proposal holds for the geometry. It does not hold in the form "one move about a point of which the reverse fold is a case" (candidate b below): the reverse fold and the squash fold take the same input and find the same halves, but move them by different mirrors.

### Candidates

| | (a) A squash step with its own construction | (b) One move about a point with four creases | (c) A third motion of a flap with a spine (recommended) |
|---|---|---|---|
| Input | the flap and its hinge | the point `V`, a line through it, the flap | `Squash { line, flaps }`, `line` the hinge, exactly as `Reverse { line, way, flaps }` |
| Which paper moves | own code to find the spine and halves | a new search for the four sectors at `V` | the halves of D44 (`split_at_spine`): the spine is the folded crease that ends on the line, the two halves hang on paper along it |
| Mirrors | as in the table above | the creases at `V` from one angle, the mirrors from them | as in the table above |
| Layer order | own rule | a local order at `V`, then a global one: a new rule | `motion::Plan` with three halves: the near part of `B`, the far part of `B` (two mirrors, so its order stays), the far part of `A`; the near part of `A` stays |
| Reverse fold | separate | must be expressed as a vertex move; old files are read and translated | unchanged; shares the spine search and `Plan` |
| New code | most | most, and a translation of `Reverse` | least: a `flips` flag per half, a nesting check for any number of halves, and the cut along `ℓ` |

(b) is rejected: the reverse fold and the squash fold do not reduce to one input. A reverse fold has a free line across the spine; a squash fold has none, its bisector follows from the spine and the hinge. A common "vertex move" would need its own input for each case, and translating `Reverse` into it adds a second spelling of the same step. What the two moves do share, the flap with a spine at a line and the layer rule, (c) shares.

(a) is rejected: it would repeat the spine search and the halves of D44 for the same flaps.

### D109 in full

**What the step says.** `Step::Squash { line, flaps }`. The line is the hinge; the paper on its left is the flap, chosen as for a fold. There is no direction and no way: which half turns across the hinge follows from the paper (the half that does not lie against the paper it hangs on), and where the spine lands is fixed (on the hinge). The step list says "Squash the flap on the crease of step 9".

**What moves.** The flap must be a flap with a spine at the line (D44, the three conditions), and both of its halves must lie folded over the line onto the paper they hang on. The moved paper is cut along the bisector `ℓ` of the hinge and the spine at `V`, the flap only; the parts move as in the table above. A half may hold more than one facet, as for a reverse fold: the pieces of each half beyond `ℓ` turn together.

**Layer order, without a search.** For a flap that lies on its paper (the other case is the same upside down), bottom to top:

```text
[ staying paper below the paper that B hangs on, and that paper ]
[ B near the hinge, its order reversed ]        lands level with the paper it hangs on
[ B beyond ℓ, its order kept ]                  two mirrors keep the order
[ staying paper above the paper of B, A near the hinge among it ]
[ A beyond ℓ, its order reversed ]              lands right on A near the hinge
[ staying paper above A ]
```

Each moved part uses the landing of D43 ("against its paper"), which `Plan` already computes: `B` lands against the paper it hangs on (it lies beside it, so "against" and "level with" give the same set of paper above it), `A` beyond `ℓ` against `A` near the hinge, which does not move. The three parts must nest: whatever lies above a part lies above every part below it; otherwise the step is refused as `PassesThrough`, as for a reverse fold. Every choice is fixed by the paper; nothing is tried.

**Refusals.**

| Rule | Error |
|---|---|
| The flap has a spine at the line (D44). | `NoSpine { at }` |
| Both halves lie folded over the line onto their paper. A tip that sticks out flat beyond the line is folded over first, by a fold step. | new: `NotFolded { at }` (the probe uses `NoSpine`) |
| No paper blocks `B` turning across the hinge or `A` turning across `ℓ`, except paper that stays on the same side of it, as for a tuck. | `Blocked { by, at }` |
| Not too thick, no slivers along `ℓ`, not too many facets. | `TooThick`, `Sliver`, `TooManyFacets`, as for every move |
| No paper through paper (the four conditions of D43). | `PassesThrough { by, at }` |

### Not in scope

| Move | Planes that need it | Why no candidate covers it | What real paper does that the model cannot |
|---|---|---|---|
| Waterbomb and other collapses of a creased square | Starfighter (Collins, steps 6–8), Ring Thing step 12A, Turnip, Lock Wing Glider, Dilophosaurus, Triceratops, T-Rex (Ita, Ita and Frasco) | Many creases fold at once about one point; one hinge per half does not describe it. The waterbomb base itself is already foldable as a fold and two inside reverse folds that are partners (D44, the Zip Dart), and the same route may serve these planes; that is a question for each program, not a move. | The paper stands up in 3D during the move; every crease is straight and the end is flat. |
| Rabbit ear | Deco Dart, Bat (Ita), Pteranodon, Torosaurus, Stegosaurus, Pterodactyl (Ita and Frasco) | Three bisectors of a triangle and a fourth crease meet at its incentre; the ear stands up and is laid to one side. It is a vertex of six creases, not a flap with a spine and a hinge. It may be a later move of its own (a flap without a spine, the corner of a triangle), not a case of D109. | The ear stands in 3D until it is laid flat. |
| The Collins lock | Pro Glider (12A–13D), Pro Glider 2.0, Broad Diamond, Max Lock, LF-FF | Its first half (12A–D) is a collapse at a vertex on the nose edge, which the reader reads as a reverse fold. Its second half (13A–D) pulls layers of a strip out and down until a corner slides against the other layers: folded edges move to new places. That is not a sequence of flat folds, and the reader could not fix the final creases. | Layers slide along each other; the paper is strongly bent during the collapse. |
| Petal fold, sink, twist | Bird of Prey (petal); none of the survey for sinks and twists | A petal fold is two squash folds' worth of paper lifted about a line across them; a sink turns paper inside out through itself. Neither has a spine and one hinge. A solver for crease patterns is out by the owner's decision (request 134). | The petal stands up during the move; a sink pushes paper through a vertex. |
| Pulling layers or bending them | Bird of Prey's camber, the Ring Thing's ring | Paper that stays bent is not a flat fold. | Bending. |

### The test that breaks D109

Written before the probe was built.

1. **The reverse fold is reproduced exactly.** The candidate shares the motion code with `Step::Reverse` (the `flips` flag and the nesting check for any number of halves). Every program of `tests/corpus`, `tests/fuzz_findings` and `presets` folds to bit-identical packets after every step, with the shared code and with the code of `main`.
2. **The squash folds of the sources fold.** Every squash fold of the table above that D109 claims, folded after the steps before it, passes the oracles of the fuzz test: the area of the sheet, no torn crease, Maekawa and Kawasaki at every vertex, the crease recorded by the step, and the layer order by sample points (which shares no code with the engine). The spine lands on the hinge.
3. **No search.** The order comes from `Plan`, which computes one order from the piles; its cost grows with the number of layers as for a tuck or a reverse fold, and nothing is tried twice.

If (1) or (2) fails, the candidate is cut back or replaced; no case per plane is added.

### The probe

The probe is test code in `paper-fold`: `squash.rs` (behind `#[cfg(test)]`, with `Motion::Squash` likewise), its tests in `tests/squash.rs`, and the shared changes in `motion.rs`. It adds no public API, no file format and nothing to `PlaneGeometry`.

**Result of the breaking test.**

1. **Held.** All 74 programs of `tests/corpus`, `tests/fuzz_findings` and `presets` (408 packets, one after every step) are bit-identical with the probe's code and with the code of `main`. Only three steps in them are reverse folds (two in `zip_dart.ron`, one in `reverse_halves_on_both_sides.ron`), so the fuzz test's reverse folds and the tests of D44 carry the rest: all `paper-fold` tests pass.
2. **Held for what the probe claims, with one refusal.** These fold up to and including the squash, with the oracles green after every step and the spine on the hinge: the square base, a slanted hinge at 70°, the Sky King (step 10, 4 layers per half), the Boomerang (steps 6A–6B, 68.9°) and the nose of a dart with its corner flaps inside. The **Suzy Lock** (8A) is refused. Its corner layers lie folded over the hinge inside each half, but they are joined to their half only through the body, not through the tip. So each is a flap of its own: chosen without them, the main layers are blocked by them (`Blocked`); chosen with them, the tip falls into more than two parts at the spine (`NoSpine`). A reverse fold of the same tip is refused in the same way. That is a limit of D44's halves, not of the squash, and stays open below.
3. **Held.** The probe calls `Plan` once with three halves; nothing is tried twice.

**A change to D44's spine.** The Sky King showed that D44's rule "exactly one line of folded creases ends on the fold line" refuses real noses: its step 6 carried an edge onto the keel line, so two folds lie on the keel line, and the corner flaps of step 5 make a second line. The probe replaces the rule:

- The spine is the line of the newest fold among those that end on the line. A fold made later wraps around every older fold on its line, which stays folded inside its half.
- Only that fold opens; cut there, the paper must fall into exactly two halves, as before.
- Two lines whose newest folds come from the same step are refused, as before (`NoSpine`, naming the second line).

The fingerprint above shows no change on the programs. One test of D44 changes its error: a corner of a sheet folded in half twice is now refused as `PassesThrough` instead of `NoSpine`, because the newer fold is its spine and the older fold inside would have to pass through paper.

### What follows for the other crates

Described here, not built.

- **The fold animation.** A fold today turns one flap about one hinge. A squash fold moves four creases about `V` together: the hinge crease of `A` stays folded, `ℓ` folds on both halves, and the spine and the hinge crease of `B` open. During the move the vertex at `V` is a degree-4 vertex with the sectors of the result. For a flat-foldable degree-4 vertex with sector angles `α1` to `α4` (`α1 ≤ α2 < α3, α4`), Foschi, Hull and Ku give two modes ([Foschi, Hull, Ku 2022](#sources), Theorem 1): in the first, `ρ1 = ρ3`, `ρ2 = −ρ4`, and `tan(ρ2/2) = −cos((α1+α2)/2) / cos((α1−α2)/2) · tan(ρ1/2)`; in the second, `ρ1 = −ρ3`, `ρ2 = ρ4`, and `tan(ρ1/2) = sin((α1−α2)/2) / sin((α1+α2)/2) · tan(ρ2/2)` (`ρ > 0` valley). One angle drives the other three; the animation steps that angle from 0 to 180°. The reverse fold needs the same formulas, with the sectors of D44. The opening of the flap from folded to standing (the first half of a real squash) is outside these formulas: there the paper leaves the four creases and the vertex is not rigid. The animation can show it as the flap turning about `h` to 90° first and then the vertex closing.
- **The Shape step.** A squash fold does not open, like a reverse fold ([D45](tucks-and-reverse-folds.md#shaping-d9)): its vertex has one degree of freedom, and in the planes of the table the fourth crease at `V` is the spine of the body (the keel), which stays pressed flat while the plane flies, so the three others stay at 180° too. A hinge on a squash step is refused as `Locked { step, by: None }`. Where the fourth crease is free (the square base of the probe), the vertex could open by one angle; no plane needs that.
- **The crease pattern** is computed from the facets (`fold_assignment`), so it needs nothing: the spine and the hinge crease of `B` show as flat, `ℓ` on both halves as new creases. The FOLD export follows.
- **The flight geometry** needs nothing: the packet is flat, and `PlaneGeometry` sees facets.
- **The step list** names the step "Squash the flap on" and the hinge, as it names a reverse fold.
- **The fold screen** asks the fewest picks: the squash tool asks for the flap only. The engine can list, for a packet, every line along which a flap with a spine lies folded onto its paper (a new question, `squash_hinges(packet)`), so a tap on the flap gives its hinge, and the preview shows the result. There is no way to pick and no direction.

## What is open

- **Squash folds whose spine does not land on the hinge.** The spine could land on any line through `V` between the hinge and its own place; the bisectors then change and the result is a kite instead of a diamond. One more angle would say where. No plane of the table needs it, so D109 leaves it out.
- **A flap that lies flat beyond the hinge.** In every source the tip lies flat beyond a crease made earlier, and the squash folds it over and opens it in one gesture. D109 asks for the fold over the hinge as a step of its own first, which gives the same paper but one more line in the step list. Taking a flat tip would need "the half that turns" to be chosen differently; the probe did not try it.
- **Flaps inside a half that are joined to it only through the body** (the Suzy Lock, see [the probe](#the-probe)). Real paper takes them along, because they lie between the layers of the half. A rule that gives every such flap to the half it lies inside would serve both the squash and the reverse fold; it is a change to D44 and needs its own breaking test.
- **The other squash folds of the table** are claimed by D109 but not probed. Their step lists are in the readers' notes (not in the repository); each should become a corpus program when D109 is built.
- **`NotFolded` and `NoSuchLine`** are new errors of the public API; the fold screen needs words for them.

## Sources

- Robert J. Lang, *Origami and Geometric Constructions*, 2003–2015, pp. 43–47 (alignments, tables 9 to 12, axiom 6 and cubic curves). Copy in the library: `library/web/origami/lang-origami-and-geometric-constructions.pdf`; on the web at <https://langorigami.com/wp-content/uploads/2015/09/origami_constructions.pdf>. Lang's page "Huzita–Justin Axioms": <https://langorigami.com/article/huzita-justin-axioms/>.
- Huzita–Hatori axioms: <https://en.wikipedia.org/wiki/Huzita%E2%80%93Hatori_axioms> (the seven statements, the number of solutions of O5 and O6).
- Jorge C. Lucero, "On the elementary single-fold operations of origami: reflections and incidence constraints on the plane", *Forum Geometricorum* 17 (2017): <https://arxiv.org/abs/1610.09923>.
- R. Foschi, T. C. Hull, J. S. Ku, "Explicit kinematic equations for degree-4 rigid origami vertices, Euclidean and non-Euclidean", *Phys. Rev. E* 106 (2022): <https://arxiv.org/abs/2206.12691>, Theorem 1.
- The books and pages of the table of squash folds, as named in its rows: Takuo Toda's paper airplane book and the Sky King step photos, John M. Collins, *The New World Champion Paper Airplane Book*, chapter 4, and the books of Ita and of Ita and Frasco. They are in the library and listed in `library/README.md`.
