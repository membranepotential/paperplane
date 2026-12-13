# Folding: the plane model

The player folds a blank sheet step by step. This page defines how the program stores the folds, which folds are legal, how the flat result becomes a 3D plane, and where physical paper behaviour enters.

This page holds the decisions and their reasons. [model.md](model.md) describes the engine as it is now, in the order the computation runs, with the mathematics, figures and the classic dart as a worked example.

Decisions on this page:

- [D5: Step-by-step folds with physical behaviour on top](#d5-step-by-step-folds-with-physical-behaviour-on-top)
- [D6: The fold program is the only stored state](#d6-the-fold-program-is-the-only-stored-state)
- [D7: Fold lines are defined by landmarks](#d7-fold-lines-are-defined-by-landmarks)
- [D8: The fold operation enforces the rules](#d8-the-fold-operation-enforces-the-rules)
- [D9: Shaping opens folds to hinge angles](#d9-shaping-opens-folds-to-hinge-angles)
- [D19: Mirrored folds are defined on the sheet](#d19-mirrored-folds-are-defined-on-the-sheet)
- [D27: What the fold screen decides for the player](#d27-what-the-fold-screen-decides-for-the-player)
- [D40: A plane that does not fold says so first](#d40-a-plane-that-does-not-fold-says-so-first)
- [D71: A fold line keeps a hundredth of a millimetre from guide lines](#d71-a-fold-line-keeps-a-hundredth-of-a-millimetre-from-guide-lines)

The moves of a program (a mirrored pair and a squash stored as one group) are a design that is not built: [moves.md](moves.md), [D130](moves.md#d130-a-program-stores-moves-and-derives-its-steps).

Tucks and reverse folds have a page of their own, [tucks-and-reverse-folds.md](tucks-and-reverse-folds.md), with [D43](tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) to [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows) and [D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers). Fold lines from two alignments (the axioms O4 to O7) have [aligned-lines.md](aligned-lines.md), with [D108](aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each). The squash fold, two steps made by one function, is on [fold-moves.md](fold-moves.md), with [D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has). Toda's Zero Fighter, folded from A5 to its last step, with the lengths read from the book's pictures and its expected flight: [zero-fighter.md](zero-fighter.md).

Related: [flight](../flight/README.md) and [rendering](../rendering/README.md) consume the `PlaneGeometry` defined here. The crate is `paper-fold`, see [architecture, D4](../architecture/README.md#d4-pure-core-and-thin-shell).
Research: [folding mathematics](../research/03-folding.md), [records](../research/01-records.md) for the preset planes, [paper](../research/04-paper.md).
Back to the [docs index](../README.md).

## D5: Step-by-step folds with physical behaviour on top

There are two ways to model folding.

**Step-by-step folds.** The player folds as printed instructions describe it: choose a straight line, fold a flap over it, press it flat, repeat. The program stores the list of steps. Every state is exact geometry.

**Free crease pattern with physical simulation.** The player draws all creases on the flat sheet. A spring simulation then folds the whole sheet at once, as Origami Simulator does.

We use step-by-step folds to decide **which shapes exist**, and physical simulation to decide **how the paper behaves** in those shapes. The reasons:

- A paper plane is folded step by step in reality. The free crease pattern is how origami designers work, not how a person folds a plane.
- Whether a free crease pattern can fold flat is an NP-complete problem ([research](../research/03-folding.md)). A sequence of flat folds is flat by construction, so the question never arises.
- Spring simulations do not know which layer lies on top of which, and they let layers pass through each other. For a plane, the layer stack is the important part: it sets the thickness and where the mass sits.

Physical simulation enters in three places. Each is a separate milestone in the [roadmap](../ROADMAP.md#milestones), so the first version works without the later ones.

| Physical effect | What the player sees | Milestone |
|---|---|---|
| **Thickness.** Layers stack at real heights. A crease through many layers is a rounded bend, and too many layers cannot be folded. | A nose of 16 layers is 1.6 mm thick. A fold through too many layers is refused. | First version |
| **Stiffness and flex.** Paper bends, and folds make it stiff. First a static check of how much the shaped plane bends, later a plane that flexes in flight, with every crease a spring ([D17](../flight/README.md#d17-structural-stiffness-in-two-steps)). | The fold screen gives no warning of a floppy plane: what the paper does shows in the throw (owner, 2026-12-13). A plane thrown too hard folds up. Later: wings bend upward in a hard throw, and a fuselage that nothing holds together gapes open. | Check: built in the flight model, not shown on the fold screen. Flex: built, behind the switch "Paper bends" |
| **Bending paper while folding.** During a fold animation the flap curves like real paper, computed with a bar-and-hinge spring mesh. | Folding looks like paper, not like rigid plates on hinges. | Later, visual only |

What we do not build: a free crease-pattern editor. We export the crease pattern of every plane as a FOLD file, so it can be opened in Origami Simulator.

## Terms

- **Sheet**: the unfolded rectangle of paper.
- **Paper coordinates**: 2D coordinates on the unfolded sheet, in metres.
- **Packet**: the flat-folded paper after some fold steps. It lies in a plane.
- **Packet coordinates**: 2D coordinates in the plane of the packet.
- **Facet**: a region of the sheet bounded by creases and sheet edges. A facet is never bent. Every facet is a convex polygon, because it results from cutting a rectangle with straight lines.
- **Flap**: a set of facets that moves together in one fold step.
- **Hinge**: a fold step whose angle is not 180°, for example a wing fold opened to 90°.

## D6: The fold program is the only stored state

One value is the source of truth: the **fold program**. Everything else is computed from it.

```rust
/// Everything the player decided. Saved to disk as a file.
pub struct FoldProgram {
    pub paper: Paper,
    pub steps: Vec<Step>,
    pub shape: Shape,
    pub mirror: MirrorLine,    // D19; not written to the file while it is the long centre line
}

pub struct Paper {
    pub size: SheetSize,       // width and height in metres
    pub grammage: Grammage,    // kg/m²
    pub thickness: Thickness,  // metres
}

pub enum Step {
    /// Fold and unfold again. Leaves a guide line, changes nothing else.
    Crease(LineSpec),
    /// Fold a flap by 180° and press it flat, on top of all paper or under it.
    Fold { line: LineSpec, direction: Direction, flaps: FlapChoice },
    /// Fold a flap by 180° into a pocket, right on or under the paper it hangs on (D43).
    Tuck { line: LineSpec, direction: Direction, flaps: FlapChoice },
    /// Reverse the tip of a flap that is folded onto itself (D44). `spine` names by a
    /// point of the paper where the tip opens, where it can open at more than one place (D110).
    Reverse { line: LineSpec, way: ReverseWay, flaps: FlapChoice, spine: Option<PaperPoint> },
}

pub enum Direction { Valley, Mountain }
pub enum ReverseWay { Inside, Outside }
```

The pipeline turns the program into a plane in three pure functions. Each returns a type that can only hold valid results:

```text
FoldProgram ──fold()──▶ Packet ──shape()──▶ PlaneGeometry ──▶ flight, rendering
                 │                  │
              FoldError         ShapeError
```

Undo removes the last step and runs the pipeline again. No undo stack exists.

**A program read back from its file is the same program.** (Added 2026-12-10.) `Angle` stores degrees, the unit of the file, so every angle reads back exactly. It stored radians before, and an angle such as 12° came back as 12.000000000000002°: three presets and about one random program in seven differed from themselves after a save. Tests: every preset, any angle, and the random programs of the fuzz test.

**Numbers are checked at the boundary.** (Added 2026-12-09: a file with a sheet of width 0 made the program stop with a panic.) A fold program comes from a file or from the fold screen, so every number in it can be wrong. No function of the fold engine panics on any input; a wrong number gives an error that says what is wrong.

| Where | What is checked | Error |
|---|---|---|
| `parse_program` (reading a file) | The whole program, before anything is folded: the paper is in range; every point of the paper lies on the sheet; every free point and every angle is a finite number; at most 1000 steps, hinges and bends. | `ParseError::Syntax` for a text that is no fold program, `ParseError::Invalid(ProgramError)` for a number out of range |
| `Packet::unfolded` and `fold` | The paper. | `PaperError` |
| `resolve_line` (every fold step, crease step, bend and the orientation axis) | The numbers of the line construction. | `FoldError::LineUndefined` |
| `shape` | Hinge and bend angles lie between 0° and 180°. | `HingeAngleOutOfRange`, `BendAngleOutOfRange` |

The paper must fit real paper. The fixed tolerances of the engine (a nanometre for lengths) assume sheets of this size:

| Property | Allowed |
|---|---|
| Each side of the sheet | 20 mm to 2 m |
| Paper weight | 10 to 2000 g/m² |
| Thickness | 0.01 to 5 mm |
| Point of a `Free` line | at most 10 km from the origin of the packet |

## D7: Fold lines are defined by landmarks

Instructions say "fold the corner to the centre line", not "fold along the line through (0.031, 0.112)". A `LineSpec` stores the construction, not the coordinates:

```rust
/// A point on the unfolded sheet, in paper coordinates.
pub struct PaperPoint(pub DVec2);

pub enum LineSpec {
    Through(PaperPoint, PaperPoint),                    // the line through two points
    PointOnto { moving: PaperPoint, target: PaperPoint }, // the fold that puts one point on another
    EdgeOnto { moving: (PaperPoint, PaperPoint), target: (PaperPoint, PaperPoint) },
    Free { point: DVec2, direction: Angle },            // drawn freely, in packet coordinates
    Aligned { pair: Alignments, lands: PaperPoint },    // two alignments, the line that lands nearest (D108)
}
```

- A landmark is a **point on the paper**, not a position on the packet. "The top left corner of the sheet" stays the same point however the paper was folded before. The packet knows where each paper point currently lies.
- Every construction yields a directed line. The paper on its **left** is the part that moves. `PointOnto` and `EdgeOnto` orient the line so that the `moving` point or edge is on the left.
- `EdgeOnto` chooses its line by geometry (changed 2026-12-09: the first version chose by the order of the two `moving` points, so the same edge written the other way round folded elsewhere or not at all). Two edges whose lines cross can be laid on each other along two lines, the two bisectors of the crossing. One lays the moving edge on the part of the target line where the target edge lies, the other on the far side of the crossing. `EdgeOnto` takes the first. It compares the middles of the two edges, so the order of the points of an edge does not matter. An edge whose middle lies on the crossing fits both ways and is refused as `LineUndefined`. Parallel edges fold along the line halfway between them. (Fixed 2026-12-09: the line of two edges that are almost parallel started at their crossing, which can lie thousands of kilometres away. A mirror across a line that starts there is exact to a few nanometres only, more than the tolerance for lengths, so the two sides of a crease drifted apart and a later fold of a whole flap was refused as `WouldTear`. The line now starts next to the moving edge. A fuzz run of 394,000 folds had 15 such refusals and has none after the fix.)
- **The finest detail is a hundredth of a millimetre**, a tenth of the thickness of copy paper. (Added 2026-12-09: the fuzz test found programs whose folds left pieces a few micrometres wide. Such pieces are smaller than the tolerances of the geometry code, a nanometre for lengths and a square micrometre for areas. They vanished in a cut or their edges passed for one line, and the packet came out with torn creases.) Two rules keep every piece larger:
  - A point of a construction that lies closer than this to a corner of a facet means the corner. A coordinate written with five decimals lies some micrometres beside the corner it names.
  - A line that passes a corner closer than this, without going through it, is moved onto the corner: through the two outermost corners on or near the line. A fold "point onto point" needs this on real paper sizes. The sides of A4 are in the ratio √2 only up to a millimetre, so corners that meet on an exact sheet lie some micrometres apart: in the Heavy-Nosed Plane, the fold of the point to the bottom edge passes the corners of two flaps at 7.6 µm. If the moved line still passes a corner too closely, the step is refused as `Sliver`, see [D8](#d8-the-fold-operation-enforces-the-rules).
  - **The moved line stays within a hundredth of a millimetre of the constructed line, over the whole packet.** (Added 2026-12-09: the first rule had no such limit. Two corners of different layers that lie 20 µm apart turned a line through one of them by 20°, onto the line through both, and a fold "point onto point" then put its point 49 mm beside the target.) The distance is measured as half the distance between the two places where the two folds put a point of the packet. For a point on the line that is the distance between the lines; for a point beside the line the turn of the line counts as well. A moved line that strays farther is refused as `Sliver`. So every fold puts every point of the paper within 0.02 mm of the place its construction asks for, and the moving point of a fold "point onto point" lands within 0.02 mm of its target. The fuzz test checks both.
  - **Only paper that the fold moves counts.** (Added 2026-12-09: the first version looked at every layer that the line crosses, before it knew which flaps move. A corner of a layer at the bottom of the packet could so move the fold line of the top flap, or refuse the fold.) A fold creases the facets that it moves in part, and nothing else: a layer that stays where it is, stays whole. So the line is moved onto the near corners of the facets that the fold moves, and the sliver rule of [D8](#d8-the-fold-operation-enforces-the-rules) tests these facets only. A crease step marks every layer that its line crosses, so there all layers count.
  - **The flaps are numbered on a line that does not depend on the choice.** The flaps that a line offers must be known before the player picks some of them. They are found on the constructed line moved onto the near corners of all layers, if one line within the limit serves them all, and on the constructed line itself otherwise. In the first case that line is also the fold line, whichever flaps move: it differs from the constructed line by less than anyone could tell, and it is the same for every choice. In the second case the fold line is the constructed line moved onto the near corners of the chosen paper alone. The flaps on that line must be the same paper as the flaps that were chosen; if they are not, the step is refused as `Sliver`.
- These constructions are the first [Huzita–Justin axioms](../research/03-folding.md). The preset planes use them, and the snapping in the fold screen uses the same code.
- `Aligned` gives the other axioms, O4 to O7: a line fixed by two alignments such as "through this point, with that corner on that edge". Of its lines on the packet the step takes the one whose moving feature lands nearest to `lands`. See [lines from two alignments](aligned-lines.md) ([D108](aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)). The fold screen makes it with the tool "Align" ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments)).
- **The landmarks** that the fold screen offers are (`Packet::landmarks`, each with its kind and its place on the packet): the corners of the sheet, the ends of creases and guide lines on the sheet's edge, the points where creases meet or cross, and (added 2026-12-09) the **middles** between two neighbours of these along the sheet's edge or along a crease. A middle adds no new construction: the fold "point onto point" of the two neighbours creases through it. It saves the player that step, as a pinch mark does on real paper.

## The packet

```rust
pub struct Packet {
    paper: Paper,
    facets: Vec<Facet>,       // ordered bottom to top
    steps: Vec<StepRecord>,   // one per step applied: its guide lines, or its crease and kind of move
}

pub struct Facet {
    pub outline: ConvexPolygon,   // in paper coordinates
    pub placement: Isometry2,     // paper coordinates → packet coordinates
    pub moved_by: Vec<usize>,     // the fold steps that moved this paper, oldest first
}
```

- The `placement` is a rotation, an optional mirror, and a shift. If it contains a mirror, the facet lies face down.
- The order of `facets` is the layer order. If two facets overlap, the later one lies on top.
- Two facets are **connected** if they share an edge on the sheet. This is computed from the outlines, not stored.
- The **crease pattern** (the landmarks, the creases with their kind, the FOLD export) is computed from the facets and the guide lines on every query and never stored, as [D6](#d6-the-fold-program-is-the-only-stored-state) demands. (Changed 2026-12-09: the first version compared every corner with every other one and every edge with every corner. A legal program of 160 crease steps, a grid of 6,724 landmarks, took 1.3 s per query, and the time grew with the third power of the number of crease steps.) The corners are now sorted into the cells of a grid over the sheet, about one per cell, and looked up in the cells around a place. A facet is divided by its guide lines by halving: along the middle guide first, then each half along the guides that cross it. The cost so grows about in step with the number of landmarks: 36 ms for that grid, 170 ms for four times as many, in a release build. (These times are from before the middles became landmarks. With them that grid has 20,008 landmarks, and the query for landmarks and creases takes 95 ms.) A preset takes 0.03 to 0.4 ms, a packet of 1,200 facets about 10 ms. The pattern is the same for every query on one packet, so the fold screen asks once per step, not on every move of the pointer. A test in `tests/timing.rs` fails if the growth comes back.

A single global order is enough. A fold step puts the moved flap on top of everything (valley) or below everything (mountain). A tuck or a reverse fold puts its paper in between, at a place that one rule computes from the order before ([how the layer order is built](tucks-and-reverse-folds.md#how-the-layer-order-is-built)); the order of two facets that do not lie on each other means nothing physical, so any place among them is right.

## D8: The fold operation enforces the rules

A fold step is one pure function. It either returns a new, valid packet or an error that says why the fold is impossible. An invalid packet cannot be built.

Input: a packet, a line in packet coordinates, a direction, and a flap choice.

1. **Cut.** Every facet that the line crosses is split into two facets. The cut edge is a new crease.
2. **Find the flaps.** Take all facets on the moving side of the line. Group them into sets that are connected without crossing the line. Each set is one flap. Example: after folding a sheet in half, a line parallel to the centre fold has two flaps on its outer side, one per layer. These become the two wings.
3. **Choose.** The player picks which flaps move: `FlapChoice::All`, the default, or `FlapChoice::Only` with a list of flap numbers. Flaps are numbered from the top of the packet down, so flap 0 is the one the player sees. The numbers depend on the packet: the upper wing of one plane is flap 0, on another plane it is flaps 0 and 1, because an earlier fold cut a layer loose.
4. **Check.** See the rules below.
5. **Move.** Mirror the placement of every moved facet across the line. Reverse their order. Put them on top (valley) or at the bottom (mountain).

### The rules: what makes a fold legal

| Rule | Meaning | Error |
|---|---|---|
| The line must be defined. | Two points of the construction coincide or lie off the sheet, the two edges of an `EdgeOnto` lie on one line, or a number is out of range. | `LineUndefined` |
| A line of two alignments must exist here. | `Aligned` only: its features are not parallel or on each other in the packet, and one of its lines lands within 1 mm of the stored landing, nearer than any other ([D108](aligned-lines.md#what-is-refused)). | `Unaligned` |
| The fold must move some paper and leave some. | A line with no paper on its moving side folds nothing. A fold that moves all the paper only turns the packet over. Paper on the other side of the line is not required: a flap that lies folded along the line can be folded back along it. | `LineMissesPaper` |
| The fold must not cut off a sliver. | Both parts of a facet that the fold cuts must be a hundredth of a millimetre wide, and no new corner may lie closer than that to an old one. The same holds for the faces of the crease pattern, which guide lines divide ([D71](#d71-a-fold-line-keeps-a-hundredth-of-a-millimetre-from-guide-lines)): a line a hair beside a guide line is `NearGuide`. Layers that the fold does not move are not cut and do not count. See [D7](#d7-fold-lines-are-defined-by-landmarks) for the reason and for the lines that are moved onto a corner instead. | `Sliver` |
| The chosen flaps must exist. | A flap number beyond the flaps on the moving side, or an empty list of flaps. | `NoSuchFlap { index }`, `NoFlapChosen` |
| The flap must be free. | Every connection between a moved facet and a facet that stays must lie on the fold line. Otherwise the paper would tear. Step 2 guarantees this for whole flaps, and every kind of step moves whole flaps; the rule guards the move against a set of facets that is not made of whole flaps. | `WouldTear` |
| The flap must not be blocked. | For a valley fold, no facet that stays may lie on top of a moved facet. For a mountain fold, none may lie below. | `Blocked { by }` |
| The packet must not have too many facets. | A fold or a bend that would cut the paper into more than 2,000 facets (`Packet::MAX_FACETS`) is refused. See [running times and limits](#running-times-and-limits). | `TooManyFacets { facets }` |
| The fold must not be too thick. | A flap of `k` layers bends around a radius of about `k · thickness`. `k` is the largest number of moving layers that lie on each other along the line. The fold is refused if no corner of the flap lies at least 3 radii from the line. The factor 3 is an estimate, see [open points](#open-points). | `TooThick { layers }` |
| No paper may pass through paper. | Tucks and reverse folds only: their paper lands inside the packet, so the engine checks the new layer order with the conditions of a flat folding ([D43](tucks-and-reverse-folds.md#the-rule-against-paper-through-paper)). A plain fold lands outside and needs no such check. | `PassesThrough { by, at }` |
| A reverse fold needs a tip that opens at one place between its layers. | Reverse folds only: the tip opens like a book, the paper below that place turning one way and the paper above it the other, joined only by folds on one straight line that runs to the line (the spine). The rule reads the paper as it lies, not the order of the steps. Where the paper leaves several places, the step names one by a point of the paper on its spine (`spine`); without a name it folds only if the places that fold give the same paper ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)). | `NoSpine { at, why, candidates }`; `why` is `NoFold`, `Several`, `HeldShut`, `LooseLayer` or `SideNotHeld` |

Kawasaki's and Maekawa's theorems are not rules. Every packet satisfies them by construction. They are test oracles instead, see [the fuzz test](#the-fuzz-test).

### What step-by-step folds cannot do (yet)

(Rewritten 2026-12-10.) The engine folds three kinds of move: the fold, the tuck and the reverse fold. The fold screen reaches the other two, and the squash fold, from its button "Other folds" ([D89](../interface/README.md#d89-tucks-and-reverse-folds-are-reached-from-a-button-that-is-always-there), [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)). Some moves of origami stay out.

**What the engine can do.** Each move mirrors the paper it moves across the line, as a fold does. The moves differ in where that paper lands in the layers.

| Move | What it does | Used for | Decision |
|---|---|---|---|
| Fold (`Step::Fold`) | The flap lands on top of all paper (valley) or under it (mountain). | Almost every step of a paper plane | [D8](#d8-the-fold-operation-enforces-the-rules) |
| Tuck (`Step::Tuck`) | The flap lands right on the paper it hangs on (valley) or right under it (mountain): into the pocket between that paper and the layers on it. | Edges tucked under a layer, as in the Zip Dart | [D43](tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on) |
| Reverse fold (`Step::Reverse`) | The two layers of a flap folded onto itself turn opposite ways: the tip goes between the layers (`Inside`) or around them (`Outside`). | Tail fins, noses, the waterbomb base | [D44](tucks-and-reverse-folds.md#d44-a-reverse-fold-turns-the-two-halves-of-a-flap-opposite-ways) |

Mirrored folds, symmetry and shaping treat the new moves as [D45](tucks-and-reverse-folds.md#d45-tucks-and-reverse-folds-pair-and-open-like-folds-where-paper-allows) says: a tuck pairs with a tuck and opens like a fold; a reverse fold pairs with a reverse fold of the same way and never opens. The corpus has one plane that needs both moves, the Zip Dart (`crates/paper-fold/tests/corpus/zip_dart.ron`). [model.md](model.md) explains the mathematics of all three.

**What the fold screen does with the newer moves** (since 2026-12-12). The tool "Align" makes the lines from two alignments ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D108](aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)); "Squash" is a move of the list ([D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which), [D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)); and a tip that opens at more than one place asks which ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers), [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)). What the player loses with a squash stored as two steps is listed under "Limits" of [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which).

**What stays out.**

| Move | Why | Where it is argued |
|---|---|---|
| Reverse fold that opens a tip at two places at once, each with its own two sides | One step turns two sides. A tip with several places to open is reversed at the one that the step names ([D110](tucks-and-reverse-folds.md#d110-the-tip-of-a-reverse-fold-opens-at-one-place-between-its-layers)); the player reverses the others in further steps. | [What stays out](tucks-and-reverse-folds.md#what-stays-out) |
| Reverse fold opened partly, or a keel opened with a reverse fold in it | Four creases meet at the tip and move together; one hinge angle per step cannot say that. | [D45, shaping](tucks-and-reverse-folds.md#shaping-d9) |
| Open sink | A sink turns paper through itself. It stays out. The squash fold is built, as two steps that the engine makes from the hinge ([D109](fold-moves.md#d109-the-squash-fold-is-two-steps-that-the-engine-has)). | [What stays out](tucks-and-reverse-folds.md#what-stays-out) |
| Crimp as one step | A crimp is two reverse folds and can be made as two steps. | [What stays out](tucks-and-reverse-folds.md#what-stays-out) |
| Tuck into a pocket that does not open onto the flap's own paper | No plane of the research needs it. | [What stays out](tucks-and-reverse-folds.md#what-stays-out) |
| Tape | Left out (decided 2026-12-09). Its main job is to hold layers together, which only matters once crease springs exist. | this page |

## D9: Shaping opens folds to hinge angles

A flat packet does not fly. In the last stage the player opens some folds to an angle and bends edges:

```rust
pub struct Shape {
    pub hinges: Vec<HingeAngle>,   // fold step id + angle between 0° and 180°
    pub bends: Vec<Bend>,          // small bends, e.g. trailing edge up by 8°
    pub orientation: Orientation,  // where the nose is and which way is up
}

pub struct Bend {
    pub line: LineSpec,
    pub direction: Direction,
    pub angle: Angle,       // 0° is not bent
    pub flaps: FlapChoice,  // which flaps on the left of the line bend
}

pub struct Orientation {
    pub axis: LineSpec,  // on the flat packet, from the tail toward the nose
    pub up: Up,          // TowardViewer, AwayFromViewer, LeftOfAxis, RightOfAxis, Turned { pitch, roll }
}
```

- A **hinge angle** opens an existing fold step. Opening both wing folds to 90° gives the usual T shape. Opening them a little further gives dihedral.
- A **bend** is a new line with a small angle that was never pressed flat. The most important one is the upward bend of the trailing edge, which acts as an elevator and is the main trim control of a paper plane. A bend chooses its flaps like a fold step. Its direction refers to the flat packet: a valley bend lifts the flap toward the viewer. The two wings of a plane with a keel open in opposite directions, so an elevator needs one bend per wing, each with its own flap.
- The **orientation** places the plane in the frame that flight and rendering use: `+x` to the nose, `+y` up, `+z` to the right wing. The packet alone does not say where the nose is. The axis is a line on the flat packet; the point it is built from becomes the origin. `Up` names the side that faces up: the side of the packet toward the viewer or away from it, for planes whose wings stay in the plane of the packet, or the left or right of the axis, for planes with a keel, whose wings open out of the packet. `Up::Turned { pitch, roll }` names any other direction; the fold screen finds it for a plane whose halves mirror across no plane of the packet ([D27](#d27-what-the-fold-screen-decides-for-the-player)).

**Which folds can be opened?** (Changed 2026-12-09: the first rule refused every fold that a later fold had moved, also when the later fold left its crease whole. The rule now looks at the crease itself.) The crease of a fold step is every edge on the sheet where paper that the step moved meets paper that it did not move. Later folds carry these edges along. The fold can be opened if, on the finished packet:

| Condition | If it fails | Error |
|---|---|---|
| All edges of the crease lie on one line. | A later fold crossed the crease and bent it. | `Locked { step }` |
| At every edge, the flap lies on the paper it hangs on, not beside it. | A later fold along the same line folded the flap back. There is no fold left to open. | `LaidFlat { step }` |
| At every edge, the flap lies on the same side of the line and is folded the same way (onto the paper it hangs on, or under it). | A later fold folded the crease onto itself. | `Locked { step }` |
| No crease inside the flap is folded into a crease of the remaining paper, or around one. | A later fold went through the flap and the paper under it together. Like a sheet in a folder, the inner paper cannot leave the outer fold. | `Locked { step }` |
| Of two opened folds, one flap lies inside the other, or they share no paper. | Each fold would turn a part of the other's flap. | `Locked { step }` with the earlier step |

Example: after "fold in half, fold wing 1, fold wing 2", all three can be opened. If the nose is folded over after the fold in half, through both layers, the centre fold is locked. A corner that is folded first and then carried along by the fold in half still opens.

**A fold opened flat is unfolded first.** (Added 2026-12-09: the first rule judged every crease on the packet as folded. A strip folded up, then the sheet folded in half across it, then the fold in half opened flat and the strip stood up, is a shape a hand makes in seconds. It was refused as `Locked`, because in the folded packet the fold in half lays the two halves of the strip's crease on each other.) A crease is locked by a later fold only while that fold is closed. So a hinge at exactly 0° is not a joint. Its flap is unfolded on the flat packet before anything else is judged: the flap is mirrored across its crease, loses the step from the list of steps that moved it, and comes to lie on the paper beside the crease if it was folded on top, or under that paper if it was folded underneath. Several such folds are unfolded latest first, as a hand does it. All other folds and the bends then open on the packet as it lies after that.

- The fold must be free to open by the rules of the table, judged at the moment it is unfolded. A fold that an earlier, still closed fold holds shut stays `Locked`.
- No paper that stays may lie on the flap, the same rule as for a fold step that folds the flap the other way: `Collides { step }`.
- Only the angle of exactly 0° unfolds. A fold opened to 1° still bends every crease that crosses it, so those creases stay locked. That jump is in the paper too.
- A bend is cut on the packet as folded, where its line and its flaps are defined, and then goes with its paper: its line is carried along, and a bend on paper that was turned over bends the other way, seen from above. A bend line that runs across the crease of an unfolded fold is refused as `BendCrosses`.
- The layer heights are those of the packet after unfolding. A sheet that is unfolded completely lies in one plane.

A bend follows the last two rules too. A bend whose flap is folded into the remaining paper is refused as `BendCollides`, and a bend that would turn a part of an opened flap or of another bend's flap as `BendCrosses`.

**Geometry.** Each facet gets a 3D pose: start from its packet placement and [layer height](#thickness), then turn each opened flap and each bend about its line. A flap inside another flap turns first, then both turn together. The flap of a fold turns about the face of the paper it hangs on: a flap that opens toward the viewer about the upper face, a flap that opens away about the lower face. Where the flap hangs on several facets at different heights, the axis takes the outermost height, so the flap never starts inside the paper it hangs on. Facets that turn together keep their heights from the flat packet, so the geometry changes smoothly as an angle leaves 180°.

**No paper through paper.** (Added 2026-12-09: the first check looked at hinges only and compared outlines on the flat packet, so it let bends pass through other layers and refused flaps that end up apart.) One check covers hinges and bends. It looks at the finished shape, not at the way there:

- **Paper on the crease.** Paper that lies on a flap right at its crease, on the side the flap turns to, is in the way at every angle. It only gets out of the way if a fold of its own turned it away from there.
- **Everywhere else.** The middle surfaces of two layers that lie on each other are one paper thickness apart. Two pieces of paper collide if their middle surfaces come closer than half a thickness. Paper within two thicknesses of the edge of its facet is left out of this comparison, because the model is not exact there: a crease is a sharp line with one axis, on real paper it is a rounded strip.

The error names the fold or bend that has to give way: `Collides { step }` or `BendCollides { bend }`.

Three consequences:

- A flap may end up next to paper that lay on it while flat. Example: a strip folded up, then the top folded down onto the strip's far end. The strip can stand at 90° while the top stays down. A player gets there by lifting the top for a moment.
- A flap that is opened flat onto paper that has since been folded into its old place is refused. The model does not restack layers.
- Slivers narrower than four paper thicknesses are not checked against each other.

The result is the boundary type that flight and rendering consume:

```rust
pub struct PlaneGeometry { paper: Paper, panels: Vec<Panel> }

/// One flat piece of one layer of paper, placed in space.
pub struct Panel {
    outline: Vec<DVec3>,       // corners in the plane frame, metres
    paper_points: Vec<DVec2>,  // the same corners on the unfolded sheet
    normal: DVec3,             // layers stack in this direction
    stack_rank: u32,           // length of the longest pile of facets below it in the flat packet
}
```

`Panel::new` checks that the corners are planar and convex, and that every edge is as long in space as on the paper, because paper does not stretch. Two things are derived instead of stored: which side of the paper faces up (from the turning direction of `paper_points`), and whether an edge is a crease or part of the sheet's boundary (from where its paper points lie).

The code is in `crates/paper-fold/src/geometry.rs`. Three hand-made planes in `fixtures.rs` (a flat sheet, a small wing with a weighted leading edge, and the classic dart) let flight and rendering be developed before folding exists.

## D19: Mirrored folds are defined on the sheet

A paper plane has two equal halves. The player folds one side and the engine adds the other (the switch "Mirror" of the [interface](../interface/README.md)). The engine defines this on the unfolded sheet, not on the screen:

- **The mirror line** is a line on the paper and part of the fold program (`FoldProgram::mirror`). A file without it has the long centre line of the sheet, so every older file reads as before; the default is not written to a file. The player can set it to any crease (`MirrorLine::Through`).
- **The partner of a fold** is the fold whose crease on the paper is the mirror image of the first fold's crease. `partner(packet, mirror, step)` gives it as a step for the packet after the first fold. How it looks on the packet depends on how the paper lies:
  - While the paper lies open across the mirror line, the packet has the mirror line as an axis of symmetry. The partner folds along the mirrored line in the same direction.
  - While the paper is folded in half along the mirror line, the two halves lie on each other. The partner folds along the same line, through the flaps of the other half, in the opposite direction.
  - Both cases are one rule in the code. The packet maps onto itself when the sheet is mirrored (`packet_symmetry`): by a reflection in the first case, by the identity in the second. The partner's line is the image of the fold line under that map. Its flaps are those that hold the mirror image of the paper that the first fold moves.
  - **Whether the packet is symmetric is judged on the sheet**, by the creases of its folds, which the packet keeps as they were made. The rule is the one of `symmetry` below, so a packet is symmetric exactly when the program that folded it is. (Changed 2026-12-10. The engine compared the facets on the packet before, to 0.01 mm. A fold line moved onto a corner ([D7](#d7-fold-lines-are-defined-by-landmarks)) can leave the two halves of a pair 0.011 mm apart on the packet while their creases on the sheet are mirror images within 0.01 mm: the partner's line passed 7 µm beside the end of the first crease and was moved onto it. `symmetry` called the program symmetric, and `fold_pair` refused every further fold as `PacketNotSymmetric`, so "Mirror" stopped working after a fold that looked fine. Making the two folds of a pair snap alike is not possible: the program stores the partner as a construction, and `fold` moves its line onto that corner whenever it is folded; without the move the two creases would cut a sliver. The difference stays within the 0.02 mm to which a fold puts the paper where its construction asks.)
- **A fold without a partner** is refused with a `NoPartner` that says why. Two reasons mean that the fold is symmetric alone and is made once: its crease runs along the mirror line (`OnMirrorLine`), or its crease is its own mirror image (`OwnMirrorImage`: a fold across the mirror line at a right angle, or a fold through both halves of a sheet that is folded in half).
  - One rule decides "symmetric alone", on the sheet, and both `fold_pair` and `symmetry` ask it, so they cannot disagree (changed 2026-12-10, after a review: the search for a partner judged the line on the packet instead, and folded alone a fold along the mirror line of the packet that creased one flap only). The crease must cover its own mirror image within 0.01 mm.
  - Example: both top corners of A4 folded down past the centre line, then the tip of the upper flap folded back along the centre line. On the packet that line is the mirror line; on the sheet the crease lies on one flap. Its partner folds back the tip of the other flap, which lies under the first and is blocked, so `fold_pair` refuses with `PairError::Partner { error: Blocked, .. }`. A bend there has a partner: it bends the tip of the other flap.
- **The partner is checked against the sheet.** Its line is the mirrored construction, read on the packet after the first fold. If the first fold moved a point of that construction (a flap that reaches over the mirror line onto the other half), the line lies elsewhere. The engine compares the crease that the partner would make with the mirror image of the first crease. If they differ, it tries the line through the mirror image of the crease, made either way, and refuses as `NotAMirrorImage` only if no such fold makes it ([the cases for aligned lines](aligned-lines.md)). The pair is checked once more after both folds, for a tip whose crease the search cannot foresee.
- **A pair is one operation.** `fold_pair` makes both folds or neither. Its error says which fold failed: `PairError::First` or `PairError::Partner`, with the partner step and its `FoldError`.
- **Bends have partners as folds do**: `partner_bend`.
- **A program is symmetric** (`symmetry(program)`) if every fold has a partner or is its own mirror image, the shape opens the two folds of a pair to the same angle, and every bend has a partner with the same angle. The answer lists the pairs, which the shape step uses to link two hinges to one angle, and names the first step, pair of hinges or bend that breaks the symmetry.
  - Two folds are partners if their creases cover mirrored stretches of the sheet and are folded the same way as seen on the front of the sheet. This holds in both cases above: on a sheet folded in half the two halves face opposite ways, and the partner is folded the opposite way.
  - A crease that is its own mirror image is not asked for its direction. A fold through both halves of a sheet folded in half gives a valley on one half and a mountain on the other, and the two halves still lie on each other.
  - Guide lines (crease steps) and the axis of the plane are not judged.

Why on the sheet: a definition on the packet ("the fold mirrored on the screen") has no answer once the paper is folded in half, where both wings of a dart are folded along the same line of the packet. On the sheet the two wing creases are mirror images at every stage.

All eight presets are reported symmetric, and each gives the same packet when only the first fold of every pair is given to `fold_pair`. The two bends of the classic dart are a pair. Tests: `crates/paper-fold/tests/mirroring.rs`.

## What the fold screen asks

The fold screen lets the player drag fold lines freely. It asks the engine when the line changes, so each of these is one call that folds nothing permanently. (Changed 2026-12-10: the screen asked in every frame. It now keeps the answers per packet shown and per line, see `fold_stage/sight.rs`. `paper_fold::probe::calls()` counts these calls, and a test of the screen checks that a frame in which nothing changed makes none.)

| Question | Call | Answer |
|---|---|---|
| Where can the line snap? | `Packet::landmarks()` | Points on the paper with their kind and their place on the packet |
| What does a click hit? | `Packet::layers_at(point, ViewFrom)` | The layers at a point of the packet, the nearest first, each with its facet, the point on the sheet and the side of the paper that shows |
| Which line does this construction give? | `resolve_line(packet, line)` | The line as constructed, the line that a crease step uses, and the corners it was moved onto |
| What would this step do? | `preview_step(packet, step)` | The line, the flaps to choose from, the pieces of paper that move (outline on the sheet, place before and after), and the packet after the step |
| Why not? | the `FoldError` of the same call | A `Location` where the rule is broken |
| And mirrored? | `fold_pair`, `partner` | See [D19](#d19-mirrored-folds-are-defined-on-the-sheet) |
| Where is the paper thickest? | `Packet::thickest_place()` | The most layers that lie on each other at one place, and a place where they do |

- **One way to say "here".** A `Location` is a facet of the packet and a `Mark` (a point or a segment) on the sheet. `Location::on_packet` gives the same place on the packet. A refused fold names: the corner or edge of the sliver, and the nearest line that the step could take in its place (the same line moved, without turning, onto the corner or past the narrow piece), if that line cuts off no sliver; the edge where the paper would tear and the facet that holds it; a point of the flap under the facet that blocks it; the stretch of the line where too many layers lie. A refused shape names the fold that locks a fold (`Locked { step, by }`) and a place on the paper that an opened flap runs into.
- **Steps keep their positions as names.** (Decided 2026-12-09.) The hinges of the shape name a fold by the position of its step. The fold screen inserts, removes and replaces steps, so the positions change. `FoldProgram::insert_step`, `remove_step`, `replace_step` and `truncate_steps` move the hinges with their folds and return the hinges whose fold is gone. Stable identifiers per step would do the same job, at the price of a new field in every step of every file, and a file that a person writes would need made-up numbers. The hinges are the only references to steps; bends and the axis are constructions on the paper. So the file stays a plain list.

Tests: `crates/paper-fold/tests/fold_screen.rs`.

## D27: What the fold screen decides for the player

(Decided 2026-12-10, after the review of the fold screen.) A fold program says more than a player gives with the pointer: where the nose is, which fold stands open, which of several layers a point means. The fold screen fills these in. Each rule is one pure function in `crates/paper-app/src/fold_stage/`, and none depends on the order in which the player did things.

**Where the nose is and which way is up** (`orient.rs`). The first version read both from the plane as it stood when the first slider moved, so the same plane came out upright or on its side, depending on the order of the sliders. Now the screen finds them from the folds, the mirror line and the angles of the opened folds, without the bends:

1. The mirror line cuts the paper in two halves. The plane of symmetry stands across the line from the middle of one half to the middle of the other. If the halves lie pressed on each other, it is the plane of the flat packet.
2. Up lies in the plane of symmetry, across the wing area, and points from the centre of mass to the middle of that area: the wings are above the keel.
3. The nose lies in the plane of symmetry, square to up, at the end where the paper is thick. Paper planes are folded thick in front.

A plane without a keel and a flat sheet get the nose along the mirror line and up toward the viewer. The engine stores the result as `Up::Turned { pitch, roll }` beside the four named values. All eight presets get the orientation they were written with, and a dart folded by hand stands upright in every order of its sliders.

(Changed 2026-12-10, after review R9.) A slider that changes nothing changes nothing in the program: a slider set to the angle it has, or moved away and back, leaves every preset and corpus plane as it was, so the plane is not marked as changed. The screen sets the one hinge in place (a hinge at 180° leaves the list) and keeps the stored axis and up while the nose and up they give lie within 0.1° of the ones it finds; only beyond that does it store what it found, and where what it found lies within 0.1° of the axis or up the plane started with, it stores those as they were written (changed 2026-12-12, weakness row 25: the keel of the Nakamura Lock and of Suzanne, opened by 10°, turns the nose found by more than 0.1°, and moving it away and back stored the axis as `Free`). So the way the axis is written can depend on the order of the sliders; where the nose points does not. Limit: a plane whose written axis lies more than 0.1° from the nose the screen finds keeps the found axis once a slider that turns the nose has moved, also when that slider is set back: its nose turns by more than 0.1° and the plane shows as changed.

**The first shape** (`settle.rs`). A plane that has no fold open gets one when it is shaped first: every mirrored pair of folds that was made while the two halves lay on each other opens to 90°, where the engine allows it. These are the wings. The fold along the mirror line (the keel) and all other folds stay shut.

**What an edit of the steps drops** (`settle::edited`). The shape names folds by their step and bends by a line and flaps of the finished packet. When a step is inserted, deleted, turned or folded anew at an earlier place, these names can come to mean other paper. One function decides what stays:

- The angle of an opened fold stays if a step still folds the same paper, and goes to that step. The paper of a fold is the set of pieces of the sheet it moves.
- A single fold keeps its angle if the step it moved to moves the same paper. A fold after a deleted or turned step is folded anew and may move other paper; then its angle goes.
- A pair of mirrored folds keeps its angles if both of its folds find their paper, each at its own new step or at the step of its partner. The two folds of a later pair trade their paper when the fold that folds the plane in half is turned; each angle goes with its paper, so a pair shaped apart stays apart the right way round. If only one fold of a pair finds its paper, both angles go.
- A turned fold moves the same paper to the other side, so it keeps its angle by the same rule.
- A bend stays if it bends the same paper of the finished packet as before. A bend goes together with its mirror image.
- What the engine then still refuses goes too, a fold together with its mirror image.
- A plane left with no fold open gets its first shape again, and the nose and upper side are found again.
- A program that no longer folds to its end keeps the angles of the folds before the step that fails, and no bends.

`settle::Edited::renumbered` says, for each old step, which step moves its paper after the edit. Everything else the screen keeps under a step number moves the same way: the pairs shaped apart ("Both sides alike" off, `steps::Apart`). The history stores them with the program, so undo brings back both together.

(Changed 2026-12-10, after the second review.) The first version kept an angle only at the same step number with the same paper, so turning the fold that folds the Front Four in half set its wings back to 90° and said "Removed 4 angles". The hint line now counts what the player sees in the Shape step, after the first shape and the refusals of the engine: a slider of a fold or of a pair whose angle is gone or changed, and a bend or pair of bends. An angle that comes back as it was is not counted, and nothing changed says nothing: "Removed 1 angle and 1 bend: the paper changed. Shape it again." The message ends with the next change of the player: a step, the shape, a bend, the mirror line, undo or redo (`FoldState::changed` is the one place). A test runs every edit on every preset and asks the engine to shape the result.

**Turning a fold of a mirrored pair** ("Make it a mountain fold") makes the pair again through `fold_pair`. The button shows only where the program still folds afterwards.

**Walking through the steps** (arrow keys, Previous, Next) shows the paper after another row of the step list. (Changed 2026-12-12, [request 159](../REQUESTS.md#r159): a walk went one step of the program, so the two folds of a mirrored pair took two presses.) One press shows or takes back a whole row: the two folds of a mirrored pair come together and turn as one, both sides at once. The rows are the ones the list shows, derived from the program by `paper_fold::symmetry`, so a pair is never guessed from the paper. On the eight planes of the gallery a walk from the bare sheet to the end now takes 5 presses instead of 8 (Classic dart), 8 instead of 11 (Nakamura lock), 7 instead of 10 (The Stable), 4 instead of 6 (The Basic), 8 instead of 11 (Heavy-Nosed Plane), 11 instead of 13 (The Champ), 7 instead of 10 (Suzanne) and 7 instead of 9 (Front Four). A walk that goes nowhere, such as the right arrow at the last step, does nothing. A fold line that waits for its button belongs to the paper it was drawn on, so no walk takes it elsewhere: while a line waits, the arrows do nothing and Previous and Next are off, with a tip that says why. A press on a row of the list still shows that step and drops the line, as before. A field or slider that the player pressed, or a control reached with Tab, keeps the keys: the arrows move a slider of the measure card or the cursor of a field. Escape takes the keys back first; the next Escape cancels the line. A free button pressed with the pointer gives the keys back at once, so Enter after a press on a tool folds the line that then waits ([D88](../interface/README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)).

**A point picked on a folded packet means the paper on top** (`pick.rs`), seen from the side the player looks from. This is the rule of [D7](#d7-fold-lines-are-defined-by-landmarks) for places where several layers lie: a landmark of the top layer keeps its exact coordinates; elsewhere the point of the top layer at that place is taken. So a line through two picked points stays where it was drawn when an earlier step that moved only hidden paper is deleted.

**Of edges that lie on each other, the pointer takes the shortest.** The edge of a flap often lies on a piece of a crease. Edges whose distances from the pointer differ by less than 1.5 points on screen count as lying on each other. The shortest is the most specific; a second press on the same edge takes the next longer one.

**The flaps a fold can move are asked of the engine.** A choice is a run of neighbouring flaps, counted from the viewer: `FlapRun { first, count }`. For a line with up to 8 flaps the screen tries every run with `preview_step` and offers those the engine accepts, each with the area it moves. So the lock of the Nakamura lock (`Only([1])`: the tip under the corner flaps) can be chosen. Without a choice by the player the largest accepted run from the top is taken, except while the paper is folded in half with "Mirror" on, where the largest run that has a partner wins.

**A point at a measure along an edge.** "Point to point" and "Two points" take a landmark near the pointer first. Where none is near, they take a point on the edge or crease right under the pointer (within 4 points on screen with a mouse, 7 with a finger): `Measure { edge, from_first, length }`, counted from the nearer end. Only an edge the viewer sees there is taken: an edge of a layer under other paper is reached by turning the paper over. A point on an edge is chosen by a click, or, with "Two points", as the end of a drag that starts on a landmark; the drag of "Point to point" onto an edge lands there and snaps to folds through corners ([D121](../interface/README.md#d121-a-point-dragged-onto-an-edge-or-a-crease-lands-on-it)). A drag that starts on an edge turns the view, like a drag that starts elsewhere on the paper: a folded packet has edges all over, and a press on one is taken as a click only if the pointer comes up within 6 points (10 with a finger) of where it went down (`Gesture::Touched`). The pointer takes whole millimetres, and within 2 points on screen a step of 5 mm or a quarter or third of the edge. A card shows each measure with a slider and a field to type the number, which is not rounded. The step stores a plain point of the sheet, as [D7](#d7-fold-lines-are-defined-by-landmarks) has it: a measure is how the player found the point, not part of the program.

**Turning the paper over** is a state of the view (`FoldState::side`), not a step. The player sees the packet from below; picks mean the layer on top from there, and "valley" and "mountain" mean what the player sees, so the step stored has the other direction. The program is the same whichever side it was folded from. One rule, `steps::Seen`, says how a stored direction reads from a side; the kind buttons, the rows of the step list, the button that turns a fold and the crease pattern all go through it. While the paper is turned over, the step list says so and names each fold as the player sees it, and the crease pattern shows the sheet from its underside, mirrored, with valley and mountain swapped. "Turn over" shows also for a sheet with no steps: the side is the player's view, and it stays as they left it until they turn it back.

**A mirrored fold refused for a lone fold.** With "Mirror" on, the engine refuses a fold on paper that is not symmetric (`NoPartner::PacketNotSymmetric`) and names a stretch of a crease. The player can act only on a fold, so the screen names the first fold of the paper shown that has no mirror image and is not its own (the `broken` fold of `symmetry` on the steps shown): "Step 1 has no mirror image, so the paper is not symmetric. Fold its mirror image first, or switch Mirror off to fold one side only." Its row in the step list says "(no mirror image)". A bend refused the same way in the Shape step names the fold the same way.

**A number typed into a measure** may have a decimal comma or point and a unit after it: "50", "50,5", "50 mm" (`number::typed_number`). Text that is no number leaves the distance as it was, and the card says so under the field until the player types again.

**A slider frame folds nothing.** The Shape step changes only the shape. What depends on the steps alone is worked out once per change of the steps and kept in `steps::Insight`: the pairs of folds, the first fold without a partner, the rows, the folds that open and the end of the packet where the paper is thick, which the orientation needs. Whether the hinges of a pair open alike is the engine's rule of [D19](#d19-mirrored-folds-are-defined-on-the-sheet) applied to these pairs, and a test holds it to `paper_fold::symmetry` on every preset. A slider frame of The Champ took 78 ms in a debug build and 11.5 ms in a release build; it takes 38 ms and 4 ms. The rest is the packet shaped twice: once to find the orientation, once by the plane. The two are not the same shape: the orientation is found without the bends, and the engine turns the plane into its orientation inside `paper_fold::shape`. The plane cannot reuse the first shape without help from the engine: either a public way to turn a shaped plane into an orientation, which saves the second shaping only for planes without bends, or one call that poses the packet without its bends, asks for the orientation, and then poses it with them. A frame of a bend slider already shapes once: the folds and their angles stay, so the orientation does too. `second_review::frame_times_of_a_slider` counts the questions to the engine per frame (2 while a hinge slider moves, 0 at rest).

**The free line snaps square.** A free line within 4° of parallel or square to an edge, a crease or the mirror line is made exactly so, and the hint says it. With Alt held it stays as drawn, and its ends do not snap to landmarks.

**Undo** takes back the last edit of the player. A plane just opened has none, and the button is off. Undo and redo show the paper where the edit was. An edit of the shape leaves the view as it is.

Tests: `fold_stage/orient.rs`, `settle.rs`, `pick.rs`, `number.rs`, `tests/review.rs` and `tests/second_review.rs` (each finding of the two reviews as a player meets it) and `tests/presets.rs` (all eight presets folded by hand through the screen and compared with their programs after every step, the dart also with "Mirror" on and The Champ also partly from below).

## D40: A plane that does not fold says so first

(Decided 2026-12-10, after the random player found a broken plane that the screen did not name.) A step that no longer folds, because an earlier step was deleted or turned or because a file says so, stops the plane: it cannot be shaped or thrown. The player has to learn that, whatever else they are doing.

- The hint line of the Fold and the Shape step names the step that fails ("Step 5 cannot be folded. The line of this step is not on the paper.") in every state of the screen: at rest, while a line is chosen, dragged, waits or is refused, while a list or the question about later steps is open, while the paper turns, while a bend line is drawn, and after a refused change of the shape.
- What the player is doing stays after it where the line has room for both, as on a desktop: "Step 5 cannot be folded. The line of this step is not on the paper. A guide line. Not creased yet." Where it has no room, as on a phone, the problem stands alone, and the reason for a refused line goes to the card beside the paper.
- One function decides the order, `hint::line` in `fold_stage/hint.rs`, and every hint of both steps goes through it. Before, each hint chose its own order: a line that waited or a first point that was chosen hid the problem, and on a phone with the sheet closed nothing else on screen said it.

Why the problem comes first: it is the one thing the player must act on before anything else counts, and the hint of a gesture repeats what the player has just done.

Test: `fold_stage/tests/broken.rs` goes through every state on a desktop and on the narrowest phone of [D111](../interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) (320 by 684 points).

## D71: A fold line keeps a hundredth of a millimetre from guide lines

**Decision.** (Added 2026-12-10, after review R8.) The finest detail of [D7](#d7-fold-lines-are-defined-by-landmarks) holds for the faces of the crease pattern too: the facets divided by the guide lines that crease steps left. A fold, tuck, reverse fold or crease, and the partner of a mirrored one, must leave both parts of every such face that its line crosses at least a hundredth of a millimetre wide.

- The ends and crossings of guide lines are corners to move a line onto, under the limit of [D7](#d7-fold-lines-are-defined-by-landmarks), as the corners of facets are.
- Only the layers that the step moves count, as for corners: a layer that stays gets no crease. A crease step marks every layer, so there all count.
- Bends do not count: a bend is never pressed flat and never enters the crease pattern.
- The flaps of a line are numbered without guide lines, so the choice that a line offers does not change.
- A line that still runs too close is refused as `NearGuide { guide, at, instead }`. `guide` is the step that left the guide line; `instead` is the guide line itself, if the step can fold along it. The fold screen says "This line runs a hair beside the guide line of step 3. Fold along it or clearly away from it." with the row of that step, and draws the guide line in grey.

**Why.** The fuzz test (seeds 2 and 26) found folds that crossed a guide line at about 5·10⁻⁵ rad. The crease pattern got a face 4.4 µm wide, smaller than the tolerances of the geometry; there the fold's crease and the guide line passed for one line, a piece of the fold was recorded as a guide, and Maekawa's theorem failed. The rule of [D7](#d7-fold-lines-are-defined-by-landmarks) looked at the corners of facets only, and a guide line lies inside a facet. A line within micrometres of a guide line is meant to be the guide line: on paper nobody folds beside a crease at that distance.

**Rejected.**
- Make guide lines edges of facets: every crease step would cut facets, and the engine would carry edges that are no creases through every rule.
- Leave a guide line out of the crease pattern where a fold runs close to it: the pattern would lose a line the player made, and the landmarks on it.
- Refuse such a line as `Sliver`: its words name a corner, and the player sees none.

**Measure.** In the long fuzz run with seed 41 (20,000 programs, 68,514 accepted steps) the rule moved the line of 19 accepted steps and refused 49 steps; no accepted step left a face under 10 µm. Every preset and corpus plane folds and shapes bit-identically, and the classic dart folded from landmarks alone folds without a refusal (`the_classic_dart_folds_from_landmarks_alone`).

## Thickness

- **Layers at the thickest place.** (Changed 2026-12-10.) `Packet::thickest_place()` gives the most layers that lie on each other at one place. The first version of the readout counted the longest chain of facets that overlap in pairs, which is more: 28 against 24 for the Nakamura lock, 64 against 54 for The Champ, 30 against 20 for the Front Four.
- **Layer height.** (Changed 2026-12-09.) Every facet is one flat panel with one height. A facet lies at least one paper thickness above every facet below it that it overlaps, so no two panels of the flat packet share a place. Its height follows from two counts: `below`, the length of the longest pile of overlapping facets under it, and `above`, the same over it. The middle of the paper lies `(below − above) / 2 × thickness` above the middle plane of the packet. `below` is the `stack_rank` of the panel.
- **Why the middle plane.** A packet that is folded the same way on both sides gets the same heights on both sides, mirrored. The wings of a symmetric plane then come out as mirror images. Counting from the bottom of the packet instead puts one wing on a flat table and the other on top of everything else.
- **Why one height per facet.** The first version cut a facet wherever the number of layers under it changed and gave each piece its own height. That follows the paper more closely where a facet lies half on a thick pile. But a facet that `k` edges of other layers cross falls into about `k²` convex pieces: a random program of 12 steps gave 159 facets and 6,656 panels, one of 24 steps 1,242 facets and 221,810 panels in 42 s. With one height per facet the panels are the facets, and the second case takes 16 ms. The price: a facet rests on the highest pile under it and hovers over the rest of the paper there, by some tenths of a millimetre. The renderer draws the paper resting on the paper under it instead, in a stack that grows from inside its paper such as a keel: where layers under a panel end, the panel's faces step down onto the next layer ([D94](../rendering/README.md#d94-a-panel-rests-on-the-paper-under-it)). Elsewhere, as on a wing, the panel stays flat over the hollow. The flight model keeps the one height per facet.
- **Opened folds.** A flap that turns keeps the heights of its facets relative to each other. Laid flat at 0°, its facets can therefore lie up to the height of the stack above or below the sheet around them.
- **Creases.** A crease that joins two heights is rendered as a short rounded strip. Its mass is ignored.
- **Mass.** Every panel has mass `grammage × area`. The sum over all panels equals the sheet mass exactly. This is a test.
- **Not modelled:** paper creep, the small sideways shift of outer layers in a thick fold. It is below a millimetre.

## Crease springs

A later milestone ([roadmap, M4](../ROADMAP.md#m4-depth)). The crease springs are one part of the flexible plane, step 2 of [D17](../flight/README.md#d17-structural-stiffness-in-two-steps), which also lets the panels themselves bend.

Each hinge becomes a torsional spring:

```text
torque = stiffness_per_length × crease_length × (angle − rest_angle)
```

- The **rest angle** is the angle the player set while shaping. This matches reality: you set the dihedral by bending the crease until it stays there.
- The **stiffness** is a paper property. The measured value in [research: physical fold simulation](../research/03-folding.md#physical-fold-simulation) is a starting point.
- A fold that was pressed flat and is not locked by a later fold also springs open a little. This is why real planes are taped or locked.

How the springs act in flight is described in [D17](../flight/README.md#d17-structural-stiffness-in-two-steps).

## Preset planes

Presets are fold programs stored as files in `crates/paper-fold/presets/`. We write the geometry ourselves from the folding instructions; we copy no diagrams or text. The head comment of each file names the source and says which numbers are our reading of it. The records behind some of them are in [research: records](../research/01-records.md).

| Preset | Kind | Paper | Folds | Source of the fold sequence |
|---|---|---|---|---|
| Classic dart | Dart | A4, 80 g/m² | 7 | Fold'N Fly, [Basic Dart](https://www.foldnfly.com/1.html): the wing folds run through the nose. |
| Nakamura lock | Glider | A4, 80 g/m² | 9 | Exploratorium, CSIRO Double Helix. The wing fold runs at a slant, as in the Exploratorium's picture. |
| The Stable | Glider | US Letter, 75 g/m² | 9 | Fold'N Fly. The wing fold lies parallel to the centre fold, as on Fold'N Fly's template. |
| The Basic | Glider | US Letter, 75 g/m² | 5 | Fold'N Fly. Fold'N Fly tags it for time aloft and a gentle toss. |
| Heavy-Nosed Plane | Dart | US Letter, 75 g/m² | 10 | Fold'N Fly. The wing fold runs at a slant, chosen to give the measurements Fold'N Fly lists. |
| The Champ (Blackburn) | Glider | US Letter, 90 g/m² | 13 | 10PaperAirplanes, Blackburn's own page. |
| Suzanne (Collins, 69.14 m, 2012) | Glider | A4, 100 g/m² | 8 | Make magazine. The original is taped, ours is not. One hinge angle per wing stands for a dihedral that varies along the wing. |
| Front Four | Glider | US Letter, 80 g/m² | 8 | Maker Camp handout |

Every preset except Front Four also has a trim bend at the rear of each wing: a strip or corner of 20 to 40 mm bent by 6° to 10°, as a hand does before a throw. The sources give no angle for it. We set each one with the flight model so that the plane balances and glides, and set it again when the model changes; the file of the preset holds the current value, and [flight: D30](../flight/README.md#d30-a-bent-facet-has-one-height-a-turned-frame-sides-one-paper-thickness-apart) has the table.

Record planes without a preset, because we found no fold sequence: the 2022 record dart (88.318 m), Sky King (Toda, 27.9 s, 2009), "Research" (Liu Liwen, 98.43 m, 2025).

**One line registers a preset.** `Preset` in `crates/paper-fold/src/preset.rs` is built from a table with one line per file: the file name, the kind, the name shown to the player and a one-line description. The paper comes from the program. A test fails if a file in `presets/` has no line.

**The lock of the Nakamura lock and of The Stable lies lower than the instructions say.** The instructions fold the tip up "where the corners meet". On the flat packet, the corner flaps reach a few millimetres below that point on both sides of the centre line, so the crease would lie under them, and the tip would have to pass through them. The engine refuses that fold as `Blocked`, and it is right: on real paper the crease forms where the flaps stop covering the tip. The presets fold there, 7.7 mm (Nakamura lock) and 5.5 mm (The Stable) below the meeting point.

**Tests.** Every preset and every program in `crates/paper-fold/tests/corpus/` has an entry in `tests/corpus/manifest.ron` that says what it must do: build, with the number of folds, the symmetry and the range of the centre of mass, or be refused with a given error. For every preset a second test checks that the mass equals the sheet mass.

## The fuzz test

The fuzz test builds random fold programs the way a player does: lines through landmarks (`Through`, `PointOnto`, `EdgeOnto`, and since 2026-12-11 `Aligned`), along creases and through corners, with flap choices that are often wrong, and after every legal step a random shape with hinge angles, bends and an orientation. Every step may be illegal and every shape impossible; the engine must then refuse with an error and never panic. What it accepts is checked:

| After | Check |
|---|---|
| Every legal step | The layers lie in an order that paper can lie in: no sheet between the layers of a fold that it runs across, no two folds through each other, and no paper between two facets that are joined flat (added 2026-12-09; since 2026-12-10 the check works from the definition of a flat folding at sample points and shares no code with the fold rules). The crease that the step recorded lies on a crease of the crease pattern, of the same kind. The facets cover the sheet. No crease is torn: two facets joined on the sheet meet along the same edge in the packet. Maekawa's and Kawasaki's theorems hold at every inner corner of the crease pattern. The paper was folded along the line that the step asks for: every corner lies within 0.02 mm of the place where that line puts it, and the moving point of a fold "point onto point" lies on its target ([D7](#d7-fold-lines-are-defined-by-landmarks)). A line of two alignments meets both within 0.04 mm ([D108](aligned-lines.md#d108-a-fold-line-is-fixed-by-two-alignments-of-one-equation-each)). The folded line is read from the facets that moved, not taken from the engine. |
| Every shape that builds | Panels that are joined on the sheet meet in space, up to twice the height of the pile, which is how far a turned flap of a thick pile comes away from its crease (added 2026-12-09). In the flat shape, a facet that lies on another has its panel at least a paper thickness higher (added 2026-12-09). Every panel is a valid `Panel`. Area and mass equal the sheet's. No two panels lie in the same place and none passes through another. This check works on the corners of the panels with sample points and shares no code with the collision check of the engine. A quarter of a degree more on a hinge moves no corner by more than the turn explains. |
| Every program | The legal steps pass `FoldProgram::validate`, and the program folds to the same packet when it is written as text and read back. |

A flat packet must always shape. The short run is part of `cargo test`; the long run is `cargo test -p paper-fold --release -- --ignored`. As measured on 2026-12-09 it runs 20,000 programs with 81,410 folded steps and 28,631 built shapes in 71 s; each of the three checks added that day has a test that shows it can fail. A program that fails is saved in `crates/paper-fold/tests/fuzz_findings/` and replayed by a test from then on.

## Running times and limits

The fold screen asks the engine for a preview of the step whenever the line that the player drags changes ([what the fold screen asks](#what-the-fold-screen-asks)), so one fold step must take a few milliseconds at most. Two limits keep every query short, whatever a file holds:

- `FoldProgram::MAX_ITEMS`: a program has at most 1,000 steps, hinges and bends together.
- `Packet::MAX_FACETS`: a packet has at most 2,000 facets. (Added 2026-12-09: a legal file with a sheet of 2 m by 2 m, a tenth as thick as writing paper, came to 4,440 facets after 13 folds, and every further fold took 0.07 to 0.15 s.) The number is far above what paper holds: the presets have 8 to 64 facets, and random folds of a sheet of A4 come to a stop near 1,600 facets, where every further fold is refused as too thick. At the limit one fold step takes about 6 ms and the flat shape about 35 ms, in a release build on a desktop machine.

Three loops of a fold step compared every facet with every other one (finding the flaps, the tear rule, the rule against blocked flaps). They now go over neighbours only:

- Facets that are joined on the sheet are found by sorting their bounding boxes along one side of the sheet and comparing each with those that begin before it ends. Facets lie side by side on the sheet, so there are few such pairs.
- Only paper that reaches over the fold line can lie in the way of a flap. A fold of all flaps leaves no such paper.

The layer heights of the shaping stage still compare every facet with every one below it. In a pile, where every facet lies on every other, nothing less would do; the facet limit bounds the cost.

Times in milliseconds, before and after the changes of 2026-12-09, measured one after the other on the same machine. "Step" is the last fold step of the program, "flat shape" the shape with no fold opened. These numbers come from a measurement made that day, not from a test that can repeat it. The test `long_programs_fold_and_shape_fast` in `crates/paper-fold/tests/timing.rs` measures something else: a whole program, all its fold steps together, and its shape. Its numbers of 2026-12-10 are in [model.md, running times and limits](model.md#16-running-times-and-limits).

| Program | Facets | Step, release | Step, test build | Flat shape, release | Landmarks, release |
|---|---|---|---|---|---|
| Classic dart | 16 | 0.01 → 0.02 | 0.08 → 0.14 | 0.02 → 0.03 | 0.01 → 0.04 |
| The Champ | 64 | 0.06 → 0.09 | 0.34 → 0.60 | 0.11 → 0.13 | 0.14 → 0.19 |
| Random program, seed 9 | 1,242 | 6.0 → 4.3 | 60 → 23 | 16 → 18 | 29 → 4.9 |
| Random program, seed 10 | 1,416 | 7.5 → 5.8 | 67 → 24 | 17 → 22 | 40 → 5.7 |
| Random program, seed 11 | 1,077 | 5.0 → 3.6 | 73 → 23 | 12 → 14 | 24 → 3.8 |
| Large thin sheet, a refused fold | 4,440 | 23 to 54 → 9 to 15 | 179 to 691 → (not measured) | | |

The small programs got slower by some hundredths of a millisecond: the new loops sort and allocate before they compare. The flat shape did not change; its two columns differ by the noise of the measurement. The last row is from before the facet limit; the same file is now refused at step 11 as `TooManyFacets` after 4 ms.

## Open points

- The exact threshold of the `TooThick` rule needs a small experiment with real paper.
- Suzanne's dihedral changes along the wing. A single hinge angle cannot express that. The preset uses the mean angle. A second bend line along the wing would follow the original more closely.
