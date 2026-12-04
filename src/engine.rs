//! The download engine: split downloads, pause/resume, limits, queues, scheduler.
use crate::{model::*, net, platform};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{atomic::*, Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub struct Limiter {
    pub rate: AtomicU64,
    next: Mutex<Option<Instant>>,
}
impl Limiter {
    pub fn new(rate: u64) -> Self {
        Limiter { rate: AtomicU64::new(rate), next: Mutex::new(None) }
    }
    fn wait(&self, n: u64, cancel: &AtomicBool) {
        let rate = self.rate.load(Ordering::Relaxed);
        if rate == 0 {
            return;
        }
        let until = {
            let mut g = self.next.lock().unwrap();
            let base = g.unwrap_or_else(Instant::now).max(Instant::now());
            *g = Some(base + Duration::from_secs_f64(n as f64 / rate as f64));
            base
        };
        while Instant::now() < until && !cancel.load(Ordering::Relaxed) && self.rate.load(Ordering::Relaxed) > 0 {
            std::thread::sleep((until - Instant::now().min(until)).min(Duration::from_millis(100)));
        }
    }
    pub fn set(&self, rate: u64) {
        self.rate.store(rate, Ordering::Relaxed);
        *self.next.lock().unwrap() = None;
    }
}

#[derive(Clone)]
pub struct Conn {
    pub got: u64,
    pub info: String,
    pub on: bool,
}
#[derive(Default)]
pub struct Live {
    pub segs: Vec<Seg>,
    pub conns: Vec<Conn>,
    pub size: Option<u64>,
    pub resumable: bool,
    pub msg: String,
    pub hls: Option<(usize, usize)>,
    pub err: String,
    pub fatal: bool,
    pub changed: bool,
    pub target: usize,
}
pub struct Job {
    pub cancel: AtomicBool,
    pub live: Mutex<Live>,
    pub lim: Limiter,
    pub bytes: AtomicU64,
    pub speed: AtomicU64,
    seen: AtomicU64,
}

pub enum Ev {
    Add(Incoming),
    Links(Vec<String>),
    Complete(u64),
    Failed,
    Show,
    /// From the tray icon.
    #[cfg_attr(not(windows), allow(dead_code))]
    AddEmpty,
    Note(String),
}
#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Incoming {
    pub url: String,
    pub referer: String,
    pub cookies: String,
    pub ua: String,
    pub filename: String,
    pub dir: String,
    pub silent: bool,
    pub add_only: bool,
    pub start_queue: bool,
    pub quit_after: bool,
    pub hangup_after: bool,
    pub show: bool,
    pub links: Vec<String>,
    /// Came from the browser: its window opens above the others.
    pub front: bool,
}

pub struct Engine {
    pub st: Mutex<State>,
    pub jobs: Mutex<HashMap<u64, Arc<Job>>>,
    pub events: Mutex<VecDeque<Ev>>,
    pub global: Limiter,
    pub ctx: Mutex<Option<eframe::egui::Context>>,
    pub demo: bool,
    pub token: String,
    held: Mutex<Vec<u64>>,
    /// A checksum of the list as it was last written.
    saved: Mutex<Option<u64>>,
    file: PathBuf,
}

/// What happened to a download attempt.
enum End {
    Done,
    Stopped,
    Restart,
    Error(String),
}

impl Engine {
    pub fn new(demo: bool) -> Arc<Engine> {
        let dir = platform::data_dir();
        let file = dir.join("downloads.json");
        let (st, token) = if demo {
            (crate::demo::state(), String::new())
        } else {
            let _ = fs::create_dir_all(&dir);
            let tf = dir.join("token");
            let tok = fs::read_to_string(&tf).ok().filter(|t| t.len() == 48).unwrap_or_else(|| {
                let t = platform::random_token();
                let _ = fs::write(&tf, &t);
                t
            });
            (State::load(&file), tok)
        };
        let rate = if st.options.speed_on { st.options.speed_kb * 1024 } else { 0 };
        let e = Arc::new(Engine {
            st: Mutex::new(st),
            jobs: Default::default(),
            events: Default::default(),
            global: Limiter::new(rate),
            ctx: Mutex::new(None),
            demo,
            token,
            held: Default::default(),
            saved: Default::default(),
            file,
        });
        if demo {
            crate::demo::jobs(&e);
        }
        e
    }
    pub fn start_ticker(self: &Arc<Self>) {
        let e = self.clone();
        std::thread::spawn(move || {
            let mut n = 0u64;
            let mut mono = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let dt = mono.elapsed().as_secs_f64().max(0.1);
                mono = Instant::now();
                e.tick(dt);
                n += 1;
                if n.is_multiple_of(2) {
                    e.scheduler();
                }
                if n.is_multiple_of(8) {
                    e.save();
                }
            }
        });
    }
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap()
    }
    pub fn opts(&self) -> Options {
        self.state().options.clone()
    }
    pub fn job(&self, id: u64) -> Option<Arc<Job>> {
        self.jobs.lock().unwrap().get(&id).cloned()
    }
    pub fn push(&self, e: Ev) {
        self.events.lock().unwrap().push_back(e);
        self.repaint();
    }
    pub fn repaint(&self) {
        if let Some(c) = &*self.ctx.lock().unwrap() {
            c.request_repaint();
        }
    }
    pub fn save(&self) {
        if self.demo {
            return;
        }
        // one writer at a time, never a half-written list, and nothing when nothing changed
        let mut last = self.saved.lock().unwrap();
        let t = {
            let mut s = self.state();
            // a password not to be kept stays in memory only
            let keep = s.options.dial_save;
            let pass = std::mem::take(&mut s.options.dial_pass);
            if keep {
                s.options.dial_pass = pass.clone();
            }
            let t = serde_json::to_string(&*s);
            s.options.dial_pass = pass;
            t
        };
        let Ok(t) = t else { return };
        let sum = {
            let mut h = std::hash::DefaultHasher::new();
            t.hash(&mut h);
            h.finish()
        };
        if *last == Some(sum) {
            return;
        }
        let tmp = self.file.with_extension("tmp");
        *last = (fs::write(&tmp, t).is_ok() && fs::rename(&tmp, &self.file).is_ok()).then_some(sum);
    }
    pub fn exit(&self) -> ! {
        let busy = !self.jobs.lock().unwrap().is_empty();
        self.stop_all();
        self.save();
        if busy {
            // helpers a download started are closed by its own thread
            std::thread::sleep(Duration::from_millis(600));
        }
        std::process::exit(0)
    }
    pub fn part(&self, id: u64) -> PathBuf {
        self.state().options.temp.join(format!("{id}.part"))
    }

    pub fn add(&self, mut i: Item) -> u64 {
        let mut s = self.state();
        i.id = s.next_id;
        s.next_id += 1;
        i.added = now();
        if i.name.is_empty() {
            i.name = name_from_url(&i.url);
            i.auto_name = true;
        }
        i.name = clean_name(&i.name);
        if i.dir.as_os_str().is_empty() {
            i.category = s.options.category_for(&i.name, &i.url);
            i.dir = s.options.dir_for(&i.category);
        }
        let id = i.id;
        s.items.push(i);
        drop(s);
        self.save();
        id
    }

    pub fn start(self: &Arc<Self>, id: u64) {
        if self.demo {
            return;
        }
        let mut s = self.state();
        if self.quota_hit(&s) {
            let mut h = self.held.lock().unwrap();
            if !h.contains(&id) {
                h.push(id);
            }
            drop(h);
            let warn = s.options.quota_warn;
            drop(s);
            if warn {
                self.push(Ev::Note("The download limit is reached. Downloads continue when the limit period ends.".into()));
            }
            return;
        }
        let Some(i) = s.item(id) else { return };
        if i.status == Status::Complete {
            return;
        }
        let mut jobs = self.jobs.lock().unwrap();
        if jobs.contains_key(&id) {
            return;
        }
        i.status = Status::Running;
        i.last_try = now();
        i.error.clear();
        let job = Arc::new(Job {
            cancel: AtomicBool::new(false),
            live: Mutex::new(Live { msg: "Connecting...".into(), ..Default::default() }),
            lim: Limiter::new(i.limit_kb * 1024),
            bytes: AtomicU64::new(0),
            speed: AtomicU64::new(0),
            seen: AtomicU64::new(0),
        });
        jobs.insert(id, job.clone());
        drop(jobs);
        drop(s);
        let e = self.clone();
        std::thread::spawn(move || {
            let mut end = e.run(id, &job);
            for _ in 0..2 {
                if !matches!(end, End::Restart) {
                    break;
                }
                if let Some(i) = e.state().item(id) {
                    i.reset();
                    i.status = Status::Running;
                }
                *job.live.lock().unwrap() = Live { msg: "Starting again...".into(), ..Default::default() };
                end = e.run(id, &job);
            }
            e.finish(id, &job, end);
        });
    }

    pub fn stop(&self, id: u64) {
        let mut s = self.state();
        let Some(job) = self.jobs.lock().unwrap().remove(&id) else {
            self.held.lock().unwrap().retain(|x| *x != id);
            return;
        };
        // under the live lock no worker can be mid-write
        let live = job.live.lock().unwrap();
        job.cancel.store(true, Ordering::SeqCst);
        if let Some(i) = s.item(id) {
            copy_progress(i, &live);
            if i.status == Status::Running {
                i.status = Status::Paused;
            }
        }
    }
    pub fn stop_all(&self) {
        for q in &mut self.state().queues {
            q.running = false;
        }
        let ids: Vec<u64> = self.jobs.lock().unwrap().keys().copied().collect();
        for i in ids {
            self.stop(i);
        }
        self.held.lock().unwrap().clear();
    }
    pub fn remove(&self, id: u64, delete_file: bool) {
        self.stop(id);
        let part = self.part(id);
        let mut s = self.state();
        if let Some(p) = s.items.iter().position(|i| i.id == id) {
            let i = s.items.remove(p);
            let _ = fs::remove_file(part);
            let _ = fs::remove_dir_all(crate::video::folder(&s.options, id));
            if delete_file && i.status == Status::Complete {
                let _ = fs::remove_file(i.path());
            }
        }
    }
    pub fn redownload(self: &Arc<Self>, id: u64) {
        self.stop(id);
        if let Some(i) = self.state().item(id) {
            i.reset();
        }
        self.start(id);
    }

    fn finish(&self, id: u64, job: &Arc<Job>, end: End) {
        let mut s = self.state();
        {
            let mut jobs = self.jobs.lock().unwrap();
            match jobs.get(&id) {
                Some(j) if Arc::ptr_eq(j, job) => {
                    jobs.remove(&id);
                }
                _ => return, // paused, removed or replaced meanwhile
            }
        }
        job.cancel.store(true, Ordering::SeqCst);
        let o = s.options.clone();
        let Some(i) = s.item(id) else { return };
        let mut after = (false, false);
        let ev = match end {
            End::Done => {
                i.status = Status::Complete;
                i.error.clear();
                after = (i.exit_after, i.shutdown_after);
                Ev::Complete(id)
            }
            End::Stopped => {
                i.status = Status::Paused;
                return;
            }
            End::Restart => {
                i.status = Status::Error;
                i.error = "The file changes on the server all the time.".into();
                Ev::Failed
            }
            End::Error(m) => {
                i.status = Status::Error;
                i.error = m;
                i.tries += 1;
                Ev::Failed
            }
        };
        let (path, name) = (i.path(), i.name.clone());
        drop(s);
        match &ev {
            Ev::Complete(_) => {
                if o.sound_done_on {
                    let f = o.sound_done.clone();
                    std::thread::spawn(move || platform::sound(&f));
                }
                if !o.virus_exe.is_empty() && ext_in(&name, &o.virus_exts) {
                    let _ = std::process::Command::new(&o.virus_exe).args(o.virus_args.split_whitespace()).arg(&path).spawn();
                }
            }
            _ => {
                if o.sound_fail_on {
                    let f = o.sound_fail.clone();
                    std::thread::spawn(move || platform::sound(&f));
                }
            }
        }
        self.save();
        self.push(ev);
        if after.1 {
            platform::shutdown();
        }
        if after.0 {
            self.exit();
        }
    }

    fn run(self: &Arc<Self>, id: u64, job: &Arc<Job>) -> End {
        let (item, o) = {
            let s = self.state();
            match s.get(id) {
                Some(i) => (i.clone(), s.options.clone()),
                None => return End::Stopped,
            }
        };
        if let Some(p) = crate::video::parse(&item.url) {
            return self.run_video(id, job, &o, &p);
        }
        let part = o.temp.join(format!("{id}.part"));
        if let Err(e) = fs::create_dir_all(&o.temp) {
            return End::Error(format!("Pelican Down cannot use the temporary folder. {e}"));
        }
        let mut client = match net::client(&o) {
            Ok(c) => c,
            Err(e) => return End::Error(e),
        };
        let req = net::Req::from_item(&item, &o);
        if net::is_hls(&item.url, "") {
            return self.run_hls(job, &o, &client, &req, &part, &item);
        }
        if net::is_dash(&item.url, "") && crate::video::helper() {
            return self.run_list(id, job, &o, &item);
        }
        let fresh = item.segs.is_empty() || !item.resumable || !part.exists();
        let mut first: Option<net::Opened> = None;
        let check;
        if fresh {
            let mut tries = 0;
            let mut tried_system = false;
            let op = loop {
                if job.cancel.load(Ordering::Relaxed) {
                    return End::Stopped;
                }
                match net::open(&client, &req, 0, None, "") {
                    Ok(x) => break x,
                    Err(net::NetErr::Retry(m)) if tries < o.retries.min(5) => {
                        tries += 1;
                        job.live.lock().unwrap().msg = format!("{m} Try {tries}.");
                        nap(job, 2000);
                    }
                    // a link from the browser may need the proxy the browser uses
                    Err(net::NetErr::Retry(_)) if o.proxy_retry && o.proxy != ProxyMode::System && !item.user_agent.is_empty() && !tried_system => {
                        tried_system = true;
                        match net::client(&Options { proxy: ProxyMode::System, ..o.clone() }) {
                            Ok(c) => client = c,
                            Err(e) => return End::Error(e),
                        }
                    }
                    Err(e) => return End::Error(e.text()),
                }
            };
            if net::is_hls(&item.url, &op.ctype) {
                return self.run_hls(job, &o, &client, &req, &part, &Item { hls_index: 0, done: 0, ..item });
            }
            if net::is_dash("", &op.ctype) && crate::video::helper() {
                drop(op);
                return self.run_list(id, job, &o, &item);
            }
            let f = match fs::File::create(&part) {
                Ok(f) => f,
                Err(e) => return End::Error(format!("Pelican Down cannot write the temporary file. {e}")),
            };
            if let Some(n) = op.size {
                if let Err(e) = f.set_len(n) {
                    return End::Error(format!("The disk is full. {e}"));
                }
            }
            check = if op.etag.is_empty() { op.modified.clone() } else { op.etag.clone() };
            let seg = Seg { start: 0, pos: 0, end: op.size.unwrap_or(u64::MAX), busy: false };
            {
                let mut s = self.state();
                let opts = s.options.clone();
                let Some(i) = s.item(id) else { return End::Stopped };
                i.size = op.size;
                i.resumable = op.ranged;
                i.etag = op.etag.clone();
                i.modified = op.modified.clone();
                if i.auto_name {
                    if let Some(n) = &op.name {
                        let keep_dir = i.dir != opts.dir_for(&i.category);
                        i.name = clean_name(n);
                        if !keep_dir {
                            i.category = opts.category_for(&i.name, &i.url);
                            i.dir = opts.dir_for(&i.category);
                        }
                    }
                    i.auto_name = false;
                }
            }
            let mut l = job.live.lock().unwrap();
            l.segs = vec![seg];
            l.size = op.size;
            l.resumable = op.ranged;
            first = Some(op);
        } else {
            check = if item.etag.is_empty() { if o.ignore_modified { String::new() } else { item.modified.clone() } } else { item.etag.clone() };
            let mut l = job.live.lock().unwrap();
            l.segs = item.segs.clone();
            l.size = item.size;
            l.resumable = true;
        }
        let max = o.conns_for(&item.url);
        {
            let mut l = job.live.lock().unwrap();
            l.target = if l.resumable { max } else { 1 };
            l.msg = "Receiving...".into();
        }
        let sh = Arc::new(Shared { job: job.clone(), e: self.clone(), client, req, part: part.clone(), check });
        let mut fails = 0u32;
        let mut last_bytes = 0u64;
        loop {
            if job.cancel.load(Ordering::Relaxed) {
                return End::Stopped;
            }
            let now_bytes = job.bytes.load(Ordering::Relaxed);
            let mut spawn: Vec<(usize, Option<net::Opened>)> = vec![];
            let mut pause = 0;
            {
                let mut l = job.live.lock().unwrap();
                if l.changed {
                    // every worker must be gone before the pieces are laid out again
                    if l.conns.iter().any(|c| c.on) {
                        drop(l);
                        nap(job, 100);
                        continue;
                    }
                    return End::Restart;
                }
                if l.segs.iter().all(|s| s.pos >= s.end) {
                    break;
                }
                if now_bytes > last_bytes {
                    fails = 0;
                    last_bytes = now_bytes;
                }
                let alive = l.conns.iter().filter(|c| c.on).count();
                if alive == 0 && !l.err.is_empty() {
                    let err = std::mem::take(&mut l.err);
                    if l.fatal || fails >= o.retries {
                        return End::Error(err);
                    }
                    if !l.resumable {
                        // nothing to continue from
                        if fails >= o.retries.min(3) {
                            return End::Error(err);
                        }
                        if let Some(s) = l.segs.first_mut() {
                            s.pos = 0;
                        }
                    }
                    fails += 1;
                    l.target = if l.resumable { max } else { 1 };
                    l.msg = format!("{err} Try {fails}.");
                    pause = (1000 * fails as u64).min(10_000);
                } else {
                    // add connections gradually, one per pass
                    let n = if first.is_some() { 1 } else { l.target.saturating_sub(alive) };
                    for _ in 0..n {
                        if let Some(si) = claim(&mut l.segs) {
                            let c = l.conns.iter().position(|c| !c.on).unwrap_or_else(|| {
                                l.conns.push(Conn { got: 0, info: String::new(), on: false });
                                l.conns.len() - 1
                            });
                            l.conns[c] = Conn { got: l.conns[c].got, info: "Connecting...".into(), on: true };
                            spawn.push((si << 16 | c, first.take()));
                        }
                    }
                    if l.msg != RECEIVING && now_bytes > 0 && alive > 0 {
                        l.msg = "Receiving...".into();
                    }
                }
            }
            for (k, op) in spawn {
                let sh = sh.clone();
                std::thread::spawn(move || sh.worker(k >> 16, k & 0xffff, op));
            }
            nap(job, if pause > 0 { pause } else { 100 });
        }
        {
            // a file of unknown size: its length is what arrived (lock order: state, then live)
            let mut s = self.state();
            let l = job.live.lock().unwrap();
            if job.cancel.load(Ordering::SeqCst) {
                return End::Stopped;
            }
            if let Some(i) = s.item(id) {
                let n: u64 = l.segs.iter().map(|s| s.pos - s.start).sum();
                i.size = Some(n);
                i.done = n;
                i.segs.clear();
            }
        }
        job.live.lock().unwrap().msg = "Joining parts...".into();
        self.place(id, job, &part, &o)
    }

    /// Moves the finished temporary file to its folder.
    fn place(&self, id: u64, job: &Job, part: &Path, o: &Options) -> End {
        let Some((dir, name, modified)) = self.state().get(id).map(|i| (i.dir.clone(), i.name.clone(), i.modified.clone())) else {
            return End::Stopped;
        };
        if job.cancel.load(Ordering::Relaxed) {
            return End::Stopped;
        }
        if let Err(e) = fs::create_dir_all(&dir) {
            return End::Error(format!("Pelican Down cannot make the folder. {e}"));
        }
        let mut name = name;
        if o.duplicate != 1 {
            name = reserve_name(&dir, &name);
        }
        let dst = dir.join(&name);
        if fs::rename(part, &dst).is_err() {
            if let Err(e) = fs::copy(part, &dst) {
                if o.duplicate != 1 {
                    let _ = fs::remove_file(&dst); // only the name held above
                }
                return End::Error(format!("Pelican Down cannot save the file. {e}"));
            }
            let _ = fs::remove_file(part);
        }
        platform::mark_from_web(&dst);
        if o.server_time {
            if let Ok(t) = chrono::DateTime::parse_from_rfc2822(&modified) {
                if let Ok(f) = OpenOptions::new().write(true).open(&dst) {
                    let _ = f.set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(t.timestamp().max(0) as u64));
                }
            }
        }
        if let Some(i) = self.state().item(id) {
            i.name = name;
        }
        End::Done
    }

    /// A video list: the helper joins what can't simply be put one after the other.
    fn run_list(&self, id: u64, job: &Arc<Job>, o: &Options, item: &Item) -> End {
        if !crate::video::helper() {
            return End::Error(net::NetErr::Helper.text());
        }
        self.run_video(id, job, o, &crate::video::whole(&item.url, &item.referer))
    }
    fn run_video(&self, id: u64, job: &Arc<Job>, o: &Options, p: &crate::video::Pick) -> End {
        {
            let mut l = job.live.lock().unwrap();
            l.resumable = true;
            l.msg = "Reading the page...".into();
            l.conns = vec![Conn { got: 0, info: "Receiving...".into(), on: true }];
        }
        if let Some(i) = self.state().item(id) {
            i.resumable = true;
            i.auto_name = false;
        }
        let dir = crate::video::folder(o, id);
        let (a, b) = (self.global.rate.load(Ordering::Relaxed), job.lim.rate.load(Ordering::Relaxed));
        let rate = if a == 0 || b == 0 { a.max(b) } else { a.min(b) };
        let got = crate::video::fetch(o, p, &dir, rate, &job.cancel, |new, all, whole| {
            job.bytes.fetch_add(new, Ordering::Relaxed);
            {
                let mut s = self.state();
                if job.cancel.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(i) = s.item(id) {
                    i.size = whole;
                }
            }
            let mut l = job.live.lock().unwrap();
            l.msg = "Receiving...".into();
            l.size = whole;
            l.segs = vec![Seg { start: 0, pos: all, end: whole.unwrap_or(u64::MAX), busy: true }];
            l.conns[0].got = all;
        });
        match got {
            crate::video::Got::Stopped => End::Stopped,
            crate::video::Got::Failed(m) => End::Error(m),
            crate::video::Got::File(f) => {
                let n = fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                let ext = f.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                if let Some(i) = self.state().item(id) {
                    // subtitles and unusual videos can come as another type
                    let stem = i.name.rsplit_once('.').map(|x| x.0.to_string()).unwrap_or(i.name.clone());
                    if !ext.is_empty() {
                        i.name = format!("{stem}.{ext}");
                    }
                    i.size = Some(n);
                    i.done = n;
                    i.segs.clear();
                }
                job.live.lock().unwrap().segs.clear();
                let r = self.place(id, job, &f, o);
                if matches!(r, End::Done) {
                    let _ = fs::remove_dir_all(&dir);
                }
                r
            }
        }
    }

    fn run_hls(&self, job: &Arc<Job>, o: &Options, client: &reqwest::blocking::Client, req: &net::Req, part: &Path, item: &Item) -> End {
        let (id, from, done) = (item.id, item.hls_index, item.done);
        let (parts, mp4) = match net::hls_parts(client, req) {
            Ok(p) => p,
            Err(net::NetErr::Helper) => return self.run_list(id, job, o, item),
            Err(e) => return End::Error(e.text()),
        };
        // continue only when the saved part really is as long as recorded
        let have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
        let (mut at, mut done) = if from > 0 && from <= parts.len() && have >= done { (from, done) } else { (0, 0) };
        let mut f = match OpenOptions::new().create(true).truncate(false).write(true).open(part) {
            Ok(f) => f,
            Err(e) => return End::Error(format!("Pelican Down cannot write the temporary file. {e}")),
        };
        if f.set_len(done).is_err() || f.seek(SeekFrom::Start(done)).is_err() {
            return End::Error("Pelican Down cannot write the temporary file.".into());
        }
        if let Some(i) = self.state().item(id) {
            let stem = i.name.rsplit_once('.').map(|x| x.0.to_string()).unwrap_or(i.name.clone());
            i.name = format!("{stem}.{}", if mp4 { "mp4" } else { "ts" });
            i.auto_name = false;
            i.resumable = true;
            i.size = None;
        }
        let n = o.conns_for(&req.url).min(8);
        while at < parts.len() {
            let batch = &parts[at..(at + n).min(parts.len())];
            {
                let mut l = job.live.lock().unwrap();
                l.resumable = true;
                l.hls = Some((at, parts.len()));
                l.msg = format!("Part {} of {}", at + 1, parts.len());
                l.segs = vec![Seg { start: 0, pos: done, end: u64::MAX, busy: true }];
                l.conns = batch.iter().map(|_| Conn { got: 0, info: "Receiving...".into(), on: true }).collect();
            }
            let res: Vec<Result<Vec<u8>, String>> = std::thread::scope(|sc| {
                let hs: Vec<_> = batch
                    .iter()
                    .map(|u| {
                        sc.spawn(move || {
                            let mut last = String::new();
                            for t in 0..=o.retries.min(5) {
                                if job.cancel.load(Ordering::Relaxed) {
                                    return Err("stopped".to_string());
                                }
                                match net::fetch(client, req, u, 1 << 30) {
                                    Ok((v, _, _)) => {
                                        for c in v.chunks(16384) {
                                            self.global.wait(c.len() as u64, &job.cancel);
                                            job.lim.wait(c.len() as u64, &job.cancel);
                                            job.bytes.fetch_add(c.len() as u64, Ordering::Relaxed);
                                        }
                                        return Ok(v);
                                    }
                                    Err(net::NetErr::Fatal(m)) => return Err(m),
                                    Err(e) => last = e.text(),
                                }
                                nap(job, 500 * (t as u64 + 1));
                            }
                            Err(last)
                        })
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("The download failed.".into()))).collect()
            });
            for r in res {
                let v = match r {
                    Ok(v) => v,
                    Err(m) => return if job.cancel.load(Ordering::Relaxed) { End::Stopped } else { End::Error(m) },
                };
                let mut l = job.live.lock().unwrap();
                if job.cancel.load(Ordering::SeqCst) {
                    return End::Stopped;
                }
                if let Err(e) = f.write_all(&v) {
                    return End::Error(format!("Pelican Down cannot write to the disk. {e}"));
                }
                done += v.len() as u64;
                at += 1;
                l.hls = Some((at, parts.len()));
                l.segs[0].pos = done;
            }
        }
        drop(f);
        if let Some(i) = self.state().item(id) {
            i.size = Some(done);
            i.done = done;
            i.segs.clear();
        }
        self.place(id, job, part, o)
    }

    fn tick(self: &Arc<Self>, dt: f64) {
        let mut s = self.state();
        let jobs: Vec<(u64, Arc<Job>)> = self.jobs.lock().unwrap().iter().map(|(k, v)| (*k, v.clone())).collect();
        let mut got = 0;
        for (id, j) in &jobs {
            let b = j.bytes.load(Ordering::Relaxed);
            let d = b - j.seen.swap(b, Ordering::Relaxed).min(b);
            got += d;
            let inst = d as f64 / dt;
            let old = j.speed.load(Ordering::Relaxed) as f64;
            j.speed.store(if old == 0.0 { inst } else { old * 0.7 + inst * 0.3 } as u64, Ordering::Relaxed);
            let l = j.live.lock().unwrap();
            if let Some(i) = s.item(*id) {
                copy_progress(i, &l);
            }
        }
        let mut stop = vec![];
        let mut resume = vec![];
        if s.options.quota_on {
            if now() - s.quota_from >= s.options.quota_hours.max(1) as i64 * 3600 {
                s.quota_from = now();
                s.quota_used = 0;
            }
            s.quota_used += got;
            if self.quota_hit(&s) {
                stop = jobs.iter().map(|j| j.0).collect();
            }
        }
        if !self.quota_hit(&s) {
            resume = std::mem::take(&mut *self.held.lock().unwrap());
        }
        drop(s);
        for id in stop {
            self.stop(id);
            self.held.lock().unwrap().push(id);
        }
        for id in resume {
            self.start(id);
        }
        if !jobs.is_empty() {
            self.repaint();
        }
    }
    fn quota_hit(&self, s: &State) -> bool {
        s.options.quota_on && s.quota_used >= s.options.quota_mb << 20 && now() - s.quota_from < s.options.quota_hours.max(1) as i64 * 3600
    }

    pub fn start_queue(self: &Arc<Self>, name: &str) {
        let mut sync = vec![];
        let mut dial = None;
        {
            let mut s = self.state();
            if s.options.sound_start_on {
                let f = s.options.sound_start.clone();
                std::thread::spawn(move || platform::sound(&f));
            }
            if s.options.dial_on && !s.options.dial_entry.is_empty() {
                dial = Some((s.options.dial_entry.clone(), s.options.dial_user.clone(), s.options.dial_pass.0.clone(), s.options.redial, s.options.redial_wait));
            }
            let mut is_sync = false;
            for q in &mut s.queues {
                if q.name == name {
                    q.running = true;
                    q.last_run = now();
                    is_sync = q.sync;
                }
            }
            for i in &mut s.items {
                if i.queue.as_deref() == Some(name) {
                    i.tries = 0;
                    if is_sync && i.status == Status::Complete {
                        sync.push(i.id);
                    }
                }
            }
        }
        if let Some((a, b, c, n, w)) = dial {
            std::thread::spawn(move || platform::dial(&a, &b, &c, n, w));
        }
        if !sync.is_empty() {
            let e = self.clone();
            std::thread::spawn(move || e.sync_check(sync));
        }
    }
    /// Files of a synchronization queue are fetched again when they changed on the server.
    fn sync_check(self: Arc<Self>, ids: Vec<u64>) {
        let o = self.opts();
        let Ok(c) = net::client(&o) else { return };
        for id in ids {
            let Some(i) = self.state().get(id).cloned() else { continue };
            if crate::video::parse(&i.url).is_some() {
                continue;
            }
            if let Ok(op) = net::open(&c, &net::Req::from_item(&i, &o), 0, None, "") {
                if op.size != i.size || op.etag != i.etag || op.modified != i.modified {
                    if let Some(i) = self.state().item(id) {
                        i.reset();
                        i.tries = 0;
                    }
                    if let Some(q) = self.state().queues.iter_mut().find(|q| Some(&q.name) == i.queue.as_ref()) {
                        q.running = true;
                    }
                }
            }
        }
    }
    pub fn stop_queue(&self, name: &str) {
        let ids: Vec<u64> = {
            let mut s = self.state();
            for q in &mut s.queues {
                if q.name == name {
                    q.running = false;
                }
            }
            s.items.iter().filter(|i| i.queue.as_deref() == Some(name)).map(|i| i.id).collect()
        };
        for id in ids {
            self.stop(id);
        }
    }

    fn scheduler(self: &Arc<Self>) {
        use chrono::{Datelike, Timelike};
        let t = chrono::Local::now();
        let hm = format!("{:02}:{:02}", t.hour(), t.minute());
        let today = t.format("%Y-%m-%d").to_string();
        let minute = t.timestamp() / 60;
        let mut start = vec![];
        let mut stop = vec![];
        let mut go = vec![];
        let mut done = vec![];
        {
            let mut s = self.state();
            let State { items, queues, .. } = &mut *s;
            for q in queues {
                if q.sched && q.last_minute != minute {
                    q.last_minute = minute;
                    let day_ok = if q.daily { q.days[t.weekday().num_days_from_sunday() as usize] } else { q.once == today };
                    if q.start_on && day_ok && q.start == hm {
                        start.push(q.name.clone());
                    }
                    if q.stop_on && q.stop == hm {
                        stop.push(q.name.clone());
                    }
                    if q.repeat_on && day_ok && q.last_run > 0 && !q.running && now() - q.last_run >= q.repeat_hours.max(1) as i64 * 3600 {
                        start.push(q.name.clone());
                    }
                }
                if q.running {
                    let mine: Vec<&Item> = items.iter().filter(|i| i.queue.as_ref() == Some(&q.name)).collect();
                    let active = mine.iter().filter(|i| i.status == Status::Running).count();
                    let wait: Vec<u64> = mine
                        .iter()
                        .filter(|i| i.status == Status::Paused || (i.status == Status::Error && i.tries <= q.retries))
                        .map(|i| i.id)
                        .collect();
                    go.extend(wait.iter().take(q.max_active.max(1).saturating_sub(active)));
                    if active == 0 && wait.is_empty() {
                        q.running = false;
                        done.push(q.clone());
                    }
                }
            }
        }
        // a download held back by the period limit isn't asked for again and again
        let held = self.held.lock().unwrap().clone();
        for n in stop {
            self.stop_queue(&n);
        }
        for n in start {
            self.start_queue(&n);
        }
        for id in go {
            if !held.contains(&id) {
                self.start(id);
            }
        }
        for q in done {
            let sound = {
                let o = &self.state().options;
                o.sound_queue_on.then(|| o.sound_queue.clone())
            };
            if let Some(f) = sound {
                std::thread::spawn(move || platform::sound(&f));
            }
            if !q.open_file.is_empty() {
                platform::open(Path::new(&q.open_file));
            }
            if q.hangup {
                platform::hang_up();
            }
            if q.shutdown {
                self.save();
                platform::shutdown();
                self.push(Ev::Note("The queue is done. The computer shuts down in one minute. To stop this, select Help, Cancel shutdown.".into()));
            }
            if q.exit {
                self.exit();
            }
        }
    }
}

impl Job {
    pub fn for_demo(speed: u64, live: Live) -> Job {
        Job { cancel: AtomicBool::new(false), live: Mutex::new(live), lim: Limiter::new(0), bytes: AtomicU64::new(0), speed: AtomicU64::new(speed), seen: AtomicU64::new(0) }
    }
}

struct Shared {
    job: Arc<Job>,
    e: Arc<Engine>,
    client: reqwest::blocking::Client,
    req: net::Req,
    part: PathBuf,
    check: String,
}
impl Shared {
    /// Downloads piece after piece until there is nothing left to help with.
    fn worker(&self, mut si: usize, c: usize, mut first: Option<net::Opened>) {
        loop {
            let r = self.piece(si, c, first.take());
            let mut l = self.job.live.lock().unwrap();
            if let Some(s) = l.segs.get_mut(si) {
                s.busy = false;
            }
            match r {
                Ok(()) => {
                    if self.job.cancel.load(Ordering::Relaxed) || l.changed {
                        break;
                    }
                    match claim(&mut l.segs).filter(|_| l.resumable) {
                        Some(n) => si = n,
                        None => {
                            l.conns[c].info = "Finished".into();
                            l.conns[c].on = false;
                            return;
                        }
                    }
                }
                Err(e) => {
                    let m = e.text();
                    let others = l.conns.iter().enumerate().filter(|(k, x)| *k != c && x.on).count();
                    if let net::NetErr::Changed = e {
                        l.changed = true;
                    }
                    if others == 0 {
                        l.fatal = matches!(e, net::NetErr::Fatal(_));
                    } else {
                        // the server allows fewer connections: keep those that work
                        l.target = others.max(1);
                    }
                    l.err = m.clone();
                    if l.conns.len() > c {
                        l.conns[c].info = m;
                    }
                    break;
                }
            }
        }
        let mut l = self.job.live.lock().unwrap();
        if l.conns.len() > c {
            l.conns[c].on = false;
        }
    }

    fn piece(&self, si: usize, c: usize, first: Option<net::Opened>) -> Result<(), net::NetErr> {
        let (pos, end) = {
            let l = self.job.live.lock().unwrap();
            let Some(s) = l.segs.get(si) else { return Ok(()) };
            (s.pos, s.end)
        };
        let mut op = match first {
            Some(o) => o,
            None => net::open(&self.client, &self.req, pos, (end != u64::MAX).then_some(end), &self.check)?,
        };
        let io = |e: std::io::Error| net::NetErr::Fatal(format!("Pelican Down cannot write to the disk. {e}"));
        let mut f = OpenOptions::new().write(true).open(&self.part).map_err(io)?;
        f.seek(SeekFrom::Start(pos)).map_err(io)?;
        let mut buf = vec![0u8; 65536];
        loop {
            let want = match (self.e.global.rate.load(Ordering::Relaxed), self.job.lim.rate.load(Ordering::Relaxed)) {
                (0, 0) => buf.len(),
                (a, 0) | (0, a) => (a / 8).clamp(512, 65536) as usize,
                (a, b) => (a.min(b) / 8).clamp(512, 65536) as usize,
            };
            let n = match op.body.read(&mut buf[..want]) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(net::NetErr::Retry(format!("The connection stopped. {e}"))),
            };
            {
                let mut l = self.job.live.lock().unwrap();
                if self.job.cancel.load(Ordering::SeqCst) || l.changed {
                    return Ok(());
                }
                let open_end = l.size.is_none();
                let Some(s) = l.segs.get_mut(si) else { return Ok(()) };
                if n == 0 {
                    if open_end && s.end == u64::MAX {
                        s.end = s.pos;
                        return Ok(());
                    }
                    return if s.pos >= s.end { Ok(()) } else { Err(net::NetErr::Retry("The connection stopped too early.".into())) };
                }
                let k = (n as u64).min(s.end - s.pos);
                f.write_all(&buf[..k as usize]).map_err(io)?;
                s.pos += k;
                let full = s.pos >= s.end;
                self.job.bytes.fetch_add(k, Ordering::Relaxed);
                if let Some(x) = l.conns.get_mut(c) {
                    x.got += k;
                    if x.info != RECEIVING {
                        x.info = RECEIVING.into();
                    }
                }
                if full {
                    return Ok(());
                }
            }
            self.e.global.wait(n as u64, &self.job.cancel);
            self.job.lim.wait(n as u64, &self.job.cancel);
        }
    }
}

const RECEIVING: &str = "Receiving...";
const MIN_SPLIT: u64 = 512 * 1024;
/// Takes a waiting piece, or the second half of the biggest piece being fetched.
fn claim(segs: &mut Vec<Seg>) -> Option<usize> {
    if let Some(i) = segs.iter().position(|s| !s.busy && s.pos < s.end) {
        segs[i].busy = true;
        return Some(i);
    }
    let (i, left) = segs.iter().enumerate().filter(|(_, s)| s.end != u64::MAX).map(|(i, s)| (i, s.end.saturating_sub(s.pos))).max_by_key(|x| x.1)?;
    if left < MIN_SPLIT {
        return None;
    }
    let mid = segs[i].pos + left / 2;
    let end = segs[i].end;
    segs[i].end = mid;
    segs.push(Seg { start: mid, pos: mid, end, busy: true });
    Some(segs.len() - 1)
}

fn copy_progress(i: &mut Item, l: &Live) {
    if let Some((at, _)) = l.hls {
        i.hls_index = at;
        i.done = l.segs.first().map(|s| s.pos).unwrap_or(0);
        return;
    }
    if l.segs.is_empty() {
        return;
    }
    i.segs = l.segs.iter().map(|s| Seg { busy: false, ..s.clone() }).collect();
    i.done = l.segs.iter().map(|s| s.pos - s.start).sum();
    if l.size.is_none() {
        // can't continue a download of unknown length
        i.segs.clear();
    }
}

fn nap(job: &Job, ms: u64) {
    let until = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < until && !job.cancel.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(ms.min(50)));
    }
}

/// Picks a free name and holds it with an empty file, so two downloads never share one.
fn reserve_name(dir: &Path, name: &str) -> String {
    let (stem, ext) = name.rsplit_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((name.to_string(), String::new()));
    let mut out = name.to_string();
    for n in 2..100_000 {
        match OpenOptions::new().write(true).create_new(true).open(dir.join(&out)) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => out = format!("{stem}_{n}{ext}"),
            _ => break,
        }
    }
    out
}
#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
