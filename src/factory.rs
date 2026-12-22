//! Filter Factory: the `.afs` and `.txt` filters that Photoshop's Filter Factory and Filter Foundry use.
//! Each channel has a formula in a small C-like language, which this compiles to a tree and runs.

use crate::effects::{each, Input, Kind, Param};
use crate::raster::{alpha, argb, blue, green, red};

enum Node {
    Num(i32),
    Var(u8),
    /// A one-letter operator and its two sides. `?` holds the branches in a `Pair`.
    Bin(u8, Box<Node>, Box<Node>),
    Neg(Box<Node>),
    Not(Box<Node>),
    Flip(Box<Node>),
    Pair(Box<Node>, Box<Node>),
    Call(usize, Vec<Node>),
}

/// Functions, and how many arguments each takes.
const CALLS: [(&str, usize); 27] = [
    ("src", 3), ("rad", 3), ("cnv", 10), ("ctl", 1), ("val", 3), ("map", 2), ("min", 2), ("max", 2), ("abs", 1), ("add", 3), ("sub", 3),
    ("dif", 2), ("rnd", 2), ("mix", 4), ("scl", 5), ("sqr", 1), ("sin", 1), ("cos", 1), ("tan", 1), ("r2x", 2), ("r2y", 2), ("c2d", 2),
    ("c2m", 2), ("get", 1), ("put", 2), ("rst", 1), ("pow", 2),
];

struct Parser<'a> {
    t: &'a [u8],
    at: usize,
    depth: i32,
}

/// The binary operators, loosest first. `l` is `<=`, `g` is `>=`, `L` is `<<`, `R` is `>>`, `e` is `==`,
/// `n` is `!=`, `A` is `&&` and `O` is `||`.
const LEVELS: [&[(&str, u8)]; 10] = [
    &[("||", b'O')], &[("&&", b'A')], &[("|", b'|')], &[("^", b'^')], &[("&", b'&')], &[("==", b'e'), ("!=", b'n')],
    &[("<=", b'l'), (">=", b'g'), ("<", b'<'), (">", b'>')], &[("<<", b'L'), (">>", b'R')], &[("+", b'+'), ("-", b'-')],
    &[("*", b'*'), ("/", b'/'), ("%", b'%')],
];

impl<'a> Parser<'a> {
    fn space(&mut self) {
        while self.at < self.t.len() && self.t[self.at] <= b' ' {
            self.at += 1;
        }
    }
    fn eat(&mut self, s: &str) -> bool {
        self.space();
        if self.t[self.at..].starts_with(s.as_bytes()) {
            self.at += s.len();
            return true;
        }
        false
    }
    fn whole(&mut self) -> Result<Node, String> {
        let mut n = self.choice()?;
        while self.eat(",") {
            n = Node::Bin(b',', Box::new(n), Box::new(self.choice()?));
        }
        Ok(n)
    }
    fn choice(&mut self) -> Result<Node, String> {
        self.depth += 1;
        if self.depth > 100 {
            return Err(String::from("the formula nests too deeply"));
        }
        let c = self.level(0)?;
        let n = if self.eat("?") {
            let a = self.choice()?;
            if !self.eat(":") {
                return Err(String::from("a '?' has no ':'"));
            }
            let b = self.choice()?;
            Node::Bin(b'?', Box::new(c), Box::new(Node::Pair(Box::new(a), Box::new(b))))
        } else {
            c
        };
        self.depth -= 1;
        Ok(n)
    }
    fn level(&mut self, l: usize) -> Result<Node, String> {
        if l == LEVELS.len() {
            return self.unary();
        }
        let mut n = self.level(l + 1)?;
        loop {
            self.space();
            let mut found = 0u8;
            for &(s, op) in LEVELS[l] {
                let rest = &self.t[self.at..];
                // `|` isn't the start of `||`, nor `<` of `<<`.
                let doubled = s.len() == 1 && rest.len() > 1 && rest[1] == rest[0] && b"|&<>".contains(&rest[0]);
                if rest.starts_with(s.as_bytes()) && !doubled {
                    self.at += s.len();
                    found = op;
                    break;
                }
            }
            if found == 0 {
                return Ok(n);
            }
            let r = self.level(l + 1)?;
            n = Node::Bin(found, Box::new(n), Box::new(r));
        }
    }
    fn unary(&mut self) -> Result<Node, String> {
        self.depth += 1;
        if self.depth > 100 {
            return Err(String::from("the formula nests too deeply"));
        }
        let n = if self.eat("-") {
            Node::Neg(Box::new(self.unary()?))
        } else if self.eat("+") {
            self.unary()?
        } else if self.eat("!") {
            Node::Not(Box::new(self.unary()?))
        } else if self.eat("~") {
            Node::Flip(Box::new(self.unary()?))
        } else {
            self.atom()?
        };
        self.depth -= 1;
        Ok(n)
    }
    fn atom(&mut self) -> Result<Node, String> {
        if self.eat("(") {
            let n = self.whole()?;
            return if self.eat(")") { Ok(n) } else { Err(String::from("a ')' is missing")) };
        }
        let start = self.at;
        while self.at < self.t.len() && self.t[self.at].is_ascii_alphanumeric() {
            self.at += 1;
        }
        let word = std::str::from_utf8(&self.t[start..self.at]).unwrap_or("");
        if word.is_empty() {
            return Err(String::from("the formula ends too early or has a character that isn't known"));
        }
        if self.t[start].is_ascii_digit() {
            let v = if word.starts_with("0x") { i64::from_str_radix(&word[2..], 16) } else { word.parse::<i64>() };
            return match v {
                Ok(v) => Ok(Node::Num(v as i32)),
                Err(_) => Err(format!("'{}' isn't a number", word)),
            };
        }
        if word.len() == 1 && b"rgbaciuvxyzdmpRGBACIUVXYZDMP".contains(&self.t[start]) {
            return Ok(Node::Var(self.t[start]));
        }
        if word == "dmin" || word == "mmin" || word == "xmin" || word == "ymin" || word == "zmin" || word == "pmin" {
            return Ok(Node::Num(0));
        }
        if word == "xmax" || word == "ymax" || word == "zmax" || word == "dmax" || word == "mmax" || word == "pmax" {
            return Ok(Node::Var(self.t[start].to_ascii_uppercase()));
        }
        for (k, &(name, count)) in CALLS.iter().enumerate() {
            if name == word {
                if !self.eat("(") {
                    return Err(format!("'{}' needs its arguments", word));
                }
                let mut args = Vec::new();
                loop {
                    args.push(self.choice()?);
                    if !self.eat(",") {
                        break;
                    }
                }
                if args.len() != count || !self.eat(")") {
                    return Err(format!("'{}' takes {} arguments", word, count));
                }
                return Ok(Node::Call(k, args));
            }
        }
        Err(format!("'{}' isn't known", word))
    }
}

fn parse(text: &str) -> Result<Node, String> {
    let mut p = Parser { t: text.as_bytes(), at: 0, depth: 0 };
    let n = p.whole()?;
    p.space();
    if p.at < p.t.len() {
        return Err(format!("there is something after the formula's end, at {}", p.at + 1));
    }
    Ok(n)
}

pub struct Filter {
    pub name: String,
    pub category: String,
    pub params: Vec<Param>,
    /// Which control each parameter sets, from 0 to 7.
    controls: Vec<usize>,
    preset: [i32; 8],
    channels: Vec<Node>,
}

struct Pixel<'a> {
    i: &'a Input<'a>,
    x: i32,
    y: i32,
    z: i32,
    c: [i32; 4],
    ctl: &'a [i32; 8],
    cells: [i32; 256],
    seed: u32,
}

/// Angles run from 0 to 1023, and a sine from -512 to 512.
fn wave(a: i32, f: fn(f32) -> f32) -> i32 {
    (f((a as i64 % 1024) as f32 * 0.006_135_923_3) * 512.0).max(-1.0e6).min(1.0e6).round() as i32
}
fn length(x: i32, y: i32) -> i32 {
    ((x as f64 * x as f64 + y as f64 * y as f64).sqrt()) as i32
}
fn angle(x: i32, y: i32) -> i32 {
    ((y as f32).atan2(x as f32) * 162.974_66).round() as i32
}

impl<'a> Pixel<'a> {
    fn src(&self, x: i32, y: i32, z: i32) -> i32 {
        if z < 0 || z > 3 {
            return 0;
        }
        let p = self.i.px[(y.max(0).min(self.i.h - 1) * self.i.w + x.max(0).min(self.i.w - 1)) as usize];
        channel(p, z)
    }
    fn var(&self, v: u8) -> i32 {
        let (r, g, b) = (self.c[0], self.c[1], self.c[2]);
        let (w, h) = (self.i.w, self.i.h);
        match v {
            b'r' => r,
            b'g' => g,
            b'b' => b,
            b'a' => self.c[3],
            b'c' => self.c[self.z as usize],
            b'i' => (76 * r + 150 * g + 29 * b) / 256,
            b'u' => (-19 * r - 37 * g + 56 * b) / 256,
            b'v' => (78 * r - 65 * g - 13 * b) / 256,
            b'x' => self.x,
            b'y' => self.y,
            b'z' => self.z,
            b'd' => angle(self.x - w / 2, self.y - h / 2),
            b'm' => length(self.x - w / 2, self.y - h / 2),
            b'X' => w,
            b'Y' => h,
            b'Z' => 4,
            b'D' => 1024,
            b'M' => length(w, h) / 2,
            b'R' | b'G' | b'B' | b'A' | b'C' | b'I' => 255,
            b'U' => 55,
            b'V' => 78,
            _ => 0,
        }
    }
    fn run(&mut self, n: &Node) -> i32 {
        match n {
            Node::Num(v) => *v,
            Node::Var(v) => self.var(*v),
            Node::Neg(a) => self.run(a).wrapping_neg(),
            Node::Not(a) => (self.run(a) == 0) as i32,
            Node::Flip(a) => !self.run(a),
            Node::Pair(_, b) => self.run(b),
            Node::Bin(op, a, b) => {
                let l = self.run(a);
                match *op {
                    b'?' => {
                        return match &**b {
                            Node::Pair(yes, no) => self.run(if l != 0 { yes } else { no }),
                            _ => 0,
                        };
                    }
                    b'A' => return (l != 0 && self.run(b) != 0) as i32,
                    b'O' => return (l != 0 || self.run(b) != 0) as i32,
                    _ => {}
                }
                let r = self.run(b);
                match *op {
                    b'+' => l.wrapping_add(r),
                    b'-' => l.wrapping_sub(r),
                    b'*' => l.wrapping_mul(r),
                    b'/' => if r == 0 { 0 } else { l.wrapping_div(r) },
                    b'%' => if r == 0 { 0 } else { l.wrapping_rem(r) },
                    b'<' => (l < r) as i32,
                    b'>' => (l > r) as i32,
                    b'l' => (l <= r) as i32,
                    b'g' => (l >= r) as i32,
                    b'e' => (l == r) as i32,
                    b'n' => (l != r) as i32,
                    b'&' => l & r,
                    b'|' => l | r,
                    b'^' => l ^ r,
                    b'L' => l.wrapping_shl(r as u32 & 31),
                    b'R' => l.wrapping_shr(r as u32 & 31),
                    _ => r,
                }
            }
            Node::Call(k, args) => {
                let mut v = [0i32; 10];
                for (at, a) in args.iter().enumerate() {
                    v[at] = self.run(a);
                }
                self.call(*k, v)
            }
        }
    }
    fn control(&self, k: i32) -> i32 {
        if k < 0 || k > 7 { 0 } else { self.ctl[k as usize] }
    }
    fn call(&mut self, k: usize, v: [i32; 10]) -> i32 {
        let div = |a: i64, b: i64| if b == 0 { 0 } else { (a / b) as i32 };
        let (a, b, c) = (v[0], v[1], v[2]);
        let wide = |x: i32| x as i64;
        match k {
            0 => self.src(a, b, c),
            1 => {
                let x = wave(a, f32::cos) as i64 * wide(b) / 512;
                let y = wave(a, f32::sin) as i64 * wide(b) / 512;
                self.src((x as i32).wrapping_add(self.i.w / 2), (y as i32).wrapping_add(self.i.h / 2), c)
            }
            2 => {
                let mut s = 0i64;
                for q in 0..9 {
                    s += wide(self.src(self.x + q % 3 - 1, self.y + q / 3 - 1, self.z)) * wide(v[q as usize]);
                }
                div(s, wide(v[9]))
            }
            3 => self.control(a),
            4 => (wide(b) + (wide(c) - wide(b)) * wide(self.control(a)) / 255) as i32,
            5 => {
                // A map runs between a pair of controls, from the odd one up to the even one.
                let (hi, lo) = (self.control(a.wrapping_mul(2)), self.control(a.wrapping_mul(2).wrapping_add(1)));
                if b <= lo {
                    0
                } else if b >= hi {
                    255
                } else {
                    div((wide(b) - wide(lo)) * 255, wide(hi) - wide(lo))
                }
            }
            6 => a.min(b),
            7 => a.max(b),
            8 => a.wrapping_abs(),
            9 => a.wrapping_add(b).min(c),
            10 => a.wrapping_sub(b).max(c),
            11 => a.wrapping_sub(b).wrapping_abs(),
            12 => {
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 17;
                self.seed ^= self.seed << 5;
                let span = (wide(b) - wide(a)).unsigned_abs() + 1;
                (wide(a.min(b)) + (self.seed as u64 % span) as i64) as i32
            }
            13 => div(wide(a) * wide(c) + wide(b) * (wide(v[3]) - wide(c)), wide(v[3])),
            14 => {
                // scl(a, il, ih, ol, oh)
                let t = (wide(v[4]) - wide(v[3])).wrapping_mul(wide(a) - wide(b));
                (wide(v[3]) + wide(div(t, wide(c) - wide(b)))) as i32
            }
            15 => (a.max(0) as f64).sqrt() as i32,
            16 => wave(a, f32::sin),
            17 => wave(a, f32::cos),
            18 => wave(a, f32::tan),
            19 => (wave(a, f32::cos) as i64 * wide(b) / 512) as i32,
            20 => (wave(a, f32::sin) as i64 * wide(b) / 512) as i32,
            21 => angle(a, b),
            22 => length(a, b),
            23 => self.cells[(a & 255) as usize],
            24 => {
                self.cells[(b & 255) as usize] = a;
                a
            }
            25 => {
                self.seed = (a as u32).wrapping_mul(0x9E37_79B1) | 1;
                0
            }
            _ => (a as f64).powf(b as f64).max(-2.0e9).min(2.0e9) as i32,
        }
    }
}

fn channel(p: u32, z: i32) -> i32 {
    (match z {
        0 => red(p),
        1 => green(p),
        2 => blue(p),
        _ => alpha(p),
    }) as i32
}

impl Filter {
    pub fn run(&self, values: &[f32], i: &Input) -> Vec<u32> {
        let mut ctl = self.preset;
        for (k, c) in self.controls.iter().enumerate() {
            if k < values.len() {
                ctl[*c] = values[k].round() as i32;
            }
        }
        each(i, |x, y, p| {
            let c = [channel(p, 0), channel(p, 1), channel(p, 2), channel(p, 3)];
            let seed = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) | 1;
            let mut s = Pixel { i, x, y, z: 0, c, ctl: &ctl, cells: [0; 256], seed };
            let mut out = [0u32; 4];
            for z in 0..4 {
                s.z = z as i32;
                out[z] = s.run(&self.channels[z]).max(0).min(255) as u32;
            }
            argb(out[3], out[0], out[1], out[2])
        })
    }
}

/// Which controls a formula uses.
fn uses(text: &str, k: usize) -> bool {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    t.contains(&format!("ctl({})", k)) || t.contains(&format!("val({},", k)) || t.contains(&format!("map({},", k / 2))
}

fn build(name: String, category: String, mut code: Vec<String>, preset: [i32; 8], labels: Vec<Option<String>>) -> Result<Filter, String> {
    let same = ["r", "g", "b", "a"];
    let mut channels = Vec::new();
    for k in 0..4 {
        if code[k].trim().is_empty() {
            code[k] = String::from(same[k]);
        }
        channels.push(parse(&code[k]).map_err(|e| format!("In the formula for {}: {}.", same[k].to_uppercase(), e))?);
    }
    let all = code.join(" ");
    let dynamic = all.replace(' ', "").contains("ctl(") && !(0..8).any(|k| uses(&all, k));
    let mut params = Vec::new();
    let mut controls = Vec::new();
    for k in 0..8 {
        if uses(&all, k) || dynamic {
            let label = match &labels[k] {
                Some(l) => l.clone(),
                None => format!("Control {}", k),
            };
            params.push(Param { name: label, kind: Kind::Number, min: 0.0, max: 255.0, value: preset[k] as f32 });
            controls.push(k);
        }
    }
    Ok(Filter { name, category, params, controls, preset, channels })
}

/// Reads an `.afs`: a header, eight control values, and four formulas parted by empty lines.
pub fn load_afs(name: &str, text: &str) -> Result<Filter, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = text.split('\n');
    if !lines.next().unwrap_or("").starts_with("%RGB-1.0") {
        return Err(String::from("It isn't a Filter Factory file."));
    }
    let mut preset = [0i32; 8];
    for k in 0..8 {
        preset[k] = lines.next().unwrap_or("").trim().parse::<i32>().map_err(|_| String::from("Its control values are damaged."))?.max(0).min(255);
    }
    let mut code: Vec<String> = Vec::new();
    let mut now = String::new();
    for l in lines {
        if l.trim().is_empty() {
            if !now.is_empty() {
                code.push(now);
                now = String::new();
            }
        } else {
            now.push_str(l.trim());
            now.push(' ');
        }
    }
    if !now.is_empty() {
        code.push(now);
    }
    while code.len() < 4 {
        code.push(String::new());
    }
    build(String::from(name), String::from("Filter Factory"), code, preset, vec![None; 8])
}

/// Reads the text form that Filter Foundry and most web pages use: `Title:`, `R:`, `ctl[0]: Name, 128`.
pub fn load_text(name: &str, text: &str) -> Result<Filter, String> {
    let mut title = String::from(name);
    let mut category = String::from("Filter Factory");
    let mut code = vec![String::new(), String::new(), String::new(), String::new()];
    let mut preset = [0i32; 8];
    let mut labels: Vec<Option<String>> = vec![None; 8];
    let mut into: Option<usize> = None;
    let mut seen = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            into = None;
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let (key, value) = (key.trim(), value.trim());
            let at = match key {
                "R" => 0usize,
                "G" => 1,
                "B" => 2,
                "A" => 3,
                _ => 9,
            };
            if at < 4 {
                code[at] = String::from(value);
                into = Some(at);
                seen = true;
                continue;
            }
            if key == "Title" {
                title = String::from(value);
                into = None;
                continue;
            }
            if key == "Category" {
                category = String::from(value);
                into = None;
                continue;
            }
            if key.starts_with("ctl[") && key.len() == 6 {
                let k = (key.as_bytes()[4].wrapping_sub(b'0') as usize).min(7);
                match value.rsplit_once(',') {
                    Some((l, v)) => {
                        labels[k] = Some(String::from(l.trim().trim_matches('"')));
                        preset[k] = v.trim().parse::<i32>().unwrap_or(0).max(0).min(255);
                    }
                    None => labels[k] = Some(String::from(value.trim_matches('"'))),
                }
                continue;
            }
            if key.starts_with("val[") && key.len() == 6 {
                let k = (key.as_bytes()[4].wrapping_sub(b'0') as usize).min(7);
                preset[k] = value.parse::<i32>().unwrap_or(0).max(0).min(255);
                continue;
            }
            // Otherwise it may be a formula's second line, since `?:` has a colon too.
            if into.is_none() {
                continue;
            }
        }
        if let Some(k) = into {
            code[k].push(' ');
            code[k].push_str(line);
        }
    }
    if !seen {
        return Err(String::from("It isn't a Filter Factory file."));
    }
    build(title, category, code, preset, labels)
}
