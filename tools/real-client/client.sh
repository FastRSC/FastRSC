#!/usr/bin/env bash
# rscplus from a run directory setup-client.sh made, on an X display, with Java 8 (docs/real-client.md).
#
#   DISPLAY=:93 client.sh <run dir>
#
# Its stdout and stderr go to <run dir>/stdout.log; rscplus's own log is <run dir>/logs, its recordings
# <run dir>/replay.
set -euo pipefail

run=$(cd "$1" && pwd)
java=${JAVA8:-$HOME/.asdf/installs/java/adoptopenjdk-8.0.492+9/bin/java}
cd "$run"
exec env -u JAVA_TOOL_OPTIONS nice -n 10 "$java" -Xmx512m -jar "$run/rscplus.jar" >> "$run/stdout.log" 2>&1
