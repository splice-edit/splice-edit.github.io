use crate::icons::{Atlas, Icon::*};
use crate::{
    app::{Action, App, wide},
    editor::{RATIOS, Rect, fmt, r},
    preview::Frame,
};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::GetClientRect};
#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    panel: u32,
    tile: u32,
    line: u32,
    ink: u32,
    dim: u32,
    footer: u32,
    success: u32,
    contrast: u32,
}
const DARK: Palette = Palette {
    bg: 0x101013,
    panel: 0x19191d,
    tile: 0x29292f,
    line: 0x323237,
    ink: 0xf1f1f4,
    dim: 0xaaaab4,
    footer: 0x121215,
    success: 0x71d6ac,
    contrast: 0x101013,
};
const LIGHT: Palette = Palette {
    bg: 0xf3f5f9,
    panel: 0xffffff,
    tile: 0xe9edf4,
    line: 0xd3d9e3,
    ink: 0x181e2b,
    dim: 0x4b566b,
    footer: 0xeff2f7,
    success: 0x177b57,
    contrast: 0xffffff,
};
const LIGHT_ACCENTS: [u32; 8] = [
    0x874600, 0xa32c1d, 0x9b205a, 0x6232ad, 0x194db1, 0x005b83, 0x00604f, 0x40610d,
];
use windows_sys::Win32::Graphics::GdiPlus::*;
pub const ACCENTS: [(&str, u32); 8] = [
    ("Amber", 0xffb656),
    ("Coral", 0xff907d),
    ("Rose", 0xff91bd),
    ("Lilac", 0xc3a2ff),
    ("Blue", 0x83afff),
    ("Sky", 0x64d4ff),
    ("Mint", 0x61dfbf),
    ("Lime", 0xb9e879),
];
pub struct Graphics(usize);
impl Graphics {
    pub fn start() -> Self {
        unsafe {
            let mut token = 0;
            GdiplusStartup(
                &mut token,
                &GdiplusStartupInput {
                    GdiplusVersion: 1,
                    SuppressExternalCodecs: 1,
                    ..Default::default()
                },
                null_mut(),
            );
            Self(token)
        }
    }
}
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}
fn mix(a: u32, b: u32, n: u32) -> u32 {
    let channel =
        |shift: u32| ((((a >> shift) & 255) * (100 - n) + ((b >> shift) & 255) * n) / 100) << shift;
    channel(16) | channel(8) | channel(0)
}
// Keep the original swatch for filled controls. Only text and thin marks
// need a lighter or darker variant against the surrounding panel.
fn readable(mut color: u32, light: bool) -> u32 {
    for _ in 0..10 {
        let y = luminance(color);
        if (light && y <= 0.09) || (!light && y >= 0.48) {
            break;
        }
        color = mix(color, if light { 0 } else { 0xffffff }, 15);
    }
    color
}
// Cubic approximation of linear sRGB, avoiding a power function in the paint loop.
fn luminance(c: u32) -> f32 {
    let linear = |v: u32| {
        let x = (v & 255) as f32 / 255.;
        x * (0.012522878 + x * (0.6821711 + 0.305306 * x))
    };
    0.2126 * linear(c >> 16) + 0.7152 * linear(c >> 8) + 0.0722 * linear(c)
}
pub fn rgb(c: u32) -> u32 {
    (c & 255) << 16 | (c & 0xff00) | (c >> 16)
}
fn rect(p: Rect) -> RECT {
    RECT {
        left: p.x,
        top: p.y,
        right: p.x + p.w,
        bottom: p.y + p.h,
    }
}
struct Canvas<'a> {
    p: Palette,
    primary: u32,
    guide: u32,
    accent: u32,
    graphics: *mut GpGraphics,
    atlas: &'a Atlas,
    dc: HDC,
    fonts: [HFONT; 6],
    hits: Vec<(Rect, Action)>,
    hover: Action,
}
impl Canvas<'_> {
    fn solid(&self, p: Rect, color: u32) {
        if p.w <= 0 || p.h <= 0 {
            return;
        }
        unsafe {
            SetDCBrushColor(self.dc, rgb(color));
            FillRect(self.dc, &rect(p), GetStockObject(DC_BRUSH));
        }
    }
    fn tint(&self, n: u32) -> u32 {
        mix(self.p.panel, self.accent, n)
    }
    fn rounded(&self, p: Rect, col: u32, diameter: i32) {
        let d = diameter.min(p.w).min(p.h);
        if d < 2 {
            self.solid(p, col);
            return;
        }
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(0xff000000 | col, &mut brush);
            if p.w == d && p.h == d {
                GdipFillEllipseI(self.graphics, brush.cast(), p.x, p.y, d, d);
            } else {
                let mut path = null_mut();
                GdipCreatePath(FillModeWinding, &mut path);
                let (x, y) = (p.x, p.y);
                let (u, v) = (x + p.w - d, y + p.h - d);
                for (a, b, start) in [(x, y, 180.), (u, y, 270.), (u, v, 0.), (x, v, 90.)] {
                    GdipAddPathArcI(path, a, b, d, d, start, 90.);
                }
                GdipClosePathFigure(path);
                GdipFillPath(self.graphics, brush.cast(), path);
                GdipDeletePath(path);
            }
            GdipDeleteBrush(brush.cast());
        }
    }
    fn text(&self, p: Rect, t: &str, col: u32, font: usize, center: bool) {
        self.aligned(p, t, col, font, if center { DT_CENTER } else { DT_LEFT })
    }
    fn aligned(&self, p: Rect, t: &str, col: u32, font: usize, align: u32) {
        if p.w <= 0 {
            return;
        }
        let s = wide(t);
        unsafe {
            SetTextColor(self.dc, rgb(col));
            SelectObject(self.dc, self.fonts[font]);
            DrawTextW(
                self.dc,
                s.as_ptr(),
                (s.len() - 1) as i32,
                &mut rect(p),
                DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
            );
        }
    }
    fn label(&self, x: i32, y: i32, width: i32, t: &str) {
        let symbol = match t {
            "Crop" => Crop,
            "Trim" => Scissors,
            "Transform" => Scaling,
            _ => RefreshCw,
        };
        self.atlas.draw(self.dc, symbol, x, y + 3, self.accent);
        self.text(r(x + 28, y, width - 12, 26), t, self.p.ink, 1, false)
    }
    fn hit(&mut self, p: Rect, act: Action) {
        self.hits.push((p, act))
    }
    fn button(&mut self, p: Rect, t: &str, a: Action, style: usize) {
        let hover = self.hover == a;
        let (col, ink) = match style {
            1 => (
                if hover {
                    mix(
                        self.primary,
                        if self.p.contrast == 0xffffff {
                            0
                        } else {
                            0xffffff
                        },
                        8,
                    )
                } else {
                    self.primary
                },
                self.p.contrast,
            ),
            2 => (
                if hover { self.tint(23) } else { self.tint(18) },
                self.accent,
            ),
            3 => (
                if hover { self.p.tile } else { 0 },
                if hover { self.accent } else { self.p.dim },
            ),
            5 => (if hover { self.p.line } else { 0 }, self.p.ink),
            4 => (if hover { self.p.line } else { self.p.bg }, self.p.ink),
            _ => (
                if hover {
                    mix(self.p.tile, self.p.ink, 9)
                } else {
                    self.p.tile
                },
                self.p.ink,
            ),
        };
        if style == 2 && matches!(a.0, "theme" | "font" | "ratio" | "clip" | "flipx" | "flipy") {
            self.rounded(p, self.tint(65), 16);
            self.rounded(r(p.x + 1, p.y + 1, p.w - 2, p.h - 2), col, 14);
        } else if style == 1 && (luminance(col) - luminance(self.p.panel)).abs() < 0.10 {
            let d = if a.0 == "play" { p.h } else { 15 };
            self.rounded(p, self.p.dim, d);
            self.rounded(r(p.x + 1, p.y + 1, p.w - 2, p.h - 2), col, d - 2);
        } else if col != 0 || style == 1 {
            self.rounded(p, col, if a.0 == "play" { p.h } else { 15 })
        }
        let icon = match a.0 {
            "open" if p.w > 150 => FolderOpen,
            "open" | "add" | "z+" => Plus,
            "z-" => Minus,
            "zoom+" => ZoomIn,
            "zoom-" => ZoomOut,
            "fitrange" => Focus,
            "save" => Upload,
            "settings" => Settings,
            "undo" => Undo2,
            "redo" => Redo2,
            "prev" if a.1 == 2 => StepBack,
            "next" if a.1 == 2 => StepForward,
            "prev" | "partprev" => ChevronLeft,
            "next" | "partnext" => ChevronRight,
            "left" => RotateCcw,
            "right" => RotateCw,
            "flipx" => ArrowsFromAxisVertical,
            "flipy" => ArrowsFromAxisHorizontal,
            "earlier" => ArrowLeft,
            "later" => ArrowRight,
            "remove" | "delete" => Trash,
            "stop" => Square,
            "play" if a.1 == 3 => Pause,
            "play" => Play,
            "mute" if a.1 == 3 => VolumeX,
            "mute" => Volume2,
            "full" if t.starts_with("Exit") => Minimize,
            "full" => Maximize,
            "reset" => RotateCcwSquare,
            "clear" => RotateCcw,
            "about" => Info,
            "close" if t.is_empty() => X,
            "preference" | "export_popup" if a.1 == 1 => SquareCheck,
            "folder" => FolderOpen,
            "preference" | "export_popup" => Square,
            _ => {
                self.text(p, t, ink, if style == 4 { 2 } else { 1 }, true);
                self.hit(p, a);
                return;
            }
        };
        let mut size = SIZE::default();
        if !t.is_empty() {
            unsafe {
                SelectObject(self.dc, self.fonts[1]);
                GetTextExtentPoint32W(
                    self.dc,
                    wide(t).as_ptr(),
                    t.encode_utf16().count() as i32,
                    &mut size,
                );
            }
        }
        let group = if t.is_empty() { 20 } else { 26 + size.cx };
        let start = p.x + ((p.w - group) / 2).max(1);
        self.atlas
            .draw(self.dc, icon, start, p.y + (p.h - 20) / 2, ink);
        if !t.is_empty() {
            self.text(
                r(start + 26, p.y, p.x + p.w - start - 26, p.h),
                t,
                ink,
                1,
                false,
            )
        }
        self.hit(p, a)
    }
    fn image(&self, p: Rect, img: &Frame) {
        unsafe {
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = img.w;
            info.bmiHeader.biHeight = -img.h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            StretchDIBits(
                self.dc,
                p.x,
                p.y,
                p.w,
                p.h,
                0,
                0,
                img.w,
                img.h,
                img.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    fn poly(&self, x: i32, y: i32, points: &[(i32, i32)], col: u32) {
        let pts: Vec<_> = points
            .iter()
            .map(|p| Point {
                X: x + p.0,
                Y: y + p.1,
            })
            .collect();
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(0xff000000 | col, &mut brush);
            GdipFillPolygonI(
                self.graphics,
                brush.cast(),
                pts.as_ptr(),
                pts.len() as i32,
                FillModeWinding,
            );
            GdipDeleteBrush(brush.cast());
        }
    }
    fn logo(&self, x: i32, y: i32) {
        self.poly(
            x,
            y,
            &[
                (0, 11),
                (7, 1),
                (29, 1),
                (22, 11),
                (12, 11),
                (8, 15),
                (0, 15),
            ],
            self.accent,
        );
        self.poly(
            x,
            y,
            &[
                (29, 15),
                (21, 15),
                (17, 19),
                (7, 19),
                (0, 29),
                (22, 29),
                (29, 19),
            ],
            self.accent,
        )
    }
    fn welcome(&mut self, w: i32, h: i32) {
        let x = w / 2;
        let y = h / 2 - 34;
        for dx in [-1, 1] {
            let a = x + dx * 110;
            self.rounded(r(a - 44, y - 71, 88, 96), 0x494951, 16);
            self.rounded(r(a - 39, y - 58, 78, 70), 0x202026, 9);
            for j in 0..6 {
                for l in [-66, 16] {
                    self.solid(r(a - 35 + j * 13, y + l, 7, 4), self.p.bg)
                }
            }
        }
        self.rounded(r(x - 106, y - 94, 212, 138), 0x77717a, 26);
        self.rounded(r(x - 105, y - 93, 210, 136), self.p.panel, 26);
        for i in 0..117 {
            self.solid(
                r(x - 96, y - 84 + i, 192, 1),
                0x854b79 + (i * 120 / 117) as u32 * 0x10000 + (i * 92 / 117) as u32 * 0x100,
            )
        }
        self.rounded(r(x + 2, y - 61, 52, 52), 0xffe49e, 52);
        self.poly(
            x,
            y,
            &[
                (-96, -48),
                (-55, -19),
                (-30, -32),
                (14, -8),
                (68, -38),
                (96, -27),
                (96, 33),
                (-96, 33),
            ],
            0x8a495b,
        );
        self.poly(
            x,
            y,
            &[
                (-96, -22),
                (-44, -10),
                (2, 6),
                (49, -13),
                (96, -42),
                (96, 33),
                (-96, 33),
            ],
            0x4c324c,
        );
        self.poly(
            x,
            y,
            &[
                (-96, -1),
                (70, -1),
                (21, 7),
                (42, 13),
                (-9, 21),
                (16, 33),
                (-71, 33),
                (-9, 12),
            ],
            0xffae6c,
        );
        self.poly(
            x,
            y,
            &[(-96, -25), (-42, 6), (-9, 11), (-72, 33), (-96, 33)],
            0x271e35,
        );
        self.poly(
            x,
            y,
            &[(96, -30), (44, 8), (4, 18), (68, 23), (-5, 33), (96, 33)],
            0x231e32,
        );
        self.text(r(0, y + 65, w, 44), "Start a new edit", self.p.ink, 5, true);
        self.text(
            r(0, y + 110, w, 28),
            "Drop videos here to convert, trim, crop or join them.",
            self.p.dim,
            0,
            true,
        );
        self.button(r(x - 88, y + 155, 176, 43), "Open videos", ("open", 0), 1);
        self.text(
            r(0, y + 211, w, 23),
            "FLV, AVI, MOV, MKV, WebM and more     /     MP4 export",
            self.p.dim,
            3,
            true,
        )
    }
    fn video(&mut self, s: &App, stage: Rect) {
        let c = &s.clips[s.index];
        let p = c.picture(stage);
        self.solid(stage, 0x08080a);
        self.hit(stage, ("picture", 0));
        unsafe {
            SaveDC(self.dc);
            IntersectClipRect(
                self.dc,
                stage.x,
                stage.y,
                stage.x + stage.w,
                stage.y + stage.h,
            );
        }
        if let Some(f) = &s.frame {
            self.image(p, f)
        } else {
            self.text(stage, "Opening preview…", DARK.dim, 0, true)
        }
        let q = c.edit.crop;
        let a = c.normalized(q.x, q.y);
        let b = c.normalized(q.x + q.w, q.y + q.h);
        let x = p.at(a.0.min(b.0));
        let right = p.at(a.0.max(b.0));
        let y = p.y + (a.1.min(b.1) * p.h as f64).round() as i32;
        let bot = p.y + (a.1.max(b.1) * p.h as f64).round() as i32;
        if !s.full && (q.w != c.w || q.h != c.h) {
            for block in [
                r(p.x, p.y, p.w, y - p.y),
                r(p.x, bot, p.w, p.y + p.h - bot),
                r(p.x, y, x - p.x, bot - y),
                r(right, y, p.x + p.w - right, bot - y),
            ] {
                let l = block.x.max(stage.x);
                let t = block.y.max(stage.y);
                let w = (block.x + block.w).min(stage.x + stage.w) - l;
                let h = (block.y + block.h).min(stage.y + stage.h) - t;
                if w > 0 && h > 0 {
                    self.atlas.dim(self.dc, l, t, w, h)
                }
            }
        }
        if !s.full && (!s.playing || q.w != c.w || q.h != c.h) {
            for l in [x, right] {
                self.solid(r(l, y, 1, bot - y), self.guide)
            }
            for t in [y, bot] {
                self.solid(r(x, t, right - x, 1), self.guide)
            }
            // GDI+ maintains a separate clip from the preview DC.
            unsafe {
                GdipSetClipRectI(
                    self.graphics,
                    stage.x,
                    stage.y,
                    stage.w,
                    stage.h,
                    CombineModeReplace,
                );
            }
            for l in [x, (x + right) / 2, right] {
                for t in [y, (y + bot) / 2, bot] {
                    if l == x || l == right || t == y || t == bot {
                        self.rounded(r(l - 4, t - 4, 9, 9), self.guide, 3)
                    }
                }
            }
            unsafe {
                GdipResetClip(self.graphics);
            }
        }
        unsafe {
            RestoreDC(self.dc, -1);
        }
    }
    fn field(&mut self, p: Rect, label: &'static str, value: &str) {
        let act = (label, 0);
        self.rounded(
            p,
            if self.hover == act {
                self.accent
            } else {
                self.p.line
            },
            14,
        );
        self.rounded(r(p.x + 1, p.y + 1, p.w - 2, p.h - 2), self.p.bg, 12);
        self.text(r(p.x + 7, p.y, 48, p.h), label, self.p.dim, 3, false);
        let pad = if matches!(label, "In" | "Out") {
            32
        } else {
            54
        };
        self.aligned(
            r(p.x + pad, p.y, p.w - pad - 7, p.h),
            value,
            self.p.ink,
            2,
            DT_RIGHT,
        );
        self.hit(p, act);
    }
    fn inspector(&mut self, s: &App, x: i32, h: i32) {
        let c = &s.clips[s.index];
        let e = &c.edit;
        let (a, b) = c.range();
        let extra = ((h - 496) / 14).clamp(0, 9);
        let y = 62 + extra;
        let x = x + 18;
        self.solid(r(x - 18, 54, 292, h - 54), self.p.panel);
        self.solid(r(x - 18, 54, 1, h - 54), self.p.line);
        self.label(x, y, 100, "Trim");
        self.aligned(
            r(x + 110, y, 146, 26),
            &format!("{:.3} s", b - a),
            self.accent,
            2,
            DT_RIGHT,
        );
        for (i, (title, t)) in [("In", a), ("Out", b)].into_iter().enumerate() {
            let l = x + i as i32 * 132;
            self.field(
                r(l, y + 31 + extra, 124, 30 + extra),
                title,
                &format!("{t:.3}"),
            );
            let top = y + 67 + 2 * extra;
            self.rounded(r(l, top, 124, 28 + extra), self.p.tile, 14);
            for dx in [30, 93] {
                self.solid(
                    r(l + dx, top + 6, 1, 16 + extra),
                    mix(self.p.tile, self.p.ink, 18),
                );
            }
            self.button(r(l, top, 30, 28 + extra), "", ("prev", i), 3);
            self.button(
                r(l + 31, top, 62, 28 + extra),
                if i == 0 { "Set in" } else { "Set out" },
                ("mark", i),
                5,
            );
            self.button(r(l + 94, top, 30, 28 + extra), "", ("next", i), 3);
        }
        let y = y + 4 * extra;
        self.solid(r(x, y + 108, 256, 1), self.p.line);
        self.label(x, y + 118, 108, "Crop");
        self.button(r(x + 178, y + 118, 78, 26), "Clear", ("clear", 0), 3);
        let y = y + extra;
        for (i, (name, _, _)) in RATIOS.iter().enumerate() {
            let l = x + i as i32 * 52;
            let p = r(l, y + 149, 48, 47 + extra);
            let selected = e.ratio == i;
            self.button(p, "", ("ratio", i), if selected { 2 } else { 0 });
            let (w, h) = [(16, 11), (13, 13), (18, 10), (9, 16), (16, 12)][i];
            let color = if selected { self.accent } else { self.p.dim };
            self.solid(r(l + 24 - w / 2, p.y + 14 - h / 2, w, h), color);
            self.solid(
                r(l + 25 - w / 2, p.y + 15 - h / 2, w - 2, h - 2),
                if selected { self.tint(18) } else { self.p.tile },
            );
            self.text(r(l, p.y + 23, 48, 20 + extra), name, color, 3, true)
        }
        for (i, (name, n)) in [
            ("Width", e.crop.w),
            ("Height", e.crop.h),
            ("X", e.crop.x),
            ("Y", e.crop.y),
        ]
        .into_iter()
        .enumerate()
        {
            self.field(
                r(
                    x + i as i32 % 2 * 132,
                    y + 204 + extra + i as i32 / 2 * (36 + extra),
                    124,
                    30 + extra,
                ),
                name,
                &n.to_string(),
            );
        }
        let y = y + 4 * extra;
        self.solid(r(x, y + 281, 256, 1), self.p.line);
        self.label(x, y + 289, 150, "Transform");
        for (i, (t, a, active)) in [
            ("90° left", "left", false),
            ("90° right", "right", false),
            ("Horizontal", "flipx", e.fx),
            ("Vertical", "flipy", e.fy),
        ]
        .into_iter()
        .enumerate()
        {
            self.button(
                r(
                    x + i as i32 % 2 * 132,
                    y + 320 + extra + i as i32 / 2 * (36 + extra),
                    124,
                    30 + extra,
                ),
                t,
                (a, 0),
                if active { 2 } else { 0 },
            );
        }
        let (w, h) = if e.rot % 2 == 0 {
            (e.crop.w, e.crop.h)
        } else {
            (e.crop.h, e.crop.w)
        };
        self.text(
            r(x, y + 396 + 4 * extra, 138, 25),
            &format!("{w} × {h}"),
            self.p.dim,
            2,
            false,
        );
        self.button(
            r(x + 152, y + 396 + 4 * extra, 104, 26),
            "Reset clip",
            ("reset", 0),
            3,
        );
    }
    fn timeline(&mut self, s: &mut App, w: i32, y: i32) {
        let c = &s.clips[s.index];
        let v = c.view;
        let (a, b) = c.range();
        self.solid(r(0, y, w, 175), self.p.panel);
        self.solid(r(0, y, w, 1), self.p.line);
        self.button(r(17, y + 7, 116, 27), "Add range", ("add", 0), 2);
        self.button(r(139, y + 7, 25, 27), "", ("partprev", 0), 0);
        self.text(
            r(164, y + 7, 103, 27),
            &format!("Range {} / {}", c.edit.active + 1, c.edit.parts.len()),
            self.p.ink,
            1,
            true,
        );
        self.button(r(267, y + 7, 25, 27), "", ("partnext", 0), 0);
        self.button(
            r(299, y + 7, 94, 27),
            if c.edit.parts.len() == 1 {
                "Clear"
            } else {
                "Delete"
            },
            ("delete", 0),
            3,
        );
        let total: f64 = s.clips.iter().map(|n| n.kept()).sum();
        self.text(
            r(394, y + 7, w - 680, 27),
            &format!("Output  {}", fmt(total)),
            self.accent,
            2,
            true,
        );
        self.button(r(w - 278, y + 7, 111, 27), "Fit range", ("fitrange", 0), 0);
        self.button(r(w - 159, y + 7, 29, 27), "", ("z-", 0), 0);
        let z = v.duration / v.span;
        self.button(
            r(w - 127, y + 7, 78, 27),
            &if z <= 1. {
                "Fit".into()
            } else {
                format!("{z:.1}×")
            },
            ("fit", 0),
            4,
        );
        self.button(r(w - 46, y + 7, 29, 27), "", ("z+", 0), 0);
        let y = y + 8;
        let rail = r(22, y + 63, w - 44, 18);
        let overview = r(22, y + 90, w - 44, 9);
        s.rail = rail;
        s.overview = overview;
        self.hit(r(rail.x, y + 35, rail.w, 50), ("rail", 0));
        self.hit(r(rail.x, y + 85, rail.w, 20), ("overview", 0));
        let n = (rail.w / 119).max(2);
        for i in 0..=n * 5 {
            let pos = i as f64 / (n * 5) as f64;
            let x = rail.at(pos);
            self.solid(
                r(
                    x,
                    y + if i % 5 == 0 { 54 } else { 57 },
                    1,
                    if i % 5 == 0 { 7 } else { 4 },
                ),
                mix(self.p.panel, self.p.ink, 44),
            );
            if i % 5 == 0 {
                let mut text = fmt(v.time(pos));
                if v.span > n as f64 * 1.5 {
                    text.truncate(text.len() - 4)
                }
                self.text(
                    r((x - 51).clamp(0, w - 102), y + 34, 102, 20),
                    &text,
                    self.p.dim,
                    2,
                    true,
                )
            }
        }
        self.solid(rail, self.p.tile);
        self.rounded(overview, self.p.line, 5);
        for (i, &(lo, hi)) in c.edit.parts.iter().enumerate() {
            let selected = i == c.edit.active;
            let x = overview.at(lo / c.d);
            self.solid(
                r(x, overview.y, (overview.at(hi / c.d) - x).max(1), 9),
                if selected {
                    self.tint(50)
                } else {
                    self.tint(28)
                },
            );
            if hi < v.start || lo > v.start + v.span {
                continue;
            }
            let l = rail.at(v.rel(lo));
            let p = r(l, rail.y, (rail.at(v.rel(hi)) - l).max(1), 18);
            self.solid(
                p,
                if selected {
                    self.tint(38)
                } else {
                    self.tint(18)
                },
            );
            self.solid(
                r(l, p.y, p.w, 1),
                if selected { self.accent } else { self.p.dim },
            );
            if !selected {
                self.hit(p, ("part", i))
            }
        }
        let l = overview.at(v.start / c.d);
        let end = overview.at((v.start + v.span) / c.d).max(l + 3);
        for t in [overview.y, overview.y + 8] {
            self.solid(r(l, t, end - l, 1), self.p.dim)
        }
        for k in [l, end] {
            self.solid(r(k, overview.y, 2, 9), self.p.ink)
        }
        self.solid(
            r(overview.at(c.time / c.d), overview.y - 1, 2, 11),
            self.accent,
        );
        let fraction = v.rel(c.time);
        if (0.0..=1.0).contains(&fraction) {
            let x = rail.at(fraction);
            self.solid(r(x - 1, rail.y - 4, 2, 27), self.p.ink);
            self.poly(x, rail.y - 6, &[(-5, 0), (5, 0), (0, 6)], self.p.ink)
        }
        for (i, t) in [a, b].into_iter().enumerate() {
            let pos = v.rel(t);
            if !(-1e-8..=1.00000001).contains(&pos) {
                continue;
            }
            let x = rail.at(pos) + if i == 0 { -5 } else { 5 };
            self.rounded(r(x - 5, rail.y - 1, 10, 20), self.accent, 5);
            self.solid(r(x - 1, rail.y + 4, 2, 10), self.tint(18));
            self.hit(r(x - 6, rail.y - 4, 12, 26), ("handle", i))
        }
        if s.hover.0 == "rail" && s.drag.is_none() {
            let x = s.cursor.0;
            self.solid(r(x, rail.y, 1, 18), self.p.dim);
            self.rounded(r((x - 56).clamp(4, w - 116), y + 34, 112, 25), self.p.bg, 6);
            self.text(
                r((x - 56).clamp(4, w - 116), y + 34, 112, 25),
                &fmt(v.time(rail.frac(x))),
                self.accent,
                2,
                true,
            )
        }
        self.solid(r(18, y + 106, w - 36, 1), self.p.line);
        let row = y + 114;
        self.text(
            r(17, row, 95, 40),
            &format!("Clips  {}", s.clips.len()),
            self.p.dim,
            1,
            false,
        );
        let slots = ((w - 405) / 175).max(1) as usize;
        s.first = s.first.min(s.clips.len().saturating_sub(slots));
        for (i, n) in s.clips.iter().enumerate().skip(s.first).take(slots) {
            let x = 100 + (i - s.first) as i32 * 176;
            let p = r(x, row, 170, 44);
            self.button(p, "", ("clip", i), if i == s.index { 2 } else { 0 });
            if let Some(img) = &n.thumb {
                self.image(r(x + 4, row + 4, 55, 36), img)
            }
            self.text(
                r(x + 66, row + 3, 98, 18),
                n.meta["name"].as_str().unwrap(),
                self.p.ink,
                3,
                false,
            );
            self.text(
                r(x + 66, row + 22, 98, 17),
                &format!("{:.2} s", n.kept()),
                self.p.dim,
                2,
                false,
            )
        }
        for (i, (t, act)) in [("Move", "earlier"), ("Move", "later"), ("Remove", "remove")]
            .into_iter()
            .enumerate()
        {
            self.button(
                r(
                    w - 295 + i as i32 * 88,
                    row + 7,
                    if i == 2 { 105 } else { 86 },
                    30,
                ),
                t,
                (act, 0),
                3,
            )
        }
    }

    fn modal(&mut self, s: &App, w: i32, h: i32) {
        self.hits.clear();
        let x = w / 2 - 238;
        let height = if s.modal == "settings" { 582 } else { 248 };
        let y = (h - height) / 2;
        self.atlas.dim(self.dc, 0, 0, w, h);
        self.rounded(
            r(x - 1, y - 1, 478, height + 2),
            mix(self.p.panel, self.p.ink, 20),
            30,
        );
        self.rounded(r(x, y, 476, height), self.p.panel, 28);
        self.logo(x + 23, y + 19);
        let title = match s.modal {
            "settings" => "Settings",
            "about" => "About Splice Edit",
            "trust" => "Use a local build",
            "message" if s.exported.is_some() => "Export complete",
            "message" => "Export",
            k => k,
        };
        self.text(r(x + 66, y + 12, 338, 42), title, self.p.ink, 4, false);
        self.button(r(x + 423, y + 15, 33, 31), "", ("close", 1), 0);
        self.solid(r(x + 20, y + 63, 436, 1), self.p.line);
        match s.modal {
            "settings" => {
                self.text(r(x + 24, y + 78, 130, 26), "Theme", self.p.ink, 1, false);
                self.aligned(
                    r(x + 160, y + 78, 292, 26),
                    "Auto follows Windows",
                    self.p.dim,
                    3,
                    DT_RIGHT,
                );
                for (i, label) in crate::app::THEMES.iter().enumerate() {
                    self.button(
                        r(x + 24 + i as i32 * 145, y + 110, 138, 36),
                        label,
                        ("theme", i),
                        if i == s.theme { 2 } else { 0 },
                    );
                }
                let y = y + 84;
                self.text(
                    r(x + 24, y + 78, 200, 26),
                    "Accent color",
                    self.p.ink,
                    1,
                    false,
                );
                self.aligned(
                    r(x + 226, y + 78, 226, 26),
                    if s.custom.is_some() {
                        "Custom"
                    } else {
                        ACCENTS[s.accent].0
                    },
                    self.accent,
                    1,
                    DT_RIGHT,
                );
                for (i, (_, color)) in ACCENTS.iter().enumerate() {
                    let l = x + 22 + i as i32 * 55;
                    let t = y + 113;
                    let act = ("accent", i);
                    if s.custom.is_none() && s.accent == i || self.hover == act {
                        self.rounded(
                            r(l, t, 44, 44),
                            if s.custom.is_none() && i == s.accent {
                                self.accent
                            } else {
                                self.p.dim
                            },
                            44,
                        );
                        self.rounded(r(l + 2, t + 2, 40, 40), self.p.panel, 40);
                    }
                    self.rounded(r(l + 6, t + 6, 32, 32), *color, 32);
                    if s.custom.is_none() && i == s.accent {
                        self.rounded(r(l + 17, t + 17, 10, 10), DARK.bg, 10);
                    }
                    self.hit(r(l, t, 44, 44), act);
                }
                let top = y + 168;
                self.button(r(x + 24, top, 150, 36), "", ("picker", 0), 0);
                self.rounded(r(x + 36, top + 7, 22, 22), self.p.dim, 22);
                self.rounded(r(x + 37, top + 8, 20, 20), s.color(), 20);
                self.text(r(x + 66, top, 105, 36), "Pick color", self.p.ink, 1, false);
                let field = r(x + 184, top, 152, 36);
                let focused = s.hex.is_some();
                let border = if focused || self.hover.0 == "hex" {
                    self.accent
                } else {
                    self.p.line
                };
                self.rounded(field, border, 14);
                self.rounded(r(field.x + 1, top + 1, 150, 34), self.p.bg, 12);
                let code = s
                    .hex
                    .clone()
                    .unwrap_or_else(|| format!("{:06X}", s.color()));
                let label = if focused && s.hex_error {
                    "Use #RRGGBB".to_owned()
                } else {
                    format!("#{code}")
                };
                if focused && s.replace {
                    self.rounded(r(field.x + 26, top + 5, 100, 26), self.tint(20), 8);
                }
                self.text(
                    field,
                    &label,
                    if focused { self.accent } else { self.p.ink },
                    2,
                    true,
                );
                if focused && !s.replace && !s.hex_error {
                    let mut size = SIZE::default();
                    unsafe {
                        GetTextExtentPoint32W(
                            self.dc,
                            wide(&label).as_ptr(),
                            label.len() as i32,
                            &mut size,
                        );
                    }
                    self.solid(r(field.x + 78 + size.cx / 2, top + 9, 1, 18), self.accent);
                }
                self.hit(field, ("hex", 0));
                if focused {
                    self.button(r(x + 346, top, 106, 36), "Apply", ("applyhex", 0), 2);
                } else {
                    self.text(r(x + 346, top, 106, 36), "Hex code", self.p.dim, 3, true);
                }
                let y = y + 56;
                self.text(
                    r(x + 24, y + 170, 220, 26),
                    "Text size",
                    self.p.ink,
                    1,
                    false,
                );
                for (i, label) in ["Small", "Standard", "Large"].iter().enumerate() {
                    self.button(
                        r(x + 24 + i as i32 * 145, y + 202, 138, 36),
                        label,
                        ("font", i),
                        if i as i32 == 1 + s.font_delta / 2 {
                            2
                        } else {
                            0
                        },
                    );
                }
                let y = y + 80;
                self.solid(r(x + 24, y + 174, 428, 1), self.p.line);
                self.label(x + 24, y + 186, 300, "Preferences");
                self.button(
                    r(x + 24, y + 219, 428, 36),
                    "Automatically update FFmpeg on startup",
                    ("preference", s.auto as usize),
                    if s.auto { 2 } else { 0 },
                );
                self.button(
                    r(x + 24, y + 263, 428, 36),
                    "Show confirmation after export",
                    ("export_popup", (!s.quiet_export) as usize),
                    if !s.quiet_export { 2 } else { 0 },
                );
                let y = y + 44;
                if s.appearance_error {
                    self.text(
                        r(x + 24, y + 268, 325, 32),
                        "Settings saved for this session only.",
                        self.p.dim,
                        3,
                        false,
                    );
                }
                self.button(r(x + 362, y + 268, 90, 32), "Done", ("close", 0), 1);
            }
            "about" => {
                self.text(
                    r(x + 24, y + 75, 430, 27),
                    concat!(
                        "Splice Edit  ",
                        env!("CARGO_PKG_VERSION"),
                        "    /    Native Windows x64"
                    ),
                    self.p.dim,
                    0,
                    false,
                );
                self.text(
                    r(x + 24, y + 112, 250, 33),
                    &format!(
                        "FFmpeg   {}",
                        if s.version.is_empty() {
                            "Not installed"
                        } else {
                            s.version.split('-').next().unwrap()
                        }
                    ),
                    self.p.ink,
                    if s.version.is_empty() { 1 } else { 4 },
                    false,
                );
                let label = if s.version.is_empty() {
                    "Install FFmpeg".into()
                } else if !s.candidate.is_empty() {
                    format!("Install {}", s.candidate)
                } else {
                    "Check for updates".into()
                };
                self.button(r(x + 272, y + 111, 180, 36), &label, ("check", 0), 1);
                self.text(r(x + 24, y + 157, 427, 30), &s.status, self.p.dim, 0, false);
                self.button(
                    r(x + 23, y + 198, 172, 30),
                    "Use local build…",
                    ("update", 0),
                    0,
                );
                self.button(
                    r(x + 210, y + 198, 120, 30),
                    "Icon license",
                    ("license", 0),
                    3,
                );
                self.button(
                    r(x + 333, y + 198, 119, 30),
                    "Font license",
                    ("license", 1),
                    3,
                );
            }
            "trust" | "message" => {
                let trust = s.modal == "trust";
                if !trust && s.exported.is_some() {
                    self.button(r(x + 24, y + 194, 164, 32), "Open folder", ("folder", 0), 0);
                }
                let msg = if trust {
                    "Select only a trusted FFmpeg executable. It will run immediately."
                } else {
                    &s.status
                };
                unsafe {
                    SelectObject(self.dc, self.fonts[0]);
                    SetTextColor(self.dc, rgb(self.p.ink));
                    DrawTextW(
                        self.dc,
                        wide(msg).as_ptr(),
                        -1,
                        &mut rect(r(x + 24, y + 78, 428, 99)),
                        DT_WORDBREAK | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                }
                self.button(
                    r(x + 320, y + 194, 130, 32),
                    if trust { "Choose file" } else { "Done" },
                    (if trust { "trusted" } else { "close" }, 0),
                    1,
                )
            }
            _ => {
                self.rounded(r(x + 24, y + 84, 428, 50), self.p.bg, 10);
                self.text(
                    r(x + 34, y + 84, 400, 50),
                    &format!("{}│", s.input),
                    if s.replace { self.accent } else { self.p.ink },
                    4,
                    false,
                );
                self.text(
                    r(x + 24, y + 145, 425, 28),
                    if s.status == crate::app::HELP {
                        "Type a value and press Enter. Esc cancels."
                    } else {
                        &s.status
                    },
                    self.p.dim,
                    0,
                    false,
                );
                self.button(r(x + 240, y + 194, 100, 32), "Cancel", ("close", 0), 0);
                self.button(r(x + 348, y + 194, 100, 32), "Apply", ("ok", 0), 1)
            }
        }
    }
    fn render(&mut self, s: &mut App, w: i32, h: i32) {
        self.solid(r(0, 0, w, h), self.p.bg);
        let has = !s.clips.is_empty();
        if s.full && has {
            s.stage = r(0, 0, w, h);
            self.video(s, s.stage);
            self.button(r(w - 115, 10, 100, 28), "Exit  Esc", ("full", 0), 0);
            return;
        }
        self.solid(r(0, 0, w, 54), self.p.panel);
        self.logo(18, 12);
        self.text(r(55, 4, 142, 45), "Splice Edit", self.p.ink, 4, false);
        let footer = h - 29;
        if !has {
            self.welcome(w, h);
            self.button(r(w - 125, 11, 107, 32), "Settings", ("settings", 0), 0)
        } else {
            self.button(r(202, 11, 113, 32), "Add clips", ("open", 0), 0);
            self.button(r(330, 11, 82, 32), "Undo", ("undo", 0), 3);
            self.button(r(414, 11, 82, 32), "Redo", ("redo", 0), 3);
            self.button(r(w - 278, 11, 107, 32), "Settings", ("settings", 0), 3);
            self.button(r(w - 158, 10, 140, 34), "Export MP4", ("save", 0), 1);
            let y = footer - 175;
            let main = w - 292;
            self.atlas.draw(self.dc, Film, 15, 63, self.p.dim);
            let c = &s.clips[s.index];
            self.text(
                r(43, 55, main - 365, 36),
                c.meta["name"].as_str().unwrap(),
                self.p.ink,
                1,
                false,
            );
            self.text(
                r(main - 324, 55, 192, 36),
                &format!("{} × {}   /   {} fps", c.w, c.h, c.fps),
                self.p.dim,
                3,
                true,
            );
            self.button(r(main - 129, 60, 28, 26), "", ("zoom-", 0), 0);
            self.button(
                r(main - 99, 60, 56, 26),
                &if c.zoom == 1. {
                    "Fit".into()
                } else {
                    format!("{:.0}%", 100. * c.zoom)
                },
                ("zoom", 0),
                4,
            );
            self.button(r(main - 41, 60, 28, 26), "", ("zoom+", 0), 0);
            s.stage = r(0, 92, main, y - 142);
            self.video(s, s.stage);
            self.button(r(14, y - 40, 121, 29), &fmt(c.time), ("Jump to time", 0), 2);
            self.text(
                r(144, y - 40, 124, 29),
                &format!("/ {}", fmt(c.d)),
                self.p.dim,
                2,
                false,
            );
            let l = (main / 2 - 111).max(264);
            for (i, (t, a)) in [
                ("", "stop"),
                ("", "prev"),
                ("", "play"),
                ("", "next"),
                ("", "mute"),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    r(l + i as i32 * 46, y - 44, 38, 38),
                    t,
                    (
                        a,
                        if (i == 2 && s.playing) || (i == 4 && s.mute) {
                            3
                        } else {
                            2
                        },
                    ),
                    if i == 2 { 1 } else { 3 },
                )
            }
            self.button(r(main - 115, y - 41, 101, 32), "Expand", ("full", 0), 3);
            self.inspector(s, main, y);
            self.timeline(s, w, y);
        }
        self.solid(r(0, footer, w, 29), self.p.footer);
        self.rounded(
            r(16, footer + 11, 7, 7),
            if s.busy.is_empty() {
                self.p.success
            } else {
                self.accent
            },
            7,
        );
        let tip = match s.hover {
            ("prev", 0) => "Move In one frame earlier    Shift + Left",
            ("next", 0) => "Move In one frame later    Shift + Right",
            ("prev", 1) => "Move Out one frame earlier    Ctrl + Left",
            ("next", 1) => "Move Out one frame later    Ctrl + Right",
            ("prev", _) => "Previous frame    Left",
            ("next", _) => "Next frame    Right",
            ("play", _) => "Play or pause    Space",
            ("mute", _) => "Mute preview audio    M",
            ("stop", _) => "Return to the beginning    Home",
            ("fitrange", _) => "Fit the selected range to the timeline    F",
            ("fit", _) => "Show the whole clip    0",
            ("z+", _) => "Zoom timeline in    +",
            ("z-", _) => "Zoom timeline out    −",
            ("rail", _) | ("overview", _) => {
                "Scroll to zoom   •   Shift + scroll to pan   •   Drag the lower bar to navigate"
            }
            ("picture", _) => "Drag to crop   •   Scroll to zoom   •   Right-drag to pan",
            ("add", _) => "Set Out, then seek to another start point and add a range    N",
            ("Jump to time", _) => "Jump to a timestamp or enter seconds    G",
            _ => &s.status,
        };
        self.text(
            r(
                32,
                footer,
                w - if s.exported.is_some() { 340 } else { 195 },
                29,
            ),
            if s.busy.is_empty() && s.status == crate::app::HELP {
                tip
            } else {
                &s.status
            },
            self.p.dim,
            3,
            false,
        );
        if s.busy.is_empty() && s.exported.is_some() {
            self.button(
                r(w - 300, footer + 2, 146, 25),
                "Open folder",
                ("folder", 0),
                3,
            );
        }
        if s.busy == "save" {
            self.solid(r(0, footer, (w as f64 * s.progress) as i32, 3), self.accent);
            self.button(
                r(w - 184, footer + 2, 176, 25),
                "Cancel export",
                ("cancel", 0),
                2,
            )
        } else {
            self.button(
                r(w - 184, footer + 2, 176, 25),
                "About Splice Edit",
                ("about", 0),
                3,
            )
        }
        if !s.modal.is_empty() {
            self.modal(s, w, h)
        }
    }
}
pub struct Surface {
    atlas: Atlas,
    dc: HDC,
    buf: HBITMAP,
    old: HGDIOBJ,
    fonts: [HFONT; 6],
    w: i32,
    h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
            DeleteObject(self.buf);
            for f in self.fonts {
                DeleteObject(f);
            }
        }
    }
}
// Private family names prevent collisions with any installed Inter version.
pub struct Fonts([HANDLE; 2]);
impl Fonts {
    pub fn load() -> Self {
        let files: [&[u8]; 2] = [
            include_bytes!("Regular.ttf"),
            include_bytes!("SemiBold.ttf"),
        ];
        Self(files.map(|file| unsafe {
            let mut count = 0;
            AddFontMemResourceEx(
                file.as_ptr().cast(),
                file.len() as u32,
                null_mut(),
                &mut count,
            )
        }))
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for handle in self.0 {
            if !handle.is_null() {
                unsafe {
                    RemoveFontMemResourceEx(handle);
                }
            }
        }
    }
}
#[test]
fn private_faces() {
    unsafe {
        let _fonts = Fonts::load();
        let dc = CreateCompatibleDC(null_mut());
        for name in ["Splice Text", "Splice Strong"] {
            let font = CreateFontW(
                -14,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                CLEARTYPE_QUALITY.into(),
                0,
                wide(name).as_ptr(),
            );
            let old = SelectObject(dc, font);
            let mut actual = [0u16; 64];
            GetTextFaceW(dc, 64, actual.as_mut_ptr());
            SelectObject(dc, old);
            DeleteObject(font);
            assert!(actual.starts_with(&wide(name)));
        }
        DeleteDC(dc);
    }
}
pub fn draw(hwnd: HWND, s: &mut App) {
    // All GDI handles belong to this UI thread. Restore selected objects before deletion.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut bounds = RECT::default();
        GetClientRect(hwnd, &mut bounds);
        let (w, h) = (bounds.right, bounds.bottom);
        if w < 1 || h < 1 {
            EndPaint(hwnd, &ps);
            return;
        }
        let mut p = if s.light { LIGHT } else { DARK };
        let guide = if s.custom.is_some() {
            readable(s.color(), false)
        } else {
            s.color()
        };
        let accent = if s.custom.is_some() {
            readable(s.color(), s.light)
        } else if s.light {
            LIGHT_ACCENTS[s.accent]
        } else {
            guide
        };
        let primary = s.custom.unwrap_or(accent);
        if s.custom.is_some() {
            p.contrast = if luminance(primary) > 0.179 {
                0
            } else {
                0xffffff
            };
        }
        if s.surface.as_ref().is_none_or(|b| b.w != w || b.h != h) {
            let mem = CreateCompatibleDC(dc);
            let buf = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(mem, buf);
            SelectObject(mem, GetStockObject(DC_BRUSH));
            SelectObject(mem, GetStockObject(NULL_PEN));
            SetBkMode(mem, TRANSPARENT as i32);

            let fonts = [
                (15, 400),
                (14, 600),
                (14, 400),
                (13, 400),
                (22, 650),
                (32, 650),
            ]
            .map(|(height, weight)| {
                CreateFontW(
                    -(height
                        + if height == 14 && weight == 400 {
                            s.font_delta.clamp(-1, 1)
                        } else {
                            s.font_delta
                        }),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    CLEARTYPE_QUALITY.into(),
                    0,
                    wide(if weight >= 600 {
                        "Splice Strong"
                    } else {
                        "Splice Text"
                    })
                    .as_ptr(),
                )
            });
            s.surface = Some(Surface {
                atlas: Atlas::new(mem, [p.ink, p.dim, accent, p.contrast]),
                dc: mem,
                buf,
                old,
                fonts,
                w,
                h,
            });
        }
        let b = s.surface.take().unwrap();
        let mem = b.dc;
        let fonts = b.fonts;
        let mut graphics = null_mut();
        GdipCreateFromHDC(mem, &mut graphics);
        GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias8x8);
        GdipSetPixelOffsetMode(graphics, PixelOffsetModeHalf);
        let mut canvas = Canvas {
            graphics,
            p,
            primary,
            guide,
            accent,
            atlas: &b.atlas,
            dc: mem,
            fonts,
            hits: std::mem::take(&mut s.hits),
            hover: s.hover,
        };
        canvas.hits.clear();
        canvas.render(s, w, h);
        GdipDeleteGraphics(graphics);
        s.hits = canvas.hits;
        s.surface = Some(b);
        BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        EndPaint(hwnd, &ps);
    }
}
