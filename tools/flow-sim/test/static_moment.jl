# The force and moment on a section held still in a stream at a small angle of attack:
#   julia -t 2 --project=tools/flow-sim tools/flow-sim/test/static_moment.jl [gpu] kind beta L Re_U angle [angle ...]
#
# Prints the normal force coefficient, the moment coefficient about the mid-chord (positive
# nose-up, so positive means the stream turns the section further away from edge-on) and
# the centre of pressure ahead of the mid-chord in chords. Thin-plate theory without
# separation: normal force 2 pi alpha, moment pi/2 alpha, centre of pressure 0.25.
include(joinpath(@__DIR__, "..", "src", "FlowSim.jl"))
using .FlowSim, WaterLily, BiotSavartBCs, StaticArrays, Printf, Statistics
const GPU = "gpu" in ARGS
if GPU
    using CUDA
end

function static_loads(kind, beta, L, ReU, αdeg; box=6, passes=30, T=Float32)
    N = box * L
    a, b = T(L / 2), T(beta * L / 2)
    centre = SA{T}[N/2+0.31f0, N/2+0.17f0]
    U = 1.0f0
    body = AutoBody(FlowSim.shape(kind, a, b), RigidMap(centre, T(-deg2rad(αdeg)); ω=zero(T)))
    sim = BiotSimulation((N, N), (U, 0.0f0), L; U, ν=U * L / ReU, body, T, mem=GPU ? CuArray : Array)
    fn = Float64[]; fa = Float64[]; mo = Float64[]; ts = Float64[]
    while sim_time(sim) < passes
        sim_step!(sim)
        f, m = WaterLily.total_force_and_moment(centre, sim.flow, sim.body)
        f = -Array(f); m = -Array(m)
        θ = -deg2rad(αdeg)
        q = 0.5 * U^2 * L
        push!(fn, (-f[1] * sin(θ) + f[2] * cos(θ)) / q); push!(fa, (f[1] * cos(θ) + f[2] * sin(θ)) / q)
        push!(mo, -m[1] / (q * L)); push!(ts, sim_time(sim))
    end
    late = ts .> passes / 2
    mean(fn[late]), mean(fa[late]), mean(mo[late]), std(mo[late])
end

args = filter(!=("gpu"), ARGS)
kind = Symbol(args[1]); beta = eval(Meta.parse(args[2])); L = parse(Int, args[3]); ReU = parse(Float64, args[4])
for αs in args[5:end]
    α = parse(Float64, αs)
    cn, ca, cm, sd = static_loads(kind, beta, L, ReU, α)
    @printf("%-8s beta %.4f L %3d Re %.0f alpha %4.1f deg: normal %.4f (per rad %.2f), along the chord %.4f, moment %.5f +- %.5f (per rad %.3f), centre of pressure %.3f chords ahead of the middle\n",
        kind, beta, L, ReU, α, cn, cn / deg2rad(α), ca, cm, sd, cm / deg2rad(α), cm / cn)
end
