//! Every kind of file that Paint-Craft opens and saves.

use crate::color::{self, Convert, Icc};
use crate::doc::{Doc, Layer};
use crate::hdr::{self, Light, Source, TONE};
use crate::image::{be16, be32, le16, le32, size_ok, Image};
use crate::raster::argb;
use ::image as im;
use im::ImageEncoder;
use std::io::Cursor;
use std::rc::Rc;

pub struct Format {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub name: &'static str,
    pub ends: &'static [&'static str],
    pub open: bool,
    pub save: bool,
}
const fn f(name: &'static str, ends: &'static [&'static str], open: bool, save: bool) -> Format {
    Format { name, ends, open, save }
}
const WIN: bool = cfg!(windows);

/// The first ending of each is the one that a new file gets.
pub const FORMATS: [Format; 26] = [
    f("PNG", &["png", "apng"], true, true), f("JPEG", &["jpg", "jpeg", "jpe", "jfif"], true, true),
    f("OpenRaster (layers)", &["ora"], true, true), f("Photoshop (layers)", &["psd", "psb"], true, true), f("paint.net (layers)", &["pdn"], true, false),
    f("WebP", &["webp"], true, true), f("AVIF", &["avif"], true, true), f("JPEG XL", &["jxl"], true, true), f("GIF", &["gif"], true, true),
    f("TIFF", &["tif", "tiff"], true, true), f("BMP", &["bmp", "dib"], true, true), f("TGA", &["tga"], true, true), f("DDS", &["dds"], true, true),
    f("Icon", &["ico", "cur"], true, true), f("SVG", &["svg", "svgz"], true, false), f("Radiance HDR", &["hdr"], true, true),
    f("OpenEXR (HDR)", &["exr"], true, true), f("Portable float map (HDR)", &["pfm"], true, true),
    f("JPEG 2000", &["jp2", "j2k", "jpf", "jpx", "j2c"], true, false), f("JPEG XR", &["jxr", "wdp", "hdp"], WIN, WIN), f("HEIC", &["heic", "heif"], WIN, false),
    f("QOI", &["qoi"], true, true), f("Netpbm", &["ppm", "pgm", "pbm", "pam", "pnm"], true, true), f("PCX", &["pcx"], true, false),
    f("Farbfeld", &["ff"], true, true), f("Krita (flat)", &["kra"], true, false),
];

pub fn opens(ext: &str) -> bool {
    FORMATS.iter().any(|f| f.open && f.ends.contains(&ext))
}
pub fn saves(ext: &str) -> bool {
    FORMATS.iter().any(|f| f.save && f.ends.contains(&ext)) && !["psb", "cur", "pgm", "pbm", "pam"].contains(&ext)
}
/// Whether a file of this kind keeps the layers.
pub fn layered(ext: &str) -> bool {
    ext == "ora" || ext == "psd"
}
pub fn animates(ext: &str) -> bool {
    ["gif", "png", "apng"].contains(&ext)
}
pub fn has_quality(ext: &str) -> bool {
    ["jpg", "jpeg", "jpe", "jfif", "avif"].contains(&ext)
}

/// How to write a file, where its kind leaves a choice.
#[derive(Clone, Copy, PartialEq)]
pub struct Options {
    pub quality: f32,
    /// Every layer becomes a frame of an animation.
    pub frames: bool,
    pub delay: f32,
    /// Writes the full range of light, in PNG and JPEG XL.
    pub range: bool,
    /// Packs a DDS file's pixels into blocks.
    pub packed: bool,
}
pub const OPTIONS: Options = Options { quality: 92.0, frames: false, delay: 100.0, range: false, packed: true };

/// What a decoder makes of a file, before it becomes a document.
enum Got {
    Flat(Image, Option<Icc>),
    Light(Light),
    Frames(i32, i32, Vec<Vec<u32>>),
    Doc(Doc),
}

fn damaged(kind: &str) -> String {
    format!("This {} file is damaged or uses an unsupported format.", kind)
}

/// How many guarded pieces of work run. A fault in one of them is dealt with, so nobody needs to hear of it.
pub static GUARDED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn guard<T>(f: impl FnOnce() -> Result<T, String>, what: &str) -> Result<T, String> {
    use std::sync::atomic::Ordering::SeqCst;
    GUARDED.fetch_add(1, SeqCst);
    let held = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    GUARDED.fetch_sub(1, SeqCst);
    held.unwrap_or(Err(String::from(what)))
}

/// Opens a file. The decoders that aren't ours run where a fault in one can't end the program.
pub fn open(d: &[u8], name: &str) -> Result<Doc, String> {
    let got = guard(|| decode(d, name), "This file is damaged.")?;
    let single = |i: Image| {
        let mut l = Layer::new("Background", 0, 0);
        l.px = Rc::new(i.px);
        Doc::new(name, i.w, i.h, vec![l])
    };
    Ok(match got {
        Got::Doc(d) => d,
        Got::Flat(i, p) => {
            let mut d = single(i);
            d.profile = p;
            d
        }
        Got::Light(light) => {
            let shown = light.map(TONE);
            let mut d = single(Image { w: light.w, h: light.h, px: shown });
            d.hdr = Some(Rc::new(Source { shown: d.layers[0].px.clone(), light: Rc::new(light), tone: TONE }));
            d
        }
        Got::Frames(w, h, all) => {
            let mut layers = Vec::new();
            for (k, px) in all.into_iter().enumerate() {
                let mut l = Layer::new(&format!("Frame {}", k + 1), 0, 0);
                l.px = Rc::new(px);
                l.visible = k == 0;
                layers.push(l);
            }
            let mut d = Doc::new(name, w, h, layers);
            d.active = 0;
            d
        }
    })
}

fn decode(d: &[u8], name: &str) -> Result<Got, String> {
    let ext = crate::plugins::extension(name);
    if d.starts_with(b"\x89PNG") {
        return png(d);
    }
    if d.starts_with(b"\xff\xd8") {
        let (icc, turn) = jpeg_info(d);
        let i = crate::jpeg::decode(d)?;
        return Ok(Got::Flat(oriented(i, turn), icc));
    }
    if d.starts_with(b"BM") {
        return crate::image::decode_bmp(d).map(|i| Got::Flat(i, None)).or_else(|e| through_image(d, im::ImageFormat::Bmp, "BMP").map_err(|_| e));
    }
    if d.starts_with(b"PK") {
        if ext == "kra" {
            let flat = crate::ora::unzip(d, "mergedimage.png").ok_or(damaged("Krita"))?;
            return png(&flat);
        }
        return crate::ora::decode(d, name).map(Got::Doc);
    }
    if d.starts_with(b"8BPS") {
        return crate::psd::decode(d, name).map(Got::Doc);
    }
    if d.starts_with(b"PDN3") {
        return crate::pdn::decode(d, name).map(Got::Doc);
    }
    if d.starts_with(b"GIF8") {
        return frames(im::codecs::gif::GifDecoder::new(Cursor::new(d)).map_err(|_| damaged("GIF"))?, "GIF");
    }
    if d.starts_with(b"RIFF") && d.get(8..12) == Some(b"WEBP") {
        let w = im::codecs::webp::WebPDecoder::new(Cursor::new(d)).map_err(|_| damaged("WebP"))?;
        return if w.has_animation() { frames(w, "WebP") } else { through_image(d, im::ImageFormat::WebP, "WebP") };
    }
    if d.starts_with(b"DDS ") {
        return crate::dds::decode(d).map(|i| Got::Flat(i, None));
    }
    if d.starts_with(b"II*\0") || d.starts_with(b"MM\0*") {
        return through_image(d, im::ImageFormat::Tiff, "TIFF");
    }
    if d.starts_with(b"qoif") {
        return through_image(d, im::ImageFormat::Qoi, "QOI");
    }
    if d.starts_with(b"farbfeld") {
        return through_image(d, im::ImageFormat::Farbfeld, "Farbfeld");
    }
    if d.starts_with(b"\x76\x2f\x31\x01") {
        return through_image(d, im::ImageFormat::OpenExr, "OpenEXR");
    }
    if d.starts_with(b"#?") {
        return through_image(d, im::ImageFormat::Hdr, "Radiance HDR");
    }
    if d.starts_with(b"PF") || d.starts_with(b"Pf") {
        return pfm(d).map(Got::Light).ok_or(damaged("PFM"));
    }
    if d.len() > 2 && d[0] == b'P' && (b'1'..=b'7').contains(&d[1]) {
        return through_image(d, im::ImageFormat::Pnm, "Netpbm");
    }
    if d.starts_with(&[0, 0, 1, 0]) || d.starts_with(&[0, 0, 2, 0]) && ext == "cur" {
        let mut d = d.to_vec();
        d[2] = 1;
        return through_image(&d, im::ImageFormat::Ico, "icon");
    }
    if d.starts_with(b"\xff\x0a") || d.starts_with(b"\0\0\0\x0cJXL ") {
        return jxl(d).ok_or(damaged("JPEG XL"));
    }
    if d.starts_with(b"\0\0\0\x0cjP  ") || d.starts_with(b"\xff\x4f\xff\x51") {
        return jp2(d).ok_or(damaged("JPEG 2000"));
    }
    if d.get(4..8) == Some(b"ftyp") {
        let brands = &d[8..(be32(d, 0) as usize).max(16).min(d.len()).min(256)];
        if brands.chunks(4).any(|b| b == b"avif" || b == b"avis") {
            return avif_apart(d).ok_or(damaged("AVIF"));
        }
    }
    if d.starts_with(&[31, 139]) && ext == "svgz" {
        return crate::pdn::gunzip(d, 1 << 28).and_then(|s| svg(&s)).ok_or(damaged("SVG"));
    }
    if ext == "svg" || d[..d.len().min(1000)].windows(4).any(|w| w == b"<svg") {
        return svg(d).ok_or(damaged("SVG"));
    }
    if d.len() > 128 && d[0] == 10 && d[1] <= 5 && d[2] <= 1 {
        return pcx(d).map(|i| Got::Flat(i, None)).ok_or(damaged("PCX"));
    }
    if ext == "tga" {
        return through_image(d, im::ImageFormat::Tga, "TGA");
    }
    #[cfg(windows)]
    if let Some((i, icc)) = crate::wic::decode(d) {
        return Ok(Got::Flat(i, icc));
    }
    Err(match ext.as_str() {
        "heic" | "heif" if WIN => String::from("Windows has no HEIC decoder yet. Install \"HEIF Image Extensions\" and \"HEVC Video Extensions\" from the Microsoft Store, and try again."),
        "heic" | "heif" | "jxr" | "wdp" | "hdp" if !WIN => String::from("Paint-Craft opens HEIC and JPEG XR files on Windows only."),
        _ => String::from("Paint-Craft doesn't know this kind of file."),
    })
}

fn oriented(i: Image, turn: u32) -> Image {
    if turn < 2 || turn > 8 {
        return i;
    }
    let (w, h) = (i.w, i.h);
    let (nw, nh) = if turn > 4 { (h, w) } else { (w, h) };
    let mut px = Vec::with_capacity(i.px.len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match turn {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            px.push(i.px[(sy * w + sx) as usize]);
        }
    }
    Image { w: nw, h: nh, px }
}

/// A JPEG file's colour profile, and which way up it is.
fn jpeg_info(d: &[u8]) -> (Option<Icc>, u32) {
    let (mut parts, mut turn) = (Vec::new(), 1);
    let mut at = 2;
    while at + 4 <= d.len() && d[at] == 0xff && d[at + 1] != 0xda {
        let n = be16(d, at + 2) as usize;
        let body = match d.get(at + 4..at + 2 + n.max(2)) {
            Some(b) => b,
            None => break,
        };
        if d[at + 1] == 0xe2 && body.starts_with(b"ICC_PROFILE\0") && body.len() > 14 {
            parts.push((body[12], &body[14..]));
        } else if d[at + 1] == 0xe1 && body.starts_with(b"Exif\0\0") {
            let t = &body[6..];
            let big = t.starts_with(b"MM");
            let short = |at: usize| if big { be16(t, at) } else { le16(t, at) };
            let long = |at: usize| if big { be32(t, at) } else { le32(t, at) };
            let from = long(4) as usize;
            for k in 0..short(from).min(500) as usize {
                if short(from + 2 + k * 12) == 0x112 {
                    turn = short(from + 2 + k * 12 + 8);
                }
            }
        }
        at += 2 + n.max(2);
    }
    parts.sort_by_key(|p| p.0);
    let all: Vec<u8> = parts.iter().flat_map(|p| p.1.iter().copied()).collect();
    (if all.is_empty() { None } else { color::read(&all) }, turn)
}

/// A PNG file's colour profile, its code points, and whether it moves.
pub fn png_info(d: &[u8]) -> (Option<Icc>, Option<(u32, u8)>, bool) {
    let (mut icc, mut code, mut moves) = (None, None, false);
    let mut at = 8;
    while at + 12 <= d.len() {
        let n = be32(d, at) as usize;
        let body = match d.get(at + 8..(at + 8).saturating_add(n)) {
            Some(b) => b,
            None => break,
        };
        match &d[at + 4..at + 8] {
            b"iCCP" => {
                if let Some(z) = body.iter().position(|b| *b == 0) {
                    icc = body.get(z + 4..).and_then(|b| crate::deflate::inflate(b, 1 << 24)).and_then(|p| color::read(&p));
                }
            }
            b"cICP" if n == 4 => code = Some((body[0] as u32, body[1])),
            b"acTL" => moves = be32(body, 0) > 1,
            b"IDAT" => break,
            _ => {}
        }
        at += 12 + n;
    }
    (icc, code, moves)
}

fn png(d: &[u8]) -> Result<Got, String> {
    let (mut icc, code, moves) = png_info(d);
    if let Some((primaries, curve @ (16 | 18))) = code {
        let i = im::load_from_memory_with_format(d, im::ImageFormat::Png).map_err(|_| damaged("PNG"))?.to_rgba16();
        if size_ok(i.width(), i.height()) {
            let px = i.pixels().map(|p| wide([0, 1, 2].map(|k| p.0[k] as f32 / 65535.0), curve as u32, primaries)).collect();
            let alpha = if i.pixels().any(|p| p.0[3] != 65535) { Some(i.pixels().map(|p| (p.0[3] >> 8) as u8).collect()) } else { None };
            return Ok(Got::Light(Light::new(i.width() as i32, i.height() as i32, px, alpha)));
        }
    }
    if let Some((primaries, _)) = code {
        icc = named(primaries);
    }
    if moves {
        let p = im::codecs::png::PngDecoder::new(Cursor::new(d)).and_then(|p| p.apng());
        if let Ok(g) = p.map_err(|_| damaged("PNG")).and_then(|p| frames(p, "PNG")) {
            return Ok(g);
        }
    }
    crate::image::decode_png(d).map(|i| Got::Flat(i, icc))
}

/// The profile for a file's code point.
fn named(primaries: u32) -> Option<Icc> {
    match primaries {
        9 => color::built_in(4),
        12 => color::built_in(1),
        11 => color::built_in(5),
        _ => None,
    }
}
fn wide(c: [f32; 3], curve: u32, primaries: u32) -> [f32; 3] {
    let l = if curve == 18 { hdr::from_hlg(c) } else { c.map(hdr::from_pq) };
    hdr::primaries(primaries, l)
}

fn through_image(d: &[u8], kind: im::ImageFormat, name: &str) -> Result<Got, String> {
    use im::ImageDecoder;
    let bad = |_| damaged(name);
    let mut r = im::ImageReader::with_format(Cursor::new(d), kind);
    let mut limits = im::Limits::default();
    limits.max_image_width = Some(65535);
    limits.max_image_height = Some(65535);
    limits.max_alloc = Some(1 << 32);
    r.limits(limits);
    let mut dec = r.into_decoder().map_err(bad)?;
    let (w, h) = dec.dimensions();
    if !size_ok(w, h) {
        return Err(damaged(name));
    }
    let mut icc = dec.icc_profile().ok().flatten();
    if icc.is_none() && kind == im::ImageFormat::Tiff {
        // With limits set, the library won't read a profile that is larger than the picture.
        icc = im::codecs::tiff::TiffDecoder::new(Cursor::new(d)).ok().and_then(|mut t| t.icc_profile().ok().flatten());
    }
    let icc = icc.and_then(|p| color::read(&p));
    let turn = dec.orientation().map(|o| o.to_exif() as u32).unwrap_or(1);
    let i = im::DynamicImage::from_decoder(dec).map_err(bad)?;
    if let im::DynamicImage::ImageRgb32F(_) | im::DynamicImage::ImageRgba32F(_) = i {
        let i = i.into_rgba32f();
        let clear = i.pixels().any(|p| p.0[3] < 1.0);
        let alpha = if clear { Some(i.pixels().map(|p| (p.0[3].max(0.0).min(1.0) * 255.0 + 0.5) as u8).collect()) } else { None };
        // OpenEXR's colours are multiplied by their alpha.
        let whole = kind == im::ImageFormat::OpenExr && clear;
        let px = i.pixels().map(|p| [0, 1, 2].map(|k| if whole && p.0[3] > 0.0 { p.0[k] / p.0[3] } else { p.0[k] })).collect();
        return Ok(Got::Light(Light::new(w as i32, h as i32, px, alpha)));
    }
    let i = i.into_rgba8();
    Ok(Got::Flat(oriented(Image { w: w as i32, h: h as i32, px: words(&i) }, turn), icc))
}
fn words(rgba: &[u8]) -> Vec<u32> {
    rgba.chunks_exact(4).map(|c| argb(c[3] as u32, c[0] as u32, c[1] as u32, c[2] as u32)).collect()
}
fn bytes(px: &[u32]) -> Vec<u8> {
    px.iter().flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8, (*p >> 24) as u8]).collect()
}
fn rgb(px: &[u32]) -> Vec<u8> {
    px.iter().flat_map(|p| {
        let c = crate::raster::over_opaque(0xffffffff, *p, 255);
        [(c >> 16) as u8, (c >> 8) as u8, c as u8]
    }).collect()
}

fn frames<'a, A: im::AnimationDecoder<'a>>(d: A, name: &str) -> Result<Got, String> {
    let mut all: Vec<Vec<u32>> = Vec::new();
    let (mut w, mut h) = (0, 0);
    for f in d.into_frames() {
        let f = match f {
            Ok(f) => f.into_buffer(),
            // What came before the damage is worth having.
            Err(_) if !all.is_empty() => break,
            Err(_) => return Err(damaged(name)),
        };
        if all.is_empty() {
            (w, h) = f.dimensions();
        }
        let total = (all.len() as u64 + 1) * w as u64 * h as u64;
        if !size_ok(w, h) || f.dimensions() != (w, h) || total > crate::image::MAX_PIXELS && !all.is_empty() || all.len() >= 500 {
            break;
        }
        all.push(words(&f));
    }
    match all.len() {
        0 => Err(damaged(name)),
        1 => Ok(Got::Flat(Image { w: w as i32, h: h as i32, px: all.remove(0) }, None)),
        _ => Ok(Got::Frames(w as i32, h as i32, all)),
    }
}

fn pfm(d: &[u8]) -> Option<Light> {
    let color = d[1] == b'F';
    let mut at = 2;
    let mut words = Vec::new();
    while words.len() < 3 {
        while d.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        let from = at;
        while !d.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        words.push(std::str::from_utf8(&d[from..at]).ok()?);
    }
    at += 1;
    let (w, h) = (words[0].parse::<u32>().ok()?, words[1].parse::<u32>().ok()?);
    let scale = words[2].parse::<f32>().ok()?;
    let n = if color { 3 } else { 1 };
    if !size_ok(w, h) || d.len() - at.min(d.len()) < w as usize * h as usize * n * 4 {
        return None;
    }
    let get = |i: usize| {
        let b = [d[at + i * 4], d[at + i * 4 + 1], d[at + i * 4 + 2], d[at + i * 4 + 3]];
        if scale < 0.0 { f32::from_le_bytes(b) } else { f32::from_be_bytes(b) }
    };
    let mut px = Vec::with_capacity(w as usize * h as usize);
    for y in (0..h as usize).rev() {
        for x in 0..w as usize {
            let i = (y * w as usize + x) * n;
            px.push(if color { [get(i), get(i + 1), get(i + 2)] } else { [get(i); 3] });
        }
    }
    Some(Light::new(w as i32, h as i32, px, None))
}

fn pcx(d: &[u8]) -> Option<Image> {
    let (bits, planes, line) = (d[3] as usize, d[65] as usize, le16(d, 66) as usize);
    let (w, h) = ((le16(d, 8) + 1).checked_sub(le16(d, 4))?, (le16(d, 10) + 1).checked_sub(le16(d, 6))?);
    if !size_ok(w, h) || !matches!((bits, planes), (1, 1..=4) | (2 | 4 | 8, 1) | (8, 3 | 4)) || line * 8 < w as usize * bits {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    let mut raw = Vec::with_capacity(line * planes * h);
    let mut at = 128;
    while raw.len() < line * planes * h {
        let b = *d.get(at)?;
        at += 1;
        if d[2] == 1 && b >= 0xc0 {
            let v = *d.get(at)?;
            at += 1;
            raw.extend(std::iter::repeat(v).take(b as usize & 63));
        } else {
            raw.push(b);
        }
    }
    let table = if bits == 8 && planes == 1 { d.get(d.len().checked_sub(768)?..)? } else { &d[16..64] };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let get = |p: usize| {
                let row = (y * planes + p) * line;
                (raw[row + x * bits / 8] as usize >> (8 - bits - x * bits % 8)) & ((1 << bits) - 1)
            };
            px.push(if bits == 8 && planes >= 3 {
                argb(255, get(0) as u32, get(1) as u32, get(2) as u32)
            } else {
                let mut k = 0;
                for p in 0..planes {
                    k |= get(p) << (p * bits);
                }
                if bits * planes == 1 {
                    if k == 1 { 0xffffffff } else { 0xff000000 }
                } else {
                    let c = table.get(k * 3..k * 3 + 3)?;
                    argb(255, c[0] as u32, c[1] as u32, c[2] as u32)
                }
            });
        }
    }
    Some(Image { w: w as i32, h: h as i32, px })
}

fn svg(d: &[u8]) -> Option<Got> {
    use resvg::{tiny_skia, usvg};
    // Asked for only when a drawing has text, as listing the system's fonts takes a while.
    let pick = usvg::FontdbResolver::new(|| {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        fonts
    });
    // Pictures that a drawing only links to stay out: a file mustn't make the program read others.
    let links = usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() };
    let tree = usvg::Tree::from_data(d, &usvg::Options::default(), &usvg::Resolvers { image_href: links, font: &pick, ..Default::default() }).ok()?;
    let size = tree.size();
    let (w, h) = (size.width().ceil() as u32, size.height().ceil() as u32);
    if !size_ok(w, h) {
        return None;
    }
    let mut map = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut map.as_mut());
    let px = map.pixels().iter().map(|p| {
        let c = p.demultiply();
        argb(c.alpha() as u32, c.red() as u32, c.green() as u32, c.blue() as u32)
    }).collect();
    Some(Got::Flat(Image { w: w as i32, h: h as i32, px }, None))
}

fn jp2(d: &[u8]) -> Option<Got> {
    use hayro_jpeg2000 as j;
    let i = j::Image::new(d, &j::DecodeSettings::default()).ok()?;
    let (w, h) = (i.width(), i.height());
    if !size_ok(w, h) {
        return None;
    }
    let clear = i.has_alpha();
    let (n, icc) = match i.color_space() {
        j::ColorSpace::Icc { profile, num_channels } => (*num_channels as usize, color::read(profile)),
        c => (c.num_channels() as usize, None),
    };
    let mut context = j::DecoderContext::default();
    let raw = i.decode(&mut context).ok()?.data_u8().ok()?;
    let step = raw.len() / (w as usize * h as usize);
    if step == 0 || raw.len() != step * w as usize * h as usize {
        return None;
    }
    let px = raw.chunks_exact(step).map(|c| {
        let v = |k: usize| c[k.min(step - 1)] as u32;
        let a = if clear { v(step - 1) } else { 255 };
        if n >= 4 && step >= 4 {
            let k = 255 - v(3);
            argb(a, (255 - v(0)) * k / 255, (255 - v(1)) * k / 255, (255 - v(2)) * k / 255)
        } else if n == 3 && step >= 3 {
            argb(a, v(0), v(1), v(2))
        } else {
            argb(a, v(0), v(0), v(0))
        }
    }).collect();
    Some(Got::Flat(Image { w: w as i32, h: h as i32, px }, icc))
}

fn jxl(d: &[u8]) -> Option<Got> {
    use jxl_oxide::{EnumColourEncoding, JxlImage, PixelFormat, RenderingIntent};
    let mut i = JxlImage::read_with_defaults(Cursor::new(d)).ok()?;
    if !size_ok(i.width(), i.height()) {
        return None;
    }
    let bright = i.hdr_type().is_some();
    if bright {
        i.request_color_encoding(EnumColourEncoding::bt2100_pq(RenderingIntent::Relative));
    }
    let mut icc = None;
    if !bright {
        if let Some([p, ..]) = i.rendered_cicp() {
            icc = named(p as u32);
        } else {
            icc = color::read(&i.rendered_icc());
        }
    }
    let kind = i.pixel_format();
    let f = i.render_frame(0).ok()?;
    let mut s = f.stream();
    let (w, h, n) = (s.width() as usize, s.height() as usize, s.channels() as usize);
    if n == 0 || !size_ok(w as u32, h as u32) {
        return None;
    }
    let gray = matches!(kind, PixelFormat::Gray | PixelFormat::Graya);
    if matches!(kind, PixelFormat::Cmyk | PixelFormat::Cmyka) {
        return None;
    }
    let clear = kind.has_alpha();
    if bright {
        let mut raw = vec![0f32; w * h * n];
        s.write_to_buffer(&mut raw);
        let px = raw.chunks_exact(n).map(|c| wide(if gray { [c[0]; 3] } else { [c[0], c[1], c[2]] }, 16, 9)).collect();
        let alpha = if clear { Some(raw.chunks_exact(n).map(|c| (c[n - 1].max(0.0).min(1.0) * 255.0 + 0.5) as u8).collect()) } else { None };
        return Some(Got::Light(Light::new(w as i32, h as i32, px, alpha)));
    }
    let mut raw = vec![0u8; w * h * n];
    s.write_to_buffer(&mut raw);
    let px = raw.chunks_exact(n).map(|c| {
        let v = |k: usize| c[k] as u32;
        let a = if clear { v(n - 1) } else { 255 };
        if gray { argb(a, v(0), v(0), v(0)) } else { argb(a, v(0), v(1), v(2)) }
    }).collect();
    Some(Got::Flat(Image { w: w as i32, h: h as i32, px }, icc))
}

/// One AV1 picture: its planes as numbers from 0 to 1, and how to read them.
struct Planes {
    w: usize,
    h: usize,
    p: [Vec<f32>; 3],
    /// The size of the colour planes.
    cw: usize,
    ch: usize,
    primaries: u32,
    curve: u32,
    matrix: u32,
}

fn av1(d: &[u8]) -> Option<Planes> {
    use rav1d::include::dav1d::{data::Dav1dData, dav1d::Dav1dSettings, picture::Dav1dPicture};
    use rav1d::src::lib as r;
    use std::mem::MaybeUninit;
    use std::ptr::NonNull;
    // The calls are the C library's, so each pointer has to outlive its call, and what was opened is closed.
    unsafe {
        let mut settings = MaybeUninit::<Dav1dSettings>::uninit();
        r::dav1d_default_settings(NonNull::new(settings.as_mut_ptr())?);
        let mut settings = settings.assume_init();
        settings.n_threads = std::thread::available_parallelism().map(|n| n.get().min(8)).unwrap_or(1) as i32;
        settings.max_frame_delay = 1;
        settings.frame_size_limit = crate::image::MAX_PIXELS as u32;
        // Notes about damaged files would go to the terminal.
        settings.logger = std::mem::zeroed();
        let mut c = None;
        if r::dav1d_open(NonNull::new(&mut c), NonNull::new(&mut settings)).0 != 0 {
            return None;
        }
        let mut data: Dav1dData = Default::default();
        let to = r::dav1d_data_create(NonNull::new(&mut data), d.len());
        let mut out = None;
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(d.as_ptr(), to, d.len());
            let mut pic: Dav1dPicture = Default::default();
            for _ in 0..50 {
                if data.sz > 0 && r::dav1d_send_data(c, NonNull::new(&mut data)).0 < 0 && data.sz == 0 {
                    break;
                }
                let e = r::dav1d_get_picture(c, NonNull::new(&mut pic)).0;
                if e == 0 {
                    out = planes(&pic);
                    r::dav1d_picture_unref(NonNull::new(&mut pic));
                    break;
                }
                if data.sz == 0 && e != -libc_again() {
                    break;
                }
            }
            r::dav1d_data_unref(NonNull::new(&mut data));
        }
        r::dav1d_close(NonNull::new(&mut c));
        out
    }
}
/// EAGAIN is 11 on Linux as on Windows.
fn libc_again() -> i32 {
    11
}
unsafe fn planes(p: &rav1d::include::dav1d::picture::Dav1dPicture) -> Option<Planes> {
    let head = p.seq_hdr?.as_ref();
    let (w, h, deep) = (p.p.w as usize, p.p.h as usize, p.p.bpc > 8);
    if !size_ok(p.p.w as u32, p.p.h as u32) {
        return None;
    }
    let layout = p.p.layout as u32;
    let (cw, ch) = match layout {
        0 => (0, 0),
        1 => ((w + 1) / 2, (h + 1) / 2),
        2 => ((w + 1) / 2, h),
        _ => (w, h),
    };
    let full = head.color_range != 0;
    let unit = (1u32 << (p.p.bpc - 8)) as f32;
    let mut out: [Vec<f32>; 3] = Default::default();
    for k in 0..if layout == 0 { 1 } else { 3 } {
        let (pw, ph) = if k == 0 { (w, h) } else { (cw, ch) };
        let base = p.data[k]?.as_ptr() as *const u8;
        let stride = p.stride[k.min(1)];
        let (low, range) = match (full, k) {
            (true, _) => (0.0, (1u32 << p.p.bpc) as f32 - 1.0),
            (false, 0) => (16.0 * unit, 219.0 * unit),
            _ => (16.0 * unit, 224.0 * unit),
        };
        let v = &mut out[k];
        v.reserve(pw * ph);
        for y in 0..ph {
            let row = base.offset(y as isize * stride);
            for x in 0..pw {
                let s = if deep { *(row as *const u16).add(x) as f32 } else { *row.add(x) as f32 };
                v.push((s - low) / range);
            }
        }
    }
    Some(Planes { w, h, p: out, cw, ch, primaries: head.pri as u32, curve: head.trc as u32, matrix: head.mtrx as u32 })
}

impl Planes {
    fn color(&self, x: usize, y: usize) -> [f32; 3] {
        let l = self.p[0][y * self.w + x];
        if self.cw == 0 {
            return [l; 3];
        }
        let at = |v: &[f32]| {
            if self.cw == self.w && self.ch == self.h {
                return v[y * self.w + x];
            }
            // The colour planes are smaller, so they are smoothed as they grow.
            let place = |x: usize, small: usize, whole: usize| {
                let f = if small == whole { x as f32 } else { (x as f32 - 0.5) / 2.0 };
                let a = f.max(0.0) as usize;
                (a, (a + 1).min(small - 1), (f - a as f32).max(0.0))
            };
            let ((x0, x1, tx), (y0, y1, ty)) = (place(x, self.cw, self.w), place(y, self.ch, self.h));
            let row = |y: usize| v[y * self.cw + x0] * (1.0 - tx) + v[y * self.cw + x1] * tx;
            row(y0) * (1.0 - ty) + row(y1) * ty
        };
        let (u, v) = (at(&self.p[1]), at(&self.p[2]));
        if self.matrix == 0 {
            return [v, l, u];
        }
        let half = 128.0 / 255.0;
        let (u, v) = (u - half, v - half);
        if self.matrix == 8 {
            let t = l - u;
            return [t + v, l + u, t - v];
        }
        let (kr, kb) = match self.matrix {
            1 => (0.2126, 0.0722),
            9 | 10 => (0.2627, 0.0593),
            4 => (0.3, 0.11),
            7 => (0.212, 0.087),
            _ => (0.299, 0.114),
        };
        let r = l + 2.0 * (1.0 - kr) * v;
        let b = l + 2.0 * (1.0 - kb) * u;
        [r, (l - kr * r - kb * b) / (1.0 - kr - kb), b]
    }
}

/// Decodes an AVIF file in a process of its own, since a fault in the AV1 decoder ends the process that it's in.
fn avif_apart(d: &[u8]) -> Option<Got> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let mut c = Command::new(std::env::current_exe().ok()?);
    c.arg("--decode-avif").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(NO_WINDOW);
    }
    let mut child = c.spawn().ok()?;
    // It reads all before it writes anything.
    let sent = child.stdin.take()?.write_all(d);
    let mut from = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = from.read_to_end(&mut out);
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or_default();
    let _ = child.kill();
    let _ = child.wait();
    sent.ok()?;
    // Its kind, its size, whether there is alpha, a profile, and the pixels.
    if out.len() < 20 {
        return None;
    }
    let n = |k: usize| le32(&out, k * 4) as usize;
    let (kind, w, h, clear, profile) = (n(0), n(1), n(2), n(3) == 1, n(4));
    let all = w.checked_mul(h)?;
    let icc = if profile > 0 { color::read(out.get(20..20 + profile)?) } else { None };
    let px = out.get(20 + profile..)?;
    if kind == 0 {
        let px: Vec<u32> = px.chunks_exact(4).map(|c| le32(c, 0)).collect();
        return Some(Got::Flat(Image { w: w as i32, h: h as i32, px }, icc)).filter(|_| out.len() == 20 + profile + all * 4);
    }
    if out.len() != 20 + profile + all * if clear { 13 } else { 12 } {
        return None;
    }
    let light = px[..all * 12].chunks_exact(12).map(|c| [0, 4, 8].map(|k| f32::from_bits(le32(c, k)))).collect();
    Some(Got::Light(Light::new(w as i32, h as i32, light, if clear { Some(px[all * 12..].to_vec()) } else { None })))
}

/// What that process does: a file comes in, and its pixels go out.
pub fn decode_avif() {
    use std::io::{Read, Write};
    GUARDED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let mut d = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut d);
    let mut out = Vec::new();
    let head = |v: [usize; 5]| v.iter().flat_map(|n| (*n as u32).to_le_bytes()).collect::<Vec<u8>>();
    match avif(&d) {
        Some(Got::Flat(i, p)) => {
            let p = p.map(|p| p.to_vec()).unwrap_or_default();
            out = head([0, i.w as usize, i.h as usize, 0, p.len()]);
            out.extend_from_slice(&p);
            out.extend(i.px.iter().flat_map(|v| v.to_le_bytes()));
        }
        Some(Got::Light(l)) => {
            out = head([1, l.w as usize, l.h as usize, l.alpha.is_some() as usize, 0]);
            out.extend(l.px.iter().flatten().flat_map(|v| v.to_le_bytes()));
            out.extend(l.alpha.unwrap_or_default());
        }
        _ => {}
    }
    let _ = std::io::stdout().write_all(&out);
}

fn avif(d: &[u8]) -> Option<Got> {
    let a = avif_parse::AvifData::from_reader(&mut &d[..]).ok()?;
    let main = av1(&a.primary_item)?;
    let (w, h) = (main.w, main.h);
    let clear = match &a.alpha_item {
        Some(i) => Some(av1(i)?).filter(|p| p.w == w && p.h == h),
        None => None,
    };
    // The boxes before the pixels may hold a profile and a turn.
    let head = &d[..d.windows(4).position(|w| w == b"mdat").unwrap_or(d.len()).min(1 << 22)];
    let find = |name: &[u8]| head.windows(name.len()).position(|w| w == name);
    let icc = find(b"colrprof").and_then(|k| {
        let n = be32(head, k.checked_sub(4)?) as usize;
        color::read(head.get(k + 8..(k + n).checked_sub(4)?)?)
    });
    let turn = find(b"irot").and_then(|k| head.get(k + 4)).map(|v| [1, 8, 3, 6][*v as usize & 3]).unwrap_or(1);
    let alpha = |x: usize, y: usize| clear.as_ref().map(|c| c.p[0][y * w + x].max(0.0).min(1.0)).unwrap_or(1.0);
    if main.curve == 16 || main.curve == 18 {
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                px.push(wide(main.color(x, y), main.curve, main.primaries));
            }
        }
        let list = clear.as_ref().map(|_| (0..w * h).map(|i| (alpha(i % w, i / w) * 255.0 + 0.5) as u8).collect());
        return Some(Got::Light(Light::new(w as i32, h as i32, px, list)));
    }
    let mut px = vec![0u32; w * h];
    let whole = a.premultiplied_alpha;
    crate::par::rows(&mut px, w, |y, row| {
        for (x, p) in row.iter_mut().enumerate() {
            let a = alpha(x, y);
            let c = main.color(x, y).map(|v| ((if whole && a > 0.0 { v / a } else { v }).max(0.0).min(1.0) * 255.0 + 0.5) as u32);
            *p = argb((a * 255.0 + 0.5) as u32, c[0], c[1], c[2]);
        }
    });
    let icc = icc.or_else(|| named(main.primaries));
    Some(Got::Flat(oriented(Image { w: w as i32, h: h as i32, px }, turn), icc))
}

// Saving.

fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut c = name.to_vec();
    c.extend_from_slice(body);
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    let sum = crate::deflate::Crc::new().of(&c);
    out.extend_from_slice(&c);
    out.extend_from_slice(&sum.to_be_bytes());
    out
}
/// Puts a chunk after a PNG file's header.
fn with_chunk(mut png: Vec<u8>, c: Vec<u8>) -> Vec<u8> {
    png.splice(33..33, c);
    png
}
pub fn encode_png(w: i32, h: i32, px: &[u32], profile: &Option<Icc>) -> Vec<u8> {
    let png = crate::image::encode_png(w, h, px);
    match profile {
        None => png,
        Some(p) => {
            let mut body = b"ICC profile\0\0\x78\x9c".to_vec();
            body.extend_from_slice(&crate::deflate::deflate(p));
            body.extend_from_slice(&crate::deflate::adler(p).to_be_bytes());
            with_chunk(png, chunk(b"iCCP", &body))
        }
    }
}

/// An animated PNG file, built from one plain file per frame.
fn encode_apng(w: i32, h: i32, all: &[Rc<Vec<u32>>], delay: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut number = 0u32;
    // All frames must have the same kind of pixels, so one that is clear makes them all keep alpha.
    let clear = all.iter().any(|px| px.iter().any(|p| *p >> 24 != 255));
    for (k, px) in all.iter().enumerate() {
        let held;
        let px: &[u32] = if clear && !px.iter().any(|p| *p >> 24 != 255) {
            let mut v = px.to_vec();
            v[0] = v[0] & 0xffffff | 0xfe00_0000;
            held = v;
            &held
        } else {
            px
        };
        let one = crate::image::encode_png(w, h, px);
        if k == 0 {
            out.extend_from_slice(&one[..33]);
            let mut b = (all.len() as u32).to_be_bytes().to_vec();
            b.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&chunk(b"acTL", &b));
        }
        let mut b = Vec::new();
        for v in [number, w as u32, h as u32, 0, 0] {
            b.extend_from_slice(&v.to_be_bytes());
        }
        b.extend_from_slice(&(delay as u16).to_be_bytes());
        b.extend_from_slice(&1000u16.to_be_bytes());
        b.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&chunk(b"fcTL", &b));
        number += 1;
        let n = be32(&one, 33) as usize;
        let data = &one[41..41 + n];
        if k == 0 {
            out.extend_from_slice(&chunk(b"IDAT", data));
        } else {
            let mut b = number.to_be_bytes().to_vec();
            b.extend_from_slice(data);
            out.extend_from_slice(&chunk(b"fdAT", &b));
            number += 1;
        }
    }
    out.extend_from_slice(&chunk(b"IEND", b""));
    out
}

/// The picture's light as PQ numbers of 16 bits with BT.2020's primaries, and 4 numbers a pixel if it has alpha.
fn pq16(doc: &Doc, clear: bool) -> Vec<u16> {
    let flat = doc.flat_srgb();
    let q = |v: f32| (hdr::to_pq(v) * 65535.0 + 0.5) as u16;
    let mut out = Vec::with_capacity(flat.len() * 4);
    for (c, p) in hdr::light(&flat, doc.w, doc.h, doc.hdr.as_deref()).into_iter().zip(&flat) {
        out.extend(hdr::to_2020(c).map(q));
        if clear {
            out.push((*p >> 24) as u16 * 257);
        }
    }
    out
}

/// Writes a picture as the kind of file that `ext` names. `doc` must be refreshed.
pub fn save(doc: &Doc, ext: &str, o: &Options) -> Result<Vec<u8>, String> {
    guard(|| encode(doc, ext, o), "This picture can't be written in this format.")
}

fn encode(doc: &Doc, ext: &str, o: &Options) -> Result<Vec<u8>, String> {
    let (w, h) = (doc.w, doc.h);
    let (uw, uh) = (w as u32, h as u32);
    let px = &doc.composite;
    let clear = px.iter().any(|p| *p >> 24 != 255);
    let fail = |e: im::ImageError| format!("The picture can't be written: {}.", e);
    let icc = doc.profile.as_ref().map(|p| p.to_vec());
    let mut out = Vec::new();
    let rgba8 = im::ExtendedColorType::Rgba8;
    match ext {
        "png" | "apng" if o.frames && doc.layers.len() > 1 => {
            let c = Convert::new(&doc.profile, &None);
            let all: Vec<_> = doc.layers.iter().map(|l| {
                let mut px: Rc<Vec<u32>> = l.px.clone();
                if let Some(c) = &c {
                    c.pixels(Rc::<Vec<u32>>::make_mut(&mut px), w as usize);
                }
                px
            }).collect();
            return Ok(encode_apng(w, h, &all, o.delay as u32));
        }
        "png" | "apng" if o.range => {
            let raw: Vec<u8> = pq16(doc, clear).iter().flat_map(|v| v.to_ne_bytes()).collect();
            let kind = if clear { im::ExtendedColorType::Rgba16 } else { im::ExtendedColorType::Rgb16 };
            im::codecs::png::PngEncoder::new(&mut out).write_image(&raw, uw, uh, kind).map_err(fail)?;
            return Ok(with_chunk(out, chunk(b"cICP", &[9, 16, 0, 1])));
        }
        "png" | "apng" => return Ok(encode_png(w, h, px, &doc.profile)),
        "jpg" | "jpeg" | "jpe" | "jfif" => {
            let mut d = crate::jpeg::encode(w, h, px, o.quality as i32);
            if let Some(p) = &doc.profile {
                let parts: Vec<&[u8]> = p.chunks(65000).collect();
                let mut all = Vec::new();
                for (k, part) in parts.iter().enumerate() {
                    all.extend_from_slice(&[0xff, 0xe2]);
                    all.extend_from_slice(&(part.len() as u16 + 16).to_be_bytes());
                    all.extend_from_slice(b"ICC_PROFILE\0");
                    all.extend_from_slice(&[k as u8 + 1, parts.len() as u8]);
                    all.extend_from_slice(part);
                }
                d.splice(20..20, all);
            }
            return Ok(d);
        }
        "ora" => return Ok(crate::ora::encode(doc)),
        "psd" => return crate::psd::encode(doc),
        "hdr" | "exr" | "pfm" => {
            let flat = doc.flat_srgb();
            let light = hdr::light(&flat, w, h, doc.hdr.as_deref());
            if ext == "pfm" {
                out = format!("PF\n{} {}\n-1.0\n", w, h).into_bytes();
                for row in light.chunks(w as usize).rev() {
                    for v in row.iter().flatten() {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                }
            } else if ext == "hdr" {
                let px: Vec<im::Rgb<f32>> = light.into_iter().map(|c| im::Rgb(c.map(|v| v.max(0.0)))).collect();
                im::codecs::hdr::HdrEncoder::new(&mut out).encode(&px, w as usize, h as usize).map_err(fail)?;
            } else {
                let mut raw = Vec::with_capacity(light.len() * 16);
                for (c, p) in light.iter().zip(&flat) {
                    let a = (*p >> 24) as f32 / 255.0;
                    for v in [c[0] * a, c[1] * a, c[2] * a, a].iter().take(if clear { 4 } else { 3 }) {
                        raw.extend_from_slice(&v.to_ne_bytes());
                    }
                }
                let kind = if clear { im::ExtendedColorType::Rgba32F } else { im::ExtendedColorType::Rgb32F };
                let mut c = Cursor::new(Vec::new());
                im::codecs::openexr::OpenExrEncoder::new(&mut c).write_image(&raw, uw, uh, kind).map_err(fail)?;
                out = c.into_inner();
            }
            return Ok(out);
        }
        "jxl" => {
            use zune_core::{bit_depth::BitDepth, colorspace::{ColorCharacteristics, ColorSpace}, options::EncoderOptions};
            if w < 2 || h < 2 {
                return Err(String::from("A JPEG XL file needs at least 2 by 2 pixels."));
            }
            let space = if clear { ColorSpace::RGBA } else { ColorSpace::RGB };
            let e = |_| String::from("The picture can't be written as JPEG XL.");
            if o.range {
                let raw: Vec<u8> = pq16(doc, clear).iter().flat_map(|v| v.to_ne_bytes()).collect();
                let mut j = zune_jpegxl::JxlSimpleEncoder::new(&raw, EncoderOptions::new(w as usize, h as usize, space, BitDepth::Sixteen).set_intensity_target(10000.0));
                j.set_color_characteristics(ColorCharacteristics::PQ).set_color_primaries(bt2020());
                j.encode(&mut out).map_err(e)?;
            } else {
                let flat = doc.flat_srgb();
                let raw = if clear { bytes(&flat) } else { rgb(&flat) };
                zune_jpegxl::JxlSimpleEncoder::new(&raw, EncoderOptions::new(w as usize, h as usize, space, BitDepth::Eight)).encode(&mut out).map_err(e)?;
            }
            return Ok(out);
        }
        "webp" => {
            if w > 16383 || h > 16383 {
                return Err(String::from("A WebP file can't be larger than 16,383 pixels a side."));
            }
            let mut e = im::codecs::webp::WebPEncoder::new_lossless(&mut out);
            if let Some(p) = icc {
                let _ = e.set_icc_profile(p);
            }
            if clear { e.write_image(&bytes(px), uw, uh, rgba8) } else { e.write_image(&rgb(px), uw, uh, im::ExtendedColorType::Rgb8) }.map_err(fail)?;
            return Ok(out);
        }
        "tif" | "tiff" => {
            let mut c = Cursor::new(Vec::new());
            let mut e = im::codecs::tiff::TiffEncoder::new(&mut c);
            if let Some(p) = icc {
                let _ = e.set_icc_profile(p);
            }
            if clear { e.write_image(&bytes(px), uw, uh, rgba8) } else { e.write_image(&rgb(px), uw, uh, im::ExtendedColorType::Rgb8) }.map_err(fail)?;
            return Ok(c.into_inner());
        }
        _ => {}
    }
    // The rest can't hold a profile, so they get sRGB.
    let px = &doc.flat_srgb();
    match ext {
        "bmp" | "dib" => out = crate::image::encode_bmp(w, h, px),
        "dds" => out = crate::dds::encode(w, h, px, o.packed),
        "avif" => {
            // Identity would be exact but large. This is the picture's look at its quality.
            let e = ravif::Encoder::new().with_quality(o.quality.max(1.0)).with_alpha_quality(o.quality.max(1.0)).with_speed(7);
            let raw: Vec<rgb::RGBA<u8>> = px.iter().map(|p| rgb::RGBA { r: (*p >> 16) as u8, g: (*p >> 8) as u8, b: *p as u8, a: (*p >> 24) as u8 }).collect();
            out = e.encode_rgba(imgref::Img::new(&raw[..], w as usize, h as usize)).map_err(|e| format!("The picture can't be written: {}.", e))?.avif_file;
        }
        "gif" => {
            use im::codecs::gif::{GifEncoder, Repeat};
            if w > 65535 || h > 65535 {
                return Err(String::from("A GIF file can't be larger than 65,535 pixels a side."));
            }
            let mut e = GifEncoder::new_with_speed(&mut out, 10);
            let frame = |px: &[u32]| {
                // GIF knows clear and solid only.
                let raw: Vec<u8> = px.iter().flat_map(|p| [(*p >> 16) as u8, (*p >> 8) as u8, *p as u8, if *p >> 31 == 1 { 255 } else { 0 }]).collect();
                im::Frame::from_parts(im::RgbaImage::from_raw(uw, uh, raw).unwrap(), 0, 0, im::Delay::from_numer_denom_ms(o.delay as u32, 1))
            };
            if o.frames && doc.layers.len() > 1 {
                e.set_repeat(Repeat::Infinite).map_err(fail)?;
                let c = Convert::new(&doc.profile, &None);
                for l in &doc.layers {
                    let mut px: Rc<Vec<u32>> = l.px.clone();
                    if let Some(c) = &c {
                        c.pixels(Rc::<Vec<u32>>::make_mut(&mut px), w as usize);
                    }
                    e.encode_frame(frame(&px)).map_err(fail)?;
                }
            } else {
                e.encode_frame(frame(px)).map_err(fail)?;
            }
            drop(e);
        }
        "tga" => {
            if w > 65535 || h > 65535 {
                return Err(String::from("A TGA file can't be larger than 65,535 pixels a side."));
            }
            im::codecs::tga::TgaEncoder::new(&mut out).encode(&bytes(px), uw, uh, rgba8).map_err(fail)?;
        }
        "ico" => {
            let most = w.max(h);
            let mut all = Vec::new();
            for s in [16, 24, 32, 48, 64, 128, 256] {
                if s <= most || s == 16 {
                    let (nw, nh) = ((w * s / most).max(1), (h * s / most).max(1));
                    let small = crate::image::resize(px, w, h, nw, nh, true);
                    let mut full = vec![0u32; (s * s) as usize];
                    for y in 0..nh {
                        for x in 0..nw {
                            full[((y + (s - nh) / 2) * s + x + (s - nw) / 2) as usize] = small[(y * nw + x) as usize];
                        }
                    }
                    all.push(im::codecs::ico::IcoFrame::as_png(&bytes(&full), s as u32, s as u32, rgba8).map_err(fail)?);
                }
            }
            im::codecs::ico::IcoEncoder::new(&mut out).encode_images(&all).map_err(fail)?;
        }
        "qoi" => im::codecs::qoi::QoiEncoder::new(&mut out).write_image(&bytes(px), uw, uh, rgba8).map_err(fail)?,
        "ppm" | "pnm" => {
            out = format!("P6\n{} {}\n255\n", w, h).into_bytes();
            out.extend_from_slice(&rgb(px));
        }
        "ff" => {
            out = b"farbfeld".to_vec();
            out.extend_from_slice(&uw.to_be_bytes());
            out.extend_from_slice(&uh.to_be_bytes());
            for b in bytes(px) {
                out.extend_from_slice(&[b, b]);
            }
        }
        #[cfg(windows)]
        "jxr" | "wdp" | "hdp" => out = crate::wic::encode_jxr(w, h, px)?,
        _ => return Err(String::from("End the name with .png, .jpg, .ora, .psd, .webp or another format that Paint-Craft saves.")),
    }
    Ok(out)
}
fn bt2020() -> zune_core::colorspace::ColorPrimaries {
    use zune_core::colorspace::{ColorPrimaries, SingleColorPrimary};
    let at = |x, y| SingleColorPrimary { x, y, z: 0.0 };
    ColorPrimaries { red: at(0.708, 0.292), green: at(0.17, 0.797), blue: at(0.131, 0.046), white_point: at(0.3127, 0.329) }
}
