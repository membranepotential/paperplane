# paper-flight

Flies a folded plane: one rigid body, air forces per strip. Spec: [docs/flight/README.md](../../docs/flight/README.md), decisions D10 to D13. Background: [docs/research/02-aerodynamics.md](../../docs/research/02-aerodynamics.md).

- **Input** is `paper_fold::PlaneGeometry`. This crate uses `paper-fold` only for that type and the fixtures.
- **No physics engine (D3).** No rendering, no windows, no clocks. A flight is a pure function of plane, throw, environment and parameters.
- **Deterministic.** `f64`, fixed step `PHYSICS_DT`, classic RK4 (D12). The same input gives the same trajectory, bit for bit, on the same platform.
- **Frames.** World: `+X` downrange, `+Y` up, `+Z` to the thrower's right. Body: origin at the centre of mass, axes of the plane frame. Name the frame in a variable or a comment wherever both occur in one function.
- **Tunable numbers** live in `AeroParams` and nowhere else. Each has a comment with its meaning, unit and origin.
- **Validation before tuning (D13).** The validation table in the spec exists as tests. If the model fails a row, keep the test honest: mark it `#[ignore]` with the reason and the measured number. Do not loosen a test or tune a number to make it pass without recording that in the spec.
- **A change of physics** shows up as a diff in the golden trajectories and is approved by a person.
- **Out of scope until their milestone:** added mass, vortex lift, crease springs, wind.

```sh
cargo test -p paper-flight
```
