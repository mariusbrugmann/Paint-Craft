//! `--self-test`: checks the codecs, painting, history, effects and plugins without a window.

use std::path::{Path, PathBuf};
use crate::doc::{blend, Doc, Layer, BLENDS};
use crate::effects::{self, Input, EFFECTS};
use crate::image::{self, Image};
use crate::brush::{Brush, Ink, Stroke, NIBS, PLAIN, PRESETS};
use crate::paint;
use crate::raster::{alpha, argb, blue, green, red, Rect};
use crate::shapes::{Shape, CUT, INSIDE, KINDS, OUTSIDE, ROUNDED};
use crate::{deflate, factory, jpeg, ora, resources};
use std::rc::Rc;

struct Tests {
    done: usize,
    failed: Vec<String>,
}

impl Tests {
    fn check(&mut self, ok: bool, what: &str) {
        self.done += 1;
        if !ok {
            println!("  FAILED: {}", what);
            self.failed.push(String::from(what));
        }
    }
}

/// A picture with smooth parts, hard edges and every alpha.
fn picture(w: i32, h: i32) -> Image {
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let box_ = (x / 9 + y / 7) % 5 == 0;
            let a = if y < h / 2 { 255 } else { (x * 255 / w) as u32 };
            px.push(if box_ { argb(a, 250, 20, 60) } else { argb(a, (x * 255 / w) as u32, (y * 255 / h) as u32, ((x + y) & 255) as u32) });
        }
    }
    Image { w, h, px }
}

/// The mean difference per channel, with alpha set aside.
fn distance(a: &[u32], b: &[u32]) -> f32 {
    let mut s = 0u64;
    for (p, q) in a.iter().zip(b.iter()) {
        s += (red(*p).abs_diff(red(*q)) + green(*p).abs_diff(green(*q)) + blue(*p).abs_diff(blue(*q))) as u64;
    }
    s as f32 / (a.len() as f32 * 3.0)
}

fn codecs(t: &mut Tests) {
    let mut noise = Vec::new();
    let mut s = 1u32;
    for k in 0..200_000u32 {
        s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
        noise.push(if k % 7000 < 3500 { (s >> 16) as u8 } else { (k / 100) as u8 });
    }
    for n in [0usize, 1, 2, 3, 258, 259, 65_535, 65_536, 200_000] {
        let out = deflate::inflate(&deflate::deflate(&noise[..n]), n + 1);
        t.check(out.as_deref() == Some(&noise[..n]), &format!("deflate of {} bytes", n));
    }
    t.check(deflate::inflate(&deflate::deflate(&noise), 1000).is_none(), "inflate stops at its limit");
    t.check(deflate::adler(b"Wikipedia") == 0x11E6_0398, "Adler-32");
    t.check(deflate::Crc::new().of(b"123456789") == 0xCBF4_3926, "CRC-32");

    for (w, h) in [(1, 1), (3, 5), (16, 16), (131, 77)] {
        let i = picture(w, h);
        let same = |r: Result<Image, String>| match r {
            Ok(o) => o.w == w && o.h == h && o.px == i.px,
            Err(_) => false,
        };
        t.check(same(image::decode(&image::encode_png(w, h, &i.px))), &format!("PNG {}x{}", w, h));
        let solid: Vec<u32> = i.px.iter().map(|p| p | 0xff00_0000).collect();
        let b = image::decode(&image::encode_bmp(w, h, &solid));
        t.check(matches!(b, Ok(o) if o.w == w && o.h == h && o.px == solid), &format!("BMP {}x{}", w, h));
        let smooth: Vec<u32> = (0..w * h).map(|k| argb(255, (k % w * 255 / w) as u32, (k / w * 255 / h) as u32, 90)).collect();
        match image::decode(&jpeg::encode(w, h, &smooth, 95)) {
            Ok(o) => t.check(o.w == w && o.h == h && distance(&o.px, &smooth) < 4.0, &format!("JPEG {}x{}", w, h)),
            Err(e) => t.check(false, &format!("JPEG {}x{}: {}", w, h, e)),
        }
    }

    // A damaged file must give an error or a wrong picture, but never stop the program.
    let i = picture(40, 30);
    let mut files = vec![image::encode_png(40, 30, &i.px), image::encode_bmp(40, 30, &i.px), jpeg::encode(40, 30, &i.px, 80)];
    files.push(ora::encode(&Doc::new("a", 40, 30, vec![Layer { name: String::from("L"), px: Rc::new(i.px), visible: true, opacity: 255, blend: 0 }])));
    for f in &files {
        for k in 0..f.len().min(1500) {
            let mut bad = f.clone();
            bad[k] ^= 1 << (k % 8);
            let _ = image::decode(&bad);
            let _ = ora::decode(&bad, "bad");
            if k % 8 == 0 {
                let _ = image::decode(&f[..k]);
                let _ = ora::decode(&f[..k], "short");
            }
        }
    }
    t.check(true, "damaged files");
}

fn documents(t: &mut Tests) {
    t.check(blend(0, 0xff000000, 0x80ffffff, 255) == 0xff808080, "Normal blend");
    t.check(blend(1, 0xffffffff, 0xff336699, 255) == 0xff336699, "Multiply by white");
    t.check(blend(8, 0xff112233, 0xff112233, 255) == 0xff000000, "Difference of the same");
    t.check(blend(12, 0xff000000, 0xff336699, 255) == 0xff336699, "Screen over black");
    t.check(blend(13, 0xffff00ff, 0xff0f0f0f, 255) == 0xfff00ff0, "Xor");
    for (m, name) in BLENDS.iter().enumerate() {
        t.check(blend(m, 0xff123456, 0x00ffffff, 255) == 0xff123456, &format!("{} with a clear pixel", name));
        t.check(blend(m, 0x00000000, 0xff123456, 255) == 0xff123456, &format!("{} over nothing", name));
    }

    let i = picture(120, 80);
    let mut d = Doc::new("test", 120, 80, vec![Layer { name: String::from("Background"), px: Rc::new(i.px.clone()), visible: true, opacity: 255, blend: 0 }]);
    d.add_layer("Second <&\" layer", None);
    d.layers[1].blend = 5;
    d.layers[1].opacity = 100;
    d.save_state("Layer settings");
    let before = d.layers[1].px.clone();
    let mut s = Stroke::new(&d, Brush { size: 14.0, ..PLAIN }, Ink::Color(0xffff8800), None, 10.0, 10.0);
    s.to(&mut d, 10.0, 10.0);
    s.to(&mut d, 100.0, 60.0);
    d.save_pixels("Brush", &before, s.area);
    let painted = d.layers[1].px.clone();
    t.check(painted[(35 * 120 + 55) as usize] == 0xffff8800, "a stroke covers its middle");
    t.check(painted[(70 * 120 + 5) as usize] == 0, "a stroke leaves the rest");
    d.step_back();
    t.check(d.layers[1].px == before, "undo of a stroke");
    d.step_forward();
    t.check(d.layers[1].px == painted, "redo of a stroke");
    d.refresh();
    let shown = d.composite.clone();

    match ora::decode(&ora::encode(&d), "back") {
        Ok(mut o) => {
            o.refresh();
            t.check(o.layers.len() == 2 && o.layers[1].name == d.layers[1].name && o.layers[1].blend == 5, "OpenRaster layers");
            t.check(o.layers.len() == 2 && o.layers[0].px == d.layers[0].px && o.layers[1].px == painted, "OpenRaster pixels");
            t.check(o.composite.len() == shown.len() && distance(&o.composite, &shown) < 1.0, "OpenRaster looks the same");
        }
        Err(e) => t.check(false, &format!("OpenRaster: {}", e)),
    }

    let first = d.layers[0].px.clone();
    for clockwise in [true, false] {
        d.rotate(clockwise);
    }
    t.check(d.w == 120 && d.layers[0].px == first, "rotate there and back");
    d.flip(true);
    t.check(d.layers[0].px != first, "flip");
    d.flip(true);
    t.check(d.layers[0].px == first, "flip there and back");
    d.resize(60, 40, true);
    t.check(d.w == 60 && d.h == 40 && d.layers.iter().all(|l| l.px.len() == 2400), "resize");
    d.step_back();
    t.check(d.w == 120 && d.layers[0].px == first, "undo of a resize");
    let mut mask = vec![0u8; 120 * 80];
    for y in 10..30 {
        for x in 20..50 {
            mask[y * 120 + x] = 255;
        }
    }
    d.select(Some(mask));
    t.check(d.selected_bounds() == Rect::new(20, 10, 30, 20), "bounds of a selection");
    let c = d.copy();
    t.check(c.w == 30 && c.h == 20, "copy of a selection");
    d.fill_selection("Fill", 0xff00ff00);
    t.check(d.layers[d.active].px[15 * 120 + 30] == 0xff00ff00 && d.layers[d.active].px[5 * 120 + 5] != 0xff00ff00, "fill keeps to the selection");
    d.crop();
    t.check(d.w == 30 && d.h == 20, "crop");
    let n = d.undo.len();
    for _ in 0..n {
        d.step_back();
    }
    t.check(d.w == 120 && d.layers.len() == 1 && *d.layers[0].px == i.px, "undo of everything");
    for _ in 0..n {
        d.step_forward();
    }
    t.check(d.w == 30 && d.layers.len() == 2, "redo of everything");
    d.merge_down();
    d.duplicate_layer();
    d.flatten();
    t.check(d.layers.len() == 1, "merge, duplicate and flatten");

    let mut px = vec![0xffffffffu32; 100];
    for k in 0..10 {
        px[k * 10 + 4] = 0xff000000;
    }
    let m = paint::similar(&px, 10, 10, 0, 0, 0, true);
    t.check(m.iter().filter(|c| **c > 0).count() == 40, "a joined fill stops at a line");
    let m = paint::similar(&px, 10, 10, 0, 0, 0, false);
    t.check(m.iter().filter(|c| **c > 0).count() == 90, "a global fill doesn't");
}

fn filters(t: &mut Tests) {
    for (w, h) in [(1, 1), (2, 9), (90, 60)] {
        let i = picture(w, h);
        for area in [Rect::new(0, 0, w, h), Rect::new(w / 3, h / 3, (w / 2).max(1), (h / 2).max(1))] {
            let input = Input { px: &i.px, w, h, area, primary: 0xff2060c0, secondary: 0xfff0e0a0 };
            for e in EFFECTS.iter() {
                for pick in 0..3 {
                    let v: Vec<f32> = e.params.iter().map(|p| [p.1, p.2, p.3][pick]).collect();
                    let out = effects::run(e.name, &v, &input);
                    let ok = out.len() == i.px.len();
                    t.check(ok, &format!("{} on {}x{}", e.name, w, h));
                }
            }
        }
    }
    let i = picture(90, 60);
    let input = Input { px: &i.px, w: 90, h: 60, area: Rect::new(0, 0, 90, 60), primary: 0xff000000, secondary: 0xffffffff };
    let twice = effects::run("Invert Colors", &[], &Input { px: &effects::run("Invert Colors", &[], &input), ..input_of(&input) });
    t.check(twice == i.px, "Invert Colors twice");
    let flat = vec![0xff406080u32; 5400];
    let f = Input { px: &flat, ..input_of(&input) };
    t.check(effects::run("Gaussian Blur", &[9.0], &f).iter().all(|p| distance(&[*p], &[0xff406080]) <= 1.0), "blur of one colour");
}

fn input_of<'a>(i: &Input<'a>) -> Input<'a> {
    Input { px: i.px, w: i.w, h: i.h, area: i.area, primary: i.primary, secondary: i.secondary }
}

fn formulas(t: &mut Tests) {
    let px = [argb(255, 10, 100, 200), argb(255, 20, 110, 210), argb(255, 30, 120, 220), argb(128, 40, 130, 230)];
    let input = Input { px: &px, w: 2, h: 2, area: Rect::new(0, 0, 2, 2), primary: 0, secondary: 0 };
    // Each formula, and what it gives in red for the first pixel.
    for (code, want) in [
        ("r", 10), ("255 - r", 245), ("r + g * 2", 210), ("(r + g) / 2", 55), ("g > b ? 1 : 2", 2), ("r == 10 && g != 5", 1), ("src(1, 0, 1)", 110),
        ("src(x + 1, y + 1, 2)", 230), ("ctl(0)", 77), ("val(0, 0, 255)", 77), ("min(r, g)", 10), ("max(r, g)", 100), ("dif(r, g)", 90),
        ("abs(-5)", 5), ("sqr(81)", 9), ("mix(200, 100, 1, 2)", 150), ("scl(5, 0, 10, 0, 100)", 50), ("put(42, 3), get(3) + 1", 43),
        ("c2m(3, 4)", 5), ("sin(256) / 4", 128), ("cos(0) / 4", 128), ("0x1F", 31), ("1 << 4 | 1", 17), ("b / 0", 0), ("-3 + 5", 2), ("!0", 1),
        ("add(200, 100, 255)", 255), ("sub(10, 50, 0)", 0), ("cnv(0,0,0,0,1,0,0,0,0,1)", 10), ("X + Y", 4), ("300", 255), ("i", 84),
    ] {
        match factory::load_text("t", &format!("R: {}\nG: g\nB: b\nA: a\n\nctl[0]: Test, 77\n", code)) {
            Ok(f) => {
                let v: Vec<f32> = f.params.iter().map(|p| p.value).collect();
                let got = red(f.run(&v, &input)[0]);
                t.check(got == want, &format!("the formula '{}' gives {} and not {}", code, got, want));
            }
            Err(e) => t.check(false, &format!("the formula '{}': {}", code, e)),
        }
    }
    for code in ["r +", "(r", "foo(1)", "src(1)", "r ? 1", "1 2"] {
        t.check(factory::load_text("t", &format!("R: {}\nG: g\nB: b\n", code)).is_err(), &format!("'{}' is refused", code));
    }
    t.check(factory::load_text("t", &format!("R: {}r\nG: g\nB: b\n", "(".repeat(100_000))).is_err(), "endless nesting is refused");
}

/// The folder of example plugins: in the repository, or beside the installed app.
fn examples() -> Option<PathBuf> {
    let installed = std::env::current_exe().ok().map(|p| p.with_file_name("example-plugins"));
    [Some(PathBuf::from("plugins/examples")), installed].into_iter().flatten().find(|p| p.is_dir())
}

fn example_plugins(t: &mut Tests, folder: &Path, i: &Image, input: &Input<'_>) {
    let text = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
    for r in [
        factory::load_text("Neon Edges", &text("Neon Edges.txt")),
        factory::load_afs("Frosted Glass", &text("Frosted Glass.afs")),
    ] {
        match r {
            Ok(f) => {
                let v: Vec<f32> = f.params.iter().map(|p| p.value).collect();
                t.check(!v.is_empty() && f.run(&v, input) != i.px, &format!("the example {}", f.name));
            }
            Err(e) => t.check(false, &e),
        }
    }
    match resources::load_cube(&text("Golden Hour.cube")) {
        Ok(l) => {
            t.check(l.run(0.0, input) == i.px, "a LUT at 0% changes nothing");
            t.check(distance(&l.run(100.0, input), &i.px) > 1.0, "a LUT at 100%");
        }
        Err(e) => t.check(false, &e),
    }
}

fn plugins(t: &mut Tests) {
    let i = picture(64, 48);
    let input = Input { px: &i.px, w: 64, h: 48, area: Rect::new(0, 0, 64, 48), primary: 0xff000000, secondary: 0xffffffff };
    match examples() {
        Some(folder) => example_plugins(t, &folder, &i, &input),
        None => println!("The example plugins aren't here, so they weren't checked."),
    }
    let same = "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    t.check(matches!(resources::load_cube(same), Ok(l) if l.run(100.0, &input) == i.px), "an identity LUT");
    t.check(resources::load_cube("LUT_3D_SIZE 9\n0 0 0\n").is_err(), "a short LUT is refused");

    let mut acv = vec![0u8, 4, 0, 1, 0, 2];
    acv.extend_from_slice(&[0, 255, 0, 0, 0, 0, 0, 255]);
    match resources::load_acv(&acv) {
        Ok(c) => t.check(effects::run("Invert Colors", &[], &input) == c.run(100.0, &input), "a falling curve inverts"),
        Err(e) => t.check(false, &e),
    }

    let two = Some(vec![0xffff0000u32, 0xff0000ff]);
    let colors = |r: Result<resources::Palette, String>| r.ok().map(|p| p.colors);
    t.check(colors(resources::load_palette_text("p", "; paint.net Palette File\nFFFF0000\nFF0000FF\n")) == two, "a paint.net palette");
    t.check(colors(resources::load_palette_text("p", "GIMP Palette\nName: x\n#\n255 0 0 Red\n0 0 255\tBlue\n")) == two, "a GIMP palette");
    t.check(colors(resources::load_palette_text("p", "ff0000\n0000ff\n")) == two, "a hex palette");
    let aco = [0u8, 1, 0, 2, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 0, 0];
    t.check(colors(resources::load_palette_binary("p", &aco, false)) == two, "a Photoshop palette");

    // A version 1 brush file with one picture of 2 by 2.
    let mut abr = vec![0u8, 1, 0, 1, 0, 2];
    let mut body = vec![0u8, 0, 0, 0, 0, 25, 1];
    body.extend_from_slice(&[0, 0, 0, 0, 0, 2, 0, 2]);
    body.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 2, 0, 8, 0, 0, 64, 128, 255]);
    abr.extend_from_slice(&(body.len() as u32).to_be_bytes());
    abr.extend_from_slice(&body);
    match resources::load_abr("b", &abr) {
        Ok(b) => t.check(b.len() == 1 && b[0].w == 2 && *b[0].cover == [0, 64, 128, 255], "a Photoshop brush"),
        Err(e) => t.check(false, &format!("a Photoshop brush: {}", e)),
    }
    let mut d = Doc::blank("tip", 60, 60, 0);
    if let Ok(b) = resources::load_abr("b", &abr) {
        let mut s = Stroke::new(&d, Brush { size: 20.0, ..PLAIN }, Ink::Color(0xff00ff00), b.into_iter().next(), 30.0, 30.0);
        s.to(&mut d, 30.0, 30.0);
        s.to(&mut d, 45.0, 30.0);
        t.check(d.layers[0].px.iter().any(|p| alpha(*p) > 100), "a stroke with a plugin brush");
    }
}

fn brushes(t: &mut Tests) {
    let line = |b: Brush, w: i32, h: i32| {
        let mut d = Doc::blank("brush", w, h, 0);
        let mut s = Stroke::new(&d, b, Ink::Color(0xff000000), None, 40.0, 60.0);
        s.to(&mut d, 40.0, 60.0);
        s.to(&mut d, 80.0, 60.0);
        s.to(&mut d, 160.0, 60.0);
        s.end(&mut d);
        let area = s.area;
        let px = d.layers[0].px.to_vec();
        // Nothing may change outside the area that a stroke names, or undo would miss it.
        let kept = (0..w * h).all(|i| area.contains(i % w, i / w) || px[i as usize] == 0);
        (px, kept)
    };
    let at = |px: &[u32], x: i32, y: i32| alpha(px[(y * 200 + x) as usize]);
    for (name, b) in PRESETS {
        let (px, kept) = line(b, 200, 120);
        t.check(px.iter().any(|p| alpha(*p) > 60 || (b.flow < 10.0 && alpha(*p) > 0)), &format!("the brush {} paints", name));
        t.check(kept, &format!("the brush {} keeps to its area", name));
        t.check(Brush::from_numbers(&b.numbers()) == Some(b), &format!("the brush {} is kept in a file", name));
    }
    for (nib, name) in NIBS.iter().enumerate() {
        for (hardness, spacing) in [(100.0, 0.0), (30.0, 0.0), (100.0, 40.0)] {
            let (px, kept) = line(Brush { nib, size: 30.0, hardness, spacing, angle: 20.0, ..PLAIN }, 200, 120);
            t.check(at(&px, 160, 60) > 200 && kept, &format!("a {} nib with a hardness of {} and spacing of {}", name, hardness, spacing));
        }
    }
    let (px, _) = line(Brush { nib: 1, size: 20.0, ..PLAIN }, 200, 120);
    t.check(at(&px, 30, 50) == 255 && at(&px, 169, 69) == 255 && at(&px, 29, 50) == 0 && at(&px, 170, 60) == 0, "a square brush has square ends");
    let (px, _) = line(Brush { size: 20.0, ..PLAIN }, 200, 120);
    t.check(at(&px, 30, 50) == 0 && at(&px, 100, 50) == 255, "a round brush has round ends");
    let (px, _) = line(Brush { size: 20.0, opacity: 50.0, ..PLAIN }, 200, 120);
    t.check(px.iter().all(|p| alpha(*p) <= 128) && at(&px, 100, 60) == 128, "opacity limits a whole stroke");
    let (px, _) = line(Brush { nib: 2, size: 21.0, angle: 13.0, smooth_edges: false, ..PLAIN }, 200, 120);
    t.check(px.iter().all(|p| matches!(alpha(*p), 0 | 255)), "a brush without smooth edges");
    let (px, _) = line(Brush { size: 10.0, spacing: 200.0, ..PLAIN }, 200, 120);
    t.check(at(&px, 40, 60) == 255 && at(&px, 50, 60) == 0 && at(&px, 60, 60) == 255, "spacing leaves gaps");
    let (px, _) = line(Brush { size: 10.0, smoothing: 100.0, ..PLAIN }, 200, 120);
    t.check(at(&px, 160, 60) == 255, "a smoothed stroke ends at the mouse");

    let mut d = Doc::blank("pencil", 40, 40, 0);
    let mut s = Stroke::pencil(&d, 3.0, Ink::Color(0xff000000), 10.4, 10.6);
    s.to(&mut d, 10.4, 10.6);
    s.to(&mut d, 20.0, 10.6);
    s.end(&mut d);
    let n = d.layers[0].px.iter().filter(|p| **p == 0xff000000).count();
    t.check(n % 3 == 0 && n >= 36 && d.layers[0].px.iter().all(|p| *p == 0 || *p == 0xff000000), "a pencil draws whole pixels");
    t.check(Brush::from_numbers(&[f32::NAN; 16]).is_none() && Brush::from_numbers(&[1.0]).is_none(), "a damaged brush is refused");
}

fn shapes(t: &mut Tests) {
    let draw = |s: Shape, kind: usize, line: bool| {
        let mut d = Doc::blank("shape", 200, 160, 0);
        let before = d.layers[0].px.clone();
        let mut p = s.outline(kind, 40.0, 40.0, 120.0, 80.0);
        if line {
            p.contours = vec![vec![(40.0, 80.0), (160.0, 80.0)]];
        }
        let area = s.draw(&mut d, &before, &p, line, 0xff000000, 0xffff0000);
        let px = d.layers[0].px.to_vec();
        let kept = (0..200 * 160).all(|i| area.contains(i % 200, i / 200) || px[i as usize] == 0);
        (px, kept)
    };
    let at = |px: &[u32], x: i32, y: i32| alpha(px[(y * 200 + x) as usize]);
    let plain = Shape { width: 10.0, ..Shape::new() };
    for (kind, name) in KINDS.iter().enumerate() {
        for corners in 0..3 {
            for fill in 0..3 {
                for dash in 0..4 {
                    let (px, kept) = draw(Shape { corners, fill, dash, ..plain }, kind, false);
                    let n = px.iter().filter(|p| alpha(**p) > 0).count();
                    t.check(kept && n > 500 && n < 22_000, &format!("{} with corners {}, fill {} and dash {}", name, corners, fill, dash));
                }
            }
        }
        // Filled, it touches all four sides of its box, and stays in it.
        let (px, _) = draw(Shape { fill: 1, ..plain }, kind, false);
        let b = crate::doc::bounds_of(&px.iter().map(|p| alpha(*p) as u8).collect::<Vec<_>>(), 200, 160);
        t.check((b.x - 40).abs() <= 1 && (b.y - 40).abs() <= 1 && (b.w - 120).abs() <= 2 && (b.h - 80).abs() <= 2, &format!("{} fills its box", name));
    }
    let (px, _) = draw(plain, 0, false);
    t.check(at(&px, 35, 35) == 255 && at(&px, 164, 124) == 255 && at(&px, 34, 35) == 0, "a square rectangle has sharp corners");
    let (px, _) = draw(Shape { corners: ROUNDED, radius: 20.0, ..plain }, 0, false);
    t.check(at(&px, 36, 36) == 0 && at(&px, 100, 36) == 255, "a rounded rectangle has round ones");
    let (px, _) = draw(Shape { corners: CUT, radius: 20.0, ..plain }, 0, false);
    t.check(at(&px, 38, 38) == 0 && at(&px, 50, 50) == 255, "a cut rectangle has none");
    let (px, _) = draw(Shape { place: INSIDE, ..plain }, 0, false);
    t.check(at(&px, 39, 80) == 0 && at(&px, 40, 80) == 255 && at(&px, 49, 80) == 255 && at(&px, 50, 80) == 0, "an outline inside the edge");
    let (px, _) = draw(Shape { place: OUTSIDE, ..plain }, 0, false);
    t.check(at(&px, 29, 80) == 0 && at(&px, 30, 80) == 255 && at(&px, 39, 80) == 255 && at(&px, 40, 80) == 0, "an outline outside the edge");
    let (px, _) = draw(Shape { width: 3.0, ..plain }, 0, false);
    t.check(px.iter().all(|p| matches!(alpha(*p), 0 | 255)), "an odd outline is sharp");
    let (px, _) = draw(Shape { fill: 2, opacity: 50.0, ..plain }, 0, false);
    t.check(px[80 * 200 + 40] == 0x80000000 && px[80 * 200 + 100] == 0x80ff0000, "opacity is of the whole shape");
    let (px, _) = draw(Shape { smooth_edges: false, ..plain }, 1, false);
    t.check(px.iter().all(|p| matches!(alpha(*p), 0 | 255)), "a shape without smooth edges");
    for cap in 0..3 {
        let (px, kept) = draw(Shape { cap, ..plain }, 0, true);
        t.check(kept && at(&px, 100, 80) == 255 && (at(&px, 36, 80) == 255) == (cap > 0) && (at(&px, 36, 76) == 255) == (cap == 2), &format!("a line's end {}", cap));
    }
    for heads in 1..4 {
        let (px, kept) = draw(Shape { heads, width: 6.0, ..plain }, 0, true);
        t.check(kept && (at(&px, 144, 86) == 255) == (heads != 2) && (at(&px, 56, 86) == 255) == (heads != 1), &format!("arrowheads {}", heads));
    }
    let s = Shape { sides: 9.0, corners: CUT, dash: 3, ..plain };
    t.check(Shape::from_numbers(&s.numbers()) == Some(s) && Shape::from_numbers(&[0.0; 3]).is_none(), "a shape is kept in a file");
}

pub fn run() -> Result<(), String> {
    let mut t = Tests { done: 0, failed: Vec::new() };
    let parts: [(&str, fn(&mut Tests)); 7] =
        [("codecs", codecs), ("brushes", brushes), ("shapes", shapes), ("documents", documents), ("effects", filters), ("formulas", formulas), ("plugins", plugins)];
    for (name, f) in parts {
        let n = t.done;
        f(&mut t);
        println!("{}: {} checks", name, t.done - n);
    }
    if t.failed.is_empty() {
        println!("All {} checks passed.", t.done);
        Ok(())
    } else {
        Err(format!("{} of {} checks failed.", t.failed.len(), t.done))
    }
}
