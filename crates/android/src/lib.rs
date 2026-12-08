//! The Android app: the desktop's launcher and play window
//! (`legaia-engine-shell`) under a `NativeActivity`, with a small Java
//! activity (`java/`) for what only Java reaches: the file picker, the share
//! sheet, the clipboard, vibration, audio focus and the input devices.
//!
//! The Java side forwards what Android reports as plain text lines
//! ([`wire`]); [`input`] makes controllers, keys and touches of them, so the
//! tables a handheld's buttons go through build and test on any host. The
//! JNI glue and `android_main` are Android-only.

pub mod input;
pub mod wire;

#[cfg(target_os = "android")]
mod app;
