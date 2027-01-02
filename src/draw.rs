use super::*;
pub const WHITE: u32 = 0xffffff;
pub const DIM: u32 = 0xcacaca;
pub const BG: u32 = 0x000000;
pub const CARD: u32 = 0x101010;
pub const AMBER: u32 = 0xffbd76;
pub const ACCENTS: [u32; 6] = [WHITE, 0x5de6d2, 0x93bdff, 0xd3a8ff, 0xffb875, 0xff92ae];
pub const W: i32 = 976;
pub const H: i32 = 36;
pub const EXTRA: i32 = 418;
pub fn mix(a: u32, b: u32, n: i32) -> u32 {
    let mut value = 0;
    for shift in [0, 8, 16] {
        value |= ((((a >> shift) & 255) * (100 - n) as u32 + ((b >> shift) & 255) * n as u32) / 100)
            << shift
    }
    value
}
fn bgr(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub struct Canvas {
    pub dc: HDC,
    old: HGDIOBJ,
    bmp: HBITMAP,
    buf: *mut u32,
    pub s: f64,
    pub w: i32,
    pub h: i32,
    pub y: i32,
    pub accent: u32,
    pub hits: Vec<(i32, i32, i32, i32, i32)>,
    pub hover: i32,
    pub glow: i32,
}
impl Canvas {
    pub fn p(&self, x: i32) -> i32 {
        (x as f64 * self.s).round() as i32
    }
    pub unsafe fn new(s: f64, w: i32, h: i32, accent: u32, hover: i32, glow: i32) -> Self {
        let dc = CreateCompatibleDC(null_mut());
        let mut info = BITMAPINFO::default();
        let head = &mut info.bmiHeader;
        head.biSize = size_of_val(head) as u32;
        head.biWidth = w;
        head.biHeight = -h;
        head.biPlanes = 1;
        head.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            std::process::exit(2)
        }
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as i32);
        let mut c = Self {
            dc,
            old,
            bmp,
            buf: bits.cast(),
            s,
            w,
            h,
            y: 0,
            accent,
            hits: vec![],
            hover,
            glow,
        };
        c.rect(-1, -1, W + 3, H + EXTRA + 3, 0, BG);
        c
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            let brush = CreateSolidBrush(bgr(color));
            let old = SelectObject(self.dc, brush);
            let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            RoundRect(
                self.dc,
                self.p(x),
                self.p(y + self.y),
                self.p(x + w) + 1,
                self.p(y + self.y + h) + 1,
                self.p(r * 2),
                self.p(r * 2),
            );
            SelectObject(self.dc, old);
            SelectObject(self.dc, pen);
            DeleteObject(brush);
        }
    }
    pub fn print(
        &self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: &str,
        size: i32,
        color: u32,
        bold: bool,
        center: bool,
        icon: bool,
    ) {
        unsafe {
            let font = CreateFontW(
                -self.p(size.min((h * 4 / 5).max(1))),
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                wide(if icon {
                    "Segoe Fluent Icons"
                } else {
                    "Segoe UI"
                })
                .as_ptr(),
            );
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, bgr(color));
            let mut rc = RECT {
                left: self.p(x),
                top: self.p(y + self.y),
                right: self.p(x + w),
                bottom: self.p(y + self.y + h),
            };
            let mut value = wide(text);
            DrawTextW(
                self.dc,
                value.as_mut_ptr(),
                -1,
                &mut rc,
                DT_SINGLELINE
                    | DT_VCENTER
                    | DT_END_ELLIPSIS
                    | DT_NOPREFIX
                    | if center { DT_CENTER } else { 0 },
            );
            SelectObject(self.dc, old);
            DeleteObject(font);
        }
    }
    pub fn text(&self, x: i32, y: i32, w: i32, t: &str, size: i32, col: u32) {
        self.print(x, y, w, size + 9, t, size, col, size >= 15, false, false)
    }
    pub fn icon(&self, x: i32, y: i32, w: i32, h: i32, t: &str, size: i32, col: u32) {
        self.print(x, y, w, h, t, size, col, false, true, true)
    }
    pub fn hit(&mut self, id: i32, x: i32, y: i32, w: i32, h: i32) {
        self.hits.push((
            id,
            self.p(x),
            self.p(y + self.y),
            self.p(x + w),
            self.p(y + self.y + h),
        ))
    }
    pub fn glow(&self, id: i32, col: u32) -> u32 {
        if self.hover == id {
            mix(col, self.accent, self.glow)
        } else {
            col
        }
    }
    pub fn button(&mut self, id: i32, x: i32, y: i32, w: i32, h: i32, t: &str, active: bool) {
        self.hit(id, x, y, w, h);
        self.rect(
            x,
            y,
            w,
            h,
            16,
            self.glow(
                id,
                if active {
                    mix(CARD, self.accent, 18)
                } else {
                    CARD
                },
            ),
        );
        self.print(
            x,
            y,
            w,
            h,
            t,
            14,
            if active { self.accent } else { WHITE },
            true,
            true,
            false,
        )
    }
    pub fn half(&self) -> Canvas {
        unsafe {
            let mut dest = Canvas::new(
                self.s / 2.,
                self.w / 2,
                self.h / 2,
                self.accent,
                self.hover,
                self.glow,
            );
            GdiFlush();
            let stride = self.w as usize;
            let src = std::slice::from_raw_parts(self.buf, stride * self.h as usize);
            let dst = std::slice::from_raw_parts_mut(dest.buf, (dest.w * dest.h) as usize);
            for (y, line) in dst.chunks_exact_mut(stride / 2).enumerate() {
                for (x, v) in line.iter_mut().enumerate() {
                    let i = y * 2 * stride + x * 2;
                    let (a, b, d, e) = (src[i], src[i + 1], src[i + stride], src[i + stride + 1]);
                    let avg = |mask: u32| {
                        (((a & mask) + (b & mask) + (d & mask) + (e & mask)) >> 2) & mask
                    };
                    *v = avg(0xff00ff) | avg(0xff00)
                }
            }
            dest.hits = self
                .hits
                .iter()
                .map(|&(i, l, t, r, b)| (i, l / 2, t / 2, r / 2, b / 2))
                .collect();
            dest
        }
    }
    pub fn light(&mut self, bar_only: Option<RECT>) {
        unsafe {
            GdiFlush();
            let rows = bar_only.map_or(0..self.h, |bar| bar.top..bar.bottom);
            let pixels = std::slice::from_raw_parts_mut(self.buf, (self.w * self.h) as usize);
            for v in &mut pixels[(rows.start * self.w) as usize..(rows.end * self.w) as usize] {
                let [b, g, r, _] = v.to_le_bytes();
                let pivot = 255 + b.max(g).max(r) as i32 * -1 - b.min(g).min(r) as i32;
                *v = u32::from_le_bytes([
                    (b as i32 + pivot) as u8,
                    (g as i32 + pivot) as u8,
                    (r as i32 + pivot) as u8,
                    255,
                ]);
            }
        }
    }
    pub fn paint(
        &mut self,
        hwnd: HWND,
        bright: bool,
        alpha: u32,
        radius: f32,
        parts: Option<(RECT, RECT)>,
        dock: bool,
        save: Option<PathBuf>,
    ) {
        unsafe {
            GdiFlush();
            let pixels = std::slice::from_raw_parts_mut(self.buf, (self.w * self.h) as usize);

            let floating = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED != 0;

            // Straight black pigment and independent coverage for the glass and the keys.
            for (i, v) in pixels.iter_mut().enumerate() {
                let rgb = *v & 0xffffff;
                // Distance to the rounded boundary controls both the edge and its soft highlight.
                let y = (i as i32 / self.w) as f32 + 0.5;
                let x = (i as i32 % self.w) as f32 + 0.5;
                let (x, y, width, height, radius, alpha) = if let Some((panel, bar)) = parts {
                    let is_bar = y >= bar.top as f32 && y < bar.bottom as f32;
                    let r = if is_bar { bar } else { panel };
                    let height = (r.bottom - r.top) as f32;
                    (
                        x - r.left as f32,
                        y - r.top as f32,
                        (r.right - r.left) as f32,
                        height,
                        if is_bar { height / 2. } else { radius },
                        if is_bar && alpha != 255 {
                            96
                        } else if dock && alpha != 255 {
                            160
                        } else {
                            alpha
                        },
                    )
                } else {
                    (x, y, self.w as f32, self.h as f32, radius, alpha)
                };
                let dx = radius - x.min(width - x);
                let dy = radius - y.min(height - y);
                let depth = radius
                    - if dx > 0. && dy > 0. {
                        (dx * dx + dy * dy).sqrt()
                    } else {
                        dx.max(dy)
                    };
                let coverage = if floating {
                    (depth + 0.5).clamp(0., 1.)
                } else {
                    1.
                };
                // Raised app tiles and their label extend past the dock glass.
                // Empty pixels above the bar stay transparent to mouse events.
                if dock
                    && parts.is_some_and(|(_, bar)| {
                        let row = i as i32 / self.w;
                        row < bar.top || row >= bar.bottom
                    })
                {
                    if rgb != BG {
                        *v = 0xff000000 | rgb;
                    } else {
                        let opacity = ((alpha.min(255) as f32) * coverage).round() as u32;
                        *v = (opacity << 24) | if bright { opacity * 0x010101 } else { 0 };
                    }
                    continue;
                }
                let glass = floating && alpha < 255;
                let light = bright;
                let tone = if light { 0xffffff - rgb } else { rgb };
                let (base, opacity) = if glass && (tone == CARD || tone == 0x050505) {
                    (0x151515, alpha + 10)
                } else if glass
                    && tone > CARD
                    && (tone & 255) < 100
                    && ((tone >> 8) & 255) < 100
                    && (tone >> 16) < 100
                {
                    (tone, alpha + 40)
                } else if tone == BG {
                    (BG, alpha)
                } else if floating && tone <= CARD && tone % 0x010101 == 0 && tone != 0x050505 {
                    (0, (alpha + 3 * (tone & 255)).min(255))
                } else if tone == CARD {
                    (
                        if floating { 0 } else { CARD },
                        if floating {
                            (alpha + 48).min(255)
                        } else {
                            (alpha + 24).min(255)
                        },
                    )
                } else if tone == 0x050505 {
                    (0, (alpha + 72).min(255))
                } else {
                    (tone, 255)
                };
                // Premultiply a white reflection over the tinted background only.
                let reflection = if glass && tone == BG {
                    let top = 1. - y / height;
                    let rim = (1.5 - depth).clamp(0., 1.);
                    (top * top * 9. + rim * (32. + top * 43.)).round() as u32
                } else {
                    0
                };
                let a = ((opacity + (255 - opacity) * reflection / 255) as f32 * coverage).round()
                    as u32;
                let tint = if light { 0xffffff - base } else { base };
                let chan = |shift: u32| {
                    if reflection != 0 && !light {
                        (reflection as f32 * coverage).round() as u32
                    } else {
                        (((tint >> shift) & 255) * a + 127) / 255
                    }
                };
                *v = (a << 24) | (chan(16) << 16) | (chan(8) << 8) | chan(0);
            }
            if let Some(f) = save {
                let len = (pixels.len() * 4) as u32;
                let mut file = b"BM".to_vec();
                for i in [
                    54 + len,
                    0,
                    54,
                    40,
                    self.w as u32,
                    (-self.h) as u32,
                    0x200001,
                    0,
                    len,
                    0,
                    0,
                    0,
                    0,
                ] {
                    file.extend(i.to_le_bytes())
                }
                file.extend(std::slice::from_raw_parts(
                    self.buf as *const u8,
                    len as usize,
                ));
                let _ = fs::write(f, file);
            }

            if floating {
                let size = SIZE {
                    cx: self.w,
                    cy: self.h,
                };
                let src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: 0,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: 1,
                };
                if UpdateLayeredWindow(
                    hwnd,
                    null_mut(),
                    std::ptr::null(),
                    &size,
                    self.dc,
                    &src,
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0
                {
                    return;
                }
                SetWindowLongW(
                    hwnd,
                    GWL_EXSTYLE,
                    GetWindowLongW(hwnd, GWL_EXSTYLE) & !(WS_EX_LAYERED as i32),
                );
            }
            let dc = GetDC(hwnd);
            BitBlt(dc, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
            ReleaseDC(hwnd, dc);
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
