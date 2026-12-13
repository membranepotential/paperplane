# paper-lab

The experiments on the flight model that use it without changing it (D131). Each experiment is an ignored test that prints a table and asserts nothing; the page in `docs/flight/` that cites its numbers says what was asked and what was found. The crate sits on top of the model, beside `paper-app` and `paper-cli`:

```text
paper-lab ─────▶ paper-flight (feature lab), paper-fold, paper-geom
```

Nothing in the program depends on this crate. An experiment that has to change the model does not belong here: it lives on a git branch `experiment/<name>`, and `main` carries no switch for it (D131).

## Architecture

The crate has no public interface. Its one module, `bending`, holds the experiments on how the paper bends and how the bent plane flies, one file per topic. `bending/mod.rs` holds the helpers that only the experiments use: the classic dart, the turn of its wings, the air of a held dart.

The experiments reach the model through `paper-flight` with its feature `lab`:

| What | Where in `paper-flight` | What it gives |
|---|---|---|
| The public interface | crate root, `flex`, `structure` | flights, models, the stiffness check |
| Internals | `paper_flight::lab` | the mesh, its springs and modes, the solver with exact angles, the air on the bent plane, the lattice's vortices, the guard |
| Internal methods of public types | the traits `FlexModelLab`, `FlightModelLab`, `ShapeLab` in `paper_flight::lab` | the modes of a `FlexModel`, its air, a model on another mesh or with fewer modes; the lattices and corners of a `FlightModel`; a `Shape` from its coordinates |
| The targets and what they are built on | `paper_flight::flex::targets` | the hanging sheet and its elastica, the held sheet, the owner's dart and coin, the blank sheet and its throws, the planes and loads of the checks (`preset`, `flex_of`, `flat_sheet`, `spread`, `glide`) |

The tests that assert what the model must do stay in `paper-flight` (`flex/targets/`); this crate holds only what prints.

## The experiments

| File | What it prints | Page |
|---|---|---|
| `bending/release.rs` | The wing turn of the held dart by the crease stiffness `κ` and by the number of modes, the balance at the release of every preset throw, the first moments of a hard throw (FX3) | [the bending plane](../../docs/flight/model.md#the-bending-plane) |
| `bending/sheet.rs` | The owner's hanging sheet: the paper's `D` from his drops, by the heavy elastica | [measurements.md](../../docs/flight/measurements.md) |
| `bending/hanging.rs` | The hanging sheet on the mesh with exact angles by mesh and width, in both directions, and a narrow strip by the triangles across it (D105) | [the bending plane](../../docs/flight/model.md#the-bending-plane) |
| `bending/held.rs` | A sheet held at a corner and at an edge by mesh and load, with exact and with small angles (D105) | [the bending plane](../../docs/flight/model.md#the-bending-plane) |
| `bending/coin.rs` | The sag of a wing under a coin, and the drop of the rear corner in a hand | [measurements.md](../../docs/flight/measurements.md), [FX4's coin test](../../docs/archive/flexible-plane-contracts-and-coin-test-2026-12-11.md#the-owners-measurement) |
| `bending/exact_coin.rs` | The coin on the wing with exact angles by mesh, paper, hold and stretch stiffness, put on in parts, and the predictions for place B (D105) | [measurements.md](../../docs/flight/measurements.md), [the bending plane](../../docs/flight/model.md#the-bending-plane) |
| `bending/coupled.rs` | Bending shapes with the stretching they cause (D106); its three tests check the coupled energy, the orthogonal modes and the bending part | [D106](../../docs/flight/next-model.md#d106-how-paper-bends-inside-a-part-is-not-chosen-yet), [experiment E2](../../docs/archive/next-model-experiments-2026-12-12.md#e2-the-coupled-modes-with-two-exact-shapes) |
| `bending/release_load.rs` | Experiment E3: the owner's dart and the presets under the air's load at release, with exact angles and with the bending shapes | [experiment E3](../../docs/archive/next-model-experiments-2026-12-12.md#e3-the-dart-under-the-airs-load-at-release) |
| `bending/coupling.rs` | Three couplings of the air to the modes, and the hinge moment of the tab (FX4) | [the bending plane](../../docs/flight/model.md#the-bending-plane) |
| `bending/chordwise.rs` | Corrections by thin aerofoil theory for the bending inside a strip's chord (FX4) | [the bending plane](../../docs/flight/model.md#the-bending-plane) |
| `bending/thrown_sheet.rs` | The tables of the owner's throws of a blank sheet: the throws, one number changed at a time, the dive, the torque of the held sheet, the bend over the throws | [blank-sheet.md](../../docs/flight/blank-sheet.md) |

The crate also holds `profile.rs`, outside `bending`: it times the builds and flights of three planes and sums the bytes that would cross between threads, for [research note 20](../../docs/research/20-flight-profile.md). Run it with `cargo test --release -p paper-lab profile -- --ignored --nocapture --test-threads 1`.

The experiments that changed the model are on local branches, each at commit `6e52139`: `experiment/e4` (the moment of Andersen and others), `experiment/e2` (candidate 1 of D106 with its extra spring) and `experiment/sheet-terms` (the terms of the blank sheet taken out one at a time).

## Usage

Run one experiment, in release, with its output:

```sh
cargo test --release -p paper-lab bending::release::the_wing_turn_by_the_crease_stiffness -- --ignored --nocapture
```

Run every experiment of a file, one after another so that their tables do not mix:

```sh
cargo test --release -p paper-lab bending::thrown_sheet -- --ignored --nocapture --test-threads 1
```

## How to test

```sh
cargo test -p paper-lab
```

This compiles every experiment against the current model and runs the three tests of `bending/coupled.rs`; the experiments themselves are ignored. A change of `paper-flight` that breaks an experiment fails this build, so the experiments stay runnable.
