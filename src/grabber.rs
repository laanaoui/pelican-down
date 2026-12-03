//! Site grabber: walks a site's pages and lists the files it links to.
use crate::{engine::Engine, model::*, net};
use std::collections::{HashSet, VecDeque};
use std::sync::{atomic::*, Arc, Mutex};

#[derive(Default)]
pub struct Crawl {
    pub stop: AtomicBool,
    pub done: AtomicBool,
    pub pages: AtomicUsize,
    pub found: Mutex<Vec<Found>>,
    pub now: Mutex<String>,
}

pub fn links(html: &str, base: &str) -> Vec<String> {
    let Ok(base) = url::Url::parse(base) else { return vec![] };
    let re = regex::Regex::new(r#"(?i)\b(?:href|src|data-src|poster)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>"']+))"#).unwrap();
    let mut out = vec![];
    for c in re.captures_iter(html) {
        let s = c.get(1).or(c.get(2)).or(c.get(3)).map(|m| m.as_str()).unwrap_or("").replace("&amp;", "&");
        if let Ok(mut u) = base.join(s.trim()) {
            if matches!(u.scheme(), "http" | "https" | "ftp") {
                u.set_fragment(None);
                out.push(u.to_string());
            }
        }
    }
    out
}

pub fn crawl(e: &Arc<Engine>, p: GrabProject) -> Arc<Crawl> {
    let c = Arc::new(Crawl::default());
    let (o, c2, e) = (e.opts(), c.clone(), e.clone());
    std::thread::spawn(move || {
        if let Err(m) = go(&o, &p, &c2, &e) {
            *c2.now.lock().unwrap() = m;
        }
        c2.done.store(true, Ordering::SeqCst);
        e.repaint();
    });
    c
}

fn go(o: &Options, p: &GrabProject, c: &Crawl, e: &Engine) -> Result<(), String> {
    let cl = net::client(o)?;
    let home = host_of(&p.start);
    let mut seen: HashSet<String> = HashSet::new();
    let mut files: HashSet<String> = HashSet::new();
    let mut q: VecDeque<(String, u32)> = VecDeque::from([(p.start.trim().to_string(), 0)]);
    let pass = |u: &str, w: &str| w.split_whitespace().any(|x| u.to_lowercase().contains(&x.to_lowercase()));
    while let Some((u, depth)) = q.pop_front() {
        if c.stop.load(Ordering::Relaxed) || c.pages.load(Ordering::Relaxed) >= p.max_pages {
            break;
        }
        if !seen.insert(u.clone()) {
            continue;
        }
        *c.now.lock().unwrap() = u.clone();
        e.repaint();
        // the project's sign-in belongs to its own site only
        let same = host_of(&u) == home;
        let req = net::Req {
            url: u.clone(),
            user_agent: o.user_agent.clone(),
            user: if same { p.user.clone() } else { String::new() },
            pass: if same { p.pass.0.clone() } else { String::new() },
            cookies: if same { p.cookies.0.clone() } else { String::new() },
            ..Default::default()
        };
        let (b, t, fin) = match net::fetch(&cl, &req, &u, 8 << 20) {
            Ok(x) => x,
            Err(er) if depth == 0 => return Err(er.text()),
            Err(_) => continue,
        };
        c.pages.fetch_add(1, Ordering::Relaxed);
        if !t.to_lowercase().contains("html") {
            continue;
        }
        for l in links(&String::from_utf8_lossy(&b), &fin) {
            let host = host_of(&l);
            let in_site = p.external || host == home || site_matches(&home, &host);
            let path = url::Url::parse(&l).map(|u| u.path().to_string()).unwrap_or_default();
            if ext_in(&path, &p.exts) {
                let ok = (p.include_path.trim().is_empty() || pass(&l, &p.include_path)) && !pass(&l, &p.exclude);
                if ok && files.insert(l.clone()) {
                    c.found.lock().unwrap().push(Found { url: l, page: u.clone(), pick: true });
                }
            } else if in_site && depth < p.depth && !l.starts_with("ftp") && !pass(&l, &p.logout) {
                let e = ext_of(path.rsplit('/').next().unwrap_or(""));
                if matches!(e.as_str(), "" | "html" | "htm" | "php" | "asp" | "aspx" | "jsp" | "shtml") {
                    q.push_back((l, depth + 1));
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    *c.now.lock().unwrap() = "Finished".into();
    Ok(())
}

/// `http://site/img*.jpg` with numbers or letters in place of `*`.
pub fn expand(pattern: &str, letters: bool, from: &str, to: &str, width: usize) -> Vec<String> {
    let mut v = vec![];
    if letters {
        if let (Some(a), Some(b)) = (from.chars().next(), to.chars().next()) {
            for c in a..=b {
                v.push(pattern.replacen('*', &c.to_string(), 1));
            }
        }
    } else if let (Ok(a), Ok(b)) = (from.trim().parse::<u64>(), to.trim().parse::<u64>()) {
        for n in (a..=b).take(5000) {
            v.push(pattern.replacen('*', &format!("{n:0width$}"), 1));
        }
    }
    v
}
/// Web addresses found anywhere in a text.
pub fn find_links(text: &str) -> Vec<String> {
    let re = regex::Regex::new(r#"(?:https?|ftp)://[^\s<>"']+"#).unwrap();
    let mut v: Vec<String> = vec![];
    for m in re.find_iter(text) {
        let s = m.as_str().trim_end_matches([',', ';', ')', '.']).to_string();
        if is_link(&s) && !v.contains(&s) {
            v.push(s);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch() {
        assert_eq!(expand("http://a/i*.jpg", false, "8", "10", 3), ["http://a/i008.jpg", "http://a/i009.jpg", "http://a/i010.jpg"]);
        assert_eq!(expand("http://a/*", true, "a", "c", 1).len(), 3);
        assert_eq!(find_links("see http://a/x.zip, and https://b/y.").len(), 2);
    }
    #[test]
    fn page_links() {
        let l = links(r#"<a href="x.zip"> <img src='/p.png'><a href=javascript:1>"#, "http://s/d/");
        assert_eq!(l, ["http://s/d/x.zip", "http://s/p.png"]);
    }
}
