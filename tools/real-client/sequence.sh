#!/usr/bin/env bash
# A whole real-client session (docs/real-client.md): run.sh's server, crowd and clients, then session.sh's steps in a
# fixed order, then the crowd released and the clients stopped.
#
#   sequence.sh small|crowd|cap fastrsc|reference <out dir> [port]
#
#   small  20 players: every everyday step (chat, appearance, combat, bank, shop, trade, teleports, logout and
#          login, the crowd's logouts)
#   crowd  200 players: the crowd forming round both clients, chat and capes in it, combat beside it; then a login,
#          an appearance change and a teleport that bring the whole crowd into view in one tick; the crowd's logouts
#   cap    300 players: the crowd forming round both clients past the view's 255, then standing still, so no player
#          leaves a view and more are in range than it holds; Actor teleporting out and back in; the crowd's logouts
set -uo pipefail
export DISPLAY=${DISPLAY:-:93}
here=$(cd "$(dirname "$0")" && pwd)
what=$1
kind=$2
out=$3
port=${4:-29320}
export SHOTS=$out/shots
s=$here/session.sh
players=$(case $what in small) echo 20 ;; crowd) echo 200 ;; cap) echo 300 ;; esac)

"$here/run.sh" "$kind" "$players" "$out" "$port" || exit 1
"$s" login
"$s" place
for i in $(seq 0 30); do
    "$s" shot "02-ramp-$i"
    grep -q 'all in' "$out/bench.log" && break
    sleep 7
done
sleep 3
"$s" shot 03-crowd
case $what in
    small)
        "$s" chat
        "$s" capes
        "$s" appearance
        "$s" bank
        "$s" combat
        "$s" shop "$out"
        "$s" trade
        "$s" capes-near
        "$s" watch-teleport
        "$s" actor-out
        "$s" logout Actor
        "$s" actor-login
        "$s" actor-teleport-in
        ;;
    crowd)
        "$s" chat
        "$s" capes
        "$s" combat
        "$s" actor-appearance
        "$s" restart "$out" actor
        kill "$(cat "$out/clients/actor/pid")"
        # Long enough for the server to log the player out and save it before the move.
        sleep 10
        "$s" relocate "$out" rcactor 240 444
        "$s" restart "$out" actor
        "$s" actor-teleport-in
        ;;
    cap)
        for i in 1 2 3; do
            sleep 10
            "$s" shot "03-crowd-$i"
        done
        touch "$out/still"
        for i in 1 2 3 4 5 6; do
            sleep 5
            "$s" shot "04-still-$i"
        done
        "$s" actor-out
        sleep 5
        "$s" actor-teleport-in
        ;;
esac
"$s" logouts "$out"
timeout 300 bash -c "while kill -0 \$(cat '$out/bench.pid') 2>/dev/null; do sleep 2; done"
"$s" shot 15-server-stopped
for role in watch actor; do
    kill "$(cat "$out/clients/$role/pid")" 2>/dev/null
done
