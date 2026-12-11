#!/usr/bin/env bash
# Speed of the runs on the CPU, for a machine with many cores: the stop-and-continue test with
# 8 threads, the section with 128 cells per chord with 8 and 16 threads, the plate with ends
# with 32 cells per chord with 16 and 32 threads. Each timing stops after about two minutes.
cd "$(dirname "$0")" || exit 2
lines() { grep -h "done\|stopped\|differ\|identical" | cut -c1-200; }
julia -t 8 --project=. test/checkpoint.jl 2>&1 | lines
for t in 8 16; do
    julia -t $t --project=. run.jl a4-210-drop theta0=5 drop=Inf tend=3 L=128 wall=100 name=time2d-t$t out=out/timing 2>&1 | lines
done
for t in 16 32; do
    julia -t $t --project=. run.jl a4-210-drop theta0=5 drop=Inf tend=3 L=32 beta=1/8 Re=1000 box=5 kind=rect aspect=1.414 wall=120 name=time3d-t$t out=out/timing 2>&1 | lines
done
