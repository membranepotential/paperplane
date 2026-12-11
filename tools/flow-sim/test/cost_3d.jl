# What a step in three dimensions costs on this machine's GPU (a timing, not a result):
#   julia -t 2 --project=tools/flow-sim tools/flow-sim/test/cost_3d.jl [cells per edge ...]
#
# A stiff A4 plate (chord 1, span 1.41, thickness 4 cells) held at 30 degrees in a stream, in a
# cube of the given edge. Prints the time per step and the GPU memory in use.
using WaterLily, BiotSavartBCs, StaticArrays, CUDA, Printf

function cost(N; L=N ÷ 4, steps=30, T=Float32)
    half = SA{T}[L/2, 1.41f0*L/2, 2]
    c, s = cos(T(π / 6)), sin(T(π / 6))
    centre = SA{T}[N/2, N/2, N/2]
    function sdf(x, t)
        y = x - centre
        q = abs.(SA[c*y[1]+s*y[3], y[2], -s*y[1]+c*y[3]]) - half
        sqrt(sum(abs2, max.(q, 0))) + min(maximum(q), 0)
    end
    sim = BiotSimulation((N, N, N), (1.0f0, 0.0f0, 0.0f0), L; ν=L / 1000, body=AutoBody(sdf), T, mem=CuArray)
    for _ in 1:5
        sim_step!(sim)
    end
    CUDA.synchronize()
    t0 = time()
    for _ in 1:steps
        sim_step!(sim)
    end
    CUDA.synchronize()
    per = (time() - t0) / steps
    used = CUDA.used_memory() / 2^30
    @printf("%d^3 cells (%.1f million), %d cells per chord: %.0f ms per step, %.1f ns per cell and step, %.2f GiB on the GPU (%.0f bytes per cell), time step %.3f\n",
        N, N^3 / 1e6, L, 1e3 * per, 1e9 * per / N^3, used, used * 2^30 / N^3, sim.flow.Δt[end])
end

for N in (isempty(ARGS) ? [96, 128, 192] : parse.(Int, ARGS))
    cost(N)
    GC.gc(); CUDA.reclaim()
end
