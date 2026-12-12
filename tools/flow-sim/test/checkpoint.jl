# A run that is stopped and continued from a checkpoint gives the same series as a run in one piece.
# julia -t 3 --project=. test/checkpoint.jl [gpu]
# Three cases: the stiff section, the bending chord, the plate with ends. Each is run to the end
# time in one piece, and a second time to 60 % of it, then continued from its last checkpoint
# (which lies before the stop, so the continued run also cuts the series file back). The run in
# one piece is also repeated, which shows how far two equal runs agree at all.
include(joinpath(@__DIR__, "..", "src", "FlowSim.jl"))
using .FlowSim
const GPU = "gpu" in ARGS
GPU && using CUDA
const mem = GPU ? CuArray : Array

function compare(a, b)
    la, lb = readlines(a)[4:end], readlines(b)[4:end]
    length(la) == length(lb) || return "$(length(la)) against $(length(lb)) rows"
    same = count(la .== lb)
    same == length(la) && return "identical, $(length(la)) rows"
    A = [parse.(Float64, split(l, ",")) for l in la]; B = [parse.(Float64, split(l, ",")) for l in lb]
    worst = maximum(maximum(abs.(x - y)) for (x, y) in zip(A, B))
    first_row = findfirst(la .!= lb)
    "$(length(la) - same) of $(length(la)) rows differ, from row $first_row (t = $(A[first_row][1])), by at most $(round(worst; sigdigits=2))"
end

function check(label, run, tend; kw...)
    out = mktempdir()
    one = run(paper_case(; name="one", out, tend, checkpoint=0.4, kw...))
    run(paper_case(; name="two", out, tend=0.6 * tend, checkpoint=0.4, kw...))
    rm(joinpath(out, "two.done"))
    two = run(paper_case(; name="two", out, tend, checkpoint=0.4, kw...))
    again = run(paper_case(; name="again", out, tend, checkpoint=0.4, kw...))
    println(label, ": stopped and continued against one piece: ", compare(one, two))
    println(label, ": one piece a second time against one piece: ", compare(one, again))
end

check("stiff section", c -> first(run_case(c; mem, log=devnull)), 2.0; L=32, beta=1 / 8, Re=500.0, theta0=20.0, box=4.0)
check("bending chord", c -> run_chain(c; stiffness=0.05, links=12, mem, log=devnull), 2.0; L=32, beta=1 / 8, Re=500.0, theta0=20.0, box=4.0)
check("plate with ends", c -> run_plate3(c; aspect=1.414, boxz=3.0, mem, log=devnull), 1.5; L=16, beta=1 / 4, Re=200.0, theta0=20.0, box=3.0, kind=:rect)
