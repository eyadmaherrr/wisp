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
    /// Local time as seconds since 1601-01-01 (Rainmeter's Time measure value).
    pub timestamp: f64,
    pub time: String,
    pub date: String,
}

const NUMERIC: &[&str] = &["cpu", "ram", "disk", "sec", "min", "hour", "netdown", "netup", "battery", "charging"];
const TEXT: &[&str] = &["time", "date", "uptime"];
/// Variables that change every second (force the fast poll rate).
const FAST: &[&str] = &["cpu", "ram", "sec", "netdown", "netup"];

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

impl Vars {
    pub fn is_numeric(n: &str) -> bool { NUMERIC.contains(&n) }
    pub fn known(n: &str) -> bool { NUMERIC.contains(&n) || TEXT.contains(&n) }
    pub fn is_fast(n: &str) -> bool { FAST.contains(&n) }

    pub fn needs_for(names: &[String]) -> Needs {
        let mut n = Needs::default();
        for v in names {
            match v.as_str() {
                "netdown" | "netup" => n.net = true,
                "battery" | "charging" => n.battery = true,
                _ => {}
            }
        }
        n
    }

    pub fn num(&self, k: &str) -> Option<f64> {
        Some(match k {
            "cpu" => self.cpu, "ram" => self.ram as f64, "disk" => self.disk as f64,
            "sec" => self.st.wSecond as f64, "min" => self.st.wMinute as f64, "hour" => self.st.wHour as f64,
            "netdown" => self.net_in, "netup" => self.net_out,
            "battery" => self.battery.max(0.0), "charging" => self.charging as u8 as f64,
            _ => return None,
        })
    }

    pub fn text(&self, k: &str) -> Option<String> {
        match k {
            "time" => Some(self.time.clone()),
            "date" => Some(self.date.clone()),
            "uptime" => Some(human_uptime(self.uptime)),
            "netdown" | "netup" => self.num(k).map(|v| format!("{}/s", human_bytes(v))),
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
        Self { prev_cpu: None, prev_net: None, disk_cache: HashMap::new(), disk_age: u32::MAX, recycle: (0.0, 0.0), recycle_age: u32::MAX }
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
