//! Colours: Windows' dark and light modes, and its accent colours.

use crate::raster::{blue, green, mix, red};

/// The accents that the logo is made in. The first is Windows' default.
pub const LOGO_ACCENTS: [(&str, u32); 6] = [
    ("blue", 0xff0078d4),
    ("gold", 0xffe3a812),
    ("red", 0xffe74856),
    ("green", 0xff10893e),
    ("purple", 0xff8764b8),
    ("steel", 0xff68768a),
];

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub accent: u32,
    /// The accent as controls show it: lighter on dark, darker on light.
    pub fill: u32,
    pub on_fill: u32,
    /// Behind everything, like Mica.
    pub base: u32,
    pub panel: u32,
    pub raised: u32,
    pub control: u32,
    pub hover: u32,
    pub pressed: u32,
    pub line: u32,
    pub text: u32,
    pub dim: u32,
    pub faint: u32,
    pub canvas: u32,
}

pub fn luminance(c: u32) -> u32 {
    (red(c) * 299 + green(c) * 587 + blue(c) * 114) / 1000
}

impl Theme {
    /// `shades` are the accent as Windows' own controls show it: on dark, and on light.
    pub fn new(dark: bool, accent: u32, shades: Option<(u32, u32)>) -> Theme {
        let accent = accent | 0xff00_0000;
        let fill = match shades {
            Some(s) => if dark { s.0 } else { s.1 },
            None => if dark { mix(accent, 0xffffffff, 72) } else { mix(accent, 0xff000000, 30) },
        };
        let on_fill = if luminance(fill) > 135 { 0xff000000 } else { 0xffffffff };
        if dark {
            Theme {
                dark,
                accent,
                fill,
                on_fill,
                base: mix(0xff202020, accent, 10),
                panel: 0xff2b2b2b,
                raised: 0xff2c2c2c,
                control: 0xff383838,
                hover: 0x17ffffff,
                pressed: 0x0dffffff,
                line: 0x1cffffff,
                text: 0xffffffff,
                dim: 0xffc5c5c5,
                faint: 0xff8a8a8a,
                canvas: 0xff191919,
            }
        } else {
            Theme {
                dark,
                accent,
                fill,
                on_fill,
                base: mix(0xfff3f3f3, accent, 10),
                panel: 0xfffbfbfb,
                raised: 0xfff9f9f9,
                control: 0xffffffff,
                hover: 0x0e000000,
                pressed: 0x18000000,
                line: 0x1a000000,
                text: 0xff1b1b1b,
                dim: 0xff5d5d5d,
                faint: 0xff8b8b8b,
                canvas: 0xffe4e4e4,
            }
        }
    }
}

pub fn parse_hex(text: &str) -> Option<u32> {
    let t = text.trim().trim_start_matches('#');
    if t.is_empty() || !t.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    match t.len() {
        3 => {
            let (r, g, b) = ((v >> 8) & 15, (v >> 4) & 15, v & 15);
            Some(0xff00_0000 | (r * 17) << 16 | (g * 17) << 8 | b * 17)
        }
        6 => Some(0xff00_0000 | v),
        8 => Some(v),
        _ => None,
    }
}

/// How the system looks now. The app has no colours of its own to choose: Windows decides.
#[derive(Clone, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub accent: u32,
    pub shades: Option<(u32, u32)>,
}

pub fn config_dir() -> String {
    if let Ok(d) = std::env::var("PAINTCRAFT_HOME") {
        return d;
    }
    crate::system::config_dir()
}

impl Look {
    pub fn load() -> Look {
        let mut s = Look { dark: true, accent: LOGO_ACCENTS[0].1, shades: None };
        s.read();
        s
    }
    /// Asks the system again. Returns whether anything changed.
    /// On Linux the launcher keeps a file in step with the desktop, or with Windows around WSL.
    pub fn read(&mut self) -> bool {
        let was = self.clone();
        if let Ok(text) = std::fs::read_to_string(format!("{}/system-theme", config_dir())) {
            for line in text.lines() {
                match line.split_once('=') {
                    Some(("theme", "dark")) => self.dark = true,
                    Some(("theme", "light")) => self.dark = false,
                    Some(("accent", v)) => self.accent = parse_hex(v).unwrap_or(self.accent),
                    _ => {}
                }
            }
        }
        if let Some(l) = crate::system::theme() {
            self.dark = l.dark;
            self.accent = l.accent;
            self.shades = l.shades;
        }
        was != *self
    }
    pub fn theme(&self) -> Theme {
        Theme::new(self.dark, self.accent, self.shades)
    }
}
