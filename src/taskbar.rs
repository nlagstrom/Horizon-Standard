//! Session-only taskbar lease. The UI never hides Explorer itself.
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*, System::SystemInformation::GetTickCount64, UI::WindowsAndMessaging::*,
};
pub const WANTED: &str = "HorizonStandard.Replace.1";
pub const FULL: &str = "HorizonStandard.Fullscreen.1";
pub const UI: &str = "HorizonStandard.UiTick.1";
pub const GUARD: &str = "HorizonStandard.GuardTick.1";
pub const LEASE: &str = "HorizonStandard.HiddenBy.1";
pub const CLASS: &str = "StandardFloat01";
include!("lease_core.rs");
