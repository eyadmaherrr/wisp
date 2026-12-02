//! The drawing model every skin compiles into (Wisp TOML and Rainmeter INI alike).

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color { pub r: f32, pub g: f32, pub b: f32, pub a: f32 }

impl Color {
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const CLEAR: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self { Self { r, g, b, a } }
    /// Packed key for brush caching.
    pub fn key(&self) -> u32 {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        (q(self.r) << 24) | (q(self.g) << 16) | (q(self.b) << 8) | q(self.a)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Self { x, y, w, h } }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }
}

/// A value an item is bound to: a variable / measure name. `max: None` means
/// "use the source's own range" (Rainmeter measures), `autoscale` scales graphs to their peak.
#[derive(Clone, Debug)]
pub struct Val { pub name: String, pub max: Option<f32>, pub autoscale: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HAlign { Left, Center, Right }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VAlign { Top, Middle, Bottom }

#[derive(Clone, Debug)]
pub struct TextStyle {
    pub font: String,
    pub size: f32, // DIPs
    pub weight: i32,
    pub italic: bool,
    pub align: HAlign,
    pub valign: VAlign,
    pub wrap: bool,
    /// Clip to the text box (Rainmeter ClipString / fixed W,H).
    pub clip: bool,
}

#[derive(Clone, Debug)]
pub enum Item {
    Rect { r: R, color: Color, radius: f32, stroke: Option<(Color, f32)> },
    Ellipse { cx: f32, cy: f32, rx: f32, ry: f32, fill: Option<Color>, stroke: Option<(Color, f32)> },
    Line { x1: f32, y1: f32, x2: f32, y2: f32, color: Color, width: f32 },
    /// `text` may contain `{var}` placeholders.
    Text { r: R, text: String, style: TextStyle, color: Color, shadow: Option<Color> },
    Bar { r: R, value: Val, color: Color, track: Option<Color>, radius: f32, vertical: bool, flip: bool },
    /// Angles in radians, 0 = 3 o'clock, positive = clockwise. Draws `sweep * fraction`.
    Arc { cx: f32, cy: f32, radius: f32, thickness: f32, start: f32, sweep: f32, value: Val, color: Color, track: Option<Color>, round: bool },
    /// A clock hand: a line from radius r0 to r1 at angle start + sweep * fraction.
    Hand { cx: f32, cy: f32, r0: f32, r1: f32, width: f32, start: f32, sweep: f32, value: Val, color: Color },
    Graph { r: R, value: Val, line: Option<Color>, fill: Option<Color>, thickness: f32, flip: bool },
    /// `margins` (left, top, right, bottom in image pixels) draws a 9-slice stretched image.
    /// A path to a program, shortcut or folder draws its icon.
    Image { r: R, path: PathBuf, opacity: f32, src: Option<R>, margins: Option<[f32; 4]> },
    /// This month as a grid of days, today highlighted.
    Calendar { r: R, font: String, size: f32, color: Color, today: Color, dim: Color, monday_first: bool },
    /// Audio spectrum bars from what's playing on the PC.
    Visualizer { r: R, bars: usize, color: Color, gap: f32, radius: f32, mirror: bool },
}

/// A clickable region. Action strings use Rainmeter bang syntax (also accepted in Wisp skins).
#[derive(Clone, Debug)]
pub struct Hit { pub r: R, pub left: Option<String>, pub right: Option<String> }

/// What the global sampler must collect for the loaded skins.
#[derive(Clone, Debug, Default)]
pub struct Needs {
    pub net: bool,
    pub battery: bool,
    pub recycle: bool,
    pub drives: Vec<String>,
    pub weather: bool,
    pub media: bool,
    pub volume: bool,
    pub visualizer: bool,
}

impl Needs {
    pub fn merge(&mut self, o: &Needs) {
        self.net |= o.net;
        self.battery |= o.battery;
        self.recycle |= o.recycle;
        self.weather |= o.weather;
        self.media |= o.media;
        self.volume |= o.volume;
        self.visualizer |= o.visualizer;
        for d in &o.drives { if !self.drives.contains(d) { self.drives.push(d.clone()); } }
    }
}

/// A ready-to-create skin window.
pub struct Def {
    pub name: String,
    /// Initial position in physical screen pixels (a dragged position overrides it).
    pub pos: Option<(i32, i32)>,
    pub width: f32,
    pub height: f32,
    pub topmost: bool,
    pub click_through: bool,
    pub items: Vec<Item>,
    pub hits: Vec<Hit>,
    pub engine: Option<crate::rm::Engine>,
    /// Global variables read (Wisp skins); Rainmeter skins track change in their engine.
    pub used: Vec<String>,
    pub needs: Needs,
    /// Redraw every second regardless (graphs, Rainmeter skins with per-second measures).
    pub fast: bool,
}
