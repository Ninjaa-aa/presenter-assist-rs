# Global shortcuts

Checked 15 December 2026.

- **GNOME:** custom keyboard shortcuts in
  `org.gnome.settings-daemon.plugins.media-keys`, one per command, each
  running `presenter-assist <command>` (`crates/pa-platform/src/gnome_shortcuts.rs`).
  `presenter-assist shortcuts install` adds them, keeping any the user
  already has, and reports clashes; `shortcuts remove` takes them away.
  The phone companion uses the same method on the owner's laptop
  (Ctrl+Alt+E), where it worked with no dialog or notification.
- **Not Ctrl+Alt+T:** Ubuntu opens a terminal on it, so typing a question
  is Ctrl+Alt+A.
- **Windows and macOS:** the `global-hotkey` crate 0.7, which registers
  system-wide hotkeys and delivers them on the UI thread
  (`crates/pa-platform/src/hotkeys.rs`).
- **The GlobalShortcuts portal** is the other GNOME option; see
  [portals.md](portals.md) for why it wasn't used.
- **Not tested here:** the headless session has no settings daemon, so the
  shortcuts themselves weren't pressed there; the test sends the same
  commands with `presenter-assist <command>`.
