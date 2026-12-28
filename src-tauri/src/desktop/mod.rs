//! The operating system's side: tray, windows, hotkeys, media keys, notifications.

pub(crate) mod appicon;
pub(crate) mod deskwall;
pub(crate) mod hotkeys;
#[cfg(target_os = "linux")]
pub(crate) mod inhibit;
#[cfg(windows)]
#[path = "inhibit_windows.rs"]
pub(crate) mod inhibit;
pub(crate) mod matugen;
pub(crate) mod media;
pub(crate) mod mini;
#[cfg(target_os = "linux")]
pub(crate) mod nativevideo;
#[cfg(windows)]
#[path = "nativevideo_windows.rs"]
pub(crate) mod nativevideo;
pub(crate) mod notify;
#[cfg(target_os = "windows")]
pub(crate) mod taskbar;
pub(crate) mod tray;
pub(crate) mod windowtitle;
