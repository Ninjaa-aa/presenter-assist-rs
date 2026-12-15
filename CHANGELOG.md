# Changelog

## Unreleased

First Rust version, replacing the Electron app.

- Five modes: explain the screen, ask about it, capture then ask, extract
  its text, and ask without it; each by shortcut, command or button.
- Typed questions about the screen get a direct answer, not talking points.
- Linux: an X11 overlay (XWayland on GNOME) that stays above other windows
  and fullscreen ones, never takes focus, and stays out of Alt+Tab, the
  overview and the dock. With gnome-hide-from-capture (interface version
  2) it is left out of screen shares, and you type in a GNOME Shell text
  box without moving focus. It counts itself hidden only when the
  extension says it is on its list, and the card says when it isn't.
- Silent capture on GNOME through the ScreenCast portal after one screen
  pick (`--setup-capture`).
- GNOME keyboard shortcuts (`presenter-assist shortcuts install`), and
  commands from the terminal (`presenter-assist explain`).
- Windows: left out of captures with `WDA_EXCLUDEFROMCAPTURE`. macOS:
  `sharingType = .none`, which ScreenCaptureKit ignores since macOS 15.
- Providers: Anthropic, Gemini and OpenAI-compatible servers. Redirects
  aren't followed, so API keys stay with the configured address.
  A model that is busy for the moment (503, or Anthropic's 529) is asked
  once more before the error shows.
- `scripts/install-linux.sh` installs into `~/.local` without sudo.
- 8.3 MB binary; in the same test session it shows its window in under
  100 ms and idles at 59 MiB, against Electron's 266 ms and 233 MiB.
