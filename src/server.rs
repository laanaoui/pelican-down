//! Local link for the browser add-on and for command lines of a second start.
//! Only this computer can reach it, web pages are refused, and unattended
//! downloads need the private token stored with the person's settings.
use crate::engine::{Engine, Ev, Incoming};
use crate::{model::*, platform};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

pub const PORT: u16 = 41777;

pub fn parse_args(a: &[String]) -> Incoming {
    let mut i = Incoming::default();
    let mut it = a.iter();
    while let Some(x) = it.next() {
        match x.to_lowercase().as_str() {
            "/d" => i.url = it.next().cloned().unwrap_or_default(),
            "/p" => i.dir = it.next().cloned().unwrap_or_default(),
            "/f" => i.filename = it.next().cloned().unwrap_or_default(),
            "/n" => i.silent = true,
            "/a" => i.add_only = true,
            "/s" => i.start_queue = true,
            "/q" => i.quit_after = true,
            "/h" => i.hangup_after = true,
            _ if is_link(x) => i.url = x.clone(),
            _ => {}
        }
    }
    i.show = i.url.is_empty() && !i.start_queue;
    i
}

/// Hands the command line to the copy already running.
pub fn forward(token: &str, i: &Incoming) -> bool {
    let Ok(mut s) = TcpStream::connect(("127.0.0.1", PORT)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let b = serde_json::to_string(i).unwrap_or_default();
    let _ = write!(s, "POST /cli HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nX-Token: {token}\r\nContent-Length: {}\r\n\r\n{b}", b.len());
    let mut r = String::new();
    let _ = s.read_to_string(&mut r);
    r.contains("pdm-ok")
}

pub fn start(e: &Arc<Engine>) -> bool {
    let Ok(l) = TcpListener::bind(("127.0.0.1", PORT)) else { return false };
    let e = e.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let e = e.clone();
            std::thread::spawn(move || {
                let _ = handle(&e, s);
            });
        }
    });
    true
}

fn handle(e: &Arc<Engine>, mut s: TcpStream) -> std::io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut buf = vec![];
    let mut b = [0u8; 4096];
    let cut = loop {
        let n = s.read(&mut b)?;
        if n == 0 || buf.len() > 65536 {
            return Ok(());
        }
        buf.extend_from_slice(&b[..n]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
    };
    let head = String::from_utf8_lossy(&buf[..cut]).to_string();
    let get = |n: &str| {
        head.lines().skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case(n)).map(|(_, v)| v.trim().to_string())).unwrap_or_default()
    };
    let len: usize = get("content-length").parse().unwrap_or(0);
    if len > 1 << 20 {
        return reply(&mut s, 413, "{}");
    }
    while buf.len() < cut + len {
        let n = s.read(&mut b)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&b[..n]);
    }
    let line = head.lines().next().unwrap_or("").to_string();
    let host = get("host");
    if host != format!("127.0.0.1:{PORT}") {
        return reply(&mut s, 403, "{}");
    }
    let origin = get("origin");
    let ext = origin.starts_with("chrome-extension://") || origin.starts_with("moz-extension://");
    let body = serde_json::from_slice::<Incoming>(&buf[cut..cut + len]);
    if line.starts_with("GET /ping ") {
        let o = e.opts();
        let ua = get("user-agent");
        let me = if ua.contains("Edg/") { "Microsoft Edge" } else if ua.contains("OPR/") { "Opera" } else if ua.contains("Chrome/") { "Google Chrome" } else { "Other Chromium browsers" };
        let on = o.browser_capture && o.browsers.iter().find(|b| b.0 == me).map(|b| b.1).unwrap_or(true);
        let j = serde_json::json!({"app":"pdm-ok","prevent":o.prevent_key,"force":o.force_key,"menu":o.link_menu,"panels":o.panels,"capture":on,"exts":o.auto_exts,"addrs":o.skip_addrs,"skip":o.skip_sites});
        return reply(&mut s, 200, &j.to_string());
    }
    let cli = line.starts_with("POST /cli ") && origin.is_empty() && !e.token.is_empty() && get("x-token") == e.token;
    if !(cli || line.starts_with("POST /add ") && ext) {
        return reply(&mut s, 403, "{}");
    }
    match body {
        Ok(mut i) => {
            if !cli {
                // the add-on can only suggest a download; the person confirms it
                i = Incoming { url: i.url, referer: i.referer, cookies: i.cookies, ua: i.ua, filename: i.filename, links: i.links, front: true, ..Default::default() };
                i.links.retain(|l| is_link(l));
                i.links.truncate(2000);
                if !i.links.is_empty() {
                    e.push(Ev::Links(i.links));
                    platform::show(true);
                    return reply(&mut s, 200, r#"{"app":"pdm-ok"}"#);
                }
                if !is_link(&i.url) {
                    return reply(&mut s, 400, "{}");
                }
            }
            accept(e, i);
            reply(&mut s, 200, r#"{"app":"pdm-ok"}"#)
        }
        Err(_) => reply(&mut s, 400, "{}"),
    }
}
fn reply(s: &mut TcpStream, code: u16, body: &str) -> std::io::Result<()> {
    write!(s, "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

pub fn accept(e: &Arc<Engine>, i: Incoming) {
    let main = e.state().queues.first().map(|q| q.name.clone()).unwrap_or_default();
    if is_link(&i.url) {
        if i.silent || i.add_only {
            let id = e.add(Item {
                url: i.url.clone(),
                name: i.filename.clone(),
                dir: i.dir.clone().into(),
                queue: i.add_only.then(|| main.clone()),
                exit_after: i.quit_after,
                ..Default::default()
            });
            if !i.add_only {
                e.start(id);
            }
        } else {
            e.push(Ev::Add(i.clone()));
            platform::show(true);
        }
    }
    if i.start_queue {
        e.start_queue(&main);
    }
    if i.hangup_after {
        if let Some(q) = e.state().queues.first_mut() {
            q.hangup = true;
        }
    }
    if i.show {
        platform::show(true);
        e.push(Ev::Show);
    }
}
