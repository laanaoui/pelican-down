//! Every window other than the main one.
use crate::engine::{Engine, Incoming, Job};
use crate::model::Options;
use crate::ui::App;
use crate::{grabber, model::*, net, platform};
use eframe::egui::{self, *};
use egui_extras::{Column, TableBuilder};
use std::path::PathBuf;
use std::sync::{atomic::Ordering, Arc, Mutex};

#[path = "dialogs_more.rs"]
mod more;
#[path = "options_ui.rs"]
mod options_ui;
pub use more::refresh_addon;

type Slot<T> = Arc<Mutex<Option<T>>>;

pub struct Dialog {
    pub id: u64,
    pub kind: Kind,
    pub open: bool,
    pub focus: bool,
}
pub struct Probe {
    size: Option<u64>,
    name: Option<String>,
    resumable: bool,
}
pub struct InfoD {
    item: Item,
    probe: Slot<Result<Probe, String>>,
    state: Option<Result<Probe, String>>,
    typed_name: bool,
    remember: bool,
    later: bool,
    queue: String,
    hangup: bool,
    front: bool,
}
pub struct BatchD {
    url: String,
    letters: bool,
    from: String,
    to: String,
    width: usize,
    auth: bool,
    user: String,
    pass: String,
}
pub struct LinksD {
    rows: Vec<(String, bool)>,
    queue: String,
    cat: String,
    start: bool,
    ext: String,
    user: String,
    pass: String,
}
pub struct ProgD {
    pub id: u64,
    tab: usize,
    details: bool,
}
pub struct OptD {
    o: Options,
    tab: usize,
    cat: usize,
    row: Option<usize>,
    sub: Option<options_ui::Sub>,
}
pub struct SchedD {
    qs: Vec<Queue>,
    sel: usize,
    tab: usize,
    newq: Option<String>,
    row: Option<usize>,
    removed: Vec<String>,
}
pub struct GrabD {
    p: GrabProject,
    at: Option<usize>,
    step: usize,
    crawl: Option<Arc<grabber::Crawl>>,
    queue: String,
    auth: bool,
    adv: bool,
}
pub enum Kind {
    Add { url: String, auth: bool, user: String, pass: String },
    Info(Box<InfoD>),
    Dup(u64, Box<Incoming>),
    Batch(BatchD),
    Links(LinksD),
    Progress(ProgD),
    Complete(u64),
    Props(Box<Item>),
    Options(Box<OptD>),
    Scheduler(SchedD),
    Grab(Box<GrabD>),
    Zip(Slot<Result<Vec<(String, u64)>, String>>),
    Find,
    Columns,
    Speed(u64),
    Delete(Vec<u64>, bool),
    Note(String),
    Addon,
    About,
}
impl Kind {
    pub fn key(&self) -> String {
        match self {
            Kind::Add { .. } => "add".into(),
            Kind::Info(i) => format!("info{}", i.item.url),
            Kind::Dup(i, _) => format!("dup{i}"),
            Kind::Batch(_) => "batch".into(),
            Kind::Links(_) => "links".into(),
            Kind::Progress(p) => format!("prog{}", p.id),
            Kind::Complete(i) => format!("done{i}"),
            Kind::Props(i) => format!("props{}", i.id),
            Kind::Options(_) => "options".into(),
            Kind::Scheduler(_) => "sched".into(),
            Kind::Grab(_) => "grab".into(),
            Kind::Zip(_) => "zip".into(),
            Kind::Find => "find".into(),
            Kind::Columns => "cols".into(),
            Kind::Speed(_) => "speed".into(),
            Kind::Delete(..) => "delete".into(),
            Kind::Note(s) => format!("note{s}"),
            Kind::Addon => "addon".into(),
            Kind::About => "about".into(),
        }
    }
    pub fn add_url(u: &str) -> Kind {
        Kind::Add { url: u.into(), auth: false, user: String::new(), pass: String::new() }
    }
    pub fn batch() -> Kind {
        Kind::Batch(BatchD { url: String::new(), letters: false, from: "0".into(), to: "100".into(), width: 2, auth: false, user: String::new(), pass: String::new() })
    }
    pub fn links(l: Vec<String>) -> Kind {
        Kind::Links(LinksD { rows: l.into_iter().map(|u| (u, true)).collect(), queue: String::new(), cat: "Automatic".into(), start: true, ext: String::new(), user: String::new(), pass: String::new() })
    }
    pub fn progress(id: u64) -> Kind {
        Kind::Progress(ProgD { id, tab: 0, details: true })
    }
    pub fn props(i: Item) -> Kind {
        Kind::Props(Box::new(i))
    }
    pub fn options(o: Options) -> Kind {
        Kind::Options(Box::new(OptD { o, tab: 0, cat: 0, row: None, sub: None }))
    }
    pub fn scheduler(qs: Vec<Queue>) -> Kind {
        Kind::Scheduler(SchedD { qs, sel: 0, tab: 0, newq: None, row: None, removed: vec![] })
    }
    pub fn grab(p: GrabProject, at: Option<usize>) -> Kind {
        Kind::Grab(Box::new(GrabD { p, at, step: 0, crawl: None, queue: String::new(), auth: false, adv: false }))
    }
    pub fn zip(r: net::Req, o: Options, e: &Arc<Engine>) -> Kind {
        let s: Slot<Result<Vec<(String, u64)>, String>> = Default::default();
        let (s2, e) = (s.clone(), e.clone());
        std::thread::spawn(move || {
            let v = net::client(&o).and_then(|c| net::zip_list(&c, &r));
            *s2.lock().unwrap() = Some(v);
            e.repaint();
        });
        Kind::Zip(s)
    }
}
pub fn net_req(i: &Item, o: &Options) -> net::Req {
    net::Req::from_item(i, o)
}

fn field(ui: &mut Ui, label: &str, s: &mut String) -> Response {
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 20.0], Label::new(label));
        ui.add(TextEdit::singleline(s).desired_width(f32::INFINITY))
    })
    .inner
}
fn secret(ui: &mut Ui, label: &str, s: &mut String) {
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 20.0], Label::new(label));
        ui.add(TextEdit::singleline(s).password(true).desired_width(f32::INFINITY));
    });
}
fn path_field(ui: &mut Ui, label: &str, p: &mut PathBuf) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 20.0], Label::new(label));
        let mut t = p.to_string_lossy().to_string();
        if ui.add(TextEdit::singleline(&mut t).desired_width((ui.available_width() - 80.0).max(80.0))).changed() {
            *p = t.into();
            ch = true;
        }
        if ui.button("Browse...").clicked() {
            if let Some(d) = rfd::FileDialog::new().set_directory(&*p).pick_folder() {
                *p = d;
                ch = true;
            }
        }
    });
    ch
}
fn file_field(ui: &mut Ui, label: &str, s: &mut String) {
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 20.0], Label::new(label));
        ui.add(TextEdit::singleline(s).desired_width((ui.available_width() - 80.0).max(80.0)));
        if ui.button("Browse...").clicked() {
            if let Some(d) = rfd::FileDialog::new().pick_file() {
                *s = d.to_string_lossy().to_string();
            }
        }
    });
}
fn combo(ui: &mut Ui, id: &str, label: &str, v: &mut String, all: &[String]) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.add_sized([110.0, 20.0], Label::new(label));
        ComboBox::from_id_salt(id).selected_text(v.as_str()).width(190.0).show_ui(ui, |ui| {
            for a in all {
                ch |= ui.selectable_value(v, a.clone(), a).changed();
            }
        });
    });
    ch
}
fn tabs(ui: &mut Ui, cur: &mut usize, names: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for (k, n) in names.iter().enumerate() {
            ui.selectable_value(cur, k, *n);
        }
    });
    ui.separator();
}
fn none_or(q: &str) -> Option<String> {
    (!q.is_empty() && q != NO_QUEUE).then(|| q.to_string())
}
const NO_QUEUE: &str = "No queue";

impl App {
    pub fn begin_add(&mut self, url: String, inc: Option<Incoming>) {
        let inc = inc.unwrap_or(Incoming { url: url.clone(), ..Default::default() });
        let dup = self.e.state().items.iter().find(|i| i.url == url).map(|i| i.id);
        if let Some(id) = dup {
            match self.opts.dup_link {
                1 => self.begin_info(inc, "", ""),
                2 => {
                    if self.e.state().get(id).map(|i| i.status == Status::Complete).unwrap_or(false) {
                        self.open(Kind::Complete(id));
                    } else {
                        self.resume(id);
                    }
                }
                _ => self.open(Kind::Dup(id, Box::new(inc))),
            }
            return;
        }
        self.begin_info(inc, "", "");
    }
    fn begin_info(&mut self, inc: Incoming, user: &str, pass: &str) {
        let mut i = Item {
            url: inc.url.clone(),
            referer: inc.referer,
            cookies: Secret(inc.cookies),
            user_agent: inc.ua,
            user: user.into(),
            pass: Secret(pass.into()),
            exit_after: inc.quit_after,
            ..Default::default()
        };
        let typed = !inc.filename.is_empty();
        i.name = clean_name(&if typed { inc.filename } else { name_from_url(&i.url) });
        i.category = self.opts.category_for(&i.name, &i.url);
        i.dir = if inc.dir.is_empty() { self.opts.dir_for(&i.category) } else { inc.dir.into() };
        if !self.opts.show_info {
            i.auto_name = !typed;
            let id = self.e.add(i);
            self.e.start(id);
            if self.opts.show_progress {
                self.open(Kind::progress(id));
            }
            return;
        }
        let probe: Slot<Result<Probe, String>> = Default::default();
        if let Some(p) = crate::video::parse(&i.url) {
            *probe.lock().unwrap() = Some(Ok(Probe { size: p.size, name: None, resumable: true }));
        } else if !self.e.demo {
            let (p, o, r, e) = (probe.clone(), self.opts.clone(), net_req(&i, &self.opts), self.e.clone());
            std::thread::spawn(move || {
                let v = net::client(&o).and_then(|c| net::open(&c, &r, 0, None, "").map_err(|e| e.text())).map(|o| Probe { size: o.size, name: o.name, resumable: o.ranged });
                *p.lock().unwrap() = Some(v);
                e.repaint();
            });
        }
        let queue = self.e.state().queues[0].name.clone();
        let remember = self.opts.categories.iter().any(|c| c.name == i.category && c.remember);
        self.open(Kind::Info(Box::new(InfoD { item: i, probe, state: None, typed_name: typed, remember, later: false, queue, hangup: inc.hangup_after, front: inc.front })));
    }

    /// Opens one window for a check picture.
    pub fn open_screen(&mut self, s: &str) {
        match s {
            "add" => self.open(Kind::add_url("https://example.com/files/photos.zip")),
            "info" => self.begin_info(Incoming { url: "https://example.com/files/photos.zip".into(), ..Default::default() }, "", ""),
            "progress" => self.open(Kind::progress(1)),
            "complete" => self.open(Kind::Complete(3)),
            "batch" => self.open(Kind::batch()),
            "scheduler" => self.act(crate::ui::Act::Scheduler),
            "schedfiles" => {
                self.act(crate::ui::Act::Scheduler);
                if let Some(Dialog { kind: Kind::Scheduler(d), .. }) = self.dialogs.last_mut() {
                    d.tab = 1;
                }
            }
            "grabber" => self.act(crate::ui::Act::Grabber),
            "props" => self.open_props(1),
            "addon" => self.open(Kind::Addon),
            x if x.starts_with("options") => {
                self.act(crate::ui::Act::Options);
                if let (Some(Dialog { kind: Kind::Options(d), .. }), Ok(n)) = (self.dialogs.last_mut(), x[7..].parse()) {
                    d.tab = n;
                }
            }
            _ => {}
        }
    }

    pub fn show_dialogs(&mut self, ctx: &Context) {
        let mut ds = std::mem::take(&mut self.dialogs);
        for d in &mut ds {
            let (title, size) = self.frame_of(&d.kind);
            let mut open = true;
            let kind = &mut d.kind;
            if self.embed {
                egui::Window::new(title).id(Id::new(("dlg", d.id))).default_size(size).default_pos(pos2(120.0, 8.0)).resizable(true).collapsible(false).open(&mut open).show(ctx, |ui| {
                    ui.set_max_width(size.x - 14.0);
                    if !self.body(ui, kind) {
                        d.open = false;
                    }
                });
            } else {
                let mut b = ViewportBuilder::default().with_title(title).with_inner_size(size).with_min_inner_size([300.0, 110.0]);
                if matches!(kind, Kind::Progress(_)) && self.opts.progress_minimized {
                    b = b.with_active(false);
                }
                let front = match kind {
                    Kind::Info(d) => d.front,
                    Kind::Dup(_, i) => i.front,
                    _ => false,
                };
                if front {
                    b = b.with_always_on_top().with_active(true);
                }
                let vid = ViewportId::from_hash_of(("dlg", d.id));
                if std::mem::take(&mut d.focus) {
                    ctx.send_viewport_cmd_to(vid, ViewportCommand::Focus);
                }
                ctx.show_viewport_immediate(vid, b, |ctx, _| {
                    let mut frame = Frame::central_panel(&ctx.style());
                    if matches!(kind, Kind::Options(_) | Kind::Scheduler(_)) {
                        frame.inner_margin = Margin::ZERO;
                    }
                    CentralPanel::default().frame(frame).show(ctx, |ui| {
                        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            if !self.body(ui, kind) {
                                open = false;
                            }
                        });
                    });
                    if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) {
                        open = false;
                    }
                });
            }
            d.open &= open;
            if !d.open {
                if let Kind::Grab(g) = &d.kind {
                    if let Some(c) = &g.crawl {
                        c.stop.store(true, Ordering::SeqCst);
                    }
                }
            }
        }
        ds.retain(|d| d.open);
        for n in std::mem::take(&mut self.dialogs) {
            match ds.iter_mut().find(|d| d.kind.key() == n.kind.key()) {
                Some(d) => d.focus = true,
                None => ds.push(n),
            }
        }
        self.dialogs = ds;
    }
    fn frame_of(&self, k: &Kind) -> (String, Vec2) {
        let name = |id: u64| self.e.state().get(id).map(|i| (i.name.clone(), i.percent())).unwrap_or_default();
        match k {
            Kind::Add { .. } => ("Enter new address to download".into(), vec2(562.0, 95.0)),
            Kind::Info(_) => ("Download File Info".into(), vec2(560.0, 290.0)),
            Kind::Dup(..) => ("This address is already in the list".into(), vec2(440.0, 130.0)),
            Kind::Batch(_) => ("Batch download".into(), vec2(476.0, 388.0)),
            Kind::Links(_) => ("Batch download".into(), vec2(640.0, 480.0)),
            Kind::Progress(p) => {
                let (n, f) = name(p.id);
                (format!("{}{n}", f.map(|f| format!("{:.0}% ", f * 100.0)).unwrap_or_default()), vec2(540.0, 500.0))
            }
            Kind::Complete(_) => ("Download complete".into(), vec2(500.0, 210.0)),
            Kind::Props(_) => ("File properties".into(), vec2(540.0, 470.0)),
            Kind::Options(_) => ("Configuration".into(), vec2(432.0, 502.0)),
            Kind::Scheduler(_) => ("Scheduler".into(), vec2(653.0, 461.0)),
            Kind::Grab(_) => (self.grab_title(k), vec2(612.0, 360.0)),
            Kind::Zip(_) => ("ZIP contents".into(), vec2(460.0, 380.0)),
            Kind::Columns => ("Customize URL List".into(), vec2(260.0, 270.0)),
            Kind::Find => ("Find".into(), vec2(380.0, 110.0)),
            Kind::Speed(_) => ("Speed limiter".into(), vec2(360.0, 110.0)),
            Kind::Delete(..) => ("Confirm deletion".into(), vec2(420.0, 130.0)),
            Kind::Note(_) => ("Message".into(), vec2(420.0, 120.0)),
            Kind::Addon => ("Browser add-on".into(), vec2(540.0, 430.0)),
            Kind::About => ("About".into(), vec2(400.0, 170.0)),
        }
    }

    /// Draws one window's contents; false closes it.
    fn body(&mut self, ui: &mut Ui, k: &mut Kind) -> bool {
        match k {
            Kind::Add { url, auth, user, pass } => self.add_box(ui, url, auth, user, pass),
            Kind::Columns => {
                ui.label("Columns to show");
                let names = ["File Name", "Q", "Size", "Status", "Time left", "Transfer rate", "Last Try", "Description"];
                let mut ch = false;
                for k in 0..8 {
                    ui.add_enabled_ui(k > 0, |ui| ch |= ui.checkbox(&mut self.opts.cols[k], names[k]).changed());
                }
                if ch {
                    self.save_opts();
                }
                !ui.button("Close").clicked()
            }
            Kind::Info(d) => self.info(ui, d),
            Kind::Dup(id, inc) => {
                ui.label("You already have this download. What should happen?");
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.button("Add it again").clicked() {
                        self.begin_info((**inc).clone(), "", "");
                        keep = false;
                    }
                    if ui.button("Resume or open the existing one").clicked() {
                        let done = self.e.state().get(*id).map(|i| i.status == Status::Complete).unwrap_or(false);
                        if done {
                            self.open(Kind::Complete(*id));
                        } else {
                            // a fresh sign-in from the browser helps an old link continue
                            if let Some(i) = self.e.state().item(*id) {
                                if !inc.cookies.is_empty() {
                                    i.cookies = Secret(inc.cookies.clone());
                                }
                            }
                            self.resume(*id);
                        }
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Batch(d) => self.batch(ui, d),
            Kind::Links(d) => self.links(ui, d),
            Kind::Progress(d) => self.progress(ui, d),
            Kind::Complete(id) => {
                let Some(i) = self.e.state().get(*id).cloned() else { return false };
                let mut keep = true;
                ui.heading("Download complete");
                ui.label(format!("Downloaded {}", i.size.map(fmt_size).unwrap_or_default()));
                field(ui, "Address", &mut i.url.clone());
                field(ui, "The file saved as", &mut i.path().to_string_lossy().to_string());
                ui.horizontal(|ui| {
                    if ui.button("Open").clicked() {
                        platform::open(&i.path());
                        keep = false;
                    }
                    if ui.button("Open with...").clicked() {
                        platform::open_with(&i.path());
                        keep = false;
                    }
                    if ui.button("Open folder").clicked() {
                        platform::reveal(&i.path());
                        keep = false;
                    }
                    if ui.button("Close").clicked() {
                        keep = false;
                    }
                });
                let mut dont = !self.opts.show_complete;
                if ui.checkbox(&mut dont, "Don't show this dialog again").changed() {
                    let mut o = self.opts.clone();
                    o.show_complete = !dont;
                    self.set_opts(o);
                }
                keep
            }
            Kind::Props(i) => self.props(ui, i),
            Kind::Options(d) => self.options(ui, d),
            Kind::Scheduler(d) => self.scheduler(ui, d),
            Kind::Grab(d) => self.grab(ui, d),
            Kind::Zip(s) => {
                match &*s.lock().unwrap() {
                    None => {
                        ui.label("Reading the list from the server...");
                    }
                    Some(Err(e)) => {
                        ui.label(e);
                    }
                    Some(Ok(v)) => {
                        ui.label(format!("{} files", v.len()));
                        for (n, z) in v.iter().take(3000) {
                            ui.horizontal(|ui| {
                                ui.label(n);
                                ui.weak(fmt_size(*z));
                            });
                        }
                    }
                }
                true
            }
            Kind::Find => {
                let mut f = self.find.clone();
                let r = field(ui, "Find", &mut f);
                self.find = f;
                if ui.button("Find next").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                    self.find_next();
                }
                true
            }
            Kind::Speed(kb) => {
                let mut keep = true;
                ui.horizontal(|ui| {
                    ui.label("Maximum download speed");
                    ui.add(DragValue::new(kb).range(1..=10_000_000));
                    ui.label("KB/sec");
                });
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        let mut o = self.opts.clone();
                        o.speed_kb = *kb;
                        o.speed_on = true;
                        self.set_opts(o);
                        keep = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Delete(ids, files) => {
                let mut keep = true;
                ui.label(format!("Remove {} download(s) from the list?", ids.len()));
                ui.checkbox(files, "Also delete completed files from the disk");
                ui.horizontal(|ui| {
                    if ui.button("Yes").clicked() {
                        for id in ids.iter() {
                            self.e.remove(*id, *files);
                            self.sel.remove(id);
                        }
                        self.e.save();
                        keep = false;
                    }
                    if ui.button("No").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Kind::Note(s) => {
                ui.label(s.as_str());
                !ui.button("OK").clicked()
            }
            Kind::Addon => {
                let dir = platform::data_dir().join("browser-addon");
                let want = crate::server::addon_version();
                let seen = crate::server::SEEN.lock().unwrap().clone();
                let (mark, text) = match &seen {
                    Some((b, v)) if *v == want => ("Finished", format!("Connected: {b}, add-on {v}")),
                    Some((b, v)) => ("Limits", format!("{b} uses add-on {v}; {want} is ready. Press the round arrow on its card.")),
                    None => ("Unfinished", "No browser has connected yet.".to_string()),
                };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                    crate::chrome::glyph(ui.painter(), r, mark, ui.visuals().text_color());
                    ui.strong(text);
                });
                let rival = crate::server::RIVAL.lock().unwrap().clone();
                if !rival.is_empty() {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("{rival} is also switched on in that browser and may take the same downloads. Switch one of the two off."));
                }
                ui.add_space(4.0);
                let make = |go: &dyn Fn()| more::write_addon(&dir).map(|_| go());
                let mut res = Ok(());
                ui.horizontal(|ui| {
                    ui.label("1. Open the extensions page:");
                    if ui.button("Chrome").clicked() {
                        platform::extensions_page("chrome");
                    }
                    if ui.button("Edge").clicked() {
                        platform::extensions_page("msedge");
                    }
                });
                ui.label("2. There, switch on Developer mode and leave it on. If an older copy of this add-on is listed, remove it.");
                ui.horizontal(|ui| {
                    ui.label("3. Press Load unpacked and paste this folder:");
                    if ui.button("Copy folder").clicked() {
                        res = make(&|| {
                            let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(dir.to_string_lossy()));
                        });
                    }
                    if ui.button("Show").clicked() {
                        res = make(&|| platform::open(&dir));
                    }
                });
                ui.label("4. Reload the page you want to download from. This window then says Connected.");
                ui.weak("The add-on starts this program when it is closed. Another download manager's add-on can take the same files; switch it off while using this one.");
                ui.separator();
                let (doing, wrong) = crate::helper::note();
                let helper = if !doing.is_empty() {
                    doing
                } else if crate::helper::complete() {
                    "Ready. The bar lists every quality of split videos, such as YouTube's.".into()
                } else if !wrong.is_empty() {
                    format!("Couldn't be installed. {wrong}")
                } else {
                    "Not installed yet. YouTube and similar sites need it.".into()
                };
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Video helper:");
                    ui.label(helper);
                    if !crate::helper::complete() && !crate::helper::busy() && ui.button("Install now").clicked() {
                        if !self.opts.helper_auto {
                            let mut o = self.opts.clone();
                            o.helper_auto = true;
                            self.set_opts(o);
                        }
                        crate::helper::install(&self.e);
                    }
                    if ui.button("About yt-dlp").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/yt-dlp/yt-dlp"));
                    }
                });
                let mut auto = self.opts.helper_auto;
                if ui.checkbox(&mut auto, "Install and update the video helper (yt-dlp, ffmpeg, Deno) by itself").changed() {
                    let mut o = self.opts.clone();
                    o.helper_auto = auto;
                    self.set_opts(o);
                }
                ui.weak("Only save videos you are allowed to.");
                if let Err(e) = res {
                    self.open(Kind::Note(format!("Can't prepare the folder: {e}")));
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                ui.add_space(6.0);
                !ui.button("Close").clicked()
            }            Kind::About => {
                ui.heading(platform::TITLE);
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.label("An independent download manager. Not connected to any other product.");
                !ui.button("OK").clicked()
            }
        }
    }

    fn cat_names(&self) -> Vec<String> {
        self.opts.categories.iter().map(|c| c.name.clone()).collect()
    }
    fn queue_names(&self) -> Vec<String> {
        self.e.state().queues.iter().map(|q| q.name.clone()).collect()
    }

    fn info(&mut self, ui: &mut Ui, d: &mut InfoD) -> bool {
        if let Some(p) = d.probe.lock().unwrap().take() {
            if let Ok(p) = &p {
                if let (Some(n), false) = (&p.name, d.typed_name) {
                    d.item.name = clean_name(n);
                    d.item.category = self.opts.category_for(n, &d.item.url);
                    d.item.dir = self.opts.dir_for(&d.item.category);
                }
            }
            d.state = Some(p);
        }
        field(ui, "URL", &mut d.item.url.clone());
        if combo(ui, "cat", "Category", &mut d.item.category, &self.cat_names()) {
            d.item.dir = self.opts.dir_for(&d.item.category);
        }
        if field(ui, "File name", &mut d.item.name).changed() {
            d.typed_name = true;
        }
        if path_field(ui, "Save in", &mut d.item.dir) {
            d.typed_name = true;
        }
        ui.horizontal(|ui| {
            ui.add_space(116.0);
            ui.checkbox(&mut d.remember, format!("Remember this folder for \"{}\"", d.item.category));
        });
        field(ui, "Description", &mut d.item.desc);
        ui.horizontal(|ui| {
            ui.add_sized([110.0, 20.0], Label::new("File size"));
            match &d.state {
                None => ui.label("Asking the server..."),
                Some(Ok(p)) => ui.label(format!("{}{}", p.size.map(fmt_size).unwrap_or("Unknown".into()), if p.resumable { "" } else { "  (can't be resumed)" })),
                Some(Err(e)) => ui.colored_label(Color32::from_rgb(180, 50, 40), e),
            };
        });
        let mut keep = true;
        let mut go = None;
        if d.later {
            ui.separator();
            combo(ui, "q", "Add to queue", &mut d.queue, &self.queue_names());
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    go = Some((Some(d.queue.clone()), false));
                }
                if ui.button("Add and start queue").clicked() {
                    go = Some((Some(d.queue.clone()), true));
                }
                if ui.button("Without a queue").clicked() {
                    go = Some((None, false));
                }
            });
        } else {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Download Later").clicked() {
                    d.later = true;
                }
                if ui.button("  Start Download  ").clicked() {
                    go = Some((None, true));
                }
                if ui.button("Cancel").clicked() {
                    keep = false;
                }
            });
        }
        if let Some((queue, start)) = go {
            if d.remember {
                let mut o = self.opts.clone();
                if let Some(c) = o.categories.iter_mut().find(|c| c.name == d.item.category) {
                    c.dir = d.item.dir.clone();
                    c.remember = true;
                }
                self.set_opts(o);
            }
            let mut i = d.item.clone();
            i.auto_name = !d.typed_name && !matches!(d.state, Some(Ok(_)));
            if let Some(Ok(p)) = &d.state {
                i.size = p.size;
            }
            i.queue = queue.clone();
            let id = self.e.add(i);
            match (queue, start) {
                (Some(q), true) => self.e.start_queue(&q),
                (None, true) => self.resume(id),
                _ => {}
            }
            if d.hangup {
                if let Some(q) = self.e.state().queues.first_mut() {
                    q.hangup = true;
                }
            }
            keep = false;
        }
        keep
    }

    fn progress(&mut self, ui: &mut Ui, d: &mut ProgD) -> bool {
        let Some(i) = self.e.state().get(d.id).cloned() else { return false };
        let job = self.e.job(d.id);
        tabs(ui, &mut d.tab, &["Download status", "Speed limiter", "Options on completion"]);
        match d.tab {
            0 => self.progress_status(ui, &i, job.as_ref()),
            1 => {
                let mut on = i.limit_kb > 0;
                let mut kb = if on { i.limit_kb } else { 100 };
                let mut ch = ui.checkbox(&mut on, "Use a speed limit for this download").changed();
                ui.horizontal(|ui| {
                    ui.label("Maximum speed");
                    ch |= ui.add_enabled(on, DragValue::new(&mut kb).range(1..=10_000_000)).changed();
                    ui.label("KB/sec");
                });
                if ch {
                    let v = if on { kb } else { 0 };
                    if let Some(x) = self.e.state().item(d.id) {
                        x.limit_kb = v;
                    }
                    if let Some(j) = &job {
                        j.lim.set(v * 1024);
                    }
                }
            }
            _ => {
                let mut s = self.opts.show_complete;
                if ui.checkbox(&mut s, "Show the download complete window").changed() {
                    let mut o = self.opts.clone();
                    o.show_complete = s;
                    self.set_opts(o);
                }
                let (mut ex, mut sh) = (i.exit_after, i.shutdown_after);
                let a = ui.checkbox(&mut ex, "Exit the program when done").changed();
                let b = ui.checkbox(&mut sh, "Turn off the computer when done").changed();
                if a || b {
                    if let Some(x) = self.e.state().item(d.id) {
                        x.exit_after = ex;
                        x.shutdown_after = sh;
                    }
                }
            }
        }
        let mut keep = true;
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(if d.details { "<< Hide details" } else { "Show details >>" }).clicked() {
                d.details = !d.details;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Cancel").clicked() {
                    self.e.stop(d.id);
                    keep = false;
                }
                if job.is_some() {
                    if ui.button("  Pause  ").clicked() {
                        self.e.stop(d.id);
                    }
                } else if i.status != Status::Complete && ui.button("  Start  ").clicked() {
                    self.e.start(d.id);
                }
            });
        });
        if d.details {
            ui.label("Start positions and download progress by connections");
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
            let p = ui.painter();
            p.rect(r, 4.0, ui.visuals().extreme_bg_color, ui.visuals().widgets.noninteractive.bg_stroke, StrokeKind::Inside);
            let segs = job.as_ref().map(|j| j.live.lock().unwrap().segs.clone()).unwrap_or(i.segs.clone());
            if let Some(size) = i.size.filter(|s| *s > 0) {
                let x = |v: u64| r.left() + r.width() * (v as f32 / size as f32);
                for s in &segs {
                    p.rect_filled(Rect::from_min_max(pos2(x(s.start), r.top() + 1.0), pos2(x(s.pos), r.bottom() - 1.0)), 0.0, crate::chrome::ACCENT);
                    p.vline(x(s.start), r.y_range(), Stroke::new(1.0_f32, ui.visuals().weak_text_color()));
                }
            }
            let conns = job.map(|j| j.live.lock().unwrap().conns.clone()).unwrap_or_default();
            TableBuilder::new(ui)
                .striped(true)
                .max_scroll_height(170.0)
                .column(Column::exact(40.0))
                .column(Column::exact(130.0))
                .column(Column::remainder())
                .header(18.0, |mut h| {
                    for t in ["N.", "Downloaded", "Info"] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|b| {
                    b.rows(18.0, conns.len(), |mut row| {
                        let k = row.index();
                        row.col(|ui| {
                            ui.label((k + 1).to_string());
                        });
                        row.col(|ui| {
                            ui.label(fmt_size(conns[k].got));
                        });
                        row.col(|ui| {
                            ui.label(&conns[k].info);
                        });
                    });
                });
        }
        keep
    }
    fn progress_status(&mut self, ui: &mut Ui, i: &Item, job: Option<&Arc<Job>>) {
        ui.add(Label::new(&i.url).truncate());
        let sp = job.map(|j| j.speed.load(Ordering::Relaxed)).unwrap_or(0);
        let (msg, hls) = job
            .map(|j| {
                let l = j.live.lock().unwrap();
                (l.msg.clone(), l.hls)
            })
            .unwrap_or_default();
        let st = match i.status {
            Status::Complete => "Complete".to_string(),
            Status::Error => i.error.clone(),
            Status::Paused => "Paused".into(),
            Status::Running => msg,
        };
        let pct = i.percent().or(hls.map(|(a, n)| a as f32 / n.max(1) as f32));
        egui::Grid::new("st").num_columns(2).spacing([24.0, 5.0]).show(ui, |ui| {
            for (a, b) in [
                ("Status", st),
                ("File size", i.size.map(fmt_size).unwrap_or("Unknown".into())),
                ("Downloaded", format!("{}{}", fmt_size(i.done), pct.map(|p| format!("  ( {:.2} % )", p * 100.0)).unwrap_or_default())),
                ("Transfer rate", if job.is_some() { format!("{}/sec", fmt_size(sp)) } else { String::new() }),
                ("Time left", i.size.filter(|_| sp > 0).map(|s| fmt_time(s.saturating_sub(i.done) / sp)).unwrap_or_default()),
                ("Resume capability", if i.resumable { "Yes".into() } else if i.size.is_some() && job.is_some() { "No".into() } else { "Unknown".into() }),
            ] {
                ui.label(a);
                ui.label(b);
                ui.end_row();
            }
        });
        ui.scope(|ui| {
            ui.visuals_mut().extreme_bg_color = ui.visuals().widgets.noninteractive.bg_stroke.color;
            ui.add(ProgressBar::new(pct.unwrap_or(0.0).clamp(0.0, 1.0)).fill(crate::chrome::ACCENT).corner_radius(4.0).desired_height(8.0));
        });
    }
}
