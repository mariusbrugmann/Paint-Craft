//! Controls. Each one draws itself and answers whether it was used, so there is no tree of widgets.

use crate::font::Fonts;
use crate::icons::Icons;
use crate::lang::{raw, tr};
use crate::raster::{mix, Canvas, Rect};
use crate::theme::Theme;
use crate::window;

#[derive(Clone, Copy)]
pub struct Key {
    pub sym: u32,
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
}

pub struct Ui {
    pub c: Canvas,
    pub fonts: Fonts,
    pub icons: Icons,
    pub t: Theme,
    pub x: i32,
    pub y: i32,
    /// The middle of the pixel that the mouse is on. With a scale, there are several to a unit.
    pub fine: (f32, f32),
    pub shift: bool,
    pub control: bool,
    /// The left button went down, or up, in this frame.
    pub pressed: bool,
    pub released: bool,
    pub right_pressed: bool,
    pub down: bool,
    pub wheel: i32,
    pub keys: Vec<Key>,
    /// Where the left button went down.
    pub from: (i32, i32),
    /// The slider or field that is held, by name.
    pub held: String,
    /// The text field that has the keyboard, and its text while it's edited.
    pub focus: String,
    pub draft: String,
    /// Whether the whole text is selected, so that typing replaces it.
    pub fresh: bool,
    /// Whether what is drawn now can be used. It's off under a menu or a dialog.
    pub live: bool,
    pub tip: Option<(Rect, String)>,
    pub again: bool,
}

pub const BODY: f32 = 13.0;

impl Ui {
    pub fn new(w: i32, h: i32, scale: f32, t: Theme) -> Ui {
        Ui {
            c: Canvas::scaled(w, h, scale, t.base),
            fonts: Fonts::load(),
            icons: Icons::new(),
            t,
            x: -1,
            y: -1,
            fine: (-1.0, -1.0),
            shift: false,
            control: false,
            pressed: false,
            released: false,
            right_pressed: false,
            down: false,
            wheel: 0,
            keys: Vec::new(),
            from: (-1, -1),
            held: String::new(),
            focus: String::new(),
            fresh: false,
            draft: String::new(),
            live: true,
            tip: None,
            again: false,
        }
    }
    /// Takes the mouse's place in pixels, and returns it in units.
    pub fn point(&mut self, x: i32, y: i32) -> (i32, i32) {
        self.fine = ((x as f32 + 0.5) / self.c.scale, (y as f32 + 0.5) / self.c.scale);
        self.x = self.fine.0.floor() as i32;
        self.y = self.fine.1.floor() as i32;
        (self.x, self.y)
    }
    pub fn over(&self, r: &Rect) -> bool {
        self.live && self.held.is_empty() && r.contains(self.x, self.y) && self.c.clip.contains(self.x, self.y)
    }
    /// A full click: down and up inside `r`.
    pub fn clicked(&self, r: &Rect) -> bool {
        self.released && self.over(r) && r.contains(self.from.0, self.from.1)
    }
    pub fn width(&self, s: &str, size: f32) -> i32 {
        self.fonts.width(tr(s), size).ceil() as i32
    }
    pub fn text(&mut self, s: &str, x: i32, y: i32, size: f32, color: u32) -> i32 {
        self.fonts.draw(&mut self.c, tr(s), size, x as f32, y, color, false) as i32
    }
    pub fn bold(&mut self, s: &str, x: i32, y: i32, size: f32, color: u32) -> i32 {
        self.fonts.draw(&mut self.c, tr(s), size, x as f32, y, color, true) as i32
    }
    /// Text centred up and down in `r`, and cut with an ellipsis if it's too long.
    pub fn label(&mut self, s: &str, r: Rect, size: f32, color: u32) {
        let s = self.fit(s, r.w, size);
        self.text(&s, r.x, r.y + (r.h + (size * 0.72) as i32) / 2, size, color);
    }
    /// The text as it's shown, cut to a width.
    pub fn fit(&self, s: &str, w: i32, size: f32) -> String {
        if self.width(s, size) <= w {
            return raw(tr(s));
        }
        let mut t: Vec<char> = tr(s).chars().collect();
        while t.pop().is_some() {
            let cut: String = raw(&(t.iter().collect::<String>() + "\u{2026}"));
            if self.width(&cut, size) <= w {
                return cut;
            }
        }
        String::new()
    }
    pub fn center(&mut self, s: &str, r: Rect, size: f32, color: u32) {
        let w = self.width(s, size);
        self.label(s, Rect::new(r.x + ((r.w - w) / 2).max(0), r.y, r.w, r.h), size, color);
    }
    pub fn card(&mut self, r: Rect) {
        let t = self.t;
        self.c.round(r, 8.0, t.panel);
        self.c.round_border(r, 8.0, t.line);
    }
    pub fn floating(&mut self, r: Rect) {
        let t = self.t;
        self.c.shadow(r, 8.0, if t.dark { 14 } else { 7 });
        self.c.round(r, 8.0, t.raised);
        self.c.round_border(r, 8.0, if t.dark { 0x30ffffff } else { 0x24000000 });
    }
    pub fn hint(&mut self, r: Rect, s: &str) {
        if self.over(&r) && !self.down && !s.is_empty() {
            self.tip = Some((r, String::from(s)));
        }
    }
    fn wash(&mut self, r: Rect, radius: f32) {
        if self.over(&r) {
            let c = if self.down && r.contains(self.from.0, self.from.1) { self.t.pressed } else { self.t.hover };
            self.c.round(r, radius, c);
        }
    }

    pub fn icon_button(&mut self, r: Rect, icon: &str, on: bool, enabled: bool, tip: &str) -> bool {
        let t = self.t;
        if on {
            self.c.round(r, 5.0, t.fill);
        } else if enabled {
            self.wash(r, 5.0);
        }
        let color = if on { t.on_fill } else if enabled { t.text } else { mix(t.faint, t.panel, 110) };
        let size = (r.h - 12).min(22).max(14);
        self.icons.draw(&mut self.c, icon, r.x + (r.w - size) / 2, r.y + (r.h - size) / 2, size, color);
        self.hint(r, tip);
        enabled && self.clicked(&r)
    }

    pub fn button(&mut self, r: Rect, s: &str, main: bool) -> bool {
        let t = self.t;
        if main {
            let over = self.over(&r);
            self.c.round(r, 5.0, if over { mix(t.fill, t.panel, 28) } else { t.fill });
            self.center(s, r, BODY, t.on_fill);
        } else {
            self.c.round(r, 5.0, t.control);
            self.wash(r, 5.0);
            self.c.round_border(r, 5.0, t.line);
            self.center(s, r, BODY, t.text);
        }
        self.clicked(&r)
    }

    /// A row of choices, one of which is on.
    pub fn segments(&mut self, x: i32, y: i32, names: &[&str], at: usize) -> usize {
        self.segments_in(Rect::new(x, y, 10_000, 30), names, at)
    }
    /// A choice that isn't wider than `r`: long names get less room around them first, and are cut short last.
    pub fn segments_in(&mut self, r: Rect, names: &[&str], at: usize) -> usize {
        let t = self.t;
        let mut out = at;
        let text: Vec<i32> = names.iter().map(|n| self.width(n, BODY)).collect();
        let n = names.len() as i32;
        let room = r.w - 4;
        let pad = ((room - text.iter().sum::<i32>()) / n).max(8).min(22);
        let mut wide = text.clone();
        while wide.iter().sum::<i32>() + pad * n > room {
            match wide.iter_mut().max() {
                Some(w) if *w > 8 => *w -= 1,
                _ => break,
            }
        }
        let (mut x, y) = (r.x + 2, r.y);
        let r = Rect::new(r.x, y, wide.iter().sum::<i32>() + pad * n + 4, 30);
        self.c.round(r, 6.0, t.control);
        self.c.round_border(r, 6.0, t.line);
        for (i, name) in names.iter().enumerate() {
            let b = Rect::new(x, y + 2, wide[i] + pad, 26);
            if i == at {
                self.c.round(b, 5.0, t.fill);
            } else {
                self.wash(b, 5.0);
            }
            let short = self.fit(name, wide[i], BODY);
            self.center(&short, b, BODY, if i == at { t.on_fill } else { t.text });
            if wide[i] < text[i] {
                self.hint(b, name);
            }
            if self.clicked(&b) {
                out = i;
            }
            x += b.w;
        }
        out
    }

    pub fn toggle(&mut self, x: i32, y: i32, s: &str, on: bool) -> bool {
        let t = self.t;
        let w = self.width(s, BODY);
        let r = Rect::new(x, y, 44 + w + 8, 30);
        let b = Rect::new(x, y + 6, 36, 18);
        if on {
            self.c.round(b, 9.0, t.fill);
            self.c.circle(x as f32 + 27.0, y as f32 + 15.0, 6.0, t.on_fill);
        } else {
            self.c.round_border(b, 9.0, t.faint);
            self.c.circle(x as f32 + 9.0, y as f32 + 15.0, 5.0, t.dim);
        }
        self.label(s, Rect::new(x + 44, y, w + 4, 30), BODY, t.text);
        if self.clicked(&r) { !on } else { on }
    }

    pub fn slider(&mut self, id: &str, r: Rect, value: f32, min: f32, max: f32) -> f32 {
        let t = self.t;
        let mut v = value;
        if self.pressed && self.over(&r) {
            self.held = String::from(id);
            self.focus = String::new();
        }
        let (a, b) = (r.x + 8, r.right() - 8);
        if self.held == id {
            v = min + ((self.x - a) as f32 / (b - a).max(1) as f32).max(0.0).min(1.0) * (max - min);
        } else if self.over(&r) && self.wheel != 0 {
            v = (v + self.wheel as f32 * ((max - min) / 100.0).max(1.0)).max(min).min(max);
        }
        let at = a + (((v - min) / (max - min).max(0.0001)).max(0.0).min(1.0) * (b - a) as f32) as i32;
        let y = r.y + r.h / 2;
        self.c.round(Rect::new(a, y - 2, b - a, 4), 2.0, if t.dark { 0xff6a6a6a } else { 0xffb4b4b4 });
        // From zero, where a value can be negative.
        let zero = a + (((0.0f32.max(min) - min) / (max - min).max(0.0001)) * (b - a) as f32) as i32;
        self.c.round(Rect::new(at.min(zero), y - 2, (at - zero).abs().max(1), 4), 2.0, t.fill);
        let big = self.held == id || self.over(&r);
        self.c.circle(at as f32, y as f32, 9.0, if t.dark { 0xff454545 } else { 0xffffffff });
        if !t.dark {
            self.c.circle(at as f32, y as f32, 9.0, 0x12000000);
        }
        self.c.circle(at as f32, y as f32, if big { 6.5 } else { 5.0 }, t.fill);
        v
    }

    /// Gives a field the keyboard, with its text selected.
    pub fn focus_on(&mut self, id: &str, value: &str) {
        self.focus = String::from(id);
        self.draft = String::from(value);
        self.fresh = true;
    }

    /// A field of text. Returns the text once Enter is pressed or the focus leaves.
    pub fn field(&mut self, id: &str, r: Rect, value: &str) -> Option<String> {
        let t = self.t;
        let mut out = None;
        let on = self.focus == id;
        self.c.round(r, 5.0, if on { t.panel } else { t.control });
        self.c.round_border(r, 5.0, t.line);
        if on {
            for k in std::mem::take(&mut self.keys) {
                match k.sym {
                    window::BACKSPACE | window::DELETE => {
                        if self.fresh {
                            self.draft = String::new();
                        } else if k.sym == window::BACKSPACE {
                            self.draft.pop();
                        }
                        self.fresh = false;
                    }
                    window::ENTER | 0xff8d => {
                        out = Some(self.draft.clone());
                        self.focus = String::new();
                        self.keys.push(k);
                    }
                    window::ESCAPE | window::TAB => {
                        self.focus = String::new();
                    }
                    _ => {
                        if let Some(c) = typed(&k) {
                            if self.fresh {
                                self.draft = String::new();
                            }
                            self.fresh = false;
                            self.draft.push(c);
                        } else if k.control && (k.sym | 32) == 'a' as u32 {
                            self.fresh = true;
                        } else if k.sym >= 0xff50 && k.sym <= 0xff58 {
                            // Home, End and the arrows drop the selection.
                            self.fresh = false;
                        }
                    }
                }
            }
            self.c.round(Rect::new(r.x + 1, r.bottom() - 2, r.w - 2, 2), 1.0, t.fill);
        }
        let shown = if self.focus == id { self.draft.clone() } else { String::from(value) };
        let inner = Rect::new(r.x + 9, r.y, r.w - 16, r.h);
        let shown = raw(&shown);
        let w = self.width(&shown, BODY);
        let clip = self.c.clip;
        self.c.clip = clip.intersect(&inner);
        let x = if self.focus == id && w > inner.w - 3 { inner.x + inner.w - 3 - w } else { inner.x };
        if self.focus == id {
            if self.fresh {
                self.c.fill_rect(Rect::new(x - 1, r.y + 7, w + 2, r.h - 14), crate::raster::with_alpha(t.fill, 90));
            }
            let end = self.text(&shown, x, r.y + (r.h + 9) / 2, BODY, t.text);
            self.c.fill_rect(Rect::new(end + 1, r.y + 7, 1, r.h - 14), t.text);
        } else {
            self.label(&shown, inner, BODY, t.text);
        }
        self.c.clip = clip;
        if self.pressed && self.live {
            if self.over(&r) && self.focus != id {
                self.focus_on(id, value);
                self.again = true;
            } else if self.focus == id && self.over(&r) {
                self.fresh = false;
            } else if self.focus == id && !r.contains(self.x, self.y) {
                out = Some(self.draft.clone());
                self.focus = String::new();
            }
        }
        out
    }

    /// A named slider with a number that can be typed.
    pub fn number(&mut self, id: &str, r: Rect, name: &str, value: f32, min: f32, max: f32) -> f32 {
        let dim = self.t.dim;
        self.label(name, Rect::new(r.x, r.y, r.w - 60, 20), 12.0, dim);
        let mut v = self.slider(id, Rect::new(r.x - 4, r.y + 20, r.w - 58, 26), value, min, max);
        if v != value {
            v = v.round();
        }
        let f = Rect::new(r.right() - 54, r.y + 20, 54, 26);
        if let Some(s) = self.field(&format!("{}#", id), f, &format!("{}", v.round() as i32)) {
            if let Ok(n) = s.trim().parse::<f32>() {
                if n.is_finite() {
                    v = n.max(min).min(max);
                }
            }
        }
        v
    }

    /// A closed list. Returns whether it was clicked, for the caller to open a menu.
    pub fn dropdown(&mut self, r: Rect, s: &str) -> bool {
        let t = self.t;
        self.c.round(r, 5.0, t.control);
        self.wash(r, 5.0);
        self.c.round_border(r, 5.0, t.line);
        self.label(s, Rect::new(r.x + 9, r.y, r.w - 32, r.h), BODY, t.text);
        self.icons.draw(&mut self.c, "chevron", r.right() - 22, r.y + (r.h - 16) / 2, 16, t.dim);
        self.clicked(&r)
    }

    pub fn draw_tip(&mut self) {
        if let Some((r, s)) = self.tip.take() {
            let w = self.width(&s, 12.0) + 18;
            let mut x = r.x + r.w / 2 - w / 2;
            let mut y = r.bottom() + 8;
            if y + 28 > self.c.bounds().h {
                y = r.y - 34;
            }
            x = x.max(6).min(self.c.bounds().w - w - 6);
            let b = Rect::new(x, y, w, 26);
            self.floating(b);
            let c = self.t.text;
            self.center(&s, b, 12.0, c);
        }
    }

    /// Forgets what lasted only for this frame.
    pub fn end(&mut self) {
        self.pressed = false;
        self.released = false;
        self.right_pressed = false;
        self.wheel = 0;
        self.keys.clear();
        if !self.down {
            self.held = String::new();
        }
    }
}

/// The character that a key types, if any.
pub fn typed(k: &Key) -> Option<char> {
    if k.control || k.alt {
        return None;
    }
    let s = k.sym;
    if (s >= 0x20 && s < 0x7f) || (s >= 0xa0 && s <= 0xff) {
        return char::from_u32(s);
    }
    if s >= 0xffb0 && s <= 0xffb9 {
        return char::from_u32(s - 0xffb0 + 48);
    }
    if s == 0xffae {
        return Some('.');
    }
    if s == 0xffad {
        return Some('-');
    }
    if s & 0xff00_0000 == 0x0100_0000 { char::from_u32(s & 0xff_ffff) } else { None }
}
