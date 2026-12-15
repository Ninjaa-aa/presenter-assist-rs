# Licences

Checked 15 December 2026.

- The project is **MIT OR Apache-2.0**, the usual pair for Rust crates.
- `deny.toml` allows a fixed list of open licences (MIT, Apache-2.0, the
  BSD licences, ISC, Zlib, MPL-2.0 and a few font and data licences),
  denies yanked crates and unknown sources, and runs as `cargo deny check`
  in CI.
- gnome-hide-from-capture is GPL-2.0-or-later, as a Mutter patch must be.
  The two only talk over D-Bus and through a WM class, so this licence isn't
  affected.
