//! Shapes: their outlines, corners, and the pen that draws their edges.

use crate::doc::Doc;
use crate::paint;
use crate::raster::{rasterize, Path, Rect};
use std::rc::Rc;

pub const KINDS: [&str; 16] = [
    "Rectangle", "Ellipse", "Triangle", "Right triangle", "Diamond", "Parallelogram", "Trapezoid", "Polygon", "Star", "Arrow", "Double arrow", "Chevron",
    "Cross", "Heart", "Speech bubble", "Lightning",
];
pub const POLYGON: usize = 7;
pub const STAR: usize = 8;

pub const SQUARE: usize = 0;
pub const ROUNDED: usize = 1;
pub const CUT: usize = 2;

pub const INSIDE: usize = 1;
pub const OUTSIDE: usize = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    pub kind: usize,
    pub width: f32,
    /// Outline, filled, or both.
    pub fill: usize,
    pub corners: usize,
    pub radius: f32,
    /// The sides of a polygon, or the points of a star.
    pub sides: f32,
    /// How far in a star goes, in percent.
    pub depth: f32,
    pub angle: f32,
    pub opacity: f32,
    /// Solid, dashes, dots, or both.
    pub dash: usize,
    /// Whether the outline sits on the edge, inside it or outside.
    pub place: usize,
    /// Arrowheads on a line: none, at the end, at the start, or both.
    pub heads: usize,
    /// How a line ends: flat, round or square.
    pub cap: usize,
    pub smooth_edges: bool,
}

impl Shape {
    pub fn new() -> Shape {
        Shape {
            kind: STAR,
            width: 6.0,
            fill: 0,
            corners: SQUARE,
            radius: 20.0,
            sides: 5.0,
            depth: 50.0,
            angle: 0.0,
            opacity: 100.0,
            dash: 0,
            place: 0,
            heads: 0,
            cap: 0,
            smooth_edges: true,
        }
    }
    pub fn numbers(&self) -> [f32; 14] {
        [
            self.kind as f32, self.width, self.fill as f32, self.corners as f32, self.radius, self.sides, self.depth, self.angle, self.opacity,
            self.dash as f32, self.place as f32, self.heads as f32, self.cap as f32, self.smooth_edges as u8 as f32,
        ]
    }
    pub fn from_numbers(v: &[f32]) -> Option<Shape> {
        if v.len() != 14 || v.iter().any(|n| !n.is_finite()) {
            return None;
        }
        let part = |k: usize, min: f32, max: f32| v[k].max(min).min(max);
        Some(Shape {
            kind: part(0, 0.0, KINDS.len() as f32 - 1.0) as usize,
            width: part(1, 1.0, 500.0),
            fill: part(2, 0.0, 2.0) as usize,
            corners: part(3, 0.0, 2.0) as usize,
            radius: part(4, 1.0, 500.0),
            sides: part(5, 3.0, 24.0),
            depth: part(6, 5.0, 95.0),
            angle: part(7, 0.0, 360.0),
            opacity: part(8, 1.0, 100.0),
            dash: part(9, 0.0, 3.0) as usize,
            place: part(10, 0.0, 2.0) as usize,
            heads: part(11, 0.0, 3.0) as usize,
            cap: part(12, 0.0, 2.0) as usize,
            smooth_edges: v[13] > 0.5,
        })
    }

    /// The outline of a kind of shape that fills a box.
    pub fn outline(&self, kind: usize, x: f32, y: f32, w: f32, h: f32) -> Path {
        let mut p = Path::new();
        let ring = |n: usize, inner: Option<f32>| -> Vec<(f32, f32)> {
            let all = if inner.is_some() { n * 2 } else { n };
            let v: Vec<(f32, f32)> = (0..all)
                .map(|k| {
                    let a = (k as f32 / all as f32 - 0.25) * std::f32::consts::TAU;
                    let r = if k % 2 == 1 { inner.unwrap_or(1.0) } else { 1.0 };
                    (a.cos() * r, a.sin() * r)
                })
                .collect();
            // Stretched, so that it touches all sides of the box.
            let span = |f: fn(&(f32, f32)) -> f32| v.iter().map(f).fold((9.0f32, -9.0f32), |m, a| (m.0.min(a), m.1.max(a)));
            let (sx, sy) = (span(|q| q.0), span(|q| q.1));
            v.iter().map(|q| ((q.0 - sx.0) / (sx.1 - sx.0), (q.1 - sy.0) / (sy.1 - sy.0))).collect()
        };
        // An arrow's head is as long as the arrow is thick, but not longer than it has room for.
        let head = (h / w * 0.6).min(0.6);
        let two = (h / w * 0.55).min(0.45);
        let n = (self.sides.round() as usize).max(3);
        let points = match kind {
            1 => {
                p.ellipse(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
                return p;
            }
            2 => vec![(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)],
            3 => vec![(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
            4 => vec![(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)],
            5 => vec![(0.25, 0.0), (1.0, 0.0), (0.75, 1.0), (0.0, 1.0)],
            6 => vec![(0.22, 0.0), (0.78, 0.0), (1.0, 1.0), (0.0, 1.0)],
            7 => ring(n, None),
            8 => ring(n, Some(1.0 - self.depth / 100.0)),
            9 => vec![(0.0, 0.28), (1.0 - head, 0.28), (1.0 - head, 0.0), (1.0, 0.5), (1.0 - head, 1.0), (1.0 - head, 0.72), (0.0, 0.72)],
            10 => vec![
                (0.0, 0.5), (two, 0.0), (two, 0.28), (1.0 - two, 0.28), (1.0 - two, 0.0), (1.0, 0.5), (1.0 - two, 1.0), (1.0 - two, 0.72), (two, 0.72), (two, 1.0),
            ],
            11 => vec![(0.0, 0.0), (0.6, 0.0), (1.0, 0.5), (0.6, 1.0), (0.0, 1.0), (0.4, 0.5)],
            12 => vec![
                (0.33, 0.0), (0.67, 0.0), (0.67, 0.33), (1.0, 0.33), (1.0, 0.67), (0.67, 0.67), (0.67, 1.0), (0.33, 1.0), (0.33, 0.67), (0.0, 0.67), (0.0, 0.33),
                (0.33, 0.33),
            ],
            13 => {
                let at = |a: f32, b: f32| (x + a * w, y + b * h);
                p.contours.push(vec![at(0.5, 0.26)]);
                for c in [
                    [(0.5, 0.1), (0.37, 0.0), (0.25, 0.0)], [(0.1, 0.0), (0.0, 0.13), (0.0, 0.31)], [(0.0, 0.58), (0.3, 0.78), (0.5, 1.0)],
                    [(0.7, 0.78), (1.0, 0.58), (1.0, 0.31)], [(1.0, 0.13), (0.9, 0.0), (0.75, 0.0)], [(0.63, 0.0), (0.5, 0.1), (0.5, 0.26)],
                ] {
                    let (a, b, d) = (at(c[0].0, c[0].1), at(c[1].0, c[1].1), at(c[2].0, c[2].1));
                    p.cubic_to(a.0, a.1, b.0, b.1, d.0, d.1);
                }
                p.contours[0].pop();
                return p;
            }
            14 => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 0.76), (0.44, 0.76), (0.2, 1.0), (0.22, 0.76), (0.0, 0.76)],
            15 => vec![(0.6, 0.0), (0.0, 0.56), (0.42, 0.56), (0.25, 1.0), (1.0, 0.38), (0.55, 0.38), (0.9, 0.0)],
            _ => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        };
        let points: Vec<(f32, f32)> = points.iter().map(|q| (x + q.0 * w, y + q.1 * h)).collect();
        p.contours.push(if self.corners == SQUARE { points } else { soften(&points, self.radius, self.corners == CUT) });
        p
    }

    /// Whether a kind of shape has corners.
    pub fn has_corners(kind: usize) -> bool {
        kind != 1 && kind != 13
    }

    /// Draws a shape over `before`, and returns where. A line has only an edge.
    pub fn draw(&self, doc: &mut Doc, before: &Rc<Vec<u32>>, path: &Path, line: bool, color: u32, back: u32) -> Rect {
        let clip = doc.bounds();
        let crisp = |mut m: crate::raster::Mask| {
            if !self.smooth_edges {
                m.cover.iter_mut().for_each(|c| *c = if *c >= 128 { 255 } else { 0 });
            }
            m
        };
        let mut area = Rect::empty();
        if line {
            let (path, heads) = self.with_heads(path);
            let mut pen = self.pen(&path, self.width, false);
            pen.contours.extend(heads.contours);
            area = paint::lay_cover(doc, &crisp(rasterize(&pen, &clip)), color);
        } else {
            let inside = crisp(rasterize(path, &clip));
            if self.fill > 0 {
                area = paint::lay_cover(doc, &inside, if self.fill == 1 { color } else { back });
            }
            if self.fill != 1 {
                let half = self.place != INSIDE && self.place != OUTSIDE;
                // On whole pixels, an outline with an odd width would be blurred on both sides.
                let odd = half && self.width.round() as i32 % 2 == 1 && self.angle % 90.0 == 0.0;
                let path = if odd { path.transform(1.0, 0.5, 0.5) } else { path.clone() };
                let mut m = crisp(rasterize(&self.pen(&path, if half { self.width } else { self.width * 2.0 }, true), &clip));
                if !half {
                    let (r, f) = (m.rect, inside.rect);
                    for y in 0..r.h {
                        for x in 0..r.w {
                            let (fx, fy) = (x + r.x - f.x, y + r.y - f.y);
                            let i = if fx >= 0 && fy >= 0 && fx < f.w && fy < f.h { inside.cover[(fy * f.w + fx) as usize] as u32 } else { 0 };
                            let c = &mut m.cover[(y * r.w + x) as usize];
                            *c = crate::raster::div255(*c as u32 * if self.place == INSIDE { i } else { 255 - i }) as u8;
                        }
                    }
                }
                area = area.union(&paint::lay_cover(doc, &m, color));
            }
        }
        if self.opacity < 100.0 {
            paint::fade(doc, before, area, (self.opacity * 2.55).round() as u32);
        }
        area
    }

    fn pen(&self, path: &Path, width: f32, closed: bool) -> Path {
        let round = if closed { self.corners == ROUNDED } else { self.cap == 1 };
        let pattern: &[f32] = match self.dash {
            1 => &[3.0, 2.0],
            2 => &[1.0, 1.0],
            3 => &[3.0, 1.25, 1.0, 1.25],
            _ => &[],
        };
        if pattern.is_empty() {
            return outline(path, width, closed, round, if closed { 0 } else { self.cap });
        }
        let mut out = Path::new();
        for c in &path.contours {
            // Round ends reach further, so the pieces between them are shorter.
            let less = if round { 1.0 } else { 0.0 };
            let lengths: Vec<f32> = pattern.iter().enumerate().map(|(k, n)| width.max(1.0) * if k % 2 == 0 { (n - less).max(0.02) } else { n + less }).collect();
            for piece in dashes(c, closed, &lengths) {
                out.contours.extend(outline(&Path { contours: vec![piece] }, width, false, round, round as usize).contours);
            }
        }
        out
    }

    /// The line without the parts that its arrowheads take, and the heads.
    fn with_heads(&self, path: &Path) -> (Path, Path) {
        let mut heads = Path::new();
        let mut path = path.clone();
        if self.heads == 0 || path.contours.is_empty() || path.contours[0].len() < 2 {
            return (path, heads);
        }
        let c = &mut path.contours[0];
        let (a, b) = (c[0], c[1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if len < 1.0 {
            return (path, heads);
        }
        let (dx, dy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let long = (self.width * 3.5).max(9.0).min(len / if self.heads == 3 { 2.0 } else { 1.0 });
        let wide = long * 0.48;
        let mut head = |tip: (f32, f32), s: f32| -> (f32, f32) {
            let base = (tip.0 - dx * long * s, tip.1 - dy * long * s);
            // The same way round as the pen, so that they add up.
            heads.contours.push(turned(vec![tip, (base.0 - dy * wide, base.1 + dx * wide), (base.0 + dy * wide, base.1 - dx * wide)]));
            (tip.0 - dx * long * 0.9 * s, tip.1 - dy * long * 0.9 * s)
        };
        if self.heads == 1 || self.heads == 3 {
            c[1] = head(b, 1.0);
        }
        if self.heads == 2 || self.heads == 3 {
            c[0] = head(a, -1.0);
        }
        (path, heads)
    }
}

/// Rounds the corners of a polygon off, or cuts them.
fn soften(p: &[(f32, f32)], radius: f32, cut: bool) -> Vec<(f32, f32)> {
    let n = p.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, v, b) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let (la, lb) = ((a.0 - v.0).hypot(a.1 - v.1), (b.0 - v.0).hypot(b.1 - v.1));
        if la < 0.01 || lb < 0.01 {
            out.push(v);
            continue;
        }
        let (ua, ub) = (((a.0 - v.0) / la, (a.1 - v.1) / la), ((b.0 - v.0) / lb, (b.1 - v.1) / lb));
        let half = ((ua.0 * ub.0 + ua.1 * ub.1).max(-1.0).min(1.0).acos() / 2.0).max(0.01);
        let room = la.min(lb) / 2.0;
        // How far from the corner the edge is left, and the circle that then fits.
        let far = if cut { radius.min(room) } else { (radius / half.tan()).min(room) };
        let r = far * half.tan();
        let (s, e) = ((v.0 + ua.0 * far, v.1 + ua.1 * far), (v.0 + ub.0 * far, v.1 + ub.1 * far));
        if cut || half > 1.56 {
            out.push(s);
            out.push(e);
            continue;
        }
        let (mx, my) = (ua.0 + ub.0, ua.1 + ub.1);
        let m = mx.hypot(my).max(0.0001);
        let d = r / half.sin();
        let c = (v.0 + mx / m * d, v.1 + my / m * d);
        let from = (s.1 - c.1).atan2(s.0 - c.0);
        let mut by = (e.1 - c.1).atan2(e.0 - c.0) - from;
        if by > std::f32::consts::PI {
            by -= std::f32::consts::TAU;
        } else if by < -std::f32::consts::PI {
            by += std::f32::consts::TAU;
        }
        let steps = ((r.sqrt() * 3.0) as i32).max(3).min(48);
        for k in 0..=steps {
            let t = from + by * k as f32 / steps as f32;
            out.push((c.0 + r * t.cos(), c.1 + r * t.sin()));
        }
    }
    out
}

/// A polygon the same way round as `Path::ellipse`, so that pieces which overlap add up.
fn turned(mut p: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    let mut area = 0.0;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        area += a.0 * b.1 - a.1 * b.0;
    }
    if area < 0.0 {
        p.reverse();
    }
    p
}

/// The area that a pen covers along a path. Corners are sharp or round, and ends flat, round or square.
fn outline(path: &Path, width: f32, closed: bool, round: bool, cap: usize) -> Path {
    let mut out = Path::new();
    let r = width / 2.0;
    for c in &path.contours {
        let mut p: Vec<(f32, f32)> = Vec::with_capacity(c.len());
        for v in c {
            if p.last().map_or(true, |l| (l.0 - v.0).hypot(l.1 - v.1) > 0.001) {
                p.push(*v);
            }
        }
        while closed && p.len() > 1 && (p[0].0 - p[p.len() - 1].0).hypot(p[0].1 - p[p.len() - 1].1) <= 0.001 {
            p.pop();
        }
        let n = p.len();
        if n < 2 {
            if n == 1 {
                if cap == 1 { out.ellipse(p[0].0, p[0].1, r, r) } else { out.rect(p[0].0 - r, p[0].1 - r, width, width) }
            }
            continue;
        }
        let edges = if closed { n } else { n - 1 };
        let way = |i: usize| {
            let (a, b) = (p[i % n], p[(i + 1) % n]);
            let l = (b.0 - a.0).hypot(b.1 - a.1);
            ((b.0 - a.0) / l, (b.1 - a.1) / l)
        };
        for i in 0..edges {
            let (mut a, mut b) = (p[i], p[(i + 1) % n]);
            let d = way(i);
            if !closed && cap == 2 {
                if i == 0 {
                    a = (a.0 - d.0 * r, a.1 - d.1 * r);
                }
                if i + 1 == edges {
                    b = (b.0 + d.0 * r, b.1 + d.1 * r);
                }
            }
            let (nx, ny) = (-d.1 * r, d.0 * r);
            out.contours.push(turned(vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]));
            // The corner at the end of this edge.
            if i + 1 == edges && !closed {
                break;
            }
            let v = p[(i + 1) % n];
            let e = way(i + 1);
            let cross = d.0 * e.1 - d.1 * e.0;
            let dot = d.0 * e.0 + d.1 * e.1;
            if cross.abs() < 0.0005 && dot > 0.0 {
                continue;
            }
            if round && dot < 0.98 {
                out.ellipse(v.0, v.1, r, r);
                continue;
            }
            // The outer side of the turn.
            let s = if cross > 0.0 { r } else { -r };
            let (q, t) = ((v.0 + d.1 * s, v.1 - d.0 * s), (v.0 + e.1 * s, v.1 - e.0 * s));
            // A corner that is too sharp is cut, or it would reach very far.
            if 1.0 + dot > 0.06 {
                let k = s / (1.0 + dot);
                let far = (v.0 + (d.1 + e.1) * k, v.1 - (d.0 + e.0) * k);
                out.contours.push(turned(vec![v, q, far, t]));
            } else {
                out.contours.push(turned(vec![v, q, t]));
            }
        }
        if !closed && cap == 1 {
            out.ellipse(p[0].0, p[0].1, r, r);
            out.ellipse(p[n - 1].0, p[n - 1].1, r, r);
        }
    }
    out
}

/// The pieces of a line that a pattern of dashes and gaps leaves.
fn dashes(c: &[(f32, f32)], closed: bool, pattern: &[f32]) -> Vec<Vec<(f32, f32)>> {
    let mut points = c.to_vec();
    if closed && !c.is_empty() {
        points.push(c[0]);
    }
    let total: f32 = points.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let one: f32 = pattern.iter().sum();
    // Stretched a little, so that the last gap meets the first dash.
    let fit = if closed && total > one { total / (total / one).round() / one } else { 1.0 };
    let mut out = Vec::new();
    let mut now = vec![];
    let (mut k, mut left) = (0usize, pattern[0] * fit);
    if let Some(p) = points.first() {
        now.push(*p);
    }
    for w in points.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut len = (b.0 - a.0).hypot(b.1 - a.1);
        while len > left {
            let t = left / len;
            a = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            len -= left;
            if k % 2 == 0 {
                now.push(a);
                out.push(std::mem::take(&mut now));
            } else {
                now = vec![a];
            }
            k = (k + 1) % pattern.len();
            left = pattern[k] * fit;
        }
        left -= len;
        if k % 2 == 0 {
            now.push(b);
        }
    }
    if k % 2 == 0 && now.len() > 1 {
        out.push(now);
    }
    out
}
