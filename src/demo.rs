//! Sample list shown only in check pictures (--screenshot). Nothing is downloaded or saved.
use crate::engine::{Conn, Engine, Job, Live};
use crate::model::*;
use std::sync::Arc;

pub fn state() -> State {
    let mut s = State::default();
    s.options.close_to_tray = false;
    // check pictures at another text size: PELICAN_DOWN_FONT=16
    if let Some(f) = std::env::var("PELICAN_DOWN_FONT").ok().and_then(|f| f.parse::<f32>().ok()).filter(|f| (8.0..=32.0).contains(f)) {
        s.options.font = f;
    }
    let base = now() - 4 * 86_400;
    let names = [
        "sketch-tool-setup.exe", "code-helper-x64.exe", "game-client.exe", "graphics-driver.exe", "chat-setup.exe", "cloud-drive.exe", "yearly-report.pdf", "office-tools.exe",
        "statistics-win.exe", "data-studio-x64-setup.exe", "archiver-x64.exe", "assistant-setup.exe", "editor-1.2.3-x64.exe", "desktop-client-win-x64.exe", "notes-desktop.exe", "offline-reader_3.1.exe",
    ];
    let rows = names.into_iter().enumerate().map(|(k, n)| {
        let size = [19_335_741u64, 288_966_082, 2_380_267, 1_003_906_662, 7_581_204, 280_787_615, 2_254_438, 7_308_574][k % 8] + k as u64 * 777_777;
        (n, size, size, Status::Complete, "")
    });
    for (k, (n, size, done, st, d)) in rows.enumerate() {
        let cat = s.options.category_for(n, "http://example.com");
        let dir = s.options.dir_for(&cat);
        s.items.push(Item {
            id: k as u64 + 1, url: format!("https://example.com/files/{n}"), name: n.into(), dir, category: cat,
            size: Some(size), done, status: st, desc: d.into(), resumable: true, last_try: base + k as i64 * 18000,
            added: base, error: if st == Status::Error { "The file is not on the server.".into() } else { String::new() },
            queue: d.starts_with("Queue").then(|| MAIN.to_string()), ..Default::default()
        });
    }
    s.next_id = 17;
    s
}

pub fn jobs(e: &Arc<Engine>) {
    if !std::env::args().any(|a| a == "progress") {
        return;
    }
    for id in [1u64, 2] {
        if let Some(i) = e.state().item(id) {
            i.status = Status::Running;
            i.done = i.size.unwrap_or(0) / 2;
        }
    }
    for (id, speed) in [(1u64, 4_404_019u64), (2, 1_677_721)] {
        let (size, done) = e.state().get(id).map(|i| (i.size.unwrap(), i.done)).unwrap();
        let step = size / 8;
        let f = done as f64 / size as f64;
        let segs: Vec<Seg> = (0..8)
            .map(|k| {
                let part = (f * (0.7 + 0.08 * ((k * 5) % 8) as f64)).min(1.0);
                Seg { start: k * step, pos: k * step + (step as f64 * part) as u64, end: (k + 1) * step, busy: true }
            })
            .collect();
        let conns = segs.iter().map(|s| Conn { got: s.pos - s.start, info: "Receiving...".into(), on: true }).collect();
        let live = Live { segs, conns, size: Some(size), resumable: true, msg: "Receiving...".into(), ..Default::default() };
        e.jobs.lock().unwrap().insert(id, Arc::new(Job::for_demo(speed, live)));
    }
}
