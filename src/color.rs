//! Colour profiles. A picture without one is sRGB.

use moxcms::{ColorProfile, DataColorSpace, Layout, RenderingIntent, TransformExecutor, TransformOptions};
use std::rc::Rc;
use std::sync::Arc;

pub type Icc = Rc<Vec<u8>>;

pub const PROFILES: [&str; 6] = ["sRGB", "Display P3", "Adobe RGB (1998)", "ProPhoto RGB", "BT.2020", "DCI-P3"];

/// One of `PROFILES` as a file holds it. sRGB is `None`, as pictures without a profile are sRGB.
pub fn built_in(k: usize) -> Option<Icc> {
    let p = match k {
        1 => ColorProfile::new_display_p3(),
        2 => ColorProfile::new_adobe_rgb(),
        3 => ColorProfile::new_pro_photo_rgb(),
        4 => ColorProfile::new_bt2020(),
        5 => ColorProfile::new_dci_p3(),
        _ => return None,
    };
    p.encode().ok().map(Rc::new)
}

/// Reads a profile from a file. What isn't for RGB pictures doesn't count.
pub fn read(d: &[u8]) -> Option<Icc> {
    let p = std::panic::catch_unwind(|| ColorProfile::new_from_slice(d).ok()).ok()??;
    if p.color_space != DataColorSpace::Rgb || name(d) == "sRGB" {
        return None;
    }
    Some(Rc::new(d.to_vec()))
}

/// The profile in a file of its own: none for sRGB, or nothing at all if it isn't one for RGB pictures.
pub fn profile(d: &[u8]) -> Option<Option<Icc>> {
    let p = std::panic::catch_unwind(|| ColorProfile::new_from_slice(d).ok()).ok()??;
    if p.color_space == DataColorSpace::Rgb { Some(read(d)) } else { None }
}

/// What a profile calls itself.
pub fn name(d: &[u8]) -> String {
    use moxcms::ProfileText::*;
    let p = match ColorProfile::new_from_slice(d) {
        Ok(p) => p,
        Err(_) => return String::from("Unknown"),
    };
    let s = match p.description {
        Some(PlainString(s)) => s,
        Some(Localizable(v)) => v.into_iter().next().map(|s| s.value).unwrap_or_default(),
        Some(Description(s)) => {
            if s.ascii_string.is_empty() { s.unicode_string } else { s.ascii_string }
        }
        None => String::new(),
    };
    let s = s.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    if s.is_empty() {
        String::from("Unnamed profile")
    } else if s.starts_with("sRGB") {
        String::from("sRGB")
    } else {
        String::from(s)
    }
}
pub fn title(p: &Option<Icc>) -> String {
    // Ours have names that differ a little from those in the menu.
    match (1..PROFILES.len()).find(|k| p.is_some() && built_in(*k) == *p) {
        Some(k) => String::from(PROFILES[k]),
        None => p.as_ref().map(|p| name(p)).unwrap_or(String::from("sRGB")),
    }
}

/// A conversion from one profile's colours to another's.
#[derive(Clone)]
pub struct Convert(Arc<dyn TransformExecutor<u8> + Send + Sync>);

impl Convert {
    pub fn new(from: &Option<Icc>, to: &Option<Icc>) -> Option<Convert> {
        if from == to {
            return None;
        }
        let get = |p: &Option<Icc>| match p {
            Some(d) => ColorProfile::new_from_slice(d).ok(),
            None => Some(ColorProfile::new_srgb()),
        };
        let options = TransformOptions { rendering_intent: RenderingIntent::RelativeColorimetric, ..Default::default() };
        get(from)?.create_transform_8bit(Layout::Rgba, &get(to)?, Layout::Rgba, options).ok().map(Convert)
    }
    pub fn row(&self, px: &mut [u32]) {
        let mut a = Vec::with_capacity(px.len() * 4);
        for p in px.iter() {
            a.extend_from_slice(&[(*p >> 16) as u8, (*p >> 8) as u8, *p as u8, (*p >> 24) as u8]);
        }
        let mut b = vec![0u8; a.len()];
        if self.0.transform(&a, &mut b).is_ok() {
            for (p, c) in px.iter_mut().zip(b.chunks_exact(4)) {
                *p = (*p & 0xff00_0000) | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
            }
        }
    }
    pub fn pixels(&self, px: &mut [u32], w: usize) {
        crate::par::rows(px, w, |_, row| self.row(row));
    }
    pub fn one(&self, c: u32) -> u32 {
        let mut p = [c];
        self.row(&mut p);
        p[0]
    }
}
