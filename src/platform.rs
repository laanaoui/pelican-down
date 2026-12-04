//! Windows-only helpers: password protection, tray, sounds, shutdown.
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::process::Command;
use std::sync::Mutex;

pub const TITLE: &str = "Parallel Download Manager";

pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("PDM_HOME") {
        return PathBuf::from(p);
    }
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ParallelDownloadManager")
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().chunks(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}
pub fn random_token() -> String {
    let mut b = [0u8; 24];
    getrandom::fill(&mut b).expect("random");
    hex(&b)
}

#[cfg(windows)]
pub fn crypt(data: &[u8], enc: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    unsafe {
        let mut b = data.to_vec();
        let input = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_mut_ptr() };
        let mut out: CRYPT_INTEGER_BLOB = std::mem::zeroed();
        let n = std::ptr::null();
        let ok = if enc {
            CryptProtectData(&input, n, n as _, n as _, n as _, 1, &mut out)
        } else {
            CryptUnprotectData(&input, n as _, n as _, n as _, n as _, 1, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Some(v)
    }
}
#[cfg(not(windows))]
pub fn crypt(_: &[u8], _: bool) -> Option<Vec<u8>> {
    None
}
/// Never falls back to readable text: without protection the password isn't saved.
pub fn protect(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    // asked for on every save; the same password keeps its saved form
    static KNOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let mut g = KNOWN.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    if let Some(x) = m.get(s) {
        return x.clone();
    }
    let x = crypt(s.as_bytes(), true).map(|v| hex(&v)).unwrap_or_default();
    if m.len() > 500 {
        m.clear();
    }
    if !x.is_empty() {
        m.insert(s.into(), x.clone());
    }
    x
}
pub fn unprotect(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    crypt(&unhex(s), false).and_then(|v| String::from_utf8(v).ok()).unwrap_or_default()
}

pub fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}
pub fn open(p: &Path) {
    let _ = Command::new("explorer").arg(p).spawn();
}
pub fn open_with(p: &Path) {
    let _ = quiet(Command::new("rundll32").arg("shell32.dll,OpenAs_RunDLL").arg(p)).spawn();
}
pub fn reveal(p: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn();
    }
    #[cfg(not(windows))]
    open(p.parent().unwrap_or(p));
}
pub fn shutdown() {
    let _ = quiet(Command::new("shutdown").args(["/s", "/t", "60"])).spawn();
}
pub fn cancel_shutdown() {
    let _ = quiet(Command::new("shutdown").arg("/a")).spawn();
}
/// Dials until connected; `tries` 0 = keep trying.
pub fn dial(entry: &str, user: &str, pass: &str, tries: u32, wait: u64) {
    if entry.is_empty() {
        return;
    }
    let mut n = 0;
    loop {
        let mut c = Command::new("rasdial");
        c.arg(entry);
        if !user.is_empty() {
            c.arg(user).arg(pass);
        }
        n += 1;
        if quiet(&mut c).status().map(|s| s.success()).unwrap_or(true) || n == tries {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(wait.max(1)));
    }
}
/// Names of the dial-up and VPN entries in Windows.
pub fn dial_entries() -> Vec<String> {
    static E: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    E.get_or_init(|| {
        let p = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Network\Connections\Pbk\rasphone.pbk");
        let t = std::fs::read(p).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
        t.lines().filter_map(|l| l.trim().strip_prefix('[')?.strip_suffix(']').map(String::from)).collect()
    })
    .clone()
}
/// The proxy set in Windows, when one is switched on.
pub fn system_proxy() -> Option<(String, u16)> {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let get = |v: &str| -> Option<String> {
        let o = quiet(Command::new("reg").args(["query", key, "/v", v])).output().ok()?;
        String::from_utf8_lossy(&o.stdout).lines().find(|l| l.contains(v))?.split_whitespace().last().map(String::from)
    };
    if get("ProxyEnable")? != "0x1" {
        return None;
    }
    let s = get("ProxyServer")?;
    let one = s.split(';').find_map(|x| x.strip_prefix("http=")).unwrap_or(s.split(';').next()?).to_string();
    let one = one.rsplit('/').next()?;
    let (h, p) = one.rsplit_once(':')?;
    Some((h.into(), p.parse().ok()?))
}
/// Asks an automatic configuration script which proxy to use for an address.
#[cfg(windows)]
pub fn script_proxy(script: &str, url: &str) -> Option<String> {
    use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinHttp::*};
    unsafe {
        let agent = wide("PDM");
        let s = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, std::ptr::null(), std::ptr::null(), 0);
        if s.is_null() {
            return None;
        }
        let (sw, uw) = (wide(script), wide(url));
        let mut o: WINHTTP_AUTOPROXY_OPTIONS = std::mem::zeroed();
        o.dwFlags = WINHTTP_AUTOPROXY_CONFIG_URL;
        o.lpszAutoConfigUrl = sw.as_ptr();
        let mut i: WINHTTP_PROXY_INFO = std::mem::zeroed();
        let ok = WinHttpGetProxyForUrl(s, uw.as_ptr(), &mut o, &mut i);
        let mut out = None;
        if ok != 0 && !i.lpszProxy.is_null() {
            let n = (0..).take_while(|k| *i.lpszProxy.add(*k) != 0).count();
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(i.lpszProxy, n));
            out = t.split([';', ' ']).find(|x| !x.is_empty()).map(|x| if x.contains("://") { x.into() } else { format!("http://{x}") });
        }
        if ok != 0 {
            GlobalFree(i.lpszProxy as _);
            GlobalFree(i.lpszProxyBypass as _);
        }
        WinHttpCloseHandle(s);
        out
    }
}
#[cfg(not(windows))]
pub fn script_proxy(_: &str, _: &str) -> Option<String> {
    None
}
pub fn hang_up() {
    let _ = quiet(Command::new("rasdial").arg("/disconnect")).spawn();
}
pub fn set_startup(on: bool) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut c = Command::new("reg");
    if on {
        let exe = std::env::current_exe().unwrap_or_default();
        c.args(["add", key, "/v", "ParallelDownloadManager", "/t", "REG_SZ", "/f", "/d"]).arg(format!("\"{}\" /tray", exe.display()));
    } else {
        c.args(["delete", key, "/v", "ParallelDownloadManager", "/f"]);
    }
    let _ = quiet(&mut c).spawn();
}
/// Tells Windows the file came from the internet, so its own safety checks apply.
pub fn mark_from_web(p: &Path) {
    #[cfg(windows)]
    {
        let mut s = p.as_os_str().to_owned();
        s.push(":Zone.Identifier");
        let _ = std::fs::write(s, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    let _ = p;
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn sound(file: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::{Media::Audio::*, System::Diagnostics::Debug::MessageBeep};
        if file.is_empty() {
            MessageBeep(0x40);
        } else {
            PlaySoundW(wide(file).as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_NODEFAULT);
        }
    }
    let _ = file;
}

#[cfg(windows)]
pub fn show(visible: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = FindWindowW(std::ptr::null(), wide(TITLE).as_ptr());
        if !h.is_null() {
            if visible {
                ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
                SetForegroundWindow(h);
            } else {
                ShowWindow(h, SW_HIDE);
            }
        }
    }
}
#[cfg(not(windows))]
pub fn show(_: bool) {}

/// Ends copies of this program that came before there was a way to ask them.
pub fn close_other_copies() {
    let me = std::process::id();
    if let Some(n) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())) {
        let _ = quiet(&mut Command::new("taskkill")).args(["/F", "/IM", &n, "/FI", &format!("PID ne {me}")]).status();
    }
}
/// Starts this program beside the clock, without the pipes a browser gave us.
pub fn start_hidden() {
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
        for h in [std::io::stdin().as_raw_handle(), std::io::stdout().as_raw_handle(), std::io::stderr().as_raw_handle()] {
            SetHandleInformation(h as _, HANDLE_FLAG_INHERIT, 0);
        }
    }
    use std::process::Stdio;
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("/tray").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}
/// The id Chromium browsers give an unpacked add-on in this folder.
pub fn addon_id(dir: &Path) -> String {
    use sha2::Digest;
    let b: Vec<u8> = dir.to_string_lossy().encode_utf16().flat_map(u16::to_le_bytes).collect();
    sha2::Sha256::digest(b)[..16].iter().flat_map(|x| [x >> 4, x & 15]).map(|x| (b'a' + x) as char).collect()
}
/// Lets the add-on in this folder (and only that) start the program.
pub fn register_host(dir: &Path) {
    // tests use their own name, never the person's entry
    let test = std::env::var("PDM_HOST").ok();
    if std::env::var_os("PDM_HOME").is_some() && test.is_none() {
        return;
    }
    let name = test.unwrap_or("com.paralleldm.link".into());
    let Ok(exe) = std::env::current_exe() else { return };
    let mut dirs = vec![dir.to_path_buf()];
    dirs.extend(exe.ancestors().skip(1).map(|p| p.join("browser-addon")).filter(|p| p.join("manifest.json").exists()));
    let who: Vec<String> = dirs.iter().map(|d| format!("chrome-extension://{}/", addon_id(d))).collect();
    let j = serde_json::json!({"name": name, "description": "Starts Parallel Download Manager", "path": exe, "type": "stdio", "allowed_origins": who});
    let file = data_dir().join("native-host.json");
    if std::fs::write(&file, j.to_string()).is_err() {
        return;
    }
    for b in [r"Google\Chrome", r"Microsoft\Edge", "Chromium"] {
        let key = format!(r"HKCU\Software\{b}\NativeMessagingHosts\{name}");
        let _ = quiet(Command::new("reg").args(["add", &key, "/ve", "/t", "REG_SZ", "/f", "/d"]).arg(&file)).spawn();
    }
}
/// Opens the add-ons page of a browser ("chrome" or "msedge").
pub fn extensions_page(browser: &str) {
    let page = if browser == "chrome" { "chrome://extensions/" } else { "edge://extensions/" };
    let _ = quiet(&mut Command::new("cmd")).args(["/C", "start", "", browser, page]).status();
}
#[cfg(windows)]
pub struct Tray(#[allow(dead_code)] tray_icon::TrayIcon);
#[cfg(windows)]
pub fn tray(act: impl Fn(&str) + Send + Sync + 'static) -> Option<Tray> {
    use tray_icon::{menu::{Menu, MenuEvent, MenuItem}, Icon, TrayIconBuilder, TrayIconEvent};
    let menu = Menu::new();
    for (id, label) in [("show", "Open"), ("add", "Add new download"), ("pause", "Pause all"), ("exit", "Exit")] {
        menu.append(&MenuItem::with_id(id, label, true, None)).ok()?;
    }
    let act = std::sync::Arc::new(act);
    let a2 = act.clone();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| a2(&e.id.0)));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::DoubleClick { .. } = e {
            act("show")
        }
    }));
    let (px, w, h) = icon();
    TrayIconBuilder::new()
        .with_tooltip(TITLE)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_icon(Icon::from_rgba(px, w, h).ok()?)
        .build()
        .ok()
        .map(Tray)
}

/// Original icon: three parallel bars meeting a tray.
pub fn icon() -> (Vec<u8>, u32, u32) {
    let n = 32i32;
    let mut v = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            let corner = (x - 16).abs().max((y - 16).abs()) > 14 && (x - 16).abs() + (y - 16).abs() > 27;
            if corner {
                continue;
            }
            let bar = |c: i32, t: i32, b: i32| (x - c).abs() <= 2 && y >= t && y <= b;
            let white = bar(8, 6, 16) || bar(16, 6, 20) || bar(24, 6, 16) || ((23..=26).contains(&y) && (5..=27).contains(&x));
            let c = if white { [255, 255, 255] } else { [20, 118 - y as u8, 138 + y as u8] };
            v[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    (v, n as u32, n as u32)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn secrets_round_trip() {
        let p = super::protect("hunter2");
        assert!(!p.is_empty() && !p.contains("hunter2"));
        assert_eq!(super::unprotect(&p), "hunter2");
    }
}
