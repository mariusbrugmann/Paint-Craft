//! More adjustments and effects, beside the basic ones in `effects.rs`.

use crate::effects::{average, blur, clamp8, each, from_hsv, grey, hash, mapped, noise, pixel, sample, table, to_hsv, Input};
use crate::raster::{alpha, argb, blue, green, mix, over, red, with_alpha};

const TURN: f32 = 0.017_453_293;

/// Changes the three channels as numbers, and keeps alpha.
fn colors(i: &Input, f: impl Fn([f32; 3]) -> [f32; 3] + Sync) -> Vec<u32> {
    each(i, |_, _, c| {
        let v = f([red(c) as f32, green(c) as f32, blue(c) as f32]);
        argb(alpha(c), clamp8(v[0]), clamp8(v[1]), clamp8(v[2]))
    })
}
fn light(c: [f32; 3]) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}
/// From 0 at `a` to 1 at `b`, smoothly.
fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}
/// How far two hues are apart, in degrees.
fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    d.min(360.0 - d)
}
fn random(x: i32, y: i32, seed: i32) -> f32 {
    (hash(x, y, seed) & 65535) as f32 / 65535.0
}
/// Noise in several sizes, from 0 to 1.
fn cloud(x: f32, y: f32, seed: i32, n: i32) -> f32 {
    let (mut s, mut t, mut a, mut f) = (0.0f32, 0.0f32, 1.0f32, 1.0f32);
    for k in 0..n {
        s += noise(x * f + 17.3, y * f + 5.9, seed * 16 + k) * a;
        t += a;
        a *= 0.5;
        f *= 2.0;
    }
    s / t
}
/// The point in a jittered grid of cells that is nearest, how far it is, and how far the next one is.
fn cell(x: f32, y: f32, size: f32, seed: i32) -> ((f32, f32), f32, f32) {
    let (gx, gy) = ((x / size).floor() as i32, (y / size).floor() as i32);
    let mut best = ((x, y), f32::MAX, f32::MAX);
    for cy in gy - 1..=gy + 1 {
        for cx in gx - 1..=gx + 1 {
            let q = ((cx as f32 + random(cx, cy, seed)) * size, (cy as f32 + random(cx, cy, seed + 500)) * size);
            let d = (q.0 - x).hypot(q.1 - y);
            if d < best.1 {
                best = (q, d, best.1);
            } else if d < best.2 {
                best.2 = d;
            }
        }
    }
    best
}
/// A curve through values at evenly spread places from 0 to 255.
fn through(points: &[f32]) -> [u32; 256] {
    let n = points.len() - 1;
    let at = |k: i32| points[k.max(0).min(n as i32) as usize];
    table(|v| {
        let p = v / 255.0 * n as f32;
        let k = (p as i32).min(n as i32 - 1);
        let t = p - k as f32;
        let (a, b, c, d) = (at(k - 1), at(k), at(k + 1), at(k + 2));
        0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
    })
}
/// How often each brightness, or each value of a channel, is there.
fn count(i: &Input, f: impl Fn(u32) -> u32) -> ([u32; 256], u32) {
    let (mut t, mut n) = ([0u32; 256], 0);
    for y in i.area.y..i.area.bottom() {
        for x in i.area.x..i.area.right() {
            let c = pixel(i, x, y);
            if alpha(c) > 0 {
                t[f(c).min(255) as usize] += 1;
                n += 1;
            }
        }
    }
    (t, n)
}
/// How steep the brightness is across and down.
fn slope(i: &Input, x: i32, y: i32) -> (f32, f32) {
    let g = |dx: i32, dy: i32| grey(pixel(i, x + dx, y + dy));
    (g(1, -1) + 2.0 * g(1, 0) + g(1, 1) - g(-1, -1) - 2.0 * g(-1, 0) - g(-1, 1), g(-1, 1) + 2.0 * g(0, 1) + g(1, 1) - g(-1, -1) - 2.0 * g(0, -1) - g(1, -1))
}
/// Samples with the picture repeated in mirror image beyond its edges.
fn mirrored(i: &Input, x: f32, y: f32) -> u32 {
    let f = |v: f32, n: i32| {
        let n = (n - 1).max(1) as f32;
        let m = v.rem_euclid(n * 2.0);
        if m > n { n * 2.0 - m } else { m }
    };
    sample(i, f(x, i.w), f(y, i.h))
}

pub fn run(name: &str, v: &[f32], i: &Input) -> Option<Vec<u32>> {
    let (w, h) = (i.w, i.h);
    let p = |k: usize| if k < v.len() { v[k] } else { 0.0 };
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let small = w.min(h) as f32;
    let at = |x: i32, y: i32| (y * w + x) as usize;
    Some(match name {
        // Light.
        "Exposure" => {
            let k = (p(0) / 25.0).exp2();
            let t = table(|c| crate::hdr::from_linear((crate::hdr::to_linear(c / 255.0) * k + p(1) / 1000.0).max(0.0).min(1.0)) * 255.0);
            mapped(i, &t, &t, &t)
        }
        "Gamma" => {
            let t = |k: usize| table(|c| (c / 255.0).powf(100.0 / p(k).max(1.0)) * 255.0);
            mapped(i, &t(0), &t(1), &t(2))
        }
        "Tone Curve" => {
            let t = through(&[p(0), 64.0 + p(1), 128.0 + p(2), 191.0 + p(3), 255.0 + p(4)]);
            mapped(i, &t, &t, &t)
        }
        "Shadows / Highlights" => {
            let b = blur(i.px, w, h, p(2));
            each(i, |x, y, c| {
                let g = grey(b[at(x, y)]) / 255.0;
                let k = p(0) / 100.0 * (1.0 - step(0.0, 0.6, g)) - p(1) / 100.0 * step(0.4, 1.0, g);
                let f = |v: u32| {
                    let v = v as f32 / 255.0;
                    clamp8(v.powf((-k * 1.2).exp2()) * 255.0)
                };
                argb(alpha(c), f(red(c)), f(green(c)), f(blue(c)))
            })
        }
        "Clarity" => {
            let b = blur(i.px, w, h, p(1));
            each(i, |x, y, c| {
                let g = grey(c);
                // The middle tones get the most, so that nothing burns out.
                let k = (g - grey(b[at(x, y)])) * p(0) / 100.0 * (1.0 - (g / 127.5 - 1.0).powi(4));
                argb(alpha(c), clamp8(red(c) as f32 + k), clamp8(green(c) as f32 + k), clamp8(blue(c) as f32 + k))
            })
        }
        "Dehaze" => {
            // Haze lifts even the darkest channel, so that is what tells how much of it there is.
            let dark: Vec<u32> = i.px.iter().map(|c| { let m = red(*c).min(green(*c)).min(blue(*c)); argb(255, m, m, m) }).collect();
            let dark = blur(&dark, w, h, small / 40.0 + 2.0);
            let k = p(0) / 100.0;
            each(i, |x, y, c| {
                let t = (1.0 - k * 0.95 * (dark[at(x, y)] & 255) as f32 / 255.0).max(0.12);
                let f = |v: u32| clamp8((v as f32 - 245.0) / t + 245.0);
                argb(alpha(c), f(red(c)), f(green(c)), f(blue(c)))
            })
        }
        "Equalize" => {
            let (t, n) = count(i, |c| grey(c) as u32);
            let mut sum = 0;
            let map: Vec<f32> = t.iter().map(|v| { sum += v; sum as f32 * 255.0 / n.max(1) as f32 }).collect();
            each(i, |_, _, c| {
                let g = grey(c);
                let k = (map[g as usize] - g) * p(0) / 100.0;
                argb(alpha(c), clamp8(red(c) as f32 + k), clamp8(green(c) as f32 + k), clamp8(blue(c) as f32 + k))
            })
        }
        "Auto Contrast" => {
            let (t, n) = count(i, |c| grey(c) as u32);
            let cut = (n as f32 * p(0) / 1000.0) as u32;
            let find = |all: Vec<usize>| { let mut s = 0; all.into_iter().find(|k| { s += t[*k]; s > cut }).unwrap_or(0) as f32 };
            let (lo, hi) = (find((0..256).collect()), find((0..256).rev().collect()));
            let t = table(|c| if hi > lo { (c - lo) * 255.0 / (hi - lo) } else { c });
            mapped(i, &t, &t, &t)
        }
        // Colour.
        "Vibrance" => {
            let k = p(0) / 100.0;
            colors(i, |c| {
                let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
                // Dull colours get more than strong ones.
                let s = 1.0 + k * if k > 0.0 { (1.0 - (hi - lo) / hi.max(1.0)) * 1.5 } else { 1.0 };
                let g = light(c);
                c.map(|v| g + (v - g) * s)
            })
        }
        "Color Balance" => {
            colors(i, |c| {
                let g = light(c) / 255.0;
                let part = [1.0 - step(0.0, 0.66, g), 1.0 - (g * 2.0 - 1.0).powi(2), step(0.34, 1.0, g)];
                let mut out = c;
                for k in 0..3 {
                    out[k] += (0..3).map(|z| part[z] * p(z * 3 + k)).sum::<f32>() * 0.7;
                }
                let k = g * 255.0 - light(out);
                out.map(|v| v + k)
            })
        }
        "Channel Mixer" => colors(i, |c| {
            let f = |k: usize| (c[0] * p(k) + c[1] * p(k + 1) + c[2] * p(k + 2)) / 100.0;
            [f(0), f(3), f(6)]
        }),
        "Auto White Balance" => {
            // What is brightest is taken to be white.
            let mut top = [0.0f32; 3];
            for (k, f) in [red as fn(u32) -> u32, green, blue].into_iter().enumerate() {
                let (t, n) = count(i, f);
                let mut s = 0;
                top[k] = (0..256).rev().find(|v| { s += t[*v]; s > n / 50 }).unwrap_or(255).max(1) as f32;
            }
            let all = top[0].max(top[1]).max(top[2]);
            let k = p(0) / 100.0;
            colors(i, |c| [0, 1, 2].map(|n| c[n] * (1.0 + (all / top[n] - 1.0) * k)))
        }
        "Shift One Color" => each(i, |_, _, c| {
            let (hue, s, v) = to_hsv(c);
            let k = (1.0 - step(p(1) * 0.6, p(1), apart(hue, p(0)))) * step(0.02, 0.15, s);
            let q = from_hsv(hue + p(2), (s * (1.0 + p(3) / 100.0)).min(1.0), (v * (1.0 + p(4) / 100.0)).min(1.0));
            mix(c, with_alpha(q, alpha(c)), clamp8(k * 255.0))
        }),
        "Replace Color" => {
            let (a, b) = (i.primary, i.secondary);
            let most = p(0) * 4.42;
            each(i, |_, _, c| {
                let d = [red(c) as f32 - red(a) as f32, green(c) as f32 - green(a) as f32, blue(c) as f32 - blue(a) as f32];
                let far = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let k = 1.0 - step(most * (1.0 - p(1) / 100.0), most + 0.5, far);
                // The difference stays, so shading does too.
                let q = argb(alpha(c), clamp8(red(b) as f32 + d[0]), clamp8(green(b) as f32 + d[1]), clamp8(blue(b) as f32 + d[2]));
                mix(c, q, clamp8(k * 255.0))
            })
        }
        "Color to Transparency" => {
            let a = i.primary;
            let base = [red(a) as f32, green(a) as f32, blue(a) as f32];
            each(i, |_, _, c| {
                let v = [red(c) as f32, green(c) as f32, blue(c) as f32];
                let mut need = 0.0f32;
                for k in 0..3 {
                    let d = v[k] - base[k];
                    need = need.max(if d > 0.0 { d / (255.0 - base[k]) } else if d < 0.0 { -d / base[k] } else { 0.0 });
                }
                let need = (need * 100.0 / (100.0 - p(0)).max(1.0)).min(1.0);
                if need < 0.002 {
                    return with_alpha(c, 0);
                }
                let q = [0, 1, 2].map(|k| clamp8((v[k] - base[k]) / need + base[k]));
                argb(clamp8(alpha(c) as f32 * need), q[0], q[1], q[2])
            })
        }
        "Colorize" => each(i, |_, _, c| {
            let g = (grey(c) / 255.0 + p(2) / 100.0).max(0.0).min(1.0);
            let q = from_hsv(p(0), 1.0, 1.0);
            let q = if g < 0.5 { mix(0xff000000, q, clamp8(g * 510.0)) } else { mix(q, 0xffffffff, clamp8(g * 510.0 - 255.0)) };
            let n = clamp8(g * 255.0);
            with_alpha(mix(argb(255, n, n, n), q, clamp8(p(1) * 2.55)), alpha(c))
        }),
        "Photo Filter" => {
            let f = i.primary;
            colors(i, |c| {
                let k = p(0) / 100.0;
                let q = [c[0] * red(f) as f32 / 255.0, c[1] * green(f) as f32 / 255.0, c[2] * blue(f) as f32 / 255.0];
                let more = light(c) / light(q).max(1.0);
                [0, 1, 2].map(|n| c[n] + (q[n] * more.min(4.0) - c[n]) * k)
            })
        }
        "Split Toning" => {
            let (a, b) = (from_hsv(p(0), 1.0, 1.0), from_hsv(p(2), 1.0, 1.0));
            let tone = |c: u32| [red(c) as f32 - grey(c), green(c) as f32 - grey(c), blue(c) as f32 - grey(c)];
            let (a, b) = (tone(a), tone(b));
            colors(i, |c| {
                let g = light(c) / 255.0;
                let (s, t) = ((1.0 - step(0.0, 0.7, g)) * p(1) / 200.0, step(0.3, 1.0, g) * p(3) / 200.0);
                [0, 1, 2].map(|k| c[k] + a[k] * s + b[k] * t)
            })
        }
        "Solarize" => {
            let t = table(|c| if c > p(0) { 255.0 - c } else { c });
            mapped(i, &t, &t, &t)
        }
        "Gradient Map" => each(i, |_, _, c| with_alpha(mix(i.primary | 0xff00_0000, i.secondary | 0xff00_0000, clamp8(grey(c))), alpha(c))),
        "Swap Channels" => {
            let k = [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]][(p(0).round() as usize).max(1).min(5) - 1];
            colors(i, |c| [c[k[0]], c[k[1]], c[k[2]]])
        }
        "Grayscale Mixer" => colors(i, |c| [(c[0] * p(0) + c[1] * p(1) + c[2] * p(2)) / 100.0; 3]),
        "Keep One Color" => each(i, |_, _, c| {
            let (hue, s, _) = to_hsv(c);
            let k = (1.0 - step(p(1) * 0.7, p(1), apart(hue, p(0)))) * step(0.05, 0.2, s);
            let g = clamp8(grey(c));
            mix(argb(alpha(c), g, g, g), c, clamp8(k * 255.0))
        }),
        "Cross Process" => {
            let k = p(0) / 100.0;
            let r = table(|c| { let v = c / 255.0; c + (255.0 * step(0.0, 1.0, v) - c) * k });
            let g = table(|c| { let v = c / 255.0; c + (255.0 * step(-0.05, 0.98, v) * 0.98 - c) * k * 0.8 });
            let b = table(|c| c + (c * 0.7 + 40.0 - c) * k);
            mapped(i, &r, &g, &b)
        }
        "Faded Film" => {
            let k = p(0) / 100.0;
            colors(i, |c| {
                let g = light(c);
                [(0, 46.0, 232.0), (1, 40.0, 226.0), (2, 58.0, 210.0)].map(|(n, lo, hi)| { let v = g + (c[n] - g) * (1.0 - k * 0.3); v + (lo + v / 255.0 * (hi - lo) - v) * k })
            })
        }
        "Bleach Bypass" => {
            let k = p(0) / 100.0;
            colors(i, |c| {
                let g = light(c) / 255.0;
                c.map(|v| { let a = v / 255.0; let m = if g < 0.5 { 2.0 * a * g } else { 1.0 - 2.0 * (1.0 - a) * (1.0 - g) }; v + (m * 255.0 - v) * k })
            })
        }
        "Dither" => {
            let n = p(0).round().max(2.0) - 1.0;
            let size = p(1).round().max(1.0) as i32;
            const M: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
            each(i, |x, y, c| {
                let (x, y) = (x / size, y / size);
                let c = if size > 1 { with_alpha(pixel(i, x * size + size / 2, y * size + size / 2), alpha(c)) } else { c };
                let m = (M[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0;
                let f = |v: u32| clamp8((v as f32 / 255.0 * n + m).floor().min(n) * 255.0 / n);
                if p(2) >= 50.0 { argb(alpha(c), f(red(c)), f(green(c)), f(blue(c))) } else { let g = f(grey(c) as u32); argb(alpha(c), g, g, g) }
            })
        }
        // Artistic.
        "Stained Glass" => {
            let (s, lead) = (p(0).max(2.0), p(1));
            each(i, |x, y, c| {
                let q = cell(x as f32, y as f32, s, 3);
                let k = pixel(i, q.0 .0 as i32, q.0 .1 as i32);
                mix(with_alpha(k, alpha(c)), with_alpha(i.primary, alpha(c)), clamp8((lead - (q.2 - q.1)) * 128.0))
            })
        }
        "Pointillism" => {
            let s = p(0).max(2.0);
            each(i, |x, y, c| {
                let mut out = with_alpha(i.secondary, alpha(c));
                let (gx, gy) = ((x as f32 / s).floor() as i32, (y as f32 / s).floor() as i32);
                for layer in 0..3 {
                    for qy in gy - 1..=gy + 1 {
                        for qx in gx - 1..=gx + 1 {
                            let k = layer * 31 + 7;
                            let (px, py) = ((qx as f32 + random(qx, qy, k)) * s, (qy as f32 + random(qx, qy, k + 1)) * s);
                            let r = s * (0.35 + 0.3 * random(qx, qy, k + 2));
                            let t = (r - (px - x as f32).hypot(py - y as f32) + 0.5).max(0.0).min(1.0);
                            if t > 0.0 {
                                let v = pixel(i, px as i32, py as i32);
                                let j = |v: u32, n: i32| clamp8(v as f32 + (random(qx, qy, k + 3 + n) - 0.5) * p(1) * 1.5);
                                out = mix(out, argb(alpha(c), j(red(v), 0), j(green(v), 1), j(blue(v), 2)), clamp8(t * 255.0));
                            }
                        }
                    }
                }
                out
            })
        }
        "Linocut" => {
            let b = blur(i.px, w, h, 2.0);
            let s = p(0).max(2.0);
            each(i, |x, y, c| {
                let g = grey(b[at(x, y)]) / 255.0 * 1.1 + p(1) / 200.0;
                // Grooves that follow the brightness, and get wider where it's bright.
                let a = p(2) * TURN;
                let d = (x as f32 * a.sin() + y as f32 * a.cos()) / s + cloud(x as f32 / s / 6.0, y as f32 / s / 6.0, 5, 2) * 2.0;
                let t = (d - d.floor() - 0.5).abs() * 2.0;
                let k = ((g - t) * s * 0.5 + 0.5).max(0.0).min(1.0);
                with_alpha(mix(i.primary | 0xff00_0000, i.secondary | 0xff00_0000, clamp8(k * 255.0)), alpha(c))
            })
        }
        "Crosshatch" => {
            let s = p(0).max(2.0);
            each(i, |x, y, c| {
                let g = grey(c) / 255.0;
                let mut ink = 0.0f32;
                for (k, (a, b)) in [(1.0, 1.0), (1.0, -1.0), (0.0, 1.4), (1.4, 0.0)].into_iter().enumerate() {
                    if g < 0.86 - k as f32 * 0.21 {
                        let d = ((x as f32 * a + y as f32 * b) * 0.7 / s).rem_euclid(1.0);
                        ink = ink.max((p(1) / 2.0 - (d - 0.5).abs() * s + 0.5).max(0.0).min(1.0));
                    }
                }
                let paper = mix(0xffffffff, c | 0xff00_0000, clamp8(p(2) * 2.55));
                with_alpha(mix(paper, i.primary | 0xff00_0000, clamp8(ink * 235.0)), alpha(c))
            })
        }
        "Watercolor" => {
            let r = p(0).round().max(1.0) as i32;
            let flat = each(i, |x, y, c| {
                // The calmest of the four corners around a pixel gives its colour.
                let mut best = (f32::MAX, c);
                for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    let (mut s, mut q, mut n) = ([0.0f32; 3], 0.0f32, 0.0f32);
                    for dy in 0..=r {
                        for dx in 0..=r {
                            let v = pixel(i, x + dx * sx, y + dy * sy);
                            s[0] += red(v) as f32;
                            s[1] += green(v) as f32;
                            s[2] += blue(v) as f32;
                            q += grey(v) * grey(v);
                            n += 1.0;
                        }
                    }
                    let m = s.map(|v| v / n);
                    let spread = q / n - light(m) * light(m);
                    if spread < best.0 {
                        best = (spread, argb(alpha(c), clamp8(m[0]), clamp8(m[1]), clamp8(m[2])));
                    }
                }
                best.1
            });
            let j = Input { px: &flat, ..*i };
            each(&j, |x, y, c| {
                let (gx, gy) = slope(&j, x, y);
                let edge = (gx.hypot(gy) / 500.0).min(1.0) * p(1) / 100.0;
                let paper = (cloud(x as f32 / 3.0, y as f32 / 3.0, 9, 3) - 0.5) * p(2) * 0.8 + 8.0 * p(2) / 100.0;
                let f = |v: u32| clamp8(v as f32 * (1.0 - edge * 0.6) + paper);
                argb(alpha(c), f(red(c)), f(green(c)), f(blue(c)))
            })
        }
        "Comic" => {
            let soft = blur(i.px, w, h, 2.0);
            let n = (p(0).round() - 1.0).max(1.0);
            let j = Input { px: &soft, ..*i };
            each(i, |x, y, c| {
                let q = soft[at(x, y)];
                let (hue, s, v) = to_hsv(q);
                let q = from_hsv(hue, (s * 1.35).min(1.0), ((v * n).round() / n).max(0.08));
                let (gx, gy) = slope(&j, x, y);
                mix(with_alpha(q, alpha(c)), with_alpha(0, alpha(c)), clamp8((gx.hypot(gy) - 130.0 + p(1)) * p(1) / 15.0))
            })
        }
        "Halftone" => {
            let (s, a) = (p(0).max(2.0), p(1) * TURN);
            let (si, co) = a.sin_cos();
            each(i, |x, y, c| {
                let (u, q) = ((x as f32 * co + y as f32 * si) / s, (y as f32 * co - x as f32 * si) / s);
                let (mu, mq) = (u.floor() + 0.5, q.floor() + 0.5);
                let g = 1.0 - grey(pixel(i, ((mu * co - mq * si) * s) as i32, ((mu * si + mq * co) * s) as i32)) / 255.0;
                let d = (u - mu).hypot(q - mq);
                let k = ((g.sqrt() * 0.71 - d) * s + 0.5).max(0.0).min(1.0);
                with_alpha(mix(i.secondary | 0xff00_0000, i.primary | 0xff00_0000, clamp8(k * 255.0)), alpha(c))
            })
        }
        "Color Halftone" => {
            let s = p(0).max(2.0);
            each(i, |x, y, c| {
                let mut out = [255.0f32; 3];
                for (n, deg) in [15.0f32, 75.0, 0.0].into_iter().enumerate() {
                    let (si, co) = (deg * TURN).sin_cos();
                    let (u, q) = ((x as f32 * co + y as f32 * si) / s, (y as f32 * co - x as f32 * si) / s);
                    let (mu, mq) = (u.floor() + 0.5, q.floor() + 0.5);
                    let v = pixel(i, ((mu * co - mq * si) * s) as i32, ((mu * si + mq * co) * s) as i32);
                    let v = 1.0 - [red(v), green(v), blue(v)][n] as f32 / 255.0;
                    let k = ((v.sqrt() * 0.71 - (u - mu).hypot(q - mq)) * s + 0.5).max(0.0).min(1.0);
                    out[n] = 255.0 * (1.0 - k);
                }
                argb(alpha(c), clamp8(out[0]), clamp8(out[1]), clamp8(out[2]))
            })
        }
        // Blurs.
        "Box Blur" => {
            let r = p(0);
            let (nx, ny) = ((r * 2.0 + 1.0) as i32, (p(1) * 2.0 + 1.0) as i32);
            let one = each(i, |x, y, _| average(i, nx, |k| ((x + k - nx / 2) as f32, y as f32)));
            let j = Input { px: &one, ..*i };
            each(&j, |x, y, _| average(&j, ny, |k| (x as f32, (y + k - ny / 2) as f32)))
        }
        "Bokeh Blur" => {
            let r = p(0);
            let n = ((r * r * 1.2) as i32 + 1).min(160);
            each(i, |x, y, c| {
                // Points spread evenly over a disc. Bright ones weigh more, and so show as discs.
                let (mut s, mut all) = ([0.0f32; 4], 0.0f32);
                for k in 0..n {
                    let (a, d) = (k as f32 * 2.399_963, ((k as f32 + 0.5) / n as f32).sqrt() * r);
                    let q = pixel(i, (x as f32 + a.cos() * d).round() as i32, (y as f32 + a.sin() * d).round() as i32);
                    let e = 1.0 + (grey(q) / 255.0).powi(6) * p(1) * 0.3;
                    let m = e * alpha(q) as f32 / 255.0;
                    s[0] += m;
                    s[1] += red(q) as f32 * m;
                    s[2] += green(q) as f32 * m;
                    s[3] += blue(q) as f32 * m;
                    all += e;
                }
                if s[0] <= 0.0 { with_alpha(c, 0) } else { argb(clamp8(s[0] / all * 255.0), clamp8(s[1] / s[0]), clamp8(s[2] / s[0]), clamp8(s[3] / s[0])) }
            })
        }
        "Surface Blur" | "Reduce Noise" | "Soft Portrait" => {
            let r = p(0).round().max(1.0) as i32;
            let most = p(1).max(1.0) * if name == "Surface Blur" { 2.55 } else { 1.2 };
            let every = (r / 5).max(1);
            let out = each(i, |x, y, c| {
                let (mut s, mut n) = ([0.0f32; 3], 0.0f32);
                let mut dy = -r;
                while dy <= r {
                    let mut dx = -r;
                    while dx <= r {
                        let q = pixel(i, x + dx, y + dy);
                        let d = (red(q) as f32 - red(c) as f32).abs().max((green(q) as f32 - green(c) as f32).abs()).max((blue(q) as f32 - blue(c) as f32).abs());
                        let k = (1.0 - d / most).max(0.0) * alpha(q) as f32;
                        s[0] += red(q) as f32 * k;
                        s[1] += green(q) as f32 * k;
                        s[2] += blue(q) as f32 * k;
                        n += k;
                        dx += every;
                    }
                    dy += every;
                }
                if n <= 0.0 { c } else { argb(alpha(c), clamp8(s[0] / n), clamp8(s[1] / n), clamp8(s[2] / n)) }
            });
            if name != "Soft Portrait" {
                return Some(out);
            }
            let k = p(2) / 100.0;
            colors(&Input { px: &out, ..*i }, |c| [c[0] * (1.0 + 0.10 * k) + 6.0 * k, c[1] * (1.0 + 0.03 * k) + 3.0 * k, c[2] * (1.0 - 0.06 * k)])
        }
        "Tilt-Shift" | "Focus Point" => {
            let tilt = name == "Tilt-Shift";
            let (px, py) = if tilt { (cx, h as f32 * p(1) / 100.0) } else { (w as f32 * p(1) / 100.0, h as f32 * p(2) / 100.0) };
            let (sharp, a) = (p(if tilt { 2 } else { 3 }) / 100.0, if tilt { p(3) * TURN } else { 0.0 });
            let two = [blur(i.px, w, h, p(0) / 3.0), blur(i.px, w, h, p(0))];
            each(i, |x, y, c| {
                let (dx, dy) = (x as f32 - px, y as f32 - py);
                let d = if tilt { (dy * a.cos() - dx * a.sin()).abs() / h as f32 } else { dx.hypot(dy) / small };
                let t = step(sharp / 2.0, sharp / 2.0 + 0.3, d) * 2.0;
                let (m, l) = (two[0][at(x, y)], two[1][at(x, y)]);
                if t < 1.0 { mix(c, m, clamp8(t * 255.0)) } else { mix(m, l, clamp8((t - 1.0) * 255.0)) }
            })
        }
        "Fragment" => {
            let n = p(0).round().max(2.0) as i32;
            each(i, |x, y, _| average(i, n, |k| {
                let a = (p(2) + k as f32 * 360.0 / n as f32) * TURN;
                (x as f32 + a.cos() * p(1), y as f32 - a.sin() * p(1))
            }))
        }
        // Distortions.
        "Crystallize" => {
            let s = p(0).max(2.0);
            each(i, |x, y, _| {
                let q = cell(x as f32, y as f32, s, 11).0;
                average(i, 5, |k| (q.0 + [0.0, 1.0, -1.0, 0.0, 0.0][k as usize] * s / 5.0, q.1 + [0.0, 0.0, 0.0, 1.0, -1.0][k as usize] * s / 5.0))
            })
        }
        "Dents" => {
            let s = p(0).max(1.0);
            let seed = p(2) as i32;
            each(i, |x, y, _| {
                let (u, q) = (x as f32 / s, y as f32 / s);
                let (a, b) = (cloud(u, q, seed, 3) - 0.5, cloud(u + 91.0, q + 47.0, seed + 40, 3) - 0.5);
                mirrored(i, x as f32 + a * p(1) * 4.0, y as f32 + b * p(1) * 4.0)
            })
        }
        "Frosted Glass" => each(i, |x, y, _| {
            let (a, d) = (random(x, y, 21) * 6.2832, random(x, y, 22).sqrt() * p(0));
            pixel(i, (x as f32 + a.cos() * d).round() as i32, (y as f32 + a.sin() * d).round() as i32)
        }),
        "Tiny Planet" => each(i, |x, y, _| {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let d = dx.hypot(dy) / (small / 2.0) * 100.0 / p(0).max(1.0);
            let a = (dx.atan2(-dy) / 6.2832 + 0.5 + p(1) / 360.0).rem_euclid(1.0);
            let (sx, sy) = (a * (w - 1) as f32, (1.0 - d) * (h - 1) as f32);
            let q = sample(i, sx, sy.max(0.0));
            // The two ends of the picture meet, so they are blended.
            let near = 0.03;
            if a > 1.0 - near { mix(q, sample(i, 0.0, sy.max(0.0)), clamp8((a - 1.0 + near) / near * 255.0)) } else { q }
        }),
        "Polar Inversion" => each(i, |x, y, c| {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let d = dx.hypot(dy).max(0.5);
            let r = small / 2.0 * p(0) / 100.0;
            let t = r * r / (d * d);
            let q = mirrored(i, cx + dx * t, cy + dy * t);
            if t > 400.0 { c } else { q }
        }),
        "Glass Tiles" => {
            let s = p(0).max(2.0);
            let (si, co) = (p(2) * TURN).sin_cos();
            each(i, |x, y, _| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let (u, q) = (dx * co + dy * si, dy * co - dx * si);
                let k = p(1) / 100.0 * s * 0.5;
                let bend = |v: f32| { let t = (v / s).rem_euclid(1.0) * 2.0 - 1.0; v + t.powi(3) * k };
                let (u, q) = (bend(u), bend(q));
                mirrored(i, cx + u * co - q * si, cy + u * si + q * co)
            })
        }
        "Kaleidoscope" => {
            let n = p(0).round().max(2.0);
            each(i, |x, y, _| {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let part = 6.2832 / n;
                let a = (dy.atan2(dx) - p(1) * TURN).rem_euclid(part);
                let a = if a > part / 2.0 { part - a } else { a } + p(2) * TURN;
                let d = dx.hypot(dy) * 100.0 / p(3).max(1.0);
                mirrored(i, cx + a.cos() * d, cy + a.sin() * d)
            })
        }
        "Ripples" => {
            let (px, py) = (w as f32 * p(2) / 100.0, h as f32 * p(3) / 100.0);
            each(i, |x, y, _| {
                let (dx, dy) = (x as f32 - px, y as f32 - py);
                let d = dx.hypot(dy).max(0.01);
                let k = p(0) * (d * 6.2832 / p(1).max(1.0)).sin() / d;
                mirrored(i, x as f32 + dx * k, y as f32 + dy * k)
            })
        }
        "Glitch" => {
            let seed = p(2) as i32;
            each(i, |x, y, c| {
                let mut s = 0.0;
                for (k, size) in [(0, 37), (1, 13), (2, 5)] {
                    let row = (y + hash(k, 0, seed) as i32 % 37) / size;
                    if random(row, k, seed + 9) < p(0) / 250.0 {
                        s += (random(row, k, seed + 19) - 0.5) * p(1) * 2.0;
                    }
                }
                let f = |d: f32| pixel(i, (x as f32 + s + d).round() as i32, y);
                let d = if s == 0.0 { p(1) * 0.04 } else { p(1) * 0.15 };
                argb(alpha(c), red(f(d)), green(f(0.0)), blue(f(-d)))
            })
        }
        "Perspective" => each(i, |x, y, _| {
            let (u, q) = ((x as f32 + 0.5 - cx) / cx, (y as f32 + 0.5 - cy) / cy);
            let (a, b) = (p(0) / 125.0, p(1) / 125.0);
            let k = 1.0 + u * a + q * b;
            if k < 0.05 {
                return 0;
            }
            let z = (1.0 + a.abs().max(b.abs()) * p(2) / 100.0) / k;
            sample(i, cx + u * z * cx - 0.5, cy + q * z * cy - 0.5)
        }),
        "Mirror" => {
            let k = p(0).round() as i32;
            each(i, |x, y, _| {
                let (mx, my) = (w - 1 - x, h - 1 - y);
                let (x, y) = match k {
                    1 => (x.min(mx), y),
                    2 => (x.max(mx), y),
                    3 => (x, y.min(my)),
                    4 => (x, y.max(my)),
                    _ => (x.min(mx), y.min(my)),
                };
                pixel(i, x, y)
            })
        }
        "Offset" => {
            let (dx, dy) = ((w as f32 * p(0) / 100.0).round() as i32, (h as f32 * p(1) / 100.0).round() as i32);
            each(i, |x, y, _| pixel(i, (x - dx).rem_euclid(w), (y - dy).rem_euclid(h)))
        }
        // Noise.
        "Film Grain" => {
            let s = p(1).max(1.0) / 10.0;
            let seed = p(2) as i32;
            colorless(i, |x, y, g| {
                let n = noise(x as f32 / s, y as f32 / s, seed) + noise(x as f32 / s * 1.7, y as f32 / s * 1.7, seed + 1) - 1.0;
                n * p(0) * (1.2 - (g / 127.5 - 1.0).powi(2))
            })
        }
        "Remove Specks" => each(i, |x, y, c| {
            // A pixel that differs from all of its neighbours is a speck.
            let r = p(0).round().max(1.0) as i32;
            let mut all = [0u32; 16];
            for k in 0..16 {
                let a = k as f32 * 0.3927;
                all[k] = pixel(i, x + (a.cos() * (r as f32 + 0.5)).round() as i32, y + (a.sin() * (r as f32 + 0.5)).round() as i32);
            }
            let g = grey(c);
            all.sort_unstable_by(|a, b| grey(*a).partial_cmp(&grey(*b)).unwrap_or(std::cmp::Ordering::Equal));
            if g < grey(all[0]) - p(1) || g > grey(all[15]) + p(1) { with_alpha(all[8], alpha(c)) } else { c }
        }),
        // Photo.
        "Red Eye Removal" => each(i, |_, _, c| {
            let (r, o) = (red(c) as f32, (green(c) as f32 + blue(c) as f32) / 2.0);
            // Skin and orange have more green than an eye that shines red.
            let least = 2.6 - p(0) / 100.0 * 1.4;
            let k = step(least, least + 0.5, r / (green(c).max(blue(c)) as f32).max(1.0)) * step(30.0, 70.0, r);
            mix(c, argb(alpha(c), clamp8(o * (1.0 - p(1) / 200.0)), green(c), blue(c)), clamp8(k * 255.0))
        }),
        "High Pass" => {
            let b = blur(i.px, w, h, p(0));
            each(i, |x, y, c| {
                let q = b[at(x, y)];
                let f = |a: u32, b: u32| clamp8(128.0 + (a as f32 - b as f32) * p(1) / 100.0);
                argb(alpha(c), f(red(c), red(q)), f(green(c), green(q)), f(blue(c), blue(q)))
            })
        }
        "Old Photo" => {
            let k = p(0) / 100.0;
            each(i, |x, y, c| {
                let g = grey(c) * 0.82 + 30.0;
                let (dx, dy) = ((x as f32 - cx) / cx, (y as f32 - cy) / cy);
                let dark = 1.0 - (dx * dx + dy * dy) * 0.22 * k;
                let stain = (cloud(x as f32 / small * 5.0, y as f32 / small * 5.0, 4, 5) - 0.5) * 60.0 * p(1) / 100.0;
                let line = random(x, 0, 77);
                let scratch = if line < p(1) / 12000.0 && cloud(x as f32, y as f32 / 60.0, 8, 2) > 0.45 { 60.0 } else { 0.0 };
                let grain = (random(x, y, 3) - 0.5) * 26.0 * p(1) / 100.0;
                let v = (g + stain + scratch + grain) * dark;
                mix(c, argb(alpha(c), clamp8(v * 1.06 + 12.0), clamp8(v * 0.93 + 6.0), clamp8(v * 0.72)), clamp8(k * 255.0))
            })
        }
        "Chromatic Aberration" => each(i, |x, y, c| {
            let (dx, dy) = ((x as f32 - cx) / small * 2.0, (y as f32 - cy) / small * 2.0);
            let f = |s: f32| sample(i, (x as f32 + dx * s).max(0.0).min(w as f32 - 1.0), (y as f32 + dy * s).max(0.0).min(h as f32 - 1.0));
            argb(alpha(c), red(f(p(0))), green(c), blue(f(-p(0))))
        }),
        "Lens Distortion" => each(i, |x, y, _| {
            let far = cx.hypot(cy);
            let (dx, dy) = ((x as f32 - cx) / far, (y as f32 - cy) / far);
            let k = (1.0 + p(0) / 150.0 * (dx * dx + dy * dy)) * 100.0 / p(1).max(1.0);
            sample(i, cx + dx * k * far, cy + dy * k * far)
        }),
        // Pictures from nothing.
        "Julia Fractal" | "Mandelbrot Fractal" => {
            let julia = name == "Julia Fractal";
            let (zoom, most) = ((p(0) / 20.0).exp2(), p(3).round().max(8.0) as i32);
            let (fx, fy) = (p(1) / 100.0, p(2) / 100.0);
            each(i, |x, y, _| {
                let mut sum = [0.0f32; 3];
                for s in 0..4 {
                    let (ox, oy) = ([0.25, 0.75, 0.25, 0.75][s], [0.25, 0.25, 0.75, 0.75][s]);
                    let (u, q) = ((x as f32 + ox - cx) / small * 3.2 / zoom, (y as f32 + oy - cy) / small * 3.2 / zoom);
                    let (mut a, mut b, ka, kb) = if julia { (u, q, fx, fy) } else { (0.0, 0.0, u + fx, q + fy) };
                    let mut n = 0;
                    while n < most && a * a + b * b < 256.0 {
                        let t = a * a - b * b + ka;
                        b = 2.0 * a * b + kb;
                        a = t;
                        n += 1;
                    }
                    if n < most {
                        // The count without its steps.
                        let v = (n as f32 + 1.0 - (a * a + b * b).ln().max(1.0).ln() / 0.6931) * 0.12;
                        for (k, d) in [0.0f32, 0.6, 1.2].into_iter().enumerate() {
                            sum[k] += 127.5 - 127.5 * (v + d + p(4) * TURN).cos();
                        }
                    }
                }
                argb(255, clamp8(sum[0] / 4.0), clamp8(sum[1] / 4.0), clamp8(sum[2] / 4.0))
            })
        }
        "Turbulence" | "Marble" | "Wood" => {
            let s = p(0).max(1.0);
            let seed = p(2) as i32;
            each(i, |x, y, _| {
                let (u, q) = (x as f32 / s, y as f32 / s);
                let n = |k: i32| cloud(u, q, seed + k, 6);
                let v = match name {
                    "Turbulence" => {
                        let (mut t, mut a, mut f) = (0.0, 1.0f32, 1.0f32);
                        for k in 0..6 {
                            t += (noise(u * f + 3.1, q * f + 7.7, seed * 8 + k) - 0.5).abs() * a;
                            a *= 0.5;
                            f *= 2.0;
                        }
                        (t * p(1) / 75.0).min(1.0)
                    }
                    "Marble" => 0.5 + 0.5 * ((u * 2.0 + q * 1.2 + (n(0) - 0.5) * p(1) / 6.0) * 3.1416).sin().abs().powf(0.6) * 2.0 - 0.5,
                    _ => {
                        let d = (u - 0.3).hypot(q * 0.18 + 0.4) * 9.0 + (n(0) - 0.5) * p(1) / 12.0;
                        (d - d.floor()) * 0.75 + noise(x as f32 * 0.9, y as f32 * 0.04, seed) * 0.25
                    }
                };
                mix(i.primary, i.secondary, clamp8(v * 255.0))
            })
        }
        "Checkerboard" => {
            let s = p(0).round().max(1.0) as i32;
            each(i, |x, y, _| if (x / s + y / s) & 1 == 0 { i.primary } else { i.secondary })
        }
        "Grid" => {
            let (s, t) = (p(0).round().max(2.0) as i32, p(1).round() as i32);
            each(i, |x, y, c| if (x % s) < t || (y % s) < t { over(c, i.primary, clamp8(p(2) * 2.55)) } else { c })
        }
        "Stripes" => {
            let (si, co) = (p(1) * TURN).sin_cos();
            let s = p(0).max(1.0);
            each(i, |x, y, _| {
                let d = (x as f32 * co + y as f32 * si).rem_euclid(s * 2.0);
                let k = (d.min(s * 2.0 - d) - s / 2.0 + 0.5).max(0.0).min(1.0);
                mix(i.primary, i.secondary, clamp8(k * 255.0))
            })
        }
        "Cells" => {
            let s = p(0).max(2.0);
            each(i, |x, y, _| {
                let q = cell(x as f32, y as f32, s, p(2) as i32);
                let v = if p(1) >= 50.0 { (q.2 - q.1) / s * 1.6 } else { q.1 / s };
                mix(i.primary, i.secondary, clamp8(v.min(1.0) * 255.0))
            })
        }
        "Starfield" => {
            let s = 14.0;
            let seed = p(2) as i32;
            each(i, |x, y, c| {
                let (gx, gy) = (x / s as i32, y / s as i32);
                let mut v = 0.0f32;
                for qy in gy - 1..=gy + 1 {
                    for qx in gx - 1..=gx + 1 {
                        if random(qx, qy, seed) < p(0) / 200.0 {
                            let (px, py) = ((qx as f32 + random(qx, qy, seed + 1)) * s, (qy as f32 + random(qx, qy, seed + 2)) * s);
                            let bright = random(qx, qy, seed + 3).powi(4) * p(1) / 12.0 + 0.4;
                            let d2 = (px - x as f32).powi(2) + (py - y as f32).powi(2);
                            v += bright * (-d2 / (0.5 + bright * 0.5)).exp() * 1.3;
                        }
                    }
                }
                let v = clamp8(v * 255.0);
                over(c, argb(v, 255, 255, 255), 255)
            })
        }
        "Sun Rays" => {
            let (px, py) = (w as f32 * p(0) / 100.0, h as f32 * p(1) / 100.0);
            let long = (w as f32).hypot(h as f32);
            each(i, |x, y, c| {
                let (dx, dy) = (x as f32 - px, y as f32 - py);
                let a = dy.atan2(dx);
                // Sampled around a circle, so that the rays meet without a seam.
                let n = p(3) / 6.0;
                let v = cloud(a.cos() * n + 40.0, a.sin() * n + 40.0, 6, 3);
                let d = dx.hypot(dy) / long;
                let k = (step(0.42, 0.75, v) * (1.0 - d).max(0.0).powi(2) + (-d * d * 90.0).exp() * 0.9) * p(2) / 100.0;
                let f = |a: u32, b: f32| clamp8(255.0 - (255.0 - a as f32) * (1.0 - (k * b).min(1.0)));
                argb(alpha(c), f(red(c), 1.0), f(green(c), 0.93), f(blue(c), 0.74))
            })
        }
        "Spotlight" => {
            let (px, py) = (w as f32 * p(0) / 100.0, h as f32 * p(1) / 100.0);
            let r = small * p(2) / 100.0;
            each(i, |x, y, c| {
                let d = (x as f32 - px).hypot(y as f32 - py) / r.max(1.0);
                let k = 1.0 - step(1.0 - p(4) / 100.0, 1.001, d);
                let f = |v: u32| clamp8(v as f32 * (1.0 - p(3) / 100.0 + k * (p(3) / 100.0 + 0.15)));
                argb(alpha(c), f(red(c)), f(green(c)), f(blue(c)))
            })
        }
        // Styles.
        "Bevel" => {
            let shape: Vec<u32> = i.px.iter().map(|c| argb(255, alpha(*c), alpha(*c), alpha(*c))).collect();
            let b = blur(&shape, w, h, p(0) * 2.0);
            let j = Input { px: &b, ..*i };
            let (s, k) = (p(1) * TURN).sin_cos();
            each(i, |x, y, c| {
                let (gx, gy) = slope(&j, x, y);
                let v = (gy * s - gx * k) * p(2) / 100.0 * p(0).sqrt() * 0.9;
                if v > 0.0 { mix(c, with_alpha(0xffffff, alpha(c)), clamp8(v)) } else { mix(c, with_alpha(0, alpha(c)), clamp8(-v)) }
            })
        }
        "Inner Shadow" => {
            let (dx, dy) = (p(0).round() as i32, p(1).round() as i32);
            let holes: Vec<u32> = i.px.iter().map(|c| (255 - alpha(*c)) << 24).collect();
            let b = blur(&holes, w, h, p(2) * 2.0);
            each(i, |x, y, c| {
                let (sx, sy) = (x - dx, y - dy);
                let a = if sx < 0 || sy < 0 || sx >= w || sy >= h { 255 } else { alpha(b[at(sx, sy)]) };
                mix(c, with_alpha(i.primary, alpha(c)), clamp8(a as f32 * p(3) / 100.0))
            })
        }
        "Outer Glow" => {
            let shape: Vec<u32> = i.px.iter().map(|c| c & 0xff00_0000).collect();
            let b = blur(&shape, w, h, p(0) * 2.0);
            each(i, |x, y, c| over(with_alpha(i.primary, clamp8(alpha(b[at(x, y)]) as f32 * p(1) / 50.0)), c, 255))
        }
        "Feather Edges" => {
            let shape: Vec<u32> = (0..i.px.len()).map(|k| i.px[k] & 0xff00_0000).collect();
            let b = blur(&shape, w, h, p(0) * 2.0);
            each(i, |x, y, c| {
                // The blur is half at an edge, so its upper half falls to nothing there.
                let a = (alpha(b[at(x, y)]) as f32 * 2.0 - 255.0).max(0.0);
                let edge = if p(1) >= 50.0 { x.min(y).min(w - 1 - x).min(h - 1 - y) as f32 / p(0).max(0.5) } else { 1.0 };
                with_alpha(c, (clamp8(a).min(alpha(c)) as f32 * edge.min(1.0)) as u32)
            })
        }
        "Neon Edges" => {
            let edges = each(i, |x, y, c| {
                let (gx, gy) = slope(i, x, y);
                let (hue, s, _) = to_hsv(c);
                with_alpha(from_hsv(hue, (s + 0.45).min(1.0), (gx.hypot(gy) * p(0) / 40000.0).min(1.0)), 255)
            });
            let b = blur(&edges, w, h, p(1));
            each(i, |x, y, c| {
                let (e, g) = (edges[at(x, y)], b[at(x, y)]);
                let f = |a: u32, b: u32| (a + b * 2).min(255);
                argb(alpha(c), f(red(e), red(g)), f(green(e), green(g)), f(blue(e), blue(g)))
            })
        }
        "Scan Lines" => {
            let n = p(0).round().max(1.0) as i32;
            each(i, |x, y, c| {
                let k = if (y / n) & 1 == 1 { 1.0 - p(1) / 100.0 } else { 1.0 };
                let tint = |m: i32| if x % 3 == m { 1.0 + p(2) / 250.0 } else { 1.0 - p(2) / 250.0 };
                argb(alpha(c), clamp8(red(c) as f32 * k * tint(0)), clamp8(green(c) as f32 * k * tint(1)), clamp8(blue(c) as f32 * k * tint(2)))
            })
        }
        "Relief" => {
            let (s, k) = (p(0) * TURN).sin_cos();
            each(i, |x, y, c| {
                let (gx, gy) = slope(i, x, y);
                let v = (gy * s - gx * k) * p(1) / 400.0;
                argb(alpha(c), clamp8(red(c) as f32 + v), clamp8(green(c) as f32 + v), clamp8(blue(c) as f32 + v))
            })
        }
        "Contour Lines" => {
            let b = blur(i.px, w, h, p(1));
            let n = p(0).max(1.0);
            let level = |x: i32, y: i32| (grey(b[at(x.min(w - 1), y.min(h - 1))]) * n / 256.0).floor();
            each(i, |x, y, c| {
                let k = level(x, y);
                let line = k != level(x + 1, y) || k != level(x, y + 1);
                if line { with_alpha(i.primary, alpha(c)) } else { mix(with_alpha(i.secondary, alpha(c)), c, clamp8(p(2) * 2.55)) }
            })
        }
        _ => return None,
    })
}

/// Adds the same to all channels.
fn colorless(i: &Input, f: impl Fn(i32, i32, f32) -> f32 + Sync) -> Vec<u32> {
    each(i, |x, y, c| {
        let k = f(x, y, grey(c));
        argb(alpha(c), clamp8(red(c) as f32 + k), clamp8(green(c) as f32 + k), clamp8(blue(c) as f32 + k))
    })
}
