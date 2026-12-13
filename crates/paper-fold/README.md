# paper-fold

Folds a sheet of paper into a plane. The crate takes a **fold program** (the paper, a list of fold steps, and how the folded packet is opened into a 3D shape) and returns the plane as flat panels in space. It also holds the preset planes and reads and checks fold program files.

The crate is pure: no I/O, no state, no randomness. It depends on [`paper-geom`](../paper-geom/README.md) for lines, polygons and units. The flight simulation (`paper-flight`), the renderer (`paper-render`) and the app consume its output type, `PlaneGeometry`. Why the model is built this way is explained in [docs/folding](../../docs/folding/README.md), decisions D5 to D9, and for tucks and reverse folds in [docs/folding/tucks-and-reverse-folds.md](../../docs/folding/tucks-and-reverse-folds.md), D43 to D45; this page says how to use it.

## Architecture

```text
 text file ──parse_program()──▶ FoldProgram ──fold()──▶ Packet ──shape()──▶ PlaneGeometry
 Preset ─────program()────────▶      │                    │                      │
                                 ParseError           FoldFailure            ShapeError
```

- A **fold program** (`FoldProgram`) is everything the player decided: the `Paper`, the `Step`s, and the `Shape`. It is the only stored state.
- A **packet** (`Packet`) is the paper folded flat: a list of **facets**, ordered from the bottom up. A facet is a region of the sheet that is never bent, with its place on the packet.
- A **plane** (`PlaneGeometry`) is the packet opened into its 3D shape: one flat `Panel` per facet, in the plane frame (`+x` to the nose, `+y` up, `+z` to the right wing, metres).

Each stage returns a valid value or an error that says why not. No function panics on any input.

The modules import each other in one direction only. In the tables below, each module imports only modules in rows above it, and the imports column names all of them (`paper-geom` and other crates aside). So a module can be read with the rows above it and without those below.

| Module | Job | Imports |
|---|---|---|
| `paper` | `Paper`, `SheetSize` and the ranges a paper must lie in | none |
| `overlap` | Which polygons touch or share area: bounding rectangles, the sweep over them, the exact test for two convex polygons | none |
| `probe` | `probe::calls()`: how often the questions of the fold screen were asked, for a test that a frame at rest asks none | none |
| `program` | `FoldProgram`, `Step`, `ReverseWay`, `LineSpec`, `FlapChoice`, `Shape`, `Bend`, `Orientation`, `FoldProgram::validate`; and `Motion`, the kind of move of a step. `program/alignments`: `Alignment`, `Alignments`, `Segment`, the pairs that fix a line (D108) | `paper` |
| `geometry` | `PlaneGeometry`, `Panel`: the output | `paper` |
| `pile` | `ThickestPlace`: the most layers that lie on each other at one place | `overlap` |
| `fixtures` | Three hand-made planes for the tests of other crates | `paper`, `geometry` |
| `preset` | `Preset`, the planes that ship with the game, and `parse_program` | `paper`, `program` |
| `packet` | `Packet`, `Facet`: the folded paper, the record of each step (its crease and motion), and the questions the facets answer: `locate`, `layers_at`, `thickest_place` | `paper`, `probe`, `program`, `geometry`, `pile` |
| `place` | `Location`, `Mark`: where on the paper an answer points | `packet` |
| `piece` | Splits the facets along a line into pieces, before any rule looks at them | `packet` |
| `guide` | The guide lines of crease steps, and the faces into which they divide a facet (D71) | `overlap`, `packet` |
| `joined` | Which facets share an edge on the sheet, and the groups such links connect | `overlap`, `packet` |
| `error` | `FoldError`, `FoldFailure`, `Unaligned` | `paper`, `program`, `packet`, `place` |
| `detail` | The finest detail a fold can make: a point a hair beside a corner means the corner; moves a line onto the corners it passes a hair away, refuses one that would cut a sliver (`Sliver`, `NearGuide`) | `packet`, `place`, `piece`, `guide`, `error` |
| `aligned` | The lines of two alignments on a packet and the choice by landing (D108): `candidate_lines`, `readings`, `Candidate`, `Pick` | `probe`, `program`, `packet`, `error`, `detail` |
| `construction` | From a line construction to a line on the packet | `paper`, `program`, `packet`, `error`, `detail`, `aligned` |
| `crease_pattern` | The creases on the unfolded sheet as a mesh: `Packet::creases`, `Packet::landmarks`, `Crease`, `Landmark` | `paper`, `probe`, `program`, `packet`, `guide`, `detail` |
| `layers` | The rule that a tuck or reverse fold puts no paper through paper (`PassesThrough`) | `overlap`, `packet`, `joined`, `detail` |
| `cut` | The cut of a step or bend under the finest-detail rule, the flaps it offers (`Flap`), the parts that move, and the choice of flaps that moves given paper | `paper`, `program`, `packet`, `place`, `piece`, `guide`, `joined`, `error`, `detail`, `construction` |
| `fold_file` | `Packet::to_fold_json`: the crease pattern as a FOLD file | `packet`, `crease_pattern` |
| `motion` | Where the paper of a fold, tuck or reverse fold lands in the layers: at which place between its layers the tip of a reverse fold opens (D110), its two halves, and the new order | `overlap`, `program`, `packet`, `place`, `joined`, `error`, `detail`, `construction` |
| `rules` | The rules that refuse a step on the cut packet: tear, blocked, too thick, too many facets, no fold | `overlap`, `program`, `packet`, `place`, `piece`, `joined`, `error`, `cut` |
| `shape` | `shape`, `ShapeError`: opens folds and bends and places every facet in space, see the next table | `overlap`, `probe`, `program`, `geometry`, `packet`, `place`, `joined`, `error`, `construction`, `cut`, `rules` |
| `step` | `resolve_line`, `flaps`, `preview_step`, `fold_step`, `fold`, `build`, `BuildError`: the line and flaps of a step, one step, a whole program | `probe`, `program`, `geometry`, `packet`, `place`, `piece`, `guide`, `joined`, `error`, `detail`, `construction`, `layers`, `cut`, `motion`, `rules`, `shape` |
| `squash` | `squash`, `SquashFold`, `SquashError`: the squash fold as an inside reverse fold and a fold, built from the hinge (D109). `SquashError<E>` and `StepRefused<E>` carry the refusal of a step, a `FoldError` by default and a `PairError` in a mirrored squash | `program`, `packet`, `guide`, `joined`, `error`, `construction`, `cut`, `motion`, `rules`, `step` |
| `mirror` | Mirrored folds: `partner`, `partner_bend`, `fold_pair`, `symmetry` | `paper`, `probe`, `program`, `packet`, `place`, `piece`, `guide`, `joined`, `error`, `detail`, `construction`, `cut`, `motion`, `step` |
| `moves` | Moves (D130): `Move` (`Single` or `Mirrored`) around a `Unit` (a `Step` or a `Squash`), which stores what generates its steps. `fold_move`, `MoveFold`, `MoveError`; `with_mirror`, the move to store for a unit made with "Mirror" on; the counts `Move::step_count`, `total_steps`, `steps_of`, `move_of`; `run` and `fold_moves` for a list of moves; `regrouped` and `ungrouped` between a flat list of steps and moves. `FoldProgram` still stores steps, so these take the paper, the mirror line and a list | `paper`, `program`, `packet`, `error`, `step`, `mirror`, `squash` |

The modules of `shape/`, in the same order. Besides the modules named here, they import modules of the crate from the table above.

| Module | Job | Imports in `shape/` |
|---|---|---|
| `stack` | The height of each facet in the pile of layers | none |
| `pressed` | Pressed creases: paper folded onto itself in the flat packet | none |
| `error` | `ShapeError`, the error of every phase | none |
| `turn` | How a flap turns about a line: the crease of a fold on the packet, where the flap hangs (roots), the height of the axis, the rigid motion | `stack`, `error` |
| `bend` | Cuts the flat packet along every bend line | `error`, `turn` |
| `unfold` | The hinges that open, and the folds opened flat, unfolded first; bends go along with their paper | `pressed`, `error`, `turn`, `bend` |
| `joint` | The joints of a shape in order, inner first, the refusal of crossing and wrapped joints, and the rigid bodies they make | `pressed`, `error`, `turn`, `bend`, `unfold` |
| `collide` | No paper passes through other paper | `stack`, `error`, `turn`, `joint` |
| `frame` | Which paper keeps its place, and the plane frame | `error`, `bend`, `unfold`, `joint` |
| `mod.rs` | `shape`: the phases in order | all of the above but `pressed` |

## Usage

### Fold a sheet step by step

A fold line is built from points of the paper, written in metres on the unfolded sheet. The paper on the left of the line moves.

```rust
use paper_fold::{Direction, FlapChoice, FoldError, LineSpec, Packet, Paper, PaperPoint, Step, flaps, fold_step};
use paper_geom::DVec2;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let sheet = Packet::unfolded(Paper::A4_80)?;

    // Step 0: fold the sheet in half, the left edge onto the right edge.
    let in_half = Step::Fold {
        line: LineSpec::EdgeOnto {
            moving: (at(0.0, 0.0), at(0.0, 0.297)),
            target: (at(0.21, 0.0), at(0.21, 0.297)),
        },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let packet = fold_step(&sheet, &in_half)?;
    assert_eq!(packet.facets().len(), 2);

    // Step 1: fold the top left corner of the sheet onto the centre fold.
    // The corner now lies on top of the top right corner, so the line has
    // two flaps on its moving side, one per layer. Flap 0 is the upper one.
    let corner = LineSpec::PointOnto { moving: at(0.0, 0.297), target: at(0.105, 0.192) };
    assert_eq!(flaps(&packet, &corner)?.len(), 2);

    let fold_corner = |flaps| Step::Fold { line: corner, direction: Direction::Valley, flaps };
    // A step that cannot be folded returns an error and changes nothing.
    let refused = fold_step(&packet, &fold_corner(FlapChoice::Only(vec![5])));
    assert_eq!(refused, Err(FoldError::NoSuchFlap { index: 5 }));

    let packet = fold_step(&packet, &fold_corner(FlapChoice::Only(vec![0])))?;
    assert_eq!(packet.facets().len(), 3);
    Ok(())
}
```

Two things to keep in mind when you write steps:

- **A landmark is a point of the paper, not a place on the packet.** `(0.0, 0.297)` is the top left corner of the sheet wherever earlier folds carried it. A point on a flap that has moved lies somewhere else on the packet than its coordinates suggest; `Packet::locate` says where.
- **Flap numbers depend on the packet.** `flaps` lists the flaps on the moving side of a line, from the top of the packet down. The upper wing of one plane is flap 0; on the classic dart it is flaps 0 and 1, because the corner flap inside is joined to the rest only at the centre fold. Ask `flaps` instead of guessing.

### Ask what a fold would do

The fold screen asks before it folds: where a line can snap, what a click hits, what would move, and where a refused fold fails. With a mirror line, one fold brings its partner.

```rust
use paper_fold::{
    Direction, FlapChoice, FoldError, LandmarkKind, LineSpec, Mark, MirrorLine, Packet, PairError, Paper, PaperPoint,
    PaperSide, Step, ViewFrom, fold_pair, preview_step,
};
use paper_geom::DVec2;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sheet = Packet::unfolded(Paper::A4_80)?;

    // The points a dragged line can snap to, with their place on the packet.
    let landmarks = sheet.landmarks();
    let corner = |x: f64, y: f64| {
        let found = landmarks.iter().find(|mark| mark.point.0.distance(DVec2::new(x, y)) < 1e-9);
        found.map(|mark| mark.point).ok_or("no such landmark")
    };
    let middles = landmarks.iter().filter(|mark| mark.kind == LandmarkKind::EdgeMidpoint).count();
    assert_eq!(middles, 4);

    // The bottom left corner onto the middle of the bottom edge: a preview
    // tells what would move, before anything is folded.
    let line = LineSpec::PointOnto { moving: corner(0.0, 0.0)?, target: corner(0.105, 0.0)? };
    let step = Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
    let preview = preview_step(&sheet, &step)?;
    assert_eq!((preview.flaps.len(), preview.moving.len()), (1, 1));
    let piece = &preview.moving[0];
    let lands_at = piece.outline.transformed(&piece.to); // draw this as the ghost of the flap
    assert!(lands_at.vertices().iter().any(|v| v.distance(DVec2::new(0.105, 0.0)) < 1e-9));

    // With the mirror line of the sheet, its long centre line, the fold
    // brings its partner: the strip on the right, folded in the same way.
    let pair = fold_pair(&sheet, &MirrorLine::default(), &step)?;
    assert!(pair.partner.is_some());
    assert_eq!(pair.after.facets().len(), 3);

    // A click on a folded strip hits its back; under it lies the front.
    let hit = pair.after.layers_at(DVec2::new(0.08, 0.2), ViewFrom::Above);
    assert_eq!(hit.len(), 2);
    assert_eq!(hit[0].showing, PaperSide::Back);

    // A strip of 10 cm reaches over the centre line and lies on the strip
    // that its partner would lift. The pair is refused as a whole, and the
    // error says which fold failed, why, and where.
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let line = LineSpec::Through(at(0.1, 0.0), at(0.1, 0.297));
    let wide = Step::Fold { line, direction: Direction::Valley, flaps: FlapChoice::All };
    let Err(PairError::Partner { error: FoldError::Blocked { at: place, .. }, .. }) =
        fold_pair(&sheet, &MirrorLine::default(), &wide)
    else {
        return Err("the partner is blocked".into());
    };
    let after_first = preview_step(&sheet, &wide)?.after;
    assert!(matches!(place.on_packet(&after_first), Some(Mark::Point(_))));
    Ok(())
}
```

Editing a program: `FoldProgram::insert_step`, `remove_step`, `replace_step` and `truncate_steps` (for undo) keep the hinges of the shape on their folds and return the hinges whose fold is gone. `symmetry(&program)` tells whether a program is symmetric to its mirror line, lists the pairs of folds, and names the first step that has no partner.

### Squash a flap, and choose where a tip opens

A squash fold is two steps: an inside reverse fold, then a fold. `squash` builds them from the hinge and folds them. A tip that can open at several places is refused with the places; the step then names one by a point of the paper on its spine.

```rust
use paper_fold::{
    Direction, FlapChoice, FoldError, FoldProgram, LineSpec, MirrorLine, Packet, Paper, PaperPoint, ReverseWay,
    Shape, Step, WhyNoSpine, fold, fold_step, squash,
};
use paper_geom::DVec2;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let all = FlapChoice::All;

    // A sheet folded in half along its long centre line. The top corner at
    // the fold is squashed on a hinge across the fold, 5 cm below the top.
    let in_half = Step::Fold {
        line: LineSpec::Through(at(0.105, 0.297), at(0.105, 0.0)),
        direction: Direction::Valley,
        flaps: all.clone(),
    };
    let folded = fold_step(&Packet::unfolded(Paper::A4_80)?, &in_half)?;
    let hinge = LineSpec::Through(at(0.0, 0.247), at(0.105, 0.247));
    let squashed = squash(&folded, &hinge, &all, Direction::Valley, None)?;
    assert!(matches!(squashed.steps, [Step::Reverse { way: ReverseWay::Inside, .. }, Step::Fold { .. }]));

    // The two steps are steps of a program like any other.
    let steps = [in_half.clone()].into_iter().chain(squashed.steps.clone()).collect();
    let program = FoldProgram { paper: Paper::A4_80, steps, shape: Shape::default(), mirror: MirrorLine::default() };
    assert_eq!(fold(&program)?, squashed.after);

    // In quarters, the first fold lies in two folded edges on one line, one
    // in the lower two layers and one in the upper two. The corner at their
    // end opens at either of them. The refusal lists both places.
    let across = Step::Fold {
        line: LineSpec::Through(at(0.0, 0.1485), at(0.105, 0.1485)),
        direction: Direction::Valley,
        flaps: all.clone(),
    };
    let quarters = fold_step(&folded, &across)?;
    let corner = |spine| Step::Reverse {
        line: LineSpec::Through(at(0.105, 0.03), at(0.075, 0.0)),
        way: ReverseWay::Inside,
        flaps: FlapChoice::All,
        spine,
    };
    let Err(FoldError::NoSpine { why: WhyNoSpine::Several, candidates, .. }) = fold_step(&quarters, &corner(None))
    else {
        return Err("the corner opens at two places".into());
    };
    assert_eq!(candidates.len(), 2);
    fold_step(&quarters, &corner(Some(candidates[0])))?;
    Ok(())
}
```

### Make a move with its mirror image

A move (D130) stores what generates its steps: a mirrored move stores one side, a squash its hinge. The engine derives the steps when it folds the move. A mirrored move makes twice the steps of its unit, so the count follows from the move alone; a step that is its own mirror image is stored as a single move.

```rust
use paper_fold::{
    Direction, FlapChoice, LineSpec, MirrorLine, Move, Packet, Paper, PaperPoint, Preset, Step, Unit, fold_move,
    regrouped, steps_of, with_mirror,
};
use paper_geom::DVec2;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let at = |x: f64, y: f64| PaperPoint(DVec2::new(x, y));
    let mirror = MirrorLine::LongCentreLine;
    let sheet = Packet::unfolded(Paper::A4_80)?;

    // The left top corner of the classic dart onto its centre line, with
    // its mirror image: one move, two derived steps.
    let corner = Step::Fold {
        line: LineSpec::EdgeOnto { moving: (at(0.105, 0.297), at(0.0, 0.297)), target: (at(0.105, 0.297), at(0.105, 0.0)) },
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let corners = Move::Mirrored(Unit::Step(corner));
    let made = fold_move(&sheet, &mirror, &corners)?;
    assert_eq!(made.step_count(), corners.step_count());
    let dart = Preset::ClassicDart.program();
    assert!(made.steps().eq(&dart.steps[1..3]));

    // A fold along the mirror line is its own mirror image: with "Mirror"
    // on it is stored as a single move.
    let in_half = Step::Fold {
        line: LineSpec::Through(at(0.105, 0.0), at(0.105, 0.297)),
        direction: Direction::Valley,
        flaps: FlapChoice::All,
    };
    let (stored, _) = with_mirror(&sheet, &mirror, Unit::Step(in_half))?;
    assert!(!stored.is_mirrored());

    // The flat steps of the dart group into five moves; the wings are
    // steps 6 and 7, the last move.
    let moves = regrouped(dart.paper, &dart.mirror, &dart.steps);
    assert_eq!(moves.len(), 5);
    assert_eq!(steps_of(&moves, 4), Some(6..8));
    Ok(())
}
```

### Load a preset, shape it, export it

```rust
use paper_fold::{Preset, build, fold, shape};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let program = Preset::ClassicDart.program();

    // Fold and shape in one call.
    let plane = build(&program)?;
    // 16 facets; each of the two trim bends cuts one of them in two.
    assert_eq!(plane.panels().len(), 18);
    // An A4 sheet of 80 g/m² weighs 4.99 g, folded or not.
    assert!((plane.mass() - 0.00499).abs() < 1e-5);

    // Or in two calls, to keep the flat packet.
    let packet = fold(&program)?;
    assert_eq!(shape(&packet, &program.shape)?, plane);

    // The crease pattern as a FOLD file, for Origami Simulator.
    let json = packet.to_fold_json();
    assert!(json.contains("\"edges_assignment\""));

    // Every preset has a name and a description for the player.
    for preset in Preset::ALL {
        println!("{}: {} ({:?})", preset.name(), preset.description(), preset.kind());
    }
    Ok(())
}
```

### Open the folds another way

`shape` runs on a packet, so trying another angle does not fold again. An impossible shape is refused with the step or bend that has to give way.

```rust
use paper_fold::{HingeAngle, Preset, Shape, ShapeError, fold, shape};
use paper_geom::Angle;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let program = Preset::ClassicDart.program();
    let packet = fold(&program)?;
    let opened = |step: usize, degrees: f64| HingeAngle { step, angle: Angle::from_degrees(degrees) };

    // Steps 6 and 7 are the wing folds. 180° is pressed flat, 90° is level.
    // 80° gives the wings 10° of dihedral.
    let dihedral = Shape { hinges: vec![opened(6, 80.0), opened(7, 80.0)], ..program.shape.clone() };
    assert!(shape(&packet, &dihedral).is_ok());

    // Step 1 folded a corner in. The later folds cross its crease.
    let corner = Shape { hinges: vec![opened(1, 90.0)], ..program.shape.clone() };
    assert!(matches!(shape(&packet, &corner), Err(ShapeError::Locked { step: 1, by: Some(_) })));
    Ok(())
}
```

### Read a program from text

`parse_program` checks every number before anything is folded.

```rust
use paper_fold::{ParseError, parse_program};

let text = "(
    paper: (size: (width: 0.0, height: 0.297), grammage: 80.0, thickness: 0.1),
    steps: [],
    shape: (hinges: [], bends: []),
)";
let error = parse_program(text).unwrap_err();
assert!(matches!(error, ParseError::Invalid(_)));
assert_eq!(error.to_string(), "the paper: a sheet of 0 m by 0.297 m: each side must be between 0.02 m and 2 m");
```

## Reference

### The fold program file

A fold program is stored as [RON](https://github.com/ron-rs/ron) text, the format of the preset files in [`presets/`](presets/) and of saved planes. A complete example, a glider with three folds:

```ron
// The sheet folded in half, with a wing folded down on each side.
(
    paper: (
        size: (width: 0.21, height: 0.297),  // metres
        grammage: 80.0,                      // g/m²
        thickness: 0.1,                      // millimetres
    ),
    steps: [
        // 0: Fold in half, the left edge onto the right edge.
        Fold(
            line: EdgeOnto(
                moving: (((0.0, 0.0)), ((0.0, 0.297))),
                target: (((0.21, 0.0)), ((0.21, 0.297))),
            ),
            direction: Valley,
            flaps: All,
        ),
        // 1: Fold the upper wing over, 25 mm from the centre fold. The line
        // runs through two points of the left half of the sheet, which is
        // the upper layer now. Flap 0 is that layer.
        Fold(
            line: Through(((0.08, 0.297)), ((0.08, 0.0))),
            direction: Valley,
            flaps: Only([0]),
        ),
        // 2: Fold the lower wing the other way, behind the packet.
        Fold(
            line: Through(((0.13, 0.297)), ((0.13, 0.0))),
            direction: Mountain,
            flaps: All,
        ),
    ],
    shape: (
        // Open both wings level, at a right angle to the keel.
        hinges: [
            (step: 1, angle: 90.0),
            (step: 2, angle: 90.0),
        ],
        // Bend a triangle at the trailing edge of each wing up by 15°, as an
        // elevator: 70 mm along the edge and 30 mm deep. On the packet the
        // wings open in opposite directions, so one bend is a valley and the
        // other a mountain. Along these lines flap 0 is the upper wing,
        // flap 1 the keel and flap 2 the lower wing.
        bends: [
            (line: Through(((0.07, 0.0)), ((0.0, 0.03))), direction: Valley, angle: 15.0, flaps: Only([0])),
            (line: Through(((0.14, 0.0)), ((0.21, 0.03))), direction: Mountain, angle: 15.0, flaps: Only([2])),
        ],
        // The axis runs along the lower wing fold toward the top of the
        // sheet, which is the nose. The keel lies left of it on the packet
        // and hangs below the wings, so up is to the right of the axis.
        orientation: (
            axis: Through(((0.13, 0.0)), ((0.13, 0.297))),
            up: RightOfAxis,
        ),
    ),
)
```

A test builds this example, so it stays true.

| Field | Meaning |
|---|---|
| `paper.size` | Width and height of the sheet in metres, each from 0.02 to 2 |
| `paper.grammage` | Paper weight in g/m², from 10 to 2000 |
| `paper.thickness` | In millimetres, from 0.01 to 5 |
| `steps` | `Crease(line)` folds and unfolds again: it leaves a guide line and new landmarks. `Fold(line, direction, flaps)` folds flaps by 180° and presses them flat, on top of all paper or under it. `Tuck(line, direction, flaps)` folds them the same way into a pocket: right onto the paper they hang on, or right under it; the layers on that paper stay on top. `Reverse(line, way, flaps, spine)` reverses the tip of a flap folded onto itself along a spine: `way` is `Inside` (the tip goes between the layers; the line meets the spine of the tip at 90° or less) or `Outside` (the tip wraps around them; 90° or more). `spine` is `Some(point)`, a point of the paper on the spine, where the tip can open at several places; it may be left out and is then `None`. In every step the paper on the left of the line moves. A squash fold is a `Reverse` and a `Fold`; `squash` builds the two. |
| `direction` | `Valley`: the flap comes up toward the viewer and lands on top. `Mountain`: it goes down and lands underneath. |
| `flaps` | `All`, or `Only([numbers])` of the flaps on the left of the line, counted from the top of the packet |
| `shape.hinges` | Opens the fold of a step to an angle in degrees: 180 is pressed flat, 0 is fully opened. `step` is the position in `steps`, counted from 0. Paper that no fold and no bend moved keeps its place. If the folds and bends moved every facet, the lowest of the facets that the fewest of them moved keeps it, whatever the hinges list and at whatever angles. |
| `shape.bends` | A bend along a new line that is never pressed flat; 0° is not bent. `flaps` may be left out and is then `All`. |
| `mirror` | The line that the two halves of the plane mirror across: `LongCentreLine`, or `Through(a, b)` for two points of the paper. May be left out and is then `LongCentreLine`. |
| `shape.orientation` | `axis`: a line on the flat packet from the tail toward the nose; its first point is the origin of the plane. `up`: `TowardViewer`, `AwayFromViewer`, `LeftOfAxis`, `RightOfAxis`, or `Turned(pitch: .., roll: ..)` in degrees for a plane whose upper side lies none of these ways (a plane folded by hand; the four names are the cases without pitch and with a roll of 0°, 180°, 90° and -90°). May be left out: the nose is then toward `+y` of the sheet, its front up. |

A line is one of five constructions. A point of the paper is written `((x, y))`, in metres from the bottom left corner of the unfolded sheet.

| Line | Meaning |
|---|---|
| `Through(a, b)` | The line through two points of the paper, directed from `a` to `b` |
| `PointOnto(moving: a, target: b)` | The fold that puts point `a` on point `b` |
| `EdgeOnto(moving: (a, b), target: (c, d))` | The fold that lays the edge from `a` to `b` on the line of the edge from `c` to `d`, on the part where that edge lies. The order of the points of an edge does not matter. |
| `Free(point: (x, y), direction: degrees)` | A line through a place on the packet (not a point of the paper), at an angle from the `+x` axis |
| `Aligned(pair: (first, second), lands: p)` | A line fixed by two alignments, each `OnFold(p)`, `LineOntoItself((a, b))`, `PointOntoLine(point: p, line: (a, b))` or `LineOntoPoint(line: (a, b), point: p)`: the axioms O4 to O7. Of the lines that meet both, the one whose moving feature lands nearest to `lands`, within 1 mm. A pair that can never fix a line is refused when the file is read. See [lines from two alignments](../../docs/folding/aligned-lines.md). |

The paper on the **left** of the line moves. `PointOnto` and `EdgeOnto` direct their line so that the `moving` point or edge is on the left.

A point within 0.01 mm of a corner means the corner. A line that passes a corner within 0.01 mm is moved onto the corner, if the moved line stays within 0.01 mm of the constructed line over the whole packet; if it does not, the step is refused as `Sliver`. Only the layers that a fold moves count for this: a layer that stays gets no crease, so the line may pass its corners and cut across its tips as it likes. (A crease step marks every layer it crosses, so there all layers count.) The same holds beside a guide line that a crease step left: a line that passes the end or crossing of a guide line within 0.01 mm is moved onto it, and a line that leaves a piece narrower than 0.01 mm between itself and a guide line is refused as `NearGuide`. So coordinates with five decimals are exact enough, and a fold puts every point of the paper within 0.02 mm of the place its construction asks for. With `PointOnto`, the moving point lands within 0.02 mm of the target.

### Preset planes

`Preset::ALL` lists them. Each is a file in [`presets/`](presets/) whose head comment names the source of the fold sequence and what is uncertain in it. One line in `src/preset.rs` registers a file.

| `Preset` | `id()` | Kind | Paper |
|---|---|---|---|
| `ClassicDart` | `classic_dart` | Dart | A4, 80 g/m² |
| `NakamuraLock` | `nakamura_lock` | Glider | A4, 80 g/m² |
| `TheStable` | `the_stable` | Glider | US Letter, 75 g/m² |
| `TheBasic` | `the_basic` | Glider | US Letter, 75 g/m² |
| `HeavyNosed` | `heavy_nosed` | Dart | US Letter, 75 g/m² |
| `TheChamp` | `the_champ` | Glider | US Letter, 90 g/m² |
| `Suzanne` | `suzanne` | Glider | A4, 100 g/m² |
| `FrontFour` | `front_four` | Glider | US Letter, 80 g/m² |

`Preset::program()` returns the fold program, `name()` and `description()` the texts for the player, `paper()` the sheet, and `Preset::from_id` finds a preset by its file name.

### Errors

Reading a program: `parse_program` returns a `ParseError`.

| Error | Meaning |
|---|---|
| `ParseError::Syntax` | The text is not RON or not of the shape of a fold program. The message names line and column. |
| `ParseError::Invalid(ProgramError)` | A number is out of range, see below |
| `ProgramError::Paper(PaperError)` | `Size`, `Grammage` or `Thickness`: the sheet is outside the ranges above, or a number is not finite |
| `ProgramError::Step { step, error }`, `Bend { bend, error }`, `Orientation(error)` | A line of that step, bend or of the axis can never be built. The `LineError` says why: `PointOffSheet`, `FreePointTooFar` (more than 10 km from the origin), `DirectionNotFinite`. |
| `ProgramError::HingeAngle { step }`, `BendAngle { bend }` | The angle is not a finite number |
| `ProgramError::TooLong { count }` | More than 1000 steps, hinges and bends together |
| `ProgramError::MirrorLine(error)`, `NoMirrorLine` | A point of the mirror line lies off the sheet, or its two points coincide |

Folding: `fold_step` and `preview_step` return a `FoldError`. A field `at` is a `Location`: a facet of the packet before the step and a point or segment on the sheet; `at.on_packet(&packet)` gives the place on the packet. `fold` wraps it as `FoldFailure::Step { step, error }` with the position of the step, or returns `FoldFailure::Paper(PaperError)` for a sheet out of range.

| `FoldError` | Meaning |
|---|---|
| `LineUndefined` | The construction gives no line: two of its points coincide or lie off the sheet, the two edges of an `EdgeOnto` lie on one line, or a number is out of range |
| `Unaligned(Unaligned)` | An `Aligned` line does not exist here: `Parallel` (O7 with parallel lines), `Dependent` (the two alignments are one condition on this packet), `NoLine`, `NoneNear { nearest }` (no line lands within 1 mm of `lands`), `TwoNear` (two lines land equally near) |
| `LineMissesPaper` | No paper would move, or all of it: the line passes beside the packet or along its edge |
| `Sliver { at, instead }` | The line would cut a piece narrower than 0.01 mm off a layer that the fold moves: it runs along an edge at a very small angle, or passes several corners closely and no line within 0.01 mm of it goes through all of them |
| `NearGuide { guide, at, instead }` | The line runs a hair beside the guide line of step `guide`: it would leave a piece of the crease pattern narrower than 0.01 mm. `instead` is the guide line itself, if the step can fold along it. Not for bends. |
| `NoSuchFlap { index }` | `Only` names a flap that the line does not have |
| `NoFlapChosen` | `Only` with an empty list |
| `WouldTear { at, held_by }` | A moving facet is joined to the facet `held_by`, which stays, along the edge `at`, away from the fold line. Whole flaps never tear. |
| `Blocked { by, at }` | The facet at position `by` lies in the way: on top of the flap for a valley fold, under it for a mountain fold. `at` is a point of the flap that it covers. A tuck or a half of a reverse fold may pass a layer that stays on the same side of it, such as the roof of a pocket. |
| `TooThick { layers, at }` | The flap is too narrow to fold that many layers: it must reach 3 times `layers × thickness` past the line. `at` is the stretch of the line where the layers lie on each other. |
| `TooManyFacets { facets }` | The fold or bend would cut the paper into more than `Packet::MAX_FACETS` (2,000) facets. The limit keeps a fold step below about 6 ms; the presets have 8 to 64 facets. |
| `PassesThrough { by, at }` | A tuck or reverse fold would put the paper of facet `by` through paper: between the layers of a fold whose crease it runs across, or two folds through each other. `at` is a stretch of that crease. A reverse fold the wrong way for its angle ends here. If the two halves of a reverse fold would have to lie on both sides of facet `by`, `at` is a point of it. |
| `NoSpine { at, why, candidates }` | The tip of a reverse fold does not open at one spine at the line, or not at the spine that the step names. `why` is a `WhyNoSpine` and says what `at` names: `NoFold` (no fold of the tip runs to the line; a point of the tip), `Several` (the tip can open at several places, the step names none, and the other rules of a step do not decide: no place folds, or two fold to different paper; the spine of the second), `HeldShut` (paper that would have to go with both sides holds the tip shut; a point of that paper), `LooseLayer` (a layer lies in the opening and the paper does not say its side: the step folds with it on either side or on neither, or more than three layers lie there; a point of it), `SideNotHeld` (a side is not joined to paper that stays along the line; a point of it). `candidates` holds a point of the paper on the spine of each place where the rule of the spine lets the tip open, ordered by x, then y. A step that names one as its `spine` opens the tip there; the other rules of a step can still refuse it, so a screen previews each. Without a name the step folds where exactly one place folds, or all that fold give the same paper. |

Squash folds: `squash` returns a `SquashError`. `Flap(FoldError)`: the paper at the hinge is no flap to squash; a `NoSpine` in it lists the spines to choose from. `Open(StepRefused)`: the reverse fold is refused, by the engine (`Refused { step, error }`) or because no choice of flaps on its line moves the flap and nothing else (`NoSuchFlaps`). `Flatten { open, refused }`: the fold over the hinge is refused. A hinge built on paper that the reverse fold moves is no error: the second step states it as a free line where it lay.

Moves (D130): `fold_move` returns a `MoveError`, one variant per kind of move: `Step`, `Pair`, `Squash`, `SquashPair`. `with_mirror` of a squash also returns `PartlyMirrored { paired, steps }` when, in the squash made once, one step has a partner and the other is its own mirror image. `MoveError::step()` names the refused step within the move. `run` stops at the first refused move (`Run::stopped`, a `RefusedMove`). `fold_moves` and `ungrouped` return a `MoveFailure`; `ungrouped` returns `NoSuchMove { at, count }` for a position past the end of the list.

Shaping: `shape` returns a `ShapeError`.

| `ShapeError` | Meaning |
|---|---|
| `NotAFold { step }` | A hinge names a step that does not exist or is a `Crease` |
| `DuplicateHinge { step }` | Two hinges open the same step |
| `HingeAngleOutOfRange { step }`, `BendAngleOutOfRange { bend }` | The angle is not between 0° and 180° |
| `Locked { step, by }` | The fold cannot open (a reverse fold never opens, for its halves fold opposite ways along its crease: `by` is `None`, or the earliest later fold that moved a part of the paper at its crease; the fold of its spine is locked by it); `by` is the step of the fold that holds it, if one fold does: a later fold crossed its crease, folded it onto itself, or folded its flap into other paper. Also given when two opened folds would each turn a part of the other's flap. A later fold locks a crease only while it is closed: a hinge at exactly 0° is unfolded on the flat packet first, the latest such fold first, and the other folds open on the packet as it lies then. |
| `LaidFlat { step }` | A later fold along the same line folded the flap back. There is no fold left to open. |
| `Collides { step, at }`, `BendCollides { bend, at }` | In the requested shape, the flap of this fold or bend passes through other paper. `at` is a place on that paper, on the packet as folded. |
| `Bend { bend, error }` | The line of the bend cannot be folded; `error` is a `FoldError` |
| `BendCrosses { bend }` | The bend would turn a part of an opened flap or of an earlier bend's flap |
| `Orientation(error)` | The axis is no line; `error` is a `FoldError` |
| `Panel(error)` | An internal error: a panel came out invalid. It points to a defect of this crate. |

`build` returns a `BuildError`, which is a `FoldFailure` or a `ShapeError`.

Mirrored folds: `partner` and `partner_bend` return a `NoPartner`, `fold_pair` a `PairError`.

| Error | Meaning |
|---|---|
| `NoPartner::OnMirrorLine`, `OwnMirrorImage` | The fold is symmetric alone and is made once: its crease on the sheet lies on the mirror line, or is its own mirror image. `fold_pair` folds it alone. A fold along the mirror line of the packet that creases one flap only is neither: its crease lies on that flap, away from the mirror line of the sheet. |
| `NoPartner::PacketNotSymmetric { at }` | The packet does not lie symmetric to the mirror line: a fold made earlier has no partner and is not its own mirror image, judged on the sheet as `symmetry` judges it. `at` is a stretch of that fold's crease. |
| `NoPartner::NoSuchFlaps` | No choice of flaps moves exactly the mirror image of the paper that the fold moves |
| `NoPartner::NotAMirrorImage` | The fold moves paper that the construction of its partner stands on, so the mirrored construction gives another crease |
| `NoPartner::NoMirrorLine`, `Refused(error)` | The mirror line is no line; the fold itself is refused |
| `PairError::First(error)` | The fold itself is refused |
| `PairError::Partner { partner, error }` | The fold can be made, its partner cannot. Neither is made. |
| `PairError::NoPartner(why)` | There is no partner, and the fold is not symmetric alone |

Editing: `insert_step`, `remove_step` and `replace_step` return `NoSuchStep { step, steps }` for a position that the program does not have.

## How to test

```sh
cargo test -p paper-fold                 # everything below except the long runs, a few seconds
cargo test -p paper-fold -- --ignored    # the long runs, some minutes
```

| Tests | What they cover |
|---|---|
| `tests/folding.rs`, `tests/shaping.rs` | The public API: each line construction, each fold rule and each shape rule with a test that triggers its error |
| `tests/fold_screen.rs` | What the fold screen asks: landmarks with kind and place, the layers at a point, a snapped line, the preview of a fold, the place in each refusal, editing the steps of a program |
| `tests/mirroring.rs` | Mirrored folds: every preset is symmetric and folds one side at a time, the two programs with a lone fold name it, the partner in an open and in a folded packet, a refused pair, folds and bends along the mirror line of the packet judged on the sheet |
| `tests/corpus.rs` | Every preset and every program in `tests/corpus/` against its entry in `tests/corpus/manifest.ron`: it builds, with a given number of folds, symmetry and centre of mass, or it is refused with a given error |
| `src/tests/fuzz.rs` | The fuzz test: random programs of folds, creases, tucks and reverse folds built from landmarks, with random flap choices, hinge angles and bends. After every step it checks area, torn creases, the order of the layers (with code of its own in `src/tests/layering.rs`: it samples every crease and tests the noncrossing conditions on the layer heights), Maekawa and Kawasaki, the kind of the crease the step recorded, and that the paper was folded along the line the step asks for, within 0.02 mm; after every shape that the panels are valid, weigh one sheet and share no place. Each program reads back from its text as the same program and folds to the same packet. The long run folds 20,000 programs. `PAPER_FOLD_FUZZ_SEED=<number>` chooses other programs. Two more random tests: runs of `fold_pair` always leave a program that `symmetry` calls symmetric; and every preset and random programs, bent by 0.001°, keep the parts of each facet within 0.01 paper thicknesses of each other (one height per facet). |
| `src/preset.rs` | Every preset, and any angle, reads back from its text as itself |
| `tests/fuzz_findings/` | Programs that an earlier fuzz run failed on, replayed by `fuzz_findings_stay_fixed` |
| `tests/timing.rs` | One panel per facet. The crease pattern of a grid of 80 by 80 creases is found in about a second in a test build (0.1 s in a release build, for 20,008 landmarks and 12,960 creases). The long run prints the times of the dart and of programs with more than 1000 facets: `cargo test -p paper-fold --release --test timing -- --ignored --nocapture`. |
| `src/tests.rs` | A property test over legal sequences of folds, tucks and reverse folds (after every step the checks of the fuzz test; mass, the program read back from text), the dart preset against the dart fixture, the tear rule |
| `src/tests/spine.rs` | The rule of the reverse fold (D110): the same paper folded in another order reverses the same way, a nose that opens at three places and folds at each by name, each reason of `NoSpine`, a layer in the opening that folds on one side or on either, a tip that folds at one of its places, the name in a file and in a mirrored step, the same pile listed in another order (100 random programs), and 150 random programs compared with the rule before D110, with every reverse fold and squash fold checked as in the fuzz test. The long run does both on 1,500 programs and pins every count, in about two minutes: `cargo test --release -p paper-fold --lib -- --ignored random_reverse listed_in_another_order` |
| `src/tests/squash.rs` | The squash fold as two steps: the square base, a slanted hinge, the squash folds of the Sky King, the Zero Fighter, the Suzy Lock and the Boomerang, a dart nose, a squash that the first design tore, a hinge that the reverse fold moves, the steps as a program |
| `src/moves/tests.rs` | Moves (D130): `squash` against the Zero Fighter's stored steps 18 and 19 (step 19 exact, step 18 in its last digits only), its squash refused with "Mirror" on, a mirrored squash of four steps that groups again; every program of `presets/`, `tests/corpus/`, `tests/fuzz_findings/` and `tests/flat/` grouped by `regrouped`, which must derive exactly its steps and its packet and ungroup to it again; property tests: a move makes as many steps as it counts, a mirrored step that needs no partner is refused, random programs made as the fold screen makes them group and ungroup to their steps |
| `tests/flat/` | The eight presets and the Zero Fighter as flat lists of steps, kept before step B2 stores moves: the reference for the rewritten files |
| `src/tests/moves.rs` | Tucks and reverse folds worked out by hand: layer order, place of the tip, crease kinds, each new error, the waterbomb base with mirrored reverse folds, a reverse fold that cannot open and the angle of its fin, the partner of a tuck on paper folded along the mirror line, a reverse fold along the mirror line as its own mirror image |
| This README | `cargo test` compiles and runs the Rust examples above and builds the example file |

To add a preset: put the file in `presets/`, add its line to the table in `src/preset.rs`, and add its entry to `tests/corpus/manifest.ron`. Two tests fail until both are done.

### Prove that a refactoring changes no result

The example `examples/engine_dump.rs` prints every answer of the public API for every preset, corpus and fuzz-finding program and for 400 random programs, with floats written exactly. For each step it prints the line, the flaps, the partner, the pair and the preview; the squash fold at the line of every fold step and, where a reverse fold is followed by a fold, the squash those two steps may be; then the packet, its shapes and its symmetry. It does not call the moves (`fold_move`, `with_mirror`, `regrouped`): they are built on these functions, and their own tests compare them with the stored steps. Dump before the change and after each commit, and compare the two files byte for byte:

```sh
cargo run --release -p paper-fold --example engine_dump -- before.txt
# change the code
cargo run --release -p paper-fold --example engine_dump -- after.txt
cmp before.txt after.txt
```

The file is about 95 MB; the run takes about two minutes. A change that is meant to change results shows up here too, which helps to see what it changed.
