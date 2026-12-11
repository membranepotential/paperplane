# flow-sim

A flow simulation of a falling section of a sheet: a plate without ends in a viscous flow in two dimensions, stiff or bending along its chord. It is experiment E1 of [the next flight model](../../docs/flight/next-model.md): a reference to hold the fast flight model against. It is not part of the game and not part of the workspace, and nobody has reviewed its code.

## What it computes

- **The flow:** [WaterLily.jl](https://github.com/WaterLily-jl/WaterLily.jl) 1.12, an immersed-boundary solver on a fixed grid of square cells, with the boundary conditions of [BiotSavartBCs.jl](https://github.com/WaterLily-jl/BiotSavartBCs.jl) 1.2 (still fluid at infinity, computed from the vorticity inside the grid). `Manifest.toml` pins the versions, because `src/FlowSim.jl` calls internal functions of both.
- **The frame:** the grid moves with the body's centre of mass and does not turn. The body turns in place. The far field moves at minus the body's velocity, and the frame's acceleration acts on the fluid as a uniform force.
- **The body:** three freedoms of a stiff section (`run_case`), or a chain of stiff links with a bending spring at every joint (`run_chain`, `src/Chain.jl`).
- **The coupling:** the fluid's reaction to acceleration (the added mass) is larger than the body's own mass, so a plain explicit step diverges. An estimate of the added mass stands on both sides of the body's equation, as in WaterLily's free-ellipse example. It changes nothing once the acceleration is smooth in time.

Units: lengths in chords `L`, speeds in `ut = sqrt(2 (m - m_displaced) g / (rho L))`, the speed at which a drag coefficient of 1 on the chord carries the weight. For an 80 g/m² sheet in air `ut` is 1.13 m/s.

## Run

Julia 1.13, `uv` for the Python scripts, an NVIDIA GPU for `gpu=true` (optional; the CPU works and is about ten times slower).

```sh
cd tools/flow-sim
julia --project=. -e 'using Pkg; Pkg.instantiate()'
julia -t 3 --project=. run.jl                                   # lists the presets
julia -t 3 --project=. run.jl andersen-rect8 L=128 gpu=true name=rect8-L128 out=../../target/flow-simulation/runs
julia -t 3 --project=. run.jl a4-210-drop L=128 theta0=5 gpu=true name=a4-210-drop5 out=../../target/flow-simulation/runs
julia -t 3 --project=. run.jl a4-210-drop L=128 theta0=5 stiffness=0.017 gpu=true name=a4-210-drop5-bends out=../../target/flow-simulation/runs
```

Every field of `Case` in `src/FlowSim.jl` is a `key=value` argument: `L` cells per chord, `box` the grid's edge in chords, `Re`, `beta` the thickness over the chord, `theta0`, `speed0`, `path0`, `tend`, `drop`, `every` (save the vorticity every so many time units). `stiffness=<D / (rho ut^2 L^3)>` makes the chord bend. `queue.sh` runs several cases one after the other.

Each run writes `<out>/<name>.csv`: time, place, angle, velocities, turning rate, and the fluid's force and moment over the weight.

```sh
cd analysis
uv run analyse.py ../../../target/flow-simulation/runs/rect8-L128.csv --skip 40 --ut 16.44 --chord 0.648
uv run plot.py path ../../../target/flow-simulation/runs/rect8-L128.csv -o path.png
uv run plot.py wake ../../../target/flow-simulation/runs/rect8-L128-fields -o wake.png --frames 100,104,108,112
uv run fast_model.py fly -o fast.csv --theta0 5 --drop 9.52      # the planar copy of the fast model, same plate
uv run fast_model.py loads ../../../target/flow-simulation/runs/a4-210-drop5.csv -o loads.csv
```

`fast_model.py` needs the planar copy of the flight model (`library/scripts/next-model/r15/planar_r15.py`, not in git; set `PLANAR_R15`) and, for `cli`, a built `paper-cli` (set `PAPER_CLI`).

## Checks

```sh
julia -t 3 --project=. test/added_mass.jl     # the pressure force against the added mass of ideal theory
julia --project=. test/beam.jl                # the bending chord without a flow against the beam formula
```
