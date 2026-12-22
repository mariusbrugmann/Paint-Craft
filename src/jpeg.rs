//! JPEG: baseline and progressive decoding, and baseline encoding.

use crate::image::{be16, size_ok, Image};
use crate::raster::{argb, over_opaque};

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57,
    50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

#[derive(Clone)]
struct Huff {
    /// By the next 16 bits: `length << 8 | symbol`.
    look: Vec<u16>,
}

fn huff(counts: &[u8], symbols: &[u8]) -> Huff {
    let mut look = vec![0u16; 65536];
    let mut code = 0usize;
    let mut k = 0;
    for l in 1..=16usize {
        for _ in 0..counts[l - 1] {
            if k >= symbols.len() {
                break;
            }
            let from = code << (16 - l);
            let to = from + (1 << (16 - l));
            if to <= 65536 {
                look[from..to].fill((l as u16) << 8 | symbols[k] as u16);
            }
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    Huff { look }
}

struct Component {
    id: u8,
    h: usize,
    v: usize,
    table: usize,
    dc: usize,
    ac: usize,
    pred: i32,
    /// Blocks a row and in a column, padded to whole units.
    bw: usize,
    bh: usize,
    coef: Vec<i16>,
}

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    acc: u32,
    count: u32,
    eob_run: u32,
}

impl<'a> Reader<'a> {
    fn fill(&mut self) {
        while self.count <= 16 {
            let mut b = 0;
            if self.at < self.d.len() {
                let v = self.d[self.at];
                if v == 0xff {
                    if self.at + 1 < self.d.len() && self.d[self.at + 1] == 0 {
                        b = 255;
                        self.at += 2;
                    }
                } else {
                    b = v as u32;
                    self.at += 1;
                }
            }
            self.acc |= b << (24 - self.count);
            self.count += 8;
        }
    }
    fn bits(&mut self, n: u32) -> i32 {
        if n == 0 {
            return 0;
        }
        self.fill();
        let v = self.acc >> (32 - n);
        self.acc <<= n;
        self.count -= n;
        v as i32
    }
    fn symbol(&mut self, h: &Huff) -> u32 {
        self.fill();
        let e = h.look[(self.acc >> 16) as usize] as u32;
        let l = (e >> 8).max(1);
        self.acc <<= l;
        self.count -= l;
        e & 255
    }
    fn signed(&mut self, n: u32) -> i32 {
        if n == 0 {
            return 0;
        }
        let v = self.bits(n);
        if v < 1 << (n - 1) { v - (1 << n) + 1 } else { v }
    }
}

struct Scan {
    from: usize,
    to: usize,
    high: u32,
    low: u32,
    progressive: bool,
}

fn block(r: &mut Reader, c: &mut Component, at: usize, s: &Scan, dcs: &[Huff], acs: &[Huff]) {
    if at + 64 > c.coef.len() {
        return;
    }
    if !s.progressive {
        let n = r.symbol(&dcs[c.dc]).min(15);
        c.pred += r.signed(n);
        c.coef[at] = c.pred as i16;
        let mut k = 1;
        while k < 64 {
            let v = r.symbol(&acs[c.ac]);
            let (run, n) = ((v >> 4) as usize, v & 15);
            if n == 0 {
                if run != 15 {
                    break;
                }
                k += 16;
                continue;
            }
            k += run;
            if k > 63 {
                break;
            }
            c.coef[at + ZIGZAG[k]] = r.signed(n) as i16;
            k += 1;
        }
        return;
    }
    if s.from == 0 {
        if s.high == 0 {
            let n = r.symbol(&dcs[c.dc]).min(15);
            c.pred += r.signed(n);
            c.coef[at] = (c.pred << s.low) as i16;
        } else if r.bits(1) != 0 {
            c.coef[at] |= 1 << s.low;
        }
        return;
    }
    if s.high == 0 {
        if r.eob_run > 0 {
            r.eob_run -= 1;
            return;
        }
        let mut k = s.from;
        while k <= s.to {
            let v = r.symbol(&acs[c.ac]);
            let (run, n) = (v >> 4, v & 15);
            if n == 0 {
                if run < 15 {
                    r.eob_run = (1 << run) - 1 + r.bits(run) as u32;
                    break;
                }
                k += 16;
                continue;
            }
            k += run as usize;
            if k > 63 {
                break;
            }
            c.coef[at + ZIGZAG[k]] = (r.signed(n) << s.low) as i16;
            k += 1;
        }
        return;
    }
    let bit = 1i16 << s.low;
    let mut k = s.from;
    if r.eob_run == 0 {
        while k <= s.to {
            let v = r.symbol(&acs[c.ac]);
            let (mut run, n) = (v >> 4, v & 15);
            let mut value = 0;
            if n == 0 {
                if run < 15 {
                    r.eob_run = (1 << run) + r.bits(run) as u32;
                    break;
                }
            } else {
                value = if r.bits(1) != 0 { bit } else { -bit };
            }
            while k <= s.to {
                let p = at + ZIGZAG[k];
                k += 1;
                if c.coef[p] != 0 {
                    if r.bits(1) != 0 && c.coef[p] & bit == 0 {
                        c.coef[p] += if c.coef[p] > 0 { bit } else { -bit };
                    }
                } else {
                    if run == 0 {
                        c.coef[p] = value;
                        break;
                    }
                    run -= 1;
                }
            }
        }
    }
    if r.eob_run > 0 {
        while k <= s.to {
            let p = at + ZIGZAG[k];
            k += 1;
            if c.coef[p] != 0 && r.bits(1) != 0 && c.coef[p] & bit == 0 {
                c.coef[p] += if c.coef[p] > 0 { bit } else { -bit };
            }
        }
        r.eob_run -= 1;
    }
}

fn cosines() -> [f32; 64] {
    let mut t = [0.0f32; 64];
    for x in 0..8 {
        for u in 0..8 {
            let s = if u == 0 { 0.353_553_4 } else { 0.5 };
            t[x * 8 + u] = s * ((2 * x + 1) as f32 * u as f32 * 0.196_349_54).cos();
        }
    }
    t
}

fn idct(coef: &[i16], q: &[i32; 64], cos: &[f32; 64], out: &mut [u8], at: usize, stride: usize) {
    let mut mid = [0.0f32; 64];
    for v in 0..8 {
        let mut row = [0.0f32; 8];
        let mut any = false;
        for u in 0..8 {
            let c = coef[v * 8 + u];
            if c != 0 {
                any = true;
                row[u] = (c as i32 * q[v * 8 + u]) as f32;
            }
        }
        if !any {
            continue;
        }
        for x in 0..8 {
            let mut s = 0.0;
            for u in 0..8 {
                s += row[u] * cos[x * 8 + u];
            }
            mid[v * 8 + x] = s;
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            let mut s = 128.5;
            for v in 0..8 {
                s += mid[v * 8 + x] * cos[y * 8 + v];
            }
            out[at + y * stride + x] = s.max(0.0).min(255.0) as u8;
        }
    }
}

pub fn decode(d: &[u8]) -> Result<Image, String> {
    let bad = || String::from("This JPEG file is damaged or uses an unsupported format.");
    let mut quant = [[1i32; 64]; 4];
    let none = huff(&[0u8; 16], &[]);
    let mut dcs = vec![none.clone(), none.clone(), none.clone(), none.clone()];
    let mut acs = vec![none.clone(), none.clone(), none.clone(), none];
    let mut comps: Vec<Component> = Vec::new();
    let (mut w, mut h) = (0usize, 0usize);
    let (mut hm, mut vm) = (1usize, 1usize);
    let mut restart = 0usize;
    let mut progressive = false;
    let mut adobe: Option<u8> = None;
    let mut at = 2;
    while at + 4 <= d.len() {
        if d[at] != 0xff {
            at += 1;
            continue;
        }
        let m = d[at + 1];
        if m == 0xff || m == 0 || (m >= 0xd0 && m <= 0xd8) {
            at += if m == 0xff { 1 } else { 2 };
            continue;
        }
        if m == 0xd9 {
            break;
        }
        let n = be16(d, at + 2) as usize;
        let end = at + 2 + n;
        if n < 2 || end > d.len() {
            break;
        }
        let s = &d[at + 4..end];
        at = end;
        match m {
            0xdb => {
                let mut p = 0;
                while p < s.len() {
                    let (wide, id) = (s[p] >> 4 != 0, (s[p] & 3) as usize);
                    p += 1;
                    if p + if wide { 128 } else { 64 } > s.len() {
                        return Err(bad());
                    }
                    for i in 0..64 {
                        quant[id][ZIGZAG[i]] = if wide { be16(s, p + i * 2) as i32 } else { s[p + i] as i32 };
                    }
                    p += if wide { 128 } else { 64 };
                }
            }
            0xc4 => {
                let mut p = 0;
                while p + 17 <= s.len() {
                    let mut total = 0;
                    for i in 0..16 {
                        total += s[p + 1 + i] as usize;
                    }
                    if p + 17 + total > s.len() {
                        return Err(bad());
                    }
                    let t = huff(&s[p + 1..p + 17], &s[p + 17..p + 17 + total]);
                    let id = (s[p] & 3) as usize;
                    if s[p] >> 4 == 0 {
                        dcs[id] = t;
                    } else {
                        acs[id] = t;
                    }
                    p += 17 + total;
                }
            }
            0xc0 | 0xc1 | 0xc2 => {
                progressive = m == 0xc2;
                if s.len() < 6 || s[0] != 8 || !comps.is_empty() {
                    return Err(bad());
                }
                h = be16(s, 1) as usize;
                w = be16(s, 3) as usize;
                let count = s[5] as usize;
                if !size_ok(w as u32, h as u32) || !(count == 1 || count == 3 || count == 4) || s.len() < 6 + count * 3 {
                    return Err(bad());
                }
                for i in 0..count {
                    let p = 6 + i * 3;
                    let (ch, cv) = ((s[p + 1] >> 4) as usize, (s[p + 1] & 15) as usize);
                    if ch < 1 || ch > 4 || cv < 1 || cv > 4 {
                        return Err(bad());
                    }
                    hm = hm.max(ch);
                    vm = vm.max(cv);
                    comps.push(Component {
                        id: s[p],
                        h: ch,
                        v: cv,
                        table: (s[p + 2] & 3) as usize,
                        dc: 0,
                        ac: 0,
                        pred: 0,
                        bw: 0,
                        bh: 0,
                        coef: Vec::new(),
                    });
                }
                let mx = (w + hm * 8 - 1) / (hm * 8);
                let my = (h + vm * 8 - 1) / (vm * 8);
                for c in comps.iter_mut() {
                    c.bw = mx * c.h;
                    c.bh = my * c.v;
                    c.coef = vec![0i16; c.bw * c.bh * 64];
                }
            }
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return Err(bad()),
            0xdd => restart = be16(s, 0) as usize,
            0xee => {
                if s.len() >= 12 && s.starts_with(b"Adobe") {
                    adobe = Some(s[11]);
                }
            }
            0xda => {
                if comps.is_empty() || s.is_empty() || s.len() < 4 + s[0] as usize * 2 {
                    return Err(bad());
                }
                let count = s[0] as usize;
                let mut order = Vec::new();
                for i in 0..count {
                    for k in 0..comps.len() {
                        if comps[k].id == s[1 + i * 2] {
                            comps[k].dc = (s[2 + i * 2] >> 4 & 3) as usize;
                            comps[k].ac = (s[2 + i * 2] & 3) as usize;
                            order.push(k);
                        }
                    }
                }
                let p = 1 + count * 2;
                let scan = Scan {
                    from: (s[p] as usize).min(63),
                    to: (s[p + 1] as usize).min(63),
                    high: (s[p + 2] >> 4) as u32,
                    low: (s[p + 2] & 15).min(13) as u32,
                    progressive,
                };
                let mut r = Reader { d, at, acc: 0, count: 0, eob_run: 0 };
                let single = order.len() == 1;
                let (ux, uy) = if single {
                    let c = &comps[order[0]];
                    let cw = (w * c.h + hm - 1) / hm;
                    let ch = (h * c.v + vm - 1) / vm;
                    ((cw + 7) / 8, (ch + 7) / 8)
                } else {
                    ((w + hm * 8 - 1) / (hm * 8), (h + vm * 8 - 1) / (vm * 8))
                };
                for unit in 0..ux * uy {
                    if restart > 0 && unit > 0 && unit % restart == 0 {
                        r.acc = 0;
                        r.count = 0;
                        r.eob_run = 0;
                        while r.at + 1 < d.len() && !(d[r.at] == 0xff && d[r.at + 1] >= 0xd0 && d[r.at + 1] <= 0xd7) {
                            if d[r.at] == 0xff && d[r.at + 1] != 0 && d[r.at + 1] != 0xff {
                                break;
                            }
                            r.at += 1;
                        }
                        if r.at + 1 < d.len() && d[r.at + 1] >= 0xd0 && d[r.at + 1] <= 0xd7 {
                            r.at += 2;
                        }
                        for c in comps.iter_mut() {
                            c.pred = 0;
                        }
                    }
                    let (mx, my) = (unit % ux, unit / ux);
                    for &k in &order {
                        let c = &mut comps[k];
                        if single {
                            let b = (my * c.bw + mx) * 64;
                            block(&mut r, c, b, &scan, &dcs, &acs);
                        } else {
                            for y in 0..c.v {
                                for x in 0..c.h {
                                    let b = ((my * c.v + y) * c.bw + mx * c.h + x) * 64;
                                    block(&mut r, c, b, &scan, &dcs, &acs);
                                }
                            }
                        }
                    }
                }
                for c in comps.iter_mut() {
                    c.pred = 0;
                }
                at = r.at;
            }
            _ => {}
        }
    }
    if comps.is_empty() {
        return Err(bad());
    }
    let cos = cosines();
    let mut planes: Vec<Vec<u8>> = Vec::new();
    for c in &comps {
        let stride = c.bw * 8;
        let mut plane = vec![0u8; stride * c.bh * 8];
        for by in 0..c.bh {
            for bx in 0..c.bw {
                let b = (by * c.bw + bx) * 64;
                idct(&c.coef[b..b + 64], &quant[c.table], &cos, &mut plane, by * 8 * stride + bx * 8, stride);
            }
        }
        planes.push(plane);
    }
    let mut px = vec![0u32; w * h];
    let clamp = |v: f32| v.max(0.0).min(255.0) as u32;
    for y in 0..h {
        for x in 0..w {
            let mut v = [0.0f32; 4];
            for k in 0..comps.len() {
                let c = &comps[k];
                let stride = c.bw * 8;
                if c.h == hm && c.v == vm {
                    v[k] = planes[k][y * stride + x] as f32;
                } else {
                    // Smaller colour planes are smoothed as they are enlarged.
                    let fx = ((x as f32 + 0.5) * c.h as f32 / hm as f32 - 0.5).max(0.0);
                    let fy = ((y as f32 + 0.5) * c.v as f32 / vm as f32 - 0.5).max(0.0);
                    let (x0, y0) = (fx as usize, fy as usize);
                    let x1 = (x0 + 1).min(stride - 1);
                    let y1 = (y0 + 1).min(c.bh * 8 - 1);
                    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                    let p = &planes[k];
                    let top = p[y0 * stride + x0] as f32 * (1.0 - tx) + p[y0 * stride + x1] as f32 * tx;
                    let low = p[y1 * stride + x0] as f32 * (1.0 - tx) + p[y1 * stride + x1] as f32 * tx;
                    v[k] = top * (1.0 - ty) + low * ty;
                }
            }
            px[y * w + x] = if comps.len() == 1 {
                argb(255, v[0] as u32, v[0] as u32, v[0] as u32)
            } else {
                let plain = adobe == Some(0) || (comps[0].id == b'R' && comps[1].id == b'G');
                let (mut r, mut g, mut b) = (v[0], v[1], v[2]);
                if !plain {
                    let (cb, cr) = (v[1] - 128.0, v[2] - 128.0);
                    r = v[0] + 1.402 * cr;
                    g = v[0] - 0.344_136 * cb - 0.714_136 * cr;
                    b = v[0] + 1.772 * cb;
                }
                if comps.len() == 4 {
                    let k = v[3] / 255.0;
                    r *= k;
                    g *= k;
                    b *= k;
                }
                argb(255, clamp(r + 0.5), clamp(g + 0.5), clamp(b + 0.5))
            };
        }
    }
    Ok(Image { w: w as i32, h: h as i32, px })
}

const LUMA: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37,
    56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const DC_COUNTS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_SYMBOLS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const AC_COUNTS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
const AC_SYMBOLS: [u8; 162] = [
    1, 2, 3, 0, 4, 0x11, 5, 0x12, 0x21, 0x31, 0x41, 6, 0x13, 0x51, 0x61, 7, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 8, 0x23, 0x42, 0xb1, 0xc1,
    0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 9, 0xa, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35,
    0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
    0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92,
    0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7,
    0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
];

fn encode_table(counts: &[u8; 16], symbols: &[u8]) -> Vec<(u32, u32)> {
    let mut t = vec![(0u32, 0u32); 256];
    let (mut code, mut k) = (0u32, 0usize);
    for l in 0..16 {
        for _ in 0..counts[l] {
            t[symbols[k] as usize] = (code, l as u32 + 1);
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    t
}

/// Writes a baseline JPEG with full-resolution colour. Transparency goes onto white.
pub fn encode(w: i32, h: i32, px: &[u32], quality: i32) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let q = quality.max(1).min(100);
    let scale = if q < 50 { 5000 / q } else { 200 - q * 2 };
    let mut table = [0i32; 64];
    for i in 0..64 {
        table[i] = ((LUMA[i] as i32 * scale + 50) / 100).max(1).min(255);
    }
    let mut out: Vec<u8> = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
    out.extend_from_slice(&[0xff, 0xdb, 0, 67, 0]);
    for i in 0..64 {
        out.push(table[ZIGZAG[i]] as u8);
    }
    out.extend_from_slice(&[0xff, 0xc0, 0, 17, 8, (h >> 8) as u8, h as u8, (w >> 8) as u8, w as u8, 3]);
    out.extend_from_slice(&[1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
    out.extend_from_slice(&[0xff, 0xc4, 0, 31, 0]);
    out.extend_from_slice(&DC_COUNTS);
    out.extend_from_slice(&DC_SYMBOLS);
    out.extend_from_slice(&[0xff, 0xc4, 0, 181, 0x10]);
    out.extend_from_slice(&AC_COUNTS);
    out.extend_from_slice(&AC_SYMBOLS);
    out.extend_from_slice(&[0xff, 0xda, 0, 12, 3, 1, 0, 2, 0, 3, 0, 0, 63, 0]);
    let dc = encode_table(&DC_COUNTS, &DC_SYMBOLS);
    let ac = encode_table(&AC_COUNTS, &AC_SYMBOLS);
    let cos = cosines();
    let (mut acc, mut count) = (0u64, 0u32);
    let mut put = |out: &mut Vec<u8>, v: u32, n: u32| {
        acc = (acc << n) | v as u64;
        count += n;
        while count >= 8 {
            count -= 8;
            let b = (acc >> count) as u8;
            out.push(b);
            if b == 255 {
                out.push(0);
            }
        }
        acc &= (1 << count) - 1;
    };
    let mut pred = [0i32; 3];
    let mut by = 0;
    while by < h {
        let mut bx = 0;
        while bx < w {
            let mut s = [[0.0f32; 64]; 3];
            for y in 0..8 {
                for x in 0..8 {
                    let p = over_opaque(0xffffffff, px[(by + y).min(h - 1) * w + (bx + x).min(w - 1)], 255);
                    let (r, g, b) = ((p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32);
                    let i = y * 8 + x;
                    s[0][i] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                    s[1][i] = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
                    s[2][i] = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
                }
            }
            for k in 0..3 {
                let mut mid = [0.0f32; 64];
                for y in 0..8 {
                    for u in 0..8 {
                        let mut t = 0.0;
                        for x in 0..8 {
                            t += s[k][y * 8 + x] * cos[x * 8 + u];
                        }
                        mid[y * 8 + u] = t;
                    }
                }
                let mut c = [0i32; 64];
                for u in 0..8 {
                    for v in 0..8 {
                        let mut t = 0.0;
                        for y in 0..8 {
                            t += mid[y * 8 + u] * cos[y * 8 + v];
                        }
                        c[v * 8 + u] = (t / table[v * 8 + u] as f32).round() as i32;
                    }
                }
                let size = |v: i32| 32 - v.unsigned_abs().leading_zeros();
                let bits = |v: i32, n: u32| (if v < 0 { v + (1 << n) - 1 } else { v }) as u32;
                let d = c[0] - pred[k];
                pred[k] = c[0];
                let n = size(d);
                put(&mut out, dc[n as usize].0, dc[n as usize].1);
                if n > 0 {
                    put(&mut out, bits(d, n), n);
                }
                let mut run = 0usize;
                for i in 1..64 {
                    let v = c[ZIGZAG[i]];
                    if v == 0 {
                        run += 1;
                        continue;
                    }
                    while run > 15 {
                        put(&mut out, ac[0xf0].0, ac[0xf0].1);
                        run -= 16;
                    }
                    let n = size(v);
                    let e = ac[run << 4 | n as usize];
                    put(&mut out, e.0, e.1);
                    put(&mut out, bits(v, n), n);
                    run = 0;
                }
                if run > 0 {
                    put(&mut out, ac[0].0, ac[0].1);
                }
            }
            bx += 8;
        }
        by += 8;
    }
    put(&mut out, 127, 7);
    out.extend_from_slice(&[0xff, 0xd9]);
    out
}
