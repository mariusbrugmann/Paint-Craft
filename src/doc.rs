//! An open picture: its layers, selection and history.

use crate::color::{Convert, Icc};
use crate::hdr::{Source, Tone};
use crate::raster::{alpha, argb, blue, div255, green, mix, over, red, with_alpha, Rect};
use std::rc::Rc;

pub const BLENDS: [&str; 30] = [
    "Normal", "Multiply", "Additive", "Color Burn", "Color Dodge", "Reflect", "Glow", "Overlay", "Difference", "Negation", "Lighten",
    "Darken", "Screen", "Xor", "Linear Burn", "Soft Light", "Hard Light", "Vivid Light", "Linear Light", "Pin Light", "Hard Mix", "Exclusion",
    "Subtract", "Divide", "Darker Color", "Lighter Color", "Hue", "Saturation", "Color", "Luminosity",
];
/// The same modes as OpenRaster names them. Those without a name there get a prefix that marks them as ours.
pub const ORA_BLENDS: [&str; 30] = [
    "svg:src-over", "svg:multiply", "svg:plus", "svg:color-burn", "svg:color-dodge", "paintcraft:reflect", "paintcraft:glow", "svg:overlay",
    "svg:difference", "paintcraft:negation", "svg:lighten", "svg:darken", "svg:screen", "paintcraft:xor", "paintcraft:linear-burn",
    "svg:soft-light", "svg:hard-light", "paintcraft:vivid-light", "paintcraft:linear-light", "paintcraft:pin-light", "paintcraft:hard-mix",
    "paintcraft:exclusion", "paintcraft:subtract", "paintcraft:divide", "paintcraft:darker-color", "paintcraft:lighter-color", "svg:hue",
    "svg:saturation", "svg:color", "svg:luminosity",
];
/// And as Photoshop does. It lacks four of them, which get the nearest that it has.
pub const PSD_BLENDS: [&[u8; 4]; 30] = [
    b"norm", b"mul ", b"lddg", b"idiv", b"div ", b"div ", b"div ", b"over", b"diff", b"diff", b"lite", b"dark", b"scrn", b"diff", b"lbrn",
    b"sLit", b"hLit", b"vLit", b"lLit", b"pLit", b"hMix", b"smud", b"fsub", b"fdiv", b"dkCl", b"lgCl", b"hue ", b"sat ", b"colr", b"lum ",
];

#[derive(Clone)]
pub struct Layer {
    pub name: String,
    pub px: Rc<Vec<u32>>,
    pub visible: bool,
    pub opacity: u32,
    pub blend: usize,
}

impl Layer {
    pub fn new(name: &str, size: usize, fill: u32) -> Layer {
        Layer { name: String::from(name), px: Rc::new(vec![fill; size]), visible: true, opacity: 255, blend: 0 }
    }
    pub fn edit(&mut self) -> &mut Vec<u32> {
        Rc::make_mut(&mut self.px)
    }
}

/// Which pixels are selected, a byte each.
#[derive(Clone)]
pub struct Selection {
    pub mask: Rc<Vec<u8>>,
    pub bounds: Rect,
}

#[derive(Clone)]
struct State {
    w: i32,
    h: i32,
    layers: Vec<Layer>,
    active: usize,
    selection: Option<Selection>,
    profile: Option<Icc>,
    hdr: Option<Rc<Source>>,
}

enum Change {
    /// Pixels of one layer. Undoing swaps them with what is there.
    Pixels(usize, Rect, Vec<u32>),
    /// All else. Layers share pixels with their copies, so this is cheap.
    State(State),
}

pub struct Entry {
    pub name: String,
    change: Change,
}

pub struct Doc {
    pub w: i32,
    pub h: i32,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub selection: Option<Selection>,
    /// The colour profile of the pixels. Without one they are sRGB.
    pub profile: Option<Icc>,
    /// What an HDR picture held when it was opened.
    pub hdr: Option<Rc<Source>>,
    pub composite: Vec<u32>,
    pub dirty: Rect,
    pub undo: Vec<Entry>,
    pub redo: Vec<Entry>,
    pub path: String,
    pub name: String,
    pub modified: bool,
    pub zoom: f32,
    pub pan: (f32, f32),
    pub fitted: bool,
}

fn blend_channel(mode: usize, b: u32, t: u32) -> u32 {
    match mode {
        1 => div255(b * t),
        2 => (b + t).min(255),
        3 => {
            if t == 0 { 0 } else { 255 - ((255 - b) * 255 / t).min(255) }
        }
        4 => {
            if t == 255 { 255 } else { (b * 255 / (255 - t)).min(255) }
        }
        5 => {
            if t == 255 { 255 } else { (b * b / (255 - t)).min(255) }
        }
        6 => {
            if b == 255 { 255 } else { (t * t / (255 - b)).min(255) }
        }
        7 => {
            if b < 128 { div255(2 * b * t) } else { 255 - div255(2 * (255 - b) * (255 - t)) }
        }
        8 => b.max(t) - b.min(t),
        9 => 255 + (b + t).min(255) - (b + t).max(255),
        10 => b.max(t),
        11 => b.min(t),
        12 => 255 - div255((255 - b) * (255 - t)),
        13 => b ^ t,
        14 => (b + t).saturating_sub(255),
        15 => {
            let (b, t) = (b as f32 / 255.0, t as f32 / 255.0);
            let r = if t <= 0.5 {
                b - (1.0 - 2.0 * t) * b * (1.0 - b)
            } else {
                let d = if b <= 0.25 { ((16.0 * b - 12.0) * b + 4.0) * b } else { b.sqrt() };
                b + (2.0 * t - 1.0) * (d - b)
            };
            (r * 255.0 + 0.5) as u32
        }
        16 => blend_channel(7, t, b),
        17 => if t < 128 { blend_channel(3, b, 2 * t) } else { blend_channel(4, b, 2 * t - 255) },
        18 => (b + 2 * t).saturating_sub(255).min(255),
        19 => if t < 128 { b.min(2 * t) } else { b.max(2 * t - 255) },
        20 => if b + t >= 255 { 255 } else { 0 },
        21 => b + t - div255(2 * b * t),
        22 => b.saturating_sub(t),
        23 => if t == 0 { 255 } else { (b * 255 / t).min(255) },
        _ => t,
    }
}

fn light_of(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}
/// Moves a colour to another lightness, and back into range.
fn with_light(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - light_of(c);
    let c = [c[0] + d, c[1] + d, c[2] + d];
    let (l, lo, hi) = (light_of(c), c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    c.map(|v| {
        let v = if lo < 0.0 { l + (v - l) * l / (l - lo) } else { v };
        if hi > 255.0 { l + (v - l) * (255.0 - l) / (hi - l) } else { v }
    })
}
fn spread(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}
fn with_spread(c: [f32; 3], s: f32) -> [f32; 3] {
    let (lo, d) = (c[0].min(c[1]).min(c[2]), spread(c));
    c.map(|v| if d > 0.0 { (v - lo) * s / d } else { 0.0 })
}
/// The modes that look at all three channels at once.
fn blend_color(mode: usize, below: u32, top: u32) -> u32 {
    let f = |c: u32| [red(c) as f32, green(c) as f32, blue(c) as f32];
    let (b, t) = (f(below), f(top));
    let r = match mode {
        24 => if light_of(t) < light_of(b) { t } else { b },
        25 => if light_of(t) > light_of(b) { t } else { b },
        26 => with_light(with_spread(t, spread(b)), light_of(b)),
        27 => with_light(with_spread(b, spread(t)), light_of(b)),
        28 => with_light(t, light_of(b)),
        _ => with_light(b, light_of(t)),
    };
    argb(255, (r[0] + 0.5) as u32 & 255, (r[1] + 0.5) as u32 & 255, (r[2] + 0.5) as u32 & 255)
}

/// Puts `top` onto `below` with a blend mode. Where nothing is below, the top colour shows as it is.
pub fn blend(mode: usize, below: u32, top: u32, opacity: u32) -> u32 {
    if mode == 0 || alpha(below) == 0 {
        return over(below, top, opacity);
    }
    let f = if mode >= 24 {
        blend_color(mode, below, top)
    } else {
        argb(
            255,
            blend_channel(mode, red(below), red(top)),
            blend_channel(mode, green(below), green(top)),
            blend_channel(mode, blue(below), blue(top)),
        )
    };
    let c = mix(top | 0xff00_0000, f, alpha(below));
    over(below, with_alpha(c, alpha(top)), opacity)
}

pub fn bounds_of(mask: &[u8], w: i32, h: i32) -> Rect {
    let mut r = Rect::empty();
    for y in 0..h {
        let row = &mask[(y * w) as usize..((y + 1) * w) as usize];
        if let Some(a) = row.iter().position(|v| *v != 0) {
            let mut b = row.len();
            while row[b - 1] == 0 {
                b -= 1;
            }
            r = r.union(&Rect::new(a as i32, y, (b - a) as i32, 1));
        }
    }
    r
}

impl Doc {
    pub fn new(name: &str, w: i32, h: i32, layers: Vec<Layer>) -> Doc {
        let size = w as usize * h as usize;
        let active = layers.len().saturating_sub(1);
        Doc {
            w,
            h,
            layers,
            active,
            selection: None,
            profile: None,
            hdr: None,
            composite: vec![0; size],
            dirty: Rect::new(0, 0, w, h),
            undo: Vec::new(),
            redo: Vec::new(),
            path: String::new(),
            name: String::from(name),
            modified: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
            fitted: false,
        }
    }
    pub fn blank(name: &str, w: i32, h: i32, fill: u32) -> Doc {
        Doc::new(name, w, h, vec![Layer::new("Background", w as usize * h as usize, fill)])
    }
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }
    pub fn touch(&mut self, r: Rect) {
        self.dirty = self.dirty.union(&r.intersect(&self.bounds()));
    }
    pub fn touch_all(&mut self) {
        self.dirty = self.bounds();
    }

    /// Brings the flattened picture up to date, and returns what changed.
    pub fn refresh(&mut self) -> Rect {
        let r = self.dirty;
        self.dirty = Rect::empty();
        if r.is_empty() {
            return r;
        }
        let w = self.w as usize;
        let mut shown: Vec<(&[u32], usize, u32)> = Vec::new();
        for l in &self.layers {
            if l.visible && l.opacity > 0 {
                shown.push((&l.px[..], l.blend, l.opacity));
            }
        }
        let from = r.y as usize * w;
        let to = r.bottom() as usize * w;
        crate::par::rows(&mut self.composite[from..to], w, |i, row| {
            let y = r.y as usize + i;
            let (a, b) = (r.x as usize, r.right() as usize);
            let row = &mut row[a..b];
            row.fill(0);
            for (px, mode, opacity) in &shown {
                let top = &px[y * w + a..y * w + b];
                if *mode == 0 && *opacity == 255 {
                    for (d, s) in row.iter_mut().zip(top.iter()) {
                        *d = if *s >> 24 == 255 { *s } else { over(*d, *s, 255) };
                    }
                } else {
                    for (d, s) in row.iter_mut().zip(top.iter()) {
                        *d = blend(*mode, *d, *s, *opacity);
                    }
                }
            }
        });
        r
    }

    pub fn selected(&self, x: i32, y: i32) -> u32 {
        match &self.selection {
            None => 255,
            Some(s) => s.mask[(y * self.w + x) as usize] as u32,
        }
    }
    pub fn selected_bounds(&self) -> Rect {
        match &self.selection {
            None => self.bounds(),
            Some(s) => s.bounds,
        }
    }
    /// Sets the selection. One that selects nothing means that everything may be edited, as with none.
    pub fn select(&mut self, mask: Option<Vec<u8>>) {
        self.selection = match mask {
            None => None,
            Some(m) => {
                let bounds = bounds_of(&m, self.w, self.h);
                if bounds.is_empty() { None } else { Some(Selection { mask: Rc::new(m), bounds }) }
            }
        };
    }

    fn state(&self) -> State {
        State { w: self.w, h: self.h, layers: self.layers.clone(), active: self.active, selection: self.selection.clone(), profile: self.profile.clone(), hdr: self.hdr.clone() }
    }
    fn push(&mut self, name: &str, change: Change) {
        self.undo.push(Entry { name: String::from(name), change });
        self.redo.clear();
        self.modified = true;
        self.trim();
    }
    /// Keeps the history under about 1 GiB of saved pixels, and 200 steps.
    fn trim(&mut self) {
        let mut total = 0usize;
        let mut keep = 0;
        for e in self.undo.iter().rev() {
            total += match &e.change {
                Change::Pixels(_, _, px) => px.len(),
                Change::State(_) => 1000,
            };
            if keep > 0 && (total > 1 << 28 || keep >= 200) {
                break;
            }
            keep += 1;
        }
        while self.undo.len() > keep {
            self.undo.remove(0);
        }
    }
    /// Remembers the picture before a change to its layers, size or selection.
    pub fn save_state(&mut self, name: &str) {
        let s = self.state();
        self.push(name, Change::State(s));
    }
    /// Records what a tool did to the active layer, given its pixels from before.
    pub fn save_pixels(&mut self, name: &str, before: &Rc<Vec<u32>>, area: Rect) {
        let r = area.intersect(&self.bounds());
        if r.is_empty() {
            return;
        }
        let mut px = Vec::with_capacity(r.w as usize * r.h as usize);
        for y in r.y..r.bottom() {
            let at = (y * self.w + r.x) as usize;
            px.extend_from_slice(&before[at..at + r.w as usize]);
        }
        let layer = self.active;
        self.push(name, Change::Pixels(layer, r, px));
    }
    fn swap(&mut self, change: Change) -> Change {
        match change {
            Change::Pixels(layer, r, mut px) => {
                let w = self.w;
                let to = self.layers[layer].edit();
                for y in 0..r.h {
                    let at = ((y + r.y) * w + r.x) as usize;
                    let from = (y * r.w) as usize;
                    for x in 0..r.w as usize {
                        let held = to[at + x];
                        to[at + x] = px[from + x];
                        px[from + x] = held;
                    }
                }
                self.active = layer;
                self.touch(r);
                Change::Pixels(layer, r, px)
            }
            Change::State(s) => {
                let now = self.state();
                if s.w != self.w || s.h != self.h {
                    self.composite = vec![0; s.w as usize * s.h as usize];
                    self.fitted = false;
                }
                self.w = s.w;
                self.h = s.h;
                self.layers = s.layers;
                self.active = s.active;
                self.selection = s.selection;
                self.profile = s.profile;
                self.hdr = s.hdr;
                self.touch_all();
                Change::State(now)
            }
        }
    }
    pub fn step_back(&mut self) {
        if let Some(e) = self.undo.pop() {
            let change = self.swap(e.change);
            self.redo.push(Entry { name: e.name, change });
            self.modified = true;
        }
    }
    pub fn step_forward(&mut self) {
        if let Some(e) = self.redo.pop() {
            let change = self.swap(e.change);
            self.undo.push(Entry { name: e.name, change });
            self.modified = true;
        }
    }

    pub fn add_layer(&mut self, name: &str, px: Option<Vec<u32>>) {
        self.save_state("Add layer");
        let mut l = Layer::new(name, 0, 0);
        l.px = Rc::new(px.unwrap_or(vec![0; self.w as usize * self.h as usize]));
        self.active += 1;
        self.layers.insert(self.active, l);
        self.touch_all();
    }
    pub fn duplicate_layer(&mut self) {
        self.save_state("Duplicate layer");
        let mut l = self.layers[self.active].clone();
        l.name = format!("{} copy", l.name);
        self.active += 1;
        self.layers.insert(self.active, l);
        self.touch_all();
    }
    pub fn delete_layer(&mut self) {
        if self.layers.len() > 1 {
            self.save_state("Delete layer");
            self.layers.remove(self.active);
            self.active = self.active.min(self.layers.len() - 1);
            self.touch_all();
        }
    }
    pub fn merge_down(&mut self) {
        if self.active == 0 {
            return;
        }
        self.save_state("Merge layer down");
        let top = self.layers.remove(self.active);
        self.active -= 1;
        if top.visible {
            let below = &mut self.layers[self.active];
            for (d, s) in below.edit().iter_mut().zip(top.px.iter()) {
                *d = blend(top.blend, *d, *s, top.opacity);
            }
        }
        self.touch_all();
    }
    pub fn move_layer(&mut self, up: bool) {
        let to = if up { self.active + 1 } else { self.active.wrapping_sub(1) };
        if to < self.layers.len() {
            self.save_state("Move layer");
            self.layers.swap(self.active, to);
            self.active = to;
            self.touch_all();
        }
    }
    pub fn flatten(&mut self) {
        self.refresh();
        self.save_state("Flatten");
        let mut l = Layer::new("Background", 0, 0);
        l.px = Rc::new(self.composite.clone());
        self.layers = vec![l];
        self.active = 0;
        self.touch_all();
    }

    /// Rebuilds every layer at a new size, where `f` gives each pixel's source.
    fn rebuild<F: Fn(i32, i32) -> (i32, i32)>(&mut self, name: &str, w: i32, h: i32, fill: u32, f: F) {
        self.save_state(name);
        let (ow, oh) = (self.w, self.h);
        for (i, l) in self.layers.iter_mut().enumerate() {
            let mut out = vec![if i == 0 { fill } else { 0 }; w as usize * h as usize];
            for y in 0..h {
                for x in 0..w {
                    let (sx, sy) = f(x, y);
                    if sx >= 0 && sy >= 0 && sx < ow && sy < oh {
                        out[(y * w + x) as usize] = l.px[(sy * ow + sx) as usize];
                    }
                }
            }
            l.px = Rc::new(out);
        }
        self.hdr = self.hdr.as_ref().filter(|s| s.light.w == ow && s.light.h == oh).map(|s| Rc::new(s.moved(w, h, f)));
        self.resized(w, h);
    }
    fn resized(&mut self, w: i32, h: i32) {
        self.w = w;
        self.h = h;
        self.selection = None;
        self.composite = vec![0; w as usize * h as usize];
        self.fitted = false;
        self.touch_all();
    }
    pub fn rotate(&mut self, clockwise: bool) {
        let (w, h) = (self.w, self.h);
        self.rebuild("Rotate", h, w, 0, |x, y| if clockwise { (y, h - 1 - x) } else { (w - 1 - y, x) });
    }
    pub fn flip(&mut self, across: bool) {
        let (w, h) = (self.w, self.h);
        self.rebuild("Flip", w, h, 0, |x, y| if across { (w - 1 - x, y) } else { (x, h - 1 - y) });
    }
    pub fn crop(&mut self) {
        let r = self.selected_bounds();
        if self.selection.is_some() {
            self.rebuild("Crop to selection", r.w, r.h, 0, |x, y| (x + r.x, y + r.y));
        }
    }
    pub fn canvas_size(&mut self, w: i32, h: i32, fill: u32) {
        let (dx, dy) = ((w - self.w) / 2, (h - self.h) / 2);
        self.rebuild("Canvas size", w, h, fill, |x, y| (x - dx, y - dy));
    }
    pub fn resize(&mut self, w: i32, h: i32, smooth: bool) {
        self.save_state("Resize image");
        let (ow, oh) = (self.w, self.h);
        for l in self.layers.iter_mut() {
            l.px = Rc::new(crate::image::resize(&l.px, ow, oh, w, h, smooth));
        }
        // No pixel is what it was, so none has its full light any more.
        self.hdr = None;
        self.resized(w, h);
    }

    /// Says that the pixels have another profile, which changes how they look and not their values.
    pub fn assign_profile(&mut self, p: Option<Icc>) {
        self.save_state("Assign colour profile");
        self.profile = p;
        self.touch_all();
    }
    /// Changes the values of all pixels so that they look the same in another profile.
    pub fn convert_profile(&mut self, p: Option<Icc>) {
        self.save_state("Convert to colour profile");
        if let Some(c) = Convert::new(&self.profile, &p) {
            let w = self.w as usize;
            for l in self.layers.iter_mut() {
                c.pixels(l.edit(), w);
            }
        }
        self.profile = p;
        self.touch_all();
    }
    /// The flattened picture in sRGB.
    pub fn flat_srgb(&self) -> Vec<u32> {
        let mut px = self.composite.clone();
        if let Some(c) = Convert::new(&self.profile, &None) {
            c.pixels(&mut px, self.w as usize);
        }
        px
    }
    /// Maps an HDR picture's range anew. Pixels that were painted since it opened stay as they are.
    pub fn retone(&mut self, tone: Tone) {
        if let Some(s) = self.hdr.clone() {
            let shown = Rc::new(s.light.map(tone));
            for l in self.layers.iter_mut() {
                if l.px.len() == shown.len() {
                    let out: Vec<u32> = l.px.iter().zip(s.shown.iter().zip(shown.iter())).map(|(p, (old, new))| if p == old { *new } else { *p }).collect();
                    l.px = Rc::new(out);
                }
            }
            self.hdr = Some(Rc::new(Source { light: s.light.clone(), tone, shown }));
            self.touch_all();
        }
    }

    /// The selected pixels of the active layer, cut to their bounds.
    pub fn copy(&self) -> crate::image::Image {
        let r = self.selected_bounds();
        let l = &self.layers[self.active];
        let mut px = Vec::with_capacity(r.w as usize * r.h as usize);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let p = l.px[(y * self.w + x) as usize];
                px.push(with_alpha(p, div255(alpha(p) * self.selected(x, y))));
            }
        }
        crate::image::Image { w: r.w, h: r.h, px }
    }
    /// Clears or fills the selected part of the active layer.
    pub fn fill_selection(&mut self, name: &str, color: u32) {
        let r = self.selected_bounds();
        let before = self.layers[self.active].px.clone();
        let mask = self.selection.clone();
        let w = self.w;
        let px = self.layers[self.active].edit();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = (y * w + x) as usize;
                let m = match &mask {
                    Some(s) => s.mask[i] as u32,
                    None => 255,
                };
                px[i] = if color == 0 { with_alpha(px[i], div255(alpha(px[i]) * (255 - m))) } else { over(px[i], color, m) };
            }
        }
        self.save_pixels(name, &before, r);
        self.touch(r);
    }
}
