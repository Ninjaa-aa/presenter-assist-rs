# Capture on X11, Windows and macOS

Checked 15 December 2026.

- **X11** (and X11 sessions of other desktops): `x11rb` reads the root
  window with GetImage, cropped to the RandR primary output
  (`crates/pa-capture/src/x11.rs`). On GNOME Wayland this can't see Wayland
  windows: in the headless session GetImage on the root failed with a
  Match error, which is why GNOME uses the portal.
- **Windows and macOS:** the `xcap` crate 0.8 (`crates/pa-capture/src/native.rs`).
  On macOS the user has to grant Screen Recording permission the first time.
- **Scale:** every source goes through the same encoder, which scales to at
  most 1568 px wide (enough for models to read slide text) and encodes
  JPEG. A HiDPI screen of 3072x1920 became 1568x980.
- **Not tested here:** the Windows and macOS capture paths compile and pass
  clippy in CI, but no capture has been run on a real Windows or Mac.
