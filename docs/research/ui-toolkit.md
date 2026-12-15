# UI toolkit

Checked 15 December 2026.

The window needs: an undecorated, transparent, always-on-top window on X11
(and Win32 and AppKit), click-through, a raw window handle for the
platform rules, and a small text UI (labels, a scrolling answer, a text box,
buttons).

**Chosen: eframe/egui 0.38** with only the `glow`, `x11` and
`default_fonts` features. It gives all of the above through winit 0.30:
`ViewportBuilder` sets transparency, decorations, always-on-top and the app
id; `ViewportCommand::MousePassthrough` calls winit's
`set_cursor_hittest`, which on X11 sets the Shape input region (read in
winit 0.30.13, `src/platform_impl/linux/x11/window.rs`). An immediate-mode
UI keeps the card's code in one small module that is redrawn from state.

**Measured:** the release binary is 8.3 MB at opt-level "s", starts in
under 100 ms and idles at 59 MiB PSS in the headless session (see
[../measurements.md](../measurements.md)).

**Not measured:** iced, Slint and plain winit with a hand-written renderer
were not built for comparison. They were set aside because egui already
met every requirement above and the measurement goals (much smaller and
lighter than Electron); this is a judgment, not a benchmark.
