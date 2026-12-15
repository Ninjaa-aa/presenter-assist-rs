# Testing

Checked 15 December 2026.

- **Unit tests** (62): the core's rules and state machine, config and file
  storage, each provider against a local HTTP server, frame encoding, and
  the platform helpers.
- **Headless GNOME Shell 50** (`tests/gnome`): GNOME Shell runs with
  `--headless --virtual-monitor` in an Ubuntu 26.04 container with XWayland,
  PipeWire, WirePlumber and `xdg-desktop-portal-gnome`. The checks talk to
  Shell through `org.gnome.Shell.Eval` (`--unsafe-mode`) and record the
  screen through Mutter's ScreenCast API with GStreamer.
- **The portal picker** is answered with a virtual keyboard (Return, Tab
  and Return, Space, Tab Tab Return until it closes), so `--setup-capture`
  and silent captures are tested for real. D-Bus-activated services need
  `XDG_CURRENT_DESKTOP=GNOME` in the activation environment, or the portal
  doesn't offer ScreenCast.
- **The model API** is a small local server that records each request and
  answers in the OpenAI shape.
- **Patched mode** installs gnome-hide-from-capture's Mutter packages and
  extension, and adds the checks only they make possible: absent from the
  cast, click-through, the private prompt.
- **CI:** Linux (format, clippy, tests, release build, stock GNOME session),
  Windows and macOS runners (clippy and tests), and `cargo deny`. Patched
  mode isn't in CI, because it needs packages built from
  gnome-hide-from-capture.
