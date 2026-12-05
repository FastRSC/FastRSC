#!/usr/bin/env bash
# What one real-client run's clients received and logged (docs/real-client.md §1.4): RealClient over every recording
# under <out dir>/clients, then client-log.py over every client's log. Writes <out dir>/analysis.txt and prints it.
#
#   analyse.sh <out dir>
#
# RealClient runs from :authentic-replays' classes (./gradlew :authentic-replays:classes).
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
out=$1
java=${JAVA:-$HOME/.asdf/installs/java/temurin-27.0.1+0/bin/java}
recordings=()
while IFS= read -r -d '' f; do
    recordings+=("$(dirname "$f")")
done < <(find "$out/clients" -path '*/replay/*' -name 'in.bin*' -print0 | sort -z)
{
    env -u JAVA_TOOL_OPTIONS nice -n 10 "$java" -Xmx512m -cp "$repo/tools/authentic-replays/build/classes/java/main" \
        fastrsc.tools.authentic.RealClient "${recordings[@]}"
    python3 -I "$here/client-log.py" "$out"/clients/*/stdout*.log
} 2>&1 | tee "$out/analysis.txt"
