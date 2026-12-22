//! The application: its state, its commands and its main loop.

use crate::doc::{Doc, Layer};
use crate::effects::{Input, Kind, EFFECTS, GROUPS};
use crate::font::Font;
use crate::image::Image;
use crate::color::{Convert, Icc};
use crate::formats;
use crate::lang::{fill, tr};
use crate::live::{Grip, Live};
use crate::brush::{Brush, Ink, Stroke, MAX_SIZE, PLAIN, PRESETS};
use crate::paint;
use crate::panels::is_shape;
use crate::plugins::Plugins;
use crate::raster::{Canvas, Path, Rect};
use crate::shapes::Shape;
use crate::hdr::Tone;
use crate::theme::Look;
use crate::ui::{typed, Key, Ui};
use crate::window::{self, Event, Window};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Select, SelectEllipse, Lasso, Wand, Move, Zoom, Pan, Brush, Pencil, Eraser, Fill, Gradient, Clone, Picker, Text, Line, Rectangle, Ellipse,
    Triangle, Shape,
}

pub const TOOLS: [(Tool, &str, &str); 20] = [
    (Tool::Select, "select", "Rectangle select (S)"),
    (Tool::SelectEllipse, "select-ellipse", "Ellipse select (S)"),
    (Tool::Lasso, "lasso", "Lasso select (S)"),
    (Tool::Wand, "wand", "Magic wand (W)"),
    (Tool::Move, "move", "Move pixels (M)"),
    (Tool::Pan, "pan", "Pan (H)"),
    (Tool::Zoom, "zoom", "Zoom (Z)"),
    (Tool::Picker, "picker", "Color picker (K)"),
    (Tool::Brush, "brush", "Paintbrush (B)"),
    (Tool::Pencil, "pencil", "Pencil (P)"),
    (Tool::Eraser, "eraser", "Eraser (E)"),
    (Tool::Clone, "clone", "Clone stamp (L): Ctrl+click sets the source"),
    (Tool::Fill, "fill", "Paint bucket (F)"),
    (Tool::Gradient, "gradient", "Gradient (G)"),
    (Tool::Text, "text", "Text (T)"),
    (Tool::Line, "line", "Line (O)"),
    (Tool::Rectangle, "rectangle", "Rectangle (O)"),
    (Tool::Ellipse, "ellipse", "Ellipse (O)"),
    (Tool::Triangle, "triangle", "Triangle (O)"),
    (Tool::Shape, "star", "More shapes (O)"),
];

#[derive(Clone, PartialEq)]
pub enum Cmd {
    None, New, Open, Save, SaveAs, Close, Quit, Undo, Redo, Cut, Copy, Paste, PasteNew, Erase, FillSelection, SelectAll, Deselect,
    InvertSelection, ZoomIn, ZoomOut, Fit, Actual, Crop, Resize, CanvasSize, RotateLeft, RotateRight, FlipAcross, FlipDown, Flatten, AddLayer,
    CopyLayer, DeleteLayer, Merge, LayerUp, LayerDown, Rename, About, Reload, PluginFolder, Panel, Tone, Assign(usize), Convert(usize),
    ProfileFile(bool), Language(usize), Effect(usize),
    Plugin(usize), Blend(usize), Tip(usize), Preset(usize), Size(u32), Palette(usize), Font(usize), Param(usize, usize),
}

pub struct Item {
    pub name: String,
    pub short: &'static str,
    pub cmd: Cmd,
    pub enabled: bool,
    pub items: Vec<Item>,
}

fn item(name: &str, short: &'static str, cmd: Cmd) -> Item {
    Item { name: String::from(name), short, cmd, enabled: true, items: Vec::new() }
}
fn gap() -> Item {
    item("", "", Cmd::None)
}

pub struct Menu {
    pub items: Vec<Item>,
    pub x: i32,
    pub y: i32,
    pub open: Option<usize>,
    /// Which menu of the bar this is.
    pub bar: Option<usize>,
    pub scroll: i32,
    pub sub_scroll: i32,
}

pub struct Preview {
    pub name: String,
    pub built_in: bool,
    pub at: usize,
    pub values: Vec<f32>,
    pub before: Rc<Vec<u32>>,
    pub stale: bool,
    pub error: String,
}

pub struct Files {
    pub saving: bool,
    pub dir: String,
    pub list: Vec<(String, bool)>,
    pub scroll: i32,
    pub name: String,
    pub error: String,
    /// The existing file that the next click on Save replaces.
    pub replace: String,
}

pub struct Size {
    pub w: i32,
    pub h: i32,
    pub locked: bool,
    pub smooth: bool,
    pub ratio: f32,
}

pub enum Overlay {
    None,
    Effect(Preview),
    New(Size, usize),
    Resize(Size),
    CanvasSize(Size),
    Files(Files),
    About,
    Message(String, String),
    /// Asks about unsaved work before a picture closes. True if the program is to end after it.
    Unsaved(bool),
    Rename(String),
    /// How to write the file at this path.
    Options(String, formats::Options, String),
    /// An HDR picture's mapping, and what it was before.
    Tone(Tone, Tone),
}

pub enum Drag {
    None,
    Pan(i32, i32, f32, f32),
    Stroke(Stroke),
    Select { from: (f32, f32), points: Vec<(f32, f32)>, old: Option<Vec<u8>>, add: bool, remove: bool, moved: bool },
    Move { base: Rc<Vec<u32>>, float: Image, at: Rect, from: (f32, f32), mask: Option<Rc<Vec<u8>>>, last: (i32, i32) },
    Gradient { before: Rc<Vec<u32>>, from: (f32, f32), swap: bool },
    /// A shape that is being drawn, and then changed by one of its handles.
    Shape { from: (f32, f32) },
    Live { grip: Grip, from: (f32, f32), points: Vec<(f32, f32)>, angle: f32 },
    Pick(bool),
}

pub struct TextEdit {
    pub before: Rc<Vec<u32>>,
    pub at: (f32, f32),
    pub text: String,
    pub last: Rect,
}

pub struct App {
    pub ui: Ui,
    pub win: Option<Window>,
    pub looks: Look,
    pub plugins: Plugins,
    pub docs: Vec<Doc>,
    pub at: usize,
    pub tool: Tool,
    pub primary: u32,
    pub secondary: u32,
    pub brush: Brush,
    /// The pencil's size, which is apart from the brush's.
    pub pencil: f32,
    pub shape: Shape,
    /// Whether the panel with the options of brushes and shapes shows, and which page of it.
    pub dock: bool,
    pub page: usize,
    /// Whether the panel showed when the window was last drawn.
    pub docked: bool,
    /// The stroke that the panel shows, and what it was drawn for.
    pub sample: Option<((Brush, Option<usize>, i32, bool), Vec<u32>)>,
    pub tolerance: f32,
    pub joined: bool,
    pub gradient: usize,
    pub tip: Option<usize>,
    pub text_size: f32,
    pub fonts: Vec<(String, String)>,
    pub font: usize,
    pub loaded_font: Option<Font>,
    pub palette: usize,
    pub source: Option<(f32, f32)>,
    pub menu: Option<Menu>,
    pub overlay: Overlay,
    pub drag: Drag,
    pub text: Option<TextEdit>,
    /// The shape that was drawn last, while it can still be changed.
    pub live: Option<Live>,
    /// How hard a pen presses, if it's a pen that draws, and whether its other end does.
    pub force: Option<(f32, bool)>,
    /// What stands in for pressure when a mouse draws: 1 when it's slow, less when it's fast.
    pub pace: f32,
    /// How files are saved, and the ones that this was asked about.
    pub options: formats::Options,
    pub asked: Vec<String>,
    /// A colour profile that is picked next is converted to, and not only assigned.
    pub convert: bool,
    /// Whether the dialog for files is there to pick a profile.
    pub icc: bool,
    /// The conversions between the picture's colours and the screen's sRGB.
    pub colors: Option<(Option<Icc>, Option<Convert>, Option<Convert>)>,
    pub view: Rect,
    pub clip: Option<Image>,
    pub files_dir: String,
    pub ring: Rect,
    pub ants: i32,
    pub space: bool,
    pub wheel_image: Option<(i32, u32, Canvas)>,
    pub note: String,
    pub quit: bool,
    /// The system's theme may have changed.
    pub look: bool,
    /// The system's dialog for files opens once the window shows no menu any more: to save, or to open.
    pub ask: Option<bool>,
    pub count: i32,
}

fn languages() -> Vec<Item> {
    let mut v = vec![item(if crate::lang::chosen() == 0 { "\u{2022} Same as the system" } else { "Same as the system" }, "", Cmd::Language(0)), gap()];
    for (k, l) in crate::lang::LANGUAGES.iter().enumerate() {
        let on = crate::lang::chosen() == k + 1;
        v.push(item(&format!("{}{}", if on { "\u{2022} " } else { "" }, l.1), "", Cmd::Language(k + 1)));
    }
    v
}

/// The box from one corner to the other, on whole pixels. `middle` means that the first is the middle.
pub fn box_of(a: (f32, f32), b: (f32, f32), square: bool, middle: bool) -> (f32, f32, f32, f32) {
    let mut b = b;
    if square {
        let l = (b.0 - a.0).abs().max((b.1 - a.1).abs());
        b = (a.0 + if b.0 < a.0 { -l } else { l }, a.1 + if b.1 < a.1 { -l } else { l });
    }
    let a = if middle { (a.0 * 2.0 - b.0, a.1 * 2.0 - b.1) } else { a };
    let (x, y) = (a.0.min(b.0).round(), a.1.min(b.1).round());
    (x, y, (a.0.max(b.0).round() - x).max(1.0), (a.1.max(b.1).round() - y).max(1.0))
}

fn font_files() -> Vec<(String, String)> {
    let mut all = vec![(String::from("Interface font"), String::new())];
    let mut dirs = vec![(format!("{}/fonts", crate::theme::config_dir()), 0), (crate::system::windows_fonts(), 0), (String::from("/usr/share/fonts"), 0)];
    while let Some((d, depth)) = dirs.pop() {
        if let Ok(list) = std::fs::read_dir(d.as_str()) {
            for e in list {
                if let Ok(e) = e {
                    let name = String::from(e.file_name().to_string_lossy());
                    let path = format!("{}/{}", d, name);
                    if name.to_ascii_lowercase().ends_with(&[".ttf", ".ttc"][name.to_ascii_lowercase().ends_with(".ttc") as usize]) {
                        all.push((String::from(&name[..name.len() - 4]), path));
                    } else if depth < 4 && e.path().is_dir() {
                        dirs.push((path, depth + 1));
                    }
                }
            }
        }
    }
    all[1..].sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// The brush, the pencil's size, the shape and whether their panel shows, as the last run left them.
fn saved_tools() -> (Brush, f32, Shape, bool, f32) {
    let mut all = (PLAIN, 1.0, Shape::new(), true, formats::OPTIONS.quality);
    let text = std::fs::read_to_string(format!("{}/tools", crate::theme::config_dir())).unwrap_or_default();
    crate::lang::choose(0);
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == "language" && !v.is_empty() {
                crate::lang::choose(crate::lang::find(v).map_or(0, |n| n + 1));
            }
            let v: Vec<f32> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            match k {
                "brush" => all.0 = Brush::from_numbers(&v).unwrap_or(all.0),
                "pencil" if v.len() == 1 && v[0] >= 1.0 && v[0] <= 64.0 => all.1 = v[0].round(),
                "shape" => all.2 = Shape::from_numbers(&v).unwrap_or(all.2),
                "panel" => all.3 = v != [0.0],
                "quality" if v.len() == 1 && v[0] >= 1.0 && v[0] <= 100.0 => all.4 = v[0],
                _ => {}
            }
        }
    }
    all
}

impl App {
    fn save_tools(&self) {
        let list = |v: &[f32]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        let text = format!("brush={}\npencil={}\nshape={}\npanel={}\nlanguage={}\nquality={}\n", list(&self.brush.numbers()), self.pencil, list(&self.shape.numbers()), self.dock as u8, crate::lang::code(crate::lang::chosen()), self.options.quality);
        let _ = std::fs::create_dir_all(crate::theme::config_dir());
        let _ = std::fs::write(format!("{}/tools", crate::theme::config_dir()), text);
    }

    pub fn new(looks: Look, w: i32, h: i32, scale: f32) -> App {
        let (brush, pencil, shape, dock, quality) = saved_tools();
        let ui = Ui::new(w, h, scale, looks.theme());
        if !ui.fonts.can(crate::lang::current()) {
            crate::lang::give_up();
        }
        App {
            ui,
            win: None,
            looks,
            plugins: Plugins::load(),
            docs: vec![Doc::blank("Untitled 1", 800, 600, 0xffffffff)],
            at: 0,
            tool: Tool::Brush,
            primary: 0xff000000,
            secondary: 0xffffffff,
            brush,
            pencil,
            shape,
            dock,
            page: 0,
            docked: false,
            sample: None,
            tolerance: 32.0,
            joined: true,
            gradient: 0,
            tip: None,
            text_size: 48.0,
            fonts: font_files(),
            font: 0,
            loaded_font: None,
            palette: 0,
            source: None,
            menu: None,
            overlay: Overlay::None,
            drag: Drag::None,
            text: None,
            live: None,
            force: None,
            pace: 1.0,
            options: formats::Options { quality, ..formats::OPTIONS },
            asked: Vec::new(),
            convert: false,
            icc: false,
            colors: None,
            view: Rect::new(0, 0, w, h),
            clip: None,
            files_dir: crate::system::pictures(),
            ring: Rect::empty(),
            ants: 0,
            space: false,
            wheel_image: None,
            note: String::new(),
            quit: false,
            look: false,
            ask: None,
            count: 1,
        }
    }

    /// Puts what was copied on the system's clipboard too, where there is one that we reach.
    fn share_clip(&self) {
        if let Some(i) = &self.clip {
            crate::system::copy(i);
        }
    }
    /// Takes the system's picture, if another program copied one since.
    fn take_clip(&mut self) {
        if let Some(i) = crate::system::paste() {
            self.clip = Some(i);
        }
    }

    pub fn doc(&mut self) -> &mut Doc {
        &mut self.docs[self.at]
    }

    pub fn open(&mut self, path: &str) -> Result<(), String> {
        let path = crate::system::clean(path);
        let path = path.as_str();
        let file = String::from(path.rsplit('/').next().unwrap_or(path));
        let d = std::fs::read(path).map_err(|e| fill("{} can't be opened: {}.", &[&file, &e.to_string()]))?;
        if matches!(crate::plugins::extension(path).as_str(), "icc" | "icm") {
            let p = crate::color::profile(&d).ok_or(String::from("This isn't a color profile for RGB pictures."))?;
            let convert = std::mem::replace(&mut self.convert, false);
            if convert { self.doc().convert_profile(p) } else { self.doc().assign_profile(p) }
            return Ok(());
        }
        let mut doc = crate::formats::open(&d, &file)?;
        doc.path = String::from(path);
        // The empty picture that the program starts with makes way.
        if self.docs.len() == 1 && self.docs[0].undo.is_empty() && self.docs[0].path.is_empty() && !self.docs[0].modified {
            self.docs.clear();
        }
        self.docs.push(doc);
        self.at = self.docs.len() - 1;
        self.note = fill("Opened {}", &[&file]);
        Ok(())
    }

    /// Whether the kind of file leaves something to choose for this picture.
    fn has_options(&self, ext: &str) -> bool {
        let d = &self.docs[self.at];
        formats::has_quality(ext) || ext == "dds" || (formats::animates(ext) && d.layers.len() > 1) || (matches!(ext, "png" | "apng" | "jxl") && d.hdr.is_some())
    }

    /// Saves the picture, or first asks how, where there is a choice that wasn't made yet.
    pub fn save(&mut self, path: &str) -> Result<(), String> {
        let path = crate::system::clean(path);
        let ext = crate::plugins::extension(&path);
        if !formats::saves(&ext) {
            return Err(fill("Paint-Craft can't save {} files. End the name with .png, .jpg, .psd or .ora, for example.", &[&if ext.is_empty() { String::from("these") } else { format!(".{}", ext) }]));
        }
        if self.has_options(&ext) && !self.asked.contains(&path) {
            let mut o = self.options;
            o.range = self.docs[self.at].hdr.is_some();
            o.frames = formats::animates(&ext) && self.docs[self.at].layers.len() > 1 && self.docs[self.at].layers.iter().all(|l| l.name.starts_with("Frame "));
            self.overlay = Overlay::Options(path, o, String::new());
            return Ok(());
        }
        let o = self.options;
        self.write(&path, &o)
    }

    pub fn write(&mut self, path: &str, o: &formats::Options) -> Result<(), String> {
        let doc = &mut self.docs[self.at];
        doc.refresh();
        let ext = crate::plugins::extension(path);
        let d = formats::save(doc, &ext, o)?;
        // A write that fails halfway must not cost the user the old file.
        let part = format!("{}.part", path);
        let failed = |e: std::io::Error| fill("The picture can't be saved: {}.", &[&e.to_string()]);
        std::fs::write(part.as_str(), &d).map_err(failed)?;
        std::fs::rename(part.as_str(), path).map_err(failed)?;
        doc.path = String::from(path);
        doc.name = String::from(path.rsplit('/').next().unwrap_or(path));
        doc.modified = false;
        let flat = !formats::layered(&ext) && !(o.frames && formats::animates(&ext)) && doc.layers.len() > 1;
        self.note = fill("Saved {}", &[&doc.name]);
        if flat {
            self.note += tr(" as one flat picture. To keep the layers, save as .ora or .psd too.");
        }
        Ok(())
    }

    // Menus.

    pub fn bar_menu(&self, k: usize) -> Vec<Item> {
        let d = &self.docs[self.at];
        let selected = d.selection.is_some();
        let on = |mut i: Item, e: bool| {
            i.enabled = e;
            i
        };
        match k {
            0 => vec![
                item("New\u{2026}", "Ctrl+N", Cmd::New), item("Open\u{2026}", "Ctrl+O", Cmd::Open), gap(), item("Save", "Ctrl+S", Cmd::Save),
                item("Save as\u{2026}", "Ctrl+Shift+S", Cmd::SaveAs), gap(), item("Close picture", "Ctrl+W", Cmd::Close), gap(),
                item("About Paint-Craft", "", Cmd::About), item("Exit", "Ctrl+Q", Cmd::Quit),
            ],
            1 => vec![
                on(item("Undo", "Ctrl+Z", Cmd::Undo), !d.undo.is_empty()), on(item("Redo", "Ctrl+Y", Cmd::Redo), !d.redo.is_empty()), gap(),
                item("Cut", "Ctrl+X", Cmd::Cut), item("Copy", "Ctrl+C", Cmd::Copy), on(item("Paste as new layer", "Ctrl+V", Cmd::Paste), self.clip.is_some() || crate::system::has_picture()),
                on(item("Paste as new picture", "Ctrl+Alt+V", Cmd::PasteNew), self.clip.is_some() || crate::system::has_picture()), gap(), item("Erase selection", "Del", Cmd::Erase),
                item("Fill selection", "Backspace", Cmd::FillSelection), gap(), item("Select all", "Ctrl+A", Cmd::SelectAll),
                on(item("Deselect", "Ctrl+D", Cmd::Deselect), selected), on(item("Invert selection", "Ctrl+I", Cmd::InvertSelection), selected),
            ],
            2 => vec![
                item("Zoom in", "Ctrl++", Cmd::ZoomIn), item("Zoom out", "Ctrl+-", Cmd::ZoomOut), item("Fit to window", "Ctrl+B", Cmd::Fit),
                item("Actual size", "Ctrl+0", Cmd::Actual), gap(),
                item(if self.dock { "Hide brush and shape options" } else { "Show brush and shape options" }, "F5", Cmd::Panel),
                gap(), Item { items: languages(), ..item("Language", "", Cmd::None) },
            ],
            3 => vec![
                on(item("Crop to selection", "Ctrl+Shift+X", Cmd::Crop), selected), item("Resize\u{2026}", "Ctrl+R", Cmd::Resize),
                item("Canvas size\u{2026}", "Ctrl+Shift+R", Cmd::CanvasSize), gap(), item("Rotate right", "Ctrl+H", Cmd::RotateRight),
                item("Rotate left", "Ctrl+G", Cmd::RotateLeft), item("Flip horizontal", "", Cmd::FlipAcross), item("Flip vertical", "", Cmd::FlipDown),
                gap(), item("Flatten", "Ctrl+Shift+F", Cmd::Flatten), gap(), Item { items: self.profiles(), ..item("Color profile", "", Cmd::None) },
                on(item("HDR tone mapping\u{2026}", "", Cmd::Tone), d.hdr.is_some()),
            ],
            4 => vec![
                item("Add layer", "Ctrl+Shift+N", Cmd::AddLayer), item("Duplicate layer", "Ctrl+Shift+D", Cmd::CopyLayer),
                on(item("Delete layer", "Ctrl+Shift+Del", Cmd::DeleteLayer), d.layers.len() > 1), on(item("Merge layer down", "Ctrl+M", Cmd::Merge), d.active > 0),
                gap(), on(item("Move layer up", "", Cmd::LayerUp), d.active + 1 < d.layers.len()), on(item("Move layer down", "", Cmd::LayerDown), d.active > 0),
                gap(), item("Rename layer\u{2026}", "F4", Cmd::Rename),
            ],
            5 | 6 => {
                let mut v = Vec::new();
                if k == 5 {
                    for (n, e) in EFFECTS.iter().enumerate() {
                        if e.group.is_empty() {
                            v.push(item(e.name, if e.name == "Invert Colors" { "Ctrl+Shift+I" } else { "" }, Cmd::Effect(n)));
                        }
                    }
                    v.push(gap());
                }
                // A plus marks the groups of adjustments.
                for g in GROUPS.iter().filter(|g| !g.is_empty() && g.starts_with('+') == (k == 5)) {
                    let mut all: Vec<_> = EFFECTS.iter().enumerate().filter(|e| e.1.group == *g).collect();
                    all.sort_by(|a, b| tr(a.1.name).to_lowercase().cmp(&tr(b.1.name).to_lowercase()));
                    let items = all.into_iter().map(|(n, e)| item(e.name, "", Cmd::Effect(n))).collect();
                    v.push(Item { items, ..item(g.trim_start_matches('+'), "", Cmd::None) });
                }
                v
            }
            _ => {
                let mut v: Vec<Item> = Vec::new();
                for (k, p) in self.plugins.effects.iter().enumerate() {
                    let new = match v.last() {
                        Some(l) => l.name != p.group,
                        None => true,
                    };
                    if new {
                        v.push(item(&p.group, "", Cmd::None));
                    }
                    if let Some(l) = v.last_mut() {
                        l.items.push(item(&p.name, "", Cmd::Plugin(k)));
                    }
                }
                if v.is_empty() {
                    v.push(on(item("No plugin effects yet", "", Cmd::None), false));
                }
                v.push(gap());
                v.push(item("Reload plugins", "", Cmd::Reload));
                v.push(item("About plugins\u{2026}", "", Cmd::PluginFolder));
                v
            }
        }
    }

    fn profiles(&self) -> Vec<Item> {
        let now = fill("Now: {}", &[&crate::color::title(&self.docs[self.at].profile)]);
        let mut v = vec![Item { enabled: false, ..item(&now, "", Cmd::None) }, gap()];
        for (convert, text, file) in [(false, "Assign {}", "Assign from a file\u{2026}"), (true, "Convert to {}", "Convert to a file's\u{2026}")] {
            for (k, n) in crate::color::PROFILES.iter().enumerate() {
                v.push(item(&fill(text, &[n]), "", if convert { Cmd::Convert(k) } else { Cmd::Assign(k) }));
            }
            v.push(item(file, "", Cmd::ProfileFile(convert)));
            if !convert {
                v.push(gap());
            }
        }
        v
    }

    /// The colour in the picture's profile that looks like this one on the screen.
    pub fn ink(&mut self, c: u32) -> u32 {
        match &self.matched().2 {
            Some(m) => m.one(c),
            None => c,
        }
    }
    /// The picture's profile, and the conversions to the screen and back.
    pub fn matched(&mut self) -> &(Option<Icc>, Option<Convert>, Option<Convert>) {
        let p = &self.docs[self.at].profile;
        if self.colors.as_ref().map_or(true, |c| c.0 != *p) {
            self.colors = Some((p.clone(), Convert::new(p, &None), Convert::new(&None, p)));
        }
        self.colors.as_ref().unwrap()
    }

    pub fn popup(&mut self, items: Vec<Item>, x: i32, y: i32, bar: Option<usize>) {
        self.menu = Some(Menu { items, x, y, open: None, bar, scroll: 0, sub_scroll: 0 });
        self.ui.again = true;
    }

    // Commands.

    /// What to call the file that a picture is saved in.
    fn new_name(&self) -> String {
        let doc = &self.docs[self.at];
        let stem = doc.name.rsplit_once('.').map_or(doc.name.as_str(), |n| n.0);
        if doc.path.is_empty() {
            format!("{}.{}", doc.name, if doc.layers.len() > 1 { "ora" } else { "png" })
        } else if formats::saves(&crate::plugins::extension(&doc.path)) {
            doc.name.clone()
        } else {
            // A kind that we only read, such as paint.net's own.
            format!("{}.{}", stem, if doc.layers.len() > 1 { "psd" } else { "png" })
        }
    }

    fn files(&mut self, saving: bool) {
        let doc = &self.docs[self.at];
        let name = if saving { self.new_name() } else { String::new() };
        self.convert = false;
        self.icc = false;
        // It starts in the picture's own folder.
        let dir = match doc.path.rsplit_once('/') {
            Some((d, _)) if crate::system::absolute(&doc.path) => String::from(d),
            _ => self.files_dir.clone(),
        };
        if crate::system::HAS_FILE_DIALOG {
            self.files_dir = dir;
            self.ask = Some(saving);
            return;
        }
        let mut f = Files { saving, dir, list: Vec::new(), scroll: 0, name, error: String::new(), replace: String::new() };
        f.read();
        self.ui.focus_on("file", &f.name);
        self.overlay = Overlay::Files(f);
    }

    fn ask_file(&mut self, saving: bool) {
        let name = self.new_name();
        for path in crate::system::choose_files(saving, &self.files_dir, if saving { &name } else if self.icc { "*.icc" } else { "" }) {
            let done = if saving { self.save(&path) } else { self.open(&path) };
            if let Err(e) = done {
                self.overlay = Overlay::Message(String::from(if saving { "Not saved" } else { "Not opened" }), e);
            } else if let Some((d, _)) = crate::system::clean(&path).rsplit_once('/') {
                self.files_dir = String::from(d);
            }
        }
    }

    /// What is copied, in sRGB, so that it looks the same wherever it's pasted.
    fn copied(&mut self) -> Image {
        let mut i = self.doc().copy();
        if let Some(c) = &self.matched().1 {
            c.pixels(&mut i.px, i.w as usize);
        }
        i
    }

    fn edit_check(&mut self) -> bool {
        let d = &self.docs[self.at];
        if !d.layers[d.active].visible {
            self.note = String::from("The active layer is hidden. Show it to edit it.");
            return false;
        }
        true
    }

    fn start_effect(&mut self, name: String, built_in: bool, at: usize, values: Vec<f32>) {
        if !self.edit_check() {
            return;
        }
        let d = self.doc();
        let before = d.layers[d.active].px.clone();
        let mut p = Preview { name, built_in, at, values, before, stale: true, error: String::new() };
        if p.values.is_empty() {
            self.preview(&mut p);
            if p.error.is_empty() {
                self.accept(&p);
            } else {
                self.overlay = Overlay::Message(p.name.clone(), p.error.clone());
            }
        } else {
            self.overlay = Overlay::Effect(p);
        }
    }

    /// Runs an effect over the pixels from before, and shows the result in the layer.
    pub fn preview(&mut self, p: &mut Preview) {
        p.stale = false;
        let (primary, secondary) = (self.ink(self.primary), self.ink(self.secondary));
        let d = &self.docs[self.at];
        let area = d.selected_bounds();
        let i = Input { px: &p.before[..], w: d.w, h: d.h, area, primary, secondary };
        let out = if p.built_in { Ok(crate::effects::run(EFFECTS[p.at].name, &p.values, &i)) } else { self.plugins.run(p.at, &p.values, &i) };
        let mut out = match out {
            Ok(o) => o,
            Err(e) => {
                p.error = e;
                return;
            }
        };
        p.error = String::new();
        let d = &mut self.docs[self.at];
        if let Some(s) = &d.selection {
            for k in 0..out.len() {
                let m = s.mask[k] as u32;
                if m < 255 {
                    out[k] = crate::raster::mix(p.before[k], out[k], m);
                }
            }
        }
        let active = d.active;
        d.layers[active].px = Rc::new(out);
        d.touch(area);
    }
    pub fn accept(&mut self, p: &Preview) {
        let d = self.doc();
        let area = d.selected_bounds();
        d.save_pixels(&p.name, &p.before, area);
        self.overlay = Overlay::None;
    }
    pub fn cancel(&mut self, p: &Preview) {
        let d = self.doc();
        let active = d.active;
        d.layers[active].px = p.before.clone();
        d.touch_all();
        self.overlay = Overlay::None;
    }

    fn zoom_about(&mut self, x: i32, y: i32, factor: f32) {
        let v = self.view;
        let scale = self.ui.c.scale;
        let d = self.doc();
        let z = (d.zoom * scale * factor).max(0.02).min(64.0);
        // Lands on whole sizes, so that pixels stay even.
        let z = if z > 1.0 && (z - z.round()).abs() < 0.08 { z.round() } else if (z - 1.0).abs() < 0.08 { 1.0 } else { z };
        let z = z / scale;
        let (cx, cy) = ((v.x + v.w / 2) as f32, (v.y + v.h / 2) as f32);
        let k = z / d.zoom;
        d.pan.0 = x as f32 - cx - (x as f32 - cx - d.pan.0) * k;
        d.pan.1 = y as f32 - cy - (y as f32 - cy - d.pan.1) * k;
        d.zoom = z;
        self.hold_view();
    }
    /// Keeps some of the picture in sight.
    pub fn hold_view(&mut self) {
        let v = self.view;
        let d = self.doc();
        let (mx, my) = ((d.w as f32 * d.zoom + v.w as f32) / 2.0 - 60.0, (d.h as f32 * d.zoom + v.h as f32) / 2.0 - 60.0);
        d.pan.0 = d.pan.0.max(-mx).min(mx);
        d.pan.1 = d.pan.1.max(-my).min(my);
    }
    pub fn fit(&mut self) {
        let v = self.view;
        // At most one pixel of the screen to each of the picture.
        let whole = 1.0 / self.ui.c.scale;
        let d = self.doc();
        let z = ((v.w - 48) as f32 / d.w as f32).min((v.h - 48) as f32 / d.h as f32);
        d.zoom = z.min(whole).max(0.02);
        d.pan = (0.0, 0.0);
        d.fitted = true;
    }
    pub fn origin(&self) -> (f32, f32) {
        let (v, d) = (self.view, &self.docs[self.at]);
        let x = (v.x + v.w / 2) as f32 + d.pan.0 - d.w as f32 * d.zoom / 2.0;
        let y = (v.y + v.h / 2) as f32 + d.pan.1 - d.h as f32 * d.zoom / 2.0;
        // On whole pixels, so that the picture's edges are sharp.
        let s = self.ui.c.scale;
        ((x * s).round() / s, (y * s).round() / s)
    }
    pub fn to_doc(&self, x: i32, y: i32) -> (f32, f32) {
        let o = self.origin();
        let z = self.docs[self.at].zoom;
        let (fx, fy) = if (x, y) == (self.ui.x, self.ui.y) { self.ui.fine } else { (x as f32 + 0.5, y as f32 + 0.5) };
        ((fx - o.0) / z, (fy - o.1) / z)
    }
    pub fn to_screen(&self, r: Rect) -> Rect {
        let o = self.origin();
        let z = self.docs[self.at].zoom;
        let x = (o.0 + r.x as f32 * z).floor() as i32 - 2;
        let y = (o.1 + r.y as f32 * z).floor() as i32 - 2;
        Rect::new(x, y, (r.w as f32 * z).ceil() as i32 + 5, (r.h as f32 * z).ceil() as i32 + 5).intersect(&self.view)
    }

    fn close(&mut self) {
        self.docs.remove(self.at);
        if self.docs.is_empty() {
            self.count += 1;
            self.docs.push(Doc::blank(&format!("Untitled {}", self.count), 800, 600, 0xffffffff));
        }
        self.at = self.at.min(self.docs.len() - 1);
    }
    /// Carries on after the user chose what to do with unsaved work.
    pub fn discard(&mut self, ending: bool) {
        self.docs[self.at].modified = false;
        self.overlay = Overlay::None;
        self.run_command(if ending { Cmd::Quit } else { Cmd::Close });
    }

    pub fn run_command(&mut self, c: Cmd) {
        let looks = matches!(c, Cmd::Size(_) | Cmd::ZoomIn | Cmd::ZoomOut | Cmd::Fit | Cmd::Actual | Cmd::Panel | Cmd::Font(_) | Cmd::Language(_));
        if !looks {
            self.finish_text();
        }
        self.note = String::new();
        match c {
            Cmd::None => {}
            Cmd::New => self.overlay = Overlay::New(Size { w: 1280, h: 720, locked: false, smooth: true, ratio: 1.0 }, 0),
            Cmd::Open => self.files(false),
            Cmd::Save => {
                let path = self.docs[self.at].path.clone();
                let ext = crate::plugins::extension(&path);
                // Not over the user's only copy with layers or frames without a word.
                let layered = self.docs[self.at].layers.len() > 1 && !formats::layered(&ext) && !(formats::animates(&ext) && self.asked.contains(&path));
                if path.is_empty() || layered || !formats::saves(&ext) {
                    self.files(true);
                } else if let Err(e) = self.save(&path) {
                    self.overlay = Overlay::Message(String::from("Not saved"), e);
                }
            }
            Cmd::SaveAs => self.files(true),
            Cmd::Close => {
                if self.docs[self.at].modified {
                    self.overlay = Overlay::Unsaved(false);
                } else {
                    self.close();
                }
            }
            Cmd::Quit => match self.docs.iter().position(|d| d.modified) {
                Some(k) => {
                    self.at = k;
                    self.overlay = Overlay::Unsaved(true);
                }
                None => self.quit = true,
            },
            Cmd::Undo => self.doc().step_back(),
            Cmd::Redo => self.doc().step_forward(),
            Cmd::Copy => {
                self.clip = Some(self.copied());
                self.share_clip();
                self.note = String::from("Copied");
            }
            Cmd::Cut => {
                if self.edit_check() {
                    self.clip = Some(self.copied());
                    self.share_clip();
                    self.doc().fill_selection("Cut", 0);
                }
            }
            Cmd::Erase => {
                if self.edit_check() {
                    self.doc().fill_selection("Erase selection", 0);
                }
            }
            Cmd::FillSelection => {
                let c = self.ink(self.primary);
                if self.edit_check() {
                    self.doc().fill_selection("Fill selection", c);
                }
            }
            Cmd::Paste => {
                self.take_clip();
                if let Some(i) = self.clip.take() {
                    let d = self.doc();
                    let r = d.selected_bounds();
                    let (x0, y0) = (r.x + (r.w - i.w) / 2, r.y + (r.h - i.h) / 2);
                    let mut px = vec![0u32; d.w as usize * d.h as usize];
                    for y in 0..i.h {
                        for x in 0..i.w {
                            if x + x0 >= 0 && y + y0 >= 0 && x + x0 < d.w && y + y0 < d.h {
                                px[((y + y0) * d.w + x + x0) as usize] = i.px[(y * i.w + x) as usize];
                            }
                        }
                    }
                    let w = self.docs[self.at].w as usize;
                    if let Some(c) = &self.matched().2 {
                        c.pixels(&mut px, w);
                    }
                    self.doc().add_layer("Pasted layer", Some(px));
                    self.clip = Some(i);
                    self.tool = Tool::Move;
                }
            }
            Cmd::PasteNew => {
                self.take_clip();
                if let Some(i) = &self.clip {
                    let mut l = Layer::new("Background", 0, 0);
                    l.px = Rc::new(i.px.clone());
                    self.count += 1;
                    let mut d = Doc::new(&format!("Untitled {}", self.count), i.w, i.h, vec![l]);
                    d.modified = true;
                    self.docs.push(d);
                    self.at = self.docs.len() - 1;
                }
            }
            Cmd::SelectAll => {
                let d = self.doc();
                d.save_state("Select all");
                d.select(Some(vec![255; d.w as usize * d.h as usize]));
            }
            Cmd::Deselect => {
                let d = self.doc();
                if d.selection.is_some() {
                    d.save_state("Deselect");
                    d.select(None);
                }
            }
            Cmd::InvertSelection => {
                let d = self.doc();
                d.save_state("Invert selection");
                let m = match &d.selection {
                    Some(s) => s.mask.iter().map(|v| 255 - *v).collect(),
                    None => vec![0; d.w as usize * d.h as usize],
                };
                d.select(Some(m));
            }
            Cmd::ZoomIn | Cmd::ZoomOut => {
                let v = self.view;
                self.zoom_about(v.x + v.w / 2, v.y + v.h / 2, if c == Cmd::ZoomIn { 1.25 } else { 0.8 });
            }
            Cmd::Fit => self.fit(),
            Cmd::Actual => {
                let whole = 1.0 / self.ui.c.scale;
                let d = self.doc();
                d.zoom = whole;
                d.pan = (0.0, 0.0);
            }
            Cmd::Crop => self.doc().crop(),
            Cmd::Resize | Cmd::CanvasSize => {
                let d = self.doc();
                let s = Size { w: d.w, h: d.h, locked: c == Cmd::Resize, smooth: true, ratio: d.w as f32 / d.h as f32 };
                self.overlay = if c == Cmd::Resize { Overlay::Resize(s) } else { Overlay::CanvasSize(s) };
            }
            Cmd::RotateLeft => self.doc().rotate(false),
            Cmd::RotateRight => self.doc().rotate(true),
            Cmd::FlipAcross => self.doc().flip(true),
            Cmd::FlipDown => self.doc().flip(false),
            Cmd::Flatten => self.doc().flatten(),
            Cmd::AddLayer => {
                let d = self.doc();
                let name = format!("Layer {}", d.layers.len() + 1);
                d.add_layer(&name, None);
            }
            Cmd::CopyLayer => self.doc().duplicate_layer(),
            Cmd::DeleteLayer => self.doc().delete_layer(),
            Cmd::Merge => self.doc().merge_down(),
            Cmd::LayerUp => self.doc().move_layer(true),
            Cmd::LayerDown => self.doc().move_layer(false),
            Cmd::Rename => {
                let d = self.doc();
                let n = d.layers[d.active].name.clone();
                self.ui.focus_on("rename", &n);
                self.overlay = Overlay::Rename(n);
            }
            Cmd::About => self.overlay = Overlay::About,
            Cmd::Panel => self.dock = !self.dock,
            Cmd::Reload => {
                self.plugins = Plugins::load();
                self.tip = None;
                self.palette = 0;
                let p = &self.plugins;
                self.note = format!("{} effects, {} brushes, {} palettes, {} files with errors", p.effects.len(), p.tips.len(), p.palettes.len(), p.errors.len());
            }
            Cmd::PluginFolder => {
                let p = &self.plugins;
                let mut s = format!(
                    "Put plugin files in {} and choose Reload plugins.\n\nLoaded: {} effects, {} brushes and {} palettes.\n.NET host for paint.net effects: {}.",
                    crate::plugins::folder(), p.effects.len(), p.tips.len(), p.palettes.len(), if p.host { "running" } else { "not running" }
                );
                for e in p.errors.iter().take(6) {
                    s.push_str("\n\n");
                    s.push_str(e);
                }
                self.overlay = Overlay::Message(String::from("Plugins"), s);
            }
            Cmd::Effect(k) => {
                let v = EFFECTS[k].params.iter().map(|p| p.3).collect();
                self.start_effect(String::from(EFFECTS[k].name), true, k, v);
            }
            Cmd::Plugin(k) => {
                let v = self.plugins.effects[k].params.iter().map(|p| p.value).collect();
                let name = self.plugins.effects[k].name.clone();
                self.start_effect(name, false, k, v);
            }
            Cmd::Blend(b) => {
                let d = self.doc();
                d.save_state("Blend mode");
                let a = d.active;
                d.layers[a].blend = b;
                d.touch_all();
            }
            Cmd::Tip(t) => {
                self.tip = Some(t);
                let size = self.plugins.tips[t].w.max(self.plugins.tips[t].h).min(200) as f32;
                self.brush = Brush { size, ..PLAIN };
            }
            Cmd::Preset(k) => {
                self.tip = None;
                self.brush = PRESETS[k].1;
            }
            Cmd::Size(n) => {
                if let Some(s) = self.size() {
                    *s = n as f32;
                }
            }
            Cmd::Tone => {
                if let Some(s) = &self.docs[self.at].hdr {
                    let t = s.tone;
                    self.doc().save_state("HDR tone mapping");
                    self.overlay = Overlay::Tone(t, t);
                }
            }
            Cmd::Assign(k) => self.doc().assign_profile(crate::color::built_in(k)),
            Cmd::Convert(k) => self.doc().convert_profile(crate::color::built_in(k)),
            Cmd::ProfileFile(convert) => {
                self.files(false);
                self.convert = convert;
                self.icc = true;
            }
            Cmd::Language(k) => {
                crate::lang::choose(k);
                self.ui.fonts.need(crate::lang::current());
                if !self.ui.fonts.can(crate::lang::current()) {
                    crate::lang::give_up();
                    self.note = String::from("No font for this language is installed, so the interface stays in English.");
                }
                self.save_tools();
            }
            Cmd::Palette(p) => self.palette = p,
            Cmd::Font(k) => {
                self.font = k;
                self.loaded_font = None;
                if k > 0 {
                    self.loaded_font = match std::fs::read(self.fonts[k].1.as_str()) {
                        Ok(d) => Font::parse(d),
                        Err(_) => None,
                    };
                    if self.loaded_font.is_none() {
                        self.font = 0;
                        self.note = String::from("That font can't be read.");
                    }
                }
            }
            Cmd::Param(k, v) => {
                if let Overlay::Effect(p) = &mut self.overlay {
                    p.values[k] = v as f32;
                    p.stale = true;
                }
            }
        }
        self.ui.again = true;
    }

    pub fn retheme(&mut self) {
        self.ui.t = self.looks.theme();
        self.wheel_image = None;
        let mut icon = Canvas::new(64, 64, 0);
        crate::logo::draw(&mut icon, 0.0, 0.0, 64.0, self.ui.t.accent, self.ui.t.dark);
        let dark = self.ui.t.dark;
        if let Some(w) = &mut self.win {
            let _ = w.look(&icon, dark);
        }
    }

    // Tools.

    fn stroke(&mut self, x: f32, y: f32, right: bool) {
        let color = self.ink(if right { self.secondary } else { self.primary });
        let pencil = self.tool == Tool::Pencil;
        let ink = match self.tool {
            Tool::Eraser => Ink::Erase,
            _ if self.force.map_or(false, |f| f.1) => Ink::Erase,
            Tool::Clone => match self.source {
                Some(s) => Ink::Clone((s.0 - x) as i32, (s.1 - y) as i32),
                None => {
                    self.note = String::from("Hold Ctrl and click to set where to clone from.");
                    return;
                }
            },
            _ => Ink::Color(color),
        };
        let tip = match self.tip {
            Some(k) if k < self.plugins.tips.len() => Some(self.plugins.tips[k].clone()),
            _ => None,
        };
        let d = &mut self.docs[self.at];
        let pressed = self.force.is_some() || self.brush.speed;
        self.pace = 1.0;
        let mut s = if pencil { Stroke::pencil(d, self.pencil, ink, x, y) } else if pressed { Stroke::pen(d, self.brush, ink, tip, x, y) } else { Stroke::new(d, self.brush, ink, tip, x, y) };
        match self.force {
            Some((f, _)) => s.press(d, x, y, f),
            None => s.to(d, x, y),
        }
        self.drag = Drag::Stroke(s);
    }

    fn press(&mut self, button: i32, x: i32, y: i32) {
        let p = self.to_doc(x, y);
        let right = button == 3;
        if button == 2 || self.space || self.tool == Tool::Pan {
            let d = self.doc();
            let pan = d.pan;
            self.drag = Drag::Pan(x, y, pan.0, pan.1);
            return;
        }
        let paints = !matches!(self.tool, Tool::Select | Tool::SelectEllipse | Tool::Lasso | Tool::Wand | Tool::Zoom | Tool::Picker);
        if self.live.is_some() {
            if self.press_live(x, y) {
                return;
            }
            self.finish_text();
        }
        if self.text.is_some() {
            self.finish_text();
            if self.tool == Tool::Text {
                return;
            }
        }
        self.note = String::new();
        if paints && !self.edit_check() {
            return;
        }
        let (shift, control) = (self.ui.shift, self.ui.control);
        let (tolerance, joined) = ((self.tolerance * 2.55) as u32, self.joined);
        let (px, py) = (p.0.floor() as i32, p.1.floor() as i32);
        match self.tool {
            Tool::Brush | Tool::Pencil | Tool::Eraser => self.stroke(p.0, p.1, right),
            Tool::Clone => {
                if control {
                    self.source = Some(p);
                    self.note = String::from("Clone source set");
                } else {
                    self.stroke(p.0, p.1, right);
                }
            }
            Tool::Zoom => self.zoom_about(x, y, if right || control { 0.667 } else { 1.5 }),
            Tool::Picker => {
                self.pick(px, py, right);
                self.drag = Drag::Pick(right);
            }
            Tool::Fill => {
                let color = self.ink(if right { self.secondary } else { self.primary });
                let d = self.doc();
                let before = d.layers[d.active].px.clone();
                let mask = paint::similar(&before, d.w, d.h, px, py, tolerance, joined);
                let area = crate::doc::bounds_of(&mask, d.w, d.h);
                paint::lay_mask(d, &before, &mask, area, color);
                d.save_pixels("Paint bucket", &before, area);
            }
            Tool::Wand => {
                let d = self.doc();
                let new = paint::similar(&d.layers[d.active].px, d.w, d.h, px, py, tolerance, joined);
                let old = d.selection.clone();
                let new = paint::combine(old.as_ref().map(|s| &*s.mask), new, shift, control);
                d.save_state("Magic wand");
                d.select(Some(new));
            }
            Tool::Select | Tool::SelectEllipse | Tool::Lasso => {
                let d = self.doc();
                let old = d.selection.as_ref().map(|s| s.mask.to_vec());
                d.save_state("Select");
                self.drag = Drag::Select { from: p, points: vec![p], old, add: shift, remove: control, moved: false };
            }
            Tool::Move => {
                let d = self.doc();
                let float = d.copy();
                let at = d.selected_bounds();
                d.save_state("Move pixels");
                let mask = d.selection.as_ref().map(|s| s.mask.clone());
                let w = d.w;
                let mut base = d.layers[d.active].px.to_vec();
                for y in at.y..at.bottom() {
                    for x in at.x..at.right() {
                        let i = (y * w + x) as usize;
                        let m = match &mask {
                            Some(m) => m[i] as u32,
                            None => 255,
                        };
                        let a = crate::raster::alpha(base[i]);
                        base[i] = crate::raster::with_alpha(base[i], crate::raster::div255(a * (255 - m)));
                    }
                }
                self.drag = Drag::Move { base: Rc::new(base), float, at, from: p, mask, last: (0, 0) };
            }
            Tool::Gradient => {
                let d = self.doc();
                let before = d.layers[d.active].px.clone();
                self.drag = Drag::Gradient { before, from: p, swap: right };
            }
            Tool::Text => {
                let d = self.doc();
                let before = d.layers[d.active].px.clone();
                self.text = Some(TextEdit { before, at: p, text: String::new(), last: Rect::empty() });
                self.draw_text();
            }
            _ => {
                self.begin_live(p, right);
                self.drag = Drag::Shape { from: p };
            }
        }
    }

    fn pick(&mut self, x: i32, y: i32, right: bool) {
        let d = self.doc();
        if x >= 0 && y >= 0 && x < d.w && y < d.h {
            let mut c = d.composite[(y * d.w + x) as usize];
            if let Some(m) = &self.matched().1 {
                c = m.one(c);
            }
            if right {
                self.secondary = c;
            } else {
                self.primary = c;
            }
        }
    }

    /// The size that `[` and `]` change with this tool, if any.
    pub fn size(&mut self) -> Option<&mut f32> {
        match self.tool {
            Tool::Brush | Tool::Eraser | Tool::Clone => Some(&mut self.brush.size),
            Tool::Pencil => Some(&mut self.pencil),
            Tool::Text => Some(&mut self.text_size),
            t if is_shape(t) => Some(&mut self.shape.width),
            _ => None,
        }
    }
    pub fn max_size(&self) -> f32 {
        match self.tool {
            Tool::Pencil => 64.0,
            Tool::Text | Tool::Line | Tool::Rectangle | Tool::Ellipse | Tool::Triangle | Tool::Shape => 500.0,
            _ => MAX_SIZE,
        }
    }

    /// Which of `shapes::KINDS` the tool draws.
    pub fn kind(&self) -> usize {
        match self.tool {
            Tool::Ellipse => 1,
            Tool::Triangle => 2,
            Tool::Shape => self.shape.kind,
            _ => 0,
        }
    }

    /// A selection's outline from one corner to the other.
    pub fn outline(&self, a: (f32, f32), b: (f32, f32), square: bool) -> Path {
        let mut p = Path::new();
        let (x, y, w, h) = box_of(a, b, square, false);
        if self.tool == Tool::SelectEllipse {
            p.ellipse(x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
        } else {
            p.rect(x, y, w, h);
        }
        p
    }

    fn drag_to(&mut self, x: i32, y: i32) {
        let p = self.to_doc(x, y);
        let shift = self.ui.shift;
        let mut drag = std::mem::replace(&mut self.drag, Drag::None);
        match &mut drag {
            Drag::Pan(fx, fy, px, py) => {
                let (nx, ny) = (*px + (x - *fx) as f32, *py + (y - *fy) as f32);
                self.doc().pan = (nx, ny);
                self.hold_view();
            }
            Drag::Stroke(s) => {
                // A fast mouse makes a thin line, as a fast pen would.
                let far = (p.0 - s.goal.0).hypot(p.1 - s.goal.1) * self.docs[self.at].zoom;
                self.pace += ((1.15 - far / 45.0).max(0.12).min(1.0) - self.pace) * 0.35;
                let d = &mut self.docs[self.at];
                match self.force {
                    Some((f, _)) => s.press(d, p.0, p.1, f),
                    None if self.brush.speed => s.press(d, p.0, p.1, self.pace),
                    None => s.to(d, p.0, p.1),
                }
            }
            Drag::Pick(right) => {
                let r = *right;
                self.pick(p.0.floor() as i32, p.1.floor() as i32, r);
            }
            Drag::Select { from, points, old, add, remove, moved } => {
                *moved = true;
                let path = if self.tool == Tool::Lasso {
                    points.push(p);
                    Path { contours: vec![points.clone()] }
                } else {
                    self.outline(*from, p, shift && !*add)
                };
                let d = &mut self.docs[self.at];
                let new = paint::path_mask(&path, d.w, d.h);
                let new = paint::combine(old.as_ref(), new, *add, *remove);
                d.select(Some(new));
            }
            Drag::Move { base, float, at, from, mask, last } => {
                let (dx, dy) = ((p.0 - from.0).round() as i32, (p.1 - from.1).round() as i32);
                let d = &mut self.docs[self.at];
                let was = Rect::new(at.x + last.0, at.y + last.1, at.w, at.h);
                paint::restore(d, base, was.union(at));
                let now = Rect::new(at.x + dx, at.y + dy, at.w, at.h);
                let r = now.intersect(&d.bounds());
                let w = d.w;
                let px = d.layers[d.active].edit();
                for y in r.y..r.bottom() {
                    for x in r.x..r.right() {
                        let i = (y * w + x) as usize;
                        px[i] = crate::raster::over(px[i], float.px[((y - now.y) * float.w + x - now.x) as usize], 255);
                    }
                }
                d.touch(r);
                if let Some(m) = mask {
                    let mut moved = vec![0u8; m.len()];
                    for y in r.y..r.bottom() {
                        for x in r.x..r.right() {
                            moved[(y * w + x) as usize] = m[((y - dy) * w + x - dx) as usize];
                        }
                    }
                    d.select(Some(moved));
                }
                *last = (dx, dy);
            }
            Drag::Gradient { before, from, swap } => {
                let (mut a, mut b) = (self.ink(self.primary), self.ink(self.secondary));
                if *swap {
                    std::mem::swap(&mut a, &mut b);
                }
                let kind = self.gradient;
                paint::gradient(&mut self.docs[self.at], before, kind, *from, p, a, b);
            }
            Drag::Shape { from } => self.span_live(*from, p, shift, self.ui.control),
            Drag::Live { grip, from, points, angle } => self.drag_live(p, *grip, *from, points, *angle),
            Drag::None => {}
        }
        self.drag = drag;
    }

    fn drop_drag(&mut self) {
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        let tool = self.tool;
        let d = &mut self.docs[self.at];
        match drag {
            Drag::Stroke(mut s) => {
                s.end(d);
                let name = match tool {
                    Tool::Eraser => "Eraser",
                    Tool::Pencil => "Pencil",
                    Tool::Clone => "Clone stamp",
                    _ => "Paintbrush",
                };
                d.save_pixels(name, &s.before, s.area);
            }
            Drag::Select { moved, .. } => {
                if !moved {
                    // A click with no drag deselects.
                    if d.selection.is_none() {
                        d.undo.pop();
                    }
                    d.select(None);
                }
            }
            Drag::Move { last, .. } => {
                if last == (0, 0) {
                    d.undo.pop();
                }
            }
            Drag::Gradient { before, .. } => {
                if !Rc::ptr_eq(&before, &d.layers[d.active].px) {
                    let r = d.selected_bounds();
                    d.save_pixels("Gradient", &before, r);
                }
            }
            Drag::Shape { .. } => {
                // A click with no drag draws nothing.
                if self.live.as_ref().map_or(false, |l| l.points.len() < 2) {
                    self.live = None;
                }
            }
            _ => {}
        }
    }

    pub fn draw_text(&mut self) {
        let mut e = match self.text.take() {
            Some(e) => e,
            None => return,
        };
        let size = self.text_size;
        let color = self.ink(self.primary);
        let font = match &self.loaded_font {
            Some(f) => f,
            None => &self.ui.fonts.regular,
        };
        let mut path = Path::new();
        let line = font.line_height(size);
        let mut y = e.at.1;
        let mut end = 0.0;
        for l in e.text.split('\n') {
            path.contours.extend(font.text_path(l, size, e.at.0, y).contours);
            end = font.width(l, size);
            y += line;
        }
        let d = &mut self.docs[self.at];
        paint::restore(d, &e.before, e.last);
        // The caret is drawn too, and `finish_text` leaves it out.
        let ink = paint::lay_path(d, &path, color);
        let mut caret = Path::new();
        caret.rect(e.at.0 + end + 1.0, y - line - font.ascent(size) * 0.8, (size / 24.0).max(1.0), size);
        e.last = ink.union(&paint::lay_path(d, &caret, 0xff808080));
        self.text = Some(e);
    }

    /// Ends what is still being typed or shaped.
    pub fn finish_text(&mut self) {
        self.finish_live();
        if let Some(e) = &self.text {
            let empty = e.text.is_empty();
            let (before, last, at, text) = (e.before.clone(), e.last, e.at, e.text.clone());
            self.text = None;
            let size = self.text_size;
            let color = self.ink(self.primary);
            let font = match &self.loaded_font {
                Some(f) => f,
                None => &self.ui.fonts.regular,
            };
            let d = &mut self.docs[self.at];
            paint::restore(d, &before, last);
            if !empty {
                let mut path = Path::new();
                for (k, l) in text.split('\n').enumerate() {
                    path.contours.extend(font.text_path(l, size, at.0, at.1 + font.line_height(size) * k as f32).contours);
                }
                let r = paint::lay_path(d, &path, color);
                d.save_pixels("Text", &before, r);
            }
        }
    }

    // Input.

    fn key(&mut self, k: Key) {
        let low = if k.sym >= 0x41 && k.sym <= 0x5a { k.sym + 32 } else { k.sym };
        if k.sym == window::ESCAPE && self.menu.is_some() {
            self.menu = None;
            return;
        }
        if !matches!(self.overlay, Overlay::None) || !self.ui.focus.is_empty() || self.menu.is_some() {
            self.ui.keys.push(k);
            return;
        }
        if self.text.is_some() && !k.control {
            let mut done = false;
            if let Some(e) = &mut self.text {
                match k.sym {
                    window::ENTER => e.text.push('\n'),
                    window::BACKSPACE => {
                        e.text.pop();
                    }
                    window::ESCAPE => done = true,
                    _ => {
                        if let Some(c) = typed(&k) {
                            e.text.push(c);
                        }
                    }
                }
            }
            if done { self.finish_text() } else { self.draw_text() }
            return;
        }
        if !matches!(self.drag, Drag::None) {
            return;
        }
        if self.live.is_some() && !k.control {
            let by = if k.shift { 10.0 } else { 1.0 };
            match k.sym {
                window::ENTER | window::ESCAPE => return self.finish_live(),
                window::DELETE | window::BACKSPACE => return self.remove_live(),
                0xff51 => return self.nudge_live(-by, 0.0),
                0xff52 => return self.nudge_live(0.0, -by),
                0xff53 => return self.nudge_live(by, 0.0),
                0xff54 => return self.nudge_live(0.0, by),
                _ => {}
            }
        }
        let ch = char::from_u32(low).unwrap_or(' ');
        if k.control {
            let c = match (ch, k.shift) {
                ('n', false) => Cmd::New,
                ('n', true) => Cmd::AddLayer,
                ('o', _) => Cmd::Open,
                ('s', false) => Cmd::Save,
                ('s', true) => Cmd::SaveAs,
                ('w', _) => Cmd::Close,
                ('q', _) => Cmd::Quit,
                ('z', false) => Cmd::Undo,
                ('z', true) | ('y', _) => Cmd::Redo,
                ('x', false) => Cmd::Cut,
                ('x', true) => Cmd::Crop,
                ('c', _) => Cmd::Copy,
                ('v', _) => if k.alt { Cmd::PasteNew } else { Cmd::Paste },
                ('a', _) => Cmd::SelectAll,
                ('d', false) => Cmd::Deselect,
                ('d', true) => Cmd::CopyLayer,
                ('i', false) => Cmd::InvertSelection,
                ('i', true) => Cmd::Effect(EFFECTS.iter().position(|e| e.name == "Invert Colors").unwrap_or(0)),
                ('r', false) => Cmd::Resize,
                ('r', true) => Cmd::CanvasSize,
                ('f', true) => Cmd::Flatten,
                ('h', _) => Cmd::RotateRight,
                ('g', _) => Cmd::RotateLeft,
                ('m', _) => Cmd::Merge,
                ('b', _) => Cmd::Fit,
                ('0', _) => Cmd::Actual,
                ('=', _) | ('+', _) => Cmd::ZoomIn,
                ('-', _) | ('_', _) => Cmd::ZoomOut,
                _ => if k.sym == window::DELETE && k.shift { Cmd::DeleteLayer } else { Cmd::None },
            };
            self.run_command(c);
            return;
        }
        match k.sym {
            window::DELETE => return self.run_command(Cmd::Erase),
            window::BACKSPACE => return self.run_command(Cmd::FillSelection),
            window::ESCAPE => return self.run_command(Cmd::Deselect),
            0xffc1 => return self.run_command(Cmd::Rename),
            0xffc2 => return self.run_command(Cmd::Panel),
            _ => {}
        }
        // Repeated presses go round the tools that share a letter.
        let group: &[Tool] = match ch {
            's' => &[Tool::Select, Tool::SelectEllipse, Tool::Lasso],
            'w' => &[Tool::Wand],
            'm' => &[Tool::Move],
            'h' => &[Tool::Pan],
            'z' => &[Tool::Zoom],
            'b' => &[Tool::Brush],
            'p' => &[Tool::Pencil],
            'e' => &[Tool::Eraser],
            'f' => &[Tool::Fill],
            'g' => &[Tool::Gradient],
            'l' => &[Tool::Clone],
            'k' => &[Tool::Picker],
            't' => &[Tool::Text],
            'o' => &[Tool::Line, Tool::Rectangle, Tool::Ellipse, Tool::Triangle, Tool::Shape],
            _ => &[],
        };
        if !group.is_empty() {
            self.finish_text();
            let next = match group.iter().position(|t| *t == self.tool) {
                Some(i) => (i + 1) % group.len(),
                None => 0,
            };
            self.tool = group[next];
        }
        match ch {
            'x' => std::mem::swap(&mut self.primary, &mut self.secondary),
            '[' | ']' => {
                let max = self.max_size();
                if let Some(s) = self.size() {
                    let by = (*s / 10.0).max(1.0);
                    *s = (*s + if ch == ']' { by } else { -by }).max(1.0).min(max).round();
                }
            }
            ' ' => self.space = true,
            _ => {}
        }
    }

    /// Whether the mouse acts on the picture now, and not on a menu or a dialog.
    fn on_canvas(&self, x: i32, y: i32) -> bool {
        self.menu.is_none() && matches!(self.overlay, Overlay::None) && self.view.contains(x, y) && self.ui.held.is_empty()
    }

    /// Takes one event. Returns whether the whole window has to be drawn again.
    pub fn event(&mut self, e: Event) -> bool {
        match e {
            Event::Move(x, y, shift, control) => {
                let (x, y) = self.ui.point(x, y);
                self.ui.shift = shift;
                self.ui.control = control;
                if !matches!(self.drag, Drag::None) {
                    self.drag_to(x, y);
                    return matches!(self.drag, Drag::Pick(_) | Drag::Live { grip: Grip::Turn, .. });
                }
                !self.on_canvas(x, y) || self.ui.down
            }
            #[cfg(windows)]
            Event::Pen(force, eraser) => {
                self.force = if force < 0.0 { None } else { Some((force, eraser)) };
                false
            }
            Event::Leave => {
                if matches!(self.drag, Drag::None) && !self.ui.down {
                    self.ui.x = -1;
                    self.ui.y = -1;
                }
                true
            }
            Event::Press(b, x, y, shift, control) => {
                let (x, y) = self.ui.point(x, y);
                self.ui.shift = shift;
                self.ui.control = control;
                let canvas = self.on_canvas(x, y);
                if b >= 4 && b <= 7 {
                    let up = b == 4 || b == 6;
                    if canvas && control && b <= 5 {
                        self.zoom_about(x, y, if up { 1.25 } else { 0.8 });
                    } else if canvas {
                        let by = if up { 60.0 } else { -60.0 };
                        let d = self.doc();
                        if b >= 6 || shift { d.pan.0 += by } else { d.pan.1 += by }
                        self.hold_view();
                    } else {
                        self.ui.wheel = if up { 1 } else { -1 };
                    }
                    self.frame();
                } else if canvas && matches!(self.drag, Drag::None) {
                    // A field that is being edited ends first.
                    if !self.ui.focus.is_empty() {
                        self.ui.pressed = true;
                        self.frame();
                    }
                    self.press(b, x, y);
                } else if !canvas && b == 1 {
                    self.ui.down = true;
                    self.ui.pressed = true;
                    self.ui.from = (x, y);
                    self.frame();
                } else if !canvas && b == 3 {
                    self.ui.right_pressed = true;
                    self.frame();
                }
                true
            }
            Event::Release(b, x, y) => {
                self.ui.point(x, y);
                if !matches!(self.drag, Drag::None) {
                    if b <= 3 {
                        self.drop_drag();
                    }
                } else if b == 1 {
                    self.ui.down = false;
                    self.ui.released = true;
                    self.frame();
                }
                true
            }
            Event::Key(sym, shift, control, alt) => {
                self.ui.shift = shift;
                self.ui.control = control;
                self.key(Key { sym, shift, control, alt });
                self.frame();
                true
            }
            Event::KeyUp(sym) => {
                if sym == 0x20 {
                    self.space = false;
                }
                false
            }
            Event::Resize(w, h) => {
                if w != self.ui.c.w || h != self.ui.c.h {
                    self.ui.c = Canvas::scaled(w, h, self.ui.c.scale, self.ui.t.base);
                }
                true
            }
            #[cfg(windows)]
            Event::Scale(scale) => {
                // The picture keeps its size in pixels.
                let k = self.ui.c.scale / scale;
                for d in self.docs.iter_mut() {
                    d.zoom *= k;
                    d.pan = (d.pan.0 * k, d.pan.1 * k);
                }
                self.ui.c = Canvas::scaled(self.ui.c.w, self.ui.c.h, scale, self.ui.t.base);
                true
            }
            #[cfg(windows)]
            Event::Look => {
                self.look = true;
                false
            }
            #[cfg(windows)]
            Event::Dropped => {
                for path in crate::win32::dropped() {
                    if let Err(e) = self.open(&path) {
                        self.overlay = Overlay::Message(String::from("Not opened"), e);
                    }
                }
                true
            }
            #[cfg(not(windows))]
            Event::Expose => true,
            Event::Close => {
                if matches!(self.overlay, Overlay::None) {
                    self.run_command(Cmd::Quit);
                }
                true
            }
        }
    }

    /// Draws everything. A control that changes what an earlier one shows asks for another round.
    pub fn frame(&mut self) {
        for _ in 0..3 {
            self.ui.again = false;
            self.sync_live();
            crate::view::draw(self);
            self.ui.end();
            // The panels may have changed how the shape looks.
            self.ui.again |= self.sync_live();
            if !self.ui.again {
                break;
            }
        }
    }

    pub fn run(&mut self) -> Result<(), String> {
        let mut title = String::new();
        let mut again = true;
        let mut last_ants = Instant::now();
        let mut last_look = Instant::now();
        self.retheme();
        self.frame();
        while !self.quit {
            let now = {
                let d = &self.docs[self.at];
                format!("{}{} - Paint-Craft", if d.modified { "\u{2022} " } else { "" }, d.name)
            };
            if let Some(w) = &mut self.win {
                if now != title {
                    w.title(&now)?;
                    title = now;
                }
            }
            let ants = self.docs[self.at].selection.is_some();
            let wait = if again { 0 } else if ants { 120 } else { 2000 };
            let events = match &mut self.win {
                Some(w) => w.events(Some(Duration::from_millis(wait)))?,
                None => return Ok(()),
            };
            let mut full = again;
            again = false;
            let n = events.len();
            for (i, e) in events.iter().enumerate() {
                // Of a run of moves only the last matters, unless it's a stroke or a lasso.
                if let Event::Move(..) = e {
                    let every = matches!(self.drag, Drag::Stroke(_)) || (self.tool == Tool::Lasso && matches!(self.drag, Drag::Select { .. }));
                    if !every && i + 1 < n && matches!(events[i + 1], Event::Move(..)) {
                        continue;
                    }
                }
                full |= self.event(*e);
            }
            // Follows Windows when its theme changes.
            if self.look || last_look.elapsed().as_millis() > 1900 {
                self.look = false;
                last_look = Instant::now();
                if self.looks.read() {
                    self.retheme();
                    full = true;
                }
                // The host for .NET plugins starts beside the app, and may be ready later.
                if !self.plugins.host && matches!(self.overlay, Overlay::None) && self.menu.is_none() && crate::plugins::host_waits() {
                    self.run_command(Cmd::Reload);
                    full = true;
                }
            }
            let mut area = Rect::empty();
            if full {
                self.frame();
                area = self.ui.c.bounds();
            } else if n > 0 {
                area = crate::view::quick(self);
            }
            if ants && last_ants.elapsed().as_millis() > 110 {
                last_ants = Instant::now();
                self.ants += 1;
                if !full && self.menu.is_none() && matches!(self.overlay, Overlay::None) {
                    let b = self.docs[self.at].selected_bounds();
                    let r = if self.live.is_some() { self.view } else { self.to_screen(b) };
                    crate::view::canvas(self, r);
                    area = area.union(&r);
                }
            }
            self.show(area)?;
            if let Some(saving) = self.ask.take() {
                self.ask_file(saving);
                again = true;
            }
        }
        self.save_tools();
        Ok(())
    }
}

/// The middle and the 95th percentile of some times, in milliseconds.
fn summary(mut v: Vec<f32>) -> String {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    format!("{:7.2} ms, 95% within {:7.2} ms", v[v.len() / 2], v[v.len() * 95 / 100])
}

impl App {
    /// `--bench`: times real frames, in a real window, on a picture of 3840 by 2160 with three layers.
    pub fn bench(&mut self) -> Result<(), String> {
        let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
        let (w, h) = (3840, 2160);
        let mut d = Doc::blank("Bench", w, h, 0xffffffff);
        d.add_layer("Two", None);
        d.add_layer("Three", None);
        self.docs = vec![d];
        self.at = 0;
        self.retheme();
        self.frame();
        self.show(self.ui.c.bounds())?;

        let mut all = Vec::new();
        for _ in 0..60 {
            let t = Instant::now();
            self.frame();
            self.show(self.ui.c.bounds())?;
            all.push(ms(t));
        }
        println!("Whole window, {} x {}:      {}", self.ui.c.w, self.ui.c.h, summary(all));

        for size in [12.0f32, 200.0] {
            self.tool = Tool::Brush;
            self.brush = Brush { size, ..PLAIN };
            let v = self.view;
            let at = |k: i32| {
                let a = k as f32 * 0.09;
                (v.x + v.w / 2 + (a.cos() * v.w as f32 * 0.3) as i32, v.y + v.h / 2 + ((a * 1.3).sin() * v.h as f32 * 0.25) as i32)
            };
            let (x, y) = at(0);
            self.event(Event::Press(1, x, y, false, false));
            let mut all = Vec::new();
            for k in 1..240 {
                let (x, y) = at(k);
                let t = Instant::now();
                self.event(Event::Move(x, y, false, false));
                let area = crate::view::quick(self);
                self.show(area)?;
                all.push(ms(t));
            }
            self.event(Event::Release(1, x, y));
            println!("One step of a {:3} px stroke:     {}", size, summary(all));
        }
        for (name, v) in [("Gaussian Blur", vec![20.0f32]), ("Hue / Saturation", vec![40.0, 120.0, 0.0]), ("Oil Painting", vec![3.0, 32.0])] {
            let d = &self.docs[0];
            let i = crate::effects::Input { px: &d.layers[0].px, w, h, area: d.bounds(), primary: 0xff000000, secondary: 0xffffffff };
            let t = Instant::now();
            let n = crate::effects::run(name, &v, &i).len();
            println!("{:<32} {:7.2} ms for {} megapixels", format!("{}:", name), ms(t), n as f32 / 1.0e6);
        }
        let t = Instant::now();
        self.docs[0].step_back();
        self.frame();
        self.show(self.ui.c.bounds())?;
        println!("Undo of a stroke:                {:7.2} ms", ms(t));
        Ok(())
    }
    fn show(&mut self, area: Rect) -> Result<(), String> {
        match &mut self.win {
            // A margin, since the edges of units needn't be those of pixels.
            Some(w) => w.present(&self.ui.c, self.ui.c.pixels(area.inset(if area.is_empty() { 0 } else { -1 }))),
            None => Ok(()),
        }
    }
}

impl Files {
    pub fn read(&mut self) {
        self.list.clear();
        self.scroll = 0;
        self.error = String::new();
        self.dir = crate::system::clean(&self.dir);
        if let Some(all) = crate::system::drives(&self.dir) {
            self.list = all.into_iter().map(|d| (d, true)).collect();
            return;
        }
        match std::fs::read_dir(self.dir.as_str()) {
            Ok(all) => {
                for e in all {
                    if let Ok(e) = e {
                        let name = String::from(e.file_name().to_string_lossy());
                        let ext = crate::plugins::extension(&name);
                        let dir = e.path().is_dir();
                        if !name.starts_with('.') && (dir || formats::opens(&ext) || matches!(ext.as_str(), "icc" | "icm")) {
                            self.list.push((name, dir));
                        }
                    }
                }
            }
            Err(e) => self.error = format!("This folder can't be read: {}.", e),
        }
        self.list.sort_by(|a, b| (!a.1, a.0.to_lowercase()).cmp(&(!b.1, b.0.to_lowercase())));
    }
}

/// How a parameter shows: built-in ones are all numbers.
pub fn param_kind(app: &App, p: &Preview, k: usize) -> (String, f32, f32, bool, Vec<String>) {
    if p.built_in {
        let q = &EFFECTS[p.at].params[k];
        return (String::from(q.0), q.1, q.2, false, Vec::new());
    }
    let q = &app.plugins.effects[p.at].params[k];
    let (toggle, choices) = match &q.kind {
        Kind::Toggle => (true, Vec::new()),
        Kind::Choice(c) => (false, c.clone()),
        Kind::Number => (false, Vec::new()),
    };
    (q.name.clone(), q.min, q.max, toggle, choices)
}
