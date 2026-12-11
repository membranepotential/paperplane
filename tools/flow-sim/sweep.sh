#!/usr/bin/env bash
# A sweep: independent cases run side by side, each for at most a given wall time.
#
#     sweep.sh <cases file> <out dir> <threads per case> <wall seconds> [key=value ...]
#
# The cases file has one case per line: "<preset> key=value ... name=<name>" (# starts a comment);
# threads=<n> in a line gives that case its own number of threads. A case uses that many
# processors and no more (one thread each for the linear algebra library and the garbage
# collector), so the sweep's load is the sum over its unfinished cases.
# Each case writes <out dir>/<name>.csv, its checkpoints <name>.ckpt and <name>.ckpt.1, its log
# <name>.log and, when it has reached its end, the marker <name>.done. A case with a marker is
# skipped; a case with a checkpoint goes on from it. So running a sweep again is always safe.
# Trailing key=value arguments are added to every case (gpu=true for a local run).
# JOBS=<n> in the environment runs at most n cases at a time (default: all at once).
# Exit code: 0 when every case is complete, 10 when some still have to be continued.
here=$(cd "$(dirname "$0")" && pwd)
cases=$1; out=$2; threads=$3; wall=$4; shift 4
mkdir -p "$out"
names=()
while IFS= read -r spec; do
    case $spec in '' | \#*) continue ;; esac
    name=; n=$threads; args=()
    for word in $spec; do
        case $word in
            name=*) name=${word#name=}; args+=("$word") ;;
            threads=*) n=${word#threads=} ;;
            *) args+=("$word") ;;
        esac
    done
    [ -n "$name" ] || { echo "no name= in: $spec"; exit 2; }
    names+=("$name")
    [ -e "$out/$name.done" ] && { echo "$name: complete"; continue; }
    while [ -n "$JOBS" ] && [ "$(jobs -rp | wc -l)" -ge "$JOBS" ]; do wait -n; done
    (JULIA_NUM_THREADS=$n OPENBLAS_NUM_THREADS=1 julia -t "$n" --gcthreads=1 --project="$here" "$here/run.jl" "${args[@]}" out="$out" wall="$wall" "$@" >> "$out/$name.log" 2>&1
     tail -n 1 "$out/$name.log" | cut -c1-160) &
done < "$cases"
wait
for name in "${names[@]}"; do
    [ -e "$out/$name.done" ] || exit 10
done
exit 0
