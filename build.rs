//! Gives the Windows .exe its icon, version and manifest.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=installer/paintcraft.ico");
    println!("cargo:rerun-if-changed=installer/paintcraft.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("installer/paintcraft.ico");
    r.set_manifest_file("installer/paintcraft.manifest");
    r.set("ProductName", "Paint-Craft");
    r.set("FileDescription", "Paint-Craft");
    r.set("OriginalFilename", "Paint-Craft.exe");
    if let Err(e) = r.compile() {
        panic!("The icon and manifest can't be added: {e}. This needs the Windows SDK, or windres from MinGW.");
    }
}
