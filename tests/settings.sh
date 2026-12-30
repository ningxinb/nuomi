#!/bin/bash
# Run only on a temporary X server and profile.
set -eu
if [[ ${1:-} != --virtual ]]; then
    export NUOMI_TEST_FB=$(mktemp -d)
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME=$(mktemp -d)
export GDK_SCALE=1 NO_AT_BRIDGE=1
profile="$XDG_DATA_HOME/nuomi/pet.txt"
start(){
    "${BINARY:-target/debug/nuomi}" &
    pid=$!
    pet=$(timeout 6 xdotool search --sync --onlyvisible --name '^糯米 · 桌面宠物$' | head -1)
    xsetroot -solid '#a7cac5'
    sleep .4
}
open(){
    xdotool windowfocus "$pet" key ctrl+comma
    win=$(timeout 5 xdotool search --sync --onlyvisible --name '^糯米 · 外观设置$' | head -1)
    xdotool windowfocus "$win"
    sleep .25
}
click(){
    xdotool mousemove --window "$win" "$1" "$2" click 1
    sleep .18
}
snap(){
    if [[ -n ${SNAPSHOTS:-} ]]; then
        xdotool mousemove 20 20
        sleep .2
        xdotool getwindowgeometry "$win"
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
stop(){
    xdotool windowfocus "$pet" key ctrl+q
    wait "$pid"
}
start
open
snap settings
click 317 259
click 102 352
snap blue
grep -qx 'breed=0' "$profile"
click 317 430
grep -qx 'breed=3' "$profile"
grep -qx 'coat=1' "$profile"
stop
start
open
snap restored
click 310 28
xdotool key Escape
sleep .3
grep -qx 'breed=3' "$profile"
grep -qx 'coat=1' "$profile"
open
click 310 28
click 317 430
grep -qx 'breed=0' "$profile"
grep -qx 'coat=0' "$profile"
stop
echo 'PASS settings, preview, save, restart, cancel, reset'
