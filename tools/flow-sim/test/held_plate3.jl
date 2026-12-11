# The drag of a held flat plate with ends, broadside to a stream, on the grid of the coarse runs
# of the falling sheet (`aspect=`), with WaterLily's own time stepping:
#   julia -t 1 --project=. test/held_plate3.jl [gpu] [cells per chord=32] [thickness in cells=4] [Re=1000] [end time=10]
# Measured drag coefficients of thin rectangular plates of this aspect ratio lie near 1.15 to 1.2.
using WaterLily, BiotSavartBCs, StaticArrays, Printf
const GPU = "gpu" in ARGS
GPU && using CUDA
nums = [parse(Float64, a) for a in ARGS if a != "gpu"]
L = Int(get(nums, 1, 32)); thick = get(nums, 2, 4.0); Re = get(nums, 3, 1000.0); tend = get(nums, 4, 10.0)

function held(L, thick, Re, tend; aspect=1.414, T=Float32, mem=GPU ? CuArray : Array)
    N = 5L; Nz = round(Int, (aspect + 2.5) * L)
    half = SA{T}[L/2, thick/2, aspect*L/2]
    centre = SA{T}[N/2+0.31f0, N/3+0.17f0, Nz/2+0.23f0]
    function sdf(x, t)
        q = abs.(x - centre) - half
        sqrt(sum(abs2, max.(q, 0))) + min(maximum(q), 0)
    end
    sim = BiotSimulation((N, N, Nz), (zero(T), one(T), zero(T)), L; ν=L / Re, body=AutoBody(sdf), T, mem)
    area = L * aspect * L
    sum_cd = 0.0; n = 0; next = 1.0
    while sim_time(sim) < tend
        sim_step!(sim)
        cd = 2 * WaterLily.total_force(sim)[2] / area
        t = sim_time(sim)
        t > 4 && (sum_cd += cd; n += 1)
        if t >= next
            @printf("t = %5.2f  drag coefficient %.3f\n", t, cd); next += 1.0
        end
    end
    @printf("%d cells per chord, %g cells thick, Re %g: mean drag coefficient over t = 4 to %g: %.3f\n", L, thick, Re, tend, sum_cd / max(n, 1))
end

held(L, thick, Re, tend)
