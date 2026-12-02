//! Rainmeter measures and String-meter text, updated once per Wisp tick.

use super::calc::{self, Expr};
use crate::stats::Vars;
use std::collections::HashMap;
use windows::Win32::Foundation::SYSTEMTIME;

pub enum Kind {
    Cpu,
    Phys { total: bool },
    Swap { total: bool },
    Disk { drive: String, total: bool },
    NetIn { speed: f64 },
    NetOut { speed: f64 },
    NetTotal { speed: f64 },
    Time { format: Option<String> },
    Uptime { format: String },
    Calc(Option<Expr>),
    Str(String),
    Loop { start: f64, end: f64, inc: f64, count: i64, loops: i64 },
    Battery(u8), // 0 percent, 1 AC line, 2 status
    Recycle { size: bool },
    Fixed(String),
    /// NowPlaying plugin: 0 title, 1 artist, 2 album, 3 state, 4 progress, 5 position, 6 duration, 7 volume
    NowPlaying(u8),
    Unsupported,
}

pub struct Measure {
    pub name: String,
    pub kind: Kind,
    pub div: u32,
    pub invert: bool,
    pub min: f64,
    pub max: f64,
    pub max_set: bool,
    pub value: f64,
    /// String-valued measures (Time, String, Uptime...) keep their text here.
    pub string: Option<String>,
    pub subst: Vec<(String, String)>,
    pub disabled: bool,
}

impl Measure {
    pub fn new(name: &str, kind: Kind) -> Self {
        Self { name: name.to_string(), kind, div: 1, invert: false, min: 0.0, max: 1.0, max_set: false,
               value: 0.0, string: None, subst: Vec::new(), disabled: false }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Case { None, Upper, Lower, Proper }

pub struct TextMeter {
    pub key: String,
    pub template: String,
    pub measures: Vec<usize>,
    pub decimals: Option<usize>,
    pub autoscale: u8, // 0 off, 1 = 1024-based, 2 = 1000-based
    pub percentual: bool,
    pub scale: f64,
    pub case: Case,
    pub prefix: String,
    pub postfix: String,
}

pub struct Engine {
    pub measures: Vec<Measure>,
    index: HashMap<String, usize>,
    pub texts: Vec<TextMeter>,
    out: HashMap<String, String>,
    last_values: Vec<f64>,
    /// Skin "Update" in Wisp ticks (1 tick = 1 s); 0 = never update after the first time.
    pub update_every: u32,
    tick: u64,
    updates: u64,
    /// True if the last update() call actually re-sampled the measures.
    pub updated_now: bool,
    /// Measures drawn directly (bars, rings, graphs). Only these and meter text trigger redraws.
    pub watched: Vec<usize>,
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August",
    "September", "October", "November", "December"];

fn day_of_year(t: &SYSTEMTIME) -> u32 {
    let leap = (t.wYear % 4 == 0 && t.wYear % 100 != 0) || t.wYear % 400 == 0;
    let cum = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let m = (t.wMonth as usize).clamp(1, 12) - 1;
    cum[m] + t.wDay as u32 + if leap && m > 1 { 1 } else { 0 }
}

/// C strftime subset used by Rainmeter Time measures (with the Windows "%#" no-padding flag).
pub fn strftime(fmt: &str, t: &SYSTEMTIME) -> String {
    let mut out = String::new();
    let c: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '%' || i + 1 >= c.len() { out.push(c[i]); i += 1; continue; }
        i += 1;
        let mut nopad = false;
        if c[i] == '#' { nopad = true; i += 1; if i >= c.len() { break; } }
        let p2 = |v: u16| if nopad { v.to_string() } else { format!("{v:02}") };
        let h12 = { let h = t.wHour % 12; if h == 0 { 12 } else { h } };
        let dow = (t.wDayOfWeek as usize) % 7;
        let mon = (t.wMonth as usize).clamp(1, 12) - 1;
        match c[i] {
            'a' => out.push_str(&DAYS[dow][..3]),
            'A' => out.push_str(DAYS[dow]),
            'b' | 'h' => out.push_str(&MONTHS[mon][..3]),
            'B' => out.push_str(MONTHS[mon]),
            'd' => out.push_str(&p2(t.wDay)),
            'e' => out.push_str(&format!("{:>2}", t.wDay)),
            'H' => out.push_str(&p2(t.wHour)),
            'I' => out.push_str(&p2(h12)),
            'j' => out.push_str(&if nopad { day_of_year(t).to_string() } else { format!("{:03}", day_of_year(t)) }),
            'm' => out.push_str(&p2(t.wMonth)),
            'M' => out.push_str(&p2(t.wMinute)),
            'p' => out.push_str(if t.wHour < 12 { "AM" } else { "PM" }),
            'S' => out.push_str(&p2(t.wSecond)),
            'y' => out.push_str(&format!("{:02}", t.wYear % 100)),
            'Y' => out.push_str(&t.wYear.to_string()),
            'w' => out.push_str(&dow.to_string()),
            'u' => out.push_str(&(if dow == 0 { 7 } else { dow }).to_string()),
            'x' => out.push_str(&format!("{:02}/{:02}/{:02}", t.wMonth, t.wDay, t.wYear % 100)),
            'X' | 'T' => out.push_str(&format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)),
            'R' => out.push_str(&format!("{:02}:{:02}", t.wHour, t.wMinute)),
            'c' => out.push_str(&format!("{} {} {} {:02}:{:02}:{:02} {}", &DAYS[dow][..3], &MONTHS[mon][..3], t.wDay, t.wHour, t.wMinute, t.wSecond, t.wYear)),
            'n' => out.push('\n'),
            '%' => out.push('%'),
            o => { out.push('%'); out.push(o); }
        }
        i += 1;
    }
    out
}

/// Rainmeter Uptime format, e.g. "%4!i!d %3!i!:%2!02i!" (%1 s, %2 min, %3 h, %4 days).
fn uptime_fmt(fmt: &str, secs: f64) -> String {
    let s = secs as u64;
    let parts = [s % 60, (s / 60) % 60, (s / 3600) % 24, s / 86400];
    let mut out = String::new();
    let c: Vec<char> = fmt.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '%' && i + 1 < c.len() && c[i + 1].is_ascii_digit() {
            let n = c[i + 1].to_digit(10).unwrap_or(1) as usize;
            let v = parts.get(n.wrapping_sub(1)).copied().unwrap_or(0);
            i += 2;
            let mut spec = String::new();
            if i < c.len() && c[i] == '!' {
                i += 1;
                while i < c.len() && c[i] != '!' { spec.push(c[i]); i += 1; }
                i += 1;
            }
            let width: usize = spec.trim_end_matches(|ch: char| ch.is_alphabetic()).trim_start_matches('0').parse().unwrap_or(0);
            if spec.starts_with('0') { out.push_str(&format!("{v:0width$}")); } else { out.push_str(&format!("{v:width$}")); }
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

fn trim_num(v: f64) -> String {
    let s = format!("{v:.5}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

impl Engine {
    pub fn new(measures: Vec<Measure>, update_every: u32) -> Self {
        let index = measures.iter().enumerate().map(|(i, m)| (m.name.to_ascii_lowercase(), i)).collect();
        Self { measures, index, texts: Vec::new(), out: HashMap::new(), last_values: Vec::new(), update_every, tick: 0, updates: 0, updated_now: false, watched: Vec::new() }
    }

    pub fn find(&self, name: &str) -> Option<usize> { self.index.get(&name.to_ascii_lowercase()).copied() }

    /// Value, min, max for bars/graphs (after InvertMeasure).
    pub fn range(&self, name: &str) -> Option<(f64, f64, f64)> {
        self.find(name).map(|i| { let m = &self.measures[i]; (m.value, m.min, m.max) })
    }

    pub fn text(&self, key: &str) -> Option<String> { self.out.get(key).cloned() }

    pub fn value_of(&self, name: &str) -> f64 {
        self.find(name).map(|i| self.measures[i].value).unwrap_or(0.0)
    }

    fn compute(&self, i: usize, g: &Vars) -> (f64, Option<String>, Option<f64>) {
        let m = &self.measures[i];
        let look = |n: &str| -> f64 {
            if n == "counter" { return self.updates as f64; }
            self.value_of(n)
        };
        match &m.kind {
            Kind::Cpu => (g.cpu, None, Some(100.0)),
            Kind::Phys { total } => (if *total { g.ram_total } else { g.ram_used }, None, Some(g.ram_total)),
            Kind::Swap { total } => (if *total { g.swap_total } else { g.swap_used }, None, Some(g.swap_total)),
            Kind::Disk { drive, total } => {
                let (f, t) = g.drives.get(&drive.to_uppercase()).copied().unwrap_or((0.0, 0.0));
                (if *total { t } else { f }, None, Some(t))
            }
            Kind::NetIn { speed } => (g.net_in, None, (*speed > 0.0).then(|| speed / 8.0)),
            Kind::NetOut { speed } => (g.net_out, None, (*speed > 0.0).then(|| speed / 8.0)),
            Kind::NetTotal { speed } => (g.net_in + g.net_out, None, (*speed > 0.0).then(|| speed / 8.0)),
            Kind::Time { format } => match format {
                Some(f) => {
                    let s = strftime(f, &g.st);
                    let v = s.trim().parse::<f64>().unwrap_or(g.timestamp);
                    (v, Some(s), None)
                }
                None => (g.timestamp, Some(format!("{:02}:{:02}:{:02}", g.st.wHour, g.st.wMinute, g.st.wSecond)), None),
            },
            Kind::Uptime { format } => (g.uptime, Some(uptime_fmt(format, g.uptime)), None),
            Kind::Calc(e) => (e.as_ref().map(|e| calc::eval(e, &look)).unwrap_or(0.0), None, None),
            Kind::Str(s) => (s.trim().parse().unwrap_or(0.0), Some(s.clone()), None),
            Kind::Loop { .. } => (m.value, None, None),
            Kind::Battery(k) => match k {
                0 => (g.battery.max(0.0), None, Some(100.0)),
                1 => (g.charging as u8 as f64, None, Some(1.0)),
                _ => {
                    let st = if g.battery < 0.0 { 0.0 } else if g.charging { 1.0 } else if g.battery < 5.0 { 2.0 } else if g.battery < 25.0 { 3.0 } else { 4.0 };
                    (st, None, Some(4.0))
                }
            },
            Kind::Recycle { size } => (if *size { g.recycle_size } else { g.recycle_count }, None, None),
            Kind::Fixed(s) => (s.parse().unwrap_or(0.0), Some(s.clone()), None),
            Kind::NowPlaying(k) => {
                let md = &g.media;
                match k {
                    0 => (0.0, Some(md.title.clone()), None),
                    1 => (0.0, Some(md.artist.clone()), None),
                    2 => (0.0, Some(md.album.clone()), None),
                    // Rainmeter: 0 stopped, 1 playing, 2 paused
                    3 => (match md.state { 2 => 1.0, 1 => 2.0, _ => 0.0 }, None, Some(2.0)),
                    4 => (if md.duration > 0.0 { 100.0 * md.position / md.duration } else { 0.0 }, None, Some(100.0)),
                    5 => (md.position, Some(crate::live::fmt_secs(md.position)), Some(md.duration.max(1.0))),
                    6 => (md.duration, Some(crate::live::fmt_secs(md.duration)), None),
                    _ => (g.volume, None, Some(100.0)),
                }
            }
            Kind::Unsupported => (0.0, Some(String::new()), None),
        }
    }

    /// Advance one Wisp tick. Returns true if anything visible changed.
    pub fn update(&mut self, g: &Vars) -> bool {
        self.tick += 1;
        self.updated_now = false;
        if self.tick > 1 {
            if self.update_every == 0 { return false; }
            if (self.tick - 1) % self.update_every as u64 != 0 { return false; }
        }
        self.updated_now = true;
        for i in 0..self.measures.len() {
            if self.measures[i].disabled { continue; }
            if self.updates % self.measures[i].div.max(1) as u64 != 0 { continue; }
            let m_val = self.measures[i].value;
            if let Kind::Loop { start, end, inc, count, loops } = &mut self.measures[i].kind {
                let first = self.updates == 0;
                let mut v = if first { *start } else { m_val + *inc };
                let past = if *inc >= 0.0 { v > *end } else { v < *end };
                if past && !first {
                    if *count > 0 && *loops + 1 >= *count { v = *end; } else { *loops += 1; v = *start; }
                }
                self.measures[i].value = v;
                continue;
            }
            let (mut v, s, range_max) = self.compute(i, g);
            let m = &mut self.measures[i];
            if !m.max_set {
                match range_max {
                    Some(mx) => m.max = mx,
                    // Auto-range (e.g. NetIn without NetInSpeed): track the peak.
                    None if matches!(m.kind, Kind::NetIn { .. } | Kind::NetOut { .. } | Kind::NetTotal { .. }) => m.max = m.max.max(v),
                    None => {}
                }
            }
            if m.invert { v = m.max - v + m.min; }
            m.value = v;
            m.string = s;
        }
        self.updates += 1;

        let mut changed = self.refresh_texts();
        let vals: Vec<f64> = self.watched.iter().map(|&i| self.measures[i].value).collect();
        if vals.len() != self.last_values.len() || vals.iter().zip(&self.last_values).any(|(a, b)| (a - b).abs() > 1e-9) {
            changed = true;
            self.last_values = vals;
        }
        changed
    }

    /// Recompute every String meter's text. Returns true if any changed.
    pub fn refresh_texts(&mut self) -> bool {
        let mut changed = false;
        for t in 0..self.texts.len() {
            let s = self.meter_text(&self.texts[t]);
            let key = self.texts[t].key.clone();
            if self.out.get(&key) != Some(&s) { changed = true; self.out.insert(key, s); }
        }
        changed
    }

    /// The text a measure shows in a meter, with that meter's number formatting.
    pub fn measure_string(&self, i: usize, autoscale: u8, scale: f64, decimals: Option<usize>, percentual: bool) -> String {
        let m = &self.measures[i];
        let s = match (&m.string, percentual) {
            (Some(s), false) => s.clone(),
            _ => {
                let mut v = m.value;
                let mut suffix = None;
                if percentual {
                    v = if m.max > m.min { (v - m.min) / (m.max - m.min) * 100.0 } else { 0.0 };
                } else if autoscale > 0 {
                    let base = if autoscale == 2 { 1000.0 } else { 1024.0 };
                    let units = ["", "k", "M", "G", "T", "P"];
                    let mut u = 0;
                    while v.abs() >= base && u < units.len() - 1 { v /= base; u += 1; }
                    suffix = Some(units[u]);
                } else if scale != 0.0 && scale != 1.0 {
                    v /= scale;
                }
                let d = decimals.unwrap_or(0);
                match suffix {
                    Some(sfx) => format!("{v:.d$} {sfx}"),
                    None => format!("{v:.d$}"),
                }
            }
        };
        let mut s = s;
        for (a, b) in &m.subst {
            if a.is_empty() { if s.is_empty() { s = b.clone(); } } else { s = s.replace(a.as_str(), b); }
        }
        s
    }

    fn meter_text(&self, t: &TextMeter) -> String {
        let mut s = t.template.clone();
        for (n, &mi) in t.measures.iter().enumerate().rev() {
            let v = self.measure_string(mi, t.autoscale, t.scale, t.decimals, t.percentual);
            s = s.replace(&format!("%{}", n + 1), &v);
        }
        s = self.section_vars(&s);
        s = format!("{}{}{}", t.prefix, s, t.postfix);
        match t.case {
            Case::None => s,
            Case::Upper => s.to_uppercase(),
            Case::Lower => s.to_lowercase(),
            Case::Proper => s.split(' ').map(|w| {
                let mut c = w.chars();
                match c.next() { Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(), None => String::new() }
            }).collect::<Vec<_>>().join(" "),
        }
    }

    /// Replace [Measure], [&Measure], [Measure:], [Measure:2], [Measure:%] with live values.
    pub fn section_vars(&self, s: &str) -> String {
        if !s.contains('[') { return s.to_string(); }
        let mut out = String::new();
        let mut rest = s;
        while let Some(a) = rest.find('[') {
            out.push_str(&rest[..a]);
            let after = &rest[a + 1..];
            let Some(b) = after.find(']') else { out.push_str(&rest[a..]); rest = ""; break };
            let inner = &after[..b];
            let body = inner.strip_prefix('&').unwrap_or(inner);
            let (name, opt) = match body.find(':') { Some(c) => (&body[..c], Some(&body[c + 1..])), None => (body, None) };
            match self.find(name) {
                Some(i) => {
                    let m = &self.measures[i];
                    let txt = match opt {
                        None => match &m.string { Some(s) => s.clone(), None => trim_num(m.value) },
                        Some(o) => {
                            let pct = o.contains('%');
                            let digits: String = o.chars().filter(|c| c.is_ascii_digit()).collect();
                            let mut v = m.value;
                            if pct { v = if m.max > m.min { (v - m.min) / (m.max - m.min) * 100.0 } else { 0.0 }; }
                            if digits.is_empty() { trim_num(v) } else { let d: usize = digits.parse().unwrap_or(0); format!("{v:.d$}") }
                        }
                    };
                    out.push_str(&txt);
                }
                None => { out.push('['); out.push_str(inner); out.push(']'); }
            }
            rest = &after[b + 1..];
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn st() -> SYSTEMTIME {
        SYSTEMTIME { wYear: 2026, wMonth: 12, wDayOfWeek: 3, wDay: 2, wHour: 19, wMinute: 5, wSecond: 9, wMilliseconds: 0 }
    }
    #[test]
    fn time_formats() {
        assert_eq!(strftime("%H:%M", &st()), "19:05");
        assert_eq!(strftime("%A, %d %B %Y", &st()), "Wednesday, 02 December 2026");
        assert_eq!(strftime("%#I:%M %p", &st()), "7:05 PM");
        assert_eq!(strftime("%d.%m.%Y", &st()), "02.12.2026");
        assert_eq!(strftime("%j", &st()), "336");
    }
    #[test]
    fn uptime() {
        assert_eq!(uptime_fmt("%4!i!d %3!i!:%2!02i!", 2.0 * 86400.0 + 3.0 * 3600.0 + 7.0 * 60.0), "2d 3:07");
    }
    #[test]
    fn number_formatting() {
        let mut m = Measure::new("m", Kind::Fixed(String::new()));
        m.string = None;
        m.value = 1536.0 * 1024.0;
        m.max = 4.0 * 1024.0 * 1024.0;
        let mut e = Engine::new(vec![m], 1);
        assert_eq!(e.measure_string(0, 1, 1.0, Some(1), false), "1.5 M");
        assert_eq!(e.measure_string(0, 0, 1.0, None, true), "38");
        e.measures[0].value = 0.0;
        assert_eq!(e.measure_string(0, 1, 1.0, Some(1), false), "0.0 ");
        e.measures[0].subst = vec![("".into(), "N/A".into())];
        e.measures[0].string = Some(String::new());
        assert_eq!(e.measure_string(0, 0, 1.0, None, false), "N/A");
        e.measures[0].string = None;
        e.measures[0].value = 12.5;
        assert_eq!(e.section_vars("v=[m] p=[m:%,1] n=[m:0]"), "v=12.5 p=0.0 n=12");
    }
}
