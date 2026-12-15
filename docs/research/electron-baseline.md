# The Electron version

Checked 15 December 2026.

- Measured in the same headless GNOME session as the Rust app (method in
  [../measurements.md](../measurements.md)): window in 266 ms, 233 MiB PSS
  over 6 processes, 275 MB installed, 126 MB AppImage.
- It has no command forwarding: a second start only shows the window, so
  shortcut-to-request time can't be measured from outside.
- **Not measured on the laptop desktop:** the owner's screen was locked
  during this work, so whether the Electron window runs on Wayland or
  XWayland there, and whether it stays on top, wasn't checked.
