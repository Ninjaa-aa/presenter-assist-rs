#!/usr/bin/env python3
"""Measures the overlay in the headless GNOME session; see
docs/measurements.md. Run it with:

    PA_CHECK=measure.py tests/gnome/run.sh stock

It prints, as JSON lines: the time from start to a visible window (5 runs),
idle memory after 30 s (PSS and RSS summed over the overlay's processes),
and the time from `presenter-assist explain` to the request reaching a
local stand-in for the model API (5 runs). Set PA_MEASURE_CMD to measure
another overlay's start and memory, for example the Electron version."""

import json
import os
import shlex
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from http.server import ThreadingHTTPServer
from pathlib import Path

sys.dont_write_bytecode = True
import check as c  # noqa: E402  (the shared session helpers)

VISIBLE = """global.display.list_all_windows().some(w =>
    /presenter/i.test(w.get_wm_class() ?? '') && w.get_compositor_private()?.visible)"""
RUNS = 5
IDLE_S = 30


def fast_wait(predicate, timeout=60):
    """Polls every 5 ms, fine enough for timing."""
    deadline = time.monotonic() + timeout
    while not predicate():
        if time.monotonic() > deadline:
            raise TimeoutError("timed out")
        time.sleep(0.005)


def memory_mib(pgid):
    """(PSS, RSS, process count) over every process in the group."""
    pss = rss = count = 0
    for proc in Path("/proc").iterdir():
        if not proc.name.isdigit():
            continue
        try:
            if int((proc / "stat").read_text().rsplit(")", 1)[1].split()[2]) != pgid:
                continue
            fields = dict(line.split(":", 1) for line in (proc / "smaps_rollup").read_text().splitlines()
                          if ":" in line)
            pss += int(fields["Pss"].split()[0])
            rss += int(fields["Rss"].split()[0])
            count += 1
        except (OSError, ValueError, IndexError, KeyError):
            continue
    return pss // 1024, rss // 1024, count


def main():
    c.Gst.init(None)
    server = ThreadingHTTPServer(("127.0.0.1", 0), c.MockModel)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    home = tempfile.mkdtemp()
    os.makedirs(f"{home}/presenter-assist", mode=0o700)
    Path(f"{home}/presenter-assist/config.json").write_text(json.dumps({
        "provider": "openai", "model": "mock", "apiKey": "",
        "baseUrl": f"http://127.0.0.1:{server.server_port}/v1", "hiddenFromCapture": False}))
    env = {**os.environ, "XDG_CONFIG_HOME": home, "XDG_SESSION_TYPE": "wayland",
           **{n: c.shell_eval(f"GLib.getenv('{n}')") for n in ("DISPLAY", "XAUTHORITY", "WAYLAND_DISPLAY")}}
    command = shlex.split(os.environ.get("PA_MEASURE_CMD") or c.BINARY)
    custom = bool(os.environ.get("PA_MEASURE_CMD"))

    def start():
        process = subprocess.Popen(command, env=env, start_new_session=True,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        fast_wait(lambda: c.shell_eval(VISIBLE))
        return process

    def stop(process):
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        process.wait(10)
        c.wait_for("the window to close", lambda: not c.shell_eval(VISIBLE))
        time.sleep(1)

    starts = []
    for _ in range(RUNS):
        began = time.monotonic()
        process = start()
        starts.append(round((time.monotonic() - began) * 1000))
        stop(process)
    print(json.dumps({"start_ms": starts, "median": statistics.median(starts)}), flush=True)

    process = start()
    time.sleep(IDLE_S)
    pss, rss, count = memory_mib(process.pid)
    print(json.dumps({"idle_pss_mib": pss, "idle_rss_mib": rss, "processes": count}), flush=True)
    stop(process)

    if not custom:
        c.setup_capture(env)
        process = start()
        time.sleep(1)
        times = []
        for _ in range(RUNS):
            count = len(c.MockModel.requests)
            began = time.monotonic()
            subprocess.run([c.BINARY, "explain"], env=env, check=True)
            fast_wait(lambda: len(c.MockModel.requests) > count)
            times.append(round((time.monotonic() - began) * 1000))
            time.sleep(1.5)
        print(json.dumps({"command_to_request_ms": times, "median": statistics.median(times)}), flush=True)
        stop(process)
    server.shutdown()


if __name__ == "__main__":
    main()
