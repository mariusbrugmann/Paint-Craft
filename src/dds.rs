//! DirectDraw surfaces: textures as games store them.

use crate::image::{le32, size_ok, Image};
use crate::raster::{alpha, argb, blue, green, red};

const BAD: &str = "This DDS file is damaged or uses an unsupported format.";

pub fn decode(d: &[u8]) -> Result<Image, String> {
    read(d).ok_or(String::from(BAD))
}

fn read(d: &[u8]) -> Option<Image> {
    if d.len() < 128 {
        return None;
    }
    let (h, w) = (le32(d, 12), le32(d, 16));
    if !size_ok(w, h) {
        return None;
    }
    let (flags, code) = (le32(d, 80), &d[84..88]);
    let mut body = &d[128..];
    let mut bits = le32(d, 88);
    let mut masks = [le32(d, 92), le32(d, 96), le32(d, 100), if flags & 1 != 0 || flags & 2 != 0 { le32(d, 104) } else { 0 }];
    let mut gray = flags & 0x20000 != 0;
    let mut block = 0;
    if flags & 4 != 0 {
        block = match code {
            b"DXT1" => 1,
            b"DXT2" | b"DXT3" => 2,
            b"DXT4" | b"DXT5" => 3,
            b"ATI1" | b"BC4U" => 4,
            b"ATI2" | b"BC5U" => 5,
            b"DX10" => {
                let f = le32(body, 0);
                body = body.get(20..)?;
                match f {
                    70..=72 => 1,
                    73..=75 => 2,
                    76..=78 => 3,
                    79 | 80 => 4,
                    82 | 83 => 5,
                    95 => 6,
                    96 => 16,
                    97..=99 => 7,
                    27..=29 => {
                        bits = 32;
                        masks = [0xff, 0xff00, 0xff0000, 0xff000000];
                        0
                    }
                    87 | 90 | 91 => {
                        bits = 32;
                        masks = [0xff0000, 0xff00, 0xff, 0xff000000];
                        0
                    }
                    88 | 92 | 93 => {
                        bits = 32;
                        masks = [0xff0000, 0xff00, 0xff, 0];
                        0
                    }
                    24 => {
                        bits = 32;
                        masks = [0x3ff, 0xffc00, 0x3ff00000, 0xc0000000];
                        0
                    }
                    85 => {
                        bits = 16;
                        masks = [0xf800, 0x7e0, 0x1f, 0];
                        0
                    }
                    86 => {
                        bits = 16;
                        masks = [0x7c00, 0x3e0, 0x1f, 0x8000];
                        0
                    }
                    115 => {
                        bits = 16;
                        masks = [0xf00, 0xf0, 0xf, 0xf000];
                        0
                    }
                    61 => {
                        bits = 8;
                        masks = [0xff, 0, 0, 0];
                        gray = true;
                        0
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
    }
    let (w, h) = (w as usize, h as usize);
    let mut px = vec![0u32; w * h];
    if block == 0 {
        let step = bits as usize / 8;
        if step == 0 || step > 4 || body.len() < w * h * step {
            return None;
        }
        let part = |v: u32, m: u32| if m == 0 { None } else { Some((((v & m) >> m.trailing_zeros()) as u64 * 255 / (m >> m.trailing_zeros()) as u64) as u32) };
        for (i, p) in px.iter_mut().enumerate() {
            let mut v = 0;
            for k in 0..step {
                v |= (body[i * step + k] as u32) << (k * 8);
            }
            let r = part(v, masks[0]).unwrap_or(0);
            let (g, b) = if gray { (r, r) } else { (part(v, masks[1]).unwrap_or(0), part(v, masks[2]).unwrap_or(0)) };
            *p = argb(part(v, masks[3]).unwrap_or(255), r, g, b);
        }
        return Some(Image { w: w as i32, h: h as i32, px });
    }
    let size = if block == 1 || block == 4 { 8 } else { 16 };
    let (bw, bh) = ((w + 3) / 4, (h + 3) / 4);
    if body.len() < bw * bh * size {
        return None;
    }
    for by in 0..bh {
        for bx in 0..bw {
            let s = &body[(by * bw + bx) * size..][..size];
            let mut o = [0u8; 64];
            let mut f = [0f32; 48];
            match block {
                1 => bcdec_rs::bc1(s, &mut o, 16),
                2 => bcdec_rs::bc2(s, &mut o, 16),
                3 => bcdec_rs::bc3(s, &mut o, 16),
                4 => bcdec_rs::bc4(s, &mut o, 4, false),
                5 => bcdec_rs::bc5(s, &mut o, 8, false),
                7 => bcdec_rs::bc7(s, &mut o, 16),
                _ => bcdec_rs::bc6h_float(s, &mut f, 12, block == 16),
            }
            for y in 0..4.min(h - by * 4) {
                for x in 0..4.min(w - bx * 4) {
                    let i = y * 4 + x;
                    let q = |k: usize| o[k] as u32;
                    px[(by * 4 + y) * w + bx * 4 + x] = match block {
                        4 => argb(255, q(i), q(i), q(i)),
                        5 => argb(255, q(i * 2), q(i * 2 + 1), 0),
                        6 | 16 => {
                            let t = |v: f32| (crate::hdr::from_linear(v.max(0.0).min(1.0)) * 255.0 + 0.5) as u32;
                            argb(255, t(f[i * 3]), t(f[i * 3 + 1]), t(f[i * 3 + 2]))
                        }
                        _ => argb(q(i * 4 + 3), q(i * 4), q(i * 4 + 1), q(i * 4 + 2)),
                    };
                }
            }
        }
    }
    Some(Image { w: w as i32, h: h as i32, px })
}

/// Writes BC1 or BC3 blocks, or plain pixels.
pub fn encode(w: i32, h: i32, px: &[u32], packed: bool) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let clear = px.iter().any(|p| *p >> 24 != 255);
    let mut out = b"DDS ".to_vec();
    let mut put = |v: u32| out.extend_from_slice(&v.to_le_bytes());
    let size = if clear { 16 } else { 8 };
    put(124);
    put(if packed { 0x81007 } else { 0x100f });
    put(h as u32);
    put(w as u32);
    put(if packed { (w + 3) / 4 * ((h + 3) / 4) * size } else { w * 4 } as u32);
    for _ in 0..13 {
        put(0);
    }
    put(32);
    if packed {
        put(4);
        put(u32::from_le_bytes(if clear { *b"DXT5" } else { *b"DXT1" }));
        for _ in 0..5 {
            put(0);
        }
    } else {
        for v in [0x41, 0, 32, 0xff0000, 0xff00, 0xff, 0xff000000] {
            put(v);
        }
    }
    for v in [0x1000, 0, 0, 0, 0] {
        put(v);
    }
    if !packed {
        for p in px {
            put(*p);
        }
        return out;
    }
    for by in 0..(h + 3) / 4 {
        for bx in 0..(w + 3) / 4 {
            let mut b = [0u32; 16];
            for (i, p) in b.iter_mut().enumerate() {
                *p = px[(by * 4 + i / 4).min(h - 1) * w + (bx * 4 + i % 4).min(w - 1)];
            }
            if clear {
                let (hi, lo) = (b.iter().map(|p| alpha(*p)).max().unwrap_or(0), b.iter().map(|p| alpha(*p)).min().unwrap_or(0));
                out.push(hi as u8);
                out.push(lo as u8);
                let mut code = 0u64;
                for (i, p) in b.iter().enumerate() {
                    if hi > lo {
                        // 0 is the high end, 1 the low end, and 2 to 7 lie between them.
                        let t = ((hi - alpha(*p)) * 7 + (hi - lo) / 2) / (hi - lo);
                        let k = match t {
                            0 => 0,
                            7 => 1,
                            t => t as u64 + 1,
                        };
                        code |= k << (i * 3);
                    }
                }
                out.extend_from_slice(&code.to_le_bytes()[..6]);
            }
            out.extend_from_slice(&colors(&b));
        }
    }
    out
}

/// The two ends lie on the line along which the block's colours vary the most.
fn colors(b: &[u32; 16]) -> [u8; 8] {
    let c: Vec<[f32; 3]> = b.iter().map(|p| [red(*p) as f32, green(*p) as f32, blue(*p) as f32]).collect();
    let mut mid = [0.0f32; 3];
    for p in &c {
        for k in 0..3 {
            mid[k] += p[k] / 16.0;
        }
    }
    let mut axis = [1.0f32, 1.0, 1.0];
    for _ in 0..6 {
        let mut n = [0.0f32; 3];
        for p in &c {
            let t: f32 = (0..3).map(|k| (p[k] - mid[k]) * axis[k]).sum();
            for k in 0..3 {
                n[k] += (p[k] - mid[k]) * t;
            }
        }
        let l = n.iter().map(|v| v * v).sum::<f32>().sqrt();
        if l < 1.0e-3 {
            break;
        }
        axis = n.map(|v| v / l);
    }
    let l = axis.iter().map(|v| v * v).sum::<f32>();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in &c {
        let t = (0..3).map(|k| (p[k] - mid[k]) * axis[k]).sum::<f32>() / l;
        lo = lo.min(t);
        hi = hi.max(t);
    }
    let end = |t: f32| {
        let q = |k: usize, n: f32| ((mid[k] + axis[k] * t).max(0.0).min(255.0) * n / 255.0 + 0.5) as u16;
        q(0, 31.0) << 11 | q(1, 63.0) << 5 | q(2, 31.0)
    };
    let (mut a, mut z) = (end(hi), end(lo));
    if a < z {
        std::mem::swap(&mut a, &mut z);
    }
    let open = |v: u16| [(v >> 11) as f32 * 255.0 / 31.0, (v >> 5 & 63) as f32 * 255.0 / 63.0, (v & 31) as f32 * 255.0 / 31.0];
    let (ca, cz) = (open(a), open(z));
    let mut code = 0u32;
    if a != z {
        let mix = |t: f32| [0, 1, 2].map(|k| ca[k] + (cz[k] - ca[k]) * t);
        let four = [ca, cz, mix(1.0 / 3.0), mix(2.0 / 3.0)];
        for (i, p) in c.iter().enumerate() {
            let far = |q: &[f32; 3]| (0..3).map(|k| (p[k] - q[k]) * (p[k] - q[k])).sum::<f32>();
            let mut best = 0;
            for k in 1..4 {
                if far(&four[k]) < far(&four[best]) {
                    best = k;
                }
            }
            code |= (best as u32) << (i * 2);
        }
    }
    let (a, z, c) = (a.to_le_bytes(), z.to_le_bytes(), code.to_le_bytes());
    [a[0], a[1], z[0], z[1], c[0], c[1], c[2], c[3]]
}
