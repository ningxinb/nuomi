#!/bin/bash
# Exercise the visible clock in a private X11 desktop and disposable profile.
set -eu
if [[ ${1:-} != --virtual ]]; then
    export NUOMI_TEST_FB=$(mktemp -d)
    trap 'rm -rf -- "$NUOMI_TEST_FB"' EXIT
    xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
    exit
fi
export XDG_DATA_HOME="$NUOMI_TEST_FB/profile" GDK_SCALE=1 NO_AT_BRIDGE=1 XDG_SESSION_TYPE=x11
unset DBUS_SESSION_BUS_ADDRESS
dir="$XDG_DATA_HOME/nuomi"
mkdir -p "$dir"
save="$dir/pet.txt"
printf 'nuomi-v1\nwalk=false\n' >"$save"
xsetroot -solid '#a7cac5'
snapshot(){
    if [[ -n ${SNAPSHOTS:-} ]];then
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
launch(){
    "${BINARY:-target/release/nuomi}" &
    pid=$!
    win=$(timeout 6 xdotool search --sync --onlyvisible --name "^糯米 · 桌面宠物$" |head -1)
    test -n "$win"
    sleep .45
    xdotool windowfocus "$win"
}
check(){
    grep -Eq "^$1$" "$save" || { cat "$save"; exit 1; }
}
key(){
    xdotool key "$1"
    sleep .25
}
clock_click(){
    xdotool mousemove --window "$win" "$1" "$2" click 1 mousemove 310 260
    sleep .46
}
close(){
    key ctrl+q
    wait "$pid"
}
launch
key ctrl+comma
settings=$(timeout 5 xdotool search --sync --onlyvisible --name '糯米 · 外观设置' |head -1)
xdotool windowfocus "$settings" windowmove "$settings" 614 410
xdotool mousemove --window "$settings" 153 26 click 1
sleep .35
xdotool mousemove --window "$settings" 95 370 click 1
sleep .35
check focus_minutes=15
snapshot chosen
xdotool mousemove --window "$settings" 256 372 click 1
xdotool mousemove 310 260
sleep .8
check focus=15
snapshot started
xdotool mousemove --window "$settings" 226 370 click 1 sleep .3
check 'paused=[1-9][0-9]*'
xdotool click 1 sleep .3
check paused=0
xdotool key Escape
sleep .25
xdotool windowfocus "$win"
clock_click 60 177
check 'paused=[1-9][0-9]*'
paused=$(grep '^paused=' "$save")
snapshot paused
close
launch
check "$paused"
snapshot restored
key space
sleep .55
check paused=0
snapshot running
xdotool mousemove --window "$win" 60 177 mousedown 1 sleep .1 mousemove_relative -- -150 -90
sleep .15
xdotool mouseup 1
sleep .3
check paused=0
xdotool getwindowgeometry --shell "$win" | grep -Eq '^X=8[0-9]{2}$'
key minus
clock_click 48 141
check 'paused=[1-9][0-9]*'
key plus
key plus
clock_click 75 221
check paused=0
key x
if grep -q '^focus=' "$save"; then exit 1; fi
check focused=0
# A game would intercept the next preset. Check the persisted deadline, too.
key 5
check focus=5
first=$(sed -n 's/^until=//p' "$save")
sleep 1.05
key 4
key 5
check paused=0
test "$(sed -n 's/^until=//p' "$save")" -gt "$first"
key space
check 'paused=[1-9][0-9]*'
key 4
key 5
check paused=0
key 6
check focus=15
key Escape
if grep -q '^focus=' "$save"; then exit 1; fi
check focused=0
close
# Resume in the final seconds and verify a single award and automatic release.
printf 'nuomi-v1\nwalk=false\nfocus=5\nuntil=%s\npaused=0\n' "$(( $(date +%s) + 4 ))" >"$save"
launch
for i in $(seq 1 60); do
    if grep -qx focused=5 "$save"; then break; fi
    sleep .1
done
check focused=5
sleep .42
snapshot completed
sleep 2.6
check focused=5
if grep -q '^focus=' "$save"; then exit 1; fi
close
echo 'PASS presets, reset, blocked games, Esc, pause, relaunch, resume, drag, all sizes, cancel and completion'
