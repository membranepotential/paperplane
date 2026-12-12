# Checkpoints: a run can be stopped at any time and continued from its last checkpoint.
#
# A checkpoint holds what the next step reads: the velocity and pressure fields, the time
# step, the body's state, the counters, and how long the series files were at that moment.
# Everything else in the solver (the body's mask, the vorticity, the coarse grids) is computed
# anew in every step. It is written under a temporary name and renamed, and the one before it
# is kept, so a run killed while writing still finds a whole checkpoint.
using Serialization

done_path(c::Case) = joinpath(c.out, c.name * ".done")
ckpt_path(c::Case) = joinpath(c.out, c.name * ".ckpt")

"""
The parameters a checkpoint belongs to: every field of the case that changes the result. The end
time `tend` is not among them, so a run can be continued past its first end (remove its `.done` file).
"""
run_key(c::Case, extra="") =
    join(("$f=$(getfield(c, f))" for f in fieldnames(Case) if f ∉ (:out, :gpu, :tend, :checkpoint, :wall)), " ") * " " * extra

"The newest checkpoint that can be read, or `nothing`. A checkpoint of other parameters is an error."
function load_checkpoint(c::Case, key)
    for path in (ckpt_path(c), ckpt_path(c) * ".1")
        isfile(path) || continue
        k = try
            deserialize(path)
        catch
            @warn "this checkpoint cannot be read; trying the one before it" path
            continue
        end
        k.key == key || error("the checkpoint $path was written with other parameters:\n  $(k.key)\nnow:\n  $key\nRemove it or choose another name.")
        return k
    end
    nothing
end

function save_checkpoint(c::Case, key, flow, state::NamedTuple)
    path = ckpt_path(c); tmp = path * ".tmp"
    serialize(tmp, (; key, u=Array(flow.u), p=Array(flow.p), dt=flow.Δt[end], state...))
    isfile(path) && mv(path, path * ".1"; force=true)
    mv(tmp, path; force=true)
end

function restore_flow!(flow, k)
    copyto!(flow.u, k.u); copyto!(flow.p, k.p); flow.Δt[end] = k.dt
end

"Which machine, processor or graphics card, and number format produce a run's numbers."
produced_by(mem, T) = "machine=$(gethostname()) backend=$(mem === Array ? "CPU-$(Threads.nthreads())-threads" : "GPU-$(nameof(mem))") precision=$T"

"Open a series file to go on at byte `pos`: what lies behind it was written after the checkpoint."
function reopen(path, pos)
    io = open(path, "r+"); truncate(io, pos); seekend(io); io
end

"True when a checkpoint is due: every `c.checkpoint` time units, and when the wall time `c.wall` is used up."
out_of_time(c::Case, wall0) = time() - wall0 > c.wall
