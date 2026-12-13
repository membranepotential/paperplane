# Test quality: what the tests do not notice

Measured on 2026-12-11 with mutation testing. The tests of `paper-geom` and `paper-fold` miss 27 and 384 of their mutants. Both crates are measured completely. `paper-flight` is measured for 1937 of its 5101 mutants (the folders `aero/` and `sim/` completely, `flex/` for 989 of 1235): its tests miss 218 and time out on 128. The rented machine was lost during the last two `flex/` shards, so the rest of `flex/` and the other 2918 mutants of the crate were not run. This page lists the gaps that matter, ranked, and the patterns behind them.

The paths of `paper-flight` on this page are those of the measurement. On 2026-12-13 the flight code moved into the parts of [the flight model](../flight/model.md#the-model-at-a-glance): `aero/` is now `air/`, `lattice/` is `air/lattice/`, `sim/` is `flight/`, `throw.rs` is `flight/throw.rs`, and the equations of motion left `sim/mod.rs` for `flight/equations.rs`.

**Mutation testing** changes one small thing in the code (for example `<` to `<=`, or a function body to a constant), runs the tests, and counts the change as *caught* if a test fails. A change that no test notices is *missed*: either the tests have a gap, or the change does not alter the behaviour.

Decisions on this page: none. This page is a measurement, not a design.

Related: [architecture](README.md), [docs index](../README.md). The gaps are rows 117 to 121 of [the weakness list](../WEAKNESSES.md).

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

# paper-flight, one module (aero shard 0 of 3; sim used n=5, flex n=10)
RUST_TEST_THREADS=4 cargo mutants -j 8 -p paper-flight -f 'crates/paper-flight/src/aero/**' \
  --shard 0/3 --sharding round-robin --baseline=skip --timeout 300
```

`unset CARGO_TARGET_DIR` is needed: cargo-mutants passes the variable on, and all parallel copies would build into one folder. cargo-mutants exits with 2 (missed) or 3 (timed out) in normal runs. The output folders (`mutants.out`, with `outcomes.json`, `missed.txt` and the log of every mutant) lie in `.claude/reports/test-quality/`, outside git.

## Counts

| Crate | Mutants | Caught | Missed | Timed out | Unviable |
|---|---|---|---|---|---|
| `paper-geom` | 322 | 260 | 27 | 0 | 35 |
| `paper-fold` | 1670 | 1140 | 384 | 9 | 137 |
| `paper-flight` `aero/` | 384 | 320 | 29 | 28 | 7 |
| `paper-flight` `sim/` | 564 | 382 | 74 | 24 | 84 |
| `paper-flight` `flex/` (8 of 10 shards) | 989 of 1235 | 746 | 115 | 76 | 52 |
| `paper-flight`, run in all | 1937 of 5101 | 1448 | 218 | 128 | 143 |

*Unviable* means the changed code does not compile. A *timed out* mutant counts as noticed (the tests hang or crawl), but under load a slow run can look like a hang. The 9 timeouts of `paper-fold` were not rerun alone, because the box was gone before that.

`paper-flight` was measured at commit `499800b` with `-j 8`, `RUST_TEST_THREADS=4` and `--timeout 300` (the debug tests of the crate take 56 s warm, 10.6 CPU minutes). It has 5101 mutants: `aero/` 384, `sim/` 564, `flex/` 1235 and 2918 elsewhere (`handling/`, `structure/`, `lattice/`, `throw.rs`, `mass.rs`, and others). Counts per file:

| File | Caught | Missed | Timed out | Unviable |
|---|---|---|---|---|
| `aero/guard.rs` | 14 | 0 | 0 | 1 |
| `aero/mod.rs` | 97 | 22 | 2 | 5 |
| `aero/strip.rs` | 209 | 7 | 26 | 1 |
| `sim/checked.rs` | 13 | 2 | 0 | 8 |
| `sim/fold_up.rs` | 20 | 3 | 0 | 3 |
| `sim/hall.rs` | 188 | 54 | 6 | 16 |
| `sim/input.rs` | 36 | 5 | 0 | 0 |
| `sim/integrator.rs` | 38 | 1 | 5 | 10 |
| `sim/mod.rs` | 78 | 9 | 13 | 41 |
| `sim/record.rs` | 9 | 0 | 0 | 6 |
| `flex/air.rs` | 154 | 27 | 3 | 7 |
| `flex/energy.rs` | 180 | 18 | 8 | 9 |
| `flex/mesh.rs` | 69 | 8 | 1 | 1 |
| `flex/mod.rs` | 1 | 1 | 0 | 0 |
| `flex/model.rs` | 50 | 19 | 5 | 11 |
| `flex/modes.rs` | 50 | 19 | 22 | 1 |
| `flex/motion.rs` | 29 | 3 | 0 | 5 |
| `flex/run.rs` | 29 | 2 | 1 | 8 |
| `flex/shape.rs` | 9 | 2 | 0 | 5 |
| `flex/sparse.rs` | 79 | 10 | 27 | 5 |
| `flex/triangulate.rs` | 96 | 6 | 9 | 0 |

The `flex/` rows cover 8 of 10 shards, so each file lacks about a fifth of its mutants. The missed mutants of each folder are listed with their source line in `missed-flight-aero.txt`, `missed-flight-sim.txt` and `missed-flight-flex.txt` in `.claude/reports/test-quality/`.

**Timeouts of `paper-flight`: 128, not rerun alone.** Rerunning would take about 128 minutes of the 56 s test run, so I counted them per file (table above). Nearly all are changes of arithmetic in numeric loops (`orthonormalise`, `Skyline::solve_each`, `strip_load`, `in_circle`) or a function replaced by a constant (`Simulation::step -> None`, `Skyline::stored`). They turn the values into NaN or infinity, and the solver or the flight loop then runs until the timeout. That counts as noticed, but a slow run under load can look the same.

Missed mutants in `paper-fold` cluster in `shape/collide.rs` (49), `layers.rs` (48), `fixtures.rs` (42), `detail.rs` (34), `crease_pattern.rs` (26), `overlap.rs` (19), `motion.rs` (19), `shape/pressed.rs` (17), `shape/turn.rs` (17), `program.rs` (13), `rules.rs` (12). These files have none missed: `cut.rs`, `packet.rs`, `preset.rs`, `shape/unfold.rs`, `shape/joint.rs`, `shape/bend.rs`.

## Gaps that matter (group a), ranked

A gap is behaviour that a player or another crate depends on and no test pins. Wrong folding comes first, then wrong numbers, then error details. "Checked" means I read the code and the tests for this gap on 2026-12-11; the others come from the first pass over the missed list and are not checked against every test.

1. **Two creases on one stretch of a line are not tested.** `paper-fold/src/layers.rs`, `passes_through`, second loop (conditions 2 to 4 of [D43](../folding/tucks-and-reverse-folds.md#d43-a-tuck-lands-against-the-paper-it-hangs-on)), and `conflict`. Missed: deleting `!` in `!bounds[..].touches(..)`, `||` to `&&` in `involves_moved`, and nearly every comparison for two folded seams and for two flat seams. The unit tests cover `conflict` for condition 3 only. Test to write: one program per condition that must give `FoldError::PassesThrough`, and one legal nesting that must fold. *Checked.*
2. **An edge that goes through the middle of another sheet is not tested.** `paper-fold/src/shape/collide.rs`, `passes_through`: all 20 mutants missed, also the function replaced by `false`. In every test another check fires first, because the test wall's edges lie on the floor's boundary. Test to write: two sheets where an edge of one pierces the other far from all corners and edges (more than half a thickness), and `find_collision` must report it. The clamped ends of `segment_distance` (lines 125, 132 to 135) are also unpinned. *Checked.*
3. **Thick stacks are tested with one layer only.** `paper-fold/src/rules.rs`, `check_thickness`, line 174: `MIN_FLAP_WIDTH_IN_RADII * layers` can become `/ layers`. Every `TooThick` test uses `layers: 1` (`tests/folding.rs:192`, `tests/fold_screen.rs:152`, the corpus). Test to write: a flap wide enough for one layer and too narrow for three is refused with `TooThick { layers: 3, .. }`. *Checked.*
4. **Reverse folds and tucks.** `paper-fold/src/motion.rs`: `same_line` can return `false`; `split_at_spine` lines 180 and 198 (`&&` to `||`); `hangs_on` line 131; `seen_from` line 328; `Piles::of` lines 366 and 370. Tests to write: a reverse fold whose spine is cut in two by an older crease must fold; a reverse fold of a flap that holds a flat crease ending on the fold line. Not checked against the tests.
5. **The drag breakdown of `paper-flight` is not tested.** `paper-flight/src/aero/mod.rs`, `strip_parts`, lines 148 to 150: `edge_vortices`, `friction` and `turning` are weighted by lattice weight times strip share; `*` to `+` or `/` is missed, and so is `lattice_weights` at `NO_FLOW` and `flow.density > 0.0` at zero. The total is unchanged because `force_parts` subtracts `edge_vortices` from the attached force, so only a test of the single parts can notice. The only reader of the parts is `polar.rs`; `tests/trim.rs` checks totals. Test to write: for a tilted flat plane, `edge_vortices + friction + lattice` of each weighted strip equals the unweighted part times `weight * share`. *Checked at the code; the 71-mutant first pass and the full `aero/` run agree.* *Closed on 2026-12-13* by `each_part_of_the_force_of_a_tilted_plate_has_its_own_value` (`air/mod.rs`): the code moved to `StripAirLoads::force_parts`; the test pins each part of a tilted plate by its own formula (edge vortices, lattice, Lindenburg's separated force, Blasius friction, no rotational lift).
6. **Fixtures that flight and rendering consume.** `paper-fold/src/fixtures.rs`: `weighted_plate` paper points of the strips and the layer height (`(j + 0.5) * t` can become `/ t`, which puts a layer kilometres up); `flat_sheet` centring; `dart` layer heights. Test to write: for `weighted_plate`, what `dart_uses_the_whole_sheet` checks for the dart, plus the `y` of each layer. Tests of `paper-flight` may catch these; only `paper-fold` tests ran. Not checked.
7. **FOLD export angles.** `paper-fold/src/fold_file.rs`, `to_json`: the angle of a mountain fold can be +180 instead of -180. No test reads `edges_foldAngle`. Test to write: every `"M"` edge has -180 and every `"V"` edge +180. *Checked.*
8. **Units that nothing reads.** `paper-geom/src/units.rs`: `Angle::sin`, `Angle::cos`, `Grammage::gsm` can return a constant. No test of `paper-geom` calls them; `paper-flight` uses `sin` and `cos`, so its tests probably catch this (not checked). Tests to write: `Angle::from_degrees(30.0).sin()` is 0.5; `Grammage::from_gsm(80.0).gsm()` is 80.
9. **Polygons with a repeated corner.** `paper-geom/src/polygon.rs`, `dedup_ring`: the whole body can be removed. Test to write: a square given with one corner twice, and with the first corner repeated at the end, becomes four corners.
10. **Crease pattern at a T-meeting point.** `paper-fold/src/crease_pattern.rs`, `VertexGrid::inside` can return an empty list, so two faces do not share an edge where a crease ends on another; also `fold_assignment` line 338. Test to write: fold in half, fold a corner of the top layer only, and check the edges and landmark kinds at the meeting point.
11. **Guide lines.** `paper-fold/src/guide.rs`, `GuideLine::crosses` line 42: the check that the crossing lies within the segment can be dropped, so a guide counts as an endless line and `NearGuide` refuses folds it should accept. Test to write: a fold a hair beside the extension of a guide, where no guide is, must be accepted.
12. **Hall collision geometry.** `paper-flight/src/sim/hall.rs`: 54 of 264 mutants missed, more than any other file of the crate. Missed are the arithmetic in `near_hall` (line 102: the beam depth; line 103: the clearances), `arch` (line 272: the span of an arch; line 278: the guard `enters < first && first < leaves` can be `true`), `inside` (lines 183 to 191), `purlin_sides` (lines 289 to 294), `purlin` (lines 305, 311), `Outline::leaves_roof`, `Outline::span` and `Outline::excess`. The tests find a contact or not, and with which `Obstacle`, but no test places a path at a known distance from an arch, a purlin or the roof curve and checks where the contact is. Tests to write: a path that grazes the side of an arch beam by 5 mm (contact) and by 5 cm (no contact); the same for a purlin; a path through the roof curve at a known fraction. Not checked against `tests/` one by one; `hall.rs` has its own unit tests (for example line 567 for `near_hall`). *Closed on 2026-12-13* by four tests in `flight/hall.rs`: `a_path_that_grazes_an_arch_meets_it_only_where_it_enters_the_beam`, `a_path_that_grazes_a_purlin_meets_it_only_where_it_enters_the_beam` (5 mm inside: contact at the known fraction; 5 mm and 5 cm outside: none), `a_point_inside_an_obstacle_lies_as_deep_as_its_nearest_face` (`inside`, `Outline::excess`) and `the_quick_check_calls_a_state_near_from_the_reach_on` (`near_hall`, 1 cm on either side of the reach). The roof curve at a known fraction was already pinned by `a_corner_that_crosses_the_roof_stops_on_the_ellipse`.
13. **Load factor of a flexible flight.** `paper-flight/src/sim/mod.rs`, `Simulation::load_factor` (line 370): replaced by 0, 1 or -1, all three missed; also `surface_loads` line 451 (`lever * normal_force.signum()`) and line 456 (the match guard `bending.air == Coupling::Flown` can be `true`). `tests/fold_up.rs` asserts only `load_factor > 3.0` and `> 6.0`, and the test of the flexible path does not read it. Test to write: a flexible flight that folds up reports a load factor equal to `air force / weight` computed from the same state, within 1 percent. *Checked at `tests/fold_up.rs`, not at all other tests.* *Closed on 2026-12-13* by `tests/load_factor.rs`: in a bending flight and in a watched stiff flight of the Basic at 15 m/s, every strain and the fold-up report `|F| / (m g)` of the surface loads within 1 %. The load factor now lives in `flight/fold_up.rs`, `load_factor`; the match guard on `Coupling::Flown` no longer exists.
14. **The match between mesh model and stiff model has no negative test.** `paper-flight/src/flex/model.rs`, `matches_model` (line 342): replaced by `true` is missed, and `&&` to `||` (line 344) and the tolerances `MASS_MATCH * ...` (lines 343 to 345, `*` to `+` or `/`). The only caller in the tests (`flex/checks.rs:431`) asserts that the check holds. Test to write: a mesh whose mass is 5 percent off, and one whose centre of mass is off by 5 percent of the reach, must make `matches_model` return `false`. *Closed on 2026-12-13* by `a_mesh_that_is_off_in_mass_centre_or_inertia_does_not_match_the_model` (`flex/model.rs`): a square plate whose mass, centre or inertia is off by 5 % or by ten times the tolerance does not match; within a tenth of the tolerance it does.
15. **Power of a load.** `paper-flight/src/flex/air.rs`, `Load::power` (line 359): replaced by 0.0 or -1.0, and `+` to `-`, all missed; `Load::scaled` (line 353: force and torque divided instead of multiplied). The power is the input of `EnergyGuard`, which cuts the air force when the plane would gain energy from the air. Test to write: for a load with known force, torque and work and known rates, `power` equals the hand-computed sum; a guard test where the paper's `work` term decides the cut. Not checked against `flex/checks.rs`. *Closed on 2026-12-13* by `the_power_of_a_load_sums_its_force_torque_and_work_on_the_paper` (`flex/air.rs`), power and `Load::scaled` with hand values. Not written: a guard test where the paper's `work` decides the cut; the guard's rule is pinned in `air/guard.rs` and its input is now pinned here.
16. **Closest point on a triangle.** `paper-flight/src/flex/air.rs`, `closest_on_triangle` (lines 181 to 208): `-` to `+` in 12 places missed. The function gives the weights of a sample point in a triangle, used for the air load on mesh paper (`region`, line 165) and for coupling (`flex/probe/coupling.rs`). The tests use points that fall inside the triangle, so the branches for the edges and corners (the Ericson regions) are not needed. Tests to write: a point beyond each of the three edges and each corner of a triangle gives the known weights, for example `[0.5, 0.5, 0.0]` beyond the middle of edge `ab`. *Closed on 2026-12-13* by `a_point_beyond_each_edge_and_corner_gets_the_weights_of_its_closest_point` (`flex/air.rs`): one point in each of the seven regions of a triangle without symmetry.
17. **Mesh and solver internals with a result that nobody compares.** `flex/sparse.rs` `reverse_cuthill_mckee` (lines 266 to 271: choice of the start point and the depth, 6 mutants missed), `flex/modes.rs` `lowest_modes` (the random seed, line 194, and the block width, line 186), `flex/mesh.rs` `lattice` (lines 350 to 355: size of the triangle lattice, 7 mutants), `flex/triangulate.rs` `flip_all` and `cut_ears`. These change the order or the start of an iteration, not the result, as long as the solver converges; some are probably equivalent (group b), but no test pins the mesh (point count, area, smallest angle) that `lattice` and `triangulate` produce. Test to write: a mesh of a square of known size has a known number of points and no triangle with an angle below a set limit. Not checked. *Partly closed on 2026-12-13* by `the_inner_points_of_a_rectangle_are_the_lattice_points_clear_of_its_sides` (`flex/mesh.rs`, `lattice`: the count of points, their clearance, the equilateral spacing). Open: the smallest angle of `triangulate`, and `reverse_cuthill_mckee` and `lowest_modes`, whose mutants change the order or the start of an iteration, not its result (probably group b).
18. **Program API.** `paper-fold/src/program.rs`: `truncate_steps` line 445, `validate` lines 372 and 390, `Motion::same_kind`, `MirrorLine::on_paper` for a sheet wider than high. One assertion each.
19. **Smaller:** `detail.rs` `crossed` line 102 and the constants `THROUGH_CORNER`, `ON_THE_LINE`, `TOUCH` (can change tenfold unnoticed); `paper.rs` `on_sheet_edge`; `shape/frame.rs` `lifted` for mirrored paper; `shape/stack.rs` `Level::pile`; `mirror.rs` `guides_of_last_step` and `Symmetry::is_symmetric`.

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
- `paper-flight`: `flex/` shards 8 and 9 of 10 (246 mutants), lost with the machine (exit 75 at 03:11), and everything outside `aero/`, `sim/`, `flex/` (2918 mutants: `handling/`, `structure/`, `lattice/`, `throw.rs`, `mass.rs`, `model.rs`, `surface.rs`, and others). To finish `flex/` run `--shard 8/10` and `--shard 9/10` with the same filter and options as the others.
- The 128 `paper-flight` timeouts were not rerun alone (see the counts).
- Gaps 5, 12 to 17 are triaged by reading the code and a search in `tests/`, not by running a test for each.
- The 9 `paper-fold` timeouts were not rerun alone: `VertexGrid::cell_of` (5), `GuideLine::crosses -> true`, `joined.rs` `components::find`, `SheetSize::area` (2). Shard 0 of 6 ran with a 30 s timeout under load, so its two timeouts may be slow runs.
- `paper-geom` mutants that the tests of `paper-fold` or `paper-flight` catch: rerun the 27 with `--test-package paper-geom,paper-fold`.

## How to run it again

1. Ask the owner for a box (`tools/cloud-box up`); the main session starts it.
2. Install cargo-mutants on the new box with the first command above.
3. Run one shard at a time with `--shard k/n` and the same filters and `n` for all shards of a crate; give `--output`, `--baseline=skip` and a `--timeout` (at least 5 times the test time measured on that box, more when the box is shared).
4. Keep the load low: 8 jobs (`-j 8`) with `RUST_TEST_THREADS=3` or 4. At 16 jobs the load reached 200 on 64 cores in one run, and the box was shared with other jobs. For `paper-flight`, 8 jobs took 560 to 990 s per shard of 110 to 130 mutants, with the load of the box at 2 to 65 at the end of a shard.
5. Pull `mutants.out` with `--pull` and read `missed.txt`; the `diff/` folder shows each change.
