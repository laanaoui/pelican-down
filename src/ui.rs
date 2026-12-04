//! Main window: menu, toolbar, categories, download list.
use crate::chrome::{fonts, glyph, theme, ACCENT};
use crate::dialogs::*;
use crate::model::Options;
use crate::engine::{Engine, Ev};
use crate::{model::*, platform};
use eframe::egui::*;
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, PartialEq)]
pub enum View {
    All,
    Cat(String),
    Unfinished,
    UnfinishedCat(String),
    Finished,
    FinishedCat(String),
    Grabs,
    AllQueues,
    Queue(String),
}
#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    Add, Resume, Stop, StopAll, Delete, DeleteDone, Options, Scheduler, StartQ, StopQ, Grabber, Tell,
}

pub struct App {
    pub e: Arc<Engine>,
    pub view: View,
    pub sel: BTreeSet<u64>,
    pub anchor: Option<u64>,
    pub dialogs: Vec<Dialog>,
    pub sort: Option<(usize, bool)>,
    pub find: String,
    pub filter: String,
    pub opts: Options,
    pub shot: Option<PathBuf>,
    pub embed: bool,
    pub next_dialog: u64,
    pub hide_first: bool,
    pub expanded: BTreeSet<u8>,
    frames: u32,
    quitting: bool,
    #[cfg(windows)]
    _tray: Option<platform::Tray>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext, e: Arc<Engine>, shot: Option<PathBuf>, screen: &str) -> App {
        fonts(&cc.egui_ctx, shot.is_some());
        let opts = e.opts();
        theme(&cc.egui_ctx, opts.dark && shot.is_none(), opts.font);
        *e.ctx.lock().unwrap() = Some(cc.egui_ctx.clone());
        #[cfg(windows)]
        let tray = if shot.is_none() {
            let e2 = e.clone();
            platform::tray(move |a| match a {
                "show" => {
                    platform::show(true);
                    e2.push(Ev::Show);
                }
                "add" => {
                    platform::show(true);
                    e2.push(Ev::AddEmpty);
                }
                "pause" => e2.stop_all(),
                _ => e2.exit(),
            })
        } else {
            None
        };
        let mut a = App {
            e, view: View::All, sel: BTreeSet::new(), anchor: None, dialogs: vec![], sort: None, find: String::new(), filter: String::new(),
            opts, embed: shot.is_some(), shot, next_dialog: 1, hide_first: false, expanded: [0].into(), frames: 0, quitting: false,
            #[cfg(windows)]
            _tray: tray,
        };
        if a.shot.is_some() {
            a.sel.insert(13);
        }
        a.open_screen(screen);
        a
    }
    pub fn open(&mut self, k: Kind) {
        // one window of each kind (and download) is enough
        if let Some(d) = self.dialogs.iter_mut().find(|d| d.kind.key() == k.key()) {
            d.focus = true;
            return;
        }
        let id = self.next_dialog;
        self.next_dialog += 1;
        self.dialogs.push(Dialog { id, kind: k, open: true, focus: false });
    }
    fn events(&mut self) {
        loop {
            let Some(ev) = self.e.events.lock().unwrap().pop_front() else { break };
            match ev {
                Ev::Add(i) => self.begin_add(i.url.clone(), Some(i)),
                Ev::Links(l) => self.open(Kind::links(l)),
                Ev::Complete(id) => {
                    self.dialogs.retain(|d| !matches!(&d.kind, Kind::Progress(p) if p.id == id));
                    let queued = self.e.state().get(id).map(|i| i.queue.is_some()).unwrap_or(true);
                    if self.opts.show_complete && !queued {
                        self.open(Kind::Complete(id));
                    }
                }
                Ev::Failed | Ev::Show => {}
                Ev::AddEmpty => self.open(Kind::add_url("")),
                Ev::Note(s) => self.open(Kind::Note(s)),
            }
        }
    }
    /// Positions and ids of the listed downloads, in order. Nothing is copied.
    fn ids(&self) -> Vec<(usize, u64)> {
        let s = self.e.state();
        let fin = |i: &Item| i.status == Status::Complete;
        let f = self.filter.trim().to_lowercase();
        let mut v: Vec<(usize, &Item)> = s
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| match &self.view {
                View::All => true,
                View::Cat(c) => &i.category == c,
                View::Unfinished => !fin(i),
                View::UnfinishedCat(c) => !fin(i) && &i.category == c,
                View::Finished => fin(i),
                View::FinishedCat(c) => fin(i) && &i.category == c,
                View::AllQueues => i.queue.is_some(),
                View::Queue(q) => i.queue.as_ref() == Some(q),
                View::Grabs => false,
            })
            .filter(|(_, i)| f.is_empty() || i.holds(&f))
            .collect();
        if let Some((c, up)) = self.sort {
            if c == 0 {
                v.sort_by_cached_key(|i| i.1.name.to_lowercase());
            } else {
                v.sort_by(|(_, a), (_, b)| match c {
                    1 => a.queue.cmp(&b.queue),
                    2 => a.size.cmp(&b.size),
                    3 => (a.status as u8, a.done).cmp(&(b.status as u8, b.done)),
                    6 => a.last_try.cmp(&b.last_try),
                    7 => a.desc.cmp(&b.desc),
                    _ => a.id.cmp(&b.id),
                });
            }
            if !up {
                v.reverse();
            }
        }
        v.iter().map(|(k, i)| (*k, i.id)).collect()
    }
    pub fn act(&mut self, a: Act) {
        let sel: Vec<u64> = self.sel.iter().copied().collect();
        let q = match &self.view {
            View::Queue(q) => q.clone(),
            _ => self.e.state().queues.first().map(|q| q.name.clone()).unwrap_or_default(),
        };
        match a {
            Act::Add => {
                let clip = if self.shot.is_none() { arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default() } else { String::new() };
                let c = clip.trim();
                self.open(Kind::add_url(if is_link(c) { c } else { "" }));
            }
            Act::Resume => {
                for id in sel {
                    self.resume(id);
                }
            }
            Act::Stop => sel.iter().for_each(|i| self.e.stop(*i)),
            Act::StopAll => self.e.stop_all(),
            Act::Delete if !sel.is_empty() => self.open(Kind::Delete(sel, false)),
            Act::Delete => {}
            Act::DeleteDone => {
                let v = self.e.state().items.iter().filter(|i| i.status == Status::Complete).map(|i| i.id).collect::<Vec<_>>();
                if !v.is_empty() {
                    self.open(Kind::Delete(v, false));
                }
            }
            Act::Options => {
                let o = self.e.opts();
                self.open(Kind::options(o));
            }
            Act::Scheduler => {
                let q = self.e.state().queues.clone();
                self.open(Kind::scheduler(q));
            }
            Act::StartQ => self.e.start_queue(&q),
            Act::StopQ => self.e.stop_queue(&q),
            Act::Grabber => self.open(Kind::grab(GrabProject::default(), None)),
            Act::Tell => self.open(Kind::Note("Tell a friend: share the program's folder or your own link to it. Nothing is sent from here.".into())),
        }
    }
    pub fn resume(&mut self, id: u64) {
        let running = self.e.job(id).is_some();
        let done = self.e.state().get(id).map(|i| i.status == Status::Complete).unwrap_or(true);
        if !running && !done {
            self.e.start(id);
        }
        if !done && self.opts.show_progress {
            self.open(Kind::progress(id));
        }
    }
    pub fn save_opts(&mut self) {
        let o = self.opts.clone();
        self.set_opts(o);
    }
    pub fn set_opts(&mut self, o: Options) {
        if o.run_at_startup != self.opts.run_at_startup && !self.e.demo {
            platform::set_startup(o.run_at_startup);
        }
        self.e.global.set(if o.speed_on { o.speed_kb.max(1) * 1024 } else { 0 });
        self.opts = o.clone();
        self.e.state().options = o;
        self.e.save();
    }

    fn menu(&mut self, ui: &mut Ui) {
        menu::bar(ui, |ui| {
            let mut act = None;
            macro_rules! item {
                ($ui:expr, $t:expr, $b:block) => {
                    if $ui.button($t).clicked() {
                        $ui.close_menu();
                        $b
                    }
                };
            }
            ui.menu_button("Tasks", |ui| {
                item!(ui, "Add new download", { act = Some(Act::Add) });
                item!(ui, "Add batch download", { self.open(Kind::batch()) });
                item!(ui, "Add batch download from clipboard", {
                    let t = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
                    self.open(Kind::links(crate::grabber::find_links(&t)));
                });
                item!(ui, "Run site grabber", { act = Some(Act::Grabber) });
                ui.separator();
                item!(ui, if self.opts.drop_target { "Hide drop target" } else { "Show drop target" }, {
                    self.opts.drop_target = !self.opts.drop_target;
                    self.save_opts();
                });
                ui.separator();
                ui.menu_button("Export", |ui| {
                    item!(ui, "To a text file...", { self.export(false) });
                    item!(ui, "To an exchange file (.ef2)...", { self.export(true) });
                });
                ui.menu_button("Import", |ui| {
                    item!(ui, "From a text or exchange file...", { self.import() });
                });
                ui.separator();
                item!(ui, "Exit", { self.quit() });
            });
            ui.menu_button("File", |ui| {
                item!(ui, "Stop Download", { act = Some(Act::Stop) });
                item!(ui, "Remove", { act = Some(Act::Delete) });
                item!(ui, "Download Now", { act = Some(Act::Resume) });
                item!(ui, "Redownload", { self.sel.iter().for_each(|i| self.e.redownload(*i)) });
                ui.separator();
                item!(ui, "Properties", {
                    if let Some(i) = self.sel.iter().next() {
                        self.open_props(*i);
                    }
                });
            });
            ui.menu_button("Downloads", |ui| {
                item!(ui, "Pause All", { act = Some(Act::StopAll) });
                item!(ui, "Resume all unfinished", {
                    let v: Vec<u64> = self.e.state().items.iter().filter(|i| i.status != Status::Complete).map(|i| i.id).collect();
                    v.into_iter().for_each(|i| self.e.start(i));
                });
                item!(ui, "Delete All Completed", { act = Some(Act::DeleteDone) });
                ui.separator();
                item!(ui, "Find (Ctrl-F)", { self.open(Kind::Find) });
                item!(ui, "Find Next (F3)", { self.find_next() });
                ui.separator();
                item!(ui, "Scheduler", { act = Some(Act::Scheduler) });
                let qs: Vec<(String, bool)> = self.e.state().queues.iter().map(|q| (q.name.clone(), q.running)).collect();
                ui.menu_button("Start queue", |ui| {
                    for (q, _) in qs.iter().filter(|q| !q.1) {
                        item!(ui, q, { self.e.start_queue(q) });
                    }
                });
                ui.menu_button("Stop queue", |ui| {
                    for (q, _) in qs.iter().filter(|q| q.1) {
                        item!(ui, q, { self.e.stop_queue(q) });
                    }
                });
                ui.menu_button("Speed Limiter", |ui| {
                    item!(ui, if self.opts.speed_on { "Turn off" } else { "Turn on" }, {
                        self.opts.speed_on = !self.opts.speed_on;
                        self.save_opts();
                    });
                    item!(ui, "Settings...", { self.open(Kind::Speed(self.opts.speed_kb)) });
                });
                ui.separator();
                item!(ui, "Options", { act = Some(Act::Options) });
            });
            ui.menu_button("View", |ui| {
                let mut ch = false;
                item!(ui, if self.opts.show_categories { "Hide categories" } else { "Show categories" }, {
                    self.opts.show_categories = !self.opts.show_categories;
                    ch = true;
                });
                ui.menu_button("Arrange files", |ui| {
                    item!(ui, "By order of addition", { self.sort = None });
                    for (c, t) in [(0, "By file name"), (2, "By size"), (3, "By status"), (6, "By last try date"), (7, "By description")] {
                        item!(ui, t, { self.sort = Some((c, true)) });
                    }
                });
                ui.menu_button("Toolbar", |ui| {
                    ch |= ui.radio_value(&mut self.opts.big_toolbar, true, "Large buttons").changed();
                    ch |= ui.radio_value(&mut self.opts.big_toolbar, false, "Small buttons").changed();
                });
                ui.menu_button("Tray icon", |ui| {
                    ch |= ui.checkbox(&mut self.opts.close_to_tray, "Keep running beside the clock when closed").changed();
                });
                item!(ui, "Customize URL List...", { self.open(Kind::Columns) });
                if ui.checkbox(&mut self.opts.dark, "Dark Mode support").changed() {
                    theme(ui.ctx(), self.opts.dark, self.opts.font);
                    ch = true;
                }
                ui.menu_button("Font", |ui| {
                    for (n, t) in [(11.0, "Small"), (12.0, "Normal"), (14.0, "Large"), (16.0, "Very large")] {
                        if ui.radio_value(&mut self.opts.font, n, t).changed() {
                            theme(ui.ctx(), self.opts.dark, n);
                            ch = true;
                        }
                    }
                });
                ui.separator();
                ui.menu_button("Language", |ui| {
                    let _ = ui.radio(true, "English");
                });
                if ch {
                    self.save_opts();
                }
            });
            ui.menu_button("Help", |ui| {
                for (t, n) in [
                    ("Help contents", "Add URL takes a web address and splits the file into parts that arrive together. Double-click a download to see its details; right-click it for everything else. Drop links on the window, or paste them with Ctrl+V."),
                    ("Scheduler and queues", "Put files in a queue from the right-click menu, then choose in Scheduler when the queue starts and stops and how many files it downloads at once. A synchronization queue checks its files for newer copies."),
                    ("Grabber help", "Grabber reads a site page by page, lists the files of the kinds you choose and downloads the ones you tick. Save it as a project to run it again."),
                    ("Tip of the day", "Type in the filter box to narrow the list by name, address or description. Click a column heading to sort by it."),
                ] {
                    item!(ui, t, { self.open(Kind::Note(n.into())) });
                }
                ui.separator();
                item!(ui, "Set up the browser add-on", { self.open(Kind::Addon) });
                item!(ui, "Cancel turning off the computer", { platform::cancel_shutdown() });
                ui.separator();
                item!(ui, "Tell a friend", { act = Some(Act::Tell) });
                item!(ui, "About", { self.open(Kind::About) });
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                ui.visuals_mut().widgets = ui.ctx().style().visuals.widgets.clone();
                let w = (ui.available_width() - 8.0).clamp(40.0, 170.0);
                let r = ui.add(TextEdit::singleline(&mut self.filter).hint_text("Filter downloads").desired_width(w).margin(Margin::symmetric(8, 2)));
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.filter.clear();
                }
            });
            if let Some(a) = act {
                self.act(a);
            }
        });
    }

    fn list(&mut self, ui: &mut Ui) {
        if self.view == View::Grabs {
            ui.add_space(8.0);
            let g: Vec<String> = self.e.state().grabs.iter().map(|p| format!("{}   {}   ({} files)", p.name, p.start, p.found.len())).collect();
            if g.is_empty() {
                ui.label("No grabber projects yet. Use Grabber to make one.");
            }
            for (k, t) in g.iter().enumerate() {
                if ui.link(t).clicked() {
                    self.open_grab(k);
                }
            }
            return;
        }
        let rows = self.ids();
        let ctrl = ui.input(|i| i.modifiers.command);
        let shift = ui.input(|i| i.modifiers.shift);
        let mut click = None;
        let mut dbl = None;
        let heads = ["File Name", "Q", "Size", "Status", "Time left", "Transfer rate", "Last Try", "Description"];
        let sort = self.sort;
        let mut new_sort = None;
        let mut menu: Option<(u64, MenuPick)> = None;
        let qs: Vec<String> = self.e.state().queues.iter().map(|q| q.name.clone()).collect();
        let cols: Vec<usize> = (0..8).filter(|c| self.opts.cols[*c]).collect();
        let widths = [190.0, 24.0, 72.0, 92.0, 72.0, 88.0, 130.0, 100.0];
        let row_h = (self.opts.font + 11.0).max(22.0);
        let grid = ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.6);
        ScrollArea::horizontal().show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.visuals_mut().widgets.noninteractive.bg_stroke.color = grid.gamma_multiply(0.6);
            let mut tb = TableBuilder::new(ui).striped(false).resizable(true).sense(Sense::click()).auto_shrink(false);
            for c in &cols {
                let last = Some(c) == cols.last();
                tb = tb.column(if last { Column::remainder().at_least(100.0) } else { Column::initial(widths[*c]).at_least(18.0) }.clip(true));
            }
            tb
                .header(24.0, |mut h| {
                    for k in &cols {
                        let (_, r) = h.col(|ui| {
                            let arrow = match sort { Some((c, up)) if c == *k => if up { " \u{25B2}" } else { " \u{25BC}" }, _ => "" };
                            let r = ui.max_rect();
                            let col = ui.visuals().text_color();
                            let mut lj = text::LayoutJob::single_section(format!("{}{arrow}", heads[*k]), TextFormat::simple(TextStyle::Body.resolve(ui.style()), col));
                            lj.wrap = text::TextWrapping::truncate_at_width((r.width() - 6.0).max(1.0));
                            let g = ui.fonts(|f| f.layout_job(lj));
                            ui.painter().galley(pos2(r.left() + 5.0, r.center().y - g.size().y / 2.0), g, col);
                            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, grid));
                        });
                        if r.clicked() {
                            new_sort = Some(match sort { Some((c, up)) if c == *k => (*k, !up), _ => (*k, true) });
                        }
                    }
                })
                .body(|b| {
                    b.rows(row_h, rows.len(), |mut row| {
                        let (at, id) = rows[row.index()];
                        let Some(i) = self.e.state().items.get(at).filter(|x| x.id == id).map(Line::new) else { return };
                        let i = &i;
                        let on = self.sel.contains(&i.id);
                        row.set_selected(on);
                        let job = self.e.job(i.id);
                        let speed = job.as_ref().map(|j| j.speed.load(std::sync::atomic::Ordering::Relaxed)).unwrap_or(0);
                        let hls = job.as_ref().and_then(|j| j.live.lock().unwrap().hls);
                        for k in &cols {
                            row.col(|ui| {
                                let r = ui.max_rect();
                                ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, grid));
                                let text = match *k {
                                    0 => i.name.clone(),
                                    2 => i.size.map(fmt_size).unwrap_or_default(),
                                    3 => match i.status {
                                        Status::Complete => "Complete".to_string(),
                                        Status::Error => "Error".into(),
                                        _ => match (i.percent, hls) {
                                            (Some(p), _) => format!("{:.2}%", p * 100.0),
                                            (_, Some((a, n))) => format!("{:.1}%", a as f32 * 100.0 / n.max(1) as f32),
                                            _ if i.done > 0 => fmt_size(i.done),
                                            _ => String::new(),
                                        },
                                    },
                                    4 => match i.size {
                                        Some(s) if speed > 0 => fmt_time(s.saturating_sub(i.done) / speed),
                                        _ => String::new(),
                                    },
                                    5 if job.is_some() => format!("{}/sec", fmt_size(speed)),
                                    6 => fmt_date(i.last_try),
                                    7 => i.desc.clone(),
                                    _ => String::new(),
                                };
                                let mut x = r.left() + 6.0;
                                if *k == 0 {
                                    glyph(ui.painter(), Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 8.0), vec2(16.0, 16.0)), &i.category, ui.visuals().text_color());
                                    x = r.left() + 28.0;
                                } else if *k == 1 && i.queued {
                                    glyph(ui.painter(), Rect::from_center_size(r.center(), vec2(14.0, 14.0)), "Queue", ui.visuals().weak_text_color());
                                }
                                let mut col = ui.visuals().text_color();
                                if *k == 3 && i.status == Status::Error {
                                    col = if ui.visuals().dark_mode { Color32::from_rgb(255, 140, 130) } else { Color32::from_rgb(180, 35, 24) };
                                }
                                if *k == 3 && i.status != Status::Complete {
                                    let part = i.percent.or(hls.map(|(a, n)| a as f32 / n.max(1) as f32)).unwrap_or(0.0).clamp(0.0, 1.0);
                                    if part > 0.0 {
                                        let full = Rect::from_min_max(pos2(r.left() + 6.0, r.bottom() - 4.5), pos2(r.right() - 8.0, r.bottom() - 2.5));
                                        ui.painter().rect_filled(full, 1.0, grid);
                                        let c = if job.is_some() { ACCENT } else { ui.visuals().weak_text_color() };
                                        ui.painter().rect_filled(full.with_max_x(full.left() + full.width() * part), 1.0, c);
                                    }
                                }
                                let mut lj = text::LayoutJob::single_section(text, TextFormat::simple(TextStyle::Body.resolve(ui.style()), col));
                                lj.wrap = text::TextWrapping::truncate_at_width((r.right() - x - 2.0).max(1.0));
                                let g = ui.fonts(|f| f.layout_job(lj));
                                let cut = g.elided;
                                ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, col);
                                let tip = match *k { 0 => i.name.clone(), 3 => i.error.clone(), 6 if cut => fmt_date(i.last_try), 7 if cut => i.desc.clone(), _ => String::new() };
                                if (cut || *k == 3) && !tip.is_empty() {
                                    ui.interact(r, ui.id().with((i.id, *k)), Sense::hover()).on_hover_text(tip);
                                }
                            });
                        }
                        let r = row.response();
                        if r.clicked() {
                            click = Some(i.id);
                        }
                        if r.double_clicked() {
                            dbl = Some(i.id);
                        }
                        if r.secondary_clicked() && !self.sel.contains(&i.id) {
                            click = Some(i.id);
                        }
                        r.context_menu(|ui| {
                            let done = i.status == Status::Complete;
                            for (p, t, on) in [
                                (MenuPick::Open, "Open", done), (MenuPick::OpenWith, "Open with...", done), (MenuPick::Folder, "Open folder", true),
                                (MenuPick::Move, "Move/Rename", job.is_none()), (MenuPick::Redo, "Redownload", true), (MenuPick::Resume, "Resume download", !done && job.is_none()),
                                (MenuPick::Stop, "Stop download", job.is_some()), (MenuPick::Copy, "Copy address", true),
                                (MenuPick::Zip, "Preview ZIP contents", ext_of(&i.name) == "zip"),
                            ] {
                                if ui.add_enabled(on, Button::new(t)).clicked() {
                                    menu = Some((i.id, p));
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            ui.menu_button("Add to queue", |ui| {
                                for (k, q) in qs.iter().enumerate() {
                                    if ui.button(q).clicked() {
                                        menu = Some((i.id, MenuPick::Queue(k)));
                                        ui.close_menu();
                                    }
                                }
                            });
                            for (p, t, on) in [
                                (MenuPick::Unqueue, "Delete from queue", i.queued), (MenuPick::Up, "Move up in queue", i.queued),
                                (MenuPick::Down, "Move down in queue", i.queued), (MenuPick::Remove, "Remove", true), (MenuPick::Props, "Properties", true),
                            ] {
                                if ui.add_enabled(on, Button::new(t)).clicked() {
                                    menu = Some((i.id, p));
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                });
        });
        if let Some(s) = new_sort {
            self.sort = Some(s);
        }
        if let Some(id) = click {
            let pos = |x| rows.iter().position(|r| r.1 == x);
            if shift {
                if let (Some(a), Some(b)) = (self.anchor.and_then(pos), pos(id)) {
                    self.sel = rows[a.min(b)..=a.max(b)].iter().map(|r| r.1).collect();
                }
            } else if ctrl {
                if !self.sel.remove(&id) {
                    self.sel.insert(id);
                }
                self.anchor = Some(id);
            } else {
                self.sel = [id].into();
                self.anchor = Some(id);
            }
        }
        if let Some(id) = dbl {
            if self.e.job(id).is_some() {
                self.open(Kind::progress(id));
            } else {
                self.open_props(id);
            }
        }
        if let Some((id, p)) = menu {
            self.menu_pick(id, p, &qs);
        }
    }
    fn menu_pick(&mut self, id: u64, p: MenuPick, qs: &[String]) {
        let Some(i) = self.e.state().get(id).cloned() else { return };
        let many: Vec<u64> = if self.sel.contains(&id) { self.sel.iter().copied().collect() } else { vec![id] };
        match p {
            MenuPick::Open => platform::open(&i.path()),
            MenuPick::OpenWith => platform::open_with(&i.path()),
            MenuPick::Folder => {
                if i.path().exists() { platform::reveal(&i.path()) } else { platform::open(&i.dir) }
            }
            MenuPick::Move => {
                if let Some(to) = rfd::FileDialog::new().set_directory(&i.dir).set_file_name(&i.name).save_file() {
                    let ok = i.status != Status::Complete || std::fs::rename(i.path(), &to).is_ok() || (std::fs::copy(i.path(), &to).is_ok() && std::fs::remove_file(i.path()).is_ok());
                    if ok {
                        if let Some(x) = self.e.state().item(id) {
                            x.dir = to.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                            x.name = to.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            x.auto_name = false;
                        }
                    } else {
                        self.open(Kind::Note("The file couldn't be moved.".into()));
                    }
                }
            }
            MenuPick::Redo => many.iter().for_each(|i| self.e.redownload(*i)),
            MenuPick::Resume => many.iter().for_each(|i| self.resume(*i)),
            MenuPick::Stop => many.iter().for_each(|i| self.e.stop(*i)),
            MenuPick::Copy => {
                let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(i.url));
            }
            MenuPick::Zip => {
                let r = net_req(&i, &self.opts);
                self.open(Kind::zip(r, self.opts.clone(), &self.e));
            }
            MenuPick::Queue(k) => {
                let mut s = self.e.state();
                for m in many {
                    if let Some(x) = s.item(m) {
                        x.queue = qs.get(k).cloned();
                        x.tries = 0;
                    }
                }
            }
            MenuPick::Unqueue => {
                let mut s = self.e.state();
                for m in many {
                    if let Some(x) = s.item(m) {
                        x.queue = None;
                    }
                }
            }
            MenuPick::Up | MenuPick::Down => {
                let mut s = self.e.state();
                move_in_queue(&mut s, id, p == MenuPick::Up);
                self.sort = None;
            }
            MenuPick::Remove => self.open(Kind::Delete(many, false)),
            MenuPick::Props => self.open_props(id),
        }
    }
    pub fn open_grab(&mut self, k: usize) {
        let p = self.e.state().grabs.get(k).cloned();
        if let Some(p) = p {
            self.open(Kind::grab(p, Some(k)));
        }
    }
    pub fn open_props(&mut self, id: u64) {
        let i = self.e.state().get(id).cloned();
        if let Some(i) = i {
            self.open(Kind::props(i));
        }
    }
    pub fn find_next(&mut self) {
        let f = self.find.to_lowercase();
        if f.is_empty() {
            return;
        }
        self.view = View::All;
        let rows = self.ids();
        let from = self.anchor.and_then(|a| rows.iter().position(|r| r.1 == a)).map_or(0, |p| p + 1);
        let hit = {
            let s = self.e.state();
            (0..rows.len()).map(|k| rows[(from + k) % rows.len()]).find(|r| s.items.get(r.0).is_some_and(|i| i.holds(&f))).map(|r| r.1)
        };
        if let Some(id) = hit {
            self.sel = [id].into();
            self.anchor = Some(id);
        }
    }
    fn export(&mut self, ef2: bool) {
        let ext = if ef2 { "ef2" } else { "txt" };
        let Some(p) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("downloads.{ext}")).save_file() else { return };
        let mut t = String::new();
        let ids = self.ids();
        let s = self.e.state();
        for i in ids.iter().filter(|r| self.sel.len() < 2 || self.sel.contains(&r.1)).filter_map(|r| s.items.get(r.0)) {
            if ef2 {
                t += &format!("<\r\n{}\r\n", i.url);
                if !i.referer.is_empty() {
                    t += &format!("referer: {}\r\n", i.referer);
                }
                t += ">\r\n";
            } else {
                t += &format!("{}\r\n", i.url);
            }
        }
        drop(s);
        if let Err(e) = std::fs::write(p, t) {
            self.open(Kind::Note(format!("Can't save the list: {e}")));
        }
    }
    fn import(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("Lists", &["txt", "ef2"]).pick_file() else { return };
        let t = String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()).to_string();
        let mut l = vec![];
        for line in t.lines().map(str::trim) {
            if line.to_lowercase().starts_with("referer:") || line.to_lowercase().starts_with("cookie:") {
                continue;
            }
            l.extend(crate::grabber::find_links(line));
        }
        self.open(Kind::links(l));
    }
    fn quit(&mut self) {
        self.quitting = true;
        self.e.exit();
    }
}

/// What the list shows of one download, so the rest isn't copied for every frame.
struct Line {
    id: u64,
    name: String,
    category: String,
    desc: String,
    error: String,
    size: Option<u64>,
    done: u64,
    percent: Option<f32>,
    status: Status,
    last_try: i64,
    queued: bool,
}
impl Line {
    fn new(i: &Item) -> Line {
        Line {
            id: i.id, name: i.name.clone(), category: i.category.clone(), desc: i.desc.clone(), error: i.error.clone(), size: i.size, done: i.done,
            percent: i.percent(), status: i.status, last_try: i.last_try, queued: i.queue.is_some(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum MenuPick { Open, OpenWith, Folder, Move, Redo, Resume, Stop, Copy, Zip, Queue(usize), Unqueue, Up, Down, Remove, Props }

pub fn move_in_queue(s: &mut State, id: u64, up: bool) {
    let Some(p) = s.items.iter().position(|i| i.id == id) else { return };
    let q = s.items[p].queue.clone();
    let other = if up { (0..p).rev().find(|k| s.items[*k].queue == q) } else { (p + 1..s.items.len()).find(|k| s.items[*k].queue == q) };
    if let Some(o) = other {
        s.items.swap(p, o);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.events();
        if self.hide_first {
            self.frames += 1;
            if self.frames > 2 {
                self.hide_first = false;
                platform::show(false);
            }
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            if self.opts.close_to_tray && self.shot.is_none() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                platform::show(false);
            } else {
                self.e.stop_all();
                self.e.save();
            }
        }
        // links and text dropped on the window
        let drops: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in drops {
            let t = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b[..b.len().min(1 << 20)]).to_string()).unwrap_or_default();
            let l = crate::grabber::find_links(&t);
            match l.len() {
                0 => {}
                1 => self.begin_add(l[0].clone(), None),
                _ => self.open(Kind::links(l)),
            }
        }
        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Delete)) {
                self.act(Act::Delete);
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::A)) {
                self.sel = self.ids().iter().map(|r| r.1).collect();
            }
            if ctx.input(|i| i.key_pressed(Key::F3)) {
                self.find_next();
            }
            let pasted: Option<String> = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Paste(s) = e { Some(s.clone()) } else { None }));
            if let Some(t) = pasted {
                let l = crate::grabber::find_links(&t);
                match l.len() {
                    0 => {}
                    1 => self.begin_add(l[0].clone(), None),
                    _ => self.open(Kind::links(l)),
                }
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
            self.open(Kind::Find);
        }
        let bar = ctx.style().visuals.panel_fill;
        let plain = |m: Margin| Frame::NONE.fill(bar).inner_margin(m);
        TopBottomPanel::top("menu").frame(plain(Margin { left: 4, right: 0, top: 3, bottom: 0 })).show_separator_line(false).exact_height(29.0).show(ctx, |ui| self.menu(ui));
        TopBottomPanel::top("tools").frame(plain(Margin { left: 0, right: 0, top: 1, bottom: 3 })).show(ctx, |ui| self.toolbar(ui));
        if self.opts.show_categories {
            SidePanel::left("cats").frame(plain(Margin { left: 6, right: 6, top: 8, bottom: 6 })).default_width(166.0).width_range(90.0..=400.0).show(ctx, |ui| self.tree(ui));
        }
        CentralPanel::default().frame(Frame::NONE.fill(ctx.style().visuals.extreme_bg_color)).show(ctx, |ui| {
            self.list(ui);
        });
        self.show_dialogs(ctx);
        if self.opts.drop_target && !self.embed {
            self.drop_window(ctx);
        }
        if let Some(p) = self.shot.clone() {
            self.frames += 1;
            if self.frames == 120 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| i.events.iter().find_map(|e| if let Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
            if let Some(im) = img {
                if let Some(d) = p.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let ok = image::save_buffer(&p, im.as_raw(), im.size[0] as u32, im.size[1] as u32, image::ColorType::Rgba8).is_ok();
                std::process::exit(if ok { 0 } else { 1 });
            }
            ctx.request_repaint();
        }
    }
}
