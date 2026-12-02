//! Click actions in Rainmeter bang syntax: ["program" args], [url], [!Refresh], [!CommandMeasure m "OpenBin"]...
//! Also used for Wisp skins' `on_click`, where a plain path or URL works too.

use super::engine::{Engine, Kind};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, ShellExecuteW, SHERB_NOCONFIRMATION};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Run { file: String, params: String },
    OpenRecycleBin,
    EmptyRecycleBin { silent: bool },
    Reload,
    /// playpause / next / previous
    Media(String),
    /// mute / up / down
    Volume(String),
    Unsupported(String),
}

/// Split "[a][b [c]]" into top-level groups, respecting quotes and nesting.
fn groups(s: &str) -> Vec<String> {
    let s = s.trim();
    if !s.starts_with('[') { return if s.is_empty() { vec![] } else { vec![s.to_string()] }; }
    let mut out = Vec::new();
    let (mut depth, mut quote, mut cur) = (0i32, false, String::new());
    for ch in s.chars() {
        match ch {
            '"' => { quote = !quote; if depth > 0 { cur.push(ch); } }
            '[' if !quote => { if depth > 0 { cur.push(ch); } depth += 1; }
            ']' if !quote => {
                depth -= 1;
                if depth == 0 { out.push(cur.trim().to_string()); cur.clear(); } else if depth > 0 { cur.push(ch); }
            }
            _ => if depth > 0 { cur.push(ch); },
        }
    }
    out
}

/// Whitespace-separated arguments; "quoted strings" stay together (quotes removed).
fn args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quote) = (String::new(), false);
    for ch in s.chars() {
        match ch {
            '"' => quote = !quote,
            c if c.is_whitespace() && !quote => { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

pub fn parse(action: &str, engine: Option<&Engine>) -> Vec<Effect> {
    let action = match engine { Some(e) => e.section_vars(action), None => action.to_string() };
    let mut out = Vec::new();
    for g in groups(&action) {
        if let Some(bang) = g.strip_prefix('!') {
            let (name, rest) = match bang.find(char::is_whitespace) { Some(i) => (&bang[..i], bang[i..].trim()), None => (bang, "") };
            match name.to_ascii_lowercase().as_str() {
                "refresh" | "refreshapp" => out.push(Effect::Reload),
                "execute" => out.extend(parse(rest, engine)),
                "commandmeasure" => {
                    let a = args(rest);
                    let (m, cmd) = (a.first().cloned().unwrap_or_default(), a.get(1).cloned().unwrap_or_default().to_ascii_lowercase());
                    let kind = engine.and_then(|e| e.find(&m).map(|i| &e.measures[i].kind));
                    let is_bin = matches!(kind, Some(Kind::Recycle { .. }));
                    let is_player = matches!(kind, Some(Kind::NowPlaying(_)));
                    match (is_bin, is_player, cmd.as_str()) {
                        (true, _, "openbin") => out.push(Effect::OpenRecycleBin),
                        (true, _, "emptybin") => out.push(Effect::EmptyRecycleBin { silent: false }),
                        (true, _, "emptybinsilent") => out.push(Effect::EmptyRecycleBin { silent: true }),
                        (_, true, "playpause" | "play" | "pause" | "stop") => out.push(Effect::Media("playpause".into())),
                        (_, true, "next") => out.push(Effect::Media("next".into())),
                        (_, true, "previous") => out.push(Effect::Media("previous".into())),
                        _ => out.push(Effect::Unsupported(format!("!CommandMeasure {m} \"{cmd}\""))),
                    }
                }
                _ => out.push(Effect::Unsupported(format!("!{name}"))),
            }
        } else {
            let g = g.trim();
            // Wisp's own controls: media:playpause, media:next, media:previous, volume:mute, volume:up, volume:down
            let lower = g.to_ascii_lowercase();
            if let Some(c) = lower.strip_prefix("media:") { out.push(Effect::Media(c.trim().to_string())); continue; }
            if let Some(c) = lower.strip_prefix("volume:") { out.push(Effect::Volume(c.trim().to_string())); continue; }
            let (file, params) = if let Some(r) = g.strip_prefix('"') {
                match r.find('"') { Some(e) => (r[..e].to_string(), r[e + 1..].trim().to_string()), None => (r.to_string(), String::new()) }
            } else {
                (g.to_string(), String::new())
            };
            if !file.is_empty() { out.push(Effect::Run { file, params }); }
        }
    }
    out
}

/// Runs effects. Returns true if a reload was requested.
pub fn execute(effects: &[Effect], hwnd: HWND) -> bool {
    let mut reload = false;
    for e in effects {
        unsafe {
            match e {
                Effect::Run { file, params } => {
                    let p = HSTRING::from(params.as_str());
                    ShellExecuteW(None, w!("open"), &HSTRING::from(file.as_str()),
                        if params.is_empty() { PCWSTR::null() } else { PCWSTR(p.as_ptr()) }, None, SW_SHOWNORMAL);
                }
                Effect::OpenRecycleBin => {
                    ShellExecuteW(None, w!("open"), w!("explorer.exe"), w!("shell:RecycleBinFolder"), None, SW_SHOWNORMAL);
                }
                Effect::EmptyRecycleBin { silent } => {
                    // Without "silent", Windows shows its own "are you sure" dialog.
                    let _ = SHEmptyRecycleBinW(Some(hwnd), PCWSTR::null(), if *silent { SHERB_NOCONFIRMATION } else { 0 });
                }
                Effect::Reload => reload = true,
                Effect::Media(c) => crate::live::media_command(c),
                Effect::Volume(c) => crate::live::Volume::new().command(c),
                Effect::Unsupported(what) => crate::log(&format!("action not supported yet: {what}")),
            }
        }
    }
    reload
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bangs() {
        assert_eq!(parse(r#"["taskmgr.exe"]"#, None), vec![Effect::Run { file: "taskmgr.exe".into(), params: String::new() }]);
        assert_eq!(parse(r#"["C:\"]"#, None), vec![Effect::Run { file: "C:\\".into(), params: String::new() }]);
        assert_eq!(parse(r#"["C:\Tools\app.exe" -x "y z"]"#, None),
            vec![Effect::Run { file: r"C:\Tools\app.exe".into(), params: "-x \"y z\"".into() }]);
        assert_eq!(parse("[http://rainmeter.net/discover]", None), vec![Effect::Run { file: "http://rainmeter.net/discover".into(), params: String::new() }]);
        assert_eq!(parse("[!Refresh][\"notepad\"]", None),
            vec![Effect::Reload, Effect::Run { file: "notepad".into(), params: String::new() }]);
        assert_eq!(parse("notepad.exe", None), vec![Effect::Run { file: "notepad.exe".into(), params: String::new() }]);
        assert!(matches!(parse("[!SetVariable A 1]", None)[0], Effect::Unsupported(_)));
        assert_eq!(parse("media:playpause", None), vec![Effect::Media("playpause".into())]);
        assert_eq!(parse("Volume:Mute", None), vec![Effect::Volume("mute".into())]);
    }
}
