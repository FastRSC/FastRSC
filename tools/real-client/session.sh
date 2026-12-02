#!/usr/bin/env bash
# One real-client session's steps (docs/real-client.md), each its own command so a run can be resumed or one step
# repeated. Two rscplus clients, worlds "Watch" (rcwatch) and "Actor" (rcactor), are up on display $DISPLAY and placed;
# the crowd stands about (212, 441), Edgeville, as the load bench's idle mix puts it. Screenshots go to $SHOTS.
#
#   SHOTS=<dir> session.sh <step> [args]
#
# Steps, in a crowd run's order (run.sh starts the run; "shot 02-ramp-<n>" while the crowd logs in):
#   login                  both clients log in and close the welcome box, before the crowd does
#   place                  Watch to (216, 441), four tiles east of the crowd's tile; Actor to (214, 443)
#   shot <name>            Watch's window as <name>.png, both windows as <name>-both.png
#   chat                   both say a line
#   capes                  Actor puts on five capes in turn, then takes the last off, Watch shot after each
#   appearance             Watch's own appearance screen: new colours, accepted
#   actor-appearance       Actor's own appearance screen: a new colour, accepted
#   combat                 beside the store, a Man spawned two tiles east of Watch, attacked
#   bank                   Watch's bank (::quickbank): one item withdrawn
#   shop <out>             Watch at Edgeville's general store: talks to an assistant, buys a pot
#   trade                  Watch and Actor, beside the store, trade one item each
#   capes-near             Actor, beside Watch, puts on a plate body and a cape and takes them off
#   actor-out              Actor teleports itself to (240, 444), out of the crowd's view
#   logout Actor           ctrl+l: Watch sees Actor leave
#   actor-login            Actor logs in again, at (240, 444)
#   actor-teleport-in      Actor teleports to (222, 444), into the crowd's view at once
#   actor-restart <out>    Actor's client killed and started again (its log kept as stdout-<n>.log), logged in where
#                          it stands
#   logouts <out>          the bench released: the crowd logs out, then the server stops; Watch shot every 3 s
# Others:
#   actor-hop-in           Actor teleports one tile at a time from (240, 444) to (222, 444), as a walk would bring
#                          the crowd into view
#   restart <out> <role>   that client (watch or actor) killed, started again and logged in where it stands
#   hop-in <world> <from x> <to x> <y>
#                          that client teleports one tile at a time along the row
#   watch-teleport         Watch leaves for Varrock square and comes back into the crowd
#   logout <world>         ctrl+l
#   relocate <out> <user> <x> <y>
#                          an offline character moved in the run's database, so its next login is out of a crowd
set -euo pipefail
export DISPLAY=${DISPLAY:-:93}
here=$(cd "$(dirname "$0")" && pwd)
rsc=$here/rsc.sh
shots=${SHOTS:?SHOTS must name the screenshot directory}
mkdir -p "$shots"

shot() {
    "$rsc" shot Watch "$shots/$1.png"
    "$rsc" screen "$shots/$1-both.png"
}

# Moves the mouse off any open menu: the client closes a menu once the pointer leaves it.
clear_menu() {
    "$rsc" move Watch 500 330
}

# Inventory slot k's centre in game coordinates (the 235 inventory: five columns of 49x34 from (264, 36)).
slot() {
    echo $((264 + ($1 % 5) * 49 + 24)) $((36 + ($1 / 5) * 34 + 17))
}

step=$1
shift
case $step in
    login)
        "$rsc" place Watch 0 0
        "$rsc" place Actor 1100 0
        sleep 1
        "$rsc" login Watch rcwatch password1
        "$rsc" login Actor rcactor password1
        sleep 8
        shot 01-login
        "$rsc" click Watch 256 240
        "$rsc" click Actor 256 240
        ;;
    place)
        "$rsc" say Watch '::tele 216 441'
        "$rsc" say Actor '::tele 214 443'
        sleep 3
        ;;
    shot)
        shot "$1"
        ;;
    chat)
        "$rsc" say Watch 'watch: chat in a crowd'
        "$rsc" say Actor 'actor: chat in a crowd'
        sleep 1.5
        shot 04-chat
        ;;
    capes)
        for id in 183 209 229 511 512; do
            "$rsc" say Actor "::item $id"
            sleep 0.8
        done
        # The inventory opens while the pointer is on its icon, and stays open while it is on the panel.
        "$rsc" move Actor 495 19
        sleep 0.6
        "$rsc" shot Actor "$shots/05-actor-inventory.png"
        # The guest's own items fill slots 0 to 8; the capes follow.
        for k in 9 10 11 12 13; do
            "$rsc" click Actor $(slot $k)
            sleep 2
            shot "05-cape-$k"
        done
        "$rsc" click Actor $(slot 13)
        sleep 2
        shot 05-cape-off
        ;;
    actor-out)
        "$rsc" say Actor '::tele 240 444'
        sleep 3
        "$rsc" shot Actor "$shots/12a-actor-out.png"
        shot 12a-actor-out
        ;;
    actor-login)
        "$rsc" login Actor rcactor password1
        sleep 8
        "$rsc" shot Actor "$shots/12b-actor-login.png"
        "$rsc" click Actor 256 240
        ;;
    actor-teleport-in)
        "$rsc" say Actor '::tele 222 444'
        sleep 4
        "$rsc" shot Actor "$shots/12c-actor-teleported-in.png"
        shot 12c-teleported-in
        ;;
    actor-restart)
        "$0" restart "$1" actor
        ;;
    restart)
        # <out> <watch|actor>: the client killed and started again, its log kept as stdout-<n>.log, logged in where its
        # player stands.
        out=$1
        role=$2
        world=$(tr '[:lower:]' '[:upper:]' <<< "${role:0:1}")${role:1}
        kill "$(cat "$out/clients/$role/pid")" || true
        sleep 2
        n=1
        while [ -e "$out/clients/$role/stdout-$n.log" ]; do n=$((n + 1)); done
        mv "$out/clients/$role/stdout.log" "$out/clients/$role/stdout-$n.log"
        nohup "$here/client.sh" "$out/clients/$role" > /dev/null 2>&1 &
        echo $! > "$out/clients/$role/pid"
        timeout 300 bash -c "until grep -q 'Started applet' '$out/clients/$role/stdout.log' 2>/dev/null; do sleep 1; done"
        sleep 3
        if [ "$role" = watch ]; then "$rsc" place Watch 0 0; else "$rsc" place Actor 1100 0; fi
        sleep 0.5
        "$rsc" login "$world" "rc$role" password1
        sleep 8
        "$rsc" shot "$world" "$shots/12d-$role-login-$n.png"
        "$rsc" click "$world" 256 240
        ;;
    actor-hop-in)
        "$0" hop-in Actor 239 222 444
        ;;
    hop-in)
        # <world> <from x> <to x> <y>: one tile at a time, as a walk would bring the crowd into view.
        for x in $(seq "$2" -1 "$3"); do
            "$rsc" say "$1" "::tele $x $4"
            sleep 1.5
        done
        sleep 2
        "$rsc" shot "$1" "$shots/12e-$1-hopped-in.png"
        shot "12e-$1-hopped-in"
        ;;
    capes-near)
        "$rsc" say Actor '::item 196'
        "$rsc" say Actor '::item 183'
        sleep 3
        shot 05n-before
        "$rsc" move Actor 495 19
        sleep 0.6
        "$rsc" shot Actor "$shots/05n-actor-inventory.png"
        # The guest's nine items and the capes step's five (the trade swapped a lobster for a lobster), then these two.
        last=15
        i=1
        for k in $((last - 1)) $last $((last - 1)) $last; do
            "$rsc" click Actor $(slot $k)
            sleep 2
            shot "05n-$i"
            i=$((i + 1))
        done
        ;;
    appearance)
        "$rsc" say Watch '::appearance rcwatch'
        sleep 2
        shot 06a-appearance-screen
        for i in 1 2 3; do
            "$rsc" click Watch 350 219
            sleep 0.3
        done
        "$rsc" click Watch 350 269
        "$rsc" click Watch 350 169
        sleep 0.5
        shot 06b-appearance-chosen
        "$rsc" click Watch 256 316
        sleep 2
        shot 06c-appearance-accepted
        ;;
    watch-teleport)
        "$rsc" say Watch '::tele 132 507'
        sleep 3
        shot 07a-away
        "$rsc" say Watch '::tele 216 441'
        sleep 1
        shot 07b-back
        sleep 3
        shot 07c-back-settled
        "$rsc" click Watch 180 120 3
        sleep 0.7
        shot 07d-menu
        clear_menu
        ;;
    actor-appearance)
        "$rsc" say Actor '::appearance rcactor'
        sleep 2
        "$rsc" shot Actor "$shots/06d-actor-appearance-screen.png"
        "$rsc" click Actor 350 219
        sleep 0.3
        "$rsc" click Actor 256 316
        sleep 3
        "$rsc" shot Actor "$shots/06e-actor-appearance-accepted.png"
        shot 06e-actor-appearance-accepted
        ;;
    combat)
        # Beside the store, away from the crowd, so the right-click menu holds only the Man's options.
        "$rsc" say Watch '::tele 224 444'
        sleep 3
        "$rsc" say Watch '::cnpc 11 0 226 444'
        sleep 2
        "$rsc" click Watch 340 140 3
        sleep 0.7
        shot 08a-menu
        "$rsc" click Watch 300 155
        sleep 3
        shot 08b-fight
        sleep 5
        shot 08c-fight
        ;;
    bank)
        # The 235 client draws no bank for some seconds after a fight, and a click meant for it walks away and closes
        # it: sequence.sh banks before fighting.
        "$rsc" say Watch '::quickbank'
        sleep 2
        shot 09a-bank
        "$rsc" click Watch 78 48
        sleep 0.8
        "$rsc" click Watch 285 246
        sleep 1.2
        shot 09b-withdrawn
        "$rsc" click Watch 417 8
        sleep 1
        ;;
    shop)
        # <out>: the run's directory, whose Watch log shows when the assistant spoke.
        log=$1/clients/watch/stdout.log
        "$rsc" say Watch '::tele 224 441'
        sleep 4
        found=""
        for attempt in $(seq 1 10); do
            clear_menu
            sleep 0.3
            "$rsc" shot Watch "$shots/.find.png"
            # The assistants' aprons are (234, 234, 234), a colour nothing else in the shop has.
            read -r x y n < <(python3 -I "$here/find.py" "$shots/.find.png" 60 40 460 200 234,234,234 3) || true
            [ -n "${x:-}" ] || { sleep 1; continue; }
            spoke=$(grep -c 'Can I help you at all' "$log" || true)
            "$rsc" click Watch "$x" "$y" 3
            sleep 0.4
            # "Talk-to" is the menu's first option, 15 pixels under the click.
            "$rsc" click Watch $((x + 10)) $((y + 15))
            sleep 5
            if [ "$(grep -c 'Can I help you at all' "$log" || true)" -gt "$spoke" ]; then
                found=1
                break
            fi
        done
        [ -n "$found" ] || { echo "no shop assistant answered" >&2; exit 1; }
        shot 10a-dialogue
        "$rsc" click Watch 60 7
        sleep 4
        shot 10b-shop
        "$rsc" click Watch 82 87
        sleep 0.8
        "$rsc" click Watch 375 254
        sleep 1.2
        shot 10c-bought
        "$rsc" click Watch 417 49
        sleep 1
        ;;
    trade)
        "$rsc" say Watch '::tele 224 444'
        "$rsc" say Actor '::tele 222 444'
        sleep 4
        "$rsc" click Watch 159 118 3
        sleep 0.7
        shot 11a-menu
        "$rsc" click Watch 120 163
        sleep 1.5
        "$rsc" click Actor 351 118 3
        sleep 0.7
        "$rsc" shot Actor "$shots/11b-actor-menu.png"
        "$rsc" click Actor 315 163
        sleep 2
        shot 11c-window
        "$rsc" click Watch 260 83
        "$rsc" click Actor 260 83
        sleep 1.5
        shot 11d-offers
        "$rsc" click Watch 272 284
        "$rsc" click Actor 272 284
        sleep 2
        shot 11e-confirm
        "$rsc" click Watch 139 284
        "$rsc" click Actor 139 284
        sleep 2
        shot 11f-done
        ;;
    relocate)
        # <out> <user> <x> <y>: an offline character moved in the run's database (Relocate.java).
        out=$1
        if [ -e "$out/authentic.properties" ]; then
            url=$(sed -n 's/^database.url = //p' "$out/authentic.properties")
        else
            port=$(sed -n 's/^\s*db_host:\s*127.0.0.1:\([0-9]*\).*/\1/p' "$out/refroot/connections.conf")
            db=$(sed -n 's/^\s*db_name:\s*\(\S*\).*/\1/p' "$out/refroot/uranium.conf")
            url="jdbc:mysql://127.0.0.1:$port/$db?user=root&useSSL=false"
        fi
        "${JAVA27:-$HOME/.asdf/installs/java/temurin-27.0.1+0/bin/java}" -cp "$here/../../load/build/libs/fastrsc-load.jar" \
            "$here/Relocate.java" "$url" "$2" "$3" "$4"
        ;;
    logout)
        "$rsc" logout "$1"
        sleep 3
        shot "13-logout-$1"
        ;;
    logouts)
        touch "$1/release"
        for i in $(seq -w 1 12); do
            sleep 3
            shot "14-logouts-$i"
        done
        ;;
    *)
        echo "unknown step $step" >&2
        exit 2
        ;;
esac
