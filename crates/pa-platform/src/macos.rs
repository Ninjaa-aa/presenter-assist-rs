//! macOS: NSWindowSharingNone asks the system to leave the window out of
//! captures. Since macOS 15, ScreenCaptureKit-based apps can still capture
//! it, and Apple offers no replacement; the README says so.
#![allow(unsafe_code)] // AppKit calls on the overlay's own view.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_app_kit::{NSView, NSWindowSharingType};

use crate::PlatformError;

pub fn prepare(ns_view: NonNull<c_void>) -> Result<(), PlatformError> {
    // SAFETY: `ns_view` is the live NSView winit created; this runs on the
    // main thread, inside eframe's setup.
    let view: &NSView = unsafe { ns_view.cast().as_ref() };
    let window = view
        .window()
        .ok_or_else(|| PlatformError::new("capture protection", "the view has no window"))?;
    window.setSharingType(NSWindowSharingType::None);
    Ok(())
}
