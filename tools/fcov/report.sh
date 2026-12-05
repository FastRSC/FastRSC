#!/bin/bash
# report.sh <label | dir>: merges $FCOV/<label>'s .exec files (or those of a directory gh-replays fetched a coverage run
# into) into its tiers and reports each per module, against the build's own classes and sources (split.sh, in the
# replay workflow's build):
#   proof    runs/*/{clean,late}.exec: files that replayed CLEAN, in passes where every file did (gh-shard.sh)
#   replays  proof with runs/*/rest.exec and every runs/*/<pass>-<k>.exec: what the files that are not CLEAN would add
#   diff     tests/server-differentialTest.exec (tests.sh)
#   tests    every other tests/*.exec: a unit or live test runs the line
# Writes reports/<tier>.exec, reports/<tier>/<module>.xml, HTML of the proof tier in reports/html/<module>, and
# summary.tsv (summary.py). JaCoCo's warnings, a class whose bytes differ from the build's among them, go to
# reports/<tier>/<module>.log.
set -uo pipefail
N=$1
. "$(dirname "$(readlink -f "$0")")/../lab-env.sh"
[ -n "${FCOV:-}" ] || { need_var FASTRSC_DATA; FCOV=$(readlink -f "$FASTRSC_DATA")/scratch/fcov; }
case $N in */*) O=$N ;; *) O=$FCOV/$N ;; esac
R=$O/reports
T=$(cd "$(dirname "$0")" && pwd)
CLI=$FCOV/jacoco/jacococli.jar
JAVA=$HOME/.asdf/installs/java/temurin-27.0.1+0/bin/java
MODULES=(server net prelogin world content-api content backbone)
mkdir -p "$R"
cli() { nice -n 10 "$JAVA" -Xmx1g -jar "$CLI" "$@"; }
shopt -s nullglob
proof=("$O"/runs/*/clean.exec "$O"/runs/*/late.exec)
other=("$O"/runs/*/rest.exec "$O"/runs/*/*-[0-9].exec)
diff=() tests=()
for e in "$O"/tests/*.exec; do
  if [ "${e##*/}" = server-differentialTest.exec ]; then diff+=("$e"); else tests+=("$e"); fi
done
tier() {
  local t=$1; shift
  [ $# -gt 0 ] || { echo "$t: no .exec"; rm -f -- "$R/$t.exec"; [ -d "$R/$t" ] && rm -r -- "$R/$t"; return; }
  cli merge "$@" --destfile "$R/$t.exec" > /dev/null
  mkdir -p "$R/$t"
  for m in "${MODULES[@]}"; do
    local html=()
    [ "$t" = proof ] && html=(--html "$R/html/$m")
    cli report "$R/$t.exec" --classfiles "$O/classes/$m" --sourcefiles "$O/src/$m" --encoding UTF-8 --name "$m ($t)" \
      --xml "$R/$t/$m.xml" "${html[@]}" > "$R/$t/$m.log" 2>&1
  done
  echo "$t: $# .exec, $(cat "$R/$t"/*.log | grep -c 'does not match') class(es) whose bytes differ from the build's"
}
tier proof "${proof[@]}"
tier replays "${proof[@]}" "${other[@]}"
tier diff "${diff[@]}"
tier tests "${tests[@]}"
python3 -I "$T/summary.py" "$O" > "$O/summary.tsv"
column -t -s $'\t' "$O/summary.tsv"
