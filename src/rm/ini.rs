//! Rainmeter INI reading: encodings, sections, @Include, and #Variable# substitution.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Debug)]
pub struct Section {
    pub name: String,
    keys: Vec<(String, String)>, // (lowercase key, value)
}

impl Section {
    pub fn get(&self, k: &str) -> Option<&str> {
        let k = k.to_ascii_lowercase();
        self.keys.iter().find(|(kk, _)| *kk == k).map(|(_, v)| v.as_str())
    }
    fn set(&mut self, k: String, v: String) {
        // Last definition in reading order wins (matches Rainmeter's @Include behaviour).
        match self.keys.iter_mut().find(|(kk, _)| *kk == k) {
            Some(e) => e.1 = v,
            None => self.keys.push((k, v)),
        }
    }
    pub fn keys(&self) -> impl Iterator<Item = (&str, &str)> { self.keys.iter().map(|(k, v)| (k.as_str(), v.as_str())) }
}

#[derive(Default, Debug)]
pub struct Ini {
    pub sections: Vec<Section>,
    index: HashMap<String, usize>,
    /// Variables: built-ins plus every [Variables] key (lowercase names).
    pub vars: HashMap<String, String>,
}

/// Decode a skin file: UTF-16 LE/BE with BOM, UTF-8 (with or without BOM), else Windows-1252.
pub fn read_text(path: &Path) -> Option<String> {
    let b = std::fs::read(path).ok()?;
    if b.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&u));
    }
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&u));
    }
    let b = if b.starts_with(&[0xEF, 0xBB, 0xBF]) { &b[3..] } else { &b[..] };
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.to_string()),
        Err(_) => Some(b.iter().map(|&c| c as char).collect()), // Latin-1 / 1252 approximation
    }
}

impl Ini {
    pub fn section(&self, name: &str) -> Option<&Section> {
        self.index.get(&name.to_ascii_lowercase()).map(|&i| &self.sections[i])
    }

    fn section_mut(&mut self, name: &str) -> &mut Section {
        let key = name.to_ascii_lowercase();
        let i = match self.index.get(&key) {
            Some(&i) => i,
            None => {
                self.sections.push(Section { name: name.to_string(), keys: Vec::new() });
                self.index.insert(key, self.sections.len() - 1);
                self.sections.len() - 1
            }
        };
        &mut self.sections[i]
    }

    /// Parse a file (and its @Includes) into this Ini. `builtins` must already be in `self.vars`.
    pub fn load(&mut self, path: &Path, depth: u32) -> Result<(), String> {
        if depth > 8 { return Err("@Include nested too deeply".into()); }
        let text = read_text(path).ok_or_else(|| format!("cannot read {}", path.display()))?;
        let mut current = String::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') { continue; }
            if line.starts_with('[') && line.ends_with(']') {
                current = line[1..line.len() - 1].trim().to_string();
                self.section_mut(&current);
                continue;
            }
            let Some(eq) = line.find('=') else { continue };
            if current.is_empty() { continue; }
            let key = line[..eq].trim().to_ascii_lowercase();
            let mut val = line[eq + 1..].trim().to_string();
            // Rainmeter strips one pair of surrounding quotes from option values.
            if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') && val[1..val.len() - 1].find('"').is_none() {
                val = val[1..val.len() - 1].to_string();
            }
            if key.starts_with("@include") {
                let inc = PathBuf::from(self.subst(&val));
                let inc = if inc.is_absolute() { inc } else { path.parent().unwrap_or(Path::new(".")).join(inc) };
                if let Err(e) = self.load(&inc, depth + 1) {
                    crate::log(&format!("  @Include {}: {e}", inc.display()));
                }
                // Includes may add sections; return to the section we were in.
                self.section_mut(&current);
                continue;
            }
            if current.eq_ignore_ascii_case("Variables") {
                self.vars.insert(key.clone(), val.clone());
            }
            self.section_mut(&current).set(key, val);
        }
        Ok(())
    }

    /// Replace #Variable# references (nested, case-insensitive). #*Name*# escapes to a literal #Name#.
    pub fn subst(&self, s: &str) -> String {
        if !s.contains('#') { return s.to_string(); }
        let mut cur = s.to_string();
        for _ in 0..8 {
            let mut out = String::with_capacity(cur.len());
            let mut rest = cur.as_str();
            let mut changed = false;
            while let Some(a) = rest.find('#') {
                out.push_str(&rest[..a]);
                let after = &rest[a + 1..];
                match after.find('#') {
                    Some(b) => {
                        let name = &after[..b];
                        let valid = !name.is_empty() && !name.contains(char::is_whitespace);
                        if valid && name.starts_with('*') && name.ends_with('*') && name.len() > 2 {
                            out.push_str(&format!("\u{1}{}\u{1}", &name[1..name.len() - 1]));
                            rest = &after[b + 1..];
                        } else if let Some(v) = valid.then(|| self.vars.get(&name.to_ascii_lowercase())).flatten() {
                            out.push_str(v);
                            rest = &after[b + 1..];
                            changed = true;
                        } else {
                            out.push('#');
                            rest = after;
                        }
                    }
                    None => { out.push('#'); rest = after; }
                }
            }
            out.push_str(rest);
            cur = out;
            if !changed { break; }
        }
        cur.replace('\u{1}', "#")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variables() {
        let mut ini = Ini::default();
        ini.vars.insert("@".into(), r"C:\Skins\x\@Resources\".into());
        ini.vars.insert("a".into(), "1".into());
        ini.vars.insert("b".into(), "#A#2".into());
        assert_eq!(ini.subst("#@#Background.png"), r"C:\Skins\x\@Resources\Background.png");
        assert_eq!(ini.subst("#b#-#B#"), "12-12");
        assert_eq!(ini.subst("#*a*#"), "#a#");
        assert_eq!(ini.subst("#missing#"), "#missing#");
        assert_eq!(ini.subst("50 # 3"), "50 # 3");
    }
    #[test]
    fn utf16_and_sections() {
        let dir = std::env::temp_dir().join("wisp_ini_test");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("t.ini");
        let text = "[Variables]\r\nColor=255,0,0\r\n[MeterA]\r\nMeter=String\r\n; comment\r\nText=\"Hi\"\r\nText=Second\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        for u in text.encode_utf16() { bytes.extend_from_slice(&u.to_le_bytes()); }
        std::fs::write(&p, bytes).unwrap();
        let mut ini = Ini::default();
        ini.load(&p, 0).unwrap();
        assert_eq!(ini.vars.get("color").map(String::as_str), Some("255,0,0"));
        assert_eq!(ini.section("metera").unwrap().get("TEXT"), Some("Second"));
    }
}
