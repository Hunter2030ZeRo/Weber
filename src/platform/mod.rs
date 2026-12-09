#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::*;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::*;

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod requests;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
compile_error!("Weber supports Linux Wayland, Windows and macOS");
#[cfg(all(not(target_os = "linux"), feature = "aot"))]
compile_error!("Hermes AOT building currently requires Linux");
