//! What differs between Linux and Windows, other than the window itself.

use crate::image::Image;

#[cfg(not(windows))]
mod here {
    use super::Image;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    pub fn start() {}
    /// The language of the user's session, such as `de_DE.UTF-8`.
    pub fn language() -> String {
        ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_default()
    }
    pub fn complain(_text: &str) {}
    /// `scripts/paintcraft` starts it.
    pub fn start_host(_plugins: &str) {}
    pub fn connect_host() -> Option<UnixStream> {
        let s = UnixStream::connect(format!("{}/host.sock", crate::theme::config_dir()).as_str()).ok()?;
        let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
        Some(s)
    }
    pub fn config_dir() -> String {
        let base = match std::env::var("XDG_CONFIG_HOME") {
            Ok(d) => d,
            Err(_) => format!("{}/.config", std::env::var("HOME").unwrap_or(String::from("/tmp"))),
        };
        format!("{}/paintcraft", base)
    }
    /// `scripts/paintcraft` writes the system's theme to a file instead.
    pub fn theme() -> Option<crate::theme::Look> {
        None
    }
    pub fn windows_fonts() -> String {
        String::from("/mnt/c/Windows/Fonts")
    }
    pub fn pictures() -> String {
        if let Ok(users) = std::fs::read_dir("/mnt/c/Users") {
            for u in users {
                if let Ok(u) = u {
                    let name = String::from(u.file_name().to_string_lossy());
                    let pictures = format!("/mnt/c/Users/{}/Pictures", name);
                    if name != "Public" && name != "Default" && name != "All Users" && std::fs::read_dir(pictures.as_str()).is_ok() {
                        return pictures;
                    }
                }
            }
        }
        std::env::var("HOME").unwrap_or(String::from("/"))
    }
    pub fn clean(path: &str) -> String {
        String::from(path)
    }
    pub fn absolute(path: &str) -> bool {
        path.starts_with('/')
    }
    pub fn drives(_dir: &str) -> Option<Vec<String>> {
        None
    }
    /// The app draws its own.
    pub const HAS_FILE_DIALOG: bool = false;
    pub fn choose_files(_saving: bool, _dir: &str, _name: &str) -> Vec<String> {
        Vec::new()
    }
    pub fn copy(_i: &Image) {}
    pub fn has_picture() -> bool {
        false
    }
    pub fn paste() -> Option<Image> {
        None
    }
}

#[cfg(windows)]
mod here {
    use super::Image;
    use crate::win32;
    use std::io::{Error, ErrorKind, Read, Write};
    use std::os::windows::process::CommandExt;
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::time::Duration;

    pub fn start() {
        win32::use_console();
        win32::report_crashes();
    }
    pub fn language() -> String {
        win32::language()
    }
    pub fn complain(text: &str) {
        win32::message(text);
    }

    fn pipe() -> String {
        format!("paintcraft-{}", std::process::id())
    }

    /// Starts the host for .NET plugins, if it's beside the program and there are any `.dll`s.
    /// It ends itself once this program does.
    pub fn start_host(plugins: &str) {
        fn any_dll(dir: &str, depth: i32) -> bool {
            let list = match std::fs::read_dir(dir) {
                Ok(l) => l,
                Err(_) => return false,
            };
            list.flatten().any(|e| {
                let path = e.path().to_string_lossy().to_string();
                path.to_ascii_lowercase().ends_with(".dll") || depth < 4 && e.path().is_dir() && any_dll(&path, depth + 1)
            })
        }
        let _ = std::fs::create_dir_all(plugins);
        let host = match std::env::current_exe() {
            Ok(p) => p.with_file_name("plugin-host").join("PaintCraft.PluginHost.exe"),
            Err(_) => return,
        };
        if host.exists() && any_dll(plugins, 0) {
            const NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new(host).arg(plugins).arg(pipe()).arg(std::process::id().to_string()).creation_flags(NO_WINDOW).spawn();
        }
    }

    /// The host's pipe. A pipe can't time out, so another thread reads it.
    pub struct Host {
        pipe: std::fs::File,
        bytes: Option<Receiver<Vec<u8>>>,
        rest: Vec<u8>,
    }
    pub fn connect_host() -> Option<Host> {
        for _ in 0..20 {
            match std::fs::OpenOptions::new().read(true).write(true).open(format!("\\\\.\\pipe\\{}", pipe())) {
                Ok(pipe) => return Some(Host { pipe, bytes: None, rest: Vec::new() }),
                // The host serves one request at a time.
                Err(e) if e.raw_os_error() == Some(231) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => return None,
            }
        }
        None
    }
    impl Write for Host {
        fn write(&mut self, d: &[u8]) -> std::io::Result<usize> {
            self.pipe.write(d)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Read for Host {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.bytes.is_none() {
                let mut pipe = self.pipe.try_clone()?;
                let (tx, rx): (Sender<Vec<u8>>, Receiver<Vec<u8>>) = channel();
                std::thread::spawn(move || {
                    let mut b = vec![0u8; 1 << 16];
                    while let Ok(n) = pipe.read(&mut b) {
                        if n == 0 || tx.send(b[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                });
                self.bytes = Some(rx);
            }
            if self.rest.is_empty() {
                if let Some(rx) = &self.bytes {
                    self.rest = rx.recv_timeout(Duration::from_secs(60)).map_err(|_| Error::from(ErrorKind::TimedOut))?;
                }
            }
            let n = out.len().min(self.rest.len());
            out[..n].copy_from_slice(&self.rest[..n]);
            self.rest.drain(..n);
            Ok(n)
        }
    }

    fn var(name: &str, other: &str) -> String {
        clean(&std::env::var(name).unwrap_or(String::from(other)))
    }
    pub fn config_dir() -> String {
        format!("{}/Paint-Craft", var("APPDATA", "."))
    }
    pub fn theme() -> Option<crate::theme::Look> {
        let light = win32::registry("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme").unwrap_or(1);
        let palette = win32::registry_bytes("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent", "AccentPalette");
        // Eight colours as R, G, B and a spare byte: three lighter shades, the accent, three darker ones, and another.
        let shade = |k: usize| palette.get(k * 4..k * 4 + 3).map(|c| 0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32);
        // Windows stores this one as AABBGGRR.
        let accent = win32::registry("Software\\Microsoft\\Windows\\DWM", "AccentColor")
            .map(|c| 0xff00_0000 | (c & 0xff) << 16 | c & 0xff00 | c >> 16 & 0xff)
            .or(shade(3))
            .unwrap_or(crate::theme::LOGO_ACCENTS[0].1);
        // The same two shades that Windows' own buttons and switches have, unless they are of an older accent.
        let shades = if shade(3) == Some(accent) { shade(1).zip(shade(4)) } else { None };
        Some(crate::theme::Look { dark: light == 0, accent, shades })
    }
    pub fn windows_fonts() -> String {
        format!("{}/Fonts", var("SystemRoot", "C:/Windows"))
    }
    pub fn pictures() -> String {
        let home = var("USERPROFILE", "C:/");
        for p in [format!("{}/Pictures", home), format!("{}/OneDrive/Pictures", home)] {
            if std::fs::read_dir(&p).is_ok() {
                return p;
            }
        }
        home
    }
    /// The app parts paths by `/`, which Windows takes too. `/` alone stands for the list of drives.
    pub fn clean(path: &str) -> String {
        let p = path.replace('\\', "/");
        let p = match p.strip_prefix('/') {
            Some(q) if q.as_bytes().get(1) == Some(&b':') => String::from(q),
            _ => p,
        };
        if p.len() == 2 && p.ends_with(':') { p + "/" } else { p }
    }
    pub fn absolute(path: &str) -> bool {
        path.starts_with('/') || path.starts_with('\\') || path.as_bytes().get(1) == Some(&b':')
    }
    pub fn drives(dir: &str) -> Option<Vec<String>> {
        if dir != "/" {
            return None;
        }
        let here = win32::drives();
        Some((0..26u32).filter(|k| here >> k & 1 != 0).map(|k| format!("{}:", (b'A' + k as u8) as char)).collect())
    }

    pub const HAS_FILE_DIALOG: bool = true;
    pub use crate::win32::choose_files;

    // The clipboard holds a BMP file without its first 14 bytes.
    pub fn copy(i: &Image) {
        win32::set_clipboard(&crate::image::encode_bmp(i.w, i.h, &i.px)[14..]);
    }
    pub fn has_picture() -> bool {
        win32::clipboard_changed()
    }
    pub fn paste() -> Option<Image> {
        if !win32::clipboard_changed() {
            return None;
        }
        let d = win32::clipboard()?;
        let head = crate::image::le32(&d, 0);
        let bits = crate::image::le16(&d, 14);
        let masks = if head == 40 && crate::image::le32(&d, 16) == 3 { 12 } else { 0 };
        let colors = match crate::image::le32(&d, 32) {
            0 if bits <= 8 => 1 << bits,
            n if bits <= 8 => n.min(256),
            _ => 0,
        };
        let mut f = b"BM\0\0\0\0\0\0\0\0".to_vec();
        f.extend_from_slice(&(14 + head + masks + colors * 4).to_le_bytes());
        f.extend_from_slice(&d);
        crate::image::decode_bmp(&f).ok()
    }
}

pub use here::*;
