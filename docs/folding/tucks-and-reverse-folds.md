# Folding: tucks and reverse folds

A plain fold step ([D8](README.md#d8-the-fold-operation-enforces-the-rules)) turns a flap over a line and lays it on top of the whole packet, or under it. Real planes need two more moves: the **tuck**, whose flap lands between layers, in a pocket, and the **reverse fold**, which pushes the tip of a two-layer flap between its layers or wraps it around them. This page defines both on the flat packet: which facets move, where they land in the layer order, which creases appear, which rules a move must keep, how a fold program writes it, how mirrored folds and shaping treat it, and what stays out. Which paper of a tip goes which way in a reverse fold is read from the paper as it lies, by one rule ([D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)).

Decisions on this page:

- [D43: A tuck lands against the paper it hangs on](#d43-a-tuck-lands-against-the-paper-it-hangs-on)
- [D44: A reverse fold turns the two halves of a flap opposite ways](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways)
- [D110: The tip of a reverse fold opens at one place between its layers](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)
- [D45: Tucks and reverse folds pair and open like folds where paper allows](#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows)

Related: [folding](README.md) ([D5](README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) to [D9](README.md#d9-shaping-opens-folds-to-hinge-angles), [D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet), [D27](README.md#d27-what-the-fold-screen-decides-for-the-player)), [the squash fold](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)), [research: folding](../research/03-folding.md), [research: planes](../research/08-planes-and-throws.md). The code is in `crates/paper-fold/src/motion.rs` (where moved paper lands, and where a tip opens) and `crates/paper-fold/src/layers.rs` (the rule against paper through paper).

## Terms

These come on top of the [terms of the folding page](README.md#terms).

- **The paper a flap hangs on**: the facets that stay and are joined to the flap along the fold line. The new crease runs between the two.
- **Joined flat** (new): two facets joined on the sheet that lie side by side on the packet, on opposite sides of the line of their shared edge, as paper that goes straight on. Joined facets that lie on each other are **folded**.
- **Layer** (new): staying facets joined flat to each other, directly or through other staying facets: one piece of flat paper. A facet joined flat to nothing is a layer alone.
- **Above in the pile**: layer `a` lies above layer `b` in the pile if a chain of layers leads up from `b` to `a`, each lying on the one before and sharing some area with it. A facet lies above another if its layer does. Facets whose layers share no area and are joined by no such chain are **unrelated**: no order between them is physical.
- **Lands outside**: the flap ends on top of all paper it covers (valley) or under all of it (mountain). This is what a plain fold does.
- **Lands against its paper** (new): the flap ends right on the paper it hangs on (valley) or right under it (mountain). The paper that lies above that paper in the pile (valley) stays on top of the flap; the paper below it (mountain) stays under it.
- **Tip**: the paper that a reverse fold moves.
- **Spine**: the folds inside a tip that lie on one straight line, run to the fold line and join the two sides of the tip. The tip is folded onto itself there.
- **Sides** of a tip, also its **halves**: the paper below the place where the tip opens, and the paper above it. The lower side is the one whose paper lies under the other's at the spine. [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) says which paper belongs to which side.

## How the layer order is built

Every move mirrors the facets it moves across the fold line, as a plain fold does. The moves differ only in where the moved facets go in the order of the packet. One rule builds the order for all of them, from the bottom up:

```text
[ staying paper below every moved half ]
[ first moved half, its order reversed ]
[ staying paper between the two halves ]   (reverse fold only)
[ second moved half, its order reversed ]  (reverse fold only)
[ staying paper above every moved half ]
```

Each moved half says which staying facets lie above it:

| The half | Staying facets above it |
|---|---|
| Lands outside, valley | none |
| Lands outside, mountain | all |
| Lands against its paper, valley | those above the paper it hangs on in the pile, and not below it |
| Lands against its paper, mountain | all except those below the paper it hangs on in the pile, and not above it |

"The paper it hangs on" in the table means its layers: a facet joined flat to that paper counts as that paper, and lies on the same side of the half.

The upper half of a reverse fold lies on the lower one, so whatever stays above the upper half must stay above the lower half too. If a staying facet would lie above the upper half and below the lower one, the halves cannot both land against their paper, and the step is refused as `PassesThrough` with that facet. The fuzz test found such a case: a spine along a sliver at the edge of the sheet.

Within each group the staying facets keep their order. Unrelated facets go where the table puts them; their order says nothing physical. A facet that is unrelated to the paper of every half of a reverse fold goes where the table puts it for the lower half, for both halves: the halves turn opposite ways, and the table alone would put such a facet between them, above the upper half and below the lower one, and refuse the step. A plain fold with this rule gives exactly the order it gives today.

Why this order is one that paper can take: the layers that lie above the paper a flap hangs on form a set that is closed upward (whatever lies on one of them lies above that paper too), and so the rest is closed downward. Splitting the staying facets at such a boundary never puts a facet under one that it lay on, and never puts a half between two facets joined flat. The proof is short and in the doc comment of `motion.rs`; the [check below](#the-rule-against-paper-through-paper) confirms the result anyway.

### Paper joined flat is one layer

Two facets joined flat are one piece of paper that goes straight on across their seam, as one facet would. Paper that lies across the seam lies above both facets or below both: between them it would pass through the sheet. This is the tortilla-tortilla condition of a flat folding: "if a face overlaps an unfolded crease, that face cannot be ordered between the two faces bounding the crease" ([Akitaya, Demaine and Ku, *Computing Flat-Folded States*, 2024](https://erikdemaine.org/papers/FlatFolder_OSME2024/), section 3.2). A sheet folded and laid back flat is the common case: the unfolded crease leaves two facets joined flat.

The rule enters the engine twice, from one definition (`layers::lie_flat`):

- **Placement.** The pile is a pile of layers, not of facets (`Piles` in `motion.rs`). A half lands against the whole layer of its paper, and a staying layer lies above or below a half as a whole. So no half lands between two facets joined flat. The review of the tucks found the case: the back corner of a sheet whose strip was folded behind and then folded in half and opened again. The corner hangs on the strip, and the strip lies flat across the opened crease; the front of the sheet lies flat across it too, and is the roof of the pocket. Placed facet by facet, the corner landed under one facet of the front and over the other, and ran across their seam. Placed by layers, it lands under the whole front (`tests/fuzz_findings/tuck_between_a_flat_seam.ron`).
- **Check.** Condition 1 below covers flat seams as well as folded ones.

The placement asks more than the condition: it keeps the two facets of every flat seam on one side of a half, even where the half does not lie across that seam. The difference shows only where a layer that is not convex has paper above one part of it and below another, through a notch; there the placement may refuse a tuck that paper could make. No plane of the research folds that.

## D43: A tuck lands against the paper it hangs on

**What a tuck is in the engine.** A tuck is a fold step whose flap lands against the paper it hangs on, instead of outside. The flap is chosen as for a fold, turns over the same line by the same mirror, and gets the same crease. The layers that lie on that paper stay on top of the flap: they are the roof of the pocket.

```text
before (seen from the side)          after a valley tuck

      roof ══════════                      roof ══════════
                                          flap ═══════╗
paper it  ─────────────╥── flap      paper it  ───────╨──
hangs on               ║ crease      hangs on   crease
```

Instructions say "tuck the flap under the diamond" or "into the pocket". In the planes of the [research note](../research/08-planes-and-throws.md#further-designs-to-add-later) the pocket always opens onto the paper the flap hangs on: in the Zip Dart (Fold'N Fly, [page 23](https://www.foldnfly.com/23.html), step 5) the side edges fold to the centre "tucked underneath the diamond shape", and the diamond lies on the body that the edges hang on. So the tuck needs no parameter: where it lands follows from the paper.

**Geometry.** The same as a fold of the same flap: the facets that the line crosses are cut, the chosen flaps are mirrored across the line, the crease is every edge where moved paper meets paper that stays, valley or mountain as the direction says. Only the order differs, by the table above.

**Legality.** A tuck keeps every rule of a fold ([D8](README.md#d8-the-fold-operation-enforces-the-rules)) with one change, and adds one rule:

| Rule | Meaning | Error |
|---|---|---|
| The flap must not be blocked, except by its roof. | A layer that lies on the flap before the tuck may stay where it is if it lies on the paper the flap hangs on: the flap slides under it, as a hand lifts it and lays it back. Any other layer on the flap's way blocks it, as for a fold. | `Blocked { by, at }` |
| No paper may pass through paper. | The order that the tuck gives must be one that paper can lie in. A roof that reaches across the crease of a fold that the flap lies in, or a flap that reaches past the closed end of the pocket, is refused. | `PassesThrough { by, at }` |

A tuck under no roof lands where a fold lands: then it is the same fold.

**Program.** A new step kind, with the fields of a fold:

```ron
Tuck(line: Through(((0.0, 0.1)), ((0.21, 0.1))), direction: Valley, flaps: Only([0])),
```

`direction` says which way the flap turns: `Valley` up and onto its paper, `Mountain` down and under it.

### The rule against paper through paper

A plain fold cannot put paper through paper: its flap lands outside, and `Blocked` keeps the way free. A move that lands inside the packet can. The engine therefore checks the order after every tuck and reverse fold with the noncrossing conditions of a flat folding ([Akitaya, Demaine and Ku](https://erikdemaine.org/papers/FlatFolder_OSME2024/): taco-tortilla, tortilla-tortilla, taco-taco), for every crease of the packet, folded or flat:

1. Paper that runs across a crease does not lie between its two facets: neither between the two layers of a folded crease nor between the two facets of a flat one.
2. Two folded creases on the same stretch of a line, folded to the same side, lie one inside the other or apart, never interleaved. Folded to opposite sides, they ask nothing of each other.
3. A flat crease (paper side by side) on the line of a folded crease does not have its paper between the layers of the folded one.
4. Two flat creases on the same line do not cross.

Only conditions that involve a moved facet are checked: the order of the staying paper did not change, and it was legal before. The error names the facet that would pass through (`by`, a facet of the packet before the step) and the crease it would pass through (`at`, a stretch on the sheet). Example: a flap tucked under a layer whose own crease lies inside the landing place, so that the flap would reach past that crease.

The fuzz test and the property test check every packet against these conditions with code of their own that works from the pointwise definition: it takes cross-sections of the packet along every crease, finds the paper that meets there from the geometry, and tests every two points at one place ([the fuzz test](README.md#the-fuzz-test)). Where a cross-section cannot tell what meets, it takes a shorter one or another place; a piece of a crease that no cross-section can read fails the test ([model, section 15](model.md#15-property-tests-and-the-fuzz-test)). It shares no code and no list of cases with the engine; until it did, the gap in condition 1 went unseen.

## D44: A reverse fold turns the two halves of a flap opposite ways

**What a reverse fold is.** The player takes a flap that is folded onto itself along a spine, usually the tail or nose of a plane folded in half, and folds its tip along a line that crosses the spine:

- **Inside reverse fold**: the tip is pushed in between the two layers ([Origami Resource Center: inside reverse fold](https://origami-resource-center.com/inside-reverse-fold): "push the top corner in between the layers of the paper").
- **Outside reverse fold**: the tip is opened and wrapped around the outside of the two layers ([Origami Resource Center: outside reverse fold](https://origami-resource-center.com/outside-reverse-fold/): the fold "wraps over the paper").

In both, the spine of the tip turns inside out, and each layer gets its own new crease.

**In the engine** a reverse fold is two folds made at once, one per half, along the same line, in opposite directions, each landing against its own paper:

| | Upper half (lies on the other at the spine) | Lower half |
|---|---|---|
| Inside | mountain: down, right under its own layer | valley: up, right onto its own layer |
| Outside | valley: up, right onto its own layer | mountain: down, right under its own layer |

Both halves are mirrored across the fold line, as a fold of the whole flap would mirror them. So the tip lands where a plain fold of the flap would put it; only the order differs. Side view of a flap of two layers, `L` below and `U` on top, joined at the spine; `l` and `u` are their tips:

```text
inside:   L  l  u  U        (bottom to top: the tip between the layers)
outside:  l  L  U  u        (the tip around the layers)
fold:     L  U  u  l        (a plain valley fold of the whole flap, for comparison)
```

The two halves cannot be folded one after the other with plain folds: each half is joined to the other along the spine of the tip, away from the fold line, so a fold of one half alone tears (`WouldTear`). That is why the move is one step.

**Why the two new creases are mirror images in the spine.** Where the flap is folded onto itself, half `B` lies on half `A`, so the placement of `B` is the placement of `A` after a mirror in the spine `σ` on the sheet: `P_B = P_A ∘ R_σ`. The fold line `ℓ` on the packet makes the crease `P_A⁻¹(ℓ)` on `A` and `P_B⁻¹(ℓ) = R_σ(P_A⁻¹(ℓ))` on `B`. So the crease on `B` is the mirror image of the crease on `A` in the spine, whatever the line.

**The angle condition.** The line must cross the spine, inside the flap, at a point `V`. A line parallel to the spine meets no spine: then no fold of the tip runs to the line, and the step is refused (`NoSpine`, reason `NoFold`). Let `θ` be the angle at `V` between the line and the spine of the tip, measured on the side of the tip. Then:

- an **inside** reverse fold needs `θ ≤ 90°`: the tip turns back towards the body and lies between its layers;
- an **outside** reverse fold needs `θ ≥ 90°`: the tip turns away from the body and wraps around it.

On the sheet four creases meet at `V`: the spine of the body, the crease on `A`, the spine of the tip, and the crease on `B`. The sectors between them are `180° − θ`, `θ`, `θ`, `180° − θ`:

```text
                   spine of the tip (reversed)
                   ▲
       crease on A ╲   θ │ θ  ╱ crease on B
                     ╲   │   ╱
          180° − θ     ╲ │ ╱     180° − θ
                         V
                         │
                   spine of the body
```

- **Kawasaki**: the alternate sectors sum to `(180° − θ) + θ = 180°`, for every `θ`.
- **Maekawa**: the spine of the body keeps its kind, the spine of the tip has the other kind, and the two new creases have the same kind as seen on the front of the sheet (one layer faces up, the other down, and they turn opposite ways). Inside, the new creases have the kind of the body's spine; outside, the kind of the tip's spine. So three creases have one kind and one has the other: the difference is 2.
- **Big-little-big**: where a run of equal sectors is smaller than the sectors on both sides of it, the creases that bound the run must alternate between mountain and valley as far as they can ([Big-little-big lemma](https://en.wikipedia.org/wiki/Big-little-big_lemma), due to Kawasaki and Justin). For `θ < 90°` the small run is `θ, θ` around the spine of the tip; its three creases alternate only if the new creases differ from the spine of the tip: inside. For `θ > 90°` the run is around the spine of the body, which gives outside. This is the angle condition. Seen in the layers: the wrong way puts the paper of the body through the spine of the tip, or the tip through the spine of the body, and the engine refuses it as `PassesThrough`.

For a fin the angle has a plain meaning: the spine of the tip turns by `2θ` from the line of the spine. A fold line at 45° to the spine makes the fin stand at a right angle to the body; at 30° the fin leans back by 30°.

**Legality.** The moved paper must open at one spine at the line. Which paper is the upper half and which the lower one is decided by [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) (changed 2026-12-11: until then the engine asked for exactly one line of folds that ends on the fold line, and called the half with the topmost facet the upper one).

The halves may hold more than one facet each: a tip creased before, or a half with a corner folded in. Each half turns as one piece, like the flap of a fold.

| Rule | Meaning | Error |
|---|---|---|
| The tip opens at one spine at the line. | [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers). The error says why not (`why`), names a place on the moved paper (`at`), and lists the places where the tip can open (`candidates`). | `NoSpine { at, why, candidates }` |
| Each half is free, not blocked, not too thick. | The rules of a fold, per half: a half may pass under or over a layer that stays on the same side of it after the fold. | `WouldTear`, `Blocked`, `TooThick` |
| No paper may pass through paper. | As for the tuck. A reverse fold the wrong way for its angle (see above) is caught here, and so are layers inside the flap that reach across the spine of the tip. | `PassesThrough { by, at }` |

**Program.** A reverse fold has no direction: inside and outside say which half goes which way.

```ron
Reverse(line: Through(((0.0, 0.087)), ((0.105, 0.192))), way: Inside, flaps: All),
Reverse(line: Free(point: (0.16655, 0.105), direction: 135.0), way: Inside, flaps: All, spine: Some(((0.120425, 0.105)))),
```

The paper on the left of the line moves, as for every fold. `flaps` chooses the flap as for a fold; usually the tip is the only flap on that side. `spine` is a point of the sheet on the spine. A step names it only where the tip can open at several places and the paper does not decide between them ([D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)). A step that names none is written without the field, and a file without the field reads as before.

**Example: the waterbomb base.** The Zip Dart and the Stealth Glider of Fold'N Fly start with "accordion fold the sides inside using the creases made in the previous steps" ([Zip Dart, step 3](https://www.foldnfly.com/23.html), [Stealth Glider, step 3](https://www.foldnfly.com/43.html)): the top square of the sheet collapses into a triangle. In steps of the engine: crease both diagonals of the top square, fold the top down along the line through their crossing, then two inside reverse folds along the two diagonals, which are partners ([D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet)). The fold of the top may go either way: the test in `crates/paper-fold/src/tests/moves.rs` folds it behind (mountain), the Zip Dart of the corpus in front (valley); the two bases are mirror images through the sheet. The vertex in the middle gets six creases, four of one kind and two of the other. A test folds it.

## D110: The tip of a reverse fold opens at one place between its layers

Decided 2026-12-11, changed 2026-12-12 after the review R26 (a step without a name folds where the paper decides, see [Where the rule leaves more than one way](#where-the-rule-leaves-more-than-one-way)). It replaces the legality rule of [D44](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways) ("exactly one line of folds ends on the fold line") and the rule of the first design of the squash fold ("the newest fold is the spine"), which read the order of the steps. The code is `Tip` and `Ways` in `crates/paper-fold/src/motion.rs`; the tests are in `src/tests/spine.rs`.

**The rule.** The tip opens at one place between its layers, like a book. The paper below that place turns one way about the fold line and the paper above it the other way, each as it lies. The two sides are joined only by folds on one straight line that runs to the fold line: the spine.

The rule reads the paper as it lies and nothing else: the pieces of the tip, which of them are joined, and which lie on which. It never reads the order of the steps that folded them, and never the order in which the pile lists two facets that share no area. Two papers that lie the same way give the same answer.

### What the rule rests on

| Fact about paper | What the rule takes from it |
|---|---|
| The two sides turn opposite ways about the fold line. Where they are joined, both must be able to turn about the joint. | The joint is a hinge: folds on one straight line through one point of the fold line. Paper joined along another line, or joined flat, stays together. |
| Paper does not pass through paper. | Whatever lies under a piece of the lower side goes with the lower side. Whatever lies on a piece of the upper side goes with the upper side. A flap that hangs only on the paper that stays, and lies between the layers of one side, goes with that side. |
| The sheet goes on across the fold line. | The side under the spine fold hangs on the lower paper that stays. That fixes which way each side turns for `Inside` and for `Outside`. |
| A side turns because the paper that stays holds it along the fold line. | Each side hangs on paper that stays. |

Paper that would have to go with both sides holds the tip shut: a flap of one side that is folded over the other side, or a side that wraps the other. Real paper does not open there either, until that flap is unfolded.

### Where the rule leaves more than one way

The rule can leave more than one way to open a tip:

- **Several places.** The nose of the Sky King is folded on the keel and on two slanted lines, and all three run to the fold line; real paper opens at each of them.
- **A layer in the opening** (a loose layer). A layer that is joined to neither side, and neither lies under the lower side nor on the upper side, lies in the opening. It can go with either side. Each choice of sides for such layers is a way to open the tip at that place, as long as the lower side stays under the upper one: of two loose layers, the lower one cannot go above the opening while the upper one goes below it.

The other rules of a fold step then decide, the same ones that every step must keep: paper that would pass through paper, is blocked, or is too thick does not fold. The step tries each way with them.

1. **A place folds** if exactly one of its ways folds. If two fold, the paper does not say on which side the loose layer goes, and the place does not fold.
2. **The step folds** if the places that fold all give the same paper. It needs no name then.
3. Otherwise the step is refused with a point of the sheet on the spine of each place (`candidates`), and a step can name one of them as its `spine`.

Three examples, each a test:

| Paper | What the rule leaves | Answer |
|---|---|---|
| A strip folded over, then the sheet folded in half: the strip lies between the halves and is joined to the upper one. The tip is cut at 20° to the keel. | One place, the strip on either side. | With the lower side the strip would pass through the fold that joins it to the upper half. It folds with the upper side. |
| The same strip under a shorter tip, cut at 20° through the point of the keel at y = 0.247. Its mirror image does not reach the fold of the strip. | One place, the strip on either side. | Both ways fold, to different paper. Refused as `LooseLayer`, with or without the name of the place. |
| The nose of the Sky King and of the Suzy Lock. | Three places. | Each folds, to three different papers. Refused as `Several`; each folds by name and passes the layer order check. |

**No step can name the side of a loose layer.** A name says the place, not the side. A tip whose only place holds a layer that folds on either side cannot be reversed; the player unfolds the layer or chooses another line.

**A second way that no step names.** A step also folds at its one place that folds when another place holds a layer that folds on either side. The example of the review: both layers of a sheet folded in half are hemmed. The tip opens between the upper layer and its hem, in one way, and the step folds there. A folder can also open it between the two hems; that is a way of the second place, where the hem of the upper layer is the loose layer, and no step can make it. In the 1,500 random programs 237 of the 799 reverse folds without a name fold beside such a place. This follows the decision after the review R26, "a tip with exactly one place that folds needs no name", whose example is this hem. The alternative is to count every way of every place and to refuse these 237 until a step can name the side of a layer; it is one condition in `Ways::fold`.

**The search is bounded.** A place with one, two or three loose layers has up to two, four or eight ways, and all are tried. A place with more than three is not tried and does not fold (`MOST_LOOSE_LAYERS`); if it is the only place, the step is refused as `LooseLayer` without a candidate. A higher bound buys little: in the random programs 779 reverse folds without a name fold with no loose layer tried, 794 with one, 797 with two, 799 with three and 801 with five.

**What trying costs.** A step whose tip opens in one way is folded once, as before. A step with several ways is folded once for every way of every place, but at a place no further than the second way that folds. Measured on the reverse folds without a name of the 1,500 random programs, in a release build: 1,158 steps have one way and take 0.05 ms each; 1,201 have several, 4.1 on average and at most 15, and take 0.16 ms if they fold and 0.19 ms if not; the longest step takes 4.3 ms.

**Why a point and not a number.** A number counts the places, so it means another place as soon as one place drops out or a new one appears: after an edit of an earlier step, the same file would open the tip elsewhere without an error. A point of the sheet on the spine stays on that fold whatever happens to the other places. If the fold is gone, the step is refused, and the step list says so and offers to choose the place again ([D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which), item 6). A point also mirrors with the step: the partner of a reverse fold names the mirror image of the point ([D45](#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows)).

**What a name is.** A point of the sheet names the fold of the tip that lies nearest to it, within a hundredth of a millimetre. That is the finest detail of the paper ([D7](README.md#d7-fold-lines-are-defined-by-landmarks)): a fold lies where the line of an earlier step lay, and a step may move its line that far onto a corner, so a name that was right stays right. A name is needed only where the paper does not decide. Where the tip opens in one way, the name of that place folds the same paper as no name. An edit of an earlier step can give a tip a second place that folds; a step without a name is then refused with the candidates, and a step with a name still folds at its place.

### The refusals

Every refusal is `NoSpine { at, why, candidates }`. `why` says what `at` names.

| `why` | The tip | `at` |
|---|---|---|
| `NoFold` | No fold of the tip runs to the line and opens it, or the point that the step names lies on no such fold. | a point of the tip |
| `Several` | The tip can open at several places, the step names none, and the other rules do not decide: no place folds, or two places fold to different paper. | the spine of the second candidate |
| `HeldShut` | Paper that would have to go with both sides holds the tip shut. | a point of that paper |
| `LooseLayer` | A layer lies in the opening of the only place, or of the place that the step names, and the paper does not say its side: the step folds with it on either side, or on neither. Or more than three layers lie there and their sides are not tried. | a point of that layer |
| `SideNotHeld` | One side is not joined to paper that stays along the line. | a point of that side |

A place that paper holds shut, or whose side hangs on nothing, is no place to open: it does not ask for a name and is no candidate.

**The candidates pass the rule of the spine, not the other rules.** A candidate is a place at which the rule lets the tip open. A step that names it is a step like any other: the other rules can refuse it, and so can a loose layer in its opening. In the random programs the refusals without a name carry 2,129 candidates, and 128 of them fold by name. So a screen that offers the candidates previews each of them (`preview_step`) and offers those that fold.

**What a refusal shows does not depend on the list.** A pile lists its facets bottom to top, and two facets that share no area can stand in either order. The candidates come ordered by x, then by y on the sheet, a place is named by the first of its folds in that order, and `at` is the piece that comes first in that order among those that show the reason. The same paper gives the same refusal, whatever the order of its list.

### What differs from the rule before

The programs that exist fold as before: all 74 programs of the presets, `tests/corpus` and `tests/fuzz_findings`, 391 packets, are the same line by line. Only two of their steps are reverse folds. So the comparison runs on random programs. In 1,500 random programs the rule before finds its two halves 644 times. [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) parts the tip the same way 589 times and differs in three ways:

| How it differs | Count | The rule before folded | Why |
|---|---|---|---|
| Refused as `HeldShut`. | 51 | 6 | A piece of each side lies on a piece of the other. The rule before cut the tip at its one line of folds and did not ask which paper lies on which. |
| The other side is the lower one, so `Inside` and `Outside` change places. | 2 | 0 | The rule before called the side with the topmost piece of the tip the upper one. That piece can belong to the side that lies under the other at the spine, when it touches nothing of the other side. With the sides named right, the way that the step asks for puts the tip through paper, and the step is refused as `PassesThrough`. |
| Refused as `NoFold`. | 2 | 0 | The moved paper is two flaps that no fold joins. Each has a fold of its own on the same line, which the rule before took for a spine between them. |

All 55 are refused now. "The rule before folded" counts the steps whose two halves the other rules accepted, with a packet that passes the checks of the fuzz test: the rule before folded 240 of the 644, [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) folds 234 of them the same way and refuses 6. The other rules refuse the rest under either rule.

One program for each, on A4, as a test:

- **Held shut** (`a_corner_folded_over_both_layers_holds_the_tip_shut`): fold the sheet in half along the long centre line; fold the free top corner of both layers over on the line through (0, 0.27) and (0.027, 0.297); reverse the tip on the line through (0, 0.25) and (0.105, 0.15). The corner of the lower layer lies on the upper layer and locks the two together. The refusal names that corner. Without the corner fold the tip folds.
- **The other side below** (`a_far_corner_folded_over_does_not_turn_inside_into_outside`): fold the strip beyond x = 0.14 onto the sheet; fold the far top corner of the lower layer over on the line through (0, 0.26) and (0.037, 0.297), where the upper layer does not reach; reverse the tip on the line through (0, 0.22) and (0.14, 0.16), `Inside`. The corner touches nothing of the upper layer. With [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) both tips lie between the two layers, with and without the corner fold. The rule before called the lower layer the upper half as soon as the corner was folded, because the corner is the topmost piece, and put the tip around the layers.
- **Not joined** (`two_flaps_that_no_fold_joins_are_no_tip`): the shortest random program of that kind.

The program is not released, so no saved plane depends on the names of the rule before.

### The tests that would break D110

Each was named before the rule, or the change to it, was built. All hold.

| A rule fails if | Test | Result |
|---|---|---|
| it reads the history: two papers that lie the same way reverse differently. This broke "the newest fold". | `the_same_paper_reverses_the_same_way_whatever_the_order_of_its_folds`: the two wings of a sheet folded in half, folded in either order | The same refusal with the same places, and for each place the same paper. |
| it reads the order of the list: the same pile, listed in another order, reverses differently. | `the_same_pile_listed_in_another_order_reverses_the_same_way`: neighbours in the list that share no area change places; 100 random programs in the regular run, 1,500 in the long run | 13,489 reverse folds, 1,867 of them on a pile listed differently; 2,560 fold and 6,797 are refused for the spine, with 6,320 names tried. No answer differs: not the pile after the fold, not the reason, the candidates and their order, or the place. |
| it answers other than the rule before on paper that the rule before folded, in a way not listed above. | `random_reverse_folds_and_squashes_keep_the_paper_whole_and_fold_as_before`: 150 random programs in the regular run; `random_reverse_folds_and_squashes_in_1500_programs` in the long run pins every count. A fourth kind of difference fails both. | 589 as before, 51, 2 and 2 as in the table. Three more seeds show the same three kinds. |
| any fold it accepts tears paper or puts paper through paper. | The same tests: every reverse fold that folds, without a name or by the name of a place from its refusal, passes `check_packet`, whose layer order check shares no code with the engine | 799 reverse folds without a name, 565 of them refused by the rule before; 128 more by name; 4,942 squash folds. All pass. |
| a loose layer is refused though only one side folds, or folded though both do. | `a_layer_in_the_opening_goes_with_the_only_side_that_folds`, `a_layer_that_folds_on_either_side_of_the_opening_is_refused` | The strip folds with the upper side and lies above both tips; with the short tip it is refused. |
| two loose layers may pass through each other. | `two_layers_in_the_opening_each_go_with_their_side` | Three ways of four; one folds, each strip with its half. |
| the search for sides is not bounded. | `more_layers_in_the_opening_than_are_tried_are_refused` | Four loose layers: refused, no place tried. |
| a tip is refused though it folds at one place only. | `a_tip_that_folds_at_one_of_its_places_needs_no_name` (the hem of the review), `the_sky_king_squashes_with_its_hinge_four_millimetres_to_either_side` (at 170.55 mm) | Both fold without a name, to the paper that the name gives. |
| the decision between several ways is other than stated above. | `the_paper_decides_where_the_places_that_fold_give_one_result`: the decision as a table, without paper | Nine cases. |
| a flap that is joined to its side only through the body is not taken along. This broke [D44](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways) on the Suzy Lock. | `the_suzy_lock_squashes_with_the_corner_flaps_inside_its_sides`, `the_nose_of_a_dart_squashes_with_its_corner_flaps_inside` | Both fold. |
| the claim "real paper opens at the slanted folds too" is false. | `a_nose_that_opens_at_three_places_is_refused_with_them_and_folds_at_each_by_name` | Each place folds to a paper that passes the layer order check. |
| a crease laid back flat counts as a spine, or cuts a spine in two. | `a_keel_cut_in_two_by_a_flat_crease_is_one_spine` | One spine; either part names it. |
| a refusal shows another piece or another name for paper that lies elsewhere on the sheet or is listed in another order. | `the_paper_that_holds_a_tip_shut_is_named_wherever_it_lies_on_the_sheet` (the held tip as a mirror image), `a_place_is_named_by_the_first_of_its_folds_on_the_sheet` (the corner of a sheet in quarters, either half at the bottom) | The corner that holds the tip shut; the first fold on the sheet. |

**What the checks show, and what they do not.** `check_packet` judges the packet after the fold: its area, no torn crease, Maekawa and Kawasaki at every vertex, the recorded crease, and the layer order by sample points. It does not judge the move. A packet can be a legal folded state that no reverse fold makes: the six folds of the rule before that [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) refuses as `HeldShut` all pass it. So the checks show that every fold [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) accepts gives legal paper. That a folder can make the move, and cannot make the ones that [D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers) refuses, rests on the argument of [What the rule rests on](#what-the-rule-rests-on), not on a test.

**Mutation test.** `cargo mutants` changes the code in one place at a time and runs the tests. It was run on the rule (`Tip`, `Ways`, `halves`, `hangs_on`, `same_line` and their helpers in `motion.rs`) and on all of `squash.rs`: 164 mutants, 41 of which do not compile. The first run left nine that showed gaps in the tests: six let the refusal of a tip held shut name another piece, one let a place take its name from the order of the list, and two moved the point of a free hinge along its line. Two tests and one assertion now catch them (the last row of the table, and the corner in `a_hinge_built_on_paper_that_the_reverse_fold_moves_is_stated_as_a_free_line`). One mutant removes the bound for a place with more than three loose layers and does not finish within the time limit of five minutes. 15 are left that no test catches:

- Five change a comparison only where two numbers are exactly equal.
- Three flip both sides of an equality, or divide where only the sign of a product is asked.
- One drops a shortcut that only saves work, and one tries the choices of sides in the opposite order.
- Five change which fold stands for a spine where a step names a fold of the spine that does not run to the fold line and several others do (`TipCrease::middle`). These folds lie on one line and end at one point of the fold line, so the choice should change no answer. No test has such paper: this is an argument, not a measurement.

### What the fold screen needs

Built 2026-12-12 ([D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)): where a reverse fold or a squash is refused as `Several`, the fold screen marks each spine with a dot, selects one by the pointer, a press or the arrow keys, previews the selected one, and folds it. Its texts say why a reverse fold is refused, one per `why` (`crates/paper-app/src/ui/text.rs`, `no_spine`). What the engine gives it for the chooser, and how the screen meets each point:

- **The places to choose from are told apart on the sheet, not on the folded paper.** Two places can lie at one point of the folded paper, in different layers: a sheet folded in quarters has two folded edges on one line, and its corner opens at either (`two_places_to_open_can_lie_at_one_point_of_the_folded_paper`). The points of the refusal are more than 0.15 m apart on the sheet and at one place on the packet. So the screen must show each place by its layers, for example by the preview of the fold at that place, or on the unfolded sheet. A dot on the folded paper is not enough: the screen previews each place, and two places at one point share a dot that says how many it holds, where each press selects the next.
- **A candidate may not fold.** The screen previews each candidate and offers those that fold (see [The refusals](#the-refusals)). A step without a name already folds where exactly one place folds, so a chooser is needed only where two or more places fold to different paper.
- **A candidate is its point, not its position in the list.** The order of the candidates is the same for the same paper, but an edit of an earlier step can add or remove a place.
- **`HeldShut` names the paper that holds the tip shut.** The screen marks that paper and says that it must be unfolded first, and not that there is no place to open.
- **The side of a loose layer cannot be chosen.** `LooseLayer` names the layer. The screen can say that it lies loose in the tip; it has nothing to offer for its side.

## D45: Tucks and reverse folds pair and open like folds where paper allows


### Mirrored folds (D19)

The partner of a tuck is a tuck, the partner of a reverse fold a reverse fold, with the line and flaps found by the rules of [D19](README.md#d19-mirrored-folds-are-defined-on-the-sheet). The crease of the step is the same as for a fold: the edges where moved paper meets staying paper, with their kind as seen on the front of the sheet; for a reverse fold these are the two new creases, one per half.

- A tuck takes the direction of its partner as a fold does: the same while the paper lies open across the mirror line, the opposite while it lies folded along it.
- Inside and outside are the same seen from either side of the paper, so a reverse fold keeps its way in both cases.
- A reverse fold that names its spine ([D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)) has a partner that names the mirror image of that point.
- Before a partner is folded, its crease is compared with the mirror image of the first crease. Where the tip of the partner can open in several ways ([D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)), only the fold itself tells which way it takes, so this comparison is left out for such a partner.
- A reverse fold of a tail whose spine is the mirror line is its own mirror image: its two creases are mirror images in the spine ([D44](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways)). It is made once (`OwnMirrorImage`), like the fold in half.
- `symmetry` pairs two steps only if they are the same kind of move, so a tuck is not the partner of a fold with the same crease: the two lie differently in the layers.

### Shaping (D9)

A hinge opens the fold of a step. The new steps make creases too, so a hinge may name them:

| Step | Hinge | Limits |
|---|---|---|
| Tuck | Opens like a fold: the flap turns about its crease. | As for a fold, the engine checks the shape that a hinge gives, not the way to it. A flap opened far enough ends outside its pocket, past the edge of the roof, and is accepted. At 0° the flap is unfolded on the flat packet like a fold, which its roof blocks: `Collides { step, at }`. A tuck under no roof opens like a fold. |
| Reverse fold | None that can open. | Refused as `Locked { step, by: None }`, at every angle below 180°. |

Why a reverse fold cannot open: at `V` four creases meet, and the rigid folding of a vertex of four creases has one degree of freedom: one fold angle fixes the other three ([Explicit kinematic equations for degree-4 rigid origami vertices, arXiv:2206.12691](https://arxiv.org/abs/2206.12691)). In the flat-foldable case the tangents of the half fold angles are proportional, so while the spine is pressed flat (180°) the other three creases stay at 180° too. The tip of a plane folded in half is held shut by its spine. Opening it would open the spine as well, which bends the keel along its whole length; a hinge per step cannot say that. For the same reason the spine of the body cannot open while the reverse fold is closed: the spine of the tip no longer lies on its line, and the engine already refuses that as `Locked { step, by: Some(reverse fold) }`.

**A fin in `PlaneGeometry`.** A tail made by a reverse fold is part of the keel: its panels lie in the plane of the keel, between the keel's layers (inside) or around them (outside), with the heights of the flat packet. With the keel closed and the wings opened, the fin stands upright in the keel plane, and its spine stands at `2θ` from the line of the keel's spine ([D44](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways)). The angle of the fin is set by the fold line, not by a hinge. A test shapes such a plane and measures it.

## What stays out

| Not built | Why |
|---|---|
| A tuck into a pocket that does not open onto the flap's own paper, for example between two layers higher up in the pile | No plane of the research needs it. It would need the pocket as a parameter of the step; [D7](README.md#d7-fold-lines-are-defined-by-landmarks) would name it by a point of the paper. |
| A reverse fold that opens a tip at two places at once, each with its own two sides | One step turns two sides. A tip with several places to open is reversed at the one that the step names ([D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)); the player can reverse the others in further steps. |
| A reverse fold with a layer in the opening that folds on either side | The step has no way to say which side takes the layer ([D110](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers), `LooseLayer`). A layer that folds on one side only goes with that side. No plane of the research needs the choice. |
| A reverse fold opened partly, or a keel opened with a reverse fold in it | A mechanism of four coupled creases, see above. |
| Open sink, crimp as one step | A sink turns paper through itself and stays out. A crimp is two reverse folds and can be made as two steps. The squash fold is no step of its own either: it is an inside reverse fold and a fold, and the engine builds the two from the hinge ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)). |
| Lifting the roof of a pocket on the way, or holding a tucked flap in its pocket while it opens | The engine checks the start and the end of a move, not the way between them, as for folds. A hinge that would pull a flap out from under its roof could be refused as `Locked`; no plane of the research needs that yet. |

## Presets

- **Nakamura lock** and **The Stable** fold their lock "over" the corner flaps in every source ([research](../research/08-planes-and-throws.md#nakamura-lock)). A tuck would put the tip under them, so the presets keep their lock fold, 7.7 mm and 5.5 mm below the meeting point. Folded over at the meeting point, the corner flaps would lie inside the lock's crease and reach across it: a rigid model cannot hold that.
- No other preset uses a tuck or a reverse fold in its source; the research note lists ten planes that need plain folds only.
- The planes that the research note left out for want of these moves start with the waterbomb base: the Zip Dart and the Stealth Glider. Sky King needs a squash fold as well. The corpus gains the Zip Dart (`crates/paper-fold/tests/corpus/zip_dart.ron`), folded as the source does: the waterbomb base as a fold and two inside reverse folds that are partners, the side edges tucked under the diamond. The mini-wings of its last step are left out.

## The screen

The fold screen offers these moves as the choice "What the line does" of a fold line, and previews a flap that goes under paper as a dashed outline: [interface, D56 and D57](../interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills).

[D43](#d43-a-tuck-lands-against-the-paper-it-hangs-on) to [D45](#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows) are listed in the [docs hub](../README.md).
