#!/usr/bin/env bash
# Drives rscplus windows on an X display with xdotool (docs/real-client.md). Every window is found by its title,
# "RSCPlus (<world name>)" or, logged in, "RSCPlus (<world name>; <user>; ...)", so each client's world is named for its role.
#
#   rsc.sh place <world> <x> <y>         move the window's top-left to (x, y) on the screen
#   rsc.sh login <world> <user> <pass>   type the credentials into the login screen and submit
#   rsc.sh say <world> <text>            type a chat line or ::command and press Enter
#   rsc.sh click <world> <x> <y> [1|3]   click at game coordinates (the 512x346 canvas, before rscplus's scaling)
#   rsc.sh move <world> <x> <y>          move the pointer there without clicking
#   rsc.sh key <world> <keysym>...       press keys in the window
#   rsc.sh logout <world>                rscplus's logout key, ctrl+l (which also ends its recording)
#   rsc.sh shot <world> <file.png>       screenshot the window
#   rsc.sh screen <file.png>             screenshot the whole display
#
# Game coordinates are scaled by RSC_SCALE (2, rscplus's default window scaling); the canvas starts at the window's
# origin.
set -euo pipefail
export DISPLAY=${DISPLAY:-:93}
scale=${RSC_SCALE:-2}

win() {
    local id
    id=$(xdotool search --onlyvisible --name "^RSCPlus \\($1[;)]" | tail -1)
    [ -n "$id" ] || { echo "no window for world $1" >&2; exit 1; }
    echo "$id"
}

focus() {
    # A click gives the canvas the keyboard. (54, 336) is the "All messages" tab, already the one shown, so the click
    # does nothing in the game.
    local X Y WIDTH HEIGHT SCREEN WINDOW
    eval "$(xdotool getwindowgeometry --shell "$1")"
    xdotool mousemove --sync $((X + 54 * scale)) $((Y + 336 * scale)) click 1
}

cmd=$1
shift
case $cmd in
    place)
        xdotool windowmove "$(win "$1")" "$2" "$3"
        ;;
    login)
        id=$(win "$1")
        eval "$(xdotool getwindowgeometry --shell "$id")"
        # The username box, then the password box, of the 235 login screen; after a logout both still hold the last
        # login's text. The client takes queued keys slower than xdotool sends them, and a click moves the focus at once,
        # so each box gets time to take its keys before the next click.
        xdotool mousemove --sync $((X + 140 * scale)) $((Y + 258 * scale)) click 1
        xdotool key --repeat 20 --delay 20 BackSpace
        xdotool type --delay 60 "$2"
        sleep 1
        xdotool mousemove --sync $((X + 190 * scale)) $((Y + 304 * scale)) click 1
        xdotool key --repeat 20 --delay 20 BackSpace
        xdotool type --delay 60 "$3"
        sleep 1
        xdotool key Return
        ;;
    say)
        id=$(win "$1")
        focus "$id"
        # The keyboard goes to the window under the pointer (no window manager); give the canvas a moment to take it,
        # and clear whatever a stray keystroke left on the input line.
        sleep 0.3
        xdotool key --repeat 40 --delay 5 BackSpace
        xdotool type --delay 40 "$2"
        xdotool key Return
        ;;
    click)
        id=$(win "$1")
        eval "$(xdotool getwindowgeometry --shell "$id")"
        xdotool mousemove --sync $((X + $2 * scale)) $((Y + $3 * scale)) click "${4:-1}"
        ;;
    move)
        id=$(win "$1")
        eval "$(xdotool getwindowgeometry --shell "$id")"
        xdotool mousemove --sync $((X + $2 * scale)) $((Y + $3 * scale))
        ;;
    key)
        id=$(win "$1")
        shift
        focus "$id"
        xdotool key "$@"
        ;;
    logout)
        id=$(win "$1")
        focus "$id"
        xdotool key ctrl+l
        ;;
    shot)
        timeout 15 import -window "$(win "$1")" "$2"
        ;;
    screen)
        timeout 15 import -window root "$1"
        ;;
    *)
        echo "unknown command $cmd" >&2
        exit 2
        ;;
esac
