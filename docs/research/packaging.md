# Packaging

Checked 15 December 2026.

- **Linux:** `scripts/install-linux.sh` copies the binary to
  `~/.local/bin` and the desktop file to `~/.local/share/applications`,
  without sudo; `--remove` undoes it.
- **GLib ignores a desktop file whose `Exec` program isn't on the PATH.**
  Found in the session test: GNOME didn't match the window to the desktop
  file, and `GioUnix.DesktopAppInfo.new_from_filename` returned null for it
  until the program was on the PATH. `~/.local/bin` often isn't on GNOME's
  PATH until the next login, so the installer writes the binary's full path
  into `Exec`.
- **`StartupWMClass=presenter-assist`** makes GNOME map the X11 window
  (WM class `presenter-assist`) to `presenter-assist.desktop`; the session
  test checks this through Shell's window tracker.
- **Not built yet:** a .deb, an AppImage, a Windows installer and a signed
  macOS bundle. Flatpak was set aside: a sandboxed app would change how the
  portal sees it and how its X11 window and GNOME shortcuts work, and none
  of that was tested.
