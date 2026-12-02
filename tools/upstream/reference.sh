#!/bin/bash
# The reference's side of an upstream bump (docs/upstream-tracking.md §3.2). Run it inside a clone of fastrsc-reference
# that has upstream's commits fetched, never in the user's checkout.
#
#   reference.sh rebase <A> <B> <branch>          rerere learns every merge in A..branch, then the branch is rebased onto B
#                                                 with its merges kept; stops at the first conflict rerere cannot resolve
#   reference.sh continue                         after resolving a stop and `git add`: commit it and go on
#   reference.sh interdiff <A> <old> <B> <new>    the files whose patch lines differ between A..old and B..new
#   reference.sh lint <A> <B>                     upstream's added lines that read a clock or a generator, start a thread or
#                                                 iterate a concurrent set: each needs now() or a keyed stream in lockstep
set -u

train() {
  git config rerere.enabled true
  local start
  start=$(git symbolic-ref -q --short HEAD || git rev-parse HEAD)
  git rev-list --parents "$1" | while read -r m p1 rest; do
    [ -z "$rest" ] && continue
    git checkout -q "$p1^0" || exit 1
    # shellcheck disable=SC2086
    if ! git merge --no-gpg-sign -q $rest >/dev/null 2>&1 && [ -n "$(git ls-files -u)" ]; then
      git rerere >/dev/null
      git checkout -q "$m" -- .
      git rerere >/dev/null
      echo "learned $(git rev-parse --short "$m")"
    fi
    git reset -q --hard
  done
  git checkout -q "$start"
}

step() {
  local dir
  dir=$(git rev-parse --git-path rebase-merge)
  while [ -d "$dir" ]; do
    if [ -n "$(git diff --name-only --diff-filter=U)" ]; then
      echo "STOPPED at $(cat "$dir/stopped-sha" 2>/dev/null || echo 'a merge'); unresolved:"
      git diff --name-only --diff-filter=U | sed 's/^/  /'
      exit 1
    fi
    if ! git diff --cached --quiet || [ -f "$(git rev-parse --git-path MERGE_HEAD)" ]; then
      git -c core.editor=true commit --no-edit -q --allow-empty
    fi
    GIT_EDITOR=true git -c rerere.enabled=true -c rerere.autoUpdate=true rebase --continue >/dev/null 2>&1
  done
  echo "DONE $(git rev-parse --short HEAD)"
}

patchlines() {
  git diff "$1" "$2" -- "$3" | grep '^[-+]' | grep -v '^+++ \|^--- '
}

case "${1:-}" in
  rebase)
    a=$2; b=$3; branch=$4
    train "$a..$branch"
    git checkout -q "$branch"
    GIT_EDITOR=true git -c rerere.enabled=true -c rerere.autoUpdate=true rebase --rebase-merges --onto "$b" "$a" \
      >/dev/null 2>&1
    step
    ;;
  continue)
    step
    ;;
  interdiff)
    a=$2; old=$3; b=$4; new=$5
    { git diff --name-only "$a" "$old"; git diff --name-only "$b" "$new"; } | sort -u | while read -r f; do
      if ! diff -q <(patchlines "$a" "$old" "$f") <(patchlines "$b" "$new" "$f") >/dev/null; then
        echo "$f"
      fi
    done
    ;;
  lint)
    git diff "$2" "$3" -- server/src server/plugins | grep -nE \
      '^\+.*(currentTimeMillis|nanoTime|new Random|Math\.random|ThreadLocalRandom|new Thread\b|Executors\.|UUID\.randomUUID|ConcurrentHashMap|parallelStream)'
    ;;
  *)
    sed -n '2,13p' "$0"
    exit 2
    ;;
esac
