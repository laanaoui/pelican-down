//! Fetches the video helper (yt-dlp) and the two programs it needs from their
//! makers' release pages, into this program's own folder. A file is only kept
//! when it matches the checksum published beside it.
use crate::{engine::Engine, model::*, net, platform, video};
use sha2::Digest;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Part {
    exe: &'static str,
    url: &'static str,
    sums: &'static str,
}
const PARTS: [Part; 3] = [
    Part { exe: "yt-dlp", url: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe", sums: "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS" },
    Part { exe: "deno", url: "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip", sums: "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip.sha256sum" },
    Part { exe: "ffmpeg", url: "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip", sums: "https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/checksums.sha256" },
];
static BUSY: AtomicBool = AtomicBool::new(false);
/// What is happening, and the last thing that went wrong.
static NOTE: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

static FAILED: Mutex<Option<Instant>> = Mutex::new(None);

pub fn busy() -> bool {
    BUSY.load(Ordering::Relaxed)
}
/// (progress, last error), either may be empty.
pub fn note() -> (String, String) {
    NOTE.lock().unwrap().clone()
}
pub fn complete() -> bool {
    // asked on every frame and by every open list, so the disk is looked at now and then
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut g = LAST.lock().unwrap();
    match *g {
        Some((t, r)) if t.elapsed() < Duration::from_secs(1) => r,
        _ => {
            let r = PARTS.iter().all(|p| video::find(p.exe).is_some());
            *g = Some((Instant::now(), r));
            r
        }
    }
}
fn own() -> PathBuf {
    platform::data_dir().join("tools")
}

/// Fetches what is missing, in the background; true while that runs.
pub fn install(e: &Arc<Engine>) -> bool {
    if e.demo || !cfg!(windows) || !e.opts().helper_auto {
        return busy();
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return true;
    }
    let e = e.clone();
    std::thread::spawn(move || {
        let r = work(&e.opts(), &|t| {
            NOTE.lock().unwrap().0 = t;
            e.repaint();
        });
        *FAILED.lock().unwrap() = r.is_err().then(Instant::now);
        *NOTE.lock().unwrap() = (String::new(), r.err().unwrap_or_default());
        BUSY.store(false, Ordering::SeqCst);
        e.repaint();
    });
    true
}
/// The same, but not again right after a failure.
pub fn retry(e: &Arc<Engine>) -> bool {
    let wait = FAILED.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(60));
    if wait && !busy() {
        return false;
    }
    install(e)
}
/// At the start and then once a day: installs, and keeps our own yt-dlp current,
/// because video sites change often.
pub fn watch(e: &Arc<Engine>) {
    let e = e.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        loop {
            if !complete() || due() {
                install(&e);
            }
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}
fn due() -> bool {
    let f = own().join("yt-dlp.exe");
    let checked = std::fs::metadata(own().join("checked")).and_then(|m| m.modified()).ok();
    f.is_file() && checked.and_then(|t| t.elapsed().ok()).is_none_or(|t| t > Duration::from_secs(24 * 3600))
}
fn work(o: &Options, say: &dyn Fn(String)) -> Result<(), String> {
    let c = net::client(o)?;
    let dir = own();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Can't make the folder for the video helper: {e}"))?;
    for p in &PARTS {
        let mine = dir.join(format!("{}.exe", p.exe));
        let update = p.exe == "yt-dlp" && mine.is_file() && due();
        if video::find(p.exe).is_some() && !update {
            continue;
        }
        let want = published(&c, p)?;
        if update {
            let _ = std::fs::write(dir.join("checked"), "");
            if std::fs::read(&mine).is_ok_and(|b| hex(&sha2::Sha256::digest(&b)) == want) {
                continue;
            }
        }
        // a folder of its own for each download
        let tmp = dir.join(format!("new-{}", p.exe));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let r = fetch(&c, p, &want, &tmp, say).and_then(|f| put(&f, &mine));
        let _ = std::fs::remove_dir_all(&tmp);
        r.map_err(|m| format!("{}: {m}", p.exe))?;
        if p.exe == "yt-dlp" {
            let _ = std::fs::write(dir.join("checked"), "");
        }
    }
    Ok(())
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
/// Finds a file's checksum in the list published with it.
fn checksum(list: &str, file: &str) -> Option<String> {
    let sum = |l: &str| l.split_whitespace().map(|w| w.trim_start_matches('*')).find(|w| w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit())).map(str::to_lowercase);
    let named = list.lines().find(|l| l.split_whitespace().last().is_some_and(|w| w.trim_start_matches('*') == file)).and_then(sum);
    // some publish one file's checksum alone
    let mut all = list.lines().filter_map(sum);
    let only = all.next().filter(|_| all.next().is_none());
    named.or(only)
}
fn published(c: &reqwest::blocking::Client, p: &Part) -> Result<String, String> {
    let mut t = String::new();
    let r = c.get(p.sums).send().and_then(|r| r.error_for_status()).map_err(|e| format!("{}: {}", p.exe, e.without_url()))?;
    r.take(1 << 20).read_to_string(&mut t).map_err(|e| e.to_string())?;
    checksum(&t, p.url.rsplit('/').next().unwrap_or("")).ok_or(format!("{}: no checksum is published", p.exe))
}
fn fetch(c: &reqwest::blocking::Client, p: &Part, want: &str, tmp: &Path, say: &dyn Fn(String)) -> Result<PathBuf, String> {
    let zip = p.url.ends_with(".zip");
    let file = tmp.join(if zip { "pack.zip".to_string() } else { format!("{}.exe", p.exe) });
    let mut r = c.get(p.url).send().and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?;
    let size = r.content_length().unwrap_or(0);
    let mut f = std::fs::File::create(&file).map_err(|e| e.to_string())?;
    let mut sum = sha2::Sha256::new();
    let (mut b, mut got) = (vec![0u8; 1 << 16], 0u64);
    loop {
        let n = r.read(&mut b).map_err(|e| format!("The connection was lost: {e}"))?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > 1 << 30 {
            return Err("The file is far too big".into());
        }
        sum.update(&b[..n]);
        f.write_all(&b[..n]).map_err(|e| e.to_string())?;
        say(format!("Getting {} - {}", p.exe, (got * 100).checked_div(size).map_or_else(|| fmt_size(got), |n| format!("{n}%"))));
    }
    drop(f);
    if hex(&sum.finalize()) != want {
        return Err("The file doesn't match its published checksum, so it was thrown away".into());
    }
    if !zip {
        return Ok(file);
    }
    // Windows' own unpacker, by its full path; only the one program is taken out
    let name = format!("{}.exe", p.exe);
    let out = tmp.join("out");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe");
    let mut t = Command::new(tar);
    platform::quiet(&mut t).arg("-xf").arg(&file).arg("-C").arg(&out).args(["--include", &format!("*{name}")]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if !t.status().map_err(|e| e.to_string())?.success() {
        return Err("The file can't be unpacked".into());
    }
    look(&out, &name, 4).ok_or("The program isn't in the package".into())
}
fn look(d: &Path, name: &str, deep: u32) -> Option<PathBuf> {
    let f = d.join(name);
    if f.is_file() {
        return Some(f);
    }
    std::fs::read_dir(d).ok()?.flatten().filter(|e| deep > 0 && e.file_type().is_ok_and(|t| t.is_dir())).find_map(|e| look(&e.path(), name, deep - 1))
}
/// Puts a finished program in its place; one in use is moved aside first.
fn put(from: &Path, to: &Path) -> Result<(), String> {
    let old = to.with_extension("old");
    let _ = std::fs::remove_file(&old);
    if to.exists() && std::fs::rename(to, &old).is_err() {
        return Err("It is in use; it is updated later".into());
    }
    if let Err(e) = std::fs::rename(from, to) {
        let _ = std::fs::rename(&old, to);
        return Err(e.to_string());
    }
    let _ = std::fs::remove_file(&old);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::checksum;
    #[test]
    fn checksums() {
        let (a, b) = ("a".repeat(64), "B".repeat(64));
        let list = format!("{a}  x.exe\n{b} *y.zip\n");
        assert_eq!(checksum(&list, "x.exe"), Some(a.clone()));
        assert_eq!(checksum(&list, "y.zip"), Some("b".repeat(64)));
        assert_eq!(checksum(&list, "exe"), None);
        assert_eq!(checksum(&format!("Algorithm : SHA256\nHash : {b}\nPath : C:\\a\\z.zip"), "z.zip"), Some("b".repeat(64)));
    }
}