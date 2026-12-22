//! Line icons on a 24 by 24 grid, in the manner of Windows' Fluent icons. A leading `*` means filled.

use crate::raster::{rasterize, Canvas, Mask, Paint, Path, Rect};
use std::collections::HashMap;

pub const ICONS: [(&str, &str); 48] = [
    ("select", "M4 7 V4 H7 M11 4 H13 M17 4 H20 V7 M20 11 V13 M20 17 V20 H17 M13 20 H11 M7 20 H4 V17 M4 13 V11"),
    ("select-ellipse", "M12 4 C13 4 14 4.2 15 4.5 M18 6.7 C19.2 8 19.8 9.500 20 11 M19.500 15 C19 16.500 18 17.800 16.700 18.700 M13 20 C11.500 20.100 10 19.800 8.700 19.300 M5.800 17.100 C4.800 15.800 4.200 14.500 4 13 M4.400 9.300 C5 7.600 6 6.300 7.500 5.300"),
    ("lasso", "M7.500 15.500 C1 13 3 4.500 12 4.500 C21 4.500 22 13 15 15.500 C12 16.500 9.500 16 8 15 C6.500 14 6 16.500 7.800 17 C10 17.600 10 20 7.500 20.500"),
    ("wand", "M5 19 L14 10 M17 4 V7 M15.500 5.500 H18.500 M19.500 10.500 V12.500 M18.500 11.500 H20.500 M10 4 V6 M9 5 H11"),
    ("move", "M12 3 V21 M3 12 H21 M9.500 5.500 L12 3 L14.500 5.500 M9.500 18.500 L12 21 L14.500 18.500 M5.500 9.500 L3 12 L5.500 14.500 M18.500 9.500 L21 12 L18.500 14.500"),
    ("zoom", "M16.500 10.500 C16.500 13.800 13.800 16.500 10.500 16.500 C7.200 16.500 4.500 13.800 4.500 10.500 C4.500 7.200 7.200 4.500 10.500 4.500 C13.800 4.500 16.500 7.200 16.500 10.500 Z M15 15 L20 20"),
    ("pan", "M8 13 V6.500 C8 5 10.300 5 10.300 6.500 V11 M10.300 11 V5 C10.300 3.500 12.700 3.500 12.700 5 V11 M12.700 11 V5.800 C12.700 4.300 15 4.300 15 5.800 V12 M15 12 V8 C15 6.500 17.300 6.500 17.300 8 V14.500 C17.300 18 15.500 20 12.500 20 C9.500 20 8.500 18.800 7 16.500 L4.800 13 C4 11.500 5.800 10.500 6.800 11.700 L8 13.200"),
    ("brush", "M19.500 4.500 C15 7 11 11 9.500 13.500 L11 15 C13.500 13.500 17.500 9 19.500 4.500 Z M8.500 14.500 C6 14.500 6 17 5.500 18 C5.200 18.700 4.500 19 4 19.200 C7 20.500 10.500 19.500 10 16 Z"),
    ("pencil", "M5 19 L6 15 L16 5 C17.500 3.500 20.500 6.500 19 8 L9 18 Z M14.500 6.500 L17.500 9.500"),
    ("eraser", "M9 19 L4.500 14.500 C4 14 4 13 4.500 12.500 L12.500 4.500 C13 4 14 4 14.500 4.500 L19.500 9.500 C20 10 20 11 19.500 11.500 L12 19 Z M8.500 8.500 L15.500 15.500 M9 19 H20"),
    ("fill", "M11 4 L19 12 L11.500 19.500 C11 20 10 20 9.500 19.500 L4.500 14.500 C4 14 4 13 4.500 12.500 Z M4.500 13 H18 M20.500 15 C22 17.500 22 19 20.500 19 C19 19 19 17.500 20.500 15 Z"),
    ("gradient", "M4 5 H20 V19 H4 Z M8 5 V19 M11 5 V19 M13.500 5 V19 M15.500 5 V19 M17 5 V19 M18.500 5 V19"),
    ("clone", "M9 11 C6 9 7 4 12 4 C17 4 18 9 15 11 C14.500 12 14.500 13 15 14 H19 V17 H5 V14 H9 C9.500 13 9.500 12 9 11 Z M5 20 H19"),
    ("picker", "M13 7 L17 11 M14.500 8.500 L6 17 L5 19 L7 18 L15.500 9.500 M14 6 L15 7 L17 5 C18.500 3.500 20.500 5.500 19 7 L17 9 L18 10"),
    ("text", "M5 7 V5 H19 V7 M12 5 V19 M9.500 19 H14.500"),
    ("line", "M5 19 L19 5"),
    ("rectangle", "M4 6 H20 V18 H4 Z"),
    ("star", "M12 3.500 L14.500 9.200 L20.700 9.800 L16 13.900 L17.400 20 L12 16.800 L6.600 20 L8 13.900 L3.300 9.800 L9.500 9.200 Z"),
    ("ellipse", "M20 12 C20 15.300 16.500 18 12 18 C7.500 18 4 15.300 4 12 C4 8.700 7.500 6 12 6 C16.500 6 20 8.700 20 12 Z"),
    ("triangle", "M12 5 L20 19 H4 Z"),
    ("undo", "M8 5 L4 9 L8 13 M4 9 H14 C21 9 21 19 14 19 H9"),
    ("redo", "M16 5 L20 9 L16 13 M20 9 H10 C3 9 3 19 10 19 H15"),
    ("settings", "M4 8 H12 M18 8 H20 M4 16 H6 M12 16 H20 M18 8 C18 12 12 12 12 8 C12 4 18 4 18 8 Z M12 16 C12 20 6 20 6 16 C6 12 12 12 12 16 Z"),
    ("add", "M12 5 V19 M5 12 H19"),
    ("delete", "M5 7 H19 M10 7 V5 H14 V7 M6.500 7 L7.500 20 H16.500 L17.500 7 M10.500 10.500 V16.500 M13.500 10.500 V16.500"),
    ("duplicate", "M8 8 H20 V20 H8 Z M16 8 V4 H4 V16 H8"),
    ("merge", "M5 4 H19 V8 H5 Z M12 10 V15 M9.500 13 L12 15.500 L14.500 13 M5 18 H19 V21 H5 Z"),
    ("up", "M12 19 V5 M6 11 L12 5 L18 11"),
    ("down", "M12 5 V19 M6 13 L12 19 L18 13"),
    ("eye", "M3 12 C7 5 17 5 21 12 C17 19 7 19 3 12 Z M15 12 C15 13.700 13.700 15 12 15 C10.300 15 9 13.700 9 12 C9 10.300 10.300 9 12 9 C13.700 9 15 10.300 15 12 Z"),
    ("eye-off", "M3 12 C7 5 17 5 21 12 C17 19 7 19 3 12 Z M5 19 L19 5"),
    ("close", "M7 7 L17 17 M17 7 L7 17"),
    ("chevron", "M8 10 L12 14 L16 10"),
    ("chevron-right", "M10 8 L14 12 L10 16"),
    ("swap", "M7 5 L4 8 L7 11 M4 8 H13 C16 8 17 9 17 12 V20 M14 17 L17 20 L20 17"),
    ("folder", "M4 6 H9.500 L11.500 8 H20 V18 H4 Z"),
    ("picture", "M4 5 H20 V19 H4 Z M4 16 L9 11 L14 16 M12.500 14.500 L15 12 L20 17 M16.500 8.500 L16.600 8.600"),
    ("check", "M5 12.500 L10 17.500 L19 7"),
    ("minus", "M5 12 H19"),
    ("fit", "M4 9 V4 H9 M15 4 H20 V9 M20 15 V20 H15 M9 20 H4 V15"),
    ("save", "M5 5 H16 L19 8 V19 H5 Z M8 5 V9 H14 V5 M8 19 V13 H16 V19"),
    ("open", "M4 18 V6 H9.500 L11.500 8 H18 V10.500 M4 18 L7 10.500 H21 L18 18 Z"),
    ("new", "M6 4 H14 L18 8 V20 H6 Z M14 4 V8 H18 M12 11 V17 M9 14 H15"),
    ("shape-fill", "*M5 5 H19 V19 H5 Z"),
    ("shape-line", "M5 5 H19 V19 H5 Z"),
    ("plugin", "M10 6 C8.500 3 13.500 3 12 6 H17 V11 C20 9.500 20 14.500 17 13 V18 H5 V13 C8 14.500 8 9.500 5 11 V6 Z"),
    ("layers", "M12 4 L21 9 L12 14 L3 9 Z M3 13 L12 18 L21 13"),
    ("history", "M5 5 V9 H9 M5.200 9 C8 3 19 3.500 19.500 12 C20 20 8.500 22 5 15 M12.500 8 V12.500 L15.500 14.500"),
];

pub struct Icons {
    cache: HashMap<String, Mask>,
}

impl Icons {
    pub fn new() -> Icons {
        Icons { cache: HashMap::new() }
    }
    pub fn draw(&mut self, to: &mut Canvas, name: &str, x: i32, y: i32, size: i32, color: u32) {
        // In pixels, so that icons stay sharp at any scale.
        let at = to.pixels(Rect::new(x, y, 0, 0));
        let size = (size as f32 * to.scale).round() as i32;
        let key = format!("{}{}", name, size);
        if !self.cache.contains_key(&key) {
            let mut text = "";
            for (n, t) in ICONS.iter() {
                if *n == name {
                    text = *t;
                }
            }
            let s = size as f32 / 24.0;
            let path = if text.starts_with('*') {
                Path::from_svg(&text[1..]).transform(s, 0.0, 0.0)
            } else {
                Path::from_svg(text).transform(s, 0.0, 0.0).stroke((1.5 * s).max(1.25), false)
            };
            self.cache.insert(key.clone(), rasterize(&path, &Rect::new(-2, -2, size + 4, size + 4)));
        }
        if let Some(m) = self.cache.get(&key) {
            let r = m.rect;
            let moved = Mask { rect: Rect::new(r.x + at.x, r.y + at.y, r.w, r.h), cover: m.cover.clone() };
            to.fill_mask(&moved, &Paint::Solid(color));
        }
    }
}
