//! The built-in adjustments and effects.

use crate::par::rows;
use crate::raster::{alpha, argb, blue, div255, green, mix, over, red, with_alpha, Rect};

pub enum Kind {
    Number,
    Toggle,
    Choice(Vec<String>),
}

pub struct Param {
    pub name: String,
    pub kind: Kind,
    pub min: f32,
    pub max: f32,
    pub value: f32,
}

pub struct Effect {
    pub name: &'static str,
    /// Its submenu, or "" for an adjustment.
    pub group: &'static str,
    pub params: &'static [(&'static str, f32, f32, f32)],
}

macro_rules! fx {
    ($group:expr, $name:expr) => {
        Effect { name: $name, group: $group, params: &[] }
    };
    ($group:expr, $name:expr, $($p:expr),+) => {
        Effect { name: $name, group: $group, params: &[$($p),+] }
    };
}

pub static EFFECTS: [Effect; 114] = [
    fx!("", "Auto-Level"),
    fx!("", "Black and White"),
    fx!("", "Brightness / Contrast", ("Brightness", -100.0, 100.0, 0.0), ("Contrast", -100.0, 100.0, 0.0)),
    fx!("", "Hue / Saturation", ("Hue", -180.0, 180.0, 0.0), ("Saturation", 0.0, 200.0, 100.0), ("Lightness", -100.0, 100.0, 0.0)),
    fx!("", "Invert Colors"),
    fx!("", "Levels", ("Input black", 0.0, 254.0, 0.0), ("Input white", 1.0, 255.0, 255.0), ("Gamma x100", 10.0, 500.0, 100.0), ("Output black", 0.0, 255.0, 0.0), ("Output white", 0.0, 255.0, 255.0)),
    fx!("", "Posterize", ("Levels", 2.0, 64.0, 8.0)),
    fx!("", "Sepia", ("Intensity", 0.0, 100.0, 100.0)),
    fx!("", "Temperature / Tint", ("Temperature", -100.0, 100.0, 0.0), ("Tint", -100.0, 100.0, 0.0)),
    fx!("", "Threshold", ("Level", 0.0, 255.0, 128.0)),
    fx!("Artistic", "Ink Sketch", ("Ink outline", 0.0, 100.0, 50.0), ("Coloring", 0.0, 100.0, 50.0)),
    fx!("Artistic", "Oil Painting", ("Brush size", 1.0, 8.0, 3.0), ("Coarseness", 3.0, 64.0, 32.0)),
    fx!("Artistic", "Pencil Sketch", ("Tip size", 1.0, 20.0, 2.0), ("Range", -50.0, 50.0, 0.0)),
    fx!("Blurs", "Gaussian Blur", ("Radius", 0.0, 200.0, 4.0)),
    fx!("Blurs", "Motion Blur", ("Angle", 0.0, 360.0, 25.0), ("Distance", 1.0, 200.0, 20.0)),
    fx!("Blurs", "Radial Blur", ("Angle", 0.0, 90.0, 6.0), ("Center X %", 0.0, 100.0, 50.0), ("Center Y %", 0.0, 100.0, 50.0)),
    fx!("Blurs", "Zoom Blur", ("Amount", 0.0, 100.0, 20.0), ("Center X %", 0.0, 100.0, 50.0), ("Center Y %", 0.0, 100.0, 50.0)),
    fx!("Distort", "Bulge", ("Amount", -100.0, 100.0, 45.0)),
    fx!("Distort", "Pixelate", ("Cell size", 1.0, 100.0, 8.0)),
    fx!("Distort", "Rotate / Zoom", ("Angle", -180.0, 180.0, 0.0), ("Zoom %", 10.0, 800.0, 100.0)),
    fx!("Distort", "Twist", ("Amount", -200.0, 200.0, 60.0)),
    fx!("Distort", "Waves", ("Height", 0.0, 100.0, 10.0), ("Length", 4.0, 400.0, 60.0)),
    fx!("Noise", "Add Noise", ("Intensity", 0.0, 100.0, 30.0), ("Color", 0.0, 100.0, 100.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Noise", "Median", ("Radius", 1.0, 6.0, 2.0)),
    fx!("Photo", "Glow", ("Radius", 1.0, 50.0, 8.0), ("Brightness", 0.0, 100.0, 40.0)),
    fx!("Photo", "Sharpen", ("Amount", 0.0, 300.0, 100.0), ("Radius", 1.0, 20.0, 2.0)),
    fx!("Photo", "Vignette", ("Radius", 10.0, 200.0, 70.0), ("Strength", 0.0, 100.0, 80.0)),
    fx!("Render", "Clouds", ("Scale", 4.0, 1000.0, 250.0), ("Roughness", 0.0, 100.0, 50.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Stylize", "Drop Shadow", ("Offset X", -100.0, 100.0, 8.0), ("Offset Y", -100.0, 100.0, 8.0), ("Blur", 0.0, 50.0, 6.0), ("Opacity", 0.0, 100.0, 60.0)),
    fx!("Stylize", "Edge Detect", ("Strength", 10.0, 400.0, 100.0)),
    fx!("Stylize", "Emboss", ("Angle", 0.0, 360.0, 45.0), ("Depth", 10.0, 400.0, 100.0)),
    fx!("Stylize", "Outline", ("Thickness", 1.0, 30.0, 3.0)),
    // Those of `more.rs`. A group that starts with + is one of adjustments.
    fx!("+Light", "Auto Contrast", ("Ignore outliers", 0.0, 50.0, 5.0)),
    fx!("+Light", "Clarity", ("Amount", -100.0, 200.0, 50.0), ("Radius", 2.0, 100.0, 30.0)),
    fx!("+Light", "Dehaze", ("Amount", -100.0, 100.0, 50.0)),
    fx!("+Light", "Equalize", ("Strength", 0.0, 100.0, 100.0)),
    fx!("+Light", "Exposure", ("Exposure", -100.0, 100.0, 0.0), ("Black point", -50.0, 50.0, 0.0)),
    fx!("+Light", "Gamma", ("Red", 10.0, 400.0, 100.0), ("Green", 10.0, 400.0, 100.0), ("Blue", 10.0, 400.0, 100.0)),
    fx!("+Light", "Shadows / Highlights", ("Lift shadows", -100.0, 100.0, 30.0), ("Lower highlights", -100.0, 100.0, 30.0), ("Radius", 1.0, 100.0, 25.0)),
    fx!("+Light", "Tone Curve", ("Blacks", 0.0, 127.0, 0.0), ("Shadows", -64.0, 64.0, 0.0), ("Midtones", -64.0, 64.0, 0.0), ("Highlights", -64.0, 64.0, 0.0), ("Whites", -127.0, 0.0, 0.0)),
    fx!("+Color", "Auto White Balance", ("Strength", 0.0, 100.0, 100.0)),
    fx!("+Color", "Channel Mixer", ("Red from red", -200.0, 200.0, 100.0), ("Red from green", -200.0, 200.0, 0.0), ("Red from blue", -200.0, 200.0, 0.0),
        ("Green from red", -200.0, 200.0, 0.0), ("Green from green", -200.0, 200.0, 100.0), ("Green from blue", -200.0, 200.0, 0.0),
        ("Blue from red", -200.0, 200.0, 0.0), ("Blue from green", -200.0, 200.0, 0.0), ("Blue from blue", -200.0, 200.0, 100.0)),
    fx!("+Color", "Color Balance", ("Shadows: red", -100.0, 100.0, 0.0), ("Shadows: green", -100.0, 100.0, 0.0), ("Shadows: blue", -100.0, 100.0, 0.0),
        ("Midtones: red", -100.0, 100.0, 0.0), ("Midtones: green", -100.0, 100.0, 0.0), ("Midtones: blue", -100.0, 100.0, 0.0),
        ("Highlights: red", -100.0, 100.0, 0.0), ("Highlights: green", -100.0, 100.0, 0.0), ("Highlights: blue", -100.0, 100.0, 0.0)),
    fx!("+Color", "Color to Transparency", ("Tolerance", 0.0, 90.0, 0.0)),
    fx!("+Color", "Colorize", ("Hue", 0.0, 360.0, 210.0), ("Saturation", 0.0, 100.0, 50.0), ("Lightness", -100.0, 100.0, 0.0)),
    fx!("+Color", "Keep One Color", ("Hue", 0.0, 360.0, 0.0), ("Range", 1.0, 180.0, 30.0)),
    fx!("+Color", "Photo Filter", ("Density", 0.0, 100.0, 40.0)),
    fx!("+Color", "Replace Color", ("Tolerance", 0.0, 100.0, 20.0), ("Softness", 0.0, 100.0, 50.0)),
    fx!("+Color", "Shift One Color", ("Hue", 0.0, 360.0, 0.0), ("Range", 1.0, 180.0, 40.0), ("New hue", -180.0, 180.0, 60.0), ("Saturation", -100.0, 100.0, 0.0), ("Brightness", -100.0, 100.0, 0.0)),
    fx!("+Color", "Split Toning", ("Shadow hue", 0.0, 360.0, 220.0), ("Shadow strength", 0.0, 100.0, 40.0), ("Highlight hue", 0.0, 360.0, 40.0), ("Highlight strength", 0.0, 100.0, 40.0)),
    fx!("+Color", "Swap Channels", ("Order", 1.0, 5.0, 5.0)),
    fx!("+Color", "Vibrance", ("Amount", -100.0, 100.0, 40.0)),
    fx!("+Creative", "Bleach Bypass", ("Strength", 0.0, 100.0, 70.0)),
    fx!("+Creative", "Cross Process", ("Strength", 0.0, 100.0, 70.0)),
    fx!("+Creative", "Dither", ("Levels", 2.0, 16.0, 2.0), ("Pixel size", 1.0, 16.0, 1.0), ("Color", 0.0, 100.0, 100.0)),
    fx!("+Creative", "Faded Film", ("Strength", 0.0, 100.0, 60.0)),
    fx!("+Creative", "Gradient Map"),
    fx!("+Creative", "Grayscale Mixer", ("Red", -100.0, 200.0, 30.0), ("Green", -100.0, 200.0, 59.0), ("Blue", -100.0, 200.0, 11.0)),
    fx!("+Creative", "Solarize", ("Level", 0.0, 255.0, 128.0)),
    fx!("Artistic", "Color Halftone", ("Cell size", 2.0, 60.0, 8.0)),
    fx!("Artistic", "Comic", ("Levels", 2.0, 12.0, 5.0), ("Ink outline", 0.0, 100.0, 50.0)),
    fx!("Artistic", "Crosshatch", ("Spacing", 2.0, 40.0, 7.0), ("Thickness", 1.0, 10.0, 1.0), ("Coloring", 0.0, 100.0, 0.0)),
    fx!("Artistic", "Halftone", ("Cell size", 2.0, 60.0, 8.0), ("Angle", 0.0, 90.0, 45.0)),
    fx!("Artistic", "Linocut", ("Spacing", 2.0, 40.0, 8.0), ("Brightness", -100.0, 100.0, 0.0), ("Angle", -90.0, 90.0, 20.0)),
    fx!("Artistic", "Pointillism", ("Dot size", 2.0, 40.0, 9.0), ("Vary color", 0.0, 100.0, 30.0)),
    fx!("Artistic", "Stained Glass", ("Cell size", 4.0, 200.0, 30.0), ("Thickness", 0.0, 12.0, 3.0)),
    fx!("Artistic", "Watercolor", ("Brush size", 1.0, 12.0, 5.0), ("Dark edges", 0.0, 100.0, 50.0), ("Paper", 0.0, 100.0, 40.0)),
    fx!("Blurs", "Bokeh Blur", ("Radius", 1.0, 60.0, 12.0), ("Highlights", 0.0, 100.0, 50.0)),
    fx!("Blurs", "Box Blur", ("Width", 0.0, 100.0, 8.0), ("Height", 0.0, 100.0, 8.0)),
    fx!("Blurs", "Focus Point", ("Radius", 1.0, 100.0, 15.0), ("Center X %", 0.0, 100.0, 50.0), ("Center Y %", 0.0, 100.0, 50.0), ("Sharp part", 0.0, 100.0, 30.0)),
    fx!("Blurs", "Fragment", ("Copies", 2.0, 16.0, 4.0), ("Distance", 0.0, 100.0, 8.0), ("Angle", 0.0, 360.0, 0.0)),
    fx!("Blurs", "Surface Blur", ("Radius", 1.0, 40.0, 6.0), ("Threshold", 1.0, 100.0, 15.0)),
    fx!("Blurs", "Tilt-Shift", ("Radius", 1.0, 100.0, 15.0), ("Position", 0.0, 100.0, 60.0), ("Sharp part", 0.0, 100.0, 20.0), ("Angle", -90.0, 90.0, 0.0)),
    fx!("Distort", "Crystallize", ("Cell size", 2.0, 200.0, 16.0)),
    fx!("Distort", "Dents", ("Scale", 5.0, 400.0, 60.0), ("Amount", 0.0, 100.0, 12.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Distort", "Frosted Glass", ("Amount", 0.0, 60.0, 6.0)),
    fx!("Distort", "Glass Tiles", ("Cell size", 4.0, 300.0, 50.0), ("Amount", -200.0, 200.0, 100.0), ("Angle", -45.0, 45.0, 20.0)),
    fx!("Distort", "Glitch", ("Amount", 0.0, 100.0, 40.0), ("Distance", 0.0, 200.0, 40.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Distort", "Kaleidoscope", ("Parts", 2.0, 24.0, 6.0), ("Angle", 0.0, 360.0, 0.0), ("Turn the source", 0.0, 360.0, 0.0), ("Zoom %", 10.0, 400.0, 100.0)),
    fx!("Distort", "Mirror", ("Way", 1.0, 5.0, 1.0)),
    fx!("Distort", "Offset", ("Across %", -100.0, 100.0, 50.0), ("Down %", -100.0, 100.0, 50.0)),
    fx!("Distort", "Perspective", ("Across", -100.0, 100.0, 30.0), ("Down", -100.0, 100.0, 0.0), ("Fit", 0.0, 100.0, 50.0)),
    fx!("Distort", "Polar Inversion", ("Size", 10.0, 300.0, 100.0)),
    fx!("Distort", "Ripples", ("Height", 0.0, 60.0, 8.0), ("Length", 4.0, 300.0, 40.0), ("Center X %", 0.0, 100.0, 50.0), ("Center Y %", 0.0, 100.0, 50.0)),
    fx!("Distort", "Tiny Planet", ("Size", 10.0, 300.0, 100.0), ("Angle", 0.0, 360.0, 0.0)),
    fx!("Noise", "Film Grain", ("Amount", 0.0, 100.0, 30.0), ("Size", 10.0, 80.0, 16.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Noise", "Reduce Noise", ("Radius", 1.0, 12.0, 3.0), ("Strength", 1.0, 100.0, 25.0)),
    fx!("Noise", "Remove Specks", ("Size", 1.0, 12.0, 1.0), ("Threshold", 0.0, 100.0, 10.0)),
    fx!("Photo", "Chromatic Aberration", ("Amount", -60.0, 60.0, 5.0)),
    fx!("Photo", "High Pass", ("Radius", 1.0, 100.0, 8.0), ("Strength", 10.0, 500.0, 100.0)),
    fx!("Photo", "Lens Distortion", ("Amount", -100.0, 100.0, 30.0), ("Zoom %", 50.0, 200.0, 100.0)),
    fx!("Photo", "Old Photo", ("Strength", 0.0, 100.0, 90.0), ("Wear", 0.0, 100.0, 40.0)),
    fx!("Photo", "Red Eye Removal", ("Tolerance", 0.0, 100.0, 50.0), ("Darken", 0.0, 100.0, 40.0)),
    fx!("Photo", "Soft Portrait", ("Radius", 1.0, 30.0, 8.0), ("Strength", 1.0, 100.0, 30.0), ("Warmth", 0.0, 100.0, 40.0)),
    fx!("Render", "Cells", ("Cell size", 4.0, 400.0, 60.0), ("Edges", 0.0, 100.0, 0.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Render", "Checkerboard", ("Cell size", 1.0, 400.0, 32.0)),
    fx!("Render", "Grid", ("Cell size", 2.0, 400.0, 32.0), ("Thickness", 1.0, 50.0, 1.0), ("Opacity", 0.0, 100.0, 100.0)),
    fx!("Render", "Julia Fractal", ("Zoom", 0.0, 200.0, 0.0), ("Real part", -200.0, 200.0, -79.0), ("Imaginary part", -200.0, 200.0, 15.0), ("Detail", 8.0, 500.0, 200.0), ("Color", 0.0, 360.0, 0.0)),
    fx!("Render", "Mandelbrot Fractal", ("Zoom", 0.0, 200.0, 0.0), ("Center X", -200.0, 200.0, -60.0), ("Center Y", -200.0, 200.0, 0.0), ("Detail", 8.0, 500.0, 200.0), ("Color", 0.0, 360.0, 0.0)),
    fx!("Render", "Marble", ("Scale", 10.0, 1000.0, 200.0), ("Roughness", 0.0, 100.0, 50.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Render", "Spotlight", ("Center X %", 0.0, 100.0, 50.0), ("Center Y %", 0.0, 100.0, 50.0), ("Radius", 1.0, 150.0, 40.0), ("Darken", 0.0, 100.0, 75.0), ("Softness", 0.0, 100.0, 60.0)),
    fx!("Render", "Starfield", ("Amount", 0.0, 100.0, 30.0), ("Size", 0.0, 100.0, 50.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Render", "Stripes", ("Width", 1.0, 400.0, 24.0), ("Angle", 0.0, 180.0, 45.0)),
    fx!("Render", "Sun Rays", ("Center X %", 0.0, 100.0, 80.0), ("Center Y %", 0.0, 100.0, 10.0), ("Strength", 0.0, 200.0, 80.0), ("Rays", 1.0, 100.0, 40.0)),
    fx!("Render", "Turbulence", ("Scale", 10.0, 1000.0, 200.0), ("Strength", 10.0, 200.0, 100.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Render", "Wood", ("Scale", 10.0, 1000.0, 200.0), ("Roughness", 0.0, 100.0, 40.0), ("Seed", 0.0, 255.0, 1.0)),
    fx!("Stylize", "Bevel", ("Thickness", 1.0, 50.0, 6.0), ("Angle", 0.0, 360.0, 135.0), ("Strength", 0.0, 200.0, 70.0)),
    fx!("Stylize", "Contour Lines", ("Levels", 2.0, 40.0, 10.0), ("Smoothness", 0.0, 40.0, 6.0), ("Coloring", 0.0, 100.0, 40.0)),
    fx!("Stylize", "Feather Edges", ("Radius", 1.0, 100.0, 6.0), ("Picture's edges too", 0.0, 100.0, 0.0)),
    fx!("Stylize", "Inner Shadow", ("Offset X", -100.0, 100.0, 5.0), ("Offset Y", -100.0, 100.0, 5.0), ("Blur", 0.0, 50.0, 5.0), ("Opacity", 0.0, 100.0, 60.0)),
    fx!("Stylize", "Neon Edges", ("Strength", 10.0, 400.0, 120.0), ("Glow", 0.0, 40.0, 6.0)),
    fx!("Stylize", "Outer Glow", ("Radius", 1.0, 80.0, 12.0), ("Strength", 0.0, 200.0, 80.0)),
    fx!("Stylize", "Relief", ("Angle", 0.0, 360.0, 45.0), ("Depth", 10.0, 400.0, 100.0)),
    fx!("Stylize", "Scan Lines", ("Thickness", 1.0, 20.0, 2.0), ("Strength", 0.0, 100.0, 40.0), ("Color", 0.0, 100.0, 30.0)),
];

pub const GROUPS: [&str; 11] = ["+Light", "+Color", "+Creative", "Artistic", "Blurs", "Distort", "Noise", "Photo", "Render", "Stylize", ""];

/// What an effect reads. It writes only inside `area`.
#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub px: &'a [u32],
    pub w: i32,
    pub h: i32,
    pub area: Rect,
    pub primary: u32,
    pub secondary: u32,
}

pub fn clamp8(v: f32) -> u32 {
    if v <= 0.0 { 0 } else if v >= 255.0 { 255 } else { (v + 0.5) as u32 }
}

pub fn table(f: impl Fn(f32) -> f32) -> [u32; 256] {
    let mut t = [0u32; 256];
    for i in 0..256 {
        t[i] = clamp8(f(i as f32));
    }
    t
}

pub fn mapped(i: &Input, r: &[u32; 256], g: &[u32; 256], b: &[u32; 256]) -> Vec<u32> {
    each(i, |_, _, p| argb(alpha(p), r[red(p) as usize], g[green(p) as usize], b[blue(p) as usize]))
}

/// Computes each pixel of the area from its place and colour.
pub fn each<F: Fn(i32, i32, u32) -> u32 + Sync>(i: &Input, f: F) -> Vec<u32> {
    let mut out = i.px.to_vec();
    let w = i.w as usize;
    let a = i.area;
    if a.is_empty() {
        return out;
    }
    rows(&mut out[a.y as usize * w..a.bottom() as usize * w], w, |k, row| {
        let y = a.y + k as i32;
        for x in a.x..a.right() {
            let at = x as usize;
            row[at] = f(x, y, row[at]);
        }
    });
    out
}

pub fn pixel(i: &Input, x: i32, y: i32) -> u32 {
    i.px[(y.max(0).min(i.h - 1) * i.w + x.max(0).min(i.w - 1)) as usize]
}

pub fn sample(i: &Input, x: f32, y: f32) -> u32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (((x - fx) * 255.0) as u32, ((y - fy) * 255.0) as u32);
    let (x, y) = (fx as i32, fy as i32);
    let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= i.w || y >= i.h { 0 } else { i.px[(y * i.w + x) as usize] };
    let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
    // A transparent neighbour lends its alpha, not its colour.
    let near = |p: u32, q: u32, t: u32| {
        if alpha(p) == 0 {
            with_alpha(q, div255(alpha(q) * t))
        } else if alpha(q) == 0 {
            with_alpha(p, div255(alpha(p) * (255 - t)))
        } else {
            mix(p, q, t)
        }
    };
    near(near(a, b, tx), near(c, d, tx), ty)
}

pub fn grey(p: u32) -> f32 {
    red(p) as f32 * 0.299 + green(p) as f32 * 0.587 + blue(p) as f32 * 0.114
}

pub fn hash(x: i32, y: i32, seed: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (seed as u32).wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// One pass of a box blur over premultiplied pixels, turned on its side for the next.
fn box_pass(src: &[u32], w: usize, h: usize, r: usize) -> Vec<u32> {
    let mut out = vec![0u32; w * h];
    let n = (r * 2 + 1) as u64;
    let scale = (1u64 << 32) / n + 1;
    rows(&mut out, h, |x, col| {
        let mut s = [0u64; 4];
        let add = |s: &mut [u64; 4], p: u32, plus: bool| {
            let v = [(p >> 24) as u64, (p >> 16 & 255) as u64, (p >> 8 & 255) as u64, (p & 255) as u64];
            for k in 0..4 {
                if plus { s[k] += v[k] } else { s[k] -= v[k] }
            }
        };
        let at = |y: i64| src[(y.max(0) as usize).min(h - 1) * w + x];
        for y in -(r as i64)..=r as i64 {
            add(&mut s, at(y), true);
        }
        for y in 0..h {
            let q = |v: u64| (((v + n / 2) * scale) >> 32).min(255) as u32;
            col[y] = argb(q(s[0]), q(s[1]), q(s[2]), q(s[3]));
            add(&mut s, at(y as i64 + r as i64 + 1), true);
            add(&mut s, at(y as i64 - r as i64), false);
        }
    });
    out
}

pub fn premultiply(p: u32) -> u32 {
    let a = alpha(p);
    argb(a, div255(red(p) * a), div255(green(p) * a), div255(blue(p) * a))
}
pub fn unpremultiply(p: u32) -> u32 {
    let a = alpha(p);
    if a == 0 || a == 255 {
        return if a == 0 { 0 } else { p };
    }
    let q = |v: u32| ((v * 255 + a / 2) / a).min(255);
    argb(a, q(red(p)), q(green(p)), q(blue(p)))
}

/// Three box blurs come within a few percent of a Gaussian, and take the same time at any radius.
pub fn blur(px: &[u32], w: i32, h: i32, radius: f32) -> Vec<u32> {
    let (w, h) = (w as usize, h as usize);
    if radius < 0.3 {
        return px.to_vec();
    }
    let sigma = radius * 0.5 + 0.2;
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let small = ((ideal - 1.0) / 2.0) as usize;
    let size = (small * 2 + 1) as f32;
    let few = ((12.0 * sigma * sigma - 3.0 * size * size - 12.0 * size - 9.0) / (-4.0 * size - 4.0)).round() as i32;
    let mut a: Vec<u32> = px.iter().map(|p| premultiply(*p)).collect();
    for i in 0..3 {
        let r = if i < few { small } else { small + 1 };
        if r == 0 {
            continue;
        }
        let b = box_pass(&a, w, h, r);
        a = box_pass(&b, h, w, r);
    }
    for p in a.iter_mut() {
        *p = unpremultiply(*p);
    }
    a
}

pub fn to_hsv(p: u32) -> (f32, f32, f32) {
    let (r, g, b) = (red(p) as f32 / 255.0, green(p) as f32 / 255.0, blue(p) as f32 / 255.0);
    let hi = r.max(g).max(b);
    let d = hi - r.min(g).min(b);
    let h = if d <= 0.0 {
        0.0
    } else if hi == r {
        60.0 * ((g - b) / d)
    } else if hi == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (if h < 0.0 { h + 360.0 } else { h }, if hi > 0.0 { d / hi } else { 0.0 }, hi)
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> u32 {
    let h = (h - (h / 360.0).floor() * 360.0) / 60.0;
    let i = h as i32;
    let f = h - i as f32;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    argb(255, clamp8(r * 255.0), clamp8(g * 255.0), clamp8(b * 255.0))
}

pub fn average(i: &Input, n: i32, at: impl Fn(i32) -> (f32, f32)) -> u32 {
    let mut s = [0u32; 4];
    for k in 0..n {
        let (x, y) = at(k);
        let p = pixel(i, (x + 0.5).floor() as i32, (y + 0.5).floor() as i32);
        let a = alpha(p);
        s[0] += a;
        s[1] += red(p) * a;
        s[2] += green(p) * a;
        s[3] += blue(p) * a;
    }
    if s[0] == 0 { 0 } else { argb(s[0] / n as u32, s[1] / s[0], s[2] / s[0], s[3] / s[0]) }
}

pub fn noise(x: f32, y: f32, seed: i32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let at = |dx: i32, dy: i32| (hash(fx as i32 + dx, fy as i32 + dy, seed) & 65535) as f32 / 65535.0;
    let top = at(0, 0) * (1.0 - sx) + at(1, 0) * sx;
    let low = at(0, 1) * (1.0 - sx) + at(1, 1) * sx;
    top * (1.0 - sy) + low * sy
}

pub fn run(name: &str, v: &[f32], i: &Input) -> Vec<u32> {
    let (w, h) = (i.w, i.h);
    let p = |k: usize| if k < v.len() { v[k] } else { 0.0 };
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    match name {
        "Auto-Level" => {
            let mut hist = vec![[0u32; 256]; 3];
            let mut count = 0u32;
            for y in i.area.y..i.area.bottom() {
                for x in i.area.x..i.area.right() {
                    let c = pixel(i, x, y);
                    if alpha(c) > 0 {
                        count += 1;
                        hist[0][red(c) as usize] += 1;
                        hist[1][green(c) as usize] += 1;
                        hist[2][blue(c) as usize] += 1;
                    }
                }
            }
            let mut t = Vec::new();
            for k in 0..3 {
                let cut = count / 200;
                let (mut lo, mut hi, mut sum) = (0usize, 255usize, 0u32);
                while lo < 254 && sum + hist[k][lo] <= cut {
                    sum += hist[k][lo];
                    lo += 1;
                }
                sum = 0;
                while hi > lo + 1 && sum + hist[k][hi] <= cut {
                    sum += hist[k][hi];
                    hi -= 1;
                }
                let (lo, hi) = (lo as f32, hi as f32);
                t.push(table(|c| (c - lo) * 255.0 / (hi - lo).max(1.0)));
            }
            mapped(i, &t[0], &t[1], &t[2])
        }
        "Black and White" => each(i, |_, _, c| {
            let g = clamp8(grey(c));
            argb(alpha(c), g, g, g)
        }),
        "Brightness / Contrast" => {
            let k = p(1) * 2.55;
            let f = 259.0 * (k + 255.0) / (255.0 * (259.0 - k));
            let t = table(|c| f * (c - 128.0) + 128.0 + p(0) * 2.55);
            mapped(i, &t, &t, &t)
        }
        "Hue / Saturation" => {
            let (dh, ds, dl) = (p(0), p(1) / 100.0, p(2) / 100.0);
            each(i, |_, _, c| {
                let (h, s, v) = to_hsv(c);
                let q = from_hsv(h + dh, (s * ds).min(1.0), v);
                let q = if dl > 0.0 { mix(q, 0xffffffff, clamp8(dl * 255.0)) } else { mix(q, 0xff000000, clamp8(-dl * 255.0)) };
                with_alpha(q, alpha(c))
            })
        }
        "Invert Colors" => each(i, |_, _, c| c ^ 0x00ff_ffff),
        "Levels" => {
            let gamma = 100.0 / p(2).max(1.0);
            let t = table(|c| {
                let n = ((c - p(0)) / (p(1) - p(0)).max(1.0)).max(0.0).min(1.0);
                p(3) + n.powf(gamma) * (p(4) - p(3))
            });
            mapped(i, &t, &t, &t)
        }
        "Posterize" => {
            let n = (p(0).round() - 1.0).max(1.0);
            let t = table(|c| (c / 255.0 * n).round() * 255.0 / n);
            mapped(i, &t, &t, &t)
        }
        "Sepia" => {
            let t = clamp8(p(0) * 2.55);
            each(i, |_, _, c| {
                let g = grey(c);
                mix(c, argb(alpha(c), clamp8(g * 1.07 + 18.0), clamp8(g * 0.95 + 6.0), clamp8(g * 0.76)), t)
            })
        }
        "Temperature / Tint" => {
            let (t, m) = (p(0) * 0.5, p(1) * 0.5);
            let r = table(|c| c + t * c / 160.0 + m * c / 320.0);
            let g = table(|c| c - m * c / 200.0);
            let b = table(|c| c - t * c / 160.0 + m * c / 320.0);
            mapped(i, &r, &g, &b)
        }
        "Threshold" => each(i, |_, _, c| if grey(c) >= p(0) { with_alpha(0xffffff, alpha(c)) } else { with_alpha(0, alpha(c)) }),
        "Ink Sketch" => {
            let soft = blur(i.px, w, h, 3.0);
            let coloring = clamp8(p(1) * 2.55);
            each(i, |x, y, c| {
                let mut e = 0.0;
                for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                    e += (grey(pixel(i, x + dx, y + dy)) - grey(pixel(i, x - dx, y - dy))).abs();
                }
                let ink = clamp8((e - 40.0) * p(0) / 25.0);
                let s = soft[(y * w + x) as usize];
                let base = mix(with_alpha(0xffffff, alpha(c)), with_alpha(s, alpha(c)), coloring);
                mix(base, with_alpha(0, alpha(c)), ink)
            })
        }
        "Oil Painting" => {
            let r = p(0).round() as i32;
            let levels = p(1).max(2.0) as u32;
            each(i, |x, y, c| {
                let mut n = [0u32; 65];
                let mut s = [[0u32; 3]; 65];
                for dy in -r..=r {
                    for dx in -r..=r {
                        let q = pixel(i, x + dx, y + dy);
                        let k = (grey(q) as u32 * (levels - 1) / 255) as usize;
                        n[k] += 1;
                        s[k][0] += red(q);
                        s[k][1] += green(q);
                        s[k][2] += blue(q);
                    }
                }
                let mut best = 0;
                for k in 1..65 {
                    if n[k] > n[best] {
                        best = k;
                    }
                }
                argb(alpha(c), s[best][0] / n[best], s[best][1] / n[best], s[best][2] / n[best])
            })
        }
        "Pencil Sketch" => {
            let soft = blur(i.px, w, h, p(0) * 2.0);
            each(i, |x, y, c| {
                let a = grey(c);
                let b = 255.0 - grey(soft[(y * w + x) as usize]);
                let v = clamp8(a * 255.0 / (255.0 - b).max(1.0) - p(1).max(-50.0));
                argb(alpha(c), v, v, v)
            })
        }
        "Gaussian Blur" => {
            let b = blur(i.px, w, h, p(0));
            each(i, |x, y, _| b[(y * w + x) as usize])
        }
        "Motion Blur" => {
            let a = p(0) * 0.017_453_293;
            let n = (p(1) as i32 + 1).max(1);
            let (dx, dy) = (a.cos(), -a.sin());
            each(i, |x, y, _| average(i, n, |k| {
                let t = k as f32 - n as f32 / 2.0;
                (x as f32 + dx * t, y as f32 + dy * t)
            }))
        }
        "Radial Blur" => {
            let (cx, cy) = (w as f32 * p(1) / 100.0, h as f32 * p(2) / 100.0);
            let a = p(0) * 0.017_453_293;
            each(i, |x, y, _| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let n = (((dx * dx + dy * dy).sqrt() * a) as i32 + 1).min(48);
                average(i, n, |k| {
                    let t = a * ((k as f32 + 0.5) / n as f32 - 0.5);
                    let (s, c) = (t.sin(), t.cos());
                    (cx + dx * c - dy * s, cy + dx * s + dy * c)
                })
            })
        }
        "Zoom Blur" => {
            let (cx, cy) = (w as f32 * p(1) / 100.0, h as f32 * p(2) / 100.0);
            let a = p(0) / 200.0;
            each(i, |x, y, _| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let n = (((dx * dx + dy * dy).sqrt() * a) as i32 + 1).min(48);
                average(i, n, |k| {
                    let t = 1.0 - a * k as f32 / n as f32;
                    (cx + dx * t, cy + dy * t)
                })
            })
        }
        "Bulge" => {
            let r = cx.min(cy);
            let amount = p(0) / 100.0;
            each(i, |x, y, c| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let d = (dx * dx + dy * dy).sqrt() / r;
                if d >= 1.0 {
                    return c;
                }
                let t = 1.0 - amount * (1.0 - d) * (1.0 - d);
                sample(i, cx + dx * t, cy + dy * t)
            })
        }
        "Pixelate" => {
            let n = p(0).round().max(1.0) as i32;
            each(i, |x, y, _| {
                let (x0, y0) = (x / n * n, y / n * n);
                average(i, 16, |k| (x0 as f32 + (k % 4) as f32 * (n - 1) as f32 / 3.0, y0 as f32 + (k / 4) as f32 * (n - 1) as f32 / 3.0))
            })
        }
        "Rotate / Zoom" => {
            let a = p(0) * 0.017_453_293;
            let z = 100.0 / p(1).max(1.0);
            let (s, c) = (a.sin() * z, a.cos() * z);
            each(i, |x, y, _| {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                sample(i, cx + dx * c + dy * s - 0.5, cy - dx * s + dy * c - 0.5)
            })
        }
        "Twist" => {
            let r = cx.min(cy);
            let amount = p(0) * 0.03;
            each(i, |x, y, c| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let d = (dx * dx + dy * dy).sqrt() / r;
                if d >= 1.0 {
                    return c;
                }
                let a = amount * (1.0 - d) * (1.0 - d);
                sample(i, cx + dx * a.cos() - dy * a.sin(), cy + dx * a.sin() + dy * a.cos())
            })
        }
        "Waves" => {
            let f = 6.2831855 / p(1).max(1.0);
            each(i, |x, y, _| {
                sample(i, (x as f32 + p(0) * (y as f32 * f).sin()).max(0.0).min(w as f32 - 1.0), (y as f32 + p(0) * (x as f32 * f).cos()).max(0.0).min(h as f32 - 1.0))
            })
        }
        "Add Noise" => {
            let seed = p(2) as i32;
            let color = p(1) / 100.0;
            each(i, |x, y, c| {
                let n = |k: i32| {
                    let a = hash(x, y, seed * 4 + k) & 65535;
                    let b = hash(x, y, seed * 4 + k + 7000) & 65535;
                    (a as f32 + b as f32) / 65535.0 - 1.0
                };
                let g = n(0);
                let q = |v: u32, k: i32| clamp8(v as f32 + (g * (1.0 - color) + n(k) * color) * p(0) * 2.0);
                argb(alpha(c), q(red(c), 1), q(green(c), 2), q(blue(c), 3))
            })
        }
        "Median" => {
            let r = p(0).round() as i32;
            each(i, |x, y, c| {
                let mut s = [[0u8; 169]; 3];
                let mut n = 0;
                for dy in -r..=r {
                    for dx in -r..=r {
                        let q = pixel(i, x + dx, y + dy);
                        s[0][n] = red(q) as u8;
                        s[1][n] = green(q) as u8;
                        s[2][n] = blue(q) as u8;
                        n += 1;
                    }
                }
                let mut m = [0u32; 3];
                for k in 0..3 {
                    s[k][..n].sort_unstable();
                    m[k] = s[k][n / 2] as u32;
                }
                argb(alpha(c), m[0], m[1], m[2])
            })
        }
        "Glow" => {
            let b = blur(i.px, w, h, p(0));
            let t = clamp8(p(1) * 2.55);
            each(i, |x, y, c| {
                let g = b[(y * w + x) as usize];
                let s = |a: u32, b: u32| 255 - div255((255 - a) * (255 - div255(b * t)));
                argb(alpha(c), s(red(c), red(g)), s(green(c), green(g)), s(blue(c), blue(g)))
            })
        }
        "Sharpen" => {
            let b = blur(i.px, w, h, p(1));
            let k = p(0) / 100.0;
            each(i, |x, y, c| {
                let g = b[(y * w + x) as usize];
                let s = |a: u32, b: u32| clamp8(a as f32 + (a as f32 - b as f32) * k);
                argb(alpha(c), s(red(c), red(g)), s(green(c), green(g)), s(blue(c), blue(g)))
            })
        }
        "Vignette" => {
            let r = p(0) / 100.0;
            each(i, |x, y, c| {
                let (dx, dy) = ((x as f32 - cx) / cx, (y as f32 - cy) / cy);
                let d = ((dx * dx + dy * dy).sqrt() / 1.414 - r * 0.5).max(0.0) / (1.0 - r * 0.5).max(0.05);
                let t = clamp8((d * d * (3.0 - 2.0 * d.min(1.0))).min(1.0) * p(1) * 2.55);
                mix(c, with_alpha(0, alpha(c)), t)
            })
        }
        "Clouds" => {
            let seed = p(2) as i32;
            let rough = 0.25 + p(1) / 200.0;
            each(i, |x, y, _| {
                let (mut s, mut t, mut a, mut f) = (0.0f32, 0.0f32, 1.0f32, 1.0 / p(0).max(1.0));
                for k in 0..8 {
                    s += noise(x as f32 * f + 31.7, y as f32 * f + 11.3, seed * 16 + k) * a;
                    t += a;
                    a *= rough;
                    f *= 2.0;
                }
                let v = ((s / t - 0.5) * 1.6 + 0.5).max(0.0).min(1.0);
                mix(i.primary, i.secondary, clamp8(v * 255.0))
            })
        }
        "Drop Shadow" => {
            let (dx, dy) = (p(0).round() as i32, p(1).round() as i32);
            let shape: Vec<u32> = i.px.iter().map(|c| c & 0xff00_0000).collect();
            let b = blur(&shape, w, h, p(2) * 2.0);
            let t = clamp8(p(3) * 2.55);
            each(i, |x, y, c| {
                let (sx, sy) = (x - dx, y - dy);
                let a = if sx < 0 || sy < 0 || sx >= w || sy >= h { 0 } else { alpha(b[(sy * w + sx) as usize]) };
                over(with_alpha(i.secondary & 0xffffff, div255(a * t)), c, 255)
            })
        }
        "Edge Detect" => each(i, |x, y, c| {
            let e = |f: fn(u32) -> u32| {
                let g = |dx: i32, dy: i32| f(pixel(i, x + dx, y + dy)) as f32;
                let gx = g(1, -1) + 2.0 * g(1, 0) + g(1, 1) - g(-1, -1) - 2.0 * g(-1, 0) - g(-1, 1);
                let gy = g(-1, 1) + 2.0 * g(0, 1) + g(1, 1) - g(-1, -1) - 2.0 * g(0, -1) - g(1, -1);
                clamp8((gx * gx + gy * gy).sqrt() * p(0) / 200.0)
            };
            argb(alpha(c), e(red), e(green), e(blue))
        }),
        "Emboss" => {
            let a = p(0) * 0.017_453_293;
            let (dx, dy) = (a.cos().round() as i32, -a.sin().round() as i32);
            each(i, |x, y, c| {
                let v = clamp8(128.0 + (grey(pixel(i, x - dx, y - dy)) - grey(pixel(i, x + dx, y + dy))) * p(1) / 100.0);
                argb(alpha(c), v, v, v)
            })
        }
        "Outline" => {
            let r = p(0).round() as i32;
            each(i, |x, y, c| {
                if alpha(c) == 255 {
                    return c;
                }
                let mut a = 0;
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx * dx + dy * dy <= r * r + 1 {
                            let (sx, sy) = (x + dx, y + dy);
                            if sx >= 0 && sy >= 0 && sx < w && sy < h {
                                a = alpha(i.px[(sy * w + sx) as usize]).max(a);
                            }
                        }
                    }
                }
                over(with_alpha(i.primary, a), c, 255)
            })
        }
        _ => crate::more::run(name, v, i).unwrap_or_else(|| i.px.to_vec()),
    }
}
