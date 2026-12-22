//! OpenRaster, the layered format that GIMP, Krita and paint.net's plugin also read. It's a zip of PNGs.

use crate::deflate::{inflate, Crc};
use crate::doc::{Doc, Layer, ORA_BLENDS};
use crate::formats::encode_png;
use crate::image::{decode_png, le16, le32, resize, size_ok};
use std::rc::Rc;

struct Zip {
    out: Vec<u8>,
    index: Vec<u8>,
    count: u32,
    crc: Crc,
}

fn put(out: &mut Vec<u8>, v: u32, n: usize) {
    for i in 0..n {
        out.push((v >> (i * 8)) as u8);
    }
}

impl Zip {
    /// Stores a file as it is, since PNGs don't shrink any further.
    fn add(&mut self, name: &str, body: &[u8]) {
        let at = self.out.len() as u32;
        let mut head = Vec::new();
        for (v, n) in [(20u32, 2usize), (0, 2), (0, 2), (0, 2), (0x21, 2), (self.crc.of(body), 4), (body.len() as u32, 4), (body.len() as u32, 4), (name.len() as u32, 2), (0, 2)] {
            put(&mut head, v, n);
        }
        self.out.extend_from_slice(b"PK\x03\x04");
        self.out.extend_from_slice(&head);
        self.out.extend_from_slice(name.as_bytes());
        self.out.extend_from_slice(body);
        self.index.extend_from_slice(b"PK\x01\x02");
        put(&mut self.index, 20, 2);
        self.index.extend_from_slice(&head);
        put(&mut self.index, 0, 2);
        put(&mut self.index, 0, 4);
        put(&mut self.index, 0, 4);
        put(&mut self.index, at, 4);
        self.index.extend_from_slice(name.as_bytes());
        self.count += 1;
    }
    fn finish(mut self) -> Vec<u8> {
        let at = self.out.len() as u32;
        let n = self.index.len() as u32;
        self.out.extend_from_slice(&self.index);
        self.out.extend_from_slice(b"PK\x05\x06");
        for (v, k) in [(0u32, 4usize), (self.count, 2), (self.count, 2), (n, 4), (at, 4), (0, 2)] {
            put(&mut self.out, v, k);
        }
        self.out
    }
}

/// Finds a file in a zip, and unpacks it.
pub fn unzip(d: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut end = d.len().checked_sub(22)?;
    while !d[end..].starts_with(b"PK\x05\x06") {
        end = end.checked_sub(1)?;
    }
    let count = le16(d, end + 10);
    let mut at = le32(d, end + 16) as usize;
    for _ in 0..count {
        if at + 46 > d.len() {
            return None;
        }
        let (n, extra, note) = (le16(d, at + 28) as usize, le16(d, at + 30) as usize, le16(d, at + 32) as usize);
        if d.get(at + 46..at + 46 + n)? == name.as_bytes() {
            let from = le32(d, at + 42) as usize;
            let size = le32(d, at + 20) as usize;
            let start = from + 30 + le16(d, from + 26) as usize + le16(d, from + 28) as usize;
            let body = d.get(start..start.checked_add(size)?)?;
            return if le16(d, at + 10) == 0 { Some(body.to_vec()) } else { inflate(body, 1 << 30) };
        }
        at += 46 + n + extra + note;
    }
    None
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn encode(doc: &Doc) -> Vec<u8> {
    let mut z = Zip { out: Vec::new(), index: Vec::new(), count: 0, crc: Crc::new() };
    z.add("mimetype", b"image/openraster");
    let mut xml = format!("<?xml version='1.0' encoding='UTF-8'?>\n<image version=\"0.0.3\" w=\"{}\" h=\"{}\">\n<stack>\n", doc.w, doc.h);
    // The first layer in the file is the topmost.
    for (i, l) in doc.layers.iter().enumerate().rev() {
        xml.push_str(&format!(
            "<layer name=\"{}\" src=\"data/layer{}.png\" x=\"0\" y=\"0\" opacity=\"{}\" visibility=\"{}\" composite-op=\"{}\"/>\n",
            escape(&l.name),
            i,
            l.opacity as f32 / 255.0,
            if l.visible { "visible" } else { "hidden" },
            ORA_BLENDS[l.blend]
        ));
        z.add(&format!("data/layer{}.png", i), &encode_png(doc.w, doc.h, &l.px, &doc.profile));
    }
    xml.push_str("</stack>\n</image>\n");
    z.add("stack.xml", xml.as_bytes());
    let most = doc.w.max(doc.h).max(1);
    let (tw, th) = if most > 256 { ((doc.w * 256 / most).max(1), (doc.h * 256 / most).max(1)) } else { (doc.w, doc.h) };
    z.add("Thumbnails/thumbnail.png", &encode_png(tw, th, &resize(&doc.flat_srgb(), doc.w, doc.h, tw, th, true), &None));
    z.add("mergedimage.png", &encode_png(doc.w, doc.h, &doc.composite, &doc.profile));
    z.finish()
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before = at > 0 && rest.as_bytes()[at - 1].is_ascii_whitespace();
        rest = &rest[at + name.len()..];
        let t = rest.trim_start();
        if before && t.starts_with('=') {
            let t = t[1..].trim_start();
            let q = t.chars().next()?;
            if q != '"' && q != '\'' {
                return None;
            }
            let v = t[1..].split(q).next()?;
            return Some(v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"));
        }
    }
}

pub fn decode(d: &[u8], name: &str) -> Result<Doc, String> {
    let bad = || String::from("This OpenRaster file is damaged.");
    let xml = String::from_utf8(unzip(d, "stack.xml").ok_or_else(bad)?).map_err(|_| bad())?;
    let mut size = (0i32, 0i32);
    let mut layers: Vec<Layer> = Vec::new();
    let mut profile = None;
    for tag in xml.split('<') {
        let number = |k: &str, other: f32| attribute(tag, k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(other);
        if tag.starts_with("image") {
            size = (number("w", 0.0) as i32, number("h", 0.0) as i32);
            if !size_ok(size.0.max(0) as u32, size.1.max(0) as u32) {
                return Err(bad());
            }
        } else if tag.starts_with("layer") {
            let src = attribute(tag, "src").ok_or_else(bad)?;
            let file = unzip(d, &src).ok_or_else(bad)?;
            let i = decode_png(&file)?;
            if layers.is_empty() {
                profile = crate::formats::png_info(&file).0;
            }
            if size.0 == 0 {
                return Err(bad());
            }
            let (x0, y0) = (number("x", 0.0) as i32, number("y", 0.0) as i32);
            let mut l = Layer::new(&attribute(tag, "name").unwrap_or(String::from("Layer")), 0, 0);
            if x0 == 0 && y0 == 0 && i.w == size.0 && i.h == size.1 {
                l.px = Rc::new(i.px);
            } else {
                let mut px = vec![0u32; size.0 as usize * size.1 as usize];
                for y in 0..i.h {
                    for x in 0..i.w {
                        let (tx, ty) = (x as i64 + x0 as i64, y as i64 + y0 as i64);
                        if tx >= 0 && ty >= 0 && tx < size.0 as i64 && ty < size.1 as i64 {
                            px[ty as usize * size.0 as usize + tx as usize] = i.px[(y * i.w + x) as usize];
                        }
                    }
                }
                l.px = Rc::new(px);
            }
            l.opacity = (number("opacity", 1.0).max(0.0).min(1.0) * 255.0 + 0.5) as u32;
            l.visible = attribute(tag, "visibility") != Some(String::from("hidden"));
            let op = attribute(tag, "composite-op").unwrap_or(String::new());
            l.blend = ORA_BLENDS.iter().position(|b| *b == op).unwrap_or(0);
            layers.insert(0, l);
        }
    }
    if layers.is_empty() {
        return Err(bad());
    }
    let mut doc = Doc::new(name, size.0, size.1, layers);
    doc.profile = profile;
    Ok(doc)
}
