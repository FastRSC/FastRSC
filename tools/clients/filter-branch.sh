#!/usr/bin/env bash
# filter-branch.sh <upstream> <rev> <out-repo> <branch> <git-filter-repo path options...>: <rev>'s history, cut down by
# the path options, as <branch> of <out-repo>. Prints the branch's head.
#
# <upstream> is a clone or a URL, <rev> a branch, tag or full commit id in it. The path options are git-filter-repo's
# (--path, --invert-paths, ...): what a vendored client keeps of its upstream (tools/clients/pull, clients/README.md).
#
# Deterministic: a commit's id here depends only on that commit, its ancestors upstream and the path options, so
# running this again on a newer <rev> gives the commits it already gave the same ids, and a subtree pull of the new
# branch merges as a pull should. Commit messages are left as they are (--preserve-commit-hashes keeps upstream's ids
# in them, rather than mapping them to ids of this run). Env: TMPDIR, where the filtered clone is made and removed.
set -euo pipefail

[ $# -ge 5 ] || { echo "usage: $0 <upstream> <rev> <out-repo> <branch> <git-filter-repo path options...>" >&2; exit 2; }
src=$1
rev=$2
out=$3
branch=$4
shift 4
command -v git-filter-repo >/dev/null || { echo "git-filter-repo is not installed (https://github.com/newren/git-filter-repo)" >&2; exit 1; }
git -C "$out" rev-parse --git-dir >/dev/null

work=$(mktemp -d "${TMPDIR:-/tmp}/client-branch.XXXXXX")
trap 'rm -rf "$work"' EXIT
git init -q --bare "$work"
git -C "$work" fetch -q --no-tags "$src" "$rev"
git -C "$work" update-ref "refs/heads/$branch" FETCH_HEAD
upstream=$(git -C "$work" rev-parse FETCH_HEAD)

git -C "$work" filter-repo --quiet --force --refs "refs/heads/$branch" "$@" \
  --preserve-commit-hashes --replace-refs delete-no-add >/dev/null

git -C "$out" fetch -q --no-tags "$work" "+refs/heads/$branch:refs/heads/$branch"
head=$(git -C "$out" rev-parse "refs/heads/$branch")
echo "$branch: $head, from $upstream" >&2
echo "$head"
