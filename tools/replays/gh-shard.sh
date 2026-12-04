#!/bin/bash
# gh-shard.sh: one shard of the replay workflow (.github/workflows/replays.yml), run from the checkout's root with the
# jar at server/build/libs/fastrsc-server.jar and rrec's install at harness/build/install/rrec. Everything it prints
# reads recorded content: the workflow pipes it all through age, and only PUBLIC (gh-shard.py summary) is shown.
#
#   REC=<recordings clone> TIER=full|quick SHARDS=<n> SHARD=<0..n-1> JOBS=<replays at once> HEAP=<-Xmx>
#   WORK=<scratch directory> tools/replays/gh-shard.sh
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
python3 "$here/gh-shard.py" select "$REC" "$TIER" "$SHARDS" "$SHARD" "$WORK/files.txt"
mapfile -t files < "$WORK/files.txt"

echo "=== gh-shard report"
# A replay boots in the recording's zone and locale or is refused (Boot.placeRefusal).
language=${locale%%-*}
country=${locale#*-}; [ "$country" = "$locale" ] && country=
rc=0
if [ ${#files[@]} -gt 0 ]; then
  set +e
  TZ=$zone RREC_OPTS="-Xmx$HEAP -Duser.timezone=$zone -Duser.language=$language${country:+ -Duser.country=$country}" \
    harness/build/install/rrec/bin/rrec verify --no-dump --target server/build/libs/fastrsc-server.jar \
    --jobs "$JOBS" --log-dir "$WORK/logs" "${roots[@]}" "${files[@]}" 2>&1 | tee "$WORK/report.txt"
  rc=${PIPESTATUS[0]}
  set -e
fi

echo "=== gh-shard compare"
# 1 when any recording is not CLEAN; the comparison decides.
echo "rrec verify exit $rc"
python3 "$here/gh-shard.py" summary "$REC" "$WORK/files.txt" "$WORK/report.txt" "$WORK/summary.md" "$WORK/status"
