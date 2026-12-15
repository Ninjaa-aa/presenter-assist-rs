//! Prepares the overlay's window on each platform, through its raw handle.

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::PlatformError;

/// The overlay window after its platform settings are applied.
#[derive(Debug)]
pub struct OverlayWindow {
    #[cfg(target_os = "linux")]
    x11: crate::x11_window::X11Window,
    #[cfg(windows)]
    hwnd: isize,
    #[cfg(target_os = "macos")]
    ns_view: std::ptr::NonNull<std::ffi::c_void>,
}

impl OverlayWindow {
    /// Keeps the window out of the keyboard focus and the window lists.
    pub fn prepare(target: &impl HasWindowHandle) -> Result<Self, PlatformError> {
        let handle = target
            .window_handle()
            .map_err(|e| PlatformError::new("window handle", e))?;
        match handle.as_raw() {
            #[cfg(target_os = "linux")]
            RawWindowHandle::Xlib(h) => Self::linux(
                u32::try_from(h.window).map_err(|e| PlatformError::new("window handle", e))?,
            ),
            #[cfg(target_os = "linux")]
            RawWindowHandle::Xcb(h) => Self::linux(h.window.get()),
            #[cfg(windows)]
            RawWindowHandle::Win32(h) => {
                crate::windows::prepare(h.hwnd.get());
                Ok(Self { hwnd: h.hwnd.get() })
            }
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(h) => Ok(Self { ns_view: h.ns_view }),
            other => Err(PlatformError::new(
                "window handle",
                format!("unsupported window system: {other:?}"),
            )),
        }
    }

    #[cfg(target_os = "linux")]
    fn linux(window: u32) -> Result<Self, PlatformError> {
        let x11 = crate::x11_window::X11Window::new(window)?;
        x11.harden()?;
        Ok(Self { x11 })
    }

    /// Asks Windows or macOS to leave the window out of screen captures. On
    /// Linux that is gnome-hide-from-capture's job, so this fails there.
    pub fn exclude_from_capture(&self) -> Result<(), PlatformError> {
        #[cfg(windows)]
        return crate::windows::exclude_from_capture(self.hwnd);
        #[cfg(target_os = "macos")]
        return crate::macos::exclude_from_capture(self.ns_view);
        #[cfg(not(any(windows, target_os = "macos")))]
        Err(PlatformError::new(
            "capture protection",
            "on Linux, gnome-hide-from-capture hides the window",
        ))
    }

    /// Call just before showing the window again: on X11 the window manager
    /// forgets a hidden window's states (above, out of the window lists).
    pub fn before_show(&self) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        return self.x11.harden();
        #[cfg(not(target_os = "linux"))]
        Ok(())
    }

    /// Lets the window take the keyboard for the typing box, or gives it
    /// back. Used only where there is no private prompt.
    pub fn accept_focus(&self, accept: bool) -> Result<(), PlatformError> {
        #[cfg(target_os = "linux")]
        return self.x11.accept_focus(accept);
        #[cfg(windows)]
        return crate::windows::accept_focus(self.hwnd, accept);
        #[cfg(target_os = "macos")]
        {
            let _ = accept;
            Ok(())
        }
    }
}
