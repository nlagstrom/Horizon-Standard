use super::*;
use std::collections::HashMap;
pub const HEIGHT: i32 = 144;
struct Icon(usize);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0 as HBITMAP);
        }
    }
}
fn fetch(path: &str) -> Option<Icon> {
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
    };
    unsafe {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(windows::core::PCWSTR(wide(path).as_ptr()), None).ok()?;
        let bmp = item
            .GetImage(
                windows::Win32::Foundation::SIZE { cx: 128, cy: 128 },
                SIIGBF_ICONONLY,
            )
            .ok()?;
        Some(Icon(bmp.0 as usize))
    }
}
impl Icon {
    fn draw(&self, c: &Canvas, x: i32, y: i32, d: i32) -> bool {
        unsafe {
            let bmp = self.0 as HBITMAP;
            let mut info = BITMAP::default();
            if GetObjectW(
                bmp,
                size_of_val(&info) as i32,
                (&mut info as *mut BITMAP).cast(),
            ) == 0
            {
                return false;
            }
            let dc = CreateCompatibleDC(c.dc);
            if dc.is_null() {
                return false;
            }
            let prev = SelectObject(dc, bmp);
            let ok = AlphaBlend(
                c.dc,
                c.p(x),
                c.p(y),
                c.p(d),
                c.p(d),
                dc,
                0,
                0,
                info.bmWidth,
                info.bmHeight,
                BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: 1,
                },
            );
            SelectObject(dc, prev);
            DeleteDC(dc);
            ok != 0
        }
    }
}
#[derive(Default)]
pub struct Dock {
    pub open: bool,
    items: Vec<(i32, String, String, &'static str)>,
    icons: HashMap<String, Option<Icon>>,
    pending: Option<std::sync::mpsc::Receiver<(String, Option<Icon>)>>,
    target: Option<f64>,
    zoom: Vec<f64>,
    outside: Option<Instant>,
}
impl Dock {
    pub fn target_path(&self, id: i32) -> Option<String> {
        self.items
            .iter()
            .find(|item| item.0 == id && !item.2.is_empty())
            .map(|item| item.2.clone())
    }
    pub fn close(&mut self, h: HWND) {
        if self.open {
            unsafe {
                KillTimer(h, 12);
            }
            self.open = false;
        }
        self.target = None;
        self.outside = None;
    }
    fn load(&mut self) {
        let paths: Vec<_> = self
            .items
            .iter()
            .filter(|i| !i.2.is_empty() && !self.icons.contains_key(&i.2))
            .map(|i| i.2.clone())
            .collect();
        if paths.is_empty() || self.pending.is_some() {
            return;
        }
        self.icons
            .retain(|p, _| self.items.iter().any(|i| i.2 == *p));
        let (tx, rx) = channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{
                CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
            };
            unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
                    return;
                }
                for p in paths {
                    let icon = fetch(&p);
                    if tx.send((p, icon)).is_err() {
                        break;
                    }
                }
                CoUninitialize();
            }
        });
    }
    fn pitch(&self) -> f64 {
        (820. / self.items.len().max(1) as f64).min(64.)
    }
    fn geometry(&self) -> Vec<(f64, f64)> {
        let pitch = self.pitch();
        let total = self
            .zoom
            .iter()
            .map(|z| pitch * (1. + 0.66 * z))
            .sum::<f64>();
        let mut x = (W as f64 - total) * 0.5;
        self.zoom
            .iter()
            .map(|z| {
                let width = pitch * (1. + 0.66 * z);
                let center = x + width * 0.5;
                x += width;
                (center, width)
            })
            .collect()
    }
}
impl Horizon {
    pub(super) fn toggle_dock(&mut self) {
        if self.dock.open {
            self.go(0);
            return;
        }
        if self.page != 0 {
            self.go(0);
        }
        let mut items = vec![
            (
                1,
                tr("Start", "Start").to_owned(),
                String::new(),
                "\u{e721}",
            ),
            (
                14,
                tr("Utforskaren", "File Explorer").into(),
                r"C:\Windows\explorer.exe".into(),
                "\u{e8b7}",
            ),
        ];
        if self.enabled(8) {
            for path in self.pins() {
                if let Some((i, (name, _))) = self
                    .menu
                    .iter()
                    .enumerate()
                    .find(|(_, item)| item.1 == path)
                {
                    if !items.iter().any(|v| v.2 == path) {
                        items.push((2000 + i as i32, name.clone(), path, "\u{e71d}"))
                    }
                }
                if items.len() == 14 {
                    break;
                }
            }
            items.push((
                5,
                tr("Favoriter", "Favorites").into(),
                String::new(),
                "\u{e734}",
            ));
        }
        items.push((
            2,
            tr("Öppna fönster", "Open windows").into(),
            String::new(),
            "\u{e7c4}",
        ));
        items.push((
            8,
            tr("Inställningar", "Settings").into(),
            String::new(),
            "\u{e713}",
        ));
        self.dock.zoom = vec![0.; items.len()];
        self.dock.items = items;
        self.dock.open = true;
        self.dock.load();
        self.layout();
    }
    pub fn dock_rects(&self) -> (RECT, RECT) {
        let px = |n: f64| (self.s * n).round() as i32;
        let w = px(self.dock.geometry().iter().map(|p| p.1).sum::<f64>() + 20.);
        let by = if self.top() {
            0
        } else {
            self.height - self.bar_px()
        };
        let y = if self.top() {
            self.bar_px() + px(5.)
        } else {
            by - px(73.)
        };
        (
            RECT {
                left: (self.width - w) / 2,
                right: (self.width + w) / 2,
                top: y,
                bottom: y + px(68.),
            },
            RECT {
                left: 0,
                right: self.width,
                top: by,
                bottom: by + self.bar_px(),
            },
        )
    }
    pub fn dock_move(&mut self, x: i32, y: i32) {
        if !self.dock.open {
            return;
        }
        let (_, bar) = self.dock_rects();
        let target = if y >= bar.top && y < bar.bottom {
            None
        } else {
            let half = (self.dock.items.len() - 1) as f64 * self.dock.pitch() / 2.;
            Some((x as f64 / self.s).clamp(W as f64 / 2. - half, W as f64 / 2. + half))
        };
        if self.dock.target != target {
            self.dock.target = target;
            unsafe {
                SetTimer(self.h, 12, 16, None);
            }
            self.dock_tick();
        }
    }
    pub fn dock_tick(&mut self) {
        let pitch = self.dock.pitch();
        let count = self.dock.items.len() as f64;
        let speed = if self.pref("still") { 1. } else { 0.32 };
        let mut moving = false;
        for (i, z) in self.dock.zoom.iter_mut().enumerate() {
            let center = W as f64 / 2. + (i as f64 + 0.5 - count / 2.) * pitch;
            let target = self.dock.target.map_or(0., |x| {
                let t = ((center - x) / (pitch * 2.15)).clamp(-1., 1.);
                (1. + (t * std::f64::consts::PI).cos()) / 2.
            });
            *z += (target - *z) * speed;
            if (target - *z).abs() < 0.009 {
                *z = target
            } else {
                moving = true
            }
        }
        if !moving {
            unsafe {
                KillTimer(self.h, 12);
            }
        }
        self.dirty = true;
    }
    fn poll_icons(&mut self) {
        if let Some(rx) = &self.dock.pending {
            loop {
                match rx.try_recv() {
                    Ok((path, icon)) => {
                        self.dock.icons.insert(path, icon);
                        self.dirty = true
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.dock.pending = None;
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
    }
    pub fn dock_leave(&mut self, hidden: bool) {
        self.poll_icons();
        let mut pos = POINT::default();
        unsafe {
            GetCursorPos(&mut pos);
            ScreenToClient(self.h, &mut pos);
        }
        let (tray, bar) = self.dock_rects();
        let margin = (self.s * 58.) as i32;
        // Allow a diagonal approach from the button at the left of the bar.
        let inside = (pos.y >= tray.top.min(bar.top)
            && pos.y < tray.bottom.max(bar.bottom)
            && pos.x >= 0
            && pos.x < self.width)
            || (pos.x >= tray.left - margin
                && pos.x < tray.right + margin
                && pos.y >= tray.top - if self.top() { 8 } else { margin }
                && pos.y < tray.bottom + if self.top() { margin } else { 8 });
        if !hidden && inside {
            self.dock.outside = None;
            return;
        }
        if !hidden
            && self.dock.outside.get_or_insert_with(Instant::now).elapsed()
                < Duration::from_millis(220)
        {
            return;
        }
        self.dock.close(self.h);
        self.hover = 0;
        self.layout()
    }
    pub fn draw_dock(&self, c: &mut Canvas, tray: RECT) {
        let top = self.top();
        let edge = if top { tray.top } else { tray.bottom };
        let edge = (edge as f64 / self.s).round() as i32;
        let mut tip = None;
        for ((id, label, path, glyph), (center, width)) in
            self.dock.items.iter().zip(self.dock.geometry())
        {
            let d = (width * 0.81).round() as i32;
            let cx = center.round() as i32;
            let x = cx - d / 2;
            let y = if top { edge + 8 } else { edge - 8 - d };
            let h = (d + 14).max(68);
            c.hit(
                *id,
                (center - width / 2.).round() as i32,
                if top { edge } else { edge - h },
                width.ceil() as i32,
                h,
            );
            if self.hover == *id && self.dock.target.is_some() {
                tip = Some((cx, label));
            }
            if *id == 2 {
                let sx = (center - width / 2.).round() as i32;
                c.rect(
                    sx,
                    if top { edge + 16 } else { edge - 52 },
                    1,
                    36,
                    0,
                    0x737373,
                )
            }
            let fill = match *id {
                1 => 0x2858a1,
                5 => 0x904e12,
                2 => 0x584499,
                8 => 0x414958,
                _ => 0x242427,
            };
            c.rect(
                x,
                y,
                d,
                d,
                d / 4,
                if self.hover == *id {
                    mix(fill, WHITE, 14)
                } else {
                    fill
                },
            );
            let icon_size = (d * 84 / 100).max(1);
            let inset = (d - icon_size) / 2;
            if !self
                .dock
                .icons
                .get(path)
                .and_then(|v| v.as_ref())
                .is_some_and(|icon| icon.draw(c, x + inset, y + inset, icon_size))
            {
                c.icon(x, y, d, d, glyph, d * 53 / 100, WHITE);
            }
        }
        if let Some((cx, label)) = tip {
            let w = (label.chars().count() as i32 * 8 + 32).clamp(72, 260);
            let x = (cx - w / 2).clamp(1, W - w - 1);
            let y = if top { edge + 101 } else { edge - 129 };
            c.rect(x, y, w, 28, 12, 0x202024);
            c.print(x + 7, y, w - 14, 28, label, 14, WHITE, true, true, false);
        }
    }
    pub fn check_dock(&mut self) -> usize {
        let old = self.cfg.clone();
        self.cfg["dock"] = true.into();
        self.cfg["modules"]["8"] = true.into();
        for top in [false, true] {
            self.cfg["top"] = top.into();
            self.go(0);
            self.render(None);
            let center = |id| {
                let &(_, l, t, r, b) = self.hits.iter().find(|h| h.0 == id).unwrap();
                ((l + r) / 2, (t + b) / 2)
            };
            let (bx, by) = center(87);
            assert!(center(1).0 < bx && bx < center(2).0);
            self.dock_move(bx, by);
            assert!(!self.dock.open);
            self.action(self.zone(bx, by));
            assert!(self.dock.open);
            let pinned: Vec<_> = self
                .pins()
                .into_iter()
                .filter(|p| self.menu.iter().any(|entry| &entry.1 == p))
                .take(12)
                .collect();
            assert_eq!(
                self.dock
                    .items
                    .iter()
                    .filter(|i| i.0 >= 2000)
                    .map(|i| i.2.clone())
                    .collect::<Vec<_>>(),
                pinned
            );
            for _ in 0..60 {
                self.poll_icons();
                if self.dock.pending.is_none() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            self.render(Some("dock-rest.bmp".into()));
            let (tray, _) = self.dock_rects();
            let index = self.dock.items.len() / 2;
            let x = (self.dock.geometry()[index].0 * self.s).round() as i32;
            let y = (tray.top + tray.bottom) / 2;
            self.hover = self.zone(x, y);
            self.dock_move(x, y);
            for _ in 0..18 {
                self.dock_tick()
            }
            assert!(self.dock.zoom[index] > 0.95);
            self.render(Some(
                if top {
                    "dock-top.bmp"
                } else {
                    "dock-bottom.bmp"
                }
                .into(),
            ));
            for ((id, _, path, _), (cx, _)) in self.dock.items.iter().zip(self.dock.geometry()) {
                assert_eq!(self.zone((cx * self.s).round() as i32, y), *id);
                if *id >= 2000 {
                    assert_eq!(&self.context_target(*id).unwrap().1, path);
                }
            }
            self.action(87);
            assert!(!self.dock.open);
            self.go(8);
            assert!(!self.dock.open);
            self.render(None);
            assert!(self.hits.iter().any(|hit| hit.0 == 86));
        }
        self.cfg = old;
        self.go(0);
        self.dock.icons.values().filter(|v| v.is_some()).count()
    }
}
