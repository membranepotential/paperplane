# Folding: lines from two alignments

A fold line can be stated by two alignments, such as "through this point, with that corner on that edge". One line construction, `LineSpec::Aligned`, holds such a pair and gives the four Huzita–Justin axioms that the engine lacked, O4 to O7, without a construction per axiom. Of the several lines a pair can have, a step takes the one whose moving feature lands nearest to a point of the paper that the step stores. Built on 2026-12-11 for [request 134](../REQUESTS.md#r134). Since 2026-12-12 the fold screen makes them with the tool "Align" ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)), and a point dragged onto a line with "Point to point" makes one where it snaps to a fold through a corner ([D121](../interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)).

Decisions on this page:

- [D108: A fold line is fixed by two alignments of one equation each](#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)

Related: [folding](README.md) ([D7](README.md#d7-fold-lines-are-defined-by-landmarks) holds the other line constructions), [research: folding](../research/03-folding.md). The code is in `crates/paper-fold/src/program/alignments.rs` (the types and what they refuse) and `crates/paper-fold/src/aligned.rs` with its folder (the lines on a packet and the choice among them).

The source is Robert J. Lang, *Origami and Geometric Constructions* (© 1996–2015), pp. 43–48; a copy is in the library, `library/web/origami/lang-origami-and-geometric-constructions.pdf`, and on the web at <https://langorigami.com/wp-content/uploads/2015/09/origami_constructions.pdf>. Page numbers below are Lang's.

## Terms

These come on top of the [terms of the folding page](README.md#terms).

- **Degree of freedom**: one number that can vary on its own. A line in the plane has two, for example its angle and its distance from the origin.
- **Alignment**: one condition that a fold puts on two features of the paper (points and lines), or on a feature and the fold line itself.
- **Incidence** (new): "a point onto a line" or "a line onto a point". Both are the same equation, the mirror image of the point lies on the line (Lang, p. 43, equation 53); they differ in which feature moves.
- **Moving feature**: the point or line of an alignment that lies on the side of the fold that moves, the left one ([D7](README.md#d7-fold-lines-are-defined-by-landmarks)).
- **Segment**: the straight piece of the paper between the two points that name a line in an alignment. Alignments use segments, not infinite lines.
- **Landing** (new): where the moving feature of a line lands, written as a point of the paper. For an incidence it is the place on the segment where the point lands (or that lands on the point); for a line folded onto itself without an incidence, the end of the segment that stays. A line of two incidences (O6) has two landings, one on each segment; the stored landing may name either, and the nearer one counts. The pair keeps its two incidences in a fixed order, and the mirror image of a pair can swap that order; the image of a stored landing then lies on the other segment. (Fixed 2026-12-12 after review R25: the first version measured on the first segment only, so the mirror image of every O6 line of two incidences of the same kind was refused.)

## The alignments and their pairs

A single fold can make five alignments between two features of the paper, one of them moving and one staying (Lang, p. 44, table 9), and one between a feature and the fold line (p. 45, table 10):

| Alignment | Equations | In the engine |
|---|---|---|
| A point onto another point | 2 | `LineSpec::PointOnto` (O2) |
| A line onto another line | 2 | `LineSpec::EdgeOnto` (O3) |
| A point onto a line | 1 | `Alignment::PointOntoLine` |
| A line onto a point | 1 | `Alignment::LineOntoPoint` |
| A line onto itself (the fold crosses it at a right angle) | 1 | `Alignment::LineOntoItself` |
| A point on the fold line | 1 | `Alignment::OnFold` |

An alignment of two equations fixes a line alone (p. 45, table 11). The four of one equation fix a line in pairs. Lang's table 12 (p. 45) lists the ten pairs; the engine reads them so:

| | Point onto line | Line onto point | Line onto itself | Point on the fold |
|---|---|---|---|---|
| **Point onto line** | O6 | | | |
| **Line onto point** | O6 | O6 | | |
| **Line onto itself** | O7 | O7 | refused: no line unless the two are parallel, and then every one (p. 45) | |
| **Point on the fold** | O5 | O5 | O4 | refused: that line is `Through` (O1) |

How many lines a pair can have: O4 and O7 one, O5 up to two (a circle meets a line twice), O6 up to three (a line meets the cubic curve of the alignment in at most three places, p. 48).

## D108: A fold line is fixed by two alignments of one equation each

**Decision.** One more line construction, `LineSpec::Aligned { pair, lands }`. `pair` is an `Alignments`: two alignments of one equation each, which a constructor checks. `lands` is a point of the paper: of the lines that the pair gives on the packet, the step takes the one whose landing lies nearest to it, if that is within 1 mm (`LANDING_TOLERANCE`) and no other line lands as near (within 0.01 mm, the finest detail). The other four constructions stay as they are, one spelling for each line.

**Why.**

- A line has two degrees of freedom and every alignment uses one or two of them. So one construction made of two alignments covers every axiom that the four constructions of [D7](README.md#d7-fold-lines-are-defined-by-landmarks) leave out, with one solver instead of four. This is what the owner asked for: the fold lines of the other axioms as folding aids, from as few principles as possible.
- "A point onto a line" and "a line onto a point" stay two alignments. They state one equation, but only the moving feature tells which side of the fold moves.
- Of several lines, a step names one by where it lands, not by its place in a list. The design of 2026-12-11 proposed an index `which`, counted along the first segment from its first point. Its review found three ways in which an edit of an earlier step makes an index name another line without an error: a line that drops out renumbers the lines after it; a new pair of roots of O6 shifts the index of a root that did not move; and the count depends on the order of the segment's two points, which `EdgeOnto` stopped doing on 2026-12-09. A landing is a point of the paper, like every point of a construction ([D7](README.md#d7-fold-lines-are-defined-by-landmarks)), and the choice compares distances to it; it never counts lines. When an edit moves the features, the landings move with them, some several times as far (see Cost). The nearest line is the same line unless two lines land within a millimetre of the stored landing; there an edit can switch lines without an error (see What it rests on).

**What it rests on.**

- Lang's tables 9 to 12 (pp. 44–45): the list of alignments and of the pairs that fix a line is complete. His count of solutions: at most three (p. 48).
- The tolerance of 1 mm is a choice, not a measurement. It must be larger than the moves of an edit that keeps a construction's meaning, and smaller than the distance between two lines of one pair. On a sheet of A4 the lines of one pair usually land centimetres apart. Near a double root they do not, and there an edit can move a step to the neighbouring root without an error. In the test `near_a_double_root_an_edit_can_switch_to_the_other_root`, two landings lie 0.2 mm apart, an earlier step moves the pivot by 0.25 mm, and the step folds on the other root: it now lands 0.12 mm from the stored landing, the root that continues the stored one 0.42 mm. No tolerance prevents this, because both lie well within a millimetre. Only roots closer than 0.01 mm count as one, and only a tie within 0.01 mm is refused (`TwoNear`).

**Cost.**

- About 800 lines of code and 800 lines of tests: the types, a solver of polynomials of degree up to three on an interval, and the choice by landing.
- A step whose earlier steps are edited so that its landing moves by more than 1 mm is refused (`Unaligned::NoneNear`), even where the construction still has a line. An index would have folded it, along the right line or a wrong one. A landing can move about five times as far as the features that the edit moves: in the test `a_new_pair_of_roots_leaves_the_stored_line_as_it_was`, moving a point by 0.5 mm moves the far landing by more than 2 mm, and its step is refused.
- Where two segments of an O6 pair cross, the landing of one line on one segment can lie near the landing of another line on the other. The step then takes the nearer, or is refused as `TwoNear`.
- A landing on a segment whose two points lie on different layers is stored as the point at the same fraction of the way between the two points on the sheet. That point is not always the paper that lies there in the packet. The choice uses only fractions along one segment, so this changes nothing in which line is taken.

**The test that would break it.**

1. Every preset, corpus and fuzz-finding program folds as before: the engine dump (`examples/engine_dump.rs`) of all of them and of 400 random programs is byte-identical to the one of the code before [D108](#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each) (both 78,520,426 bytes, SHA-256 `6762ffa0…73cc`).
2. Each axiom against a construction stated by the source, within 1e-9 (metres, or degrees for angles): O4 against the perpendicular through the point, O5 against the circle through the moving point, O6 against Messer's cube root of two (Lang, p. 46, figure 34) and Abe's trisection of an angle (Lang, pp. 32–33, figure 25), O7 against the fold that moves the point along the other segment.
3. A line that drops out, and a new pair of O6 roots 3 cm away, leave the spec of the other line naming the line it named. Swapping the two points of a segment changes nothing.
4. The fuzz test with these lines finds no fold that misses one of its alignments by more than 0.04 mm on the folded packet.

If (2) failed for O6 alone, O6 would be cut, and `Alignments::new` would refuse two incidences.

## How the lines are found

O4 is a formula: the line through the point, at a right angle to the segment. It has two sides; both are lines of the pair, and the stored landing (the end of the segment that stays) chooses.

O5, O6 and O7 contain an incidence and are solved the same way, along its segment. Let `s` be the position along the segment where its point lands. Then the fold line is fixed: it is the perpendicular bisector of the point and its landing. The other alignment holds where a polynomial in `s` is zero:

| Pair | Other alignment | Polynomial |
|---|---|---|
| O7 | the fold at a right angle to a segment | degree 1: the landing minus the point is parallel to that segment |
| O5 | a point on the fold | degree 2: the point is as far from the landing as from the moving point |
| O6 | a second incidence | degree 3: the offset of the second point's mirror image from its line, times the squared distance from the first point to its landing |

O6's cubic is Lang's curve (pp. 47–48, equations 65 to 69) written along the first segment instead of along the angle of the fold. Its leading coefficient is the sine of the angle between the two segments. For parallel segments it is zero and the third root lies at infinity: there the fold line would stand at a right angle to the first segment, which no fold can do while it moves the point onto it. This is the pole of the parametrisation.

Only roots on the segment count, so they are found on that interval. The turning points of the polynomial split it into pieces on which it rises or falls, and a piece whose ends have opposite signs holds one root, found by halving to the last bit. The roots come from halving, not from a formula. The turning points come from the quadratic formula, and only the far one divides by the leading coefficient: for nearly parallel segments it lies far outside the interval and is dropped, with the far root. So nearly parallel segments need no case of their own. Every root is then checked as a fold line against both alignments, so each line the engine returns meets them within 0.01 mm by construction.

**Several lines in one.** At a double root (a tangent) rounding gives two roots a hair apart or none. Two roots on both sides of a turning point and within 0.01 mm of it count as one root there; a turning point with no root beside it counts as a root if its line misses the other alignment by no more than 0.01 mm.

**What the numbers do.** A simple root comes out to about 1e-15 m. Near a double root the error grows as the square root of the rounding, to about 1e-8 m at the double root itself, still a thousandth of the finest detail. A segment nearly parallel to the other one moves the far root away and leaves the others where they are. The tests check each of these: a tangent pushed by ±1e-11 m, a cubic's double root pushed by ±1e-14, segments tilted by 1e-12, and random inputs moved by 1e-10 m, whose lines move by less than 1e-6 m.

**Which lines count.** A line of a pair must also:

- land every landing on its segment, within 0.01 mm of its ends;
- cross a segment it folds onto itself between its ends;
- move every moving feature to the left and keep every staying feature on the right; in O6 both incidences must agree. Lang notes the same for O6: only the part of the curve outside its loop is physical (p. 48);
- move each point of an incidence by at least 0.01 mm. A point that stays where it is lands nowhere.

## What is refused

The type refuses what can never fix a line. `Alignments::new` returns an `AlignmentsError`; a file with such a pair is refused when it is read (`ParseError::Syntax` with the same words):

| `AlignmentsError` | Pair | Why |
|---|---|---|
| `TwoPointsOnFold` | two points on the fold | That line is `Through` (O1). |
| `TwoLinesOntoThemselves` | two lines each onto itself | No line unless they are parallel, and then every one (Lang, p. 45). |
| `SharedPoint(point)` | a point in both alignments | The same alignment twice, or one point and line written as "point onto line" and as "line onto point", is one equation. A point on the fold does not move, so it lands nowhere. One point onto two lines is "point onto point", onto their crossing. |
| `SharedLine(segment)` | a segment in both alignments | Two points onto one line is "line onto line" (`EdgeOnto`). A point onto a line that the fold lays onto itself lands there only if it lay there already. |

A segment of two equal points is refused as `SamePoint`.

The type cannot know where the features lie in the packet. Folding finds that out and refuses with `FoldError::Unaligned`, or `LineUndefined` if two points of a segment lie on each other in the packet:

| `Unaligned` | Meaning |
|---|---|
| `Parallel` | O7 with the two segments parallel: the point moves along its target line and never meets it, or meets it on every such fold |
| `Dependent` | The two alignments are one condition here: the other alignment holds at every landing on the segment, because their features lie on each other in the packet |
| `NoLine` | No line meets both alignments on the paper |
| `NoneNear { nearest }` | Lines exist, but none lands within 1 mm of the stored landing; `nearest` is the nearest landing |
| `TwoNear` | Two lines land equally near the stored landing, within 0.01 mm |

## The file format

A line of two alignments in a fold program:

```ron
// The bottom left corner onto the right edge, by a fold through (0.1, 0.15).
// Two lines do that; this one lands the corner 7 mm above the bottom.
Fold(
    line: Aligned(
        pair: (
            OnFold(((0.1, 0.15))),
            PointOntoLine(point: ((0.0, 0.0)), line: (((0.21, 0.0)), ((0.21, 0.297)))),
        ),
        lands: ((0.21, 0.00717)),
    ),
    direction: Valley,
    flaps: All,
)
```

| Alignment | Written |
|---|---|
| A point on the fold | `OnFold(p)` |
| A line onto itself | `LineOntoItself((a, b))` |
| A point onto a line | `PointOntoLine(point: p, line: (a, b))` |
| A line onto a point | `LineOntoPoint(line: (a, b), point: p)` |

A point is written `((x, y))` in metres on the unfolded sheet, as in every construction. The two alignments may come in either order, and the two points of a segment too; the program writes them back in a fixed order. Every point, `lands` included, must lie on the sheet. `tests/corpus/aligned_lines.ron` has one crease for each of O4 to O7.

## What the fold screen calls

The tool "Align" ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), `crates/paper-app/src/fold_stage/align.rs`) is built on two functions:

| Question | Call | Answer |
|---|---|---|
| What can these picks mean? | `readings(picks)` | Every pair of alignments that uses each pick (a point or a segment) once: a point and a line give O4, two points and a line O5, a point and two lines O7, two of each O6. An incidence comes with the point moving and with the line moving. |
| Which lines does a pair give here? | `candidate_lines(packet, pair)` | Each line with its landing (for O6, the one on the first segment). The chosen one is stored as `Aligned { pair, lands: candidate.lands }`. |

What the screen must show for each refusal, so that the player can act on it:

| Refusal | What the screen shows |
|---|---|
| A pair that `Alignments::new` refuses | Nothing: `readings` leaves it out, so the tool never offers it. |
| `Parallel` | The two segments, marked, with "These two lines are parallel, so no fold fits both. Choose another line." |
| `Dependent` | The features that lie on each other in the packet, marked. |
| `NoLine` | The features of the pair, marked, with "no fold fits both picks". |
| `NoneNear { nearest }` | After an edit of an earlier step: the step list offers "Choose the line again", which shows the paper before the step, the lines of the pair, and the stored landing and `nearest` marked. |
| `TwoNear` | The same, with the two lines drawn, so that the player can choose one. |

**The mirror image of an aligned fold.** With "Mirror" on, the partner is the fold that makes the mirror image of the first crease on the sheet ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)), on the paper as the first fold leaves it (`Made::partner` in `crates/paper-fold/src/mirror.rs`). There are three cases.

- **The first fold moves no feature of the partner's construction.** The mirrored construction gives the partner's line as before.
- **It moves a feature.** A point is read where the first fold put it, and a segment in the pieces in which it now lies; a landing on any piece counts (`aligned::solve::pieces`). Where that still gives the mirror-image crease, the partner keeps the mirrored construction. Where it does not, the partner is the line through the two ends of the mirror-image crease that lie farthest apart on the packet after the first fold: ends far apart on the sheet can lie on each other there, as on A4 folded in half across first (review R32). Either way, where the first fold turned the partner's paper over, the partner is made the other way on the packet (a valley becomes a mountain), so its crease is a valley where the first one is.
- **It covers a feature.** The partner folds the flaps that hold the mirror image of the moved paper. If no run of flaps does, it is refused as `NoSuchFlaps`.

A partner is refused as `NotAMirrorImage` only where the search saw the crease of every fold it tried and none is the mirror image: the first fold moved paper that the image crosses, so one fold through it creases one part the other way or creases more. An example is the "Try it" corner fold: A4 folded along the diagonal `y = x`, whose image `x + y = w` then runs through both the moved triangle and the paper under it, face to face. The player reads "No single fold makes the mirror image of this fold: this fold moves paper that the mirror image crosses. Switch Mirror off and fold each side by itself." Where the search skipped a fold whose crease it could not see (a tip that opens in more than one way, a refused cut), it refuses as `NoneFound`, and the player reads "The program found no single fold that makes the mirror image of this fold. Switch Mirror off and fold each side by itself." For an aligned line whose mirrored construction is refused and whose line through the image gives no fold, the text begins "The program found no single fold that makes the mirror image of this line: this fold moves the paper it is built on." ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)): the search does not claim that none exists. The fuzz test asserts that no partner refused with a claim that no fold makes it can be made by one fold. A fold makes the partner if it makes the mirror-image crease and moves the mirror image of the paper that the first fold moved: a crease alone does not tell (review R32, seed 10). The test finds its folds by its own method, not by the search's: every ordered pair of the ends and middles of the image's pieces names a line on the packet, and each line is tried both ways, with every run of flaps. It prints how many partners of aligned folds were refused, and how many partners refused as `NoneFound` one fold makes. A crease the search cannot read must still lie on the line of its fold: a mirrored construction whose line leaves the image is no partner (fuzz seed 8).

## Tests

In `crates/paper-fold/src/tests/mirrored_aligned.rs`: one aligned fold of each of O4 to O7 with "Mirror" on, whose first fold lays the paper of its partner face down; each pair lies as the two folds made by hand.

In `crates/paper-fold/src/aligned/tests.rs`:

- What the type refuses, both orders of a pair, a file round trip, points off the sheet.
- Each axiom against its construction (above). Abe's trisection is placed in the middle of a 1 m sheet so that all three roots land on paper: they are the three angles whose triple is the angle to trisect, modulo 180°. Both points moving gives Abe's line; the two others are lines of "the segment onto the point", where the second point stays.
- The tangent of O5, the double root of O6, parallel segments in O6, parallel segments in O7, dependent features on a sheet folded in half.
- A line that drops out when an earlier fold moves by 0.2 mm; a new pair of O6 roots that appears 3 and 4 cm from the line that was there (`a_new_pair_of_roots_leaves_the_stored_line_as_it_was`); a switch to the neighbouring root near a double root; the order of a segment's points; landings far from every line and between two.
- Two cases that a property test met, kept as tests: a point 0.03 mm from its own segment's line, and a line that misses the pivot by 0.0095 mm at a turning point. In both the solver is right and the scan of the property test was too coarse; the scan now leaves out such inputs.
- Property tests: 3,000 random sets of picks whose every line meets both alignments by their definitions; 3,000 whose count of lines equals the count that a scan of 4,000 steps along the segment finds without the polynomials; 3,000 whose lines move by less than 1e-6 m when every feature moves by 1e-10 m; 2,000 random cubics whose roots come back.

The fuzz test draws these lines too ([the fuzz test](README.md#the-fuzz-test)).

## What is open

- **`Dependent` through the screen.** The tests of the screen meet `Parallel`, `NoLine`, `NoneNear` and `TwoNear` (`two_lines_that_land_at_one_place_are_chosen_again`). A new pair from the screen is never `Dependent`: the picker gives one point per place of the packet, and the screen does not take the same line twice in a pair. A stored step can become `Dependent` after an edit of an earlier step; no test builds that edit.
- **The tolerance of 1 mm** rests on no measurement of how far real edits move a landing. Landings move up to about five times as far as the features (see Cost).
- **Near a double root an edit can switch roots without an error** (see What it rests on). The fold screen could warn when two lines of a pair land within a few millimetres of each other.
