# A stiff sheet with ends, in three dimensions: a flat plate of chord L and span `aspect * L`.
# It moves in its plane of symmetry only (two translations and the turn about the span's axis),
# so the stiff body's three freedoms and their coupling are those of the section. What is new
# against the section is the flow around the two ends.

"Added mass of a flat rectangle moved along its normal, over the plane-flow value of its strips along the chord (the fast model's formula 29)."
function ends_factor(aspect)
    q = 1.27
    (1 + aspect^-q)^(-1 / q)
end

"""
    run_plate3(c::Case; aspect, boxz=aspect + 2.5) -> path of the time series

The time series has the columns of `run_case`; forces are over the plate's weight. The grid is
`c.box` chords along x and y and `boxz` chords along the span.
"""
function run_plate3(c::Case; aspect, boxz=aspect + 2.5, mem=Array, log=stdout)
    T = Float32
    L = c.L
    N = round(Int, c.box * L); Nz = round(Int, boxz * L)
    span = aspect * L
    half = SA{T}[L/2, c.beta*L/2, span/2]
    centre = SA{T}[N/2+0.31f0, N/2+0.17f0, Nz/2+0.23f0]
    m = c.mstar * L^2 * span
    I = c.istar_m * m * L^2
    weight = L / 2 * span
    g = weight / (m * (1 - c.displaced))
    W = SA[0.0, -weight]
    ν = L / c.Re
    k = c.added * ends_factor(aspect) * span
    Ma_body = k .* (π * (c.beta * L / 2)^2, π * (L / 2)^2)
    Ia = k * π / 8 * (L / 2)^4
    θ0, γ0 = deg2rad(c.theta0), deg2rad(c.path0)
    mkpath(c.out)
    path = joinpath(c.out, c.name * ".csv")
    isfile(done_path(c)) && (println(log, c.name, " is complete already"); return path)
    key = run_key(c, "aspect=$aspect boxz=$boxz")
    k = load_checkpoint(c, key)
    s = k === nothing ? BodyState(SA[0.0, 0.0], θ0, c.speed0 * SA[cos(γ0), sin(γ0)], c.spin0 / L, SA[0.0, 0.0], 0.0) : k.s

    function sdf(x, t)
        q = abs.(x) - half
        sqrt(sum(abs2, max.(q, 0))) + min(maximum(q), 0)
    end
    turn(θ) = SA{T}[0, 0, θ]
    body = AutoBody(sdf, RigidMap(centre, turn(s.θ); ω=turn(s.ω)))
    sim = BiotSimulation((N, N, Nz), (T(-s.V[1]), T(-s.V[2]), zero(T)), L; U=1, ν, body, T, mem, Δt=min(0.25, c.dtmax))
    flow, pois = sim.flow, sim.pois

    t = 0.0; step = 0; t0 = time()
    if k === nothing
        io = open(path, "w")
        println(io, "# ", c, " aspect=", aspect, " boxz=", boxz)
        println(io, "# istar=", istar(c), " N=", N, " Nz=", Nz, " m=", m, " I=", I, " g=", g, " ", produced_by(mem, T))
        println(io, "t,x,y,theta,vx,vy,omega,fx,fy,mom,ax,ay,alpha,dt,iters")
    else
        restore_flow!(flow, k)
        t, step = k.t, k.step
        io = reopen(path, k.pos)
        @printf(log, "%s continues at t=%.3f (step %d) on %s\n", c.name, t / L, step, produced_by(mem, T))
    end
    step0 = step; next_ckpt = t + c.checkpoint * L; complete = true
    F = SA[0.0, 0.0]; M = 0.0; iters = 0
    while t < c.tend * L && -s.x[2] < c.drop * L
        dt = Float64(flow.Δt[end])
        if step > 0
            f, mo = total_force_and_moment(centre, flow, sim.body)
            F = -SA[Float64(f[1]), Float64(f[2])]; M = -Float64(mo[3])
        end
        body_step!(s, F, M, dt, m, I, W, Ma_body, Ia)
        sim.body = setmap(sim.body; θ=turn(s.θ), ω=turn(s.ω))
        measure!(sim)
        iters = flow_step!(flow, pois, (T(-s.V[1]), T(-s.V[2]), zero(T)), (T(-s.a[1]), T(-s.a[2]), zero(T)); cfl=c.cfl, dtmax=c.dtmax, tol=c.tol)
        t += dt; step += 1
        (isfinite(s.ω) && isfinite(s.V[1])) || (println(log, "diverged at step $step"); break)
        @printf(io, "%.5f,%.5f,%.5f,%.6f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.5f,%.4f,%d\n",
            t / L, s.x[1] / L, s.x[2] / L, s.θ, s.V[1], s.V[2], s.ω * L, F[1] / weight, F[2] / weight, M / (weight * L),
            s.a[1] / g, s.a[2] / g, s.α * L * L, flow.Δt[end], iters)
        if step % 100 == 0
            @printf(log, "%s step %d t=%.2f x=%.2f y=%.2f th=%.1f deg v=(%.2f,%.2f) om=%.2f dt=%.3f it=%d  %.0f s\n",
                c.name, step, t / L, s.x[1] / L, s.x[2] / L, rad2deg(s.θ), s.V[1], s.V[2], s.ω * L, dt, iters, time() - t0)
            flush(log); flush(io)
        end
        if t >= next_ckpt || out_of_time(c, t0)
            flush(io)
            save_checkpoint(c, key, flow, (; s=deepcopy(s), t, step, pos=position(io)))
            next_ckpt = t + c.checkpoint * L
            out_of_time(c, t0) && (complete = false; break)
        end
    end
    close(io)
    wall = time() - t0
    complete && touch(done_path(c))
    @printf(log, "%s %s: %d steps, %.0f s, %.1f ns per cell and step, %.1f million cells\n", c.name, complete ? "done" : "stopped at t=$(round(t / L; digits=3)), to be continued",
        step, wall, 1e9 * wall / (max(step - step0, 1) * N^2 * Nz), N^2 * Nz / 1e6)
    path
end
