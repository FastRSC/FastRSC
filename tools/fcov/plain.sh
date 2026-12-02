#!/bin/bash
# plain.sh <label> <corpus>...: replays each corpus into $FCOV/<label>'s jar as verify.sh does, without the agent, to
# runs/<corpus>/plain-run.txt, and compares the per-file verdicts with run.sh's (runs/<corpus>/plain-compare.txt): the
# agent changes nothing where every file's verdict and divergence tick agree. FEED and EXTRA_SHIP as run.sh's.
set -uo pipefail
N=$1; shift
FCOV=${FCOV:-$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch/fcov}
L=$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch-lead
C=$HOME/projects/openrsc/fastrsc-corpus
O=$FCOV/$N
T=$(cd "$(dirname "$0")" && pwd)
export JAVA_HOME=$HOME/.asdf/installs/java/temurin-27.0.1+0
FEEDOPT=; [ "${FEED:-1}" != 0 ] && FEEDOPT=-Drrec.worldFeed=true
export BUILD_POOL_SHIP="${BUILD_POOL_SHIP:-} ${EXTRA_SHIP:-}"
gate() { until [ "$(cat /sys/fs/cgroup/memory.current)" -lt 21474836480 ]; do sleep 30; done; }
for c in "$@"; do
  D=$O/runs/$c
  [ -f "$D/verdicts.tsv" ] || { echo "$c: no run.sh verdicts at $D"; continue; }
  gate
  RREC_OPTS="-Xmx1536m $FEEDOPT" nice -n 10 "$L/slot.sh" "$O/rrec/bin/rrec" verify --no-dump --fresh-loaders \
    --target "$O/fastrsc-server.jar" --jobs 2 --log-dir "$D/logs/plain" "$C/$c" > "$D/plain-run.txt" 2>&1
  python3 -I "$T/verdicts.py" compare "$C/$c" "$D/verdicts.tsv" "$D/plain-run.txt" > "$D/plain-compare.txt"
  echo "$c: plain $(grep '^total' "$D/plain-run.txt"); $(tail -1 "$D/plain-compare.txt")"
done
