# Unfinished work of round T4, points 2 to 4

This branch does not compile. It holds the state of points 2 (a press on the plane throws), 3 (the throw arrow) and 4 (Shift and a drag scrub) when the round stopped. Remove this folder before anything here is merged.

## What is in the sources

- `throw_stage/arrow.rs` (new, not yet in `mod.rs`): the arrow's ends in the hall, `Targets`, `Grip`, `dragged`.
- `throw_stage/controls.rs`, `settings.rs` (`SHORT_PRESS`, `Charge::MIDDLE`), `phase.rs` (`Charging::charge`, `charges`, `Phase::shown`), `scene.rs` (arc gone, arrow drawn), `session.rs` (holding, targets, drag_arrow, on_plane, Shift scrub), `hud.rs` (handles).
- `journal/{note,record,event,summary}.rs`: the event `ArrowSet { part, speed, elevation, heading }`.
- `throw_stage/tests/*.rs`: tests partly moved to presses on `throw-plane`; `throwing.rs` holds the new tests.

## Still to do

1. Add `mod arrow;` and the `charge: Charge` field of `ThrowState` (default `Charge::MIDDLE`) with the functions in `state_snippet.rs`.
2. Run `texts.py`, `panels.py`, `tests_helpers.py` (they edit the worktree in place); for point 4 also `random.py` and `random.sed` (to `random_play/mod.rs`, add `Held` to its `pub use`).
3. Docs: `docs_23only.py` for D117 and D118 (with `d117-118.md` cut from `d117-119.md`), then the D119 part of `docs_p23.py`.
4. Rewrite the rest of the tests that pressed the hall (`report.rs`, `repeating.rs`, `pictures.rs`, `snapshots.rs`, `layout.rs`, `bending.rs`), and `web-tests/tests/throw.spec.ts` to press `throw-plane`. Check that each new test fails without its change.
5. Render and look at the throw screen before a throw, while the arrow is dragged, in flight and in the replay, on a desktop and a phone.
6. Points 2 and 3 go in one commit: point 2 alone would take aiming away from players on a touch screen.
