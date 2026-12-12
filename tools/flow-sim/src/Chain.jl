# A chord that bends: a chain of stiff links with a bending spring at every joint (a beam
# that cannot stretch), immersed in the flow as a band of constant thickness.
#
# Freedoms: the first node's place and the angle of every link. The joints carry the bending
# moment D * (change of angle) / ds, with D the bending stiffness per span. Gravity and the
# fluid's load act on the nodes.

"The chain on the grid: nodes and their velocities in the grid's frame, half thickness `b`."
struct Chain{N1,T} <: AbstractBody
    x::SVector{N1,SVector{2,T}}
    v::SVector{N1,SVector{2,T}}
    b::T
    lo::SVector{2,T}            # the box that holds the chain at all times (see `bbox`)
    hi::SVector{2,T}
end

"Closest point of the chain to `x`: (index of the link, place along it in 0..1, distance, unit vector from the point to `x`)."
@inline function closest(c::Chain{N1,T}, x) where {N1,T}
    best = T(Inf); ib = 1; sb = zero(T)
    for i in 1:N1-1
        a = c.x[i]; e = c.x[i+1] - a
        s = clamp(((x[1] - a[1]) * e[1] + (x[2] - a[2]) * e[2]) / (e[1]^2 + e[2]^2), zero(T), one(T))
        r2 = (x[1] - a[1] - s * e[1])^2 + (x[2] - a[2] - s * e[2])^2
        closer = r2 < best
        best = ifelse(closer, r2, best); ib = ifelse(closer, i, ib); sb = ifelse(closer, s, sb)
    end
    a = c.x[ib]; e = c.x[ib+1] - a
    q = SVector{2,T}(x[1] - a[1] - sb * e[1], x[2] - a[2] - sb * e[2])
    r = sqrt(best)
    el = sqrt(e[1]^2 + e[2]^2)
    # on the centre line the direction is the link's normal
    n = r > T(1e-4) ? q / r : SVector{2,T}(-e[2] / el, e[1] / el)
    ib, sb, r, n
end

function WaterLily.measure(c::Chain{N1,T}, x, t; fastd²=T(Inf)) where {N1,T}
    i, s, r, n = closest(c, x)
    d = r - c.b
    d^2 > fastd² && return (d, zero(n), zero(n))
    (d, n, (1 - s) * c.v[i] + s * c.v[i+1])
end

# Only the box around the chain is measured; it is the same box at every step, so no cell
# outside it ever holds a value of the body.
function chain_box(c::Chain, R::CartesianIndices{2})
    lo = CartesianIndex(max(first(R)[1], floor(Int, c.lo[1])), max(first(R)[2], floor(Int, c.lo[2])))
    hi = CartesianIndex(min(last(R)[1], ceil(Int, c.hi[1])), min(last(R)[2], ceil(Int, c.hi[2])))
    lo:hi
end
WaterLily.bbox(c::Chain, R::CartesianIndices{2}) = chain_box(c, R)
function WaterLily.measure_sdf!(a::AbstractArray{T}, c::Chain, t=zero(T); fastd²=zero(T)) where T
    fill!(a, T(8))
    @loop a[I] = WaterLily.sdf(c, WaterLily.loc(0, I, eltype(a)), t; fastd²) over I ∈ chain_box(c, inside(a))
end

# ------------------------------------------------------------------ the beam
mutable struct Beam
    n::Int                      # links
    ds::Float64
    q::Vector{Float64}          # x0, y0, angles of the links
    qd::Vector{Float64}
    qdd::Vector{Float64}        # last accelerations
    mass::Vector{Float64}       # of the nodes
    added::Vector{Float64}      # estimate of the added mass of the nodes, normal to the chain
    added_iso::Float64          # the same in every direction (the chain's edge-on added mass)
    Kb::Matrix{Float64}         # bending stiffness on the freedoms
end

"A straight beam of `n` links, length `len`, mass per length `mu`, bending stiffness `D`, centre at `xc`, angle `θ`."
function Beam(n, len, mu, D, b, xc, θ; added=1.0)
    ds = len / n
    q = zeros(n + 2); q[3:end] .= θ
    q[1] = xc[1] - len / 2 * cos(θ); q[2] = xc[2] - len / 2 * sin(θ)
    mass = fill(mu * ds, n + 1); mass[1] /= 2; mass[end] /= 2
    # ideal theory for a flat plate moved along its normal: the load 2 sqrt(a^2 - s^2) per length
    s = [(k - 1) * ds - len / 2 for k in 1:n+1]
    am = [2 * sqrt(max((len / 2)^2 - sk^2, 0.0)) * ds for sk in s]
    am .*= added * π * (len / 2)^2 / sum(am)
    Kb = zeros(n + 2, n + 2)
    for k in 1:n-1                       # joint between links k and k+1
        i, j = 2 + k, 3 + k
        Kb[i, i] += D / ds; Kb[j, j] += D / ds; Kb[i, j] -= D / ds; Kb[j, i] -= D / ds
    end
    Beam(n, ds, q, zeros(n + 2), zeros(n + 2), mass, am, added * π * b^2 / (n + 1), Kb)
end

function nodes(bm::Beam, q=bm.q)
    X = Vector{SVector{2,Float64}}(undef, bm.n + 1)
    X[1] = SA[q[1], q[2]]
    for k in 1:bm.n
        X[k+1] = X[k] + bm.ds * SA[cos(q[2+k]), sin(q[2+k])]
    end
    X
end

"Jacobian of the nodes' places by the freedoms, as (2 (n+1)) x (n+2)."
function jacobian_nodes(bm::Beam)
    n = bm.n
    J = zeros(2 * (n + 1), n + 2)
    for k in 1:n+1
        J[2k-1, 1] = 1; J[2k, 2] = 1
        for j in 1:k-1
            J[2k-1, 2+j] = -bm.ds * sin(bm.q[2+j]); J[2k, 2+j] = bm.ds * cos(bm.q[2+j])
        end
    end
    J
end

"The part of the nodes' accelerations that the angular rates cause."
function centripetal(bm::Beam)
    c = Vector{SVector{2,Float64}}(undef, bm.n + 1)
    c[1] = SA[0.0, 0.0]
    for k in 1:bm.n
        c[k+1] = c[k] - bm.ds * bm.qd[2+k]^2 * SA[cos(bm.q[2+k]), sin(bm.q[2+k])]
    end
    c
end

centre_of_mass(bm::Beam, X) = sum(bm.mass .* X) / sum(bm.mass)

"""
One step of the beam under the nodes' loads `f` (the fluid's) and gravity `g` (a vector).
Bending is taken at the end of the step (it is linear in the angles), so a stiff beam is
stable. The added mass stands on both sides as for the stiff body.
Returns the centre of mass's velocity and acceleration.
"""
function beam_step!(bm::Beam, f, g, dt)
    n = bm.n
    J = jacobian_nodes(bm)
    X = nodes(bm)
    c = centripetal(bm)
    M = zeros(n + 2, n + 2); Ma = zeros(n + 2, n + 2); Q = zeros(n + 2)
    for k in 1:n+1
        Jk = @view J[2k-1:2k, :]
        M .+= bm.mass[k] .* (Jk' * Jk)
        # normal of the chain at the node
        t = k == 1 ? X[2] - X[1] : k == n + 1 ? X[n+1] - X[n] : X[k+1] - X[k-1]
        nk = SA[-t[2], t[1]] / norm(t)
        A = bm.added[k] * (nk * nk') + bm.added_iso * SA[1.0 0.0; 0.0 1.0]
        Ma .+= Jk' * A * Jk
        Q .+= Jk' * Vector(f[k] + bm.mass[k] * (g - c[k]))
    end
    # The added-mass estimate on both sides lags by one step. For a mode that swings at the
    # rate w this lag feeds the swing at the rate (Ma / M) dt w^2 / 2, which grows with the
    # stiffness. A damping in proportion to the stiffness removes exactly this: its rate is
    # eta w^2 / 2. With eta a little above (Ma / M) dt the slow bending modes keep a damping
    # below one percent and the fast ones die out.
    eta = 1.5 * maximum(bm.added ./ bm.mass) * dt
    rhs = Q - bm.Kb * (bm.q + (dt + eta) * bm.qd) + Ma * bm.qdd
    bm.qdd = (M + Ma + (dt^2 + eta * dt) * bm.Kb) \ rhs
    bm.qd += dt * bm.qdd
    bm.q += dt * bm.qd
    # the centre of mass after the step
    J1 = jacobian_nodes(bm); c1 = centripetal(bm)
    m = sum(bm.mass)
    V = sum(bm.mass[k] * SVector{2}(J1[2k-1:2k, :] * bm.qd) for k in 1:n+1) / m
    A = sum(bm.mass[k] * (SVector{2}(J1[2k-1:2k, :] * bm.qdd) + c1[k]) for k in 1:n+1) / m
    V, A
end

"""
The fluid's load on every node of the beam: WaterLily's surface integral, each cell's part given
to the two nodes of the closest link by the place of the closest point. `X` are the beam's nodes
on the grid (the chain's own end points lie `b` inside the beam's ends).
"""
function node_loads(c::Chain{N1,T}, X, p::Array, u::Array, ν) where {N1,T}
    f = [SA[0.0, 0.0] for _ in 1:N1]
    for I in chain_box(c, inside(p))
        x = WaterLily.loc(0, I, T)
        i, s, r, n = closest(c, x)
        d = r - c.b
        abs(d) < 1 || continue
        τ = WaterLily.τ(I, p, u, T(ν))
        F = -(τ * n) * WaterLily.kern(d)              # on the body
        P = c.x[i] + s * (c.x[i+1] - c.x[i])
        e = X[i+1] - X[i]
        w = clamp(dot(P - X[i], e) / dot(e, e), 0.0, 1.0)
        f[i] += (1 - w) * F; f[i+1] += w * F
    end
    f
end

"The beam's nodes on the grid: the centre of mass sits at `centre`."
function grid_nodes(bm::Beam, centre)
    X = nodes(bm); xc = centre_of_mass(bm, X)
    [SVector{2,Float64}(centre) + Xk - xc for Xk in X]
end

"""
The chain on the grid for the beam's state. The band has round edges of radius `b`, so its
centre line ends `b` inside the beam's first and last node: the band is as long as the beam.
"""
function chain_of(bm::Beam, centre::SVector{2,T}, b::T, len) where T
    X = grid_nodes(bm, centre)
    J = jacobian_nodes(bm)
    V = [SVector{2}(J[2k-1:2k, :] * bm.qd) for k in 1:bm.n+1]
    vc = sum(bm.mass .* V) / sum(bm.mass)
    V = [Vk - vc for Vk in V]
    w = Float64(b) / bm.ds
    X[1], V[1] = X[1] + w * (X[2] - X[1]), V[1] + w * (V[2] - V[1])
    X[end], V[end] = X[end] + w * (X[end-1] - X[end]), V[end] + w * (V[end-1] - V[end])
    N1 = bm.n + 1
    pad = T(len + 4)
    Chain{N1,T}(SVector{N1,SVector{2,T}}(SVector{2,T}.(X)), SVector{N1,SVector{2,T}}(SVector{2,T}.(V)), b, centre .- pad, centre .+ pad)
end

"""
    run_chain(c::Case; stiffness, links) -> path of the time series

A bending chord: `stiffness` is D / (rho_f ut^2 L^3), `links` the number of links. The shape of
the body is a band of thickness `c.beta * L` with round edges. The time series has the centre of
mass, the angle of the line from the first to the last node, and the bend: the largest distance
of a node from that line over the chord (positive toward the upper side at release).
"""
function run_chain(c::Case; stiffness, links=24, mem=Array, log=stdout)
    T = Float32
    L = c.L
    N = round(Int, c.box * L)
    b = T(c.beta * L / 2)
    centre = SA{T}[N/2+0.31f0, N/2+0.17f0]
    m = c.mstar * L^2
    weight = L / 2
    g = weight / m
    ν = L / c.Re
    θ0, γ0 = deg2rad(c.theta0), deg2rad(c.path0)
    mkpath(c.out)
    path = joinpath(c.out, c.name * ".csv")
    isfile(done_path(c)) && (println(log, c.name, " is complete already"); return path)
    key = run_key(c, "stiffness=$stiffness links=$links")
    k = load_checkpoint(c, key)
    V0 = c.speed0 * SA[cos(γ0), sin(γ0)]
    if k === nothing
        bm = Beam(links, Float64(L), m / L, stiffness * L^3, Float64(b), SA[0.0, 0.0], θ0; added=c.added)
        bm.qd[1:2] .= V0
    else
        bm = k.bm
    end
    chain = chain_of(bm, centre, b, L)
    sim = BiotSimulation((N, N), Tuple(T.(-V0)), L; U=1, ν, body=chain, T, mem, Δt=min(0.25, c.dtmax))
    flow, pois = sim.flow, sim.pois

    fields = joinpath(c.out, c.name * "-fields")
    frames = shapes = nothing
    t = 0.0; step = 0; nframe = 0; next_frame = 0.0; t0 = time(); iters = 0
    θprev = θ0; θ = θ0; ω = 0.0
    if k === nothing
        io = open(path, "w")
        println(io, "# ", c, " stiffness=", stiffness, " links=", links)
        println(io, "# istar=", istar(c), " N=", N, " m=", m, " g=", g, " ", produced_by(mem, T))
        println(io, "t,x,y,theta,vx,vy,omega,fx,fy,mom,bend,length,dt,iters")
        if c.every > 0
            mkpath(fields)
            frames = open(joinpath(fields, "frames.csv"), "w")
            println(frames, "# N=", N, " L=", L, " centre=", centre[1], ",", centre[2])
            println(frames, "frame,t,x,y,theta")
            shapes = open(joinpath(fields, "shapes.csv"), "w")
        end
    else
        restore_flow!(flow, k)
        t, step, nframe, next_frame, θprev = k.t, k.step, k.nframe, k.next_frame, k.θprev
        θ = θprev
        io = reopen(path, k.pos)
        if c.every > 0
            frames = reopen(joinpath(fields, "frames.csv"), k.fpos)
            shapes = reopen(joinpath(fields, "shapes.csv"), k.spos)
        end
        @printf(log, "%s continues at t=%.3f (step %d) on %s\n", c.name, t / L, step, produced_by(mem, T))
    end
    step0 = step; next_ckpt = t + c.checkpoint * L; complete = true
    f = [SA[0.0, 0.0] for _ in 1:links+1]
    while t < c.tend * L
        dt = Float64(flow.Δt[end])
        if step > 0
            f = node_loads(sim.body, grid_nodes(bm, centre), Array(flow.p), Array(flow.u), ν)
        end
        Vc, Ac = beam_step!(bm, f, SA[0.0, -g], dt)
        sim.body = chain_of(bm, centre, b, L)
        measure!(sim)
        iters = flow_step!(flow, pois, Tuple(T.(-Vc)), Tuple(T.(-Ac)); cfl=c.cfl, dtmax=c.dtmax, tol=c.tol)
        t += dt; step += 1
        X = nodes(bm); xc = centre_of_mass(bm, X)
        all(isfinite, bm.q) || (println(log, "diverged at step $step"); break)
        e = X[end] - X[1]; len = norm(e)
        # the angle of the end-to-end line, continued without jumps
        θraw = atan(e[2], e[1])
        θ = θraw + 2π * round((θprev - θraw) / (2π)); ω = (θ - θprev) / dt; θprev = θ
        nrm = SA[-e[2], e[1]] / len
        dev = [dot(Xk - X[1], nrm) for Xk in X]
        bend = dev[argmax(abs.(dev))] / L
        F = sum(f); Mo = sum(cross2(X[k] - xc, f[k]) for k in eachindex(f))
        @printf(io, "%.5f,%.5f,%.5f,%.6f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.4f,%d\n",
            t / L, xc[1] / L, xc[2] / L, θ, Vc[1], Vc[2], ω * L, F[1] / weight, F[2] / weight, Mo / (weight * L), bend, len / L, dt, iters)
        if c.every > 0 && t >= next_frame
            write(joinpath(fields, @sprintf("%04d.f32", nframe)), vorticity!(sim))
            @printf(frames, "%d,%.5f,%.5f,%.5f,%.6f\n", nframe, t / L, xc[1] / L, xc[2] / L, θ)
            println(shapes, join((@sprintf("%.4f,%.4f", (Xk[1] - xc[1]) / L, (Xk[2] - xc[2]) / L) for Xk in X), ","))
            nframe += 1; next_frame += c.every * L
        end
        if step % 500 == 0
            @printf(log, "%s step %d t=%.2f x=%.2f y=%.2f th=%.1f deg v=(%.2f,%.2f) bend=%.3f dt=%.3f it=%d  %.0f s\n",
                c.name, step, t / L, xc[1] / L, xc[2] / L, rad2deg(θ), Vc[1], Vc[2], bend, dt, iters, time() - t0)
            flush(log); flush(io)
        end
        -xc[2] >= c.drop * L && break
        # A chord folded onto itself: the chain has no contact with itself, so the run ends here.
        if len < 0.5 * L
            @printf(log, "%s folded at t=%.3f (end to end %.2f chords)\n", c.name, t / L, len / L)
            break
        end
        if t >= next_ckpt || out_of_time(c, t0)
            flush(io); frames === nothing || (flush(frames); flush(shapes))
            save_checkpoint(c, key, flow, (; bm=deepcopy(bm), θprev, t, step, nframe, next_frame, pos=position(io),
                fpos=frames === nothing ? 0 : position(frames), spos=shapes === nothing ? 0 : position(shapes)))
            next_ckpt = t + c.checkpoint * L
            out_of_time(c, t0) && (complete = false; break)
        end
    end
    close(io); frames === nothing || (close(frames); close(shapes))
    wall = time() - t0
    complete && touch(done_path(c))
    @printf(log, "%s %s: %d steps, %.0f s, %.1f ns per cell and step\n", c.name, complete ? "done" : "stopped at t=$(round(t / L; digits=3)), to be continued",
        step, wall, 1e9 * wall / (max(step - step0, 1) * N^2))
    path
end

cross2(a, b) = a[1] * b[2] - a[2] * b[1]
