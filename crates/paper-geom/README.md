# paper-geom

Plane geometry for folding paper: directed lines, rigid motions, convex polygons and the unit types for angles, grammage and thickness. It also holds the one description of the hall, `HALL`, which the flight and the picture both use ([D93](../../docs/flight/README.md#d93-one-hall-for-the-flight-and-the-picture)). Every other crate builds on it. It depends on no other workspace crate, only on `glam`, `serde` and `thiserror`.

The crate is pure: no I/O, no state, no randomness. The reasons for this layout are in [architecture](../../docs/architecture/README.md) and [folding](../../docs/folding/README.md).

## Architecture

| Module | Content |
| --- | --- |
| `line` | `Line2`, a directed line, and `Side`, where a point lies relative to it |
| `isometry` | `Isometry2`, a rigid motion with an optional mirror |
| `polygon` | `ConvexPolygon`, its `split` along a line, `Split` and `PolygonError` |
| `units` | `Angle`, `Grammage`, `Thickness` |
| `hall` | `Hall` and `Beam`, the size of the hall and of its arches and purlins, and `HALL`, the hall the program uses |

The crate root also holds the three tolerances and re-exports the `glam` types `DVec2`, `DVec3`, `DMat2`, `DMat3` and `DQuat`. Other crates import these from `paper_geom`, so the whole workspace uses one `glam` version.

Main types:

- **`Line2`** has a point and a unit direction. Its fields are private, so the direction always has length 1.
- **`Isometry2`** is an orthogonal 2x2 matrix plus a shift. A facet of folded paper keeps its shape, so one `Isometry2` places it in the packet. `is_mirrored` is true when the paper lies face down.
- **`ConvexPolygon`** is a list of corners. The constructor checks the invariants (see below), so every value is valid.
- **`Split`** holds the `left` and `right` part of a cut. A part is `None` if the polygon lies entirely on the other side.
- **`PolygonError`** says why a list of points is not a polygon: `TooFewVertices`, `NoArea` or `NotConvex`.
- **`LENGTH_EPS`** (1e-9 m): two points closer than this are the same point, and a point closer to a line than this is `Side::On`.
- **`AREA_EPS`** (1e-12 m²): a polygon with less area is empty. `split` drops parts below it.
- **`PARALLEL_EPS`** (1e-12, the sine of an angle): a line and a polygon edge with a smaller sine between them are parallel. `line_interval` uses it. Across a sheet 0.3 m wide two such lines drift apart by less than a picometre.

Conventions:

- **Directed lines.** A `Line2` has a direction. Its left side is where `signed_distance` is positive. Fold code relies on this: the paper on the left of a fold line moves. `reversed` swaps the sides.
- **Counter-clockwise polygons.** `ConvexPolygon::new` accepts corners in either order and turns them counter-clockwise. The inside is on the left of every edge. `transformed` keeps the order counter-clockwise, also for a mirror.
- **Convex only.** A polygon has at least three distinct corners, is convex and has an area above `AREA_EPS`. A straight cut of a convex polygon gives convex parts, so folding never leaves this set.
- **Units.** Everything is SI and `f64`: metres, square metres, kilograms per square metre, radians. One exception: `Angle` stores degrees, the unit of the files, so that an angle read from a file is exactly the number written; `radians()` converts on use.
- **Serialization.** Only `Angle`, `Grammage` and `Thickness` implement serde. They write a plain number in the unit people use: degrees, g/m² and millimetres. Reading rejects non-finite values, and for `Grammage` and `Thickness` also values that are not positive. `Line2`, `Isometry2` and `ConvexPolygon` are not serializable: the fold program is the only stored state.

## Usage

Which side of a line a point lies on:

```rust
use paper_geom::{DVec2, Line2, Side};

// The x axis, directed along +x: its left side is y > 0.
let axis = Line2::through(DVec2::ZERO, DVec2::X).unwrap();
assert_eq!(axis.side(DVec2::new(0.1, 0.05)), Side::Left);
assert_eq!(axis.side(DVec2::new(0.1, -0.05)), Side::Right);
assert_eq!(axis.side(DVec2::new(0.1, 0.0)), Side::On);
assert_eq!(axis.signed_distance(DVec2::new(0.1, 0.05)), 0.05);

// Reversing the line swaps the sides.
assert_eq!(axis.reversed().side(DVec2::new(0.1, 0.05)), Side::Right);
```

The fold line that puts one point onto another, and the mirror image of a point:

```rust
use paper_geom::{DVec2, Line2, Side};

// Fold the corner of an A4 sheet onto the other corner of the short edge.
let corner = DVec2::ZERO;
let target = DVec2::new(0.210, 0.0);
let fold = Line2::bisector(corner, target).unwrap();

// The moving point lies on the left, the paper on the left moves.
assert_eq!(fold.side(corner), Side::Left);
// The fold runs through the middle of the edge, along +y.
assert!(fold.point().distance(DVec2::new(0.105, 0.0)) < 1e-12);
assert!(fold.dir().distance(DVec2::Y) < 1e-12);
// Reflecting across the fold puts the corner onto the target.
assert!(fold.reflect(corner).distance(target) < 1e-12);

// Coincident points have no fold line.
assert!(Line2::bisector(corner, corner).is_none());
```

Splitting an A4 sheet (0.210 m by 0.297 m) and checking that the areas add up:

```rust
use paper_geom::{ConvexPolygon, DVec2, Line2};

let sheet = ConvexPolygon::rect(0.210, 0.297);
let fold = Line2::bisector(DVec2::ZERO, DVec2::new(0.210, 0.0)).unwrap();

let split = sheet.split(&fold);
let left = split.left.expect("the fold crosses the sheet");
let right = split.right.expect("the fold crosses the sheet");

assert!((left.area() - 0.105 * 0.297).abs() < 1e-12);
assert!((left.area() + right.area() - sheet.area()).abs() < 1e-12);
// Both parts have four corners: the cut leaves two rectangles.
assert_eq!(left.vertices().len(), 4);
assert_eq!(right.vertices().len(), 4);

// A line beside the sheet leaves one part empty: the sheet is left of x = 1.
let outside = Line2::new(DVec2::new(1.0, 0.0), DVec2::Y).unwrap();
assert!(sheet.split(&outside).right.is_none());

// Corners in clockwise order are turned around, and bad input is an error.
let clockwise = vec![DVec2::ZERO, DVec2::Y, DVec2::ONE, DVec2::X];
assert!(ConvexPolygon::new(clockwise).unwrap().area() > 0.0);
assert!(ConvexPolygon::new(vec![DVec2::ZERO, DVec2::X]).is_err());
```

Composing two isometries. `a.then(&b)` applies `a` first:

```rust
use paper_geom::{DVec2, Isometry2, Line2};

// Mirror across the x axis, then across the vertical line x = 1.
let a = Isometry2::reflection(&Line2::new(DVec2::ZERO, DVec2::X).unwrap());
let b = Isometry2::reflection(&Line2::new(DVec2::new(1.0, 0.0), DVec2::Y).unwrap());
let p = DVec2::new(0.25, 0.5);

let both = a.then(&b);
assert!(both.apply(p).distance(DVec2::new(1.75, -0.5)) < 1e-12);
assert!(both.apply(p).distance(b.apply(a.apply(p))) < 1e-12);

// One mirror turns the paper face down, two mirrors turn it back.
assert!(a.is_mirrored());
assert!(!both.is_mirrored());

// The inverse undoes the motion.
assert!(both.inverse().apply(both.apply(p)).distance(p) < 1e-12);
```

The unit types:

```rust
use paper_geom::{Angle, Grammage, Thickness};

let angle = Angle::from_degrees(90.0);
assert!((angle.radians() - std::f64::consts::FRAC_PI_2).abs() < 1e-15);
assert!((angle.sin() - 1.0).abs() < 1e-15);

// Copy paper: 80 g/m² is stored as 0.08 kg/m².
let paper = Grammage::from_gsm(80.0);
assert!((paper.kg_per_m2() - 0.08).abs() < 1e-15);
assert!(Grammage::try_from_gsm(-1.0).is_none());

let sheet = Thickness::from_mm(0.1);
assert!((sheet.metres() - 1e-4).abs() < 1e-18);
assert!((sheet.mm() - 0.1).abs() < 1e-15);
```

`from_gsm` and `from_mm` panic on bad values and are meant for constants in source code. Use `try_from_gsm` and `try_from_mm` for input from outside.

## Reference

### `Line2`

| Operation | What it does |
| --- | --- |
| `Line2::new(point, dir)` | The line through `point` along `dir`. `None` if `dir` has no length. |
| `Line2::through(a, b)` | The line from `a` toward `b`. `None` if the points coincide. |
| `Line2::bisector(moving, target)` | The fold line that puts `moving` onto `target`, with `moving` on the left. `None` if the points coincide. |
| `point()`, `dir()` | The stored point and the unit direction. |
| `left_normal()` | The unit vector that points to the left side. |
| `reversed()` | The same line with left and right swapped. |
| `signed_distance(p)` | Distance of `p` from the line: positive on the left, negative on the right. |
| `side(p)` | `Side::Left`, `Side::On` (within `LENGTH_EPS`) or `Side::Right`. |
| `param(p)` | Position of `p` along the line, measured from `point()`. |
| `at(t)` | The point at position `t`. Inverse of `param`. |
| `reflect(p)` | The mirror image of `p` across the line. |
| `transformed(&motion)` | The line moved by an `Isometry2`. A mirror swaps its sides. `None` if the moved point is too far away to compute with. |

### `Isometry2`

| Operation | What it does |
| --- | --- |
| `Isometry2::IDENTITY` | The motion that changes nothing. |
| `Isometry2::reflection(&line)` | The mirror image across `line`. |
| `then(&next)` | The motion that applies `self` first and `next` second. |
| `inverse()` | The motion that undoes `self`. |
| `apply(p)` | Moves a point. |
| `apply_dir(v)` | Rotates and mirrors a direction, without the shift. |
| `is_mirrored()` | True if the motion contains a mirror. |

### `ConvexPolygon`

| Operation | What it does |
| --- | --- |
| `new(vertices)` | Builds a polygon from corners in either order. Returns a `PolygonError` if it is not valid. |
| `rect(width, height)` | The rectangle from the origin to (`width`, `height`). Panics if it has no area. |
| `vertices()` | The corners, counter-clockwise. |
| `edges()` | The edges as (start, end). The inside is on the left. |
| `area()`, `centroid()` | Area in m² and centre of area. |
| `contains(p)` | True if `p` is inside or on the boundary. |
| `triangles()` | Triangles that together cover the polygon, all sharing the first corner. |
| `split(&line)` | Cuts along `line` and returns a `Split`. Parts below `AREA_EPS` are `None`. |
| `intersection(&other)` | The shared part, or `None` if the polygons only touch or are apart. |
| `overlaps(&other)` | True if the polygons share some area. |
| `line_interval(&line)` | The range of positions (see `Line2::param`) where the line is inside. `None` if it misses or only touches. |
| `transformed(&motion)` | The polygon moved by an `Isometry2`, still counter-clockwise. |

### Units

| Type | Stored as | Operations |
| --- | --- | --- |
| `Angle` | degrees | `ZERO`, `HALF_TURN`, `from_radians`, `from_degrees`, `radians`, `degrees`, `sin`, `cos` |
| `Grammage` | kg/m² | `from_gsm` (panics), `try_from_gsm`, `gsm`, `kg_per_m2` |
| `Thickness` | metres | `from_mm` (panics), `try_from_mm`, `mm`, `metres` |

### Hall

`Hall` is plain data with public fields, in metres: `start` and `end` (the back wall and the far wall on `X`, the throw line at 0), `half_width` (centre line to side wall), `wall_height` (the eaves), `rise` (from the eaves to the ridge; the roof is half an ellipse with the semi-axes `half_width` and `rise`), `bay` (from arch to arch), `arch` and `purlin` (each a `Beam` with `depth` and `width`), and `purlin_angles` (where the six purlins lie on the roof, 0° at the right eaves, 180° at the left). `HALL` is 120 m long from −9 to 111 m, 30 m wide, 4 m to the eaves and 15 m to the ridge.

| Method | Result |
| --- | --- |
| `ridge_height()` | `wall_height + rise` |
| `roof_point(angle)` | The point of the roof at `angle` in the cross-section, as (`Z`, `Y`) |
| `roof_inward(angle)` | The unit normal of the roof at `angle`, pointing into the hall |
| `arches()`, `arches_between(low, high)` | The `X` of the arches, one bay apart, none at the end walls |

## How to test

```sh
cargo test -p paper-geom
```

This runs three kinds of tests:

- **Unit tests** in each module: left and right of a line, `bisector` maps the point onto its target, degenerate input is rejected, `then` and `inverse` compose correctly, unit conversions, and polygon cases such as a cut through two corners or along an edge.
- **Property tests** (`proptest`) on the polygon operations, with random lines through an A4 sheet: a split keeps the total area, the parts lie on their side of the line, `line_interval` agrees with `split`, and an intersection is no larger than either polygon.
- **Doc tests**: every example in this file. Because `lib.rs` includes the README as crate documentation, `cargo test` compiles and runs them.
