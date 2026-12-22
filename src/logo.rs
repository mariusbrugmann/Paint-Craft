//! The logo: a brush whose shaft follows the mode, and whose bristles and swoosh follow the accent.

use crate::raster::{mix, Canvas, Paint, Path};

pub const SHAFT: &str = "M225 21 C237 13 246 23 238 34 C212 71 177 108 141 144 L114 117 C150 81 188 46 225 21 Z";
pub const BRISTLES: &str = "M106 125 L133 152 C129 188 96 214 30 213 C58 199 58 184 63 163 C69 139 87 126 106 125 Z";
pub const SWOOSH: &str = "M66 229 C124 232 182 208 226 146 C209 224 136 262 66 229 Z";

/// The two ends of the gradient, from the upper left to the lower right.
pub fn gradient(accent: u32) -> (u32, u32) {
    (mix(accent, 0xffffffff, 34), mix(accent, 0xff000000, 56))
}

pub fn shaft_color(dark: bool) -> u32 {
    if dark { 0xffffffff } else { 0xff1b1b1b }
}

pub fn draw(to: &mut Canvas, x: f32, y: f32, size: f32, accent: u32, dark: bool) {
    let s = size / 256.0;
    let (light, deep) = gradient(accent);
    let part = |text: &str| Path::from_svg(text).transform(s, x, y);
    to.fill_path(&part(SHAFT), Paint::Solid(shaft_color(dark)));
    let bristles = Paint::Linear(x + 60.0 * s, y + 126.0 * s, light, x + 118.0 * s, y + 206.0 * s, deep);
    to.fill_path(&part(BRISTLES), bristles);
    let swoosh = Paint::Linear(x + 80.0 * s, y + 216.0 * s, light, x + 218.0 * s, y + 190.0 * s, deep);
    to.fill_path(&part(SWOOSH), swoosh);
}

pub fn svg(accent: u32, dark: bool) -> String {
    let (light, deep) = gradient(accent);
    let hex = |c: u32| format!("#{:06x}", c & 0xffffff);
    let stops = format!("<stop stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/>", hex(light), hex(deep));
    let mut s = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 256 256\">\n<title>Paint-Craft</title>\n<defs>\n");
    s.push_str(&format!("<linearGradient id=\"b\" gradientUnits=\"userSpaceOnUse\" x1=\"60\" y1=\"126\" x2=\"118\" y2=\"206\">{}</linearGradient>\n", stops));
    s.push_str(&format!("<linearGradient id=\"s\" gradientUnits=\"userSpaceOnUse\" x1=\"80\" y1=\"216\" x2=\"218\" y2=\"190\">{}</linearGradient>\n", stops));
    s.push_str(&format!("</defs>\n<path fill=\"{}\" d=\"{}\"/>\n", hex(shaft_color(dark)), SHAFT));
    s.push_str(&format!("<path fill=\"url(#b)\" d=\"{}\"/>\n<path fill=\"url(#s)\" d=\"{}\"/>\n</svg>\n", BRISTLES, SWOOSH));
    s
}
