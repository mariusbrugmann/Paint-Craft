//! What the tools do to pixels: strokes, fills, gradients, shapes and selections.

use crate::doc::Doc;
use crate::raster::{alpha, blue, div255, green, mix, over, rasterize, red, with_alpha, Path, Rect};
use std::rc::Rc;

/// A brush's tip, from a file. A round brush has none.
#[derive(Clone)]
pub struct Tip {
    pub name: String,
    pub w: i32,
    pub h: i32,
    pub cover: Rc<Vec<u8>>,
    /// The distance between dabs, in percent of the size.
    pub spacing: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ink {
    Color(u32),
    Erase,
    /// Copies from this far away.
    Clone(i32, i32),
}

/// A stroke in progress. Its coverage is gathered in one mask and laid over the pixels from before,
/// so a stroke that crosses itself stays even.
pub struct Stroke {
    pub before: Rc<Vec<u32>>,
    mask: Vec<u8>,
    pub area: Rect,
    last: (f32, f32),
    left: f32,
    pub size: f32,
    pub hardness: f32,
    pub hard_edge: bool,
    pub ink: Ink,
    pub tip: Option<Tip>,
}

impl Stroke {
    pub fn new(doc: &Doc, size: f32, hardness: f32, hard_edge: bool, ink: Ink, tip: Option<Tip>, x: f32, y: f32) -> Stroke {
        Stroke {
            before: doc.layers[doc.active].px.clone(),
            mask: vec![0; doc.w as usize * doc.h as usize],
            area: Rect::empty(),
            last: (x, y),
            left: 0.0,
            size: if size >= 1.0 { size } else { 1.0 },
            hardness,
            hard_edge,
            ink,
            tip,
        }
    }

    pub fn to(&mut self, doc: &mut Doc, x: f32, y: f32) {
        let (ax, ay) = self.last;
        self.last = (x, y);
        let r = self.size / 2.0;
        let reach = r + 2.0;
        let hit = Rect::new(
            (ax.min(x) - reach).floor() as i32,
            (ay.min(y) - reach).floor() as i32,
            ((ax - x).abs() + reach * 2.0) as i32 + 3,
            ((ay - y).abs() + reach * 2.0) as i32 + 3,
        )
        .intersect(&doc.bounds());
        if self.tip.is_some() {
            self.dabs(doc, ax, ay, x, y);
        } else {
            self.capsule(doc.w, hit, ax, ay, x, y);
        }
        if !hit.is_empty() {
            self.area = self.area.union(&hit);
            self.lay(doc, hit);
        }
    }

    /// A round brush covers all that is within its radius of the line just drawn.
    fn capsule(&mut self, w: i32, hit: Rect, ax: f32, ay: f32, bx: f32, by: f32) {
        let r = self.size / 2.0;
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let inner = r * self.hardness;
        let soft = (r - inner).max(1.0);
        for y in hit.y..hit.bottom() {
            let py = y as f32 + 0.5 - ay;
            for x in hit.x..hit.right() {
                let px = x as f32 + 0.5 - ax;
                let t = if len2 > 0.0 { ((px * dx + py * dy) / len2).max(0.0).min(1.0) } else { 0.0 };
                let (ex, ey) = (px - dx * t, py - dy * t);
                let d2 = ex * ex + ey * ey;
                if d2 > (r + 1.0) * (r + 1.0) {
                    continue;
                }
                let d = d2.sqrt();
                let c = if self.hard_edge {
                    if d <= r.max(0.71) { 1.0 } else { 0.0 }
                } else if self.hardness > 0.98 {
                    (r + 0.5 - d).max(0.0).min(1.0)
                } else {
                    let v = ((r + 0.5 - d) / (soft + 0.5)).max(0.0).min(1.0);
                    v * v * (3.0 - 2.0 * v)
                };
                let c = (c * 255.0) as u8;
                let i = (y * w + x) as usize;
                if c > self.mask[i] {
                    self.mask[i] = c;
                }
            }
        }
    }

    fn dabs(&mut self, doc: &Doc, ax: f32, ay: f32, bx: f32, by: f32) {
        let tip = match &self.tip {
            Some(t) => t.clone(),
            None => return,
        };
        let len = ((bx - ax) * (bx - ax) + (by - ay) * (by - ay)).sqrt();
        let step = (self.size * tip.spacing / 100.0).max(1.0);
        let mut at = self.left;
        let scale = self.size / tip.w.max(tip.h) as f32;
        let (tw, th) = (tip.w as f32 * scale, tip.h as f32 * scale);
        while at <= len {
            let t = if len > 0.0 { at / len } else { 0.0 };
            let (cx, cy) = (ax + (bx - ax) * t - tw / 2.0, ay + (by - ay) * t - th / 2.0);
            let r = Rect::new(cx.floor() as i32, cy.floor() as i32, tw as i32 + 2, th as i32 + 2).intersect(&doc.bounds());
            for y in r.y..r.bottom() {
                for x in r.x..r.right() {
                    // Averages the part of the tip under this pixel.
                    let x0 = ((x as f32 - cx) / scale).max(0.0) as i32;
                    let y0 = ((y as f32 - cy) / scale).max(0.0) as i32;
                    let x1 = (((x as f32 + 1.0 - cx) / scale).ceil() as i32).min(tip.w).min(x0 + 8);
                    let y1 = (((y as f32 + 1.0 - cy) / scale).ceil() as i32).min(tip.h).min(y0 + 8);
                    if x1 <= x0 || y1 <= y0 {
                        continue;
                    }
                    let mut sum = 0u32;
                    for v in y0..y1 {
                        for u in x0..x1 {
                            sum += tip.cover[(v * tip.w + u) as usize] as u32;
                        }
                    }
                    let c = sum / ((x1 - x0) * (y1 - y0)) as u32;
                    let i = (y * doc.w + x) as usize;
                    let m = self.mask[i] as u32;
                    self.mask[i] = (m + div255((255 - m) * c)) as u8;
                }
            }
            at += step;
        }
        self.left = at - len;
    }

    fn lay(&self, doc: &mut Doc, r: Rect) {
        let w = doc.w;
        let h = doc.h;
        let selection = doc.selection.clone();
        let px = doc.layers[doc.active].edit();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = (y * w + x) as usize;
                let mut m = self.mask[i] as u32;
                if m == 0 {
                    continue;
                }
                if let Some(s) = &selection {
                    m = div255(m * s.mask[i] as u32);
                }
                let old = self.before[i];
                px[i] = match self.ink {
                    Ink::Color(c) => over(old, c, m),
                    Ink::Erase => with_alpha(old, div255(alpha(old) * (255 - m))),
                    Ink::Clone(dx, dy) => {
                        let (sx, sy) = (x + dx, y + dy);
                        if sx < 0 || sy < 0 || sx >= w || sy >= h { old } else { over(old, self.before[(sy * w + sx) as usize], m) }
                    }
                };
            }
        }
        doc.touch(r);
    }
}

fn near(a: u32, b: u32, tolerance: u32) -> bool {
    if alpha(a) == 0 && alpha(b) == 0 {
        return true;
    }
    let d = |x: u32, y: u32| x.max(y) - x.min(y);
    d(alpha(a), alpha(b)) <= tolerance && d(red(a), red(b)) <= tolerance && d(green(a), green(b)) <= tolerance && d(blue(a), blue(b)) <= tolerance
}

/// Everything like the pixel at `x`, `y`: joined to it, or anywhere.
pub fn similar(px: &[u32], w: i32, h: i32, x: i32, y: i32, tolerance: u32, joined: bool) -> Vec<u8> {
    let mut mask = vec![0u8; px.len()];
    if x < 0 || y < 0 || x >= w || y >= h {
        return mask;
    }
    let want = px[(y * w + x) as usize];
    if !joined {
        for i in 0..px.len() {
            if near(px[i], want, tolerance) {
                mask[i] = 255;
            }
        }
        return mask;
    }
    let mut todo = vec![(x, y)];
    while let Some((x, y)) = todo.pop() {
        let row = (y * w) as usize;
        if mask[row + x as usize] != 0 {
            continue;
        }
        let fits = |mask: &[u8], x: i32, y: i32| {
            let i = (y * w + x) as usize;
            mask[i] == 0 && near(px[i], want, tolerance)
        };
        let mut a = x;
        while a > 0 && fits(&mask, a - 1, y) {
            a -= 1;
        }
        let mut b = x;
        while b + 1 < w && fits(&mask, b + 1, y) {
            b += 1;
        }
        mask[row + a as usize..row + b as usize + 1].fill(255);
        for ny in [y - 1, y + 1] {
            if ny < 0 || ny >= h {
                continue;
            }
            let mut inside = false;
            for nx in a..=b {
                let f = fits(&mask, nx, ny);
                if f && !inside {
                    todo.push((nx, ny));
                }
                inside = f;
            }
        }
    }
    mask
}

/// How a new selection joins the one that was there.
pub fn combine(old: Option<&Vec<u8>>, new: Vec<u8>, add: bool, remove: bool) -> Vec<u8> {
    let mut new = new;
    if let Some(o) = old {
        for i in 0..new.len() {
            if add {
                new[i] = new[i].max(o[i]);
            } else if remove {
                new[i] = o[i].min(255 - new[i]);
            }
        }
    }
    new
}

pub fn path_mask(path: &Path, w: i32, h: i32) -> Vec<u8> {
    let mut out = vec![0u8; w as usize * h as usize];
    let m = rasterize(path, &Rect::new(0, 0, w, h));
    for y in 0..m.rect.h {
        let from = (y * m.rect.w) as usize;
        let to = ((y + m.rect.y) * w + m.rect.x) as usize;
        out[to..to + m.rect.w as usize].copy_from_slice(&m.cover[from..from + m.rect.w as usize]);
    }
    out
}

/// Lays colours over `before` where the mask covers, and only in `area`.
pub fn lay_mask(doc: &mut Doc, before: &Rc<Vec<u32>>, mask: &[u8], area: Rect, color: u32) {
    let r = area.intersect(&doc.bounds());
    let w = doc.w;
    let selection = doc.selection.clone();
    let px = doc.layers[doc.active].edit();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let i = (y * w + x) as usize;
            let mut m = mask[i] as u32;
            if let Some(s) = &selection {
                m = div255(m * s.mask[i] as u32);
            }
            px[i] = over(before[i], color, m);
        }
    }
    doc.touch(r);
}

/// Draws a path over `before`, without a mask as large as the picture.
pub fn lay_path(doc: &mut Doc, path: &Path, color: u32) -> Rect {
    let m = rasterize(path, &doc.bounds());
    let r = m.rect;
    let w = doc.w;
    let selection = doc.selection.clone();
    let px = doc.layers[doc.active].edit();
    for y in 0..r.h {
        for x in 0..r.w {
            let i = ((y + r.y) * w + x + r.x) as usize;
            let mut c = m.cover[(y * r.w + x) as usize] as u32;
            if let Some(s) = &selection {
                c = div255(c * s.mask[i] as u32);
            }
            px[i] = over(px[i], color, c);
        }
    }
    doc.touch(r);
    r
}

/// Puts back a part of the active layer.
pub fn restore(doc: &mut Doc, before: &Rc<Vec<u32>>, area: Rect) {
    let r = area.intersect(&doc.bounds());
    let w = doc.w;
    let px = doc.layers[doc.active].edit();
    for y in r.y..r.bottom() {
        let at = (y * w + r.x) as usize;
        px[at..at + r.w as usize].copy_from_slice(&before[at..at + r.w as usize]);
    }
    doc.touch(r);
}

pub fn gradient(doc: &mut Doc, before: &Rc<Vec<u32>>, kind: usize, a: (f32, f32), b: (f32, f32), from: u32, to: u32) {
    let r = doc.selected_bounds();
    let w = doc.w as usize;
    let selection = doc.selection.clone();
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dy * dy).max(0.01);
    let len = len2.sqrt();
    let before = &before[..];
    let covered: Option<&[u8]> = match &selection {
        Some(s) => Some(&s.mask[..]),
        None => None,
    };
    let (x0, x1) = (r.x as usize, r.right() as usize);
    let px = doc.layers[doc.active].edit();
    crate::par::rows(&mut px[r.y as usize * w..r.bottom() as usize * w], w, |i, row| {
        let y = r.y as usize + i;
        for x in x0..x1 {
            let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
            let t = match kind {
                1 => (px * px + py * py).sqrt() / len,
                2 => (((px * dx + py * dy) / len2).abs() + ((px * dy - py * dx) / len2).abs()).min(1.0),
                3 => {
                    let v = ((py * dx - px * dy).atan2(px * dx + py * dy) / 3.1415927).abs();
                    v
                }
                _ => (px * dx + py * dy) / len2,
            };
            let c = mix(from, to, (t.max(0.0).min(1.0) * 255.0 + 0.5) as u32);
            let k = y * w + x;
            let m = match covered {
                Some(s) => s[k] as u32,
                None => 255,
            };
            row[x] = over(before[k], c, m);
        }
    });
    doc.touch(r);
}
