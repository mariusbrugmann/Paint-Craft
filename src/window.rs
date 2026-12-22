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
    /// How hard a pen presses from here on, from 0 to 1, and whether with its eraser. Below 0 it's a mouse again.
    #[cfg(windows)]
    Pen(f32, bool),
    Resize(i32, i32),
    /// Part of the window has to be drawn again. Only X11 asks for this.
    #[cfg(not(windows))]
    Expose,
    Close,
    /// The window is on a screen with another scale, or the user changed it.
    #[cfg(windows)]
    Scale(f32),
    /// The system's colours may have changed.
    #[cfg(windows)]
    Look,
    /// Files were dropped on the window. `win32::dropped` has their names.
    #[cfg(windows)]
    Dropped,
}

pub const BACKSPACE: u32 = 0xff08;
pub const TAB: u32 = 0xff09;
pub const ENTER: u32 = 0xff0d;
pub const ESCAPE: u32 = 0xff1b;
pub const DELETE: u32 = 0xffff;
