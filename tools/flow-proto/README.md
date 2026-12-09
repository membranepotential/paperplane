# flow-proto

The prototype of [research note 11](../../docs/research/11-flow-solvers.md): an unsteady vortex lattice with a free wake that sheds vortices from chosen edges of flat plates. It is a reference for the forces on short wings, deltas and keels at angles up to about 25°. It is not part of the game and not part of the workspace, and nobody has reviewed its code.

What it showed, in short: wakes from the side edges give the lift of short wings from the geometry alone; wakes from leading edges were not stable; a plate coupled to a rigid body diverged; it costs 35 to 800 times more than the flight model. The note has the tables.

```sh
cd tools/flow-proto
cargo build --release
cargo run --release --bin plates    # plates at fixed angles; see src/bin/ for the others
python3 -I tables.py results/rect.csv results/present.csv rect
```

`results/` holds the tables the note quotes. The columns named "present" came from `paper-flight` at commit `2769b5e`.
