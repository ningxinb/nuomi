#!/bin/bash
# This test only interacts with a private virtual screen and synthetic text.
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
if [[ -n ${OCR_DATA:-} ]]; then ln -s "$OCR_DATA" "$dir/tessdata"; fi
bin=${BINARY:-target/release/nuomi}
"$bin" &
app=$!
find_win(){
    timeout 5 xdotool search --sync --onlyvisible --name "^糯米 · $1$"|head -1
}
pet=$(find_win 桌面宠物)
test -n "$pet"
xsetroot -solid '#a7cac5'
sleep .6
click(){
    xdotool mousemove --window "$settings" "$1" "$2" click 1
    sleep .26
}
snap(){
    if [[ -n ${SNAPSHOTS:-} ]];then
        xdotool mousemove 1010 620
        sleep .18
        cp "$NUOMI_TEST_FB/Xvfb_screen0" "$SNAPSHOTS/$1.xwd"
    fi
}
xdotool windowfocus "$pet" key q
sleep .3
grep -qx quiet=true "$dir/pet.txt"
xdotool key c e
xdotool key ctrl+comma
settings=$(find_win 外观设置)
test -n "$settings"
xdotool windowfocus "$settings" windowmove "$settings" 614 410
sleep .3
snap look
click 215 25
snap help
click 231 71
snap workhelp
click 158 25
snap tools
click 319 151
grep -qx hotkeys=true "$dir/pet.txt"
snap enabled
click 276 370
grep -qx focus=25 "$dir/pet.txt"
snap focus
click 231 370
grep -Eq '^paused=[1-9]' "$dir/pet.txt"
click 311 370
if grep -q '^focus=' "$dir/pet.txt"; then exit 1; fi
click 319 426
/usr/bin/python3 - <<'PY' &
import gi
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,Gdk
Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).set_text("重点", -1)
w=Gtk.Window(title='Nuomi work test')
w.move(25,80)
w.set_default_size(530,160)
t=Gtk.Label()
t.set_markup('<span font="Noto Sans CJK SC 32" foreground="black">Nuomi 2026  办公助手</span>')
w.add(t)
def mixed_view(window, key):
    if key.keyval != Gdk.KEY_F8:
        return False
    window.remove(t)
    rows=Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    for text,bg,fg in [('项目进度 2026','#213245','#ffffff'),
                       ('已完成 12 项，剩余 3 项。','#ffffff','#293445'),
                       ('点击查看详细说明','#ffffff','#a4abb2')]:
        label=Gtk.Label()
        css=Gtk.CssProvider()
        css.load_from_data(('label { background: '+bg+'; color: '+fg+'; }').encode())
        label.get_style_context().add_provider(css,Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        label.set_markup('<span font="Noto Sans CJK SC 12">'+text+'</span>')
        rows.pack_start(label,True,True,0)
    window.add(rows)
    window.show_all()
    return True
w.connect('key-press-event',mixed_view)
w.show_all()
Gtk.main()
PY
fixture=$!
fw=$(timeout 4 xdotool search --sync --onlyvisible --name 'Nuomi work test'|head -1)
xdotool windowfocus "$fw"
sleep .4
snap fixture
xdotool key ctrl+alt+n
task=$(find_win 待办清单)
test -n "$task"
xdotool windowfocus "$task" key Escape
sleep .4
xdotool windowfocus "$fw" key ctrl+alt+s
win=$(find_win 框选区域)
test -n "$win"
sleep .25
snap overlay
xdotool key Escape
sleep .35
if xdotool search --onlyvisible --name 框选区域; then exit 1; fi
for tool in annotate enter cancel recognize; do
    xdotool windowfocus "$fw" key ctrl+alt+s
    win=$(find_win 框选区域)
    test -n "$win"
    sleep .2
    xdotool mousemove 554 238 mousedown 1 mousemove 27 81 mouseup 1
    sleep .22
    xdotool search --onlyvisible --name 框选区域 >/dev/null
    snap holding
    case "$tool" in
        cancel)
            xdotool key Escape
            # The clipboard must still contain the previous resized image.
            ;;
        enter)
            # Grow the bottom-right corner. Move the crop without resizing it.
            xdotool mousemove 554 238 mousedown 1 mousemove 577 251 mouseup 1
            xdotool mousemove 400 134 mousedown 1 mousemove 425 151 mouseup 1
            sleep .15
            snap resized
            xdotool key Return
            ;;
        annotate)
            xdotool mousemove 236 272 click 1 mousemove 110 190 click 1
            xdotool key ctrl+v
            xdotool type --delay 15 "  Study 2026"
            sleep .2
            snap defaultmark
            xdotool mousemove 285 324 click --repeat 3 --delay 120 1
            xdotool mousemove 440 324 click 1
            snap marked
            xdotool mousemove 460 272 click 1
            ;;
        recognize)
            snap region
            xdotool mousemove 236 272 click 1 mousemove 105 138 click 1
            xdotool type --delay 15 "MASK"
            xdotool mousemove 382 272 click 1
            sleep 1.4
            snap ocr
            /usr/bin/python3 - <<'PY'
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk,Gdk
pic=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_image()
assert pic and pic.get_width()==550 # OCR must not take ownership of the clipboard.
PY
            xdotool search --onlyvisible --name 框选区域 >/dev/null
            # Remove the test annotation. Mark only the last four characters.
            xdotool mousemove 310 272 click 1
            xdotool key ctrl+Home End shift+Left shift+Left shift+Left shift+Left
            snap result
            xdotool mousemove 653 321 click 1
            sleep .25
            snap copied
            ;;
    esac
    sleep .4
    if [[ "$tool" != recognize ]] && xdotool search --onlyvisible --name 框选区域; then exit 1; fi
    /usr/bin/python3 - "$tool" <<'PY'
import sys, gi, time, os
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,Gdk
c=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
if sys.argv[1]!='recognize':
    pic=c.wait_for_image()
    expected=(550,170) if sys.argv[1] in ('enter','cancel') else (527,157)
    assert pic and (pic.get_width(),pic.get_height())==expected, pic
    if sys.argv[1]=='annotate':
        buf=pic.get_pixels()
        blue=sum(1 for r,g,b in zip(buf[::4],buf[1::4],buf[2::4]) if r<85 and g<135 and b>170)
        assert blue>120,blue
    print('PASS clipboard',sys.argv[1],expected)
else:
    for i in range(80):
        s=c.wait_for_text()
        if s:break
        time.sleep(.1)
    print('OCR fixture',repr(s))
    assert s and '2026' in s and 'MASK' not in s
    if os.environ.get('OCR_DATA'): assert '办公助手' in s
PY
done
# Drag from the start of the original line, then use the native shortcut.
xdotool mousemove 592 152 mousedown 1 mousemove 642 152 mouseup 1
sleep .2
snap dragselect
xdotool key ctrl+c
sleep .2
/usr/bin/python3 - <<'PY'
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk,Gdk
s=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text()
print('drag + Ctrl+C',repr(s))
assert s and 'Nuomi'.startswith(s.strip()) and len(s.strip())>=3
PY
xdotool key ctrl+Home
xdotool type --delay 20 "Edited "
xdotool key shift+Home
sleep .3
snap edited
xdotool mousemove 832 321 click 1
sleep .25
/usr/bin/python3 - <<'PY'
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk,Gdk
s=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text()
print('selected',repr(s))
assert s=='Edited '
PY
# Folding and reopening a result must preserve edits. Enter inserts a newline.
xdotool mousemove 908 103 click 1 sleep .25 mousemove 382 272 click 1
sleep .3
xdotool key ctrl+End Return
xdotool type --delay 15 "Line 2"
xdotool mousemove 665 322 click 1
sleep .25
snap multiline
/usr/bin/python3 - <<'PY'
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk,Gdk
s=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text()
print("reopened",repr(s))
assert s.startswith('Edited Nuomi') and s.endswith('\nLine 2')
PY
xdotool key Escape
sleep .3
if xdotool search --onlyvisible --name 框选区域; then exit 1; fi
if [[ -n ${OCR_DATA:-} ]]; then
    # Exercise light-on-dark, regular body and faint text in a single crop.
    xdotool windowfocus "$fw" key F8 sleep .3 key ctrl+alt+s
    win=$(find_win 框选区域)
    sleep .25
    xdotool mousemove 554 238 mousedown 1 mousemove 27 81 mouseup 1 sleep .25
    xdotool mousemove 382 272 click 1 sleep 1.5
    snap mixed
    xdotool mousemove 653 321 click 1 sleep .25
    /usr/bin/python3 - <<'PY'
import gi
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,Gdk
text=Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text()
print('mixed contrast OCR',repr(text))
assert text and '项目进度' in text and '2026' in text and '已完成' in text and '详细说明' in text
PY
    xdotool key Escape sleep .25
fi
kill "$fixture"
xdotool windowfocus "$pet" key ctrl+q
wait "$app"
grep -qx 'quiet=true' "$dir/pet.txt"
echo 'PASS quiet, pages, focus controls, global shortcuts, cancel, copy, OCR'
