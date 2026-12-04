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
    // portable.txt beside the program keeps everything in a folder next to it
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
        if dir.join("portable.txt").is_file() {
            return dir.join("PDMData");
        }
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("ParallelDownloadManager")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/ParallelDownloadManager")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home().join(".local/share"))
            .join("pdm")
    }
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
/// What Windows' own network settings say: servers, sites that go directly, script.
#[derive(Clone, Default)]
pub struct WinProxy {
    pub server: String,
    pub skip: String,
    pub script: String,
}
#[cfg(windows)]
pub fn windows_proxy() -> WinProxy {
    use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinHttp::*};
    // only tests set this
    if let Ok(server) = std::env::var("PDM_SYSPROXY") {
        return WinProxy { server, ..Default::default() };
    }
    unsafe {
        let mut c: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = std::mem::zeroed();
        if WinHttpGetIEProxyConfigForCurrentUser(&mut c) == 0 {
            return WinProxy::default();
        }
        let take = |p: *mut u16| {
            if p.is_null() {
                return String::new();
            }
            let n = (0..).take_while(|k| *p.add(*k) != 0).count();
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            GlobalFree(p as _);
            t
        };
        WinProxy { server: take(c.lpszProxy), skip: take(c.lpszProxyBypass), script: take(c.lpszAutoConfigUrl) }
    }
}
#[cfg(not(windows))]
pub fn windows_proxy() -> WinProxy {
    WinProxy::default()
}
impl WinProxy {
    pub fn on(&self) -> bool {
        !self.server.is_empty() || !self.script.is_empty()
    }
    /// The proxy for an address; none = directly.
    pub fn pick(&self, url: &str) -> Option<String> {
        if !self.script.is_empty() {
            if let Some(p) = script_proxy(&self.script, url) {
                return Some(p);
            }
        }
        let u = url::Url::parse(url).ok()?;
        let host = u.host_str()?.to_lowercase();
        if host == "localhost" || host == "[::1]" || host.starts_with("127.") {
            return None;
        }
        let skip = self.skip.to_lowercase();
        for s in skip.split([';', ' ', ',']).filter(|s| !s.is_empty()) {
            let s = s.split("://").last().unwrap_or(s);
            if s == "<local>" && !host.contains('.') || like(s, &host) || u.port().is_some_and(|p| like(s, &format!("{host}:{p}"))) {
                return None;
            }
        }
        let list: Vec<&str> = self.server.split([';', ' ']).filter(|s| !s.is_empty()).collect();
        let of = |k: &str| list.iter().find_map(|s| s.strip_prefix(k)).map(str::to_string);
        let named = of(&format!("{}=", u.scheme())).or_else(|| list.iter().find(|s| !s.contains('=')).map(|s| s.to_string()));
        let (p, kind) = match named {
            Some(p) => (p, "http"),
            None => (of("socks=")?, "socks4"),
        };
        Some(if p.contains("://") { p } else { format!("{kind}://{p}") })
    }
}
/// `*` stands for anything.
fn like(pattern: &str, t: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == t,
        Some((a, rest)) => t.strip_prefix(a).is_some_and(|t| (0..=t.len()).filter(|k| t.is_char_boundary(*k)).any(|k| like(rest, &t[k..]))),
    }
}
/// The server and port in Windows' settings.
pub fn system_proxy() -> Option<(String, u16)> {
    let p = WinProxy { skip: String::new(), script: String::new(), ..windows_proxy() }.pick("http://example.com/")?;
    let u = url::Url::parse(&p).ok()?;
    Some((u.host_str()?.into(), u.port_or_known_default()?))
}/// Asks an automatic configuration script which proxy to use for an address.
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
/// The command that starts the program with Windows, if any.
pub fn startup() -> Option<String> {
    let o = quiet(Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "ParallelDownloadManager"])).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
}
pub fn set_startup(exe: Option<&Path>) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut c = Command::new("reg");
    if let Some(exe) = exe {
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
/// Points the browser entry at `new` when it starts the program file `old`.
pub fn move_host(old: &Path, new: &Path) {
    let file = data_dir().join("native-host.json");
    let Some(mut j) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return };
    if j["path"].as_str().map(Path::new) == Some(old) {
        j["path"] = serde_json::json!(new);
        let _ = std::fs::write(&file, j.to_string());
    }
}
/// Takes the browser entry away again, when it starts this program file.
pub fn unregister_host(exe: &Path) {
    let file = data_dir().join("native-host.json");
    let j: serde_json::Value = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if j["path"].as_str().map(Path::new) != Some(exe) {
        return;
    }
    let Some(name) = j["name"].as_str() else { return };
    for b in [r"Google\Chrome", r"Microsoft\Edge", "Chromium"] {
        let _ = quiet(Command::new("reg").args(["delete", &format!(r"HKCU\Software\{b}\NativeMessagingHosts\{name}"), "/f"])).status();
    }
    let _ = std::fs::remove_file(file);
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
    for (id, label) in [("show", "Open"), ("add", "Add download"), ("pause", "Stop all"), ("exit", "Exit")] {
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

/// The program's mark: three lines above a tray, on a blue tile.
pub fn icon() -> (Vec<u8>, u32, u32) {
    let im = image::load_from_memory(include_bytes!("../browser-addon/icon256.png")).map(|i| i.to_rgba8()).unwrap_or_default();
    let (w, h) = im.dimensions();
    (im.into_raw(), w, h)
}
#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn windows_proxy_rules() {
        let p = super::WinProxy { server: "http=a:80;https=b:81;socks=c:82".into(), skip: "*.in.example;<local>;10.*".into(), script: String::new() };
        assert_eq!(p.pick("http://x.org/").unwrap(), "http://a:80");
        assert_eq!(p.pick("https://x.org/").unwrap(), "http://b:81");
        for d in ["http://w.in.example/", "http://nas/", "http://10.1.2.3/", "http://127.0.0.1:9/", "http://localhost/"] {
            assert!(p.pick(d).is_none(), "{d}");
        }
        let one = super::WinProxy { server: "s:3128".into(), ..Default::default() };
        assert_eq!(one.pick("https://x.org/").unwrap(), "http://s:3128");
        let socks = super::WinProxy { server: "socks=c:82".into(), ..Default::default() };
        assert_eq!(socks.pick("https://x.org/").unwrap(), "socks4://c:82");
        super::windows_proxy();
    }
    #[test]
    fn secrets_round_trip() {
        let p = super::protect("hunter2");
        assert!(!p.is_empty() && !p.contains("hunter2"));
        assert_eq!(super::unprotect(&p), "hunter2");
    }
}
