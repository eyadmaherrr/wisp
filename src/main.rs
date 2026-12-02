#![windows_subsystem = "windows"]

mod live;
mod model;
mod render;
mod rm;
mod skin;
mod stats;
mod tray;

use model::{Def, Needs};
use render::{Shared, Skin};
use serde::{Deserialize, Serialize};
use skin::{Pos, SkinFile};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, INFINITE};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{DragDetect, ReleaseCapture};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TIMER_TICK: usize = 1;
const TIMER_RELOAD: usize = 2;
/// ~25 fps repaint of visualizer bars, only while sound is playing.
const TIMER_VIZ: usize = 3;
const VIZ_MS: u32 = 40;
const CMD_RELOAD: usize = 1;
const CMD_FOLDER: usize = 2;
const CMD_QUIT: usize = 3;
const CMD_TOGGLE: usize = 4;
const CMD_AUTOSTART: usize = 5;
const CMD_SHOW: usize = 6;
const CMD_RM_FOLDER: usize = 7;
const CMD_LOG: usize = 8;
const CMD_HUB: usize = 9;
/// Wisp Hub asks for status: returns widget count | hidden << 16 | paused << 17.
const WM_STATUS: u32 = WM_APP + 3;
/// WM_COPYDATA codes sent by Wisp Hub.
const COPY_RESET_POSITION: usize = 1;
const CMD_RM_BASE: usize = 1000;
const WM_RECHECK: u32 = WM_APP + 2;
const SLOW_MS: u32 = 10_000;
const FAST_MS: u32 = 1_000;

static CORE: AtomicIsize = AtomicIsize::new(0);
static ICON: AtomicIsize = AtomicIsize::new(0);
static HIDDEN: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

pub fn core_hwnd() -> HWND { HWND(CORE.load(Ordering::Relaxed) as *mut _) }
fn app_icon() -> HICON { HICON(ICON.load(Ordering::Relaxed) as *mut _) }
thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// Menu id -> Rainmeter skin path, filled each time the menu opens.
    static RM_MENU: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

// ------------------------------------------------------------- paths / files

fn wisp_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_else(|| ".".into())).join("Wisp")
}
fn skins_dir() -> PathBuf { wisp_dir().join("skins") }

pub fn log(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(wisp_dir().join("wisp.log")) {
        let _ = writeln!(f, "{msg}");
    }
}

fn load_positions() -> BTreeMap<String, Pos> {
    std::fs::read_to_string(wisp_dir().join("positions.toml"))
        .ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
}
fn remove_position(name: &str) {
    let mut all = load_positions();
    if all.remove(name).is_some() {
        if let Ok(s) = toml::to_string(&all) { let _ = std::fs::write(wisp_dir().join("positions.toml"), s); }
    }
}
fn save_position(name: &str, p: Pos) {
    let mut all = load_positions();
    all.insert(name.to_string(), p);
    if let Ok(s) = toml::to_string(&all) {
        let _ = std::fs::write(wisp_dir().join("positions.toml"), s);
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Config {
    #[serde(default)]
    wisp: WispConfig,
    #[serde(default)]
    rainmeter: RmConfig,
    #[serde(default, skip_serializing_if = "WeatherConfig::is_empty")]
    weather: WeatherConfig,
}
/// Where the weather is for. Set from Wisp Hub > Settings.
#[derive(Serialize, Deserialize, Default)]
struct WeatherConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    latitude: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    longitude: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<String>,
    /// "c" or "f"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    units: Option<String>,
}
impl WeatherConfig {
    fn is_empty(&self) -> bool { self.latitude.is_none() && self.longitude.is_none() && self.place.is_none() && self.units.is_none() }
    fn live(&self) -> Option<live::WeatherCfg> {
        Some(live::WeatherCfg {
            lat: self.latitude?, lon: self.longitude?,
            place: self.place.clone().unwrap_or_default(),
            fahrenheit: self.units.as_deref().is_some_and(|u| u.eq_ignore_ascii_case("f")),
        })
    }
}
#[derive(Serialize, Deserialize)]
struct WispConfig {
    /// Wisp skin files (in the skins folder) that are switched off, e.g. "rings.toml".
    #[serde(default)]
    disabled: Vec<String>,
    /// Pause widgets hidden behind fullscreen windows.
    #[serde(default = "yes")]
    pause_fullscreen: bool,
}
fn yes() -> bool { true }
impl Default for WispConfig {
    fn default() -> Self { Self { disabled: Vec::new(), pause_fullscreen: true } }
}
#[derive(Serialize, Deserialize, Default)]
struct RmConfig {
    /// Override for the Rainmeter Skins folder (auto-detected when absent).
    path: Option<String>,
    /// Rainmeter skins to show, relative to the Skins folder, e.g. "illustro\\System\\System.ini".
    #[serde(default)]
    skins: Vec<String>,
}

fn load_config() -> Config {
    let Ok(s) = std::fs::read_to_string(wisp_dir().join("wisp.toml")) else { return Config::default() };
    match toml::from_str(&s) {
        Ok(c) => c,
        Err(e) => {
            log(&format!("wisp.toml: {e} (tip: write paths as 'illustro\\System\\System.ini' in single quotes)"));
            Config::default()
        }
    }
}
fn save_config(c: &Config) {
    if let Ok(s) = toml::to_string_pretty(c) { let _ = std::fs::write(wisp_dir().join("wisp.toml"), s); }
}

const DEFAULT_CLOCK: &str = include_str!("../skins/clock.toml");
const DEFAULT_RINGS: &str = include_str!("../skins/rings.toml");

fn ensure_default_skins() {
    let dir = skins_dir();
    if !dir.exists() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("clock.toml"), DEFAULT_CLOCK);
        let _ = std::fs::write(dir.join("rings.toml"), DEFAULT_RINGS);
    }
}

fn read_wisp_skins(dir: &Path, disabled: &[String]) -> Vec<Def> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            !disabled.iter().any(|d| d.eq_ignore_ascii_case(&n))
        })
        .collect();
    files.sort();
    let mut out = Vec::new();
    for p in files {
        let fname = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        let parsed = std::fs::read_to_string(&p).map_err(|e| e.to_string())
            .and_then(|s| toml::from_str::<SkinFile>(&s).map_err(|e| e.to_string()))
            .and_then(|f| f.validate().map(|_| f));
        match parsed {
            Ok(f) => out.push(f.into_def(dir)),
            Err(e) => log(&format!("{fname}: {e}")),
        }
    }
    out
}

// ------------------------------------------------------------------ pausing

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The monitor covered edge-to-edge by the foreground window (a fullscreen app, game or video), if any.
/// Also reports whether Windows considers it a fullscreen/presentation session (then even "top" widgets hide).
fn covered_monitor(enabled: bool) -> (Option<isize>, bool) {
    if !enabled { return (None, false); }
    // WISP_NOPAUSE=1 keeps every widget live (for benchmarking and screenshots).
    static NOPAUSE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *NOPAUSE.get_or_init(|| std::env::var_os("WISP_NOPAUSE").is_some_and(|v| v == "1")) { return (None, false); }
    unsafe {
        let game = matches!(SHQueryUserNotificationState(), Ok(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE || s == QUNS_BUSY);
        let fg = GetForegroundWindow();
        if fg.is_invalid() { return (None, false); }
        if matches!(class_of(fg).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "WispSkin" | "WispCore") {
            return (None, false);
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() { return (None, false); }
        let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() { return (None, false); }
        let m = mi.rcMonitor;
        if r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom {
            (Some(mon.0 as isize), game)
        } else {
            (None, false)
        }
    }
}

unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    unsafe { let _ = PostMessageW(Some(core_hwnd()), WM_RECHECK, WPARAM(0), LPARAM(0)); }
}

fn on_monitor(h: HWND, m: isize) -> bool {
    unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize == m }
}

// --------------------------------------------------------------------- state

struct State {
    shared: Shared,
    skins: Vec<Skin>,
    sampler: stats::Sampler,
    core: HWND,
    needs: Needs,
    rm_root: Option<PathBuf>,
    covered: Option<isize>,
    game: bool,
    locked: bool,
    pause_fullscreen: bool,
    /// The latest sample, reused by the visualizer's fast frames.
    last: stats::Vars,
}

impl State {
    fn reload(&mut self) {
        let _ = std::fs::remove_file(wisp_dir().join("wisp.log"));
        self.skins.clear(); // drops (destroys) old windows
        let positions = load_positions();
        let cfg = load_config();
        let layout = rm::rainmeter_layout();
        self.rm_root = rm::skins_root(cfg.rainmeter.path.as_deref(), layout.as_ref());

        self.pause_fullscreen = cfg.wisp.pause_fullscreen;
        let mut defs = read_wisp_skins(&skins_dir(), &cfg.wisp.disabled);

        // One shared sample for loading; extended only if a skin needs more sources.
        let mut needs = Needs::default();
        for d in &defs { needs.merge(&d.needs); }
        let mut vars = self.sampler.sample(&needs);

        if let Some(root) = self.rm_root.clone() {
            let screen = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f32 / self.shared.scale, GetSystemMetrics(SM_CYSCREEN) as f32 / self.shared.scale) };
            let mut wa = RECT::default();
            unsafe { let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
            let s = self.shared.scale;
            let work = (wa.left as f32 / s, wa.top as f32 / s, (wa.right - wa.left) as f32 / s, (wa.bottom - wa.top) as f32 / s);
            for rel in &cfg.rainmeter.skins {
                // Make sure sources this skin needs (e.g. a D: drive) are in the shared sample.
                let shared = &self.shared;
                let mt = |st: &model::TextStyle, t: &str, mw: f32| shared.measure_text(st, t, mw);
                let is = |p: &Path| shared.image_size(p);
                let ctx = rm::LoadCtx { root: &root, screen, work, scale: s, vars: &vars, layout: layout.as_ref(), measure_text: &mt, image_size: &is };
                match rm::load(rel, &ctx) {
                    Ok((def, warns)) => {
                        let before = needs.clone();
                        needs.merge(&def.needs);
                        let grew = needs.net != before.net || needs.battery != before.battery || needs.recycle != before.recycle || needs.drives.len() != before.drives.len();
                        if grew {
                            vars = self.sampler.sample(&needs);
                            // Re-load so the first frame already has the new data.
                            let ctx = rm::LoadCtx { root: &root, screen, work, scale: s, vars: &vars, layout: layout.as_ref(), measure_text: &mt, image_size: &is };
                            match rm::load(rel, &ctx) { Ok((d, _)) => defs.push(d), Err(_) => defs.push(def) }
                        } else {
                            defs.push(def);
                        }
                        for w in warns { log(&format!("{rel}: {w}")); }
                    }
                    Err(e) => log(&format!("{rel}: {e}")),
                }
            }
        } else if !cfg.rainmeter.skins.is_empty() {
            log("Rainmeter skins are enabled in wisp.toml, but no Rainmeter Skins folder was found");
        }
        // Background sources start only if something uses them.
        live::weather_configure(cfg.weather.live(), needs.weather);
        if needs.media { live::media_ensure(); }
        if needs.weather || needs.media || needs.volume { vars = self.sampler.sample(&needs); }
        self.needs = needs;
        self.last = vars.clone();

        // Skins with no saved or Rainmeter position are stacked in columns so they don't overlap.
        let sc = self.shared.scale;
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let gap = (12.0 * sc) as i32;
        let (mut fx, mut fy, mut col_w) = (gap * 3, gap * 3, 0);
        for d in defs.into_iter() {
            let name = d.name.clone();
            let saved = positions.get(&name).map(|p| (p.x, p.y)).or(d.pos);
            let pos = saved.unwrap_or_else(|| {
                let (w, h) = ((d.width * sc) as i32, (d.height * sc) as i32);
                if fy + h > screen_h - gap * 6 && fy > gap * 3 { fx += col_w + gap; fy = gap * 3; col_w = 0; }
                let p = (fx, fy);
                fy += h + gap;
                col_w = col_w.max(w);
                p
            });
            match Skin::create(&self.shared, d, pos, &vars) {
                Ok(s) => self.skins.push(s),
                Err(e) => log(&format!("{name}: could not create window: {e}")),
            }
        }
        if HIDDEN.load(Ordering::Relaxed) {
            for s in &self.skins { unsafe { let _ = ShowWindow(s.hwnd, SW_HIDE); } }
        }
        self.recheck();
        self.arm_timer();
        self.update_viz();
        let n = self.skins.len();
        tray::set_tip(self.core, app_icon(), &format!("Wisp · {n} widget{}", if n == 1 { "" } else { "s" }));
        unsafe { let _ = windows::Win32::System::ProcessStatus::EmptyWorkingSet(GetCurrentProcess()); }
    }

    /// No timer at all while hidden or locked; otherwise slow unless some skin shows per-second data.
    fn arm_timer(&self) {
        unsafe {
            if HIDDEN.load(Ordering::Relaxed) || self.locked || self.skins.is_empty() {
                let _ = KillTimer(Some(self.core), TIMER_TICK);
                return;
            }
            let fast = self.skins.iter().any(|s| s.fast) || self.covered.is_some();
            SetTimer(Some(self.core), TIMER_TICK, if fast { FAST_MS } else { SLOW_MS }, None);
        }
    }

    /// Capture system audio only while a visualizer is loaded and can be seen.
    fn update_viz(&self) {
        let wanted = self.needs.visualizer && !HIDDEN.load(Ordering::Relaxed) && !self.locked;
        live::viz_ensure(wanted);
        if !wanted { unsafe { let _ = KillTimer(Some(self.core), TIMER_VIZ); } }
    }

    fn viz_frame(&mut self) {
        if !live::VIZ_ACTIVE.load(Ordering::Relaxed) || HIDDEN.load(Ordering::Relaxed) || self.locked {
            // Silence: one last frame to settle the bars, then stop the fast timer.
            unsafe { let _ = KillTimer(Some(self.core), TIMER_VIZ); }
        }
        let paused: Vec<bool> = self.skins.iter().map(|s| self.skin_paused(s)).collect();
        for (s, p) in self.skins.iter_mut().zip(paused) { if !p { s.tick_viz(&self.last); } }
    }

    fn skin_paused(&self, s: &Skin) -> bool {
        match self.covered {
            Some(m) => on_monitor(s.hwnd, m) && (!s.topmost || self.game),
            None => false,
        }
    }

    /// Re-evaluate fullscreen state (foreground changed, or periodic check).
    fn recheck(&mut self) {
        let (covered, game) = covered_monitor(self.pause_fullscreen);
        if covered == self.covered && game == self.game { return; }
        let was: Vec<bool> = self.skins.iter().map(|s| self.skin_paused(s)).collect();
        self.covered = covered;
        self.game = game;
        let g = self.sampler.sample(&self.needs);
        for (i, s) in self.skins.iter_mut().enumerate() {
            let paused = match self.covered {
                Some(m) => on_monitor(s.hwnd, m) && (!s.topmost || self.game),
                None => false,
            };
            // "Top" widgets get out of the way of games and presentations.
            if s.topmost && !HIDDEN.load(Ordering::Relaxed) {
                unsafe { let _ = ShowWindow(s.hwnd, if paused { SW_HIDE } else { SW_SHOWNOACTIVATE }); }
            }
            if was[i] && !paused { s.refresh(&g); }
        }
        self.arm_timer();
    }

    fn set_hidden(&mut self, hidden: bool) {
        HIDDEN.store(hidden, Ordering::Relaxed);
        if !hidden {
            let v = self.sampler.sample(&self.needs);
            for s in &mut self.skins { s.refresh(&v); }
        }
        for s in &self.skins {
            unsafe { let _ = ShowWindow(s.hwnd, if hidden { SW_HIDE } else { SW_SHOWNOACTIVATE }); }
        }
        self.recheck();
        self.arm_timer();
        self.update_viz();
    }

    fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
        if !locked {
            let v = self.sampler.sample(&self.needs);
            for s in &mut self.skins { s.refresh(&v); }
        }
        self.arm_timer();
        self.update_viz();
    }

    fn tick(&mut self) {
        if self.skins.is_empty() || HIDDEN.load(Ordering::Relaxed) || self.locked { return; }
        if self.covered.is_some() { self.recheck(); }
        let active: Vec<bool> = self.skins.iter().map(|s| !self.skin_paused(s)).collect();
        if !active.iter().any(|a| *a) { return; } // everything is behind a fullscreen app: sample nothing
        let v = self.sampler.sample(&self.needs);
        for (s, a) in self.skins.iter_mut().zip(active) { if a { s.tick(&v); } }
        self.last = v;
    }
}

fn with_state(f: impl FnOnce(&mut State)) {
    STATE.with(|s| if let Ok(mut b) = s.try_borrow_mut() { if let Some(st) = b.as_mut() { f(st); } });
}

// ---------------------------------------------------------------------- menu

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

/// One menu for both the tray icon and right-clicking a widget.
fn show_menu(owner: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let hidden = HIDDEN.load(Ordering::Relaxed);
        let auto = tray::autostart_enabled();
        let _ = AppendMenuW(menu, MF_STRING, CMD_HUB, w!("Open Wisp Hub"));
        let _ = SetMenuDefaultItem(menu, CMD_HUB as u32, 0);
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_TOGGLE, if hidden { w!("Show widgets") } else { w!("Hide widgets") });
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        // Rainmeter skins: one submenu per suite, a tick on the ones shown.
        let cfg = load_config();
        let layout = rm::rainmeter_layout();
        let root = rm::skins_root(cfg.rainmeter.path.as_deref(), layout.as_ref());
        let mut ids = Vec::new();
        let mut keep = Vec::new(); // keep label buffers alive until TrackPopupMenu returns
        if let Ok(rmenu) = CreatePopupMenu() {
            match &root {
                Some(root) => {
                    let all = rm::list_skins(root);
                    let mut suites: Vec<String> = all.iter().filter_map(|r| r.split(['\\', '/']).next().map(String::from)).collect();
                    suites.dedup();
                    for suite in suites {
                        let Ok(sm) = CreatePopupMenu() else { continue };
                        for rel in all.iter().filter(|r| r.split(['\\', '/']).next() == Some(suite.as_str())) {
                            let id = CMD_RM_BASE + ids.len();
                            ids.push(rel.clone());
                            let label = rel[suite.len()..].trim_start_matches(['\\', '/']).trim_end_matches(".ini").replace('\\', " › ");
                            let on = cfg.rainmeter.skins.iter().any(|s| s.eq_ignore_ascii_case(rel));
                            let l = wide(&label);
                            let _ = AppendMenuW(sm, MF_STRING | if on { MF_CHECKED } else { MF_UNCHECKED }, id, PCWSTR(l.as_ptr()));
                            keep.push(l);
                        }
                        let l = wide(&suite);
                        let _ = AppendMenuW(rmenu, MF_POPUP, sm.0 as usize, PCWSTR(l.as_ptr()));
                        keep.push(l);
                    }
                    let _ = AppendMenuW(rmenu, MF_SEPARATOR, 0, PCWSTR::null());
                    let _ = AppendMenuW(rmenu, MF_STRING, CMD_RM_FOLDER, w!("Open Rainmeter skins folder"));
                }
                None => { let _ = AppendMenuW(rmenu, MF_STRING | MF_GRAYED, 0, w!("No Rainmeter skins folder found")); }
            }
            let _ = AppendMenuW(menu, MF_POPUP, rmenu.0 as usize, w!("Rainmeter skins"));
        }
        RM_MENU.with(|m| *m.borrow_mut() = ids);

        let _ = AppendMenuW(menu, MF_STRING, CMD_RELOAD, w!("Reload skins"));
        let _ = AppendMenuW(menu, MF_STRING, CMD_FOLDER, w!("Open Wisp skins folder"));
        let has_log = wisp_dir().join("wisp.log").exists();
        let _ = AppendMenuW(menu, MF_STRING | if has_log { MF_ENABLED } else { MF_GRAYED }, CMD_LOG, w!("Show skin problems"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING | if auto { MF_CHECKED } else { MF_UNCHECKED }, CMD_AUTOSTART, w!("Start with Windows"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_QUIT, w!("Quit Wisp"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, owner, None);
        let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu); // also destroys submenus
        drop(keep);
        if cmd.0 > 0 {
            let _ = PostMessageW(Some(core_hwnd()), WM_COMMAND, WPARAM(cmd.0 as usize), LPARAM(0));
        }
    }
}

/// Turn a Rainmeter skin on or off. Like Rainmeter, one variant per config folder at a time.
fn toggle_rm_skin(rel: &str) {
    let mut cfg = load_config();
    let list = &mut cfg.rainmeter.skins;
    if let Some(i) = list.iter().position(|s| s.eq_ignore_ascii_case(rel)) {
        list.remove(i);
    } else {
        let folder = rm::config_of(rel).to_ascii_lowercase();
        list.retain(|s| rm::config_of(s).to_ascii_lowercase() != folder);
        list.push(rel.to_string());
    }
    save_config(&cfg);
}

/// Wisp Hub lives next to wisp.exe (installed or in dist\).
fn open_hub() {
    let hub = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("WispHub.exe")));
    match hub {
        Some(h) if h.exists() => open_path(&h),
        _ => unsafe {
            let _ = MessageBoxW(None, w!("Wisp Hub isn't next to wisp.exe. Install Wisp with WispSetup.exe to get it."), w!("Wisp"), MB_OK | MB_ICONINFORMATION);
        },
    }
}

fn open_path(p: &Path) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(p.as_os_str()), None, None, SW_SHOWNORMAL); }
}

// ------------------------------------------------------------- window procs

unsafe extern "system" fn core_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            let id = wp.0;
            if id == TIMER_RELOAD { unsafe { let _ = KillTimer(Some(hwnd), TIMER_RELOAD); } }
            with_state(|st| match id {
                TIMER_TICK => st.tick(),
                TIMER_RELOAD => st.reload(),
                TIMER_VIZ => st.viz_frame(),
                _ => {}
            });
            LRESULT(0)
        }
        WM_RECHECK => { with_state(|st| st.recheck()); LRESULT(0) }
        live::WM_VIZ_ACTIVE => {
            if !HIDDEN.load(Ordering::Relaxed) { unsafe { SetTimer(Some(hwnd), TIMER_VIZ, VIZ_MS, None); } }
            LRESULT(0)
        }
        WM_STATUS => {
            let mut v = 0isize;
            STATE.with(|s| if let Ok(b) = s.try_borrow() {
                if let Some(st) = b.as_ref() {
                    v = (st.skins.len() as isize & 0xFFFF)
                        | ((HIDDEN.load(Ordering::Relaxed) as isize) << 16)
                        | (((st.covered.is_some() || st.locked) as isize) << 17);
                }
            });
            LRESULT(v)
        }
        WM_COPYDATA => {
            let cds = lp.0 as *const COPYDATASTRUCT;
            if cds.is_null() { return LRESULT(0); }
            let (code, data) = unsafe {
                let c = &*cds;
                let n = c.cbData as usize / 2;
                let text = if c.lpData.is_null() || n == 0 { String::new() } else {
                    String::from_utf16_lossy(std::slice::from_raw_parts(c.lpData as *const u16, n))
                };
                (c.dwData, text.trim_end_matches('\0').to_string())
            };
            if code == COPY_RESET_POSITION {
                remove_position(&data);
                unsafe { SetTimer(Some(hwnd), TIMER_RELOAD, 10, None); }
                return LRESULT(1);
            }
            LRESULT(0)
        }
        WM_WTSSESSION_CHANGE => {
            // 7 = locked, 8 = unlocked: no sampling or drawing while nobody can see the desktop.
            match wp.0 { 7 => with_state(|st| st.set_locked(true)), 8 => with_state(|st| st.set_locked(false)), _ => {} }
            LRESULT(0)
        }
        tray::WM_TRAY => {
            match lp.0 as u32 {
                WM_LBUTTONUP => open_hub(),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wp.0 & 0xFFFF;
            match id {
                CMD_RELOAD => { unsafe { SetTimer(Some(hwnd), TIMER_RELOAD, 10, None); } }
                CMD_FOLDER => open_path(&skins_dir()),
                CMD_LOG => open_path(&wisp_dir().join("wisp.log")),
                CMD_RM_FOLDER => {
                    let cfg = load_config();
                    if let Some(r) = rm::skins_root(cfg.rainmeter.path.as_deref(), rm::rainmeter_layout().as_ref()) { open_path(&r); }
                }
                CMD_TOGGLE => with_state(|st| st.set_hidden(!HIDDEN.load(Ordering::Relaxed))),
                CMD_HUB => open_hub(),
                CMD_SHOW => with_state(|st| st.set_hidden(false)),
                CMD_AUTOSTART => {
                    if let Err(e) = tray::set_autostart(!tray::autostart_enabled()) { log(&format!("Start with Windows: {e}")); }
                }
                CMD_QUIT => unsafe { PostQuitMessage(0); },
                n if n >= CMD_RM_BASE => {
                    if let Some(rel) = RM_MENU.with(|m| m.borrow().get(n - CMD_RM_BASE).cloned()) {
                        toggle_rm_skin(&rel);
                        unsafe { SetTimer(Some(hwnd), TIMER_RELOAD, 10, None); }
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        // Explorer restarted (crash or update): the tray icon is gone, add it back.
        m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            tray::add(hwnd, app_icon(), "Wisp");
            with_state(|st| st.reload());
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// Client point (DIPs) of a mouse message.
fn client_dip(hwnd: HWND, lp: LPARAM, screen: bool) -> (f32, f32, f32) {
    let mut p = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
    if screen { unsafe { let _ = ScreenToClient(hwnd, &mut p); } }
    let scale = STATE.with(|s| s.try_borrow().ok().and_then(|b| b.as_ref().map(|st| st.shared.scale))).unwrap_or(1.0);
    (p.x as f32 / scale, p.y as f32 / scale, scale)
}

/// Effects for the click action under a point (computed while state is borrowed, run afterwards).
fn action_at(hwnd: HWND, x: f32, y: f32, right: bool) -> Option<Vec<rm::actions::Effect>> {
    STATE.with(|s| {
        let b = s.try_borrow().ok()?;
        let st = b.as_ref()?;
        let sk = st.skins.iter().find(|k| k.hwnd == hwnd)?;
        let h = sk.hit_at(x, y)?;
        let a = if right { h.right.as_ref()? } else { h.left.as_ref()? };
        Some(rm::actions::parse(a, sk.engine.as_ref()))
    })
}

fn run_effects(hwnd: HWND, fx: Vec<rm::actions::Effect>) {
    if rm::actions::execute(&fx, hwnd) {
        unsafe { let _ = PostMessageW(Some(core_hwnd()), WM_COMMAND, WPARAM(CMD_RELOAD), LPARAM(0)); }
    }
}

unsafe extern "system" fn skin_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Clickable regions are "client"; everywhere else drags the widget.
        WM_NCHITTEST => {
            let (x, y, _) = client_dip(hwnd, lp, true);
            let over = STATE.with(|s| s.try_borrow().ok().and_then(|b| b.as_ref().map(|st| {
                st.skins.iter().find(|k| k.hwnd == hwnd).is_some_and(|k| k.hit_at(x, y).is_some())
            }))).unwrap_or(false);
            LRESULT(if over { HTCLIENT as isize } else { HTCAPTION as isize })
        }
        WM_LBUTTONDOWN => {
            let (x, y, _) = client_dip(hwnd, lp, false);
            let mut sp = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 };
            unsafe { let _ = ClientToScreen(hwnd, &mut sp); }
            // Dragging a clickable meter still moves the widget, like Rainmeter.
            if unsafe { DragDetect(hwnd, sp) }.as_bool() {
                unsafe {
                    let _ = ReleaseCapture();
                    SendMessageW(hwnd, WM_SYSCOMMAND, Some(WPARAM(0xF012)), Some(LPARAM(0)));
                }
            } else if let Some(fx) = action_at(hwnd, x, y, false) {
                run_effects(hwnd, fx);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (x, y, _) = client_dip(hwnd, lp, false);
            match action_at(hwnd, x, y, true) { Some(fx) => run_effects(hwnd, fx), None => show_menu(hwnd) }
            LRESULT(0)
        }
        WM_NCRBUTTONUP => { show_menu(hwnd); LRESULT(0) }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_EXITSIZEMOVE => {
            // Remember where the user dropped it (only runs on drag end, never idle).
            let mut found: Option<(String, Pos)> = None;
            STATE.with(|s| if let Ok(b) = s.try_borrow() {
                if let Some(st) = b.as_ref() {
                    if let Some(sk) = st.skins.iter().find(|k| k.hwnd == hwnd) {
                        let mut r = RECT::default();
                        if unsafe { GetWindowRect(hwnd, &mut r) }.is_ok() {
                            found = Some((sk.name.clone(), Pos { x: r.left, y: r.top }));
                        }
                    }
                }
            });
            if let Some((n, p)) = found { save_position(&n, p); }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

fn main() -> Result<()> {
    unsafe {
        // `wisp.exe --autostart on|off` sets "Start with Windows" and exits (for scripts/installers).
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("--autostart") {
            let on = args.get(1).map(String::as_str) == Some("on");
            return tray::set_autostart(on);
        }

        // One copy only. A second launch just shows the running copy's widgets.
        let _instance = CreateMutexW(None, true, w!("Local\\Wisp.SingleInstance"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(w!("WispCore"), PCWSTR::null()) {
                let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(CMD_SHOW), LPARAM(0));
            }
            return Ok(());
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        ensure_default_skins();
        let hinst = GetModuleHandleW(None)?;

        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(skin_proc), hInstance: hinst.into(), lpszClassName: w!("WispSkin"),
            hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default()
        });
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(core_proc), hInstance: hinst.into(), lpszClassName: w!("WispCore"), ..Default::default()
        });
        // Hidden top-level window (not message-only) so it receives the TaskbarCreated broadcast.
        let core = CreateWindowExW(WS_EX_TOOLWINDOW, w!("WispCore"), w!("Wisp"), WS_POPUP,
            0, 0, 0, 0, None, None, Some(hinst.into()), None)?;
        CORE.store(core.0 as isize, Ordering::Relaxed);
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let icon = tray::make_icon();
        ICON.store(icon.0 as isize, Ordering::Relaxed);
        tray::add(core, icon, "Wisp");

        // Event-driven pause triggers: foreground changes and session lock/unlock.
        let _hook = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_foreground), 0, 0, WINEVENT_OUTOFCONTEXT);
        let _ = WTSRegisterSessionNotification(core, NOTIFY_FOR_THIS_SESSION);

        let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let scale = GetDpiForSystem() as f32 / 96.0;
        let mut st = State {
            shared: Shared { d2d, dw, wic, scale }, skins: Vec::new(), sampler: stats::Sampler::new(), core,
            needs: Needs::default(), rm_root: None, covered: None, game: false, locked: false, pause_fullscreen: true, last: stats::Vars::default(),
        };
        st.reload();
        let rm_root = st.rm_root.clone();
        STATE.with(|s| *s.borrow_mut() = Some(st));

        // Zero-CPU hot reload: the kernel signals these handles when skin files change.
        let mut handles = Vec::new();
        let filter = FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE;
        if let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(skins_dir().as_os_str()), false, filter) { handles.push(h); }
        if let Some(r) = rm_root {
            if let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(r.as_os_str()), true, filter | FILE_NOTIFY_CHANGE_DIR_NAME) { handles.push(h); }
        }
        let raw: Vec<HANDLE> = handles.iter().map(|h| HANDLE(h.0)).collect();

        'outer: loop {
            let r = MsgWaitForMultipleObjects(Some(&raw), false, INFINITE, QS_ALLINPUT);
            let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            if i < handles.len() {
                let _ = FindNextChangeNotification(handles[i]);
                SetTimer(Some(core), TIMER_RELOAD, 300, None); // debounce editor save bursts
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { break 'outer; }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        STATE.with(|s| *s.borrow_mut() = None);
        tray::remove(core);
        let _ = DestroyIcon(icon);
    }
    Ok(())
}
