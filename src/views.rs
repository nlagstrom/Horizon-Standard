use super::*;
pub(crate) fn tile(
    c: &mut Canvas,
    id: i32,
    x: i32,
    y: i32,
    w: i32,
    title: &str,
    val: &str,
    color: u32,
) {
    c.rect(x, y, w, 84, 15, c.glow(id, CARD));
    if id > 0 {
        c.hit(id, x, y, w, 84)
    }
    c.text(x + 18, y + 11, w - 32, title, 13, DIM);
    c.text(x + 18, y + 32, w - 30, val, 26, color);
}
pub(crate) fn line(c: &mut Canvas, x: i32, y: i32, w: i32, label: &str, val: &str, color: u32) {
    c.text(x, y, w * 2 / 3, label, 15, WHITE);
    c.print(
        x + w * 2 / 3,
        y,
        w / 3,
        24,
        val,
        15,
        color,
        true,
        true,
        false,
    )
}
fn calendar(c: &mut Canvas, t: SYSTEMTIME, delta: i32) {
    let months = [
        tr("Januari", "January"),
        tr("Februari", "February"),
        tr("Mars", "March"),
        "April",
        tr("Maj", "May"),
        tr("Juni", "June"),
        tr("Juli", "July"),
        tr("Augusti", "August"),
        "September",
        tr("Oktober", "October"),
        "November",
        "December",
    ];
    let n = t.wYear as i32 * 12 + t.wMonth as i32 - 1 + delta;
    let y = n / 12;
    let m = n % 12;
    let mut days = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
        days[1] = 29
    }
    let prev = y - 1;
    let offset =
        (prev * 365 + prev / 4 - prev / 100 + prev / 400 + days[..m as usize].iter().sum::<i32>())
            % 7;
    c.text(
        30,
        75,
        260,
        &format!("{} {}", months[m as usize], y),
        21,
        WHITE,
    );
    c.button(26, 330, 74, 45, 33, "‹", false);
    c.button(28, 384, 74, 86, 33, tr("I dag", "Today"), delta == 0);
    c.button(27, 479, 74, 45, 33, "›", false);
    for (i, s) in [
        tr("Mån", "Mon"),
        tr("Tis", "Tue"),
        tr("Ons", "Wed"),
        tr("Tor", "Thu"),
        tr("Fre", "Fri"),
        tr("Lör", "Sat"),
        tr("Sön", "Sun"),
    ]
    .iter()
    .enumerate()
    {
        c.print(
            27 + 73 * i as i32,
            119,
            63,
            29,
            s,
            13,
            DIM,
            true,
            true,
            false,
        )
    }
    for d in 1..=days[m as usize] {
        let k = d - 1 + offset;
        let x = 27 + 73 * (k % 7);
        let y = 156 + 39 * (k / 7);
        let today = delta == 0 && d == t.wDay as i32;
        if today {
            c.rect(x + 13, y, 36, 34, 16, c.accent)
        }
        c.print(
            x,
            y,
            63,
            34,
            &d.to_string(),
            16,
            if today {
                BG
            } else if k % 7 >= 5 {
                DIM
            } else {
                WHITE
            },
            true,
            true,
            false,
        )
    }
}
impl Horizon {
    pub fn render(&mut self, save: Option<PathBuf>) {
        let data = self.cloud.lock().unwrap().clone();
        let city = self.cfg["city"].as_str().unwrap_or("");
        let d = if !self.enabled(2) || city.is_empty() || data["query"] != city {
            Value::Null
        } else {
            data
        };
        #[cfg(horizon_addons)]
        let d = self.extra_weather(d, city);
        let t = stats::clock();
        let st = &self.st;
        let sound = self.sound.lock().unwrap().clone();
        let color = ACCENTS[self.cfg["tone"].as_u64().unwrap_or(0).min(5) as usize];
        let scale = if self.s <= 1.5 { 2 } else { 1 };
        let mut c = unsafe {
            Canvas::new(
                self.s * scale as f64,
                self.width * scale,
                self.height * scale,
                color,
                self.hover,
                self.glow,
            )
        };
        let time = format!("{:02}:{:02}", t.wHour, t.wMinute);

        let weather = val(&d["temp"], "°");
        let gpu = st.gpu.map(|v| format!("{v:.0} %")).unwrap_or("–".into());
        if self.mini {
            c.hit(68, 0, 0, 212, 40);
            c.icon(2, 0, 41, 40, "\u{e70e}", 16, color);
            c.text(45, 7, 70, &time, 17, WHITE);
            #[cfg(horizon_addons)]
            let custom = self.extra_mini(&mut c, color);
            #[cfg(not(horizon_addons))]
            let custom = false;
            if !custom && self.enabled(0) {
                c.text(112, 8, 98, &format!("CPU {:.0} %", st.cpu), 15, color);
            }
            let mut c = if scale == 2 { c.half() } else { c };
            if self.pref("light") {
                c.light(None)
            };
            c.paint(
                self.h,
                self.pref("light"),
                if self.pref("solid") { 255 } else { 106 },
                self.height as f32 / 2.,
                None,
                false,
                save,
            );
            self.hits = c.hits.clone();
            self.dirty = false;
            return;
        }
        let audio = if sound.mute && self.volume_display.is_none() {
            tr("Tyst", "Muted").into()
        } else {
            sound.volume.map_or("–".into(), |v| format!("{v} %"))
        };
        let mut preview = None;
        c.y = if self.page != 0 && !self.top() {
            EXTRA
        } else {
            0
        };
        let parts = if self.dock.open {
            Some(self.dock_rects())
        } else {
            self.panel_rects()
        };
        if let Some((_, bar)) = parts {
            c.y = 0;
            unsafe {
                SetViewportOrgEx(c.dc, 0, bar.top * scale, null_mut());
            }
        }
        let bh = self.bar_height();
        let mut items = vec![(1, 49, "\u{e721}", ""), (2, 49, "\u{e7c4}", "")];
        if self.enabled(0) {
            items.extend([(3, 116, "\u{e9d9}", "CPU"), (4, 120, "\u{e753}", "GPU")]);
        }
        if self.enabled(1) {
            items.push((411, 120, "\u{e753}", "VPS"));
        }
        if self.enabled(8) {
            items.push((5, 187, "\u{e706}", ""));
        }
        if self.enabled(0) {
            items.push((10, 117, "\u{e950}", "RAM"));
        }
        if self.enabled(3) {
            items.push((6, 83, "\u{e767}", ""));
        }
        if self.enabled(2) {
            items.push((7, 139, "\u{e787}", ""));
        }
        for (i, icon) in ["\u{e724}", "\u{e715}", "\u{e8bd}", "\u{e71b}"]
            .iter()
            .enumerate()
        {
            if self.enabled(4 + i) {
                items.push((if i == 3 { 417 } else { 440 + i as i32 }, 49, *icon, ""));
            }
        }
        #[cfg(horizon_addons)]
        self.extra_items(&mut items);
        if self.pref("dock") {
            items.insert(1, (87, 49, "", ""));
        }
        items.push((8, 49, "\u{e713}", ""));
        let gap = 5;
        let available = W - 20 - gap * (items.len() as i32 - 1);
        let fixed = items.iter().filter(|v| v.1 < 60).count() as i32 * 49;
        let flex = items.iter().map(|v| v.1).sum::<i32>() - fixed;
        let ratio = ((available - fixed) as f64 / flex.max(1) as f64).min(1.25);
        let width = |w: i32| if w < 60 { w } else { (w as f64 * ratio) as i32 };
        let mut next = 10 + (available - items.iter().map(|v| width(v.1)).sum::<i32>()) / 2;
        for (id, nominal, ico, caption) in items {
            let w = width(nominal);
            let x = next;
            next += w + gap;
            #[cfg(horizon_addons)]
            let selected = self.extra.selected(id, self.page);
            #[cfg(not(horizon_addons))]
            let selected = false;
            let active = selected
                || (id == 87 && self.dock.open)
                || (id != 10 && id == self.page)
                || (id == 411 && self.page == 10)
                || (id == 417 && self.page == 13);
            let fill = if active {
                mix(CARD, color, 18)
            } else if id == 5 {
                0x050505
            } else {
                CARD
            };
            let fg = color;
            let pill = (bh - 2).min(28);
            let y = (bh - pill) / 2;
            if self.hover == id || active {
                c.rect(x, y, w, pill, pill / 2, c.glow(id, fill));
            }
            c.hit(id, x, 0, w, bh);
            if id == 87 {
                let side = ((bh - 6) / 2).clamp(4, 6);
                for dx in [0, side + 3] {
                    for dy in [0, side + 3] {
                        c.rect(
                            x + (w - side * 2 - 3) / 2 + dx,
                            (bh - side * 2 - 3) / 2 + dy,
                            side,
                            side,
                            2,
                            fg,
                        );
                    }
                }
                continue;
            }
            if id == 8 && updates::available() {
                c.rect(x + w - 11, bh / 2 - 9, 7, 7, 4, color);
            }
            #[cfg(horizon_addons)]
            if self.extra_draw(&mut c, id, x, w, bh, ico, color, &sound) {
                continue;
            }
            if id == 411 {
                let hosts = self.hosts();
                let host = hosts
                    .get(self.hub.selected)
                    .map(String::as_str)
                    .unwrap_or("");
                let status = self.hub.status(host);
                let bad = status.error.is_some()
                    || status.data["prometheus"] == false
                    || status.data["alerts"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
                    || status.data["checks"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|v| v["ok"] == false));
                let cpu = if status.healthy() {
                    status.data["cpu"]
                        .as_f64()
                        .map(|v| format!("{v:.0}%"))
                        .unwrap_or("–".into())
                } else if bad {
                    "!".into()
                } else {
                    "–".into()
                };
                c.print(
                    x,
                    0,
                    w,
                    bh,
                    &format!("VPS {cpu}"),
                    14,
                    if bad { AMBER } else { color },
                    true,
                    true,
                    false,
                );
                continue;
            }
            if id == 6 && w < 83 {
                if self.volume_display.is_some() {
                    c.print(
                        x,
                        0,
                        w,
                        bh,
                        &audio,
                        13,
                        if sound.mute { AMBER } else { fg },
                        true,
                        true,
                        false,
                    );
                    continue;
                }
                c.icon(
                    x,
                    0,
                    w,
                    bh,
                    if sound.mute { "\u{e74f}" } else { ico },
                    18,
                    fg,
                );
                continue;
            }
            if nominal < 60 {
                c.icon(x, 0, w, bh, ico, 18, WHITE);
                continue;
            }
            if id == 7 {
                c.print(
                    x,
                    0,
                    w,
                    bh,
                    &if w < 122 {
                        format!(
                            "{time}  {}",
                            d["temp"]
                                .as_f64()
                                .map(|t| format!("{t:.0}°"))
                                .unwrap_or_default()
                        )
                    } else {
                        format!("{time}  ·  {weather}")
                    },
                    15,
                    WHITE,
                    true,
                    true,
                    false,
                );
                continue;
            }
            if id == 5 {
                let (_side, big, action) =
                    if self.enabled(3) && !self.pref("quiet") && !sound.title.is_empty() {
                        ("MEDIA", sound.title.clone(), 6)
                    } else {
                        (
                            "HORIZON",
                            tr("Mina favoriter", "My favorites").to_owned(),
                            5,
                        )
                    };
                c.hit(action, x, 0, w, bh);
                if w < 177 && action == 5 {
                    c.print(
                        x,
                        0,
                        w,
                        bh,
                        tr("★ Favoriter", "★ Favorites"),
                        14,
                        WHITE,
                        true,
                        true,
                        false,
                    );
                    continue;
                }
                for j in 0..5 {
                    let a = [4, 10, 17, 12, 6][j].min(bh - 2);
                    c.rect(
                        x + 16 + 5 * j as i32,
                        bh / 2 - a / 2,
                        3,
                        a,
                        2,
                        if action == 6 { AMBER } else { fg },
                    )
                }
                c.print(x + 48, 0, w - 53, bh, &big, 15, WHITE, true, false, false);
                continue;
            }
            let v = match id {
                3 => format!("{:.0} %", st.cpu),
                4 => gpu.clone(),
                10 => format!("{:.0}%", st.ram),
                _ => audio.clone(),
            };
            c.icon(
                x + 3,
                0,
                32,
                bh,
                if id == 6 && sound.mute {
                    "\u{e74f}"
                } else {
                    ico
                },
                18,
                fg,
            );
            let label = if id == 6 || w < 93 {
                v
            } else {
                format!("{caption} {v}")
            };
            c.print(x + 33, 0, w - 33, bh, &label, 13, WHITE, true, false, false)
        }
        if self.dock.open {
            let (tray, bar) = parts.unwrap();
            for (_, _, t, _, b) in &mut c.hits {
                *t = bar.top * scale;
                *b = bar.bottom * scale;
            }
            unsafe {
                SetViewportOrgEx(c.dc, 0, 0, null_mut());
            }
            self.draw_dock(&mut c, tray);
        }
        if self.page != 0 {
            c.y = if self.top() { bh } else { 0 };
            let start = c.hits.len();
            if let Some((panel, bar)) = parts {
                for (_, _, t, _, b) in &mut c.hits {
                    *t = bar.top * scale;
                    *b = bar.bottom * scale;
                }
                c.s = self.panel_scale() * scale as f64;
                c.y = 0;
                unsafe {
                    SetViewportOrgEx(c.dc, panel.left * scale, panel.top * scale, null_mut());
                }
            } else {
                c.rect(18, 0, W - 36, 1, 0, 0x303030);
            }

            let titles = [
                "",
                "Start",
                tr("Öppna fönster", "Open windows"),
                tr("Den här datorn", "This PC"),
                tr("Grafik och minne", "Graphics & memory"),
                tr("Favoriter", "Favorites"),
                tr("Medier & snabbval", "Media & shortcuts"),
                tr("Kalender", "Calendar"),
                tr("Inställningar", "Settings"),
                tr("Moduler", "Modules"),
                tr("Servrar", "Servers"),
                tr("Ny server", "Add server"),
                tr("Välj app", "Choose app"),
                tr("Genvägar", "Shortcuts"),
                tr("Ta bort", "Remove"),
            ];
            #[cfg(horizon_addons)]
            let title = titles
                .get(self.page as usize)
                .copied()
                .unwrap_or_else(|| self.extra.title(self.page));
            #[cfg(not(horizon_addons))]
            let title = titles[self.page as usize];
            c.text(26, 13, 340, title, 24, WHITE);
            let tabs = [
                (3, 0, tr("Dator", "PC")),
                (4, 0, tr("Grafik", "Graphics")),
                (411, 1, tr("Server", "Server")),
                (5, 8, tr("Favoriter", "Favorites")),
                (6, 3, "Media"),
                (7, 2, tr("Datum", "Date")),
                (410, 99, tr("Moduler", "Modules")),
                (8, 99, tr("Inställningar", "Settings")),
            ];
            let tabs: Vec<_> = tabs
                .into_iter()
                .filter(|(_, key, _)| *key == 99 || self.enabled(*key))
                .collect();
            #[cfg(horizon_addons)]
            let tabs = self.extra_tabs(tabs);
            let step = (640 / tabs.len() as i32).min(108);
            for (i, &(id, _, label)) in tabs.iter().enumerate() {
                let active = match id {
                    410 => self.page == 9,
                    411 => self.page == 10,
                    #[cfg(horizon_addons)]
                    i if i >= 500 => self.extra.selected(i, self.page),
                    _ => id == self.page,
                };
                c.button(
                    if active { 0 } else { id },
                    894 - (tabs.len() - i) as i32 * step,
                    16,
                    step - 4,
                    33,
                    if id == 8 && step < 100 {
                        tr("Val", "Settings")
                    } else {
                        label
                    },
                    active,
                )
            }
            c.button(9, 899, 16, 48, 33, "×", false);
            match self.page {
                1 => {
                    let fav = self.showing_favorites();
                    c.button(318, 26, 71, 114, 40, tr("Favoriter", "Favorites"), fav);
                    c.button(319, 146, 71, 126, 40, tr("Alla program", "All apps"), !fav);
                    c.rect(280, 69, 310, 44, 12, CARD);
                    c.icon(284, 69, 42, 44, "\u{e721}", 17, color);
                    c.text(
                        326,
                        77,
                        250,
                        if self.query.is_empty() {
                            tr("Sök bland alla program…", "Search apps…")
                        } else {
                            &self.query
                        },
                        17,
                        WHITE,
                    );
                    let matches = self.matches();
                    if matches.is_empty() {
                        c.text(
                            36,
                            136,
                            450,
                            if fav {
                                tr(
                                    "Fäst program med stjärnan i Alla program.",
                                    "Pin apps with the star in All apps.",
                                )
                            } else {
                                tr("Inga matchande genvägar", "No matching shortcuts")
                            },
                            16,
                            DIM,
                        )
                    }
                    for (j, &idx) in matches.iter().skip(self.offset).take(7).enumerate() {
                        let y = 124 + 39 * j as i32;
                        let id = 2000 + idx as i32;
                        c.rect(
                            26,
                            y,
                            564,
                            36,
                            9,
                            c.glow(
                                id,
                                if self.chosen == j + self.offset {
                                    CARD
                                } else {
                                    BG
                                },
                            ),
                        );
                        let sortable = fav && matches.len() > 1;
                        c.hit(id, 26, y, if sortable { 420 } else { 508 }, 36);
                        if sortable {
                            let row = self.offset + j;
                            for (down, label) in [(0, "↑"), (1, "↓")] {
                                if (down == 0 && row == 0)
                                    || (down == 1 && row + 1 == matches.len())
                                {
                                    continue;
                                }
                                let button = 330 + 2 * j as i32 + down;
                                let x = 446 + down * 44;
                                c.hit(button, x, y, 44, 36);
                                if self.hover == button {
                                    c.rect(x + 3, y + 2, 38, 32, 12, c.glow(button, CARD));
                                }
                                c.print(
                                    x,
                                    y,
                                    44,
                                    36,
                                    label,
                                    18,
                                    if self.hover == button { color } else { DIM },
                                    false,
                                    true,
                                    false,
                                );
                            }
                        }
                        let pinned = self.pins().contains(&self.menu[idx].1);
                        let star = 300 + j as i32;
                        c.hit(star, 534, y, 56, 36);
                        c.icon(
                            534,
                            y,
                            56,
                            36,
                            if pinned { "\u{e735}" } else { "\u{e734}" },
                            17,
                            if pinned {
                                0xffc45c
                            } else if self.hover == star {
                                WHITE
                            } else {
                                DIM
                            },
                        );
                        c.icon(30, y, 42, 36, "\u{e71d}", 15, color);
                        c.text(
                            78,
                            y + 5,
                            if sortable { 364 } else { 453 },
                            &self.menu[idx].0,
                            15,
                            WHITE,
                        )
                    }
                    if fav && matches.len() > 1 {
                        c.button(322, 620, 71, 113, 40, tr("Sortera A–Ö", "Sort A–Z"), false);
                        c.text(
                            745,
                            78,
                            205,
                            tr("Dra eller använd ↑ ↓", "Drag or use ↑ ↓"),
                            15,
                            DIM,
                        );
                    } else {
                        c.text(
                            620,
                            72,
                            320,
                            tr(
                                "Stjärnan fäster eller lossar",
                                "Click a star to pin or unpin",
                            ),
                            16,
                            WHITE,
                        );
                    }
                    let actions = [
                        (11, tr("Mina favoriter", "My favorites")),
                        (12, tr("Grafik", "Graphics")),
                        (13, tr("Kalender", "Calendar")),
                        (64, tr("Inställningar", "Settings")),
                        (14, tr("Utforskaren", "File Explorer")),
                        (15, tr("Aktivitetshanteraren", "Task Manager")),
                    ];
                    #[cfg(horizon_addons)]
                    let actions = self.extra_start(actions.to_vec());
                    let row_height = if actions.len() > 8 {
                        39
                    } else if actions.len() > 6 {
                        49
                    } else {
                        62
                    };
                    for (i, (id, name)) in actions.iter().enumerate() {
                        c.button(
                            *id,
                            620 + 165 * (i % 2) as i32,
                            115 + row_height * (i / 2) as i32,
                            158,
                            row_height - 9,
                            name,
                            false,
                        )
                    }
                    c.text(
                        620,
                        316,
                        318,
                        &format!(
                            "{} {}",
                            matches.len(),
                            tr(
                                "träffar  ·  ↑  ↓  för att välja",
                                "results  ·  ↑  ↓  to select"
                            )
                        ),
                        14,
                        DIM,
                    );
                    c.text(
                        620,
                        346,
                        318,
                        tr(
                            "Enter öppnar   ·   Esc stänger",
                            "Enter to open   ·   Esc to close",
                        ),
                        14,
                        DIM,
                    );
                    if self.save_failed {
                        c.text(
                            620,
                            375,
                            320,
                            tr("Kunde inte spara favoriter", "Could not save favorites"),
                            14,
                            0xff9966,
                        )
                    }
                }
                2 => {
                    c.button(29, 25, 70, 105, 34, tr("Uppdatera", "Refresh"), false);
                    c.button(30, 136, 70, 38, 34, "↑", false);
                    c.button(31, 179, 70, 38, 34, "↓", false);
                    c.button(79, 224, 70, 36, 34, "−", false);
                    c.print(
                        261,
                        70,
                        62,
                        34,
                        &format!("{} %", self.zoom()),
                        15,
                        WHITE,
                        true,
                        true,
                        false,
                    );
                    c.button(80, 325, 70, 36, 34, "+", false);
                    for (j, w) in self.wins.iter().enumerate().skip(self.offset).take(6) {
                        let id = 1000 + j as i32;
                        let y = 116 + 47 * (j - self.offset) as i32;
                        c.button(id, 25, y, 336, 43, "", j == self.preview);
                        if !w.icon.is_null() {
                            unsafe {
                                DrawIconEx(
                                    c.dc,
                                    c.p(36),
                                    c.p(c.y + y + 10),
                                    w.icon,
                                    c.p(23),
                                    c.p(23),
                                    0,
                                    null_mut(),
                                    DI_NORMAL,
                                );
                            }
                        }
                        c.text(71, y + 9, 243, &w.name, 15, WHITE);
                        c.hit(-id, 318, y, 43, 43);
                        let hot = self.hover == -id;
                        if hot {
                            c.rect(322, y + 4, 35, 35, 16, 0xb33140);
                        }
                        c.print(
                            318,
                            y,
                            43,
                            43,
                            "×",
                            22,
                            if hot { WHITE } else { DIM },
                            false,
                            true,
                            false,
                        );
                    }
                    c.rect(376, 70, 573, 322, 12, CARD);
                    if let Some(w) = self.wins.get(self.preview) {
                        c.hit(1000 + self.preview as i32, 376, 70, 573, 322);
                        c.print(
                            384,
                            185,
                            550,
                            64,
                            tr("Klicka för att visa fönstret", "Click to show this window"),
                            16,
                            DIM,
                            false,
                            true,
                            false,
                        );
                        preview = Some((
                            w.handle,
                            RECT {
                                left: c.p(381),
                                right: c.p(944),
                                top: c.p(c.y + 75),
                                bottom: c.p(c.y + 387),
                            },
                        ))
                    } else {
                        c.text(
                            406,
                            194,
                            492,
                            tr("Inga fönster att visa", "No windows to show"),
                            18,
                            DIM,
                        )
                    }
                }
                3 => {
                    for (j, (label, n)) in [
                        ("Processor", st.cpu),
                        (tr("Arbetsminne", "Memory"), st.ram),
                        (tr("Disk C · använt", "Disk C · used"), st.disk),
                        (tr("Ledigt på C", "Free on C"), st.free as f64 / 1073741824.),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let x = 26 + j as i32 * 233;
                        tile(
                            &mut c,
                            15,
                            x,
                            71,
                            222,
                            label,
                            &format!("{n:.0} {}", if j == 3 { "GiB" } else { "%" }),
                            if *n > 90. && j != 3 { AMBER } else { color },
                        )
                    }
                    c.rect(26, 172, 569, 218, 16, CARD);
                    c.text(
                        45,
                        187,
                        492,
                        tr("CPU  /  senaste minuten", "CPU  /  last minute"),
                        17,
                        WHITE,
                    );
                    for i in 0..4 {
                        c.rect(46, 233 + i * 45, 528, 1, 0, 0x383838)
                    }
                    for (j, n) in st.trend.iter().rev().enumerate() {
                        let h = (*n * 1.35) as i32 + 2;
                        c.rect(570 - 9 * j as i32, 370 - h, 6, h, 3, color)
                    }
                    c.text(620, 178, 320, tr("Nätverk", "Network"), 18, WHITE);
                    line(
                        &mut c,
                        620,
                        224,
                        320,
                        tr("Ned  ·  Mbit/s", "Down  ·  Mbps"),
                        &format!("{:.2}", st.rx),
                        color,
                    );
                    line(
                        &mut c,
                        620,
                        260,
                        320,
                        tr("Upp  ·  Mbit/s", "Up  ·  Mbps"),
                        &format!("{:.2}", st.tx),
                        color,
                    );
                    #[cfg(not(horizon_addons))]
                    line(&mut c, 620, 296, 320, "GPU", &gpu, color);
                    #[cfg(horizon_addons)]
                    {
                        line(&mut c, 620, 289, 320, "GPU", &gpu, color);
                        line(
                            &mut c,
                            620,
                            315,
                            320,
                            addons::ADAPTER,
                            if st.adapter_up {
                                tr("Ansluten", "Connected")
                            } else {
                                tr("Av", "Off")
                            },
                            color,
                        );
                    }
                    c.button(
                        15,
                        620,
                        345,
                        322,
                        42,
                        tr("Öppna Aktivitetshanteraren", "Open Task Manager"),
                        false,
                    )
                }

                4 => {
                    tile(
                        &mut c,
                        15,
                        26,
                        74,
                        451,
                        tr("GPU · högsta motorbelastning", "GPU · busiest engine"),
                        &gpu,
                        color,
                    );
                    tile(
                        &mut c,
                        15,
                        490,
                        74,
                        456,
                        tr("Arbetsminne", "Memory"),
                        &format!("{:.0} %", st.ram),
                        WHITE,
                    );
                    for (i, (v, name)) in [
                        (st.gpu, tr("Grafik", "Graphics")),
                        (Some(st.ram), tr("Minne", "Memory")),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let y = 186 + 67 * i as i32;
                        c.text(
                            27,
                            y,
                            510,
                            if v.is_none() {
                                tr("Grafikdata saknas från drivrutinen", "GPU data unavailable")
                            } else {
                                name
                            },
                            16,
                            DIM,
                        );
                        c.rect(26, y + 32, 920, 12, 6, CARD);
                        c.rect(
                            26,
                            y + 32,
                            (v.unwrap_or_default() * 9.2) as i32,
                            12,
                            6,
                            color,
                        )
                    }
                    c.button(
                        15,
                        26,
                        337,
                        450,
                        50,
                        tr("Aktivitetshanteraren", "Task Manager"),
                        true,
                    );
                    c.button(
                        18,
                        490,
                        337,
                        457,
                        50,
                        tr("Bildskärmsinställningar", "Display settings"),
                        false,
                    )
                }
                5 => {
                    let pins = self.pins();
                    c.text(
                        26,
                        71,
                        470,
                        if self.save_failed {
                            tr("Kunde inte spara favoriter", "Could not save favorites")
                        } else {
                            tr(
                                "Fäst med stjärnan i Start. Ta bort med ×.",
                                "Pin with a star in Start. Unpin with ×.",
                            )
                        },
                        15,
                        DIM,
                    );
                    c.button(1, 749, 66, 196, 40, tr("Sök program", "Search apps"), true);
                    if pins.len() > 8 {
                        let pages = pins.len().div_ceil(8);
                        if self.offset > 0 {
                            c.button(320, 506, 66, 50, 40, "←", false)
                        }
                        c.print(
                            560,
                            66,
                            124,
                            40,
                            &format!("{} / {}", self.offset + 1, pages),
                            15,
                            WHITE,
                            false,
                            true,
                            false,
                        );
                        if self.offset + 1 < pages {
                            c.button(321, 688, 66, 50, 40, "→", false)
                        }
                    }
                    if pins.is_empty() {
                        c.text(
                            26,
                            150,
                            850,
                            tr(
                                "Här visas dina favoritprogram",
                                "Your favorites will appear here",
                            ),
                            22,
                            WHITE,
                        )
                    }
                    for (i, path) in pins.iter().skip(self.offset * 8).take(8).enumerate() {
                        let x = 26 + 469 * (i % 2) as i32;
                        let y = 126 + (i / 2) as i32 * 68;
                        if let Some(idx) = self.menu.iter().position(|v| &v.1 == path) {
                            c.button(2000 + idx as i32, x, y, 392, 55, &self.menu[idx].0, false)
                        } else {
                            c.text(
                                x,
                                y + 15,
                                390,
                                tr("Genväg saknas", "Shortcut missing"),
                                15,
                                DIM,
                            )
                        }
                        c.button(310 + i as i32, x + 400, y, 51, 55, "×", false)
                    }
                }
                6 => {
                    c.rect(26, 71, 431, 317, 18, CARD);
                    c.hit(90, 26, 71, 431, 317);
                    c.icon(45, 89, 60, 55, "\u{e8d6}", 32, color);
                    c.text(
                        52,
                        151,
                        380,
                        if sound.title.is_empty() {
                            tr("Ingen aktiv mediesession", "No active media session")
                        } else {
                            &sound.title
                        },
                        21,
                        WHITE,
                    );
                    c.text(52, 184, 378, &sound.artist, 14, DIM);
                    for (i, ico) in ["\u{e892}", "\u{e768}  \u{e769}", "\u{e893}"]
                        .iter()
                        .enumerate()
                    {
                        let x = 48 + 130 * i as i32;
                        c.button(40 + i as i32, x, 231, 123, 50, "", i == 1);
                        c.icon(x, 231, 123, 50, ico, 17, WHITE)
                    }
                    c.button(43, 46, 308, 90, 50, &audio, sound.mute);
                    c.rect(150, 330, 281, 6, 3, 0x454545);
                    c.rect(150, 330, 281 * sound.volume.unwrap_or(0) / 100, 6, 3, color);
                    for i in 0..=100 {
                        c.hit(100 + i, 149 + i * 281 / 100, 307, 4, 50)
                    }
                    c.text(
                        483,
                        77,
                        440,
                        tr("Snabbval i Windows", "Windows shortcuts"),
                        18,
                        WHITE,
                    );
                    for (i, (id, n)) in [
                        (16, "Wi-Fi"),
                        (17, "Bluetooth"),
                        (18, tr("Bildskärm", "Display")),
                        (20, tr("Nattläge", "Night light")),
                        (19, tr("Ljudenheter", "Audio devices")),
                        (23, tr("Volymmixer", "Volume mixer")),
                        (21, tr("Strömläge", "Power mode")),
                        (22, tr("Aviseringar", "Notifications")),
                    ]
                    .iter()
                    .enumerate()
                    {
                        c.button(
                            *id,
                            483 + 235 * (i % 2) as i32,
                            124 + 67 * (i / 2) as i32,
                            225,
                            59,
                            n,
                            false,
                        )
                    }
                }
                7 => {
                    calendar(&mut c, t, self.month);
                    c.rect(558, 70, 391, 324, 18, CARD);
                    let name = d["name"].as_str().unwrap_or(if city.is_empty() {
                        tr("Välj väderort", "Choose a city")
                    } else if d["failed"] == true {
                        tr("Kunde inte hämta vädret", "Could not load weather")
                    } else {
                        tr("Hämtar väder…", "Loading weather…")
                    });
                    c.text(577, 88, 351, name, 19, WHITE);
                    c.text(
                        577,
                        126,
                        351,
                        &format!(
                            "{}   ·   {} {}   ·   {}",
                            weather,
                            tr("Vind", "Wind"),
                            val(&d["wind"], " m/s"),
                            local_time(d["at"].as_i64().unwrap_or_default())
                        ),
                        15,
                        color,
                    );
                    c.rect(576, 173, 354, 44, 10, BG);
                    c.text(
                        589,
                        181,
                        326,
                        if self.query.is_empty() {
                            tr("Skriv ort här…", "Enter a city…")
                        } else {
                            &self.query
                        },
                        16,
                        WHITE,
                    );
                    c.button(
                        32,
                        576,
                        231,
                        173,
                        41,
                        tr("Hämta väder", "Get weather"),
                        true,
                    );
                    c.button(33, 758, 231, 172, 41, tr("Stäng av", "Turn off"), false);
                    c.text(
                        577,
                        286,
                        355,
                        tr(
                            "Orten skickas till Open-Meteo vid hämtning.",
                            "Your city is sent to Open-Meteo on request.",
                        ),
                        14,
                        DIM,
                    );
                    c.button(24, 576, 330, 174, 42, "Open-Meteo ↗", false);
                    c.button(
                        25,
                        758,
                        330,
                        170,
                        42,
                        tr("Datum och tid", "Date and time"),
                        false,
                    )
                }
                8 => {
                    let mode = self.cfg["language"].as_str().unwrap_or("auto");
                    for (n, (key, label)) in
                        [("auto", "Auto"), ("sv", "Svenska"), ("en", "English")]
                            .iter()
                            .enumerate()
                    {
                        c.button(
                            81 + n as i32,
                            26 + 144 * n as i32,
                            68,
                            137,
                            37,
                            label,
                            mode == *key,
                        );
                    }
                    for (j, &co) in ACCENTS.iter().enumerate() {
                        let x = 26 + j as i32 * 72;
                        c.button(49 + j as i32, x, 116, 65, 47, "", co == color);
                        c.rect(x + 20, 128, 24, 24, 12, co)
                    }
                    for (x, id, label) in [
                        (
                            26,
                            73,
                            format!("{} {} px", tr("Höjd", "Height"), self.bar_px()),
                        ),
                        (
                            245,
                            75,
                            format!("{} {} px", tr("Längd", "Width"), self.width),
                        ),
                    ] {
                        c.button(id, x, 178, 38, 42, "−", false);
                        c.print(x + 38, 178, 130, 42, &label, 15, WHITE, true, true, false);
                        c.button(id + 1, x + 168, 178, 38, 42, "+", false);
                    }
                    c.button(
                        58,
                        26,
                        233,
                        235,
                        42,
                        if self.top() {
                            tr("Placering  ·  Överkant", "Position  ·  Top")
                        } else {
                            tr("Placering  ·  Underkant", "Position  ·  Bottom")
                        },
                        false,
                    );
                    c.button(
                        70,
                        270,
                        233,
                        181,
                        42,
                        if self.pref("light") {
                            tr("Ljust tema", "Light theme")
                        } else {
                            tr("Mörkt tema", "Dark theme")
                        },
                        true,
                    );
                    c.button(
                        63,
                        26,
                        288,
                        191,
                        42,
                        tr("Återställ val", "Reset appearance"),
                        false,
                    );
                    c.button(
                        72,
                        226,
                        288,
                        225,
                        42,
                        if self.pref("pinned") {
                            tr("Dölj automatiskt · Av", "Auto-hide · Off")
                        } else {
                            tr("Dölj automatiskt · På", "Auto-hide · On")
                        },
                        !self.pref("pinned"),
                    );
                    for (j, (label, k)) in [
                        (tr("Glaseffekt", "Glass effect"), "solid"),
                        (tr("Animationer", "Animations"), "still"),
                        (tr("Musik i mitten", "Show music in center"), "quiet"),
                        (
                            tr("Spelläge vid helskärm", "Hide in full screen"),
                            "no_game",
                        ),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let active = !self.pref(k);
                        c.button(
                            59 + j as i32,
                            484,
                            68 + j as i32 * 44,
                            462,
                            38,
                            &format!(
                                "{label}    ·    {}",
                                if active {
                                    tr("På", "On")
                                } else {
                                    tr("Av", "Off")
                                }
                            ),
                            active,
                        )
                    }
                    c.button(
                        71,
                        484,
                        244,
                        462,
                        38,
                        if self.replacing {
                            tr("Visa Windows aktivitetsfält", "Show Windows taskbar")
                        } else {
                            tr("Ersätt Windows aktivitetsfält", "Replace Windows taskbar")
                        },
                        self.replacing,
                    );

                    c.button(
                        84,
                        484,
                        289,
                        248,
                        43,
                        if self.pref("no_updates") {
                            tr("Versionskontroll · Av", "Check for updates · Off")
                        } else {
                            tr("Versionskontroll · På", "Check for updates · On")
                        },
                        !self.pref("no_updates"),
                    );
                    c.button(
                        86,
                        740,
                        289,
                        206,
                        43,
                        if self.pref("dock") {
                            tr("Docka · På", "Dock · On")
                        } else {
                            tr("Docka · Av", "Dock · Off")
                        },
                        self.pref("dock"),
                    );
                    c.button(67, 26, 350, 137, 43, tr("Minimera", "Minimize"), true);
                    c.button(66, 171, 350, 146, 43, "Manual", false);
                    c.button(64, 330, 350, 112, 43, "Windows", false);
                    c.button(
                        85,
                        451,
                        350,
                        179,
                        43,
                        if updates::available() {
                            tr("Ny version ↗", "Update ↗")
                        } else {
                            "GitHub ↗"
                        },
                        updates::available(),
                    );
                    c.button(
                        65,
                        645,
                        350,
                        301,
                        43,
                        tr("Avsluta Horizon", "Quit Horizon"),
                        false,
                    )
                }
                9..=14 => self.module_panel(&mut c, color),
                #[cfg(horizon_addons)]
                15.. => self.extra_panel(&mut c, color),
                _ => {}
            }
            if let Some((panel, _)) = parts {
                let (x, y) = (panel.left * scale, panel.top * scale);
                for (_, l, t, r, b) in &mut c.hits[start..] {
                    *l += x;
                    *r += x;
                    *t += y;
                    *b += y;
                }
                if let Some((_, r)) = &mut preview {
                    r.left += x;
                    r.right += x;
                    r.top += y;
                    r.bottom += y;
                }
                unsafe {
                    SetViewportOrgEx(c.dc, 0, 0, null_mut());
                }
            }
        }
        let mut c = if scale == 2 { c.half() } else { c };
        if self.pref("light") {
            c.light(parts.filter(|_| self.dock.open).map(|(_, bar)| bar))
        };
        c.paint(
            self.h,
            self.pref("light"),
            if self.pref("solid") {
                255
            } else if self.page == 0 {
                96
            } else {
                142
            },
            if self.dock.open {
                21. * self.s as f32
            } else if self.page == 0 {
                self.height as f32 / 2.
            } else {
                (44. * self.panel_scale()).round() as f32 / 2.
            },
            parts,
            self.dock.open,
            save,
        );
        self.hits = c.hits.clone();
        if let Some((src, r)) = preview {
            if self.thumb == 0 && !self.diagnostic {
                self.thumb = unsafe {
                    apps::preview(
                        self.h,
                        src,
                        RECT {
                            left: r.left / scale,
                            right: r.right / scale,
                            top: r.top / scale,
                            bottom: r.bottom / scale,
                        },
                    )
                }
            }
        }
        self.dirty = false
    }
}
