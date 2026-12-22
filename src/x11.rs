//! A window, by speaking X11's protocol to its socket. Rattle has no C library to call, so there is
//! no Xlib or GTK here. On Windows, WSLg is the X server.

use crate::image::{le16, le32};
use crate::raster::{Canvas, Rect};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A key's symbol, and whether Shift, Control and Alt are down.
    Key(u32, bool, bool, bool),
    KeyUp(u32),
    Press(i32, i32, i32, bool, bool),
    Release(i32, i32, i32),
    Move(i32, i32, bool, bool),
    Leave,
    Resize(i32, i32),
    Expose,
    Close,
}

pub struct Window {
    s: UnixStream,
    input: Vec<u8>,
    out: Vec<u8>,
    ids: u32,
    root: u32,
    window: u32,
    gc: u32,
    depth: u8,
    min_key: u32,
    per_key: usize,
    keys: Vec<u32>,
    longest: usize,
    protocols: u32,
    delete: u32,
    utf8: u32,
    shown: Canvas,
}

pub const BACKSPACE: u32 = 0xff08;
pub const TAB: u32 = 0xff09;
pub const ENTER: u32 = 0xff0d;
pub const ESCAPE: u32 = 0xff1b;
pub const DELETE: u32 = 0xffff;

fn put16(o: &mut Vec<u8>, v: u32) {
    o.push(v as u8);
    o.push((v >> 8) as u8);
}
fn put32(o: &mut Vec<u8>, v: u32) {
    put16(o, v & 0xffff);
    put16(o, v >> 16);
}
fn pad(o: &mut Vec<u8>) {
    while o.len() % 4 != 0 {
        o.push(0);
    }
}

/// The cookie that lets this user in, from `~/.Xauthority`.
fn cookie(display: &str) -> Vec<u8> {
    let path = match std::env::var("XAUTHORITY") {
        Ok(p) => p,
        Err(_) => format!("{}/.Xauthority", std::env::var("HOME").unwrap_or(String::new())),
    };
    let d = match std::fs::read(path.as_str()) {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };
    let mut at = 2;
    while at < d.len() {
        let mut f: Vec<Vec<u8>> = Vec::new();
        for _ in 0..4 {
            if at + 2 > d.len() {
                return Vec::new();
            }
            let n = (d[at] as usize) << 8 | d[at + 1] as usize;
            if at + 2 + n > d.len() {
                return Vec::new();
            }
            f.push(d[at + 2..at + 2 + n].to_vec());
            at += 2 + n;
        }
        at += 2;
        if (f[1].is_empty() || f[1] == display.as_bytes()) && f[2] == b"MIT-MAGIC-COOKIE-1" {
            return f[3].clone();
        }
    }
    Vec::new()
}

impl Window {
    pub fn open(title: &str, w: i32, h: i32) -> Result<Window, String> {
        let display = std::env::var("DISPLAY").map_err(|_| String::from("DISPLAY isn't set, so there is no screen to open a window on."))?;
        let number = match display.rsplit_once(':') {
            Some((_, n)) => String::from(n.split('.').next().unwrap_or("0")),
            None => return Err(format!("DISPLAY is '{}', which isn't an X display.", display)),
        };
        let path = format!("/tmp/.X11-unix/X{}", number);
        let mut s = UnixStream::connect(path.as_str()).map_err(|e| format!("There is no X server at {}: {}", path, e))?;
        let key = cookie(&number);
        let mut o = vec![b'l', 0];
        put16(&mut o, 11);
        put16(&mut o, 0);
        put16(&mut o, if key.is_empty() { 0 } else { 18 });
        put16(&mut o, key.len() as u32);
        put16(&mut o, 0);
        if !key.is_empty() {
            o.extend_from_slice(b"MIT-MAGIC-COOKIE-1");
            pad(&mut o);
            o.extend_from_slice(&key);
            pad(&mut o);
        }
        let gone = |e: std::io::Error| format!("The X server closed the connection: {}", e);
        s.write_all(&o).map_err(gone)?;
        let mut head = [0u8; 8];
        s.read_exact(&mut head).map_err(gone)?;
        let mut d = vec![0u8; le16(&head, 6) as usize * 4];
        s.read_exact(&mut d).map_err(gone)?;
        if head[0] != 1 {
            return Err(format!("The X server refused us: {}", String::from_utf8_lossy(&d)));
        }
        let vendor = (le16(&d, 16) as usize + 3) / 4 * 4;
        let screen = 32 + vendor + d[21] as usize * 8;
        let mut win = Window {
            s,
            input: Vec::new(),
            out: Vec::new(),
            ids: le32(&d, 4),
            root: le32(&d, screen),
            window: 0,
            gc: 0,
            depth: if screen + 38 < d.len() { d[screen + 38] } else { 24 },
            min_key: d[26] as u32,
            per_key: 1,
            keys: Vec::new(),
            longest: le16(&d, 18) as usize * 4,
            protocols: 0,
            delete: 0,
            utf8: 0,
            shown: Canvas::new(1, 1, 0),
        };
        if win.depth != 24 && win.depth != 32 {
            return Err(format!("The screen has {} bits a pixel, and Paint-Craft needs 24.", win.depth));
        }
        let last_key = d[27] as u32;
        win.window = win.id();
        win.gc = win.id();

        // Longer requests, so that a whole frame fits in one.
        let r = win.ask(98, 0, |o| {
            put16(o, 12);
            put16(o, 0);
            o.extend_from_slice(b"BIG-REQUESTS");
        })?;
        if r[8] == 1 {
            let r = win.ask(r[9], 0, |_| {})?;
            win.longest = le32(&r, 8) as usize * 4;
        }
        let first = win.min_key;
        let r = win.ask(101, 0, |o| {
            o.push(first as u8);
            o.push((last_key - first + 1) as u8);
            put16(o, 0);
        })?;
        win.per_key = (r[1] as usize).max(1);
        for i in 0..(r.len() - 32) / 4 {
            win.keys.push(le32(&r, 32 + i * 4));
        }

        let (id, root, gc) = (win.window, win.root, win.gc);
        win.send(1, 0, |o| {
            put32(o, id);
            put32(o, root);
            put16(o, 0);
            put16(o, 0);
            put16(o, w as u32);
            put16(o, h as u32);
            put16(o, 0);
            put16(o, 1);
            put32(o, 0);
            put32(o, 0x10 | 0x800);
            // Keeps what is drawn when the window grows, so that resizing doesn't flash.
            put32(o, 1);
            put32(o, 0x1 | 0x2 | 0x4 | 0x8 | 0x20 | 0x40 | 0x8000 | 0x20000);
        });
        win.send(55, 0, |o| {
            put32(o, gc);
            put32(o, id);
            put32(o, 0);
        });
        win.protocols = win.atom("WM_PROTOCOLS")?;
        win.delete = win.atom("WM_DELETE_WINDOW")?;
        win.utf8 = win.atom("UTF8_STRING")?;
        let close = win.delete;
        win.property(win.protocols, 4, 32, &close.to_le_bytes());
        win.property(67, 31, 8, b"paintcraft\0Paint-Craft\0");
        // The smallest size that the panels fit in.
        let mut hints = vec![0u8; 72];
        hints[0] = 16;
        hints[20..24].copy_from_slice(&900i32.to_le_bytes());
        hints[24..28].copy_from_slice(&600i32.to_le_bytes());
        win.property(40, 41, 32, &hints);
        win.title(title)?;
        win.send(8, 0, |o| put32(o, id));
        win.flush()?;
        Ok(win)
    }

    fn id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }

    fn send<F: FnOnce(&mut Vec<u8>)>(&mut self, op: u8, detail: u8, f: F) {
        let start = self.out.len();
        self.out.extend_from_slice(&[op, detail, 0, 0]);
        f(&mut self.out);
        pad(&mut self.out);
        let n = (self.out.len() - start) / 4;
        self.out[start + 2] = n as u8;
        self.out[start + 3] = (n >> 8) as u8;
    }

    pub fn flush(&mut self) -> Result<(), String> {
        let r = self.s.write_all(&self.out).map_err(|e| format!("The X server closed the connection: {}", e));
        self.out.clear();
        r
    }

    fn ask<F: FnOnce(&mut Vec<u8>)>(&mut self, op: u8, detail: u8, f: F) -> Result<Vec<u8>, String> {
        self.send(op, detail, f);
        self.flush()?;
        let mut at = 0;
        loop {
            while self.input.len() < at + 32 {
                self.read(None)?;
            }
            let kind = self.input[at];
            if kind == 1 {
                let n = 32 + le32(&self.input, at + 4) as usize * 4;
                while self.input.len() < at + n {
                    self.read(None)?;
                }
                let rest = self.input.split_off(at + n);
                let reply = self.input.split_off(at);
                self.input.extend_from_slice(&rest);
                return Ok(reply);
            }
            if kind == 0 {
                return Err(format!("The X server refused request {}.", op));
            }
            at += 32;
        }
    }

    /// Reads what has come, and returns whether anything did before the time ran out.
    fn read(&mut self, wait: Option<Duration>) -> Result<bool, String> {
        let mut b = [0u8; 8192];
        let _ = self.s.set_read_timeout(wait);
        match self.s.read(&mut b) {
            Ok(0) => Err(String::from("The X server closed the connection.")),
            Ok(n) => {
                self.input.extend_from_slice(&b[..n]);
                Ok(true)
            }
            Err(e) => match e.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => Ok(false),
                _ => Err(format!("The X server closed the connection: {}", e)),
            },
        }
    }

    fn atom(&mut self, name: &str) -> Result<u32, String> {
        let r = self.ask(16, 0, |o| {
            put16(o, name.len() as u32);
            put16(o, 0);
            o.extend_from_slice(name.as_bytes());
        })?;
        Ok(le32(&r, 8))
    }

    fn property(&mut self, name: u32, kind: u32, bits: u32, d: &[u8]) {
        let id = self.window;
        self.send(18, 0, |o| {
            put32(o, id);
            put32(o, name);
            put32(o, kind);
            put32(o, bits);
            put32(o, d.len() as u32 / (bits / 8));
            o.extend_from_slice(d);
        });
    }

    pub fn title(&mut self, title: &str) -> Result<(), String> {
        let name = self.atom("_NET_WM_NAME")?;
        let utf8 = self.utf8;
        self.property(name, utf8, 8, title.as_bytes());
        self.property(39, 31, 8, title.as_bytes());
        self.flush()
    }

    /// Gives the task bar our logo, and asks for a title bar in the right mode.
    pub fn look(&mut self, icon: &Canvas, dark: bool) -> Result<(), String> {
        let name = self.atom("_NET_WM_ICON")?;
        let mut d = Vec::new();
        put32(&mut d, icon.w as u32);
        put32(&mut d, icon.h as u32);
        for p in &icon.px {
            put32(&mut d, *p);
        }
        self.property(name, 6, 32, &d);
        let name = self.atom("_GTK_THEME_VARIANT")?;
        let utf8 = self.utf8;
        self.property(name, utf8, 8, if dark { b"dark" } else { b"light" });
        self.flush()
    }

    /// Waits for events, and returns all that have come. None come if `wait` runs out first.
    pub fn events(&mut self, wait: Option<Duration>) -> Result<Vec<Event>, String> {
        if self.input.len() < 32 {
            self.read(wait)?;
        }
        let mut all: Vec<Event> = Vec::new();
        let mut at = 0;
        while self.input.len() >= at + 32 {
            let e = self.input[at..at + 32].to_vec();
            at += if e[0] == 1 { 32 + le32(&e, 4) as usize * 4 } else { 32 };
            let (x, y) = (le16(&e, 24) as u16 as i16 as i32, le16(&e, 26) as u16 as i16 as i32);
            let state = le16(&e, 28);
            let (shift, control) = (state & 1 != 0, state & 4 != 0);
            match e[0] & 127 {
                2 => {
                    let k = self.symbol(e[1] as u32, shift, state & 2 != 0);
                    all.push(Event::Key(k, shift, control, state & 8 != 0));
                }
                3 => {
                    let k = self.symbol(e[1] as u32, false, false);
                    all.push(Event::KeyUp(k));
                }
                4 => all.push(Event::Press(e[1] as i32, x, y, shift, control)),
                5 => all.push(Event::Release(e[1] as i32, x, y)),
                6 => all.push(Event::Move(x, y, shift, control)),
                8 => all.push(Event::Leave),
                12 => {
                    let r = Rect::new(le16(&e, 8) as i32, le16(&e, 10) as i32, le16(&e, 12) as i32, le16(&e, 14) as i32);
                    self.forget(r);
                    all.push(Event::Expose);
                }
                22 => all.push(Event::Resize(le16(&e, 20) as i32, le16(&e, 22) as i32)),
                33 => {
                    if le32(&e, 8) == self.protocols && le32(&e, 12) == self.delete {
                        all.push(Event::Close);
                    }
                }
                _ => {}
            }
        }
        let rest = self.input.split_off(at.min(self.input.len()));
        self.input = rest;
        Ok(all)
    }

    fn symbol(&self, code: u32, shift: bool, caps: bool) -> u32 {
        let at = (code.saturating_sub(self.min_key)) as usize * self.per_key;
        if at + 1 >= self.keys.len() {
            return 0;
        }
        let plain = self.keys[at];
        let upper = if self.per_key > 1 && self.keys[at + 1] != 0 { self.keys[at + 1] } else { plain };
        let letter = plain >= 0x61 && plain <= 0x7a;
        if letter && plain == upper && (shift != caps) {
            return plain - 32;
        }
        if shift != (caps && letter) { upper } else { plain }
    }

    /// Marks a part of the window as not showing what we sent.
    fn forget(&mut self, r: Rect) {
        let r = r.intersect(&self.shown.bounds());
        for y in r.y..r.bottom() {
            let at = (y * self.shown.w + r.x) as usize;
            self.shown.px[at..at + r.w as usize].fill(0);
        }
    }

    /// Shows a frame. Only what differs from the last one in `area` is sent.
    pub fn present(&mut self, c: &Canvas, area: Rect) -> Result<(), String> {
        let mut area = area.intersect(&c.bounds());
        if self.shown.w != c.w || self.shown.h != c.h {
            self.shown = Canvas::new(c.w, c.h, 0);
            area = c.bounds();
        }
        let w = c.w as usize;
        let mut y = area.y;
        while y < area.bottom() {
            let end = (y + 16).min(area.bottom());
            let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, 0, i32::MAX, 0);
            for v in y..end {
                let at = v as usize * w;
                let (a, b) = (at + area.x as usize, at + area.right() as usize);
                let new = &c.px[a..b];
                let old = &self.shown.px[a..b];
                if new == old {
                    continue;
                }
                let mut l = 0;
                while new[l] == old[l] {
                    l += 1;
                }
                let mut r = new.len();
                while new[r - 1] == old[r - 1] {
                    r -= 1;
                }
                x0 = x0.min(area.x + l as i32);
                x1 = x1.max(area.x + r as i32);
                y0 = y0.min(v);
                y1 = v + 1;
            }
            if x1 > x0 {
                self.put(c, Rect::new(x0, y0, x1 - x0, y1 - y0));
            }
            y = end;
        }
        self.flush()
    }

    fn put(&mut self, c: &Canvas, r: Rect) {
        let row = r.w as usize * 4;
        let most = (((self.longest - 64) / row) as i32).max(1);
        let mut y = r.y;
        while y < r.bottom() {
            let h = most.min(r.bottom() - y);
            let words = 6 + (row * h as usize) / 4;
            self.out.extend_from_slice(&[72, 2]);
            if words > 0xffff {
                put16(&mut self.out, 0);
                put32(&mut self.out, words as u32 + 1);
            } else {
                put16(&mut self.out, words as u32);
            }
            let (id, gc, depth) = (self.window, self.gc, self.depth);
            put32(&mut self.out, id);
            put32(&mut self.out, gc);
            put16(&mut self.out, r.w as u32);
            put16(&mut self.out, h as u32);
            put16(&mut self.out, r.x as u32);
            put16(&mut self.out, y as u32);
            self.out.extend_from_slice(&[0, depth, 0, 0]);
            for v in y..y + h {
                let at = (v * c.w + r.x) as usize;
                let line = &c.px[at..at + r.w as usize];
                for p in line {
                    self.out.extend_from_slice(&p.to_le_bytes());
                }
                self.shown.px[at..at + r.w as usize].copy_from_slice(line);
            }
            y += h;
        }
    }
}
