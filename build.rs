//! Puts the app icon (and its name) into the Windows program file, so Explorer,
//! the taskbar and shortcuts show the pelican. Nothing to do elsewhere.
fn main() {
    println!("cargo:rerun-if-changed=browser-addon");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    windows_icon();
}

fn windows_icon() {
    // a PNG-in-ICO file from the app's own pictures
    let dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let pngs: Vec<(u8, Vec<u8>)> = [(16u32, 16u8), (32, 32), (48, 48), (128, 128), (256, 0)]
        .iter()
        .map(|(s, b)| (*b, std::fs::read(format!("browser-addon/icon{s}.png")).expect("icon")))
        .collect();
    let mut ico = vec![0, 0, 1, 0, pngs.len() as u8, 0];
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (b, p) in &pngs {
        ico.extend([*b, *b, 0, 0, 1, 0, 32, 0]);
        ico.extend((p.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += p.len() as u32;
    }
    for (_, p) in &pngs {
        ico.extend(p);
    }
    let path = dir.join("pelican-down.ico");
    std::fs::write(&path, ico).unwrap();
    let mut r = winresource::WindowsResource::new();
    r.set_icon(path.to_str().unwrap());
    r.set("ProductName", "Pelican Down");
    r.set("FileDescription", "Pelican Down");
    if let Err(e) = r.compile() {
        println!("cargo:warning=the program icon was not added: {e}");
    }
}
