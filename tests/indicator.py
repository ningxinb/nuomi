"""Exercise the tray from a private D-Bus and X11 session with a disposable save."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

if __name__ == "__main__" and sys.argv[1:] != ["--isolated"]:
    os.execvp("dbus-run-session", [
        "dbus-run-session", "--", "xvfb-run", "-a", sys.executable, __file__, "--isolated"
    ])

import dbus
import dbus.service
import dbus.mainloop.glib
from gi.repository import GLib

WATCHER = "org.kde.StatusNotifierWatcher"
ITEM = "org.kde.StatusNotifierItem"
MENU = "com.canonical.dbusmenu"


class Watcher(dbus.service.Object):
    item = None

    @dbus.service.method(WATCHER, in_signature="s", out_signature="", sender_keyword="sender")
    def RegisterStatusNotifierItem(self, path, sender):
        self.item = (sender, path) if path.startswith("/") else (path, "/StatusNotifierItem")


def wait_for(check):
    context = GLib.MainContext.default()
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        while context.pending():
            context.iteration(False)
        if check():
            return
        time.sleep(0.02)
    raise AssertionError(f"Timed out waiting for {check}")


def run(root):
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    name = dbus.service.BusName(WATCHER, bus=bus)
    watcher = Watcher(name, "/StatusNotifierWatcher")
    env = dict(os.environ, XDG_DATA_HOME=root, XDG_CACHE_HOME=root, NO_AT_BRIDGE="1", GIO_USE_VFS="local")
    pet = subprocess.Popen([os.environ.get("BINARY", "target/debug/nuomi")], env=env)
    try:
        wait_for(lambda: watcher.item)
        service, path = watcher.item
        props = dbus.Interface(bus.get_object(service, path), dbus.PROPERTIES_IFACE).GetAll(ITEM)
        assert props["Status"] == "Active", props
        icon = Path(props["IconThemePath"]) / (props["IconName"] + ".png")
        assert icon.read_bytes().startswith(b"\x89PNG")
        menu = dbus.Interface(bus.get_object(service, props["Menu"]), MENU)
        _, layout = menu.GetLayout(0, -1, ["label"])
        choices = {node[1]["label"]: node[0] for node in layout[2]}
        def click(label):
            menu.Event(choices[label], "clicked", dbus.Int32(0, variant_level=1), dbus.UInt32(0))
        lock = root / "nuomi/pet.lock"
        click("设置")
        wait_for(lambda: "挑选新外观" in lock.read_text())
        click("待办清单")
        wait_for(lambda: "待办" in lock.read_text())
        click("保存并退出糯米")
        assert pet.wait(timeout=5) == 0
        assert not lock.read_bytes()
        assert (root / "nuomi/pet.txt").read_text().startswith("nuomi-v1")
        print("PASS  StatusNotifierItem icon, task menu, save and exit")
    finally:
        if pet.poll() is None:
            pet.terminate()
            pet.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(tmp))
