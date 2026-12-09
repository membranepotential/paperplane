# Folding: the plane model

The player folds a blank sheet step by step. This page defines how the program stores the folds, which folds are legal, how the flat result becomes a 3D plane, and where physical paper behaviour enters.

Decisions on this page:

- [D5: Step-by-step folds with physical behaviour on top](#d5-step-by-step-folds-with-physical-behaviour-on-top)
- [D6: The fold program is the only stored state](#d6-the-fold-program-is-the-only-stored-state)
- [D7: Fold lines are defined by landmarks](#d7-fold-lines-are-defined-by-landmarks)
- [D8: The fold operation enforces the rules](#d8-the-fold-operation-enforces-the-rules)
- [D9: Shaping opens folds to hinge angles](#d9-shaping-opens-folds-to-hinge-angles)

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
| **Stiffness and flex.** Paper bends, and folds make it stiff. First a static check of how much the shaped plane bends, later a plane that flexes in flight, with every crease a spring ([D17](../flight/README.md#d17-structural-stiffness-in-two-steps)). | The fold screen warns of a sagging wing. A plane thrown too hard folds up. Later: wings bend upward in a hard throw, and a fuselage that nothing holds together gapes open. | Check: with the fold screen. Flex: later |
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
}

pub struct Paper {
    pub size: SheetSize,       // width and height in metres
    pub grammage: Grammage,    // kg/m²
    pub thickness: Thickness,  // metres
}

pub enum Step {
    /// Fold and unfold again. Leaves a guide line, changes nothing else.
    Crease(LineSpec),
    /// Fold a flap by 180° and press it flat.
    Fold { line: LineSpec, direction: Direction, flaps: FlapChoice },
}

pub enum Direction { Valley, Mountain }
```

The pipeline turns the program into a plane in three pure functions. Each returns a type that can only hold valid results:

```text
FoldProgram ──fold()──▶ Packet ──shape()──▶ PlaneGeometry ──▶ flight, rendering
                 │                  │
              FoldError         ShapeError
```

Undo removes the last step and runs the pipeline again. No undo stack exists.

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
}
```

- A landmark is a **point on the paper**, not a position on the packet. "The top left corner of the sheet" stays the same point however the paper was folded before. The packet knows where each paper point currently lies.
- Every construction yields a directed line. The paper on its **left** is the part that moves. `PointOnto` and `EdgeOnto` orient the line so that the `moving` point or edge is on the left.
- These constructions are the first [Huzita–Justin axioms](../research/03-folding.md). The preset planes use them, and the snapping in the fold screen uses the same code: it offers the corners of all facets as landmarks.

## The packet

```rust
pub struct Packet {
    facets: Vec<Facet>,       // ordered bottom to top
    guides: Vec<GuideLine>,
}

pub struct Facet {
    outline: ConvexPolygon,   // in paper coordinates
    placement: Isometry2,     // paper coordinates → packet coordinates
}
```

- The `placement` is a rotation, an optional mirror, and a shift. If it contains a mirror, the facet lies face down.
- The order of `facets` is the layer order. If two facets overlap, the later one lies on top.
- Two facets are **connected** if they share an edge on the sheet. This is computed from the outlines, not stored.

A single global order is enough because every fold step puts the moved flap on top of everything (valley) or below everything (mountain).

## D8: The fold operation enforces the rules

A fold step is one pure function. It either returns a new, valid packet or an error that says why the fold is impossible. An invalid packet cannot be built.

Input: a packet, a line in packet coordinates, a direction, and a flap choice.

1. **Cut.** Every facet that the line crosses is split into two facets. The cut edge is a new crease.
2. **Find the flaps.** Take all facets on the moving side of the line. Group them into sets that are connected without crossing the line. Each set is one flap. Example: after folding a sheet in half, a line parallel to the centre fold has two flaps on its outer side, one per layer. These become the two wings.
3. **Choose.** The player picks which flaps move. The default is all of them.
4. **Check.** See the rules below.
5. **Move.** Mirror the placement of every moved facet across the line. Reverse their order. Put them on top (valley) or at the bottom (mountain).

### The rules: what makes a fold legal

| Rule | Meaning | Error |
|---|---|---|
| The line must cross the paper. | A line outside the packet folds nothing. | `LineMissesPaper` |
| The flap must be free. | Every connection between a moved facet and a facet that stays must lie on the fold line. Otherwise the paper would tear. Step 2 guarantees this for whole flaps; the rule matters when later operations (tucks) select partial flaps. | `WouldTear` |
| The flap must not be blocked. | For a valley fold, no facet that stays may lie on top of a moved facet. For a mountain fold, none may lie below. | `Blocked { by }` |
| The fold must not be too thick. | A flap of `k` layers bends around a radius of about `k · thickness`. The fold is refused if the flap is narrower than a few times that radius. | `TooThick` |

Kawasaki's and Maekawa's theorems are not rules. Every packet satisfies them by construction. They are test oracles instead: a property test generates random legal fold sequences and checks both theorems on the resulting crease pattern.

### What step-by-step folds cannot do (yet)

| Operation | Used for | Plan |
|---|---|---|
| Tuck a flap into a pocket | Locks such as the Nakamura lock variants | Later: a fold step whose flap lands between layers instead of on top |
| Reverse fold | Tail fins, some noses | Later: a compound step |
| Tape | Suzanne and other record planes | Left out (decided 2026-12-09). Its main job is to hold layers together, which only matters once crease springs exist. |

## D9: Shaping opens folds to hinge angles

A flat packet does not fly. In the last stage the player opens some folds to an angle and bends edges:

```rust
pub struct Shape {
    pub hinges: Vec<HingeAngle>,  // fold step id + angle between 0° and 180°
    pub bends: Vec<Bend>,         // small bends, e.g. trailing edge up by 8°
}
```

- A **hinge angle** opens an existing fold step. Opening both wing folds to 90° gives the usual T shape. Opening them a little further gives dihedral.
- A **bend** is a new line with a small angle that was never pressed flat. The most important one is the upward bend of the trailing edge, which acts as an elevator and is the main trim control of a paper plane.

**Which folds can be opened?** A fold step can be opened if every later fold step moved facets that lie entirely inside its flap or entirely outside it. If a later fold went through both the flap and the paper below it, the two are locked together. Example: after "fold in half, fold wing 1, fold wing 2", all three can be opened. If the nose is folded over after the fold in half, the centre fold is locked near the nose.

**Geometry.** Each facet gets a 3D pose: start from its packet placement and layer height, then rotate each opened flap about its hinge axis. The result is the boundary type that flight and rendering consume:

```rust
pub struct PlaneGeometry { paper: Paper, panels: Vec<Panel> }

/// One flat piece of one layer of paper, placed in space.
pub struct Panel {
    outline: Vec<DVec3>,       // corners in the plane frame, metres
    paper_points: Vec<DVec2>,  // the same corners on the unfolded sheet
    normal: DVec3,             // layers stack in this direction
    stack_rank: u32,           // number of layers below at the same place
}
```

`Panel::new` checks that the corners are planar and convex, and that every edge is as long in space as on the paper, because paper does not stretch. Two things are derived instead of stored: which side of the paper faces up (from the turning direction of `paper_points`), and whether an edge is a crease or part of the sheet's boundary (from where its paper points lie).

The code is in `crates/paper-fold/src/geometry.rs`. Three hand-made planes in `fixtures.rs` (a flat sheet, a small wing with a weighted leading edge, and the classic dart) let flight and rendering be developed before folding exists.

## Thickness

- **Layer height.** For each facet, count the facets below it that overlap it. The count times the paper thickness is its height. Where facets overlap only partly, the facet is split so that each piece has one height.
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

Presets are fold programs stored as files. The records behind them are in [research: records](../research/01-records.md). We write the geometry ourselves from the folding instructions; we copy no diagrams or text.

| Preset | Type | Needs | Status of the fold sequence |
|---|---|---|---|
| Classic dart | Dart | Straight folds only | Common knowledge, to be written |
| Basic glider | Glider | Straight folds only | To be chosen and written |
| Suzanne (Collins, 69.14 m, 2012) | Glider | Straight folds, guide creases, hinge angle varying along the wing. The original also uses tape; ours flies without. | Text of the steps known, exact positions need the diagrams or the book ([details](../research/01-records.md#suzanne-in-detail)) |
| 2022 record dart (88.318 m) | Dart | Unknown | Fold sequence not found yet |
| Sky King (Toda, 29.2 s, 2010) | Glider | Unknown, possibly tucks | Fold sequence not found yet |
| "Research" (Liu Liwen, 98.43 m, 2025) | Unknown | Unknown | Fold sequence not found yet |

Each preset gets a test: the program folds without error, the mass equals the sheet mass, and the crease pattern passes Kawasaki and Maekawa.

## Open points

- The exact threshold of the `TooThick` rule needs a small experiment with real paper.
- Suzanne's dihedral changes along the wing. A single hinge angle cannot express that. Either the wing gets a second bend line, or the first version uses one average angle.
- Whether partially overlapping layers need a full planar subdivision or a simpler per-facet split is decided during implementation of the thickness step.
