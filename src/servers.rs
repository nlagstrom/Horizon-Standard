use super::*;
use std::{
    collections::HashMap,
    io::Read,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
pub fn alias(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
pub fn url(s: &str) -> bool {
    s.strip_prefix("https://").is_some_and(|x| {
        !x.is_empty()
            && x.as_bytes()[0].is_ascii_alphanumeric()
            && x.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".:/_-~#".contains(&b))
    }) && s.len() <= 160
}
fn validate(buf: &[u8], now: i64) -> Option<Value> {
    if buf.len() > 32768 {
        return None;
    }
    let v: Value = serde_json::from_slice(buf).ok()?;
    if v["schema"] != 1
        || now.abs_diff(v["at"].as_i64()?) > 180
        || v["checks"].as_array()?.len() > 40
        || v["alerts"].as_array()?.len() > 32
    {
        return None;
    }
    for k in ["cpu", "ram", "disk"] {
        if !v[k].is_null() && !(0.0..=100.0).contains(&v[k].as_f64()?) {
            return None;
        }
    }
    if v["cpu"].is_null() && v["ram"].is_null() {
        return None;
    }
    Some(v)
}
pub fn interval(cfg: &Value, host: &str) -> i64 {
    match cfg["poll_seconds"][host].as_i64() {
        Some(30) => 30,
        Some(60) => 60,
        _ => 90,
    }
}
fn change(a: &Value, b: &Value, key: &str, i: usize) -> Option<u64> {
    b["counters"][key][i]
        .as_u64()?
        .checked_sub(a["counters"][key][i].as_u64()?)
}
// Only combine observations from the same boot and the same interface.
fn smooth(old: &Value, v: &mut Value) -> Option<()> {
    let a = &old["counters"];
    let b = &v["counters"];
    if a["boot"].as_u64()? == 0
        || a["boot"] != b["boot"]
        || a["dev"].as_str()? != b["dev"].as_str()?
    {
        return None;
    }
    let dt = v["uptime"].as_f64()? - old["uptime"].as_f64()?;
    if !(5.0..=180.0).contains(&dt) {
        return None;
    }
    let total = change(old, v, "cpu", 0)?;
    let idle = change(old, v, "cpu", 1)?;
    if total == 0 || idle > total {
        return None;
    }
    let net = if b["net"].is_array() && a["net"].is_array() {
        let rx = change(old, v, "net", 0)?;
        let tx = change(old, v, "net", 1)?;
        Some(serde_json::json!([
            rx as f64 * 8e-6 / dt,
            tx as f64 * 8e-6 / dt
        ]))
    } else {
        None
    };
    v["cpu"] = (100. * (total - idle) as f64 / total as f64).into();
    if let Some(n) = net {
        v["net"] = n
    } else {
        v["net"] = Value::Null
    }
    v["window"] = dt.into();
    Some(())
}
fn request(host: &str) -> Result<Value, &'static str> {
    if !alias(host) {
        return Err("alias");
    }
    let exe = PathBuf::from(std::env::var_os("SystemRoot").ok_or("OpenSSH")?)
        .join(r"System32\OpenSSH\ssh.exe");
    let mut child = Command::new(exe)
        .creation_flags(0x08000000)
        .args([
            "-T",
            "-n",
            "-a",
            "-x",
            "-oBatchMode=yes",
            "-oStrictHostKeyChecking=yes",
            "-oClearAllForwardings=yes",
            "-oPermitLocalCommand=no",
            "-oConnectTimeout=6",
            "-oConnectionAttempts=1",
            "-oServerAliveInterval=5",
            "-oServerAliveCountMax=2",
            "-oUpdateHostKeys=no",
            host,
            "/usr/local/bin/horizon-agent --snapshot",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "OpenSSH")?;
    let stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut b = vec![];
        stdout.take(32769).read_to_end(&mut b).ok()?;
        Some(b)
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(Some(_)) => return Err("SSH / Agent"),
            Ok(None) if start.elapsed() < Duration::from_secs(22) => {
                std::thread::sleep(Duration::from_millis(100))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Timeout");
            }
        }
    }
    if !reader.is_finished() {
        std::thread::sleep(Duration::from_millis(100));
    }
    if !reader.is_finished() {
        return Err("SSH stream");
    }
    let buf = reader.join().ok().flatten().ok_or("SSH stream")?;
    validate(&buf, epoch()).ok_or("JSON / UTC")
}
#[derive(Default, Clone)]
pub struct Status {
    pub data: Value,
    pub error: Option<&'static str>,
    pub busy: bool,
    pub next: i64,
    pub last: i64,
}
impl Status {
    pub fn healthy(&self) -> bool {
        self.error.is_none() && !self.data.is_null() && epoch().abs_diff(self.last) < 180
    }
}
#[derive(Default)]
pub struct Hub {
    pub states: HashMap<String, Arc<Mutex<Status>>>,
    pub selected: usize,
    pub slot: usize,
    pub note: String,
    pub probe: bool,
}
impl Hub {
    pub fn poll(&mut self, hosts: &[String], force: bool, cfg: &Value) {
        if hosts.is_empty() {
            self.states.clear();
            return;
        }
        self.states.retain(|name, _| hosts.contains(name));
        for (i, name) in hosts.iter().enumerate() {
            let state = self.states.entry(name.clone()).or_default().clone();
            {
                let mut s = state.lock().unwrap();
                if s.busy
                    || (s.next > epoch()
                        && !(force && i == self.selected && epoch() - s.last >= 10))
                {
                    continue;
                }
                s.busy = true;
            }
            let period = interval(cfg, name);
            let started = epoch();
            let host = name.clone();
            std::thread::spawn(move || {
                let result = request(&host);
                let mut s = state.lock().unwrap();
                s.busy = false;
                s.last = epoch();
                s.next = if result.is_err() {
                    s.last + 180
                } else {
                    started + period
                };
                match result {
                    Ok(mut v) => {
                        smooth(&s.data, &mut v);
                        s.data = v;
                        s.error = None
                    }
                    Err(e) => {
                        s.error = Some(e);
                        s.data = Value::Null
                    }
                }
            });
        }
    }
    pub fn status(&self, host: &str) -> Status {
        self.states
            .get(host)
            .map(|s| s.lock().unwrap().clone())
            .unwrap_or_default()
    }
}
impl Horizon {
    pub fn hosts(&self) -> Vec<String> {
        self.cfg["servers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| alias(s))
            .take(6)
            .map(str::to_owned)
            .collect()
    }
    pub fn poll(&mut self, force: bool) {
        if !self.diagnostic || self.hub.probe {
            let hosts = if self.enabled(1) {
                self.hosts()
            } else {
                vec![]
            };
            self.hub.poll(&hosts, force, &self.cfg);
        }
    }
    pub fn enabled(&self, n: usize) -> bool {
        self.cfg["modules"][n.to_string()]
            .as_bool()
            .unwrap_or(matches!(n, 0 | 2 | 3 | 8))
    }
    pub fn toggle_module(&mut self, n: usize) {
        let on = !self.enabled(n);
        self.cfg["modules"][n.to_string()] = on.into();
        if n == 2 {
            let _ = self.weather_tx.send(if on {
                self.cfg["city"].as_str().unwrap_or("").into()
            } else {
                String::new()
            });
            *self.cloud.lock().unwrap() = Value::Null;
        }
        if n == 1 {
            self.poll(false)
        }
    }
    pub fn save_modules(&mut self) {
        self.cfg["server_index"] = self.hub.selected.into();
        if !self.diagnostic && fs::write(file("val.json"), self.cfg.to_string()).is_err() {
            self.hub.note = tr("Kunde inte spara", "Could not save").into();
        }
    }
    pub fn module_action(&mut self, id: i32) {
        self.hub.note.clear();
        match id {
            400..=408 => self.toggle_module((id - 400) as usize),
            410 => self.go(if self.page == 9 { 0 } else { 9 }),
            411 => self.go(if self.page == 10 { 0 } else { 10 }),
            412 => self.go(11),
            413 => {
                let s = self.query.trim().to_ascii_lowercase();
                let mut hosts = self.hosts();
                if !alias(&s) || hosts.contains(&s) || hosts.len() >= 6 {
                    self.hub.note = tr(
                        "Ogiltigt eller befintligt alias. Max sex.",
                        "Invalid or duplicate alias. Limit six.",
                    )
                    .into();
                    return;
                }
                self.hub.selected = hosts.len();
                hosts.push(s);
                self.cfg["servers"] = hosts.into();
                self.cfg["modules"]["1"] = true.into();
                self.go(10);
                self.poll(false);
            }
            414 => {
                let mut h = self.hosts();
                if self.hub.selected < h.len() {
                    let name = h.remove(self.hub.selected);
                    self.hub.states.remove(&name);
                    if let Some(obj) = self.cfg["poll_seconds"].as_object_mut() {
                        obj.remove(&name);
                    }
                    self.cfg["servers"] = h.into();
                    self.hub.selected = 0;
                    self.go(10);
                }
            }
            415 => self.poll(true),
            416 => self.go(14),
            417 => self.go(if self.page == 13 { 0 } else { 13 }),
            418 => {
                let mut links = self.links();
                if let Some((title, url)) = self.query.trim().split_once(' ') {
                    if links.len() < 5 && title.chars().count() <= 18 && self::url(url) {
                        links.push((title.into(), url.into()));
                        self.cfg["links"] = serde_json::json!(links);
                        self.query.clear();
                        self.cfg["modules"]["7"] = true.into();
                        self.save_modules();
                        return;
                    }
                }
                self.hub.note = tr(
                    "Ange namn och en HTTPS-adress utan parametrar.",
                    "Enter a name and an HTTPS URL without parameters.",
                )
                .into();
            }
            419 => self.launch(file("Servers.txt").to_str().unwrap()),
            420..=425 => {
                self.hub.selected = (id - 420) as usize;
                self.offset = 0;
            }
            430..=432 => {
                self.hub.slot = (id - 430) as usize;
                self.go(12);
            }
            440..=442 => {
                let i = (id - 440) as usize;
                let target = self.cfg["bindings"][i.to_string()]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                if let Some((name, path)) = self.menu.iter().find(|(_, p)| p == &target).cloned() {
                    let suffix = name.to_lowercase();
                    let windows = apps::list();
                    if let Some(w) = windows.iter().find(|w| {
                        let title = w.name.to_lowercase();
                        title == suffix
                            || title.ends_with(&format!(" - {suffix}"))
                            || title.starts_with(&format!("{suffix} - "))
                    }) {
                        self.toggle_window(w.handle)
                    } else {
                        self.launch(&path)
                    }
                } else {
                    self.hub.slot = i;
                    self.go(12);
                }
            }
            450..=454 => {
                if let Some((_, url)) = self.links().get((id - 450) as usize) {
                    self.launch(url)
                }
            }
            460..=464 => {
                let mut l = self.links();
                let i = (id - 460) as usize;
                if i < l.len() {
                    l.remove(i);
                    self.cfg["links"] = serde_json::json!(l)
                }
            }
            470..=475 => {
                if let Some(&j) = self.matches().get(self.offset + (id - 470) as usize) {
                    let i = self.hub.slot;
                    self.cfg["bindings"][i.to_string()] = self.menu[j].1.clone().into();
                    self.cfg["modules"][(i + 4).to_string()] = true.into();
                    self.go(9)
                }
            }
            476 => {
                let i = self.hub.slot;
                self.cfg["bindings"][i.to_string()] = Value::Null;
                self.cfg["modules"][(i + 4).to_string()] = false.into();
                self.go(9)
            }
            479 => {
                if let Some(host) = self.hosts().get(self.hub.selected) {
                    let next = match interval(&self.cfg, host) {
                        90 => 30,
                        30 => 60,
                        _ => 90,
                    };
                    self.cfg["poll_seconds"][host] = next.into();
                    if let Some(state) = self.hub.states.get(host) {
                        let mut s = state.lock().unwrap();
                        s.next = s.last + next;
                    }
                }
            }
            477 => self.offset = self.offset.saturating_sub(4),
            478 => self.offset += 4,
            _ => return,
        }
        self.save_modules()
    }
    pub fn links(&self) -> Vec<(String, String)> {
        self.cfg["links"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| Some((a[0].as_str()?.to_owned(), a[1].as_str()?.to_owned())))
            .filter(|(_, u)| url(u))
            .take(5)
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_window() {
        let a = serde_json::json!({"uptime":20.5,"counters":{"cpu":[100,40],"net":[10,20],"boot":123,"dev":"eth0"}});
        let mut b = serde_json::json!({"uptime":50.5,"counters":{"cpu":[200,120],"net":[3750010,7500020],"boot":123,"dev":"eth0"}});
        smooth(&a, &mut b).unwrap();
        assert_eq!(b["cpu"], 20.0);
        assert_eq!(b["net"], serde_json::json!([1., 2.]));
        assert_eq!(b["window"], 30.);
        for (k, v) in [
            ("boot", Value::from(456)),
            ("dev", "other".into()),
            ("cpu", serde_json::json!([5, 0])),
            ("net", serde_json::json!([1, 4])),
        ] {
            let mut x = b.clone();
            x["counters"][k] = v;
            assert!(smooth(&a, &mut x).is_none());
        }
        b["uptime"] = 500.into();
        assert!(smooth(&a, &mut b).is_none());
        assert_eq!(interval(&Value::Null, "x"), 90);
    }
    #[test]
    fn inputs() {
        for v in ["", "-oTest", "x y", "a;echo", "x@y", "a/b", "å"] {
            assert!(!alias(v))
        }
        assert!(alias("web-1.example"));
        assert!(url("https://monitor.example:3000/home"));
        assert!(!url("file:///C:"));
        assert!(!url("https://a@b"));
        assert!(!url("https://x/?token=foo"));
    }
    #[test]
    fn reject_old_and_malformed() {
        let mut v = serde_json::json!({"schema":1,"at":1000,"cpu":21.1,"checks":[],"alerts":[]});
        let valid = |v: &Value, t| validate(v.to_string().as_bytes(), t).is_some();
        assert!(valid(&v, 1000));
        assert!(!valid(&v, 1200));
        v["ram"] = 200.into();
        assert!(!valid(&v, 1000));
        assert!(validate(&vec![0; 32769], 0).is_none());
    }
}
