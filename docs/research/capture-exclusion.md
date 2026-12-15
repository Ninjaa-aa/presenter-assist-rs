# Hiding from capture on Windows and macOS

Checked 15 December 2026. The GNOME side is gnome-hide-from-capture's work;
its notes are in that repository (`docs/research/other-platforms.md`).

- **Windows 10 2004 and later:** `SetWindowDisplayAffinity(hwnd,
  WDA_EXCLUDEFROMCAPTURE)`; the window is left out and what's behind shows.
  On older Windows it acts like `WDA_MONITOR` (a black area)
  ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)).
  The app also sets `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW`, so the window
  doesn't take focus or show in the taskbar (`crates/pa-platform/src/windows.rs`).
- **macOS:** `NSWindow.sharingType = .none` (`crates/pa-platform/src/macos.rs`).
  Since macOS 15, apps that capture through ScreenCaptureKit can still see
  such windows. An Apple engineer said there is no public API to prevent
  capture ([thread 792152](https://developer.apple.com/forums/thread/792152));
  a later thread reports the same on macOS 26 and Apple treats it as an
  enhancement request ([thread 859592](https://developer.apple.com/forums/thread/859592)).
  Most meeting apps on current macOS use ScreenCaptureKit, so the README
  says hiding on macOS is not reliable.
- **Not tested here:** neither has been run on a real machine with a
  meeting app.
