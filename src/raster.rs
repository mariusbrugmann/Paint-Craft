//! The software rasteriser. Everything on screen, the logo included, is drawn by this file.
//! A pixel is `0xAARRGGBB` with straight alpha, which is also X11's byte order.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn empty() -> Rect {
        Rect { x: 0, y: 0, w: 0, h: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }
    pub fn inset(&self, by: i32) -> Rect {
        Rect::new(self.x + by, self.y + by, self.w - by * 2, self.h - by * 2)
    }
    pub fn intersect(&self, o: &Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let w = self.right().min(o.right()) - x;
        let h = self.bottom().min(o.bottom()) - y;
        if w <= 0 || h <= 0 { Rect::empty() } else { Rect::new(x, y, w, h) }
    }
    pub fn union(&self, o: &Rect) -> Rect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        Rect::new(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }
}

pub fn argb(a: u32, r: u32, g: u32, b: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}
pub fn alpha(c: u32) -> u32 {
    c >> 24
}
pub fn red(c: u32) -> u32 {
    (c >> 16) & 255
}
pub fn green(c: u32) -> u32 {
    (c >> 8) & 255
}
pub fn blue(c: u32) -> u32 {
    c & 255
}
pub fn with_alpha(c: u32, a: u32) -> u32 {
    (c & 0x00ff_ffff) | (a << 24)
}
pub fn div255(v: u32) -> u32 {
    let t = v + 128;
    (t + (t >> 8)) >> 8
}
/// Mixes two colours, `t` from 0 (all `a`) to 255 (all `b`).
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    let s = 255 - t;
    argb(
        div255(alpha(a) * s + alpha(b) * t),
        div255(red(a) * s + red(b) * t),
        div255(green(a) * s + green(b) * t),
        div255(blue(a) * s + blue(b) * t),
    )
}
/// Source-over onto an opaque pixel.
pub fn over_opaque(dst: u32, src: u32, cover: u32) -> u32 {
    let a = div255(alpha(src) * cover);
    if a == 0 {
        return dst;
    }
    if a == 255 {
        return src;
    }
    let s = 255 - a;
    let rb = (dst & 0x00ff_00ff) * s + (src & 0x00ff_00ff) * a + 0x0080_0080;
    let rb = ((rb + ((rb >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff;
    let g = div255(green(dst) * s + green(src) * a);
    0xff00_0000 | rb | (g << 8)
}
/// Source-over with straight alpha on both sides.
pub fn over(dst: u32, src: u32, cover: u32) -> u32 {
    let sa = div255(alpha(src) * cover);
    if sa == 0 {
        return dst;
    }
    let da = alpha(dst);
    if da == 255 {
        return over_opaque(dst, src, cover);
    }
    if sa == 255 || da == 0 {
        return with_alpha(src, sa);
    }
    let keep = div255(da * (255 - sa));
    let oa = sa + keep;
    let ch = |s: u32, d: u32| (s * sa + d * keep + oa / 2) / oa;
    argb(oa, ch(red(src), red(dst)), ch(green(src), green(dst)), ch(blue(src), blue(dst)))
}

/// What a shape is filled with.
#[derive(Clone, Copy)]
pub enum Paint {
    Solid(u32),
    /// From one point and colour to another.
    Linear(f32, f32, u32, f32, f32, u32),
}

impl Paint {
    fn at(&self, x: i32, y: i32) -> u32 {
        match *self {
            Paint::Solid(c) => c,
            Paint::Linear(x0, y0, c0, x1, y1, c1) => {
                let dx = x1 - x0;
                let dy = y1 - y0;
                let len = (dx * dx + dy * dy).max(0.0001);
                let t = ((x as f32 + 0.5 - x0) * dx + (y as f32 + 0.5 - y0) * dy) / len;
                mix(c0, c1, (t.max(0.0).min(1.0) * 255.0) as u32)
            }
        }
    }
}

/// Outlines made of straight pieces. Curves are flattened as they are added.
#[derive(Clone)]
pub struct Path {
    pub contours: Vec<Vec<(f32, f32)>>,
}

impl Path {
    pub fn new() -> Path {
        Path { contours: Vec::new() }
    }
    pub fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(vec![(x, y)]);
    }
    pub fn line_to(&mut self, x: f32, y: f32) {
        if self.contours.is_empty() {
            self.move_to(x, y);
            return;
        }
        let last = self.contours.len() - 1;
        self.contours[last].push((x, y));
    }
    pub fn current(&self) -> (f32, f32) {
        match self.contours.last() {
            Some(c) => match c.last() {
                Some(p) => *p,
                None => (0.0, 0.0),
            },
            None => (0.0, 0.0),
        }
    }
    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (sx, sy) = self.current();
        let c1 = (sx + (cx - sx) * 2.0 / 3.0, sy + (cy - sy) * 2.0 / 3.0);
        let c2 = (x + (cx - x) * 2.0 / 3.0, y + (cy - y) * 2.0 / 3.0);
        self.cubic_to(c1.0, c1.1, c2.0, c2.1, x, y);
    }
    pub fn cubic_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (sx, sy) = self.current();
        let rough = (ax - sx).abs() + (ay - sy).abs() + (bx - ax).abs() + (by - ay).abs() + (x - bx).abs() + (y - by).abs();
        let n = ((rough * 2.0).sqrt() as i32).max(4).min(64);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (p, q, r, s) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.line_to(p * sx + q * ax + r * bx + s * x, p * sy + q * ay + r * by + s * y);
        }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.contours.push(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]);
    }
    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let r = r.min(w / 2.0).min(h / 2.0);
        if r <= 0.0 {
            self.rect(x, y, w, h);
            return;
        }
        let k = r * 0.44772;
        self.move_to(x + r, y);
        self.line_to(x + w - r, y);
        self.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
        self.line_to(x + w, y + h - r);
        self.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
        self.line_to(x + r, y + h);
        self.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
        self.line_to(x, y + r);
        self.cubic_to(x, y + k, x + k, y, x + r, y);
    }
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) {
        let n = ((rx.max(ry).max(1.0)).sqrt() * 8.0) as i32 + 8;
        let mut c = Vec::new();
        for i in 0..n {
            let t = i as f32 / n as f32 * 6.2831855;
            c.push((cx + rx * t.cos(), cy + ry * t.sin()));
        }
        self.contours.push(c);
    }
    pub fn transform(&self, scale: f32, dx: f32, dy: f32) -> Path {
        let mut out = Path::new();
        for c in &self.contours {
            let mut moved = Vec::with_capacity(c.len());
            for p in c {
                moved.push((p.0 * scale + dx, p.1 * scale + dy));
            }
            out.contours.push(moved);
        }
        out
    }
    /// The outline of a round pen drawn along this path.
    pub fn stroke(&self, width: f32, closed: bool) -> Path {
        let mut out = Path::new();
        let r = width / 2.0;
        for c in &self.contours {
            let n = c.len();
            for i in 0..n {
                let a = c[i];
                if n == 1 || width > 1.2 {
                    out.ellipse(a.0, a.1, r, r);
                }
                if i + 1 == n && !closed {
                    break;
                }
                let b = c[(i + 1) % n];
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = (dx * dx + dy * dy).sqrt();
                if len < 0.001 {
                    continue;
                }
                let (nx, ny) = (-dy / len * r, dx / len * r);
                // The same way round as `ellipse`, so that overlaps add up and don't cancel.
                out.contours.push(vec![(a.0 - nx, a.1 - ny), (b.0 - nx, b.1 - ny), (b.0 + nx, b.1 + ny), (a.0 + nx, a.1 + ny)]);
            }
        }
        out
    }
    pub fn bounds(&self) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (1.0e9f32, 1.0e9f32, -1.0e9f32, -1.0e9f32);
        for c in &self.contours {
            for p in c {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
        }
        if x1 < x0 {
            return Rect::empty();
        }
        let x = x0.max(-1.0e6).floor() as i32;
        let y = y0.max(-1.0e6).floor() as i32;
        Rect::new(x, y, x1.min(1.0e6).ceil() as i32 - x + 1, y1.min(1.0e6).ceil() as i32 - y + 1)
    }

    /// Reads an SVG path: M L H V C Q Z, absolute or relative.
    pub fn from_svg(text: &str) -> Path {
        let mut path = Path::new();
        let b = text.as_bytes();
        let mut i = 0usize;
        let mut op = b'M';
        let (mut cx, mut cy) = (0.0f32, 0.0f32);
        let (mut sx, mut sy) = (0.0f32, 0.0f32);
        loop {
            while i < b.len() && (b[i] == b' ' || b[i] == b',' || b[i] == b'\n') {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            if b[i].is_ascii_alphabetic() {
                op = b[i];
                i += 1;
                if op == b'Z' || op == b'z' {
                    cx = sx;
                    cy = sy;
                    path.line_to(cx, cy);
                    continue;
                }
            }
            let need = match op.to_ascii_uppercase() {
                b'H' | b'V' => 1,
                b'C' => 6,
                b'Q' => 4,
                _ => 2,
            };
            let mut v = [0.0f32; 6];
            for k in 0..need {
                while i < b.len() && (b[i] == b' ' || b[i] == b',' || b[i] == b'\n') {
                    i += 1;
                }
                let start = i;
                if i < b.len() && b[i] == b'-' {
                    i += 1;
                }
                let mut dot = false;
                while i < b.len() && (b[i].is_ascii_digit() || (b[i] == b'.' && !dot)) {
                    if b[i] == b'.' {
                        dot = true;
                    }
                    i += 1;
                }
                if i == start {
                    return path;
                }
                v[k] = text[start..i].parse::<f32>().unwrap_or(0.0);
            }
            let rel = op.is_ascii_lowercase();
            let (ox, oy) = if rel { (cx, cy) } else { (0.0, 0.0) };
            match op.to_ascii_uppercase() {
                b'M' => {
                    cx = ox + v[0];
                    cy = oy + v[1];
                    sx = cx;
                    sy = cy;
                    path.move_to(cx, cy);
                    op = if rel { b'l' } else { b'L' };
                }
                b'H' => {
                    cx = ox + v[0];
                    path.line_to(cx, cy);
                }
                b'V' => {
                    cy = oy + v[0];
                    path.line_to(cx, cy);
                }
                b'C' => {
                    cx = ox + v[4];
                    cy = oy + v[5];
                    path.cubic_to(ox + v[0], oy + v[1], ox + v[2], oy + v[3], cx, cy);
                }
                b'Q' => {
                    cx = ox + v[2];
                    cy = oy + v[3];
                    path.quad_to(ox + v[0], oy + v[1], cx, cy);
                }
                _ => {
                    cx = ox + v[0];
                    cy = oy + v[1];
                    path.line_to(cx, cy);
                }
            }
        }
        path
    }
}

/// Coverage of one shape, one byte a pixel.
pub struct Mask {
    pub rect: Rect,
    pub cover: Vec<u8>,
}

/// Turns a path into coverage, inside `clip`. Each edge adds its signed area to the pixels it
/// crosses, and a running sum along the row then gives exact anti-aliased coverage.
pub fn rasterize(path: &Path, clip: &Rect) -> Mask {
    let rect = path.bounds().intersect(clip);
    if rect.is_empty() {
        return Mask { rect: Rect::empty(), cover: Vec::new() };
    }
    let w = rect.w as usize;
    let h = rect.h as usize;
    let stride = w + 2;
    let mut acc = vec![0.0f32; stride * h];
    let (ox, oy) = (rect.x as f32, rect.y as f32);
    let fw = w as f32;
    let fh = h as f32;
    for c in &path.contours {
        let n = c.len();
        if n < 2 {
            continue;
        }
        for i in 0..n {
            let a = c[i];
            let b = c[if i + 1 == n { 0 } else { i + 1 }];
            let (mut x0, mut y0, mut x1, mut y1) = (a.0 - ox, a.1 - oy, b.0 - ox, b.1 - oy);
            if y0 == y1 {
                continue;
            }
            let mut dir = 1.0f32;
            if y0 > y1 {
                let t = (x0, y0);
                x0 = x1;
                y0 = y1;
                x1 = t.0;
                y1 = t.1;
                dir = -1.0;
            }
            if y1 <= 0.0 || y0 >= fh {
                continue;
            }
            let slope = (x1 - x0) / (y1 - y0);
            let mut x = if y0 < 0.0 { x0 - y0 * slope } else { x0 };
            let top = y0.max(0.0);
            let end = y1.min(fh);
            let mut row = top as usize;
            while row < h && (row as f32) < end {
                let ya = top.max(row as f32);
                let yb = end.min(row as f32 + 1.0);
                let dy = yb - ya;
                let nx = x + slope * dy;
                let d = dy * dir;
                // Outside the left or right edge, an edge counts as if it ran along it.
                let xl = x.min(nx).max(0.0).min(fw);
                let xr = x.max(nx).max(0.0).min(fw);
                let base = row * stride;
                let li = xl as usize;
                let lf = li as f32;
                if xr <= lf + 1.0 {
                    let mid = (xl + xr) * 0.5 - lf;
                    acc[base + li] += d * (1.0 - mid);
                    acc[base + li + 1] += d * mid;
                } else {
                    let s = 1.0 / (xr - xl);
                    let ri = (xr.ceil() as usize).min(w + 1);
                    let first = 1.0 - (xl - lf);
                    let a0 = 0.5 * s * first * first;
                    acc[base + li] += d * a0;
                    let last = xr - (ri as f32 - 1.0);
                    let am = 0.5 * s * last * last;
                    if ri == li + 2 {
                        acc[base + li + 1] += d * (1.0 - a0 - am);
                    } else {
                        let a1 = s * (1.5 - (xl - lf));
                        acc[base + li + 1] += d * (a1 - a0);
                        for xi in li + 2..ri - 1 {
                            acc[base + xi] += d * s;
                        }
                        let a2 = a1 + (ri - li - 3) as f32 * s;
                        acc[base + ri - 1] += d * (1.0 - a2 - am);
                    }
                    acc[base + ri] += d * am;
                }
                x = nx;
                row += 1;
            }
        }
    }
    let mut cover = vec![0u8; w * h];
    for y in 0..h {
        let mut sum = 0.0f32;
        for x in 0..w {
            sum += acc[y * stride + x];
            cover[y * w + x] = (sum.abs().min(1.0) * 255.0 + 0.5) as u8;
        }
    }
    Mask { rect, cover }
}

/// An image to draw on. `w`, `h` and `px` are its real pixels. Everything else about it is in units,
/// each of which is `scale` pixels wide, so that the interface has the size that the screen calls for.
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    pub scale: f32,
    /// What drawing keeps to, in units.
    pub clip: Rect,
}

impl Canvas {
    pub fn new(w: i32, h: i32, fill: u32) -> Canvas {
        Canvas::scaled(w, h, 1.0, fill)
    }
    pub fn scaled(w: i32, h: i32, scale: f32, fill: u32) -> Canvas {
        let w = w.max(1);
        let h = h.max(1);
        let mut c = Canvas { w, h, px: vec![fill; w as usize * h as usize], scale, clip: Rect::empty() };
        c.unclip();
        c
    }
    /// The size in units. The last one may be cut off.
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, (self.w as f32 / self.scale).ceil() as i32, (self.h as f32 / self.scale).ceil() as i32)
    }
    /// The pixels of a rectangle in units. Neighbours still touch, and don't overlap.
    pub fn pixels(&self, r: Rect) -> Rect {
        let x = (r.x as f32 * self.scale).round() as i32;
        let y = (r.y as f32 * self.scale).round() as i32;
        Rect::new(x, y, (r.right() as f32 * self.scale).round() as i32 - x, (r.bottom() as f32 * self.scale).round() as i32 - y)
    }
    /// The pixels that drawing keeps to.
    pub fn clip_pixels(&self) -> Rect {
        self.pixels(self.clip).intersect(&Rect::new(0, 0, self.w, self.h))
    }
    /// How many pixels wide a thin line is.
    fn thin(&self) -> i32 {
        (self.scale as i32).max(1)
    }
    pub fn set_clip(&mut self, r: Rect) {
        self.clip = r.intersect(&self.bounds());
    }
    pub fn unclip(&mut self) {
        self.clip = self.bounds();
    }
    pub fn fill_rect(&mut self, r: Rect, c: u32) {
        let mut p = self.pixels(r);
        // Rounding would make some thin lines wider than others.
        if r.w == 1 {
            p.w = self.thin();
        }
        if r.h == 1 {
            p.h = self.thin();
        }
        self.fill_pixels(p, c);
    }
    fn fill_pixels(&mut self, r: Rect, c: u32) {
        let r = r.intersect(&self.clip_pixels());
        if r.is_empty() {
            return;
        }
        for y in r.y..r.bottom() {
            let at = y as usize * self.w as usize + r.x as usize;
            let row = &mut self.px[at..at + r.w as usize];
            if alpha(c) == 255 {
                row.fill(c);
            } else {
                for p in row.iter_mut() {
                    *p = over(*p, c, 255);
                }
            }
        }
    }
    /// Fills a mask that is already in pixels, and so is `paint`.
    pub fn fill_mask(&mut self, m: &Mask, paint: &Paint) {
        let r = m.rect.intersect(&self.clip_pixels());
        for y in r.y..r.bottom() {
            let mut mi = (y - m.rect.y) as usize * m.rect.w as usize + (r.x - m.rect.x) as usize;
            let mut di = y as usize * self.w as usize + r.x as usize;
            for x in r.x..r.right() {
                let c = m.cover[mi] as u32;
                if c != 0 {
                    self.px[di] = over(self.px[di], paint.at(x, y), c);
                }
                mi += 1;
                di += 1;
            }
        }
    }
    pub fn fill_path(&mut self, path: &Path, paint: Paint) {
        let clip = self.clip_pixels();
        let s = self.scale;
        if s == 1.0 {
            let mask = rasterize(path, &clip);
            self.fill_mask(&mask, &paint);
            return;
        }
        let paint = match paint {
            Paint::Linear(x0, y0, c0, x1, y1, c1) => Paint::Linear(x0 * s, y0 * s, c0, x1 * s, y1 * s, c1),
            solid => solid,
        };
        let mask = rasterize(&path.transform(s, 0.0, 0.0), &clip);
        self.fill_mask(&mask, &paint);
    }
    /// Fills a path in the top and bottom ends of `r`, which hold its corners. All of it is in pixels.
    fn ends(&mut self, r: Rect, radius: f32, path: &Path, c: u32) -> Rect {
        let clip = self.clip_pixels();
        let e = (radius.max(1.0).ceil() as i32).min(r.h / 2 + 1);
        for part in [Rect::new(r.x, r.y, r.w, e), Rect::new(r.x, (r.bottom() - e).max(r.y + e), r.w, e)] {
            let part = part.intersect(&clip).intersect(&r);
            if !part.is_empty() {
                let mask = rasterize(path, &part);
                self.fill_mask(&mask, &Paint::Solid(c));
            }
        }
        Rect::new(r.x, r.y + e, r.w, r.h - e * 2)
    }
    pub fn round(&mut self, r: Rect, radius: f32, c: u32) {
        let r = self.pixels(r);
        let radius = radius * self.scale;
        let mut p = Path::new();
        p.round_rect(r.x as f32, r.y as f32, r.w as f32, r.h as f32, radius);
        let middle = self.ends(r, radius, &p, c);
        self.fill_pixels(middle, c);
    }
    /// A thin border just inside `r`.
    pub fn round_border(&mut self, r: Rect, radius: f32, c: u32) {
        let r = self.pixels(r);
        let radius = radius * self.scale;
        let n = self.thin();
        let k = n as f32;
        let mut p = Path::new();
        p.round_rect(r.x as f32, r.y as f32, r.w as f32, r.h as f32, radius);
        let mut inner = Path::new();
        inner.round_rect(r.x as f32 + k, r.y as f32 + k, r.w as f32 - k * 2.0, r.h as f32 - k * 2.0, radius - k);
        for mut hole in inner.contours {
            hole.reverse();
            p.contours.push(hole);
        }
        let m = self.ends(r, radius.max(k), &p, c);
        self.fill_pixels(Rect::new(m.x, m.y, n, m.h), c);
        self.fill_pixels(Rect::new(m.right() - n, m.y, n, m.h), c);
    }
    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: u32) {
        let mut p = Path::new();
        p.ellipse(x, y, r, r);
        self.fill_path(&p, Paint::Solid(c));
    }
    /// A soft shadow under a rounded rectangle.
    pub fn shadow(&mut self, r: Rect, radius: f32, strength: u32) {
        for i in 0..6 {
            let g = i * 2;
            self.round(Rect::new(r.x - g, r.y - g + 4, r.w + g * 2, r.h + g * 2), radius + g as f32, strength << 24);
        }
    }
}
