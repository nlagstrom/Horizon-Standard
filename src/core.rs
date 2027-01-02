use serde_json::Value;
use std::{
    fs,
    mem::size_of_val,
    path::PathBuf,
    ptr::null_mut,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
mod language;
use language::tr;
mod modules;
mod servers;
mod stats;
#[cfg(not(horizon_addons))]
mod taskbar;
mod updates;
mod weather;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn from(s: &[u16]) -> String {
    String::from_utf16_lossy(s.split(|c| *c == 0).next().unwrap())
}

mod apps;
mod context_menu;
mod dock;
mod draw;
mod favorite_order;

use draw::*;
use stats::{Sound, Stats};
use std::sync::mpsc::{channel, Sender};
#[cfg(not(horizon_addons))]
const PRODUCT: &str = "Horizon";
#[cfg(horizon_addons)]
const PRODUCT: &str = addons::PRODUCT;
fn file(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join(if cfg!(horizon_addons) { PRODUCT } else { "Horizon Standard" })
        .join(name)
}
fn epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn val(v: &Value, end: &str) -> String {
    v.as_f64()
        .map(|n| format!("{n:.1}{end}").replace('.', ","))
        .unwrap_or("–".into())
}
fn read_conf() -> Value {
    let mut cfg = fs::read(file("val.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .filter(|v| v.is_object())
        .unwrap_or(serde_json::json!({}));
    for field in ["modules", "bindings", "poll_seconds"] {
        if !cfg[field].is_object() {
            cfg[field] = serde_json::json!({});
        }
    }
    #[cfg(horizon_addons)]
    addons::migrate(&mut cfg);
    cfg
}
fn local_time(secs: i64) -> String {
    unsafe {
        if secs <= 0 || secs > 5000000000 {
            return "–".into();
        }
        let t = (secs + 11644473600) * 10000000;
        let ft = FILETIME {
            dwHighDateTime: (t >> 32) as u32,
            dwLowDateTime: t as u32,
        };
        let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        windows_sys::Win32::System::Time::FileTimeToSystemTime(&ft, &mut utc);
        windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime(
            std::ptr::null(),
            &utc,
            &mut local,
        );
        format!("{:02}:{:02}", local.wHour, local.wMinute)
    }
}
struct Horizon {
    #[cfg(horizon_addons)]
    extra: addons::Extra,
    hub: servers::Hub,
    h: HWND,
    page: i32,
    cfg: Value,
    st: Stats,
    cloud: Arc<Mutex<Value>>,
    sound: Arc<Mutex<Sound>>,
    tx: Sender<stats::SoundCommand>,
    volume_display: Option<Instant>,
    wins: Vec<apps::Window>,
    prior: HWND,
    menu: Vec<(String, String)>,
    dock: dock::Dock,
    query: String,
    favorites: bool,
    save_failed: bool,
    offset: usize,
    chosen: usize,
    hits: Vec<(i32, i32, i32, i32, i32)>,
    hover: i32,
    glow: i32,
    preview: usize,
    thumb: isize,
    weather_tx: Sender<String>,
    month: i32,
    s: f64,
    width: i32,
    height: i32,
    diagnostic: bool,
    replacing: bool,
    guard_start: usize,
    dirty: bool,
    mini: bool,
}
impl Horizon {
    fn switch_bar(&mut self, want: bool) {
        use taskbar::*;
        self.replacing = want;
        if want {
            self.guard_start = now();
            let exe = std::env::current_exe()
                .unwrap()
                .with_file_name(format!("{}-guard.exe", env!("CARGO_PKG_NAME")));
            if !set(self.h, UI, now())
                || !set(self.h, WANTED, 1)
                || (!recent(self.h, GUARD)
                    && std::process::Command::new(exe)
                        .arg("--relay")
                        .arg(std::process::id().to_string())
                        .spawn()
                        .is_err())
            {
                self.switch_bar(false);
                return;
            }
        } else {
            set(self.h, WANTED, 0);
            restore(std::process::id() as usize);
        }
        self.layout();
    }
    fn pulse(&mut self) {
        use taskbar::*;
        set(self.h, UI, now());
        if self.replacing {
            if prop(self.h, WANTED) == 0
                || (!recent(self.h, GUARD) && now().saturating_sub(self.guard_start) > 4500)
            {
                self.switch_bar(false);
            }
        } else if prop(tray(), LEASE) == std::process::id() as usize {
            restore(std::process::id() as usize);
        }
    }
    fn top(&self) -> bool {
        self.cfg["top"].as_bool().unwrap_or(false)
    }
    fn pref(&self, k: &str) -> bool {
        self.cfg[k].as_bool().unwrap_or(false)
    }
    fn zone(&self, x: i32, y: i32) -> i32 {
        self.hits
            .iter()
            .rev()
            .find(|(_, l, t, r, b)| x >= *l && y >= *t && x < *r && y < *b)
            .map_or(0, |r| r.0)
    }
    fn pins(&self) -> Vec<String> {
        self.cfg["pins"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    }
    fn save_pins(&mut self, pins: Vec<String>) {
        let mut next = self.cfg.clone();
        next["pins"] = pins.into();
        if !self.diagnostic {
            let tmp = file("val.pins.tmp");
            self.save_failed = fs::write(&tmp, next.to_string())
                .and_then(|_| fs::rename(tmp, file("val.json")))
                .is_err();
            if self.save_failed {
                return;
            }
        }
        self.cfg = next;
    }
    fn matches(&self) -> Vec<usize> {
        if self.page == 1 && self.favorites && self.query.is_empty() {
            return self
                .pins()
                .iter()
                .filter_map(|path| self.menu.iter().position(|v| &v.1 == path))
                .collect();
        }
        let query = self.query.to_lowercase();
        self.menu
            .iter()
            .enumerate()
            .filter(|(_, x)| x.0.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect()
    }
    fn release(&mut self) {
        if self.thumb != 0 {
            unsafe {
                DwmUnregisterThumbnail(self.thumb);
            }
            self.thumb = 0;
        }
    }
    fn bar_px(&self) -> i32 {
        self.cfg["bar_px"].as_i64().unwrap_or(30).clamp(20, 72) as i32
    }
    fn bar_height(&self) -> i32 {
        (self.bar_px() as f64 / self.s).round() as i32
    }
    fn zoom(&self) -> i32 {
        if self.page < 2 {
            return 100;
        }
        self.cfg["panel_zoom"].as_i64().unwrap_or(75).clamp(60, 100) as i32
    }
    fn panel_scale(&self) -> f64 {
        self.s * (self.zoom() as f64 / 100.)
    }
    fn panel_rects(&self) -> Option<(RECT, RECT)> {
        if self.zoom() == 100 {
            return None;
        }
        let width = (W as f64 * self.panel_scale()).round() as i32;
        let left = (self.width - width) / 2;
        let ph = (EXTRA as f64 * self.panel_scale()).round() as i32;
        let top = if self.top() { self.bar_px() + 6 } else { 0 };
        let by = if self.top() { 0 } else { ph + 6 };
        Some((
            RECT {
                left,
                top,
                right: left + width,
                bottom: top + ph,
            },
            RECT {
                left: 0,
                top: by,
                right: self.width,
                bottom: by + self.bar_px(),
            },
        ))
    }
    fn resize_panel(&mut self, delta: i32) {
        if self.page < 2 {
            return;
        }
        self.cfg["panel_zoom"] = (self.zoom() + delta).clamp(60, 100).into();
        self.layout();
        self.dirty = true;
        if !self.diagnostic {
            let _ = fs::write(file("val.json"), self.cfg.to_string());
        }
    }
    fn layout(&mut self) {
        unsafe {
            self.release();
            let mut area = RECT::default();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
            let factor = self.cfg["size"].as_f64().unwrap_or(0.85).clamp(0.75, 1.35);
            self.s = (GetDpiForSystem() as f64 / 96. * factor)
                .min((area.right - area.left - 16) as f64 / W as f64)
                .min((area.bottom - area.top - 96) as f64 / EXTRA as f64)
                .max(0.45);
            self.width = (self.s * if self.mini { 212. } else { W as f64 }).round() as i32;
            self.height = if self.mini {
                (40. * self.s).round() as i32
            } else {
                self.bar_px()
                    + if self.page != 0 {
                        (EXTRA as f64 * self.panel_scale()).round() as i32
                            + if self.zoom() < 100 { 6 } else { 0 }
                    } else if self.dock.open {
                        (dock::HEIGHT as f64 * self.s).round() as i32
                    } else {
                        0
                    }
            };
            let x = (area.left + area.right - self.width) / 2;
            let y = if self.top() {
                area.top + if self.replacing { 0 } else { 10 }
            } else {
                if self.replacing {
                    GetSystemMetrics(SM_CYSCREEN) - self.height
                } else {
                    area.bottom - self.height - 10
                }
            };

            let ex = GetWindowLongW(self.h, GWL_EXSTYLE) as u32;
            let float = self.page == 0;
            if ex & WS_EX_LAYERED == 0 {
                SetWindowLongW(self.h, GWL_EXSTYLE, (ex | WS_EX_LAYERED) as i32);
            }
            // All views own their alpha mask. A DWM backdrop leaks through the corners.
            let diameter = if float {
                self.height
            } else {
                (44. * self.s).round() as i32
            };
            // Leave a pixel for antialiasing. Clip any underlying compositor surface too.
            let pad = if float && self.height < 32 { 0 } else { 1 };
            let region = if self.dock.open {
                CreateRectRgn(0, 0, self.width, self.height)
            } else if let Some((panel, bar)) = self.panel_rects() {
                let d = (44. * self.panel_scale()).round() as i32;
                let r = CreateRoundRectRgn(
                    panel.left,
                    panel.top,
                    panel.right + 1,
                    panel.bottom + 1,
                    d,
                    d,
                );
                let b = CreateRoundRectRgn(
                    0,
                    bar.top,
                    self.width + 1,
                    bar.bottom + 1,
                    self.bar_px(),
                    self.bar_px(),
                );
                CombineRgn(r, r, b, RGN_OR);
                DeleteObject(b);
                r
            } else {
                CreateRoundRectRgn(
                    -pad,
                    -pad,
                    self.width + 1 + pad,
                    self.height + 1 + pad,
                    diameter + 2 * pad,
                    diameter + 2 * pad,
                )
            };
            if !region.is_null() && SetWindowRgn(self.h, region, 0) == 0 {
                DeleteObject(region);
            }
            SetWindowPos(
                self.h,
                HWND_TOPMOST,
                x,
                y,
                self.width,
                self.height,
                SWP_NOACTIVATE,
            );
            self.dirty = true;
        }
    }
    fn verify_corners(&self) {
        unsafe {
            let r = CreateRectRgn(0, 0, 0, 0);
            assert!(GetWindowRgn(self.h, r) > 1);
            assert_ne!(
                GetWindowLongW(self.h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED,
                0
            );
            let edge = if self.panel_rects().is_some() {
                1
            } else if self.page == 0 {
                self.height / 10
            } else {
                (3. * self.s) as i32
            };
            for x in [edge, self.width - 1 - edge] {
                for y in [edge, self.height - 1 - edge] {
                    assert_eq!(
                        PtInRegion(r, x, y),
                        0,
                        "{}x{} ({x},{y})",
                        self.width,
                        self.height
                    );
                }
            }
            assert_ne!(PtInRegion(r, self.width / 2, self.height / 2), 0);
            DeleteObject(r);
        }
    }
    fn go(&mut self, n: i32) {
        self.dock.close(self.h);
        if n == 1 {
            self.favorites = self.page != 5
                && self
                    .pins()
                    .iter()
                    .any(|path| self.menu.iter().any(|v| &v.1 == path));
        }
        self.hub.note.clear();
        self.mini = n == 99;
        self.page = if self.mini { 0 } else { n };
        self.hover = 0;
        self.chosen = 0;
        self.offset = 0;
        self.preview = 0;
        self.query.clear();
        self.month = 0;
        if n == 2 {
            self.wins = apps::list()
        }
        self.layout();
        if self.page != 0 && !self.diagnostic {
            unsafe {
                SetForegroundWindow(self.h);
                SetFocus(self.h);
            }
        }
    }
    fn toggle_window(&mut self, target: HWND) {
        let prior = self.prior;
        if !self.dock.open {
            self.go(0);
        }
        unsafe {
            if IsWindow(target) == 0 {
                return;
            }
            if should_minimize(target, prior, IsIconic(target) != 0) {
                ShowWindowAsync(target, SW_MINIMIZE);
                self.prior = null_mut();
            } else {
                apps::focus(target);
                self.prior = target;
            }
        }
    }
    fn launch(&mut self, path: &str) {
        self.go(0);
        apps::open(path)
    }
    fn scroll(&mut self, delta: i32) {
        let len = match self.page {
            #[cfg(horizon_addons)]
            page if page >= 15 => self.extra.rows(page),
            5 => {
                self.offset = (self.offset as i32 + delta)
                    .clamp(0, (self.pins().len().saturating_sub(1) / 8) as i32)
                    as usize;
                self.dirty = true;
                return;
            }
            1 | 12 => self.matches().len(),
            2 => self.wins.len(),
            _ => return,
        };
        let count = match self.page {
            1 => 7,
            2 | 12 => 6,
            _ => 4,
        };
        self.offset =
            (self.offset as i32 + delta).clamp(0, len.saturating_sub(count) as i32) as usize;
        self.chosen = self.offset;
        if self.page == 2 {
            self.release();
            self.preview = self.offset;
        }
        self.dirty = true;
    }
    fn action(&mut self, id: i32) {
        self.dirty = true;
        if self.dock.open {
            if let Some(path) = self.dock.target_path(id) {
                if let Some(h) = apps::running(&path, self.prior) {
                    self.toggle_window(h);
                } else {
                    apps::open(&path);
                }
                return;
            }
        }
        #[cfg(horizon_addons)]
        if self.extra_action(id) {
            return;
        }
        match id {
            400..=479 => self.module_action(id),
            67 => self.go(99),
            68 => self.go(0),
            1..=8 => self.go(if id == self.page { 0 } else { id }),
            9 => self.go(0),
            10 => self.go(3),
            11 => self.go(5),
            12 => self.go(4),
            13 => self.go(7),
            14 => self.launch(r"C:\Windows\explorer.exe"),
            15 => self.launch(r"C:\Windows\System32\Taskmgr.exe"),
            16 => self.launch("ms-settings:network-wifi"),
            17 => self.launch("ms-settings:bluetooth"),
            18 => self.launch("ms-settings:display"),
            19 => self.launch("ms-settings:sound"),
            20 => self.launch("ms-settings:nightlight"),
            21 => self.launch("ms-settings:powersleep"),
            22 => self.launch("ms-settings:notifications"),
            23 => self.launch("ms-settings:apps-volume"),
            24 => self.launch("https://open-meteo.com/"),
            32 | 33 => {
                let q = if id == 33 {
                    String::new()
                } else {
                    self.query.trim().to_owned()
                };
                if id == 32 && q.chars().count() < 2 {
                    return;
                }
                self.cfg["city"] = q.clone().into();
                self.query.clear();
                let _ = fs::write(file("val.json"), self.cfg.to_string());
                *self.cloud.lock().unwrap() = Value::Null;
                let _ = self.weather_tx.send(q);
            }
            318 | 319 => {
                self.favorites = id == 318;
                self.offset = 0;
                self.chosen = 0;
                self.query.clear();
            }
            320 => self.scroll(-1),
            321 => self.scroll(1),
            322 => self.sort_favorites(),
            330..=343 => {
                let i = self.offset + ((id - 330) / 2) as usize;
                let target = if id % 2 == 0 {
                    i.saturating_sub(1)
                } else {
                    i + 1
                };
                self.move_favorite(i, target);
            }
            300..=306 => {
                let list = self.matches();
                if let Some(idx) = list.get((id - 300) as usize + self.offset) {
                    let mut pins = self.pins();
                    let item = &self.menu[*idx].1;
                    if pins.contains(item) {
                        pins.retain(|p| p != item)
                    } else {
                        pins.push(item.clone())
                    }
                    self.save_pins(pins);
                    let n = self.matches().len();
                    self.offset = self.offset.min(n.saturating_sub(7));
                    self.chosen = self.chosen.min(n.saturating_sub(1));
                }
            }
            310..=317 => {
                let mut pins = self.pins();
                let idx = self.offset * 8 + (id - 310) as usize;
                if idx < pins.len() {
                    pins.remove(idx);
                    self.save_pins(pins);
                    self.scroll(0);
                }
            }
            79 => self.resize_panel(-5),
            80 => self.resize_panel(5),
            81..=83 => {
                let mode = ["auto", "sv", "en"][(id - 81) as usize];
                self.cfg["language"] = mode.into();
                language::select(mode);
                self.menu = apps::menu();
            }
            84 => {
                self.cfg["no_updates"] = (!self.pref("no_updates")).into();
                updates::enable(!self.pref("no_updates"));
            }
            85 => self.launch("https://github.com/nlagstrom/Horizon-Standard/releases/latest"),
            86 => self.cfg["dock"] = (!self.pref("dock")).into(),
            87 if self.pref("dock") => self.toggle_dock(),
            70 => self.cfg["light"] = (!self.pref("light")).into(),
            25 => self.launch("ms-settings:dateandtime"),
            26 => self.month = (self.month - 1).max(-120),
            27 => self.month = (self.month + 1).min(120),
            28 => self.month = 0,
            29 => self.go(2),
            30 => self.scroll(-1),
            31 => self.scroll(1),
            40..=43 => {
                let _ = self.tx.send(stats::SoundCommand::Control(id - 39));
            }
            49..=54 => self.cfg["tone"] = (id - 49).into(),
            71 => self.switch_bar(!self.replacing),
            72 => self.cfg["pinned"] = (!self.pref("pinned")).into(),
            73 | 74 => {
                let px = self.bar_px();
                self.cfg["bar_px"] = (px + if id == 73 { -1 } else { 1 }).clamp(20, 72).into()
            }
            75 | 76 => {
                let dpi = unsafe { GetDpiForSystem() } as f64 / 96.;
                let px = self.width + if id == 75 { -32 } else { 32 };
                self.cfg["size"] = (px as f64 / (dpi * W as f64)).clamp(0.75, 1.35).into()
            }

            58 => self.cfg["top"] = (!self.top()).into(),
            59..=62 => {
                let key = ["solid", "still", "quiet", "no_game"][(id - 59) as usize];
                self.cfg[key] = (!self.pref(key)).into()
            }
            63 => {
                for k in [
                    "tone",
                    "top",
                    "size",
                    "solid",
                    "light",
                    "still",
                    "panel_zoom",
                    "bar_px",
                    "pinned",
                    "dock",
                ] {
                    self.cfg.as_object_mut().unwrap().remove(k);
                }
            }
            64 => self.launch("ms-settings:"),
            65 => unsafe { PostQuitMessage(0) },
            66 => self.launch(file(tr("Manual.sv.txt", "Manual.txt")).to_str().unwrap()),
            100..=200 => {
                let _ = self.tx.send(stats::SoundCommand::Control(id));
            }
            1000..=1999 => {
                if let Some(w) = self.wins.get((id - 1000) as usize) {
                    self.toggle_window(w.handle);
                }
            }
            2000.. => {
                if let Some(item) = self.menu.get((id - 2000) as usize) {
                    self.launch(&item.1.clone())
                }
            }
            _ => {}
        }
        if (49..=63).contains(&id)
            || (81..=84).contains(&id)
            || id == 70
            || id == 86
            || (72..=76).contains(&id)
        {
            let _ = fs::write(file("val.json"), self.cfg.to_string());
            self.layout();
        }
    }
    fn key(&mut self, k: u32) {
        if k == 27 {
            self.go(0);
            return;
        }
        if matches!(self.page, 11..=13) {
            match k {
                8 => {
                    self.query.pop();
                    self.offset = 0;
                }
                13 => self.action(match self.page {
                    11 => 413,
                    12 => 470,
                    _ => 418,
                }),
                _ => {}
            }
            self.dirty = true;
            return;
        }
        if self.page == 7 {
            match k {
                8 => {
                    self.query.pop();
                }
                13 => self.action(32),
                _ => {}
            }
            self.dirty = true;
            return;
        }
        if self.page == 1 {
            let len = self.matches().len();
            match k {
                8 => {
                    self.query.pop();
                    self.offset = 0;
                    self.chosen = 0
                }
                38 => self.chosen = self.chosen.saturating_sub(1),
                40 => self.chosen = (self.chosen + 1).min(len.saturating_sub(1)),
                13 => {
                    if let Some(&v) = self.matches().get(self.chosen) {
                        self.action(2000 + v as i32)
                    }
                }
                _ => {}
            }
            self.offset = self
                .offset
                .min(self.chosen)
                .max(self.chosen.saturating_sub(6));
            self.dirty = true
        }
    }
}

mod views;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
static PREVIOUS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn wheel_steps(remainder: &mut i32, delta: i32) -> i32 {
    *remainder += delta;
    let steps = *remainder / 120;
    *remainder %= 120;
    steps
}

#[test]
fn partial_wheel_steps() {
    let mut rest = 0;
    for (delta, expected) in [(30, 0), (90, 1), (-60, 0), (60, 0), (-240, -2)] {
        assert_eq!(wheel_steps(&mut rest, delta), expected);
    }
}

impl Horizon {
    fn volume_area(&self, x: i32, y: i32) -> bool {
        // The bar is drawn first. The Media navigation tab also uses ID 6.
        let inside = |id| {
            self.hits
                .iter()
                .find(|h| h.0 == id)
                .is_some_and(|&(_, l, t, r, b)| x >= l && x < r && y >= t && y < b)
        };
        (self.enabled(3) && inside(6)) || (self.page == 6 && inside(90))
    }
}

static REPAINT: AtomicBool = AtomicBool::new(true);
static REFLOW: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn proc(h: HWND, msg: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    match msg {
        // TrackPopupMenuEx runs its own message loop. Keep the taskbar lease
        // alive only while that loop is still dispatching our normal timer.
        WM_TIMER if a == 10 => {
            taskbar::set(h, taskbar::UI, taskbar::now());
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            ValidateRect(h, std::ptr::null());
            REPAINT.store(true, Ordering::Relaxed);
            return 0;
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
            REFLOW.store(true, Ordering::Relaxed);
            return 0;
        }
        WM_MOUSEACTIVATE => {
            let active = GetForegroundWindow();
            if active != h && !active.is_null() {
                PREVIOUS.store(active as usize, Ordering::Relaxed);
            }
            return MA_ACTIVATE as isize;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(h, msg, a, b)
}
fn should_minimize(target: HWND, prior: HWND, minimized: bool) -> bool {
    !minimized && target == prior && !target.is_null()
}
fn covers_screen(r: RECT, style: u32, w: i32, h: i32) -> bool {
    style & WS_CAPTION != WS_CAPTION && r.left == 0 && r.top == 0 && r.right == w && r.bottom == h
}
unsafe fn full(h: HWND) -> bool {
    let fg = GetForegroundWindow();
    if fg == h || fg.is_null() || fg == GetShellWindow() {
        return false;
    }
    let mut class = [0; 80];
    GetClassNameW(fg, class.as_mut_ptr(), 80);
    if matches!(
        from(&class).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd"
    ) {
        return false;
    }
    let mut r = RECT::default();
    if GetWindowRect(fg, &mut r) == 0 {
        return false;
    }
    covers_screen(
        r,
        GetWindowLongW(fg, GWL_STYLE) as u32,
        GetSystemMetrics(SM_CXSCREEN),
        GetSystemMetrics(SM_CYSCREEN),
    )
}
fn demo_frames(app: &mut Horizon) {
    app.st.cpu = 24.;
    app.st.ram = 46.;
    app.st.gpu = Some(12.);
    app.st.disk = 38.;
    app.st.free = 312 << 30;
    app.st.rx = 48.2;
    app.st.tx = 3.12;
    app.st.trend = (0..60)
        .map(|i| 12. + ((i * i + 17 * i) % 23) as f64 + if i % 13 == 0 { 35. } else { 0. })
        .collect();
    app.sound.lock().unwrap().volume = Some(42);
    *app.cloud.lock().unwrap() = serde_json::json!({"name":"Stockholm, SE","query":"Stockholm","temp":18.0,"wind":3.2,"at":epoch()});
    app.menu = [
        "Calculator",
        "Calendar",
        "Camera",
        "File Explorer",
        "Notepad",
        "Paint",
        "Terminal",
    ]
    .iter()
    .map(|n| (n.to_string(), n.to_string()))
    .collect();
    app.cfg["pins"] = serde_json::json!(["Calculator", "File Explorer", "Notepad", "Paint"]);
    app.cfg["tone"] = 1.into();
    app.cfg["servers"] = serde_json::json!(["atlas", "nova"]);
    app.cfg["modules"] = serde_json::json!({"1":true,"4":true,"5":true,"6":true,"7":true});
    app.hub.states.insert("atlas".into(),Arc::new(Mutex::new(servers::Status{last:epoch(),data:serde_json::json!({"cpu":12.8,"ram":42,"disk":31,"load":0.76,"uptime":1016600,"net":[5.12,1.04],"docker":[8,9],"backup":epoch()-3620,"alerts":["BackupDurationHigh"],"monitored":true,"prometheus":true,"checks":[{"name":"web.service","ok":true},{"name":"example.org","ok":true},{"name":"cache.service","ok":true}]}),..Default::default()})));
    for page in [0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14] {
        app.go(page);
        app.render(Some(PathBuf::from(format!("demo{page}.bmp"))));
    }
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let demo = std::env::args().any(|a| a == "--demo");
        let probe = std::env::args()
            .nth(1)
            .is_some_and(|s| s == "--check-server");
        #[cfg(horizon_addons)]
        if std::env::args().any(|a| a == "--check-addons") {
            addons::check();
            return;
        }
        let diagnostic = probe || demo || std::env::args().any(|a| a == "--check");
        let mut cfg = if probe {
            serde_json::json!({})
        } else if demo {
            serde_json::json!({"size":1.0,"panel_zoom":90,"city":"Stockholm"})
        } else {
            read_conf()
        };
        if diagnostic {
            for a in std::env::args() {
                if let Some(mode) = a.strip_prefix("--lang=") {
                    cfg["language"] = mode.into();
                }
            }
        }
        language::select(cfg["language"].as_str().unwrap_or("auto"));
        let arg = std::env::args().nth(1).unwrap_or_default();
        if arg == "--restore" {
            taskbar::release();
            return;
        }
        if arg == "--status" {
            use taskbar::*;
            let a = find(CLASS);
            let t = tray();
            println!(
                "{}",
                serde_json::json!({"app":pid(a),"shown":visible(a),"intentional":prop(a,FULL)!=0,"tray":pid(t),"visible":visible(t),"owner":prop(t,LEASE),"guard":recent(a,GUARD),"enabled":prop(a,WANTED)==1,"ui":recent(a,UI)})
            );
            return;
        }
        let other = if taskbar::CLASS == "StandardFloat01" {
            "HorizonFloat01"
        } else {
            "StandardFloat01"
        };
        if !diagnostic && !taskbar::find(other).is_null() {
            MessageBoxW(
                null_mut(),
                wide(tr(
                    "Avsluta den andra versionen av Horizon först.",
                    "Close the other edition of Horizon first.",
                ))
                .as_ptr(),
                wide(PRODUCT).as_ptr(),
                MB_OK,
            );
            return;
        }
        let class = wide(if diagnostic {
            if cfg!(horizon_addons) {
                "AddonCheck01"
            } else {
                "StandardCheck01"
            }
        } else {
            taskbar::CLASS
        });
        if !diagnostic && !FindWindowW(class.as_ptr(), std::ptr::null()).is_null() {
            return;
        }
        let _ = fs::create_dir_all(file(""));
        let module = GetModuleHandleW(std::ptr::null());
        let mut wc = WNDCLASSW::default();
        wc.hInstance = module;
        wc.lpfnWndProc = Some(proc);
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        if RegisterClassW(&wc) == 0 {
            std::process::exit(1)
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.as_ptr(),
            wide(PRODUCT).as_ptr(),
            WS_POPUP,
            0,
            0,
            W,
            H,
            null_mut(),
            null_mut(),
            module,
            std::ptr::null(),
        );
        if h.is_null() {
            std::process::exit(2)
        }
        // Never paint a second system frame behind the per-pixel glass.
        for (key, n) in [(20, 1i32), (33, 1), (34, -2), (38, 1)] {
            DwmSetWindowAttribute(h, key, (&n as *const i32).cast(), 4);
        }
        let (weather_tx, weather_rx) = channel();
        let cloud = Arc::new(Mutex::new(Value::Null));
        let remote = cloud.clone();
        let sound = Arc::new(Mutex::new(Sound::default()));
        let output = sound.clone();
        let (tx, rx) = channel();
        if !demo {
            std::thread::spawn(move || stats::sound(rx, output));
        }

        let mut app = Horizon {
            #[cfg(horizon_addons)]
            extra: Default::default(),
            h,
            st: Stats::default(),
            hub: servers::Hub {
                selected: cfg["server_index"].as_u64().unwrap_or(0).min(5) as usize,
                ..Default::default()
            },
            cfg,
            page: 0,
            cloud,
            sound,
            volume_display: None,
            tx,
            wins: vec![],
            prior: null_mut(),
            menu: vec![],
            dock: Default::default(),
            query: String::new(),
            favorites: false,
            save_failed: false,
            offset: 0,
            chosen: 0,
            hits: vec![],
            hover: 0,
            glow: 0,
            preview: 0,
            thumb: 0,
            weather_tx,
            month: 0,
            s: 1.,
            width: W,
            height: H,
            diagnostic,
            replacing: false,
            guard_start: 0,
            dirty: true,
            mini: false,
        };
        if demo || app.hub.selected >= app.hosts().len() {
            app.hub.selected = 0;
        }
        if demo {
            demo_frames(&mut app);
            DestroyWindow(h);
            return;
        }
        if probe {
            let alias = std::env::args()
                .nth(2)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !servers::alias(&alias) {
                std::process::exit(2)
            }
            app.hub.probe = true;
            app.cfg["poll_seconds"][&alias] = 30.into();
            app.go(8);
            for id in [410, 411, 412, 413] {
                app.render(None);
                let &(_, l, t, r, b) = app
                    .hits
                    .iter()
                    .find(|v| v.0 == id)
                    .expect("missing UI control");
                assert_eq!(app.zone((l + r) / 2, (t + b) / 2), id);
                if id == 413 {
                    app.query = alias.clone();
                }
                app.action(id);
            }
            assert_eq!(app.page, 10);
            let start = Instant::now();
            let mut rows = vec![];
            let mut prev = 0;
            while start.elapsed() < Duration::from_secs(100) {
                app.poll(false);
                let s = app.hub.status(&alias);
                if s.error.is_some() {
                    eprintln!("{:?}", s.error);
                    std::process::exit(3);
                }
                if s.healthy() && prev != s.last {
                    prev = s.last;
                    app.render(None);
                    assert!(app.hits.iter().any(|v| v.0 == 479));
                    let v = s.data;
                    rows.push(serde_json::json!({"at":v["at"],"window":v["window"],"cpu":v["cpu"],"net":v["net"],"ram":v["ram"],"disk":v["disk"],"docker":v["docker"],"prometheus":v["prometheus"],"alerts":v["alerts"].as_array().map(Vec::len),"checks_ok":v["checks"].as_array().unwrap().iter().all(|c|c["ok"]==true)}));
                    fs::write(
                        "server-check.json",
                        serde_json::to_vec_pretty(&rows).unwrap(),
                    )
                    .unwrap();
                    if rows.len() == 3 {
                        DestroyWindow(h);
                        return;
                    }
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            std::process::exit(4)
        }
        app.st.sample();
        app.menu = apps::menu();
        if diagnostic {
            let mut report = format!("Menu={}\n", app.menu.len());
            if std::env::args().any(|a| a == "--check-dock") {
                report += &format!("Dock PASS, icons={}\n", app.check_dock());
            }
            if std::env::args().any(|a| a == "--weather-test") {
                report += &format!("weather={}\n", weather::lookup("Berlin").is_some());
            }
            std::thread::sleep(Duration::from_millis(800));
            app.st.sample();
            report += &format!(
                "Audio={} CPU={:.1} RAM={} Network={:.2}\n",
                app.sound.lock().unwrap().volume.is_some(),
                app.st.cpu,
                app.st.ram,
                app.st.rx
            );
            app.cfg["top"] = true.into();
            for page in 0..=8 {
                app.go(page);
                if page == 2 {
                    report += &format!("Windows={}\n", app.wins.len());
                    if let Some(source) = app.wins.first() {
                        let id = apps::preview(
                            h,
                            source.handle,
                            RECT {
                                left: 10,
                                top: 10,
                                right: 100,
                                bottom: 100,
                            },
                        );
                        report += &format!("DWM={}\n", id != 0);
                        if id != 0 {
                            DwmUnregisterThumbnail(id);
                        }
                    }
                }
                app.render(
                    if matches!(page, 0 | 3 | 4 | 5 | 7 | 8)
                        && std::env::args().any(|a| a == "--render")
                    {
                        Some(PathBuf::from(format!("qa{page}.bmp")))
                    } else {
                        None
                    },
                );
                assert!(app.hits.len() >= 3);
                if page == 2 {
                    for j in 0..app.wins.len().min(6) {
                        let row = 1000 + j as i32;
                        let &(_, l, t, r, b) = app.hits.iter().find(|h| h.0 == -row).unwrap();
                        assert_eq!(app.zone((l + r) / 2, (t + b) / 2), -row);
                        assert_eq!(app.zone(l - 2, (t + b) / 2), row);
                    }
                    report += "Window close targets PASS\n";
                }
            }
            app.go(99);
            app.render(None);
            app.verify_corners();
            assert_eq!(app.zone(20, 20), 68);
            app.action(68);
            assert!(!app.mini);
            for factor in [0.85, 1., 1.15] {
                app.cfg["size"] = factor.into();
                for page in 1..=8 {
                    app.go(page);
                    app.render(None);
                    app.verify_corners();
                }
                app.go(0);
                app.render(None);
                app.verify_corners();
            }
            report += "Corners PASS\n";
            let original = app.cfg.clone();
            for i in 0..=8 {
                app.cfg["modules"][i.to_string()] = true.into();
            }
            let before_scroll_test = app.cfg.clone();
            for top in [true, false] {
                app.cfg["top"] = top.into();
                for zoom in [60, 75, 100] {
                    app.cfg["panel_zoom"] = zoom.into();
                    for page in [0, 6] {
                        app.go(page);
                        app.render(None);
                        let check = |id| {
                            let &(_, l, t, r, b) = app.hits.iter().find(|v| v.0 == id).unwrap();
                            app.volume_area((l + r) / 2, (t + b) / 2)
                        };
                        assert!(check(6));
                        assert!(!check(2));
                        if page == 6 {
                            assert!(check(90) && check(43) && check(150) && check(41));
                            assert!(!check(19));
                        }
                    }
                }
            }
            app.cfg = before_scroll_test;
            report += "Volume wheel targets PASS\n";
            for page in 9..=14 {
                app.go(page);
                app.render(None);
                app.verify_corners();
                assert!(app.hits.iter().any(|a| a.0 == 8));
            }
            app.cfg["servers"] = serde_json::json!([]);
            app.go(11);
            app.query = "demo-alias".into();
            app.action(413);
            assert_eq!(app.hosts(), vec!["demo-alias"]);
            app.action(414);
            assert!(app.hosts().is_empty());
            app.cfg["links"] = serde_json::json!([]);
            app.go(13);
            app.query = "Test https://example.org".into();
            app.action(418);
            assert_eq!(app.links().len(), 1);
            app.action(460);
            assert!(app.links().is_empty());
            for n in 0..=8 {
                app.cfg["modules"][n.to_string()] = false.into();
            }
            app.go(0);
            app.render(None);
            assert_eq!(app.hits.len(), 3 + usize::from(app.pref("dock")));
            app.action(401);
            assert!(app.enabled(1));
            app.action(411);
            assert_eq!(app.page, 10);
            app.action(410);
            app.action(430);
            assert_eq!(app.page, 12);
            app.action(470);
            assert!(app.enabled(4));
            app.action(476);
            assert!(!app.enabled(4));
            app.cfg = original;
            report += "Modules and profiles PASS\n";
            for size in [0.75, 0.85, 1.35] {
                for px in [20, 24, 29, 30, 72] {
                    app.cfg["size"] = size.into();
                    app.cfg["bar_px"] = px.into();
                    app.go(0);
                    app.render(None);
                    app.verify_corners();
                    let width = app.width;
                    assert_eq!(app.height, px);
                    app.go(8);
                    app.render(None);
                    assert_eq!(app.width, width);
                    for id in 72..=76 {
                        assert!(app.hits.iter().any(|a| a.0 == id));
                    }
                }
            }
            app.cfg["bar_px"] = 24.into();
            app.cfg["size"] = 0.85.into();
            for top in [true, false] {
                app.cfg["top"] = top.into();
                app.go(1);
                let start = (app.width, app.height);
                app.go(2);
                let width = app.width;
                for z in [60, 75, 95, 100] {
                    app.go(2);
                    app.resize_panel(z - app.zoom());
                    app.render(None);
                    assert_eq!(width, app.width);
                    if let Some((panel, bar)) = app.panel_rects() {
                        assert!((panel.left + panel.right - width).abs() <= 1);
                        assert_eq!(bar.bottom - bar.top, 24);
                        assert_eq!(
                            app.zone(
                                panel.left + (242. * app.panel_scale()) as i32,
                                panel.top + (87. * app.panel_scale()) as i32
                            ),
                            79
                        );
                        assert_eq!(app.zone(width - 30, (bar.top + bar.bottom) / 2), 8);
                    }
                    let height = app.height;
                    for page in 3..=8 {
                        app.go(page);
                        app.render(None);
                        assert_eq!((app.zoom(), app.width, app.height), (z, width, height));
                        assert_eq!(app.panel_rects().is_some(), z != 100);
                    }
                }
                app.go(1);
                assert_eq!((app.width, app.height), start);
            }
            app.go(2);
            app.resize_panel(75 - app.zoom());
            if std::env::args().any(|a| a == "--render") {
                app.render(Some(PathBuf::from("panel.bmp")));
            }
            report += "Shared panel size (2-8), unchanged Start and bar PASS\n";
            report += "Size controls PASS\n";

            app.cfg["top"] = false.into();
            app.cfg["light"] = true.into();
            for page in 1..=8 {
                app.go(page);
                app.render(None);
                assert_eq!(
                    app.zone(
                        app.width - 29 * app.width / W,
                        app.height - 14 * app.width / W
                    ),
                    8
                )
            }
            app.go(1);
            app.cfg["pins"] = serde_json::json!([]);
            app.action(319);
            let original = app.menu.clone();
            app.menu = (0..10)
                .map(|i| (format!("App {i}"), format!("app-{i}")))
                .collect();
            for i in 0..10 {
                app.query = format!("App {i}");
                app.action(300);
            }
            app.go(0);
            app.go(1);
            assert_eq!(app.matches(), (0..10).collect::<Vec<_>>());
            app.render(None);
            for id in [318, 319, 300, 2000, 322, 331, 332] {
                let &(_, l, t, r, b) = app.hits.iter().find(|h| h.0 == id).unwrap();
                assert_eq!(app.zone((l + r) / 2, (t + b) / 2), id);
            }
            let original_pins = app.pins();
            app.action(331);
            assert_eq!(app.pins()[1], "app-0");
            app.action(332);
            assert_eq!(app.pins(), original_pins);
            app.drop_favorite(2004, 2000);
            assert_eq!(app.pins()[0], "app-4");
            app.go(0);
            app.go(1);
            assert_eq!(app.matches()[0], 4);
            app.query = "App".into();
            app.action(322);
            assert_eq!(app.pins()[0], "app-4");
            app.query.clear();
            app.action(343);
            assert_eq!(app.offset, 1);
            app.action(322);
            assert_eq!(app.pins(), original_pins);
            assert_eq!(app.offset, 0);
            report += "Favorite order PASS\n";
            app.go(5);
            app.action(321);
            app.render(None);
            assert!(app.hits.iter().any(|h| h.0 == 2008));
            app.action(310);
            assert_eq!(app.pins()[8], "app-9");
            app.action(310);
            assert_eq!(app.offset, 0);
            app.go(1);
            assert_eq!(app.matches().len(), 10);
            app.action(318);
            app.scroll(1);
            app.action(306);
            assert_eq!(app.offset, 0);
            app.query = "App 8".into();
            assert_eq!(app.matches(), vec![8]);
            app.action(318);
            for _ in 0..7 {
                app.action(300)
            }
            assert!(app.matches().is_empty());
            app.render(None);
            app.action(319);
            assert_eq!(app.matches().len(), 10);
            app.menu = original;
            #[cfg(horizon_addons)]
            app.check_extras();
            report += "Favorites PASS\n";
            app.query = tr("Kalkylatorn", "Calculator").into();
            report += &format!("GPU={:?}\n", app.st.gpu);
            report += &format!("Search={} Layouts=17\n", app.matches().len());
            fs::write("diagnostic.txt", report).unwrap();
            DestroyWindow(h);
            return;
        }
        let offline = file("offline.once");
        if offline.exists() {
            app.cfg["no_updates"] = true.into();
            app.cfg["modules"]["1"] = false.into();
            app.cfg["city"] = Value::Null;
            if fs::write(file("val.json"), app.cfg.to_string()).is_ok() {
                let _ = fs::remove_file(offline);
            }
        }
        #[cfg(horizon_addons)]
        let shell_message = app.extra.start(h);
        updates::start(!app.pref("no_updates"));
        if let Some(city) = app.cfg["city"].as_str().filter(|_| app.enabled(2)) {
            let _ = app.weather_tx.send(city.to_owned());
        }
        std::thread::spawn(move || weather::worker(weather_rx, remote));
        app.layout();
        let mut fullscreen = !app.pref("no_game") && full(h);
        let mut hidden = fullscreen;
        let mut last_over = Instant::now();
        taskbar::set(h, taskbar::FULL, hidden as usize);
        if !hidden {
            ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        let mut msg = MSG::default();

        let mut last = Instant::now();
        let mut pressed = 0;
        let mut volume_remainder = 0;
        let mut last_close: Option<Instant> = None;
        let mut pos = POINT::default();
        let mut animation = false;

        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        if SetTimer(h, 10, 80, None) == 0 {
            return;
        }
        if arg != "--try" {
            RegisterHotKey(h, 731, MOD_ALT | MOD_CONTROL | MOD_NOREPEAT, VK_F11 as u32);
            if !hidden {
                app.render(None);
            }
            app.switch_bar(true);
        }
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let x = msg.lParam as i16 as i32;
            let y = (msg.lParam >> 16) as i16 as i32;
            let id = app.zone(x, y);
            match msg.message {
                #[cfg(horizon_addons)]
                m if m == shell_message && m != 0 && msg.wParam == 0x8006 => {
                    app.extra.flash(msg.lParam as HWND)
                }
                WM_HOTKEY if msg.wParam == 731 => app.switch_bar(!app.replacing),
                WM_LBUTTONDOWN => {
                    pressed = id;
                    if id >= 2000 && app.showing_favorites() {
                        SetCapture(h);
                    }
                    let prior = PREVIOUS.swap(0, Ordering::Relaxed) as HWND;
                    if app.page == 0 && !prior.is_null() {
                        app.prior = prior;
                    }
                }
                WM_LBUTTONUP => {
                    let dragging = GetCapture() == h;
                    if dragging {
                        ReleaseCapture();
                    }
                    if dragging && pressed >= 2000 && id != pressed && app.showing_favorites() {
                        app.drop_favorite(pressed, id);
                    } else if id == pressed && id != 0 {
                        if app.page == 2 && (-1999..=-1000).contains(&id) {
                            // A double click must not close the next row as it slides up.
                            let delay = Duration::from_millis(GetDoubleClickTime() as u64);
                            if !last_close.is_some_and(|t| t.elapsed() < delay)
                                && context_menu::close_row(&app.wins, -id)
                            {
                                last_close = Some(Instant::now());
                            }
                        } else {
                            app.action(id)
                        }
                    }
                    pressed = 0;
                }
                WM_MBUTTONUP => app.go(if app.mini { 0 } else { 99 }),
                WM_RBUTTONUP => {
                    if GetCapture() == h {
                        ReleaseCapture();
                    }
                    pressed = 0;
                    app.context_menu(if app.page == 2 { id.abs() } else { id });
                    last_over = Instant::now();
                }
                WM_MOUSEWHEEL => {
                    let delta = (msg.wParam >> 16) as i16 as i32;
                    let dir = delta.signum();
                    // WM_MOUSEWHEEL uses screen coordinates, unlike mouse clicks.
                    let mut cursor = POINT { x, y };
                    let ctrl = msg.wParam & 8 != 0;
                    if !hidden
                        && !ctrl
                        && ScreenToClient(h, &mut cursor) != 0
                        && app.volume_area(cursor.x, cursor.y)
                    {
                        let steps = wheel_steps(&mut volume_remainder, delta);
                        if steps != 0 {
                            let _ = app.tx.send(stats::SoundCommand::Step(steps));
                            app.volume_display = Some(Instant::now());
                        }
                    } else if app.page >= 2 && ctrl {
                        volume_remainder = 0;
                        app.resize_panel(dir * 5)
                    } else {
                        volume_remainder = 0;
                        app.scroll(-dir)
                    }
                }

                WM_MOUSEMOVE => {
                    if !hidden && app.dock.open {
                        app.dock_move(x, y);
                    }
                    if app.page == 2
                        && (1000..2000).contains(&id.abs())
                        && app.preview != (id.abs() - 1000) as usize
                    {
                        app.preview = (id.abs() - 1000) as usize;
                        app.release();
                        app.dirty = true;
                    }
                    if app.hover != id {
                        app.hover = id;
                        app.glow = if app.pref("still") { 14 } else { 3 };
                        app.dirty = true;
                        if !app.pref("still") {
                            SetTimer(h, 11, 16, None);
                            animation = true;
                        }
                    }
                }
                WM_TIMER => {
                    if msg.wParam == 12 && app.dock.open {
                        app.dock_tick();
                    }
                    if animation && msg.wParam == 11 {
                        app.glow = (app.glow + 2).min(15);
                        app.dirty = true;
                        if app.glow >= 15 {
                            KillTimer(h, 11);
                            animation = false
                        }
                    }
                    if msg.wParam == 10 {
                        app.pulse();
                        if app
                            .volume_display
                            .is_some_and(|t| t.elapsed() >= Duration::from_millis(1200))
                        {
                            app.volume_display = None;
                            app.dirty = true;
                        }
                        if app.page == 2 && pressed == 0 {
                            app.prune_closed_windows();
                        }
                        if app.dock.open && pressed == 0 {
                            app.dock_leave(hidden);
                        }
                        let active = GetForegroundWindow();
                        if app.page == 0 && !active.is_null() && active != h {
                            app.prior = active;
                        }
                        GetCursorPos(&mut pos);
                        let at_edge = if app.top() {
                            pos.y >= 0 && pos.y < 3
                        } else {
                            pos.y >= GetSystemMetrics(SM_CYSCREEN) - 3
                                && pos.y < GetSystemMetrics(SM_CYSCREEN)
                        };
                        ScreenToClient(h, &mut pos);
                        let near = pos.x >= 0
                            && pos.x < app.width
                            && (at_edge || (!hidden && pos.y >= 0 && pos.y < app.height));
                        if near
                            || app.page != 0
                            || !app.replacing
                            || app.pref("pinned")
                            || pressed != 0
                        {
                            last_over = Instant::now();
                        }
                        if pos.x < 0 || pos.y < 0 || pos.x >= app.width || pos.y >= app.height {
                            if app.hover != 0 {
                                app.hover = 0;
                                app.dirty = true
                            }
                        }
                        if app.page != 0 && GetForegroundWindow() != h {
                            app.go(0)
                        }
                        if last.elapsed() >= Duration::from_secs(1) {
                            last = Instant::now();
                            #[cfg(horizon_addons)]
                            app.extra.tick();
                            app.st.sample();
                            app.poll(false);
                            app.dirty = true;
                            let was_full = fullscreen;
                            fullscreen = !app.pref("no_game") && full(h);
                            if was_full && !fullscreen {
                                last_over = Instant::now();
                            }
                        }
                        let hide = fullscreen || last_over.elapsed() >= Duration::from_millis(1400);
                        if hidden != hide {
                            hidden = hide;
                            if hidden {
                                taskbar::set(h, taskbar::FULL, 1);
                                ShowWindow(h, SW_HIDE);
                            } else {
                                ShowWindow(h, SW_SHOWNOACTIVATE);
                                taskbar::set(h, taskbar::FULL, 0);
                                app.dirty = true;
                            }
                        }
                    }
                }
                WM_KEYDOWN => {
                    app.key(msg.wParam as u32);
                    TranslateMessage(&msg);
                }
                WM_CHAR => {
                    if matches!(app.page, 1 | 7 | 11..=13) && app.query.len() < 180 {
                        if let Some(ch) =
                            char::from_u32(msg.wParam as u32).filter(|ch| !ch.is_control())
                        {
                            app.query.push(ch);
                            app.chosen = 0;
                            app.offset = 0;
                            app.dirty = true
                        }
                    }
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if REFLOW.swap(false, Ordering::Relaxed) {
                app.layout()
            }
            if REPAINT.swap(false, Ordering::Relaxed) {
                app.dirty = true
            }
            if !hidden && app.dirty {
                app.render(None);
            }
        }
        taskbar::set(h, taskbar::WANTED, 0);
        taskbar::restore(std::process::id() as usize);
        UnregisterHotKey(h, 731);
        #[cfg(horizon_addons)]
        DeregisterShellHookWindow(h);
        app.release();
        DestroyWindow(h);
    }
}
