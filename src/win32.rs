//! A native window on Windows. It calls Windows' own functions directly.
//!
//! The window has a thread of its own, which passes events on through a channel. So it stays
//! responsive while an effect runs, and the app redraws while the window is being resized.

use crate::raster::{Canvas, Rect};
use crate::window::{self, Event};
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize, Ordering};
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
struct Monitor {
    size: u32,
    all: Area,
    work: Area,
    flags: u32,
}
/// `OPENFILENAMEW`
#[repr(C)]
struct Choice {
    size: u32,
    owner: Handle,
    module: Handle,
    filter: *const u16,
    custom: *mut u16,
    custom_size: u32,
    filter_at: u32,
    file: *mut u16,
    file_size: u32,
    title: *mut u16,
    title_size: u32,
    dir: *const u16,
    caption: *const u16,
    flags: u32,
    name_at: u16,
    ext_at: u16,
    ext: *const u16,
    data: isize,
    hook: Handle,
    template: *const u16,
    more: Handle,
    rest: u32,
    flags_ex: u32,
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

/// What Windows knows of a pointer, and of a pen.
#[repr(C)]
#[derive(Clone, Copy)]
struct Pointer {
    kind: u32,
    id: u32,
    frame: u32,
    flags: u32,
    source: Handle,
    target: Handle,
    pixel: Point,
    metric: Point,
    raw_pixel: Point,
    raw_metric: Point,
    time: u32,
    history: u32,
    data: i32,
    keys: u32,
    count: u64,
    change: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Pen {
    pointer: Pointer,
    /// 1 for the button on its side, 2 when it's upside down, 4 when it erases.
    flags: u32,
    /// Which of the numbers below it measures.
    mask: u32,
    pressure: u32,
    turn: u32,
    tilt: [i32; 2],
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
    fn GetClientRect(w: Handle, r: *mut Area) -> i32;
    fn RedrawWindow(w: Handle, r: *const Area, part: Handle, f: u32) -> i32;
    fn BeginPaint(w: Handle, p: *mut Painting) -> Handle;
    fn EndPaint(w: Handle, p: *const Painting) -> i32;
    fn SetWindowTextW(w: Handle, t: *const u16) -> i32;
    fn SendMessageW(w: Handle, m: u32, a: usize, b: isize) -> isize;
    fn SetCapture(w: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(t: *mut Track) -> i32;
    fn ScreenToClient(w: Handle, p: *mut Point) -> i32;
    fn GetKeyState(k: i32) -> i16;
    fn GetPointerType(id: u32, kind: *mut u32) -> i32;
    fn GetPointerPenInfoHistory(id: u32, n: *mut u32, all: *mut Pen) -> i32;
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
    fn GetDpiForWindow(w: Handle) -> u32;
    fn AdjustWindowRectExForDpi(r: *mut Area, style: u32, menu: i32, ex: u32, dpi: u32) -> i32;
    fn SetWindowPos(w: Handle, after: Handle, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> i32;
    fn MonitorFromWindow(w: Handle, f: u32) -> Handle;
    fn GetMonitorInfoW(m: Handle, i: *mut Monitor) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn DragAcceptFiles(w: Handle, on: i32);
    fn DragQueryFileW(d: Handle, k: u32, name: *mut u16, n: u32) -> u32;
    fn DragFinish(d: Handle);
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(p: Handle, how: u32) -> i32;
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(o: *mut Choice) -> i32;
    fn GetSaveFileNameW(o: *mut Choice) -> i32;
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
    fn GetConsoleWindow() -> Handle;
    fn GetUserDefaultLocaleName(n: *mut u16, len: i32) -> i32;
    fn GetUserPreferredUILanguages(f: u32, count: *mut u32, all: *mut u16, n: *mut u32) -> i32;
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
static DROPPED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// The scale that the user asked for, in percent, or 0 to follow the screen's.
static FORCED: AtomicU32 = AtomicU32::new(0);
static BUTTONS: AtomicI32 = AtomicI32::new(0);
/// The button that a pen on the screen stands for, or 0.
static PEN: Mutex<(i32, i32)> = Mutex::new((0, 0));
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
    let r = r.intersect(&Rect::new(0, 0, c.w, c.h));
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    // A negative height means that the first row is the top one.
    let head = Header { size: 40, w: c.w, h: -r.h, planes: 1, bits: 32, rest: [0; 6] };
    let from = c.px[(r.y * c.w) as usize..].as_ptr();
    StretchDIBits(dc, r.x, r.y, r.w, r.h, r.x, 0, r.w, r.h, from, &head, 0, 0x00cc_0020);
}

/// The space beside the taskbar on the window's screen.
unsafe fn work_area(w: Handle) -> Area {
    let mut m = Monitor { size: std::mem::size_of::<Monitor>() as u32, all: Area::default(), work: Area { left: 0, top: 0, right: 1280, bottom: 720 }, flags: 0 };
    GetMonitorInfoW(MonitorFromWindow(w, 2), &mut m);
    m.work
}

/// How many pixels a unit has: what Windows' display settings say, but no more than fits the smallest
/// window on the screen.
unsafe fn scale_for(w: Handle) -> f32 {
    let forced = FORCED.load(Ordering::Relaxed);
    if forced != 0 {
        return forced as f32 / 100.0;
    }
    let dpi = GetDpiForWindow(w).max(96);
    let work = work_area(w);
    let mut bar = Area::default();
    AdjustWindowRectExForDpi(&mut bar, STYLE, 0, 0, dpi);
    let (ww, wh) = (work.right - work.left - (bar.right - bar.left), work.bottom - work.top - (bar.bottom - bar.top));
    let fits = (ww as f32 / SMALLEST.0 as f32).min(wh as f32 / SMALLEST.1 as f32);
    // In quarters, as Windows itself offers.
    let fits = (fits * 4.0).floor() / 4.0;
    (dpi as f32 / 96.0).min(fits).max(1.0)
}

/// The outer size of a window whose inside has `w` by `h` units.
unsafe fn outer(win: Handle, w: i32, h: i32) -> (i32, i32) {
    let s = scale_for(win);
    let mut r = Area { left: 0, top: 0, right: (w as f32 * s) as i32, bottom: (h as f32 * s) as i32 };
    AdjustWindowRectExForDpi(&mut r, STYLE, 0, 0, GetDpiForWindow(win).max(96));
    (r.right - r.left, r.bottom - r.top)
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
            let (x, y) = outer(w, SMALLEST.0, SMALLEST.1);
            *(b as *mut Point).add(3) = Point { x, y };
            0
        }
        // Another scale, with the place that Windows suggests for the window
        0x02e0 => {
            tell(Event::Scale(scale_for(w)));
            let r = &*(b as *const Area);
            SetWindowPos(w, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, 0x14);
            0
        }
        // A setting or the accent changed
        0x001a | 0x0320 => {
            tell(Event::Look);
            DefWindowProcW(w, m, a, b)
        }
        // Dropped files
        0x0233 => {
            let d = a as Handle;
            let mut all = Vec::new();
            for k in 0..DragQueryFileW(d, u32::MAX, std::ptr::null_mut(), 0) {
                let n = DragQueryFileW(d, k, std::ptr::null_mut(), 0);
                let mut name = vec![0u16; n as usize + 1];
                DragQueryFileW(d, k, name.as_mut_ptr(), n + 1);
                all.push(String::from_utf16_lossy(&name[..n as usize]));
            }
            DragFinish(d);
            if let Ok(mut l) = DROPPED.lock() {
                l.append(&mut all);
            }
            tell(Event::Dropped);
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
        // A pen moves, comes down or goes up. A mouse and a finger do what they always did.
        0x0245..=0x0247 => {
            let id = (a & 0xffff) as u32;
            let mut kind = 0;
            if GetPointerType(id, &mut kind) == 0 || kind != 3 {
                return DefWindowProcW(w, m, a, b);
            }
            let mut all: [Pen; 64] = std::mem::zeroed();
            let mut n = 64u32;
            // The points since the last message, with the newest first.
            if GetPointerPenInfoHistory(id, &mut n, all.as_mut_ptr()) == 0 || n == 0 {
                return DefWindowProcW(w, m, a, b);
            }
            let n = n.min(64) as usize;
            let (button, _) = PEN.lock().map(|p| *p).unwrap_or((0, 0));
            for p in all[..n].iter().rev() {
                let mut at = p.pointer.pixel;
                ScreenToClient(w, &mut at);
                let eraser = p.flags & 6 != 0;
                // Some pens don't measure pressure.
                let force = if p.mask & 1 == 0 { 1.0 } else { p.pressure as f32 / 1024.0 };
                tell(Event::Pen(force, eraser));
                if m == 0x0245 || button != 0 && m == 0x0247 {
                    tell(Event::Move(at.x, at.y, shift, control));
                }
            }
            let mut at = all[0].pointer.pixel;
            ScreenToClient(w, &mut at);
            if m == 0x0246 {
                let k = if all[0].flags & 1 != 0 { 3 } else { 1 };
                if let Ok(mut p) = PEN.lock() {
                    *p = (k, 0);
                }
                SetCapture(w);
                tell(Event::Move(at.x, at.y, shift, control));
                tell(Event::Press(k, at.x, at.y, shift, control));
            } else if m == 0x0247 && button != 0 {
                if let Ok(mut p) = PEN.lock() {
                    *p = (0, 0);
                }
                ReleaseCapture();
                tell(Event::Release(button, at.x, at.y));
                tell(Event::Pen(-1.0, false));
            } else if button == 0 {
                tell(Event::Pen(-1.0, false));
            }
            0
        }
        // The pen went away
        0x024a => {
            tell(Event::Leave);
            DefWindowProcW(w, m, a, b)
        }
        // No ring for a held pen and no flicks, which would delay the start of strokes.
        0x02cc => 0x0001_0019,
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
    /// The size that it opened with, in pixels.
    pub size: (i32, i32),
    pub scale: f32,
}

impl Window {
    /// `w` and `h` are in units. `scale` is how many pixels each has, if it isn't up to the screen.
    pub fn open(title: &str, w: i32, h: i32, scale: Option<f32>) -> Result<Window, String> {
        FORCED.store(scale.map_or(0, |s| (s * 100.0) as u32), Ordering::Relaxed);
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
            let null = std::ptr::null_mut();
            let win = CreateWindowExW(0, name.as_ptr(), title.as_ptr(), STYLE, i32::MIN, 0, 1000, 700, null, null, module, null);
            if !win.is_null() {
                // Only now is it known which screen it's on. It opens in the middle, and no larger than that.
                let all = work_area(win);
                let (aw, ah) = (all.right - all.left, all.bottom - all.top);
                let (w, h) = outer(win, w, h);
                let (w, h) = (w.min(aw), h.min(ah));
                SetWindowPos(win, null, all.left + (aw - w) / 2, all.top + (ah - h) / 2, w, h, 0x14);
                DragAcceptFiles(win, 1);
            }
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
        WINDOW.store(window as usize, Ordering::Relaxed);
        Ok(Window { window, events, icon: std::ptr::null_mut(), size: (r.right, r.bottom), scale: unsafe { scale_for(window) } })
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
        let mut area = area.intersect(&Rect::new(0, 0, c.w, c.h));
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
                    area = Rect::new(0, 0, c.w, c.h);
                }
            }
        }
        unsafe {
            // The window's own thread draws, and this waits for it. What another thread draws could stay
            // in a buffer until that thread draws again.
            if !area.is_empty() {
                let r = Area { left: area.x, top: area.y, right: area.right(), bottom: area.bottom() };
                RedrawWindow(self.window, &r, std::ptr::null_mut(), 0x121);
            }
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
    if unsafe { GetConsoleWindow() } != std::ptr::null_mut() {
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

/// Up to 64 bytes from the current user's registry.
pub fn registry_bytes(key: &str, name: &str) -> Vec<u8> {
    let (mut v, mut n) = ([0u8; 64], 64u32);
    let r = unsafe { RegGetValueW(0x8000_0001u32 as i32 as isize, wide(key).as_ptr(), wide(name).as_ptr(), 8, std::ptr::null_mut(), v.as_mut_ptr() as *mut c_void, &mut n) };
    if r == 0 { v[..(n as usize).min(64)].to_vec() } else { Vec::new() }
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

pub fn dropped() -> Vec<String> {
    match DROPPED.lock() {
        Ok(mut l) => std::mem::take(&mut *l),
        Err(_) => Vec::new(),
    }
}

/// The language that Windows' own windows are in, such as `de-DE`.
pub fn language() -> String {
    let mut all = [0u16; 512];
    let (mut count, mut n) = (0u32, all.len() as u32);
    unsafe {
        if GetUserPreferredUILanguages(8, &mut count, all.as_mut_ptr(), &mut n) == 0 || count == 0 {
            all = [0; 512];
            GetUserDefaultLocaleName(all.as_mut_ptr(), 85);
        }
    }
    String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or(&[]))
}

/// Windows' own dialog to open or save. It returns no names if the user cancels.
pub fn choose_files(saving: bool, dir: &str, name: &str) -> Vec<String> {
    // Pairs of a name and its patterns. `\0` parts them all, and two of them end the list.
    let kinds: Vec<_> = crate::formats::FORMATS.iter().filter(|f| if saving { f.save } else { f.open }).collect();
    let list = |ends: &[&str]| ends.iter().filter(|e| !saving || crate::formats::saves(e)).map(|e| format!("*.{}", e)).collect::<Vec<_>>().join(";");
    let mut filter = String::new();
    if !saving {
        let all: Vec<String> = kinds.iter().map(|k| list(k.ends)).collect();
        filter.push_str(&format!("{}\0{}\0", crate::lang::tr("Pictures"), all.join(";")));
    }
    for k in &kinds {
        filter.push_str(&format!("{} ({})\0{}\0", crate::lang::tr(k.name), list(k.ends), list(k.ends)));
    }
    if !saving {
        filter.push_str(&format!("{} (*.icc;*.icm)\0*.icc;*.icm\0", crate::lang::tr("Color profile")));
    }
    let ext = crate::plugins::extension(name);
    let mut at = kinds.iter().position(|k| k.ends.contains(&ext.as_str())).unwrap_or(0);
    if name == "*.icc" {
        at = kinds.len() + 1;
    }
    let name = if saving { name } else { "" };
    let filter = wide(&filter);
    let default = wide(kinds.get(at).map_or("", |k| k.ends[0]));
    let dir = wide(&dir.replace('/', "\\"));
    let mut file = wide(name);
    file.resize(32768, 0);
    let mut o: Choice = unsafe { std::mem::zeroed() };
    o.size = std::mem::size_of::<Choice>() as u32;
    o.owner = WINDOW.load(Ordering::Relaxed) as Handle;
    o.filter = filter.as_ptr();
    o.filter_at = at as u32 + 1;
    o.file = file.as_mut_ptr();
    o.file_size = file.len() as u32;
    o.dir = dir.as_ptr();
    o.ext = default.as_ptr();
    // Explorer's style, sizable, and no change of the current folder. A folder has to exist.
    o.flags = 0x0088_080c | if saving { 0x2 } else { 0x1200 };
    let done = unsafe {
        CoInitializeEx(std::ptr::null_mut(), 2);
        if saving { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) }
    };
    if done == 0 {
        return Vec::new();
    }
    // One full path, or a folder and then the names in it.
    let all: Vec<String> = file.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| String::from_utf16_lossy(p)).collect();
    if all.len() < 2 { all } else { all[1..].iter().map(|n| format!("{}/{}", all[0], n)).collect() }
}

/// Without a terminal, a crash would just make the window vanish.
pub fn report_crashes() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |e| {
        if crate::formats::GUARDED.load(Ordering::SeqCst) > 0 {
            return;
        }
        usual(e);
        message(&format!("Paint-Craft has to close because of an error in it. Pictures that you haven't saved are lost.\n\n{}", e));
    }));
}
