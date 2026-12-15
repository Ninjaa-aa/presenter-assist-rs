# Decisions

Each entry gives the choice, the options weighed and why. The owner asked for
the work to go ahead without questions, so every choice here was made in the
project and is open to change. Research behind them is in
[research/](research/).

## Repository and licence

- **A new public repository, `presenter-assist-rs`.** The Electron app stays
  where it is, private and unchanged. Options were making the Electron repo
  public with its history, or a new repo; a new one keeps the old history and
  any keys it might have seen out of public view.
- **MIT OR Apache-2.0.** The usual pair for Rust, and every dependency fits
  it (checked with `cargo deny`, see `deny.toml`).

## Toolchain and versions

- **Rust 1.100.1, edition 2024, pinned in `rust-toolchain.toml`.** Builds
  run in an Ubuntu 26.04 LTS image (`ci/Dockerfile`), so the host needs only
  Docker and binaries match the LTS libraries they run against.
- **Stable crate releases only**, and the fewest features that work (for
  example `eframe` with `glow` and `x11` only, `ureq` with `rustls`).

## Structure

- **Six crates, one job each.**
  - `pa-core`: the rules. Requests, prompts, config rules and the overlay
    state machine. No I/O, so every rule has a plain unit test.
  - `pa-store`: files. Config and the saved screen choice.
  - `pa-providers`: the model APIs, on one shared HTTP layer, so timeouts and
    error messages are written once.
  - `pa-capture`: screen capture, one encoder shared by every platform.
  - `pa-platform`: what differs by desktop. Commands and shortcuts, one
    running instance, window rules, the private prompt client.
  - `presenter-assist`: the app. It turns the core's effects into window
    changes and draws the card.
- The core decides and returns effects; the app applies them. That keeps the
  rules testable without a window.

## The Linux window

- **X11 through XWayland, not native Wayland.** GNOME gives Wayland clients
  no way to stay above other windows, refuse focus, or stay out of the
  window lists. X11 clients get all three with standard hints, and Mutter
  honours them (see [research/linux-overlay-window.md](research/linux-overlay-window.md)).
  `eframe` is built with the `x11` feature only, so it can't pick Wayland by
  accident.
- **Window rules:** WM_HINTS `input=false` (never focused),
  `_NET_WM_STATE_ABOVE`, `_NET_WM_STATE_SKIP_TASKBAR` and `SKIP_PAGER`.
  Mutter drops these states when a window unmaps, so the app writes them
  again before every show. The headless GNOME test caught this.
- **Click-through** is an empty X Shape input region (winit's
  `set_cursor_hittest(false)`). Mutter picks X11 windows by that region, so
  pointer events reach the window behind. The test checks it with reactive
  picking, as real clicks use.
- **No hover to make the card clickable.** With an empty input region the
  window gets no pointer motion, so it can't notice the pointer arriving.
  Ctrl+Alt+Space switches click modes instead, the same on every system.
- **WM class `presenter-assist`**, so gnome-hide-from-capture's list entry
  and the desktop file (`StartupWMClass=presenter-assist`) both match.

## Hiding from screen shares

- **Windows:** `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`.
- **macOS:** `NSWindow.sharingType = .none`. Since macOS 15, apps that
  capture through ScreenCaptureKit can still see such windows, and Apple
  gives no public replacement. The README says so.
- **GNOME:** the app can't hide itself; gnome-hide-from-capture does, for
  windows whose WM class is on its list. At start the app asks the
  extension's `Hides("presenter-assist")`. It counts itself hidden only
  when the answer is yes; otherwise the card says it isn't hidden and
  why (extension not running, or the app not on its list, which starts
  empty), and typing falls back to the card.
- **Windows and macOS:** the window is excluded only when
  `hiddenFromCapture` is on, and counts as hidden only if the system call
  succeeded; a failure shows on the card.
- **`hiddenFromCapture` defaults to true.** A presenter who installs this
  wants the overlay kept out of shares; turning it off is the exception.

## Typing without moving focus

- **On GNOME with gnome-hide-from-capture: its private prompt.** GNOME Shell
  draws a text box, left out of screen casts, and takes keys through Clutter
  key focus, without a grab. Wayland keyboard focus follows the focused
  window only, so the presented app keeps its focus, its active title bar
  and its place in the dock, and gets no keyboard leave. The prompt is
  unpickable, so the pointer passes over it. Only a process that owns a
  hidden window may call it.
- **Elsewhere: the card's own typing box.** It takes focus while you type,
  which viewers can notice. On X11 it then unmaps for 100 ms: an X11 client
  can't focus another app's Wayland window, but Mutter focuses the previous
  window when the focused one unmaps.

## Shortcuts

- **Defaults:** Ctrl+Alt+Enter explain, Ctrl+Alt+A ask, Ctrl+Alt+Shift+A
  ask without the screen, Ctrl+Alt+C capture and hold, Ctrl+Alt+X extract,
  Ctrl+Alt+Space click mode, Ctrl+Alt+H card, Ctrl+Alt+Q quit.
- **Ctrl+Alt+A, not Ctrl+Alt+T,** because Ubuntu opens a terminal on
  Ctrl+Alt+T.
- **GNOME: custom shortcuts through `gsettings`**, each running
  `presenter-assist <command>`. The GlobalShortcuts portal works for apps
  installed from Flathub; a plain binary may have to register first, and
  GNOME asks the user to confirm. Custom shortcuts need neither, and the
  phone companion already uses them on the owner's laptop.
- **Windows and macOS: the `global-hotkey` crate.**

## One instance and commands

- **Linux and macOS:** a lock file and a Unix socket in a private folder
  (mode 700). `presenter-assist explain` and the GNOME shortcuts send a
  command over it; a second start shows the running card and exits.
- **Windows:** one instance through the lock; commands come from the
  hotkeys. Command forwarding there isn't built (no need without
  `gsettings`-style shortcuts).

## Screen capture

- **GNOME: the ScreenCast portal, with a saved screen choice.** The owner
  picks the screen once (`--setup-capture`); later captures restore that
  choice with no dialog. If GNOME shows the picker anyway, the app closes it
  after 2 s and says to run setup again.
- **The portal through `zbus` directly, not `ashpd`.** Only a handful of
  calls are needed. They run on the capture worker under `async-io`'s small
  `block_on`, so there is no Tokio runtime in the binary.
- **One frame from PipeWire, then scaled to at most 1568 px wide and
  encoded as JPEG**, in one encoder shared with X11, Windows and macOS.
- **X11 and other desktops:** the root window, cropped to the primary
  output. **Windows and macOS:** `xcap`.

## Model APIs

- **`ureq` with `rustls`**, blocking. One request at a time from a worker
  thread needs no async runtime, which keeps the binary small.
- **Prompts:** the explain prompt is the Electron version's, word for word.
  Typed questions get their own prompt, because the explain format (two
  sentences and talking points) didn't answer them. A real Gemini test
  asked for a slide's title got talking points instead; with the question
  prompt it answers with the title.

## Release build

- **`lto = "fat"`, one codegen unit, `panic = "abort"`, stripped.**
  Optimisation level: see [measurements.md](measurements.md).

## Testing

- **Unit tests** for every rule in the core and store, and the providers
  against a local HTTP server.
- **A headless GNOME Shell 50 session in Docker** (`tests/gnome`), with
  XWayland, PipeWire and the screen-sharing portal. It answers the portal's
  picker with a virtual keyboard, so setup and capture are tested for real.
  Stock mode runs in CI; patched mode needs gnome-hide-from-capture's
  packages and runs locally.
