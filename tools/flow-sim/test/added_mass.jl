# A check of the pressure force and moment against ideal theory:
#   julia -t 3 --project=tools/flow-sim tools/flow-sim/test/added_mass.jl [cells per chord ...]
#
# An ellipse at rest in still fluid is accelerated for a few steps (along its normal, along its
# chord, or in rotation). Before vorticity has spread, the fluid's force is the added mass
# times the acceleration: pi a^2 (normal), pi b^2 (along the chord), pi (a^2 - b^2)^2 / 8
# (rotation), with a and b the half axes and fluid density 1.
include(joinpath(@__DIR__, "..", "src", "FlowSim.jl"))
using .FlowSim, WaterLily, BiotSavartBCs, StaticArrays, Printf

function measure_added(L; beta=1 / 8, kind=:ellipse, box=6, steps=12, acc=0.01, T=Float32)
    N = box * L
    a, b = T(L / 2), T(beta * L / 2)
    centre = SA{T}[N/2+0.31f0, N/2+0.17f0]
    out = Float64[]
    for mode in (:normal, :chord, :turn)
        body = AutoBody(FlowSim.shape(kind, a, b), RigidMap(centre, zero(T); ω=zero(T)))
        sim = BiotSimulation((N, N), (0.0f0, 0.0f0), L; U=1, ν=L / 1200, body, T, Δt=0.25)
        V = SA[0.0, 0.0]; ω = 0.0; θ = 0.0
        A = mode === :normal ? SA[0.0, -acc] : mode === :chord ? SA[-acc, 0.0] : SA[0.0, 0.0]
        α = mode === :turn ? acc / L : 0.0
        sum_f = 0.0; n = 0
        for step in 1:steps
            dt = Float64(sim.flow.Δt[end])
            V += dt * A; ω += dt * α; θ += dt * ω
            sim.body = setmap(sim.body; θ=T(θ), ω=T(ω))
            measure!(sim)
            FlowSim.flow_step!(sim.flow, sim.pois, Tuple(T.(-V)), Tuple(T.(-A)); tol=1e-5)
            f, m = WaterLily.total_force_and_moment(centre, sim.flow, sim.body)
            if step > steps ÷ 2
                sum_f += mode === :normal ? Float64(f[2]) / acc : mode === :chord ? Float64(f[1]) / acc : Float64(m[1]) / α
                n += 1
            end
        end
        push!(out, abs(sum_f / n))
    end
    theory = kind === :ellipse ? (π * a^2, π * b^2, π / 8 * (a^2 - b^2)^2) : (NaN, NaN, NaN)
    out, theory
end

for L in (isempty(ARGS) ? [32, 64, 128] : parse.(Int, ARGS))
    for (kind, beta) in ((:ellipse, 1 / 8), (:rect, 1 / 8), (:stadium, 1 / 32))
        beta * L < 3.5 && continue
        got, theory = measure_added(L; kind, beta)
        flat = (π * (L / 2)^2, π * (beta * L / 2)^2, π / 8 * (L / 2)^4)
        @printf("%-8s beta 1/%-3d L %4d: normal %.3f, chord %.3f, turning %.3f of the flat plate's (normal, pi b^2, turning)", kind, round(Int, 1 / beta), L, got[1] / flat[1], got[2] / flat[2], got[3] / flat[3])
        kind === :ellipse && @printf("; of the ellipse's theory: %.3f, %.3f, %.3f", got[1] / theory[1], got[2] / theory[2], got[3] / theory[3])
        println()
    end
end
