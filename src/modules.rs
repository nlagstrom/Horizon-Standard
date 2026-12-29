use super::*;
fn field(c: &mut Canvas, q: &str, hint: &str, x: i32, y: i32, w: i32) {
    c.rect(x, y, w, 42, 12, CARD);
    let s = q
        .chars()
        .rev()
        .take((w / 10) as usize)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<String>();
    c.text(
        x + 14,
        y + 8,
        w - 27,
        if q.is_empty() { hint } else { &s },
        16,
        if q.is_empty() { DIM } else { WHITE },
    );
}
fn metric(v: &Value, end: &str) -> String {
    v.as_f64()
        .map(|n| format!("{n:.1}{end}"))
        .unwrap_or("–".into())
}
fn short(s: &str) -> String {
    s.chars()
        .filter(|ch| {
            !ch.is_control() && !matches!(*ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(55)
        .collect()
}
impl Horizon {
    pub fn module_panel(&self, c: &mut Canvas, color: u32) {
        let names = [
            tr("Dator", "PC"),
            tr("Servrar", "Servers"),
            tr("Väder & datum", "Weather & date"),
            tr("Musik & ljud", "Music & sound"),
            "Telegram",
            tr("E-post", "Mail"),
            "IRC",
            tr("Genvägar", "Shortcuts"),
            tr("Favoriter", "Favorites"),
        ];
        let h = self.hosts();
        let host = h.get(self.hub.selected).map(String::as_str).unwrap_or("");
        match self.page {
            9 => {
                for (i, name) in names.iter().enumerate() {
                    let x = 26 + if i >= 4 && i < 8 { 468 } else { 0 };
                    let y = 69 + if i == 8 { 4 } else { i as i32 % 4 } * 54;
                    let on = self.enabled(i);
                    let label = format!(
                        "{}   ·   {}",
                        name,
                        if on { tr("På", "On") } else { tr("Av", "Off") }
                    );
                    let extra = matches!(i, 1 | 4..=7);
                    c.button(
                        400 + i as i32,
                        x,
                        y,
                        if extra { 192 } else { 451 },
                        45,
                        &label,
                        on,
                    );
                    if extra {
                        let (id, caption) = match i {
                            1 => (411, format!("{}  ·  {}", tr("Hantera", "Manage"), h.len())),
                            7 => (
                                417,
                                format!("{}  ·  {}", tr("Redigera", "Edit"), self.links().len()),
                            ),
                            _ => {
                                let key = &self.cfg["bindings"][(i - 4).to_string()];
                                (
                                    430 + i as i32 - 4,
                                    self.menu
                                        .iter()
                                        .find(|p| key == &p.1)
                                        .map(|p| p.0.clone())
                                        .unwrap_or_else(|| {
                                            #[cfg(horizon_addons)]
                                            if let Some(label) = self.extra_binding(i) {
                                                return label.into();
                                            }
                                            tr("Välj app…", "Choose app…").into()
                                        }),
                                )
                            }
                        };
                        c.button(id, x + 200, y, 251, 45, &caption, false);
                    }
                }
                c.button(
                    419,
                    494,
                    285,
                    451,
                    45,
                    tr("Serverguide ↗", "Server guide ↗"),
                    false,
                );
                #[cfg(horizon_addons)]
                self.extra_options(c);
                #[cfg(not(horizon_addons))]
c.text(28,352,909,if self.hub.note.is_empty(){tr("Välj vad som syns i fältet. Avstängda servrar och väder hämtar inga nya värden.","Choose what appears on the bar. Turning off servers or weather pauses new requests.")}else{&self.hub.note},15,DIM);
            }
            10 if !h.is_empty() => {
                for (i, name) in h.iter().enumerate() {
                    c.button(
                        420 + i as i32,
                        26 + 134 * i as i32,
                        64,
                        127,
                        33,
                        name,
                        i == self.hub.selected,
                    )
                }
                if h.len() < 6 {
                    c.button(412, 836, 64, 110, 33, tr("+ Lägg till", "+ Add"), false)
                }
                let state = self.hub.status(host);
                let v = &state.data;
                let ok = state.healthy();
                let status = if !self.enabled(1) {
                    tr("Pausad", "Paused")
                } else if state.busy {
                    tr("Hämtar…", "Checking…")
                } else if let Some(e) = state.error {
                    e
                } else if ok {
                    tr("Ansluten", "Connected")
                } else {
                    tr("Väntar", "Pending")
                };
                let stamp = if state.last > 0 {
                    local_time(state.last)
                } else {
                    "–".into()
                };
                c.text(
                    29,
                    102,
                    735,
                    &format!(
                        "{}   ·   SSH   /   {}   ·   {}   ·   {}   ·   {}",
                        host,
                        status,
                        stamp,
                        v["window"]
                            .as_f64()
                            .map(|n| format!("Δ {n:.0} s"))
                            .unwrap_or_default(),
                        if v["prometheus"] == true {
                            "Prometheus ✓"
                        } else if v["prometheus"] == false {
                            "Prometheus !"
                        } else {
                            "Horizon Agent"
                        }
                    ),
                    15,
                    if ok && v["prometheus"] != false {
                        color
                    } else {
                        AMBER
                    },
                );
                c.button(
                    479,
                    774,
                    100,
                    169,
                    30,
                    &format!(
                        "{}  {} s",
                        tr("Intervall", "Interval"),
                        servers::interval(&self.cfg, host)
                    ),
                    false,
                );
                let empty = Value::Null;
                let v = if ok { v } else { &empty };
                let docker = if let (Some(a), Some(b)) =
                    (v["docker"][0].as_u64(), v["docker"][1].as_u64())
                {
                    format!("{a} / {b}")
                } else {
                    "–".into()
                };
                for (i, (title, value)) in [
                    ("CPU", metric(&v["cpu"], " %")),
                    ("RAM", metric(&v["ram"], " %")),
                    ("Disk /", metric(&v["disk"], " %")),
                    ("Docker", docker),
                ]
                .iter()
                .enumerate()
                {
                    let x = 26 + i as i32 * 232;
                    c.rect(x, 135, 222, 65, 13, CARD);
                    c.text(x + 14, 141, 175, title, 13, DIM);
                    c.text(x + 14, 159, 190, value, 23, WHITE);
                }
                let up = v["uptime"]
                    .as_f64()
                    .map(|s| format!("{}d {}h", s as u64 / 86400, s as u64 / 3600 % 24))
                    .unwrap_or("–".into());
                let back = v["backup"]
                    .as_i64()
                    .filter(|t| *t > 0 && *t <= epoch())
                    .map(|t| format!("{}h {}m", (epoch() - t) / 3600, (epoch() - t) / 60 % 60))
                    .unwrap_or("–".into());
                for (i, (name, s)) in [
                    (tr("Drifttid", "Uptime"), up),
                    (tr("Last · 1 min", "Load · 1 min"), metric(&v["load"], "")),
                    (
                        "↓ / ↑  Mbit/s",
                        format!(
                            "{} / {}",
                            metric(&v["net"][0], ""),
                            metric(&v["net"][1], "")
                        ),
                    ),
                    (tr("Sedan backup", "Backup age"), back),
                ]
                .iter()
                .enumerate()
                {
                    let y = 211 + i as i32 * 30;
                    c.text(30, y, 160, name, 15, DIM);
                    c.text(190, y, 200, s, 16, WHITE);
                }
                let mut rows: Vec<_> = v["alerts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|s| (format!("!   {}", short(s)), AMBER))
                    .collect();
                if v["monitored"] == true
                    && rows.is_empty()
                    && v["prometheus"] != false
                    && v["checks"]
                        .as_array()
                        .is_some_and(|a| a.iter().all(|c| !c["ok"].is_null()))
                {
                    rows.push((tr("Inga aktiva larm", "No active alerts").into(), color))
                }
                for item in v["checks"].as_array().into_iter().flatten() {
                    let (tag, tint) = match item["ok"].as_bool() {
                        Some(true) => ("✓", WHITE),
                        Some(false) => ("×", AMBER),
                        None => ("?", DIM),
                    };
                    rows.push((
                        format!("{tag}   {}", short(item["name"].as_str().unwrap_or("?"))),
                        tint,
                    ));
                }
                if rows.is_empty() {
                    c.text(
                        417,
                        220,
                        512,
                        if state.error.is_some() {
                            tr(
                                "Kontrollera SSH-alias, nyckel, agent och klocka.",
                                "Check SSH alias, key, agent and clock.",
                            )
                        } else {
                            tr("Larm och kontroller saknas", "No alert or check data")
                        },
                        15,
                        DIM,
                    );
                }
                let off = self.offset.min(rows.len().saturating_sub(1) / 4 * 4);
                for (i, (s, tint)) in rows.iter().skip(off).take(4).enumerate() {
                    c.text(417, 211 + i as i32 * 30, 455, s, 15, *tint);
                }
                if off > 0 {
                    c.button(477, 888, 211, 56, 36, "↑", false)
                }
                if off + 4 < rows.len() {
                    c.button(478, 888, 267, 56, 36, "↓", false)
                }
                c.button(
                    if self.enabled(1) { 415 } else { 401 },
                    26,
                    348,
                    213,
                    43,
                    if self.enabled(1) {
                        tr("Uppdatera", "Refresh")
                    } else {
                        tr("Aktivera", "Enable")
                    },
                    true,
                );
                c.button(417, 250, 348, 224, 43, tr("Genvägar", "Shortcuts"), false);
                c.button(
                    419,
                    485,
                    348,
                    218,
                    43,
                    tr("Serverguide", "Server guide"),
                    false,
                );
                c.button(416, 714, 348, 231, 43, tr("Ta bort…", "Remove…"), false);
            }
            10 | 11 => {
                c.text(
                    40,
                    90,
                    880,
                    tr("Övervaka en Linux-server", "Monitor a Linux server"),
                    25,
                    WHITE,
                );
                c.text(40,146,880,tr("Använd ett befintligt OpenSSH-alias med verifierad värdnyckel och Horizon Agent.","Use an existing OpenSSH alias with a verified host key and Horizon Agent."),16,DIM);
                c.text(40,176,880,tr("Anslut via WireGuard med serverns privata adress i SSH-profilen. Inga lösenord här.","For WireGuard, use the private address in your SSH profile. Do not enter passwords."),15,DIM);
                if self.page == 11 {
                    field(
                        c,
                        &self.query,
                        tr("SSH-alias, t.ex. atlas", "SSH alias, e.g. atlas"),
                        40,
                        223,
                        575,
                    );
                    c.button(
                        413,
                        627,
                        223,
                        310,
                        42,
                        tr("Spara och anslut", "Save and connect"),
                        true,
                    )
                } else {
                    c.button(
                        412,
                        40,
                        223,
                        420,
                        42,
                        tr("+ Lägg till server", "+ Add server"),
                        true,
                    )
                }
                c.text(40, 277, 900, &self.hub.note, 15, AMBER);
                c.button(
                    419,
                    40,
                    330,
                    430,
                    45,
                    tr("Installation och säkerhet ↗", "Setup and security ↗"),
                    false,
                );
                c.button(
                    if self.page == 10 { 410 } else { 411 },
                    483,
                    330,
                    453,
                    45,
                    tr("Tillbaka", "Back"),
                    false,
                );
            }
            12 => {
                c.text(28, 69, 160, names[4 + self.hub.slot], 18, color);
                field(
                    c,
                    &self.query,
                    tr("Sök i Start…", "Search Start…"),
                    190,
                    62,
                    546,
                );
                c.button(476, 750, 62, 195, 42, tr("Koppla loss", "Unlink"), false);
                for (i, &j) in self.matches().iter().skip(self.offset).take(6).enumerate() {
                    c.button(
                        470 + i as i32,
                        28,
                        119 + i as i32 * 46,
                        916,
                        40,
                        &self.menu[j].0,
                        false,
                    )
                }
                if self.matches().is_empty() {
                    c.text(31, 130, 865, tr("Inga träffar", "No matches"), 16, DIM);
                }
            }
            13 => {
                field(
                    c,
                    &self.query,
                    tr("Namn https://exempel.se", "Name https://example.org"),
                    27,
                    69,
                    718,
                );
                c.button(418, 754, 69, 190, 42, tr("+ Spara", "+ Save"), true);
                c.text(30,119,901,if self.hub.note.is_empty(){tr("Upp till fem länkar. Skriv ett namn utan mellanslag, sedan ett mellanslag och webbadressen.","Up to five links. Enter a one-word name, a space and the HTTPS address.")}else{&self.hub.note},14,DIM);
                for (i, (label, url)) in self.links().iter().enumerate() {
                    let y = 153 + i as i32 * 48;
                    c.button(
                        450 + i as i32,
                        28,
                        y,
                        836,
                        41,
                        &format!("{label}    ·    {url}    ↗"),
                        false,
                    );
                    c.button(460 + i as i32, 874, y, 70, 41, "×", false);
                }
            }
            14 => {
                c.text(
                    40,
                    110,
                    870,
                    &format!(
                        "{}   ·   {}",
                        tr("Ta bort profilen?", "Remove profile?"),
                        host
                    ),
                    24,
                    WHITE,
                );
                c.text(
                    40,
                    175,
                    880,
                    tr(
                        "SSH-konfigurationen och servern lämnas orörda.",
                        "Your SSH configuration and server stay unchanged.",
                    ),
                    16,
                    DIM,
                );
                c.button(411, 40, 266, 420, 50, tr("Avbryt", "Cancel"), true);
                c.button(
                    414,
                    480,
                    266,
                    440,
                    50,
                    tr("Ta bort profil", "Remove profile"),
                    false,
                );
            }
            _ => {}
        }
    }
}
