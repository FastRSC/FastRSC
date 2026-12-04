#!/bin/bash
# replays-needed.sh <base> <head>: which replay tier the change from <base> to <head> needs (docs/replay-checks.md §3).
# Prints the tier on the first line, none, quick or full, then each changed path that decided it with its tier.
# Compares against the merge base, so commits that reached <base> since the branch left it count for nothing.
#
#   none   nothing that goes into the replayed jar or the harness: web, the frontend, the launcher, docs, deploy confs,
#          the tools, the load generator, the game clients, rsc-map-renderer (web's alone), tests and test fixtures of
#          any module, the GitHub workflows
#   quick  the backbone (the store, social, the deployment), the harness, and the module list (settings.gradle.kts):
#          tools/replays/quick-tier.list
#   full   the engine, the protocol, the world and the content (server, world, content-api, content), and the build
#          (a dependency or compiler flag changes every class): every corpus of the verify list
#
# A path that matches no rule is full: a new module is replayed until a rule names it. A full or quick change whose
# replayed jar holds the same classes as the base's needs none (same-classes.sh).
# replays-needed.sh --path <path> prints one path's tier.
set -euo pipefail

tier() {
  case $1 in
    */src/test/*|*/src/testFixtures/*|*/src/jmh/*|*/src/it/*) echo none ;;
    docs/*|*.md|web/*|launcher/*|deploy/*|tools/*|load/*|spikes/*|content-spike/*|logs/*|.claude/*|clients/*|rsc-map-renderer/*|NOTICE) echo none ;;
    gradle/long-test-classes.txt|.pool-gradle.properties|.pool-ship|.gitignore|CLAUDE.md|.tool-versions|.github/*) echo none ;;
    backbone/*|harness/*|settings.gradle.kts) echo quick ;;
    server/*|world/*|content-api/*|content/*) echo full ;;
    build.gradle.kts|gradle.properties|gradle/*|buildSrc/*|gradlew|gradlew.bat) echo full ;;
    *) echo full ;;
  esac
}

if [ "${1:-}" = --path ] && [ $# -eq 2 ]; then
  tier "$2"
  exit 0
fi
[ $# -eq 2 ] || { echo "usage: $0 <base> <head> | --path <path>" >&2; exit 2; }
base=$(git merge-base "$1" "$2")

rank() { case $1 in none) echo 0 ;; quick) echo 1 ;; full) echo 2 ;; esac; }

worst=none
lines=()
while IFS= read -r p; do
  [ -n "$p" ] || continue
  t=$(tier "$p")
  lines+=("$t $p")
  [ "$(rank "$t")" -gt "$(rank "$worst")" ] && worst=$t
done < <(git diff --name-only "$base" "$2")
echo "$worst"
for l in "${lines[@]}"; do
  [ "${l%% *}" = "$worst" ] && [ "$worst" != none ] && echo "  $l"
done
exit 0
