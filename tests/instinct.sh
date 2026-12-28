#!/bin/bash
# Run against an isolated X server, never the user's pointer or save file.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    export NUOMI_TEST_FB="$(mktemp -d)"
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)"
export NO_AT_BRIDGE=1 GDK_SCALE=1
pet=${BINARY:-target/debug/nuomi}
"$pet" &
pid=$!
win=$(timeout 5 xdotool search --sync --onlyvisible --pid "$pid" | head -1)
xdotool windowfocus "$win"
xsetroot -solid '#a7cac5'
wait_for(){
    for _ in $(seq 1 "$2");do
        if "$pet" --status | grep -F "正在做什么  $1";then
            return 0
        fi
        sleep 0.12
    done
    "$pet" --status
    echo "expected $1"
    exit 1
}
snap(){
    if [ -n "${SNAPSHOTS:-}" ]; then
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
sleep 0.45
xdotool mousemove --window "$win" 83 104
sleep 0.2
for x in $(seq 85 6 161) $(seq 161 -6 85);do
    xdotool mousemove --window "$win" "$x" 104
    sleep 0.035
done
wait_for 交替踩奶 12
sleep 0.55
snap knead
xdotool mousemove --window "$win" 124 147 click 3
wait_for 陪你整理待办 14
todo=$(timeout 4 xdotool search --sync --onlyvisible --name '^糯米 · 待办清单$' | head -1)
xdotool windowfocus "$todo" key Escape
sleep 0.2
xdotool windowfocus "$win"
xdotool mousemove 77 49
xdotool key f
wait_for 吃饭 8
wait_for 舔嘴巴 32
wait_for 舔爪洗脸 21
sleep 0.91
snap wash
wait_for 打哈欠 45
wait_for 收爪趴着 26
sleep 1
snap loaf
xdotool key 5
wait_for 抬爪 10
wait_for 安静陪伴 26
xdotool key x
sleep 0.2
xdotool key m
wait_for 原地休息 20
xdotool key ctrl+q
wait "$pid"
grep -qx "daily0=1" "$XDG_DATA_HOME/nuomi/pet.txt"
if "$pet" --status | grep -F '正在做什么';then exit 1; fi
echo PASS
