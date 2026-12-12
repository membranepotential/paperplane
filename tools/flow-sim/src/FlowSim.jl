"""
A freely falling section (a plate or an ellipse without ends) in a viscous flow in two
dimensions: WaterLily.jl (immersed boundary on a fixed grid) with the boundary
conditions of BiotSavartBCs.jl (still fluid at infinity), coupled to the three
freedoms of a stiff body.

Frame: the grid moves with the body's centre of mass and does not turn. The body turns
in place. The fluid far away moves at `-V`, with `V` the body's velocity in the room,
and the frame's acceleration acts on the fluid as a uniform body force, so the solver's
pressure is the true pressure.

Units inside the solver: one grid cell, the speed `ut = sqrt(2 (m - m_displaced) g / (rho_f L))`
(the speed at which a drag coefficient of 1 on the chord carries the weight), fluid density 1.
The outputs are in chords `L` and in `ut`.
"""
module FlowSim

using WaterLily, BiotSavartBCs, StaticArrays, Printf, LinearAlgebra
using WaterLily: conv_diff!, BDIM!, CFL, perBC!, project_source, mult, L₁, L₁L∞, Vcycle!, smooth!,
    l1n_tol, ∂, @loop, @inside, inside, total_force_and_moment
# `inside_u` is BiotSavartBCs' own (indices with the component), not WaterLily's (cells only).
using BiotSavartBCs: BiotSavartPoisson, fill_ω!, body_ω!, biotBC!, pflowBC!, inside_u
using Base: front

export Case, run_case, run_chain, run_plate3, paper_case, plate_case

# ------------------------------------------------------------------ shapes
# Signed distance in body axes: x along the chord, y along the normal. `a` is half the
# chord, `b` half the thickness. `sabs` has slope -1 or +1 at zero, never 0, so that the
# normal is defined on the centre line of a thin body.
@inline sabs(x) = ifelse(x < 0, -x, x)

"A rectangle with sharp corners (the grid rounds them over about one cell)."
struct Rect{T} <: Function
    a::T
    b::T
end
@inline function (s::Rect)(x, t)
    q1, q2 = sabs(x[1]) - s.a, sabs(x[2]) - s.b
    (q1 > 0 && q2 > 0) ? sqrt(q1^2 + q2^2) : max(q1, q2)
end

"A plate with half-round edges."
struct Stadium{T} <: Function
    a::T
    b::T
end
@inline function (s::Stadium)(x, t)
    q1, ay = sabs(x[1]) - (s.a - s.b), sabs(x[2])
    q1 > 0 ? sqrt(q1^2 + ay^2) - s.b : ay - s.b
end

"An ellipse; the distance by four steps of the iteration on the evolute (exact to about 1e-4 cells)."
struct Ellipse{T} <: Function
    a::T
    b::T
end
@inline function (s::Ellipse)(x, t)
    a, b = s.a, s.b
    px, py = sabs(x[1]), sabs(x[2])
    tx = ty = oftype(px, 0.70710678)
    for _ in 1:4
        ex, ey = (a^2 - b^2) * tx^3 / a, (b^2 - a^2) * ty^3 / b
        rx, ry = a * tx - ex, b * ty - ey
        qx, qy = px - ex, py - ey
        r, q = sqrt(rx^2 + ry^2), sqrt(qx^2 + qy^2) + eps(typeof(a))
        tx = clamp((qx * r / q + ex) / a, zero(px), one(px))
        ty = clamp((qy * r / q + ey) / b, zero(py), one(py))
        n = sqrt(tx^2 + ty^2)
        tx /= n; ty /= n
    end
    d = sqrt((px - a * tx)^2 + (py - b * ty)^2)
    (px / a)^2 + (py / b)^2 < 1 ? -d : d
end

shape(kind::Symbol, a::T, b::T) where T =
    kind === :rect ? Rect(a, b) : kind === :stadium ? Stadium(a, b) : kind === :ellipse ? Ellipse(a, b) :
    error("unknown shape $kind")
area(kind::Symbol, a, b) = kind === :rect ? 4a * b : kind === :ellipse ? π * a * b : 4 * (a - b) * b + π * b^2

# ------------------------------------------------------------------ the case
"""
A section and its release. Lengths in chords, speeds in `ut`, angles in degrees.

- `mstar`: mass per span over `rho_f L^2`.
- `istar_m`: moment of inertia per span over `m L^2` (1/12 for a thin plate).
- `displaced`: displaced fluid mass over the body's mass (0 for paper in air).
- `beta`: thickness over chord of the simulated shape.
- `Re`: `ut L / nu`.
- `theta0`: the chord's angle above the horizon; `speed0`, `path0`: speed and path angle of
  the release; `spin0`: turning rate in `ut/L`.
"""
Base.@kwdef struct Case
    name::String = "case"
    kind::Symbol = :rect
    beta::Float64 = 1 / 8
    mstar::Float64 = 0.3375
    istar_m::Float64 = 1 / 12
    displaced::Float64 = 0.0
    Re::Float64 = 1000.0
    theta0::Float64 = 0.0
    speed0::Float64 = 0.0
    path0::Float64 = 0.0
    spin0::Float64 = 0.0
    L::Int = 64                 # cells per chord
    box::Float64 = 6.0          # domain edge in chords
    tend::Float64 = 20.0        # in L/ut
    drop::Float64 = Inf         # stop when the centre of mass has fallen this many chords
    cfl::Float64 = 1.0          # factor on WaterLily's time step bound
    dtmax::Float64 = 0.25       # largest time step in cells/ut
    every::Float64 = 0.0        # save the vorticity every this many L/ut (0: never)
    gpu::Bool = false
    out::String = "out"
    added::Float64 = 1.0        # factor on the added mass used to stabilise the coupling
    tol::Float64 = 2e-3         # the pressure solver's bound on the residual (WaterLily's default)
    checkpoint::Float64 = 2.0   # write a checkpoint every this many L/ut
    wall::Float64 = Inf         # stop with a checkpoint after this many seconds (the run is then not complete)
end

"A rectangle or ellipse of uniform density `rho` times the fluid's (Andersen's plates)."
function plate_case(; kind=:rect, beta=1 / 8, rho=2.7, kw...)
    a, b = 0.5, beta / 2
    A = area(kind, a, b)
    I_over_mL2 = kind === :ellipse ? (a^2 + b^2) / 4 : (1 + beta^2) / 12   # stadium: as the rectangle
    Case(; kind, beta, mstar=rho * A, istar_m=I_over_mL2, displaced=1 / rho, kw...)
end

"A thin sheet of mass per area `sigma` (kg/m^2) and chord `chord` (m) in air; the simulated shape has thickness `beta`."
function paper_case(; chord=0.21, sigma=0.08, rho_f=1.225, beta=1 / 32, kind=:stadium, kw...)
    Case(; kind, beta, mstar=sigma / (rho_f * chord), istar_m=1 / 12, displaced=0.0, kw...)
end

"Andersen's I* = 32 I / (pi rho_f L^4)."
istar(c::Case) = 32 * c.mstar * c.istar_m / π

# ------------------------------------------------------------------ the flow step
# WaterLily's `mom_step!` with a far-field velocity `U` and a frame acceleration `acc`
# that change from step to step (WaterLily wants them as functions of time known beforehand).
function add_uniform!(f, acc)
    D = ndims(f) - 1
    for i in 1:D
        selectdim(f, D + 1, i) .+= eltype(f)(acc[i])
    end
end

# BiotSavartBCs' `mom_project!` (v1.2.0) with `U` as an argument.
function project!(a, b::BiotSavartPoisson, w, U; tol=2e-3, itmx=32)
    dt = a.Δt[end] / w; a.p .*= dt
    top = b.ml.levels[1]
    perBC!(a.u, a.perdir); fill_ω!(b.ω, a.u, a.perdir); body_ω!(b, a)
    @inside top.r[I] = ifelse(top.iD[I] == 0, zero(eltype(top.r)), project_source(I, a.u, a.V, top.L) - mult(I, top.L, top.D, a.p))
    biotBC!(b, a, U)
    r₁tol, r₁ = l1n_tol(top, tol), L₁(top); nᵖ = 0
    while nᵖ < itmx
        rtol = max(r₁tol, 0.1r₁)
        while nᵖ < itmx
            Vcycle!(b.ml); smooth!(top); nᵖ += 1
            L₁(top) < rtol && break
        end
        body_ω!(b, a); biotBC!(b, a, U; idx=b.idx[])
        r₁, r∞ = L₁L∞(top)
        r₁ < r₁tol && r∞ < tol && break
    end
    push!(b.ml.n, nᵖ)
    @loop a.u[Ii] -= a.μ₀[Ii] * ∂(last(Ii), front(Ii), a.p) over Ii ∈ inside_u(a.u)
    pflowBC!(a.u); perBC!(a.u, a.perdir); a.p ./= dt
    nᵖ
end

function flow_step!(a, b, U, acc; cfl=1.0, dtmax=0.25, tol=2e-3)
    copyto!(a.u⁰, a.u); fill!(a.u, 0)
    conv_diff!(a.f, a.u⁰, a.σ, a.λ; ν=a.ν, perdir=a.perdir)
    add_uniform!(a.f, acc); BDIM!(a)
    n1 = project!(a, b, 1, U; tol)
    conv_diff!(a.f, a.u, a.σ, a.λ; ν=a.ν, perdir=a.perdir)
    add_uniform!(a.f, acc); BDIM!(a, 2)
    n2 = project!(a, b, 2, U; tol)
    push!(a.Δt, min(eltype(a.Δt)(dtmax), eltype(a.Δt)(cfl) * CFL(a)))
    n1 + n2
end

# ------------------------------------------------------------------ the body
mutable struct BodyState
    x::SVector{2,Float64}      # place in the room, cells
    θ::Float64
    V::SVector{2,Float64}      # cells per time unit (= ut)
    ω::Float64
    a::SVector{2,Float64}      # last acceleration
    α::Float64
end

rot(θ) = SA[cos(θ) -sin(θ); sin(θ) cos(θ)]   # body axes to room axes

"""
One step of the body. `F`, `M`: the fluid's force and moment on the body from the last flow
step. The fluid's reaction to acceleration (added mass) is larger than the body's own mass, so
an explicit step diverges. As in WaterLily's free-ellipse example, an estimate of the added mass
`Ma` is put on both sides: `(m + Ma) a_new = F + Ma a_old + W`. It changes nothing once `a` is
smooth in time.
"""
function body_step!(s::BodyState, F, M, dt, m, I, W, Ma_body, Ia)
    R = rot(s.θ)
    Ma = R * SMatrix{2,2}(Ma_body[1], 0, 0, Ma_body[2]) * R'
    s.a = (m * SMatrix{2,2}(1.0, 0, 0, 1.0) + Ma) \ (F + Ma * s.a + W)
    s.α = (M + Ia * s.α) / (I + Ia)
    s.V += dt * s.a; s.ω += dt * s.α
    s.x += dt * s.V; s.θ += dt * s.ω
    s
end

# ------------------------------------------------------------------ the run
function vorticity!(sim)
    a = sim.flow
    @inside a.σ[I] = WaterLily.curl(3, I, a.u)
    Array(a.σ)
end

"""
    run_case(c::Case) -> (path of the time series, summary NamedTuple)

Writes `<out>/<name>.csv` (time series in chords and `ut`) and, with `every > 0`, raw
vorticity fields `<out>/<name>-fields/NNNN.f32` with an index `frames.csv`.
"""
function run_case(c::Case; mem=Array, log=stdout, T=Float32)
    L = c.L
    N = round(Int, c.box * L)
    a, b = T(L / 2), T(c.beta * L / 2)
    centre = SA{T}[N/2+0.31f0, N/2+0.17f0]
    m = c.mstar * L^2
    I = c.istar_m * m * L^2
    weight = L / 2                                   # (m - m_displaced) g, by the definition of ut
    g = weight / (m * (1 - c.displaced))
    W = SA[0.0, -weight]
    ν = L / c.Re
    A = area(c.kind, L / 2, c.beta * L / 2)
    Ma_body = c.added .* (π * (c.beta * L / 2)^2, π * (L / 2)^2)
    Ia = c.added * π / 8 * ((L / 2)^2 - (c.beta * L / 2)^2)^2
    θ0, γ0 = deg2rad(c.theta0), deg2rad(c.path0)
    mkpath(c.out)
    path = joinpath(c.out, c.name * ".csv")
    isfile(done_path(c)) && (println(log, c.name, " is complete already"); return path, nothing)
    key = T === Float32 ? run_key(c) : run_key(c, "precision=$T")
    k = load_checkpoint(c, key)
    s = k === nothing ? BodyState(SA[0.0, 0.0], θ0, c.speed0 * SA[cos(γ0), sin(γ0)], c.spin0 / L, SA[0.0, 0.0], 0.0) : k.s

    body = AutoBody(shape(c.kind, a, b), RigidMap(centre, T(s.θ); ω=T(s.ω)))
    U0 = Tuple(T.(-s.V))
    sim = BiotSimulation((N, N), U0, L; U=1, ν, body, T, mem, Δt=min(0.25, c.dtmax))
    flow, pois = sim.flow, sim.pois

    fields = joinpath(c.out, c.name * "-fields")
    frames = nothing
    t = 0.0; step = 0; nframe = 0; next_frame = 0.0; t0 = time()
    if k === nothing
        io = open(path, "w")
        println(io, "# ", c)
        println(io, "# istar=", istar(c), " N=", N, " m=", m, " I=", I, " g=", g, " area=", A, " ", produced_by(mem, T))
        println(io, "t,x,y,theta,vx,vy,omega,fx,fy,mom,ax,ay,alpha,dt,iters")
        if c.every > 0
            mkpath(fields)
            frames = open(joinpath(fields, "frames.csv"), "w")
            println(frames, "# N=", N, " L=", L, " centre=", centre[1], ",", centre[2])
            println(frames, "frame,t,x,y,theta")
        end
    else
        restore_flow!(flow, k)
        t, step, nframe, next_frame = k.t, k.step, k.nframe, k.next_frame
        io = reopen(path, k.pos)
        c.every > 0 && (frames = reopen(joinpath(fields, "frames.csv"), k.fpos))
        @printf(log, "%s continues at t=%.3f (step %d) on %s\n", c.name, t / L, step, produced_by(mem, T))
    end
    step0 = step; next_ckpt = t + c.checkpoint * L; complete = true
    F = SA[0.0, 0.0]; M = 0.0; iters = 0
    record() = @printf(io, "%.5f,%.5f,%.5f,%.6f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.4f,%d\n",
        t / L, s.x[1] / L, s.x[2] / L, s.θ, s.V[1], s.V[2], s.ω * L, F[1] / weight, F[2] / weight, M / (weight * L),
        s.a[1] / g, s.a[2] / g, s.α * L * L, flow.Δt[end], iters)
    k === nothing && record()
    while t < c.tend * L && -s.x[2] < c.drop * L
        dt = Float64(flow.Δt[end])
        if step > 0
            f, mo = total_force_and_moment(centre, flow, sim.body)
            F = -SA[Float64(f[1]), Float64(f[2])]; M = -Float64(mo[1])
        end
        body_step!(s, F, M, dt, m, I, W, Ma_body, Ia)
        sim.body = setmap(sim.body; θ=T(s.θ), ω=T(s.ω))
        measure!(sim)
        iters = flow_step!(flow, pois, Tuple(T.(-s.V)), Tuple(T.(-s.a)); cfl=c.cfl, dtmax=c.dtmax, tol=c.tol)
        t += dt; step += 1
        (isfinite(s.ω) && isfinite(s.V[1])) || (println(log, "diverged at step $step"); break)
        record()
        if c.every > 0 && t >= next_frame
            ω = vorticity!(sim)
            write(joinpath(fields, @sprintf("%04d.f32", nframe)), ω)
            @printf(frames, "%d,%.5f,%.5f,%.5f,%.6f\n", nframe, t / L, s.x[1] / L, s.x[2] / L, s.θ)
            nframe += 1; next_frame += c.every * L
        end
        if step % 500 == 0
            @printf(log, "%s step %d t=%.2f x=%.2f y=%.2f th=%.1f deg v=(%.2f,%.2f) om=%.2f dt=%.3f it=%d  %.0f s\n",
                c.name, step, t / L, s.x[1] / L, s.x[2] / L, rad2deg(s.θ), s.V[1], s.V[2], s.ω * L, dt, iters, time() - t0)
            flush(log); flush(io)
        end
        if t >= next_ckpt || out_of_time(c, t0)
            flush(io); frames === nothing || flush(frames)
            save_checkpoint(c, key, flow, (; s=deepcopy(s), t, step, nframe, next_frame, pos=position(io),
                fpos=frames === nothing ? 0 : position(frames)))
            next_ckpt = t + c.checkpoint * L
            out_of_time(c, t0) && (complete = false; break)
        end
    end
    close(io); frames === nothing || close(frames)
    wall = time() - t0
    complete && touch(done_path(c))
    @printf(log, "%s %s: %d steps, %.0f s, %.1f ns per cell and step\n", c.name, complete ? "done" : "stopped at t=$(round(t / L; digits=3)), to be continued",
        step, wall, 1e9 * wall / (max(step - step0, 1) * N^2))
    path, (; steps=step, wall, cells=N^2)
end

include("Checkpoint.jl")
include("Chain.jl")
include("Span.jl")

end # module
