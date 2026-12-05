#!/bin/bash
# split.sh <tree> <out> <commit>: what fcov's reports read of a build of <tree> (:server:fatJar, its modules' compile
# output beside it), into <out>: the jar's fastrsc classes split by module (classes/<module>, the bytes that ran, each
# class to the module whose compile output holds the same bytes), the modules' sources as built (src/<module>), the
# commit (commit.txt), and the live confs' settings (confs.json, ConfDump.java). The replay workflow runs it after its
# build when coverage is on (gh-replays run --coverage), with JAVA_HOME the build's JDK. A class it cannot place, or
# whose bytes differ from its module's build, goes to <out>/classes.log (report.sh counts nothing of it); it exits 1 when
# the jar does not unpack or ConfDump fails.
set -uo pipefail
W=$(cd "$1" && pwd) || exit 2
O=$(mkdir -p "$2" && cd "$2" && pwd) || exit 2
COMMIT=$3
T=$(cd "$(dirname "$0")" && pwd)
MODULES=(server net prelogin world content-api content backbone)
: "${JAVA_HOME:?}"
JAR=$W/server/build/libs/fastrsc-server.jar
[ -f "$JAR" ] || { echo "no jar at $JAR"; exit 2; }
mkdir -p "$O"
echo "$COMMIT" > "$O/commit.txt"
X=$O/classes/.jar
mkdir -p "$X"
(cd "$X" && "$JAVA_HOME/bin/jar" xf "$JAR" fastrsc) || exit 1
for m in "${MODULES[@]}"; do
  mkdir -p "$O/classes/$m" "$O/src/$m"
  for s in src/main/java src/generated/java; do
    [ -d "$W/$m/$s" ] && cp -a "$W/$m/$s/." "$O/src/$m/"
  done
done
(cd "$X" && find fastrsc -name '*.class') | while read -r c; do
  for m in "${MODULES[@]}"; do
    b=$W/$m/build/classes/java/main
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
rc=0
for m in "${MODULES[@]}"; do
  echo "$m: $(find "$O/classes/$m" -name '*.class' | wc -l) classes"
done
if [ -s "$O/classes.log" ]; then
  echo "class split problems: $O/classes.log"
  head -5 "$O/classes.log"
fi
# The live confs' settings as the world reads them, for classify.py.
"$JAVA_HOME/bin/java" -Xmx256m -cp "$O/classes/world" "$T/ConfDump.java" \
  radium="$W/deploy/radium.conf" kimchi="$W/deploy/kimchi.conf" > "$O/confs.json" \
  || { echo "ConfDump failed: no confs.json"; rm -f -- "$O/confs.json"; rc=1; }
echo "split $COMMIT"
exit $rc
