//! One read-only Linux sample per SSH request. No listener or client-supplied commands.
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn read(path: &str) -> Option<String> {
    let mut s = String::new();
    fs::File::open(path)
        .ok()?
        .take(262145)
        .read_to_string(&mut s)
        .ok()?;
    (s.len() <= 262144).then_some(s)
}
fn run(exe: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(exe)
        .env_clear()
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut s = String::new();
    let ok = child
        .stdout
        .take()?
        .take(65537)
        .read_to_string(&mut s)
        .is_ok()
        && s.len() <= 65536;
    if !ok {
        let _ = child.kill();
    }
    (child.wait().ok()?.success() && ok).then_some(s)
}
fn cpu(s: &str) -> Option<(u64, u64)> {
    let v = s
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    Some((v.iter().sum(), v.get(3)? + v.get(4)?))
}
fn memory(s: &str) -> Option<f64> {
    let kb = |key: &str| {
        s.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<f64>()
            .ok()
    };
    let total = kb("MemTotal:")?;
    let free = kb("MemAvailable:")?;
    (total > 0. && free <= total).then(|| 100. * (1. - free / total))
}
fn net(s: &str, device: &str) -> Option<(u64, u64)> {
    let row = s.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim() == device).then_some(v)
    })?;
    let cols = row.split_whitespace().collect::<Vec<_>>();
    Some((cols.first()?.parse().ok()?, cols.get(8)?.parse().ok()?))
}
fn rates(a: Option<(u64, u64)>, b: Option<(u64, u64)>, dt: f64) -> Option<(f64, f64)> {
    let (a, b) = (a?, b?);
    let scale = 8e-6 / dt;
    Some((
        b.0.checked_sub(a.0)? as f64 * scale,
        b.1.checked_sub(a.1)? as f64 * scale,
    ))
}
fn label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.@:-".contains(&b))
        && !s.starts_with('-')
}
fn endpoint(cfg: &Value) -> Option<String> {
    let base = match cfg.get("prometheus_url") {
        None => "http://127.0.0.1:9090",
        Some(v) => v.as_str()?,
    };
    let raw = base
        .strip_prefix("https://")
        .or_else(|| base.strip_prefix("http://"))?;
    let mut parts = raw.trim_end_matches('/').split('/');
    let authority = parts.next()?;
    if authority.is_empty()
        || base.len() > 512
        || parts.any(|p| {
            p.is_empty()
                || p == "."
                || p == ".."
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    {
        return None;
    }
    let port = if let Some(ip) = authority.strip_prefix('[') {
        let (addr, tail) = ip.split_once(']')?;
        addr.parse::<std::net::Ipv6Addr>().ok()?;
        if tail.is_empty() {
            None
        } else {
            Some(tail.strip_prefix(':')?)
        }
    } else {
        let (host, port) = authority
            .split_once(':')
            .map_or((authority, None), |(a, b)| (a, Some(b)));
        if host.is_empty()
            || host.split('.').any(|p| {
                p.is_empty()
                    || p.starts_with('-')
                    || p.ends_with('-')
                    || !p
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            })
        {
            return None;
        }
        port
    };
    if let Some(p) = port {
        if !p.bytes().all(|b| b.is_ascii_digit()) || p.parse::<u16>().ok()? == 0 {
            return None;
        }
    }
    Some(format!("{}/api/v1/query", base.trim_end_matches('/')))
}
fn prom(cfg: &Value, query: &str) -> Option<Vec<Value>> {
    let url = endpoint(cfg)?;
    let body = run(
        "/usr/bin/curl",
        &[
            "-q",
            "--fail",
            "--silent",
            "--max-time",
            "2",
            "--get",
            "--data-urlencode",
            &format!("query={query}"),
            &url,
        ],
    )?;
    parse_prom(&body)
}
fn parse_prom(body: &str) -> Option<Vec<Value>> {
    let v: Value = serde_json::from_str(body).ok()?;
    if v["status"] != "success" || v["data"]["resultType"] != "vector" {
        return None;
    }
    Some(v["data"]["result"].as_array()?.clone())
}
fn fresh(path: &str, now: u64) -> Option<Value> {
    let v: Value = serde_json::from_str(&read(path)?).ok()?;
    (now.checked_sub(v["at"].as_u64()?)? <= 180).then_some(v)
}
fn main() {
    if std::env::args().nth(1).as_deref() != Some("--snapshot") {
        eprintln!("Usage: horizon-agent --snapshot");
        std::process::exit(2)
    }
    let cfg = match fs::read_to_string("/etc/horizon-agent.json") {
        Ok(s) => serde_json::from_str::<Value>(&s).expect("Invalid agent configuration"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(_) => std::process::exit(3),
    };
    let default = read("/proc/net/route")
        .and_then(|s| {
            s.lines().find_map(|l| {
                let mut p = l.split_whitespace();
                let name = p.next()?;
                (p.next()? == "00000000").then(|| name.to_owned())
            })
        })
        .unwrap_or_default();
    let dev = cfg["interface"].as_str().unwrap_or(&default);
    let sample = || {
        (
            read("/proc/stat").and_then(|v| cpu(&v)),
            read("/proc/net/dev").and_then(|v| net(&v, dev)),
        )
    };
    let (c0, n0) = sample();
    let start = Instant::now();
    std::thread::sleep(Duration::from_secs(3));
    let (c1, n1) = sample();
    let interval = start.elapsed().as_secs_f64();
    let traffic = rates(n0, n1, interval);
    let boot = read("/proc/stat").and_then(|s| {
        s.lines()
            .find_map(|l| l.strip_prefix("btime ")?.parse::<u64>().ok())
    });
    let counters = json!({"boot":boot,"dev":dev,"cpu":c1,"net":n1});
    let busy = c0.zip(c1).and_then(|((t, i), (u, j))| {
        let total = u.checked_sub(t)?;
        let idle = j.checked_sub(i)?;
        (total > 0 && idle <= total).then(|| 100. * (total - idle) as f64 / total as f64)
    });
    let ram = read("/proc/meminfo").and_then(|s| memory(&s));
    let load = read("/proc/loadavg").and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok());
    let up = read("/proc/uptime").and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok());
    let disk = run("/usr/bin/df", &["--output=pcent", "/"]).and_then(|s| {
        s.lines()
            .nth(1)?
            .trim()
            .trim_end_matches('%')
            .parse::<u32>()
            .ok()
    });
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let docker = fresh("/run/horizon/docker.json", now);
    let backup = read("/var/lib/horizon/last-success")
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|t| *t <= now && *t > 0);
    let mut checks = vec![];
    for unit in cfg["services"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| label(s))
        .take(8)
    {
        let active = run(
            "/usr/bin/systemctl",
            &[
                "--no-pager",
                "show",
                "--property=ActiveState",
                "--value",
                "--",
                unit,
            ],
        )
        .map(|s| s.trim() == "active");
        checks.push(json!({"name":unit,"ok":active}));
    }
    for (name, url) in cfg["sites"].as_object().into_iter().flatten().take(3) {
        if let Some(url) = url
            .as_str()
            .filter(|s| s.starts_with("https://") && label(name))
        {
            let status = run(
                "/usr/bin/curl",
                &[
                    "-q",
                    "-g",
                    "--silent",
                    "--head",
                    "--max-time",
                    "2",
                    "-o",
                    "/dev/null",
                    "-w",
                    "%{http_code}",
                    url,
                ],
            );
            checks.push(json!({"name":name,"ok":status.and_then(|s|s.parse::<u16>().ok()).is_some_and(|v|(200..400).contains(&v))}));
        }
    }
    let mut alerts = Vec::new();
    for name in cfg["security"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| label(s))
        .take(8)
    {
        let active = run(
            "/usr/bin/systemctl",
            &[
                "--no-pager",
                "show",
                "--property=ActiveState",
                "--value",
                "--",
                name,
            ],
        )
        .map(|s| s.trim() == "active");
        if active != Some(true) {
            alerts.push(name.to_string());
        }
        checks.push(json!({"name":name,"ok":active}));
    }
    let mut prometheus = Value::Null;
    if cfg["prometheus"] == true {
        let firing = prom(&cfg, "topk(20,ALERTS{alertstate=\"firing\"})");
        let probes = prom(&cfg, "topk(20,probe_success)");
        prometheus = json!(firing.is_some() && probes.is_some());
        for a in firing.into_iter().flatten() {
            if let Some(s) = a["metric"]["alertname"].as_str() {
                alerts.push(s.chars().take(80).collect())
            }
        }
        for p in probes.into_iter().flatten() {
            let name = p["metric"]["job"].as_str().unwrap_or("probe");
            checks.push(json!({"name":name.chars().take(60).collect::<String>(),"ok":p["value"][1].as_str().map(|s|s=="1")}));
        }
    }
    if busy.is_none() && ram.is_none() {
        std::process::exit(4)
    }
    println!(
        "{}",
        json!({"schema":1,"at":now,"window":interval,"counters":counters,"cpu":busy,"ram":ram,"disk":disk,"load":load,"uptime":up,"net":traffic,"docker":docker.and_then(|d|Some([d["running"].as_u64()?,d["total"].as_u64()?])).filter(|a|a[0]<=a[1]),"backup":backup,"checks":checks,"alerts":alerts,"prometheus":prometheus,"monitored":cfg["prometheus"]==true||cfg["security"].as_array().is_some_and(|v|!v.is_empty())})
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counters() {
        assert_eq!(cpu("cpu  10 5 5 30 10 0 0 0 9"), Some((60, 40)));
        assert_eq!(
            memory("MemTotal: 100 kB\nMemAvailable: 45 kB")
                .unwrap()
                .round(),
            55.
        );
        assert_eq!(memory("MemTotal: 0"), None);
    }
    #[test]
    fn network() {
        assert_eq!(net(" eth0: 11 0 0 0 0 0 0 0 32", "eth0"), Some((11, 32)));
        assert!(rates(Some((20, 30)), Some((1, 2)), 1.).is_none());
    }
    #[test]
    fn endpoints() {
        assert_eq!(
            endpoint(&json!({})).unwrap(),
            "http://127.0.0.1:9090/api/v1/query"
        );
        for base in [
            "http://172.18.0.2:9090",
            "https://monitor.example/prom/",
            "http://[::1]:9090",
            "http://metrics_a:9090",
        ] {
            assert!(endpoint(&json!({"prometheus_url":base})).is_some());
        }
        for base in [
            "",
            "file:///tmp/x",
            "http://bad:0",
            "http://a:65536",
            "http://a:1:2",
            "http://a/../x",
            "https://a?key=x",
            "https://a@b",
            "http://[bad]",
            "http://a#b",
        ] {
            assert!(endpoint(&json!({"prometheus_url":base})).is_none());
        }
    }
    #[test]
    fn config() {
        assert!(!label("--help"));
        assert!(label("sshd.service"));
        assert!(!label("a b"));
        assert!(parse_prom("{}").is_none());
        assert_eq!(
            parse_prom(r#"{"status":"success","data":{"resultType":"vector","result":[]}}"#)
                .unwrap()
                .len(),
            0
        );
    }
}
