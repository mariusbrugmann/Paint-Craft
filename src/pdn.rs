//! Reads paint.net's own files: a graph of .NET objects, followed by the layers' pixels in packed chunks.

use crate::deflate::inflate;
use crate::doc::{Doc, Layer};
use crate::image::{be32, le32, size_ok};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
enum Val {
    Null,
    Int(i64),
    Text(String),
    Ref(i32),
}
enum Obj {
    Class(String, Vec<(String, Val)>),
    List(Vec<Val>),
    Text(String),
}
/// The types of a class' members: a kind, and for simple values which one.
type Types = Vec<(u8, u8)>;

struct Reader<'a> {
    d: &'a [u8],
    at: usize,
    all: HashMap<i32, Obj>,
    classes: HashMap<i32, (String, Vec<String>, Option<Types>)>,
    depth: usize,
}

enum Record {
    Val(Val),
    Nulls(usize),
    Library,
    End,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn int(&mut self) -> Option<i32> {
        self.take(4).map(|b| le32(b, 0) as i32)
    }
    fn count(&mut self) -> Option<usize> {
        let n = self.int()?;
        if n < 0 || n as usize > self.d.len() * 2 + 256 { None } else { Some(n as usize) }
    }
    fn text(&mut self) -> Option<String> {
        let (mut n, mut shift) = (0usize, 0);
        loop {
            let b = self.byte()?;
            n |= (b as usize & 127) << shift;
            shift += 7;
            if b < 128 {
                break;
            }
            if shift > 28 {
                return None;
            }
        }
        self.take(n).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    fn simple(&mut self, kind: u8) -> Option<Val> {
        let n = match kind {
            1 | 2 | 10 => 1,
            3 => {
                let b = self.d.get(self.at).copied()?;
                if b < 128 { 1 } else if b < 0xe0 { 2 } else { 3 }
            }
            7 | 14 => 2,
            8 | 11 | 15 => 4,
            6 | 9 | 12 | 13 | 16 => 8,
            5 | 18 => return self.text().map(Val::Text),
            17 => return Some(Val::Null),
            _ => return None,
        };
        let mut v = 0i64;
        for (i, b) in self.take(n)?.iter().enumerate() {
            v |= (*b as i64) << (i * 8);
        }
        Some(Val::Int(if n == 4 { v as i32 as i64 } else { v }))
    }
    fn info(&mut self, kind: u8) -> Option<u8> {
        match kind {
            0 | 7 => return self.byte(),
            3 => {
                self.text()?;
            }
            4 => {
                self.text()?;
                self.int()?;
            }
            _ => {}
        }
        Some(0)
    }
    fn members(&mut self, id: i32, class: i32) -> Option<Val> {
        let (name, names, types) = self.classes.get(&class)?.clone();
        let mut out = Vec::new();
        while out.len() < names.len() {
            let k = out.len();
            let v = match &types {
                Some(t) if t[k].0 == 0 => self.simple(t[k].1)?,
                _ => match self.record()? {
                    Record::Val(v) => v,
                    Record::Nulls(n) => {
                        for i in k..(k + n).min(names.len()) {
                            out.push((names[i].clone(), Val::Null));
                        }
                        continue;
                    }
                    Record::Library => continue,
                    Record::End => return None,
                },
            };
            out.push((names[k].clone(), v));
        }
        self.all.insert(id, Obj::Class(name, out));
        Some(Val::Ref(id))
    }
    fn list(&mut self, id: i32, n: usize) -> Option<Val> {
        let mut out = Vec::new();
        while out.len() < n {
            match self.record()? {
                Record::Val(v) => out.push(v),
                Record::Nulls(k) => {
                    for _ in 0..k.min(n - out.len()) {
                        out.push(Val::Null);
                    }
                }
                Record::Library => {}
                Record::End => return None,
            }
        }
        self.all.insert(id, Obj::List(out));
        Some(Val::Ref(id))
    }
    fn simple_list(&mut self, id: i32, n: usize, kind: u8) -> Option<Val> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.push(self.simple(kind)?);
        }
        self.all.insert(id, Obj::List(out));
        Some(Val::Ref(id))
    }
    fn record(&mut self) -> Option<Record> {
        self.depth += 1;
        let r = if self.depth > 200 { None } else { self.record_inner() };
        self.depth -= 1;
        r
    }
    fn record_inner(&mut self) -> Option<Record> {
        let kind = self.byte()?;
        Some(Record::Val(match kind {
            1 => {
                let id = self.int()?;
                let class = self.int()?;
                self.members(id, class)?
            }
            2..=5 => {
                let id = self.int()?;
                let name = self.text()?;
                let n = self.count()?;
                let mut names = Vec::new();
                for _ in 0..n {
                    names.push(self.text()?);
                }
                let mut types = None;
                if kind >= 4 {
                    let kinds = self.take(n)?;
                    let mut t = Vec::new();
                    for k in kinds {
                        t.push((*k, self.info(*k)?));
                    }
                    types = Some(t);
                }
                if kind == 3 || kind == 5 {
                    self.int()?;
                }
                self.classes.insert(id, (name, names, types));
                self.members(id, id)?
            }
            6 => {
                let id = self.int()?;
                let t = self.text()?;
                self.all.insert(id, Obj::Text(t.clone()));
                Val::Text(t)
            }
            7 => {
                let id = self.int()?;
                let shape = self.byte()?;
                let rank = self.count()?;
                let mut n = 1usize;
                for _ in 0..rank {
                    n = n.checked_mul(self.count()?)?;
                }
                if shape >= 3 {
                    self.take(rank * 4)?;
                }
                let kind = self.byte()?;
                let which = self.info(kind)?;
                if n > self.d.len() * 2 + 256 {
                    return None;
                }
                if kind == 0 { self.simple_list(id, n, which)? } else { self.list(id, n)? }
            }
            8 => {
                let k = self.byte()?;
                self.simple(k)?
            }
            9 => Val::Ref(self.int()?),
            10 => Val::Null,
            11 => return Some(Record::End),
            12 => {
                self.int()?;
                self.text()?;
                return Some(Record::Library);
            }
            13 => return Some(Record::Nulls(self.byte()? as usize)),
            14 => return Some(Record::Nulls(self.count()?)),
            15 => {
                let id = self.int()?;
                let n = self.count()?;
                let k = self.byte()?;
                self.simple_list(id, n, k)?
            }
            16 | 17 => {
                let id = self.int()?;
                let n = self.count()?;
                self.list(id, n)?
            }
            _ => return None,
        }))
    }
    /// Follows a path of member names from an object.
    fn get(&self, from: &Val, path: &[&str]) -> Option<Val> {
        let mut v = from.clone();
        for name in path {
            match v {
                Val::Ref(id) => match self.all.get(&id)? {
                    Obj::Class(_, m) => v = m.iter().find(|(n, _)| n == name)?.1.clone(),
                    _ => return None,
                },
                _ => return None,
            }
        }
        if let Val::Ref(id) = v {
            if let Some(Obj::Text(t)) = self.all.get(&id) {
                return Some(Val::Text(t.clone()));
            }
        }
        Some(v)
    }
    fn number(&self, from: &Val, path: &[&str]) -> Option<i64> {
        match self.get(from, path)? {
            Val::Int(n) => Some(n),
            _ => None,
        }
    }
}

const OPS: [&str; 14] = ["Normal", "Multiply", "Additive", "ColorBurn", "ColorDodge", "Reflect", "Glow", "Overlay", "Difference", "Negation", "Lighten", "Darken", "Screen", "Xor"];

pub fn decode(d: &[u8], name: &str) -> Result<Doc, String> {
    read(d, name).ok_or(String::from("This paint.net file is damaged, or newer than Paint-Craft knows."))
}

fn read(d: &[u8], name: &str) -> Option<Doc> {
    if !d.starts_with(b"PDN3") || d.len() < 10 {
        return None;
    }
    let head = d[4] as usize | (d[5] as usize) << 8 | (d[6] as usize) << 16;
    if d.get(7 + head..9 + head)? != [0, 1] {
        return None;
    }
    let mut r = Reader { d, at: 9 + head, all: HashMap::new(), classes: HashMap::new(), depth: 0 };
    if r.byte()? != 0 {
        return None;
    }
    let root = Val::Ref(r.int()?);
    r.take(12)?;
    while !matches!(r.record()?, Record::End) {}
    let (w, h) = (r.number(&root, &["width"])?, r.number(&root, &["height"])?);
    if w < 1 || h < 1 || w > 65535 || h > 65535 || !size_ok(w as u32, h as u32) {
        return None;
    }
    let size = w as usize * h as usize;
    let list = r.get(&root, &["layers"])?;
    let count = r.number(&list, &["ArrayList+_size"])? as usize;
    let items = match r.get(&list, &["ArrayList+_items"])? {
        Val::Ref(id) => match r.all.get(&id)? {
            Obj::List(v) => v.clone(),
            _ => return None,
        },
        _ => return None,
    };
    let mut layers = Vec::new();
    for l in items.iter().take(count) {
        let l = &r.get(l, &[])?;
        let stride = r.number(l, &["surface", "stride"])? as usize;
        let length = r.number(l, &["surface", "scan0", "length64"])? as usize;
        if stride < w as usize * 4 || length > stride.checked_mul(h as usize)? + 65536 || length < stride * (h as usize - 1) + w as usize * 4 {
            return None;
        }
        let mut data = vec![0u8; length];
        let plain = r.byte()? == 1;
        let chunk = be32(r.take(4)?, 0) as usize;
        if chunk == 0 {
            return None;
        }
        for _ in 0..(length + chunk - 1) / chunk {
            let k = be32(r.take(4)?, 0) as usize;
            let n = be32(r.take(4)?, 0) as usize;
            let body = r.take(n)?;
            let from = k.checked_mul(chunk)?;
            let to = data.get_mut(from..(from.checked_add(chunk)?).min(length))?;
            let open;
            let body = if plain {
                body
            } else {
                open = gunzip(body, to.len())?;
                &open[..]
            };
            to.copy_from_slice(body.get(..to.len())?);
        }
        let title = match r.get(l, &["Layer+properties", "name"]) {
            Some(Val::Text(t)) => t,
            _ => String::from("Layer"),
        };
        let mut out = Layer::new(&title, 0, 0);
        let mut px = vec![0u32; size];
        for y in 0..h as usize {
            for x in 0..w as usize {
                px[y * w as usize + x] = le32(&data, y * stride + x * 4);
            }
        }
        out.px = Rc::new(px);
        out.visible = r.number(l, &["Layer+properties", "visible"]).unwrap_or(1) != 0;
        out.opacity = r.number(l, &["Layer+properties", "opacity"]).unwrap_or(255).max(0).min(255) as u32;
        if let Some(b) = r.number(l, &["Layer+properties", "blendMode", "value__"]) {
            out.blend = b.max(0).min(13) as usize;
        } else if let Some(Val::Ref(id)) = r.get(l, &["properties", "blendOp"]) {
            if let Some(Obj::Class(n, _)) = r.all.get(&id) {
                let n = n.to_ascii_lowercase();
                out.blend = OPS.iter().position(|o| n.ends_with(&format!("+{}blendop", o.to_ascii_lowercase()))).unwrap_or(0);
            }
        }
        layers.push(out);
    }
    if layers.is_empty() { None } else { Some(Doc::new(name, w as i32, h as i32, layers)) }
}

pub fn gunzip(d: &[u8], limit: usize) -> Option<Vec<u8>> {
    if !d.starts_with(&[31, 139, 8]) || d.len() < 18 {
        return None;
    }
    let flags = d[3];
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + crate::image::le16(d, at) as usize;
    }
    for bit in [8, 16] {
        if flags & bit != 0 {
            at += d.get(at..)?.iter().position(|b| *b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    inflate(d.get(at..)?, limit)
}
