#!/bin/bash
# Run this test in an isolated X server and a fresh profile only.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    export NUOMI_TEST_FB="$(mktemp -d)"
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)"
export NO_AT_BRIDGE=1
export GDK_SCALE=1
xmessage -geometry 420x280+772+344 -title 'Nuomi ledge test' 'Test window' &
ledge=$(timeout 5 xdotool search --sync --onlyvisible --name '^Nuomi ledge test$' | head -1)
xdotool mousemove 75 65
"${BINARY:-target/debug/nuomi}" &
pid=$!
win=$(timeout 5 xdotool search --sync --onlyvisible --pid "$pid" | head -1)
sleep 0.45
xdotool windowfocus "$win"
position(){
    coords=$(xdotool getwindowgeometry --shell "$win")
    x=$(echo "$coords" | sed -n 's/^X=//p')
    y=$(echo "$coords" | sed -n 's/^Y=//p')
    echo "cat at $x $y"
}
snap(){
    if [ -n "${SNAPSHOTS:-}" ];then
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
position
xdotool key e
sleep 0.6
position
snap air
sleep 1.6
position
snap perch
test "$y" -ge 110 && test "$y" -le 119 || exit 1
old=$x
xdotool windowmove "$ledge" 622 441
sleep 0.72
position
test "$y" -ge 207 && test "$y" -le 216 && test "$((old-x))" -eq 150 || exit 1
echo "Perch follows the real window"
xdotool windowunmap "$ledge"
sleep 1.9
position
test "$y" -ge 645
echo "Dropped to floor after window disappeared"
xdotool key c
xdotool mousemove 158 350
sleep 3.7
position
test "$x" -lt 270 && test "$y" -lt 421 || exit 1
xdotool mousemove 1040 494
sleep 1.5
position
snap sprint
test "$x" -gt 330
sleep 1.6
position
test "$x" -gt 735
echo "Chase and reversal OK"
xdotool key m
sleep 0.4
position
old="$x,$y"
xdotool mousemove 65 750
sleep 1.2
position
test "$x,$y" = "$old"
xdotool key ctrl+q
wait "$pid"
echo PASS
