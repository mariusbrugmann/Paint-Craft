//! Finds and runs plugins. Data files run right here. paint.net's own effects are .NET code, so
//! those run in a separate host process, and this talks to it through a socket.

use crate::effects::{Input, Kind, Param};
use crate::factory::Filter;
use crate::paint::Tip;
use crate::resources::{Curves, Lut, Palette};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub enum Code {
    Factory(Filter),
    Lut(Lut),
    Curves(Curves),
    /// Its number in the host.
    Host(usize),
}

pub struct Plugin {
    pub name: String,
    pub group: String,
    pub params: Vec<Param>,
    pub code: Code,
}

pub struct Plugins {
    pub effects: Vec<Plugin>,
    pub tips: Vec<Tip>,
    pub palettes: Vec<Palette>,
    pub errors: Vec<String>,
    pub host: bool,
}

pub fn folder() -> String {
    format!("{}/plugins", crate::theme::config_dir())
}

fn socket() -> String {
    format!("{}/host.sock", crate::theme::config_dir())
}

/// Whether a host answers now.
pub fn host_waits() -> bool {
    UnixStream::connect(socket().as_str()).is_ok()
}

fn stem(file: &str) -> String {
    match file.rsplit_once('.') {
        Some((a, _)) => String::from(a),
        None => String::from(file),
    }
}

pub fn extension(file: &str) -> String {
    match file.rsplit_once('.') {
        Some((_, b)) => b.to_ascii_lowercase(),
        None => String::new(),
    }
}

/// Text from Windows' older tools isn't always UTF-8. Such bytes are read as Latin-1.
fn text(d: &[u8]) -> String {
    let d = if d.starts_with(b"\xef\xbb\xbf") { &d[3..] } else { d };
    match std::str::from_utf8(d) {
        Ok(s) => String::from(s),
        Err(_) => d.iter().map(|b| *b as char).collect(),
    }
}

fn amount() -> Vec<Param> {
    vec![Param { name: String::from("Amount"), kind: Kind::Number, min: 0.0, max: 100.0, value: 100.0 }]
}

impl Plugins {
    pub fn load() -> Plugins {
        let mut p = Plugins { effects: Vec::new(), tips: Vec::new(), palettes: Vec::new(), errors: Vec::new(), host: false };
        let _ = std::fs::create_dir_all(folder());
        p.scan(&folder(), 0);
        p.ask_host();
        p.effects.sort_by(|a, b| (&a.group, &a.name).cmp(&(&b.group, &b.name)));
        p
    }

    fn scan(&mut self, dir: &str, depth: i32) {
        let mut files = Vec::new();
        if let Ok(all) = std::fs::read_dir(dir) {
            for e in all {
                if let Ok(e) = e {
                    files.push((String::from(e.file_name().to_string_lossy()), e.path().is_dir()));
                }
            }
        }
        files.sort();
        for (f, is_dir) in files {
            let path = format!("{}/{}", dir, f);
            if is_dir {
                if depth < 4 {
                    self.scan(&path, depth + 1);
                }
            } else if let Err(e) = self.add(&path, &f) {
                self.errors.push(format!("{}: {}", f, e));
            }
        }
    }

    /// Loads one file by its extension. Files of other kinds, such as a readme, are passed over.
    pub fn add(&mut self, path: &str, file: &str) -> Result<(), String> {
        let ext = extension(file);
        let name = stem(file);
        if !["afs", "txt", "cube", "acv", "abr", "gbr", "png", "gpl", "aco", "act", "hex"].contains(&ext.as_str()) {
            return Ok(());
        }
        let d = std::fs::read(path).map_err(|_| String::from("It can't be read."))?;
        match ext.as_str() {
            "afs" => self.factory(crate::factory::load_afs(&name, &text(&d))?),
            "cube" => {
                let l = crate::resources::load_cube(&text(&d))?;
                self.effects.push(Plugin { name, group: String::from("LUTs"), params: amount(), code: Code::Lut(l) });
            }
            "acv" => {
                let c = crate::resources::load_acv(&d)?;
                self.effects.push(Plugin { name, group: String::from("Curves"), params: amount(), code: Code::Curves(c) });
            }
            "abr" => self.tips.extend(crate::resources::load_abr(&name, &d)?),
            "gbr" => self.tips.push(crate::resources::load_gbr(&name, &d)?),
            "png" => {
                let i = crate::image::decode_png(&d)?;
                self.tips.push(crate::resources::tip_from_image(&name, &i)?);
            }
            "aco" | "act" => self.palettes.push(crate::resources::load_palette_binary(&name, &d, ext == "act")?),
            "txt" => {
                // This may be a filter, a palette or just a readme.
                let t = text(&d);
                if let Ok(p) = crate::resources::load_palette_text(&name, &t) {
                    self.palettes.push(p);
                } else if t.contains("\nR:") || t.starts_with("R:") {
                    self.factory(crate::factory::load_text(&name, &t)?);
                }
            }
            _ => self.palettes.push(crate::resources::load_palette_text(&name, &text(&d))?),
        }
        Ok(())
    }

    fn factory(&mut self, mut f: Filter) {
        let params = std::mem::take(&mut f.params);
        self.effects.push(Plugin { name: f.name.clone(), group: f.category.clone(), params, code: Code::Factory(f) });
    }

    /// Asks the .NET host, if one runs, which effects it loaded.
    fn ask_host(&mut self) {
        let answer = match request("LIST\n", &[]) {
            Ok(a) => a,
            Err(_) => return,
        };
        self.host = true;
        for line in text(&answer).lines() {
            let f: Vec<&str> = line.split('\t').collect();
            let number = |k: usize| if k < f.len() { f[k].parse::<f32>().unwrap_or(0.0) } else { 0.0 };
            if f[0] == "effect" && f.len() >= 4 {
                self.effects.push(Plugin {
                    name: String::from(f[3]),
                    group: String::from(f[2]),
                    params: Vec::new(),
                    code: Code::Host(number(1) as usize),
                });
            } else if f[0] == "error" && f.len() >= 2 {
                self.errors.push(String::from(f[1]));
            } else if f[0] == "param" && f.len() >= 6 {
                let kind = match f[1] {
                    "toggle" => Kind::Toggle,
                    "choice" => Kind::Choice(f[6..].iter().map(|s| String::from(*s)).collect()),
                    _ => Kind::Number,
                };
                if let Some(e) = self.effects.last_mut() {
                    e.params.push(Param { name: String::from(f[2]), kind, min: number(3), max: number(4), value: number(5) });
                }
            }
        }
    }

    pub fn run(&self, k: usize, v: &[f32], i: &Input) -> Result<Vec<u32>, String> {
        let first = if v.is_empty() { 100.0 } else { v[0] };
        match &self.effects[k].code {
            Code::Factory(f) => Ok(f.run(v, i)),
            Code::Lut(l) => Ok(l.run(first, i)),
            Code::Curves(c) => Ok(c.run(first, i)),
            Code::Host(id) => {
                let a = i.area;
                let mut ask = format!("RUN {} {} {} {} {} {} {} {} {}", id, i.w, i.h, a.x, a.y, a.w, a.h, i.primary, i.secondary);
                for x in v {
                    ask.push_str(&format!(" {}", x));
                }
                ask.push('\n');
                let mut body = Vec::with_capacity(i.px.len() * 4);
                for p in i.px {
                    body.extend_from_slice(&p.to_le_bytes());
                }
                let answer = request(&ask, &body)?;
                if answer.len() != body.len() {
                    return Err(String::from("The plugin host sent back a picture of another size."));
                }
                Ok(answer.chunks(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
            }
        }
    }
}

/// One question to the host. Its answer is a status byte, a length and the bytes.
fn request(ask: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let gone = |_| String::from("The .NET plugin host isn't running, or it stopped.");
    let mut s = UnixStream::connect(socket().as_str()).map_err(gone)?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
    s.write_all(ask.as_bytes()).map_err(gone)?;
    s.write_all(body).map_err(gone)?;
    let mut head = [0u8; 5];
    s.read_exact(&mut head).map_err(gone)?;
    let n = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if n > 1 << 30 {
        return Err(String::from("The plugin host's answer is too long."));
    }
    let mut out = vec![0u8; n];
    s.read_exact(&mut out).map_err(gone)?;
    if head[0] != 0 { Err(text(&out)) } else { Ok(out) }
}
