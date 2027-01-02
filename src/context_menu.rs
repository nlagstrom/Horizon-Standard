use super::*;

enum Action {
    Open,
    Focus,
    Minimize,
    Maximize,
    Restore,
    EndTask,
    Close,
    Browser(&'static [&'static str]),
    Pin,
    Settings,
}

fn browser_tasks(exe: &str) -> Vec<(&'static str, Action)> {
    let name = exe.rsplit('\\').next().unwrap_or("").to_ascii_lowercase();
    let tab = tr("Ny flik", "New tab");
    let window = tr("Nytt fönster", "New window");
    let private = tr("Nytt privat fönster", "New private window");
    use Action::Browser;
    match name.as_str() {
        "chrome.exe" | "brave.exe" => vec![
            (tab, Browser(&["chrome://newtab/"])),
            (window, Browser(&["--new-window", "chrome://newtab/"])),
            (
                if name == "chrome.exe" {
                    tr("Nytt inkognitofönster", "New Incognito window")
                } else {
                    private
                },
                Browser(&["--incognito", "--new-window", "chrome://newtab/"]),
            ),
        ],
        "msedge.exe" => vec![
            (tab, Browser(&["edge://newtab/"])),
            (window, Browser(&["--new-window", "edge://newtab/"])),
            (
                tr("Nytt InPrivate-fönster", "New InPrivate window"),
                Browser(&["--inprivate", "--new-window", "edge://newtab/"]),
            ),
        ],
        "firefox.exe" => vec![
            (tab, Browser(&["-new-tab", "about:newtab"])),
            (window, Browser(&["-new-window", "about:newtab"])),
            (private, Browser(&["-private-window"])),
        ],
        _ => vec![],
    }
}

struct Popup(HMENU);
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.0);
        }
    }
}

fn choose(owner: HWND, title: &str, rows: Vec<(&str, Action)>, top: bool) -> Option<Action> {
    unsafe {
        let handle = CreatePopupMenu();
        if handle.is_null() {
            return None;
        }
        let menu = Popup(handle);
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        AppendMenuW(
            menu.0,
            MF_STRING | MF_GRAYED,
            0,
            wide(&title.replace('&', "&&")).as_ptr(),
        );
        for (i, (label, action)) in rows.iter().enumerate() {
            if i == 0
                || matches!(action, Action::Settings | Action::Pin | Action::EndTask)
                || (!matches!(action, Action::Browser(_))
                    && matches!(rows[i - 1].1, Action::Browser(_)))
            {
                AppendMenuW(menu.0, MF_SEPARATOR, 0, std::ptr::null());
            }
            if AppendMenuW(menu.0, MF_STRING, i + 1, wide(label).as_ptr()) == 0 {
                return None;
            }
        }
        SetForegroundWindow(owner);
        let align = if top { TPM_TOPALIGN } else { TPM_BOTTOMALIGN };
        let selected = TrackPopupMenuEx(
            menu.0,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_CENTERALIGN | align,
            pt.x,
            pt.y,
            owner,
            std::ptr::null(),
        );
        PostMessageW(owner, WM_NULL, 0, 0);
        rows.into_iter()
            .nth((selected as usize).checked_sub(1)?)
            .map(|row| row.1)
    }
}

fn same_window(h: HWND, pid: u32) -> bool {
    let mut current = 0;
    unsafe { GetWindowThreadProcessId(h, &mut current) != 0 && current == pid && pid != 0 }
}

// Keep a handle while the menu is open. Never look up a new process by
// name or terminate a different instance if the window closes meanwhile.
struct Task(HANDLE, u32);
impl Drop for Task {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

impl Task {
    fn for_window(h: HWND, pid: u32) -> Option<Self> {
        if !same_window(h, pid) || pid == std::process::id() {
            return None;
        }
        use windows_sys::Win32::System::Threading::*;
        unsafe {
            let handle = OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                0,
                pid,
            );
            if handle.is_null() {
                return None;
            }
            let task = Self(handle, pid);
            let mut critical = 1;
            if IsProcessCritical(handle, &mut critical) == 0
                || critical != 0
                || !same_window(h, pid)
            {
                return None;
            }
            let image = apps::process_identity(h, false)?.to_lowercase();
            if image.is_empty()
                || matches!(
                    image.rsplit('\\').next()?,
                    "explorer.exe"
                        | "applicationframehost.exe"
                        | "shellexperiencehost.exe"
                        | "startmenuexperiencehost.exe"
                        | "sihost.exe"
                        | "dwm.exe"
                        | "winlogon.exe"
                        | "horizon-guard.exe"
                        | "horizon-standard-guard.exe"
                )
            {
                return None;
            }
            Some(task)
        }
    }

    fn end(&self, h: HWND) -> bool {
        same_window(h, self.1)
            && unsafe { windows_sys::Win32::System::Threading::TerminateProcess(self.0, 1) != 0 }
    }
}

fn listed_window(wins: &[apps::Window], id: i32) -> Option<&apps::Window> {
    let w = wins.get((id - 1000) as usize)?;
    same_window(w.handle, w.pid).then_some(w)
}

pub(super) fn close_row(wins: &[apps::Window], id: i32) -> bool {
    listed_window(wins, id).is_some_and(|w| unsafe { PostMessageW(w.handle, WM_CLOSE, 0, 0) != 0 })
}

impl Horizon {
    pub(super) fn prune_closed_windows(&mut self) {
        let count = self.wins.len();
        let selected = self.wins.get(self.preview).map(|w| w.handle);
        self.wins
            .retain(|w| same_window(w.handle, w.pid) && unsafe { IsWindowVisible(w.handle) != 0 });
        if self.wins.len() != count {
            self.release();
            self.offset = self.offset.min(self.wins.len().saturating_sub(6));
            self.preview = self
                .wins
                .iter()
                .position(|w| Some(w.handle) == selected)
                .unwrap_or(self.preview.min(self.wins.len().saturating_sub(1)));
            self.hover = 0;
            self.dirty = true;
        }
    }

    fn shortcut_for_window(&self, h: HWND, exe: &str) -> String {
        let package = apps::process_identity(h, true).map(|id| format!(r"shell:AppsFolder\{id}"));
        let pins = self.pins();
        let mut paths: Vec<_> = self.menu.iter().map(|(_, p)| p).collect();
        paths.sort_by_key(|p| !pins.contains(p));
        if let Some(id) = package {
            if let Some(p) = paths.iter().find(|p| p.eq_ignore_ascii_case(&id)) {
                return p.to_string();
            }
        }
        if !exe.is_empty() {
            for path in paths {
                if path.eq_ignore_ascii_case(exe)
                    || (path.to_lowercase().ends_with(".lnk")
                        && apps::link_target(path).is_some_and(|p| p.eq_ignore_ascii_case(exe)))
                {
                    return path.clone();
                }
            }
        }
        String::new()
    }

    pub(super) fn context_target(&self, id: i32) -> Option<(String, String)> {
        if id >= 2000 && (self.dock.open || matches!(self.page, 1 | 5)) {
            return self.menu.get((id - 2000) as usize).cloned();
        }
        if id == 14 && (self.dock.open || self.page == 6) {
            return Some((
                tr("Utforskaren", "File Explorer").into(),
                r"C:\Windows\explorer.exe".into(),
            ));
        }
        if (440..=442).contains(&id) {
            let binding = self.cfg["bindings"][(id - 440).to_string()].as_str()?;
            return self.menu.iter().find(|p| p.1 == binding).cloned();
        }
        #[cfg(horizon_addons)]
        if let Some(item) = self.extra_context(id) {
            return Some(item);
        }
        None
    }

    pub fn context_menu(&mut self, id: i32) {
        let listed = self.page == 2 && (1000..2000).contains(&id);
        let (name, path, exe, target, pid) = if listed {
            // Both the row and its preview refer to one exact window, even
            // when multiple windows share the same executable and title.
            let Some(w) = listed_window(&self.wins, id) else {
                self.go(2);
                return;
            };
            let exe = apps::process_identity(w.handle, false).unwrap_or_default();
            let path = self.shortcut_for_window(w.handle, &exe);
            (
                w.name.chars().take(55).collect(),
                path,
                exe,
                Some(w.handle),
                w.pid,
            )
        } else {
            let Some((name, path)) = self.context_target(id) else {
                self.go(8);
                return;
            };
            let exe = if path.to_lowercase().ends_with(".lnk") {
                apps::link_target(&path).unwrap_or_default()
            } else {
                path.clone()
            };
            let target = apps::running(&path, self.prior);
            let mut owner_pid = 0;
            if let Some(h) = target {
                unsafe {
                    GetWindowThreadProcessId(h, &mut owner_pid);
                }
            }
            (name, path, exe, target, owner_pid)
        };
        let mut rows = browser_tasks(&exe);
        if let Some(h) = target {
            rows.push((tr("Visa fönster", "Show window"), Action::Focus));
            if unsafe { IsIconic(h) } == 0 {
                rows.push((tr("Minimera", "Minimize"), Action::Minimize));
            }
            if listed {
                if unsafe { IsZoomed(h) != 0 || IsIconic(h) != 0 } {
                    rows.push((tr("Återställ", "Restore"), Action::Restore));
                }
                if unsafe {
                    IsZoomed(h) == 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_MAXIMIZEBOX != 0
                } {
                    rows.push((tr("Maximera", "Maximize"), Action::Maximize));
                }
            }
        }
        if rows.is_empty() {
            rows.push((tr("Öppna", "Open"), Action::Open));
        } else if id == 14 || (listed && exe.eq_ignore_ascii_case(r"C:\Windows\explorer.exe")) {
            rows.push((tr("Nytt fönster", "New window"), Action::Open));
        }
        let mut pins = self.pins();
        let pinned = pins.contains(&path);
        if self.menu.iter().any(|entry| entry.1 == path) {
            rows.push((
                if pinned {
                    tr("Ta bort från Favoriter", "Unpin from Favorites")
                } else {
                    tr("Fäst i Favoriter", "Pin to Favorites")
                },
                Action::Pin,
            ));
        }
        rows.push((
            tr("Horizon-inställningar", "Horizon settings"),
            Action::Settings,
        ));
        let task = target.and_then(|h| Task::for_window(h, pid));
        if task.is_some() {
            rows.push((tr("Avsluta aktivitet", "End task"), Action::EndTask));
        }
        if target.is_some() {
            rows.push((tr("Stäng fönster", "Close window"), Action::Close));
        }
        let selected = choose(self.h, &name, rows, self.top());
        self.dirty = true;
        self.hover = 0;
        match selected {
            None => (),
            Some(Action::EndTask) => {
                if let (Some(task), Some(h)) = (task, target) {
                    if task.end(h) {
                        self.prior = null_mut();
                        if !listed {
                            self.go(0);
                        }
                    } else if same_window(h, pid) {
                        unsafe {
                            MessageBoxW(
                                self.h,
                                wide(tr(
                                    "Kunde inte avsluta aktiviteten.",
                                    "Could not end the task.",
                                ))
                                .as_ptr(),
                                wide(PRODUCT).as_ptr(),
                                MB_OK | MB_ICONWARNING,
                            );
                        }
                    }
                }
            }
            Some(Action::Settings) => self.go(8),
            Some(Action::Open) => self.launch(if listed { &exe } else { &path }),
            Some(Action::Pin) => {
                if pinned {
                    pins.retain(|p| p != &path)
                } else {
                    pins.push(path)
                }
                self.save_pins(pins);
                self.go(self.page);
            }
            Some(Action::Browser(args)) => {
                self.go(0);
                // Only fixed switches, passed directly to the selected browser.
                if std::process::Command::new(exe).args(args).spawn().is_err() {
                    unsafe {
                        MessageBoxW(
                            self.h,
                            wide(tr(
                                "Det gick inte att starta webbläsaren.",
                                "Could not start the browser.",
                            ))
                            .as_ptr(),
                            wide(PRODUCT).as_ptr(),
                            MB_OK | MB_ICONWARNING,
                        );
                    }
                }
            }
            Some(
                action @ (Action::Minimize
                | Action::Focus
                | Action::Maximize
                | Action::Restore
                | Action::Close),
            ) => {
                let Some(h) = target else { return };
                self.go(0);
                unsafe {
                    if !same_window(h, pid) {
                        return;
                    }
                    if matches!(action, Action::Close) {
                        // Let the application handle unsaved work and cancellation.
                        PostMessageW(h, WM_CLOSE, 0, 0);
                    } else if matches!(action, Action::Minimize) {
                        ShowWindowAsync(h, SW_MINIMIZE);
                        self.prior = null_mut();
                    } else {
                        match action {
                            Action::Maximize | Action::Restore => {
                                ShowWindowAsync(
                                    h,
                                    if matches!(action, Action::Maximize) {
                                        SW_MAXIMIZE
                                    } else {
                                        SW_RESTORE
                                    },
                                );
                                SetForegroundWindow(h);
                            }
                            _ => apps::focus(h),
                        }
                        self.prior = h;
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "helper process for end_task_isolated"]
fn end_task_child() {
    if std::env::var_os("HORIZON_WINDOW_TEST").is_none() {
        return;
    }
    unsafe {
        let h = CreateWindowExW(
            WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            wide("Horizon isolated test").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            -10000,
            -10000,
            50,
            50,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        assert!(!h.is_null());
        println!("WINDOW={}", h as usize);
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
        std::thread::sleep(Duration::from_secs(8));
        DestroyWindow(h);
    }
}

#[test]
#[ignore = "requires an interactive desktop and a disposable child"]
fn end_task_isolated() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let mut child = Command::new(std::env::current_exe().unwrap())
        .env("HORIZON_WINDOW_TEST", "1")
        .args([
            "--ignored",
            "--exact",
            "context_menu::end_task_child",
            "--nocapture",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let hwnd = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
        .find_map(|s| s.split_once("WINDOW=")?.1.parse::<usize>().ok())
        .unwrap() as HWND;
    assert!(Task::for_window(hwnd, std::process::id()).is_none());
    let task = Task::for_window(hwnd, child.id()).unwrap();
    assert!(!task.end(null_mut()));
    assert!(child.try_wait().unwrap().is_none());
    assert!(task.end(hwnd));
    assert_eq!(child.wait().unwrap().code(), Some(1));
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn same_app_windows() {
    unsafe {
        let make = || {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                wide("STATIC").as_ptr(),
                wide("Horizon menu test").as_ptr(),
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
        let wins = apps::list();
        let row = |h| 1000 + wins.iter().position(|w| w.handle == h).unwrap() as i32;
        let id = row(second);
        assert_eq!(listed_window(&wins, row(first)).unwrap().handle, first);
        let selected = listed_window(&wins, id).unwrap();
        assert_eq!(selected.handle, second);
        assert!(!same_window(second, selected.pid.wrapping_add(1)));
        assert!(close_row(&wins, id));
        let mut msg = MSG::default();
        if PeekMessageW(&mut msg, second, WM_CLOSE, WM_CLOSE, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
        assert!(listed_window(&wins, id).is_none());
        assert!(!close_row(&wins, id));
        assert_ne!(IsWindow(first), 0);
        DestroyWindow(first);
    }
}

#[test]
#[ignore = "requires HORIZON_TEST_CHROME pointing to an installed Chrome shortcut"]
fn chrome_shortcut_tasks() {
    let path = std::env::var("HORIZON_TEST_CHROME").unwrap();
    let exe = apps::link_target(&path).unwrap();
    assert!(exe.to_lowercase().ends_with(r"\chrome.exe"));
    assert_eq!(browser_tasks(&exe).len(), 3);
}

#[test]
fn browser_actions() {
    let tasks = browser_tasks(r"C:\Program Files\Google\Chrome\Application\CHROME.EXE");
    assert_eq!(tasks.len(), 3);
    assert!(matches!(tasks[0].1, Action::Browser(["chrome://newtab/"])));
    assert!(matches!(tasks[1].1, Action::Browser(["--new-window", _])));
    assert!(matches!(
        tasks[2].1,
        Action::Browser(["--incognito", "--new-window", _])
    ));
    assert!(browser_tasks("notchrome.exe").is_empty());
    assert!(browser_tasks("Chrome.lnk").is_empty());
}
