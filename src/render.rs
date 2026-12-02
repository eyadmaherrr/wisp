//! Skin windows and the Direct2D renderer for the drawing model.

use crate::model::*;
use crate::stats::Vars;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[allow(non_camel_case_types)]
type D2D_POINT_2F = windows_numerics::Vector2;
fn pt(x: f32, y: f32) -> D2D_POINT_2F { D2D_POINT_2F { x, y } }
fn rf(r: R) -> D2D_RECT_F { D2D_RECT_F { left: r.x, top: r.y, right: r.x + r.w, bottom: r.y + r.h } }

/// Paths whose picture is their Windows icon rather than an image file.
fn is_shell_icon(p: &Path) -> bool {
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "exe" | "lnk" | "dll" | "url" | "cpl" | "msc" | "appref-ms") || p.is_dir()
}

/// Days in a month and the weekday (0 = Sunday) of its 1st.
fn month_info(y: i64, m: i64) -> (i64, i64) {
    let first = crate::live::days_from_civil(y, m, 1);
    let next = if m == 12 { crate::live::days_from_civil(y + 1, 1, 1) } else { crate::live::days_from_civil(y, m + 1, 1) };
    (next - first, (first + 4).rem_euclid(7))
}

pub struct Shared {
    pub d2d: ID2D1Factory,
    pub dw: IDWriteFactory,
    pub wic: IWICImagingFactory,
    pub scale: f32,
}

fn make_format(dw: &IDWriteFactory, s: &TextStyle, align: HAlign) -> Result<IDWriteTextFormat> {
    unsafe {
        let f = dw.CreateTextFormat(&HSTRING::from(s.font.as_str()), None, DWRITE_FONT_WEIGHT(s.weight),
            if s.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL },
            DWRITE_FONT_STRETCH_NORMAL, s.size.max(1.0), w!("en-us"))?;
        f.SetTextAlignment(match align {
            HAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            HAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            HAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
        })?;
        f.SetParagraphAlignment(match s.valign {
            VAlign::Top => DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            VAlign::Middle => DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
            VAlign::Bottom => DWRITE_PARAGRAPH_ALIGNMENT_FAR,
        })?;
        f.SetWordWrapping(if s.wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
        Ok(f)
    }
}

impl Shared {
    /// Size of `text` in DIPs (wrapped at `max_w` if > 0).
    pub fn measure_text(&self, s: &TextStyle, text: &str, max_w: f32) -> (f32, f32) {
        let probe = if text.is_empty() { " " } else { text };
        let run = || -> Result<(f32, f32)> {
            unsafe {
                let mut st = s.clone();
                st.wrap = max_w > 0.0;
                st.valign = VAlign::Top;
                let f = make_format(&self.dw, &st, HAlign::Left)?;
                let t: Vec<u16> = probe.encode_utf16().collect();
                let l = self.dw.CreateTextLayout(&t, &f, if max_w > 0.0 { max_w } else { 100_000.0 }, 100_000.0)?;
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m)?;
                Ok((m.widthIncludingTrailingWhitespace.ceil(), m.height.ceil()))
            }
        };
        run().unwrap_or((s.size * text.chars().count() as f32 * 0.55, s.size * 1.35))
    }

    fn decode(&self, p: &Path) -> Result<IWICFormatConverter> {
        unsafe {
            let conv = self.wic.CreateFormatConverter()?;
            if is_shell_icon(p) {
                // Programs, shortcuts and folders: ask Windows for their icon, as large as it has.
                use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};
                let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None)?;
                let hbmp = f.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF(SIIGBF_ICONONLY.0 | SIIGBF_BIGGERSIZEOK.0))?;
                let bmp = self.wic.CreateBitmapFromHBITMAP(hbmp, HPALETTE::default(), WICBitmapUsePremultipliedAlpha);
                let _ = DeleteObject(hbmp.into());
                conv.Initialize(&bmp?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
                return Ok(conv);
            }
            let dec = self.wic.CreateDecoderFromFilename(&HSTRING::from(p.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let frame = dec.GetFrame(0)?;
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)?;
            Ok(conv)
        }
    }

    /// Image size in pixels (treated as DIPs, like Rainmeter's pixels).
    pub fn image_size(&self, p: &Path) -> Option<(f32, f32)> {
        let c = self.decode(p).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        unsafe { c.GetSize(&mut w, &mut h).ok()?; }
        Some((w as f32, h as f32))
    }
}

pub struct Skin {
    pub name: String,
    pub hwnd: HWND,
    pub topmost: bool,
    items: Rc<Vec<Item>>,
    pub hits: Vec<Hit>,
    pub engine: Option<crate::rm::Engine>,
    pub used: Vec<String>,
    pub fast: bool,
    has_graph: bool,
    pub has_viz: bool,
    pub last_key: String,
    wpx: i32,
    hpx: i32,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    /// Software render target drawing straight into `wbmp`; dirty pixels are copied to the window's DIB.
    rt: ID2D1RenderTarget,
    wbmp: IWICBitmap,
    bits: *mut u8,
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
    scale: f32,
    round: ID2D1StrokeStyle,
    brushes: HashMap<u32, ID2D1SolidColorBrush>,
    fmts: HashMap<String, IDWriteTextFormat>,
    images: HashMap<PathBuf, Option<ID2D1Bitmap>>,
    history: HashMap<usize, VecDeque<f64>>,
    prof: (u32, f64),
    seg: [f64; 3],
    sigs: Vec<Sig>,
    bounds: Vec<R>,
    layouts: HashMap<usize, (String, IDWriteTextLayout, R)>,
    graph_gen: u64,
    full: bool,
}

impl Skin {
    pub fn create(sh: &Shared, def: Def, pos: (i32, i32), vars: &Vars) -> Result<Self> {
        unsafe {
            let wpx = (def.width * sh.scale).ceil().max(1.0) as i32;
            let hpx = (def.height * sh.scale).ceil().max(1.0) as i32;

            let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            if def.click_through { ex |= WS_EX_TRANSPARENT; }
            let hinst = GetModuleHandleW(None)?;
            let hwnd = CreateWindowExW(ex, w!("WispSkin"), PCWSTR::null(), WS_POPUP,
                pos.0, pos.1, wpx, hpx, None, None, Some(hinst.into()), None)?;

            let screen = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen));
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: wpx, biHeight: -hpx, biPlanes: 1, biBitCount: 32,
                    biCompression: BI_RGB.0, ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(screen), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            ReleaseDC(None, screen);
            let old = SelectObject(mem_dc, bitmap.into());

            // Software rendering into a WIC bitmap: no GPU device per window, no GDI round-trip per
            // frame, and the bitmap keeps its pixels so only changed areas need repainting.
            let wbmp = sh.wic.CreateBitmap(wpx as u32, hpx as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0 * sh.scale,
                dpiY: 96.0 * sh.scale,
                ..Default::default()
            };
            let rt = sh.d2d.CreateWicBitmapRenderTarget(&wbmp, &props)?;
            let sp = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, dashStyle: D2D1_DASH_STYLE_SOLID, dashOffset: 0.0,
            };
            let round = sh.d2d.CreateStrokeStyle(&sp, None)?;

            let has_graph = def.items.iter().any(|i| matches!(i, Item::Graph { .. }));
            let has_viz = def.items.iter().any(|i| matches!(i, Item::Visualizer { .. }));
            let mut s = Skin {
                name: def.name, hwnd, topmost: def.topmost, items: Rc::new(def.items), hits: def.hits, engine: def.engine,
                used: def.used, fast: def.fast, has_graph, has_viz, last_key: String::new(),
                wpx, hpx, mem_dc, bitmap, old, rt, wbmp, bits: bits as *mut u8, d2d: sh.d2d.clone(), dw: sh.dw.clone(), wic: sh.wic.clone(),
                scale: sh.scale, round, brushes: HashMap::new(), fmts: HashMap::new(), images: HashMap::new(),
                history: HashMap::new(), prof: (0, 0.0), seg: [0.0; 3],
                sigs: Vec::new(), bounds: Vec::new(), layouts: HashMap::new(), graph_gen: 0, full: true,
            };
            s.push_history(vars);
            s.last_key = s.key(vars);
            s.render(vars)?;

            let layer = if s.topmost { HWND_TOPMOST } else { HWND_BOTTOM };
            let _ = SetWindowPos(hwnd, Some(layer), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            Ok(s)
        }
    }

    // ------------------------------------------------------------ values

    fn text_of(&self, g: &Vars, k: &str) -> Option<String> {
        self.engine.as_ref().and_then(|e| e.text(k)).or_else(|| g.text(k))
    }

    fn raw(&self, g: &Vars, name: &str) -> Option<(f64, f64, f64)> {
        self.engine.as_ref().and_then(|e| e.range(name)).or_else(|| g.num(name).map(|v| (v, 0.0, 100.0)))
    }

    fn frac_of(&self, v: &Val, x: f64, min: f64, max: f64) -> f32 {
        let (min, max) = match v.max { Some(m) => (0.0, m as f64), None => (min, max) };
        if max <= min { return 0.0; }
        (((x - min) / (max - min)) as f32).clamp(0.0, 1.0)
    }

    fn frac(&self, g: &Vars, v: &Val) -> f32 {
        match self.raw(g, &v.name) { Some((x, mn, mx)) => self.frac_of(v, x, mn, mx), None => 0.0 }
    }

    fn expand(&self, t: &str, g: &Vars) -> String {
        let mut out = String::new();
        let mut rest = t;
        while let Some(a) = rest.find('{') {
            out.push_str(&rest[..a]);
            match rest[a..].find('}') {
                Some(b) => {
                    let name = &rest[a + 1..a + b];
                    match self.text_of(g, name) { Some(s) => out.push_str(&s), None => out.push_str(&rest[a..a + b + 1]) }
                    rest = &rest[a + b + 1..];
                }
                None => { out.push_str(&rest[a..]); rest = ""; break; }
            }
        }
        out.push_str(rest);
        out
    }

    fn key(&self, g: &Vars) -> String {
        self.used.iter().filter_map(|k| g.text(k)).collect::<Vec<_>>().join("\u{1}")
    }

    fn push_history(&mut self, g: &Vars) {
        self.graph_gen += 1;
        let items = self.items.clone();
        for (i, it) in items.iter().enumerate() {
            if let Item::Graph { r, value, .. } = it {
                let cap = ((r.w / 2.0).ceil() as usize + 1).clamp(2, 1200);
                let x = self.raw(g, &value.name).map(|v| v.0).unwrap_or(0.0);
                let h = self.history.entry(i).or_default();
                h.push_back(x);
                while h.len() > cap { h.pop_front(); }
            }
        }
    }

    /// Hit region under a point in DIPs (topmost first).
    pub fn hit_at(&self, x: f32, y: f32) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| h.r.contains(x, y))
    }

    // ------------------------------------------------------------ drawing

    fn brush(&mut self, c: Color) -> Result<ID2D1SolidColorBrush> {
        let k = c.key();
        if let Some(b) = self.brushes.get(&k) { return Ok(b.clone()); }
        let br = unsafe { self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a }, None)? };
        self.brushes.insert(k, br.clone());
        Ok(br)
    }

    fn fmt(&mut self, s: &TextStyle) -> Result<IDWriteTextFormat> {
        let key = format!("{}|{}|{}|{}|{:?}|{:?}|{}", s.font, s.size, s.weight, s.italic, s.align, s.valign, s.wrap);
        if let Some(f) = self.fmts.get(&key) { return Ok(f.clone()); }
        let f = make_format(&self.dw, s, s.align)?;
        self.fmts.insert(key, f.clone());
        Ok(f)
    }

    fn image(&mut self, p: &Path) -> Option<ID2D1Bitmap> {
        if let Some(b) = self.images.get(p) { return b.clone(); }
        let load = || -> Result<ID2D1Bitmap> {
            unsafe {
                let sh = Shared { d2d: self.d2d.clone(), dw: self.dw.clone(), wic: self.wic.clone(), scale: self.scale };
                let conv = sh.decode(p)?;
                let props = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0, dpiY: 96.0,
                };
                self.rt.CreateBitmapFromWicBitmap(&conv.cast::<IWICBitmapSource>()?, Some(&props))
            }
        };
        let b = load().ok();
        if b.is_none() { crate::log(&format!("{}: could not load image {}", self.name, p.display())); }
        self.images.insert(p.to_path_buf(), b.clone());
        b
    }

    unsafe fn poly(&self, pts: &[D2D_POINT_2F], fill_to: Option<f32>) -> Result<ID2D1PathGeometry> {
        unsafe {
            let g = self.d2d.CreatePathGeometry()?;
            let sink = g.Open()?;
            if let Some(base) = fill_to {
                sink.BeginFigure(pt(pts[0].x, base), D2D1_FIGURE_BEGIN_FILLED);
                for p in pts { sink.AddLine(*p); }
                sink.AddLine(pt(pts[pts.len() - 1].x, base));
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            } else {
                sink.BeginFigure(pts[0], D2D1_FIGURE_BEGIN_HOLLOW);
                for p in &pts[1..] { sink.AddLine(*p); }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(g)
        }
    }

    unsafe fn arc(&self, cx: f32, cy: f32, r: f32, a0: f32, sweep: f32, width: f32, b: &ID2D1SolidColorBrush, round: bool) -> Result<()> {
        unsafe {
            if sweep.abs() < 0.0001 || r <= 0.0 { return Ok(()); }
            let style = if round { Some(&self.round) } else { None };
            if sweep.abs() >= std::f32::consts::TAU - 0.0005 {
                let e = D2D1_ELLIPSE { point: pt(cx, cy), radiusX: r, radiusY: r };
                self.rt.DrawEllipse(&e, b, width, style);
                return Ok(());
            }
            let a1 = a0 + sweep;
            let g = self.d2d.CreatePathGeometry()?;
            let sink = g.Open()?;
            sink.BeginFigure(pt(cx + r * a0.cos(), cy + r * a0.sin()), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: pt(cx + r * a1.cos(), cy + r * a1.sin()),
                size: D2D_SIZE_F { width: r, height: r },
                rotationAngle: 0.0,
                sweepDirection: if sweep > 0.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                arcSize: if sweep.abs() > std::f32::consts::PI { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.rt.DrawGeometry(&g, b, width, style);
            Ok(())
        }
    }

    /// What an item showed last frame, to detect change.
    fn signature(&mut self, i: usize, it: &Item, g: &Vars) -> Result<(Sig, R)> {
        let infl = |r: R, d: f32| R::new(r.x - d, r.y - d, r.w + 2.0 * d, r.h + 2.0 * d);
        Ok(match it {
            Item::Rect { r, stroke, .. } => (Sig::Static, infl(*r, stroke.map(|s| s.1 / 2.0).unwrap_or(0.0) + 1.0)),
            Item::Ellipse { cx, cy, rx, ry, stroke, .. } => {
                let d = stroke.map(|s| s.1 / 2.0).unwrap_or(0.0) + 1.0;
                (Sig::Static, R::new(cx - rx - d, cy - ry - d, 2.0 * (rx + d), 2.0 * (ry + d)))
            }
            Item::Line { x1, y1, x2, y2, width, .. } => {
                (Sig::Static, infl(R::new(x1.min(*x2), y1.min(*y2), (x2 - x1).abs(), (y2 - y1).abs()), width / 2.0 + 1.0))
            }
            Item::Text { r, text, style, shadow, .. } => {
                let s = self.expand(text, g);
                let cached = self.layouts.get(&i).is_some_and(|(t, _, _)| *t == s);
                if !cached {
                    let f = self.fmt(style)?;
                    let w: Vec<u16> = s.encode_utf16().collect();
                    let l = unsafe { self.dw.CreateTextLayout(&w, &f, r.w.max(1.0), r.h.max(1.0))? };
                    let mut m = DWRITE_TEXT_METRICS::default();
                    unsafe { l.GetMetrics(&mut m)?; }
                    let extra = if shadow.is_some() { 1.0 } else { 0.0 };
                    let mut b = R::new(r.x + m.left - 2.0, r.y + m.top - 2.0,
                        m.widthIncludingTrailingWhitespace.max(m.width) + 4.0 + extra, m.height + 4.0 + extra);
                    if style.clip { b = intersect(b, infl(*r, 1.0)).unwrap_or_default(); }
                    if s.is_empty() { b = R::default(); }
                    self.layouts.insert(i, (s.clone(), l, b));
                }
                let b = self.layouts.get(&i).map(|x| x.2).unwrap_or_default();
                (Sig::Text(s), b)
            }
            Item::Bar { r, value, .. } => (Sig::Num((self.frac(g, value) * 10000.0).round() as i64), infl(*r, 1.0)),
            Item::Arc { cx, cy, radius, thickness, value, .. } => {
                let d = radius + thickness / 2.0 + 1.0;
                (Sig::Num((self.frac(g, value) * 10000.0).round() as i64), R::new(cx - d, cy - d, 2.0 * d, 2.0 * d))
            }
            Item::Hand { cx, cy, r1, width, value, .. } => {
                let d = r1 + width + 1.0;
                (Sig::Num((self.frac(g, value) * 10000.0).round() as i64), R::new(cx - d, cy - d, 2.0 * d, 2.0 * d))
            }
            Item::Graph { r, thickness, .. } => (Sig::Gen(self.graph_gen), infl(*r, thickness + 1.0)),
            Item::Calendar { r, .. } => (Sig::Num(g.st.wYear as i64 * 10000 + g.st.wMonth as i64 * 100 + g.st.wDay as i64), infl(*r, 2.0)),
            Item::Visualizer { r, bars, .. } => {
                // Quantised bar heights, so silence doesn't keep repainting.
                let h = crate::live::viz_bars(*bars).iter().fold(0i64, |a, v| a.wrapping_mul(131).wrapping_add((v * 64.0) as i64));
                (Sig::Num(h), infl(*r, 1.0))
            }
            Item::Image { r, path, .. } => {
                let (w, h) = if r.w > 0.0 && r.h > 0.0 { (r.w, r.h) } else {
                    match self.image(path) {
                        Some(b) => { let p = unsafe { b.GetPixelSize() }; (p.width as f32, p.height as f32) }
                        None => (0.0, 0.0),
                    }
                };
                (Sig::Static, R::new(r.x, r.y, if r.w > 0.0 { r.w } else { w }, if r.h > 0.0 { r.h } else { h }))
            }
        })
    }

    unsafe fn draw_item(&mut self, i: usize, it: &Item, g: &Vars) -> Result<()> {
        unsafe {
            match it {
                Item::Rect { r, color, radius, stroke } => {
                    if color.a > 0.0 {
                        let b = self.brush(*color)?;
                        if *radius > 0.0 {
                            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rf(*r), radiusX: *radius, radiusY: *radius }, &b);
                        } else {
                            self.rt.FillRectangle(&rf(*r), &b);
                        }
                    }
                    if let Some((sc, sw)) = stroke {
                        let b = self.brush(*sc)?;
                        self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rf(*r), radiusX: *radius, radiusY: *radius }, &b, *sw, None);
                    }
                }
                Item::Ellipse { cx, cy, rx, ry, fill, stroke } => {
                    let e = D2D1_ELLIPSE { point: pt(*cx, *cy), radiusX: *rx, radiusY: *ry };
                    if let Some(f) = fill { let b = self.brush(*f)?; self.rt.FillEllipse(&e, &b); }
                    if let Some((sc, sw)) = stroke { let b = self.brush(*sc)?; self.rt.DrawEllipse(&e, &b, *sw, None); }
                }
                Item::Line { x1, y1, x2, y2, color, width } => {
                    let b = self.brush(*color)?;
                    self.rt.DrawLine(pt(*x1, *y1), pt(*x2, *y2), &b, *width, None);
                }
                Item::Text { r, style, color, shadow, .. } => {
                    let Some((s, l, _)) = self.layouts.get(&i).cloned() else { return Ok(()) };
                    if s.is_empty() { return Ok(()); }
                    // Colour fonts so emoji (weather icons) draw in colour.
                    let opt = D2D1_DRAW_TEXT_OPTIONS((if style.clip { D2D1_DRAW_TEXT_OPTIONS_CLIP.0 } else { 0 }) | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT.0);
                    if let Some(sc) = shadow {
                        let b = self.brush(*sc)?;
                        self.rt.DrawTextLayout(pt(r.x + 1.0, r.y + 1.0), &l, &b, opt);
                    }
                    let b = self.brush(*color)?;
                    self.rt.DrawTextLayout(pt(r.x, r.y), &l, &b, opt);
                }
                Item::Bar { r, value, color, track, radius, vertical, flip } => {
                    let fr = self.frac(g, value);
                    let rr = |x: R| D2D1_ROUNDED_RECT { rect: rf(x), radiusX: *radius, radiusY: *radius };
                    if let Some(tc) = track {
                        let b = self.brush(*tc)?;
                        if *radius > 0.0 { self.rt.FillRoundedRectangle(&rr(*r), &b); } else { self.rt.FillRectangle(&rf(*r), &b); }
                    }
                    if fr > 0.0 {
                        let f = if *vertical {
                            let h = r.h * fr;
                            if *flip { R::new(r.x, r.y, r.w, h) } else { R::new(r.x, r.y + r.h - h, r.w, h) }
                        } else {
                            let w = r.w * fr;
                            if *flip { R::new(r.x + r.w - w, r.y, w, r.h) } else { R::new(r.x, r.y, w, r.h) }
                        };
                        let b = self.brush(*color)?;
                        if *radius > 0.0 { self.rt.FillRoundedRectangle(&rr(f), &b); } else { self.rt.FillRectangle(&rf(f), &b); }
                    }
                }
                Item::Arc { cx, cy, radius, thickness, start, sweep, value, color, track, round } => {
                    if let Some(tc) = track {
                        let b = self.brush(*tc)?;
                        self.arc(*cx, *cy, *radius, *start, *sweep, *thickness, &b, false)?;
                    }
                    let fr = self.frac(g, value);
                    let b = self.brush(*color)?;
                    self.arc(*cx, *cy, *radius, *start, *sweep * fr, *thickness, &b, *round)?;
                }
                Item::Hand { cx, cy, r0, r1, width, start, sweep, value, color } => {
                    let a = *start + *sweep * self.frac(g, value);
                    let b = self.brush(*color)?;
                    self.rt.DrawLine(pt(cx + r0 * a.cos(), cy + r0 * a.sin()), pt(cx + r1 * a.cos(), cy + r1 * a.sin()), &b, *width, &self.round);
                }
                Item::Calendar { r, font, size, color, today, dim, monday_first } => {
                    let (y, m, d) = (g.st.wYear as i64, g.st.wMonth as i64, g.st.wDay as i64);
                    let (days, first_dow) = month_info(y, m);
                    let (prev_days, _) = month_info(if m == 1 { y - 1 } else { y }, if m == 1 { 12 } else { m - 1 });
                    let lead = if *monday_first { (first_dow + 6) % 7 } else { first_dow };
                    let (cw, ch) = (r.w / 7.0, r.h / 7.0);
                    let style = TextStyle { font: font.clone(), size: *size, weight: 400, italic: false, align: HAlign::Center, valign: VAlign::Middle, wrap: false, clip: false };
                    let bold = TextStyle { weight: 600, ..style.clone() };
                    let (f, fb) = (self.fmt(&style)?, self.fmt(&bold)?);
                    let (bc, bd, bt) = (self.brush(*color)?, self.brush(*dim)?, self.brush(*today)?);
                    let names = if *monday_first { ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] } else { ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] };
                    for (c, n) in names.iter().enumerate() {
                        let t: Vec<u16> = n.encode_utf16().collect();
                        self.rt.DrawText(&t, &fb, &rf(R::new(r.x + c as f32 * cw, r.y, cw, ch)), &bd, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                    }
                    for cell in 0..42i64 {
                        let (row, col) = (cell / 7, cell % 7);
                        let n = cell - lead + 1;
                        let (num, inside) = if n < 1 { (prev_days + n, false) } else if n > days { (n - days, false) } else { (n, true) };
                        let cr = R::new(r.x + col as f32 * cw, r.y + (row + 1) as f32 * ch, cw, ch);
                        let t: Vec<u16> = num.to_string().encode_utf16().collect();
                        if inside && n == d {
                            let rad = cw.min(ch) * 0.42;
                            self.rt.FillEllipse(&D2D1_ELLIPSE { point: pt(cr.x + cw / 2.0, cr.y + ch / 2.0), radiusX: rad, radiusY: rad }, &bt);
                            let white = self.brush(Color::WHITE)?;
                            self.rt.DrawText(&t, &fb, &rf(cr), &white, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                        } else {
                            self.rt.DrawText(&t, &f, &rf(cr), if inside { &bc } else { &bd }, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                        }
                    }
                }
                // Drawn straight into the window bitmap by viz_overlay(), never by Direct2D.
                Item::Visualizer { .. } => {}
                Item::Graph { r, value, line, fill, thickness, flip } => {
                    let hist = match self.history.get(&i) { Some(h) if h.len() >= 2 => h.clone(), _ => return Ok(()) };
                    let (min, max) = if value.autoscale {
                        (0.0, hist.iter().cloned().fold(0.0f64, f64::max).max(1e-9))
                    } else {
                        match (value.max, self.raw(g, &value.name)) {
                            (Some(m), _) => (0.0, m as f64),
                            (None, Some((_, mn, mx))) => (mn, mx),
                            _ => (0.0, 100.0),
                        }
                    };
                    let cap = ((r.w / 2.0).ceil() as usize + 1).clamp(2, 1200);
                    let step = r.w / (cap - 1) as f32;
                    let n = hist.len();
                    let pts: Vec<D2D_POINT_2F> = hist.iter().enumerate().map(|(j, v)| {
                        let f = if max > min { (((v - min) / (max - min)) as f32).clamp(0.0, 1.0) } else { 0.0 };
                        let px = r.x + r.w - (n - 1 - j) as f32 * step;
                        let py = if *flip { r.y + f * r.h } else { r.y + r.h - f * r.h };
                        pt(px, py)
                    }).collect();
                    if let Some(fc) = fill {
                        let b = self.brush(*fc)?;
                        let geo = self.poly(&pts, Some(if *flip { r.y } else { r.y + r.h }))?;
                        self.rt.FillGeometry(&geo, &b, None);
                    }
                    if let Some(lc) = line {
                        let b = self.brush(*lc)?;
                        let geo = self.poly(&pts, None)?;
                        self.rt.DrawGeometry(&geo, &b, *thickness, &self.round);
                    }
                }
                Item::Image { r, path, opacity, src, margins } => {
                    let Some(bmp) = self.image(path) else { return Ok(()) };
                    let ps = bmp.GetPixelSize();
                    let (iw, ih) = (ps.width as f32, ps.height as f32);
                    let dest = R::new(r.x, r.y, if r.w > 0.0 { r.w } else { iw }, if r.h > 0.0 { r.h } else { ih });
                    let mode = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
                    match margins {
                        Some([l, t, rr, bb]) => {
                            let sx = [0.0, *l, iw - rr, iw];
                            let sy = [0.0, *t, ih - bb, ih];
                            let dx = [dest.x, dest.x + l, dest.x + dest.w - rr, dest.x + dest.w];
                            let dy = [dest.y, dest.y + t, dest.y + dest.h - bb, dest.y + dest.h];
                            for row in 0..3 {
                                for col in 0..3 {
                                    let s = D2D_RECT_F { left: sx[col], top: sy[row], right: sx[col + 1], bottom: sy[row + 1] };
                                    let d = D2D_RECT_F { left: dx[col], top: dy[row], right: dx[col + 1], bottom: dy[row + 1] };
                                    if s.right - s.left <= 0.0 || s.bottom - s.top <= 0.0 || d.right - d.left <= 0.0 || d.bottom - d.top <= 0.0 { continue; }
                                    self.rt.DrawBitmap(&bmp, Some(&d), *opacity, mode, Some(&s));
                                }
                            }
                        }
                        None => {
                            let s = src.map(rf);
                            self.rt.DrawBitmap(&bmp, Some(&rf(dest)), *opacity, mode, s.as_ref().map(|x| x as *const _));
                        }
                    }
                }
            }
            Ok(())
        }
    }

    pub fn render(&mut self, g: &Vars) -> Result<()> {
        let t0 = std::time::Instant::now();
        let r = self.render_inner(g);
        // WISP_PROFILE=1 logs the average draw time per widget every 20 draws.
        static PROFILE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *PROFILE.get_or_init(|| std::env::var_os("WISP_PROFILE").is_some()) {
            self.prof.0 += 1;
            self.prof.1 += t0.elapsed().as_secs_f64() * 1000.0;
            if self.prof.0 == 20 {
                crate::log(&format!("profile {}: {:.3} ms per draw, {:.0}% of the widget repainted",
                    self.name, self.prof.1 / 20.0, self.seg[0] / 20.0 * 100.0));
                self.prof = (0, 0.0);
                self.seg = [0.0; 3];
            }
        }
        r
    }

    /// Repaint only what changed: each item remembers what it showed and where; changed items
    /// mark their old and new areas dirty, and only those areas are cleared and redrawn.
    fn render_inner(&mut self, g: &Vars) -> Result<()> {
        let items = self.items.clone();
        let mut sigs = Vec::with_capacity(items.len());
        let mut bounds = Vec::with_capacity(items.len());
        for (i, it) in items.iter().enumerate() {
            let (s, b) = self.signature(i, it, g)?;
            sigs.push(s);
            bounds.push(b);
        }
        let (ww, wh) = (self.wpx as f32 / self.scale, self.hpx as f32 / self.scale);
        let whole = R::new(0.0, 0.0, ww, wh);
        let mut dirty: Vec<R> = Vec::new();
        if self.full || self.sigs.len() != sigs.len() {
            dirty.push(whole);
        } else {
            for i in 0..sigs.len() {
                if sigs[i] != self.sigs[i] {
                    dirty.push(self.bounds[i]);
                    dirty.push(bounds[i]);
                }
            }
        }
        let dirty = merge_rects(dirty.into_iter().filter_map(|d| intersect(d, whole)).collect());
        self.sigs = sigs;
        self.bounds = bounds.clone();
        self.full = false;
        if dirty.is_empty() { return Ok(()); }
        self.paint(&items, &dirty, &bounds, g)
    }

    /// Visualizer frames (~25 a second while sound plays). No Direct2D at all: the area under the bars is
    /// copied from the off-screen bitmap (which never contains the bars) and the bars are filled in directly.
    fn render_viz(&mut self, g: &Vars) -> Result<()> {
        let items = self.items.clone();
        if self.sigs.len() != items.len() { return self.render(g); }
        let mut union: Option<RECT> = None;
        for (i, it) in items.iter().enumerate() {
            if !matches!(it, Item::Visualizer { .. }) { continue; }
            let (sig, b) = self.signature(i, it, g)?;
            if sig == self.sigs[i] { continue; }
            self.sigs[i] = sig;
            self.bounds[i] = b;
            let px = self.px_rect(b);
            self.restore_px(px)?;
            union = Some(match union { None => px, Some(u) => RECT { left: u.left.min(px.left), top: u.top.min(px.top), right: u.right.max(px.right), bottom: u.bottom.max(px.bottom) } });
        }
        let Some(u) = union else { return Ok(()) };
        let t1 = std::time::Instant::now();
        self.viz_overlay(u);
        let t2 = std::time::Instant::now();
        self.present(u);
        let t3 = std::time::Instant::now();
        static PROF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *PROF.get_or_init(|| std::env::var_os("WISP_PROFILE").is_some()) {
            self.seg[1] += (t2 - t1).as_secs_f64() * 1000.0;
            self.seg[2] += (t3 - t2).as_secs_f64() * 1000.0;
            self.prof.0 += 1;
            if self.prof.0 >= 100 {
                crate::log(&format!("viz {}: bars {:.3} ms, present {:.3} ms per frame ({}x{} px)", self.name, self.seg[1] / 100.0, self.seg[2] / 100.0, u.right - u.left, u.bottom - u.top));
                self.prof.0 = 0; self.seg = [0.0; 3];
            }
        }
        Ok(())
    }

    fn px_rect(&self, r: R) -> RECT {
        let s = self.scale;
        RECT {
            left: ((r.x * s).floor() as i32).clamp(0, self.wpx), top: ((r.y * s).floor() as i32).clamp(0, self.hpx),
            right: (((r.x + r.w) * s).ceil() as i32).clamp(0, self.wpx), bottom: (((r.y + r.h) * s).ceil() as i32).clamp(0, self.hpx),
        }
    }

    /// Copy pixels from the off-screen bitmap to the window bitmap.
    fn restore_px(&self, px: RECT) -> Result<()> {
        if px.right <= px.left || px.bottom <= px.top { return Ok(()); }
        unsafe {
            let wr = WICRect { X: px.left, Y: px.top, Width: px.right - px.left, Height: px.bottom - px.top };
            let lock = self.wbmp.Lock(&wr, WICBitmapLockRead.0 as u32)?;
            let stride = lock.GetStride()? as usize;
            let (mut size, mut p) = (0u32, std::ptr::null_mut());
            lock.GetDataPointer(&mut size, &mut p)?;
            let row_bytes = (px.right - px.left) as usize * 4;
            for row in 0..(px.bottom - px.top) as usize {
                std::ptr::copy_nonoverlapping(p.add(row * stride), self.bits.add(((px.top as usize + row) * self.wpx as usize + px.left as usize) * 4), row_bytes);
            }
        }
        Ok(())
    }

    /// Fill the visualizer bars (anti-aliased, rounded ends) into the window bitmap, within `clip`.
    fn viz_overlay(&self, clip: RECT) {
        let s = self.scale;
        for it in self.items.iter() {
            let Item::Visualizer { r, bars, color, gap, radius, mirror } = it else { continue };
            let v = crate::live::viz_bars(*bars);
            let n = v.len().max(1) as f32;
            let bw = ((r.w - gap * (n - 1.0)) / n).max(1.0);
            let (ca, cr, cg, cb) = (color.a, color.r * color.a, color.g * color.a, color.b * color.a);
            for (k, x) in v.iter().enumerate() {
                let hgt = (x * r.h).max(if *mirror { 2.0 } else { 1.5 });
                let bx = r.x + k as f32 * (bw + gap);
                let by = if *mirror { r.y + (r.h - hgt) / 2.0 } else { r.y + r.h - hgt };
                // Bar in device pixels.
                let (x0, y0, x1, y1) = (bx * s, by * s, (bx + bw) * s, (by + hgt) * s);
                let rad = (radius.min(bw / 2.0).min(hgt / 2.0) * s).max(0.0);
                let (px0, py0) = ((x0.floor() as i32).max(clip.left), (y0.floor() as i32).max(clip.top));
                let (px1, py1) = ((x1.ceil() as i32).min(clip.right), (y1.ceil() as i32).min(clip.bottom));
                // Pixels fully inside the bar take an integer fast path; only edges and corners need maths.
                let (ix0, ix1) = (x0.ceil() as i32, x1.floor() as i32);
                let (sb, sg, sr, sa) = ((cb * 255.0).round() as u32, (cg * 255.0).round() as u32, (cr * 255.0).round() as u32, (ca * 255.0).round() as u32);
                let inv = 255 - sa;
                for py in py0..py1 {
                    let fy = py as f32 + 0.5;
                    let cov_y = (fy.min(y1) - fy.max(y0) + 0.5).clamp(0.0, 1.0).min((y1 - py as f32).clamp(0.0, 1.0)).min((py as f32 + 1.0 - y0).clamp(0.0, 1.0));
                    let corner_row = rad > 0.5 && (fy < y0 + rad || fy > y1 - rad);
                    if cov_y >= 1.0 && !corner_row {
                        let (a, z) = (ix0.max(px0), ix1.min(px1));
                        for px in a..z {
                            unsafe {
                                let p = self.bits.add((py as usize * self.wpx as usize + px as usize) * 4);
                                if inv == 0 {
                                    *(p as *mut u32) = sb | (sg << 8) | (sr << 16) | (sa << 24);
                                } else {
                                    *p = (sb + (*p as u32 * inv + 127) / 255) as u8;
                                    *p.add(1) = (sg + (*p.add(1) as u32 * inv + 127) / 255) as u8;
                                    *p.add(2) = (sr + (*p.add(2) as u32 * inv + 127) / 255) as u8;
                                    *p.add(3) = (sa + (*p.add(3) as u32 * inv + 127) / 255) as u8;
                                }
                            }
                        }
                        // Fall through for the (at most two) partial edge columns.
                        for px in (px0..px1).filter(|&x| x < a || x >= z) { self.blend_px(px, py, x0, x1, cov_y, rad, y0, y1, (cb, cg, cr, ca)); }
                        continue;
                    }
                    for px in px0..px1 { self.blend_px(px, py, x0, x1, cov_y, rad, y0, y1, (cb, cg, cr, ca)); }
                }
            }
        }
    }

    /// One anti-aliased pixel of a rounded bar (premultiplied colour).
    #[allow(clippy::too_many_arguments)]
    fn blend_px(&self, px: i32, py: i32, x0: f32, x1: f32, cov_y: f32, rad: f32, y0: f32, y1: f32, c: (f32, f32, f32, f32)) {
        let (cb, cg, cr, ca) = c;
        let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
        let mut cov = cov_y.min((x1 - px as f32).clamp(0.0, 1.0)).min((px as f32 + 1.0 - x0).clamp(0.0, 1.0));
        if rad > 0.5 {
            // Rounded corners: distance from the nearest corner centre.
            let cx = if fx < x0 + rad { Some(x0 + rad) } else if fx > x1 - rad { Some(x1 - rad) } else { None };
            let cy = if fy < y0 + rad { Some(y0 + rad) } else if fy > y1 - rad { Some(y1 - rad) } else { None };
            if let (Some(cx), Some(cy)) = (cx, cy) {
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                cov = cov.min((rad - d + 0.5).clamp(0.0, 1.0));
            }
        }
        if cov <= 0.0 { return; }
        unsafe {
            let p = self.bits.add((py as usize * self.wpx as usize + px as usize) * 4);
            let a = ca * cov;
            let inv = 1.0 - a;
            // Premultiplied BGRA "source over".
            *p = ((cb * cov) * 255.0 + *p as f32 * inv).round().min(255.0) as u8;
            *p.add(1) = ((cg * cov) * 255.0 + *p.add(1) as f32 * inv).round().min(255.0) as u8;
            *p.add(2) = ((cr * cov) * 255.0 + *p.add(2) as f32 * inv).round().min(255.0) as u8;
            *p.add(3) = (a * 255.0 + *p.add(3) as f32 * inv).round().min(255.0) as u8;
        }
    }

    /// Hand the changed pixels to Windows.
    fn present(&self, dirty: RECT) {
        unsafe {
            let size = SIZE { cx: self.wpx, cy: self.hpx };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let info = UPDATELAYEREDWINDOWINFO {
                cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: HDC::default(), pptDst: std::ptr::null(), psize: &size, hdcSrc: self.mem_dc, pptSrc: &src,
                crKey: COLORREF(0), pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: &dirty,
            };
            let _ = UpdateLayeredWindowIndirect(self.hwnd, &info);
        }
    }

    /// Clear and redraw the dirty areas, copy them to the window bitmap, and tell Windows which pixels changed.
    fn paint(&mut self, items: &Rc<Vec<Item>>, dirty: &[R], bounds: &[R], g: &Vars) -> Result<()> {
        let (ww, wh) = (self.wpx as f32 / self.scale, self.hpx as f32 / self.scale);
        let area: f32 = dirty.iter().map(|d| d.w * d.h).sum();
        self.seg[0] += (area / (ww * wh)).min(1.0) as f64;
        unsafe {
            self.rt.BeginDraw();
            let s = self.scale;
            let mut px_rects = Vec::new();
            for d in dirty {
                // Snap to whole device pixels so neighbouring pixels are never half-cleared.
                let (x0, y0) = ((d.x * s).floor() / s, (d.y * s).floor() / s);
                let (x1, y1) = (((d.x + d.w) * s).ceil() / s, ((d.y + d.h) * s).ceil() / s);
                let clip = R::new(x0, y0, x1 - x0, y1 - y0);
                px_rects.push(((x0 * s).round() as i32, (y0 * s).round() as i32, (x1 * s).round() as i32, (y1 * s).round() as i32));
                self.rt.PushAxisAlignedClip(&rf(clip), D2D1_ANTIALIAS_MODE_ALIASED);
                self.rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
                for (i, it) in items.iter().enumerate() {
                    if intersect(bounds[i], clip).is_some() { self.draw_item(i, it, g)?; }
                }
                self.rt.PopAxisAlignedClip();
            }
            self.rt.EndDraw(None, None)?;

            // Copy just the repainted pixels into the window's bitmap.
            let mut union = RECT { left: self.wpx, top: self.hpx, right: 0, bottom: 0 };
            for (x0, y0, x1, y1) in px_rects {
                let (x0, y0) = (x0.clamp(0, self.wpx), y0.clamp(0, self.hpx));
                let (x1, y1) = (x1.clamp(0, self.wpx), y1.clamp(0, self.hpx));
                if x1 <= x0 || y1 <= y0 { continue; }
                union = RECT { left: union.left.min(x0), top: union.top.min(y0), right: union.right.max(x1), bottom: union.bottom.max(y1) };
                let wr = WICRect { X: x0, Y: y0, Width: x1 - x0, Height: y1 - y0 };
                let lock = self.wbmp.Lock(&wr, WICBitmapLockRead.0 as u32)?;
                let stride = lock.GetStride()? as usize;
                let (mut size, mut p) = (0u32, std::ptr::null_mut());
                lock.GetDataPointer(&mut size, &mut p)?;
                let row_bytes = (x1 - x0) as usize * 4;
                for row in 0..(y1 - y0) as usize {
                    let src = p.add(row * stride);
                    let dst = self.bits.add(((y0 as usize + row) * self.wpx as usize + x0 as usize) * 4);
                    std::ptr::copy_nonoverlapping(src, dst, row_bytes);
                }
            }

            let size = SIZE { cx: self.wpx, cy: self.hpx };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            if union.right <= union.left { return Ok(()); }
            let _ = (size, src, blend);
            if self.has_viz { self.viz_overlay(union); }
            self.present(union);
        }
        Ok(())
    }

    pub fn tick(&mut self, g: &Vars) {
        let changed = match self.engine.as_mut() {
            Some(e) => {
                let c = e.update(g);
                let upd = e.updated_now;
                if self.has_graph && upd { self.push_history(g); }
                c || (self.has_graph && upd)
            }
            None => {
                if self.has_graph { self.push_history(g); }
                let key = self.key(g);
                let c = key != self.last_key;
                self.last_key = key;
                c || self.has_graph
            }
        };
        if changed {
            if let Err(e) = self.render(g) { crate::log(&format!("{}: render failed: {e}", self.name)); }
        }
    }

    /// ~30 fps repaint of just the visualizer bars while sound is playing.
    pub fn tick_viz(&mut self, g: &Vars) {
        if self.has_viz { let _ = self.render_viz(g); }
    }

    /// Force a full redraw (e.g. when shown again).
    pub fn refresh(&mut self, g: &Vars) {
        self.last_key.clear();
        self.full = true;
        let _ = self.render(g);
    }
}

#[derive(Clone, PartialEq)]
enum Sig { Static, Text(String), Num(i64), Gen(u64) }

fn intersect(a: R, b: R) -> Option<R> {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    (x1 > x0 && y1 > y0).then(|| R::new(x0, y0, x1 - x0, y1 - y0))
}

/// Merge rectangles that overlap or nearly touch, so each area is repainted once.
fn merge_rects(mut v: Vec<R>) -> Vec<R> {
    let near = |a: &R, b: &R| a.x <= b.x + b.w + 4.0 && b.x <= a.x + a.w + 4.0 && a.y <= b.y + b.h + 4.0 && b.y <= a.y + a.h + 4.0;
    let mut merged = true;
    while merged {
        merged = false;
        'outer: for i in 0..v.len() {
            for j in i + 1..v.len() {
                if near(&v[i], &v[j]) {
                    let (a, b) = (v[i], v[j]);
                    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
                    v[i] = R::new(x0, y0, (a.x + a.w).max(b.x + b.w) - x0, (a.y + a.h).max(b.y + b.h) - y0);
                    v.remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
    }
    v.retain(|r| r.w > 0.0 && r.h > 0.0);
    v
}

impl Drop for Skin {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            SelectObject(self.mem_dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.mem_dc);
        }
    }
}
