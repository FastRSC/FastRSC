#!/bin/bash
# run.sh <label> <corpus>...: replays each corpus into $FCOV/<label>'s jar (build.sh) under JaCoCo's agent on fastrsc's
# own classes, with verify.sh's flags (--no-dump --fresh-loaders --jobs 2, -Xmx1536m), each pass through slot.sh: on a
# build-pool builder, which takes the agent's jar with it and sends its destfile back, at the builder's jobs and heap;
# with the pool off, in a shared slot here behind the memory gate. Output per corpus in $FCOV/<label>/runs/<corpus>/.
#
# A line counts as proven only from a file that replays CLEAN, so each corpus runs in passes, each pass its own .exec:
#   clean  the files the plain report $PLAIN<corpus>.txt has CLEAN (every file, without one). A pass with a file that
#          does not come back CLEAN is renamed clean-<k> (its .exec is not proof) and the files that did are run again,
#          up to three times;
#   rest   the files the plain report has not CLEAN: what they would add, never proof;
#   late   the files rest found CLEAN, run again on their own as a proof pass, retried as clean is.
# clean.exec and late.exec are the proof; rest.exec and every <pass>-<k>.exec are not. verdicts.tsv holds each file's
# last verdict and the pass that gave it; compare.txt sets them beside the plain report's.
#
# Each replay's server runs its world feed (rrec's -Drrec.worldFeed=true), listening and read by nothing, so the feed's
# recorder runs on every tick; FEED=0 replays with it off, as verify.sh does.
#
# Environment: FCOV (default the fcov scratch), PLAIN (the plain reports' prefix, e.g. scratch-lead/ms2-; unset, the
# newest scratch-lead/*-<corpus>.txt), JACOCO (the agent jar), FEED (default 1), EXTRA_SHIP (more data roots for the
# builder, as verify-pool.sh takes them, e.g. /tmp/openrsc-server-embedded-builder for IT files recorded on a builder).
# ROOTS (data roots, space-separated, each passed to rrec verify as a --data-root, so a recording takes the one of its
# META's digest rather than a builder's own copy that has drifted since).
set -uo pipefail
N=$1; shift
FCOV=${FCOV:-$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch/fcov}
L=$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch-lead
JACOCO=${JACOCO:-$FCOV/jacoco/jacocoagent.jar}
SLOT=$L/slot.sh
C=$HOME/projects/openrsc/fastrsc-corpus
O=$FCOV/$N
T=$(cd "$(dirname "$0")" && pwd)
export JAVA_HOME=$HOME/.asdf/installs/java/temurin-27.0.1+0
FEEDOPT=; [ "${FEED:-1}" != 0 ] && FEEDOPT=-Drrec.worldFeed=true
export BUILD_POOL_SHIP="${BUILD_POOL_SHIP:-} ${EXTRA_SHIP:-}"
ROOT_ARGS=(); for r in ${ROOTS:-}; do ROOT_ARGS+=(--data-root "$r"); done
gate() { until [ "$(cat /sys/fs/cgroup/memory.current)" -lt 21474836480 ]; do sleep 30; done; }
py() { python3 -I "$T/verdicts.py" "$@"; }
[ -f "$O/fastrsc-server.jar" ] && [ -x "$O/rrec/bin/rrec" ] || { echo "no build at $O: run build.sh"; exit 2; }

# replay <corpus> <pass> <list>: one rrec verify of the listed files, its .exec, report and logs named after the pass.
replay() {
  local c=$1 p=$2 list=$3 D=$O/runs/$1
  local files
  mapfile -t files < "$list"
  gate
  local t0=$SECONDS
  # The agent instruments every class of each replay's own loader as it is defined; the harness's classes stay out.
  RREC_OPTS="-Xmx1536m $FEEDOPT -javaagent:$JACOCO=destfile=$D/$p.exec,includes=fastrsc.*,excludes=fastrsc.harness.*,inclnolocationclasses=true,append=false,sessionid=$c/$p" \
    nice -n 10 "$SLOT" "$O/rrec/bin/rrec" verify --no-dump --fresh-loaders --target "$O/fastrsc-server.jar" --jobs 2 \
    --tick-timeout 60000 --log-dir "$D/logs/$p" "${ROOT_ARGS[@]}" "${files[@]}" > "$D/$p.txt" 2>&1
  echo "$c $p: ${#files[@]} files, $((SECONDS - t0)) s, $(grep '^total' "$D/$p.txt")${FEEDOPT:+, $(grep '^world feed:' "$D/$p.txt")}"
}

# proof <corpus> <pass> <list>: replay, then again over the files that came back CLEAN until a pass has nothing else.
proof() {
  local c=$1 p=$2 list=$3 D=$O/runs/$1 k
  for k in 1 2 3; do
    [ -s "$list" ] || return 0
    replay "$c" "$p" "$list"
    if py clean "$D/$p.txt" "$list" > "$D/$p.next" 2> "$D/$p.bad"; then
      rm -f -- "$D/$p.next" "$D/$p.bad"
      return 0
    fi
    for x in exec txt bad; do [ -e "$D/$p.$x" ] && mv -- "$D/$p.$x" "$D/$p-$k.$x"; done
    [ -d "$D/logs/$p" ] && mv -- "$D/logs/$p" "$D/logs/$p-$k"
    echo "$c $p: $(wc -l < "$D/$p-$k.bad") file(s) not CLEAN; $p-$k.exec is not proof"
    mv -- "$D/$p.next" "$D/$p-$k.list"
    list=$D/$p-$k.list
  done
  echo "$c $p: still not all CLEAN after three passes; no $p.exec"
}

for c in "$@"; do
  D=$O/runs/$c
  [ -d "$C/$c" ] || { echo "no corpus $c"; continue; }
  mkdir -p "$D/logs"
  if [ -n "${PLAIN:-}" ]; then P=$PLAIN$c.txt; else P=$(ls -t "$L"/*-"$c".txt 2>/dev/null | head -1); fi
  echo "$P" > "$D/plain.txt"
  py list "$C/$c" > "$D/files.list"
  py split "$D/files.list" "$P" "$D/clean.list" "$D/rest.list"
  [ -f "$P" ] && echo "$c: plain report $P" || echo "$c: no plain report, every file taken as CLEAN"
  echo "$c: $(wc -l < "$D/files.list") files, $(wc -l < "$D/rest.list") not CLEAN in the plain report"
  proof "$c" clean "$D/clean.list"
  if [ -s "$D/rest.list" ]; then
    replay "$c" rest "$D/rest.list"
    py clean "$D/rest.txt" "$D/rest.list" > "$D/late.list" 2>/dev/null
    proof "$c" late "$D/late.list"
  fi
  # Each file's last verdict: the passes in the order they ran.
  mapfile -t reps < <(ls -tr "$D"/clean*.txt "$D"/rest.txt "$D"/late*.txt 2>/dev/null)
  py table "$C/$c" "$D/verdicts.tsv" "${reps[@]}"
  if [ -f "$P" ]; then
    py compare "$C/$c" "$D/verdicts.tsv" "$P" > "$D/compare.txt"
    echo "$c: $(tail -1 "$D/compare.txt")"
  fi
done
