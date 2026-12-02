//! Shared data hub: one cheap sample per tick for all skins. No WMI, no PDH, no helper processes.
//! Optional sources (network, battery, recycle bin, extra drives) are only read when a loaded skin needs them.

use crate::model::Needs;
use std::collections::HashMap;
use windows::core::HSTRING;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::System::Time::SystemTimeToFileTime;
use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};

#[derive(Clone, Default)]
pub struct Vars {
    pub cpu: f64,
    pub ram: u32,
    pub ram_used: f64,
    pub ram_total: f64,
    pub swap_used: f64,
    pub swap_total: f64,
    pub disk: u32,
    /// drive ("C:") -> (free, total) bytes
    pub drives: HashMap<String, (f64, f64)>,
    pub net_in: f64,  // bytes/s
    pub net_out: f64, // bytes/s
    pub battery: f64, // 0-100, -1 = no battery
    pub charging: bool,
    pub uptime: f64, // seconds
    pub recycle_count: f64,
    pub recycle_size: f64,
    pub st: SYSTEMTIME,
    /// UTC now, 100 ns ticks since 1601 (for world clocks).
    pub utc_ticks: u64,
    /// Local time as seconds since 1601-01-01 (Rainmeter's Time measure value).
    pub timestamp: f64,
    pub time: String,
    pub date: String,
    pub weather: Option<crate::live::WeatherData>,
    pub weather_set: bool,
    pub media: crate::live::MediaInfo,
    pub volume: f64,
    pub muted: bool,
}

const NUMERIC: &[&str] = &[
    "cpu", "ram", "disk", "sec", "min", "hour", "clockh", "clockm", "netdown", "netup", "battery", "charging",
    "volume", "muted", "temp", "feels", "humidity", "wind", "high", "low", "rain", "high2", "low2",
    "playing", "progress", "position", "duration",
];
const TEXT: &[&str] = &[
    "time", "date", "uptime", "weather", "weather_icon", "weather2", "weather_icon2", "day2", "place",
    "title", "artist", "album", "position_text", "duration_text", "media_state",
];
/// Text variables that take an argument: {time:%A}, {utc+9:%H:%M}, {until:2027-01-01}, {diskfree:D}.
const TEXT_PREFIX: &[&str] = &["time:", "utc", "until:", "diskfree:", "disktotal:"];
/// Variables that can change every second (force the fast poll rate).
const FAST: &[&str] = &["cpu", "ram", "sec", "clockm", "netdown", "netup", "volume", "muted", "playing", "progress",
    "position", "position_text", "title", "artist", "album", "media_state"];
const WEATHER: &[&str] = &["temp", "feels", "humidity", "wind", "high", "low", "rain", "high2", "low2",
    "weather", "weather_icon", "weather2", "weather_icon2", "day2", "place"];
const MEDIA: &[&str] = &["playing", "progress", "position", "duration", "title", "artist", "album",
    "position_text", "duration_text", "media_state"];

pub fn human_bytes(v: f64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (v, 0);
    while v >= 1024.0 && i < units.len() - 1 { v /= 1024.0; i += 1; }
    if i == 0 { format!("{v:.0} {}", units[i]) } else { format!("{v:.1} {}", units[i]) }
}

pub fn human_uptime(s: f64) -> String {
    let s = s as u64;
    let (d, h, m) = (s / 86400, (s % 86400) / 3600, (s % 3600) / 60);
    if d > 0 { format!("{d}d {h}h") } else if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") }
}

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

fn drive_of(arg: &str) -> String { let d = arg.trim().trim_end_matches(['\\', ':']).to_uppercase(); format!("{d}:") }

impl Vars {
    pub fn is_numeric(n: &str) -> bool { NUMERIC.contains(&n) || n.starts_with("disk:") }
    pub fn known(n: &str) -> bool {
        Self::is_numeric(n) || TEXT.contains(&n) || TEXT_PREFIX.iter().any(|p| n.starts_with(p))
    }
    pub fn is_fast(n: &str) -> bool { FAST.contains(&n) || n.starts_with("time:") || n.starts_with("utc") }

    pub fn needs_for(names: &[String]) -> Needs {
        let mut n = Needs::default();
        for v in names {
            let v = v.as_str();
            match v {
                "netdown" | "netup" => n.net = true,
                "battery" | "charging" => n.battery = true,
                "volume" | "muted" => n.volume = true,
                _ => {}
            }
            if WEATHER.contains(&v) { n.weather = true; }
            if MEDIA.contains(&v) { n.media = true; }
            for p in ["disk:", "diskfree:", "disktotal:"] {
                if let Some(d) = v.strip_prefix(p) { let d = drive_of(d); if !n.drives.contains(&d) { n.drives.push(d); } }
            }
        }
        n
    }

    fn drive(&self, arg: &str) -> Option<(f64, f64)> { self.drives.get(&drive_of(arg)).copied() }

    pub fn num(&self, k: &str) -> Option<f64> {
        if let Some(d) = k.strip_prefix("disk:") {
            return self.drive(d).map(|(free, total)| if total > 0.0 { 100.0 * (total - free) / total } else { 0.0 });
        }
        let w = self.weather.as_ref();
        let day = |i: usize| w.and_then(|w| w.days.get(i).cloned());
        let m = &self.media;
        Some(match k {
            "cpu" => self.cpu, "ram" => self.ram as f64, "disk" => self.disk as f64,
            "sec" => self.st.wSecond as f64, "min" => self.st.wMinute as f64, "hour" => self.st.wHour as f64,
            // Smooth values for analog clock hands: hours 0-12 and minutes 0-60, with fractions.
            "clockh" => (self.st.wHour % 12) as f64 + self.st.wMinute as f64 / 60.0,
            "clockm" => self.st.wMinute as f64 + self.st.wSecond as f64 / 60.0,
            "netdown" => self.net_in, "netup" => self.net_out,
            "battery" => self.battery.max(0.0), "charging" => self.charging as u8 as f64,
            "volume" => self.volume, "muted" => self.muted as u8 as f64,
            "temp" => w?.temp, "feels" => w?.feels, "humidity" => w?.humidity, "wind" => w?.wind,
            "high" => day(0)?.high, "low" => day(0)?.low, "rain" => day(0)?.rain,
            "high2" => day(1)?.high, "low2" => day(1)?.low,
            "playing" => (m.state == 2) as u8 as f64,
            "progress" => if m.duration > 0.0 { 100.0 * m.position / m.duration } else { 0.0 },
            "position" => m.position, "duration" => m.duration,
            _ => return None,
        })
    }

    pub fn text(&self, k: &str) -> Option<String> {
        if let Some(f) = k.strip_prefix("time:") { return Some(crate::rm::engine::strftime(f, &self.st)); }
        if let Some(rest) = k.strip_prefix("utc") {
            // {utc+5.5:%H:%M}, {utc-8:%I:%M %p}, {utc:%H:%M}
            let (off, fmt) = rest.split_once(':').unwrap_or((rest, "%H:%M"));
            let hours: f64 = if off.is_empty() { 0.0 } else { off.trim().parse().ok()? };
            let ticks = self.utc_ticks as i64 + (hours * 3600.0 * 1e7) as i64;
            let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
            let mut st = SYSTEMTIME::default();
            unsafe { windows::Win32::System::Time::FileTimeToSystemTime(&ft, &mut st).ok()?; }
            return Some(crate::rm::engine::strftime(fmt, &st));
        }
        if let Some(date) = k.strip_prefix("until:") {
            let mut it = date.trim().split('-').map(|p| p.parse::<i64>().ok());
            let (y, mo, d) = (it.next()??, it.next()??, it.next()??);
            let today = crate::live::days_from_civil(self.st.wYear as i64, self.st.wMonth as i64, self.st.wDay as i64);
            let n = crate::live::days_from_civil(y, mo, d) - today;
            return Some(match n { 0 => "today".into(), 1 => "1 day".into(), -1 => "1 day ago".into(),
                n if n > 0 => format!("{n} days"), n => format!("{} days ago", -n) });
        }
        if let Some(d) = k.strip_prefix("diskfree:") { return self.drive(d).map(|(f, _)| format!("{} free", human_bytes(f))); }
        if let Some(d) = k.strip_prefix("disktotal:") { return self.drive(d).map(|(_, t)| human_bytes(t)); }
        if let Some(d) = k.strip_prefix("disk:") { return self.num(&format!("disk:{d}")).map(|v| format!("{v:.0}")); }

        let w = self.weather.as_ref();
        let deg = |v: Option<f64>| v.map(|v| format!("{v:.0}°")).unwrap_or_else(|| "–".into());
        let m = &self.media;
        match k {
            "time" => Some(self.time.clone()),
            "date" => Some(self.date.clone()),
            "uptime" => Some(human_uptime(self.uptime)),
            "netdown" | "netup" => self.num(k).map(|v| format!("{}/s", human_bytes(v))),
            "temp" | "feels" | "high" | "low" | "high2" | "low2" => Some(deg(self.num(k))),
            "wind" => Some(match w { Some(w) => format!("{:.0} {}", w.wind, if w.fahrenheit { "mph" } else { "km/h" }), None => "–".into() }),
            "humidity" | "rain" => Some(self.num(k).map(|v| format!("{v:.0}%")).unwrap_or_else(|| "–".into())),
            "weather" => Some(match w {
                Some(w) => crate::live::weather_text(w.code).0.to_string(),
                None if self.weather_set => "Loading weather…".into(),
                None => "Set your location in Wisp Hub".into(),
            }),
            "weather_icon" => Some(w.map(|w| { let t = crate::live::weather_text(w.code); (if w.is_day { t.1 } else { t.2 }).to_string() }).unwrap_or_default()),
            "weather2" => Some(w.and_then(|w| w.days.get(1)).map(|d| crate::live::weather_text(d.code).0.to_string()).unwrap_or_default()),
            "weather_icon2" => Some(w.and_then(|w| w.days.get(1)).map(|d| crate::live::weather_text(d.code).1.to_string()).unwrap_or_default()),
            "day2" => Some(w.and_then(|w| w.days.get(1)).map(|d| WEEKDAYS[(d.weekday % 7) as usize].to_string()).unwrap_or_default()),
            "place" => Some(w.map(|w| w.place.clone()).unwrap_or_default()),
            "title" => Some(if m.state == 0 { "Nothing playing".into() } else { m.title.clone() }),
            "artist" => Some(m.artist.clone()),
            "album" => Some(m.album.clone()),
            "media_state" => Some(match m.state { 2 => "Playing", 1 => "Paused", _ => "" }.into()),
            "position_text" => Some(crate::live::fmt_secs(m.position)),
            "duration_text" => Some(crate::live::fmt_secs(m.duration)),
            "muted" => Some(if self.muted { "Muted".into() } else { String::new() }),
            _ => self.num(k).map(|n| format!("{n:.0}")),
        }
    }

}

pub struct Sampler {
    prev_cpu: Option<(u64, u64, u64)>, // idle, kernel, user
    prev_net: Option<(u64, u64, u64)>, // in, out, tick ms
    disk_cache: HashMap<String, (f64, f64)>,
    disk_age: u32,
    recycle: (f64, f64),
    recycle_age: u32,
    volume: crate::live::Volume,
}

fn ft(f: FILETIME) -> u64 { ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64 }

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn disk_space(drive: &str) -> Option<(f64, f64)> {
    let mut root = drive.trim_end_matches('\\').to_string();
    root.push('\\');
    let (mut total, mut free) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(root), None, Some(&mut total), Some(&mut free)).ok()?; }
    Some((free as f64, total as f64))
}

/// Total bytes in/out over physical, connected adapters (skips loopback, virtual and filter interfaces).
fn net_octets() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).0 != 0 || table.is_null() { return None; }
        let n = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), n);
        let (mut i, mut o) = (0u64, 0u64);
        for r in rows {
            let flags = r.InterfaceAndOperStatusFlags._bitfield;
            let hardware = flags & 1 != 0;
            let filter = flags & 2 != 0;
            if hardware && !filter && r.OperStatus == IfOperStatusUp && r.Type != 24 {
                i += r.InOctets;
                o += r.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
        Some((i, o))
    }
}

impl Sampler {
    pub fn new() -> Self {
        Self { prev_cpu: None, prev_net: None, disk_cache: HashMap::new(), disk_age: u32::MAX, recycle: (0.0, 0.0), recycle_age: u32::MAX, volume: crate::live::Volume::new() }
    }

    pub fn sample(&mut self, needs: &Needs) -> Vars {
        let mut v = Vars { battery: -1.0, ..Default::default() };

        unsafe {
            let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_ok() {
                let cur = (ft(i), ft(k), ft(u));
                if let Some(p) = self.prev_cpu {
                    let idle = cur.0.wrapping_sub(p.0);
                    let total = cur.1.wrapping_sub(p.1) + cur.2.wrapping_sub(p.2); // kernel includes idle
                    if total > 0 { v.cpu = 100.0 * total.saturating_sub(idle) as f64 / total as f64; }
                }
                self.prev_cpu = Some(cur);
            }

            let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                v.ram = m.dwMemoryLoad;
                v.ram_total = m.ullTotalPhys as f64;
                v.ram_used = (m.ullTotalPhys - m.ullAvailPhys) as f64;
                v.swap_total = m.ullTotalPageFile as f64;
                v.swap_used = (m.ullTotalPageFile - m.ullAvailPageFile) as f64;
            }

            v.uptime = GetTickCount64() as f64 / 1000.0;
        }

        // Disk space barely moves; refresh about once a minute.
        self.disk_age = self.disk_age.saturating_add(1);
        let missing = needs.drives.iter().any(|d| !self.disk_cache.contains_key(&d.to_uppercase()));
        if self.disk_age >= 60 || missing {
            self.disk_age = 0;
            self.disk_cache.clear();
            let mut list: Vec<String> = needs.drives.iter().map(|d| d.to_uppercase()).collect();
            if !list.iter().any(|d| d == "C:") { list.push("C:".into()); }
            for d in list {
                if let Some(s) = disk_space(&d) { self.disk_cache.insert(d, s); }
            }
        }
        v.drives = self.disk_cache.clone();
        if let Some((free, total)) = v.drives.get("C:") {
            if *total > 0.0 { v.disk = (100.0 * (total - free) / total) as u32; }
        }

        if needs.net {
            if let Some((i, o)) = net_octets() {
                let now = unsafe { GetTickCount64() };
                if let Some((pi, po, pt)) = self.prev_net {
                    let dt = (now.saturating_sub(pt)) as f64 / 1000.0;
                    if dt > 0.05 {
                        v.net_in = i.saturating_sub(pi) as f64 / dt;
                        v.net_out = o.saturating_sub(po) as f64 / dt;
                    }
                }
                self.prev_net = Some((i, o, now));
            }
        }

        if needs.battery {
            let mut ps = SYSTEM_POWER_STATUS::default();
            if unsafe { GetSystemPowerStatus(&mut ps) }.is_ok() && ps.BatteryFlag != 128 && ps.BatteryLifePercent != 255 {
                v.battery = ps.BatteryLifePercent as f64;
                v.charging = ps.ACLineStatus == 1;
            }
        }

        if needs.recycle {
            // Querying the bin walks it on disk, so only every 5 seconds.
            self.recycle_age = self.recycle_age.saturating_add(1);
            if self.recycle_age >= 5 {
                self.recycle_age = 0;
                let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
                if unsafe { SHQueryRecycleBinW(windows::core::PCWSTR::null(), &mut q) }.is_ok() {
                    self.recycle = (q.i64NumItems as f64, q.i64Size as f64);
                }
            }
            (v.recycle_count, v.recycle_size) = self.recycle;
        }

        if needs.volume { (v.volume, v.muted) = self.volume.get(); }
        if needs.weather { v.weather = crate::live::weather(); v.weather_set = crate::live::weather_configured(); }
        if needs.media { v.media = crate::live::media(); }
        let uft = unsafe { GetSystemTimeAsFileTime() };
        v.utc_ticks = ft(uft);

        let t = unsafe { GetLocalTime() };
        let mut f = FILETIME::default();
        if unsafe { SystemTimeToFileTime(&t, &mut f) }.is_ok() {
            v.timestamp = ft(f) as f64 / 10_000_000.0;
        }
        v.time = format!("{:02}:{:02}", t.wHour, t.wMinute);
        v.date = format!("{} {} {}", DAYS[(t.wDayOfWeek as usize) % 7], t.wDay, MONTHS[(t.wMonth as usize + 11) % 12]);
        v.st = t;
        v
    }
}
