//! Photoshop's files, with their layers.

use crate::color::Icc;
use crate::deflate::inflate;
use crate::doc::{Doc, Layer, PSD_BLENDS};
use crate::image::{be16, be32, size_ok};
use crate::raster::{alpha, argb, div255};
use std::rc::Rc;

fn unpack(d: &[u8], n: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(n);
    let mut i = 0;
    while out.len() < n {
        let c = *d.get(i)? as i8;
        i += 1;
        if c >= 0 {
            let k = c as usize + 1;
            out.extend_from_slice(d.get(i..i + k)?);
            i += k;
        } else if c != -128 {
            let b = *d.get(i)?;
            i += 1;
            for _ in 0..1 - c as i32 {
                out.push(b);
            }
        }
    }
    out.truncate(n);
    Some(out)
}
fn pack(row: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < row.len() {
        let mut n = 1;
        while n < 128 && i + n < row.len() && row[i + n] == row[i] {
            n += 1;
        }
        if n > 2 {
            out.push((1 - n as i32) as i8 as u8);
            out.push(row[i]);
            i += n;
            continue;
        }
        let from = i;
        while i < row.len() && i - from < 128 && !(i + 2 < row.len() && row[i] == row[i + 1] && row[i] == row[i + 2]) {
            i += 1;
        }
        out.push((i - from - 1) as u8);
        out.extend_from_slice(&row[from..i]);
    }
}

struct File<'a> {
    d: &'a [u8],
    big: bool,
    depth: usize,
}

impl<'a> File<'a> {
    fn length(&self, at: &mut usize) -> Option<usize> {
        if self.big {
            *at += 4;
        }
        let n = be32(self.d.get(*at..*at + 4)?, 0) as usize;
        *at += 4;
        Some(n)
    }
    /// One channel's samples as 8 bits.
    fn plane(&self, packing: u32, d: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
        let line = if self.depth == 1 { (w + 7) / 8 } else { w * self.depth / 8 };
        let raw = match packing {
            0 => d.get(..line * h)?.to_vec(),
            1 => {
                let each = if self.big { 4 } else { 2 };
                let mut at = h * each;
                let mut out = Vec::with_capacity(line * h);
                for y in 0..h {
                    let n = if self.big { be32(d, y * 4) } else { be16(d, y * 2) } as usize;
                    out.extend_from_slice(&unpack(d.get(at..at + n)?, line)?);
                    at += n;
                }
                out
            }
            _ => {
                let mut v = inflate(d.get(2..)?, line * h)?;
                if v.len() < line * h {
                    return None;
                }
                if packing == 3 && self.depth == 8 {
                    for row in v.chunks_mut(line.max(1)) {
                        for i in 1..row.len() {
                            row[i] = row[i].wrapping_add(row[i - 1]);
                        }
                    }
                } else if packing == 3 && self.depth == 16 {
                    for row in v.chunks_mut(line.max(1)) {
                        for i in 1..w {
                            let s = (be16(row, i * 2 - 2) + be16(row, i * 2)) as u16;
                            row[i * 2..i * 2 + 2].copy_from_slice(&s.to_be_bytes());
                        }
                    }
                } else if packing == 3 {
                    return None;
                }
                v
            }
        };
        Some(self.to8(&raw, w, h, line))
    }
    fn to8(&self, raw: &[u8], w: usize, h: usize, line: usize) -> Vec<u8> {
        match self.depth {
            8 => raw.to_vec(),
            16 => raw.chunks_exact(2).map(|c| c[0]).collect(),
            32 => raw.chunks_exact(4).map(|c| (crate::hdr::from_linear(f32::from_be_bytes([c[0], c[1], c[2], c[3]]).max(0.0).min(1.0)) * 255.0 + 0.5) as u8).collect(),
            _ => {
                let mut v = Vec::with_capacity(w * h);
                for y in 0..h {
                    for x in 0..w {
                        v.push(if raw[y * line + x / 8] >> (7 - x % 8) & 1 == 1 { 0 } else { 255 });
                    }
                }
                v
            }
        }
    }
}

fn color(mode: u32, c: &[&[u8]], i: usize, table: &[u8]) -> Option<u32> {
    let v = |k: usize| c.get(k).map(|p| p[i] as u32);
    Some(match mode {
        2 => {
            let k = v(0)? as usize;
            argb(255, *table.get(k)? as u32, *table.get(k + 256)? as u32, *table.get(k + 512)? as u32)
        }
        3 => argb(255, v(0)?, v(1)?, v(2)?),
        4 => {
            let k = v(3)?;
            argb(255, div255(v(0)? * k), div255(v(1)? * k), div255(v(2)? * k))
        }
        _ => argb(255, v(0)?, v(0)?, v(0)?),
    })
}

pub fn decode(d: &[u8], name: &str) -> Result<Doc, String> {
    read(d, name).ok_or(String::from("This Photoshop file is damaged or uses an unsupported format."))
}

fn read(d: &[u8], name: &str) -> Option<Doc> {
    if !d.starts_with(b"8BPS") || d.len() < 30 {
        return None;
    }
    let f = File { d, big: be16(d, 4) == 2, depth: be16(d, 22) as usize };
    let (channels, h, w, mode) = (be16(d, 12) as usize, be32(d, 14), be32(d, 18), be32_mode(d));
    if !size_ok(w, h) || ![1, 8, 16, 32].contains(&f.depth) || ![0, 1, 2, 3, 4, 8].contains(&mode) || channels == 0 || channels > 56 {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    let mut at = 26;
    let n = be32(d, at) as usize;
    let table = d.get(at + 4..at + 4 + n)?;
    at += 4 + n;
    let n = be32(d.get(at..at + 4)?, 0) as usize;
    let mut profile: Option<Icc> = None;
    let mut r = at + 4;
    at += 4 + n;
    while r + 12 <= at.min(d.len()) && d[r..].starts_with(b"8BIM") {
        let id = be16(d, r + 4);
        let title = (d[r + 6] as usize + 2) / 2 * 2;
        let k = be32(d, r + 6 + title) as usize;
        let from = r + 10 + title;
        if id == 1039 {
            profile = d.get(from..from.checked_add(k)?).and_then(crate::color::read);
        }
        r = from + (k + 1) / 2 * 2;
    }
    let all = f.length(&mut at)?;
    let end = at.checked_add(all)?;
    let mut layers = Vec::new();
    if all > 0 {
        let mut a = at;
        let n = f.length(&mut a)?;
        if n > 0 {
            layers = read_layers(&f, a, w, h, mode, table).unwrap_or_default();
        } else {
            // Deeper pictures keep their layers in a tagged block after the global mask.
            a = a.checked_add(n)?;
            a += 4 + be32(d.get(a..a + 4)?, 0) as usize;
            while a + 12 <= end.min(d.len()) {
                let key = &d[a + 4..a + 8];
                let mut b = a + 8;
                let wide = f.big && [&b"LMsk"[..], b"Lr16", b"Lr32", b"Layr", b"Mt16", b"Mt32", b"Mtrn", b"Alph"].contains(&key);
                let n = if wide { f.length(&mut b)? } else { b += 4; be32(d, b - 4) as usize };
                if key == b"Lr16" || key == b"Lr32" {
                    layers = read_layers(&f, b, w, h, mode, table).unwrap_or_default();
                }
                a = b + (n + 3) / 4 * 4;
            }
        }
    }
    if layers.is_empty() {
        let packing = be16(d.get(end..end + 2)?, 0);
        let body = &d[end + 2..];
        let used = channels.min(5);
        let mut planes = Vec::new();
        let line = if f.depth == 1 { (w + 7) / 8 } else { w * f.depth / 8 };
        let each = if f.big { 4 } else { 2 };
        let mut from = h * channels * each;
        for c in 0..used {
            if packing == 1 {
                let mut raw = Vec::with_capacity(line * h);
                for y in 0..h {
                    let k = (c * h + y) * each;
                    let n = if f.big { be32(body, k) } else { be16(body, k) } as usize;
                    raw.extend_from_slice(&unpack(body.get(from..from + n)?, line)?);
                    from += n;
                }
                planes.push(f.to8(&raw, w, h, line));
            } else {
                planes.push(f.to8(body.get(c * line * h..(c + 1) * line * h)?, w, h, line));
            }
        }
        let refs: Vec<&[u8]> = planes.iter().map(|p| &p[..]).collect();
        let mut px = Vec::with_capacity(w * h);
        for i in 0..w * h {
            px.push(color(mode, &refs, i, table)?);
        }
        let mut l = Layer::new("Background", 0, 0);
        l.px = Rc::new(px);
        layers.push(l);
    }
    let mut doc = Doc::new(name, w as i32, h as i32, layers);
    doc.profile = profile;
    Some(doc)
}
fn be32_mode(d: &[u8]) -> u32 {
    be16(d, 24)
}

fn read_layers(f: &File, mut at: usize, w: usize, h: usize, mode: u32, table: &[u8]) -> Option<Vec<Layer>> {
    let d = f.d;
    let count = (be16(d.get(at..at + 2)?, 0) as i16).unsigned_abs() as usize;
    at += 2;
    struct Head {
        area: [i32; 4],
        channels: Vec<(i16, usize)>,
        layer: Layer,
        /// The mask's place and what lies around it.
        mask: Option<([i32; 4], u8)>,
        folder: u32,
        clipped: bool,
    }
    let mut heads = Vec::new();
    for _ in 0..count {
        let n = be16(d.get(at + 16..at + 18)?, 0) as usize;
        let area = [be32(d, at) as i32, be32(d, at + 4) as i32, be32(d, at + 8) as i32, be32(d, at + 12) as i32];
        at += 18;
        let mut channels = Vec::new();
        for _ in 0..n {
            let id = be16(d.get(at..at + 2)?, 0) as i16;
            at += 2;
            channels.push((id, f.length(&mut at)?));
        }
        let head = d.get(at..at + 16)?;
        let mut layer = Layer::new("Layer", 0, 0);
        layer.blend = PSD_BLENDS.iter().position(|b| head[4..8] == b[..]).unwrap_or(0);
        layer.opacity = head[8] as u32;
        layer.visible = head[10] & 2 == 0;
        let clipped = head[9] != 0;
        let extra = be32(head, 12) as usize;
        at += 16;
        let end = at.checked_add(extra)?;
        let n = be32(d.get(at..at + 4)?, 0) as usize;
        let mask = if n >= 18 && d.get(at + 21)? & 2 == 0 {
            Some(([be32(d, at + 4) as i32, be32(d, at + 8) as i32, be32(d, at + 12) as i32, be32(d, at + 16) as i32], d[at + 20]))
        } else {
            None
        };
        at += 4 + n;
        at += 4 + be32(d.get(at..at + 4)?, 0) as usize;
        let n = *d.get(at)? as usize;
        layer.name = d.get(at + 1..at + 1 + n)?.iter().map(|b| *b as char).collect();
        at += (n + 4) / 4 * 4;
        let mut folder = 0;
        while at + 12 <= end.min(d.len()) {
            let key = &d[at + 4..at + 8];
            let n = be32(d, at + 8) as usize;
            let body = d.get(at + 12..(at + 12).checked_add(n)?)?;
            if key == b"luni" {
                let k = be32(body, 0) as usize;
                let units: Vec<u16> = body.get(4..)?.chunks_exact(2).take(k).map(|c| be16(c, 0) as u16).filter(|c| *c != 0).collect();
                layer.name = String::from_utf16_lossy(&units);
            } else if key == b"lsct" {
                folder = be32(body, 0);
            }
            at += 12 + (n + 1) / 2 * 2;
        }
        at = end;
        heads.push(Head { area, channels, layer, mask, folder, clipped });
    }
    let mut out = Vec::new();
    // How many of the folders around a layer are hidden can only be told once the folder's end was seen.
    let mut opened: Vec<usize> = Vec::new();
    let mut base: Option<Vec<u8>> = None;
    for head in heads {
        let [top, left, bottom, right] = head.area;
        let (lw, lh) = ((right as i64 - left as i64) as usize, (bottom as i64 - top as i64) as usize);
        let real = right > left && bottom > top && size_ok(lw as u32, lh as u32);
        let mut planes: Vec<Option<Vec<u8>>> = vec![None; 5];
        let mut mask = None;
        for (id, n) in &head.channels {
            let body = d.get(at..at.checked_add(*n)?)?;
            at += n;
            if *n < 2 {
                continue;
            }
            if *id == -2 {
                if let Some((a, out)) = head.mask {
                    let (mw, mh) = (a[3] as i64 - a[1] as i64, a[2] as i64 - a[0] as i64);
                    if mw > 0 && mh > 0 && size_ok(mw as u32, mh as u32) {
                        mask = f.plane(be16(body, 0), &body[2..], mw as usize, mh as usize).map(|p| (a, out, p));
                    }
                }
            } else if real && *id >= -1 && *id < 4 {
                planes[(*id + 1) as usize] = Some(f.plane(be16(body, 0), &body[2..], lw, lh)?);
            }
        }
        match head.folder {
            3 => {
                opened.push(out.len());
                continue;
            }
            1 | 2 => {
                if let Some(from) = opened.pop() {
                    if !head.layer.visible {
                        for l in &mut out[from..] {
                            let l: &mut Layer = l;
                            l.visible = false;
                        }
                    }
                }
                continue;
            }
            _ => {}
        }
        let mut px = vec![0u32; w * h];
        if real {
            let refs: Vec<&[u8]> = planes[1..].iter().take_while(|p| p.is_some()).map(|p| &p.as_ref().unwrap()[..]).collect();
            for y in (top.max(0) as usize)..(bottom.max(0) as usize).min(h) {
                for x in (left.max(0) as usize)..(right.max(0) as usize).min(w) {
                    let i = (y as i64 - top as i64) as usize * lw + (x as i64 - left as i64) as usize;
                    let mut a = planes[0].as_ref().map(|p| p[i] as u32).unwrap_or(255);
                    if let Some((m, around, p)) = &mask {
                        let (mx, my) = (x as i64 - m[1] as i64, y as i64 - m[0] as i64);
                        let (mw, mh) = (m[3] as i64 - m[1] as i64, m[2] as i64 - m[0] as i64);
                        let v = if mx >= 0 && my >= 0 && mx < mw && my < mh { p[(my * mw + mx) as usize] } else { *around };
                        a = div255(a * v as u32);
                    }
                    if head.clipped {
                        if let Some(b) = &base {
                            a = div255(a * b[y * w + x] as u32);
                        }
                    }
                    px[y * w + x] = color(mode, &refs, i, table)? & 0xffffff | a << 24;
                }
            }
        }
        if !head.clipped {
            base = Some(px.iter().map(|p| alpha(*p) as u8).collect());
        }
        let mut l = head.layer;
        l.px = Rc::new(px);
        out.push(l);
    }
    Some(out)
}

pub fn encode(doc: &Doc) -> Result<Vec<u8>, String> {
    if doc.w > 30000 || doc.h > 30000 {
        return Err(String::from("A Photoshop file can't be larger than 30,000 pixels a side."));
    }
    let (w, h) = (doc.w as usize, doc.h as usize);
    let mut out = b"8BPS\0\x01\0\0\0\0\0\0".to_vec();
    let p16 = |o: &mut Vec<u8>, v: usize| o.extend_from_slice(&(v as u16).to_be_bytes());
    let p32 = |o: &mut Vec<u8>, v: usize| o.extend_from_slice(&(v as u32).to_be_bytes());
    let clear = doc.composite.iter().any(|p| alpha(*p) != 255);
    p16(&mut out, if clear { 4 } else { 3 });
    p32(&mut out, h);
    p32(&mut out, w);
    p16(&mut out, 8);
    p16(&mut out, 3);
    p32(&mut out, 0);
    let mut res = Vec::new();
    if let Some(p) = &doc.profile {
        res.extend_from_slice(b"8BIM\x04\x0f\0\0");
        p32(&mut res, p.len());
        res.extend_from_slice(p);
        if p.len() % 2 == 1 {
            res.push(0);
        }
    }
    p32(&mut out, res.len());
    out.extend_from_slice(&res);

    // Each layer is cut to what isn't clear.
    let mut heads = Vec::new();
    let mut bodies = Vec::new();
    for l in &doc.layers {
        let shown: Vec<u8> = l.px.iter().map(|p| (*p >> 24 != 0) as u8).collect();
        let r = crate::doc::bounds_of(&shown, doc.w, doc.h);
        for v in [r.y, r.x, r.bottom(), r.right()] {
            p32(&mut heads, v as usize);
        }
        p16(&mut heads, 4);
        for (id, shift) in [(-1i16, 24), (0, 16), (1, 8), (2, 0)] {
            let from = bodies.len();
            p16(&mut bodies, 1);
            let table = bodies.len();
            bodies.resize(table + r.h as usize * 2, 0);
            let mut row = vec![0u8; r.w as usize];
            for y in 0..r.h as usize {
                let at = (r.y as usize + y) * w + r.x as usize;
                for (x, b) in row.iter_mut().enumerate() {
                    *b = (l.px[at + x] >> shift) as u8;
                }
                let start = bodies.len();
                pack(&row, &mut bodies);
                let n = ((bodies.len() - start) as u16).to_be_bytes();
                bodies[table + y * 2..table + y * 2 + 2].copy_from_slice(&n);
            }
            heads.extend_from_slice(&id.to_be_bytes());
            p32(&mut heads, bodies.len() - from);
        }
        heads.extend_from_slice(b"8BIM");
        heads.extend_from_slice(PSD_BLENDS[l.blend]);
        heads.extend_from_slice(&[l.opacity as u8, 0, if l.visible { 8 } else { 10 }, 0]);
        let short: Vec<u8> = l.name.chars().map(|c| if (c as u32) < 128 { c as u8 } else { b'?' }).take(255).collect();
        let mut extra = vec![0u8; 8];
        extra.push(short.len() as u8);
        extra.extend_from_slice(&short);
        while (extra.len() - 8) % 4 != 0 {
            extra.push(0);
        }
        let units: Vec<u16> = l.name.encode_utf16().collect();
        extra.extend_from_slice(b"8BIMluni");
        p32(&mut extra, (4 + units.len() * 2 + 3) / 4 * 4);
        p32(&mut extra, units.len());
        for u in &units {
            p16(&mut extra, *u as usize);
        }
        if units.len() % 2 == 1 {
            p16(&mut extra, 0);
        }
        p32(&mut heads, extra.len());
        heads.extend_from_slice(&extra);
    }
    let mut info = Vec::new();
    p16(&mut info, doc.layers.len());
    info.extend_from_slice(&heads);
    info.extend_from_slice(&bodies);
    while info.len() % 4 != 0 {
        info.push(0);
    }
    if info.len() > 1 << 31 {
        return Err(String::from("This picture is too large for a Photoshop file."));
    }
    p32(&mut out, info.len() + 8);
    p32(&mut out, info.len());
    out.extend_from_slice(&info);
    p32(&mut out, 0);
    p16(&mut out, 1);
    let shifts: &[u32] = if clear { &[16, 8, 0, 24] } else { &[16, 8, 0] };
    let table = out.len();
    out.resize(table + shifts.len() * h * 2, 0);
    let mut row = vec![0u8; w];
    for (c, s) in shifts.iter().enumerate() {
        for y in 0..h {
            for (x, b) in row.iter_mut().enumerate() {
                let p = doc.composite[y * w + x];
                // Colours of the flat picture are blended with white, as Photoshop has it.
                let v = p >> s & 255;
                let a = p >> 24;
                *b = if *s == 24 { v } else { div255(v * a + 255 * (255 - a)) } as u8;
            }
            let start = out.len();
            pack(&row, &mut out);
            let n = ((out.len() - start) as u16).to_be_bytes();
            let k = table + (c * h + y) * 2;
            out[k..k + 2].copy_from_slice(&n);
        }
    }
    Ok(out)
}
