#!/usr/bin/env bash
# Runs a sweep on the rented machine in chunks, so that nothing depends on the machine surviving.
#
#     remote.sh <cloud-box> <cases file> <sweep name> <threads per case> [chunks=6] [wall seconds per chunk=540]
#
# <cloud-box> is the path of the project's `tools/cloud-box`. Each chunk is one job of
# `cloud-box run`: it copies this worktree to the machine (with the checkpoints of the chunk
# before, which lie in out/<sweep name>), advances every unfinished case by the wall time, and
# copies out/<sweep name> back. When the machine is gone (exit 75) the loop stops at once; the
# checkpoints of the last finished chunk are here then, and
# `sweep.sh <cases file> out/<sweep name> <threads> <wall> [gpu=true]` continues them locally.
# NOT RUN since out/ is ignored by git (2026-12-12): the copy to the machine carries only files
# that git sees, so the checkpoints in out/ do not travel. Change the copy before the next run.
here=$(cd "$(dirname "$0")" && pwd)
box=$1; cases=$2; sweep=$3; threads=$4; chunks=${5:-6}; wall=${6:-540}
cd "$here" || exit 2
for i in $(seq 1 "$chunks"); do
    echo "chunk $i of at most $chunks, $(date +%H:%M)"
    "$box" run --slot 1 --pull "tools/flow-sim/out/$sweep" -- ./sweep.sh "$cases" "out/$sweep" "$threads" "$wall"
    rc=$?
    case $rc in
        0) echo "sweep $sweep: every case is complete"; exit 0 ;;
        10) ;;
        75) echo "sweep $sweep: the machine is gone or not reachable; continue locally from out/$sweep"; exit 75 ;;
        *) echo "sweep $sweep: chunk $i ended with exit code $rc"; exit "$rc" ;;
    esac
done
echo "sweep $sweep: not complete after $chunks chunks; run this again to go on"
exit 10
