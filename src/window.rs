//! What a window tells the app. `x11.rs` and `win32.rs` each have a `Window` that gives these events.

#[cfg(windows)]
pub use crate::win32::Window;
#[cfg(not(windows))]
pub use crate::x11::Window;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A key's symbol, and whether Shift, Control and Alt are down.
    Key(u32, bool, bool, bool),
    KeyUp(u32),
    Press(i32, i32, i32, bool, bool),
    Release(i32, i32, i32),
    Move(i32, i32, bool, bool),
    Leave,
    Resize(i32, i32),
    /// Part of the window has to be drawn again. Only X11 asks for this.
    #[cfg(not(windows))]
    Expose,
    Close,
}

pub const BACKSPACE: u32 = 0xff08;
pub const TAB: u32 = 0xff09;
pub const ENTER: u32 = 0xff0d;
pub const ESCAPE: u32 = 0xff1b;
pub const DELETE: u32 = 0xffff;
