#!/bin/bash
# Always run on a temporary X server with a new pet.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    export NUOMI_TEST_FB="$(mktemp -d)"
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)" GDK_SCALE=1 NO_AT_BRIDGE=1
pet=${BINARY:-target/debug/nuomi}
xsetroot -solid '#a7cac5'
xdotool mousemove 1037 823
"$pet" &
pid=$!
win=$(timeout 5 xdotool search --sync --onlyvisible --pid "$pid" | head -1)
xdotool windowfocus "$win"
wait_for(){
    for _ in $(seq 1 "$2"); do
        if "$pet" --status | grep -F "正在做什么  $1"; then return 0; fi
        sleep 0.07
    done
    "$pet" --status
    echo "Expected $1"
    exit 1
}
snap(){
    if [ -n "${SNAPSHOTS:-}" ]; then cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"; fi
}
sleep 0.4
for x in 45 40 35 30 25 30 35 40 45; do
    xdotool mousemove --window "$win" "$x" 207
    sleep 0.04
done
wait_for 盯着爪边的动静 8
wait_for 伸爪轻拍 16
sleep 0.36
snap tap
xdotool click 1
wait_for 低头找刚才的目标 22
wait_for 坐着休息 34
# The tapping paw must not convert the user's click into a pet.
grep -qx 'xp=0' "$XDG_DATA_HOME/nuomi/pet.txt"
xdotool mousemove --window "$win" 98 164
sleep 0.3
for x in $(seq 100 5 150); do
    xdotool mousemove --window "$win" "$x" 164
    sleep 0.04
done
wait_for 仰头蹭下巴 10
sleep 0.45
snap chin
# Replay on both sides and verify that the gesture ends on its own.
for side in 95 152; do
    xdotool mousemove --window "$win" "$side" 118 sleep 0.12 key h
    wait_for 用后爪挠耳朵 10
    sleep 1.1
    snap "scratch$side"
    wait_for 坐着休息 40
done
grep -qx 'xp=0' "$XDG_DATA_HOME/nuomi/pet.txt"
xdotool mousemove 28 19
xmessage -geometry 420x280+770+344 -title 'Perch' 'Test' &
timeout 4 xdotool search --sync --onlyvisible --name '^Perch$' >/dev/null
xdotool windowfocus "$win" key e
wait_for 守在窗沿张望 40
sleep 1.2
xdotool mousemove --window "$win" 181 291
wait_for 探头往窗下看 15
sleep 0.8
snap peek
xdotool mousemove 18 18
wait_for 守在窗沿张望 16
xdotool windowfocus "$win" key ctrl+q
wait "$pid"
echo PASS
