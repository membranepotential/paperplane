# Research: where the flight's time goes

*Measured on 2026-12-13 at commit `c0a4158` (branch `flight-profile`), on an Intel Core i7-9850H (6 cores, 12 threads, 2.6 to 4.6 GHz, AVX2, `lscpu`). The machine was quiet: `uptime` showed a load of 0.9 to 1.9 during the measurements. Nothing in the program was changed. The sources are the commands under [How it was measured](#how-it-was-measured). **My conclusion** marks reasoning; everything else is a measured number. This page decides nothing and has no decision number.*

Back to the [docs index](../README.md).

Used by: nothing yet. It answers the owner's requests [203](../REQUESTS.md#r203) and [204](../REQUESTS.md#r204) (threads, SIMD and numerical libraries are allowed; keep the cost of threading small) with numbers.

## Summary

- **A flight step is mostly air.** A stiff flight step costs 10 to 11 µs. A bending flight step costs 30 to 37 µs, and a stiff flight that watches the bending (the stiff paper of the throw screen and every test throw of the scan) 38 to 48 µs. Three things take 70 to 80 % of a bending step: one dense solve per lattice per step (`Factors::solve`, 19 to 27 %), the bent load of the vortices (`PieceVortices::bent_loads`, 9 to 14 %), and the load of each strip (`strip_load` and `AttachedLoad::at`, 21 to 30 %, of which libm takes 8 to 13 points).
- **The dense solve is slow for its size.** It solves 48 to 144 unknowns. It runs scalar and waits on memory: the running sum of each entry is stored and reloaded at every term. A precomputed inverse applied as a matrix–vector product would cut it from about 10 µs to about 1 µs per step. That is about 20 % of every bending and watched step.
- **The bending model's build wastes time in two places.** The Jacobi solver of the 16 × 16 eigenproblem always runs its full 100 sweeps, because its stop test cannot be met in double precision. That is 9 to 18 % of the build. The subspace iteration of the Nakamura lock never settles and runs all 60 rounds: 350 of its 430 ms. A stop test that only waits for the modes it keeps, or a better shift, would bring the Nakamura lock near the others (about 130 ms).
- **Allocation does not matter in the step loop** (`malloc` and `free` below 0.1 %). Threads would help the scan, not one flight. A numerical library would help the build, not the step.
- **What crosses between threads is small.** A bending model's own arrays are 165 to 222 kB. Its flight model's lattices add 140 to 260 kB of strips and 250 to 620 kB of vortices, which a clone shares through an `Arc`. One kept state is 104 bytes, or 248 bytes with the shape. A flight of 3 s has 6,001 kept states. Cloning The Champ's bending model takes 0.06 ms.

## The numbers before

Command: `PROFILE_RUNS=7 cargo test --release -p paper-lab profile::the_time -- --ignored --nocapture --test-threads 1`. The median of 7 runs of each case. **Steps** are physics steps of 0.5 ms (`PHYSICS_DT`). **Start** is the time to build the flight itself (`Simulation::new`, `stiff_watched`, `flexible`); for bending paper that holds the balance at release ([D61](../flight/model.md#d61-the-flight-starts-in-the-shape-that-balances-the-release-load)). **µs per step** leaves the start out.

| Case | What runs |
|---|---|
| rigid model | `FlightModel::new` |
| bending model | `Structure::new`, then `FlexModel::new` |
| rigid flight | `Simulation::new`, flown up to 3 s |
| stiff flight | `Simulation::stiff_watched`, as the throw screen flies stiff paper, up to 3 s |
| bending flight | `Simulation::flexible`, up to 3 s |
| scan | The three test throws of one speed of the scan for "can fold up" ([D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)): `stiff_watched` at 25 m/s, exact and turned by ±2° with a bank of ±3°, each up to 2.5 s |

The throw is the throw screen's default: 10 m/s, 10° up, nose 5° above the path. The scan's error stands in for `usually_off` at a full charge. It is half of the bounds of `release_error`, 4° of direction and 6° of bank.

| Plane | Case | Wall time, ms | Steps | µs per step | Start, ms |
|---|---|---:|---:|---:|---:|
| Classic dart | rigid model | 3.4 | | | |
| Classic dart | bending model | 126 | | | |
| Classic dart | rigid flight | 52 | 4,664 | 11.1 | 0.02 |
| Classic dart | stiff flight | 224 | 4,664 | 47.8 | 0.55 |
| Classic dart | bending flight | 173 | 4,633 | 37.1 | 0.52 |
| Classic dart | scan | 785 | 15,000 | 52.2 | 1.52 |
| The Stable | rigid model | 2.8 | | | |
| The Stable | bending model | 128 | | | |
| The Stable | rigid flight | 49 | 4,836 | 10.1 | 0.04 |
| The Stable | stiff flight | 185 | 4,836 | 38.1 | 0.42 |
| The Stable | bending flight | 128 | 4,342 | 29.5 | 0.43 |
| The Stable | scan | 208 | 5,348 | 38.6 | 1.21 |
| Nakamura lock | rigid model | 3.1 | | | |
| Nakamura lock | bending model | 427 | | | |
| Nakamura lock | rigid flight | 52 | 5,082 | 10.2 | 0.03 |
| Nakamura lock | stiff flight | 212 | 5,082 | 41.7 | 0.49 |
| Nakamura lock | bending flight | 166 | 5,099 | 32.5 | 0.46 |
| Nakamura lock | scan | 616 | 15,000 | 40.9 | 2.96 |

All three planes have 8 shape coordinates. The bending flight lands before 3 s. The scan's test throws of the dart and the Nakamura lock all hold for the full 2.5 s at 25 m/s. Two of The Stable's three fold it up early.

A stiff flight that watches the bending costs more per step than a bending flight. Each stage of its RK4 step computes the load on the stiff plane for the body, and the load on the bent plane for the shape: two air loads where the bending flight computes one.

## The profile per case

Command per case: `perf record -e cycles:u -F 999 --user-callchains --call-graph dwarf,16384 -m 16`, then `perf report --no-children --sort dso,symbol`. The binary is the release build with debug information (`CARGO_PROFILE_RELEASE_DEBUG=true`). Each profiled process also builds the plane once. In the flight cases that build is 5 to 10 % of the samples: the rows `solve_each`, `symmetric_eigen` and the sort of `structure::response` that appear there below 1.5 % come from it. The unwinding through the call stacks was often incomplete, so the shares below are **self** time per function. Inclusive shares were not reliable.

### Rigid model (Classic dart, 3.4 ms)

| Self share | Function | Module | Kind of work |
|---:|---|---|---|
| 36 % | the Biot–Savart sum of a horseshoe (`induced`, `segment`, inlined into an iterator `fold`) | `air::lattice::vortex` | Small 3-vector maths, n² pairs of control point and vortex |
| 9 % | `Sheet::paper_at` | `air::lattice::sheet` | Geometry: which paper lies at a point |
| 6 % | `induced` | `air::lattice::vortex` | as above |
| 5 % | `Factors::new` | `linalg` | Dense LU, 48 to 144 unknowns, six lattices |
| 4 % | `ConvexPolygon::contains` | `paper_geom::polygon` | Geometry |

By module: `air::lattice::vortex` 49 %, `air::lattice::sheet` 12 %, `paper_geom::polygon` 8 %, `linalg` 7 %, libc (allocation) 5 %. These rows reach 70 %; the remainder is spread below 1 % per function. At 3 ms this build does not matter; it is listed for completeness.

### Bending model (Classic dart, 126 ms; Nakamura lock, 427 ms)

| Self share, dart | Self share, Nakamura | Function | Kind of work |
|---:|---:|---|---|
| 16 % | 41 % | `Skyline::solve_each` | Sparse Cholesky solve, 1,644 to 1,734 unknowns, 16 right-hand sides at once, once per round of the subspace iteration |
| 9 % | 18 % | `symmetric_eigen` | Dense Jacobi on 16 × 16, once per round (see below) |
| 8 % | 6 % | `Skyline::factor` | Sparse Cholesky factorization, once |
| 15 % | 3 % | Sorting of `LoadPoint`s and `Beyond::add` in `structure::response` | `Structure::new`: sorting and summing load points |
| 5 % | 2 % | `closest_on_triangle` | Footprints: 3-vector maths |
| 3 % | 6 % | `BlockMatrix::times` | Sparse product of 3 × 3 blocks |
| 3 % | 4 % | `lowest_modes` | Gram–Schmidt and the products of the block |

By module, dart: `structure::response` 32 %, `flex::sparse` 30 %, `flex::air` 10 %, `linalg` 9 %, `flex::modes` 7 %. Nakamura: `flex::sparse` 54 %, `linalg` 18 %, `structure::response` 8 %, `flex::modes` 12 %. These reach 90 %.

I split `FlexModel::on_mesh` by timing scopes in a scratch copy that was not committed. Times in ms, one run each:

| Plane | `Structure::new` | Mesh | `Flexibility::free` | `lowest_modes` | Rounds | Footprints and motions |
|---|---:|---:|---:|---:|---:|---:|
| Classic dart | 50 | 8 | 10 | 49 to 59 | 10 | 14 to 17 |
| The Stable | 25 | 8 | 35 to 37 | 43 to 46 | 7 | 18 |
| Nakamura lock | 44 | 7 | 25 | 348 to 379 | **60** | 18 |

`MOST_ROUNDS` is 60. The Nakamura lock reaches it: its eight lowest values do not settle to 1e-6 within 60 rounds. One round costs about 5 to 6 ms.

A second scratch counter in `symmetric_eigen` showed that every 16 × 16 call ran all **100 sweeps**. The stop test is `off ≤ 1e-15 × size`: the norm off the diagonal must fall below 1e-15 of the Frobenius norm of the whole matrix. The eigenvalues `ω²` of the reduced problem span several decades, so rounding keeps the entries off the diagonal above that bound. The usual test, `|a_pq| < ε √(|a_pp a_qq|)` for each pair, ends after a few sweeps.

### Rigid flight (Classic dart, 11 µs a step)

| Self share | Function | Kind of work |
|---:|---|---|
| 37 % | `air::strip::strip_load` | A loop over the strips: per strip, the attached fraction, the plate force and the blend; calls `atan2`, `exp` and `asin` |
| 20 % | libm (`exp`, `atan2`, `asin` and unnamed internals) | Transcendental functions of `strip_load` |
| 18 % | `AttachedLoad::at` | Per strip: the attached load as a quadratic form, 21 products × 6 |
| 10 % | the iterator of `strip_air_loads` | The loop over the strips |
| 2 % | `air_load_and_kept` | Sums and the guard |

By module: `air::strip` 37 %, libm 20 %, `air::lattice::load` 18 %, `air::lattice` 10 %. These reach 85 %, and the build of the plane makes up 5 to 8 % of the rest. The loop runs over the strips of the lattices that take part. A lattice takes part when the air has a component along its direction; a flight usually uses three of the six. The Classic dart has 19 strips in each lattice of ±X and 24 in each of the four others. Every step evaluates the air four times (RK4, [D12](../flight/README.md#d12-fixed-step-integration)).

### Stiff flight that watches the bending (Classic dart, 48 µs a step)

| Self share | Function | Kind of work |
|---:|---|---|
| 21 % | `Factors::solve::<1>` | Dense LU solve, one right-hand side, n = 76 and 48 and 48 |
| 20 % | `strip_load` | as in the rigid flight, here for the stiff and the bent plane |
| 10 % | `AttachedLoad::at` | as above |
| 9 % | `PieceVortices::bent_loads` | Per vortex, the force of its arms on the turned paper: small 3-vector maths |
| 6 % | the iterator of `strip_air_loads` | the loop over the strips |
| 5 % | `flex::air::paper_motion` | Per strip, the motion of the paper as a sum over 8 modes |

By module: `linalg` 22 %, `air::strip` 20 %, libm 12 %, `air::lattice::vortex` 10 %, `air::lattice::load` 10 %, `air::lattice` 8 %, `flex::air` 6 %. These reach 88 %.

### Bending flight (Classic dart, 37 µs a step)

| Self share | Function | Kind of work |
|---:|---|---|
| 27 % | `Factors::solve::<1>` | as above |
| 14 % | `PieceVortices::bent_loads` | as above |
| 13 % | `strip_load` | as above |
| 8 % | the iterator of `strip_air_loads` | |
| 8 % | `AttachedLoad::at` | |
| 6 % | `paper_motion` | |

By module: `linalg` 27 %, `air::lattice::vortex` 15 %, `air::strip` 13 %, libm 8 %, `flex::air` 8 %, `air::lattice` 8 %, `air::lattice::load` 8 %. These reach 87 %.

### Scan (Classic dart, three test throws, 52 µs a step)

The test throws fly like the stiff flight that watches the bending, at 25 m/s. The profile has the same shape: `strip_load` 21 %, `Factors::solve::<1>` 19 %, libm 13 %, `bent_loads` 9 %, `AttachedLoad::at` 9 %, the strip iterator 6 + 3 %, `paper_motion` 6 %. These reach 86 %. At 25 m/s more strips are in separated flow, so libm takes a larger share.

### Why `Factors::solve` is slow

Each step renews the changes of the lattice loads ([D48](../flight/model.md#d48-the-air-sees-the-bent-plane-through-turned-strips-on-the-fixed-lattice); every step since [D104](../flight/model.md#d104-the-airs-loads-on-the-bending-shapes-are-renewed-every-step-and-the-mesh-is-8-mm)). For each lattice that takes part, it solves the vortices' conditions anew: one right-hand side against the kept LU factors of that piece. The Classic dart has one piece per lattice with 76, 76, 48, 48, 48 and 48 vortices, so three lattices cost about 76² + 48² + 48² ≈ 10,400 multiply–adds per step. The largest piece of the gallery has 144 vortices (the Front Four).

`perf annotate` of `Factors::solve::<1>` shows only scalar instructions (`mulsd`, `subsd`, `movsd`), no packed ones. The hottest instruction (30 % of the function) is the store `movsd %xmm1,(%rsi,%r8,8)` of the running sum. With `C = 1` the inner `zip` over the columns of the right-hand side has length one. So each term loads the entry of the result, subtracts and stores it again, and the next term waits for that store. The loop over a column of `L` also reads `lu` with a stride of `n`. About 10,400 terms at about 4 cycles each make about 10 µs, which matches 27 % of 37 µs.

### Other kinds of work, and what is absent

- **Allocation in the step loop:** `malloc`, `free` and `realloc` together are below 0.1 % of every flight profile. The step loop already reuses its buffers (`LatticeChanges` keeps them, `Work` is a fixed array). libc as a whole is 1.2 to 2 %, mostly `memcpy` from an unnamed address.
- **Vectorization elsewhere:** the build targets plain x86-64 (SSE2, two lanes, no FMA). `AttachedLoad::at` already uses packed `mulpd` and `addpd`. `strip_load` and `bent_loads` mix packed and scalar instructions, as glam's `DVec3` compiles on SSE2.

## The candidates, ranked by gain for the effort

The estimates are **my conclusion** from the profile, unless they are marked as measured.

1. **Apply a kept inverse instead of the LU solve in the renewal of the lattice changes** (`PieceVortices::bent_strengths` → `Factors::solve::<1>`). Keep `A⁻¹` per piece, computed once in `Lattice::new` beside the factors or in their place: n² numbers, as the factors are. Each renewal then does one contiguous matrix–vector product that the compiler can vectorize, with several running sums in registers. Evidence: `solve` is 19 to 27 % of watched, bending and scan steps, and it is latency-bound on stored sums. Estimate: the solve falls from about 10 µs to 1 to 2 µs a step; bending and watched steps get **15 to 25 % faster** (the dart's bending step from 37 to about 29 µs, the scan from 52 to about 43 µs). Effort: small, in one file. It changes the strengths in the last bits, so flights are no longer bit-for-bit those of today; the conventions allow that with a decision record. A cheaper step that keeps every bit: keep the order of operations but hold the running sum in a register, a dot product over a row of `L` and of `U`. That gains maybe 20 to 40 % of the solve, 5 to 10 % of a step.
2. **Fix the stop test of `symmetric_eigen`** (`src/linalg.rs`). Stop a sweep when every entry off the diagonal is negligible against its two diagonal entries. Evidence: every 16 × 16 call runs 100 sweeps (counted); the function is 9 % of the dart's build and 18 % of the Nakamura lock's. Estimate: **9 to 18 % of every bending model's build**, about 10 to 75 ms; nothing in flight. Effort: a few lines. The modes change in the last bits.
3. **Let the subspace iteration of `lowest_modes` stop on the modes it keeps.** Today it waits until all 8 lowest values settle to 1e-6, then throws away those at or above `MODE_CAP`. The Nakamura lock never settles and runs all 60 rounds. Evidence: 60 rounds and 350 to 380 ms of a 427 ms build (timed), against 7 to 10 rounds for the others. Estimate: the Nakamura lock's build from about 430 to about 130 ms. Planes that settle today gain nothing. I did not find out which value fails to settle; a value near another (two modes of nearly the same frequency) is the usual cause, and a wider block (`width`) or a test on the eigenvectors' residuals would fix that. Effort: small, but it needs a look at that plane's values first.
4. **A sparse linear algebra library for the build** (for example `faer`, whose sparse Cholesky is supernodal). It would replace `Skyline::factor` and `Skyline::solve_each` in `src/flex/sparse.rs`: 1,644 to 1,734 unknowns, 16 right-hand sides per round. Evidence: these two are 25 % of the dart's build and 47 % of the Nakamura lock's (before candidate 3). Estimate: perhaps 2 to 4 times faster on these two, so **10 to 25 % of a build**, 15 to 60 ms, once per plane. Effort: a new dependency for the core and a check of its licence and of its build for `wasm32`. **Unverified:** I did not measure `faer` here. For the dense pieces of the step (48 to 144 unknowns) a library gains nothing over candidate 1: such sizes are too small for blocked kernels to pay off.
5. **SIMD wider than SSE2** (`-C target-cpu=x86-64-v3`: AVX2 and FMA). The loops with that shape are the product of candidate 1, `AttachedLoad::at` (126 multiply–adds per strip, already packed two-wide) and the Biot–Savart sum of the rigid model's build. Estimate: 5 to 15 % of a step after candidate 1. Against it: a native build for Steam must still run on processors without AVX2 (it needs a check at run time and two code paths), FMA changes results in the last bits, and the browser has only 128-bit SIMD (`simd128`). **My conclusion:** not worth it before candidates 1 to 3.
6. **A faster `strip_load`.** libm takes 8 to 20 % of a step, through `atan2`, `exp` and `asin` per strip and evaluation. There are about 60 to 70 strips of three lattices, four times a step, and twice that in a watched step. A vectorized maths library or cheaper closed forms (the angle of attack from a dot product and a cross product without `atan2`) could save part of it. Estimate: 5 to 10 % of a step. Effort: medium, and the model must stay the same to the eye.

### Threads

[D133](../architecture/threads.md#d133-the-flight-runs-on-its-own-thread-and-talks-to-the-screen-by-messages) puts every flight on one flight thread. What could run there off the frame, and its native size:

| Work | Native time today | Remark |
|---|---|---|
| The bending model of a plane | 126 to 427 ms (with `Structure::new`) | The largest single piece. Candidates 2 and 3 shrink it to about 110 to 130 ms |
| A flight of 3 s | 52 ms stiff without watching, 185 to 224 ms watched, 128 to 173 ms bending | 80 steps a frame of the flight in view are 0.8 to 4 ms; [D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at) counts 0.8 to 3.6 ms, 1.3 to 4.3 ms with bending paper |
| One speed of the scan | 208 to 785 ms for its three test throws | The scan runs one speed after another |

**What a pool of threads would save, as a number (not proposed; the owner ruled a pool out on 2026-12-13):** the three test throws of one speed are independent. With three workers one speed takes the time of its slowest throw, about a third: the dart's 785 ms become about 270 ms. The whole scan of The Stable with stiff paper (170,843 steps in [threads.md](../architecture/threads.md)) is about 6.6 s of one thread at 38.6 µs a step. With three workers that is about 2.2 s, and with six about 1.3 s, if the steps spread evenly. A series of 20 throws is 20 independent flights: 2.6 to 3.5 s of one thread for these planes with bending paper and 3.7 to 4.5 s with stiff paper; with six workers about 0.5 to 0.8 s.

### What will not gain

- **Removing allocations from the step loop:** they are below 0.1 % of a step.
- **A dense linear algebra library for the step** (BLAS, LAPACK, `nalgebra`, `faer`): the matrices are 48 to 144 wide and one right-hand side is solved. A hand-written product (candidate 1) gets nearly all of the gain without a dependency.
- **Threads inside one flight step:** a step is 10 to 50 µs. Handing work to another thread and back costs a few µs each way, and the lattices that take part are only three.
- **Making the rigid model faster:** it is 3 ms once per plane.
- **Caching the load factor of the fold check:** it is computed only while a part is turned beyond the fold limit, which is rare.

## The sizes that would cross between threads

Command: `cargo test --release -p paper-lab profile::the_sizes -- --ignored --nocapture --test-threads 1`. The bytes are the lengths of the arrays times the size of their elements, from what the lab can reach. They leave out the private parts of `Structure` (its surfaces, parts and responses), which the lab cannot see.

| Preset | Points | Modes, kB | Footprints, kB | Panel motions, kB | Part turns, kB | Air mass, kB | **Bending model's own arrays, kB** | Strips of the six lattices, kB | Vortices and factors, kB | Plane, kB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Classic dart | 578 | 108.7 | 53.4 | 10.5 | 0.8 | 0.5 | **177.6** | 150.8 | 350.0 | 3.6 |
| Front Four | 531 | 99.9 | 90.8 | 17.6 | 0.8 | 0.5 | **216.7** | 256.5 | 618.1 | 7.0 |
| Heavy-nosed | 563 | 105.9 | 51.8 | 31.6 | 7.2 | 0.5 | **209.3** | 146.2 | 321.3 | 12.3 |
| Nakamura lock | 560 | 105.3 | 51.8 | 17.6 | 0.8 | 0.5 | **182.9** | 146.2 | 312.4 | 6.9 |
| Suzanne | 574 | 107.9 | 55.0 | 19.9 | 0.8 | 0.5 | **191.1** | 155.2 | 349.2 | 6.9 |
| The Basic | 556 | 104.6 | 51.0 | 5.9 | 0.8 | 0.5 | **165.0** | 144.0 | 306.7 | 2.2 |
| The Champ | 543 | 102.1 | 49.4 | 39.8 | 14.3 | 0.5 | **222.2** | 139.5 | 253.5 | 15.9 |
| The Stable | 548 | 103.1 | 50.2 | 17.6 | 0.8 | 0.5 | **179.0** | 141.8 | 286.5 | 6.8 |

- **What dominates.** In the bending model's own arrays, the modes dominate: 8 patterns of 24 bytes per mesh point, about 100 kB. The footprints come next (48 bytes per strip and mode). In its `Structure`, the flight model's lattices dominate. The strips are 1,152 bytes each, because each holds its `AttachedLoad` of 126 numbers. The vortices with their arms and the LU factors (n² numbers per piece) are behind an `Arc`: a clone shares them, while a serialized message would copy them.
- **A whole bending model with its `Structure`** is therefore about 0.5 to 1.1 MB, plus the private parts of `Structure` that were not counted.
- **One kept state:** `RigidState` is 104 bytes. With bending paper a state also has a `flex::Shape`, 144 bytes (two `Coordinates` of 8 values and a length each), so 248 bytes. A flight of 3 s keeps 6,001 states: 0.62 MB stiff, 1.49 MB bending. Per frame of 80 steps that is 8 to 20 kB if every state crosses, or about 0.5 to 1 kB if only the states the frames show cross.
- **Measured:** cloning The Champ's `FlexModel` (natively, its `Arc`s shared) takes **0.062 ms**, the median of 21. That is a lower bound for copying it once. A serialization would copy about twice the bytes, including the vortices.

**My conclusion:** the owner's worry about serialization fits the bending model (about 1 MB a plane, once per plane) and not the flight (a few kB a frame). A message of 1 MB in a browser is likely some milliseconds. M4 of [threads.md](../architecture/threads.md) measures it in a tab.

## What I could not measure

- **Inclusive shares and callers.** User-space DWARF unwinding broke on many samples: the callers resolved to addresses such as `0xff`. So I report self time and split the bending model's build with timing scopes instead. `perf record --call-graph dwarf` fails outright here unless `--user-callchains` and a small buffer (`-m 16`) are given (`perf_event_paranoid` 2, `perf_event_mlock_kb` 516).
- **Which value of the Nakamura lock's subspace iteration does not settle.** I counted the rounds, not the values.
- **The browser.** All numbers are native. The browser computes a step about six times slower ([D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)).
- **The bytes of the private parts of `Structure`,** and a serialized size. No serialization code was written.
- **The gains themselves.** The estimates of the candidates were not tried; each needs a branch and a measurement against the table above.

## How it was measured

- Harness: `crates/paper-lab/src/profile.rs`, two ignored tests. `the_time_of_builds_and_flights` prints the table of numbers before. `PROFILE_PLANE`, `PROFILE_CASE` and `PROFILE_RUNS` pick one plane, one case and the number of runs for a profiler. `the_sizes_that_would_cross_between_threads` prints the table of sizes and the time of the clone.
- Times: `PROFILE_RUNS=7 tools/in-slot 5 cargo test --release -p paper-lab profile::the_time -- --ignored --nocapture --test-threads 1`.
- Profiles: the same binary built with `CARGO_PROFILE_RELEASE_DEBUG=true`, run once per case under `perf record -e cycles:u -F 999 --user-callchains --call-graph dwarf,16384 -m 16`. Read with `perf report --stdio --no-children --sort dso,symbol -g none` and `perf annotate --stdio -s <function>`. Repetitions: 300 rigid models, 8 and 3 bending models, 25 rigid, 8 watched and 10 bending flights, 3 scans. Each profile holds 1,190 to 2,494 samples, so a share is good to about ±1 point.
- Scratch, not committed: timing scopes in `FlexModel::on_mesh` and in the `bending_model` case, a round counter in `lowest_modes`, and a sweep counter in `symmetric_eigen`.
