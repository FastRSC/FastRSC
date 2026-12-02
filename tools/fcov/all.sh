#!/bin/bash
# all.sh <worktree> <label> [corpus list]: the whole measurement, one step after another: build.sh, run.sh over every
# corpus the list names (default: scratch-lead/ms1-corpora.list, the verify list), tests.sh, report.sh, classify.py.
# PLAIN=<prefix> names the plain run of the same main that predicts each corpus's CLEAN files (run.sh). FEED (default
# 1: the replays run the world feed) and EXTRA_SHIP go to run.sh.
set -uo pipefail
W=$1; N=$2
LIST=${3:-$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch-lead/ms1-corpora.list}
FCOV=${FCOV:-$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch/fcov}
T=$(cd "$(dirname "$0")" && pwd)
echo "build $(date +%H:%M)"
"$T/build.sh" "$W" "$N" || exit $?
echo "replays $(date +%H:%M)"
mapfile -t corpora < <(grep -v '^\s*$' "$LIST")
"$T/run.sh" "$N" "${corpora[@]}"
echo "tests $(date +%H:%M)"
"$T/tests.sh" "$W" "$N" both
echo "report $(date +%H:%M)"
"$T/report.sh" "$N"
python3 -I "$T/classify.py" "$FCOV/$N" --worktree "$W"
echo "done $(date +%H:%M)"
