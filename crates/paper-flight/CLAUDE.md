# paper-flight

Flies a folded plane: one rigid body, air forces computed from its geometry. Spec: [docs/flight/README.md](../../docs/flight/README.md), decisions D10 to D13. Background: [docs/research/02-aerodynamics.md](../../docs/research/02-aerodynamics.md).

- **Input** is `paper_fold::PlaneGeometry`. This crate uses `paper-fold` only for that type and the fixtures.
- **No physics engine (D3).** No rendering, no windows, no clocks. A flight is a pure function of plane, throw, environment and parameters.
- **Deterministic.** `f64`, fixed step `PHYSICS_DT`, classic RK4 (D12). The same input gives the same trajectory, bit for bit, on the same platform.
- **Frames.** World: `+X` downrange, `+Y` up, `+Z` to the thrower's right. Body: origin at the centre of mass, axes of the plane frame. Name the frame in a variable or a comment wherever both occur in one function.
- **Tunable numbers** live in `AeroParams` and nowhere else. Each has a comment with its meaning, unit and origin.
- **Modules follow the model.** One module per part of the table at the top of [docs/flight/model.md](../../docs/flight/model.md): `air/` (the force model, with `air/lattice/`), `flight/` (the flight, with `equations.rs` and `throw.rs`), `flex/` (the bending plane). A new part of the model gets a module named after it; a folder that would hold one file stays a file.
- **General, not per plane type (D10, D11).** The forces follow from the geometry: a vortex lattice for attached flow, a plate model for separated flow. No formula may name a kind of plane or a part of one ("dart", "keel", "winglet"). A correction taken from a measurement is a named parameter in `AeroParams` with its source.
- **Test on folded planes, not only on fixtures.** A change of the model is flown on every plane of the corpus (`crates/paper-fold/presets/`, `crates/paper-fold/tests/corpus/`) at several speeds before it is reported as done: no crash, finite values, energy never rises, and the flights are plausible for paper (a sheet does not stay up for half a minute).
- **Validation before tuning (D13).** The validation table in the spec exists as tests. If the model fails a row, keep the test honest: mark it `#[ignore]` with the reason and the measured number. Do not loosen a test or tune a number to make it pass without recording that in the spec.
- **Out of scope until their milestone:** vortex lift from sharp swept edges, wind. (The flexible plane of D17 step 2 is built: `src/flex/`, see `docs/flight/model.md#the-bending-plane`.)

```sh
cargo test -p paper-flight
```
