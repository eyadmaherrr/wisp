//! Rainmeter skin compatibility: loads .ini skins from the Rainmeter Skins folder into Wisp's drawing model.

pub mod actions;
pub mod calc;
pub mod engine;
pub mod ini;

pub use engine::Engine;

use crate::model::*;
use crate::stats::Vars;
use engine::{Case, Kind, Measure, TextMeter};
use ini::{Ini, Section};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

/// What the loader needs from the renderer and the screen.
pub struct LoadCtx<'a> {
    pub root: &'a Path,
    /// Screen and work area in DIPs.
    pub screen: (f32, f32),
    pub work: (f32, f32, f32, f32),
    pub scale: f32,
    pub vars: &'a Vars,
    pub layout: Option<&'a Ini>,
    pub measure_text: &'a dyn Fn(&TextStyle, &str, f32) -> (f32, f32),
    pub image_size: &'a dyn Fn(&Path) -> Option<(f32, f32)>,
}

// ------------------------------------------------------------ discovery

fn documents_dir() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

pub fn settings_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Rainmeter")
}

/// Rainmeter's own layout file (window positions, SkinPath).
pub fn rainmeter_layout() -> Option<Ini> {
    let p = settings_dir().join("Rainmeter.ini");
    if !p.exists() { return None; }
    let mut ini = Ini::default();
    ini.load(&p, 0).ok()?;
    Some(ini)
}

/// The Rainmeter Skins folder: Wisp setting, else Rainmeter.ini's SkinPath, else Documents\Rainmeter\Skins.
pub fn skins_root(override_path: Option<&str>, layout: Option<&Ini>) -> Option<PathBuf> {
    if let Some(p) = override_path { let p = PathBuf::from(p); if p.is_dir() { return Some(p); } }
    if let Some(sp) = layout.and_then(|l| l.section("Rainmeter")).and_then(|s| s.get("SkinPath")) {
        let p = PathBuf::from(sp);
        if p.is_dir() { return Some(p); }
    }
    let p = documents_dir()?.join("Rainmeter").join("Skins");
    p.is_dir().then_some(p)
}

/// Every skin .ini under the root, as paths relative to it (skips @Backup, @Vault, @Resources...).
pub fn list_skins(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>, depth: u32) {
        if depth > 6 { return; }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            if p.is_dir() {
                if !name.starts_with('@') { walk(&p, root, out, depth + 1); }
            } else if depth > 0 && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
                if let Ok(rel) = p.strip_prefix(root) { out.push(rel.to_string_lossy().to_string()); }
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out, 0);
    out
}

/// "illustro\System\System.ini" -> "illustro\System"
pub fn config_of(rel: &str) -> String {
    Path::new(rel).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
}

// --------------------------------------------------------------- values

/// Rainmeter color: "R,G,B[,A]" (0-255) or hex "RRGGBB[AA]".
pub fn color(s: &str) -> Option<Color> {
    let s = s.trim();
    if s.contains(',') {
        let p: Vec<f32> = s.split(',').map(|x| x.trim().parse::<f32>().unwrap_or(0.0)).collect();
        if p.len() < 3 { return None; }
        return Some(Color::rgba(p[0] / 255.0, p[1] / 255.0, p[2] / 255.0, p.get(3).copied().unwrap_or(255.0) / 255.0));
    }
    let h = s.trim_start_matches('#');
    let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|b| b as f32 / 255.0);
    match h.len() {
        6 => Some(Color::rgba(v(0)?, v(2)?, v(4)?, 1.0)),
        8 => Some(Color::rgba(v(0)?, v(2)?, v(4)?, v(6)?)),
        _ => None,
    }
}

/// Substitute="a":"b","c":"d" (also single quotes).
fn substitute(s: &str) -> Vec<(String, String)> {
    let mut toks = Vec::new();
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '"' || c[i] == '\'' {
            let q = c[i];
            let st = i + 1;
            i += 1;
            while i < c.len() && c[i] != q { i += 1; }
            toks.push(c[st..i.min(c.len())].iter().collect::<String>());
        }
        i += 1;
    }
    toks.chunks(2).filter(|p| p.len() == 2).map(|p| (p[0].clone(), p[1].clone())).collect()
}

/// Options of one meter/measure: own section, then its MeterStyle sections (later styles win).
struct Opts<'a> {
    ini: &'a Ini,
    own: &'a Section,
    styles: Vec<&'a Section>,
}

impl<'a> Opts<'a> {
    fn new(ini: &'a Ini, own: &'a Section) -> Self {
        let styles = own.get("MeterStyle")
            .map(|s| ini.subst(s).split('|').filter_map(|n| ini.section(n.trim())).collect())
            .unwrap_or_default();
        Self { ini, own, styles }
    }
    /// Raw value with #Variables# substituted.
    fn raw(&self, k: &str) -> Option<String> {
        self.own.get(k).or_else(|| self.styles.iter().rev().find_map(|s| s.get(k))).map(|v| self.ini.subst(v))
    }
    fn str(&self, k: &str, e: &Engine) -> Option<String> { self.raw(k).map(|v| e.section_vars(&v)) }
    fn num(&self, k: &str, e: &Engine) -> Option<f64> {
        let v = self.str(k, e)?;
        calc::eval_str(&v, &|n: &str| e.value_of(n))
    }
    fn f(&self, k: &str, d: f32, e: &Engine) -> f32 { self.num(k, e).map(|v| v as f32).unwrap_or(d) }
    fn flag(&self, k: &str, e: &Engine) -> bool { self.num(k, e).is_some_and(|v| v != 0.0) }
    fn color(&self, k: &str, d: Color, e: &Engine) -> Color { self.str(k, e).and_then(|v| color(&v)).unwrap_or(d) }
}

// ------------------------------------------------------------- measures

fn build_measure(ini: &Ini, sec: &Section, warn: &mut Vec<String>) -> Option<Measure> {
    let o = |k: &str| sec.get(k).map(|v| ini.subst(v));
    let num = |k: &str| o(k).and_then(|v| calc::eval_str(&v, &|_| 0.0));
    let flag = |k: &str| num(k).is_some_and(|v| v != 0.0);
    let ty = o("Measure")?.to_ascii_lowercase();
    let name = &sec.name;
    let plugin = o("Plugin").unwrap_or_default().to_ascii_lowercase();
    let plugin = plugin.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".dll").to_string();
    let kind = match ty.as_str() {
        "cpu" => Kind::Cpu,
        "physicalmemory" => Kind::Phys { total: flag("Total") },
        "memory" | "swapmemory" => Kind::Swap { total: flag("Total") },
        "freediskspace" => Kind::Disk { drive: o("Drive").unwrap_or("C:".into()).trim_end_matches('\\').to_string(), total: flag("Total") },
        "netin" => Kind::NetIn { speed: num("NetInSpeed").unwrap_or(0.0) },
        "netout" => Kind::NetOut { speed: num("NetOutSpeed").unwrap_or(0.0) },
        "nettotal" => Kind::NetTotal { speed: num("NetTotalSpeed").unwrap_or(0.0) },
        "time" => Kind::Time { format: o("Format") },
        "uptime" => Kind::Uptime { format: o("Format").unwrap_or("%4!i!d %3!i!:%2!02i!".into()) },
        "calc" => {
            let f = o("Formula").unwrap_or_default();
            match calc::parse(&f) {
                Ok(e) => Kind::Calc(Some(e)),
                Err(err) => { warn.push(format!("[{name}] formula \"{f}\": {err}")); Kind::Calc(None) }
            }
        }
        "string" => Kind::Str(o("String").unwrap_or_default()),
        "loop" => Kind::Loop {
            start: num("StartValue").unwrap_or(0.0), end: num("EndValue").unwrap_or(100.0),
            inc: num("Increment").unwrap_or(1.0), count: num("LoopCount").unwrap_or(0.0) as i64, loops: 0,
        },
        "recyclemanager" => Kind::Recycle { size: o("RecycleType").is_some_and(|t| t.eq_ignore_ascii_case("size")) },
        "plugin" => match plugin.as_str() {
            "powerplugin" => match o("PowerState").unwrap_or_default().to_ascii_lowercase().as_str() {
                "percent" => Kind::Battery(0),
                "acline" => Kind::Battery(1),
                "status" | "status2" => Kind::Battery(2),
                other => { warn.push(format!("[{name}] PowerPlugin PowerState={other} not supported")); Kind::Unsupported }
            },
            "usagemonitor" if o("Alias").is_none_or(|a| a.eq_ignore_ascii_case("cpu")) => Kind::Cpu,
            // Any PlayerName works: Wisp reads whatever Windows' media controls show (Spotify, browsers, players...).
            "nowplaying" => match o("PlayerType").unwrap_or_default().to_ascii_lowercase().as_str() {
                "title" => Kind::NowPlaying(0),
                "artist" => Kind::NowPlaying(1),
                "album" => Kind::NowPlaying(2),
                "state" | "status" => Kind::NowPlaying(3),
                "progress" => Kind::NowPlaying(4),
                "position" => Kind::NowPlaying(5),
                "duration" => Kind::NowPlaying(6),
                "volume" => Kind::NowPlaying(7),
                other => { warn.push(format!("[{name}] NowPlaying PlayerType={other} is not supported")); Kind::Unsupported }
            },
            "recyclemanager" => Kind::Recycle { size: o("RecycleType").is_some_and(|t| t.eq_ignore_ascii_case("size")) },
            "sysinfo" => match o("SysInfoType").unwrap_or_default().to_ascii_uppercase().as_str() {
                "COMPUTER_NAME" => Kind::Fixed(std::env::var("COMPUTERNAME").unwrap_or_default()),
                "USER_NAME" => Kind::Fixed(std::env::var("USERNAME").unwrap_or_default()),
                other => { warn.push(format!("[{name}] SysInfo {other} not supported")); Kind::Unsupported }
            },
            p => { warn.push(format!("[{name}] plugin \"{p}\" is not supported (shows empty)")); Kind::Unsupported }
        },
        other => { warn.push(format!("[{name}] Measure={other} is not supported (shows empty)")); Kind::Unsupported }
    };
    let mut m = Measure::new(name, kind);
    m.div = num("UpdateDivider").map(|v| v.max(1.0) as u32).unwrap_or(1);
    if num("UpdateDivider").is_some_and(|v| v < 0.0) { m.div = u32::MAX; }
    m.invert = flag("InvertMeasure");
    m.disabled = flag("Disabled");
    if matches!(m.kind, Kind::Calc(_) | Kind::Loop { .. }) {
        m.max = if matches!(m.kind, Kind::Loop { .. }) { num("EndValue").unwrap_or(100.0) } else { 1.0 };
        m.min = if matches!(m.kind, Kind::Loop { .. }) { num("StartValue").unwrap_or(0.0) } else { 0.0 };
    }
    if let Some(v) = num("MinValue") { m.min = v; }
    if let Some(v) = num("MaxValue") { m.max = v; m.max_set = true; }
    if flag("RegExpSubstitute") {
        warn.push(format!("[{name}] RegExpSubstitute is not supported"));
    } else if let Some(s) = o("Substitute") {
        m.subst = substitute(&s);
    }
    if sec.keys().any(|(k, _)| k.starts_with("ifcondition") || k.starts_with("ifabove") || k.starts_with("ifbelow") || k.starts_with("ifequal") || k.starts_with("ifmatch")) {
        warn.push(format!("[{name}] If… actions are not supported yet"));
    }
    Some(m)
}

// --------------------------------------------------------------- meters

struct Layout { ax: f32, ay: f32, right: f32, bottom: f32 }

/// X/Y: number, formula, or relative ("10r" from previous X, "10R" from previous right edge).
fn pos(v: Option<String>, prev_anchor: f32, prev_edge: f32, e: &Engine) -> f32 {
    let Some(v) = v else { return 0.0 };
    let v = v.trim();
    let (body, base) = if let Some(b) = v.strip_suffix('r') { (b, prev_anchor) } else if let Some(b) = v.strip_suffix('R') { (b, prev_edge) } else { (v, 0.0) };
    let n = if body.trim().is_empty() { 0.0 } else { calc::eval_str(body, &|n: &str| e.value_of(n)).unwrap_or(0.0) as f32 };
    base + n
}

fn resolve_image(name: &str, o: &Opts, e: &Engine, cur: &Path) -> PathBuf {
    let mut p = PathBuf::from(name.trim());
    if p.extension().is_none() { p.set_extension("png"); }
    if p.is_absolute() { return p; }
    match o.str("ImagePath", e) { Some(ip) => PathBuf::from(ip).join(p), None => cur.join(p) }
}

/// Parse one Shape meter definition into items (relative to the meter's X/Y).
fn shape(def: &str, x: f32, y: f32, e: &Engine, warn: &mut Vec<String>, name: &str) -> (Vec<Item>, R) {
    let mut parts = def.split('|');
    let head = parts.next().unwrap_or("").trim();
    let (kind, args) = match head.find(char::is_whitespace) { Some(i) => (&head[..i], &head[i..]), None => (head, "") };
    let nums: Vec<f32> = args.split(',').map(|a| calc::eval_str(a, &|n: &str| e.value_of(n)).unwrap_or(0.0) as f32).collect();
    let n = |i: usize| nums.get(i).copied().unwrap_or(0.0);
    let (mut fill, mut stroke, mut sw) = (Some(Color::WHITE), Color::BLACK, 1.0f32);
    for m in parts {
        let m = m.trim();
        let lower = m.to_ascii_lowercase();
        if let Some(c) = lower.strip_prefix("fill color") { fill = color(&m[m.len() - c.len()..]); }
        else if let Some(c) = lower.strip_prefix("stroke color") { if let Some(c) = color(&m[m.len() - c.len()..]) { stroke = c; } }
        else if let Some(w) = lower.strip_prefix("strokewidth") { sw = w.trim().parse().unwrap_or(1.0); }
    }
    let st = (sw > 0.0 && stroke.a > 0.0).then_some((stroke, sw));
    let fill = fill.filter(|c| c.a > 0.0);
    match kind.to_ascii_lowercase().as_str() {
        "rectangle" => {
            let r = R::new(x + n(0), y + n(1), n(2), n(3));
            (vec![Item::Rect { r, color: fill.unwrap_or(Color::CLEAR), radius: n(4), stroke: st }], r)
        }
        "ellipse" => {
            let (rx, ry) = (n(2), if nums.len() > 3 { n(3) } else { n(2) });
            (vec![Item::Ellipse { cx: x + n(0), cy: y + n(1), rx, ry, fill, stroke: st }], R::new(x + n(0) - rx, y + n(1) - ry, rx * 2.0, ry * 2.0))
        }
        "line" => (vec![Item::Line { x1: x + n(0), y1: y + n(1), x2: x + n(2), y2: y + n(3), color: stroke, width: sw }],
                   R::new(x + n(0).min(n(2)), y + n(1).min(n(3)), (n(2) - n(0)).abs(), (n(3) - n(1)).abs())),
        other => { warn.push(format!("[{name}] Shape {other} is not supported")); (vec![], R::default()) }
    }
}

/// Load one Rainmeter skin. `rel` is relative to the Skins root, e.g. "illustro\System\System.ini".
pub fn load(rel: &str, ctx: &LoadCtx) -> Result<(Def, Vec<String>), String> {
    let path = ctx.root.join(rel);
    let dir = path.parent().unwrap_or(ctx.root).to_path_buf();
    let config = config_of(rel);
    let root_cfg = config.split(['\\', '/']).next().unwrap_or("").to_string();
    let mut warn = Vec::new();

    // Built-in variables.
    let mut ini = Ini::default();
    let slash = |p: &Path| format!("{}\\", p.display());
    let b = &mut ini.vars;
    b.insert("@".into(), slash(&ctx.root.join(&root_cfg).join("@Resources")));
    b.insert("currentpath".into(), slash(&dir));
    b.insert("currentfile".into(), path.file_name().unwrap_or_default().to_string_lossy().to_string());
    b.insert("currentconfig".into(), config.clone());
    b.insert("rootconfig".into(), root_cfg.clone());
    b.insert("rootconfigpath".into(), slash(&ctx.root.join(&root_cfg)));
    b.insert("skinspath".into(), slash(ctx.root));
    b.insert("settingspath".into(), slash(&settings_dir()));
    b.insert("programpath".into(), "C:\\Program Files\\Rainmeter\\".into());
    b.insert("crlf".into(), "\n".into());
    for (k, v) in [("screenareawidth", ctx.screen.0), ("screenareaheight", ctx.screen.1), ("screenareax", 0.0), ("screenareay", 0.0),
                   ("workareax", ctx.work.0), ("workareay", ctx.work.1), ("workareawidth", ctx.work.2), ("workareaheight", ctx.work.3),
                   ("vscreenareawidth", ctx.screen.0), ("vscreenareaheight", ctx.screen.1), ("vscreenareax", 0.0), ("vscreenareay", 0.0)] {
        b.insert(k.into(), format!("{}", v.round()));
    }
    ini.load(&path, 0)?;

    let rs = ini.section("Rainmeter").cloned().unwrap_or_default();
    let ropt = |k: &str| rs.get(k).map(|v| ini.subst(v));
    let update = ropt("Update").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(1000.0);
    let update_every = if update < 0.0 { 0 } else { ((update / 1000.0).round() as u32).max(1) };

    // Measures, in file order.
    let mut measures = Vec::new();
    for s in &ini.sections {
        if s.get("Measure").is_some() {
            if let Some(m) = build_measure(&ini, s, &mut warn) { measures.push(m); }
        }
    }
    let mut needs = Needs::default();
    for m in &measures {
        match &m.kind {
            Kind::NetIn { .. } | Kind::NetOut { .. } | Kind::NetTotal { .. } => needs.net = true,
            Kind::Battery(_) => needs.battery = true,
            Kind::Recycle { .. } => needs.recycle = true,
            Kind::NowPlaying(k) => { needs.media = true; if *k == 7 { needs.volume = true; } }
            Kind::Disk { drive, .. } => if !needs.drives.contains(drive) { needs.drives.push(drive.clone()) },
            _ => {}
        }
    }
    let mut e = Engine::new(measures, update_every);
    e.update(ctx.vars);

    // Meters.
    let mut items: Vec<Item> = Vec::new();
    let mut hits: Vec<Hit> = Vec::new();
    let mut lay = Layout { ax: 0.0, ay: 0.0, right: 0.0, bottom: 0.0 };
    let (mut max_r, mut max_b) = (0.0f32, 0.0f32);
    let sections: Vec<Section> = ini.sections.clone();
    for sec in &sections {
        let Some(mtype) = sec.get("Meter").map(|v| ini.subst(v).to_ascii_lowercase()) else { continue };
        let o = Opts::new(&ini, sec);
        let name = sec.name.clone();
        let x = pos(o.str("X", &e), lay.ax, lay.right, &e);
        let y = pos(o.str("Y", &e), lay.ay, lay.bottom, &e);
        let w_opt = o.num("W", &e).map(|v| v as f32);
        let h_opt = o.num("H", &e).map(|v| v as f32);
        let hidden = o.flag("Hidden", &e);
        let measure_names: Vec<String> = std::iter::once(o.str("MeasureName", &e))
            .chain((2..10).map(|i| o.str(&format!("MeasureName{i}"), &e)))
            .map_while(|n| n).collect();
        let first_measure = measure_names.first().cloned().unwrap_or_default();
        let val = |n: &str, auto: bool| Val { name: n.to_string(), max: None, autoscale: auto };
        let solid = o.str("SolidColor", &e).and_then(|c| color(&c)).filter(|c| c.a > 0.0);
        let mut drawn: Vec<Item> = Vec::new();
        let mut bx = R::new(x, y, w_opt.unwrap_or(0.0), h_opt.unwrap_or(0.0));

        match mtype.as_str() {
            "string" => {
                let size = o.f("FontSize", 10.0, &e) * 4.0 / 3.0;
                let sstyle = o.str("StringStyle", &e).unwrap_or_default().to_ascii_lowercase();
                let align = o.str("StringAlign", &e).unwrap_or("Left".into()).to_ascii_lowercase();
                let ha = if align.starts_with("center") { HAlign::Center } else if align.starts_with("right") { HAlign::Right } else { HAlign::Left };
                let va = if align.ends_with("center") && align.len() > 6 { VAlign::Middle } else if align.ends_with("bottom") { VAlign::Bottom } else { VAlign::Top };
                let clip = o.num("ClipString", &e).unwrap_or(0.0) as i32;
                let mut style = TextStyle {
                    font: o.str("FontFace", &e).unwrap_or("Arial".into()), size,
                    weight: if sstyle.contains("bold") { 700 } else { 400 }, italic: sstyle.contains("italic"),
                    align: ha, valign: va, wrap: false, clip: w_opt.is_some() && clip >= 1,
                };
                // ClipString wraps when the box is tall enough for more than one line.
                let line_h = (ctx.measure_text)(&style, "Ag", 0.0).1;
                let wrap = clip >= 1 && w_opt.is_some() && h_opt.is_none_or(|h| h >= line_h * 1.5);
                style.wrap = wrap;
                let measures: Vec<usize> = measure_names.iter().filter_map(|n| {
                    let i = e.find(n);
                    if i.is_none() { warn.push(format!("[{name}] MeasureName \"{n}\" not found")); }
                    i
                }).collect();
                let key = format!("__m{}", e.texts.len());
                let template = o.raw("Text").unwrap_or_else(|| if measures.is_empty() { String::new() } else { "%1".into() });
                let autoscale = o.raw("AutoScale").map(|a| {
                    let a = a.trim().to_ascii_lowercase();
                    if a.starts_with('0') || a.is_empty() { 0 } else if a.ends_with('k') { 2 } else { 1 }
                }).unwrap_or(0);
                e.texts.push(TextMeter {
                    key: key.clone(), template, measures,
                    decimals: o.num("NumOfDecimals", &e).map(|d| d.max(0.0) as usize),
                    autoscale, percentual: o.flag("Percentual", &e), scale: o.num("Scale", &e).unwrap_or(1.0),
                    case: match o.str("StringCase", &e).unwrap_or_default().to_ascii_lowercase().as_str() {
                        "upper" => Case::Upper, "lower" => Case::Lower, "proper" => Case::Proper, _ => Case::None,
                    },
                    prefix: o.raw("Prefix").unwrap_or_default(), postfix: o.raw("Postfix").unwrap_or_default(),
                });
                e.refresh_texts();
                let now = e.text(&key).unwrap_or_default();
                let (mw, mh) = (ctx.measure_text)(&style, &now, if wrap { w_opt.unwrap_or(0.0) } else { 0.0 });
                let (w, h) = (w_opt.unwrap_or(mw), h_opt.unwrap_or(mh));
                let left = match ha { HAlign::Left => x, HAlign::Center => x - w / 2.0, HAlign::Right => x - w };
                let top = match va { VAlign::Top => y, VAlign::Middle => y - h / 2.0, VAlign::Bottom => y - h };
                bx = R::new(left, top, w, h);
                // Auto-sized text can grow (e.g. a clock); give it room around its anchor.
                let draw_r = if w_opt.is_some() && h_opt.is_some() { bx } else {
                    let (rw, rl) = match (w_opt, ha) {
                        (Some(w), _) => (w, left),
                        (None, HAlign::Left) => (4000.0, x),
                        (None, HAlign::Center) => (4000.0, x - 2000.0),
                        (None, HAlign::Right) => (4000.0, x - 4000.0),
                    };
                    let (rh, rt) = match (h_opt, va) {
                        (Some(h), _) => (h, top),
                        (None, VAlign::Top) => (4000.0, y),
                        (None, VAlign::Middle) => (4000.0, y - 2000.0),
                        (None, VAlign::Bottom) => (4000.0, y - 4000.0),
                    };
                    R::new(rl, rt, rw, rh)
                };
                let effect = o.str("StringEffect", &e).unwrap_or_default().to_ascii_lowercase();
                let shadow = (effect == "shadow" || effect == "border").then(|| o.color("FontEffectColor", Color::BLACK, &e));
                drawn.push(Item::Text { r: draw_r, text: format!("{{{key}}}"), style, color: o.color("FontColor", Color::BLACK, &e), shadow });
            }
            "bar" => {
                if o.raw("BarImage").is_some() { warn.push(format!("[{name}] BarImage is drawn as a plain BarColor bar")); }
                let vertical = o.str("BarOrientation", &e).is_some_and(|v| v.eq_ignore_ascii_case("vertical"));
                drawn.push(Item::Bar { r: bx, value: val(&first_measure, false), color: o.color("BarColor", Color::rgba(0.0, 1.0, 0.0, 1.0), &e),
                    track: None, radius: 0.0, vertical, flip: o.flag("Flip", &e) });
            }
            "image" => {
                if let Some(img) = o.str("ImageName", &e).filter(|s| !s.trim().is_empty()) {
                    let p = resolve_image(&img, &o, &e, &dir);
                    match (ctx.image_size)(&p) {
                        Some((iw, ih)) => {
                            let (w, h) = match (w_opt, h_opt) {
                                (Some(w), Some(h)) => (w, h),
                                (Some(w), None) => (w, ih * w / iw.max(1.0)),
                                (None, Some(h)) => (iw * h / ih.max(1.0), h),
                                (None, None) => (iw, ih),
                            };
                            bx = R::new(x, y, w, h);
                            let src = o.str("ImageCrop", &e).map(|c| {
                                let v: Vec<f32> = c.split(',').map(|n| n.trim().parse().unwrap_or(0.0)).collect();
                                R::new(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(iw), v.get(3).copied().unwrap_or(ih))
                            });
                            let margins = o.str("ScaleMargins", &e).map(|m| {
                                let v: Vec<f32> = m.split(',').map(|n| n.trim().parse().unwrap_or(0.0)).collect();
                                [v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0), v.get(3).copied().unwrap_or(0.0)]
                            });
                            drawn.push(Item::Image { r: bx, path: p, opacity: o.f("ImageAlpha", 255.0, &e) / 255.0, src, margins });
                        }
                        None => warn.push(format!("[{name}] image not found: {}", p.display())),
                    }
                } else if !first_measure.is_empty() {
                    warn.push(format!("[{name}] images chosen by a measure are not supported yet"));
                }
            }
            "roundline" => {
                let (w, h) = (w_opt.unwrap_or(0.0), h_opt.unwrap_or(0.0));
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                let start = o.f("StartAngle", 0.0, &e);
                let sweep = o.f("RotationAngle", TAU, &e);
                let (r1, r0) = (o.f("LineLength", 20.0, &e), o.f("LineStart", 0.0, &e));
                let c = o.color("LineColor", Color::BLACK, &e);
                if o.flag("Solid", &e) {
                    drawn.push(Item::Arc { cx, cy, radius: (r1 + r0) / 2.0, thickness: (r1 - r0).abs(), start, sweep,
                        value: val(&first_measure, false), color: c, track: None, round: false });
                } else {
                    drawn.push(Item::Hand { cx, cy, r0, r1, width: o.f("LineWidth", 1.0, &e), start, sweep, value: val(&first_measure, false), color: c });
                }
            }
            "histogram" => {
                drawn.push(Item::Graph { r: bx, value: val(&first_measure, o.flag("AutoScale", &e)), line: None,
                    fill: Some(o.color("PrimaryColor", Color::rgba(0.0, 1.0, 0.0, 1.0), &e)), thickness: 1.0, flip: o.flag("Flip", &e) });
            }
            "line" => {
                let count = o.f("LineCount", 1.0, &e).max(1.0) as usize;
                for i in 0..count.min(measure_names.len().max(1)) {
                    let mn = measure_names.get(i).cloned().unwrap_or_default();
                    let ck = if i == 0 { "LineColor".to_string() } else { format!("LineColor{}", i + 1) };
                    drawn.push(Item::Graph { r: bx, value: val(&mn, o.flag("AutoScale", &e)), line: Some(o.color(&ck, Color::WHITE, &e)),
                        fill: None, thickness: o.f("LineWidth", 1.0, &e), flip: o.flag("Flip", &e) });
                }
            }
            "shape" => {
                let mut union: Option<R> = None;
                let mut defs = vec![o.str("Shape", &e)];
                defs.extend((2..32).map(|i| o.str(&format!("Shape{i}"), &e)));
                for d in defs.into_iter().flatten() {
                    let (its, r) = shape(&d, x, y, &e, &mut warn, &name);
                    drawn.extend(its);
                    union = Some(match union {
                        None => r,
                        Some(u) => {
                            let (l, t) = (u.x.min(r.x), u.y.min(r.y));
                            R::new(l, t, (u.x + u.w).max(r.x + r.w) - l, (u.y + u.h).max(r.y + r.h) - t)
                        }
                    });
                }
                if let Some(u) = union { bx = u; }
            }
            "button" => {
                if let Some(img) = o.str("ButtonImage", &e) {
                    let p = resolve_image(&img, &o, &e, &dir);
                    if let Some((iw, ih)) = (ctx.image_size)(&p) {
                        let horizontal = iw > ih;
                        let (fw, fh) = if horizontal { (iw / 3.0, ih) } else { (iw, ih / 3.0) };
                        bx = R::new(x, y, fw, fh);
                        drawn.push(Item::Image { r: bx, path: p, opacity: 1.0, src: Some(R::new(0.0, 0.0, fw, fh)), margins: None });
                    }
                }
                if let Some(cmd) = o.str("ButtonCommand", &e) { hits.push(Hit { r: bx, left: Some(cmd), right: None }); }
            }
            other => warn.push(format!("[{name}] Meter={other} is not supported")),
        }

        if !hidden {
            if let Some(c) = solid {
                if mtype != "bar" { items.push(Item::Rect { r: bx, color: c, radius: 0.0, stroke: None }); }
            }
            // A Bar's SolidColor is its track.
            for mut it in drawn {
                if let (Item::Bar { track, .. }, Some(c)) = (&mut it, solid) { *track = Some(c); }
                items.push(it);
            }
            let left = o.str("LeftMouseUpAction", &e).or_else(|| o.str("LeftMouseDownAction", &e));
            let right = o.str("RightMouseUpAction", &e).or_else(|| o.str("RightMouseDownAction", &e));
            if left.is_some() || right.is_some() { hits.push(Hit { r: bx, left, right }); }
            max_r = max_r.max(bx.x + bx.w);
            max_b = max_b.max(bx.y + bx.h);
        }
        lay = Layout { ax: x, ay: y, right: bx.x + bx.w, bottom: bx.y + bx.h };
    }

    // Skin size and background.
    let mut bg_items = Vec::new();
    let bg = ropt("Background").filter(|b| !b.trim().is_empty());
    let mode = ropt("BackgroundMode").and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(if bg.is_some() { 0 } else { 1 });
    let bg_path = bg.map(|b| { let p = PathBuf::from(b.trim()); if p.is_absolute() { p } else { dir.join(p) } });
    let bg_size = bg_path.as_ref().and_then(|p| (ctx.image_size)(p));
    if mode == 0 { if let Some((iw, ih)) = bg_size { max_r = max_r.max(iw); max_b = max_b.max(ih); } }
    let width = ropt("SkinWidth").and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(max_r).max(1.0);
    let height = ropt("SkinHeight").and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(max_b).max(1.0);
    match (mode, &bg_path, bg_size) {
        (0, Some(p), Some((iw, ih))) => bg_items.push(Item::Image { r: R::new(0.0, 0.0, iw, ih), path: p.clone(), opacity: 1.0, src: None, margins: None }),
        (3 | 4, Some(p), Some(_)) => {
            let m = ropt("BackgroundMargins").map(|m| {
                let v: Vec<f32> = m.split(',').map(|n| n.trim().parse().unwrap_or(0.0)).collect();
                [v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0), v.get(2).copied().unwrap_or(0.0), v.get(3).copied().unwrap_or(0.0)]
            }).unwrap_or([0.0; 4]);
            bg_items.push(Item::Image { r: R::new(0.0, 0.0, width, height), path: p.clone(), opacity: 1.0, src: None, margins: Some(m) });
        }
        (2, _, _) => if let Some(c) = ropt("SolidColor").and_then(|c| color(&c)) {
            bg_items.push(Item::Rect { r: R::new(0.0, 0.0, width, height), color: c, radius: 0.0, stroke: None });
        },
        (_, Some(p), None) => warn.push(format!("background image not found: {}", p.display())),
        _ => {}
    }
    bg_items.extend(items);

    // Skin-wide click actions sit under the meters' own.
    let sl = ropt("LeftMouseUpAction");
    let sr = ropt("RightMouseUpAction");
    if sl.is_some() || sr.is_some() { hits.insert(0, Hit { r: R::new(0.0, 0.0, width, height), left: sl, right: sr }); }

    // Position from Rainmeter's own layout, if it has one for this config.
    let mut pos_px = None;
    let mut topmost = false;
    let mut click_through = false;
    if let Some(ls) = ctx.layout.and_then(|l| l.section(&config)) {
        let ev = |v: &str, full: f32| -> Option<f32> {
            let v = ini.subst(v);
            let v = v.trim();
            if let Some(p) = v.strip_suffix('%') { return p.trim().parse::<f32>().ok().map(|p| p / 100.0 * full); }
            calc::eval_str(v.trim_end_matches(['R', 'B']), &|_| 0.0).map(|n| n as f32)
        };
        let wx = ls.get("WindowX").and_then(|v| ev(v, ctx.screen.0));
        let wy = ls.get("WindowY").and_then(|v| ev(v, ctx.screen.1));
        if let (Some(wx), Some(wy)) = (wx, wy) { pos_px = Some(((wx * ctx.scale) as i32, (wy * ctx.scale) as i32)); }
        topmost = ls.get("AlwaysOnTop").and_then(|v| v.trim().parse::<i32>().ok()).is_some_and(|v| v >= 1);
        click_through = ls.get("ClickThrough").is_some_and(|v| v.trim() == "1");
    }

    // Redraw only when something drawn changes: meter text, or a measure bound to a bar/ring/graph.
    let mut watched = Vec::new();
    for it in &bg_items {
        let v = match it { Item::Bar { value, .. } | Item::Arc { value, .. } | Item::Hand { value, .. } | Item::Graph { value, .. } => value, _ => continue };
        if let Some(i) = e.find(&v.name) { if !watched.contains(&i) { watched.push(i); } }
    }
    e.watched = watched;
    let fast = update_every == 1;
    let has_graph = bg_items.iter().any(|i| matches!(i, Item::Graph { .. }));
    Ok((Def {
        name: config, pos: pos_px, width, height, topmost, click_through,
        items: bg_items, hits, engine: Some(e), used: Vec::new(), needs, fast: fast || has_graph,
    }, warn))
}
