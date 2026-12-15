//! Windows: WDA_EXCLUDEFROMCAPTURE leaves the window out of every capture
//! (Windows 10 2004 and later), with nothing drawn in its place.
//! WS_EX_NOACTIVATE keeps it from taking focus when clicked, and
//! WS_EX_TOOLWINDOW keeps it out of the taskbar and Alt+Tab.
#![allow(unsafe_code)] // Win32 calls on the overlay's own window handle.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, SetForegroundWindow, SetWindowDisplayAffinity,
    SetWindowLongPtrW, WDA_EXCLUDEFROMCAPTURE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

use crate::PlatformError;

fn hwnd(raw: isize) -> HWND {
    raw as HWND
}

pub fn prepare(raw: isize) {
    set_ex_style(raw, (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize, true);
}

pub fn exclude_from_capture(raw: isize) -> Result<(), PlatformError> {
    // SAFETY: `raw` is the live top-level window winit created for us.
    if unsafe { SetWindowDisplayAffinity(hwnd(raw), WDA_EXCLUDEFROMCAPTURE) } == 0 {
        return Err(PlatformError::new(
            "capture protection",
            std::io::Error::last_os_error(),
        ));
    }
    Ok(())
}

pub fn accept_focus(raw: isize, accept: bool) -> Result<(), PlatformError> {
    set_ex_style(raw, WS_EX_NOACTIVATE as isize, !accept);
    if accept {
        // SAFETY: as above.
        unsafe { SetForegroundWindow(hwnd(raw)) };
    }
    Ok(())
}

fn set_ex_style(raw: isize, bits: isize, on: bool) {
    // SAFETY: as above; GWL_EXSTYLE is a valid index for every window.
    unsafe {
        let style = GetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE);
        let style = if on { style | bits } else { style & !bits };
        SetWindowLongPtrW(hwnd(raw), GWL_EXSTYLE, style);
    }
}
