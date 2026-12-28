#!/bin/bash
# Test fallback stacking when no EWMH window manager is running.
set -eu
if [ "${1:-}" != "--virtual" ]; then
    exec xvfb-run -a -s "-screen 0 1280x900x24" bash "$0" --virtual
fi
export XDG_DATA_HOME="$(mktemp -d)" GDK_SCALE=1 NO_AT_BRIDGE=1
mkdir -p "$XDG_DATA_HOME/nuomi"
save="$XDG_DATA_HOME/nuomi/pet.txt"
printf 'nuomi-v1\ntop=false\nwalk=false\n' >"$save"
"${BINARY:-target/debug/nuomi}" &
pid=$!
win=$(timeout 5 xdotool search --sync --onlyvisible --pid "$pid" | head -1)
sleep 0.35
grep -qx 'top=true' "$save"
xdotool windowfocus "$win" key t
sleep 0.2
grep -qx 'top=true' "$save"
xdotool mousemove --window "$win" 124 136
xmessage -buttons 'ok:0' -title 'Layer check' -geometry 810x400+450+460 'Cover' &
other=$(timeout 5 xdotool search --sync --onlyvisible --name '^Layer check$' | head -1)
xdotool windowraise "$other" windowfocus "$other"
sleep 1.5
xdotool click 1
sleep 0.24
grep -qx "xp=1" "$save"
test "$(xdotool getwindowfocus)" = "$other"
xdotool mousemove --window "$win" 124 136 click 3
todo=$(timeout 4 xdotool search --sync --onlyvisible --name '^糯米 · 待办清单$' | head -1)
xdotool windowfocus "$todo"
sleep 0.3
xdotool mousemove --window "$other" 18 383 mousedown 1 sleep 0.12 mouseup 1
sleep 0.35
if xdotool search --onlyvisible --name '^糯米 · 待办清单$'; then exit 1; fi
if xdotool search --onlyvisible --name '^Layer check$'; then echo 'outside click did not activate the other button'; exit 1; fi
xdotool windowfocus "$win" key ctrl+q
wait "$pid"
echo PASS
