# Overlay windows on GNOME 50

Checked 15 December 2026 against Mutter 50.1 and GNOME Shell 50 source, and
by the headless GNOME session test (`tests/gnome`).

## Native Wayland or XWayland

GNOME's Wayland protocols give an ordinary client no way to stay above other
windows, to refuse keyboard focus, or to stay out of Alt+Tab, the overview
and the dock. Mutter supports the X11 equivalents for X11 clients, which
run on GNOME through XWayland. The overlay therefore runs as an X11 client:
`eframe` is built with only its `x11` feature, so winit can't choose
Wayland.

## What Mutter does with each X11 hint

- **Above:** `_NET_WM_STATE_ABOVE` puts a window that isn't maximized in
  Mutter's top layer, above normal and fullscreen windows. The session test
  makes the presented window fullscreen and checks the overlay is still
  stacked above it.
- **No focus:** WM_HINTS with `input = false` and no `WM_TAKE_FOCUS` means
  Mutter never focuses the window. The test checks the presented window
  keeps its focus while the overlay shows, captures and answers.
- **Window lists:** `_NET_WM_STATE_SKIP_TASKBAR` keeps a window out of
  Alt+Tab (GNOME Shell's `js/ui/altTab.js`, `getWindows()` filters
  `skip_taskbar`), out of the overview (`js/ui/workspace.js`), and makes the
  app not count as running in the dock, since `src/shell-app.c` counts only
  windows that don't skip the taskbar.
- **States are lost on unmap.** Hiding the window and showing it again
  brought it back into Alt+Tab and the dock in the stock session test.
  The app now writes the states again before every show, and the test
  checks the window lists after every mode.
- **Click-through:** Mutter reads an X11 window's Shape input region
  (`src/x11/window-x11.c`, `meta_window_x11_update_input_region`). An empty
  region becomes an empty input region, and
  `meta_surface_actor_pick` (`src/compositor/meta-surface-actor.c`) then
  picks nothing, so clicks reach the window behind. winit's
  `set_cursor_hittest(false)` sets exactly that. A report of click-through
  failing under XWayland on KDE
  ([GLFW forum](https://discourse.glfw.org/t/glfw-mouse-passthrough-not-working-under-xwayland/2624))
  doesn't apply to Mutter; the patched session test checks clicks pass
  through, using reactive picking as real pointer events do.
- **Transparency:** the card is drawn on a transparent window with a 32-bit
  visual; it shows in the stock session's screen cast with the desktop
  around it.

## Focus from an X11 client

An X11 client can't give focus to another app's Wayland window. When the
fallback typing box (no extension) is closed, the app unmaps its window for
100 ms: Mutter then focuses the previously focused window. The stock
session test checks focus returns to the presented app.
