#!/bin/bash
# All gestures are generated inside a dedicated virtual display.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    export NUOMI_TEST_FB="$(mktemp -d)"
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)"
export NO_AT_BRIDGE=1
save="$XDG_DATA_HOME/nuomi/pet.txt"
echo "Test profile $XDG_DATA_HOME"
start_pet(){
    "${BINARY:-target/debug/nuomi}" &
    pid=$!
    win=$(timeout 5 xdotool search --sync --onlyvisible --pid "$pid" | head -1)
    sleep 0.45
    xdotool windowfocus "$win" getwindowgeometry "$win"
}
tap(){
    xdotool mousemove --window "$win" "$1" "$2" click "${3:-1}"
    sleep 0.15
}
key(){
    xdotool key "$1"
    sleep 0.12
}
check(){
    grep -qx "$1" "$save" || { echo "Expected $1"; cat "$save"; exit 1; }
    echo "OK $1"
}
size(){
    xdotool getwindowgeometry --shell "$win" | grep -qx "WIDTH=$1"
}
snap(){
    if [ -n "${SNAPSHOTS:-}" ];then
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
stop_pet(){
    key ctrl+q
    wait "$pid"
}
xsetroot -solid '#85a2b4'
start_pet
check folded=true
size 248
snap idle
# The corners are never interactive, including while hovering.
for pt in "3 137" "118 8" "245 235"; do
    xdotool mousemove --window "$win" $pt
    test "$(xdotool getmouselocation --shell | grep WINDOW)" != "WINDOW=$win"
done
tap 124 136
check xp=1
snap pet
xdotool mousemove --window "$win" 124 150 mousedown 1
sleep 0.15
xdotool mousemove_relative -- -180 -100
sleep 0.32
snap held
xdotool mouseup 1
sleep 0.4
check x=936
check y=764
key s
check sleeping=true
sleep 0.92
snap sleep
size 248
key s
check sleeping=false
size 248
sleep 0.68
xdotool mousemove --window "$win" 124 150 click --repeat 2 --delay 125 1
sleep 0.25
size 248
snap leap
key Escape
size 248
key f
check food=100
key F2
check hat=2
check coins=15
key 7
check focus=25
key 7
grep -E '^paused=[1-9]' "$save"
key x
if grep -q '^focus=' "$save"; then exit 1; fi
key minus
size 198
key equal
size 248
key 4
snap hunt
key Escape
key 2
size 404
snap memory
key Escape
size 248
key 3
snap fishing
for i in {1..10}; do xdotool key space; sleep 0.72; done
check daily1=1
size 248
key 1
snap catch
key Escape
size 248
key b
check trip=0
stop_pet
# Old profiles might have saved a visible panel.
sed -i 's/folded=true/folded=false/' "$save"
start_pet
size 248
check folded=true
check hat=2
check trip=0
check x=936
check daily1=1
stop_pet
echo PASS
