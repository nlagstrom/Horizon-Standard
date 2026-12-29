use super::*;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
static STATE: AtomicU8 = AtomicU8::new(0);
pub fn available() -> bool {
    STATE.load(Relaxed) == 2
}
pub fn enable(on: bool) {
    STATE.store(u8::from(on), Relaxed)
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.trim_start_matches('v').split('.');
    let result = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(result)
}
pub fn start(on: bool) {
    enable(on);
    std::thread::spawn(|| {
        let cache = file("release.json");
        let mut saved = fs::read(&cache)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or_default();
        let mut retry = 0;
        loop {
            if STATE.load(Relaxed) != 0 {
                let age = epoch() - saved["at"].as_i64().unwrap_or_default();
                if !(0..86400).contains(&age) && epoch() >= retry {
                    retry = epoch() + 3600;
                    if let Some(tag) = weather::get(
                        "api.github.com",
                        "/repos/nlagstrom/Horizon-Standard/releases/latest",
                    )
                    .and_then(|v| {
                        v["tag_name"]
                            .as_str()
                            .filter(|s| version(s).is_some())
                            .map(str::to_owned)
                    }) {
                        saved = serde_json::json!({"at":epoch(),"tag":tag});
                        let _ = fs::write(&cache, saved.to_string());
                    }
                }
                let newer =
                    saved["tag"].as_str().and_then(version) > version(env!("CARGO_PKG_VERSION"));
                let _ = STATE.try_update(Relaxed, Relaxed, |v| {
                    if v == 0 {
                        None
                    } else {
                        Some(if newer { 2 } else { 1 })
                    }
                });
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}
#[test]
fn release_order() {
    assert!(version("v0.10.0") > version("0.4.0"));
    assert!(version("0.4.0-beta").is_none());
    assert_eq!(version("0.4.0"), version("v0.4.0"));
}
