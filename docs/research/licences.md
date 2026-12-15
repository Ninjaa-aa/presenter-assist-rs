# Licences

Checked 15 December 2026.

- The project is **MIT OR Apache-2.0**, the usual pair for Rust crates.
- `deny.toml` allows a fixed list of open licences (MIT, Apache-2.0, the
  BSD licences, ISC, Zlib, IJG and a few font and data licences), denies
  yanked crates and unknown sources, and runs as `cargo deny check` in CI.
  It passed locally with cargo-deny 0.22.3.
- **IJG** comes from `jpeg-encoder`, licensed `(MIT OR Apache-2.0) AND
  IJG`. The IJG licence is permissive; when only a binary is distributed,
  its documentation must say the software is based in part on the work of
  the Independent JPEG Group. The README carries that line.
- gnome-hide-from-capture is GPL-2.0-or-later, as a Mutter patch must be.
  The two only talk over D-Bus and through a WM class, so this licence isn't
  affected.
