#!/bin/bash
# gh-shard.sh: one shard of the replay workflow (.github/workflows/replays.yml), run from the checkout's root with the
# jar at server/build/libs/fastrsc-server.jar and rrec's install at harness/build/install/rrec. Everything it prints
# reads recorded content: the workflow pipes it all through age, and only PUBLIC (gh-shard.py summary) is shown.
#
#   REC=<recordings clone> TIER=full|quick SHARDS=<n> SHARD=<0..n-1> JOBS=<replays at once> HEAP=<-Xmx>
#   WORK=<scratch directory> [SELECT=<selection>] [PHASES=1] [FRESH=1] [REFERENCE=<jar>]
#   [COVERAGE=1 JACOCO=<jacocoagent.jar>] [PROBES=1 JACOCO=<jacocoagent.jar> LANES=<n> LANE_HEAP=<-Xmx>]
#   [RUST=<fastrsc-server> RUST_EXPECTED=<rust-expected.txt>]
#   tools/replays/gh-shard.sh
#
# SELECT narrows the tier to a selection's recordings (gh-shard.py select); PHASES=1 adds each replay's phase times
# (-Drrec.phases) to the log; FRESH=1 gives each replay a class loader of its own (--fresh-loaders). REFERENCE replays
# into a reference server's jar instead of fastrsc's, each replay with a loader of its own (the reference's statics
# clash across replays), and expects every recording CLEAN (gh-shard.py summary).
#
# RUST replays into the Rust daemon instead (rrec verify --target process:<RUST>, each replay a process of its own, the
# jar unused) the recordings RUST_EXPECTED names (gh-shard.py rust-select), each set beside that file's verdicts, an
# UNMEASURED one counted without one. Neither with SELECT, COVERAGE, PROBES nor REFERENCE.
#
# COVERAGE=1 replays under JaCoCo's agent on fastrsc's own classes (the harness's left out), each replay's server
# running its world feed (-Drrec.worldFeed=true, read by nothing), with a tick timeout of 60 s since the
# agent slows class loading. A line counts as proven only from a recording that replays CLEAN, and the agent's probes are
# per class, not per recording, so the shard replays in passes, each one JVM and its own .exec in
# WORK/runs/shard-<SHARD>/ (tools/fcov/report.sh reads them):
#   clean  the recordings expected.txt has CLEAN. A pass with one that does not come back CLEAN is renamed clean-<k>
#          (its .exec is not proof) and the ones that did run again, up to three times;
#   rest   the others: what they would add, never proof;
#   late   the ones rest found CLEAN, run again on their own as a proof pass, retried as clean is.
# clean.exec and late.exec are the proof. passes.tsv holds each recording's last verdict and the pass that gave it; the
# verdicts compared are the last ones (gh-shard.py merge).
#
# PROBES=1 replays each recording alone under the agent, for choosing the quick tier (tools/replays/quick-tier.py,
# docs/replay-checks.md §2): LANES JVMs at once, each `rrec verify --jobs 1` over its share of the shard's recordings
# (gh-shard.py lanes) with a heap of LANE_HEAP, the agent's data dumped and reset after each replay (-Drrec.coverage)
# into WORK/runs/shard-<SHARD>/lane-<k>/: <n>-<recording>.exec, the recording's path beside it in .path. The verdicts
# are compared as without the agent. Neither with COVERAGE nor with REFERENCE.
#
# Writes WORK/summary.md (public: numbers only) and WORK/status (`same` or `differs`). Exits 0 once both are written,
# whatever the verdicts.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
: "${REC:?}" "${TIER:?}" "${SHARDS:?}" "${SHARD:?}" "${JOBS:?}" "${HEAP:?}" "${WORK:?}"
mkdir -p "$WORK"
manifest=$REC/MANIFEST
header() { awk -v k="$1" '$1 == "#" && $2 == k { print $3 }' "$manifest"; }
zone=$(header zone)
locale=$(header locale)
[ -n "$zone" ] && [ -n "$locale" ] || { echo "MANIFEST names no zone or locale"; exit 1; }
roots=()
while read -r path; do roots+=(--data-root "$REC/$path"); done < <(header data-root)

echo "=== gh-shard files"
selection=()
[ -n "${SELECT:-}" ] && selection=("$SELECT")
if [ -n "${RUST:-}" ]; then
  : "${RUST_EXPECTED:?}"
  [ -z "${SELECT:-}${COVERAGE:-}${PROBES:-}${REFERENCE:-}" ] ||
    { echo "the Rust daemon: neither a selection, coverage, probes nor a reference jar"; exit 1; }
  python3 "$here/gh-shard.py" rust-select "$RUST_EXPECTED" "$WORK/rust-select.txt"
  selection=("$WORK/rust-select.txt")
fi
python3 "$here/gh-shard.py" select "$REC" "$TIER" "$SHARDS" "$SHARD" "$WORK/files.txt" "${selection[@]}"
mapfile -t files < "$WORK/files.txt"

# A replay boots in the recording's zone and locale or is refused (Boot.placeRefusal).
language=${locale%%-*}
country=${locale#*-}; [ "$country" = "$locale" ] && country=
opts="-Xmx$HEAP -Duser.timezone=$zone -Duser.language=$language${country:+ -Duser.country=$country}"
[ "${PHASES:-}" = 1 ] && opts="$opts -Drrec.phases=$WORK/phases.tsv"
flags=()
if [ "${FRESH:-}" = 1 ] || [ -n "${REFERENCE:-}" ]; then flags+=(--fresh-loaders); fi
target=${REFERENCE:-server/build/libs/fastrsc-server.jar}
[ -f "$target" ] || { echo "no jar $target"; exit 1; }
if [ -n "${RUST:-}" ]; then
  [ -x "$RUST" ] || { echo "no executable $RUST"; exit 1; }
  target=process:$RUST
fi

# verify <report> <log dir> <list> [option]...: one rrec verify of the listed recordings, its output printed and in
# <report>, the options added to the JVM's; its exit status in rc.
verify() {
  local report=$1 logs=$2 list=$3
  shift 3
  local listed
  mapfile -t listed < "$list"
  set +e
  TZ=$zone RREC_OPTS="$opts $*" \
    harness/build/install/rrec/bin/rrec verify --no-dump "${flags[@]}" --target "$target" \
    --jobs "$JOBS" --log-dir "$logs" "${roots[@]}" "${listed[@]}" 2>&1 | tee "$report"
  rc=${PIPESTATUS[0]}
  set -e
}

rc=0
[ "${COVERAGE:-}" != 1 ] || [ -z "${REFERENCE:-}" ] || { echo "coverage or a reference jar, not both"; exit 1; }
[ "${PROBES:-}" != 1 ] || { [ "${COVERAGE:-}" != 1 ] && [ -z "${REFERENCE:-}" ]; } ||
  { echo "probes, not with coverage or a reference jar"; exit 1; }
if [ "${PROBES:-}" = 1 ]; then
  : "${JACOCO:?}" "${LANES:?}" "${LANE_HEAP:?}"
  echo "=== gh-shard probes"
  C=$WORK/runs/shard-$SHARD
  mkdir -p "$C"
  flags+=(--tick-timeout 60000)
  opts=${opts/-Xmx$HEAP/-Xmx$LANE_HEAP}
  JOBS=1
  python3 "$here/gh-shard.py" lanes "$REC" "$WORK/files.txt" "$LANES" "$WORK/lane"
  lanes=()
  for k in $(seq 0 $((LANES - 1))); do
    [ -s "$WORK/lane-$k.list" ] || continue
    # The agent's own file gets only what follows the last dump: nothing of a recording's.
    agent="-javaagent:$JACOCO=destfile=$WORK/lane-$k-rest.exec,includes=fastrsc.*,excludes=fastrsc.harness.*"
    agent="$agent,inclnolocationclasses=true,append=false"
    (verify "$WORK/lane-$k.txt" "$WORK/logs/lane-$k" "$WORK/lane-$k.list" "$agent" "-Drrec.coverage=$C/lane-$k" \
      > /dev/null; echo "lane $k: $(wc -l < "$WORK/lane-$k.list") recordings, rrec verify exit $rc") &
    lanes+=("$WORK/lane-$k.txt")
  done
  wait
  echo "=== gh-shard report"
  if [ ${#lanes[@]} -gt 0 ]; then
    python3 "$here/gh-shard.py" merge "$WORK/report.txt" "${lanes[@]}"
    cat "$WORK/report.txt"
  fi
elif [ "${COVERAGE:-}" != 1 ]; then
  echo "=== gh-shard report"
  [ ${#files[@]} -eq 0 ] || verify "$WORK/report.txt" "$WORK/logs" "$WORK/files.txt"
  # The Rust daemon's stops for a programming bug, with their backtraces: the target logs stay on the runner, and
  # this log is encrypted as they would be. No section the comparison reads.
  if [ -n "${RUST:-}" ] && [ -d "$WORK/logs" ]; then
    echo "=== gh-shard panics"
    grep -H "ALERT stopping the world" "$WORK/logs"/*.log 2> /dev/null || true
    for f in "$WORK/logs"/target-*.stderr.log; do
      [ -f "$f" ] && grep -q "panicked at" "$f" || continue
      echo "--- $(basename "$f")"
      grep -A 60 "panicked at" "$f" | head -200
    done
  fi
else
  : "${JACOCO:?}"
  echo "=== gh-shard passes"
  C=$WORK/runs/shard-$SHARD
  mkdir -p "$C"
  flags+=(--tick-timeout 60000)
  ran=()
  # pass <name> <list>: one pass under the agent, to <name>.exec and <name>.txt.
  pass() {
    local agent="-javaagent:$JACOCO=destfile=$C/$1.exec,includes=fastrsc.*,excludes=fastrsc.harness.*"
    agent="$agent,inclnolocationclasses=true,append=false,sessionid=shard-$SHARD/$1"
    echo "--- pass $1: $(wc -l < "$2") recordings"
    verify "$C/$1.txt" "$WORK/logs/$1" "$2" "$agent" -Drrec.worldFeed=true
    echo "--- pass $1: rrec verify exit $rc"
    ran+=("$C/$1.txt")
  }
  # proof <name> <list>: a pass, then again over the recordings that came back CLEAN until one has nothing else.
  proof() {
    local name=$1 list=$2 k x
    for k in 1 2 3; do
      [ -s "$list" ] || return 0
      pass "$name" "$list"
      if python3 "$here/gh-shard.py" clean "$C/$name.txt" "$list" > "$C/$name.next"; then
        rm -f -- "$C/$name.next"
        return 0
      fi
      for x in exec txt; do
        if [ -e "$C/$name.$x" ]; then mv -- "$C/$name.$x" "$C/$name-$k.$x"; fi
      done
      ran[-1]=$C/$name-$k.txt
      echo "--- pass $name: not all CLEAN; $name-$k.exec is not proof"
      mv -- "$C/$name.next" "$C/$name-$k.list"
      list=$C/$name-$k.list
    done
    echo "--- pass $name: still not all CLEAN after three passes; no $name.exec"
  }
  python3 "$here/gh-shard.py" split "$REC" "$WORK/files.txt" "$C/clean.list" "$C/rest.list"
  proof clean "$C/clean.list"
  if [ -s "$C/rest.list" ]; then
    pass rest "$C/rest.list"
    python3 "$here/gh-shard.py" clean "$C/rest.txt" "$C/rest.list" > "$C/late.list" || true
    proof late "$C/late.list"
  fi
  echo "=== gh-shard report"
  if [ ${#ran[@]} -gt 0 ]; then
    python3 "$here/gh-shard.py" merge "$WORK/report.txt" "${ran[@]}"
    python3 "$here/gh-shard.py" passes "$REC" "$C/passes.tsv" "${ran[@]}"
    cat "$WORK/report.txt"
  fi
fi
if [ -f "$WORK/phases.tsv" ]; then
  echo "=== gh-shard phases"
  cat "$WORK/phases.tsv"
fi

echo "=== gh-shard compare"
# 1 when any recording is not CLEAN; the comparison decides.
[ "${COVERAGE:-}" = 1 ] || [ "${PROBES:-}" = 1 ] || echo "rrec verify exit $rc"
python3 "$here/gh-shard.py" summary "$REC" "$WORK/files.txt" "$WORK/report.txt" "$WORK/summary.md" "$WORK/status"
