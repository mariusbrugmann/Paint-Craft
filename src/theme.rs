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

/// The palette in Windows' Settings > Personalisation > Colours.
pub const WINDOWS_ACCENTS: [u32; 48] = [
    0xffffb900, 0xffff8c00, 0xfff7630c, 0xffca5010, 0xffda3b01, 0xffef6950, 0xffd13438, 0xffff4343,
    0xffe74856, 0xffe81123, 0xffea005e, 0xffc30052, 0xffe3008c, 0xffbf0077, 0xffc239b3, 0xff9a0089,
    0xff0078d4, 0xff0063b1, 0xff8e8cd8, 0xff6b69d6, 0xff8764b8, 0xff744da9, 0xffb146c2, 0xff881798,
    0xff0099bc, 0xff2d7d9a, 0xff00b7c3, 0xff038387, 0xff00b294, 0xff018574, 0xff00cc6a, 0xff10893e,
    0xff7a7574, 0xff5d5a58, 0xff68768a, 0xff515c6b, 0xff567c73, 0xff486860, 0xff498205, 0xff107c10,
    0xff767676, 0xff4c4a48, 0xff69797e, 0xff4a5459, 0xff647c64, 0xff525e54, 0xff847545, 0xff7e735f,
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
    pub fn new(dark: bool, accent: u32) -> Theme {
        let accent = accent | 0xff00_0000;
        let fill = if dark { mix(accent, 0xffffffff, 72) } else { mix(accent, 0xff000000, 30) };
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

/// Where the theme comes from. `None` means "follow Windows".
#[derive(Clone)]
pub struct Settings {
    pub dark: Option<bool>,
    pub accent: Option<u32>,
    pub system_dark: bool,
    pub system_accent: u32,
}

pub fn config_dir() -> String {
    if let Ok(d) = std::env::var("PAINTCRAFT_HOME") {
        return d;
    }
    let base = match std::env::var("XDG_CONFIG_HOME") {
        Ok(d) => d,
        Err(_) => format!("{}/.config", std::env::var("HOME").unwrap_or(String::from("/tmp"))),
    };
    format!("{}/paintcraft", base)
}

impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings { dark: None, accent: None, system_dark: true, system_accent: LOGO_ACCENTS[0].1 };
        s.read_system();
        if let Ok(text) = std::fs::read_to_string(format!("{}/settings", config_dir())) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "theme" => s.dark = mode(v),
                        "accent" => s.accent = parse_hex(v),
                        _ => {}
                    }
                }
            }
        }
        s
    }
    /// The launcher keeps this file in step with Windows' registry. Returns whether it changed.
    pub fn read_system(&mut self) -> bool {
        let was = (self.system_dark, self.system_accent);
        if let Ok(text) = std::fs::read_to_string(format!("{}/system-theme", config_dir())) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "theme" => self.system_dark = mode(v).unwrap_or(self.system_dark),
                        "accent" => self.system_accent = parse_hex(v).unwrap_or(self.system_accent),
                        _ => {}
                    }
                }
            }
        }
        was.0 != self.system_dark || was.1 != self.system_accent
    }
    pub fn save(&self) {
        let theme = match self.dark {
            Some(true) => "dark",
            Some(false) => "light",
            None => "system",
        };
        let accent = match self.accent {
            Some(c) => format!("{:06x}", c & 0xffffff),
            None => String::from("system"),
        };
        let _ = std::fs::create_dir_all(config_dir());
        let _ = std::fs::write(format!("{}/settings", config_dir()), format!("theme={}\naccent={}\n", theme, accent));
    }
    pub fn theme(&self) -> Theme {
        Theme::new(self.dark.unwrap_or(self.system_dark), self.accent.unwrap_or(self.system_accent))
    }
}

pub fn mode(text: &str) -> Option<bool> {
    match text.trim() {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    }
}
