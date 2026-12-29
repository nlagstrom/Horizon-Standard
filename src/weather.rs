use super::*;
use std::ptr::null;
use windows_sys::Win32::Networking::WinHttp::*;
struct Handle(*mut std::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}
pub fn get(host: &str, path: &str) -> Option<Value> {
    unsafe {
        let s = Handle(WinHttpOpen(
            wide(concat!("Horizon Standard/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ));
        if s.0.is_null() {
            return None;
        }
        WinHttpSetTimeouts(s.0, 5000, 5000, 6000, 6000);
        let c = Handle(WinHttpConnect(s.0, wide(host).as_ptr(), 443, 0));
        if c.0.is_null() {
            return None;
        }
        let req = Handle(WinHttpOpenRequest(
            c.0,
            wide("GET").as_ptr(),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ));
        if req.0.is_null() {
            return None;
        }
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut body = Vec::new();
        let mut b = [0u8; 4096];
        let mut len = 0u32;
        while body.len() < 65536 {
            if WinHttpReadData(req.0, b.as_mut_ptr().cast(), 4096, &mut len) == 0 {
                return None;
            }
            if len == 0 {
                return serde_json::from_slice(&body).ok();
            }
            body.extend_from_slice(&b[..len as usize])
        }
        None
    }
}
pub fn lookup(city: &str) -> Option<Value> {
    let q: String = city.bytes().map(|b| format!("%{b:02X}")).collect();
    let geo = get(
        "geocoding-api.open-meteo.com",
        &format!("/v1/search?name={q}&count=1&language={}", tr("sv", "en")),
    )?;
    let g = &geo["results"][0];
    let lat = g["latitude"].as_f64()?;
    let lon = g["longitude"].as_f64()?;
    let v=get("api.open-meteo.com",&format!("/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,wind_speed_10m&wind_speed_unit=ms"))?;
    Some(
        serde_json::json!({"temp":v["current"]["temperature_2m"].as_f64()?,"wind":v["current"]["wind_speed_10m"],"name":format!("{}, {}",g["name"].as_str()?,g["country_code"].as_str()?), "at":epoch()}),
    )
}
pub fn worker(rx: std::sync::mpsc::Receiver<String>, remote: Arc<Mutex<Value>>) {
    let mut current = String::new();
    loop {
        match rx.recv_timeout(Duration::from_secs(1200)) {
            Ok(s) => current = s,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
        if current.is_empty() {
            *remote.lock().unwrap() = Value::Null;
            continue;
        }
        let mut v = lookup(&current).unwrap_or(serde_json::json!({"failed":true}));
        v["query"] = current.clone().into();
        *remote.lock().unwrap() = v
    }
}
