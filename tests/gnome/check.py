#!/usr/bin/env python3
"""Checks the overlay in a headless GNOME Shell. Runs inside the container;
see run.sh.

Usage: check.py stock|patched

Both modes: the overlay window comes from XWayland with the WM class the
extension matches, stays above, stays out of window lists, never takes the
focus of the app being presented, sends requests for each command and quits
on command.
patched: it is left out of the cast, lets clicks through, and takes typed
questions through the extension's private prompt without moving focus.
stock:   it shows in the cast (nothing can hide it), takes clicks, and its
own typing box gives the focus back afterwards.
"""

import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import gi

gi.require_version("Gst", "1.0")
gi.require_version("GstVideo", "1.0")
from gi.repository import Gio, GLib, Gst, GstVideo  # noqa: E402

BINARY = "/src/target/release/presenter-assist"
WM_CLASS = "presenter-assist"
HIDDEN = 1
TIMEOUT_S = 30
MOCK_ANSWER = "Mock answer from the test server."
KEY_RETURN = 0xFF0D
KEY_ESCAPE = 0xFF1B
EXTENSION_SCHEMAS = os.path.expanduser(
    "~/.local/share/gnome-shell/extensions/hide-from-capture@ninjaa-aa.github.io/schemas")

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(name, path, interface, method, args=None, reply=None):
    result = bus.call_sync(name, path, interface, method, args,
                           GLib.VariantType(reply) if reply else None,
                           Gio.DBusCallFlags.NONE, -1, None)
    return result.unpack() if result else None


def shell_eval(code):
    ok, out = call("org.gnome.Shell", "/org/gnome/Shell", "org.gnome.Shell", "Eval",
                   GLib.Variant("(s)", (code,)), "(bs)")
    if not ok:
        raise RuntimeError(f"Eval failed: {out}")
    return json.loads(out) if out else None


def wait_for(description, predicate, timeout=TIMEOUT_S):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = predicate()
        if value:
            return value
        time.sleep(0.2)
    raise TimeoutError(f"timed out waiting for {description}")


def check(name, condition, detail=""):
    print(f"{'ok' if condition else 'FAIL'}: {name}{f' ({detail})' if detail else ''}", flush=True)
    if not condition:
        check.failed = True


check.failed = False


class MockModel(BaseHTTPRequestHandler):
    """An OpenAI-compatible endpoint that records each request."""

    requests = []

    def do_POST(self):  # noqa: N802 (the handler's required name)
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        MockModel.requests.append({"path": self.path, "body": body})
        reply = json.dumps({"choices": [{"message": {"content": MOCK_ANSWER}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)

    def log_message(self, *_args):
        pass


def next_request(count_before):
    wait_for("a model request", lambda: len(MockModel.requests) > count_before)
    return MockModel.requests[-1]


def request_parts(request):
    """(system prompt, question, whether a JPEG is attached)."""
    messages = request["body"]["messages"]
    system = messages[0]["content"]
    content = messages[-1]["content"]
    text = next(p["text"] for p in content if p["type"] == "text")
    image = any(p["type"] == "image_url" and p["image_url"]["url"].startswith("data:image/jpeg;base64,")
                for p in content)
    return system, text, image


def overlay_state():
    """[above, skip taskbar, capture exclusion, has focus, X11 client] of the
    overlay window once shown, or None."""
    return shell_eval(f"""
        global.display.list_all_windows()
            .filter(w => w.get_wm_class() === '{WM_CLASS}' && w.get_compositor_private()?.visible)
            .map(w => [w.is_above(), w.is_skip_taskbar(), w.get_capture_exclusion?.() ?? null,
                w.has_focus(), w.get_client_type() === 1])[0] ?? null""")


def in_window_lists():
    """[in Alt+Tab's window list, in the dock and app switcher's running
    apps, wants attention] for the overlay. The filters are GNOME Shell 50's
    own (altTab.js getWindows; shell-app.c counts only windows that don't
    skip the taskbar as running)."""
    return shell_eval(f"""(() => {{
        const w = global.display.list_all_windows().find(w => w.get_wm_class() === '{WM_CLASS}');
        const tabs = global.display.get_tab_list(Meta.TabList.NORMAL_ALL, null)
            .filter(t => !t.skip_taskbar);
        const running = Shell.AppSystem.get_default().get_running()
            .some(a => a.get_windows().includes(w));
        return [tabs.includes(w), running, w.demands_attention || w.urgent];
    }})()""")


PRESENTED = "org.example.Presented"


def set_presented_fullscreen(on):
    shell_eval(f"""global.display.list_all_windows().find(w => w.get_wm_class() === '{PRESENTED}')
        .{'make_fullscreen' if on else 'unmake_fullscreen'}()""")
    wait_for("the presented window's fullscreen change", lambda: shell_eval(
        f"global.display.list_all_windows().find(w => w.get_wm_class() === '{PRESENTED}').is_fullscreen()") is on)


def overlay_above_presented():
    """Whether the overlay is shown and stacked above the presented window."""
    return shell_eval(f"""(() => {{
        const actors = global.get_window_actors();
        const at = c => actors.findIndex(a => a.meta_window.get_wm_class() === c);
        const overlay = actors[at('{WM_CLASS}')];
        return overlay.visible && at('{WM_CLASS}') > at('{PRESENTED}');
    }})()""")


def focus():
    return shell_eval("global.display.focus_window?.get_wm_class() ?? null")


def overlay_takes_pointer():
    """Whether the pointer at the middle of the overlay lands on it."""
    return shell_eval(f"""(() => {{
        const w = global.display.list_all_windows().find(w => w.get_wm_class() === '{WM_CLASS}');
        const r = w.get_frame_rect();
        // Reactive picking, as for real pointer events.
        let a = global.stage.get_actor_at_pos(1 /* REACTIVE */, r.x + r.width / 2, r.y + 40);
        for (; a; a = a.get_parent())
            if (a === w.get_compositor_private()) return true;
        return false;
    }})()""")


def press_keys(keysyms):
    shell_eval(f"""
        global._paKeyboard ??= global.stage.context.get_backend().get_default_seat()
            .create_virtual_device(1 /* KEYBOARD_DEVICE */);
        for (const k of {json.dumps(keysyms)}) {{
            global._paKeyboard.notify_keyval(GLib.get_monotonic_time(), k, 1);
            global._paKeyboard.notify_keyval(GLib.get_monotonic_time(), k, 0);
        }}""")


def type_text(text):
    press_keys([ord(c) for c in text])
    time.sleep(0.3)
    press_keys([KEY_RETURN])


PROMPT_OPEN = """Main.layoutManager.uiGroup.get_children()
    .some(c => c.get_capture_exclusion?.() === 1 && c.visible)"""


def capture():
    """One frame of the monitor through Mutter's ScreenCast API: (width, RGB).
    A new stream right after GNOME Shell starts can stay silent, so a stream
    that sends nothing is replaced once by a fresh session."""
    try:
        return record_frame()
    except NoFrame as e:
        print(f"check.py: {e}; starting a new screen cast session", file=sys.stderr)
        return record_frame()


class NoFrame(TimeoutError):
    pass


def record_frame():
    """One screen cast session that records one frame of the monitor."""
    state = call("org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
                 "org.gnome.Mutter.DisplayConfig", "GetCurrentState")
    connector = state[1][0][0][0]
    sc = "org.gnome.Mutter.ScreenCast"
    session = call(sc, "/org/gnome/Mutter/ScreenCast", sc, "CreateSession",
                   GLib.Variant("(a{sv})", ({},)), "(o)")[0]
    stream = call(sc, session, f"{sc}.Session", "RecordMonitor",
                  GLib.Variant("(sa{sv})", (connector, {"cursor-mode": GLib.Variant("u", 0)})), "(o)")[0]
    loop = GLib.MainLoop()
    node = {}

    def added(_c, _s, _p, _i, _n, params, _d):
        node["id"] = params.unpack()[0]
        loop.quit()

    sub = bus.signal_subscribe(sc, f"{sc}.Stream", "PipeWireStreamAdded", stream, None,
                               Gio.DBusSignalFlags.NONE, added, None)
    pipeline = None
    try:
        call(sc, session, f"{sc}.Session", "Start")
        GLib.timeout_add_seconds(TIMEOUT_S, loop.quit)
        loop.run()
        bus.signal_unsubscribe(sub)
        pipeline = Gst.parse_launch(
            f"pipewiresrc path={node['id']} ! videoconvert ! video/x-raw,format=RGB ! "
            "appsink name=sink max-buffers=1 drop=true sync=false")
        sink = pipeline.get_by_name("sink")
        pipeline.set_state(Gst.State.PLAYING)
        sample = None
        deadline = time.monotonic() + TIMEOUT_S
        # Frames come only with paints; ask for some, then take a fresh one.
        while time.monotonic() < deadline and sample is None:
            shell_eval("global.stage.queue_redraw()")
            sample = sink.emit("try-pull-sample", Gst.SECOND // 2)
        for _ in range(3):
            shell_eval("global.stage.queue_redraw()")
            sample = sink.emit("try-pull-sample", Gst.SECOND // 2) or sample
        if sample is None:
            message = pipeline.get_bus().pop_filtered(Gst.MessageType.ERROR)
            detail = message.parse_error()[0].message if message else "no error reported"
            raise NoFrame(f"no frame from the screen cast ({detail})")
        info = GstVideo.VideoInfo.new_from_caps(sample.get_caps())
        buffer = sample.get_buffer()
        ok, mapped = buffer.map(Gst.MapFlags.READ)
        assert ok
        try:
            rows = [bytes(mapped.data[y * info.stride[0]:y * info.stride[0] + info.width * 3])
                    for y in range(info.height)]
        finally:
            buffer.unmap(mapped)
        return info.width, b"".join(rows)
    finally:
        if pipeline:
            pipeline.set_state(Gst.State.NULL)
        call(sc, session, f"{sc}.Session", "Stop")


def differing(frame, baseline):
    """Fraction of sampled pixels that clearly differ between two frames."""
    a, b = frame[1], baseline[1]
    samples = range(0, len(a) - 2, 3 * 7)
    return sum(1 for i in samples if max(abs(a[i + c] - b[i + c]) for c in range(3)) > 40) / len(samples)


def check_cast(name, frame, baseline, absent):
    """Checks the cast matches the bare desktop (`absent`) or clearly doesn't."""
    share = differing(frame, baseline)
    check(name, share < 0.005 if absent else share > 0.01, f"{share:.3f} differ")


def wait_for_typing(patched):
    """Waits for where typed text goes: the extension's prompt, or the card."""
    if patched:
        wait_for("the private prompt", lambda: shell_eval(PROMPT_OPEN))
    else:
        wait_for("the typing box to take focus", lambda: focus() == WM_CLASS)
    time.sleep(0.5)


KEY_TAB = 0xFF09
KEY_SPACE = 0x20


def setup_capture(env):
    """Runs --setup-capture and answers GNOME's screen picker with the
    keyboard, as a presenter would with the mouse: pick the screen, Share."""
    setup = subprocess.Popen([BINARY, "--setup-capture"], env=env, stdout=subprocess.PIPE,
                             stderr=subprocess.STDOUT, text=True)
    wait_for("the screen picker", lambda: focus() == "xdg-desktop-portal-gnome")
    time.sleep(1)
    # The keys that select the monitor and reach the Share button in
    # xdg-desktop-portal-gnome 50's dialog. Stop once the dialog closes.
    for keys in ([KEY_RETURN], [KEY_TAB, KEY_RETURN], [KEY_SPACE], [KEY_TAB, KEY_TAB, KEY_RETURN]):
        if setup.poll() is not None:
            break
        press_keys(keys)
        time.sleep(1.5)
    output = setup.communicate(timeout=TIMEOUT_S)[0]
    check("--setup-capture saves the screen choice", setup.returncode == 0, output.strip())
    result = run_command(env, "--check-capture")
    check("--check-capture captures with no dialog", result.returncode == 0,
          (result.stdout + result.stderr).strip())


def run_command(env, *args):
    return subprocess.run([BINARY, *args], env=env, timeout=TIMEOUT_S,
                          capture_output=True, text=True)


def main(mode):
    Gst.init(None)
    patched = mode == "patched"
    server = ThreadingHTTPServer(("127.0.0.1", 0), MockModel)
    threading.Thread(target=server.serve_forever, daemon=True).start()

    config_home = tempfile.mkdtemp()
    os.makedirs(f"{config_home}/presenter-assist", mode=0o700)
    Path(f"{config_home}/presenter-assist/config.json").write_text(json.dumps({
        "provider": "openai", "model": "mock", "apiKey": "",
        "baseUrl": f"http://127.0.0.1:{server.server_port}/v1", "hiddenFromCapture": True}))
    env = {**os.environ, "XDG_CONFIG_HOME": config_home,
           **{n: shell_eval(f"GLib.getenv('{n}')") for n in ("DISPLAY", "XAUTHORITY")}}
    env["XDG_SESSION_TYPE"] = "wayland"
    setup_capture(env)

    presented = subprocess.Popen(["gjs", "-m", str(Path(__file__).with_name("presented-window.js"))])
    overlay = None
    try:
        wait_for("the presented app to have focus", lambda: focus() == PRESENTED)
        time.sleep(0.5)
        baseline = capture()

        overlay = subprocess.Popen([BINARY], env=env, stderr=subprocess.PIPE, text=True)
        state = wait_for("the overlay window", overlay_state)
        time.sleep(1)
        state = overlay_state()
        check("the overlay is an XWayland window", state[4] is True, str(state))
        app = shell_eval(f"""Shell.WindowTracker.get_default().get_window_app(
            global.display.list_all_windows().find(w => w.get_wm_class() === '{WM_CLASS}'))?.get_id()""")
        check("GNOME matches the overlay to presenter-assist.desktop", app == "presenter-assist.desktop", str(app))
        check("the overlay stays above other windows", state[0] is True, str(state))
        check("the overlay is out of the taskbar, Alt+Tab and the overview", state[1] is True, str(state))
        check("showing the overlay took no focus", state[3] is False and focus() == PRESENTED,
              f"{state}, focus on {focus()}")
        lists = in_window_lists()
        check("the overlay is not in Alt+Tab's window list", lists[0] is False, str(lists))
        check("the overlay is not a running app in the dock or app switcher", lists[1] is False, str(lists))
        check("the overlay asks for no attention", lists[2] is False, str(lists))
        set_presented_fullscreen(True)
        time.sleep(0.5)
        check("the overlay stays above a fullscreen window", overlay_above_presented())
        check("a fullscreen window keeps its focus", focus() == PRESENTED, str(focus()))
        set_presented_fullscreen(False)
        check("a second start exits and leaves one overlay",
              run_command(env).returncode == 0 and
              shell_eval(f"global.display.list_all_windows().filter(w => w.get_wm_class() === '{WM_CLASS}').length") == 1)

        frame = capture()
        if patched:
            check("the overlay is capture excluded", state[2] == HIDDEN, str(state))
            check_cast("the overlay is absent from the cast", frame, baseline, absent=True)
            check("clicks pass through the overlay", not overlay_takes_pointer())
        else:
            check_cast("unhidden, the overlay shows in the cast", frame, baseline, absent=False)
            check("unhidden, the card takes clicks", overlay_takes_pointer())

        count = len(MockModel.requests)
        check("explain is accepted", run_command(env, "explain").returncode == 0)
        system, question, image = request_parts(next_request(count))
        check("explain sends the screen with the explain prompt",
              image and "presenting" in system and "Explain" in question, question)
        time.sleep(1)
        check("explaining took no focus", focus() == PRESENTED, str(focus()))

        count = len(MockModel.requests)
        run_command(env, "extract")
        system, question, image = request_parts(next_request(count))
        check("extract sends the screen with the extract prompt", image and "text" in system.lower(), system[:60])

        count = len(MockModel.requests)
        run_command(env, "ask")
        wait_for_typing(patched)
        if patched:
            check_cast("the prompt is absent from the cast", capture(), baseline, absent=True)
        type_text("what is this")
        system, question, image = request_parts(next_request(count))
        check("a typed question goes with the screen", image and question == "what is this", question)
        if patched:
            check("typing moved no focus", focus() == PRESENTED, str(focus()))
        else:
            wait_for("the focus to come back", lambda: focus() == PRESENTED, 5)
            check("the typing box gave the focus back", focus() == PRESENTED)

        count = len(MockModel.requests)
        run_command(env, "capture")
        time.sleep(1.5)
        check("capturing alone sends nothing", len(MockModel.requests) == count)
        run_command(env, "ask")
        wait_for_typing(patched)
        type_text("about the capture")
        system, question, image = request_parts(next_request(count))
        check("a question after capture goes with the held picture",
              image and question == "about the capture" and len(MockModel.requests) == count + 1, question)
        if not patched:
            wait_for("the focus to come back", lambda: focus() == PRESENTED, 5)
        # Handing the keyboard back unmaps the overlay for a moment.
        wait_for("the overlay to show again", lambda: overlay_state() is not None, 5)
        lists = in_window_lists()
        check("after every mode the overlay is still out of the window lists and asks for no attention",
              lists == [False, False, False], str(lists))

        count = len(MockModel.requests)
        run_command(env, "ask-only")
        wait_for_typing(patched)
        type_text("no screen")
        system, question, image = request_parts(next_request(count))
        check("ask-only sends no picture", not image and question == "no screen", question)

        check("quit is accepted", run_command(env, "quit").returncode == 0)
        try:
            code = overlay.wait(TIMEOUT_S)
        except subprocess.TimeoutExpired:
            code = None
        check("the overlay quits cleanly", code == 0, f"exit {code}")
        check("a command with no overlay running fails", run_command(env, "explain").returncode != 0)

        if patched:
            # The extension runs, but its list is empty: the overlay must not
            # believe it is hidden, and typing must use the card.
            subprocess.run(["gsettings", "set", "org.gnome.shell.extensions.hide-from-capture",
                            "hidden-apps", "[]"], check=True,
                           env={**os.environ, "GSETTINGS_SCHEMA_DIR": EXTENSION_SCHEMAS})
            overlay = subprocess.Popen([BINARY], env=env, stderr=subprocess.PIPE, text=True)
            wait_for("the overlay window", overlay_state)
            time.sleep(1)
            state = overlay_state()
            frame = capture()
            check("not on the extension's list, the overlay is not excluded", state[2] != HIDDEN, str(state))
            check_cast("not on the extension's list, the overlay shows in the cast", frame, baseline, absent=False)
            run_command(env, "ask")
            wait_for("the card's typing box to take focus", lambda: focus() == WM_CLASS)
            check("not on the extension's list, typing uses the card", not shell_eval(PROMPT_OPEN))
            press_keys([KEY_ESCAPE])
            wait_for("the focus to come back", lambda: focus() == PRESENTED, 5)
            run_command(env, "quit")
            overlay.wait(TIMEOUT_S)
    finally:
        if overlay and overlay.poll() is None:
            overlay.terminate()
        if overlay:
            err = overlay.communicate(timeout=10)[1]
            if err.strip():
                print("overlay stderr:\n" + err, flush=True)
        presented.terminate()
        presented.wait()
        server.shutdown()


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in ("stock", "patched"):
        sys.exit(__doc__)
    main(sys.argv[1])
    sys.exit(1 if check.failed else 0)
