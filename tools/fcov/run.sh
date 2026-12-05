#!/bin/bash
# run.sh <worktree> <label> [gh-replays run option]...: the replays tier of $FCOV/<label>, on GitHub's runners. The
# worktree's committed HEAD goes to the replay workflow as a lab branch (gh-replays run --branch --coverage), which
# builds it, splits the jar's classes by module (split.sh) and replays the set under JaCoCo's agent, each shard in
# passes so that only recordings that replay CLEAN prove a line (gh-shard.sh). The fetch decrypts it all into
# $FCOV/<label>: the shards' logs and report.txt, runs/shard-<n>/ (each pass's .exec, list and report, passes.tsv),
# classes/<module>, src/<module>, commit.txt and confs.json, which tests.sh, report.sh and classify.py read.
#
# The options narrow or shape the run as gh-replays run's do: --tier quick, --files <list | corpus | recording>,
# --shards N, --fresh-loaders. Default the full set. Each recording's verdict under the agent is set beside the
# expected one; a recording that moved is printed, and the run exits 1. Against a plain run of the same commit instead:
# gh-replays run --branch, then compare-verdicts.py on the two report.txt.
set -uo pipefail
W=$1; N=$2; shift 2
. "$(dirname "$(readlink -f "$0")")/../lab-env.sh"
[ -n "${FCOV:-}" ] || { need_var FASTRSC_DATA; FCOV=$(readlink -f "$FASTRSC_DATA")/scratch/fcov; }
T=$(cd "$(dirname "$0")" && pwd)
cd "$W" || exit 2
[ -z "$(git status --porcelain --untracked-files=no -- server net prelogin world content-api content backbone)" ] ||
  { echo "$W's modules have uncommitted changes: only HEAD is replayed"; exit 2; }
mkdir -p "$FCOV/$N"
"$T/../replays/gh-replays" run --branch HEAD --coverage --no-authentic --out "$FCOV/$N" "$@"
