//! Brushes: their settings, the presets, and how a stroke is laid down.

use crate::doc::Doc;
use crate::raster::{alpha, div255, over, rasterize, with_alpha, Path, Rect};
use std::rc::Rc;

/// A brush's tip, from a file.
#[derive(Clone)]
pub struct Tip {
    pub name: String,
    pub w: i32,
    pub h: i32,
    pub cover: Rc<Vec<u8>>,
    /// The distance between dabs, in percent of the size.
    pub spacing: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ink {
    Color(u32),
    Erase,
    /// Copies from this far away.
    Clone(i32, i32),
}

pub const NIBS: [&str; 8] = ["Round", "Square", "Diamond", "Triangle", "Hexagon", "Star", "Cross", "Bar"];

/// The corners of a nib of radius 1, or none for the round one. Each is seen whole from the middle.
fn corners(nib: usize) -> Vec<(f32, f32)> {
    let ring = |n: i32, turn: f32, inner: f32| -> Vec<(f32, f32)> {
        (0..n)
            .map(|k| {
                let a = (k as f32 / n as f32 + turn) * std::f32::consts::TAU;
                let r = if k % 2 == 1 { inner } else { 1.0 };
                (a.cos() * r, a.sin() * r)
            })
            .collect()
    };
    match nib {
        1 => vec![(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)],
        2 => ring(4, 0.0, 1.0),
        3 => ring(3, -0.25, 1.0),
        4 => ring(6, 0.0, 1.0),
        5 => ring(10, -0.25, 0.42),
        6 => {
            let a = 0.32;
            vec![(-a, -1.0), (a, -1.0), (a, -a), (1.0, -a), (1.0, a), (a, a), (a, 1.0), (-a, 1.0), (-a, a), (-1.0, a), (-1.0, -a), (-a, -a)]
        }
        7 => vec![(-1.0, -0.12), (1.0, -0.12), (1.0, 0.12), (-1.0, 0.12)],
        _ => Vec::new(),
    }
}

/// Everything about a brush but its colour. Percentages are from 0 to 100.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Brush {
    pub nib: usize,
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub flow: f32,
    /// Between dabs, in percent of the size. 0 leaves no gaps.
    pub spacing: f32,
    pub angle: f32,
    pub roundness: f32,
    pub scatter: f32,
    pub size_jitter: f32,
    pub angle_jitter: f32,
    pub flow_jitter: f32,
    pub grain: f32,
    pub smoothing: f32,
    /// Turns with the stroke.
    pub follow: bool,
    pub smooth_edges: bool,
    /// What a pen's pressure changes: nothing, the size, the opacity, or both.
    pub pressure: usize,
    /// The size at the lightest touch, in percent.
    pub least: f32,
    /// Lets the speed of a mouse stand in for pressure.
    pub speed: bool,
}

pub const PLAIN: Brush = Brush {
    nib: 0,
    size: 12.0,
    hardness: 100.0,
    opacity: 100.0,
    flow: 100.0,
    spacing: 0.0,
    angle: 0.0,
    roundness: 100.0,
    scatter: 0.0,
    size_jitter: 0.0,
    angle_jitter: 0.0,
    flow_jitter: 0.0,
    grain: 0.0,
    smoothing: 0.0,
    follow: false,
    smooth_edges: true,
    pressure: 1,
    least: 10.0,
    speed: false,
};

pub const PRESETS: [(&str, Brush); 18] = [
    ("Hard round", PLAIN),
    ("Soft round", Brush { size: 40.0, hardness: 0.0, ..PLAIN }),
    ("Square", Brush { nib: 1, size: 20.0, ..PLAIN }),
    ("Crisp pixels", Brush { nib: 1, size: 8.0, smooth_edges: false, ..PLAIN }),
    ("Smooth ink", Brush { size: 6.0, smoothing: 75.0, ..PLAIN }),
    ("Calligraphy pen", Brush { size: 26.0, angle: 135.0, roundness: 16.0, smoothing: 35.0, ..PLAIN }),
    ("Highlighter", Brush { nib: 1, size: 32.0, opacity: 40.0, roundness: 40.0, angle: 90.0, ..PLAIN }),
    ("Airbrush", Brush { size: 90.0, hardness: 0.0, flow: 8.0, spacing: 6.0, ..PLAIN }),
    ("Spray paint", Brush { size: 5.0, hardness: 60.0, flow: 70.0, spacing: 12.0, scatter: 600.0, size_jitter: 80.0, flow_jitter: 60.0, ..PLAIN }),
    ("Chalk", Brush { size: 26.0, hardness: 70.0, flow: 60.0, spacing: 8.0, roundness: 55.0, scatter: 8.0, angle_jitter: 25.0, grain: 85.0, ..PLAIN }),
    ("Dry bristle", Brush { nib: 7, size: 40.0, hardness: 80.0, flow: 45.0, spacing: 4.0, angle: 90.0, follow: true, flow_jitter: 60.0, grain: 70.0, ..PLAIN }),
    ("Dots", Brush { size: 12.0, spacing: 180.0, ..PLAIN }),
    ("Dashes", Brush { nib: 1, size: 18.0, spacing: 160.0, roundness: 35.0, follow: true, ..PLAIN }),
    ("Star scatter", Brush { nib: 5, size: 30.0, spacing: 90.0, scatter: 120.0, size_jitter: 70.0, angle_jitter: 100.0, ..PLAIN }),
    ("Brush pen", Brush { size: 18.0, least: 4.0, smoothing: 45.0, speed: true, ..PLAIN }),
    ("Pencil sketch", Brush { size: 5.0, hardness: 50.0, flow: 55.0, spacing: 10.0, scatter: 12.0, grain: 90.0, pressure: 3, least: 40.0, ..PLAIN }),
    ("Watercolor", Brush { size: 60.0, hardness: 15.0, opacity: 45.0, flow: 30.0, spacing: 5.0, size_jitter: 25.0, grain: 35.0, pressure: 3, least: 50.0, ..PLAIN }),
    ("Marker", Brush { nib: 1, size: 22.0, hardness: 90.0, opacity: 85.0, roundness: 35.0, angle: 45.0, pressure: 2, ..PLAIN }),
];

pub const MAX_SIZE: f32 = 1000.0;

impl Brush {
    /// All of it as numbers, to keep in a file.
    pub fn numbers(&self) -> [f32; 19] {
        [
            self.nib as f32, self.size, self.hardness, self.opacity, self.flow, self.spacing, self.angle, self.roundness, self.scatter, self.size_jitter,
            self.angle_jitter, self.flow_jitter, self.grain, self.smoothing, self.follow as u8 as f32, self.smooth_edges as u8 as f32,
            self.pressure as f32, self.least, self.speed as u8 as f32,
        ]
    }
    pub fn from_numbers(v: &[f32]) -> Option<Brush> {
        // Files from before pens were known are shorter.
        if (v.len() != 16 && v.len() != 19) || v.iter().any(|n| !n.is_finite()) {
            return None;
        }
        let part = |k: usize, max: f32| v[k].max(0.0).min(max);
        Some(Brush {
            nib: part(0, NIBS.len() as f32 - 1.0) as usize,
            size: part(1, MAX_SIZE).max(1.0),
            hardness: part(2, 100.0),
            opacity: part(3, 100.0).max(1.0),
            flow: part(4, 100.0).max(1.0),
            spacing: part(5, 400.0),
            angle: part(6, 360.0),
            roundness: part(7, 100.0).max(5.0),
            scatter: part(8, 1000.0),
            size_jitter: part(9, 100.0),
            angle_jitter: part(10, 100.0),
            flow_jitter: part(11, 100.0),
            grain: part(12, 100.0),
            smoothing: part(13, 100.0),
            follow: v[14] > 0.5,
            smooth_edges: v[15] > 0.5,
            pressure: if v.len() > 16 { part(16, 3.0) as usize } else { 1 },
            least: if v.len() > 16 { part(17, 100.0) } else { 10.0 },
            speed: v.len() > 16 && v[18] > 0.5,
        })
    }

    /// The nib's outline around 0, 0.
    pub fn outline(&self, size: f32, angle: f32) -> Path {
        let mut p = Path::new();
        let c = corners(self.nib);
        if c.is_empty() {
            p.ellipse(0.0, 0.0, size / 2.0, size / 2.0);
        } else {
            p.contours.push(c);
            p = p.transform(size / 2.0, 0.0, 0.0);
        }
        let flat = self.roundness / 100.0;
        let (s, k) = angle.to_radians().sin_cos();
        for v in p.contours[0].iter_mut() {
            let (x, y) = (v.0, v.1 * flat);
            *v = (x * k - y * s, x * s + y * k);
        }
        p
    }

    fn varies(&self) -> bool {
        self.scatter > 0.0 || self.size_jitter > 0.0 || self.angle_jitter > 0.0 || self.flow_jitter > 0.0
    }
}

struct Dab {
    x: f32,
    y: f32,
    size: f32,
    /// In degrees.
    angle: f32,
    flow: f32,
    /// The most that it covers, however many dabs overlap.
    most: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// All within a radius of the line.
    Capsule,
    /// All that a hard nib passes over, exactly.
    Sweep,
    Dabs,
    /// Whole pixels, for the pencil.
    Pixels,
}

/// A stroke in progress. Its coverage is gathered in one mask and laid over the pixels from before,
/// so a stroke that crosses itself stays even.
pub struct Stroke {
    pub before: Rc<Vec<u32>>,
    mask: Vec<u8>,
    pub area: Rect,
    last: (f32, f32),
    /// Where the mouse is. With smoothing, the stroke is still on its way there.
    pub goal: (f32, f32),
    left: f32,
    turn: Option<f32>,
    brush: Brush,
    way: Way,
    ink: Ink,
    tip: Option<Tip>,
    seed: u32,
    /// How hard the pen presses, from 0 to 1, and did at the last point. A mouse always presses fully.
    force: f32,
    was: f32,
}

/// The points of `p` that a rubber band around them would touch, in order.
fn hull(mut p: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for _ in 0..2 {
        let start = out.len();
        for q in &p {
            while out.len() >= start + 2 {
                let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                if (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0) > 0.0 {
                    break;
                }
                out.pop();
            }
            out.push(*q);
        }
        out.pop();
        p.reverse();
    }
    out
}

/// How much paper with this grain takes at a pixel, from 0 to 255.
fn paper(x: i32, y: i32, grain: f32) -> u32 {
    let noise = |x: i32, y: i32| {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
        h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
        ((h ^ h >> 13) & 255) as f32 / 255.0
    };
    let n = noise(x, y) * 0.5 + noise(x >> 1, y >> 1) * 0.3 + noise(x >> 2, y >> 2) * 0.2;
    let n = ((n - 0.32) * 2.8).max(0.0).min(1.0);
    ((1.0 - n * grain / 100.0) * 255.0) as u32
}

/// Coverage at `d` pixels inside an edge, with a soft part `soft` pixels wide.
fn edge(d: f32, soft: f32, hard: bool) -> f32 {
    if hard {
        return (d + 0.5).max(0.0).min(1.0);
    }
    let v = ((d + 0.5) / (soft + 0.5)).max(0.0).min(1.0);
    v * v * (3.0 - 2.0 * v)
}

impl Stroke {
    /// A stroke that takes no notice of pressure.
    pub fn new(doc: &Doc, brush: Brush, ink: Ink, tip: Option<Tip>, x: f32, y: f32) -> Stroke {
        Stroke::pen(doc, Brush { pressure: 0, ..brush }, ink, tip, x, y)
    }
    pub fn pen(doc: &Doc, brush: Brush, ink: Ink, tip: Option<Tip>, x: f32, y: f32) -> Stroke {
        let mut brush = brush;
        brush.size = brush.size.max(1.0);
        let mut solid = brush.flow >= 100.0 && brush.spacing <= 0.0 && !brush.varies() && tip.is_none();
        let round = solid && brush.nib == 0 && brush.roundness >= 100.0;
        solid &= brush.pressure == 0;
        let way = if round {
            Way::Capsule
        } else if solid && brush.hardness > 98.0 && !brush.follow && !matches!(brush.nib, 5 | 6) {
            Way::Sweep
        } else {
            Way::Dabs
        };
        Stroke {
            before: doc.layers[doc.active].px.clone(),
            mask: vec![0; doc.w as usize * doc.h as usize],
            area: Rect::empty(),
            last: (x, y),
            goal: (x, y),
            left: 0.0,
            turn: None,
            brush,
            way,
            ink,
            tip,
            seed: x.to_bits() ^ y.to_bits().rotate_left(16) | 1,
            force: -1.0,
            was: 1.0,
        }
    }

    /// A stroke of whole pixels.
    pub fn pencil(doc: &Doc, size: f32, ink: Ink, x: f32, y: f32) -> Stroke {
        let mut s = Stroke::new(doc, Brush { size: size.round(), ..PLAIN }, ink, None, x, y);
        s.way = Way::Pixels;
        s
    }

    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16777216.0
    }

    /// Follows a pen that presses this hard.
    pub fn press(&mut self, doc: &mut Doc, x: f32, y: f32, force: f32) {
        let force = force.max(0.0).min(1.0);
        if self.force < 0.0 {
            self.was = force;
        }
        self.force = force;
        self.to(doc, x, y);
    }
    /// How large and how opaque the brush is under some pressure.
    fn under(&self, force: f32) -> (f32, f32) {
        let b = &self.brush;
        let size = if b.pressure & 1 == 1 { b.least / 100.0 + (1.0 - b.least / 100.0) * force } else { 1.0 };
        (size, if b.pressure & 2 == 2 { force } else { 1.0 })
    }

    /// Follows the mouse, more loosely the more smoothing there is.
    pub fn to(&mut self, doc: &mut Doc, x: f32, y: f32) {
        self.goal = (x, y);
        let k = 1.0 / (1.0 + self.brush.smoothing * 0.12);
        self.draw(doc, self.last.0 + (x - self.last.0) * k, self.last.1 + (y - self.last.1) * k);
    }

    /// Draws what is left when the mouse button comes up.
    pub fn end(&mut self, doc: &mut Doc) {
        if self.goal != self.last {
            self.draw(doc, self.goal.0, self.goal.1);
        }
        if self.area.is_empty() && self.brush.follow {
            // A click with no direction to follow.
            self.turn = Some(0.0);
            self.draw(doc, self.goal.0, self.goal.1);
        }
    }

    fn draw(&mut self, doc: &mut Doc, x: f32, y: f32) {
        let (ax, ay) = self.last;
        if self.brush.follow && self.way == Way::Dabs {
            if (x - ax).hypot(y - ay) > 0.3 {
                self.turn = Some((y - ay).atan2(x - ax).to_degrees());
            } else if self.turn.is_none() {
                return;
            }
        }
        self.last = (x, y);
        // The corners of a square reach further than its radius.
        let reach = self.brush.size * (0.71 + self.brush.scatter / 200.0) + 3.0;
        let hit = Rect::new(
            (ax.min(x) - reach).floor() as i32,
            (ay.min(y) - reach).floor() as i32,
            ((ax - x).abs() + reach * 2.0) as i32 + 3,
            ((ay - y).abs() + reach * 2.0) as i32 + 3,
        )
        .intersect(&doc.bounds());
        match self.way {
            Way::Capsule => self.capsule(doc.w, hit, ax, ay, x, y),
            Way::Sweep => self.sweep(doc, ax, ay, x, y),
            Way::Dabs => self.dabs(doc, ax, ay, x, y),
            Way::Pixels => self.pixels(doc, ax, ay, x, y),
        }
        self.was = if self.force < 0.0 { 1.0 } else { self.force };
        if !hit.is_empty() {
            self.area = self.area.union(&hit);
            self.lay(doc, hit);
        }
    }

    /// A round brush covers all that is within its radius of the line just drawn.
    fn capsule(&mut self, w: i32, hit: Rect, ax: f32, ay: f32, bx: f32, by: f32) {
        let force = if self.force < 0.0 { 1.0 } else { self.force };
        let ((s0, o0), (s1, o1)) = (self.under(self.was), self.under(force));
        let half = self.brush.size / 2.0;
        let (r0, r1) = ((half * s0).max(0.35), (half * s1).max(0.35));
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let len = len2.sqrt();
        let same = r0 == r1 && o0 == 1.0 && o1 == 1.0;
        // Between circles of two sizes, the nearest edge isn't straight across the line but leans to the larger.
        let lean = if len > (r1 - r0).abs() + 0.001 { (r1 - r0) / (len2 - (r1 - r0) * (r1 - r0)).sqrt() / len } else { 0.0 };
        let hard = self.brush.hardness > 98.0;
        for y in hit.y..hit.bottom() {
            let py = y as f32 + 0.5 - ay;
            for x in hit.x..hit.right() {
                let px = x as f32 + 0.5 - ax;
                let mut t = if len2 > 0.0 { (px * dx + py * dy) / len2 } else { 0.0 };
                if !same && len > 0.0 {
                    t += (px * dy - py * dx).abs() / len * lean;
                }
                let mut t = t.max(0.0).min(1.0);
                if len <= (r1 - r0).abs() {
                    // One circle holds the other.
                    t = if r1 > r0 { 1.0 } else { 0.0 };
                }
                let r = r0 + (r1 - r0) * t;
                let soft = (r - r * self.brush.hardness / 100.0).max(1.0);
                let (ex, ey) = (px - dx * t, py - dy * t);
                let d2 = ex * ex + ey * ey;
                if d2 > (r + 1.0) * (r + 1.0) {
                    continue;
                }
                let d = d2.sqrt();
                let c = if !self.brush.smooth_edges {
                    if d <= r.max(0.71) { 1.0 } else { 0.0 }
                } else {
                    edge(r - d, soft, hard)
                };
                let i = (y * w + x) as usize;
                self.mask[i] = self.mask[i].max((c * (o0 + (o1 - o0) * t) * 255.0) as u8);
            }
        }
    }

    fn sweep(&mut self, doc: &Doc, ax: f32, ay: f32, bx: f32, by: f32) {
        let nib = self.brush.outline(self.brush.size, self.brush.angle);
        let mut all = Vec::new();
        for p in &nib.contours[0] {
            all.push((p.0 + ax, p.1 + ay));
            all.push((p.0 + bx, p.1 + by));
        }
        let m = rasterize(&Path { contours: vec![hull(all)] }, &doc.bounds());
        for y in 0..m.rect.h {
            for x in 0..m.rect.w {
                let mut c = m.cover[(y * m.rect.w + x) as usize];
                if !self.brush.smooth_edges {
                    c = if c >= 128 { 255 } else { 0 };
                }
                let i = ((y + m.rect.y) * doc.w + x + m.rect.x) as usize;
                self.mask[i] = self.mask[i].max(c);
            }
        }
    }

    fn pixels(&mut self, doc: &Doc, ax: f32, ay: f32, bx: f32, by: f32) {
        let n = self.brush.size as i32;
        let at = |v: f32| (v - n as f32 / 2.0 + 0.5).floor() as i32;
        let (x0, y0, x1, y1) = (at(ax), at(ay), at(bx), at(by));
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let x = x0 + ((x1 - x0) as f32 * t).round() as i32;
            let y = y0 + ((y1 - y0) as f32 * t).round() as i32;
            let r = Rect::new(x, y, n, n).intersect(&doc.bounds());
            for y in r.y..r.bottom() {
                let i = (y * doc.w + r.x) as usize;
                self.mask[i..i + r.w as usize].fill(255);
            }
        }
    }

    fn dabs(&mut self, doc: &Doc, ax: f32, ay: f32, bx: f32, by: f32) {
        let b = self.brush;
        let len = (bx - ax).hypot(by - ay);
        let own = match &self.tip {
            Some(t) => t.spacing,
            None => if b.varies() { 12.0 } else if b.flow < 100.0 { 8.0 } else { 3.0 },
        };
        let gap = if b.spacing > 0.0 { b.spacing } else { own };
        // Without gaps, a narrow nib needs its dabs closer.
        let narrow = if b.spacing > 0.0 || self.tip.is_some() { 1.0 } else { (b.roundness / 100.0).max(0.2) * if b.nib == 7 { 0.3 } else { 1.0 } };
        let step = |size: f32| (size * gap / 100.0 * narrow).max(0.7);
        let mut at = self.left;
        while at <= len {
            let t = if len > 0.0 { at / len } else { 0.0 };
            let mut d = Dab { x: ax + (bx - ax) * t, y: ay + (by - ay) * t, size: b.size, angle: b.angle + if b.follow { self.turn.unwrap_or(0.0) } else { 0.0 }, flow: b.flow / 100.0, most: 1.0 };
            let force = if self.force < 0.0 { 1.0 } else { self.was + (self.force - self.was) * t };
            let (large, most) = self.under(force);
            d.size = (d.size * large).max(1.0);
            d.most = most;
            let next = step(d.size);
            if b.varies() {
                // Always as many numbers, so that one setting doesn't change what another does.
                let r = [self.random(), self.random(), self.random(), self.random(), self.random()];
                let (far, way) = (r[0].sqrt() * b.scatter / 200.0 * b.size, r[1] * std::f32::consts::TAU);
                d.x += far * way.cos();
                d.y += far * way.sin();
                d.size = (d.size * (1.0 - r[2] * b.size_jitter / 100.0)).max(1.0);
                d.angle += (r[3] - 0.5) * 3.6 * b.angle_jitter;
                d.flow *= 1.0 - r[4] * b.flow_jitter / 100.0;
            }
            match self.tip.clone() {
                Some(tip) => self.stamp(doc, &tip, &d),
                None => self.dab(doc, &d),
            }
            at += next;
        }
        self.left = at - len;
    }

    fn add(&mut self, i: usize, c: f32, d: &Dab) {
        let (flow, most) = (d.flow, d.most);
        let c = if self.brush.smooth_edges { c } else if c >= 0.5 { 1.0 } else { 0.0 };
        // At full flow dabs join without a seam. With less, they build up.
        let m = self.mask[i] as u32;
        self.mask[i] = if flow >= 1.0 && self.brush.spacing <= 0.0 && self.tip.is_none() {
            m.max((c * most * 255.0) as u32) as u8
        } else {
            let new = m + div255((255 - m) * (c * flow * 255.0 + 0.5) as u32);
            m.max(new.min((most * 255.0) as u32)) as u8
        };
    }

    fn dab(&mut self, doc: &Doc, d: &Dab) {
        let (r, flat) = (d.size / 2.0, self.brush.roundness / 100.0);
        let hard = self.brush.hardness > 98.0;
        let soft = 1.0 - self.brush.hardness / 100.0;
        let path = self.brush.outline(d.size, d.angle).transform(1.0, d.x, d.y);
        if hard && self.brush.nib != 0 {
            let m = rasterize(&path, &doc.bounds());
            for y in 0..m.rect.h {
                for x in 0..m.rect.w {
                    let c = m.cover[(y * m.rect.w + x) as usize];
                    if c > 0 {
                        self.add(((y + m.rect.y) * doc.w + x + m.rect.x) as usize, c as f32 / 255.0, d);
                    }
                }
            }
            return;
        }
        let area = path.bounds().inset(-1).intersect(&doc.bounds());
        let (s, k) = d.angle.to_radians().sin_cos();
        let (rx, ry) = (r.max(0.5), (r * flat).max(0.5));
        let p: Vec<(f32, f32)> = path.contours[0].iter().map(|v| (v.0 - d.x, v.1 - d.y)).collect();
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                let (px, py) = (x as f32 + 0.5 - d.x, y as f32 + 0.5 - d.y);
                // How far inside the edge this is, and how far that could be at most.
                let (mut inside, mut most) = (-9.0f32, 1.0f32);
                if self.brush.nib == 0 {
                    let (u, v) = ((px * k + py * s) / rx, (py * k - px * s) / ry);
                    let g = u.hypot(v);
                    let slope = if g > 0.0001 { (u / rx).hypot(v / ry) / g } else { 1.0 / ry };
                    inside = (1.0 - g) / slope;
                    most = 1.0 / slope;
                } else {
                    for i in 0..p.len() {
                        let (a, b) = (p[i], p[if i + 1 == p.len() { 0 } else { i + 1 }]);
                        // The nib is one triangle for each edge, and `g` is 1 at that edge.
                        let all = a.0 * b.1 - a.1 * b.0;
                        let (u, v) = ((px * b.1 - py * b.0) / all, (a.0 * py - a.1 * px) / all);
                        if u >= -0.001 && v >= -0.001 {
                            most = (all / (b.0 - a.0).hypot(b.1 - a.1)).abs();
                            inside = (1.0 - u - v) * most;
                            break;
                        }
                    }
                }
                if inside > -0.5 {
                    let c = edge(inside, (most * soft).max(1.0), hard);
                    self.add((y * doc.w + x) as usize, c, d);
                }
            }
        }
    }

    /// One dab of a tip from a file.
    fn stamp(&mut self, doc: &Doc, tip: &Tip, d: &Dab) {
        let scale = d.size / tip.w.max(tip.h) as f32;
        let flat = self.brush.roundness / 100.0;
        let (s, k) = d.angle.to_radians().sin_cos();
        let (hw, hh) = (tip.w as f32 * scale / 2.0, tip.h as f32 * scale / 2.0 * flat);
        let (ex, ey) = (hw * k.abs() + hh * s.abs(), hw * s.abs() + hh * k.abs());
        let r = Rect::new((d.x - ex).floor() as i32, (d.y - ey).floor() as i32, (ex * 2.0) as i32 + 2, (ey * 2.0) as i32 + 2).intersect(&doc.bounds());
        // Enough samples to catch every pixel of a tip that is made smaller, up to a limit.
        let n = ((1.0 / (scale * flat)).ceil() as i32).max(1).min(6);
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let mut sum = 0u32;
                for v in 0..n {
                    for u in 0..n {
                        let px = x as f32 + (u as f32 + 0.5) / n as f32 - d.x;
                        let py = y as f32 + (v as f32 + 0.5) / n as f32 - d.y;
                        let tx = ((px * k + py * s) / scale + tip.w as f32 / 2.0).floor() as i32;
                        let ty = ((py * k - px * s) / scale / flat + tip.h as f32 / 2.0).floor() as i32;
                        if tx >= 0 && ty >= 0 && tx < tip.w && ty < tip.h {
                            sum += tip.cover[(ty * tip.w + tx) as usize] as u32;
                        }
                    }
                }
                if sum > 0 {
                    self.add((y * doc.w + x) as usize, sum as f32 / (n * n * 255) as f32, d);
                }
            }
        }
    }

    fn lay(&self, doc: &mut Doc, r: Rect) {
        let w = doc.w;
        let h = doc.h;
        let selection = doc.selection.clone();
        let opacity = (self.brush.opacity * 2.55).round() as u32;
        let grain = self.brush.grain;
        let px = doc.layers[doc.active].edit();
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = (y * w + x) as usize;
                let mut m = self.mask[i] as u32;
                if m == 0 {
                    continue;
                }
                if opacity < 255 {
                    m = div255(m * opacity);
                }
                if grain > 0.0 {
                    m = div255(m * paper(x, y, grain));
                }
                if let Some(s) = &selection {
                    m = div255(m * s.mask[i] as u32);
                }
                let old = self.before[i];
                px[i] = match self.ink {
                    Ink::Color(c) => over(old, c, m),
                    Ink::Erase => with_alpha(old, div255(alpha(old) * (255 - m))),
                    Ink::Clone(dx, dy) => {
                        let (sx, sy) = (x + dx, y + dy);
                        if sx < 0 || sy < 0 || sx >= w || sy >= h { old } else { over(old, self.before[(sy * w + sx) as usize], m) }
                    }
                };
            }
        }
        doc.touch(r);
    }
}
