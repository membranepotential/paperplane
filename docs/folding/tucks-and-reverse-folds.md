# Folding: tucks and reverse folds

A plain fold step ([D8](README.md#d8-the-fold-operation-enforces-the-rules)) turns a flap over a line and lays it on top of the whole packet, or under it. Real planes need two more moves: the **tuck**, whose flap lands between layers, in a pocket, and the **reverse fold**, which pushes the tip of a two-layer flap between its layers or wraps it around them. This page defines both on the flat packet: which facets move, where they land in the layer order, which creases appear, which rules a move must keep, how a fold program writes it, how mirrored folds and shaping treat it, and what stays out.

Decisions on this page:

- [D43: A tuck lands against the paper it hangs on](#d43-a-tuck-lands-against-the-paper-it-hangs-on)
- [D44: A reverse fold turns the two halves of a flap opposite ways](#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways)
- [D45: Tucks and reverse folds pair and open like folds where paper allows](#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows)

Related: [folding](README.md) (D5 to D9, D19, D27), [research: folding](../research/03-folding.md), [research: planes](../research/08-planes-and-throws.md). The code is in `crates/paper-fold/src/motion.rs` (where moved paper lands) and `crates/paper-fold/src/layers.rs` (the rule against paper through paper).

## Terms

These come on top of the [terms of the folding page](README.md#terms).

- **The paper a flap hangs on**: the facets that stay and are joined to the flap along the fold line. The new crease runs between the two.
- **Joined flat** (new): two facets joined on the sheet that lie side by side on the packet, on opposite sides of the line of their shared edge, as paper that goes straight on. Joined facets that lie on each other are **folded**.
- **Layer** (new): staying facets joined flat to each other, directly or through other staying facets: one piece of flat paper. A facet joined flat to nothing is a layer alone.
- **Above in the pile**: layer `a` lies above layer `b` in the pile if a chain of layers leads up from `b` to `a`, each lying on the one before and sharing some area with it. A facet lies above another if its layer does. Facets whose layers share no area and are joined by no such chain are **unrelated**: no order between them is physical.
- **Lands outside**: the flap ends on top of all paper it covers (valley) or under all of it (mountain). This is what a plain fold does.
- **Lands against its paper** (new): the flap ends right on the paper it hangs on (valley) or right under it (mountain). The paper that lies above that paper in the pile (valley) stays on top of the flap; the paper below it (mountain) stays under it.
- **Spine**: a crease inside a flap along which the flap is folded onto itself, so that its paper lies in two layers. The **halves** of the flap are its two sides of the spine.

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

| | Upper half (lies on top) | Lower half |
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

**The angle condition.** The line must cross the spine, inside the flap, at a point `V`. A line parallel to the spine meets no spine: then the flap is not a flap with a spine at the line, and the step is refused (`NoSpine`). Let `θ` be the angle at `V` between the line and the spine of the tip, measured on the side of the tip. Then:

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

**Legality.** The moved paper must be a flap with a spine at the line. The engine finds it from the paper the player chose:

1. The spine is the line of a folded crease inside the moved paper that ends on the fold line. Folded means that the two facets of the crease lie on each other on the packet. There must be exactly one such line.
2. Cut along that line, the moved paper falls into exactly two halves.
3. Each half hangs on paper that stays, along the fold line.

The halves may hold more than one facet each: a tip creased before, or a half with a corner folded in. Each half turns as one piece, like the flap of a fold.

| Rule | Meaning | Error |
|---|---|---|
| The flap has a spine at the line. | The three conditions above. `at` is a place on the moved paper where they fail: a point of the flap, or the second spine. | `NoSpine { at }` |
| Each half is free, not blocked, not too thick. | The rules of a fold, per half: a half may pass under or over a layer that stays on the same side of it after the fold. | `WouldTear`, `Blocked`, `TooThick` |
| No paper may pass through paper. | As for the tuck. A reverse fold the wrong way for its angle (see above) is caught here, and so are layers inside the flap that reach across the spine of the tip. | `PassesThrough { by, at }` |

**Program.** A new step kind. A reverse fold has no direction: inside and outside say which half goes which way.

```ron
Reverse(line: Through(((0.0, 0.087)), ((0.105, 0.192))), way: Inside, flaps: All),
```

The paper on the left of the line moves, as for every fold. `flaps` chooses the flap as for a fold; usually the tip is the only flap on that side.

**Example: the waterbomb base.** The Zip Dart and the Stealth Glider of Fold'N Fly start with "accordion fold the sides inside using the creases made in the previous steps" ([Zip Dart, step 3](https://www.foldnfly.com/23.html), [Stealth Glider, step 3](https://www.foldnfly.com/43.html)): the top square of the sheet collapses into a triangle. In steps of the engine: crease both diagonals of the top square, fold the top down along the line through their crossing, then two inside reverse folds along the two diagonals, which are partners (D19). The fold of the top may go either way: the test in `crates/paper-fold/src/tests/moves.rs` folds it behind (mountain), the Zip Dart of the corpus in front (valley); the two bases are mirror images through the sheet. The vertex in the middle gets six creases, four of one kind and two of the other. A test folds it.

## D45: Tucks and reverse folds pair and open like folds where paper allows

### Mirrored folds (D19)

The partner of a tuck is a tuck, the partner of a reverse fold a reverse fold, with the line and flaps found by the rules of D19. The crease of the step is the same as for a fold: the edges where moved paper meets staying paper, with their kind as seen on the front of the sheet; for a reverse fold these are the two new creases, one per half.

- A tuck takes the direction of its partner as a fold does: the same while the paper lies open across the mirror line, the opposite while it lies folded along it.
- Inside and outside are the same seen from either side of the paper, so a reverse fold keeps its way in both cases.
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
| A reverse fold of a flap with more than two halves at the line, or with two spines made by the same step | The engine cannot tell which layers go which way. Such a flap is refused as `NoSpine`; the player can reverse it in parts. Of two spines made by different steps, the newer one is the spine, because it wraps around the older one ([the probe of D109](fold-moves.md#the-probe)). |
| A reverse fold opened partly, or a keel opened with a reverse fold in it | A mechanism of four coupled creases, see above. |
| Squash fold, open sink, crimp as one step | Not built. The squash fold moves every part by one or two mirrors and is designed as a third motion of a flap with a spine ([D109](fold-moves.md#d109-the-squash-fold-is-a-third-motion-of-a-flap-with-a-spine)). A sink turns paper through itself and stays out. A crimp is two reverse folds and can be made as two steps. |
| Lifting the roof of a pocket on the way, or holding a tucked flap in its pocket while it opens | The engine checks the start and the end of a move, not the way between them, as for folds. A hinge that would pull a flap out from under its roof could be refused as `Locked`; no plane of the research needs that yet. |

## Presets

- **Nakamura lock** and **The Stable** fold their lock "over" the corner flaps in every source ([research](../research/08-planes-and-throws.md#nakamura-lock)). A tuck would put the tip under them, so the presets keep their lock fold, 7.7 mm and 5.5 mm below the meeting point. Folded over at the meeting point, the corner flaps would lie inside the lock's crease and reach across it: a rigid model cannot hold that.
- No other preset uses a tuck or a reverse fold in its source; the research note lists ten planes that need plain folds only.
- The planes that the research note left out for want of these moves start with the waterbomb base: the Zip Dart and the Stealth Glider. Sky King needs a squash fold as well. The corpus gains the Zip Dart (`crates/paper-fold/tests/corpus/zip_dart.ron`), folded as the source does: the waterbomb base as a fold and two inside reverse folds that are partners, the side edges tucked under the diamond. The mini-wings of its last step are left out.

## The screen

The fold screen offers these moves as the choice "What the line does" of a fold line, and previews a flap that goes under paper as a dashed outline: [interface, D56 and D57](../interface/README.md#d56-a-fold-line-makes-a-fold-a-tuck-or-a-reverse-fold-from-a-list-the-engine-fills).

D43 to D45 are listed in the [docs hub](../README.md).
