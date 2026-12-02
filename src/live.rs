//! Live data that comes from outside the per-second system sample: weather (Open-Meteo over WinHTTP),
//! now playing (Windows media controls), the audio visualizer (WASAPI loopback + FFT) and system volume.
//! Each background source starts only when a loaded skin uses it and stays idle otherwise.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Posted to Wisp's core window when the visualizer goes from silence to sound.
pub const WM_VIZ_ACTIVE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 4;

// =============================================================== weather

#[derive(Clone, PartialEq, Debug)]
pub struct WeatherCfg { pub lat: f64, pub lon: f64, pub place: String, pub fahrenheit: bool }

#[derive(Clone, Default, Debug)]
pub struct WeatherDay { pub code: i32, pub high: f64, pub low: f64, pub rain: f64, pub weekday: u32 }

#[derive(Clone, Default, Debug)]
pub struct WeatherData {
    pub place: String,
    pub fahrenheit: bool,
    pub temp: f64,
    pub feels: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: i32,
    pub is_day: bool,
    pub days: Vec<WeatherDay>,
}

struct WeatherState { cfg: Option<WeatherCfg>, version: u64, data: Option<WeatherData>, started: bool }

fn weather_state() -> &'static (Mutex<WeatherState>, Condvar) {
    static S: OnceLock<(Mutex<WeatherState>, Condvar)> = OnceLock::new();
    S.get_or_init(|| (Mutex::new(WeatherState { cfg: None, version: 0, data: None, started: false }), Condvar::new()))
}

/// Set (or clear) the location. Starts the fetch thread the first time it's needed.
pub fn weather_configure(cfg: Option<WeatherCfg>, needed: bool) {
    let (m, cv) = weather_state();
    let mut s = m.lock().unwrap();
    if s.cfg != cfg {
        s.cfg = cfg;
        s.version += 1;
        s.data = None;
        cv.notify_all();
    }
    if needed && !s.started {
        s.started = true;
        std::thread::spawn(weather_thread);
    }
}

pub fn weather() -> Option<WeatherData> { weather_state().0.lock().unwrap().data.clone() }
pub fn weather_configured() -> bool { weather_state().0.lock().unwrap().cfg.is_some() }

fn weather_thread() {
    let (m, cv) = weather_state();
    loop {
        let (cfg, version) = { let s = m.lock().unwrap(); (s.cfg.clone(), s.version) };
        let mut wait = Duration::from_secs(15 * 60);
        if let Some(c) = cfg {
            match fetch_weather(&c) {
                Some(d) => { let mut s = m.lock().unwrap(); if s.version == version { s.data = Some(d); } }
                None => wait = Duration::from_secs(120), // offline or blocked: try again soon
            }
        }
        // Sleep until the next refresh, or until the location changes.
        let s = m.lock().unwrap();
        let _ = cv.wait_timeout_while(s, wait, |s| s.version == version);
    }
}

/// HTTPS GET with WinHTTP (built into Windows, honours the system proxy).
fn http_get(host: &str, path: &str) -> Option<Vec<u8>> {
    unsafe {
        let session = WinHttpOpen(w!("Wisp/0.2"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() { return None; }
        let _ = WinHttpSetTimeouts(session, 10_000, 10_000, 10_000, 15_000);
        let conn = WinHttpConnect(session, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0);
        let mut out = None;
        if !conn.is_null() {
            let req = WinHttpOpenRequest(conn, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE);
            if !req.is_null() {
                if WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok() && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok() {
                    let mut body = Vec::new();
                    loop {
                        let mut n = 0u32;
                        if WinHttpQueryDataAvailable(req, &mut n).is_err() || n == 0 { break; }
                        let start = body.len();
                        body.resize(start + n as usize, 0);
                        let mut read = 0u32;
                        if WinHttpReadData(req, body[start..].as_mut_ptr() as *mut _, n, &mut read).is_err() { break; }
                        body.truncate(start + read as usize);
                        if body.len() > 2_000_000 { break; }
                    }
                    out = Some(body);
                }
                let _ = WinHttpCloseHandle(req);
            }
            let _ = WinHttpCloseHandle(conn);
        }
        let _ = WinHttpCloseHandle(session);
        out
    }
}

fn fetch_weather(c: &WeatherCfg) -> Option<WeatherData> {
    let units = if c.fahrenheit { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" };
    let path = format!(
        "/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=4{units}",
        c.lat, c.lon);
    let body = http_get("api.open-meteo.com", &path)?;
    let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let cur = v.get("current")?;
    let f = |o: &serde_json::Value, k: &str| o.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    let daily = v.get("daily")?;
    let arr = |k: &str| daily.get(k).and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let (codes, hi, lo, rain, dates) = (arr("weather_code"), arr("temperature_2m_max"), arr("temperature_2m_min"), arr("precipitation_probability_max"), arr("time"));
    let days = (0..codes.len()).map(|i| WeatherDay {
        code: codes[i].as_f64().unwrap_or(0.0) as i32,
        high: hi.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0),
        low: lo.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0),
        rain: rain.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0),
        weekday: dates.get(i).and_then(|x| x.as_str()).and_then(weekday_of).unwrap_or(0),
    }).collect();
    Some(WeatherData {
        place: c.place.clone(), fahrenheit: c.fahrenheit,
        temp: f(cur, "temperature_2m"), feels: f(cur, "apparent_temperature"), humidity: f(cur, "relative_humidity_2m"),
        wind: f(cur, "wind_speed_10m"), code: f(cur, "weather_code") as i32, is_day: f(cur, "is_day") != 0.0, days,
    })
}

/// "2026-12-02" -> 0 (Sunday) .. 6
fn weekday_of(s: &str) -> Option<u32> {
    let mut it = s.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    Some(((days_from_civil(y, m, d) + 4).rem_euclid(7)) as u32) // 1970-01-01 was a Thursday
}

/// Days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// WMO weather code -> (description, day icon, night icon).
pub fn weather_text(code: i32) -> (&'static str, &'static str, &'static str) {
    match code {
        0 => ("Clear", "☀️", "🌙"),
        1 => ("Mostly clear", "🌤️", "🌙"),
        2 => ("Partly cloudy", "⛅", "☁️"),
        3 => ("Overcast", "☁️", "☁️"),
        45 | 48 => ("Fog", "🌫️", "🌫️"),
        51 | 53 | 55 | 56 | 57 => ("Drizzle", "🌦️", "🌧️"),
        61 | 63 | 65 | 66 | 67 => ("Rain", "🌧️", "🌧️"),
        71 | 73 | 75 | 77 => ("Snow", "🌨️", "🌨️"),
        80 | 81 | 82 => ("Showers", "🌦️", "🌧️"),
        85 | 86 => ("Snow showers", "🌨️", "🌨️"),
        95 | 96 | 99 => ("Thunderstorm", "⛈️", "⛈️"),
        _ => ("–", "❔", "❔"),
    }
}

// ================================================================= media

#[derive(Clone, Default, Debug)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// 0 nothing playing, 1 paused, 2 playing
    pub state: u8,
    pub position: f64,
    pub duration: f64,
}

struct MediaState { info: MediaInfo, tx: Option<Sender<String>> }

fn media_state() -> &'static Mutex<MediaState> {
    static S: OnceLock<Mutex<MediaState>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(MediaState { info: MediaInfo::default(), tx: None }))
}

pub fn media_ensure() {
    let mut s = media_state().lock().unwrap();
    if s.tx.is_some() { return; }
    let (tx, rx) = channel::<String>();
    s.tx = Some(tx);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        use windows::Media::Control::*;
        let Ok(mgr) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|op| op.join()) else { return };
        // Asking Windows for track info is a cross-process call, so do it every few seconds (or right
        // after a command) and advance the playback position locally in between.
        let mut cache = MediaInfo::default();
        let (mut playing, mut base_pos, mut base_at) = (false, 0.0f64, 0i64);
        let mut last_full: Option<std::time::Instant> = None;
        loop {
            let mut force = false;
            if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(1000)) {
                if let Ok(sess) = mgr.GetCurrentSession() {
                    let _ = match cmd.as_str() {
                        "playpause" => sess.TryTogglePlayPauseAsync().and_then(|o| o.join()),
                        "next" => sess.TrySkipNextAsync().and_then(|o| o.join()),
                        "previous" => sess.TrySkipPreviousAsync().and_then(|o| o.join()),
                        _ => Ok(false),
                    };
                }
                std::thread::sleep(Duration::from_millis(250)); // let the player react
                force = true;
            }
            if force || last_full.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
                last_full = Some(std::time::Instant::now());
                cache = MediaInfo::default();
                playing = false;
                if let Ok(sess) = mgr.GetCurrentSession() {
                    if let Ok(p) = sess.TryGetMediaPropertiesAsync().and_then(|o| o.join()) {
                        cache.title = p.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
                        cache.artist = p.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
                        cache.album = p.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default();
                    }
                    playing = sess.GetPlaybackInfo().and_then(|pb| pb.PlaybackStatus())
                        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing).unwrap_or(false);
                    cache.state = if cache.title.is_empty() { 0 } else if playing { 2 } else { 1 };
                    if let Ok(tl) = sess.GetTimelineProperties() {
                        let ticks = |t: windows_time_span::Span| t as f64 / 10_000_000.0;
                        base_pos = tl.Position().map(|t| ticks(t.duration)).unwrap_or(0.0);
                        cache.duration = tl.EndTime().map(|t| ticks(t.duration)).unwrap_or(0.0);
                        // Apps report the position only now and then; remember when, and advance from there.
                        base_at = tl.LastUpdatedTime().map(|lu| lu.universal_time).unwrap_or_else(|_| windows_time_span::now_ticks());
                    }
                }
            }
            let mut info = cache.clone();
            let extra = if playing { ((windows_time_span::now_ticks() - base_at) as f64 / 10_000_000.0).clamp(0.0, 36000.0) } else { 0.0 };
            info.position = if info.duration > 0.0 { (base_pos + extra).min(info.duration) } else { base_pos + extra };
            media_state().lock().unwrap().info = info;
        }
    });
}

pub fn media() -> MediaInfo { media_state().lock().unwrap().info.clone() }

pub fn media_command(cmd: &str) {
    media_ensure();
    if let Some(tx) = &media_state().lock().unwrap().tx { let _ = tx.send(cmd.to_string()); }
}

/// Small helpers for WinRT time values (100 ns ticks since 1601).
mod windows_time_span {
    pub type Span = i64;
    pub fn now_ticks() -> i64 {
        let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
        (((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64) as i64
    }
}

pub fn fmt_secs(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

// ================================================================ volume

/// Master volume of the default speakers. Lives on the UI thread (COM, apartment).
pub struct Volume { ep: Option<IAudioEndpointVolume>, age: u32 }

impl Volume {
    pub fn new() -> Self { Self { ep: None, age: u32::MAX } }

    fn endpoint(&mut self) -> Option<&IAudioEndpointVolume> {
        // Re-acquire now and then, so switching speakers/headphones is picked up.
        self.age = self.age.saturating_add(1);
        if self.ep.is_none() || self.age > 30 {
            self.age = 0;
            self.ep = unsafe {
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()
                    .and_then(|e| e.GetDefaultAudioEndpoint(eRender, eConsole).ok())
                    .and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok())
            };
        }
        self.ep.as_ref()
    }

    /// (0-100, muted)
    pub fn get(&mut self) -> (f64, bool) {
        let Some(ep) = self.endpoint() else { return (0.0, false) };
        unsafe {
            let v = ep.GetMasterVolumeLevelScalar().unwrap_or(0.0) as f64 * 100.0;
            let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            (v.round(), m)
        }
    }

    pub fn command(&mut self, cmd: &str) {
        self.age = u32::MAX; // fresh endpoint for user actions
        let Some(ep) = self.endpoint() else { return };
        unsafe {
            let v = ep.GetMasterVolumeLevelScalar().unwrap_or(0.0);
            match cmd {
                "mute" => { let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false); let _ = ep.SetMute(!m, std::ptr::null()); }
                "up" => { let _ = ep.SetMasterVolumeLevelScalar((v + 0.05).min(1.0), std::ptr::null()); }
                "down" => { let _ = ep.SetMasterVolumeLevelScalar((v - 0.05).max(0.0), std::ptr::null()); }
                _ => {}
            }
        }
    }
}

// ============================================================ visualizer

pub const BANDS: usize = 64;
const FFT: usize = 1024;

struct VizState { bands: [f32; BANDS], running: bool }

fn viz_state() -> &'static Mutex<VizState> {
    static S: OnceLock<Mutex<VizState>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(VizState { bands: [0.0; BANDS], running: false }))
}
static VIZ_WANTED: AtomicBool = AtomicBool::new(false);
/// True while sound is playing (the core redraws visualizers ~30 times a second only then).
pub static VIZ_ACTIVE: AtomicBool = AtomicBool::new(false);

/// `n` bar heights (0..1), resampled from the 64 analysed bands.
pub fn viz_bars(n: usize) -> Vec<f32> {
    let b = viz_state().lock().unwrap().bands;
    (0..n).map(|i| {
        let a = i * BANDS / n.max(1);
        let z = ((i + 1) * BANDS / n.max(1)).max(a + 1);
        b[a..z.min(BANDS)].iter().cloned().fold(0.0, f32::max)
    }).collect()
}

/// Start or stop capturing system audio.
pub fn viz_ensure(wanted: bool) {
    VIZ_WANTED.store(wanted, Ordering::Relaxed);
    let mut s = viz_state().lock().unwrap();
    if wanted && !s.running {
        s.running = true;
        std::thread::spawn(viz_thread);
    }
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (i + k, i + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr; im[b] = im[a] - ti;
                re[a] += tr; im[a] += ti;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

fn viz_thread() {
    let done = |reason: &str| {
        if !reason.is_empty() { crate::log(&format!("visualizer: {reason}")); }
        let mut s = viz_state().lock().unwrap();
        s.running = false;
        s.bands = [0.0; BANDS];
        VIZ_ACTIVE.store(false, Ordering::Relaxed);
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return done("no audio devices") };
        let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) else { return done("no default speakers") };
        let Ok(client) = dev.Activate::<IAudioClient>(CLSCTX_ALL, None) else { return done("can't open the audio device") };
        let Ok(fmt) = client.GetMixFormat() else { return done("unknown audio format") };
        let (channels, bits, rate) = ((*fmt).nChannels as usize, (*fmt).wBitsPerSample, (*fmt).nSamplesPerSec as f32);
        if client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, fmt, None).is_err() {
            return done("loopback capture not available");
        }
        let Ok(cap) = client.GetService::<IAudioCaptureClient>() else { return done("no capture service") };
        if client.Start().is_err() { return done("couldn't start capture"); }

        let mut ring = vec![0f32; FFT];
        let mut pos = 0usize;
        let mut smooth = [0f32; BANDS];
        let mut quiet_ticks = 0u32;
        let window: Vec<f32> = (0..FFT).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT as f32).cos()).collect();
        // Log-spaced band edges, 40 Hz .. 16 kHz, in FFT bins.
        let edges: Vec<usize> = (0..=BANDS).map(|i| {
            let f = 40.0 * (16000.0f32 / 40.0).powf(i as f32 / BANDS as f32);
            ((f / rate * FFT as f32) as usize).clamp(1, FFT / 2 - 1)
        }).collect();

        while VIZ_WANTED.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(30));
            let mut got = 0usize;
            while let Ok(n) = cap.GetNextPacketSize() {
                if n == 0 { break; }
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                if cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() { break; }
                let silent = flags & 2 != 0; // AUDCLNT_BUFFERFLAGS_SILENT
                for f in 0..frames as usize {
                    let mut s = 0f32;
                    if !silent && !data.is_null() {
                        for c in 0..channels {
                            let idx = f * channels + c;
                            s += match bits {
                                32 => *(data as *const f32).add(idx),
                                16 => *(data as *const i16).add(idx) as f32 / 32768.0,
                                _ => 0.0,
                            };
                        }
                        s /= channels as f32;
                    }
                    ring[pos] = s;
                    pos = (pos + 1) % FFT;
                }
                got += frames as usize;
                let _ = cap.ReleaseBuffer(frames);
            }

            // Silence and nothing left to fade out: skip the maths and check less often.
            if got == 0 && smooth.iter().all(|v| *v < 0.001) {
                VIZ_ACTIVE.store(false, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(120));
                continue;
            }
            let mut re: Vec<f32> = (0..FFT).map(|i| ring[(pos + i) % FFT] * window[i]).collect();
            let mut im = vec![0f32; FFT];
            fft(&mut re, &mut im);
            let mut loud = 0f32;
            for b in 0..BANDS {
                let (a, z) = (edges[b], edges[b + 1].max(edges[b] + 1));
                let mut m = 0f32;
                for k in a..z { m = m.max((re[k] * re[k] + im[k] * im[k]).sqrt()); }
                // dB scale, 0..1 over a ~60 dB range.
                let v = ((20.0 * (m / FFT as f32 * 4.0 + 1e-9).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
                // Rise fast, fall slowly, like a real meter.
                smooth[b] = if v > smooth[b] { v } else { smooth[b] * 0.82 + v * 0.18 };
                loud = loud.max(smooth[b]);
            }
            if got == 0 && loud < 0.02 { smooth = [0.0; BANDS]; }
            viz_state().lock().unwrap().bands = smooth;

            let sounding = loud > 0.03;
            quiet_ticks = if sounding { 0 } else { quiet_ticks + 1 };
            let was = VIZ_ACTIVE.load(Ordering::Relaxed);
            if sounding && !was {
                VIZ_ACTIVE.store(true, Ordering::Relaxed);
                let _ = PostMessageW(Some(crate::core_hwnd()), WM_VIZ_ACTIVE, WPARAM(0), LPARAM(0));
            } else if was && quiet_ticks > 40 {
                VIZ_ACTIVE.store(false, Ordering::Relaxed); // ~1.2 s of silence: let the core stop redrawing
            }
        }
        let _ = client.Stop();
    }
    done("");
}
