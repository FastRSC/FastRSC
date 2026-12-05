#!/bin/bash
# Rerecords source files one JVM each, as clients of one version:
#   batch.sh <reference jar> <out dir> <log dir> <first sequence> <client version> <source.rrec...>
# Overrides for every run go in RERECORD_OVERRIDES, as key=value words. RERECORD_DATA_ROOT, when set, is every run's
# --data-root: the reference jar's own data root, plain or -custom-, as the sources' META roots are (Rerecord's usage).
# Each file's RESULT line goes to <out dir>/results.jsonl; a run's server logs are kept only when it failed.
# Waits while the shared cgroup holds more than RERECORD_MEM_LIMIT bytes (8 GB). Build first: ./gradlew :rerecord:installDist
set -u
here=$(dirname "$(readlink -f "$0")")
bin=$here/build/install/rerecord/bin/rerecord
export JAVA_HOME=${JAVA_HOME:-$HOME/.asdf/installs/java/temurin-27.0.1+0}
jar=$1; out=$2; logs=$3; n=$4; version=$5; shift 5
mkdir -p "$out" "$logs"
for src in "$@"; do
  while [ "$(cat /sys/fs/cgroup/memory.current)" -gt "${RERECORD_MEM_LIMIT:-8000000000}" ]; do sleep 30; done
  base=$(basename "$src" .rrec)
  test="${base%%\[*}"; rest="${base#*\[}"; world="${rest%%\]*}"
  dst="$out/${test}_rev${version}[${world}].$n.rrec"
  # shellcheck disable=SC2086
  JAVA_OPTS="${RERECORD_HEAP:--Xmx1g}" timeout 3600 "$bin" ${RERECORD_DATA_ROOT:+--data-root "$RERECORD_DATA_ROOT"} "$src" "$jar" "$dst" "$logs/$n" "_rev$version" "$n" "$version" \
    ${RERECORD_OVERRIDES:-} > "$logs/$n.out" 2>&1
  status=$?
  line=$(grep '^RESULT ' "$logs/$n.out" | sed 's/^RESULT //')
  echo "{\"n\":$n,\"exit\":$status,\"result\":${line:-null}}" >> "$out/results.jsonl"
  if [ "$status" -eq 0 ] && echo "$line" | grep -q '"problems":\[\]'; then
    rm -rf "$logs/$n"
  fi
  echo "$n exit=$status $(echo "$line" | grep -o '"problems":\[[^]]*\]') $(basename "$dst")"
  n=$((n+1))
done
