# Checks of the bending chord without a flow:
#   julia --project=tools/flow-sim tools/flow-sim/test/beam.jl
#
# 1. A beam under its weight, carried by two forces at its ends: the sag at mid-span against
#    the beam formula 5 w l^4 / (384 D) (small bends).
# 2. A free beam thrown with a spin and no load: it keeps its momentum, its angular momentum
#    and stays straight.
include(joinpath(@__DIR__, "..", "src", "FlowSim.jl"))
using .FlowSim, StaticArrays, LinearAlgebra, Printf
using .FlowSim: Beam, beam_step!, nodes, centre_of_mass

for n in (12, 24, 48)
    len, mu, D, g = 100.0, 0.3, 4.0e4, 0.01
    bm = Beam(n, len, mu, D, 2.0, SA[0.0, 0.0], 0.0; added=0.0)
    w = mu * g
    f = [SA[0.0, 0.0] for _ in 1:n+1]
    f[1] = f[end] = SA[0.0, w * len / 2]
    for _ in 1:40000                      # the implicit step damps the swinging; the rest is the balance
        beam_step!(bm, f, SA[0.0, -g], 2.0)
    end
    X = nodes(bm)
    sag = (X[1][2] + X[end][2]) / 2 - X[n÷2+1][2]
    @printf("%2d links: sag %.4f, beam formula %.4f, ratio %.3f\n", n, sag, 5 * w * len^4 / (384 * D), sag / (5 * w * len^4 / (384 * D)))
end

let n = 24
    bm = Beam(n, 100.0, 0.3, 4.0e4, 2.0, SA[0.0, 0.0], 0.3; added=0.0)
    bm.qd[1:2] .= (0.5, 0.2)
    ω = 0.01
    bm.qd[3:end] .= ω
    # the first node's velocity so that the centre of mass moves at (0.5, 0.2)
    bm.qd[1] += ω * 50 * sin(0.3); bm.qd[2] -= ω * 50 * cos(0.3)
    f = [SA[0.0, 0.0] for _ in 1:n+1]
    V = SA[0.0, 0.0]
    for _ in 1:4000
        V, _ = beam_step!(bm, f, SA[0.0, 0.0], 0.25)
    end
    X = nodes(bm)
    @printf("free spin: centre of mass velocity (%.4f, %.4f) (set: 0.5, 0.2); angular rates %.5f to %.5f (set: %.5f); length %.3f\n",
        V[1], V[2], minimum(bm.qd[3:end]), maximum(bm.qd[3:end]), ω, norm(X[end] - X[1]))
end
