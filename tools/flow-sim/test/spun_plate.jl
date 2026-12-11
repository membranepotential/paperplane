# The fluid's moment on a plate that is turned at a fixed rate in a stream, with WaterLily's own
# time stepping and no coupling to a body's motion:
#   julia -t 1 --project=. test/spun_plate.jl [gpu] [2d] [turning rate * chord / speed = 2] [cells per chord = 32] [turns = 3]
# A plate that turns faster than it would by itself must be braked by the fluid: the mean moment
# has the sign against the turning. The coarse sheet with ends (`aspect=`, 32 cells per chord,
# 4 cells thick, Re 1000) spins up without bound when it falls freely; this test says whether
# the flow on that grid drives the turning or the coupling does.
using WaterLily, BiotSavartBCs, StaticArrays, Printf
const GPU = "gpu" in ARGS
const FLAT = "2d" in ARGS
GPU && using CUDA
nums = [parse(Float64, a) for a in ARGS if a ∉ ("gpu", "2d")]
rate = get(nums, 1, 2.0); L = Int(get(nums, 2, 32)); turns = get(nums, 3, 3.0)

function spun(rate, L, turns; thick=L / 8, Re=1000.0, aspect=1.414, T=Float32, mem=GPU ? CuArray : Array)
    N = 5L; Nz = round(Int, (aspect + 2.5) * L)
    ω = T(rate / L)                                  # stream speed 1
    if FLAT
        half = SA{T}[L/2, thick/2]; centre = SA{T}[N/2+0.31f0, N/2+0.17f0]; dims = (N, N); U = (zero(T), one(T))
        turn = θ -> T(θ)
    else
        half = SA{T}[L/2, thick/2, aspect*L/2]; centre = SA{T}[N/2+0.31f0, N/2+0.17f0, Nz/2+0.23f0]
        dims = (N, N, Nz); U = (zero(T), one(T), zero(T))
        turn = θ -> SA{T}[0, 0, θ]
    end
    function sdf(x, t)
        q = abs.(x) - half
        sqrt(sum(abs2, max.(q, 0))) + min(maximum(q), 0)
    end
    body = AutoBody(sdf, RigidMap(centre, turn(0); ω=turn(ω)))
    sim = BiotSimulation(dims, U, L; ν=L / Re, body, T, mem)
    scale = FLAT ? L^2 / 2 : L^2 * aspect * L / 2    # 1/2 rho U^2 * chord * area
    θ = 0.0; sum_m = 0.0; n = 0; next = 0.25
    while θ < 2π * turns
        θ += ω * sim.flow.Δt[end]
        sim.body = setmap(sim.body; θ=turn(θ))
        sim_step!(sim; remeasure=true)
        _, mo = WaterLily.total_force_and_moment(centre, sim.flow, sim.body)
        m = -Float64(mo[end]) / scale                # on the body, about the turning axis
        θ > 2π && (sum_m += m; n += 1)
        if θ / 2π >= next
            @printf("turn %.2f  moment coefficient %+.3f\n", θ / 2π, m); next += 0.25
        end
    end
    @printf("%s, %d cells per chord, turning rate * chord / speed = %g: mean moment coefficient after the first turn %+.3f (positive drives the turning)\n",
        FLAT ? "section" : "sheet with ends", L, rate, sum_m / max(n, 1))
end

spun(rate, L, turns)
