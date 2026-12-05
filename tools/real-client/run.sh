#!/usr/bin/env bash
# One real-client run's servers and clients (docs/real-client.md): the load bench boots one Uranium world, fastrsc's or
# the reference's, with <players> idle clients crowding Edgeville and the two guest accounts the rscplus clients log in
# as. The two clients start on $DISPLAY, side by side, before it. The bench holds the crowd until <out>/release exists, then
# logs its clients out and stops the server; once <out>/still exists, the crowd stands where it is.
#
#   run.sh fastrsc|reference <players> <out dir> [port]
#
# Runs from the worktree that built server/build/libs/fastrsc-server.jar and load/build/libs/fastrsc-load.jar. Step the
# session with session.sh; end it with "touch <out>/release".
set -euo pipefail
export DISPLAY=${DISPLAY:-:93}
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$here/../.." && pwd)
kind=$1
players=$2
out=$3
port=${4:-29320}
java=${JAVA27:-$HOME/.asdf/installs/java/temurin-27.0.1+0/bin/java}
. "$here/../lab-env.sh"
[ -n "${DATA_ROOT:-}" ] || need_var FASTRSC_DATA
[ -n "${REF_JAR:-}" ] || need_var FASTRSC_CORPUS
root=${DATA_ROOT:-$FASTRSC_DATA/data-roots/ecd3a7f13cdd2e84}
ref=${REF_JAR:-$FASTRSC_CORPUS/jars/b62470c93.jar}

if ss -ltn | grep -q ":$port "; then
    echo "port $port is taken: the bench would give the world another and the clients would miss it" >&2
    exit 1
fi
mkdir -p "$out"
args=(bench --jar "$tree/server/build/libs/fastrsc-server.jar" --data-root "$root" --out "$out" --players "$players" --rate 5
    --mix idle=100 --crowding 8 --windows 0 --settle 0 --server-heap 1536m --pg-shared-buffers 256MB
    --memory-limit 33000000000 --port "$port" --guests rcwatch,rcactor --hold-file "$out/release" --still-file "$out/still")
if [ "$kind" = reference ]; then
    args+=(--kind reference --ref-jar "$ref" --db-memory 512M)
fi
# A live boot refuses the data root's committed pair, so the bench assembles its world's root with the pair beside it,
# <out>/root-pair, unless it has one already: made here, the clients are built with it.
if [ ! -e "$out/root-pair/client.pem" ]; then
    mkdir -p "$out/root-pair"
    "$java" -cp "$tree/server/build/libs/fastrsc-server.jar" fastrsc.server.login.RsaKeyTool generate "$out/root-pair" > /dev/null
fi
# The clients start first and wait at their login screens, so they log in during the bench's idle window, before the
# crowd does: a 235 client logging in among some 150 players or more is sent, by the reference, a player update its
# 5,000-byte buffer cannot hold (docs/real-client.md §5.1).
for role in watch actor; do
    world=$(tr '[:lower:]' '[:upper:]' <<< "${role:0:1}")${role:1}
    "$here/setup-client.sh" "$out/clients/$role" "$port" "$world" "$out/root-pair" > /dev/null
    nohup "$here/client.sh" "$out/clients/$role" > /dev/null 2>&1 &
    echo $! > "$out/clients/$role/pid"
done
# rscplus centres its window once the game applet has started; only then does a move stick.
timeout 300 bash -c "until grep -q 'Started applet' '$out/clients/watch/stdout.log' && grep -q 'Started applet' '$out/clients/actor/stdout.log'; do sleep 1; done"
sleep 3
"$here/rsc.sh" place Watch 0 0
"$here/rsc.sh" place Actor 1100 0

# The box's shared memory cgroup: the server JVM and its database start only once the cgroup is under 20 GiB.
until [ "$(cat /sys/fs/cgroup/memory.current)" -lt 21474836480 ]; do
    sleep 30
done
nohup nice -n 10 "$java" -Xmx768m -jar "$tree/load/build/libs/fastrsc-load.jar" "${args[@]}" > "$out/bench.log" 2>&1 &
echo $! > "$out/bench.pid"
until grep -q 'servers up' "$out/bench.log"; do
    kill -0 "$(cat "$out/bench.pid")" 2>/dev/null || { echo "the bench stopped before its servers came up: $out/bench.log" >&2; exit 1; }
    sleep 1
done
grep 'servers up' "$out/bench.log"
