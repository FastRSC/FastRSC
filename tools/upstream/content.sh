#!/bin/bash
# The codemod's side of an upstream bump (docs/upstream-tracking.md §3.4). Build the tool first:
# `flock /tmp/headless-bot-java-build.lock ./gradlew :content-tools:installDist`.
#
#   content.sh port <reference checkout> <out>      the port tool over every file of content/src/main/ported.txt the
#                                                   checkout has: <out>/content/java (the codemod's output), <out>/generated
#                                                   (core files taken whole), <out>/api (a copy of the facade with the stubs
#                                                   the tool adds)
#   content.sh merge <base> <theirs> <ours> <out>   three-way merge of codemod output: base the codemod at the old pin,
#                                                   theirs at the new pin, ours the committed content; the merged tree in
#                                                   <out>, an outcome per file and a summary
set -u
root=$(cd "$(dirname "$0")/../.." && pwd)

case "${1:-}" in
  port)
    ref=$2; out=$3
    rm -rf -- "$out/content" "$out/generated" "$out/api"
    mkdir -p "$out/content/java" "$out/generated"
    cp -r "$root/content-api/src/main/java" "$out/api"
    while read -r f; do
      [ -f "$ref/server/plugins/$f" ] && echo "$f"
    done < "$root/content/src/main/ported.txt" > "$out/content/ported.txt"
    until [ "$(cat /sys/fs/cgroup/memory.current)" -lt 21474836480 ]; do sleep 30; done
    "${JAVA_HOME:-$HOME/.asdf/installs/java/temurin-27.0.1+0}/bin/java" -Xmx1536m \
      -cp "$root/tools/content-tools/build/install/content-tools/lib/*" fastrsc.tools.content.Port \
      "$ref/server" "$out/content/java" "$out/api" "$out/generated" > "$out/port.log" 2>&1
    rc=$?
    echo "port exit $rc: $(grep -E '^(parsed|done)' "$out/port.log" | tr '\n' ' ')"
    exit $rc
    ;;
  merge)
    base=$2; theirs=$3; ours=$4; out=$5
    rm -rf -- "$out"; mkdir -p "$out"
    cp -r "$ours/." "$out/"
    declare -A n=([unchanged]=0 [taken]=0 [merged]=0 [conflict]=0 [hunks]=0 [added]=0 [deleted]=0)
    while IFS= read -r rel; do
      b=$base/$rel; t=$theirs/$rel; o=$ours/$rel
      if [ ! -f "$t" ]; then
        rm -f -- "$out/$rel"; echo "deleted $rel"; n[deleted]=$((n[deleted] + 1)); continue
      fi
      if [ ! -f "$b" ]; then
        mkdir -p "$(dirname "$out/$rel")"; cp "$t" "$out/$rel"; echo "added $rel"; n[added]=$((n[added] + 1)); continue
      fi
      if cmp -s "$b" "$t"; then n[unchanged]=$((n[unchanged] + 1)); continue; fi
      if cmp -s "$b" "$o"; then cp "$t" "$out/$rel"; echo "taken $rel"; n[taken]=$((n[taken] + 1)); continue; fi
      git merge-file -p -L ours -L base -L theirs "$o" "$b" "$t" > "$out/$rel"
      rc=$?
      if [ $rc -eq 0 ]; then
        echo "merged $rel"; n[merged]=$((n[merged] + 1))
      else
        echo "CONFLICT $rc $rel"; n[conflict]=$((n[conflict] + 1)); n[hunks]=$((n[hunks] + rc))
      fi
    done < <({ (cd "$base" && find . -name '*.java'); (cd "$theirs" && find . -name '*.java'); } | sed 's|^\./||' | sort -u)
    echo "SUMMARY unchanged ${n[unchanged]} taken ${n[taken]} merged ${n[merged]}" \
      "conflict ${n[conflict]} (hunks ${n[hunks]}) added ${n[added]} deleted ${n[deleted]}"
    ;;
  *)
    sed -n '2,12p' "$0"
    exit 2
    ;;
esac
