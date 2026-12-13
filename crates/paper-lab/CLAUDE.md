# paper-lab

The experiments on the flight model that use it without changing it. Decision D131 in [docs/architecture/README.md](../../docs/architecture/README.md#d131-experiments-live-in-paper-lab-or-on-a-branch); the experiments and how to run them are in the [README](README.md).

- **(a) Use, do not change.** An experiment here only uses `paper-flight`. Where it needs an internal, open it in `paper-flight` behind the feature `lab` (`src/lab.rs`, or `#[cfg(any(test, feature = "lab"))]` on test code): visibility only, never a computed number. Keep the opened surface small.
- **(b) A change of the model goes to a branch.** An experiment that changes how the model computes lives on a git branch `experiment/<name>`. `main` carries no switch for it, not even one for tests.
- **(c) Text in `docs/flight/`.** Every experiment has its text there: what was asked, what was found, and a line that says where its code is (this crate's file, or the branch and its commit).
- **(d) `paper-flight` holds only used code.** A test that asserts what the model must do belongs in `paper-flight`; what only prints belongs here.
- **Dependencies:** `paper-flight` with the feature `lab`, `paper-fold`, `paper-geom`. Nothing that `paper-flight` does not already use.
- **Experiments are ignored tests** that print and assert nothing. They must keep compiling: `cargo test -p paper-lab` builds them all.

```sh
cargo test -p paper-lab
cargo test --release -p paper-lab bending::release -- --ignored --nocapture --test-threads 1
```
