use super::*;
pub fn open(target: &str) {
    unsafe {
        if ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as usize
            <= 32
        {
            MessageBoxW(
                null_mut(),
                wide(tr(
                    "Windows kunde inte öppna genvägen.",
                    "Windows could not open this shortcut.",
                ))
                .as_ptr(),
                wide("Horizon").as_ptr(),
                MB_OK | MB_ICONWARNING,
            );
        }
    }
}
pub struct Window {
    pub handle: HWND,
    pub pid: u32,
    pub name: String,

    pub icon: HICON,
}
pub unsafe extern "system" fn collect(h: HWND, v: LPARAM) -> i32 {
    let list = &mut *(v as *mut Vec<Window>);
    if IsWindowVisible(h) == 0
        || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
        || !GetWindow(h, GW_OWNER).is_null()
        || h == GetShellWindow()
    {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(
        h,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        4,
    );
    if cloaked != 0 {
        return 1;
    }
    let mut name = [0; 512];
    if GetWindowTextW(h, name.as_mut_ptr(), 512) == 0 {
        return 1;
    }
    let mut icon = 0usize;
    SendMessageTimeoutW(
        h,
        WM_GETICON,
        ICON_SMALL2 as usize,
        0,
        SMTO_ABORTIFHUNG,
        15,
        &mut icon,
    );
    if icon == 0 {
        icon = GetClassLongPtrW(h, GCLP_HICON)
    }
    let mut pid = 0;
    GetWindowThreadProcessId(h, &mut pid);
    list.push(Window {
        handle: h,
        pid,
        name: from(&name),

        icon: icon as HICON,
    });
    1
}
pub fn list() -> Vec<Window> {
    let mut v = vec![];
    unsafe {
        EnumWindows(Some(collect), &mut v as *mut _ as isize);
    }
    v
}

// Match the shortcut's executable or package ID, never a document or tab title.
pub(super) fn link_target(path: &str) -> Option<String> {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = link.cast().ok()?;
            file.Load(PCWSTR(wide(path).as_ptr()), STGM_READ).ok()?;
            let mut buf = [0; 4096];
            link.GetArguments(&mut buf).ok()?;
            // A document, a browser profile or a web app can share a host process.
            if from(&buf)
                .split_whitespace()
                .any(|arg| !arg.starts_with("--source-shortcut-location="))
            {
                return None;
            }
            buf.fill(0);
            link.GetPath(&mut buf, null_mut(), 0).ok()?;
            let exe = from(&buf);
            exe.to_lowercase().ends_with(".exe").then_some(exe)
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

pub(super) fn process_identity(h: HWND, packaged: bool) -> Option<String> {
    use windows_sys::Win32::{
        Storage::Packaging::Appx::GetApplicationUserModelId, System::Threading::*,
    };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0; 4096];
        let mut len = buf.len() as u32;
        let ok = if packaged {
            GetApplicationUserModelId(process, &mut len, buf.as_mut_ptr()) == 0
        } else {
            QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) != 0
        };
        CloseHandle(process);
        ok.then(|| from(&buf))
    }
}

pub fn running(path: &str, prior: HWND) -> Option<HWND> {
    let package = path.strip_prefix(r"shell:AppsFolder\");
    let key = if let Some(id) = package {
        id.to_owned()
    } else if path.to_lowercase().ends_with(".lnk") {
        link_target(path)?
    } else {
        path.to_owned()
    }
    .to_lowercase();
    let explorer = key.ends_with(r"\explorer.exe");
    list()
        .into_iter()
        .map(|w| w.handle)
        .filter(|&h| {
            if explorer {
                let mut class = [0; 80];
                unsafe {
                    GetClassNameW(h, class.as_mut_ptr(), 80);
                }
                if !matches!(from(&class).as_str(), "CabinetWClass" | "ExploreWClass") {
                    return false;
                }
            }
            process_identity(h, package.is_some()).is_some_and(|id| id.to_lowercase() == key)
        })
        .min_by_key(|&h| (h != prior, unsafe { IsIconic(h) != 0 }))
}

#[test]
#[ignore = "requires an open app and the matching Start shortcut"]
fn dock_matches_running_window() {
    let path = std::env::var("HORIZON_TEST_TARGET").unwrap();
    let h = std::env::var("HORIZON_TEST_HWND")
        .unwrap()
        .parse::<usize>()
        .unwrap() as HWND;
    assert_eq!(running(&path, h), Some(h));
    assert_eq!(running(r"shell:AppsFolder\Missing.Package!App", h), None);
}
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn dock_toggle_roundtrip() {
    unsafe {
        let exe = std::env::current_exe().unwrap();
        let path = exe.to_str().unwrap();
        let make = || {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                wide("STATIC").as_ptr(),
                wide("Horizon dock test").as_ptr(),
                WS_POPUP | WS_VISIBLE,
                -10000,
                -10000,
                64,
                64,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null_mut()),
                null_mut(),
            )
        };
        let first = make();
        let second = make();
        assert!(!first.is_null() && !second.is_null());
        for h in [first, second] {
            let target = running(path, h).unwrap();
            assert_eq!(target, h);
            assert!(should_minimize(target, h, IsIconic(target) != 0));
            ShowWindowAsync(target, SW_MINIMIZE);
            let mut msg = MSG::default();
            let pump = |msg: &mut MSG| {
                while PeekMessageW(msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(msg);
                }
            };
            pump(&mut msg);
            assert_ne!(IsIconic(h), 0);
            assert!(!should_minimize(h, h, IsIconic(h) != 0));
            focus(h);
            pump(&mut msg);
            assert_eq!(IsIconic(h), 0);
        }
        DestroyWindow(first);
        DestroyWindow(second);
    }
}
// Store apps have stable application IDs but often no Start Menu shortcut.
fn packaged_apps() -> windows::core::Result<Vec<(String, String)>> {
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
        KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
        unsafe {
            let ptr = item.GetDisplayName(kind).ok()?;
            let value = ptr.to_string().ok();
            CoTaskMemFree(Some(ptr.0.cast()));
            value.filter(|v| !v.trim().is_empty())
        }
    }
    let mut apps = Vec::new();
    unsafe {
        // A pre-existing MTA can also enumerate items. Only balance our own init.
        let _apartment = CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .is_ok()
            .then(|| Apartment);
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut slot = [None];
            items.Next(&mut slot, None)?;
            let Some(item) = &slot[0] else { break };
            let Some(id) = name(item, SIGDN_PARENTRELATIVEPARSING) else {
                continue;
            };
            if id.contains('!') && !id.contains([':', '/', '\\']) {
                if let Some(label) = name(item, SIGDN_NORMALDISPLAY) {
                    apps.push((label, format!(r"shell:AppsFolder\{id}")));
                }
            }
        }
    }
    Ok(apps)
}

#[cfg(test)]
#[test]
#[ignore = "requires an interactive Windows shell and installed app"]
fn registered_app_in_menu() {
    let id = std::env::var("HORIZON_TEST_APP_ID").unwrap();
    let label = std::env::var("HORIZON_TEST_APP_NAME").unwrap();
    let target = format!(r"shell:AppsFolder\{id}");
    let apps = packaged_apps().unwrap();
    println!("Packaged apps: {}", apps.len());
    assert!(apps.contains(&(label.clone(), target.clone())));
    assert!(menu().contains(&(label, target)));
}

pub fn menu() -> Vec<(String, String)> {
    fn scan(dir: PathBuf, l: &mut Vec<(String, String)>, depth: u8) {
        if depth > 7 {
            return;
        }
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_symlink() {
                    continue;
                }
                if p.is_dir() {
                    scan(p, l, depth + 1)
                } else if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("lnk")) {
                    let n = p.file_stem().unwrap().to_string_lossy().to_string();
                    l.push((n, p.to_string_lossy().to_string()))
                }
            }
        }
    }
    let mut v = vec![];
    for var in ["APPDATA", "ProgramData"] {
        scan(
            PathBuf::from(std::env::var_os(var).unwrap())
                .join(r"Microsoft\Windows\Start Menu\Programs"),
            &mut v,
            0,
        )
    }
    if let Ok(packaged) = packaged_apps() {
        v.extend(packaged);
    }
    v.sort_by_key(|x| x.0.to_lowercase());
    v.dedup_by(|a, b| a.0 == b.0);
    for (name, target) in [
        (
            tr("Utforskaren", "File Explorer"),
            r"C:\Windows\explorer.exe",
        ),
        (tr("Inställningar", "Settings"), "ms-settings:"),
        (
            tr("Aktivitetshanteraren", "Task Manager"),
            r"C:\Windows\System32\Taskmgr.exe",
        ),
        (
            tr("Kalkylatorn", "Calculator"),
            r"C:\Windows\System32\calc.exe",
        ),
        (
            tr("Anteckningar", "Notepad"),
            r"C:\Windows\System32\notepad.exe",
        ),
    ] {
        v.retain(|(label, path)| !path.starts_with("shell:AppsFolder") || label != name);
        v.insert(0, (name.into(), target.into()))
    }
    v
}
pub unsafe fn focus(h: HWND) {
    if IsWindow(h) != 0 {
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}
pub unsafe fn preview(dest: HWND, src: HWND, mut rect: RECT) -> isize {
    let mut id = 0;
    if DwmRegisterThumbnail(dest, src, &mut id) != 0 {
        return 0;
    }
    let mut sz = SIZE::default();
    if DwmQueryThumbnailSourceSize(id, &mut sz) == 0 && sz.cx > 0 && sz.cy > 0 {
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let k = (w as f64 / sz.cx as f64).min(h as f64 / sz.cy as f64);
        let (dx, dy) = (
            (w - (sz.cx as f64 * k) as i32) / 2,
            (h - (sz.cy as f64 * k) as i32) / 2,
        );
        rect.left += dx;
        rect.right -= dx;
        rect.top += dy;
        rect.bottom -= dy;
    }
    let mut p = DWM_THUMBNAIL_PROPERTIES::default();
    p.dwFlags = DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY;
    p.fVisible = 1;
    p.opacity = 255;
    p.rcDestination = rect;
    if DwmUpdateThumbnailProperties(id, &p) != 0 {
        DwmUnregisterThumbnail(id);
        return 0;
    }
    id
}
