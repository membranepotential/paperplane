# paper-fold

Turns a sheet of paper into a plane. Spec: [docs/folding/README.md](../../docs/folding/README.md), decisions D5 to D9.

```text
FoldProgram ──fold()──▶ Packet ──shape()──▶ PlaneGeometry
```

| File | Content |
|---|---|
| `src/paper.rs` | `Paper`, `SheetSize`. **Frozen.** |
| `src/geometry.rs` | `PlaneGeometry`, `Panel`: the output, consumed by flight and rendering. **Frozen.** |
| `src/fixtures.rs` | Hand-made planes for tests of other crates. **Frozen.** |
| `src/program.rs` | `FoldProgram`, `Step`, `LineSpec`, `Shape`: what the player decided |
| `src/packet.rs` | `Packet` and the operations `fold_step`, `fold`, `shape` |
| `presets/` | Fold programs as `.ron` files |

- **One source of truth (D6).** The `FoldProgram` is the only stored state. Packet and geometry are computed from it. Undo is "drop the last step and fold again"; do not add an undo stack or caches that can go stale.
- **Rules live in the operation (D8).** `fold_step` returns a valid `Packet` or a `FoldError`. No code path may build a packet that breaks a rule. Kawasaki's and Maekawa's theorems are test oracles, not runtime checks.
- **Paper points (D7).** Fold lines are defined by points on the unfolded sheet. The paper on the left of the resolved line moves.
- **Paper does not stretch.** `Panel::new` rejects a panel whose edges are longer or shorter in space than on the paper. Mass is `grammage × area`, and the panels of a whole sheet weigh exactly `Paper::mass()`.
- **Plane frame.** `+x` nose, `+y` up, `+z` right wing. A panel's normal points in the direction the layers stack.
- **Dependencies:** paper-geom, glam, serde, ron, thiserror. No rendering, no physics.
- **Tests.** Property tests over random legal fold sequences: area and mass preserved, facets agree along shared creases, Kawasaki and Maekawa hold. Each rule has a test that triggers its error. Each preset folds, shapes and weighs one sheet.

```sh
cargo test -p paper-fold
```
