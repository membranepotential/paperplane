#!/bin/zsh
# Runs cases one after the other on the GPU: queue.sh <out dir> "<preset> key=value ..." ["..." ...]
# THREADS sets the CPU threads of a run (default 3). One line per finished run goes to stdout; the full log of each run to <out dir>/<name>.log.
here=${0:A:h}
out=$1; shift
mkdir -p $out
for spec in "$@"; do
    args=(${=spec})
    name=${${(M)args:#name=*}#name=}
    julia -t ${THREADS:-3} --project=$here $here/run.jl $args gpu=true out=$out > $out/${name:-run}.log 2>&1
    tail -n 1 $out/${name:-run}.log
done
