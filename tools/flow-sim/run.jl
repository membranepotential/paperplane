# Runs one case: julia -t 3 --project=tools/flow-sim tools/flow-sim/run.jl <preset> [key=value ...]
# Presets: see `PRESETS` below. Every field of `FlowSim.Case` can be overridden, e.g. L=128 gpu=true.
# With stiffness=<D / (rho ut^2 L^3)> the chord bends (a chain of links=<n> links, default 24).
# With double=true the stiff section is computed in double precision (default: single).
# With aspect=<span / chord> the stiff sheet has ends and the flow has three dimensions.
const GPU = any(==("gpu=true"), ARGS)
if GPU
    using CUDA
end
include(joinpath(@__DIR__, "src", "FlowSim.jl"))
using .FlowSim

# Andersen, Pesavento and Wang 2005 (JFM 541): aluminium in water, h = 0.081 cm, nu = 0.0089 cm^2/s.
# ut = sqrt(2 * 1.7 * h * 981) = 16.44 cm/s (h = 0.081) or 23.25 cm/s (h = 0.162).
andersen(beta, h; kw...) = FlowSim.plate_case(; beta, rho=2.7, Re=sqrt(2 * 1.7 * h * 981) * (h / beta) / 0.0089, kw...)

# The A4 sheet: 80 g/m^2 in air of 1.225 kg/m^3 and nu = 1.4607e-5 (the fast model's values); ut = 1.1318 m/s.
const UT_A4 = sqrt(2 * 0.08 * 9.80665 / 1.225)
a4(chord; Re=4000.0, kw...) = FlowSim.paper_case(; chord, Re, kw...)

const PRESETS = Dict(
    # the measured plates (rectangles) and Andersen's own computation (an ellipse)
    "andersen-rect8" => (; kw...) -> andersen(1 / 8, 0.081; kind=:rect, theta0=11.5, tend=150.0, kw...),
    "andersen-ellipse8" => (; kw...) -> andersen(1 / 8, 0.081; kind=:ellipse, theta0=11.5, tend=150.0, kw...),
    "andersen-rect14" => (; kw...) -> andersen(1 / 14, 0.081; kind=:rect, theta0=11.5, tend=150.0, kw...),
    "andersen-rect5" => (; kw...) -> andersen(1 / 5, 0.162; kind=:rect, theta0=11.5, tend=150.0, kw...),
    # the A4 section, chord 210 mm or 297 mm, dropped from 2 m (9.52 or 6.73 chords)
    "a4-210-drop" => (; kw...) -> a4(0.21; theta0=0.0, tend=40.0, drop=2 / 0.21, kw...),
    "a4-297-drop" => (; kw...) -> a4(0.297; theta0=0.0, tend=40.0, drop=2 / 0.297, kw...),
    # the owner's throw: 10.11 m/s, 25.47 degrees up, nose 5 degrees above the path, from 1.8 m
    "a4-210-throw" => (; kw...) -> a4(0.21; theta0=30.47, path0=25.47, speed0=10.11 / UT_A4, tend=40.0, drop=1.8 / 0.21, kw...),
    "a4-297-throw" => (; kw...) -> a4(0.297; theta0=30.47, path0=25.47, speed0=10.11 / UT_A4, tend=40.0, drop=1.8 / 0.297, kw...),
)

function parse_value(T, s)
    T === Symbol && return Symbol(s)
    T === String && return String(s)
    T === Bool && return parse(Bool, s)
    T === Int && return parse(Int, s)
    v = Meta.parse(s)                       # numbers and simple quotients such as 1/32
    Float64(v isa Number ? v : eval(v))
end

function main(args)
    isempty(args) && (println("presets: ", join(sort(collect(keys(PRESETS))), ", ")); return)
    preset = PRESETS[args[1]]
    kw = Dict{Symbol,Any}()
    stiffness = nothing; links = 24; aspect = nothing; T = Float32
    for arg in args[2:end]
        k, v = split(arg, "="; limit=2)
        if k == "stiffness"
            stiffness = parse_value(Float64, v)
        elseif k == "links"
            links = parse(Int, v)
        elseif k == "aspect"
            aspect = parse_value(Float64, v)
        elseif k == "double"
            v == "true" && (T = Float64)
        else
            kw[Symbol(k)] = parse_value(fieldtype(FlowSim.Case, Symbol(k)), v)
        end
    end
    haskey(kw, :name) || (kw[:name] = args[1])
    c = preset(; kw...)
    println(c); println("I* = ", FlowSim.istar(c))
    mem = GPU ? CuArray : Array
    aspect === nothing || return FlowSim.run_plate3(c; aspect, mem)
    stiffness === nothing ? FlowSim.run_case(c; mem, T) : FlowSim.run_chain(c; stiffness, links, mem)
end

main(ARGS)
