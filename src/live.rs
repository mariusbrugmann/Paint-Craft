//! A shape or a line that was just drawn, and can still be moved, sized, turned, bent and restyled.

use crate::app::{App, Drag, Tool};
use crate::paint;
use crate::panels::is_shape;
use crate::raster::{Paint, Path, Rect};
use crate::shapes::{curve, Shape, KINDS};
use std::rc::Rc;

pub struct Live {
    pub before: Rc<Vec<u32>>,
    pub last: Rect,
    /// Drawn with the right button, so its colours are the other way round.
    pub swap: bool,
    pub line: bool,
    /// The points of a line, or two opposite corners of a shape's box.
    pub points: Vec<(f32, f32)>,
    /// What it was last drawn with.
    drawn: Option<(Shape, usize, u32, u32, Vec<(f32, f32)>)>,
    /// The rotation in the panel before a handle changed it.
    angle: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grip {
    Point(usize),
    /// A side or a corner of the box, as -1, 0 or 1 across and down.
    Side(i32, i32),
    Turn,
    Body,
}

fn turn(v: (f32, f32), degrees: f32) -> (f32, f32) {
    let (s, k) = degrees.to_radians().sin_cos();
    (v.0 * k - v.1 * s, v.0 * s + v.1 * k)
}

const SIDES: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];

impl App {
    pub fn begin_live(&mut self, at: (f32, f32), swap: bool) {
        let line = self.tool == Tool::Line;
        let d = self.doc();
        let before = d.layers[d.active].px.clone();
        self.live = Some(Live { before, last: Rect::empty(), swap, line, points: vec![at], drawn: None, angle: None });
    }

    /// Sizes the shape while it's first drawn, from one corner to the other. `middle` means that the first is the middle.
    pub fn span_live(&mut self, a: (f32, f32), b: (f32, f32), even: bool, middle: bool) {
        let points = if self.tool == Tool::Line {
            let mut b = b;
            if even {
                // Turns by steps of 15 degrees.
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let n = (dy.atan2(dx) / 0.261_799_4).round() * 0.261_799_4;
                let l = dx.hypot(dy);
                b = (a.0 + l * n.cos(), a.1 + l * n.sin());
            }
            let a = if middle { (a.0 * 2.0 - b.0, a.1 * 2.0 - b.1) } else { a };
            (0..4).map(|k| k as f32 / 3.0).map(|t| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)).collect()
        } else {
            let r = crate::app::box_of(a, b, even, middle);
            vec![(r.0, r.1), (r.0 + r.2, r.1 + r.3)]
        };
        if let Some(l) = &mut self.live {
            l.points = points;
        }
        self.sync_live();
    }

    fn live_box(&self, l: &Live) -> ((f32, f32), f32, f32) {
        let (a, b) = (l.points[0], l.points[l.points.len() - 1]);
        (((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), (b.0 - a.0) / 2.0, (b.1 - a.1) / 2.0)
    }

    fn live_path(&self, l: &Live) -> Path {
        if l.line {
            let p = &l.points;
            let (a, b) = (p[0], p[p.len() - 1]);
            let long = (b.0 - a.0).hypot(b.1 - a.1);
            let straight = p.iter().all(|v| ((v.0 - a.0) * (b.1 - a.1) - (v.1 - a.1) * (b.0 - a.0)).abs() < 0.05 * long.max(0.01) && (v.0 - a.0) * (b.0 - a.0) + (v.1 - a.1) * (b.1 - a.1) >= -0.1);
            return if straight { Path { contours: vec![vec![a, b]] } } else { curve(p, self.shape.curve == 1) };
        }
        let (c, hw, hh) = self.live_box(l);
        let mut p = self.shape.outline(self.kind(), c.0 - hw, c.1 - hh, hw * 2.0, hh * 2.0);
        if self.shape.angle % 360.0 != 0.0 {
            for v in p.contours.iter_mut().flatten() {
                let q = turn((v.0 - c.0, v.1 - c.1), self.shape.angle);
                *v = (c.0 + q.0, c.1 + q.1);
            }
        }
        p
    }

    /// Draws the shape again if anything about it has changed. Returns whether it had.
    pub fn sync_live(&mut self) -> bool {
        let mut l = match self.live.take() {
            Some(l) => l,
            None => return false,
        };
        if !is_shape(self.tool) || l.line != (self.tool == Tool::Line) {
            self.live = Some(l);
            self.finish_live();
            return true;
        }
        let (mut color, mut back) = (self.ink(self.primary), self.ink(self.secondary));
        if l.swap {
            std::mem::swap(&mut color, &mut back);
        }
        let now = (self.shape, self.kind(), color, back, l.points.clone());
        let changed = l.points.len() > 1 && l.drawn.as_ref() != Some(&now);
        if changed {
            let path = self.live_path(&l);
            let shape = self.shape;
            let d = &mut self.docs[self.at];
            paint::restore(d, &l.before, l.last);
            l.last = shape.draw(d, &l.before, &path, l.line, color, back);
            l.drawn = Some(now);
        }
        self.live = Some(l);
        changed
    }

    /// Makes the shape part of the picture.
    pub fn finish_live(&mut self) {
        if let Some(l) = self.live.take() {
            if let Some(a) = l.angle {
                self.shape.angle = a;
            }
            if let Some(k) = &l.drawn {
                let name = if l.line { "Line" } else { KINDS[k.1] };
                self.doc().save_pixels(name, &l.before, l.last);
            }
        }
    }
    pub fn remove_live(&mut self) {
        if let Some(l) = self.live.take() {
            if let Some(a) = l.angle {
                self.shape.angle = a;
            }
            paint::restore(self.doc(), &l.before, l.last);
        }
    }
    pub fn nudge_live(&mut self, dx: f32, dy: f32) {
        if let Some(l) = &mut self.live {
            l.points.iter_mut().for_each(|p| *p = (p.0 + dx, p.1 + dy));
        }
        self.sync_live();
    }

    /// The handles, in units of the screen.
    pub fn grips(&self) -> Vec<(Grip, f32, f32)> {
        let l = match &self.live {
            Some(l) if l.points.len() > 1 => l,
            _ => return Vec::new(),
        };
        let (o, z) = (self.origin(), self.docs[self.at].zoom);
        let at = |p: (f32, f32)| (o.0 + p.0 * z, o.1 + p.1 * z);
        if l.line {
            return l.points.iter().enumerate().map(|(k, p)| (Grip::Point(k), at(*p).0, at(*p).1)).collect();
        }
        let (c, hw, hh) = self.live_box(l);
        let (c, hw, hh) = (at(c), hw * z, hh * z);
        let mut out = Vec::new();
        for (sx, sy) in SIDES {
            // A small box has room for its corners only.
            if (sx == 0 && hw < 14.0) || (sy == 0 && hh < 14.0) {
                continue;
            }
            let q = turn((hw * sx as f32, hh * sy as f32), self.shape.angle);
            out.push((Grip::Side(sx, sy), c.0 + q.0, c.1 + q.1));
        }
        let q = turn((0.0, -hh - 26.0), self.shape.angle);
        out.push((Grip::Turn, c.0 + q.0, c.1 + q.1));
        out
    }

    /// What a press at a place takes hold of.
    fn grip_at(&self, x: i32, y: i32) -> Option<Grip> {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let near = self.grips().into_iter().map(|g| ((g.1 - fx).hypot(g.2 - fy), g.0)).fold((11.0, None), |m, g| if g.0 < m.0 { (g.0, Some(g.1)) } else { m });
        if near.1.is_some() {
            return near.1;
        }
        let l = self.live.as_ref()?;
        let p = self.to_doc(x, y);
        let z = self.docs[self.at].zoom;
        if l.line {
            let far = (self.shape.width / 2.0 + 3.0 / z).max(9.0 / z);
            let path = self.live_path(l);
            let hit = path.contours[0].windows(2).any(|w| from_segment(p, w[0], w[1]) < far);
            return if hit { Some(Grip::Body) } else { None };
        }
        let (c, hw, hh) = self.live_box(l);
        let q = turn((p.0 - c.0, p.1 - c.1), -self.shape.angle);
        let more = self.shape.width / 2.0 + 3.0 / z;
        if q.0.abs() <= hw + more && q.1.abs() <= hh + more { Some(Grip::Body) } else { None }
    }

    /// Takes a press while a shape can be changed. Returns false if it's elsewhere.
    pub fn press_live(&mut self, x: i32, y: i32) -> bool {
        let grip = match self.grip_at(x, y) {
            Some(g) => g,
            None => return false,
        };
        let p = self.to_doc(x, y);
        let mut grip = grip;
        let angle = self.shape.angle;
        if let Some(l) = &mut self.live {
            if grip == Grip::Body && l.line && self.ui.control && l.points.len() < 32 {
                // A new point goes between the two that it's nearest to.
                let k = (1..l.points.len()).min_by(|a, b| {
                    let far = |k: usize| from_segment(p, l.points[k - 1], l.points[k]);
                    far(*a).partial_cmp(&far(*b)).unwrap_or(std::cmp::Ordering::Equal)
                });
                let k = k.unwrap_or(1);
                l.points.insert(k, p);
                grip = Grip::Point(k);
            }
            if grip == Grip::Turn && l.angle.is_none() {
                l.angle = Some(angle);
            }
            self.drag = Drag::Live { grip, from: p, points: l.points.clone(), angle };
        }
        self.sync_live();
        true
    }

    pub fn drag_live(&mut self, p: (f32, f32), grip: Grip, from: (f32, f32), start: &[(f32, f32)], angle: f32) {
        let (even, middle) = (self.ui.shift, self.ui.control);
        let mut l = match self.live.take() {
            Some(l) => l,
            None => return,
        };
        match grip {
            Grip::Body => {
                let (dx, dy) = ((p.0 - from.0).round(), (p.1 - from.1).round());
                l.points = start.iter().map(|q| (q.0 + dx, q.1 + dy)).collect();
            }
            Grip::Point(k) => {
                let mut to = (start[k].0 + p.0 - from.0, start[k].1 + p.1 - from.1);
                if even && start.len() > 1 {
                    // In steps of 15 degrees around the point beside it.
                    let c = start[if k == 0 { 1 } else { k - 1 }];
                    let (dx, dy) = (to.0 - c.0, to.1 - c.1);
                    let n = (dy.atan2(dx) / 0.261_799_4).round() * 0.261_799_4;
                    to = (c.0 + dx.hypot(dy) * n.cos(), c.1 + dx.hypot(dy) * n.sin());
                }
                // The ends of a straight line take the points between them along.
                let (a, b) = (start[0], start[start.len() - 1]);
                let long = (b.0 - a.0).hypot(b.1 - a.1).max(0.01);
                let straight = start.iter().all(|v| ((v.0 - a.0) * (b.1 - a.1) - (v.1 - a.1) * (b.0 - a.0)).abs() < 0.05 * long);
                l.points = start.to_vec();
                l.points[k] = to;
                if straight && (k == 0 || k + 1 == start.len()) {
                    let n = start.len() - 1;
                    let (a, b) = (l.points[0], l.points[n]);
                    for (i, q) in l.points.iter_mut().enumerate() {
                        let t = i as f32 / n as f32;
                        *q = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    }
                }
            }
            Grip::Side(sx, sy) => {
                let (a, b) = (start[0], start[1]);
                let c = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let (hw, hh) = ((b.0 - a.0) / 2.0, (b.1 - a.1) / 2.0);
                let q = turn((p.0 - c.0, p.1 - c.1), -self.shape.angle);
                let g = turn((from.0 - c.0, from.1 - c.1), -self.shape.angle);
                // Where the side goes: where it was, and as far as the mouse has moved.
                let mut to = (sx as f32 * hw + q.0 - g.0, sy as f32 * hh + q.1 - g.1);
                if even && sx != 0 && sy != 0 {
                    let anchor = if middle { (0.0, 0.0) } else { (-sx as f32 * hw, -sy as f32 * hh) };
                    let (fw, fh) = (sx as f32 * hw - anchor.0, sy as f32 * hh - anchor.1);
                    let k = ((to.0 - anchor.0) / fw).max((to.1 - anchor.1) / fh);
                    to = (anchor.0 + fw * k, anchor.1 + fh * k);
                }
                let one = |s: i32, half: f32, to: f32| -> (f32, f32) {
                    if s == 0 {
                        return (0.0, half);
                    }
                    let other = if middle { -to } else { -s as f32 * half };
                    ((to + other) / 2.0, ((to - other) / 2.0).abs().max(0.5))
                };
                let (x, y) = (one(sx, hw, to.0), one(sy, hh, to.1));
                let m = turn((x.0, y.0), self.shape.angle);
                let c = (c.0 + m.0, c.1 + m.1);
                l.points = vec![(c.0 - x.1, c.1 - y.1), (c.0 + x.1, c.1 + y.1)];
                if self.shape.angle % 90.0 == 0.0 {
                    l.points.iter_mut().for_each(|p| *p = (p.0.round(), p.1.round()));
                    l.points[1] = (l.points[1].0.max(l.points[0].0 + 1.0), l.points[1].1.max(l.points[0].1 + 1.0));
                }
            }
            Grip::Turn => {
                let c = ((start[0].0 + start[1].0) / 2.0, (start[0].1 + start[1].1) / 2.0);
                let way = |p: (f32, f32)| (p.1 - c.1).atan2(p.0 - c.0).to_degrees();
                let mut a = angle + way(p) - way(from);
                if even {
                    a = (a / 15.0).round() * 15.0;
                }
                self.shape.angle = (a * 10.0).round().rem_euclid(3600.0) / 10.0;
            }
        }
        self.live = Some(l);
        self.sync_live();
    }
}

fn from_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).max(0.0).min(1.0) } else { 0.0 };
    (p.0 - a.0 - dx * t).hypot(p.1 - a.1 - dy * t)
}

/// Draws the box and the handles over the picture.
pub fn marks(app: &mut App, clip: Rect) {
    let all = app.grips();
    if all.is_empty() {
        return;
    }
    let t = app.ui.t;
    app.ui.c.set_clip(clip);
    let mut frame = Path::new();
    let line = app.live.as_ref().map_or(false, |l| l.line);
    if line {
        // The straight way between the points shows which one is which.
        if all.len() > 2 {
            frame.contours.push(all.iter().map(|g| (g.1, g.2)).collect());
        }
    } else {
        let corner = |x: i32, y: i32| all.iter().find(|g| g.0 == Grip::Side(x, y)).map_or((0.0, 0.0), |g| (g.1, g.2));
        let (a, b, c, d) = (corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1));
        frame.contours.push(vec![a, b, c, d, a]);
        let turn = all[all.len() - 1];
        frame.contours.push(vec![((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), (turn.1, turn.2)]);
    }
    for (w, c) in [(2.6, 0x90ffffffu32), (1.2, t.fill)] {
        for part in &frame.contours {
            let p = Path { contours: vec![part.clone()] };
            app.ui.c.fill_path(&p.stroke(w, false), Paint::Solid(c));
        }
    }
    for (g, x, y) in all {
        let r = if g == Grip::Turn { 6.0 } else { 5.0 };
        app.ui.c.circle(x, y, r + 1.5, 0x60000000);
        app.ui.c.circle(x, y, r + 0.7, if g == Grip::Turn { 0xffffffff } else { t.fill });
        app.ui.c.circle(x, y, r - 1.0, if g == Grip::Turn { t.fill } else { 0xffffffff });
    }
    app.ui.c.unclip();
}
