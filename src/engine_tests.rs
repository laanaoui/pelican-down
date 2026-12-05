use super::*;
use std::net::{TcpListener, TcpStream};

/// A local file server: ranges, optional throttling, optional lost connections.
#[derive(Clone)]
struct Srv {
    data: Arc<Vec<u8>>,
    ranges: bool,
    drop_first: Arc<AtomicUsize>,
    delay: u64,
    hits: Arc<AtomicUsize>,
    len: bool,
}
fn serve(s: Srv) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let a = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let s = s.clone();
            std::thread::spawn(move || one(s, c));
        }
    });
    format!("http://{a}/file.bin")
}
fn one(s: Srv, mut c: TcpStream) {
    let mut h = vec![];
    let mut b = [0u8; 1];
    while !h.ends_with(b"\r\n\r\n") {
        if c.read(&mut b).unwrap_or(0) == 0 {
            return;
        }
        h.push(b[0]);
    }
    s.hits.fetch_add(1, Ordering::SeqCst);
    let h = String::from_utf8_lossy(&h).to_lowercase();
    let n = s.data.len();
    let (mut from, mut to) = (0, n);
    let mut st = "200 OK";
    let mut extra = String::new();
    if s.ranges {
        if let Some(r) = h.split("range: bytes=").nth(1) {
            let r = r.lines().next().unwrap();
            let (x, y) = r.split_once('-').unwrap();
            from = x.parse().unwrap();
            to = y.trim().parse::<usize>().map(|v| v + 1).unwrap_or(n).min(n);
            st = "206 Partial Content";
            extra = format!("Content-Range: bytes {from}-{}/{n}\r\n", to - 1);
        }
    }
    if s.len {
        extra += &format!("Content-Length: {}\r\n", to - from);
    }
    let _ = write!(c, "HTTP/1.1 {st}\r\n{extra}ETag: \"v1\"\r\nConnection: close\r\n\r\n");
    let lose = s.drop_first.try_update(Ordering::SeqCst, Ordering::SeqCst, |v| v.checked_sub(1)).is_ok();
    for (k, ch) in s.data[from..to].chunks(32768).enumerate() {
        if lose && k == 2 {
            return;
        }
        if c.write_all(ch).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(s.delay));
    }
}
fn srv(n: usize) -> Srv {
    let mut x = 12345u32;
    let data = (0..n)
        .map(|_| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            (x >> 24) as u8
        })
        .collect();
    Srv { data: Arc::new(data), ranges: true, drop_first: Default::default(), delay: 0, hits: Default::default(), len: true }
}
fn eng(tag: &str) -> (Arc<Engine>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("pelican-down-test-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut st = State::default();
    st.options.temp = dir.join("t");
    st.options.proxy = ProxyMode::None;
    let e = Arc::new(Engine {
        st: Mutex::new(st),
        jobs: Default::default(),
        events: Default::default(),
        global: Limiter::new(0),
        ctx: Mutex::new(None),
        demo: false,
        token: String::new(),
        held: Default::default(), saved: Default::default(),
        file: dir.join("s.json"),
    });
    e.start_ticker();
    (e, dir)
}
fn put(e: &Arc<Engine>, d: &Path, url: &str) -> u64 {
    e.add(Item { url: url.into(), name: "file.bin".into(), dir: d.join("out"), ..Default::default() })
}
fn wait(e: &Arc<Engine>, id: u64) -> Item {
    for _ in 0..600 {
        let i = e.state().get(id).unwrap().clone();
        if matches!(i.status, Status::Complete | Status::Error) {
            return i;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("didn't finish");
}

#[test]
fn split_download_is_exact() {
    let s = srv(9_000_001);
    let hits = s.hits.clone();
    let mut s2 = s.clone();
    s2.delay = 3;
    let (e, d) = eng("split");
    let id = put(&e, &d, &serve(s2));
    e.start(id);
    let i = wait(&e, id);
    assert_eq!(i.status, Status::Complete, "{}", i.error);
    assert!(fs::read(i.path()).unwrap() == *s.data);
    assert!(hits.load(Ordering::SeqCst) >= 4, "used several connections");
}
#[test]
fn pause_and_resume() {
    let mut s = srv(6_000_000);
    s.delay = 10;
    let (e, d) = eng("pause");
    let id = put(&e, &d, &serve(s.clone()));
    e.start(id);
    std::thread::sleep(Duration::from_millis(250));
    e.stop(id);
    let a = e.state().get(id).unwrap().clone();
    assert!(a.status == Status::Paused && a.done > 0 && a.done < 6_000_000, "{}", a.done);
    // what is recorded as done must really be on the disk
    let part = fs::read(e.part(id)).unwrap();
    for g in &a.segs {
        assert!(part[g.start as usize..g.pos as usize] == s.data[g.start as usize..g.pos as usize]);
    }
    e.start(id);
    let i = wait(&e, id);
    assert_eq!(i.status, Status::Complete, "{}", i.error);
    assert!(fs::read(i.path()).unwrap() == *s.data);
}
#[test]
fn survives_lost_connections() {
    let s = srv(5_000_000);
    s.drop_first.store(5, Ordering::SeqCst);
    let (e, d) = eng("lost");
    let id = put(&e, &d, &serve(s.clone()));
    e.start(id);
    let i = wait(&e, id);
    assert_eq!(i.status, Status::Complete, "{}", i.error);
    assert!(fs::read(i.path()).unwrap() == *s.data);
}
#[test]
fn no_ranges_and_unknown_size() {
    for len in [true, false] {
        let mut s = srv(700_000);
        s.ranges = false;
        s.len = len;
        let (e, d) = eng(if len { "nr" } else { "un" });
        let id = put(&e, &d, &serve(s.clone()));
        e.start(id);
        let i = wait(&e, id);
        assert_eq!(i.status, Status::Complete, "{}", i.error);
        assert!(fs::read(i.path()).unwrap() == *s.data);
    }
}
#[test]
fn speed_limit_holds() {
    let s = srv(600_000);
    let (e, d) = eng("slow");
    e.global.set(200_000);
    let id = put(&e, &d, &serve(s));
    let t = Instant::now();
    e.start(id);
    let i = wait(&e, id);
    assert_eq!(i.status, Status::Complete, "{}", i.error);
    let s = t.elapsed().as_secs_f64();
    assert!(s > 2.0 && s < 6.0, "{s}");
}
#[test]
fn queue_runs_everything() {
    let s = srv(300_000);
    let (e, d) = eng("queue");
    let u = serve(s);
    let ids: Vec<u64> = (0..6).map(|_| put(&e, &d, &u)).collect();
    for i in &mut e.state().items {
        i.queue = Some(MAIN.into());
    }
    e.start_queue(MAIN);
    for id in &ids {
        assert_eq!(wait(&e, *id).status, Status::Complete);
    }
    assert_eq!(fs::read_dir(d.join("out")).unwrap().count(), 6);
}
#[test]
fn saved_list_comes_back() {
    let (e, d) = eng("save");
    put(&e, &d, "http://127.0.0.1:9/x.zip");
    e.state().items[0].pass = Secret("pw".into());
    e.save();
    let s = State::load(&d.join("s.json"));
    // kept protected, and read back
    assert!(s.items.len() == 1 && s.items[0].pass.0 == "pw");
}

#[test]
fn old_text_sizes_move_to_the_new_scale() {
    let d = std::env::temp_dir().join(format!("pd-font-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    // (scale it was saved on, size, size now): the first scale, then version 1.4.2's
    for (scale, old, new) in [
        (None, 11.0, 12.0), (None, 12.0, 13.0), (None, 14.0, 14.0), (None, 16.0, 16.0),
        (Some(1), 13.0, 12.0), (Some(1), 14.0, 13.0), (Some(1), 15.0, 14.0), (Some(1), 17.0, 16.0),
    ] {
        let mut j = serde_json::to_value(State::default()).unwrap();
        j["options"]["font"] = serde_json::json!(old);
        match scale {
            Some(n) => j["options"]["font_scale"] = serde_json::json!(n),
            None => { j["options"].as_object_mut().unwrap().remove("font_scale"); }
        }
        let f = d.join("s.json");
        std::fs::write(&f, j.to_string()).unwrap();
        let s = State::load(&f);
        assert_eq!((s.options.font, s.options.font_scale), (new, 2), "{scale:?} {old}");
        // read again: already on the new scale, so it stays
        std::fs::write(&f, serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(State::load(&f).options.font, new);
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn reset_keeps_what_the_person_made() {
    let mut o = Options { theme: 2, font: 17.0, speed_on: true, history: vec!["https://example.com/a.zip".into()], ..Default::default() };
    o.categories[0].dir = std::path::PathBuf::from("/somewhere/else");
    let r = crate::dialogs::options_ui::reset_keeping_yours(&o);
    let d = Options::default();
    assert_eq!((r.theme, r.font, r.speed_on), (d.theme, d.font, d.speed_on));
    assert_eq!(r.history, o.history);
    assert_eq!(r.categories[0].dir, o.categories[0].dir);
}
