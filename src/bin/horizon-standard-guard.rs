#![windows_subsystem = "windows"]
#[path = "../taskbar.rs"]
mod taskbar;
use std::process::Command;
use taskbar::*;
use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--restore") {
        release();
        return;
    }
    let Some(id) = args.get(2).and_then(|n| n.parse::<u32>().ok()) else {
        return;
    };
    let app = find(CLASS);
    if id == 0 || pid(app) != id || prop(app, WANTED) == 0 {
        return;
    }
    // The relay exits before the monitor takes a lease, separating it from the GUI process tree.
    if args[1] == "--relay" {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).arg("--watch").arg(&args[2]).spawn();
        }
        return;
    }
    if args[1] != "--watch" {
        return;
    }
    let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, id) };
    if process.is_null() {
        return;
    }
    let owner = id as usize;
    let mut retries = 0;
    while unsafe { WaitForSingleObject(process, 150) } == WAIT_TIMEOUT && pid(app) == id {
        if !recent(app, UI) || !set(app, GUARD, now()) {
            set(app, WANTED, 0);
            break;
        }
        let h = tray();
        if h.is_null() {
            continue;
        }
        if prop(app, WANTED) == 0
            || (!visible(app) && prop(app, FULL) == 0)
            || unsafe { IsIconic(app) } != 0
        {
            restore(owner);
            retries = 0;
            continue;
        }
        if !visible(h) {
            retries = 0;
            continue;
        }
        if prop(h, LEASE) != owner && !set(h, LEASE, owner) {
            set(app, WANTED, 0);
            break;
        }
        if prop(app, WANTED) == 0 || !recent(app, UI) {
            restore(owner);
            continue;
        }
        unsafe {
            ShowWindowAsync(h, SW_HIDE);
        }
        retries += 1;
        if retries > 12 {
            set(app, WANTED, 0);
            break;
        }
    }
    restore(owner);
    if pid(app) == id {
        set(app, GUARD, 0);
    }
    unsafe {
        CloseHandle(process);
    }
}
