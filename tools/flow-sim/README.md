# flow-sim

A flow simulation of a falling sheet: a plate in a viscous flow, as a section without ends in two dimensions (stiff, or bending along its chord) or as a stiff sheet with ends in three dimensions. It is experiment E1 of [the next flight model](../../docs/flight/next-model.md): a reference to hold the fast flight model against. It is not part of the game and not part of the workspace, and nobody has reviewed its code.

## State

On 2026-12-12 the tool is saved here as it was run, not repaired. A review of it (R27) found:

- **Holds:** two of the three measured plates of Andersen, Pesavento and Wang (2005) come out within 1 to 12 % at 128 cells per chord; a thrown bending section folds within tens of milliseconds under loads of 13 to 33 times its weight; the sheet with ends in three dimensions is not usable.
- **Does not hold:** that the gap to the flight model's moment comes from the wake's memory (the gap is real, its cause is not identified); the kind of motion of a stiff A4 section (it changes with the grid); that a bending section sinks almost straight down (trust low).
- **Three checks fail:** a case the paper computed itself (an ellipse with `I*` 0.17, a steady tumble in the paper) comes out irregular on 64 cells per chord, as does the third measured plate (1/8 thick); the loads on a held section change by a factor of 2.4 between two grids; the loads on a section turned fast break an energy bound.

No number of this tool is used in the flight model. The experiment, its review and the repairs the review asks for: [research page 18](../../docs/research/18-flow-simulation.md). The repairs are a step of [the plan](../../docs/ROADMAP.md).

## Results

- [results/tables.txt](results/tables.txt): the key tables of the runs of 2026-12-11, in git.
- `out/`: every run of 2026-12-11 with its series (`.csv`), checkpoints, logs, saved vorticity fields (`*-fields/`, `.f32`), pictures and films: 1,636 files, 3.2 GB. It is not in git and exists only on the machine that ran them. The folders: `runs/` and `test/` (the measured plates and the checks), `a4/` (the A4 section), `fast/` (the flight model's runs of the same plates), `night-box/` (the rented machine), `night-gpu/` (the laptop's graphics card).

## What it computes

- **The flow:** the Julia package [WaterLily.jl](https://github.com/WaterLily-jl/WaterLily.jl) (package version 1.12.0), an immersed-boundary solver on a fixed grid of square cells, with the boundary conditions of [BiotSavartBCs.jl](https://github.com/WaterLily-jl/BiotSavartBCs.jl) (package version 1.2) (still fluid at infinity, computed from the vorticity inside the grid). `Manifest.toml` pins the versions, because `src/FlowSim.jl` calls internal functions of both.
- **The frame:** the grid moves with the body's centre of mass and does not turn. The body turns in place. The far field moves at minus the body's velocity, and the frame's acceleration acts on the fluid as a uniform force.
- **The body:** one of three.
  - A stiff section with three freedoms (`run_case`).
  - A chain of stiff links with a bending spring at every joint (`run_chain`, `src/Chain.jl`; `stiffness=`). The chain has no contact with itself: a run ends when the chord has folded to half its length.
  - A stiff flat sheet with ends in three dimensions (`run_plate3`, `src/Span.jl`; `aspect=`). It moves in its plane of symmetry only, with the section's three freedoms.
- **The coupling:** the fluid's reaction to acceleration (the added mass) is larger than the body's own mass, so a plain explicit step diverges. An estimate of the added mass stands on both sides of the body's equation, as in WaterLily's free-ellipse example. It changes nothing once the acceleration is smooth in time. The chain adds a damping in proportion to its stiffness and the time step, without which the delayed estimate drives its bending modes.

Units: lengths in chords `L`, speeds in `ut = sqrt(2 (m - m_displaced) g / (rho L))`, the speed at which a drag coefficient of 1 on the chord carries the weight. For an 80 g/m² sheet in air `ut` is 1.13 m/s.

## Run

Julia 1.13 (every run of 2026-12-11 used Julia 1.13.4, on the laptop and on the rented machine; `Manifest.toml` pins it and the packages) and `uv` for the Python scripts. `gpu=true` needs an NVIDIA GPU. Measured speeds per cell and step: 45 to 75 ns on a GTX 1650 in two dimensions and 70 to 100 ns in three; on a rented machine with 64 processors 100 ns with 8 threads in two dimensions and about 300 ns with 16 threads in three (more threads do not help there).

```sh
cd tools/flow-sim
julia --project=. -e 'using Pkg; Pkg.instantiate()'
julia -t 3 --project=. run.jl                                   # lists the presets
julia -t 3 --project=. run.jl andersen-rect8 L=128 gpu=true name=rect8-L128 out=out/runs
julia -t 3 --project=. run.jl a4-210-drop L=128 theta0=5 gpu=true name=a4-210-drop5 out=out/runs
julia -t 3 --project=. run.jl a4-210-drop L=128 theta0=5 stiffness=0.017 gpu=true name=a4-210-drop5-bends out=out/runs
julia -t 8 --project=. run.jl a4-210-drop L=32 beta=1/8 Re=1000 box=5 kind=rect theta0=5 aspect=1.414 name=span-drop5 out=out/runs
```

Every field of `Case` in `src/FlowSim.jl` is a `key=value` argument: `L` cells per chord, `box` the grid's edge in chords, `Re`, `beta` the thickness over the chord, `theta0`, `speed0`, `path0`, `tend`, `drop`, `every` (save the vorticity every so many time units). `stiffness=<D / (rho ut^2 L^3)>` makes the chord bend. `aspect=<span / chord>` gives the sheet ends.

Each run writes `<out>/<name>.csv`: time, place, angle, velocities, turning rate, and the fluid's force and moment over the weight.

## Stop and continue

Every run can be stopped at any moment and started again with the same command.

- A run writes its full state to `<out>/<name>.ckpt` every `checkpoint=2` time units, and keeps the one before as `<name>.ckpt.1`. The file is written under a temporary name and renamed, so a run that is killed while writing leaves a whole checkpoint.
- Started with the same parameters, a run continues from the newest checkpoint and cuts its series file back to that moment. With other parameters it stops with an error instead of mixing two runs. The end time `tend` is not among them.
- `wall=<seconds>` stops a run with a checkpoint when that wall time is used up.
- A run that has reached its end writes `<name>.done`. Started again, it does nothing. To continue it past its end, remove the marker and give a larger `tend`.

```sh
julia -t 3 --project=. run.jl a4-210-drop L=128 theta0=5 drop=Inf tend=80 wall=600 name=long out=out/runs   # ten minutes
julia -t 3 --project=. run.jl a4-210-drop L=128 theta0=5 drop=Inf tend=80 wall=600 name=long out=out/runs   # the next ten
```

A sweep is a list of independent cases, one per line (`sweeps/night.txt`). `sweep.sh` runs them side by side, skips the complete ones and continues the others, so running it again is always safe. It exits with 10 while cases are left.

```sh
./sweep.sh sweeps/night.txt out/night 4 540              # 4 threads per case, at most 9 minutes
./remote.sh ../cloud-box sweeps/night.txt night 4 6 540  # on the rented machine: at most 6 chunks of 9 minutes
JOBS=2 ./sweep.sh sweeps/night-gpu.txt out/night-gpu 1 36000 gpu=true   # on the GPU, two at a time
```

A line of the list can carry `threads=<n>` for that case. Each case uses its number of threads and no more, so the load of a sweep is the sum over the cases that run; `JOBS=<n>` limits how many run at a time. The second header line of every series, and the log line of every continuation, name the machine, the processor or graphics card, and the number format (all runs so far: single precision).

`remote.sh` runs each chunk as one job of `tools/cloud-box run` and copies `out/night` back after it. When the machine is gone it stops at once; the checkpoints of the last finished chunk are in `out/night` then (`cloud-box fetch <job>` brings back what the lost chunk had saved), and `sweep.sh` continues them locally. `out/` is in `.gitignore`. `remote.sh` has not been run since `out/` is ignored: check what `tools/cloud-box run` copies to the machine (the checkpoints in `out/` must travel with it) before the next rented run.

`queue.sh` runs cases one after the other on the GPU.

## Analyse

```sh
cd analysis
uv run analyse.py ../out/runs/rect8-L128.csv --skip 40 --ut 16.44 --chord 0.648    # means over whole turns or swings
uv run analyse.py ../out/runs/a4-210-drop5.csv --flight --ut 1.1318 --chord 0.21   # one flight: end, turns, reversals
uv run analyse.py ../out/runs/long.csv --flight --drop 9.524 --ut 1.1318 --chord 0.21   # cut at 2 m of fall
uv run plot.py path ../out/runs/rect8-L128.csv -o path.png
uv run plot.py wake ../out/runs/rect8-L128-fields -o wake.png --frames 100,104,108,112
uv run plot.py film ../out/runs/rect8-L128-fields -o film.mp4
uv run fast_model.py fly -o fast.csv --theta0 5 --drop 9.52      # the planar copy of the fast model, same plate
uv run fast_model.py loads ../out/runs/a4-210-drop5.csv -o loads.csv   # the fast model's loads at the simulated motion
uv run fast_scan.py                                              # the fast model's falling plate over a range of I*
```

`fast_model.py` uses the planar copy of the flight model, `analysis/planar_r15.py` (the flight model's equations in one vertical plane, written again in Python on 2026-12-11; it does not follow later changes of the flight model), and, for `cli`, a built `paper-cli` (set `PAPER_CLI`).

## Checks

```sh
julia -t 3 --project=. test/added_mass.jl     # the pressure force against the added mass of ideal theory
julia --project=. test/beam.jl                # the bending chord without a flow against the beam formula
julia -t 1 --project=. test/checkpoint.jl     # a run stopped and continued against a run in one piece
julia -t 2 --project=. test/static_moment.jl gpu rect 0.125 64 3200 2 5   # force and moment on a held section
julia -t 1 --project=. test/cost_3d.jl        # time and memory per cell in three dimensions on the GPU
./timing.sh                                   # speed on the CPU
julia -t 1 --project=. test/held_plate3.jl gpu            # drag of a held plate with ends on the coarse 3D grid
julia -t 1 --project=. test/spun_plate.jl gpu 2 32 3      # moment on a plate turned at a fixed rate (add 2d for the section)
```

The sheet with ends is not validated. On 32 cells per chord with 4 cells of thickness, a held plate has a drag coefficient of 0.77 over the first 8 chords of travel where measured plates have about 1.15 to 1.2, and a sheet released at 20 degrees spins up without bound after its first turn-over, with a time step of 0.25 and of 0.1 cells per unit speed.

`test/checkpoint.jl` gives identical series with one thread. With several threads the solver does not repeat itself to the last digit: two equal runs in one piece differ in the last printed digits after a few steps, and a continued run differs from them by the same amount.
