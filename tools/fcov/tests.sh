#!/bin/bash
# tests.sh <worktree> <label> [diff|tests|both]: the second and third tiers of $FCOV/<label>, from <worktree> at the
# commit run.sh replayed (each JaCoCo report counts a class only where its bytes match the build's):
#   diff   :server:differentialTest, fastrsc's protocol beside the reference jar's: $FCOV/<label>/tests/server-differentialTest.exec
#   tests  every module's unit and live tests (verify.sh's set, the data-root suites on a copy of the template data
#          root): one .exec per task. These say a test runs a line, not that it matches upstream.
# One after the other, each through headless-bot-java's tools/pool-gradle (a build-pool builder, or here under the shared
# build lock when the pool is off): the replays are on GitHub's runners, the test suites not yet. The agent writes to
# <worktree>/build/reports/fcov, which comes back with the test results, and each run's .exec files are copied to
# $FCOV/<label>/tests.
set -uo pipefail
W=$1; N=$2; WHAT=${3:-both}
# The data volume by its real path: the build pool mirrors what it ships to the same path on a builder, so a builder
# that has the replays and the template keeps them.
FCOV=${FCOV:-$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch/fcov}
JACOCO=${JACOCO:-$FCOV/jacoco/jacocoagent.jar}
POOL_GRADLE=${POOL_GRADLE:-$HOME/projects/openrsc/headless-bot-java/tools/pool-gradle}
C=$HOME/projects/openrsc/fastrsc-corpus
TEMPLATE=$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch/dataroot/root
SLEEPWORDS=$HOME/projects/openrsc/rsc-captcha-archives/rscplus-replay-sleepwords
REPLAYS=$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/authentic-replays
O=$FCOV/$N
T=$(cd "$(dirname "$0")" && pwd)
export JAVA_HOME=$HOME/.asdf/installs/java/temurin-27.0.1+0
gate() { until [ "$(cat /sys/fs/cgroup/memory.current)" -lt 21474836480 ]; do sleep 30; done; }
[ -f "$O/commit.txt" ] || { echo "no build at $O: run run.sh"; exit 2; }
cd "$W" || exit 2
git diff --quiet "$(head -1 "$O/commit.txt")" -- server net prelogin world content-api content backbone \
  || { echo "$W's modules differ from the commit $O was built at"; exit 2; }
mkdir -p "$O/tests"
E=$W/build/reports/fcov
COV=(-I "$T/fcov.init.gradle.kts" -Pfcov.agent="$JACOCO" -Pfcov.out="$E")
REF=$C/jars/b62470c93.jar
# The test results of the run just made: the next pool run deletes them.
results() {
  local m
  for m in world/build/test-results/test server/build/test-results/test server/build/test-results/differentialTest \
           content-api/build/test-results/test content-api/build/test-results/cabbageTest content/build/test-results/test \
           harness/build/test-results/test tools/rerecord/build/test-results/test backbone/build/test-results/test; do
    [ -d $m ] || continue
    grep -ho 'tests="[0-9]*" skipped="[0-9]*" failures="[0-9]*" errors="[0-9]*"' $m/TEST-*.xml \
      | awk -F'"' -v m=$m '{t+=$2;s+=$4;f+=$6;e+=$8} END {print m, "tests",t,"skipped",s,"failures",f,"errors",e}'
  done
}
# agent <log> <ship> <gradle args>: one run under the agent; its .exec files go to $O/tests.
agent() {
  local log=$1 ship=$2 t0=$SECONDS rc e where; shift 2
  [ -d "$E" ] && rm -r -- "$E"
  gate
  BUILD_POOL_SHIP="$ship $JACOCO $T/fcov.init.gradle.kts" "$POOL_GRADLE" -q "${COV[@]}" "$@" > "$log" 2>&1
  rc=$?
  for e in "$E"/*.exec; do [ -f "$e" ] && cp -- "$e" "$O/tests/"; done
  where=$(grep -o 'pool-[0-9]* ([0-9.]*)' "$log" | head -1)
  echo "exit $rc, $((SECONDS - t0)) s, ${where:-here}"
}
if [ "$WHAT" != tests ]; then
  rm -f -- "$O/tests/server-differentialTest.exec"
  echo "differential $(agent "$O/tests/diff.log" "$SLEEPWORDS $REF $REPLAYS" :server:differentialTest \
    -Pserver.sleepwords="$SLEEPWORDS" -Pserver.referenceJar="$REF" -Preplays.root="$REPLAYS")"
  results | tee "$O/tests/diff-results.txt"
fi
if [ "$WHAT" != diff ]; then
  find "$O/tests" -maxdepth 1 -name '*.exec' ! -name server-differentialTest.exec -delete
  DR=$O/dataroot
  rm -r -- "$DR" 2>/dev/null
  cp -a "$TEMPLATE" "$DR"
  echo "tests $(agent "$O/tests/tests.log" "$DR $REF" --continue :backbone:fatJar :world:test :server:test \
    :content-api:test :content:test :harness:test :rerecord:test :backbone:test -Pfastrsc.dataRoot="$DR" \
    -Pfastrsc.testHeap=1536m -Pfastrsc.deploymentJar="$W/backbone/build/libs/fastrsc-deployment.jar" \
    -Pserver.referenceJar="$REF")"
  results | tee "$O/tests/tests-results.txt"
fi
ls -la "$O/tests"/*.exec
