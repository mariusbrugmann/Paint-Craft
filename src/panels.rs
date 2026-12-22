//! The panel beside the picture with everything about the brush, or about the shape.

use crate::app::{App, Tool};
use crate::brush::{Brush, Ink, Stroke, MAX_SIZE, NIBS, PLAIN};
use crate::doc::Doc;
use crate::raster::{over_opaque, Paint, Path, Rect};
use crate::shapes::{Shape, CUT, KINDS, POLYGON, ROUNDED, STAR, SQUARE};

pub const WIDTH: i32 = 256;

pub fn is_brush(t: Tool) -> bool {
    matches!(t, Tool::Brush | Tool::Eraser | Tool::Clone)
}
pub fn is_shape(t: Tool) -> bool {
    matches!(t, Tool::Line | Tool::Rectangle | Tool::Ellipse | Tool::Triangle | Tool::Shape)
}

/// A size from 1 to `max` on a slider. Small sizes get as much room as large ones.
pub fn size_slider(app: &mut App, id: &str, r: Rect, v: f32, max: f32) -> f32 {
    let at = v.max(1.0).ln() / max.ln() * 100.0;
    let n = app.ui.slider(id, r, at, 0.0, 100.0);
    if n == at {
        return v;
    }
    let new = (n / 100.0 * max.ln()).exp().round();
    // The wheel always gets to the next whole number.
    if new == v.round() && app.ui.wheel != 0 { (v.round() + app.ui.wheel as f32).max(1.0).min(max) } else { new }
}

/// One setting on one line: its name, a slider and a number.
fn row(app: &mut App, r: Rect, y: &mut i32, id: &str, name: &str, v: f32, min: f32, max: f32, unit: &str) -> f32 {
    let dim = app.ui.t.dim;
    app.ui.label(name, Rect::new(r.x, *y, 82, 30), 12.0, dim);
    let s = Rect::new(r.x + 78, *y, r.w - 78 - 52, 30);
    let mut out = if unit == "px" { size_slider(app, id, s, v, max) } else { app.ui.slider(id, s, v, min, max) };
    if out != v {
        out = out.round();
    }
    let f = Rect::new(r.right() - 50, *y + 3, 50, 24);
    let unit = if unit == "px" { "" } else { unit };
    if let Some(s) = app.ui.field(&format!("{}#", id), f, &format!("{}{}", out.round() as i32, unit)) {
        if let Ok(n) = s.trim().trim_end_matches(&['%', '\u{b0}'][..]).trim().parse::<f32>() {
            if n.is_finite() {
                out = n.max(min).min(max);
            }
        }
    }
    *y += 30;
    out
}

fn heading(app: &mut App, r: Rect, y: &mut i32, name: &str) {
    let dim = app.ui.t.dim;
    app.ui.label(name, Rect::new(r.x, *y, r.w, 22), 12.0, dim);
    *y += 22;
}

/// A square button with a small drawing on it.
fn drawn(app: &mut App, b: Rect, path: &Path, on: bool, tip: &str) -> bool {
    let t = app.ui.t;
    let used = app.ui.icon_button(b, "", on, true, tip);
    let s = app.ui.c.scale;
    let c = app.ui.c.pixels(b);
    let m = path.transform(s, c.x as f32 + c.w as f32 / 2.0, c.y as f32 + c.h as f32 / 2.0);
    let m = crate::raster::rasterize(&m, &app.ui.c.clip_pixels());
    app.ui.c.fill_mask(&m, &Paint::Solid(if on { t.on_fill } else { t.text }));
    used
}

/// The panel. `r` is where it goes.
pub fn panel(app: &mut App, r: Rect) {
    app.ui.card(r);
    let inner = Rect::new(r.x + 14, r.y + 8, r.w - 28, r.h - 16);
    let text = app.ui.t.text;
    let mut y = inner.y;
    let brush = is_brush(app.tool);
    app.ui.label(if brush { "Brush" } else { "Shape" }, Rect::new(inner.x, y, 100, 28), 14.0, text);
    if app.ui.icon_button(Rect::new(r.right() - 36, y, 28, 28), "close", false, true, "Hide this panel") {
        app.dock = false;
        app.ui.again = true;
    }
    if app.ui.icon_button(Rect::new(r.right() - 66, y, 28, 28), "undo", false, true, "Back to a plain one") {
        if brush {
            app.brush = Brush { size: app.brush.size, ..PLAIN };
            app.tip = None;
        } else {
            app.shape = Shape { kind: app.shape.kind, width: app.shape.width, ..Shape::new() };
        }
        app.ui.again = true;
    }
    y += 32;
    if brush { brush_panel(app, inner, y) } else { shape_panel(app, inner, y) }
}

fn preview(app: &mut App, at: Rect) {
    let t = app.ui.t;
    let p = app.ui.c.pixels(at);
    let key = (app.brush, app.tip, p.w, t.dark);
    let fresh = matches!(&app.sample, Some((k, _)) if *k == key);
    if !fresh {
        let s = app.ui.c.scale;
        let mut d = Doc::blank("", p.w, p.h, 0);
        let b = Brush { size: app.brush.size.min(at.h as f32 * 0.55) * s, ..app.brush };
        let tip = app.tip.and_then(|k| app.plugins.tips.get(k).cloned());
        let point = |k: f32| (p.w as f32 * (0.1 + 0.8 * k), p.h as f32 * (0.5 - 0.24 * (k * std::f32::consts::TAU).sin()));
        let a = point(0.0);
        let mut stroke = Stroke::new(&d, b, Ink::Color(t.text), tip, a.0, a.1);
        for k in 0..=48 {
            let q = point(k as f32 / 48.0);
            stroke.to(&mut d, q.0, q.1);
        }
        stroke.end(&mut d);
        app.sample = Some((key, d.layers[0].px.to_vec()));
    }
    app.ui.c.round(at, 5.0, t.control);
    if let Some((_, px)) = &app.sample {
        let seen = p.intersect(&app.ui.c.clip_pixels());
        for y in seen.y..seen.bottom() {
            for x in seen.x..seen.right() {
                let to = (y * app.ui.c.w + x) as usize;
                app.ui.c.px[to] = over_opaque(app.ui.c.px[to], px[((y - p.y) * p.w + x - p.x) as usize], 255);
            }
        }
    }
    app.ui.c.round_border(at, 5.0, t.line);
}

fn brush_panel(app: &mut App, r: Rect, y: i32) {
    let mut y = y;
    preview(app, Rect::new(r.x, y, r.w, 60));
    y += 68;
    app.page = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Tip", "Dynamics"], app.page.min(1));
    y += 38;
    let mut b = app.brush;
    if app.page == 0 {
        for (k, name) in NIBS.iter().enumerate() {
            let at = Rect::new(r.x + k as i32 * 29 - 2, y, 28, 28);
            let nib = Brush { nib: k, ..PLAIN }.outline(if k == 1 { 13.0 } else { 16.0 }, 0.0);
            if drawn(app, at, &nib, app.tip.is_none() && b.nib == k, name) {
                b.nib = k;
                app.tip = None;
            }
        }
        y += 34;
        b.size = row(app, r, &mut y, "p-size", "Size", b.size, 1.0, MAX_SIZE, "px");
        if app.tip.is_none() {
            b.hardness = row(app, r, &mut y, "p-hardness", "Hardness", b.hardness, 0.0, 100.0, "%");
        }
        b.opacity = row(app, r, &mut y, "p-opacity", "Opacity", b.opacity, 1.0, 100.0, "%");
        b.flow = row(app, r, &mut y, "p-flow", "Flow", b.flow, 1.0, 100.0, "%");
        b.spacing = row(app, r, &mut y, "p-spacing", "Spacing", b.spacing, 0.0, 400.0, "%");
        b.angle = row(app, r, &mut y, "p-angle", "Angle", b.angle, 0.0, 360.0, "\u{b0}");
        b.roundness = row(app, r, &mut y, "p-round", "Roundness", b.roundness, 5.0, 100.0, "%");
    } else {
        b.smoothing = row(app, r, &mut y, "p-smooth", "Smoothing", b.smoothing, 0.0, 100.0, "%");
        b.scatter = row(app, r, &mut y, "p-scatter", "Scatter", b.scatter, 0.0, 1000.0, "%");
        b.size_jitter = row(app, r, &mut y, "p-size-j", "Vary size", b.size_jitter, 0.0, 100.0, "%");
        b.angle_jitter = row(app, r, &mut y, "p-angle-j", "Vary angle", b.angle_jitter, 0.0, 100.0, "%");
        b.flow_jitter = row(app, r, &mut y, "p-flow-j", "Vary flow", b.flow_jitter, 0.0, 100.0, "%");
        b.grain = row(app, r, &mut y, "p-grain", "Paper grain", b.grain, 0.0, 100.0, "%");
        b.follow = app.ui.toggle(r.x, y + 2, "Turn with the stroke", b.follow);
        y += 32;
        b.smooth_edges = app.ui.toggle(r.x, y + 2, "Smooth edges", b.smooth_edges);
        y += 38;
        heading(app, r, &mut y, "Pen pressure changes");
        b.pressure = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Nothing", "Size", "Opacity", "Both"], b.pressure);
        y += 36;
        if b.pressure & 1 == 1 {
            b.least = row(app, r, &mut y, "p-least", "Lightest", b.least, 0.0, 100.0, "%");
        }
        b.speed = app.ui.toggle(r.x, y + 2, "Mouse speed as pressure", b.speed);
    }
    if b != app.brush {
        app.brush = b;
        app.ui.again = true;
    }
}

fn shape_panel(app: &mut App, r: Rect, y: i32) {
    let mut y = y;
    let line = app.tool == Tool::Line;
    let mut s = app.shape;
    let kind = app.kind();
    for (k, name) in KINDS.iter().enumerate() {
        let k = k as i32;
        let at = Rect::new(r.x + (k % 8) * 29 - 2, y + (k / 8) * 29, 28, 28);
        let icon = Shape { corners: SQUARE, ..s }.outline(k as usize, -8.0, -7.0, 16.0, 14.0);
        if drawn(app, at, &icon, !line && kind == k as usize, name) {
            s.kind = k as usize;
            app.tool = Tool::Shape;
            app.ui.again = true;
        }
    }
    y += 122;
    s.width = row(app, r, &mut y, "s-width", "Width", s.width, 1.0, 500.0, "px");
    if line {
        heading(app, r, &mut y, "Bends");
        s.curve = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Through points", "Toward points"], s.curve);
        y += 36;
        heading(app, r, &mut y, "Arrowheads");
        s.heads = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["None", "End", "Start", "Both"], s.heads);
        y += 36;
        heading(app, r, &mut y, "Ends");
        s.cap = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Flat", "Round", "Square"], s.cap);
        y += 36;
    } else {
        if Shape::has_corners(kind) {
            heading(app, r, &mut y, "Corners");
            s.corners = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Square", "Rounded", "Cut off"], s.corners);
            y += 34;
            if s.corners == ROUNDED || s.corners == CUT {
                s.radius = row(app, r, &mut y, "s-radius", "Corner size", s.radius, 1.0, 500.0, "px");
            }
        }
        if Shape::has_sides(kind) {
            s.sides = row(app, r, &mut y, "s-sides", match kind { STAR => "Points", POLYGON => "Sides", 27 => "Teeth", _ => "Petals" }, s.sides, 3.0, 24.0, "");
        }
        if Shape::has_depth(kind) {
            s.depth = row(app, r, &mut y, "s-depth", if kind == STAR { "Depth" } else { "Thickness" }, s.depth, 5.0, 95.0, "%");
        }
        if s.fill != 1 {
            heading(app, r, &mut y, "Outline sits");
            s.place = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Center", "Inside", "Outside"], s.place);
            y += 34;
        }
    }
    if line || s.fill != 1 {
        heading(app, r, &mut y, "Line style");
        s.dash = app.ui.segments_in(Rect::new(r.x, y, r.w, 30), &["Solid", "Dash", "Dot", "Mix"], s.dash);
        y += 34;
    }
    if !line {
        s.angle = row(app, r, &mut y, "s-angle", "Rotation", s.angle, 0.0, 360.0, "\u{b0}");
    }
    s.opacity = row(app, r, &mut y, "s-opacity", "Opacity", s.opacity, 1.0, 100.0, "%");
    if y + 32 <= r.bottom() {
        s.smooth_edges = app.ui.toggle(r.x, y + 2, "Smooth edges", s.smooth_edges);
    }
    if s != app.shape {
        app.shape = s;
        app.ui.again = true;
    }
}
