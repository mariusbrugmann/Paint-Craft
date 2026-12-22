//! Pictures in memory, and the PNG and BMP files that hold them.

use crate::deflate::{adler, deflate, inflate, Crc};
use crate::raster::{alpha, argb, blue, green, red};

pub struct Image {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// The largest picture that Paint-Craft opens: 256 megapixels, or 1 GiB a layer.
pub const MAX_PIXELS: u64 = 1 << 28;

pub fn size_ok(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= 65535 && h <= 65535 && w as u64 * h as u64 <= MAX_PIXELS
}

pub fn be32(d: &[u8], at: usize) -> u32 {
    if at + 4 > d.len() {
        return 0;
    }
    (d[at] as u32) << 24 | (d[at + 1] as u32) << 16 | (d[at + 2] as u32) << 8 | d[at + 3] as u32
}
pub fn be16(d: &[u8], at: usize) -> u32 {
    if at + 2 > d.len() { 0 } else { (d[at] as u32) << 8 | d[at + 1] as u32 }
}
pub fn le16(d: &[u8], at: usize) -> u32 {
    if at + 2 > d.len() { 0 } else { (d[at + 1] as u32) << 8 | d[at] as u32 }
}
pub fn le32(d: &[u8], at: usize) -> u32 {
    le16(d, at) | le16(d, at + 2) << 16
}

fn paeth(a: i32, b: i32, c: i32) -> i32 {
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

pub fn decode(data: &[u8]) -> Result<Image, String> {
    if data.starts_with(b"\x89PNG") {
        return decode_png(data);
    }
    if data.starts_with(b"BM") {
        return decode_bmp(data);
    }
    if data.starts_with(b"\xff\xd8") {
        return crate::jpeg::decode(data);
    }
    Err(String::from("This isn't a PNG, JPEG, BMP or OpenRaster file."))
}

pub fn decode_png(d: &[u8]) -> Result<Image, String> {
    let bad = || String::from("This PNG file is damaged.");
    let (w, h) = (be32(d, 16), be32(d, 20));
    if d.len() < 33 || !size_ok(w, h) {
        return Err(bad());
    }
    let depth = d[24] as usize;
    let kind = d[25];
    let interlaced = d[28] == 1;
    let channels = match kind {
        0 | 3 => 1usize,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(bad()),
    };
    if !(depth == 8 || depth == 16 || (channels == 1 && (depth == 1 || depth == 2 || depth == 4))) {
        return Err(bad());
    }
    let mut packed = Vec::new();
    let mut palette = vec![0xff00_0000u32; 256];
    let mut key: Option<(u32, u32, u32)> = None;
    let mut at = 8;
    while at + 12 <= d.len() {
        let n = be32(d, at) as usize;
        if n > d.len() || at + 12 + n > d.len() {
            break;
        }
        let body = &d[at + 8..at + 8 + n];
        let name = &d[at + 4..at + 8];
        if name == b"IDAT" {
            packed.extend_from_slice(body);
        } else if name == b"PLTE" {
            for i in 0..(n / 3).min(256) {
                palette[i] = argb(alpha(palette[i]), body[i * 3] as u32, body[i * 3 + 1] as u32, body[i * 3 + 2] as u32);
            }
        } else if name == b"tRNS" {
            if kind == 3 {
                for i in 0..n.min(256) {
                    palette[i] = (palette[i] & 0xffffff) | (body[i] as u32) << 24;
                }
            } else if kind == 0 {
                let v = be16(body, 0);
                key = Some((v, v, v));
            } else {
                key = Some((be16(body, 0), be16(body, 2), be16(body, 4)));
            }
        } else if name == b"IEND" {
            break;
        }
        at += 12 + n;
    }
    if packed.len() < 6 {
        return Err(bad());
    }
    let bits = channels * depth;
    let row_len = |w: usize| (w * bits + 7) / 8;
    let limit = (row_len(w as usize) + 8) * h as usize * 2 + 4096;
    let mut raw = inflate(&packed[2..], limit).ok_or_else(bad)?;
    let mut px = vec![0u32; w as usize * h as usize];
    let passes: Vec<(usize, usize, usize, usize)> = if interlaced {
        vec![(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]
    } else {
        vec![(0, 0, 1, 1)]
    };
    let (w, h) = (w as usize, h as usize);
    let bpp = (bits / 8).max(1);
    let mut pos = 0;
    for (x0, y0, dx, dy) in passes {
        if x0 >= w || y0 >= h {
            continue;
        }
        let pw = (w - x0 + dx - 1) / dx;
        let ph = (h - y0 + dy - 1) / dy;
        let n = row_len(pw);
        for y in 0..ph {
            if pos + 1 + n > raw.len() {
                return Err(bad());
            }
            let filter = raw[pos];
            let row = pos + 1;
            for i in 0..n {
                let a = if i >= bpp { raw[row + i - bpp] as i32 } else { 0 };
                let b = if y > 0 { raw[row + i - n - 1] as i32 } else { 0 };
                let c = if y > 0 && i >= bpp { raw[row + i - n - 1 - bpp] as i32 } else { 0 };
                let add = match filter {
                    1 => a,
                    2 => b,
                    3 => (a + b) / 2,
                    4 => paeth(a, b, c),
                    _ => 0,
                };
                raw[row + i] = raw[row + i].wrapping_add(add as u8);
            }
            for x in 0..pw {
                let sample = |k: usize| -> u32 {
                    match depth {
                        8 => raw[row + x * channels + k] as u32,
                        16 => be16(&raw, row + (x * channels + k) * 2),
                        _ => {
                            let bit = x * depth;
                            let v = raw[row + bit / 8] as u32 >> (8 - depth - bit % 8);
                            v & ((1 << depth) - 1)
                        }
                    }
                };
                let to8 = |v: u32| match depth {
                    8 => v,
                    16 => v >> 8,
                    4 => v * 17,
                    2 => v * 85,
                    _ => v * 255,
                };
                let c = match kind {
                    3 => palette[sample(0) as usize & 255],
                    0 | 4 => {
                        let v = sample(0);
                        let a = if kind == 4 { to8(sample(1)) } else if key == Some((v, v, v)) { 0 } else { 255 };
                        argb(a, to8(v), to8(v), to8(v))
                    }
                    _ => {
                        let (r, g, b) = (sample(0), sample(1), sample(2));
                        let a = if kind == 6 { to8(sample(3)) } else if key == Some((r, g, b)) { 0 } else { 255 };
                        argb(a, to8(r), to8(g), to8(b))
                    }
                };
                px[(y0 + y * dy) * w + x0 + x * dx] = c;
            }
            pos += 1 + n;
        }
    }
    Ok(Image { w: w as i32, h: h as i32, px })
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.push((v >> 24) as u8);
    out.push((v >> 16) as u8);
    out.push((v >> 8) as u8);
    out.push(v as u8);
}

pub fn encode_png(w: i32, h: i32, px: &[u32]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let opaque = !px.iter().any(|p| *p >> 24 != 255);
    let bpp = if opaque { 3 } else { 4 };
    let n = w * bpp;
    let mut raw = Vec::with_capacity((n + 1) * h);
    let mut last = vec![0u8; n];
    let mut row = vec![0u8; n];
    let mut tried = vec![0u8; n];
    let mut best = vec![0u8; n];
    for y in 0..h {
        for x in 0..w {
            let p = px[y * w + x];
            row[x * bpp] = red(p) as u8;
            row[x * bpp + 1] = green(p) as u8;
            row[x * bpp + 2] = blue(p) as u8;
            if !opaque {
                row[x * bpp + 3] = alpha(p) as u8;
            }
        }
        let mut least = u64::MAX;
        let mut chosen = 0u8;
        for f in [1u8, 2, 4] {
            let mut cost = 0u64;
            for i in 0..n {
                let a = if i >= bpp { row[i - bpp] as i32 } else { 0 };
                let b = last[i] as i32;
                let c = if i >= bpp { last[i - bpp] as i32 } else { 0 };
                let sub = match f {
                    1 => a,
                    2 => b,
                    _ => paeth(a, b, c),
                };
                let v = row[i].wrapping_sub(sub as u8);
                tried[i] = v;
                cost += (v as i8 as i32).abs() as u64;
            }
            if cost < least {
                least = cost;
                chosen = f;
                best.copy_from_slice(&tried);
            }
        }
        raw.push(chosen);
        raw.extend_from_slice(&best);
        last.copy_from_slice(&row);
    }
    let mut z = vec![0x78u8, 0x9c];
    z.extend_from_slice(&deflate(&raw));
    put32(&mut z, adler(&raw));

    let crc = Crc::new();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], body: &[u8]| {
        put32(&mut out, body.len() as u32);
        let start = out.len();
        out.extend_from_slice(name);
        out.extend_from_slice(body);
        let sum = crc.of(&out[start..]);
        put32(&mut out, sum);
    };
    let mut head = Vec::new();
    put32(&mut head, w as u32);
    put32(&mut head, h as u32);
    head.extend_from_slice(&[8, if opaque { 2 } else { 6 }, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &z);
    chunk(b"IEND", b"");
    out
}

pub fn decode_bmp(d: &[u8]) -> Result<Image, String> {
    let bad = || String::from("This BMP file is damaged or uses an unsupported format.");
    let data = le32(d, 10) as usize;
    let head = le32(d, 14) as usize;
    let w = le32(d, 18);
    let h = le32(d, 22) as i32;
    let bits = le16(d, 28) as usize;
    let packing = le32(d, 30);
    if head < 40 || h == i32::MIN || !size_ok(w, h.unsigned_abs()) {
        return Err(bad());
    }
    let down = h < 0;
    let (w, h) = (w as usize, h.unsigned_abs() as usize);
    if !(packing == 0 || (packing == 3 && bits == 32)) || !(bits == 1 || bits == 4 || bits == 8 || bits == 24 || bits == 32) {
        return Err(bad());
    }
    let stride = (w * bits + 31) / 32 * 4;
    if data + stride * h > d.len() {
        return Err(bad());
    }
    let mut px = vec![0u32; w * h];
    let mut seen = 0;
    for y in 0..h {
        let row = data + stride * if down { y } else { h - 1 - y };
        for x in 0..w {
            px[y * w + x] = if bits >= 24 {
                let p = row + x * bits / 8;
                let a = if bits == 32 { d[p + 3] as u32 } else { 255 };
                seen |= a;
                argb(a, d[p + 2] as u32, d[p + 1] as u32, d[p] as u32)
            } else {
                let bit = x * bits;
                let i = (d[row + bit / 8] as usize >> (8 - bits - bit % 8)) & ((1 << bits) - 1);
                le32(d, 14 + head + i * 4) | 0xff00_0000
            };
        }
    }
    // Many programs leave the fourth byte at zero and mean opaque.
    if bits == 32 && seen == 0 {
        for p in px.iter_mut() {
            *p |= 0xff00_0000;
        }
    }
    Ok(Image { w: w as i32, h: h as i32, px })
}

pub fn encode_bmp(w: i32, h: i32, px: &[u32]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let stride = (w * 3 + 3) / 4 * 4;
    let mut out = b"BM".to_vec();
    let mut put = |v: u32, n: usize| {
        for i in 0..n {
            out.push((v >> (i * 8)) as u8);
        }
    };
    put((54 + stride * h) as u32, 4);
    put(0, 4);
    put(54, 4);
    put(40, 4);
    put(w as u32, 4);
    put(h as u32, 4);
    put(1, 2);
    put(24, 2);
    put(0, 4);
    put((stride * h) as u32, 4);
    put(3780, 4);
    put(3780, 4);
    put(0, 4);
    put(0, 4);
    for y in 0..h {
        for x in 0..w {
            let c = crate::raster::over_opaque(0xffffffff, px[(h - 1 - y) * w + x], 255);
            put(c & 0xffffff, 3);
        }
        put(0, stride - w * 3);
    }
    out
}

/// Resamples to a new size: averaging when shrinking, bilinear when growing.
pub fn resize(src: &[u32], w: i32, h: i32, nw: i32, nh: i32, smooth: bool) -> Vec<u32> {
    let mut out = vec![0u32; nw as usize * nh as usize];
    if !smooth {
        for y in 0..nh {
            let sy = (y as i64 * h as i64 / nh as i64) as usize;
            for x in 0..nw {
                let sx = (x as i64 * w as i64 / nw as i64) as usize;
                out[(y * nw + x) as usize] = src[sy * w as usize + sx];
            }
        }
        return out;
    }
    let weights = |n: i32, to: i32| -> Vec<(usize, Vec<f32>)> {
        let scale = n as f32 / to as f32;
        let reach = scale.max(1.0);
        let mut all = Vec::with_capacity(to as usize);
        for i in 0..to {
            let mid = (i as f32 + 0.5) * scale - 0.5;
            let a = ((mid - reach).ceil() as i32).max(0);
            let b = ((mid + reach).floor() as i32).min(n - 1);
            let mut v = Vec::new();
            let mut sum = 0.0;
            for k in a..=b {
                let f = (1.0 - (k as f32 - mid).abs() / reach).max(0.0);
                v.push(f);
                sum += f;
            }
            if sum <= 0.0 {
                v = vec![1.0];
                sum = 1.0;
            }
            for f in v.iter_mut() {
                *f /= sum;
            }
            all.push((a.min(n - 1) as usize, v));
        }
        all
    };
    let wx = weights(w, nw);
    let wy = weights(h, nh);
    // Colours are weighted by alpha, so transparent pixels don't bleed in.
    let mut mid = vec![[0.0f32; 4]; nw as usize * h as usize];
    for y in 0..h as usize {
        for x in 0..nw as usize {
            let mut s = [0.0f32; 4];
            let (from, v) = &wx[x];
            for (k, f) in v.iter().enumerate() {
                let p = src[y * w as usize + *from + k];
                let a = alpha(p) as f32 * *f;
                s[0] += a;
                s[1] += red(p) as f32 * a;
                s[2] += green(p) as f32 * a;
                s[3] += blue(p) as f32 * a;
            }
            mid[y * nw as usize + x] = s;
        }
    }
    for y in 0..nh as usize {
        let (from, v) = &wy[y];
        for x in 0..nw as usize {
            let mut s = [0.0f32; 4];
            for (k, f) in v.iter().enumerate() {
                let m = &mid[(*from + k) * nw as usize + x];
                for c in 0..4 {
                    s[c] += m[c] * *f;
                }
            }
            if s[0] > 0.2 {
                let q = |v: f32| ((v / s[0] + 0.5) as u32).min(255);
                out[y * nw as usize + x] = argb(((s[0] + 0.5) as u32).min(255), q(s[1]), q(s[2]), q(s[3]));
            }
        }
    }
    out
}
