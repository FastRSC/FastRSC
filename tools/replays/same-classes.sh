#!/bin/bash
# same-classes.sh <jar> <jar>: exit 0 when the two fat jars hold the same entries with the same contents (CRC-32 and
# size per entry; the entries' times are left out), else 1 with the entries that differ. Builds of one commit are
# byte-identical (docs/coverage.md, "One build, read by every report"), so a change whose jar matches its base's
# replays as the base did.
set -uo pipefail
[ $# -eq 2 ] || { echo "usage: $0 <jar> <jar>" >&2; exit 2; }
list() { unzip -v "$1" | awk 'NF >= 8 && $7 ~ /^[0-9a-f]{8}$/ {print $8, $7, $1}' | sort; }
d=$(diff <(list "$1") <(list "$2"))
[ -z "$d" ] && { echo "same classes"; exit 0; }
echo "$d" | grep '^[<>]' | awk '{print $2}' | sort -u | head -50
exit 1
