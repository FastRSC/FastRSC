#!/bin/bash
# clone-recordings.sh <deploy key file> <branch> <directory> [<path>...]: a shallow clone of one branch of the private
# recordings repository, over SSH with the read-only deploy key alone: no agent, no other key, GitHub's host key pinned.
# The branch is a set's, enc/<set> (tools/replays/publish-recordings), a lab branch's source, src/<id>, a run's
# selection of recordings, sel/<id>, or a reference server's jar, ref/<id> (the last three tools/replays/gh-replays).
# With paths (directories of the tree), only the top-level files and those are fetched and checked out. The files stay
# encrypted: tools/replays/open-recordings decrypts them. RECORDINGS_SSH overrides the repository (default
# git@github.com:FastRSC/replay-recordings.git).
set -euo pipefail
key=$1 branch=$2 dir=$3
shift 3
[ -f "$key" ] || { echo "clone-recordings: no key file" >&2; exit 2; }
[[ $branch =~ ^(enc|src|sel|ref)/[a-z0-9][a-z0-9.-]*$ ]] || { echo "clone-recordings: no branch $branch" >&2; exit 2; }
known=$(mktemp)
trap 'rm -f "$known"' EXIT
# GitHub's SSH host key (api.github.com/meta, ssh_keys).
echo 'github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl' > "$known"
# The checkout after a filtered clone fetches the blobs it needs over the same connection settings.
export GIT_SSH_COMMAND="ssh -F /dev/null -i '$key' -o IdentitiesOnly=yes -o IdentityAgent=none -o BatchMode=yes \
-o StrictHostKeyChecking=yes -o UserKnownHostsFile='$known' -o HostKeyAlgorithms=ssh-ed25519"
url=${RECORDINGS_SSH:-git@github.com:FastRSC/replay-recordings.git}
if [ $# -eq 0 ]; then
  git -c core.hooksPath=/dev/null clone -q --depth 1 --single-branch --no-tags --branch "$branch" "$url" "$dir"
else
  git -c core.hooksPath=/dev/null clone -q --depth 1 --single-branch --no-tags --branch "$branch" \
    --filter=blob:none --sparse "$url" "$dir"
  git -c core.hooksPath=/dev/null -C "$dir" sparse-checkout set -- "$@"
fi
