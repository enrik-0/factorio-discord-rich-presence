//! Copying text to the clipboard, which is entirely platform-specific.

#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use linux::copy;
#[cfg(windows)]
pub use windows::copy;
