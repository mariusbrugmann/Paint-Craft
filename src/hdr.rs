//! High dynamic range. Layers hold 8 bits a channel, so an HDR picture is tone mapped as it opens. Its
//! full-range pixels are kept beside the layers: the mapping can be changed later, and saving to an HDR
//! format writes every pixel that wasn't painted over as it was, and undoes the mapping for the others.

use crate::raster::{argb, blue, green, red};

/// Light on a linear scale with sRGB's primaries, where 1 is the white of an ordinary picture.
pub struct Light {
    pub w: i32,
    pub h: i32,
    pub px: Vec<[f32; 3]>,
    pub alpha: Option<Vec<u8>>,
    pub peak: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Tone {
    /// In stops.
    pub exposure: f32,
    /// How much room the brightest parts get, from 0 to 100.
    pub highlights: f32,
}

pub const TONE: Tone = Tone { exposure: 0.0, highlights: 50.0 };

/// The nits of diffuse white in PQ pictures, as ITU-R BT.2408 has it.
pub const WHITE: f32 = 203.0;

pub fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
pub fn from_linear(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}
pub fn from_pq(v: f32) -> f32 {
    let p = v.max(0.0).min(1.0).powf(1.0 / 78.84375);
    let n = ((p - 0.8359375).max(0.0) / (18.851_562 - 18.6875 * p)).powf(1.0 / 0.159_301_76);
    n * 10000.0 / WHITE
}
pub fn to_pq(v: f32) -> f32 {
    let y = (v * WHITE / 10000.0).max(0.0).min(1.0).powf(0.159_301_76);
    ((0.8359375 + 18.851_562 * y) / (1.0 + 18.6875 * y)).powf(78.84375)
}
/// HLG for a display of 1000 nits, where 75 % is diffuse white.
pub fn from_hlg(c: [f32; 3]) -> [f32; 3] {
    let f = |v: f32| if v <= 0.5 { v * v / 3.0 } else { (((v - 0.559_910_7) / 0.178_832_77).exp() + 0.284_668_92) / 12.0 };
    let s = [f(c[0]), f(c[1]), f(c[2])];
    let y = (0.2627 * s[0] + 0.678 * s[1] + 0.0593 * s[2]).max(1.0e-6).powf(0.2) * 1000.0 / WHITE;
    [s[0] * y, s[1] * y, s[2] * y]
}
fn times(m: &[f32; 9], c: [f32; 3]) -> [f32; 3] {
    [m[0] * c[0] + m[1] * c[1] + m[2] * c[2], m[3] * c[0] + m[4] * c[1] + m[5] * c[2], m[6] * c[0] + m[7] * c[1] + m[8] * c[2]]
}
/// From the primaries that a file's code point names (9 for BT.2020, 11 and 12 for P3) to sRGB's.
pub fn primaries(code: u32, c: [f32; 3]) -> [f32; 3] {
    match code {
        9 => times(&[1.660_491, -0.587_641_1, -0.072_849_9, -0.124_550_5, 1.132_899_9, -0.008_349_4, -0.018_150_8, -0.100_578_9, 1.118_729_7], c),
        11 | 12 => times(&[1.224_940_2, -0.224_940_2, 0.0, -0.042_056_9, 1.042_056_9, 0.0, -0.019_637_6, -0.078_636_1, 1.098_273_5], c),
        _ => c,
    }
}
pub fn to_2020(c: [f32; 3]) -> [f32; 3] {
    times(&[0.627_403_9, 0.329_283, 0.043_313_1, 0.069_097_3, 0.919_540_4, 0.011_362_3, 0.016_391_4, 0.088_013_3, 0.895_595_3], c)
}

struct Curve {
    gain: f32,
    knee: f32,
    top: f32,
}

impl Curve {
    fn new(t: Tone, peak: f32) -> Curve {
        let gain = t.exposure.exp2();
        let knee = 1.0 - 0.8 * t.highlights / 100.0;
        Curve { gain, knee, top: if knee > 0.999 { 0.0 } else { (peak * gain - knee) / (1.0 - knee) } }
    }
    /// Leaves what is darker than the knee alone, and rolls the rest off so that the peak ends at 1.
    fn map(&self, v: f32) -> f32 {
        let v = v * self.gain;
        if v <= self.knee || self.top <= 1.0 {
            return v.max(0.0).min(1.0);
        }
        let t = (v - self.knee) / (1.0 - self.knee);
        (self.knee + (1.0 - self.knee) * t * (1.0 + t / (self.top * self.top)) / (1.0 + t)).min(1.0)
    }
    fn back(&self, y: f32) -> f32 {
        if y <= self.knee || self.top <= 1.0 {
            return y / self.gain;
        }
        // t²/T² + t (1 - u) - u = 0
        let u = (y - self.knee) / (1.0 - self.knee);
        let (a, b) = (1.0 / (self.top * self.top), 1.0 - u);
        let t = (-b + (b * b + 4.0 * a * u).sqrt()) / (2.0 * a);
        (self.knee + (1.0 - self.knee) * t) / self.gain
    }
}

impl Light {
    pub fn new(w: i32, h: i32, mut px: Vec<[f32; 3]>, alpha: Option<Vec<u8>>) -> Light {
        let mut peak = 0.0f32;
        for p in px.iter_mut() {
            for v in p.iter_mut() {
                if !v.is_finite() {
                    *v = 0.0;
                }
                peak = peak.max(*v);
            }
        }
        Light { w, h, px, alpha, peak }
    }

    pub fn map(&self, t: Tone) -> Vec<u32> {
        let c = Curve::new(t, self.peak);
        // The curve as a table over the square root, which spreads the dark values.
        let most = (self.peak * 1.0001).max(1.0e-6);
        const N: usize = 8191;
        let table: Vec<u8> = (0..=N)
            .map(|i| {
                let r = i as f32 / N as f32;
                (from_linear(c.map(r * r * most)) * 255.0 + 0.5) as u8
            })
            .collect();
        let mut out = vec![0u32; self.px.len()];
        let w = self.w as usize;
        crate::par::rows(&mut out, w, |y, row| {
            for (x, d) in row.iter_mut().enumerate() {
                let p = self.px[y * w + x];
                let f = |v: f32| table[((v.max(0.0) / most).sqrt() * N as f32 + 0.5) as usize] as u32;
                let a = self.alpha.as_ref().map(|a| a[y * w + x] as u32).unwrap_or(255);
                *d = argb(a, f(p[0]), f(p[1]), f(p[2]));
            }
        });
        out
    }
}

/// An HDR picture's pixels, how they are mapped, and what they look like so.
pub struct Source {
    pub light: std::rc::Rc<Light>,
    pub tone: Tone,
    pub shown: std::rc::Rc<Vec<u32>>,
}

impl Source {
    /// The same for a picture whose pixels moved: `from` tells where each comes from, which may be outside.
    pub fn moved(&self, w: i32, h: i32, from: impl Fn(i32, i32) -> (i32, i32)) -> Source {
        let l = &self.light;
        let n = (w * h) as usize;
        let (mut px, mut alpha, mut shown) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = from(x, y);
                if sx >= 0 && sy >= 0 && sx < l.w && sy < l.h {
                    let i = (sy * l.w + sx) as usize;
                    px.push(l.px[i]);
                    alpha.push(l.alpha.as_ref().map_or(255, |a| a[i]));
                    shown.push(self.shown[i]);
                } else {
                    px.push([0.0; 3]);
                    alpha.push(0);
                    shown.push(0);
                }
            }
        }
        let alpha = if alpha.iter().all(|a| *a == 255) { None } else { Some(alpha) };
        Source { light: std::rc::Rc::new(Light { w, h, px, alpha, peak: l.peak }), tone: self.tone, shown: std::rc::Rc::new(shown) }
    }
}

/// The light of a flat sRGB picture.
pub fn light(px: &[u32], w: i32, h: i32, from: Option<&Source>) -> Vec<[f32; 3]> {
    let from = from.filter(|s| s.light.w == w && s.light.h == h);
    let curve = from.map(|s| Curve::new(s.tone, s.light.peak));
    let table: Vec<f32> = (0..256)
        .map(|v| {
            let l = to_linear(v as f32 / 255.0);
            curve.as_ref().map(|c| c.back(l)).unwrap_or(l)
        })
        .collect();
    px.iter()
        .enumerate()
        .map(|(i, p)| match from {
            Some(s) if s.shown[i] == *p => s.light.px[i],
            _ => [table[red(*p) as usize], table[green(*p) as usize], table[blue(*p) as usize]],
        })
        .collect()
}
