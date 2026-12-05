#!/bin/bash
# reverify-needed.sh <verified> <branch> <main>: whether a branch whose replays passed on top of main at <verified>
# needs them again now that main is at <main> (docs/replay-checks.md §4). Prints none, or the tier replays-needed.sh
# gives the files both sides changed, with those files.
#
# None when the branch merges into <main> without a conflict and no file the branch changes is one main changed since
# <verified>: the branch's replays covered its own change, main's batch gate covers main's, and neither touched the
# other's files. A conflict, or a shared file, is decided by the shared files' tier.
set -euo pipefail
[ $# -eq 3 ] || { echo "usage: $0 <verified> <branch> <main>" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
if ! git merge-tree --write-tree "$3" "$2" > /dev/null 2>&1; then
  echo "full"
  echo "  the branch does not merge into $3 without a conflict"
  exit 0
fi
mine=$(git diff --name-only "$(git merge-base "$1" "$2")" "$2" | sort)
theirs=$(git diff --name-only "$1" "$3" | sort)
shared=$(comm -12 <(echo "$mine") <(echo "$theirs"))
if [ -z "$shared" ]; then
  echo "none"
  exit 0
fi
worst=none
while IFS= read -r p; do
  t=$("$here/replays-needed.sh" --path "$p")
  case $worst/$t in none/*|quick/full) worst=$t ;; esac
done <<< "$shared"
echo "$worst"
sed 's/^/  /' <<< "$shared"
