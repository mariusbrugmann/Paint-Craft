//! Paint-Craft, a layered image editor in Rattle.

mod app;
mod deflate;
mod doc;
mod effects;
mod factory;
mod font;
mod icons;
mod image;
mod jpeg;
mod logo;
mod ora;
mod paint;
mod par;
mod plugins;
mod raster;
mod resources;
mod selftest;
mod system;
mod theme;
mod ui;
mod view;
#[cfg(windows)]
mod win32;
mod window;
#[cfg(not(windows))]
mod x11;

const HELP: &str = "Paint-Craft 0.2, a layered image editor in Rattle

Usage: paintcraft [OPTION].. [PICTURE]..

  --theme dark|light       Use this mode, and don't follow Windows
  --accent RRGGBB          Use this accent colour
  --size WIDTHxHEIGHT      The window's size at the start
  --scale PERCENT          Draw the interface at 100 to 400 percent, whatever the screen's scale is
  --export-logos FOLDER    Write the logo in each accent and mode, and exit
  --apply NAME IN OUT      Apply an effect or a plugin to a picture, and exit
  --list-plugins           Show what the plugin folder holds, and exit
  --self-test              Check the codecs, painting and plugins, and exit
  --bench                  Time frames, strokes and effects in a window, and exit
  --help                   Show this
";

fn export_logos(dir: &str) -> Result<(), String> {
    let write = |name: String, d: &[u8]| std::fs::write(format!("{}/{}", dir, name), d).map_err(|e| format!("{}: {}", name, e));
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir, e))?;
    for (name, accent) in theme::LOGO_ACCENTS.iter() {
        for dark in [true, false] {
            let mode = if dark { "dark" } else { "light" };
            write(format!("paintcraft-{}-{}.svg", name, mode), logo::svg(*accent, dark).as_bytes())?;
            for size in [32, 256] {
                let mut c = raster::Canvas::new(size, size, 0);
                logo::draw(&mut c, 0.0, 0.0, size as f32, *accent, dark);
                write(format!("paintcraft-{}-{}-{}.png", name, mode, size), &image::encode_png(size, size, &c.px))?;
            }
        }
        // Windows' icon file is a list of sizes, each a PNG.
        let sizes = [16, 24, 32, 48, 64, 256];
        let mut head = vec![0u8, 0, 1, 0, sizes.len() as u8, 0];
        let mut body = Vec::new();
        for s in sizes {
            let mut c = raster::Canvas::new(s, s, 0);
            logo::draw(&mut c, 0.0, 0.0, s as f32, *accent, true);
            let d = image::encode_png(s, s, &c.px);
            let at = 6 + 16 * sizes.len() + body.len();
            head.extend_from_slice(&[s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
            head.extend_from_slice(&(d.len() as u32).to_le_bytes());
            head.extend_from_slice(&(at as u32).to_le_bytes());
            body.extend_from_slice(&d);
        }
        head.extend_from_slice(&body);
        write(format!("paintcraft-{}.ico", name), &head)?;
    }
    Ok(())
}

/// Runs one effect with its default settings, without a window.
fn apply(name: &str, from: &str, to: &str) -> Result<(), String> {
    let d = std::fs::read(from).map_err(|e| format!("{}: {}", from, e))?;
    let i = image::decode(&d)?;
    let input = effects::Input { px: &i.px, w: i.w, h: i.h, area: raster::Rect::new(0, 0, i.w, i.h), primary: 0xff000000, secondary: 0xffffffff };
    let mut out = None;
    for e in effects::EFFECTS.iter() {
        if e.name == name {
            let v: Vec<f32> = e.params.iter().map(|p| p.3).collect();
            out = Some(effects::run(name, &v, &input));
        }
    }
    if out.is_none() {
        let p = plugins::Plugins::load();
        for k in 0..p.effects.len() {
            if p.effects[k].name == name {
                let v: Vec<f32> = p.effects[k].params.iter().map(|p| p.value).collect();
                out = Some(p.run(k, &v, &input)?);
            }
        }
    }
    match out {
        Some(px) => std::fs::write(to, image::encode_png(i.w, i.h, &px)).map_err(|e| format!("{}: {}", to, e)),
        None => Err(format!("There is no effect or plugin named '{}'.", name)),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut settings = theme::Settings::load();
    let mut files = Vec::new();
    let (mut w, mut h) = (1360, 860);
    let mut bench = false;
    let mut scale = None;
    let mut k = 0;
    while k < args.len() {
        let next = |n: usize| -> Result<&str, String> {
            if k + n < args.len() { Ok(args[k + n].as_str()) } else { Err(format!("{} needs a value.", args[k])) }
        };
        match args[k].as_str() {
            "--help" | "-h" => {
                print!("{}", HELP);
                return Ok(());
            }
            "--self-test" => return selftest::run(),
            "--export-logos" => return export_logos(next(1)?),
            "--apply" => return apply(next(1)?, next(2)?, next(3)?),
            "--list-plugins" => {
                let p = plugins::Plugins::load();
                println!("Plugins in {}", plugins::folder());
                for e in &p.effects {
                    println!("  effect   {} > {} ({} settings)", e.group, e.name, e.params.len());
                }
                for t in &p.tips {
                    println!("  brush    {} ({} x {})", t.name, t.w, t.h);
                }
                for t in &p.palettes {
                    println!("  palette  {} ({} colours)", t.name, t.colors.len());
                }
                for e in &p.errors {
                    println!("  error    {}", e);
                }
                return Ok(());
            }
            "--bench" => bench = true,
            "--theme" => {
                settings.dark = theme::mode(next(1)?);
                k += 1;
            }
            "--accent" => {
                settings.accent = Some(theme::parse_hex(next(1)?).ok_or(String::from("--accent needs a colour such as 0078D4."))?);
                k += 1;
            }
            "--scale" => {
                scale = Some(next(1)?.trim_end_matches('%').parse::<f32>().ok().filter(|n| *n >= 100.0 && *n <= 400.0).ok_or(String::from("--scale needs a percentage from 100 to 400."))? / 100.0);
                k += 1;
            }
            "--size" => {
                let (a, b) = next(1)?.split_once('x').unwrap_or(("", ""));
                w = a.parse::<i32>().unwrap_or(w).max(900).min(16000);
                h = b.parse::<i32>().unwrap_or(h).max(600).min(16000);
                k += 1;
            }
            other => {
                if other.starts_with("--") {
                    return Err(format!("'{}' isn't an option. See --help.", other));
                }
                files.push(String::from(other));
            }
        }
        k += 1;
    }
    system::start_host(&plugins::folder());
    let win = window::Window::open("Paint-Craft", w, h, scale)?;
    let mut app = app::App::new(settings, win.size.0, win.size.1, win.scale);
    app.win = Some(win);
    if bench {
        return app.bench();
    }
    for f in files {
        if let Err(e) = app.open(&f) {
            app.overlay = app::Overlay::Message(String::from("Not opened"), e);
        }
    }
    app.run()
}

fn main() {
    system::start();
    if let Err(e) = run() {
        eprintln!("paintcraft: {}", e);
        system::complain(&e);
        std::process::exit(1);
    }
}
