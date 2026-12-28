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
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn find(class: &str) -> HWND {
    unsafe { FindWindowW(w(class).as_ptr(), null()) }
}
pub fn pid(h: HWND) -> u32 {
    let mut id = 0;
    unsafe {
        GetWindowThreadProcessId(h, &mut id);
    }
    id
}
pub fn tray() -> HWND {
    let h = find("Shell_TrayWnd");
    let id = pid(h);
    if id != 0 && id == pid(unsafe { GetShellWindow() }) {
        h
    } else {
        std::ptr::null_mut()
    }
}
pub fn prop(h: HWND, k: &str) -> usize {
    unsafe { GetPropW(h, w(k).as_ptr()) as usize }
}
pub fn set(h: HWND, k: &str, n: usize) -> bool {
    if h.is_null() {
        return false;
    }
    unsafe {
        if n == 0 {
            RemovePropW(h, w(k).as_ptr());
            true
        } else {
            SetPropW(h, w(k).as_ptr(), n as HANDLE) != 0
        }
    }
}
pub fn now() -> usize {
    unsafe { GetTickCount64() as usize }.max(1)
}
pub fn recent(h: HWND, k: &str) -> bool {
    let t = prop(h, k);
    t != 0 && now().saturating_sub(t) < 4000
}
pub fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h) != 0 }
}
// Only show the primary tray if we recorded that it was visible before the lease.
pub fn restore(owner: usize) -> bool {
    for _ in 0..15 {
        let h = tray();
        if h.is_null() {
            return false;
        }
        let lease = prop(h, LEASE);
        if lease == 0 || owner != 0 && owner != lease {
            return true;
        }
        unsafe {
            ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
        if visible(h) && prop(h, LEASE) == lease {
            set(h, LEASE, 0);
            return true;
        }
    }
    false
}
pub fn release() {
    let h = find(CLASS);
    if !h.is_null() {
        set(h, WANTED, 0);
    }
    restore(0);
}
