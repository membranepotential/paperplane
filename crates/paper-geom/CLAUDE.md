# paper-geom

Plane geometry for folding: directed lines (`Line2`), rigid motions (`Isometry2`), convex polygons (`ConvexPolygon`), and the unit types `Angle`, `Grammage`, `Thickness`. Every other crate builds on it.

- **Frozen.** This crate is a contract. Change it only in the main session. A workstream that misses a helper works around it and reports.
- **Dependencies:** glam, serde, thiserror. Nothing else, and no other workspace crate.
- **Invariants live in constructors.** `ConvexPolygon` is always counter-clockwise, convex and has area. `Line2` always has a unit direction. Keep the fields private.
- **Left and right.** A `Line2` is directed. Its left side is where `signed_distance` is positive. Fold code relies on this: the paper on the left of a fold line moves.
- **Tolerances.** `LENGTH_EPS`, `AREA_EPS` and `PARALLEL_EPS` in `lib.rs` are the only tolerances. Splitting a polygon drops parts below `AREA_EPS`.
- **Tests.** Every operation has unit tests, and the polygon operations have property tests: a split keeps the area, parts lie on their side.

```sh
cargo test -p paper-geom
```
