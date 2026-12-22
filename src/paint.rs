//! What the tools do to pixels: fills, gradients, shapes and selections. Strokes are in `brush.rs`.

use crate::doc::Doc;
use crate::raster::{alpha, argb, blue, div255, green, mix, over, rasterize, red, Mask, Path, Rect};
use std::rc::Rc;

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

/// Draws a path over what is there, without a mask as large as the picture.
pub fn lay_path(doc: &mut Doc, path: &Path, color: u32) -> Rect {
    let m = rasterize(path, &doc.bounds());
    lay_cover(doc, &m, color)
}

pub fn lay_cover(doc: &mut Doc, m: &Mask, color: u32) -> Rect {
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

/// Takes back a part of what changed in `area`, so that `opacity` of 255 of it stays.
pub fn fade(doc: &mut Doc, before: &Rc<Vec<u32>>, area: Rect, opacity: u32) {
    let r = area.intersect(&doc.bounds());
    let w = doc.w;
    let px = doc.layers[doc.active].edit();
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            let i = (y * w + x) as usize;
            let (a, b) = (before[i], px[i]);
            if a != b {
                // Weighed by alpha, so that clear pixels don't add their colour.
                let (p, q) = (alpha(a) * (255 - opacity), alpha(b) * opacity);
                let all = p + q;
                let ch = |c: u32, d: u32| if all == 0 { 0 } else { (c * p + d * q + all / 2) / all };
                px[i] = argb(div255(all), ch(red(a), red(b)), ch(green(a), green(b)), ch(blue(a), blue(b)));
            }
        }
    }
    doc.touch(r);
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
