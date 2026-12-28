"""Compare release binaries on a disposable X server. Run with python3 tests/resources.py [binary ...]."""
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile
import time


def measure(pet, mode, seconds):
    base = Path("/proc") / str(pet.pid)

    def sample():
        stat = (base / "stat").read_text().split()
        io = dict(line.split(": ") for line in (base / "io").read_text().splitlines())
        return (time.monotonic(), int(stat[13]) + int(stat[14]), int(io["syscw"]))

    # One short marker per new frame in GTK's paint callback. The pipe
    # is drained at the sample boundaries, never in the desktop process.
    pet.stdout.read()
    start, ticks, writes = sample()
    time.sleep(seconds)
    end, cpu, written = sample()
    elapsed = end - start
    frames = (pet.stdout.read() or b"").count(b"f\n")
    fps = f"{frames / elapsed:5.1f}" if frames else "  n/a"
    percent = 100 * (cpu - ticks) / os.sysconf("SC_CLK_TCK") / elapsed
    mem = dict(line.split(":", 1) for line in (base / "smaps_rollup").read_text().splitlines()[1:])
    rss, pss = (int(mem[key].split()[0]) / 1024 for key in ("Rss", "Pss"))
    print(f"{mode:10s} {elapsed:5.2f}s  {fps} fps  {percent:5.2f}% CPU   {rss:5.1f} MiB RSS   "
          f"{pss:5.1f} MiB PSS   {(written-writes-frames)/elapsed:5.0f} writes/s", flush=True)


def benchmark(binary):
    print(binary, flush=True)

    def xdo(*args):
        return sp.check_output(["xdotool", *args], timeout=5, text=True).strip()

    with tempfile.TemporaryDirectory() as profile:
        xdo("mousemove", "55", "55")
        env = dict(os.environ, XDG_DATA_HOME=profile, NO_AT_BRIDGE="1", GDK_SCALE="1",
                   NUOMI_TRACE_FRAMES="1")
        pet = sp.Popen([binary], env=env, stdout=sp.PIPE)
        os.set_blocking(pet.stdout.fileno(), False)
        try:
            win = xdo("search", "--sync", "--onlyvisible", "--pid", str(pet.pid)).splitlines()[0]
            xdo("windowfocus", win, "key", "m")
            time.sleep(1)
            data = Path(profile) / "nuomi" / "pet.txt"
            assert "walk=false" in data.read_text()
            measure(pet, "idle", 6)
            xdo("key", "h")
            time.sleep(.15)
            measure(pet, "scratch", 3)
            time.sleep(.45)
            xdo("key", "s")
            time.sleep(2)
            assert "sleeping=true" in data.read_text()
            measure(pet, "sleep", 6)
            xdo("key", "s")
            time.sleep(1.5)
            xdo("key", "c")
            time.sleep(.2)
            measure(pet, "follow", 2)
            xdo("mousemove", "1180", "730")
            measure(pet, "return", 2)
            xdo("key", "m")
            time.sleep(1.0)
            xdo("mousemove", "--window", win, "124", "136", "click", "3")
            panel = xdo("search", "--sync", "--onlyvisible", "--name", "^糯米 · 待办清单$").splitlines()[0]
            xdo("windowfocus", panel, "sleep", "0.35", "key", "Escape")
            xdo("mousemove", "55", "55", "windowfocus", win)
            time.sleep(.6)
            assert "Map State: IsUnMapped" in sp.check_output(
                ["xwininfo", "-id", panel], env=dict(os.environ, LC_ALL="C"), text=True)
            measure(pet, "after-list", 3)
            xdo("key", "ctrl+q")
            assert pet.wait(timeout=3) == 0
        finally:
            pet.stdout.close()
            if pet.poll() is None:
                pet.terminate()
                pet.wait(timeout=3)


if __name__ == "__main__":
    # No input on the user's display, even when DISPLAY was already set.
    sp.run(["xvfb-run", "-a", "-s", "-screen 0 1280x900x24", sys.executable, "-B", "-c",
            "from resources import benchmark; import sys; [benchmark(b) for b in sys.argv[1:]]",
            *(str(Path(x).resolve()) for x in (sys.argv[1:] or ["target/release/nuomi"]))],
           cwd=Path(__file__).parent, check=True)
