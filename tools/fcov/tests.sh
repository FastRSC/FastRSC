#!/bin/bash
# tests.sh <worktree> <label> [diff|tests|both]: the second and third tiers of $FCOV/<label>, from <worktree>'s committed
# HEAD, whose modules must be those of the commit run.sh replayed (each JaCoCo report counts a class only where its
# bytes match the build's):
#   diff   :server:differentialTest, fastrsc's protocol beside the reference jar's: $FCOV/<label>/tests/server-differentialTest.exec
#   tests  every module's unit and live tests (verify.sh's set): one .exec per task. These say a test runs a line, not
#          that it matches upstream.
# One run of tools/checks/gh-check --coverage on GitHub's runners (docs/checks.md), FCOV_SHARDS of them (default 8):
# every test task under JaCoCo's agent (fcov.init.gradle.kts), each shard writing its share of a task's .exec. The fetch
# decrypts the shards' results into $FCOV/<label>/tests/check/; each task's .exec files are merged into
# $FCOV/<label>/tests/<project>-<task>.exec, which report.sh reads, and gh-check's report of the tests goes to
# $FCOV/<label>/tests/<what>-results.txt. A failed test still counts the lines it ran: its task's .exec is kept, and the
# run exits 1.
set -uo pipefail
W=$1; N=$2; WHAT=${3:-both}
. "$(dirname "$(readlink -f "$0")")/../lab-env.sh"
[ -n "${FCOV:-}" ] || { need_var FASTRSC_DATA; FCOV=$(readlink -f "$FASTRSC_DATA")/scratch/fcov; }
CLI=$FCOV/jacoco/jacococli.jar
JAVA=$HOME/.asdf/installs/java/temurin-27.0.1+0/bin/java
SHARDS=${FCOV_SHARDS:-8}
O=$FCOV/$N
T=$(cd "$(dirname "$0")" && pwd)
case $WHAT in
  diff) TASKS=(:server:differentialTest) ;;
  tests) TASKS=(:world:test :server:test :content-api:test :content:test :harness:test :rerecord:test :backbone:test) ;;
  both) TASKS=(:server:differentialTest :world:test :server:test :content-api:test :content:test :harness:test
               :rerecord:test :backbone:test) ;;
  *) echo "diff, tests or both, not $WHAT"; exit 2 ;;
esac
[ -f "$O/commit.txt" ] || { echo "no build at $O: run run.sh"; exit 2; }
[ -f "$CLI" ] || { echo "no $CLI (JaCoCo 0.8.16's CLI)"; exit 2; }
cd "$W" || exit 2
git diff --quiet "$(head -1 "$O/commit.txt")" HEAD -- server net prelogin world content-api content backbone \
  || { echo "$W's HEAD has modules other than the commit $O was built at"; exit 2; }
mkdir -p "$O/tests"
C=$O/tests/check
t0=$SECONDS
"$T/../checks/gh-check" run --commit HEAD --coverage --shards "$SHARDS" --out "$C" --no-checkout \
  -- --continue -Pfastrsc.testHeap=1536m "${TASKS[@]}" > "$O/tests/$WHAT-results.txt" 2>&1
rc=$?
cat "$O/tests/$WHAT-results.txt"
echo "gh-check exit $rc, $((SECONDS - t0)) s"
# Only the tiers this run measured are replaced.
case $WHAT in
  diff) rm -f -- "$O/tests/server-differentialTest.exec" ;;
  tests) find "$O/tests" -maxdepth 1 -name '*.exec' ! -name server-differentialTest.exec -delete ;;
  both) find "$O/tests" -maxdepth 1 -name '*.exec' -delete ;;
esac
shopt -s nullglob
declare -A parts=()
for e in "$C"/shard-*/fcov/*.exec; do parts[${e##*/}]+="$e"$'\n'; done
[ ${#parts[@]} -gt 0 ] || { echo "no .exec came back in $C/shard-*/fcov"; exit 1; }
for name in "${!parts[@]}"; do
  mapfile -t files < <(printf '%s' "${parts[$name]}")
  "$JAVA" -Xmx1g -jar "$CLI" merge "${files[@]}" --destfile "$O/tests/$name" > /dev/null || exit 1
done
ls -la "$O/tests"/*.exec
exit $rc
