# paper-fold

Turns a sheet of paper into a plane. Spec: [docs/folding/README.md](../../docs/folding/README.md), decisions D5 to D9.

```text
FoldProgram ──fold()──▶ Packet ──shape()──▶ PlaneGeometry
```

The modules, the file format and the errors are described in [README.md](README.md). Keep it true: a change to the public API, the file format, the errors or the module layout updates the README in the same commit. `cargo test` runs its examples.

**Contract with the other crates:** the public names and signatures of `Paper`, `SheetSize`, `Panel`, `PlaneGeometry`, `EdgeKind` and of the three functions in `fixtures.rs`, and what the fixtures return. Flight and rendering are built against them. Add to these files, but do not change what is there without the owners of those crates.

- **One source of truth (D6).** The `FoldProgram` is the only stored state. Packet and geometry are computed from it. Undo is "drop the last step and fold again"; do not add an undo stack or caches that can go stale.
- **Rules live in the operation (D8).** `fold_step` returns a valid `Packet` or a `FoldError`. No code path may build a packet that breaks a rule. Kawasaki's and Maekawa's theorems are test oracles, not runtime checks.
- **Paper points (D7).** Fold lines are defined by points on the unfolded sheet. The paper on the left of the resolved line moves.
- **Paper does not stretch.** `Panel::new` rejects a panel whose edges are longer or shorter in space than on the paper. Mass is `grammage × area`, and the panels of a whole sheet weigh exactly `Paper::mass()`.
- **Plane frame.** `+x` nose, `+y` up, `+z` right wing. A panel's normal points in the direction the layers stack.
- **Dependencies:** paper-geom, glam, serde, ron, serde_json, thiserror. No rendering, no physics.
- **No panic on any input.** Numbers are checked where they enter: `parse_program`, `FoldProgram::validate`, `Packet::unfolded`, `resolve_line`. No `unwrap` or `expect` on a value that depends on input.
- **Named tolerances.** Every tolerance is a constant with a comment that says why it has its value. Nothing smaller than `FINEST_DETAIL` (0.01 mm) may come out of a fold, see D7.
- **Tests.** Each rule has a test that triggers its error. Every preset and corpus program has an entry in `tests/corpus/manifest.ron`. The fuzz test (`src/tests/fuzz.rs`) checks random programs; a program it fails on goes into `tests/fuzz_findings/`. Run the long fuzz run after a change to folding or shaping.

```sh
cargo test -p paper-fold
cargo test -p paper-fold -- --ignored    # the long fuzz and timing runs, some minutes
```
