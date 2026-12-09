# paper-fold

Folds a sheet of paper into a plane. The crate takes a **fold program** (the paper, a list of fold steps, and how the folded packet is opened into a 3D shape) and returns the plane as flat panels in space. It also holds the preset planes and reads and checks fold program files.

The crate is pure: no I/O, no state, no randomness. It depends on [`paper-geom`](../paper-geom/README.md) for lines, polygons and units. The flight simulation (`paper-flight`), the renderer (`paper-render`) and the app consume its output type, `PlaneGeometry`. Why the model is built this way is explained in [docs/folding](../../docs/folding/README.md), decisions D5 to D9; this page says how to use it.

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

| Module | Content |
|---|---|
| `paper` | `Paper`, `SheetSize` and the ranges a paper must lie in |
| `program` | `FoldProgram`, `Step`, `LineSpec`, `FlapChoice`, `Shape`, `Bend`, `Orientation`, and `FoldProgram::validate` |
| `preset` | `Preset`, the planes that ship with the game, and `parse_program` |
| `packet` | `Packet`, `Facet`, `fold_step`, `fold`, `build`, `resolve_line`, `flaps`, `FoldError` |
| `split` | Cuts the facets along a fold line and groups them into flaps |
| `shape` | `shape`: opens folds and bends, places every facet in space, `ShapeError` |
| `stack` | The height of each facet in the pile of layers |
| `collide` | The check that no paper passes through other paper |
| `geometry` | `PlaneGeometry`, `Panel`: the output |
| `crease_pattern`, `fold_file` | The creases on the unfolded sheet, and their export as a FOLD file |
| `fixtures` | Three hand-made planes for the tests of other crates |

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
| `steps` | `Crease(line)` folds and unfolds again: it leaves a guide line and new landmarks. `Fold(line, direction, flaps)` folds flaps by 180° and presses them flat. |
| `direction` | `Valley`: the flap comes up toward the viewer and lands on top. `Mountain`: it goes down and lands underneath. |
| `flaps` | `All`, or `Only([numbers])` of the flaps on the left of the line, counted from the top of the packet |
| `shape.hinges` | Opens the fold of a step to an angle in degrees: 180 is pressed flat, 0 is fully opened. `step` is the position in `steps`, counted from 0. |
| `shape.bends` | A bend along a new line that is never pressed flat; 0° is not bent. `flaps` may be left out and is then `All`. |
| `shape.orientation` | `axis`: a line on the flat packet from the tail toward the nose; its first point is the origin of the plane. `up`: `TowardViewer`, `AwayFromViewer`, `LeftOfAxis` or `RightOfAxis`. May be left out: the nose is then toward `+y` of the sheet, its front up. |

A line is one of four constructions. A point of the paper is written `((x, y))`, in metres from the bottom left corner of the unfolded sheet.

| Line | Meaning |
|---|---|
| `Through(a, b)` | The line through two points of the paper, directed from `a` to `b` |
| `PointOnto(moving: a, target: b)` | The fold that puts point `a` on point `b` |
| `EdgeOnto(moving: (a, b), target: (c, d))` | The fold that lays the edge from `a` to `b` on the line of the edge from `c` to `d`, on the part where that edge lies. The order of the points of an edge does not matter. |
| `Free(point: (x, y), direction: degrees)` | A line through a place on the packet (not a point of the paper), at an angle from the `+x` axis |

The paper on the **left** of the line moves. `PointOnto` and `EdgeOnto` direct their line so that the `moving` point or edge is on the left.

A point within 0.01 mm of a corner means the corner. A line that passes a corner within 0.01 mm is moved onto the corner, if the moved line stays within 0.01 mm of the constructed line over the whole packet; if it does not, the step is refused as `Sliver`. Only the layers that a fold moves count for this: a layer that stays gets no crease, so the line may pass its corners and cut across its tips as it likes. (A crease step marks every layer it crosses, so there all layers count.) So coordinates with five decimals are exact enough, and a fold puts every point of the paper within 0.02 mm of the place its construction asks for. With `PointOnto`, the moving point lands within 0.02 mm of the target.

### Preset planes

`Preset::ALL` lists them. Each is a file in [`presets/`](presets/) whose head comment names the source of the fold sequence and what is uncertain in it. One line in `src/preset.rs` registers a file.

| `Preset` | `id()` | Kind | Paper |
|---|---|---|---|
| `ClassicDart` | `classic_dart` | Dart | A4, 80 g/m² |
| `NakamuraLock` | `nakamura_lock` | Glider | A4, 80 g/m² |
| `TheStable` | `the_stable` | Glider | US Letter, 75 g/m² |
| `TheBasic` | `the_basic` | Dart | US Letter, 75 g/m² |
| `HeavyNosed` | `heavy_nosed` | Dart | A4, 75 g/m² |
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

Folding: `fold_step` returns a `FoldError`. `fold` wraps it as `FoldFailure::Step { step, error }` with the position of the step, or returns `FoldFailure::Paper(PaperError)` for a sheet out of range.

| `FoldError` | Meaning |
|---|---|
| `LineUndefined` | The construction gives no line: two of its points coincide or lie off the sheet, the two edges of an `EdgeOnto` lie on one line, or a number is out of range |
| `LineMissesPaper` | No paper would move, or all of it: the line passes beside the packet or along its edge |
| `Sliver` | The line would cut a piece narrower than 0.01 mm off a layer that the fold moves: it runs along an edge at a very small angle, or passes several corners closely and no line within 0.01 mm of it goes through all of them |
| `NoSuchFlap { index }` | `Only` names a flap that the line does not have |
| `NoFlapChosen` | `Only` with an empty list |
| `WouldTear` | A moving facet is joined to one that stays, away from the fold line. Whole flaps never tear. |
| `Blocked { by }` | The facet at position `by` lies in the way: on top of the flap for a valley fold, under it for a mountain fold |
| `TooThick { layers }` | The flap is too narrow to fold that many layers: it must reach 3 times `layers × thickness` past the line |
| `TooManyFacets { facets }` | The fold or bend would cut the paper into more than `Packet::MAX_FACETS` (2,000) facets. The limit keeps a fold step below about 6 ms; the presets have 8 to 64 facets. |

Shaping: `shape` returns a `ShapeError`.

| `ShapeError` | Meaning |
|---|---|
| `NotAFold { step }` | A hinge names a step that does not exist or is a `Crease` |
| `DuplicateHinge { step }` | Two hinges open the same step |
| `HingeAngleOutOfRange { step }`, `BendAngleOutOfRange { bend }` | The angle is not between 0° and 180° |
| `Locked { step }` | The fold cannot open: a later fold crossed its crease, folded it onto itself, or folded its flap into other paper. Also given when two opened folds would each turn a part of the other's flap. A later fold locks a crease only while it is closed: a hinge at exactly 0° is unfolded on the flat packet first, the latest such fold first, and the other folds open on the packet as it lies then. |
| `LaidFlat { step }` | A later fold along the same line folded the flap back. There is no fold left to open. |
| `Collides { step }`, `BendCollides { bend }` | In the requested shape, the flap of this fold or bend passes through other paper |
| `Bend { bend, error }` | The line of the bend cannot be folded; `error` is a `FoldError` |
| `BendCrosses { bend }` | The bend would turn a part of an opened flap or of an earlier bend's flap |
| `Orientation(error)` | The axis is no line; `error` is a `FoldError` |
| `Panel(error)` | An internal error: a panel came out invalid. It points to a defect of this crate. |

`build` returns a `BuildError`, which is a `FoldFailure` or a `ShapeError`.

## How to test

```sh
cargo test -p paper-fold                 # everything below except the long runs, a few seconds
cargo test -p paper-fold -- --ignored    # the long runs, some minutes
```

| Tests | What they cover |
|---|---|
| `tests/folding.rs`, `tests/shaping.rs` | The public API: each line construction, each fold rule and each shape rule with a test that triggers its error |
| `tests/corpus.rs` | Every preset and every program in `tests/corpus/` against its entry in `tests/corpus/manifest.ron`: it builds, with a given number of folds, symmetry and centre of mass, or it is refused with a given error |
| `src/tests/fuzz.rs` | The fuzz test: random programs built from landmarks, with random flap choices, hinge angles and bends. After every step it checks area, torn creases, Maekawa and Kawasaki, and that the paper was folded along the line the step asks for, within 0.02 mm; after every shape that the panels are valid, weigh one sheet and share no place. The long run folds 20,000 programs. `PAPER_FOLD_FUZZ_SEED=<number>` chooses other programs. |
| `tests/fuzz_findings/` | Programs that an earlier fuzz run failed on, replayed by `fuzz_findings_stay_fixed` |
| `tests/timing.rs` | One panel per facet. The crease pattern of a grid of 80 by 80 creases is found in about a second in a test build (40 ms in a release build). The long run prints the times of the dart and of programs with more than 1000 facets: `cargo test -p paper-fold --release --test timing -- --ignored --nocapture`. |
| `src/tests.rs` | A property test over legal fold sequences, the dart preset against the dart fixture, the tear rule |
| This README | `cargo test` compiles and runs the Rust examples above and builds the example file |

To add a preset: put the file in `presets/`, add its line to the table in `src/preset.rs`, and add its entry to `tests/corpus/manifest.ron`. Two tests fail until both are done.
