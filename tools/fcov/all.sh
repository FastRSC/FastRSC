#!/bin/bash
# all.sh <worktree> <label> [gh-replays run option]...: the whole measurement, one step after another: run.sh (the
# build and the replays, on GitHub's runners; the options are its own), tests.sh, report.sh, classify.py.
set -uo pipefail
W=$1; N=$2; shift 2
. "$(dirname "$(readlink -f "$0")")/../lab-env.sh"
[ -n "${FCOV:-}" ] || { need_var FASTRSC_DATA; FCOV=$(readlink -f "$FASTRSC_DATA")/scratch/fcov; }
T=$(cd "$(dirname "$0")" && pwd)
echo "build and replays $(date +%H:%M)"
"$T/run.sh" "$W" "$N" "$@"
[ -f "$FCOV/$N/commit.txt" ] || { echo "no build at $FCOV/$N"; exit 3; }
echo "tests $(date +%H:%M)"
"$T/tests.sh" "$W" "$N" both
echo "report $(date +%H:%M)"
"$T/report.sh" "$N"
python3 -I "$T/classify.py" "$FCOV/$N" --worktree "$W"
echo "done $(date +%H:%M)"
