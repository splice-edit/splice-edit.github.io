use super::*;
use crate::preview::Frame;
#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn inside(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn frac(self, x: i32) -> f64 {
        ((x - self.x) as f64 / self.w.max(1) as f64).clamp(0., 1.)
    }
    pub fn at(self, k: f64) -> i32 {
        self.x + (k.clamp(0., 1.) * self.w as f64).round() as i32
    }
}
pub fn fmt(t: f64) -> String {
    let v = (t * 1000.).round() as u64;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        v / 3600000,
        v / 60000 % 60,
        v / 1000 % 60,
        v % 1000
    )
}
pub fn parse_time(s: &str) -> Option<f64> {
    let mut t = 0.;
    let items: Vec<_> = s.split(':').collect();
    if items.len() > 3 {
        return None;
    }
    for (i, p) in items.iter().enumerate() {
        let n = p.parse::<f64>().ok()?;
        if !n.is_finite() || n < 0. || i > 0 && n >= 60. || i + 1 < items.len() && n.fract() != 0. {
            return None;
        }
        t = t * 60. + n
    }
    Some(t)
}
#[derive(Clone, Copy)]
pub struct View {
    pub start: f64,
    pub span: f64,
    pub duration: f64,
    pub min: f64,
}
impl View {
    pub fn new(d: f64, fps: f64) -> Self {
        Self {
            start: 0.,
            span: d,
            duration: d,
            min: (8. / fps).min(d),
        }
    }
    pub fn set(&mut self, x: f64, w: f64) {
        self.span = w.clamp(self.min, self.duration);
        self.start = x.clamp(0., self.duration - self.span)
    }
    pub fn zoom(&mut self, f: f64, pos: f64) {
        let w = (self.span * f).clamp(self.min, self.duration);
        self.set(self.start + (self.span - w) * pos, w)
    }
    pub fn fit(&mut self, (a, b): (f64, f64)) {
        let w = ((b - a) * 1.12).max(self.min);
        self.set((a + b - w) / 2., w)
    }
    pub fn rel(self, t: f64) -> f64 {
        (t - self.start) / self.span
    }
    pub fn time(self, k: f64) -> f64 {
        (self.start + k * self.span).clamp(0., self.duration)
    }
    pub fn reveal(&mut self, t: f64) {
        if !(0.0..=1.0).contains(&self.rel(t)) {
            self.set(t - self.span * 0.25, self.span)
        }
    }
}
#[derive(Clone)]
pub struct Edits {
    pub parts: Vec<(f64, f64)>,
    pub active: usize,
    pub crop: Rect,
    pub ratio: usize,
    pub rot: i32,
    pub fx: bool,
    pub fy: bool,
}
pub struct Clip {
    pub meta: V,
    pub w: i32,
    pub h: i32,
    pub d: f64,
    pub fps: f64,
    pub time: f64,
    pub view: View,
    pub edit: Edits,
    pub zoom: f64,
    pub center: (f64, f64),
    pub undo: Vec<Edits>,
    pub redo: Vec<Edits>,
    pub times: Vec<f64>,
    pub thumb: Option<Frame>,
}
pub const RATIOS: [(&str, i32, i32); 5] = [
    ("Free", 0, 0),
    ("1:1", 1, 1),
    ("16:9", 16, 9),
    ("9:16", 9, 16),
    ("4:3", 4, 3),
];
impl Clip {
    pub fn new(meta: V) -> Self {
        let w = meta["w"].as_i64().unwrap() as i32;
        let h = meta["h"].as_i64().unwrap() as i32;
        let fps = meta["fps"].as_f64().unwrap_or(30.).clamp(0.01, 1000.);
        let d = meta["d"].as_f64().unwrap();
        Self {
            meta,
            w,
            h,
            d,
            fps,
            time: 0.,
            view: View::new(d, fps),
            edit: Edits {
                parts: vec![(0., d)],
                active: 0,
                crop: r(0, 0, w, h),
                ratio: 0,
                rot: 0,
                fx: false,
                fy: false,
            },
            zoom: 1.,
            center: (0.5, 0.5),
            undo: vec![],
            redo: vec![],
            times: vec![],
            thumb: None,
        }
    }
    pub fn checkpoint(&mut self) {
        if self.undo.len() >= 60 {
            self.undo.remove(0);
        }
        self.undo.push(self.edit.clone());
        self.redo.clear()
    }
    pub fn history(&mut self, back: bool) {
        let (src, dst) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(v) = src.pop() {
            dst.push(std::mem::replace(&mut self.edit, v));
            self.focus(1.);
            self.select(self.edit.active)
        }
    }
    pub fn range(&self) -> (f64, f64) {
        self.edit.parts[self.edit.active]
    }
    pub fn kept(&self) -> f64 {
        self.edit.parts.iter().map(|p| p.1 - p.0).sum()
    }
    pub fn select(&mut self, i: usize) {
        self.edit.active = i;
        self.seek(self.range().0)
    }
    pub fn seek(&mut self, t: f64) {
        self.time = t.clamp(0., self.d);
        self.view.reveal(self.time)
    }
    pub fn trim(&mut self, k: usize, t: f64) -> bool {
        let i = self.edit.active;
        let (a, b) = self.range();
        let lo = if i == 0 { 0. } else { self.edit.parts[i - 1].1 };
        let hi = self.edit.parts.get(i + 1).map_or(self.d, |p| p.0);
        if t < lo - 1e-7 || t > hi + 1e-7 || if k == 0 { t >= b } else { t <= a } {
            return false;
        }
        let t = t.clamp(lo, hi);
        self.edit.parts[i] = if k == 0 { (t, b) } else { (a, t) };
        self.seek(t);
        true
    }
    pub fn add(&mut self) -> bool {
        let mut gaps = vec![];
        let mut last = 0.;
        for (i, &(a, b)) in self
            .edit
            .parts
            .iter()
            .chain(std::iter::once(&(self.d, self.d)))
            .enumerate()
        {
            if a - last + 1e-7 >= 1. / self.fps {
                gaps.push((i, last, a))
            }
            last = b
        }
        let Some(&(i, lo, hi)) = gaps
            .iter()
            .find(|p| self.time >= p.1 && self.time <= p.2 - 1. / self.fps)
            .or_else(|| gaps.iter().find(|p| p.0 > self.edit.active))
            .or(gaps.first())
        else {
            return false;
        };
        let (a, b) = self.range();
        let start = if self.time >= lo && self.time <= hi - 1. / self.fps {
            self.time
        } else {
            lo
        };
        let end = if start > lo {
            (start + b - a).min(hi)
        } else {
            hi
        };
        self.checkpoint();
        self.edit.parts.insert(i, (start, end));
        self.select(i);
        true
    }
    pub fn remove(&mut self) {
        self.checkpoint();
        let i = self.edit.active;
        self.edit.parts.remove(i);
        if self.edit.parts.is_empty() {
            self.edit.parts.push((0., self.d))
        }
        self.select(i.min(self.edit.parts.len() - 1))
    }
    pub fn output(&self) -> Vec<V> {
        let e = &self.edit;
        let p = e.crop;
        let (ow, oh) = if e.rot % 2 == 0 {
            (p.w, p.h)
        } else {
            (p.h, p.w)
        };
        e.parts.iter().map(|&(a,b)|{
 let mut v=self.meta.clone();
 for (k,val)in json!({"a":a,"b":b,"crop":p.w!=self.w||p.h!=self.h,"cw":p.w,"ch":p.h,"x":p.x,"y":p.y,"ow":ow,"oh":oh,"r":e.rot,"hflip":e.fx,"vflip":e.fy}).as_object().unwrap(){v[k]=val.clone()}v
 }).collect()
    }
    pub fn ratio(&mut self, i: usize) {
        self.edit.ratio = i;
        let (_, w, h) = RATIOS[i];
        if w == 0 {
            return;
        }
        let mut n = (self.w / w).min(self.h / h);
        if n > 1 {
            n -= n % 2
        }
        if n > 0 {
            self.edit.crop = r((self.w - n * w) / 2, (self.h - n * h) / 2, n * w, n * h)
        }
    }
    pub fn resize(&mut self, mut p: Rect, vertical: bool) {
        let (_, rw, rh) = RATIOS[self.edit.ratio];
        if rw > 0 {
            let n = if vertical {
                p.h as f64 / rh as f64
            } else {
                p.w as f64 / rw as f64
            };
            let n = n.round().max(1.) as i32;
            p.w = n.min(self.w / rw).min(self.h / rh) * rw;
            p.h = p.w / rw * rh
        }
        p.w = p.w.clamp(1, self.w);
        p.h = p.h.clamp(1, self.h);
        p.x = p.x.clamp(0, self.w - p.w);
        p.y = p.y.clamp(0, self.h - p.h);
        self.edit.crop = p
    }
    pub fn normalized(&self, x: i32, y: i32) -> (f64, f64) {
        let (mut u, mut v) = (x as f64 / self.w as f64, y as f64 / self.h as f64);
        for _ in 0..self.edit.rot {
            (u, v) = (1. - v, u)
        }
        (
            if self.edit.fx { 1. - u } else { u },
            if self.edit.fy { 1. - v } else { v },
        )
    }
    pub fn inverse(&self, p: Rect, x: i32, y: i32) -> (i32, i32) {
        let (mut u, mut v) = (
            p.frac(x),
            ((y - p.y) as f64 / p.h.max(1) as f64).clamp(0., 1.),
        );
        if self.edit.fx {
            u = 1. - u
        }
        if self.edit.fy {
            v = 1. - v
        }
        for _ in 0..self.edit.rot {
            (u, v) = (v, 1. - u)
        }
        (
            (u * self.w as f64).round() as i32,
            (v * self.h as f64).round() as i32,
        )
    }
    pub fn focus(&mut self, z: f64) {
        self.zoom = z.clamp(1., 16.);
        let p = self.edit.crop;
        self.center = if self.zoom == 1. {
            (0.5, 0.5)
        } else {
            self.normalized(p.x + p.w / 2, p.y + p.h / 2)
        }
    }
    pub fn picture(&self, stage: Rect) -> Rect {
        let (w, h) = if self.edit.rot % 2 == 0 {
            (self.w, self.h)
        } else {
            (self.h, self.w)
        };
        let f =
            self.zoom * ((stage.w - 24) as f64 / w as f64).min((stage.h - 24) as f64 / h as f64);
        let (w, h) = (
            (w as f64 * f).round().max(1.) as i32,
            (h as f64 * f).round().max(1.) as i32,
        );
        r(
            stage.x + stage.w / 2 - (self.center.0 * w as f64) as i32,
            stage.y + stage.h / 2 - (self.center.1 * h as f64) as i32,
            w,
            h,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_clip() {
        let mut v = View::new(14400., 30.);
        for _ in 0..20 {
            v.zoom(0.5, 0.75);
            assert!((v.time(0.75) - 10800.).abs() < 1e-6)
        }
        assert_eq!(v.span, 8. / 30.);
        v.set(14400., v.span);
        assert_eq!(v.time(1.), 14400.);
        v.fit((30., 40.));
        assert!(v.rel(30.) > 0. && v.rel(40.) < 1.)
    }
    #[test]
    fn sequence() {
        let mut c = Clip::new(json!({"w":1920,"h":1080,"d":100,"fps":30}));
        assert!(c.trim(1, 10.));
        c.seek(30.);
        assert!(c.add());
        c.seek(80.);
        assert!(c.add());
        assert_eq!(c.edit.parts, [(0., 10.), (30., 40.), (80., 90.)]);
        assert_eq!(c.kept(), 30.);
        assert!(!c.trim(0, 39.));
        c.remove();
        c.history(true);
        assert_eq!(c.output().len(), 3)
    }
}
