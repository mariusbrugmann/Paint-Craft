//! DEFLATE and its checksums, for PNG and OpenRaster.

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    acc: u32,
    count: u32,
    over: bool,
}

impl<'a> Bits<'a> {
    fn need(&mut self, n: u32) {
        while self.count < n {
            let b = if self.at < self.data.len() {
                self.data[self.at] as u32
            } else {
                if self.at > self.data.len() + 4 {
                    self.over = true;
                }
                0
            };
            self.at += 1;
            self.acc |= b << self.count;
            self.count += 8;
        }
    }
    fn take(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        self.need(n);
        let v = self.acc & ((1 << n) - 1);
        self.acc >>= n;
        self.count -= n;
        v
    }
}

struct Codes {
    fast: Vec<u16>,
    counts: [u16; 16],
    symbols: Vec<u16>,
}

fn codes(lengths: &[u8]) -> Codes {
    let mut counts = [0u16; 16];
    for &l in lengths {
        counts[l as usize] += 1;
    }
    counts[0] = 0;
    let mut offs = [0usize; 17];
    let mut next = [0u32; 17];
    let mut code = 0u32;
    for i in 1..16 {
        offs[i + 1] = offs[i] + counts[i] as usize;
        next[i] = code;
        code = (code + counts[i] as u32) << 1;
    }
    let mut symbols = vec![0u16; lengths.len()];
    let mut fast = vec![0u16; 512];
    for (s, &l) in lengths.iter().enumerate() {
        let l = l as usize;
        if l == 0 {
            continue;
        }
        symbols[offs[l]] = s as u16;
        offs[l] += 1;
        let c = next[l];
        next[l] += 1;
        if l <= 9 {
            let mut r = 0usize;
            for i in 0..l {
                if c & (1 << i) != 0 {
                    r |= 1 << (l - 1 - i);
                }
            }
            while r < 512 {
                fast[r] = ((s as u16) << 4) | l as u16;
                r += 1 << l;
            }
        }
    }
    Codes { fast, counts, symbols }
}

fn symbol(b: &mut Bits, c: &Codes) -> Option<usize> {
    b.need(15);
    let f = c.fast[(b.acc & 511) as usize];
    if f != 0 {
        let l = (f & 15) as u32;
        b.acc >>= l;
        b.count -= l;
        return Some((f >> 4) as usize);
    }
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for l in 1..16 {
        code |= b.take(1) as i32;
        let n = c.counts[l] as i32;
        if code - first < n {
            return Some(c.symbols[(index + code - first) as usize] as usize);
        }
        index += n;
        first = (first + n) << 1;
        code <<= 1;
    }
    None
}

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] =
    [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Unpacks a raw DEFLATE stream. `limit` caps the output, so a small file can't fill memory.
pub fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut b = Bits { data, at: 0, acc: 0, count: 0, over: false };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.take(1);
        let kind = b.take(2);
        if kind == 0 {
            let drop = b.count % 8;
            b.take(drop);
            let n = b.take(16) as usize;
            b.take(16);
            for _ in 0..n {
                if b.over {
                    return None;
                }
                let v = b.take(8);
                out.push(v as u8);
            }
        } else if kind == 3 {
            return None;
        } else {
            let mut lengths = [0u8; 320];
            let (lit, dist);
            if kind == 1 {
                for i in 0..288 {
                    lengths[i] = if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 };
                }
                lit = codes(&lengths[0..288]);
                dist = codes(&[5u8; 30]);
            } else {
                let hl = b.take(5) as usize + 257;
                let hd = b.take(5) as usize + 1;
                let hc = b.take(4) as usize + 4;
                let order = [16usize, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for i in 0..hc {
                    cl[order[i]] = b.take(3) as u8;
                }
                let cc = codes(&cl);
                let mut i = 0;
                while i < hl + hd {
                    let s = symbol(&mut b, &cc)?;
                    let (v, n) = match s {
                        16 => {
                            if i == 0 {
                                return None;
                            }
                            (lengths[i - 1], 3 + b.take(2))
                        }
                        17 => (0, 3 + b.take(3)),
                        18 => (0, 11 + b.take(7)),
                        _ => (s as u8, 1),
                    };
                    for _ in 0..n {
                        if i >= 320 {
                            return None;
                        }
                        lengths[i] = v;
                        i += 1;
                    }
                }
                lit = codes(&lengths[0..hl]);
                dist = codes(&lengths[hl..hl + hd]);
            }
            loop {
                if b.over || out.len() > limit {
                    return None;
                }
                let s = symbol(&mut b, &lit)?;
                if s < 256 {
                    out.push(s as u8);
                } else if s == 256 {
                    break;
                } else {
                    let s = s - 257;
                    if s >= 29 {
                        return None;
                    }
                    let len = LEN_BASE[s] as usize + b.take(LEN_EXTRA[s] as u32) as usize;
                    let d = symbol(&mut b, &dist)?;
                    if d >= 30 {
                        return None;
                    }
                    let back = DIST_BASE[d] as usize + b.take(DIST_EXTRA[d] as u32) as usize;
                    if back > out.len() {
                        return None;
                    }
                    let from = out.len() - back;
                    for k in 0..len {
                        let v = out[from + k];
                        out.push(v);
                    }
                }
            }
        }
        if b.over || out.len() > limit {
            return None;
        }
        if last == 1 {
            return Some(out);
        }
    }
}

struct Out {
    bytes: Vec<u8>,
    acc: u32,
    count: u32,
}

impl Out {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= v << self.count;
        self.count += n;
        while self.count >= 8 {
            self.bytes.push((self.acc & 255) as u8);
            self.acc >>= 8;
            self.count -= 8;
        }
    }
    fn code(&mut self, v: u32, n: u32) {
        let mut r = 0;
        for i in 0..n {
            if v & (1 << i) != 0 {
                r |= 1 << (n - 1 - i);
            }
        }
        self.put(r, n);
    }
    fn literal(&mut self, s: u32) {
        if s < 144 {
            self.code(0x30 + s, 8);
        } else if s < 256 {
            self.code(0x190 + s - 144, 9);
        } else if s < 280 {
            self.code(s - 256, 7);
        } else {
            self.code(0xc0 + s - 280, 8);
        }
    }
}

/// Packs with LZ77 and the fixed codes: quick, and within a few percent of the best for images.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    let mut o = Out { bytes: Vec::with_capacity(data.len() / 3 + 64), acc: 0, count: 0 };
    o.put(1, 1);
    o.put(1, 2);
    let mut head = vec![-1i32; 32768];
    let mut prev = vec![-1i32; 32768];
    let n = data.len();
    let hash = |i: usize| -> usize {
        let v = data[i] as u32 | (data[i + 1] as u32) << 8 | (data[i + 2] as u32) << 16;
        (v.wrapping_mul(0x9E37_79B1) >> 17) as usize
    };
    let mut i = 0;
    while i < n {
        let mut best = 0usize;
        let mut back = 0usize;
        if i + 3 <= n {
            let mut at = head[hash(i)];
            let most = (n - i).min(258);
            let mut tries = 24;
            while at >= 0 && tries > 0 && i - at as usize <= 32768 {
                let p = at as usize;
                if best == 0 || data[p + best - 1] == data[i + best - 1] {
                    let mut l = 0;
                    while l < most && data[p + l] == data[i + l] {
                        l += 1;
                    }
                    if l > best {
                        best = l;
                        back = i - p;
                        if l == most {
                            break;
                        }
                    }
                }
                let next = prev[p & 32767];
                if next >= at {
                    break;
                }
                at = next;
                tries -= 1;
            }
        }
        let step = if best >= 3 {
            let mut s = 28;
            while LEN_BASE[s] as usize > best {
                s -= 1;
            }
            o.literal(257 + s as u32);
            o.put((best - LEN_BASE[s] as usize) as u32, LEN_EXTRA[s] as u32);
            let mut d = 29;
            while DIST_BASE[d] as usize > back {
                d -= 1;
            }
            o.code(d as u32, 5);
            o.put((back - DIST_BASE[d] as usize) as u32, DIST_EXTRA[d] as u32);
            best
        } else {
            o.literal(data[i] as u32);
            1
        };
        for k in i..i + step {
            if k + 3 <= n {
                let h = hash(k);
                prev[k & 32767] = head[h];
                head[h] = k as i32;
            }
        }
        i += step;
    }
    o.literal(256);
    if o.count > 0 {
        o.put(0, 8 - o.count);
    }
    o.bytes
}

pub fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for part in data.chunks(5000) {
        for &v in part {
            a += v as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

pub struct Crc {
    table: Vec<u32>,
}

impl Crc {
    pub fn new() -> Crc {
        let mut table = Vec::with_capacity(256);
        for i in 0..256u32 {
            let mut c = i;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            table.push(c);
        }
        Crc { table }
    }
    pub fn of(&self, data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &v in data {
            c = self.table[((c ^ v as u32) & 255) as usize] ^ (c >> 8);
        }
        !c
    }
}
