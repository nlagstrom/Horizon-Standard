use super::*;
use windows_sys::Win32::{
    NetworkManagement::IpHelper::*,
    Storage::FileSystem::GetDiskFreeSpaceExW,
    System::{SystemInformation::*, Threading::GetSystemTimes},
};
#[derive(Default)]
pub struct Stats {
    pub cpu: f64,
    pub ram: f64,
    pub disk: f64,
    pub free: u64,
    pub rx: f64,
    pub tx: f64,
    pub gpu: Option<f64>,
    #[cfg(horizon_addons)]
    pub adapter_up: bool,
    counter: Gpu,
    pub trend: Vec<f64>,
    last: Option<(u64, u64, u64, u64, Instant)>,
}
fn num(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
impl Stats {
    pub unsafe fn sample(&mut self) {
        let (mut i, mut k, mut u) = Default::default();
        GetSystemTimes(&mut i, &mut k, &mut u);
        let total = num(k) + num(u);
        let idle = num(i);
        let mut m = MEMORYSTATUSEX::default();
        m.dwLength = size_of_val(&m) as u32;
        GlobalMemoryStatusEx(&mut m);
        self.ram = m.dwMemoryLoad as f64;
        let mut capacity = 0;
        GetDiskFreeSpaceExW(
            wide("C:\\").as_ptr(),
            null_mut(),
            &mut capacity,
            &mut self.free,
        );
        self.disk = 100.0 - 100.0 * self.free as f64 / capacity.max(1) as f64;
        let mut table = null_mut();
        let (mut rx, mut tx) = (0u64, 0u64);
        self.gpu = self.counter.read();
        #[cfg(horizon_addons)]
        {
            self.adapter_up = false;
        }
        if GetIfTable2(&mut table) == 0 {
            for r in
                std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize)
            {
                if r.OperStatus != 1 {
                    continue;
                }

                #[cfg(horizon_addons)]
                if from(&r.Alias) == addons::ADAPTER {
                    self.adapter_up = true;
                }
                if matches!(r.Type, 6 | 71) && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 {
                    rx += r.InOctets;
                    tx += r.OutOctets;
                }
            }
            FreeMibTable(table.cast());
        }
        if let Some((a, b, c, d, at)) = self.last {
            let factor = 0.000008 / at.elapsed().as_secs_f64().max(0.1);
            self.rx = rx.saturating_sub(c) as f64 * factor;
            self.tx = tx.saturating_sub(d) as f64 * factor;
            self.cpu = (100.0
                - 100.0 * idle.saturating_sub(b) as f64 / total.saturating_sub(a).max(1) as f64)
                .clamp(0., 100.);
            self.trend.push(self.cpu);
            if self.trend.len() > 60 {
                self.trend.remove(0);
            }
        }
        self.last = Some((total, idle, rx, tx, Instant::now()));
    }
}
pub fn clock() -> SYSTEMTIME {
    unsafe {
        let mut t = SYSTEMTIME::default();
        GetLocalTime(&mut t);
        t
    }
}
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as Sessions,
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::{Com::*, WinRT::*},
    },
};
#[derive(Default, Clone)]
pub struct Sound {
    pub title: String,
    pub artist: String,
    pub volume: Option<i32>,
    pub mute: bool,
}
pub enum SoundCommand {
    Control(i32),
    Step(i32),
}

fn stepped_volume(current: f32, steps: i32) -> f32 {
    ((current * 100.).round() as i32 + steps * 2).clamp(0, 100) as f32 / 100.
}

#[test]
fn wheel_limits() {
    assert_eq!(stepped_volume(0.02, -1), 0.);
    assert_eq!(stepped_volume(0.01, -3), 0.);
    assert_eq!(stepped_volume(0.99, 2), 1.);
    assert_eq!(stepped_volume(0.40, 3), 0.46);
}

pub fn sound(rx: std::sync::mpsc::Receiver<SoundCommand>, out: Arc<Mutex<Sound>>) {
    unsafe {
        if RoInitialize(RO_INIT_MULTITHREADED).is_err() {
            return;
        }
        let mut manager = None;
        let mut command = SoundCommand::Control(0);
        loop {
            let action = match command {
                SoundCommand::Control(id) => id,
                SoundCommand::Step(_) => 0,
            };
            let mut data = Sound::default();
            let _: windows::core::Result<()> = (|| {
                let dev: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let v: IAudioEndpointVolume = dev
                    .GetDefaultAudioEndpoint(eRender, eMultimedia)?
                    .Activate(CLSCTX_ALL, None)?;
                if let SoundCommand::Step(steps) = command {
                    let level = stepped_volume(v.GetMasterVolumeLevelScalar()?, steps);
                    v.SetMasterVolumeLevelScalar(level, std::ptr::null())?;
                } else if (100..=200).contains(&action) {
                    v.SetMasterVolumeLevelScalar((action - 100) as f32 / 100., std::ptr::null())?
                }
                if action == 4 {
                    v.SetMute(!v.GetMute()?.as_bool(), std::ptr::null())?
                }
                data.volume = Some((100. * v.GetMasterVolumeLevelScalar()?).round() as i32);
                data.mute = v.GetMute()?.as_bool();
                Ok(())
            })();
            if matches!(command, SoundCommand::Step(_)) || action >= 4 {
                // Rapid wheel input should not wait for media metadata or clear the title.
                if data.volume.is_some() {
                    let mut shared = out.lock().unwrap();
                    shared.volume = data.volume;
                    shared.mute = data.mute;
                    REPAINT.store(true, Ordering::Relaxed);
                }
            } else {
                let _: windows::core::Result<()> = (|| {
                    if manager.is_none() {
                        manager = Some(Sessions::RequestAsync()?.join()?)
                    }
                    let s = manager.as_ref().unwrap().GetCurrentSession()?;
                    match action {
                        1 => {
                            s.TrySkipPreviousAsync()?.join()?;
                        }
                        2 => {
                            s.TryTogglePlayPauseAsync()?.join()?;
                        }
                        3 => {
                            s.TrySkipNextAsync()?.join()?;
                        }
                        _ => {}
                    }
                    let p = s.TryGetMediaPropertiesAsync()?.join()?;
                    data.title = p.Title()?.to_string();
                    data.artist = p.Artist()?.to_string();
                    Ok(())
                })();
                *out.lock().unwrap() = data;
            }
            match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(v) => command = v,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                _ => command = SoundCommand::Control(0),
            }
        }
    }
}
use windows_sys::Win32::System::Performance::*;
#[derive(Default)]
struct Gpu {
    query: PDH_HQUERY,
    engine: PDH_HCOUNTER,
    tried: bool,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            if !self.query.is_null() {
                PdhCloseQuery(self.query);
            }
        }
    }
}
impl Gpu {
    unsafe fn read(&mut self) -> Option<f64> {
        if !self.tried {
            self.tried = true;
            if PdhOpenQueryW(std::ptr::null(), 0, &mut self.query) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(
                self.query,
                wide(r"\GPU Engine(*)\Utilization Percentage").as_ptr(),
                0,
                &mut self.engine,
            ) != 0
            {
                return None;
            }
        }
        if self.engine.is_null() || PdhCollectQueryData(self.query) != 0 {
            return None;
        }
        let (mut bytes, mut count) = (0u32, 0u32);
        PdhGetFormattedCounterArrayW(
            self.engine,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            null_mut(),
        );
        if bytes == 0 || bytes > 8 * 1024 * 1024 {
            return None;
        }
        let mut buf = vec![0u64; bytes.div_ceil(8) as usize];
        if PdhGetFormattedCounterArrayW(
            self.engine,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            buf.as_mut_ptr().cast(),
        ) != 0
        {
            return None;
        }
        let mut sums = std::collections::HashMap::<String, f64>::new();
        for r in std::slice::from_raw_parts(
            buf.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
            count as usize,
        ) {
            if r.FmtValue.CStatus > 1 || r.szName.is_null() {
                continue;
            }
            let s = windows::core::PCWSTR(r.szName).to_string().ok()?;
            let key = s.split_once("_luid_").map(|x| x.1).unwrap_or(&s);
            *sums.entry(key.to_string()).or_default() += r.FmtValue.Anonymous.doubleValue;
        }
        sums.into_values()
            .reduce(f64::max)
            .map(|v| v.clamp(0., 100.))
    }
}
