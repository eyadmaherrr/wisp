//! Wisp's own skin format (TOML). See SKIN-FORMAT.md.

use crate::model::*;
use crate::stats::Vars;
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::Path;

fn d_bg() -> String { "#00000000".into() }
fn d_layer() -> String { "desktop".into() }
fn d_white() -> String { "#FFFFFF".into() }
fn d_track() -> String { "#FFFFFF20".into() }
fn d_font() -> String { "Segoe UI".into() }
fn d_weight() -> String { "normal".into() }
fn d_align() -> String { "left".into() }
fn d_valign() -> String { "top".into() }
fn d_size() -> f32 { 13.0 }
fn d_max() -> f32 { 100.0 }
fn d_thick() -> f32 { 6.0 }
fn d_line() -> f32 { 1.5 }
fn d_one() -> f32 { 1.0 }
fn d_80() -> i32 { 80 }
fn d_60() -> f32 { 60.0 }
fn d_len() -> f32 { 0.8 }
fn d_tail() -> f32 { 0.15 }
fn d_hand() -> f32 { 3.0 }
fn d_cal() -> f32 { 12.0 }
fn d_calc() -> String { "#FFFFFFCC".into() }
fn d_blue() -> String { "#66BFFF".into() }
fn d_dim() -> String { "#FFFFFF55".into() }
fn d_monday() -> String { "monday".into() }
fn d_bars() -> usize { 32 }
fn d_gap() -> f32 { 2.0 }

#[derive(Deserialize, Debug)]
pub struct SkinFile {
    pub skin: Meta,
    #[serde(default, rename = "widget")]
    pub widgets: Vec<Widget>,
}

#[derive(Deserialize, Debug)]
pub struct Meta {
    pub name: String,
    #[serde(default = "d_80")] pub x: i32,
    #[serde(default = "d_80")] pub y: i32,
    pub width: i32,
    pub height: i32,
    #[serde(default)] pub radius: f32,
    #[serde(default = "d_bg")] pub background: String,
    /// "desktop" (behind windows) or "top" (always on top)
    #[serde(default = "d_layer")] pub layer: String,
    #[serde(default)] pub click_through: bool,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Widget {
    Rect {
        x: f32, y: f32, w: f32, h: f32,
        #[serde(default = "d_track")] color: String,
        #[serde(default)] radius: f32,
        on_click: Option<String>,
    },
    Text {
        x: f32, y: f32,
        #[serde(default)] w: f32,
        #[serde(default)] h: f32,
        text: String,
        #[serde(default = "d_font")] font: String,
        #[serde(default = "d_size")] size: f32,
        #[serde(default = "d_weight")] weight: String,
        #[serde(default = "d_white")] color: String,
        #[serde(default = "d_align")] align: String,
        #[serde(default = "d_valign")] valign: String,
        #[serde(default)] wrap: bool,
        on_click: Option<String>,
    },
    Bar {
        x: f32, y: f32, w: f32, h: f32,
        value: String,
        #[serde(default = "d_max")] max: f32,
        #[serde(default = "d_white")] color: String,
        #[serde(default = "d_track")] track: String,
        radius: Option<f32>,
    },
    Ring {
        x: f32, y: f32, size: f32,
        value: String,
        #[serde(default = "d_max")] max: f32,
        #[serde(default = "d_thick")] thickness: f32,
        #[serde(default = "d_white")] color: String,
        #[serde(default = "d_track")] track: String,
    },
    Graph {
        x: f32, y: f32, w: f32, h: f32,
        value: String,
        /// 0 = scale to the highest value shown
        #[serde(default = "d_max")] max: f32,
        #[serde(default = "d_white")] color: String,
        fill: Option<String>,
        #[serde(default = "d_line")] thickness: f32,
    },
    Image {
        x: f32, y: f32,
        #[serde(default)] w: f32,
        #[serde(default)] h: f32,
        path: String,
        #[serde(default = "d_one")] opacity: f32,
        on_click: Option<String>,
    },
    /// An analog clock hand (or any needle) turning around the centre of a size×size box.
    Hand {
        x: f32, y: f32, size: f32,
        value: String,
        #[serde(default = "d_60")] max: f32,
        #[serde(default = "d_len")] length: f32,
        #[serde(default = "d_tail")] tail: f32,
        #[serde(default = "d_hand")] width: f32,
        #[serde(default = "d_white")] color: String,
    },
    Calendar {
        x: f32, y: f32, w: f32, h: f32,
        #[serde(default = "d_font")] font: String,
        #[serde(default = "d_cal")] size: f32,
        #[serde(default = "d_calc")] color: String,
        #[serde(default = "d_blue")] today: String,
        #[serde(default = "d_dim")] dim: String,
        #[serde(default = "d_monday")] first_day: String,
    },
    Visualizer {
        x: f32, y: f32, w: f32, h: f32,
        #[serde(default = "d_bars")] bars: usize,
        #[serde(default = "d_blue")] color: String,
        #[serde(default = "d_gap")] gap: f32,
        #[serde(default = "d_one")] radius: f32,
        #[serde(default)] mirror: bool,
    },
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Pos { pub x: i32, pub y: i32 }

pub fn parse_color(s: &str) -> Option<Color> {
    let h = s.strip_prefix('#')?;
    let v = |i: usize| -> Option<f32> {
        u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|b| b as f32 / 255.0)
    };
    match h.len() {
        6 => Some(Color::rgba(v(0)?, v(2)?, v(4)?, 1.0)),
        8 => Some(Color::rgba(v(0)?, v(2)?, v(4)?, v(6)?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every bundled skin parses and validates.
    #[test]
    fn bundled_skins() {
        for s in [include_str!("../skins/clock.toml"), include_str!("../skins/rings.toml")] {
            toml::from_str::<SkinFile>(s).unwrap().validate().unwrap();
        }
    }

    /// WISP_CHECK_DIR=<folder> checks every .toml in it (used to test the website's widget builder output).
    #[test]
    fn external_skins() {
        let Ok(dir) = std::env::var("WISP_CHECK_DIR") else { return };
        let mut n = 0;
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "toml") { continue; }
            let text = std::fs::read_to_string(&p).unwrap();
            let f: SkinFile = toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            f.validate().unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            let def = f.into_def(std::path::Path::new(&dir));
            assert!(def.width > 0.0 && !def.items.is_empty(), "{}", p.display());
            n += 1;
        }
        assert!(n > 0, "no .toml files in {dir}");
        println!("checked {n} skins");
    }
}

pub fn weight_of(s: &str) -> Option<i32> {
    match s { "light" => Some(300), "normal" => Some(400), "semibold" => Some(600), "bold" => Some(700), _ => None }
}

fn halign(s: &str) -> HAlign { match s { "center" => HAlign::Center, "right" => HAlign::Right, _ => HAlign::Left } }

impl SkinFile {
    /// Catch mistakes at load time so they show up in wisp.log, not as a blank widget.
    pub fn validate(&self) -> Result<(), String> {
        let m = &self.skin;
        if m.width < 8 || m.height < 8 || m.width > 4000 || m.height > 4000 {
            return Err("skin width/height must be between 8 and 4000".into());
        }
        if m.layer != "desktop" && m.layer != "top" {
            return Err(format!("layer must be \"desktop\" or \"top\", got \"{}\"", m.layer));
        }
        let col = |c: &str, what: &str| -> Result<(), String> {
            parse_color(c).map(|_| ()).ok_or(format!("{what}: bad color \"{c}\" (use #RRGGBB or #RRGGBBAA)"))
        };
        let var = |v: &str, what: &str| -> Result<(), String> {
            if Vars::is_numeric(v) { Ok(()) } else { Err(format!("{what}: unknown numeric variable \"{v}\"")) }
        };
        col(&m.background, "[skin] background")?;
        for (i, w) in self.widgets.iter().enumerate() {
            let n = format!("widget #{}", i + 1);
            match w {
                Widget::Rect { color, .. } => col(color, &n)?,
                Widget::Text { color, weight, .. } => {
                    col(color, &n)?;
                    if weight_of(weight).is_none() {
                        return Err(format!("{n}: weight must be light/normal/semibold/bold"));
                    }
                }
                Widget::Bar { value, color, track, .. } | Widget::Ring { value, color, track, .. } => {
                    var(value, &n)?; col(color, &n)?; col(track, &n)?;
                }
                Widget::Graph { value, color, fill, .. } => {
                    var(value, &n)?; col(color, &n)?;
                    if let Some(f) = fill { col(f, &n)?; }
                }
                Widget::Hand { value, color, .. } => { var(value, &n)?; col(color, &n)?; }
                Widget::Calendar { color, today, dim, first_day, .. } => {
                    col(color, &n)?; col(today, &n)?; col(dim, &n)?;
                    if first_day != "monday" && first_day != "sunday" { return Err(format!("{n}: first_day must be monday or sunday")); }
                }
                Widget::Visualizer { color, bars, .. } => {
                    col(color, &n)?;
                    if *bars == 0 || *bars > 128 { return Err(format!("{n}: bars must be 1 to 128")); }
                }
                Widget::Image { .. } => {}
            }
        }
        Ok(())
    }

    /// Variable names this skin reads. Used for change detection and poll-rate choice.
    fn used_vars(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut add = |n: &str| if !out.iter().any(|o| o == n) { out.push(n.to_string()); };
        for w in &self.widgets {
            match w {
                Widget::Text { text, .. } => {
                    let mut rest = text.as_str();
                    while let Some(a) = rest.find('{') {
                        match rest[a..].find('}') {
                            Some(b) => { add(&rest[a + 1..a + b]); rest = &rest[a + b + 1..]; }
                            None => break,
                        }
                    }
                }
                Widget::Bar { value, .. } | Widget::Ring { value, .. } | Widget::Graph { value, .. } | Widget::Hand { value, .. } => add(value),
                // The calendar changes when the date does.
                Widget::Calendar { .. } => add("date"),
                _ => {}
            }
        }
        out.retain(|n| Vars::known(n));
        out
    }

    pub fn into_def(self, dir: &Path) -> Def {
        let used = self.used_vars();
        let has_graph = self.widgets.iter().any(|w| matches!(w, Widget::Graph { .. }));
        let fast = has_graph || used.iter().any(|u| Vars::is_fast(u));
        let mut needs = Vars::needs_for(&used);
        needs.visualizer = self.widgets.iter().any(|w| matches!(w, Widget::Visualizer { .. }));
        let m = self.skin;
        let c = |s: &str| parse_color(s).unwrap_or(Color::rgba(1.0, 0.0, 1.0, 1.0));
        let val = |n: &str, max: f32| Val { name: n.to_string(), max: if max > 0.0 { Some(max) } else { None }, autoscale: max <= 0.0 };

        let mut items = vec![Item::Rect { r: R::new(0.0, 0.0, m.width as f32, m.height as f32), color: c(&m.background), radius: m.radius, stroke: None }];
        let mut hits = Vec::new();
        for w in self.widgets {
            match w {
                Widget::Rect { x, y, w, h, color, radius, on_click } => {
                    let r = R::new(x, y, w, h);
                    if let Some(a) = on_click { hits.push(Hit { r, left: Some(a), right: None }); }
                    items.push(Item::Rect { r, color: c(&color), radius, stroke: None });
                }
                Widget::Text { x, y, w, h, text, font, size, weight, color, align, valign, wrap, on_click } => {
                    let ww = if w > 0.0 { w } else { m.width as f32 - x };
                    let hh = if h > 0.0 { h } else { size * 1.7 };
                    let r = R::new(x, y, ww, hh);
                    if let Some(a) = on_click { hits.push(Hit { r, left: Some(a), right: None }); }
                    items.push(Item::Text {
                        r, text, color: c(&color), shadow: None,
                        style: TextStyle {
                            font, size, weight: weight_of(&weight).unwrap_or(400), italic: false,
                            align: halign(&align), valign: if valign == "middle" { VAlign::Middle } else { VAlign::Top }, wrap, clip: wrap,
                        },
                    });
                }
                Widget::Bar { x, y, w, h, value, max, color, track, radius } => items.push(Item::Bar {
                    r: R::new(x, y, w, h), value: val(&value, max), color: c(&color), track: Some(c(&track)),
                    radius: radius.unwrap_or(h / 2.0), vertical: false, flip: false,
                }),
                Widget::Ring { x, y, size, value, max, thickness, color, track } => items.push(Item::Arc {
                    cx: x + size / 2.0, cy: y + size / 2.0, radius: (size - thickness) / 2.0, thickness,
                    start: -FRAC_PI_2, sweep: TAU, value: val(&value, max), color: c(&color), track: Some(c(&track)), round: true,
                }),
                Widget::Graph { x, y, w, h, value, max, color, fill, thickness } => items.push(Item::Graph {
                    r: R::new(x, y, w, h), value: val(&value, max), line: Some(c(&color)),
                    fill: fill.as_deref().map(c), thickness, flip: false,
                }),
                Widget::Image { x, y, w, h, path, opacity, on_click } => {
                    let r = R::new(x, y, w, h);
                    if let Some(a) = on_click { hits.push(Hit { r, left: Some(a), right: None }); }
                    items.push(Item::Image { r, path: dir.join(path), opacity, src: None, margins: None });
                }
                Widget::Hand { x, y, size, value, max, length, tail, width, color } => {
                    let r = size / 2.0;
                    items.push(Item::Hand {
                        cx: x + r, cy: y + r, r0: -tail * r, r1: length * r, width,
                        start: -FRAC_PI_2, sweep: TAU, value: val(&value, max), color: c(&color),
                    });
                }
                Widget::Calendar { x, y, w, h, font, size, color, today, dim, first_day } => items.push(Item::Calendar {
                    r: R::new(x, y, w, h), font, size, color: c(&color), today: c(&today), dim: c(&dim), monday_first: first_day == "monday",
                }),
                Widget::Visualizer { x, y, w, h, bars, color, gap, radius, mirror } => items.push(Item::Visualizer {
                    r: R::new(x, y, w, h), bars, color: c(&color), gap, radius, mirror,
                }),
            }
        }
        Def {
            name: m.name, pos: Some((m.x, m.y)), width: m.width as f32, height: m.height as f32,
            topmost: m.layer == "top", click_through: m.click_through,
            items, hits, engine: None, used, needs, fast,
        }
    }
}
