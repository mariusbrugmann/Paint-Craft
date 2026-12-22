//! A native window on Windows. Rattle can't compile to Windows, so only `rustc` builds this file.
//!
//! The window has a thread of its own, which passes events on through a channel. So it stays
//! responsive while an effect runs, and the app redraws while the window is being resized.

use crate::raster::{Canvas, Rect};
use crate::window::{self, Event};
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

type Handle = *mut c_void;
type Proc = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
struct Class {
    size: u32,
    style: u32,
    call: Proc,
    extra: [i32; 2],
    module: Handle,
    icon: Handle,
    cursor: Handle,
    back: Handle,
    menu: *const u16,
    name: *const u16,
    small: Handle,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Message {
    window: Handle,
    kind: u32,
    w: usize,
    l: isize,
    time: u32,
    at: Point,
}
#[repr(C)]
struct Painting {
    dc: Handle,
    erase: i32,
    area: Area,
    rest: [i32; 10],
}
#[repr(C)]
struct Track {
    size: u32,
    flags: u32,
    window: Handle,
    hover: u32,
}
#[repr(C)]
struct IconInfo {
    icon: i32,
    x: u32,
    y: u32,
    mask: Handle,
    color: Handle,
}
#[repr(C)]
struct Header {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    rest: [u32; 6],
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(c: *const Class) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Handle, menu: Handle, module: Handle, p: Handle) -> Handle;
    fn DefWindowProcW(w: Handle, m: u32, a: usize, b: isize) -> isize;
    fn GetMessageW(m: *mut Message, w: Handle, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const Message) -> i32;
    fn DispatchMessageW(m: *const Message) -> isize;
    fn ShowWindow(w: Handle, how: i32) -> i32;
    fn AdjustWindowRectEx(r: *mut Area, style: u32, menu: i32, ex: u32) -> i32;
    fn GetClientRect(w: Handle, r: *mut Area) -> i32;
    fn SystemParametersInfoW(a: u32, b: u32, p: *mut Area, f: u32) -> i32;
    fn GetDC(w: Handle) -> Handle;
    fn ReleaseDC(w: Handle, dc: Handle) -> i32;
    fn BeginPaint(w: Handle, p: *mut Painting) -> Handle;
    fn EndPaint(w: Handle, p: *const Painting) -> i32;
    fn SetWindowTextW(w: Handle, t: *const u16) -> i32;
    fn SendMessageW(w: Handle, m: u32, a: usize, b: isize) -> isize;
    fn SetCapture(w: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(t: *mut Track) -> i32;
    fn ScreenToClient(w: Handle, p: *mut Point) -> i32;
    fn GetKeyState(k: i32) -> i16;
    fn LoadCursorW(m: Handle, n: usize) -> Handle;
    fn LoadIconW(m: Handle, n: usize) -> Handle;
    fn CreateIconIndirect(i: *const IconInfo) -> Handle;
    fn DestroyIcon(i: Handle) -> i32;
    fn MessageBoxW(w: Handle, t: *const u16, c: *const u16, f: u32) -> i32;
    fn OpenClipboard(w: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(f: u32, h: Handle) -> Handle;
    fn GetClipboardData(f: u32) -> Handle;
    fn IsClipboardFormatAvailable(f: u32) -> i32;
    fn GetClipboardSequenceNumber() -> u32;
}
#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(dc: Handle, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, sw: i32, sh: i32, px: *const u32, head: *const Header, use_: u32, op: u32) -> i32;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bits: u32, d: *const c_void) -> Handle;
    fn DeleteObject(o: Handle) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> Handle;
    fn AttachConsole(p: u32) -> i32;
    fn GetLogicalDrives() -> u32;
    fn GlobalAlloc(f: u32, n: usize) -> Handle;
    fn GlobalLock(h: Handle) -> *mut u8;
    fn GlobalUnlock(h: Handle) -> i32;
    fn GlobalSize(h: Handle) -> usize;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(root: isize, key: *const u16, name: *const u16, f: u32, kind: *mut u32, d: *mut c_void, n: *mut u32) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(w: Handle, a: u32, d: *const c_void, n: u32) -> i32;
}

const STYLE: u32 = 0x00cf_0000;
const SMALLEST: (i32, i32) = (900, 600);

/// The window's thread sends events here.
static EVENTS: Mutex<Option<Sender<Event>>> = Mutex::new(None);
/// What the window shows, for when Windows asks to have it drawn again.
static SHOWN: Mutex<Option<Canvas>> = Mutex::new(None);
static BUTTONS: AtomicI32 = AtomicI32::new(0);
static WHEEL: AtomicI32 = AtomicI32::new(0);
/// The clipboard's number after our own last copy.
static OURS: AtomicU32 = AtomicU32::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn tell(e: Event) {
    if let Ok(s) = EVENTS.lock() {
        if let Some(s) = &*s {
            let _ = s.send(e);
        }
    }
}

unsafe fn blit(dc: Handle, c: &Canvas, r: Rect) {
    let r = r.intersect(&c.bounds());
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    // A negative height means that the first row is the top one.
    let head = Header { size: 40, w: c.w, h: -r.h, planes: 1, bits: 32, rest: [0; 6] };
    let from = c.px[(r.y * c.w) as usize..].as_ptr();
    StretchDIBits(dc, r.x, r.y, r.w, r.h, r.x, 0, r.w, r.h, from, &head, 0, 0x00cc_0020);
}

fn down(key: i32) -> bool {
    unsafe { GetKeyState(key) < 0 }
}

/// The key's symbol as X11 numbers it, for keys that type nothing.
fn special(key: usize) -> u32 {
    match key {
        0x08 => window::BACKSPACE,
        0x09 => window::TAB,
        0x0d => window::ENTER,
        0x1b => window::ESCAPE,
        0x2e => window::DELETE,
        0x21 => 0xff55,
        0x22 => 0xff56,
        0x23 => 0xff57,
        0x24 => 0xff50,
        0x25..=0x28 => 0xff51 + (key as u32 - 0x25),
        0x70..=0x7b => 0xffbe + (key as u32 - 0x70),
        _ => 0,
    }
}

/// The plain key of a shortcut, such as `s` in Ctrl+S.
fn letter(key: usize) -> u32 {
    match key {
        0x30..=0x39 => key as u32,
        0x41..=0x5a => key as u32 + 32,
        0x60..=0x69 => key as u32 - 0x30,
        0xbb | 0x6b => '=' as u32,
        0xbd | 0x6d => '-' as u32,
        _ => 0,
    }
}

unsafe extern "system" fn call(w: Handle, m: u32, a: usize, b: isize) -> isize {
    let (x, y) = (b as i16 as i32, (b >> 16) as i16 as i32);
    let (shift, control) = (down(0x10), down(0x11));
    match m {
        // Size
        0x0005 => {
            if a != 1 && x > 0 && y > 0 {
                tell(Event::Resize(b as u16 as i32, (b >> 16) as u16 as i32));
            }
            0
        }
        // Paint
        0x000f => {
            let mut p: Painting = std::mem::zeroed();
            let dc = BeginPaint(w, &mut p);
            if let Ok(s) = SHOWN.lock() {
                if let Some(c) = &*s {
                    blit(dc, c, Rect::new(p.area.left, p.area.top, p.area.right - p.area.left, p.area.bottom - p.area.top));
                }
            }
            EndPaint(w, &p);
            0
        }
        // Close. The app decides, since it may have to ask about unsaved work.
        0x0010 => {
            tell(Event::Close);
            0
        }
        // The background is never erased, so that nothing flashes.
        0x0014 => 1,
        // The smallest size
        0x0024 => {
            let mut r = Area { left: 0, top: 0, right: SMALLEST.0, bottom: SMALLEST.1 };
            AdjustWindowRectEx(&mut r, STYLE, 0, 0);
            *(b as *mut Point).add(3) = Point { x: r.right - r.left, y: r.bottom - r.top };
            0
        }
        // Key down
        0x0100 => {
            let alt = down(0x12);
            let s = special(a);
            // AltGr counts as Ctrl and Alt, but it types.
            let types = down(0xa5);
            if s != 0 {
                tell(Event::Key(s, shift, control, alt));
            } else if control && !types && letter(a) != 0 {
                tell(Event::Key(letter(a), shift, true, alt));
            }
            0
        }
        // Key up
        0x0101 => {
            if a == 0x20 {
                tell(Event::KeyUp(0x20));
            }
            0
        }
        // A character
        0x0102 => {
            let c = a as u32;
            if c >= 0x20 && c != 0x7f && !(0xd800..0xe000).contains(&c) {
                tell(Event::Key(if c < 0x100 { c } else { 0x0100_0000 | c }, shift, false, false));
            }
            0
        }
        // Move
        0x0200 => {
            let mut t = Track { size: std::mem::size_of::<Track>() as u32, flags: 2, window: w, hover: 0 };
            TrackMouseEvent(&mut t);
            tell(Event::Move(x, y, shift, control));
            0
        }
        // A button goes down: left, right or middle
        0x0201 | 0x0204 | 0x0207 => {
            let k = [1, 3, 2][(m as usize - 0x201) / 3];
            if BUTTONS.fetch_or(1 << k, Ordering::Relaxed) == 0 {
                SetCapture(w);
            }
            tell(Event::Press(k, x, y, shift, control));
            0
        }
        0x0202 | 0x0205 | 0x0208 => {
            let k = [1, 3, 2][(m as usize - 0x202) / 3];
            if BUTTONS.fetch_and(!(1 << k), Ordering::Relaxed) == 1 << k {
                ReleaseCapture();
            }
            tell(Event::Release(k, x, y));
            0
        }
        // The wheel, up and down or sideways. A touchpad sends many small steps.
        0x020a | 0x020e => {
            let mut p = Point { x, y };
            ScreenToClient(w, &mut p);
            let turn = (a >> 16) as i16 as i32;
            let mut all = WHEEL.load(Ordering::Relaxed) + turn;
            while all.abs() >= 120 {
                let up = all > 0;
                let k = if m == 0x020a { if up { 4 } else { 5 } } else if up { 7 } else { 6 };
                tell(Event::Press(k, p.x, p.y, shift, control));
                all -= if up { 120 } else { -120 };
            }
            WHEEL.store(all, Ordering::Relaxed);
            0
        }
        0x02a3 => {
            tell(Event::Leave);
            0
        }
        _ => DefWindowProcW(w, m, a, b),
    }
}

pub struct Window {
    window: Handle,
    events: Receiver<Event>,
    icon: Handle,
}

impl Window {
    pub fn open(title: &str, w: i32, h: i32) -> Result<Window, String> {
        let (tx, events) = channel();
        if let Ok(mut s) = EVENTS.lock() {
            *s = Some(tx);
        }
        let (ready, made) = channel::<usize>();
        let title = wide(title);
        std::thread::spawn(move || unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let name = wide("Paint-Craft");
            let icon = LoadIconW(module, 1);
            let c = Class {
                size: std::mem::size_of::<Class>() as u32,
                style: 0,
                call,
                extra: [0; 2],
                module,
                icon,
                cursor: LoadCursorW(std::ptr::null_mut(), 32512),
                back: std::ptr::null_mut(),
                menu: std::ptr::null(),
                name: name.as_ptr(),
                small: icon,
            };
            RegisterClassExW(&c);
            let mut r = Area { left: 0, top: 0, right: w, bottom: h };
            AdjustWindowRectEx(&mut r, STYLE, 0, 0);
            // It opens in the middle, and no larger than the space beside the taskbar.
            let mut all = Area { left: 0, top: 0, right: 1280, bottom: 720 };
            SystemParametersInfoW(0x30, 0, &mut all, 0);
            let (aw, ah) = (all.right - all.left, all.bottom - all.top);
            let (w, h) = ((r.right - r.left).min(aw), (r.bottom - r.top).min(ah));
            let null = std::ptr::null_mut();
            let win = CreateWindowExW(0, name.as_ptr(), title.as_ptr(), STYLE, all.left + (aw - w) / 2, all.top + (ah - h) / 2, w, h, null, null, module, null);
            let _ = ready.send(win as usize);
            if win.is_null() {
                return;
            }
            let mut m: Message = std::mem::zeroed();
            while GetMessageW(&mut m, null, 0, 0) > 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        });
        let window = made.recv().unwrap_or(0) as Handle;
        if window.is_null() {
            return Err(String::from("Windows couldn't make a window."));
        }
        // The real size may be smaller than what was asked for.
        let mut r = Area::default();
        unsafe { GetClientRect(window, &mut r) };
        tell(Event::Resize(r.right, r.bottom));
        Ok(Window { window, events, icon: std::ptr::null_mut() })
    }

    pub fn title(&mut self, text: &str) -> Result<(), String> {
        unsafe { SetWindowTextW(self.window, wide(text).as_ptr()) };
        Ok(())
    }

    /// Sets the icon, and whether Windows draws the title bar dark.
    pub fn look(&mut self, icon: &Canvas, dark: bool) -> Result<(), String> {
        unsafe {
            let on = dark as i32;
            DwmSetWindowAttribute(self.window, 20, &on as *const i32 as *const c_void, 4);
            let mask = vec![0u8; ((icon.w + 15) / 16 * 2 * icon.h) as usize];
            let i = IconInfo {
                icon: 1,
                x: 0,
                y: 0,
                mask: CreateBitmap(icon.w, icon.h, 1, 1, mask.as_ptr() as *const c_void),
                color: CreateBitmap(icon.w, icon.h, 1, 32, icon.px.as_ptr() as *const c_void),
            };
            let made = CreateIconIndirect(&i);
            DeleteObject(i.mask);
            DeleteObject(i.color);
            for size in 0..2 {
                SendMessageW(self.window, 0x80, size, made as isize);
            }
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
            self.icon = made;
        }
        Ok(())
    }

    /// Waits for events, and returns all that have come. None come if `wait` runs out first.
    pub fn events(&mut self, wait: Option<Duration>) -> Result<Vec<Event>, String> {
        let first = match self.events.recv_timeout(wait.unwrap_or(Duration::from_secs(3600))) {
            Ok(e) => e,
            Err(RecvTimeoutError::Timeout) => return Ok(Vec::new()),
            Err(RecvTimeoutError::Disconnected) => return Err(String::from("The window is gone.")),
        };
        let mut all = vec![first];
        while let Ok(e) = self.events.try_recv() {
            // While the window is being resized, only its newest size matters.
            if let (Event::Resize(..), Some(Event::Resize(..))) = (e, all.last()) {
                all.pop();
            }
            all.push(e);
        }
        Ok(all)
    }

    /// Shows a part of a frame.
    pub fn present(&mut self, c: &Canvas, area: Rect) -> Result<(), String> {
        let mut area = area.intersect(&c.bounds());
        if let Ok(mut s) = SHOWN.lock() {
            match &mut *s {
                Some(o) if o.w == c.w && o.h == c.h => {
                    for y in area.y..area.bottom() {
                        let at = (y * c.w + area.x) as usize;
                        o.px[at..at + area.w as usize].copy_from_slice(&c.px[at..at + area.w as usize]);
                    }
                }
                other => {
                    let mut o = Canvas::new(c.w, c.h, 0);
                    o.px.copy_from_slice(&c.px);
                    *other = Some(o);
                    area = c.bounds();
                }
            }
        }
        unsafe {
            let dc = GetDC(self.window);
            blit(dc, c, area);
            ReleaseDC(self.window, dc);
            // It is shown only once there is something to see.
            static OPEN: AtomicI32 = AtomicI32::new(0);
            if OPEN.swap(1, Ordering::Relaxed) == 0 {
                ShowWindow(self.window, 5);
            }
        }
        Ok(())
    }
}

/// Lets `--help` and the like print to the terminal that started the program.
pub fn use_console() {
    unsafe { AttachConsole(u32::MAX) };
}

pub fn message(text: &str) {
    // A terminal has seen the text already.
    if std::env::args().count() > 1 {
        return;
    }
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Paint-Craft").as_ptr(), 0x10) };
}

/// A number from the current user's registry.
pub fn registry(key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, wide(key).as_ptr(), wide(name).as_ptr(), 0x10, std::ptr::null_mut(), &mut v as *mut u32 as *mut c_void, &mut n) };
    if r == 0 { Some(v) } else { None }
}

pub fn drives() -> u32 {
    unsafe { GetLogicalDrives() }
}

const DIB: u32 = 8;

pub fn set_clipboard(d: &[u8]) {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        // Windows owns this memory once it's on the clipboard.
        let h = GlobalAlloc(2, d.len());
        let p = GlobalLock(h);
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len());
            GlobalUnlock(h);
            SetClipboardData(DIB, h);
        }
        CloseClipboard();
        OURS.store(GetClipboardSequenceNumber(), Ordering::Relaxed);
    }
}

/// Whether another program has put a picture there since our last copy.
pub fn clipboard_changed() -> bool {
    unsafe { IsClipboardFormatAvailable(DIB) != 0 && GetClipboardSequenceNumber() != OURS.load(Ordering::Relaxed) }
}

pub fn clipboard() -> Option<Vec<u8>> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        let h = GetClipboardData(DIB);
        let mut out = None;
        if !h.is_null() {
            let p = GlobalLock(h);
            if !p.is_null() {
                out = Some(std::slice::from_raw_parts(p, GlobalSize(h)).to_vec());
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        out.filter(|d| d.len() >= 40)
    }
}
