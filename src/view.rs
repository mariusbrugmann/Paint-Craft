//! What the window shows: the picture, the panels, the menus and the dialogs.

use crate::app::{param_kind, App, Cmd, Drag, Files, Item, Menu, Overlay, Preview, Size, Tool, TOOLS};
use crate::doc::BLENDS;
use crate::effects::{from_hsv, to_hsv};
use crate::formats;
use crate::lang::{fill, raw, tr};
use crate::raster::{alpha, argb, blue, green, mix, over_opaque, red, with_alpha, Canvas, Paint, Path, Rect};
use crate::brush::PRESETS;
use crate::panels::{self, is_brush, is_shape};
use crate::theme::parse_hex;
use crate::ui::BODY;

const GAP: i32 = 8;
const SIDE: i32 = 276;
const TOOLBOX: i32 = 84;

const PALETTE: [u32; 32] = [
    0xff000000, 0xff404040, 0xffff0000, 0xffff6a00, 0xffffd800, 0xffb6ff00, 0xff4cff00, 0xff00ff21, 0xff00ff90, 0xff00ffff, 0xff0094ff,
    0xff0026ff, 0xff4800ff, 0xffb200ff, 0xffff00dc, 0xffff006e, 0xffffffff, 0xff808080, 0xff7f0000, 0xff7f3300, 0xff7f6a00, 0xff5b7f00,
    0xff267f00, 0xff007f0e, 0xff007f46, 0xff007f7f, 0xff004a7f, 0xff00137f, 0xff21007f, 0xff57007f, 0xff7f006e, 0xff7f0037,
];

const BAR: [&str; 8] = ["File", "Edit", "View", "Image", "Layers", "Adjustments", "Effects", "Plugins"];

/// Draws the part of the picture that shows in `clip`.
pub fn canvas(app: &mut App, clip: Rect) {
    let r = clip.intersect(&app.view).intersect(&app.ui.c.bounds());
    if r.is_empty() {
        return;
    }
    // The picture is drawn in real pixels, whatever the scale of the interface.
    let s = app.ui.c.scale;
    let r = app.ui.c.pixels(r).intersect(&Rect::new(0, 0, app.ui.c.w, app.ui.c.h));
    let (ox, oy) = app.origin();
    let (ox, oy) = (ox * s, oy * s);
    let shown = app.matched().1.clone();
    let t = app.ui.t;
    let d = &app.docs[app.at];
    let z = d.zoom * s;
    let cell = (8.0 * s) as i32;
    let (dw, dh) = (d.w, d.h);
    // Which column of the picture each column of the screen shows, or -1.
    let place = |v: i32, o: f32, n: i32| -> i32 {
        let p = ((v as f32 + 0.5 - o) / z).floor();
        if p < 0.0 || p >= n as f32 { -1 } else { p as i32 }
    };
    let xs: Vec<i32> = (r.x - 1..r.right()).map(|x| place(x, ox, dw)).collect();
    let px = &d.composite[..];
    let mask: Option<&[u8]> = match &d.selection {
        Some(s) => Some(&s.mask[..]),
        None => None,
    };
    // Zoomed out, a pixel of the screen is the mean of several samples spread evenly over it.
    let n = if z < 1.0 { ((1.0 / z).ceil() as i32 + 1).min(4) } else { 1 };
    let sample = |v: i32, u: i32, o: f32, max: i32| (((v as f32 + (u as f32 + 0.5) / n as f32 - o) / z) as i32).max(0).min(max - 1) as usize;
    let across: Vec<usize> = if n > 1 { (r.x..r.right()).flat_map(|x| (0..n).map(move |u| (x, u))).map(|(x, u)| sample(x, u, ox, dw)).collect() } else { Vec::new() };
    let phase = app.ants;
    let grid = z >= 12.0;
    let w = app.ui.c.w as usize;
    let back = t.canvas;
    crate::par::rows(&mut app.ui.c.px[r.y as usize * w..r.bottom() as usize * w], w, |i, row| {
        let y = r.y + i as i32;
        let dy = place(y, oy, dh);
        let above = place(y - 1, oy, dh);
        let row = &mut row[r.x as usize..r.right() as usize];
        if dy < 0 {
            row.fill(back);
            return;
        }
        let line = dy as usize * dw as usize;
        let mut down = [0usize; 4];
        if n > 1 {
            for v in 0..n {
                down[v as usize] = sample(y, v, oy, dh) * dw as usize;
            }
        }
        for (k, out) in row.iter_mut().enumerate() {
            let dx = xs[k + 1];
            if dx < 0 {
                *out = back;
                continue;
            }
            let mut c = px[line + dx as usize];
            if n > 1 {
                let mut s = [0u32; 4];
                for v in 0..n {
                    let sy = down[v as usize];
                    for sx in &across[k * n as usize..(k + 1) * n as usize] {
                        let p = px[sy + sx];
                        let a = alpha(p);
                        s[0] += a;
                        s[1] += red(p) * a;
                        s[2] += green(p) * a;
                        s[3] += blue(p) * a;
                    }
                }
                c = if s[0] == 0 { 0 } else { argb(s[0] / (n * n) as u32, s[1] / s[0], s[2] / s[0], s[3] / s[0]) };
            }
            *out = c;
        }
        // From the picture's own colours to those of the screen.
        if let Some(c) = &shown {
            c.row(row);
        }
        for (k, out) in row.iter_mut().enumerate() {
            let dx = xs[k + 1];
            if dx < 0 {
                *out = back;
                continue;
            }
            let x = r.x + k as i32;
            let mut c = *out;
            if alpha(c) < 255 {
                let check = if (x - ox as i32) / cell + (y - oy as i32) / cell & 1 == 0 { 0xffffffff } else { 0xffd4d4d4 };
                c = over_opaque(check, c, 255);
            }
            if grid && (xs[k] != dx || above != dy) {
                c = mix(c, 0xff808080, 60);
            }
            if let Some(m) = mask {
                let here = m[line + dx as usize] >= 128;
                let left = xs[k] >= 0 && m[line + xs[k] as usize] >= 128;
                let up = above >= 0 && m[above as usize * dw as usize + dx as usize] >= 128;
                let last = (here && xs.get(k + 2) == Some(&-1)) || (here && dy == dh - 1 && place(y + 1, oy, dh) < 0);
                if here != left || here != up || last {
                    c = if (x + y + phase) & 7 < 4 { 0xff000000 } else { 0xffffffff };
                }
            }
            *out = c;
        }
    });
    if app.live.is_some() {
        let v = clip.intersect(&app.view);
        crate::live::marks(app, v);
    }
}

fn ring_size(app: &App) -> f32 {
    match app.tool {
        Tool::Brush | Tool::Eraser | Tool::Clone => app.brush.size * app.docs[app.at].zoom / 2.0,
        Tool::Pencil if app.pencil > 1.0 => app.pencil * app.docs[app.at].zoom / 2.0,
        _ => 0.0,
    }
}

/// The outline of the brush under the mouse.
fn ring(app: &mut App) {
    app.ring = Rect::empty();
    let r = ring_size(app);
    let (x, y) = (app.ui.x, app.ui.y);
    if r < 1.5 || !app.view.contains(x, y) || app.menu.is_some() || !matches!(app.overlay, Overlay::None) {
        return;
    }
    let (fx, fy) = app.ui.fine;
    // A square's corners are further out.
    let i = (r * 1.42).ceil() as i32 + 3;
    app.ring = Rect::new(x - i, y - i, i * 2 + 1, i * 2 + 1).intersect(&app.view);
    app.ui.c.set_clip(app.view);
    for (r, c) in [(r + 0.6, 0xa0000000u32), (r - 0.4, 0xd0ffffff)] {
        let b = if app.tool == Tool::Pencil { crate::brush::PRESETS[3].1 } else { app.brush };
        let p = if app.tip.is_some() && app.tool != Tool::Pencil {
            let mut p = Path::new();
            p.ellipse(fx, fy, r, r);
            p
        } else {
            b.outline(r * 2.0, b.angle).transform(1.0, fx, fy)
        };
        app.ui.c.fill_path(&p.stroke(1.0, true), Paint::Solid(c));
    }
    app.ui.c.unclip();
}

/// Redraws only what a moving mouse can change. This keeps strokes fluid on large windows.
pub fn quick(app: &mut App) -> Rect {
    if app.menu.is_some() || !matches!(app.overlay, Overlay::None) {
        return Rect::empty();
    }
    let changed = app.docs[app.at].refresh();
    let mut area = if changed.is_empty() { Rect::empty() } else { app.to_screen(changed) };
    if matches!(app.drag, Drag::Pan(..) | Drag::Select { .. }) || app.live.is_some() {
        area = app.view;
    }
    if let Drag::Move { .. } = app.drag {
        area = app.view;
    }
    let old = app.ring;
    canvas(app, area);
    canvas(app, old);
    ring(app);
    let bar = status(app);
    area.union(&old).union(&app.ring).union(&bar)
}

fn status(app: &mut App) -> Rect {
    let r = Rect::new(0, app.ui.c.bounds().h - 30, app.ui.c.bounds().w, 30);
    let t = app.ui.t;
    app.ui.c.fill_rect(r, t.base);
    let d = &app.docs[app.at];
    let mut s = format!("{} \u{d7} {}", d.w, d.h);
    if let Some(sel) = &d.selection {
        s.push_str(&format!("      {}", tr(&fill("Selection {} \u{d7} {}", &[&sel.bounds.w.to_string(), &sel.bounds.h.to_string()]))));
    }
    let scale = app.ui.c.scale;
    let zoom = d.zoom * scale;
    let mut place = String::new();
    if app.view.contains(app.ui.x, app.ui.y) {
        let p = app.to_doc(app.ui.x, app.ui.y);
        place = format!("{}, {}", p.0.floor() as i32, p.1.floor() as i32);
    }
    let note = if app.note.is_empty() { String::from(hint(app)) } else { app.note.clone() };
    let right = r.w - SIDE - GAP * 2;
    app.ui.label(&note, Rect::new(14, r.y, right - 420, 28), 12.0, t.dim);
    app.ui.label(&place, Rect::new(right - 390, r.y, 90, 28), 12.0, t.dim);
    app.ui.label(&s, Rect::new(right - 290, r.y, 290, 28), 12.0, t.dim);

    // The slider is logarithmic, from 5% to 3200%.
    let live = app.ui.live;
    let v = (zoom.max(0.05).min(32.0) / 0.05).ln() / 640f32.ln() * 100.0;
    let b = Rect::new(r.w - SIDE - GAP, r.y, SIDE, 28);
    if app.ui.icon_button(Rect::new(b.x, b.y, 28, 28), "minus", false, true, "Zoom out") {
        app.run_command(Cmd::ZoomOut);
    }
    let n = app.ui.slider("zoom", Rect::new(b.x + 28, b.y, b.w - 134, 28), v, 0.0, 100.0);
    if n != v && live {
        let z = 0.05 * (n / 100.0 * 640f32.ln()).exp();
        let d = app.doc();
        let z = if (z - 1.0).abs() < 0.06 { 1.0 } else { z };
        let k = z / zoom;
        d.pan = (d.pan.0 * k, d.pan.1 * k);
        d.zoom = z / scale;
        app.ui.again = true;
    }
    if app.ui.icon_button(Rect::new(b.right() - 104, b.y, 28, 28), "add", false, true, "Zoom in") {
        app.run_command(Cmd::ZoomIn);
    }
    if app.ui.icon_button(Rect::new(b.right() - 76, b.y, 28, 28), "fit", false, true, "Fit to window (Ctrl+B)") {
        app.run_command(Cmd::Fit);
    }
    app.ui.label(&format!("{}%", (zoom * 100.0).round() as i32), Rect::new(b.right() - 44, b.y, 46, 28), 12.0, t.text);
    r
}

fn hint(app: &App) -> &'static str {
    if let Some(l) = &app.live {
        return if l.line {
            "Drag a point to bend the line. Ctrl+click adds a point. Enter finishes, Del removes."
        } else {
            "Drag the handles to change the shape. Shift keeps proportions. Enter finishes, Del removes."
        };
    }
    match app.tool {
        Tool::Select | Tool::SelectEllipse | Tool::Lasso => "Drag to select. Shift adds, Ctrl removes, and a click deselects.",
        Tool::Wand => "Click to select similar colors. Shift adds, Ctrl removes.",
        Tool::Move => "Drag to move the selected pixels.",
        Tool::Zoom => "Click to zoom in, right-click to zoom out. Ctrl+wheel zooms with any tool.",
        Tool::Pan => "Drag to pan. Holding Space pans with any tool.",
        Tool::Clone => "Ctrl+click sets the source, then paint.",
        Tool::Picker => "Click for the primary color, right-click for the secondary.",
        Tool::Text => "Click and type. Esc or a click elsewhere finishes.",
        Tool::Line => "Drag to draw. Shift turns in steps, and Ctrl draws both ways from the middle.",
        Tool::Rectangle | Tool::Ellipse | Tool::Triangle | Tool::Shape => "Drag to draw. Shift keeps the sides equal, and Ctrl draws from the middle.",
        Tool::Gradient => "Drag from the primary color to the secondary.",
        Tool::Fill => "Click to fill. Right-click uses the secondary color.",
        _ => "Left button paints the primary color, right button the secondary.",
    }
}

/// Rounds a square corner off by painting over it.
fn corners(c: &mut Canvas, r: Rect, radius: f32, color: u32, line: u32) {
    let mut p = Path::new();
    p.rect(r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    let mut inner = Path::new();
    inner.round_rect(r.x as f32, r.y as f32, r.w as f32, r.h as f32, radius);
    for mut h in inner.contours {
        h.reverse();
        p.contours.push(h);
    }
    let k = radius as i32 + 1;
    let clip = c.clip;
    for (x, y) in [(r.x, r.y), (r.right() - k, r.y), (r.x, r.bottom() - k), (r.right() - k, r.bottom() - k)] {
        c.set_clip(Rect::new(x, y, k, k));
        c.fill_path(&p, Paint::Solid(color));
    }
    c.clip = clip;
    c.round_border(r, radius, line);
}

pub fn draw(app: &mut App) {
    let (w, h) = (app.ui.c.bounds().w, app.ui.c.bounds().h);
    let t = app.ui.t;
    app.ui.c.unclip();
    app.ui.tip = None;
    let floating = matches!(app.overlay, Overlay::Effect(_));
    let modal = !matches!(app.overlay, Overlay::None);
    let menu = app.menu.is_some();
    app.ui.live = !modal && !menu;
    app.ui.c.fill_rect(Rect::new(0, 0, w, h), t.base);

    let side = w - SIDE - GAP;
    let top = 92;
    let bottom = h - 32;
    let docked = app.dock && (is_brush(app.tool) || is_shape(app.tool));
    let dock = if docked { panels::WIDTH + GAP } else { 0 };
    let tabs = Rect::new(TOOLBOX + GAP * 2, top, side - TOOLBOX - GAP * 3 - dock, 36);
    let view = app.view;
    app.view = Rect::new(tabs.x, top + 40, tabs.w, bottom - top - 40);
    // The picture stays where it is on the screen when the panel comes or goes.
    if docked != app.docked {
        app.docked = docked;
        if app.docs[app.at].fitted {
            for d in app.docs.iter_mut() {
                d.pan.0 += (view.x * 2 + view.w - app.view.x * 2 - app.view.w) as f32 / 2.0;
            }
        }
    }
    if !app.docs[app.at].fitted {
        app.fit();
    }

    app.docs[app.at].refresh();
    app.ui.c.fill_rect(app.view, t.canvas);
    let v = app.view;
    canvas(app, v);
    ring(app);
    corners(&mut app.ui.c, v, 8.0, t.base, t.line);

    app.ui.live = !modal && app.menu.is_none();
    top_bar(app);
    app.ui.live = !modal && app.menu.is_none();
    options(app, Rect::new(GAP, 44, w - GAP * 2, 40));
    toolbox(app, Rect::new(GAP, top, TOOLBOX, bottom - top));
    tab_strip(app, tabs);
    if docked && app.dock && (is_brush(app.tool) || is_shape(app.tool)) {
        panels::panel(app, Rect::new(side - dock, top, panels::WIDTH, bottom - top));
    }
    // The card grows with the palette, up to the 96 colours that paint.net's palettes hold.
    let shown = if app.palette == 0 || app.palette > app.plugins.palettes.len() { PALETTE.len() } else { app.plugins.palettes[app.palette - 1].colors.len() };
    let rows = ((shown as i32 + 15) / 16).max(2).min(6);
    let colors_h = 242 + rows * 16;
    colors(app, Rect::new(side, top, SIDE, colors_h));
    let left = bottom - top - colors_h - GAP * 2;
    let history_h = (left / 3).max(110);
    let y = top + colors_h + GAP;
    if left - history_h < 210 {
        // A short window needs the room for its layers. Undo and redo are at the top too.
        layers(app, Rect::new(side, y, SIDE, bottom - y));
    } else {
        layers(app, Rect::new(side, y, SIDE, left - history_h));
        history(app, Rect::new(side, bottom - history_h, SIDE, history_h));
    }
    status(app);

    if modal {
        app.ui.live = !menu;
        if !floating {
            app.ui.c.fill_rect(Rect::new(0, 0, w, h), if t.dark { 0x70000000 } else { 0x40000000 });
        }
        dialog(app);
    }
    if app.menu.is_some() {
        app.ui.live = true;
        menus(app);
    }
    app.ui.live = true;
    app.ui.draw_tip();
}

fn top_bar(app: &mut App) {
    let t = app.ui.t;
    let w = app.ui.c.bounds().w;
    crate::logo::draw(&mut app.ui.c, 12.0, 7.0, 28.0, t.accent, t.dark);
    let mut x = 48;
    let bar = match &app.menu {
        Some(m) => m.bar,
        None => None,
    };
    let live = app.ui.live;
    // With a menu open, pointing at another name moves to that menu.
    app.ui.live = live || bar.is_some();
    for (k, name) in BAR.iter().enumerate() {
        let r = Rect::new(x, 7, app.ui.width(name, BODY) + 20, 30);
        let over = app.ui.over(&r);
        if bar == Some(k) || over {
            app.ui.c.round(r, 5.0, t.hover);
        }
        app.ui.center(name, r, BODY, t.text);
        if over && ((app.ui.pressed && bar.is_none()) || (bar.is_some() && bar != Some(k))) {
            let items = app.bar_menu(k);
            app.popup(items, r.x, r.bottom() + 3, Some(k));
        }
        x += r.w + 2;
    }
    app.ui.live = live;
    let (undo, redo) = (!app.docs[app.at].undo.is_empty(), !app.docs[app.at].redo.is_empty());
    let b = |k: i32| Rect::new(w - GAP - 34 * k, 6, 32, 32);
    if app.ui.icon_button(b(1), "redo", false, redo, "Redo (Ctrl+Y)") {
        app.run_command(Cmd::Redo);
    }
    if app.ui.icon_button(b(2), "undo", false, undo, "Undo (Ctrl+Z)") {
        app.run_command(Cmd::Undo);
    }
    if app.ui.icon_button(b(4), "save", false, true, "Save (Ctrl+S)") {
        app.run_command(Cmd::Save);
    }
    if app.ui.icon_button(b(5), "open", false, true, "Open (Ctrl+O)") {
        app.run_command(Cmd::Open);
    }
    if app.ui.icon_button(b(6), "new", false, true, "New (Ctrl+N)") {
        app.run_command(Cmd::New);
    }
}

/// A slider with its name and number on one line.
/// The size of the brush, the pencil or a shape's line: a slider, a number, and a list of common sizes.
fn size_control(app: &mut App, x: i32, y: i32, name: &str) -> i32 {
    let dim = app.ui.t.dim;
    let max = app.max_size();
    let v = app.size().map_or(1.0, |s| *s);
    let w = app.ui.width(name, BODY);
    app.ui.label(name, Rect::new(x, y, w + 2, 40), BODY, dim);
    let mut n = panels::size_slider(app, "size", Rect::new(x + w + 4, y + 6, 120, 28), v, max);
    let f = Rect::new(x + w + 128, y + 7, 50, 26);
    if let Some(s) = app.ui.field("size#", f, &format!("{}", n.round() as i32)) {
        if let Ok(q) = s.trim().parse::<f32>() {
            if q.is_finite() {
                n = q.max(1.0).min(max);
            }
        }
    }
    if n != v {
        if let Some(s) = app.size() {
            *s = n;
        }
        app.ui.again = true;
    }
    let b = Rect::new(f.right() + 2, y + 7, 24, 26);
    if app.ui.icon_button(b, "chevron", false, true, "Common sizes") {
        let all = [1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 25, 32, 40, 50, 64, 80, 100, 150, 200, 300, 400, 500, 750, 1000];
        let v = all.iter().filter(|n| **n as f32 <= max).map(|n| choice(&format!("{} px", n), Cmd::Size(*n))).collect();
        app.popup(v, f.x, f.bottom() + 6, None);
    }
    b.right() + 14
}

fn inline(app: &mut App, x: i32, y: i32, id: &str, name: &str, v: f32, min: f32, max: f32, unit: &str) -> (f32, i32) {
    let t = app.ui.t;
    let w = app.ui.width(name, BODY);
    app.ui.label(name, Rect::new(x, y, w + 2, 40), BODY, t.dim);
    let n = app.ui.slider(id, Rect::new(x + w + 4, y + 6, 110, 28), v, min, max);
    let n = if n != v { n.round() } else { n };
    let f = Rect::new(x + w + 118, y + 7, 52, 26);
    let mut out = n;
    if let Some(s) = app.ui.field(&format!("{}#", id), f, &format!("{}{}", n.round() as i32, unit)) {
        if let Ok(q) = s.trim().trim_end_matches('%').parse::<f32>() {
            if q.is_finite() {
                out = q.max(min).min(max);
            }
        }
    }
    (out, x + w + 184)
}

fn options(app: &mut App, r: Rect) {
    app.ui.card(r);
    let y = r.y;
    let mut x = r.x + 12;
    let t = app.ui.t;
    let tool = app.tool;
    let mut name = "";
    let mut icon = "";
    for (k, i, n) in TOOLS.iter() {
        if *k == tool {
            name = tr(n).split(" (").next().unwrap_or(n);
            icon = *i;
        }
    }
    app.ui.icons.draw(&mut app.ui.c, icon, x, y + 10, 20, t.fill);
    x = app.ui.bold(name, x + 28, y + 25, BODY, t.text) + 18;
    app.ui.c.fill_rect(Rect::new(x, y + 9, 1, 22), t.line);
    x += 16;
    let shape = is_shape(tool);
    if is_brush(tool) || shape || tool == Tool::Pencil {
        x = size_control(app, x, y, if shape { "Width" } else { "Size" });
    }
    if is_brush(tool) || shape {
        let b = Rect::new(r.right() - 36, y + 4, 32, 32);
        if app.ui.icon_button(b, "settings", app.dock, true, if app.dock { "Hide the options panel (F5)" } else { "More options (F5)" }) {
            app.run_command(Cmd::Panel);
        }
    }
    let end = r.right() - 44;
    if is_brush(tool) {
        let name = match app.tip {
            Some(k) if k < app.plugins.tips.len() => app.plugins.tips[k].name.clone(),
            _ => PRESETS.iter().find(|p| crate::brush::Brush { size: app.brush.size, ..p.1 } == app.brush).map_or("Custom brush", |p| p.0).to_string(),
        };
        let b = Rect::new(x, y + 5, 160, 30);
        if app.ui.dropdown(b, &name) {
            let mut v: Vec<Item> = PRESETS.iter().enumerate().map(|(k, p)| choice(p.0, Cmd::Preset(k))).collect();
            if !app.plugins.tips.is_empty() {
                v.push(choice("", Cmd::None));
            }
            for (k, p) in app.plugins.tips.iter().enumerate() {
                v.push(choice(&p.name, Cmd::Tip(k)));
            }
            app.popup(v, b.x, b.bottom() + 3, None);
        }
        x += 176;
        if app.tip.is_none() && x + 240 < end {
            let v = inline(app, x, y, "hardness", "Hardness", app.brush.hardness, 0.0, 100.0, "%");
            app.brush.hardness = v.0;
            x = v.1;
        }
        if x + 230 < end {
            let v = inline(app, x, y, "opacity", "Opacity", app.brush.opacity, 1.0, 100.0, "%");
            app.brush.opacity = v.0;
            x = v.1;
        }
        if x + 210 < end {
            app.brush.flow = inline(app, x, y, "flow", "Flow", app.brush.flow, 1.0, 100.0, "%").0;
        }
    }
    if tool == Tool::Line {
        app.shape.heads = app.ui.segments(x, y + 5, &["No arrow", "End", "Start", "Both"], app.shape.heads);
    } else if shape {
        app.shape.fill = app.ui.segments(x, y + 5, &["Outline", "Filled", "Both"], app.shape.fill);
        x += 214;
        if crate::shapes::Shape::has_corners(app.kind()) && x + 220 < end {
            app.shape.corners = app.ui.segments(x, y + 5, &["Square", "Rounded", "Cut off"], app.shape.corners);
            x += 216;
            if app.shape.corners != crate::shapes::SQUARE && x + 260 < end {
                app.shape.radius = inline(app, x, y, "radius", "Corner size", app.shape.radius, 1.0, 200.0, "").0;
            }
        }
    }
    if matches!(tool, Tool::Fill | Tool::Wand) {
        let v = inline(app, x, y, "tolerance", "Tolerance", app.tolerance, 0.0, 100.0, "%");
        app.tolerance = v.0;
        app.joined = app.ui.toggle(v.1, y + 5, "Only joined pixels", app.joined);
    }
    if tool == Tool::Gradient {
        app.gradient = app.ui.segments(x, y + 5, &["Linear", "Radial", "Diamond", "Conical"], app.gradient);
    }
    if tool == Tool::Text {
        let v = inline(app, x, y, "text-size", "Size", app.text_size, 6.0, 300.0, "");
        let changed = v.0 != app.text_size;
        app.text_size = v.0;
        if changed && app.text.is_some() {
            app.draw_text();
        }
        let b = Rect::new(v.1, y + 5, 230, 30);
        let name = app.fonts[app.font].0.clone();
        if app.ui.dropdown(b, &name) {
            let v = app.fonts.iter().enumerate().map(|(k, f)| choice(&f.0, Cmd::Font(k))).collect();
            app.popup(v, b.x, b.bottom() + 3, None);
        }
    }
    if matches!(tool, Tool::Select | Tool::SelectEllipse | Tool::Lasso | Tool::Move | Tool::Pan | Tool::Zoom | Tool::Picker | Tool::Pencil) {
        app.ui.label(hint(app), Rect::new(x, y, r.right() - x - 10, 40), BODY, t.dim);
    }
}

fn choice(name: &str, cmd: Cmd) -> Item {
    Item { name: String::from(name), short: "", cmd, enabled: true, items: Vec::new() }
}

fn toolbox(app: &mut App, r: Rect) {
    app.ui.card(r);
    let mut picked = None;
    for (k, (tool, icon, name)) in TOOLS.iter().enumerate() {
        let k = k as i32;
        let b = Rect::new(r.x + 5 + (k % 2) * 37, r.y + 6 + (k / 2) * 38, 36, 36);
        if app.ui.icon_button(b, icon, app.tool == *tool, true, name) {
            picked = Some(*tool);
        }
    }
    if let Some(p) = picked {
        app.finish_text();
        app.tool = p;
        app.note = String::new();
        app.ui.again = true;
    }
}

fn tab_strip(app: &mut App, r: Rect) {
    let t = app.ui.t;
    let n = app.docs.len() as i32;
    let w = ((r.w - 40) / n).min(190).max(60);
    let mut close = None;
    let mut chosen = None;
    for k in 0..app.docs.len() {
        let b = Rect::new(r.x + k as i32 * w, r.y, w - 4, 34);
        if b.right() > r.right() - 34 {
            break;
        }
        let on = k == app.at;
        if on {
            app.ui.c.round(b, 6.0, t.panel);
            app.ui.c.round_border(b, 6.0, t.line);
            app.ui.c.round(Rect::new(b.x + b.w / 2 - 12, b.bottom() - 4, 24, 3), 1.5, t.fill);
        } else if app.ui.over(&b) {
            app.ui.c.round(b, 6.0, t.hover);
        }
        let name = if app.docs[k].modified { raw(&format!("\u{2022} {}", app.docs[k].name)) } else { raw(&app.docs[k].name) };
        app.ui.label(&name, Rect::new(b.x + 12, b.y, b.w - 44, 32), BODY, if on { t.text } else { t.dim });
        if app.ui.icon_button(Rect::new(b.right() - 30, b.y + 4, 26, 26), "close", false, true, "") {
            close = Some(k);
        } else if app.ui.clicked(&b) {
            chosen = Some(k);
        }
    }
    let plus = Rect::new((r.x + n * w).min(r.right() - 32), r.y + 1, 32, 32);
    if app.ui.icon_button(plus, "add", false, true, "New picture") {
        app.run_command(Cmd::New);
    }
    if let Some(k) = chosen {
        app.finish_text();
        app.at = k;
        app.ui.again = true;
    }
    if let Some(k) = close {
        app.finish_text();
        app.at = k;
        app.run_command(Cmd::Close);
    }
}

fn swatch(app: &mut App, r: Rect, c: u32, radius: f32) {
    let t = app.ui.t;
    if alpha(c) < 255 {
        app.ui.c.round(r, radius, 0xffffffff);
        app.ui.c.fill_rect(Rect::new(r.x + r.w / 2, r.y + 2, r.w / 2 - 2, r.h / 2 - 2), 0xffc8c8c8);
        app.ui.c.fill_rect(Rect::new(r.x + 2, r.y + r.h / 2, r.w / 2 - 2, r.h / 2 - 2), 0xffc8c8c8);
    }
    app.ui.c.round(r, radius, c);
    app.ui.c.round_border(r, radius, if t.dark { 0x50ffffff } else { 0x40000000 });
}

fn colors(app: &mut App, r: Rect) {
    app.ui.card(r);
    let t = app.ui.t;
    let c = app.primary;
    let (hue, sat, val) = to_hsv(c);
    let size = 150;
    let (cx, cy) = (r.x + 12 + size / 2, r.y + 12 + size / 2);

    // The wheel is drawn once, at full brightness.
    let level = 255;
    let wheel = Rect::new(cx - size / 2, cy - size / 2, size, size);
    let at = app.ui.c.pixels(wheel);
    let side = at.w;
    let fresh = match &app.wheel_image {
        Some((n, l, _)) => *l == level && *n == side,
        None => false,
    };
    if !fresh {
        let mut k = Canvas::new(side, side, 0);
        let m = side as f32 / 2.0;
        for y in 0..side {
            for x in 0..side {
                let (dx, dy) = (x as f32 + 0.5 - m, y as f32 + 0.5 - m);
                let d = (dx * dx + dy * dy).sqrt();
                let cover = (m - d).max(0.0).min(1.0);
                if cover > 0.0 {
                    let q = from_hsv(dy.atan2(dx) * 57.295_78, (d / (m - 1.0)).min(1.0), level as f32 / 255.0);
                    k.px[(y * side + x) as usize] = with_alpha(q, (cover * 255.0) as u32);
                }
            }
        }
        app.wheel_image = Some((side, level, k));
    }
    if let Some((_, _, k)) = &app.wheel_image {
        let seen = at.intersect(&app.ui.c.clip_pixels());
        for y in seen.y..seen.bottom() {
            for x in seen.x..seen.right() {
                let to = (y * app.ui.c.w + x) as usize;
                app.ui.c.px[to] = over_opaque(app.ui.c.px[to], k.px[((y - at.y) * side + x - at.x) as usize], 255);
            }
        }
    }
    let mut new = c;
    if app.ui.pressed && app.ui.over(&wheel) {
        app.ui.held = String::from("wheel");
    }
    if app.ui.held == "wheel" {
        let (dx, dy) = ((app.ui.x - cx) as f32, (app.ui.y - cy) as f32);
        let s = ((dx * dx + dy * dy).sqrt() / (size as f32 / 2.0 - 1.0)).min(1.0);
        let v = if val < 0.02 { 1.0 } else { val };
        new = with_alpha(from_hsv(dy.atan2(dx) * 57.295_78, s, v), alpha(c));
    }
    let a = hue * 0.017_453_293;
    let m = sat * (size as f32 / 2.0 - 1.0);
    let (px, py) = (cx as f32 + a.cos() * m, cy as f32 + a.sin() * m);
    app.ui.c.circle(px, py, 7.0, 0xff000000);
    app.ui.c.circle(px, py, 6.0, 0xffffffff);
    app.ui.c.circle(px, py, 4.5, c | 0xff00_0000);

    let x = r.x + size + 28;
    let second = app.secondary;
    let (b1, b2) = (Rect::new(x, r.y + 14, 46, 46), Rect::new(x + 28, r.y + 40, 46, 46));
    swatch(app, b2, second, 8.0);
    app.ui.c.round(b1.inset(-2), 10.0, t.panel);
    swatch(app, b1, c, 8.0);
    app.ui.hint(b1, "Primary color");
    if app.ui.icon_button(Rect::new(x + 56, r.y + 10, 28, 28), "swap", false, true, "Swap colors (X)") || app.ui.clicked(&b2) {
        new = second;
        app.secondary = c;
        app.ui.again = true;
    }
    let hex = if alpha(c) == 255 { format!("{:06X}", c & 0xffffff) } else { format!("{:08X}", c) };
    if let Some(s) = app.ui.field("hex", Rect::new(x, r.y + 100, 86, 28), &hex) {
        if let Some(q) = parse_hex(&s) {
            new = q;
        }
    }
    let name = if app.palette == 0 || app.palette > app.plugins.palettes.len() { String::from("Default") } else { app.plugins.palettes[app.palette - 1].name.clone() };
    let b = Rect::new(x, r.y + 134, 86, 28);
    if app.ui.dropdown(b, &name) {
        let mut v = vec![choice("Default", Cmd::Palette(0))];
        for (k, p) in app.plugins.palettes.iter().enumerate() {
            v.push(choice(&p.name, Cmd::Palette(k + 1)));
        }
        app.popup(v, b.x - 60, b.bottom() + 3, None);
    }

    let y = r.y + 170;
    app.ui.label("Brightness", Rect::new(r.x + 14, y, 80, 28), 12.0, t.dim);
    let v = app.ui.slider("value", Rect::new(r.x + 84, y, r.w - 94, 28), val * 100.0, 0.0, 100.0);
    if app.ui.held == "value" {
        new = with_alpha(from_hsv(hue, sat, v / 100.0), alpha(c));
    }
    app.ui.label("Opacity", Rect::new(r.x + 14, y + 28, 80, 28), 12.0, t.dim);
    let o = app.ui.slider("alpha", Rect::new(r.x + 84, y + 28, r.w - 94, 28), alpha(c) as f32, 0.0, 255.0);
    if o != alpha(c) as f32 {
        new = with_alpha(c, o as u32);
    }

    let list: Vec<u32> = if app.palette == 0 || app.palette > app.plugins.palettes.len() { PALETTE.to_vec() } else { app.plugins.palettes[app.palette - 1].colors.clone() };
    let many = list.len() > 48;
    let (cols, cell) = if many { (24, 10) } else { (16, 15) };
    let (gx, gy) = (r.x + (r.w - cols * (cell + 1)) / 2, y + 62);
    for (k, q) in list.iter().enumerate() {
        let k = k as i32;
        let b = Rect::new(gx + (k % cols) * (cell + 1), gy + (k / cols) * (cell + 1), cell, cell);
        if b.bottom() > r.bottom() - 6 {
            break;
        }
        app.ui.c.round(b, if many { 2.0 } else { 3.0 }, *q);
        if app.ui.over(&b) {
            app.ui.c.round_border(b.inset(-1), 4.0, t.text);
            if app.ui.right_pressed {
                app.secondary = *q;
            }
        }
        if app.ui.clicked(&b) {
            new = *q;
        }
    }
    if new != c {
        app.primary = new;
        if app.text.is_some() {
            app.draw_text();
        }
        app.ui.again = true;
    }
}

fn layers(app: &mut App, r: Rect) {
    app.ui.card(r);
    let t = app.ui.t;
    app.ui.bold("Layers", r.x + 14, r.y + 24, BODY, t.text);
    let n = app.docs[app.at].layers.len();
    let active = app.docs[app.at].active;
    let mut cmd = Cmd::None;
    let b = |k: i32| Rect::new(r.right() - 8 - 28 * k, r.y + 6, 27, 27);
    if app.ui.icon_button(b(6), "add", false, true, "Add layer") {
        cmd = Cmd::AddLayer;
    }
    if app.ui.icon_button(b(5), "duplicate", false, true, "Duplicate layer") {
        cmd = Cmd::CopyLayer;
    }
    if app.ui.icon_button(b(4), "merge", false, active > 0, "Merge down") {
        cmd = Cmd::Merge;
    }
    if app.ui.icon_button(b(3), "up", false, active + 1 < n, "Move up") {
        cmd = Cmd::LayerUp;
    }
    if app.ui.icon_button(b(2), "down", false, active > 0, "Move down") {
        cmd = Cmd::LayerDown;
    }
    if app.ui.icon_button(b(1), "delete", false, n > 1, "Delete layer") {
        cmd = Cmd::DeleteLayer;
    }

    let list = Rect::new(r.x + 6, r.y + 38, r.w - 12, r.h - 38 - 76);
    let rows = (list.h / 46).max(1) as usize;
    // Scrolls just enough to show the active layer.
    let from_top = n - 1 - active;
    let skip = if from_top >= rows { from_top + 1 - rows } else { 0 };
    app.ui.c.set_clip(list);
    let mut chosen = None;
    let mut eye = None;
    for i in skip..n {
        let k = n - 1 - i;
        let b = Rect::new(list.x, list.y + (i - skip) as i32 * 46, list.w, 44);
        if b.y > list.bottom() {
            break;
        }
        if k == active {
            app.ui.c.round(b, 5.0, with_alpha(t.fill, 48));
            app.ui.c.round(Rect::new(b.x, b.y + 12, 3, 20), 1.5, t.fill);
        } else if app.ui.over(&b) {
            app.ui.c.round(b, 5.0, t.hover);
        }
        let d = &app.docs[app.at];
        let l = &d.layers[k];
        let s = (44.0 / d.w as f32).min(32.0 / d.h as f32);
        let (tw, th) = (((d.w as f32 * s) as i32).max(1), ((d.h as f32 * s) as i32).max(1));
        let (tx, ty) = (b.x + 10 + (44 - tw) / 2, b.y + (44 - th) / 2);
        let at = app.ui.c.pixels(Rect::new(tx, ty, tw, th));
        let seen = at.intersect(&app.ui.c.clip_pixels());
        let s = s * app.ui.c.scale;
        let cell = (4.0 * app.ui.c.scale) as i32;
        for py in seen.y..seen.bottom() {
            for px in seen.x..seen.right() {
                let (x, y) = (px - at.x, py - at.y);
                let (sx, sy) = (((x as f32 + 0.5) / s) as i32, ((y as f32 + 0.5) / s) as i32);
                let q = l.px[(sy.min(d.h - 1) * d.w + sx.min(d.w - 1)) as usize];
                let check = if (x / cell + y / cell) & 1 == 0 { 0xffffffff } else { 0xffd4d4d4 };
                app.ui.c.px[(py * app.ui.c.w + px) as usize] = over_opaque(check, q, 255);
            }
        }
        let (name, visible) = (raw(&l.name), l.visible);
        let detail = if l.blend == 0 && l.opacity == 255 { String::new() } else { raw(&format!("{}, {}%", tr(BLENDS[l.blend]), (l.opacity * 100 + 127) / 255)) };
        app.ui.c.round_border(Rect::new(tx - 1, ty - 1, tw + 2, th + 2), 2.0, t.line);
        let color = if visible { t.text } else { t.faint };
        if detail.is_empty() {
            app.ui.label(&name, Rect::new(b.x + 64, b.y, b.w - 100, 44), BODY, color);
        } else {
            app.ui.label(&name, Rect::new(b.x + 64, b.y + 2, b.w - 100, 24), BODY, color);
            app.ui.label(&detail, Rect::new(b.x + 64, b.y + 20, b.w - 100, 20), 11.0, t.faint);
        }
        let e = Rect::new(b.right() - 34, b.y + 7, 30, 30);
        if app.ui.icon_button(e, if visible { "eye" } else { "eye-off" }, false, true, "Show or hide") {
            eye = Some(k);
        } else if app.ui.clicked(&b) {
            chosen = Some(k);
        }
    }
    app.ui.c.unclip();

    let y = r.bottom() - 72;
    app.ui.c.fill_rect(Rect::new(r.x + 1, y - 2, r.w - 2, 1), t.line);
    let (opacity, blend) = (app.docs[app.at].layers[active].opacity, app.docs[app.at].layers[active].blend);
    app.ui.label("Opacity", Rect::new(r.x + 14, y + 2, 60, 30), 12.0, t.dim);
    let v = app.ui.slider("layer-opacity", Rect::new(r.x + 68, y + 3, r.w - 122, 28), opacity as f32, 0.0, 255.0).round() as u32;
    app.ui.label(&format!("{}%", (v * 100 + 127) / 255), Rect::new(r.right() - 48, y + 2, 44, 30), 12.0, t.text);
    if v != opacity {
        app.finish_text();
        let d = app.doc();
        // A whole drag of the slider is one step to undo.
        let same = match d.undo.last() {
            Some(e) => e.name == "Layer opacity",
            None => false,
        };
        if !same || !d.redo.is_empty() {
            d.save_state("Layer opacity");
        }
        d.layers[active].opacity = v;
        d.touch_all();
        app.ui.again = true;
    }
    app.ui.label("Blend", Rect::new(r.x + 14, y + 34, 60, 30), 12.0, t.dim);
    let b = Rect::new(r.x + 74, y + 34, r.w - 86, 30);
    if app.ui.dropdown(b, BLENDS[blend]) {
        let v = BLENDS.iter().enumerate().map(|(k, n)| choice(n, Cmd::Blend(k))).collect();
        app.popup(v, b.x, b.y - 30 * BLENDS.len() as i32 - 14, None);
    }
    if let Some(k) = eye {
        app.finish_text();
        let d = app.doc();
        d.save_state("Layer visibility");
        d.layers[k].visible = !d.layers[k].visible;
        d.touch_all();
        app.ui.again = true;
    } else if let Some(k) = chosen {
        app.finish_text();
        app.doc().active = k;
        app.ui.again = true;
    }
    if cmd != Cmd::None {
        app.run_command(cmd);
    }
}

fn history(app: &mut App, r: Rect) {
    app.ui.card(r);
    let t = app.ui.t;
    app.ui.bold("History", r.x + 14, r.y + 24, BODY, t.text);
    let d = &app.docs[app.at];
    let done = d.undo.len();
    let mut names: Vec<String> = vec![String::from("Open picture")];
    for e in &d.undo {
        names.push(e.name.clone());
    }
    for e in d.redo.iter().rev() {
        names.push(e.name.clone());
    }
    let list = Rect::new(r.x + 6, r.y + 36, r.w - 12, r.h - 42);
    let rows = (list.h / 28).max(1) as usize;
    let first = if names.len() <= rows { 0 } else { (done + 2).max(rows).min(names.len()) - rows };
    let mut go = None;
    for k in first..names.len().min(first + rows) {
        let b = Rect::new(list.x, list.y + (k - first) as i32 * 28, list.w, 26);
        if k == done {
            app.ui.c.round(b, 5.0, with_alpha(t.fill, 48));
            app.ui.c.round(Rect::new(b.x, b.y + 5, 3, 16), 1.5, t.fill);
        } else if app.ui.over(&b) {
            app.ui.c.round(b, 5.0, t.hover);
        }
        app.ui.label(&names[k], Rect::new(b.x + 10, b.y, b.w - 14, 26), BODY, if k > done { t.faint } else { t.text });
        if app.ui.clicked(&b) {
            go = Some(k);
        }
    }
    if let Some(k) = go {
        app.finish_text();
        let d = app.doc();
        while d.undo.len() > k {
            d.step_back();
        }
        while d.undo.len() < k && !d.redo.is_empty() {
            d.step_forward();
        }
        app.ui.again = true;
    }
}

// Menus.

fn menu_height(items: &[Item]) -> i32 {
    let mut h = 10;
    for i in items {
        h += if i.name.is_empty() { 9 } else { 30 };
    }
    h
}

fn menu_width(app: &App, items: &[Item]) -> i32 {
    let mut w = 130;
    for i in items {
        let s = if i.short.is_empty() { 0 } else { app.ui.width(i.short, 12.0) + 28 };
        w = w.max(app.ui.width(&i.name, BODY) + s + if i.items.is_empty() { 34 } else { 54 });
    }
    w.min(420)
}

/// Draws a list, and returns the command that was chosen and the entry under the mouse.
fn menu_list(app: &mut App, items: &[Item], r: Rect, columns: i32, scroll: i32, open: Option<usize>) -> (Option<Cmd>, Option<usize>) {
    app.ui.floating(r);
    let t = app.ui.t;
    app.ui.c.set_clip(r.inset(4));
    let (mut x, mut y, w) = (r.x, r.y + 5 - scroll, r.w / columns);
    let mut out = (None, None);
    for (k, i) in items.iter().enumerate() {
        if columns > 1 && y + 30 > r.bottom() {
            x += w;
            y = r.y + 5;
        }
        if i.name.is_empty() {
            app.ui.c.fill_rect(Rect::new(x + 8, y + 4, w - 16, 1), t.line);
            y += 9;
            continue;
        }
        let b = Rect::new(x + 5, y, w - 10, 28);
        y += 30;
        if b.bottom() < r.y || b.y > r.bottom() {
            continue;
        }
        let over = app.ui.over(&b);
        if (over && i.enabled) || open == Some(k) {
            app.ui.c.round(b, 5.0, t.hover);
        }
        if over {
            out.1 = Some(k);
        }
        app.ui.label(&i.name, Rect::new(b.x + 10, b.y, b.w - 20, 28), BODY, if i.enabled { t.text } else { t.faint });
        if !i.short.is_empty() {
            let w = app.ui.width(i.short, 12.0);
            app.ui.label(i.short, Rect::new(b.right() - w - 10, b.y, w + 4, 28), 12.0, t.faint);
        }
        if !i.items.is_empty() {
            app.ui.icons.draw(&mut app.ui.c, "chevron-right", b.right() - 22, b.y + 6, 16, t.dim);
        }
        // A menu that opened on the press can be used by letting go over an entry.
        if app.ui.released && over && i.enabled && i.items.is_empty() {
            out.0 = Some(i.cmd.clone());
        }
    }
    app.ui.c.unclip();
    out
}

fn menus(app: &mut App) {
    let mut m = match app.menu.take() {
        Some(m) => m,
        None => return,
    };
    let (sw, sh) = (app.ui.c.bounds().w, app.ui.c.bounds().h);
    let h = menu_height(&m.items);
    let w = menu_width(app, &m.items);
    let y = m.y.max(8);
    let shown = h.min(sh - y - 8);
    let r = Rect::new(m.x.max(4).min(sw - w - 6), y, w, shown);
    let inside = r.contains(app.ui.x, app.ui.y);
    if inside && app.ui.wheel != 0 {
        m.scroll = (m.scroll - app.ui.wheel * 60).max(0).min(h - shown);
    }
    let (mut chosen, over) = menu_list(app, &m.items, r, 1, m.scroll, m.open);
    if let Some(k) = over {
        let next = if m.items[k].items.is_empty() { None } else { Some(k) };
        if m.open != next {
            m.open = next;
            m.sub_scroll = 0;
            app.ui.again = true;
        }
    }
    let mut in_sub = false;
    if let Some(k) = m.open {
        let items = std::mem::take(&mut m.items[k].items);
        let (mut w, mut h) = (menu_width(app, &items), menu_height(&items));
        // A long one gets columns, if they fit. If not, it scrolls.
        let mut columns = 1;
        while h / columns + 30 > sh - 16 {
            columns += 1;
        }
        if columns > 1 && w * columns + r.w < sw {
            (w, h) = (w * columns, h / columns + 30);
        } else {
            columns = 1;
        }
        let mut at = r.y - m.scroll;
        for i in &m.items[..k] {
            at += if i.name.is_empty() { 9 } else { 30 };
        }
        let shown = h.min(sh - 16);
        let y = at.min(sh - 8 - shown).max(8);
        let x = if r.right() + w + 4 < sw { r.right() - 2 } else { r.x - w + 2 };
        let s = Rect::new(x, y, w, shown);
        in_sub = s.contains(app.ui.x, app.ui.y);
        if in_sub && app.ui.wheel != 0 {
            m.sub_scroll = (m.sub_scroll - app.ui.wheel * 60).max(0).min(h - shown);
        }
        let got = menu_list(app, &items, s, columns, m.sub_scroll, None);
        if got.0.is_some() {
            chosen = got.0;
        }
        m.items[k].items = items;
    }
    if let Some(c) = chosen {
        app.run_command(c);
        app.ui.again = true;
        return;
    }
    // The bar may have opened another menu, and a click outside closes this one.
    if app.menu.is_some() {
        return;
    }
    if (app.ui.pressed || app.ui.right_pressed) && !inside && !in_sub && !fresh(app, &m) {
        app.ui.again = true;
        app.ui.down = false;
        app.ui.pressed = false;
        return;
    }
    app.menu = Some(m);
}

/// Whether this press is the one that opened the menu.
fn fresh(app: &App, m: &Menu) -> bool {
    m.bar.is_some() && app.ui.y < 44 && app.ui.again
}

// Dialogs.

fn window(app: &mut App, w: i32, h: i32, title: &str) -> Rect {
    let (sw, sh) = (app.ui.c.bounds().w, app.ui.c.bounds().h);
    let r = Rect::new((sw - w) / 2, ((sh - h) / 2).max(8), w, h.min(sh - 16));
    app.ui.floating(r);
    let c = app.ui.t.text;
    app.ui.bold(title, r.x + 24, r.y + 40, 18.0, c);
    r
}

/// The buttons at the foot of a dialog. Returns 1 for the main one and 2 for the other.
/// Enter and Esc work too, unless a field has the keyboard.
fn buttons(app: &mut App, r: Rect, main: &str, other: &str) -> i32 {
    let t = app.ui.t;
    app.ui.c.fill_rect(Rect::new(r.x + 1, r.bottom() - 66, r.w - 2, 1), t.line);
    let w = (r.w - 24 * 2 - 8) / 2;
    let y = r.bottom() - 50;
    let mut out = 0;
    if app.ui.button(Rect::new(if other.is_empty() { r.x + 32 + w } else { r.x + 24 }, y, w, 34), main, true) {
        out = 1;
    }
    if !other.is_empty() && app.ui.button(Rect::new(r.x + 32 + w, y, w, 34), other, false) {
        out = 2;
    }
    if app.ui.focus.is_empty() {
        for k in &app.ui.keys {
            if k.sym == crate::window::ENTER {
                out = 1;
            }
            if k.sym == crate::window::ESCAPE {
                out = if other.is_empty() { 1 } else { 2 };
            }
        }
    }
    out
}

/// Text over several lines, broken at spaces. Returns where it ends.
fn paragraph(app: &mut App, s: &str, x: i32, y: i32, w: i32, color: u32) -> i32 {
    let mut y = y;
    for part in tr(s).split('\n') {
        let mut line = String::new();
        for word in part.split(' ') {
            let longer = if line.is_empty() { String::from(word) } else { format!("{} {}", line, word) };
            if app.ui.width(&raw(&longer), BODY) > w && !line.is_empty() {
                app.ui.text(&raw(&line), x, y, BODY, color);
                y += 20;
                line = String::from(word);
            } else {
                line = longer;
            }
        }
        app.ui.text(&raw(&line), x, y, BODY, color);
        y += 20;
    }
    y
}

fn dialog(app: &mut App) {
    let o = std::mem::replace(&mut app.overlay, Overlay::None);
    let before = app.docs.len();
    let keep = match o {
        Overlay::Effect(p) => effect_dialog(app, p),
        Overlay::New(s, fill) => new_dialog(app, s, fill),
        Overlay::Resize(s) => size_dialog(app, s, true),
        Overlay::CanvasSize(s) => size_dialog(app, s, false),
        Overlay::Files(f) => files_dialog(app, f),
        Overlay::About => {
            let r = window(app, 460, 330, "");
            let t = app.ui.t;
            crate::logo::draw(&mut app.ui.c, (r.x + 170) as f32, (r.y + 26) as f32, 120.0, t.accent, t.dark);
            app.ui.center(concat!("Paint-Craft ", env!("CARGO_PKG_VERSION")), Rect::new(r.x, r.y + 152, r.w, 40), 20.0, t.text);
            app.ui.center("A layered image editor, written in Rust.", Rect::new(r.x, r.y + 192, r.w, 24), BODY, t.dim);
            app.ui.center("Not affiliated with paint.net or Microsoft.", Rect::new(r.x, r.y + 216, r.w, 24), 12.0, t.faint);
            if buttons(app, r, "Close", "") == 0 { Some(Overlay::About) } else { None }
        }
        Overlay::Message(title, text) => {
            let lines = text.lines().count() as i32 + app.ui.width(&text, BODY) / 420;
            let r = window(app, 500, 160 + lines * 20, &title);
            let c = app.ui.t.dim;
            paragraph(app, &text, r.x + 24, r.y + 74, 452, c);
            if buttons(app, r, "OK", "") == 0 { Some(Overlay::Message(title, text)) } else { None }
        }
        Overlay::Unsaved(ending) => {
            let r = window(app, 460, 190, "Save your work?");
            let t = app.ui.t;
            let name = app.docs[app.at].name.clone();
            app.ui.label(&fill("{} has changes that aren't saved.", &[&name]), Rect::new(r.x + 24, r.y + 58, r.w - 48, 30), BODY, t.dim);
            app.ui.c.fill_rect(Rect::new(r.x + 1, r.bottom() - 66, r.w - 2, 1), t.line);
            let w = (r.w - 48 - 16) / 3;
            let y = r.bottom() - 50;
            let mut keep = Some(Overlay::Unsaved(ending));
            if app.ui.button(Rect::new(r.x + 24, y, w, 34), "Save", true) {
                keep = None;
                app.run_command(Cmd::Save);
            } else if app.ui.button(Rect::new(r.x + 32 + w, y, w, 34), "Don't save", false) {
                keep = None;
                app.discard(ending);
            } else if app.ui.button(Rect::new(r.x + 40 + w * 2, y, w, 34), "Cancel", false) || app.ui.keys.iter().any(|k| k.sym == crate::window::ESCAPE) {
                keep = None;
            }
            keep
        }
        Overlay::Rename(name) => {
            let r = window(app, 400, 190, "Rename layer");
            let mut name = name;
            let got = app.ui.field("rename", Rect::new(r.x + 24, r.y + 64, r.w - 48, 32), &name);
            if let Some(n) = got {
                name = n;
            }
            match buttons(app, r, "OK", "Cancel") {
                0 => Some(Overlay::Rename(name)),
                1 => {
                    let d = app.doc();
                    d.save_state("Rename layer");
                    let a = d.active;
                    d.layers[a].name = name;
                    None
                }
                _ => None,
            }
        }
        Overlay::Options(path, o, error) => options_dialog(app, path, o, error),
        Overlay::Tone(first, mut t) => {
            let r = window(app, 440, 270, "HDR tone mapping");
            let old = t;
            t.exposure = app.ui.number("exposure", Rect::new(r.x + 24, r.y + 60, r.w - 48, 48), "Exposure", t.exposure * 10.0, -100.0, 100.0) / 10.0;
            t.highlights = app.ui.number("highlights", Rect::new(r.x + 24, r.y + 116, r.w - 48, 48), "Highlight detail", t.highlights, 0.0, 100.0);
            let b = buttons(app, r, "OK", "Cancel");
            if t != old && b != 2 {
                app.doc().retone(t);
                app.ui.again = true;
            }
            match b {
                0 => Some(Overlay::Tone(first, t)),
                1 if t != first => None,
                _ => {
                    // Nothing changed, so there is nothing to undo.
                    app.doc().step_back();
                    app.doc().redo.clear();
                    None
                }
            }
        }
        Overlay::None => None,
    };
    match keep {
        Some(k) => app.overlay = k,
        None => app.ui.again = true,
    }
    if app.docs.len() != before {
        app.ui.again = true;
    }
}

fn effect_dialog(app: &mut App, mut p: Preview) -> Option<Overlay> {
    let n = p.values.len() as i32;
    let rows = ((app.ui.c.bounds().h - 260) / 52).max(4);
    let cols = (n + rows - 1) / rows;
    let w = 320 * cols + 20;
    let h = 64 + n.min(rows) * 52 + 74 + if p.error.is_empty() { 0 } else { 60 };
    let v = app.view;
    let r = Rect::new((v.right() - w - 14).max(8), v.y + 14, w, h);
    app.ui.floating(r);
    let t = app.ui.t;
    app.ui.icons.draw(&mut app.ui.c, if p.built_in { "wand" } else { "plugin" }, r.x + 18, r.y + 18, 20, t.fill);
    let title = app.ui.fit(&p.name, w - 70, 16.0);
    app.ui.bold(&title, r.x + 48, r.y + 34, 16.0, t.text);
    for k in 0..n {
        let b = Rect::new(r.x + 20 + (k / rows) * 320, r.y + 54 + (k % rows) * 52, 300 - 4, 48);
        let (name, min, max, toggle, choices) = param_kind(app, &p, k as usize);
        let old = p.values[k as usize];
        let new = if toggle {
            if app.ui.toggle(b.x, b.y + 12, &name, old != 0.0) { 1.0 } else { 0.0 }
        } else if !choices.is_empty() {
            app.ui.label(&name, Rect::new(b.x, b.y, b.w, 20), 12.0, t.dim);
            let at = (old.max(0.0) as usize).min(choices.len() - 1);
            let d = Rect::new(b.x, b.y + 19, b.w, 28);
            if app.ui.dropdown(d, &choices[at]) {
                let v = choices.iter().enumerate().map(|(q, c)| choice(c, Cmd::Param(k as usize, q))).collect();
                app.popup(v, d.x, d.bottom() + 3, None);
            }
            old
        } else {
            app.ui.number(&format!("fx{}", k), b, &name, old, min, max)
        };
        if new != old {
            p.values[k as usize] = new;
            p.stale = true;
        }
    }
    if !p.error.is_empty() {
        let e = p.error.clone();
        paragraph(app, &e, r.x + 20, r.bottom() - 118, r.w - 40, if t.dark { 0xffff99a4 } else { 0xffc42b1c });
    }
    let b = buttons(app, r, "Apply", "Cancel");
    if p.stale && b != 2 {
        app.preview(&mut p);
        app.ui.again = true;
    }
    match b {
        1 if p.error.is_empty() => {
            app.accept(&p);
            None
        }
        2 => {
            app.cancel(&p);
            None
        }
        _ => Some(Overlay::Effect(p)),
    }
}

/// Asks how to write a file whose kind leaves a choice.
fn options_dialog(app: &mut App, path: String, mut o: formats::Options, error: String) -> Option<Overlay> {
    let ext = crate::plugins::extension(&path);
    let (layers, range) = (app.docs[app.at].layers.len(), app.docs[app.at].hdr.is_some());
    let r = window(app, 440, if error.is_empty() { 290 } else { 340 }, "Save options");
    let t = app.ui.t;
    let file = raw(path.rsplit('/').next().unwrap_or(&path));
    app.ui.label(&file, Rect::new(r.x + 24, r.y + 52, r.w - 48, 22), BODY, t.dim);
    let mut y = r.y + 84;
    if formats::has_quality(&ext) {
        o.quality = app.ui.number("quality", Rect::new(r.x + 24, y, r.w - 48, 48), "Quality", o.quality, 1.0, 100.0);
        y += 58;
    }
    if formats::animates(&ext) && layers > 1 {
        o.frames = app.ui.toggle(r.x + 24, y, "Make an animation, with a layer for each frame", o.frames);
        y += 34;
        if o.frames {
            o.delay = app.ui.number("delay", Rect::new(r.x + 24, y, r.w - 48, 48), "Milliseconds a frame", o.delay, 10.0, 2000.0);
            y += 58;
        }
    }
    if range && matches!(ext.as_str(), "png" | "apng" | "jxl") && !(o.frames && layers > 1) {
        o.range = app.ui.toggle(r.x + 24, y, "Keep the full range of light (HDR)", o.range);
        y += 34;
    }
    if ext == "dds" {
        o.packed = app.ui.toggle(r.x + 24, y, "Compress (smaller, but not exact)", o.packed);
    }
    if !error.is_empty() {
        paragraph(app, &error, r.x + 24, r.bottom() - 104, r.w - 48, if t.dark { 0xffff99a4 } else { 0xffc42b1c });
    }
    match buttons(app, r, "Save", "Cancel") {
        1 => match app.write(&path, &o) {
            Ok(()) => {
                // Ctrl+S then saves the same way with no question.
                app.options = o;
                if !app.asked.contains(&path) {
                    app.asked.push(path);
                }
                None
            }
            Err(e) => Some(Overlay::Options(path, o, e)),
        },
        2 => None,
        _ => Some(Overlay::Options(path, o, error)),
    }
}

fn size_fields(app: &mut App, r: Rect, s: &mut Size) {
    let t = app.ui.t;
    let w = (r.w - 60) / 2;
    app.ui.label("Width", Rect::new(r.x + 24, r.y + 60, w, 20), 12.0, t.dim);
    app.ui.label("Height", Rect::new(r.x + 36 + w, r.y + 60, w, 20), 12.0, t.dim);
    let read = |v: Option<String>| -> Option<i32> { v?.trim().parse::<i32>().ok().map(|n| n.max(1).min(30000)) };
    let a = app.ui.field("w", Rect::new(r.x + 24, r.y + 82, w, 32), &format!("{}", s.w));
    if let Some(n) = read(a) {
        s.w = n;
        if s.locked {
            s.h = ((n as f32 / s.ratio).round() as i32).max(1);
        }
    }
    let b = app.ui.field("h", Rect::new(r.x + 36 + w, r.y + 82, w, 32), &format!("{}", s.h));
    if let Some(n) = read(b) {
        s.h = n;
        if s.locked {
            s.w = ((n as f32 * s.ratio).round() as i32).max(1).min(30000);
        }
    }
}

fn size_label(app: &mut App, r: Rect, y: i32, s: &Size) -> bool {
    let ok = crate::image::size_ok(s.w as u32, s.h as u32);
    let c = app.ui.t.faint;
    let text = if ok { fill("{} MB a layer", &[&format!("{:.1}", s.w as f64 * s.h as f64 * 4.0 / 1048576.0)]) } else { String::from("That's too large.") };
    app.ui.label(&text, Rect::new(r.x + 24, y, r.w - 48, 20), 12.0, c);
    ok
}

fn new_dialog(app: &mut App, mut s: Size, mut fill: usize) -> Option<Overlay> {
    let r = window(app, 440, 330, "New picture");
    size_fields(app, r, &mut s);
    let c = app.ui.t.dim;
    app.ui.label("Background", Rect::new(r.x + 24, r.y + 128, 200, 20), 12.0, c);
    fill = app.ui.segments(r.x + 24, r.y + 150, &["White", "Transparent", "Secondary color"], fill);
    let sizes = [("1280 \u{d7} 720", 1280, 720), ("1920 \u{d7} 1080", 1920, 1080), ("1024 \u{d7} 1024", 1024, 1024)];
    for (k, (n, w, h)) in sizes.iter().enumerate() {
        if app.ui.button(Rect::new(r.x + 24 + k as i32 * 132, r.y + 194, 126, 28), n, false) {
            s.w = *w;
            s.h = *h;
            app.ui.again = true;
        }
    }
    let ok = size_label(app, r, r.y + 232, &s);
    match buttons(app, r, "Create", "Cancel") {
        1 if ok => {
            let color = match fill {
                0 => 0xffffffff,
                1 => 0,
                _ => app.secondary,
            };
            app.count += 1;
            let name = format!("Untitled {}", app.count);
            app.docs.push(crate::doc::Doc::blank(&name, s.w, s.h, color));
            app.at = app.docs.len() - 1;
            None
        }
        2 => None,
        _ => Some(Overlay::New(s, fill)),
    }
}

fn size_dialog(app: &mut App, mut s: Size, scale: bool) -> Option<Overlay> {
    let r = window(app, 440, 290, if scale { "Resize picture" } else { "Canvas size" });
    size_fields(app, r, &mut s);
    if scale {
        s.locked = app.ui.toggle(r.x + 24, r.y + 126, "Keep proportions", s.locked);
        s.smooth = app.ui.toggle(r.x + 24, r.y + 156, "Smooth (off for pixel art)", s.smooth);
    } else {
        let c = app.ui.t.dim;
        app.ui.label("The picture stays centered. New space gets the secondary color.", Rect::new(r.x + 24, r.y + 128, r.w - 48, 24), 12.0, c);
    }
    let ok = size_label(app, r, r.y + 194, &s);
    match buttons(app, r, "OK", "Cancel") {
        1 if ok => {
            let back = app.secondary;
            let d = app.doc();
            if scale {
                d.resize(s.w, s.h, s.smooth);
            } else {
                d.canvas_size(s.w, s.h, back);
            }
            None
        }
        2 => None,
        _ => Some(if scale { Overlay::Resize(s) } else { Overlay::CanvasSize(s) }),
    }
}

fn files_dialog(app: &mut App, mut f: Files) -> Option<Overlay> {
    let r = window(app, 680, 560, if f.saving { "Save as" } else { "Open" });
    let t = app.ui.t;
    let x = r.x + 24;
    let w = r.w - 48;
    let mut go: Option<String> = None;
    let up = match f.dir.trim_end_matches('/').rsplit_once('/') {
        Some((a, _)) => String::from(if a.is_empty() { "/" } else { a }),
        None => String::from("/"),
    };
    if app.ui.icon_button(Rect::new(x, r.y + 60, 32, 32), "up", false, f.dir != "/", "Up a folder") {
        go = Some(up);
    }
    let dir = f.dir.clone();
    if let Some(s) = app.ui.field("dir", Rect::new(x + 38, r.y + 60, w - 38, 32), &dir) {
        if s != dir {
            go = Some(s);
        }
    }
    let list = Rect::new(x, r.y + 102, w, r.h - 102 - 66 - 54);
    app.ui.c.round(list, 6.0, t.panel);
    app.ui.c.round_border(list, 6.0, t.line);
    let total = f.list.len() as i32 * 32 + 8;
    if list.contains(app.ui.x, app.ui.y) && app.ui.wheel != 0 {
        f.scroll = (f.scroll - app.ui.wheel * 64).min(total - list.h).max(0);
    }
    app.ui.c.set_clip(list.inset(3));
    let mut open = false;
    for (k, (name, is_dir)) in f.list.iter().enumerate() {
        let b = Rect::new(list.x + 5, list.y + 4 + k as i32 * 32 - f.scroll, list.w - 10, 30);
        if b.bottom() < list.y || b.y > list.bottom() {
            continue;
        }
        if app.ui.over(&b) {
            app.ui.c.round(b, 5.0, t.hover);
        } else if *name == f.name {
            app.ui.c.round(b, 5.0, with_alpha(t.fill, 48));
        }
        app.ui.icons.draw(&mut app.ui.c, if *is_dir { "folder" } else { "picture" }, b.x + 8, b.y + 5, 20, if *is_dir { t.fill } else { t.dim });
        app.ui.label(&raw(name), Rect::new(b.x + 38, b.y, b.w - 44, 30), BODY, t.text);
        if app.ui.clicked(&b) {
            if *is_dir {
                go = Some(format!("{}/{}", f.dir.trim_end_matches('/'), name));
            } else {
                open = !f.saving;
                f.name = name.clone();
                app.ui.again = true;
            }
        }
    }
    app.ui.c.unclip();
    if total > list.h {
        let h = (list.h * list.h / total).max(24);
        let y = list.y + f.scroll * (list.h - h) / (total - list.h).max(1);
        app.ui.c.round(Rect::new(list.right() - 6, y + 2, 3, h - 4), 1.5, t.faint);
    }
    if !f.error.is_empty() || f.list.is_empty() {
        let s = if f.error.is_empty() { String::from("There are no folders or pictures here.") } else { f.error.clone() };
        app.ui.label(&s, Rect::new(list.x + 16, list.bottom() - 40, list.w - 32, 30), BODY, if f.error.is_empty() { t.faint } else if t.dark { 0xffff99a4 } else { 0xffc42b1c });
    }
    let y = r.bottom() - 66 - 42;
    app.ui.label("Name", Rect::new(x, y, 50, 32), BODY, t.dim);
    let name = f.name.clone();
    if let Some(s) = app.ui.field("file", Rect::new(x + 52, y, w - 52, 32), &name) {
        if s != f.name {
            f.replace = String::new();
            f.error = String::new();
        }
        f.name = s;
    }
    if let Some(d) = go {
        f.dir = d;
        f.read();
        app.ui.again = true;
        return Some(Overlay::Files(f));
    }
    let b = buttons(app, r, if !f.replace.is_empty() { "Replace" } else if f.saving { "Save" } else { "Open" }, "Cancel");
    if b == 2 {
        return None;
    }
    if (b == 1 || open) && !f.name.is_empty() {
        let path = if crate::system::absolute(&f.name) { f.name.clone() } else { format!("{}/{}", f.dir.trim_end_matches('/'), f.name) };
        // Saving over the picture's own file is what Save does anyway. Another file is asked about first.
        if f.saving && path != f.replace && path != app.docs[app.at].path && std::fs::metadata(path.as_str()).is_ok() {
            f.error = fill("{} exists already.", &[&f.name]);
            f.replace = path;
            app.ui.again = true;
            return Some(Overlay::Files(f));
        }
        let done = if f.saving { app.save(&path) } else { app.open(&path) };
        match done {
            Ok(()) => {
                app.files_dir = f.dir.clone();
                return None;
            }
            Err(e) => {
                f.error = e;
                f.replace = String::new();
            }
        }
    }
    Some(Overlay::Files(f))
}
