#!/usr/bin/env bash
# openrsc-client-branch.sh <upstream> <rev> <out-repo> [<branch>]: OpenRSC's client alone, as a branch of <out-repo>.
#
# <upstream> is a clone of OpenRSC (a path, or https://gitlab.com/openrsc/openrsc.git) and <rev> a branch, tag or full
# commit id in it. The branch (default openrsc-client) is <rev>'s history cut down to the paths the client's builds
# read: Client_Base (the shared client, its cache and its ant build), PC_Client (the desktop launcher and its lib/),
# Android_Client, and the licence. The server and the rest are left out, with every commit that touched only them.
# clients/openrsc is a subtree of this branch; tools/clients/pull runs this first.
#
# Deterministic (filter-branch.sh): run again on a newer <rev>, the commits it gave before keep their ids.
set -euo pipefail

[ $# -ge 3 ] && [ $# -le 4 ] || { echo "usage: $0 <upstream> <rev> <out-repo> [<branch>]" >&2; exit 2; }
exec "$(dirname "$0")/filter-branch.sh" "$1" "$2" "$3" "${4:-openrsc-client}" \
  --path Client_Base/ --path PC_Client/ --path Android_Client/ --path LICENSE
