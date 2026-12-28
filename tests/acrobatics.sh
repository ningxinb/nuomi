#!/bin/bash
# Exercise the actual X11 windows and cursor on a temporary virtual desktop.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    export NUOMI_TEST_FB="$(mktemp -d)"
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)"
export NO_AT_BRIDGE=1 GDK_SCALE=1
xmessage -geometry 410x280+250+457 -title 'Window A' 'Left perch' &
xmessage -geometry 400x230+785+337 -title 'Window B' 'Right perch' &
for id in A B; do
    timeout 4 xdotool search --sync --onlyvisible --name "^Window $id$" >/dev/null
done
xsetroot -solid '#a7cac5'
xdotool mousemove 885 796
"${BINARY:-target/debug/nuomi}" &
pid=$!
win=$(timeout 5 xdotool search --sync --onlyvisible --pid "$pid" | head -1)
xdotool windowfocus "$win"
position(){
    coords=$(xdotool getwindowgeometry --shell "$win")
    x=$(echo "$coords" | sed -n 's/^X=//p')
    y=$(echo "$coords" | sed -n 's/^Y=//p')
}
snap(){
    if [ -n "${SNAPSHOTS:-}" ]; then
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
sleep 1.48
for x in 879 873 867 861 855 849 843 837 831; do
    xdotool mousemove "$x" 796
    sleep 0.065
done
snap stalking
caught=0
for i in {1..40}; do
    position
    if ((x>=805 && x<818 && y>=571 && y<=581)); then
        snap caught
        test "$(xdotool getmouselocation --shell | grep WINDOW)" != "WINDOW=$win"
        caught=1
        break
    fi
    sleep 0.042
done
test "$caught" = 1
echo "Pounce reached the pointer without capturing input"
sleep 0.85
xdotool mousemove 18 20
xdotool key e
sleep 2.2
position
echo "First ledge at $x $y"
test "$y" -ge 104 && test "$y" -le 111
snap first
found=0
for i in {1..85}; do
    position
    test "$y" -lt 245
    if ((x<466 && y>=225 && y<=232)); then
        found=1
        break
    fi
    sleep 0.1
done
test "$found" = 1
sleep 0.8
snap second
position
echo "Autonomous transfer to other ledge at $x $y"
test "$y" -ge 225 && test "$y" -le 232
xdotool key e
sleep 2
position
test "$y" -ge 104 && test "$y" -le 111
echo "Manual return to first ledge at $x $y"
xdotool key ctrl+q
wait "$pid"
echo PASS
