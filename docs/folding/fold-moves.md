# Folding: fold lines from alignments, and the squash fold

This page holds two decisions that are built in the engine; for D108 it holds the design from before the building. Written 2026-12-11 for request 134.

- **D108, fold lines from alignments, is built in the engine.** Its page is [aligned-lines.md](aligned-lines.md), which describes what was built; the D108 section below is the design as it was written before the building, kept until the docs round moves it to the archive. The fold screen does not offer these lines yet.
- **D109, the squash fold, is built in the engine** (`paper_fold::squash`). The fold screen has no tool for it, and no way to choose a spine.

The outcome. Every fold line is fixed by alignments that use up its two degrees of freedom, so one new kind of line construction, a pair of one-equation alignments, gives the four constructions the engine lacks (Huzita–Justin axioms 4 to 7) without a variant per axiom. The squash fold needs no step of its own: it is an inside reverse fold on the line halfway between the spine and the hinge, then a fold of one side over the hinge, and the engine builds the two steps from the hinge. Which paper of the flap goes which way is read from the paper as it lies, by the rule of the reverse fold ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)). The squash folds of the Sky King, the Zero Fighter, the Suzy Lock and the Boomerang fold this way, with every check of the fuzz test green.

Decisions on this page:

- [D108: A fold line is fixed by alignments that use its two degrees of freedom](#d108-a-fold-line-is-fixed-by-alignments-that-use-its-two-degrees-of-freedom)
- [D109: The squash fold is two steps that the engine has](#d109-the-squash-fold-is-two-steps-that-the-engine-has)

Related: [folding](README.md) (D7, D8), [tucks and reverse folds](tucks-and-reverse-folds.md) (D43 to D45, D110), [model, section 4.1](model.md#41-the-parts-of-a-program), [research: folding](../research/03-folding.md), [research: books](../research/15-books.md), [research: planes](../research/08-planes-and-throws.md).

## Terms

These come on top of the [terms of the folding page](README.md#terms) and of the [tucks and reverse folds](tucks-and-reverse-folds.md#terms).

- **Alignment** (new): one condition that a fold line must meet, between features of the paper (points and lines) or between a feature and the fold line itself. It uses one or two of the line's two degrees of freedom.
- **Degree of freedom**: one number that can vary independently. A line in the plane has two, for example its angle and its distance from the origin.
- **Moving feature**: the point or line of an alignment that lies on the side of the fold line that moves.
- **Hinge** (new on this page): the line across a flap along which the flap is joined to the paper it hangs on. A squash fold is given by its hinge.
- **Squash fold**: a flap that is folded onto itself along a spine is opened and pressed flat, so that its spine lands on the hinge.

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

<a id="d109-the-squash-fold-is-a-third-motion-of-a-flap-with-a-spine"></a>

## D109: The squash fold is two steps that the engine has

Changed 2026-12-11, on the day it was written. The first design made the squash fold a third motion of a flap, a step `Squash` with its own cut, a second kind of half and a layer plan of three halves. Its review found that this adds no paper that the engine could not fold already, and that it accepted a squash that tears the paper. The squash fold is now what the review proposed: two steps that exist, built by one function. There is no step `Squash`, no new motion and nothing new in a program file.

### The two steps

Take a flap of two sides joined at a spine `s`. A hinge `h` crosses the spine at `V`, at the angle `φ` inside the flap. The flap lies flat beyond the hinge, as the sources show it before the squash. Let `ℓ` be the line through `V` halfway between `h` and `s`.

1. **An inside reverse fold on `ℓ`** (`Step::Reverse { way: Inside }`). It mirrors the paper of the flap beyond `ℓ` in `ℓ`, which puts the spine on the hinge, and lays that paper between the two sides.
2. **A fold of one side over the hinge** (`Step::Fold`). It mirrors that side in `h`. The other side stays.

Call `A` the side that stays and `B` the side that is folded over. On the packet:

| Part | Moves by | Why |
|---|---|---|
| `A` between `h` and `ℓ` | nothing | It stays joined to its paper along the hinge. |
| `A` beyond `ℓ` | the mirror in `ℓ` | `ℓ` lies halfway between `h` and `s`, so this mirror puts the spine of `A` on `h`. |
| `B` between `h` and `ℓ` | the mirror in `h` | `B` turns across the hinge and lies flat beside `A`. |
| `B` beyond `ℓ` | the mirror in `ℓ`, then the mirror in `h` | Two mirrors are a turn about `V` by `φ`: the part keeps its face, and its spine lands on `h`, beside the spine of `A`. |

So every part moves by mirrors, and the sentence "no mirror of facets gives it", which the page on tucks and reverse folds once held, was wrong.

**At `V` on the sheet.** Before the move the spine runs through `V`. Afterwards the spine of the flap lies flat, the spine of the body is folded as before, the hinge is a fold on `B` only, and the two halves of `ℓ` (one on `A`, one on `B`) are new. Four creases meet, with the sectors `180° − φ`, `φ/2`, `φ`, `180° − φ/2`; the alternate sectors sum to 180° (Kawasaki) for every `φ`, and three creases of one kind meet one of the other (Maekawa). In the square base (`φ` = 90°) these are 90°, 45°, 90°, 135°. The fuzz test's checks confirm both at every vertex of every squash below.

### The function

```rust
pub fn squash(
    packet: &Packet,
    hinge: &LineSpec,
    flaps: &FlapChoice,
    direction: Direction,
    spine: Option<PaperPoint>,
) -> Result<SquashFold, SquashError>;

pub struct SquashFold { pub steps: [Step; 2], pub after: Packet }
```

- `hinge` and `flaps` choose the flap as a fold does: the paper of the chosen flaps on the left of the hinge.
- The flap must open at one spine that runs to the hinge. That is the rule of the reverse fold, [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers), read at the hinge. Where the rule leaves several ways to open the flap, the two steps decide as the rules of a step do for a reverse fold: a spine squashes if both steps fold in exactly one of its ways, and the flap is squashed if the spines that squash all give the same two steps. If not, the squash is refused with the spines to choose from, and `spine` names one by a point of the sheet on it, as a reverse fold does.
- `direction` says which side is laid over the hinge: `Valley` the upper side, onto the packet; `Mountain` the lower side, under it.
- The answer holds the two steps and the packet after them. The steps go into a program as they are. The reverse fold always names its spine, and its line is written as a free line through `V`.
- The fold over the hinge is read on the packet after the reverse fold. It keeps the construction of the hinge if that still gives the same line there. A hinge built on a point of paper that the reverse fold moves, as one that lays a point of the flap onto another point, gives another line there or none; the fold then states the hinge as a free line where it lay (changed 2026-12-12 after the review R26; until then such a squash was refused as `HingeMoved`).
- No layer order is searched. The function reads the flap once. For each way that the rule leaves, at most eight at a spine (D110), it builds the two steps and folds them with the rules of every step.

### The refusals

| `SquashError` | Meaning |
|---|---|
| `Flap(FoldError)` | The paper at the hinge is no flap to squash: the hinge cannot be built, the flaps are not there, or the flap does not open at one spine (`NoSpine`, with the places to choose from). |
| `Open(StepRefused)` | The reverse fold on `ℓ` is refused. `Refused { step, error }` carries the step and the engine's error; `NoSuchFlaps` says that no choice of flaps on `ℓ` moves the paper of the flap and nothing else. |
| `Flatten { open, refused }` | The fold over the hinge is refused, in the same two ways. |

In 1,500 random programs with a squash tried on a random line at every step, 4,942 squash folds fold, 902 of them only with the name of a spine, and 1,336 with the hinge stated as a free line. Where the flap opens at a spine and the squash is still refused, the reasons are: the reverse fold would put paper through paper (1,033), blocked (332), no choice of flaps (300), the tip beyond `ℓ` does not open at one spine (190), too thick (97), a sliver (13), no paper on the line (2), a tear (1). The counts are pinned in `random_reverse_folds_and_squashes_in_1500_programs`, which runs in the long run (`cargo test --release -p paper-fold --lib random_reverse -- --ignored`); the regular run folds the first 150 of the programs.

### The squash folds of real planes

Readers went through the step pictures of the books and pages in the library (Toda's books and the Sky King photos, chapter 4 of Collins' *The New World Champion Paper Airplane Book*, Ita's and Ita and Frasco's books). `φ` is the angle between spine and hinge inside the flap. "Folds" means: a test folds the plane from the flat sheet up to and including the squash, and the packet passes the checks of the fuzz test.

| Plane, step | Source | Spine, hinge, `φ` | Where its lines come from | Does it fold by the rule? |
|---|---|---|---|---|
| Sky King 10 | Toda, step photos | the keel; a line at a right angle to it; 90° | read off photos, good to about ±4 mm | **Folds**, with the hinge at 162.55, 166.55 and 170.55 mm. **Needs a name** at 162.55 and 166.55 mm: the nose opens at three places, the keel and two slanted folds. With the hinge at 170.55 mm only the keel squashes, and the squash needs no name. |
| Zero Fighter 9.1 | Toda and Dewar, *Out of This World Paper Airplanes Kit*, "The Zero Fighter" | the keel; line 7, at a right angle to it; 90° | lines 1 to 5 from the book's words, on A5; lines 6 and 7 are constructions read off the pictures, which give no numbers | **Folds. Needs a name**: three places, the keel and the two slanted folds of line 3. |
| Suzy Lock 8A | Collins | the keel; a line at a right angle to it; 90° | read off photos (about ±4 mm) | **Folds. Needs a name**: three places. The corner flaps inside the nose go with the side they lie in. |
| Boomerang 6A–6B | Collins | the fold; a slanted line to the far corner; 68.9° | derived from the paper size | **Folds**, without a name. Its later squash (15–17) is not determined from the pictures. |
| The Flyer 7, The Shooter 8 | Toda | the keel; a crease at a right angle to it; 90° | pictures | Not folded: no step list with numbers. |
| LF-What? 10B, Locked and Loaded 8, Ultra Glide 12 | Collins | the keel; a crease at a right angle to it; 90° | pictures | Not folded: no step list with numbers. |
| Bass Ackwards 9 | Collins | the centre fold; the line at a right angle to it at its end; 90° | pictures | Not folded. |
| UFO 8–9 | Ita | the diagonal of each of four frame corners; 90° | pictures | Not folded. |
| Martian Cruiser 4 | Ita | not determined from the pictures | – | Open. |
| Deco Dart 9, Bat 16 | Ita | – | – | **Cannot fold**: each needs a rabbit ear before its squash. |
| Bird of Prey 4 and 6 | Collins | – | – | **Cannot fold**: a petal fold and camber. |

**The count, of these 15 planes.** Four fold through their squash fold: Sky King, Zero Fighter, Suzy Lock, Boomerang (its first squash). None of them is folded to its last step. Three cannot be folded whatever the squash does. Eight are not folded, because the repository has no step list with numbers for them; five of the eight are nose locks of the kind that the Sky King and the Zero Fighter fold.

**No plane needs a fold that the rule refuses.** None of the four squash folds is held shut (`HeldShut`). Three of the four need the name of the keel, for the same reason: the nose is folded on the keel and on two slanted folds, and all three run to the hinge.

**Reverse folds.** The Zip Dart of the corpus folds its waterbomb base with two inside reverse folds, without a name, as before D110. The rudder of the Zero Fighter (step 11) is not folded: its line 11 is in a picture only.

The nose lock of Toda's planes and of Collins' Toda-lock planes is one move: the nose tip, squashed on a crease at a right angle to the keel, and then half of it folded behind along the hinge. Gremlin, Martian Fighter and Allosaurus (Ita) need no squash.

### Not in scope

| Move | Planes that need it | Why the squash does not cover it | What real paper does that the model cannot |
|---|---|---|---|
| Waterbomb and other collapses of a creased square | Starfighter (Collins, steps 6–8), Ring Thing step 12A, Turnip, Lock Wing Glider, Dilophosaurus, Triceratops, T-Rex (Ita, Ita and Frasco) | Many creases fold at once about one point; one hinge per side does not describe it. The waterbomb base itself folds as a fold and two inside reverse folds that are partners (D44, the Zip Dart), and the same route may serve these planes; that is a question for each program, not a move. | The paper stands up in 3D during the move; every crease is straight and the end is flat. |
| Rabbit ear | Deco Dart, Bat (Ita), Pteranodon, Torosaurus, Stegosaurus, Pterodactyl (Ita and Frasco) | Three bisectors of a triangle and a fourth crease meet at its incentre; the ear stands up and is laid to one side. It is a vertex of six creases, not a flap with a spine and a hinge. | The ear stands in 3D until it is laid flat. |
| The Collins lock | Pro Glider (12A–13D), Pro Glider 2.0, Broad Diamond, Max Lock, LF-FF | Its first half (12A–D) is a collapse at a vertex on the nose edge, which the reader reads as a reverse fold. Its second half (13A–D) pulls layers of a strip out and down until a corner slides against the other layers: folded edges move to new places. That is not a sequence of flat folds, and the reader could not fix the final creases. | Layers slide along each other; the paper is strongly bent during the collapse. |
| Petal fold, sink, twist | Bird of Prey (petal); none of the survey for sinks and twists | A petal fold is two squash folds' worth of paper lifted about a line across them; a sink turns paper inside out through itself. Neither has a spine and one hinge. A solver for crease patterns is out by the owner's decision (request 134). | The petal stands up during the move; a sink pushes paper through a vertex. |
| Pulling layers or bending them | Bird of Prey's camber, the Ring Thing's ring | Paper that stays bent is not a flat fold. | Bending. |

### The tests that would break D109

Named before the function was built. All hold. The tests are in `crates/paper-fold/src/tests/squash.rs`.

| The decision fails if | Test | Result |
|---|---|---|
| the two steps do not give the paper of a squash. | The review of the first design compared the two steps with the first design's own motion for six flaps (square base, a 70° hinge, Sky King, Boomerang, dart nose, a plain tip), by position and layer order at 3,600 places. | The same paper in all six. The first design's code is deleted, so this comparison is not in the suite; the tests below check the result itself: the end of the spine lies on the hinge, and the packet passes the checks of the fuzz test. |
| a squash fold of a source does not fold. | `the_sky_king_squashes_with_its_hinge_four_millimetres_to_either_side`, `the_zero_fighter_folds_up_to_and_including_its_squash_fold`, `the_suzy_lock_squashes_with_the_corner_flaps_inside_its_sides`, `the_boomerang_folds_up_to_and_including_its_squash_fold` | All fold. The first design folded the Sky King only with its hinge within 0.05 mm of 166.55 mm and refused the Suzy Lock. |
| a flap that hangs flat is refused. | `two_squashes_make_the_square_base_of_a_triangle`: the second flap of the square base, which the first design refused | Folds. |
| a squash tears the paper. The first design did, at an older crease across the hinge. | `a_squash_across_an_older_crease_does_not_tear_the_paper`, and every squash of the random programs | The program of the review is refused (`LineMissesPaper` with all layers, `HeldShut` with the top layer). All 4,942 random squash folds pass `check_packet`. |
| the steps of a squash are no program. | `the_steps_of_a_squash_are_a_program` | Valid, reads back from its text with the name of the spine, folds to the same packet. |
| a hinge that the reverse fold moves is refused, or folded on another line. | `a_hinge_built_on_paper_that_the_reverse_fold_moves_is_stated_as_a_free_line`: a hinge that lays a point of the flap onto a point of the body | Squashes. The second step is the free line where the hinge lay; the construction on the opened packet gives a line 5° off. |

If a test of a source fails, the function is cut back or replaced; no case per plane is added.

### What follows for the other crates

Described here, not built.

- **The fold animation** shows the two steps one after the other, each as the step it is.
  - Step 1 is a reverse fold. At `V` four creases move together: the spine on both sides of `ℓ` and the two halves of `ℓ`. For a flat-foldable vertex of four creases with sector angles `α1` to `α4` (`α1 ≤ α2 < α3, α4`), Foschi, Hull and Ku give two modes ([Foschi, Hull, Ku 2022](#sources), Theorem 1): in the first, `ρ1 = ρ3`, `ρ2 = −ρ4`, and `tan(ρ2/2) = −cos((α1+α2)/2) / cos((α1−α2)/2) · tan(ρ1/2)`; in the second, `ρ1 = −ρ3`, `ρ2 = ρ4`, and `tan(ρ1/2) = sin((α1−α2)/2) / sin((α1+α2)/2) · tan(ρ2/2)` (`ρ > 0` valley). One angle drives the other three; the animation steps that angle from 0 to 180°. The sectors are those of D44 with `θ = φ/2`. Every reverse fold needs the same formulas.
  - Step 2 is a plain fold: one side turns about the hinge.
  - A folder makes a squash in one gesture: the flap stands up, opens and is pressed flat. Two steps in a row show the same start and the same end by another way. Whether the screen shows them as one move, and how, is open.
- **The Shape step.** Neither step of a squash opens. A hinge on the reverse fold is refused as `Locked`, like every reverse fold ([D45](tucks-and-reverse-folds.md#shaping-d9)). A hinge on the fold over the hinge is refused as `LaidFlat`. Measured on the Boomerang's squash.
- **The crease pattern** is computed from the facets (`fold_assignment`), so it needs nothing: the spine beyond the hinge shows as flat, `ℓ` on both sides as new creases. The FOLD export follows.
- **The flight geometry** needs nothing: the packet is flat, and `PlaneGeometry` sees facets.
- **The step list** shows the two steps. A line "Squash the flap on" for the pair needs a mark in the program that the two belong together; there is none.
- **The fold screen** can offer a squash tool that asks for the hinge and the flap, shows the result of `squash` as its preview, and adds both steps. Where the squash is refused with several spines it must let the player choose one ([what the fold screen needs](tucks-and-reverse-folds.md#what-the-fold-screen-needs)).

## What is open

- **Squash folds whose spine does not land on the hinge.** The spine could land on any line through `V` between the hinge and its own place; the reverse fold then runs on another line through `V`, and the result is a kite instead of a diamond. No plane of the table needs it. A player can already make it by hand: a reverse fold on a line of his choice, then the fold.
- **The stored steps of a squash do not follow an edit of an earlier step.** Step 1 is a free line through `V` in every squash: its place is computed from the spine and the hinge, and no construction says it. Step 2 keeps the construction of the hinge where that can be restated after the reverse fold. Where it cannot, because the hinge is built on a point of paper that the reverse fold moves, step 2 is a free line too (1,336 of the 4,942 random squash folds). Free lines stay where they are when an earlier step is edited, so the squash no longer lies on its spine or on the hinge that the player built. A mark in the program that the two steps are one squash, built again from the hinge after an edit, would close this; there is none.
- **A loose layer in the opening** (D110, `LooseLayer`). A layer in the opening goes with the one side on which the steps fold. Where they fold on either side, the squash is refused at that spine, and no step can name the side. The Sky King with its hinge at 170.55 mm shows it: the squash folds at the keel, and the slanted folds are closed to the player.
- **The planes of the table that are not folded.** Their step lists are in the readers' notes, not in the repository; each should become a corpus program. The Zero Fighter after its squash needs lines 8, 10, 11 and 12, which are in pictures only.
- **The squash as one entry of the step list and one animation**, see above.
- **`docs/research/08-planes-and-throws.md` and `docs/folding/README.md`** still call the squash fold a move that is not built.

## Sources

- Robert J. Lang, *Origami and Geometric Constructions*, 2003–2015, pp. 43–47 (alignments, tables 9 to 12, axiom 6 and cubic curves). Copy in the library: `library/web/origami/lang-origami-and-geometric-constructions.pdf`; on the web at <https://langorigami.com/wp-content/uploads/2015/09/origami_constructions.pdf>. Lang's page "Huzita–Justin Axioms": <https://langorigami.com/article/huzita-justin-axioms/>.
- Huzita–Hatori axioms: <https://en.wikipedia.org/wiki/Huzita%E2%80%93Hatori_axioms> (the seven statements, the number of solutions of O5 and O6).
- Jorge C. Lucero, "On the elementary single-fold operations of origami: reflections and incidence constraints on the plane", *Forum Geometricorum* 17 (2017): <https://arxiv.org/abs/1610.09923>.
- R. Foschi, T. C. Hull, J. S. Ku, "Explicit kinematic equations for degree-4 rigid origami vertices, Euclidean and non-Euclidean", *Phys. Rev. E* 106 (2022): <https://arxiv.org/abs/2206.12691>, Theorem 1.
- The books and pages of the table of squash folds, as named in its rows: Takuo Toda's paper airplane book and the Sky King step photos, John M. Collins, *The New World Champion Paper Airplane Book*, chapter 4, and the books of Ita and of Ita and Frasco. They are in the library and listed in `library/README.md`.
