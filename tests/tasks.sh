#!/bin/bash
# Never inject input into an existing desktop or write to the user's profile.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    export NUOMI_TEST_FB="$(mktemp -d)"
    exec xvfb-run -a -s "-screen 0 1280x900x24 -fbdir $NUOMI_TEST_FB" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)"
export GDK_SCALE=1 NO_AT_BRIDGE=1
dir="$XDG_DATA_HOME/nuomi"
mkdir -p "$dir"
file="$dir/todos.txt"
printf '0\t下班顺路买猫粮\n0\t整理明天的会议笔记\n1\t给薄荷浇水\n' > "$file"
start_pet(){
    "${BINARY:-target/debug/nuomi}" &
    pid=$!
    win=$(timeout 5 xdotool search --sync --onlyvisible --name '^糯米 · 桌面宠物$' | head -1)
    xsetroot -solid '#a7cac5'
    sleep 0.45
}
open_list(){
    xdotool mousemove --window "$win" 124 156 click 3
    todo=$(timeout 5 xdotool search --sync --onlyvisible --name '^糯米 · 待办清单$' | head -1)
    xdotool windowfocus "$todo"
    sleep 0.3
}
click(){
    xdotool mousemove --window "$todo" "$1" "$2" click 1
    sleep 0.2
}
key(){
    xdotool key "$1"
    sleep 0.15
}
snap(){
    if [ -n "${SNAPSHOTS:-}" ];then
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
hidden(){
    sleep 0.23
    if xdotool search --onlyvisible --name '^糯米 · 待办清单$'; then echo "Expected list to be hidden";exit 1; fi
}
stop_pet(){
    xdotool windowfocus "$win" key ctrl+q
    wait "$pid"
}
start_pet
open_list
snap tasks
grep -qx 'sleeping=false' "$dir/pet.txt"
click 309 174
snap editing
xdotool type "Buy cat food"
key Return
grep -Fxq $'0\tBuy cat food' "$file"
test "$(wc -l < "$file")" = 3
click 33 173
grep -Fxq $'1\tBuy cat food' "$file"
click 33 222
grep -Fxq $'0\tBuy cat food' "$file"
click 339 174
test "$(wc -l < "$file")" = 2
snap removed
click 325 354
grep -Fxq $'0\tBuy cat food' "$file"
test "$(wc -l < "$file")" = 3
xdotool type 'Review notes'
key Return
grep -Fxq $'0\tReview notes' "$file"
click 85 175
xdotool type 'Do not save this'
key Escape
grep -Fxq $'0\tReview notes' "$file"
hidden
# Escape closes even in edit mode. Reopening allows an unfinished edit to continue.
open_list
xdotool type ' yet'
key Return
grep -Fxq $'0\tDo not save this yet' "$file"
click 85 175
xdotool type 'Review notes'
key Return
# Pressing outside dismisses even when there is no window manager.
xdotool type 'keep my'
xdotool mousemove 150 150 mousedown 1 sleep 0.1 mouseup 1
hidden
open_list
xdotool type ' draft'
key Return
grep -Fxq $'0\tkeep my draft' "$file"
key ctrl+w
hidden
open_list
xdotool windowfocus "$win"
hidden
open_list
xdotool mousemove --window "$win" 124 156 click 1
hidden
grep -qx 'xp=0' "$dir/pet.txt"
open_list
xdotool mousemove --window "$win" 124 156 click 3
hidden
stop_pet
printf '0\t此条待办很长，需要正确换行显示。给糯米准备玩具、零食和一个舒适的小窝。\n' >> "$file"
start_pet
open_list
snap restarted
grep -Fxq $'1\t给薄荷浇水' "$file"
grep -Fxq $'0\tReview notes' "$file"
click 321 44
hidden
# Exit and dismiss must be distinct even after editing and undoing a removal.
open_list
click 50 354
wait "$pid"
test ! -s "$dir/pet.lock"
start_pet
open_list
key ctrl+q
wait "$pid"
test ! -s "$dir/pet.lock"
echo PASS
