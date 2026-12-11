# Folding: tucks and reverse folds

A plain fold step ([D8](README.md#d8-the-fold-operation-enforces-the-rules)) turns a flap over a line and lays it on top of the whole packet, or under it. Real planes need two more moves: the **tuck**, whose flap lands between layers, in a pocket, and the **reverse fold**, which pushes the tip of a two-layer flap between its layers or wraps it around them. This page defines both on the flat packet: which facets move, where they land in the layer order, which creases appear, which rules a move must keep, how a fold program writes it, how mirrored folds and shaping treat it, and what stays out. Which paper of a tip goes which way in a reverse fold is read from the paper as it lies, by one rule (D110).

Decisions on this page:

- [D43: A tuck lands against the paper it hangs on](#d43-a-tuck-lands-against-the-paper-it-hangs-on)
- [D44: A reverse fold turns the two halves of a flap opposite ways](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways)
- [D110: The tip of a reverse fold opens at one place between its layers](#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)
- [D45: Tucks and reverse folds pair and open like folds where paper allows](#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows)

Related: [folding](README.md) (D5 to D9, D19, D27), [the squash fold](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has) (D109), [research: folding](../research/03-folding.md), [research: planes](../research/08-planes-and-throws.md). The code is in `crates/paper-fold/src/motion.rs` (where moved paper lands, and where a tip opens) and `crates/paper-fold/src/layers.rs` (the rule against paper through paper).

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
- **Sides** of a tip, also its **halves**: the paper below the place where the tip opens, and the paper above it. The lower side is the one whose paper lies under the other's at the spine. D110 says which paper belongs to which side.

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

**Legality.** A tuck keeps every rule of a fold (D8) with one change, and adds one rule:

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
| The tip opens at one spine at the line. | D110. The error says why not (`why`), names a place on the moved paper (`at`), and lists the places where the tip can open (`candidates`). | `NoSpine { at, why, candidates }` |
| Each half is free, not blocked, not too thick. | The rules of a fold, per half: a half may pass under or over a layer that stays on the same side of it after the fold. | `WouldTear`, `Blocked`, `TooThick` |
| No paper may pass through paper. | As for the tuck. A reverse fold the wrong way for its angle (see above) is caught here, and so are layers inside the flap that reach across the spine of the tip. | `PassesThrough { by, at }` |

**Program.** A reverse fold has no direction: inside and outside say which half goes which way.

```ron
Reverse(line: Through(((0.0, 0.087)), ((0.105, 0.192))), way: Inside, flaps: All),
Reverse(line: Free(point: (0.16655, 0.105), direction: 135.0), way: Inside, flaps: All, spine: Some(((0.120425, 0.105)))),
```

The paper on the left of the line moves, as for every fold. `flaps` chooses the flap as for a fold; usually the tip is the only flap on that side. `spine` is a point of the sheet on the spine. A step names it only where the tip can open at several places (D110). A step that names none is written without the field, and a file without the field reads as before.

**Example: the waterbomb base.** The Zip Dart and the Stealth Glider of Fold'N Fly start with "accordion fold the sides inside using the creases made in the previous steps" ([Zip Dart, step 3](https://www.foldnfly.com/23.html), [Stealth Glider, step 3](https://www.foldnfly.com/43.html)): the top square of the sheet collapses into a triangle. In steps of the engine: crease both diagonals of the top square, fold the top down along the line through their crossing, then two inside reverse folds along the two diagonals, which are partners (D19). The fold of the top may go either way: the test in `crates/paper-fold/src/tests/moves.rs` folds it behind (mountain), the Zip Dart of the corpus in front (valley); the two bases are mirror images through the sheet. The vertex in the middle gets six creases, four of one kind and two of the other. A test folds it.

## D110: The tip of a reverse fold opens at one place between its layers

Decided 2026-12-11. It replaces the legality rule of D44 ("exactly one line of folds ends on the fold line") and the rule of the first design of the squash fold ("the newest fold is the spine"), which read the order of the steps. The code is `Tip` in `crates/paper-fold/src/motion.rs`; the tests are in `src/tests/spine.rs`.

**The rule.** The tip opens at one place between its layers, like a book. The paper below that place turns one way about the fold line and the paper above it the other way, each as it lies. The two sides are joined only by folds on one straight line that runs to the fold line: the spine.

The rule reads the paper as it lies and nothing else: the pieces of the tip, which of them are joined, and which lie on which. It never reads the order of the steps that folded them. Two papers that lie the same way give the same answer.

### What the rule rests on

| Fact about paper | What the rule takes from it |
|---|---|
| The two sides turn opposite ways about the fold line. Where they are joined, both must be able to turn about the joint. | The joint is a hinge: folds on one straight line through one point of the fold line. Paper joined along another line, or joined flat, stays together. |
| Paper does not pass through paper. | Whatever lies under a piece of the lower side goes with the lower side. Whatever lies on a piece of the upper side goes with the upper side. A flap that hangs only on the paper that stays, and lies between the layers of one side, goes with that side. |
| The sheet goes on across the fold line. | The side under the spine fold hangs on the lower paper that stays. That fixes which way each side turns for `Inside` and for `Outside`. |
| A side turns because the paper that stays holds it along the fold line. | Each side hangs on paper that stays. |

Paper that would have to go with both sides holds the tip shut: a flap of one side that is folded over the other side, or a side that wraps the other. Real paper does not open there either, until that flap is unfolded.

### Where the paper does not decide

A tip can open at several places. The nose of the Sky King is folded on the keel and on two slanted lines, and all three run to the fold line; real paper opens at each of them. Then the paper does not decide, and the step is refused with a point of the sheet on the spine of each place (`candidates`). A step that names one of them as its `spine` folds there. Each of the three folds of the Sky King nose and of the Suzy Lock nose folds by name, to three different papers, and each passes the layer order check.

**Why a point and not a number.** A number counts the places, so it means another place as soon as one place drops out or a new one appears: after an edit of an earlier step, the same file would open the tip elsewhere without an error. A point of the sheet on the spine stays on that fold whatever happens to the other places. If the fold is gone, the step is refused. A point also mirrors with the step: the partner of a reverse fold names the mirror image of the point (D45).

A layer that lies in the opening, is joined to neither side, and neither lies under the lower side nor on the upper side could go with either. The paper does not decide that, and the step cannot say it, so it is refused.

### The refusals

Every refusal is `NoSpine { at, why, candidates }`. `why` says what `at` names.

| `why` | The tip | `at` |
|---|---|---|
| `NoFold` | No fold of the tip runs to the line and opens it, or the point that the step names lies on no such fold. | a point of the tip |
| `Several` | The tip opens at several places and the step names none. | the spine of the second place |
| `HeldShut` | Paper that would have to go with both sides holds the tip shut. | a point of that paper |
| `LooseLayer` | A layer lies in the opening and nothing says on which side. | a point of that layer |
| `SideNotHeld` | One side is not joined to paper that stays along the line. | a point of that side |

Without a name, a tip with one place to open folds there. A place that paper holds shut is no place to open, so it does not ask for a name. A place with a loose layer is one where real paper opens too, so a tip with one more place than that is refused until the step names the other.

### What differs from the rule before

The programs that exist fold as before: all 74 programs of the presets, `tests/corpus` and `tests/fuzz_findings`, 391 packets, are the same line by line. Only two of their steps are reverse folds. So the comparison runs on random programs. In 1,500 random programs the rule before found its two halves 652 times. D110 answers the same 586 times and differs in three ways:

| How it differs | Count | Why |
|---|---|---|
| Refused as `HeldShut`; the rule before folded it. | 61 | A piece of each side lies on a piece of the other. The rule before cut the tip at its one line of folds and did not ask which paper lies on which. |
| The other side is the lower one, so `Inside` and `Outside` change places. | 3 | The rule before called the side with the topmost piece of the tip the upper one. That piece can belong to the side that lies under the other at the spine, when it touches nothing of the other side. |
| Refused as `NoFold`; the rule before folded it. | 2 | The moved paper is two flaps that no fold joins. Each has a fold of its own on the same line, which the rule before took for a spine between them. |

One program for each, on A4, as a test:

- **Held shut** (`a_corner_folded_over_both_layers_holds_the_tip_shut`): fold the sheet in half along the long centre line; fold the free top corner of both layers over on the line through (0, 0.27) and (0.027, 0.297); reverse the tip on the line through (0, 0.25) and (0.105, 0.15). The corner of the lower layer lies on the upper layer and locks the two together. The refusal names that corner. Without the corner fold the tip folds.
- **The other side below** (`a_far_corner_folded_over_does_not_turn_inside_into_outside`): fold the strip beyond x = 0.14 onto the sheet; fold the far top corner of the lower layer over on the line through (0, 0.26) and (0.037, 0.297), where the upper layer does not reach; reverse the tip on the line through (0, 0.22) and (0.14, 0.16), `Inside`. The corner touches nothing of the upper layer. With D110 both tips lie between the two layers, with and without the corner fold. The rule before called the lower layer the upper half as soon as the corner was folded, because the corner is the topmost piece, and put the tip around the layers.
- **Not joined** (`two_flaps_that_no_fold_joins_are_no_tip`): the shortest random program of that kind.

The program is not released, so no saved plane depends on the names of the rule before.

### The tests that would break D110

Each was named before the rule was built. All hold.

| A rule fails if | Test | Result |
|---|---|---|
| it reads the history: two papers that lie the same way reverse differently. This broke "the newest fold". | `the_same_paper_reverses_the_same_way_whatever_the_order_of_its_folds`: the two wings of a sheet folded in half, folded in either order | The same refusal with the same places, and for each place the same paper. |
| it answers other than the rule before on paper that the rule before folded, in a way not listed above. | `random_reverse_folds_and_squashes_keep_the_paper_whole_and_fold_as_before`: 1,500 random programs; a fourth kind of difference fails it, and so does a change of the counts | 586 as before, 61, 3 and 2 as in the table. Three more seeds show the same three kinds. |
| any fold it accepts tears paper or puts paper through paper. | The same test: every reverse fold that folds, without a name or by the name of a place from its refusal, passes `check_packet`, whose layer order check shares no code with the engine | 460 reverse folds without a name, 206 of them refused by the rule before; 494 more by name; 3,353 squash folds. All pass. |
| a flap that is joined to its side only through the body is not taken along. This broke D44 on the Suzy Lock. | `the_suzy_lock_squashes_with_the_corner_flaps_inside_its_sides`, `the_nose_of_a_dart_squashes_with_its_corner_flaps_inside` | Both fold. |
| the claim "real paper opens at the slanted folds too" is false. | `a_nose_that_opens_at_three_places_is_refused_with_them_and_folds_at_each_by_name` | Each place folds to a paper that passes the layer order check. |
| a crease laid back flat counts as a spine, or cuts a spine in two. | `a_keel_cut_in_two_by_a_flat_crease_is_one_spine` | One spine; either part names it. |

A mutation test of the rule and of the squash function (`cargo mutants`, 122 mutants of `Tip`, `halves`, `hangs_on`, `same_line`, `squash` and their helpers) leaves ten that no test catches. Nine change no answer: five change a comparison only where two numbers are exactly equal, three flip both sides of an equality or the sign of both factors, and one drops a shortcut that only saves work. The tenth is the case "no flap holds the paper" of `flaps_holding`, which a squash never reaches.

### What the fold screen needs

Not built: the fold screen cannot name a spine. What the engine gives it:

- **The places to choose from are told apart on the sheet, not on the folded paper.** Two places can lie at one point of the folded paper, in different layers: a sheet folded in quarters has two folded edges on one line, and its corner opens at either (`two_places_to_open_can_lie_at_one_point_of_the_folded_paper`). The points of the refusal are more than 0.15 m apart on the sheet and at one place on the packet. So the screen must show each place by its layers, for example by the preview of the fold at that place, or on the unfolded sheet. A dot on the folded paper is not enough.
- **`HeldShut` names the paper that holds the tip shut.** The screen can mark that paper and say that it must be unfolded first, and not that there is no place to open.

## D45: Tucks and reverse folds pair and open like folds where paper allows


### Mirrored folds (D19)

The partner of a tuck is a tuck, the partner of a reverse fold a reverse fold, with the line and flaps found by the rules of D19. The crease of the step is the same as for a fold: the edges where moved paper meets staying paper, with their kind as seen on the front of the sheet; for a reverse fold these are the two new creases, one per half.

- A tuck takes the direction of its partner as a fold does: the same while the paper lies open across the mirror line, the opposite while it lies folded along it.
- Inside and outside are the same seen from either side of the paper, so a reverse fold keeps its way in both cases.
- A reverse fold that names its spine (D110) has a partner that names the mirror image of that point.
- A reverse fold of a tail whose spine is the mirror line is its own mirror image: its two creases are mirror images in the spine (D44). It is made once (`OwnMirrorImage`), like the fold in half.
- `symmetry` pairs two steps only if they are the same kind of move, so a tuck is not the partner of a fold with the same crease: the two lie differently in the layers.

### Shaping (D9)

A hinge opens the fold of a step. The new steps make creases too, so a hinge may name them:

| Step | Hinge | Limits |
|---|---|---|
| Tuck | Opens like a fold: the flap turns about its crease. | As for a fold, the engine checks the shape that a hinge gives, not the way to it. A flap opened far enough ends outside its pocket, past the edge of the roof, and is accepted. At 0° the flap is unfolded on the flat packet like a fold, which its roof blocks: `Collides { step, at }`. A tuck under no roof opens like a fold. |
| Reverse fold | None that can open. | Refused as `Locked { step, by: None }`, at every angle below 180°. |

Why a reverse fold cannot open: at `V` four creases meet, and the rigid folding of a vertex of four creases has one degree of freedom: one fold angle fixes the other three ([Explicit kinematic equations for degree-4 rigid origami vertices, arXiv:2206.12691](https://arxiv.org/abs/2206.12691)). In the flat-foldable case the tangents of the half fold angles are proportional, so while the spine is pressed flat (180°) the other three creases stay at 180° too. The tip of a plane folded in half is held shut by its spine. Opening it would open the spine as well, which bends the keel along its whole length; a hinge per step cannot say that. For the same reason the spine of the body cannot open while the reverse fold is closed: the spine of the tip no longer lies on its line, and the engine already refuses that as `Locked { step, by: Some(reverse fold) }`.

**A fin in `PlaneGeometry`.** A tail made by a reverse fold is part of the keel: its panels lie in the plane of the keel, between the keel's layers (inside) or around them (outside), with the heights of the flat packet. With the keel closed and the wings opened, the fin stands upright in the keel plane, and its spine stands at `2θ` from the line of the keel's spine (D44). The angle of the fin is set by the fold line, not by a hinge. A test shapes such a plane and measures it.

## What stays out

| Not built | Why |
|---|---|
| A tuck into a pocket that does not open onto the flap's own paper, for example between two layers higher up in the pile | No plane of the research needs it. It would need the pocket as a parameter of the step; [D7](README.md#d7-fold-lines-are-defined-by-landmarks) would name it by a point of the paper. |
| A reverse fold that opens a tip at two places at once, each with its own two sides | One step turns two sides. A tip with several places to open is reversed at the one that the step names (D110); the player can reverse the others in further steps. |
| A reverse fold with a loose layer in the opening | The step has no way to say which side takes the layer (D110, `LooseLayer`). No plane of the research needs it. |
| A reverse fold opened partly, or a keel opened with a reverse fold in it | A mechanism of four coupled creases, see above. |
| Open sink, crimp as one step | A sink turns paper through itself and stays out. A crimp is two reverse folds and can be made as two steps. The squash fold is no step of its own either: it is an inside reverse fold and a fold, and the engine builds the two from the hinge ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)). |
| Lifting the roof of a pocket on the way, or holding a tucked flap in its pocket while it opens | The engine checks the start and the end of a move, not the way between them, as for folds. A hinge that would pull a flap out from under its roof could be refused as `Locked`; no plane of the research needs that yet. |

## Presets

- **Nakamura lock** and **The Stable** fold their lock "over" the corner flaps in every source ([research](../research/08-planes-and-throws.md#nakamura-lock)). A tuck would put the tip under them, so the presets keep their lock fold, 7.7 mm and 5.5 mm below the meeting point. Folded over at the meeting point, the corner flaps would lie inside the lock's crease and reach across it: a rigid model cannot hold that.
- No other preset uses a tuck or a reverse fold in its source; the research note lists ten planes that need plain folds only.
- The planes that the research note left out for want of these moves start with the waterbomb base: the Zip Dart and the Stealth Glider. Sky King needs a squash fold as well. The corpus gains the Zip Dart (`crates/paper-fold/tests/corpus/zip_dart.ron`), folded as the source does: the waterbomb base as a fold and two inside reverse folds that are partners, the side edges tucked under the diamond. The mini-wings of its last step are left out.

## The screen

The fold screen offers these moves as the choice "What the line does" of a fold line, and previews a flap that goes under paper as a dashed outline: [interface, D56 and D57](../interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills).

D43 to D45 are listed in the [docs hub](../README.md).
