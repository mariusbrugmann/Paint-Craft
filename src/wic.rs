//! Windows' own picture codecs. They open HEIC, JPEG XR and whatever else the user has a codec for.

use crate::color::{self, Icc};
use crate::image::{size_ok, Image};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const FACTORY: Guid = Guid(0xcacaf262, 0x9370, 0x4615, [0xa1, 0x3b, 0x9f, 0x55, 0x39, 0xda, 0x4c, 0x0a]);
const IFACTORY: Guid = Guid(0xec5ec8a9, 0xc395, 0x4314, [0x9c, 0x77, 0x54, 0xd7, 0xa9, 0x35, 0xff, 0x70]);
const BGRA: Guid = Guid(0x6fddc324, 0x4e03, 0x4bfe, [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9, 0x0f]);
const BGR: Guid = Guid(0x6fddc324, 0x4e03, 0x4bfe, [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9, 0x0c]);
const JXR: Guid = Guid(0x57a37caa, 0x367a, 0x4540, [0x91, 0x6b, 0xf1, 0x83, 0xc5, 0x09, 0x3a, 0x4b]);

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(r: *mut c_void, how: u32) -> i32;
    fn CoUninitialize();
    fn CoCreateInstance(class: *const Guid, outer: *mut c_void, context: u32, id: *const Guid, out: *mut *mut c_void) -> i32;
}

/// A COM object, let go of when dropped. `call!` names a method by its place in the object's table.
struct Com(*mut c_void);
impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let f: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*(*(self.0 as *const *const usize)).add(2));
                f(self.0);
            }
        }
    }
}
macro_rules! call {
    ($o:expr, $n:expr, ($($t:ty),*), $($a:expr),*) => {{
        let f: extern "system" fn(*mut c_void $(, $t)*) -> i32 = std::mem::transmute(*(*($o.0 as *const *const usize)).add($n));
        f($o.0 $(, $a)*)
    }};
}

/// Runs on a thread of its own, as COM has to be set up per thread and the window's may use it otherwise.
fn apart<T: Send>(f: impl FnOnce() -> Option<T> + Send) -> Option<T> {
    std::thread::scope(|s| {
        s.spawn(|| unsafe {
            let up = CoInitializeEx(null_mut(), 0) >= 0;
            let r = f();
            if up {
                CoUninitialize();
            }
            r
        })
        .join()
        .ok()?
    })
}
unsafe fn make(factory: &Com, method: usize) -> Option<Com> {
    let mut o = Com(null_mut());
    if call!(factory, method, (*mut *mut c_void), &mut o.0) < 0 || o.0.is_null() { None } else { Some(o) }
}
unsafe fn factory() -> Option<Com> {
    let mut o = Com(null_mut());
    if CoCreateInstance(&FACTORY, null_mut(), 1, &IFACTORY, &mut o.0) < 0 || o.0.is_null() { None } else { Some(o) }
}

pub fn decode(d: &[u8]) -> Option<(Image, Option<Icc>)> {
    let (w, h, px, icc) = apart(|| unsafe { read(d) })?;
    Some((Image { w: w as i32, h: h as i32, px }, icc.and_then(|p| color::read(&p))))
}

unsafe fn read(d: &[u8]) -> Option<(u32, u32, Vec<u32>, Option<Vec<u8>>)> {
    let f = factory()?;
    let s = make(&f, 14)?;
    if d.len() > u32::MAX as usize || call!(s, 16, (*const u8, u32), d.as_ptr(), d.len() as u32) < 0 {
        return None;
    }
    let mut dec = Com(null_mut());
    if call!(f, 4, (*mut c_void, *const Guid, u32, *mut *mut c_void), s.0, null(), 0, &mut dec.0) < 0 {
        return None;
    }
    let mut frame = Com(null_mut());
    if call!(dec, 13, (u32, *mut *mut c_void), 0, &mut frame.0) < 0 {
        return None;
    }
    let (mut w, mut h) = (0u32, 0u32);
    if call!(frame, 3, (*mut u32, *mut u32), &mut w, &mut h) < 0 || !size_ok(w, h) {
        return None;
    }
    let c = make(&f, 10)?;
    if call!(c, 8, (*mut c_void, *const Guid, u32, *mut c_void, f64, u32), frame.0, &BGRA, 0, null_mut(), 0.0, 0) < 0 {
        return None;
    }
    let mut px = vec![0u32; w as usize * h as usize];
    // The size of the buffer has 32 bits, so a large picture comes in bands.
    let band = (1u32 << 30) / (w * 4);
    let mut y = 0;
    while y < h {
        let n = band.min(h - y);
        let area = [0i32, y as i32, w as i32, n as i32];
        let to = &mut px[y as usize * w as usize..];
        if call!(c, 7, (*const i32, u32, u32, *mut u32), area.as_ptr(), w * 4, w * 4 * n, to.as_mut_ptr()) < 0 {
            return None;
        }
        y += n;
    }
    let mut icc = None;
    if let Some(context) = make(&f, 15) {
        let mut n = 0u32;
        let list = [context.0];
        if call!(frame, 9, (u32, *const *mut c_void, *mut u32), 1, list.as_ptr(), &mut n) >= 0 && n > 0 {
            let mut size = 0u32;
            if call!(context, 7, (u32, *mut u8, *mut u32), 0, null_mut(), &mut size) >= 0 && size > 0 && size < 1 << 24 {
                let mut p = vec![0u8; size as usize];
                if call!(context, 7, (u32, *mut u8, *mut u32), size, p.as_mut_ptr(), &mut size) >= 0 {
                    icc = Some(p);
                }
            }
        }
    }
    Some((w, h, px, icc))
}

pub fn encode_jxr(w: i32, h: i32, px: &[u32]) -> Result<Vec<u8>, String> {
    let path = std::env::temp_dir().join(format!("paint-craft-{}.jxr", std::process::id()));
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain([0]).collect();
    let done = apart(|| unsafe { write(w as u32, h as u32, px, &wide) });
    let d = std::fs::read(&path);
    let _ = std::fs::remove_file(&path);
    match (done, d) {
        (Some(()), Ok(d)) if !d.is_empty() => Ok(d),
        _ => Err(String::from("Windows can't write this picture as JPEG XR.")),
    }
}

unsafe fn write(w: u32, h: u32, px: &[u32], path: &[u16]) -> Option<()> {
    let f = factory()?;
    let s = make(&f, 14)?;
    if call!(s, 15, (*const u16, u32), path.as_ptr(), 0x4000_0000) < 0 {
        return None;
    }
    let mut enc = Com(null_mut());
    if call!(f, 8, (*const Guid, *const Guid, *mut *mut c_void), &JXR, null(), &mut enc.0) < 0 || call!(enc, 3, (*mut c_void, u32), s.0, 2) < 0 {
        return None;
    }
    let mut frame = Com(null_mut());
    if call!(enc, 10, (*mut *mut c_void, *mut *mut c_void), &mut frame.0, null_mut()) < 0 || call!(frame, 3, (*mut c_void), null_mut()) < 0 {
        return None;
    }
    let clear = px.iter().any(|p| *p >> 24 != 255);
    let mut kind = if clear { Guid(BGRA.0, BGRA.1, BGRA.2, BGRA.3) } else { Guid(BGR.0, BGR.1, BGR.2, BGR.3) };
    let want = kind.3[7];
    if call!(frame, 4, (u32, u32), w, h) < 0 || call!(frame, 6, (*mut Guid), &mut kind) < 0 || kind.0 != BGRA.0 || kind.3[7] != want {
        return None;
    }
    for y in 0..h as usize {
        let row = &px[y * w as usize..(y + 1) * w as usize];
        let mut b = Vec::with_capacity(row.len() * 4);
        for p in row {
            b.extend_from_slice(&p.to_le_bytes()[..if clear { 4 } else { 3 }]);
        }
        if call!(frame, 10, (u32, u32, u32, *const u8), 1, b.len() as u32, b.len() as u32, b.as_ptr()) < 0 {
            return None;
        }
    }
    if call!(frame, 12, (),) < 0 || call!(enc, 11, (),) < 0 { None } else { Some(()) }
}
