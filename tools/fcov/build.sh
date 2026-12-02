#!/bin/bash
# build.sh <worktree> <label>: builds the fat jar and the harness of <worktree>, and keeps what a coverage run of <label>
# needs under $FCOV/<label>: the jar, the harness's install, the jar's fastrsc classes split by module (classes/<module>,
# the bytes that run), the modules' sources as built (src/<module>), the commit, and the live confs' settings
# (confs.json, ConfDump.java).
#
# The build runs on a build-pool builder (headless-bot-java's tools/pool-run), which sends back the jar, the install and
# each module's compile output, so the split matches the jar against the build that made it. With the pool off it runs
# here under the shared build lock, and the split reads the worktree's own compile output.
set -uo pipefail
W=$1; N=$2
FCOV=${FCOV:-$(readlink -f "${FASTRSC_DATA:-$HOME/projects/openrsc/fastrsc-data}")/scratch/fcov}
POOL_RUN=${POOL_RUN:-$HOME/projects/openrsc/headless-bot-java/tools/pool-run}
O=$FCOV/$N
T=$(cd "$(dirname "$0")" && pwd)
MODULES=(server world content-api content backbone)
export JAVA_HOME=$HOME/.asdf/installs/java/temurin-27.0.1+0
gate() { until [ "$(cat /sys/fs/cgroup/memory.current)" -lt 21474836480 ]; do sleep 30; done; }
mkdir -p "$O"
cd "$W" || exit 2
rm -r -- "$O/rrec" "$O/classes" "$O/src" "$O/pool" 2>/dev/null
# On a builder the outputs are copied into $O/pool there, which comes back whole.
P=$O/pool
copy="mkdir -p $(printf %q "$P") && cp server/build/libs/fastrsc-server.jar $(printf %q "$P/") &&
  cp -a harness/build/install/rrec $(printf %q "$P/rrec")"
for m in "${MODULES[@]}"; do
  copy="$copy && mkdir -p $(printf %q "$P/classes/$m") && cp -a $m/build/classes/java/main/. $(printf %q "$P/classes/$m/")"
done
BUILD_POOL_RUN_NO_LOCAL=1 BUILD_POOL_SHIP= "$POOL_RUN" --fetch "$P" -- \
  bash -c "./gradlew -q :server:fatJar :harness:installDist && $copy" > "$O/build.log" 2>&1
rc=$?
if [ $rc = 86 ]; then
  gate
  flock /tmp/headless-bot-java-build.lock ./gradlew -q :server:fatJar :harness:installDist > "$O/build.log" 2>&1 \
    || { echo "build failed: $O/build.log"; exit 3; }
  cp server/build/libs/fastrsc-server.jar "$O/fastrsc-server.jar"
  cp -r harness/build/install/rrec "$O/rrec"
  built() { echo "$W/$1/build/classes/java/main"; }
  echo "built here"
else
  [ $rc = 0 ] && [ -f "$P/fastrsc-server.jar" ] && [ -x "$P/rrec/bin/rrec" ] \
    || { echo "build failed on the pool (exit $rc): $O/build.log"; exit 3; }
  mv -- "$P/fastrsc-server.jar" "$O/fastrsc-server.jar"
  mv -- "$P/rrec" "$O/rrec"
  built() { echo "$P/classes/$1"; }
  echo "built on the pool: $(grep -o 'pool-[0-9]* ([0-9.]*)' "$O/build.log" | head -1)"
fi
{ git rev-parse HEAD; git status --porcelain -- "${MODULES[@]}"; } > "$O/commit.txt"
# Each fastrsc class of the jar goes to the module whose compile output holds the same bytes.
X=$O/classes/.jar
mkdir -p "$X"
(cd "$X" && "$JAVA_HOME/bin/jar" xf "$O/fastrsc-server.jar" fastrsc)
for m in "${MODULES[@]}"; do
  mkdir -p "$O/classes/$m" "$O/src/$m"
  for s in src/main/java src/generated/java; do
    [ -d "$m/$s" ] && cp -a "$m/$s/." "$O/src/$m/"
  done
done
(cd "$X" && find fastrsc -name '*.class') | while read -r c; do
  for m in "${MODULES[@]}"; do
    b=$(built "$m")
    if [ -f "$b/$c" ]; then
      cmp -s "$X/$c" "$b/$c" || echo "differs from $m's build: $c" >&2
      mkdir -p "$O/classes/$m/$(dirname "$c")"
      mv "$X/$c" "$O/classes/$m/$c"
      continue 2
    fi
  done
  echo "no module holds $c" >&2
done 2> "$O/classes.log"
rm -r -- "$X"
[ -d "$P" ] && rm -r -- "$P"
for m in "${MODULES[@]}"; do
  echo "$m: $(find "$O/classes/$m" -name '*.class' | wc -l) classes"
done
[ -s "$O/classes.log" ] && { echo "class split problems: $O/classes.log"; head -5 "$O/classes.log"; }
# The live confs' settings as the world reads them, for classify.py.
"$JAVA_HOME/bin/java" -Xmx256m -cp "$O/classes/world" "$T/ConfDump.java" \
  authentic="$W/deploy/authentic.conf" cabbage="$W/deploy/cabbage.conf" > "$O/confs.json" \
  || echo "ConfDump failed: no $O/confs.json"
echo "built $(head -1 "$O/commit.txt")"
