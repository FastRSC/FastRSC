#!/bin/bash
# clone-recordings.sh <deploy key file> <set> <directory>: a shallow clone of one set's branch of the private recordings
# repository (tools/replays/publish-recordings), over SSH with the read-only deploy key alone: no agent, no other key,
# GitHub's host key pinned. RECORDINGS_SSH overrides the repository (default git@github.com:FastRSC/replay-recordings.git).
set -euo pipefail
key=$1 set=$2 dir=$3
[ -f "$key" ] || { echo "clone-recordings: no key file" >&2; exit 2; }
known=$(mktemp)
trap 'rm -f "$known"' EXIT
# GitHub's SSH host key (api.github.com/meta, ssh_keys).
echo 'github.com ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl' > "$known"
GIT_SSH_COMMAND="ssh -F /dev/null -i '$key' -o IdentitiesOnly=yes -o IdentityAgent=none -o BatchMode=yes \
-o StrictHostKeyChecking=yes -o UserKnownHostsFile='$known' -o HostKeyAlgorithms=ssh-ed25519" \
  git -c core.hooksPath=/dev/null clone -q --depth 1 --single-branch --no-tags --branch "$set" \
  "${RECORDINGS_SSH:-git@github.com:FastRSC/replay-recordings.git}" "$dir"
