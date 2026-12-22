//! A TrueType reader: outlines, metrics and a cache of rendered glyphs.

use crate::raster::{rasterize, Canvas, Mask, Path, Rect};
use std::collections::HashMap;

pub fn base64(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for &c in text.as_bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 255) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

struct Glyph {
    mask: Mask,
    advance: f32,
}

pub struct Font {
    data: Vec<u8>,
    glyf: usize,
    loca: usize,
    hmtx: usize,
    cmap: usize,
    cmap_format: u32,
    long_loca: bool,
    glyphs: usize,
    metrics: usize,
    units: f32,
    ascent: f32,
    descent: f32,
    cache: HashMap<u64, Glyph>,
}

impl Font {
    // Reading past the end gives 0, so a damaged font draws badly but never panics.
    fn u8(&self, at: usize) -> u32 {
        if at < self.data.len() { self.data[at] as u32 } else { 0 }
    }
    fn u16(&self, at: usize) -> u32 {
        (self.u8(at) << 8) | self.u8(at + 1)
    }
    fn i16(&self, at: usize) -> i32 {
        self.u16(at) as u16 as i16 as i32
    }
    fn u32(&self, at: usize) -> u32 {
        (self.u16(at) << 16) | self.u16(at + 2)
    }

    pub fn parse(data: Vec<u8>) -> Option<Font> {
        let mut f = Font {
            data,
            glyf: 0,
            loca: 0,
            hmtx: 0,
            cmap: 0,
            cmap_format: 0,
            long_loca: false,
            glyphs: 0,
            metrics: 0,
            units: 1000.0,
            ascent: 0.0,
            descent: 0.0,
            cache: HashMap::new(),
        };
        let (mut head, mut hhea, mut maxp, mut cmap) = (0, 0, 0, 0);
        let count = f.u16(4) as usize;
        for i in 0..count {
            let at = 12 + i * 16;
            let off = f.u32(at + 8) as usize;
            match f.u32(at) {
                0x6865_6164 => head = off,
                0x6868_6561 => hhea = off,
                0x6d61_7870 => maxp = off,
                0x636d_6170 => cmap = off,
                0x676c_7966 => f.glyf = off,
                0x6c6f_6361 => f.loca = off,
                0x686d_7478 => f.hmtx = off,
                _ => {}
            }
        }
        if head == 0 || hhea == 0 || maxp == 0 || cmap == 0 || f.glyf == 0 || f.loca == 0 || f.hmtx == 0 {
            return None;
        }
        f.units = (f.u16(head + 18) as f32).max(16.0);
        f.long_loca = f.u16(head + 50) != 0;
        f.ascent = f.i16(hhea + 4) as f32;
        f.descent = f.i16(hhea + 6) as f32;
        f.metrics = (f.u16(hhea + 34) as usize).max(1);
        f.glyphs = f.u16(maxp + 4) as usize;
        let tables = f.u16(cmap + 2) as usize;
        for i in 0..tables {
            let sub = cmap + f.u32(cmap + 4 + i * 8 + 4) as usize;
            let format = f.u16(sub);
            if (format == 4 && f.cmap_format == 0) || format == 12 {
                f.cmap = sub;
                f.cmap_format = format;
            }
        }
        if f.cmap_format == 0 { None } else { Some(f) }
    }

    fn glyph_of(&self, c: u32) -> usize {
        let t = self.cmap;
        if self.cmap_format == 12 {
            let n = self.u32(t + 12) as usize;
            for i in 0..n.min(20000) {
                let g = t + 16 + i * 12;
                let (a, b) = (self.u32(g), self.u32(g + 4));
                if c >= a && c <= b {
                    return (self.u32(g + 8) + c - a) as usize;
                }
            }
            return 0;
        }
        let segs = self.u16(t + 6) as usize / 2;
        for i in 0..segs {
            let end = self.u16(t + 14 + i * 2);
            if c > end {
                continue;
            }
            let start = self.u16(t + 16 + segs * 2 + i * 2);
            if c < start {
                return 0;
            }
            let delta = self.u16(t + 16 + segs * 4 + i * 2);
            let at = t + 16 + segs * 6 + i * 2;
            let off = self.u16(at) as usize;
            if off == 0 {
                return ((c + delta) & 0xffff) as usize;
            }
            let g = self.u16(at + off + (c - start) as usize * 2);
            return if g == 0 { 0 } else { ((g + delta) & 0xffff) as usize };
        }
        0
    }

    fn advance_of(&self, g: usize) -> f32 {
        self.u16(self.hmtx + g.min(self.metrics - 1) * 4) as f32
    }

    /// Adds a glyph's outline, in font units with y up, through the matrix `m`.
    fn outline(&self, g: usize, m: [f32; 6], path: &mut Path, depth: i32) {
        if g >= self.glyphs || depth > 5 {
            return;
        }
        let (a, b) = if self.long_loca {
            (self.u32(self.loca + g * 4) as usize, self.u32(self.loca + g * 4 + 4) as usize)
        } else {
            (self.u16(self.loca + g * 2) as usize * 2, self.u16(self.loca + g * 2 + 2) as usize * 2)
        };
        if b <= a {
            return;
        }
        let t = self.glyf + a;
        let contours = self.i16(t);
        let mut p = t + 10;
        if contours < 0 {
            loop {
                let flags = self.u16(p);
                let child = self.u16(p + 2) as usize;
                p += 4;
                let (dx, dy);
                if flags & 1 != 0 {
                    dx = self.i16(p) as f32;
                    dy = self.i16(p + 2) as f32;
                    p += 4;
                } else {
                    dx = self.u8(p) as u8 as i8 as f32;
                    dy = self.u8(p + 1) as u8 as i8 as f32;
                    p += 2;
                }
                let mut s = [1.0f32, 0.0, 0.0, 1.0];
                let f = |at: usize| self.i16(at) as f32 / 16384.0;
                if flags & 8 != 0 {
                    s[0] = f(p);
                    s[3] = s[0];
                    p += 2;
                } else if flags & 0x40 != 0 {
                    s[0] = f(p);
                    s[3] = f(p + 2);
                    p += 4;
                } else if flags & 0x80 != 0 {
                    s = [f(p), f(p + 2), f(p + 4), f(p + 6)];
                    p += 8;
                }
                let n = [
                    m[0] * s[0] + m[2] * s[1],
                    m[1] * s[0] + m[3] * s[1],
                    m[0] * s[2] + m[2] * s[3],
                    m[1] * s[2] + m[3] * s[3],
                    m[0] * dx + m[2] * dy + m[4],
                    m[1] * dx + m[3] * dy + m[5],
                ];
                self.outline(child, n, path, depth + 1);
                if flags & 0x20 == 0 || p >= self.data.len() {
                    break;
                }
            }
            return;
        }
        let contours = contours as usize;
        let mut ends = Vec::new();
        for i in 0..contours {
            ends.push(self.u16(p + i * 2) as usize);
        }
        let points = match ends.last() {
            Some(e) => e + 1,
            None => return,
        };
        p += contours * 2;
        p += 2 + self.u16(p) as usize;
        let mut flags = Vec::with_capacity(points);
        while flags.len() < points {
            let f = self.u8(p);
            p += 1;
            flags.push(f);
            if f & 8 != 0 {
                let n = self.u8(p);
                p += 1;
                for _ in 0..n {
                    flags.push(f);
                }
            }
        }
        let mut xs = Vec::with_capacity(points);
        let mut v = 0;
        for i in 0..points {
            if flags[i] & 2 != 0 {
                let d = self.u8(p) as i32;
                p += 1;
                v += if flags[i] & 16 != 0 { d } else { -d };
            } else if flags[i] & 16 == 0 {
                v += self.i16(p);
                p += 2;
            }
            xs.push(v);
        }
        v = 0;
        let mut pts: Vec<(f32, f32, bool)> = Vec::with_capacity(points);
        for i in 0..points {
            if flags[i] & 4 != 0 {
                let d = self.u8(p) as i32;
                p += 1;
                v += if flags[i] & 32 != 0 { d } else { -d };
            } else if flags[i] & 32 == 0 {
                v += self.i16(p);
                p += 2;
            }
            let (x, y) = (xs[i] as f32, v as f32);
            pts.push((m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5], flags[i] & 1 != 0));
        }
        let mut start = 0;
        for end in ends {
            if end < start || end >= points {
                return;
            }
            let n = end - start + 1;
            if n >= 2 {
                let first = pts[start];
                let last = pts[end];
                let origin = if first.2 {
                    (first.0, first.1)
                } else if last.2 {
                    (last.0, last.1)
                } else {
                    ((first.0 + last.0) / 2.0, (first.1 + last.1) / 2.0)
                };
                path.move_to(origin.0, origin.1);
                let mut held: Option<(f32, f32)> = None;
                for k in 0..n {
                    let q = pts[start + k];
                    if q.2 {
                        match held {
                            Some(c) => path.quad_to(c.0, c.1, q.0, q.1),
                            None => path.line_to(q.0, q.1),
                        }
                        held = None;
                    } else {
                        if let Some(c) = held {
                            path.quad_to(c.0, c.1, (c.0 + q.0) / 2.0, (c.1 + q.1) / 2.0);
                        }
                        held = Some((q.0, q.1));
                    }
                }
                if let Some(c) = held {
                    path.quad_to(c.0, c.1, origin.0, origin.1);
                }
            }
            start = end + 1;
        }
    }

    pub fn text_path(&self, text: &str, size: f32, x: f32, y: f32) -> Path {
        let s = size / self.units;
        let mut path = Path::new();
        let mut pen = x;
        for c in text.chars() {
            let g = self.glyph_of(c as u32);
            self.outline(g, [s, 0.0, 0.0, -s, pen, y], &mut path, 0);
            pen += self.advance_of(g) * s;
        }
        path
    }

    pub fn width(&self, text: &str, size: f32) -> f32 {
        let mut w = 0.0;
        for c in text.chars() {
            w += self.advance_of(self.glyph_of(c as u32));
        }
        w * size / self.units
    }

    pub fn line_height(&self, size: f32) -> f32 {
        (self.ascent - self.descent) * size / self.units
    }
    pub fn ascent(&self, size: f32) -> f32 {
        self.ascent * size / self.units
    }

    /// Draws one line of text with its baseline at `y`, and returns where it ends.
    pub fn draw(&mut self, to: &mut Canvas, text: &str, size: f32, x: f32, y: i32, color: u32) -> f32 {
        // From here on, all of it is in pixels.
        let size = size * to.scale;
        let y = (y as f32 * to.scale).round() as i32;
        let clip = to.clip_pixels();
        let mut pen = x * to.scale;
        let s = size / self.units;
        for c in text.chars() {
            let whole = pen.floor();
            let part = ((pen - whole) * 4.0) as i32;
            let key = (c as u64) << 24 | ((size * 4.0) as u64) << 4 | part as u64;
            if !self.cache.contains_key(&key) {
                let g = self.glyph_of(c as u32);
                let mut path = Path::new();
                self.outline(g, [s, 0.0, 0.0, -s, part as f32 / 4.0, 0.0], &mut path, 0);
                let mask = rasterize(&path, &Rect::new(-400, -400, 800, 800));
                let advance = self.advance_of(g) * s;
                self.cache.insert(key, Glyph { mask, advance });
            }
            if let Some(g) = self.cache.get(&key) {
                let r = g.mask.rect;
                for gy in 0..r.h {
                    let py = y + r.y + gy;
                    if py < clip.y || py >= clip.bottom() {
                        continue;
                    }
                    for gx in 0..r.w {
                        let px = whole as i32 + r.x + gx;
                        if px < clip.x || px >= clip.right() {
                            continue;
                        }
                        let cover = g.mask.cover[(gy * r.w + gx) as usize] as u32;
                        if cover != 0 {
                            let at = py as usize * to.w as usize + px as usize;
                            to.px[at] = crate::raster::over(to.px[at], color, cover);
                        }
                    }
                }
                pen += g.advance;
            }
        }
        pen / to.scale
    }
}

/// The interface's two weights: Segoe UI where Windows has it, and otherwise the embedded Open Sans.
pub struct Fonts {
    pub regular: Font,
    pub bold: Font,
}

impl Fonts {
    pub fn load() -> Fonts {
        let pick = |file: &str, built_in: &str| -> Font {
            if let Ok(data) = std::fs::read(format!("{}/{}", crate::system::windows_fonts(), file)) {
                if let Some(f) = Font::parse(data) {
                    return f;
                }
            }
            Font::parse(base64(built_in)).expect("the embedded font is damaged")
        };
        Fonts {
            regular: pick("segoeui.ttf", include_str!("../assets/fonts/OpenSans-Regular.ttf.b64")),
            bold: pick("seguisb.ttf", include_str!("../assets/fonts/OpenSans-Semibold.ttf.b64")),
        }
    }
}
