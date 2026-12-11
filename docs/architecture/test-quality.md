# Test quality: what the tests do not notice

Measured on 2026-12-11 with mutation testing. The tests of `paper-geom` and `paper-fold` miss 27 and 384 of their mutants. Both crates are measured completely. `paper-flight` is measured only for 71 of 5101 mutants, because the rented machine was taken back by AWS. This page lists the gaps that matter, ranked, and the patterns behind them.

**Mutation testing** changes one small thing in the code (for example `<` to `<=`, or a function body to a constant), runs the tests, and counts the change as *caught* if a test fails. A change that no test notices is *missed*: either the tests have a gap, or the change does not alter the behaviour.

Decisions on this page: none. This page is a measurement, not a design.

Related: [architecture](README.md), [docs index](../README.md). Rows for the gaps in `../WEAKNESSES.md` are not made yet; the owner decides which become rows.

## How it was run

| Item | Value |
|---|---|
| Tool | cargo-mutants 27.1.0 ([mutants.rs](https://mutants.rs)), Rust 1.95.0 on the box |
| Date | 2026-12-11 |
| Machine | `tools/cloud-box`, slot 4, 64 cores |
| `paper-geom`, `paper-fold` | commit `5122dbc` (`main`); `paper-geom` and `paper-fold` are identical at `499800b`, checked with `git diff --stat` |
| `paper-flight` | commit `499800b` (the code that is about to land) |
| Own tests only | A mutant is tested with the tests of its own crate, doctests included. A mutant that only the tests of another crate would catch counts as missed. |
| Tests not run | `#[ignore]` tests (the long fuzz run in `paper-fold`) are not part of `cargo test`. The property tests draw new random cases on each run, so a mutant that only they catch can change between runs. |

Commands, from the worktree:

```sh
# once per box: install, clear the slot's build folder
tools/cloud-box run --slot 4 -- bash -c 'cargo install cargo-mutants --locked; rm -rf "$CARGO_TARGET_DIR"'

# one shard (paper-fold shard 5 of 6; the others used 0/6 to 4/6 the same way)
tools/cloud-box run --slot 4 --pull .claude/reports/test-quality/fold-5of6 -- bash -c '
unset CARGO_TARGET_DIR; mkdir -p .claude/reports/test-quality/fold-5of6
cargo mutants --colors never -j 24 -o .claude/reports/test-quality/fold-5of6 \
  -p paper-fold --shard 5/6 --sharding round-robin --baseline=skip --timeout 90'

# paper-flight, one module (aero shard 0 of 4)
cargo mutants -j 16 -p paper-flight -f 'crates/paper-flight/src/aero/**' --shard 0/4 --sharding slice
```

`unset CARGO_TARGET_DIR` is needed: cargo-mutants passes the variable on, and all parallel copies would build into one folder. cargo-mutants exits with 2 (missed) or 3 (timed out) in normal runs. The output folders (`mutants.out`, with `outcomes.json`, `missed.txt` and the log of every mutant) lie in `.claude/reports/test-quality/`, outside git.

## Counts

| Crate | Mutants | Caught | Missed | Timed out | Unviable |
|---|---|---|---|---|---|
| `paper-geom` | 322 | 260 | 27 | 0 | 35 |
| `paper-fold` | 1670 | 1140 | 384 | 9 | 137 |
| `paper-flight` (partial) | 71 of 5101 | 61 | 8 | 0 | 2 |

*Unviable* means the changed code does not compile. A *timed out* mutant counts as noticed (the tests hang or crawl), but under load a slow run can look like a hang. The 9 timeouts of `paper-fold` were not rerun alone, because the box was gone before that.

`paper-flight` has 5101 mutants: `aero/` 384, `sim/` 564, `flex/` 1235, the rest elsewhere. Only the first 71 of the 96 mutants of `aero/` shard 0 of 4 finished (all in `aero/mod.rs`). `sim/`, `flex/` and the rest of `aero/` were not reached. A test run of this crate takes about 1.5 minutes from cold, so the whole crate needs a long box session.

Missed mutants in `paper-fold` cluster in `shape/collide.rs` (49), `layers.rs` (48), `fixtures.rs` (42), `detail.rs` (34), `crease_pattern.rs` (26), `overlap.rs` (19), `motion.rs` (19), `shape/pressed.rs` (17), `shape/turn.rs` (17), `program.rs` (13), `rules.rs` (12). These files have none missed: `cut.rs`, `packet.rs`, `preset.rs`, `shape/unfold.rs`, `shape/joint.rs`, `shape/bend.rs`.

## Gaps that matter (group a), ranked

A gap is behaviour that a player or another crate depends on and no test pins. Wrong folding comes first, then wrong numbers, then error details. "Checked" means I read the code and the tests for this gap on 2026-12-11; the others come from the first pass over the missed list and are not checked against every test.

1. **Two creases on one stretch of a line are not tested.** `paper-fold/src/layers.rs`, `passes_through`, second loop (conditions 2 to 4 of D43), and `conflict`. Missed: deleting `!` in `!bounds[..].touches(..)`, `||` to `&&` in `involves_moved`, and nearly every comparison for two folded seams and for two flat seams. The unit tests cover `conflict` for condition 3 only. Test to write: one program per condition that must give `FoldError::PassesThrough`, and one legal nesting that must fold. *Checked.*
2. **An edge that goes through the middle of another sheet is not tested.** `paper-fold/src/shape/collide.rs`, `passes_through`: all 20 mutants missed, also the function replaced by `false`. In every test another check fires first, because the test wall's edges lie on the floor's boundary. Test to write: two sheets where an edge of one pierces the other far from all corners and edges (more than half a thickness), and `find_collision` must report it. The clamped ends of `segment_distance` (lines 125, 132 to 135) are also unpinned. *Checked.*
3. **Thick stacks are tested with one layer only.** `paper-fold/src/rules.rs`, `check_thickness`, line 174: `MIN_FLAP_WIDTH_IN_RADII * layers` can become `/ layers`. Every `TooThick` test uses `layers: 1` (`tests/folding.rs:192`, `tests/fold_screen.rs:152`, the corpus). Test to write: a flap wide enough for one layer and too narrow for three is refused with `TooThick { layers: 3, .. }`. *Checked.*
4. **Reverse folds and tucks.** `paper-fold/src/motion.rs`: `same_line` can return `false`; `split_at_spine` lines 180 and 198 (`&&` to `||`); `hangs_on` line 131; `seen_from` line 328; `Piles::of` lines 366 and 370. Tests to write: a reverse fold whose spine is cut in two by an older crease must fold; a reverse fold of a flap that holds a flat crease ending on the fold line. Not checked against the tests.
5. **The drag breakdown of `paper-flight` is not tested.** `paper-flight/src/aero/mod.rs`, `strip_parts`, lines 148 to 150: `edge_vortices`, `friction` and `turning` are weighted by lattice weight times strip share; `*` to `+` or `/` is missed, and so is `lattice_weights` at `NO_FLOW` and `flow.density > 0.0` at zero. The total is unchanged because `force_parts` subtracts `edge_vortices` from the attached force, so only a test of the single parts can notice. The only reader of the parts is `polar.rs`; `tests/trim.rs` checks totals. Test to write: for a tilted flat plane, `edge_vortices + friction + lattice` of each weighted strip equals the unweighted part times `weight * share`. Partial measurement: 71 mutants only. *Checked at the code, not run again.*
6. **Fixtures that flight and rendering consume.** `paper-fold/src/fixtures.rs`: `weighted_plate` paper points of the strips and the layer height (`(j + 0.5) * t` can become `/ t`, which puts a layer kilometres up); `flat_sheet` centring; `dart` layer heights. Test to write: for `weighted_plate`, what `dart_uses_the_whole_sheet` checks for the dart, plus the `y` of each layer. Tests of `paper-flight` may catch these; only `paper-fold` tests ran. Not checked.
7. **FOLD export angles.** `paper-fold/src/fold_file.rs`, `to_json`: the angle of a mountain fold can be +180 instead of -180. No test reads `edges_foldAngle`. Test to write: every `"M"` edge has -180 and every `"V"` edge +180. *Checked.*
8. **Units that nothing reads.** `paper-geom/src/units.rs`: `Angle::sin`, `Angle::cos`, `Grammage::gsm` can return a constant. No test of `paper-geom` calls them; `paper-flight` uses `sin` and `cos`, so its tests probably catch this (not checked). Tests to write: `Angle::from_degrees(30.0).sin()` is 0.5; `Grammage::from_gsm(80.0).gsm()` is 80.
9. **Polygons with a repeated corner.** `paper-geom/src/polygon.rs`, `dedup_ring`: the whole body can be removed. Test to write: a square given with one corner twice, and with the first corner repeated at the end, becomes four corners.
10. **Crease pattern at a T-meeting point.** `paper-fold/src/crease_pattern.rs`, `VertexGrid::inside` can return an empty list, so two faces do not share an edge where a crease ends on another; also `fold_assignment` line 338. Test to write: fold in half, fold a corner of the top layer only, and check the edges and landmark kinds at the meeting point.
11. **Guide lines.** `paper-fold/src/guide.rs`, `GuideLine::crosses` line 42: the check that the crossing lies within the segment can be dropped, so a guide counts as an endless line and `NearGuide` refuses folds it should accept. Test to write: a fold a hair beside the extension of a guide, where no guide is, must be accepted.
12. **Program API.** `paper-fold/src/program.rs`: `truncate_steps` line 445, `validate` lines 372 and 390, `Motion::same_kind`, `MirrorLine::on_paper` for a sheet wider than high. One assertion each.
13. **Smaller:** `detail.rs` `crossed` line 102 and the constants `THROUGH_CORNER`, `ON_THE_LINE`, `TOUCH` (can change tenfold unnoticed); `paper.rs` `on_sheet_edge`; `shape/frame.rs` `lifted` for mirrored paper; `shape/stack.rs` `Level::pile`; `mirror.rs` `guides_of_last_step` and `Symmetry::is_symmetric`.

## Patterns

- **Tests match the error variant, rarely its payload.** `matches!(.., Err(FoldError::Sliver { .. }))` is the usual form (found with `grep` in `tests/` and `src/tests/`). Missed for that reason: `detail.rs` `guide_at`, `narrow_part`, `Fault::into_error` (the direction of the proposed line `instead`); `place.rs` `Mark::middle` and `Location::of` (which facet a place is named on); `rules.rs` `check_thickness` lines 181 to 184 (`at`); `shape/collide.rs` `find_collision` line 75 (the second sheet); `shape/pressed.rs` `folded_by`; `shape/turn.rs` `hinge_turn` line 56 (the `by` of `ShapeError::Locked`). The fold screen draws these places, so a player would see a wrong marker.
- **Rules are tested at one size.** One layer in `TooThick`, one seam pair in `conflict`, portrait sheets only, programs without hinges at the length limit.
- **A check that fires first hides the check behind it.** In the collision tests (gap 2) a corner or edge check always fires first, so the check for a pierced sheet is never needed.
- **Derived tolerances are free.** Tolerance values built from `FINEST_DETAIL` can change tenfold without a failing test. Swapping `<` and `<=` exactly at a tolerance is harmless (group b).
- **Breakdowns are tested by their sum** (gap 5): a test that checks a total cannot notice a wrong split.

## Equivalent or harmless (group b)

About 40 percent of the missed mutants of `paper-fold` (the first agent's estimate; not counted one by one).

- `<` against `<=` exactly at a tolerance, in nearly every file, and `Isometry2::is_mirrored` at a determinant of exactly 0 (`paper-geom`, 13 of its 27).
- Pre-checks that only save time, where an exact check follows: `overlap.rs` (`Bounds::touches`, `within`, `overlaps`, the sweep axis in `for_touching`), `joined.rs` `may_share_edge`, `crease_pattern.rs` `VertexGrid::around`, `shape/turn.rs` `edge_on` inside `roots`, the `known` table in `shape/stack.rs`.
- Symmetric changes: `layers.rs` `seam` line 152 (all seams flip together), `motion.rs` `split_at_spine` line 173, `shape/turn.rs` `motion` (`* sign` to `/ sign`, the sign is 1 or -1).
- Cases that cannot occur: `rules.rs` `check_blocked` (`s == m`), `shape/turn.rs` line 73 and `shape/collide.rs` line 210 (`member == facet`), `layers.rs` line 124.
- Unviable `Serialize` and `Deserialize` impls of `Angle`, `Grammage`, `Thickness` (no `Default`): mutation testing says nothing about them. I saw no round-trip test in `paper-geom`.

## Code that no test reaches (group c)

Only a guess without line coverage. `paper-fold/src/probe.rs` `count`, `calls` (a counter for tests elsewhere) and `geometry.rs` `PlaneGeometry::edge_kind` (all index mutants missed; part of the contract with `paper-flight` and `paper-render`) are probably unreached by the crate's own tests. `cargo llvm-cov` would settle it.

## What was not covered

- `paper-render`, `paper-app`, `paper-cli`: they need a graphics adapter or more time.
- `paper-flight` beyond 71 mutants of `aero/mod.rs`. In the order `aero/`, `sim/`, `flex/` the next step is `aero/` shards 1 to 3 of 4, then `sim/`.
- The 9 `paper-fold` timeouts were not rerun alone: `VertexGrid::cell_of` (5), `GuideLine::crosses -> true`, `joined.rs` `components::find`, `SheetSize::area` (2). Shard 0 of 6 ran with a 30 s timeout under load, so its two timeouts may be slow runs.
- `paper-geom` mutants that the tests of `paper-fold` or `paper-flight` catch: rerun the 27 with `--test-package paper-geom,paper-fold`.

## How to run it again

1. Ask the owner for a box (`tools/cloud-box up`); the main session starts it.
2. Install cargo-mutants on the new box with the first command above.
3. Run one shard at a time with `--shard k/n` and the same filters and `n` for all shards of a crate; give `--output`, `--baseline=skip` and a `--timeout` (at least 5 times the test time measured on that box, more when the box is shared).
4. Keep the load low: 8 jobs (`-j 8`) with `RUST_TEST_THREADS=3`. At 16 jobs the load reached 200 on 64 cores in this run, and the box was shared with other jobs.
5. Pull `mutants.out` with `--pull` and read `missed.txt`; the `diff/` folder shows each change.
