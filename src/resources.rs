//! Resource files that people share on plugin sites: brushes, palettes, LUTs and curves.

use crate::effects::{each, from_hsv, Input};
use crate::image::{be16, be32};
use crate::paint::Tip;
use crate::raster::{alpha, argb, blue, green, red};
use std::rc::Rc;

fn tip(name: String, w: i32, h: i32, cover: Vec<u8>, spacing: f32) -> Tip {
    Tip { name, w, h, cover: Rc::new(cover), spacing: spacing.max(1.0).min(1000.0) }
}

fn tip_size_ok(w: i64, h: i64) -> bool {
    w > 0 && h > 0 && w <= 8192 && h <= 8192
}

/// Reads a bitmap in an `.abr`: raw, or packed a row at a time.
fn abr_bitmap(d: &[u8], at: usize, w: usize, h: usize, depth: u32, packed: bool) -> Option<Vec<u8>> {
    let step = if depth == 16 { 2 } else { 1 };
    let n = w * step;
    let mut raw = Vec::with_capacity(n * h);
    if !packed {
        raw.extend_from_slice(d.get(at..at + n * h)?);
    } else {
        let mut p = at + h * 2;
        for y in 0..h {
            let end = (p + be16(d, at + y * 2) as usize).min(d.len());
            while p < end && raw.len() < n * (y + 1) {
                let c = d[p] as i8 as i32;
                p += 1;
                if c >= 0 {
                    let k = c as usize + 1;
                    raw.extend_from_slice(d.get(p..p + k)?);
                    p += k;
                } else if c != -128 {
                    let v = *d.get(p)?;
                    p += 1;
                    for _ in 0..1 - c {
                        raw.push(v);
                    }
                }
            }
            p = end;
            raw.resize(n * (y + 1), 0);
        }
    }
    if step == 1 {
        return Some(raw);
    }
    Some(raw.chunks(2).map(|v| v[0]).collect())
}

/// Photoshop brushes, versions 1, 2, 6, 7 and 10. Only sampled tips are read, not computed ones.
pub fn load_abr(name: &str, d: &[u8]) -> Result<Vec<Tip>, String> {
    let mut all = Vec::new();
    let version = be16(d, 0);
    if version == 1 || version == 2 {
        let count = be16(d, 2);
        let mut at = 4;
        for k in 0..count {
            if at + 6 > d.len() {
                break;
            }
            let kind = be16(d, at);
            let end = at + 6 + be32(d, at + 2) as usize;
            if kind == 2 {
                let mut p = at + 10;
                let spacing = be16(d, p) as f32;
                p += 2;
                if version == 2 {
                    p += 4 + be32(d, p) as usize * 2;
                }
                p += 1 + 8;
                let (top, left, bottom, right) = (be32(d, p), be32(d, p + 4), be32(d, p + 8), be32(d, p + 12));
                let (w, h) = (right as i64 - left as i64, bottom as i64 - top as i64);
                if tip_size_ok(w, h) && p + 19 <= d.len() {
                    if let Some(c) = abr_bitmap(d, p + 19, w as usize, h as usize, be16(d, p + 16), d[p + 18] == 1) {
                        all.push(tip(format!("{} {}", name, k + 1), w as i32, h as i32, c, spacing));
                    }
                }
            }
            at = end;
        }
    } else if version == 6 || version == 7 || version == 10 {
        let skip = if be16(d, 2) == 1 { 47 } else { 301 };
        let mut at = 4;
        while at + 12 <= d.len() && d[at..].starts_with(b"8BIM") {
            let n = be32(d, at + 8) as usize;
            let end = (at + 12 + n).min(d.len());
            if &d[at + 4..at + 8] == b"samp" {
                let mut p = at + 12;
                while p + 4 < end {
                    let size = (be32(d, p) as usize + 3) / 4 * 4;
                    let q = p + 4 + skip;
                    let (top, left, bottom, right) = (be32(d, q), be32(d, q + 4), be32(d, q + 8), be32(d, q + 12));
                    let (w, h) = (right as i64 - left as i64, bottom as i64 - top as i64);
                    if tip_size_ok(w, h) && q + 19 <= d.len() {
                        if let Some(c) = abr_bitmap(d, q + 19, w as usize, h as usize, be16(d, q + 16), d[q + 18] == 1) {
                            all.push(tip(format!("{} {}", name, all.len() + 1), w as i32, h as i32, c, 25.0));
                        }
                    }
                    p += 4 + size;
                }
            }
            at = end;
        }
    } else {
        return Err(format!("Version {} of Photoshop's brushes isn't supported.", version));
    }
    if all.is_empty() { Err(String::from("It has no sampled brushes.")) } else { Ok(all) }
}

/// GIMP brushes. A coloured one becomes its alpha.
pub fn load_gbr(name: &str, d: &[u8]) -> Result<Tip, String> {
    let bad = || String::from("It isn't a GIMP brush.");
    let head = be32(d, 0) as usize;
    let version = be32(d, 4);
    let (w, h, bytes) = (be32(d, 8) as i64, be32(d, 12) as i64, be32(d, 16) as usize);
    if !tip_size_ok(w, h) || !(bytes == 1 || bytes == 4) || head < 20 || version > 3 {
        return Err(bad());
    }
    let n = w as usize * h as usize;
    let px = d.get(head..head + n * bytes).ok_or_else(bad)?;
    let cover = if bytes == 1 { px.to_vec() } else { px.chunks(4).map(|p| p[3]).collect() };
    let spacing = if version >= 2 { be32(d, 24) as f32 } else { 25.0 };
    Ok(tip(String::from(name), w as i32, h as i32, cover, spacing))
}

/// A picture as a brush: its alpha if it has any, or else its darkness.
pub fn tip_from_image(name: &str, i: &crate::image::Image) -> Result<Tip, String> {
    if !tip_size_ok(i.w as i64, i.h as i64) {
        return Err(String::from("It's too large for a brush."));
    }
    let clear = i.px.iter().any(|p| alpha(*p) < 255);
    let cover = i
        .px
        .iter()
        .map(|p| if clear { alpha(*p) as u8 } else { 255 - ((red(*p) * 299 + green(*p) * 587 + blue(*p) * 114) / 1000) as u8 })
        .collect();
    Ok(tip(String::from(name), i.w, i.h, cover, 15.0))
}

pub struct Palette {
    pub name: String,
    pub colors: Vec<u32>,
}

/// paint.net's `.txt` (AARRGGBB lines), GIMP's `.gpl`, and lists of `#rrggbb`.
pub fn load_palette_text(name: &str, text: &str) -> Result<Palette, String> {
    let mut colors = Vec::new();
    let gimp = text.starts_with("GIMP Palette");
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if gimp {
            let v: Vec<u32> = line.split_whitespace().take(3).filter_map(|t| t.parse::<u32>().ok()).collect();
            if v.len() == 3 && v.iter().all(|c| *c < 256) {
                colors.push(argb(255, v[0], v[1], v[2]));
            }
        } else {
            match crate::theme::parse_hex(line) {
                Some(c) => colors.push(c),
                None => return Err(String::from("It isn't a palette.")),
            }
        }
    }
    if colors.is_empty() { Err(String::from("It has no colours.")) } else { Ok(Palette { name: String::from(name), colors }) }
}

/// Photoshop's `.aco` swatches and `.act` colour tables.
pub fn load_palette_binary(name: &str, d: &[u8], table: bool) -> Result<Palette, String> {
    let mut colors = Vec::new();
    if table {
        if d.len() < 768 {
            return Err(String::from("It isn't a colour table."));
        }
        let n = if d.len() >= 772 { be16(d, 768).min(256) as usize } else { 256 };
        for i in 0..n {
            colors.push(argb(255, d[i * 3] as u32, d[i * 3 + 1] as u32, d[i * 3 + 2] as u32));
        }
    } else {
        let n = be16(d, 2) as usize;
        if be16(d, 0) != 1 {
            return Err(String::from("Only swatches that start with version 1 are supported."));
        }
        for i in 0..n {
            let p = 4 + i * 10;
            if p + 10 > d.len() {
                break;
            }
            let (a, b, c, k) = (be16(d, p + 2), be16(d, p + 4), be16(d, p + 6), be16(d, p + 8));
            match be16(d, p) {
                0 => colors.push(argb(255, a >> 8, b >> 8, c >> 8)),
                1 => colors.push(from_hsv(a as f32 * 360.0 / 65535.0, b as f32 / 65535.0, c as f32 / 65535.0)),
                2 => colors.push(argb(255, a * (k / 256) / 65280, b * (k / 256) / 65280, c * (k / 256) / 65280)),
                8 => {
                    let g = 255 - a.min(10000) * 255 / 10000;
                    colors.push(argb(255, g, g, g));
                }
                _ => {}
            }
        }
    }
    if colors.is_empty() { Err(String::from("It has no colours.")) } else { Ok(Palette { name: String::from(name), colors }) }
}

/// A `.cube` look-up table, as Photoshop, Resolve and most LUT packs use.
pub struct Lut {
    size: usize,
    cube: bool,
    low: [f32; 3],
    high: [f32; 3],
    data: Vec<[f32; 3]>,
}

pub fn load_cube(text: &str) -> Result<Lut, String> {
    let mut l = Lut { size: 0, cube: false, low: [0.0; 3], high: [1.0; 3], data: Vec::new() };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("TITLE") {
            continue;
        }
        let word = line.split_whitespace().next().unwrap_or("");
        let v: Vec<f32> = line.split_whitespace().filter_map(|t| t.parse::<f32>().ok()).filter(|f| f.is_finite()).collect();
        match word {
            "LUT_3D_SIZE" | "LUT_1D_SIZE" => {
                l.cube = word == "LUT_3D_SIZE";
                l.size = if v.is_empty() { 0 } else { v[0] as usize };
                if l.size < 2 || l.size > if l.cube { 256 } else { 65536 } {
                    return Err(String::from("Its size isn't supported."));
                }
            }
            "DOMAIN_MIN" if v.len() == 3 => l.low = [v[0], v[1], v[2]],
            "DOMAIN_MAX" if v.len() == 3 => l.high = [v[0], v[1], v[2]],
            _ => {
                if v.len() == 3 {
                    l.data.push([v[0], v[1], v[2]]);
                }
            }
        }
    }
    let need = if l.cube { l.size * l.size * l.size } else { l.size };
    if l.size == 0 || l.data.len() != need {
        return Err(String::from("It isn't a complete .cube table."));
    }
    Ok(l)
}

impl Lut {
    pub fn run(&self, amount: f32, i: &Input) -> Vec<u32> {
        let n = self.size;
        let t = (amount * 2.55).max(0.0).min(255.0) as u32;
        each(i, |_, _, p| {
            let c = [red(p) as f32 / 255.0, green(p) as f32 / 255.0, blue(p) as f32 / 255.0];
            let mut at = [0usize; 3];
            let mut f = [0.0f32; 3];
            for k in 0..3 {
                let v = ((c[k] - self.low[k]) / (self.high[k] - self.low[k]).max(0.0001)).max(0.0).min(1.0) * (n - 1) as f32;
                at[k] = (v as usize).min(n - 2);
                f[k] = v - at[k] as f32;
            }
            let mut o = [0.0f32; 3];
            if self.cube {
                for q in 0..8usize {
                    let (x, y, z) = (q & 1, q >> 1 & 1, q >> 2);
                    let pick = |k: usize, d: usize| if d == 1 { f[k] } else { 1.0 - f[k] };
                    let part = pick(0, x) * pick(1, y) * pick(2, z);
                    let d = &self.data[((at[2] + z) * n + at[1] + y) * n + at[0] + x];
                    for k in 0..3 {
                        o[k] += d[k] * part;
                    }
                }
            } else {
                for k in 0..3 {
                    o[k] = self.data[at[k]][k] * (1.0 - f[k]) + self.data[at[k] + 1][k] * f[k];
                }
            }
            let q = |v: f32| (v.max(0.0).min(1.0) * 255.0 + 0.5) as u32;
            crate::raster::mix(p, argb(alpha(p), q(o[0]), q(o[1]), q(o[2])), t)
        })
    }
}

/// Photoshop's `.acv` curves, worked out for each of 256 levels of red, green and blue.
pub struct Curves {
    tables: Vec<Vec<u32>>,
}

fn spline(points: &[(f32, f32)]) -> Vec<u32> {
    let n = points.len();
    let mut m = vec![0.0f32; n];
    let mut u = vec![0.0f32; n];
    for i in 1..n.saturating_sub(1) {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let s = (b.0 - a.0) / (c.0 - a.0);
        let p = s * m[i - 1] + 2.0;
        m[i] = (s - 1.0) / p;
        let d = (c.1 - b.1) / (c.0 - b.0) - (b.1 - a.1) / (b.0 - a.0);
        u[i] = (6.0 * d / (c.0 - a.0) - s * u[i - 1]) / p;
    }
    for i in (0..n.saturating_sub(1)).rev() {
        m[i] = m[i] * m[i + 1] + u[i];
    }
    let mut out = Vec::with_capacity(256);
    for x in 0..256 {
        let x = x as f32;
        let v = if x <= points[0].0 {
            points[0].1
        } else if x >= points[n - 1].0 {
            points[n - 1].1
        } else {
            let mut k = 0;
            while points[k + 1].0 < x {
                k += 1;
            }
            let (p, q) = (points[k], points[k + 1]);
            let h = q.0 - p.0;
            let (a, b) = ((q.0 - x) / h, (x - p.0) / h);
            a * p.1 + b * q.1 + ((a * a * a - a) * m[k] + (b * b * b - b) * m[k + 1]) * h * h / 6.0
        };
        out.push(v.max(0.0).min(255.0).round() as u32);
    }
    out
}

pub fn load_acv(d: &[u8]) -> Result<Curves, String> {
    let bad = || String::from("It isn't a curves file.");
    let version = be16(d, 0);
    if version != 4 && version != 1 {
        return Err(bad());
    }
    let count = be16(d, 2) as usize;
    let mut at = 4;
    let mut curves = Vec::new();
    for _ in 0..count.min(4) {
        let n = be16(d, at) as usize;
        at += 2;
        if n < 2 || n > 19 || at + n * 4 > d.len() {
            return Err(bad());
        }
        let mut points: Vec<(f32, f32)> = Vec::new();
        for _ in 0..n {
            let p = (be16(d, at + 2) as f32, be16(d, at) as f32);
            let rises = match points.last() {
                Some(l) => p.0 > l.0,
                None => true,
            };
            if rises {
                points.push(p);
            }
            at += 4;
        }
        if points.len() < 2 {
            return Err(bad());
        }
        curves.push(spline(&points));
    }
    if curves.is_empty() {
        return Err(bad());
    }
    // The first curve covers all three channels, and applies after each one's own.
    let mut tables = Vec::new();
    for k in 1..4 {
        let mut t = Vec::with_capacity(256);
        for x in 0..256 {
            let v = if k < curves.len() { curves[k][x] as usize } else { x };
            t.push(curves[0][v]);
        }
        tables.push(t);
    }
    Ok(Curves { tables })
}

impl Curves {
    pub fn run(&self, amount: f32, i: &Input) -> Vec<u32> {
        let t = (amount * 2.55).max(0.0).min(255.0) as u32;
        each(i, |_, _, p| {
            let q = argb(alpha(p), self.tables[0][red(p) as usize], self.tables[1][green(p) as usize], self.tables[2][blue(p) as usize]);
            crate::raster::mix(p, q, t)
        })
    }
}
