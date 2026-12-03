//! The options and scheduler windows, placed as in the pictures of the original.
use super::*;
use crate::model::Options;
use crate::ui::move_in_queue;

/// Places widgets at picture coordinates (the title bar's 31 points are taken off).
pub(super) struct Pen<'a> {
    ui: &'a mut Ui,
    o: Pos2,
}
impl<'a> Pen<'a> {
    fn new(ui: &'a mut Ui, size: Vec2) -> Pen<'a> {
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        Pen { ui, o: r.min - vec2(0.0, 31.0) }
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.o + vec2(x, y), vec2(w, h))
    }
    fn cell<R>(&mut self, x: f32, y: f32, w: f32, h: f32, on: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
        let r = self.rect(x, y, w, h);
        let mut c = self.ui.new_child(UiBuilder::new().id_salt((x as i32, y as i32)).max_rect(r).layout(Layout::left_to_right(Align::Center)));
        if !on {
            c.disable();
        }
        f(&mut c)
    }
    fn ink(&self, on: bool) -> Color32 {
        if on { self.ui.visuals().text_color() } else { self.ui.visuals().weak_text_color() }
    }
    /// Text with its middle at `y`.
    fn text(&self, x: f32, y: f32, t: &str, on: bool) {
        self.ui.painter().text(self.o + vec2(x, y), Align2::LEFT_CENTER, t, FontId::proportional(12.0), self.ink(on));
    }
    fn text_r(&self, x: f32, y: f32, t: &str, on: bool) {
        self.ui.painter().text(self.o + vec2(x, y), Align2::RIGHT_CENTER, t, FontId::proportional(12.0), self.ink(on));
    }
    fn hline(&self, x: f32, y: f32, w: f32) {
        self.ui.painter().hline((self.o.x + x)..=(self.o.x + x + w), self.o.y + y, self.ui.visuals().widgets.noninteractive.bg_stroke);
    }
    /// A quiet rounded card with its caption on the edge.
    fn group(&self, x: f32, y: f32, w: f32, h: f32, t: &str) {
        let p = self.ui.painter();
        p.rect_stroke(self.rect(x, y, w, h), 6.0, self.ui.visuals().widgets.noninteractive.bg_stroke, StrokeKind::Inside);
        let g = p.layout_no_wrap(t.into(), FontId::proportional(12.0), self.ink(true));
        let at = self.o + vec2(x + 10.0, y - g.size().y / 2.0);
        p.rect_filled(Rect::from_min_size(at, g.size()).expand2(vec2(3.0, 0.0)), 0.0, self.ui.visuals().panel_fill);
        p.galley(at, g, self.ink(true));
    }
    fn button(&mut self, x: f32, y: f32, w: f32, h: f32, t: &str, on: bool) -> bool {
        self.cell(x, y, w, h, on, |ui| ui.add_sized([w, h], Button::new(t)).clicked())
    }
    fn check(&mut self, x: f32, y: f32, v: &mut bool, t: &str, on: bool) -> bool {
        self.cell(x, y - 9.0, 390.0, 18.0, on, |ui| ui.checkbox(v, t).changed())
    }
    fn radio<T: PartialEq>(&mut self, x: f32, y: f32, v: &mut T, to: T, t: &str) {
        self.cell(x, y - 9.0, 300.0, 18.0, true, |ui| ui.radio_value(v, to, t));
    }
    fn edit(&mut self, x: f32, y: f32, w: f32, h: f32, v: &mut String, on: bool, secret: bool) {
        self.cell(x, y, w, h, on, |ui| ui.add_sized([w, h], TextEdit::singleline(v).password(secret)));
    }
    fn area(&mut self, x: f32, y: f32, w: f32, h: f32, v: &mut String) {
        self.cell(x, y, w, h, true, |ui| {
            ui.vertical(|ui| {
                let r = Rect::from_min_size(ui.max_rect().min, vec2(w, h));
                let v_ = ui.visuals();
                ui.painter().rect(r, 5.0, v_.extreme_bg_color, v_.widgets.inactive.bg_stroke, StrokeKind::Inside);
                ui.set_clip_rect(ui.clip_rect().intersect(r.shrink(2.0)));
                ScrollArea::vertical().id_salt("area").max_height(h).min_scrolled_height(h).show(ui, |ui| {
                    ui.add(TextEdit::multiline(v).frame(false).desired_rows((h / 17.0) as usize).desired_width(w - 14.0).margin(Margin::symmetric(6, 4)));
                });
            });
        });
    }
    fn num<N: egui::emath::Numeric>(&mut self, x: f32, y: f32, w: f32, v: &mut N, to: N, on: bool) {
        self.cell(x, y, w, 20.0, on, |ui| ui.add_sized([w, 20.0], DragValue::new(v).range(N::from_f64(0.0)..=to)));
    }
    fn combo(&mut self, x: f32, y: f32, w: f32, v: &mut String, all: &[String], on: bool) -> bool {
        self.cell(x, y, w, 21.0, on, |ui| {
            let mut ch = false;
            ComboBox::from_id_salt("c").selected_text(v.as_str()).width(w - 8.0).show_ui(ui, |ui| {
                for a in all {
                    ch |= ui.selectable_value(v, a.clone(), a).changed();
                }
            });
            ch
        })
    }
    fn table(&mut self, x: f32, y: f32, w: f32, h: f32, cols: &[(&str, f32)], rows: &[Vec<String>], sel: &mut Option<usize>) -> bool {
        let r = self.rect(x, y, w, h);
        let line = Stroke::new(1.0_f32, self.ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.6));
        let ink = self.ink(true);
        let p = self.ui.painter().with_clip_rect(r);
        p.rect(r, 6.0, self.ui.visuals().extreme_bg_color, self.ui.visuals().widgets.noninteractive.bg_stroke, StrokeKind::Inside);
        let mut cx = r.left();
        for (t, cw) in cols {
            p.text(pos2(cx + 6.0, r.top() + 13.0), Align2::LEFT_CENTER, *t, FontId::proportional(12.0), ink);
            cx += cw;
            p.vline(cx, r.y_range(), line);
        }
        let mut ly = r.top() + 25.0;
        while ly < r.bottom() {
            p.hline(r.x_range(), ly, line);
            ly += 17.0;
        }
        let mut dbl = false;
        self.cell(x + 1.0, y + 25.0, w - 2.0, h - 26.0, true, |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(r));
            ui.vertical(|ui| ScrollArea::vertical().id_salt("t").auto_shrink(false).show_rows(ui, 17.0, rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for k in range {
                    let (rr, resp) = ui.allocate_exact_size(vec2(w - 4.0, 17.0), Sense::click());
                    let on = *sel == Some(k);
                    if on {
                        ui.painter().rect_filled(rr, 4.0, ui.visuals().selection.bg_fill);
                    }
                    let col = ink;
                    let mut cx = rr.left();
                    for (c, t) in rows[k].iter().enumerate() {
                        let cw = cols[c].1;
                        let clip = Rect::from_min_size(pos2(cx, rr.top()), vec2(cw - 3.0, 17.0));
                        ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).text(pos2(cx + 5.0, rr.center().y), Align2::LEFT_CENTER, t, FontId::proportional(12.0), col);
                        cx += cw;
                    }
                    if resp.clicked() {
                        *sel = Some(k);
                    }
                    dbl |= resp.double_clicked();
                }
            }));
        });
        dbl
    }
    fn title(&mut self, t: &str) {
        self.ui.painter().text(self.o + vec2(22.0, 95.0), Align2::LEFT_CENTER, t, FontId::new(15.0, FontFamily::Name("bold".into())), self.ink(true));
    }
}
/// Small windows opened from an options page.
pub(super) enum Sub {
    Keys,
    Menu,
    Panels,
    Progress,
    Start,
    Virus,
    Addrs,
    Cat(Option<usize>, String, String, String),
    Conn(Option<usize>, String, u32),
    Login(Option<usize>, Login),
    Socks,
}

const TABS: [(usize, &str); 9] = [
    (0, "General"), (1, "File types"), (2, "Save to"), (3, "Downloads"), (4, "Connection"),
    (5, "Proxy / Socks"), (6, "Sites Logins"), (7, "Dial Up / VPN"), (8, "Sounds"),
];

impl App {
    pub(super) fn options(&mut self, ui: &mut Ui, d: &mut OptD) -> bool {
        let mut keep = true;
        let mut p = Pen::new(ui, vec2(432.0, 502.0));
        for (n, row) in [&TABS[..5], &TABS[5..]].iter().enumerate() {
            let w = 400.0 / row.len() as f32;
            for (k, (t, name)) in row.iter().enumerate() {
                let r = p.rect(16.0 + w * k as f32, 34.0 + 22.0 * n as f32, w, 21.0);
                if crate::chrome::tab(p.ui, Id::new(("opttab", *t)), r, name, d.tab == *t) {
                    d.tab = *t;
                    d.row = None;
                }
            }
        }
        p.hline(16.0, 79.0, 400.0);
        match d.tab {
            0 => self.opt_general(&mut p, d),
            1 => opt_types(&mut p, d),
            2 => opt_save(&mut p, d),
            3 => opt_downloads(&mut p, d),
            4 => opt_conn(&mut p, d),
            5 => opt_proxy(&mut p, d),
            6 => opt_logins(&mut p, d),
            7 => opt_dial(&mut p, d),
            _ => opt_sounds(&mut p, d),
        }
        if p.button(270.0, 503.0, 73.0, 20.0, "OK", true) {
            let mut o = d.o.clone();
            // things changed outside this window meanwhile
            o.dark = self.opts.dark;
            o.font = self.opts.font;
            o.cols = self.opts.cols;
            o.history = self.opts.history.clone();
            o.drop_target = self.opts.drop_target;
            o.big_toolbar = self.opts.big_toolbar;
            o.show_categories = self.opts.show_categories;
            o.close_to_tray = self.opts.close_to_tray;
            o.speed_on = self.opts.speed_on;
            o.speed_kb = self.opts.speed_kb;
            if !o.dial_save {
                o.dial_pass = Secret::default();
            }
            self.set_opts(o);
            keep = false;
        }
        if p.button(351.0, 503.0, 73.0, 20.0, "Help", true) {
            self.open(Kind::Note("Changes apply when you press OK. Close the window to leave everything as it was.".into()));
        }
        let ctx = p.ui.ctx().clone();
        if let Some(s) = &mut d.sub {
            let o = &mut d.o;
            let mut close = None;
            Modal::new(Id::new("optsub")).show(&ctx, |ui| {
                ui.set_width(330.0);
                match s {
                    Sub::Keys => {
                        let all: Vec<String> = ["Alt", "Ctrl", "Shift", "None"].iter().map(|s| s.to_string()).collect();
                        ui.label("Hold this key while clicking a link to");
                        combo(ui, "pk", "Prevent download", &mut o.prevent_key, &all);
                        combo(ui, "fk", "Force download", &mut o.force_key, &all);
                    }
                    Sub::Menu => {
                        ui.checkbox(&mut o.link_menu, "Show \"Download with PDM\" in the right-click menu");
                    }
                    Sub::Panels => {
                        ui.checkbox(&mut o.panels, "Show the download panel over videos");
                    }
                    Sub::Progress => {
                        ui.checkbox(&mut o.show_progress, "Show the progress window");
                        ui.checkbox(&mut o.progress_minimized, "Open it behind other windows");
                    }
                    Sub::Start => {
                        ui.checkbox(&mut o.show_info, "Show the start window before downloading");
                        ui.horizontal(|ui| {
                            ui.label("If the file already exists:");
                            ui.radio_value(&mut o.duplicate, 0, "Add a number");
                            ui.radio_value(&mut o.duplicate, 1, "Overwrite");
                        });
                    }
                    Sub::Virus => {
                        file_field(ui, "Scanner program", &mut o.virus_exe);
                        field(ui, "Parameters", &mut o.virus_args);
                        field(ui, "File types", &mut o.virus_exts);
                    }
                    Sub::Addrs => {
                        ui.label("One address per line; * stands for anything");
                        ui.add(TextEdit::multiline(&mut o.skip_addrs).desired_rows(8).desired_width(f32::INFINITY));
                    }
                    Sub::Cat(_, n, e, si) => {
                        field(ui, "Category", n);
                        field(ui, "File types", e);
                        field(ui, "Only from sites", si);
                    }
                    Sub::Conn(_, s, n) => {
                        field(ui, "Server", s);
                        ui.horizontal(|ui| {
                            ui.label("Connections");
                            ui.add(DragValue::new(n).range(1..=32));
                        });
                    }
                    Sub::Login(_, l) => {
                        field(ui, "Site/path", &mut l.site);
                        field(ui, "User", &mut l.user);
                        secret(ui, "Password", &mut l.pass.0);
                        ui.weak("Kept encrypted for your Windows account.");
                    }
                    Sub::Socks => {
                        let all: Vec<String> = ["http", "https", "socks4", "socks5", "socks5h"].iter().map(|s| s.to_string()).collect();
                        combo(ui, "pt", "Type", &mut o.proxy_type, &all);
                        field(ui, "Not for sites", &mut o.proxy_skip);
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok = match s {
                        Sub::Cat(k, n, ..) => !n.trim().is_empty() && !o.categories.iter().enumerate().any(|(i, c)| c.name == *n && Some(i) != *k),
                        Sub::Conn(_, s, _) => !s.trim().is_empty() && !s.trim().contains(char::is_whitespace),
                        Sub::Login(_, l) => !l.site.trim().is_empty(),
                        _ => true,
                    };
                    if ui.add_enabled(ok, Button::new("   OK   ")).clicked() {
                        close = Some(true);
                    }
                    if matches!(s, Sub::Cat(..) | Sub::Conn(..) | Sub::Login(..)) && ui.button("Cancel").clicked() {
                        close = Some(false);
                    }
                    if let Sub::Cat(Some(k), ..) = s {
                        if ui.button("Delete category").clicked() {
                            o.categories.remove(*k);
                            d.cat = o.categories.iter().position(|c| c.name == "General").unwrap_or(0);
                            close = Some(false);
                        }
                    }
                });
            });
            if let Some(save) = close {
                match d.sub.take() {
                    Some(Sub::Cat(k, n, e, si)) if save => match k.and_then(|k| d.o.categories.get_mut(k)) {
                        Some(c) => {
                            c.name = n;
                            c.exts = e;
                            c.sites = si;
                        }
                        None => {
                            let dir = downloads_dir().join(clean_name(&n));
                            d.o.categories.insert(0, Category { name: n, exts: e, sites: si, dir, remember: true });
                            d.cat = 0;
                        }
                    },
                    Some(Sub::Conn(k, s, n)) if save => {
                        let mut l: Vec<String> = d.o.conn_exceptions.lines().map(String::from).collect();
                        let t = format!("{} {n}", s.trim());
                        match k.filter(|k| *k < l.len()) {
                            Some(k) => l[k] = t,
                            None => l.push(t),
                        }
                        d.o.conn_exceptions = l.join("\n");
                    }
                    Some(Sub::Login(k, l)) if save => match k.and_then(|k| d.o.logins.get_mut(k)) {
                        Some(x) => *x = l,
                        None => d.o.logins.push(l),
                    },
                    _ => {}
                }
            }
        }
        keep
    }

    fn opt_general(&mut self, p: &mut Pen, d: &mut OptD) {
        p.title("Browser/System Integration");
        p.text_r(309.0, 126.0, if d.o.browser_capture { "Advanced browser integration is enabled" } else { "Advanced browser integration is off" }, true);
        if p.button(320.0, 115.0, 73.0, 21.0, "Set up...", true) {
            self.open(Kind::Addon);
        }
        p.check(31.0, 156.0, &mut d.o.run_at_startup, "Launch Parallel Download Manager on startup", true);
        p.check(31.0, 175.0, &mut d.o.clipboard, "Automatically start downloading of URLs placed to clipboard", true);
        p.group(19.0, 217.0, 391.0, 205.0, "Capture downloads from the following browsers:");
        let r = p.rect(31.0, 229.0, 362.0, 122.0);
        p.ui.painter().rect(r, 6.0, p.ui.visuals().extreme_bg_color, p.ui.visuals().widgets.noninteractive.bg_stroke, StrokeKind::Inside);
        for (k, b) in d.o.browsers.iter_mut().enumerate() {
            p.check(37.0, 240.0 + k as f32 * 17.0, &mut b.1, &b.0, true);
        }
        p.check(31.0, 367.0, &mut d.o.browser_capture, "Capture downloads from browsers", true);
        p.hline(33.0, 385.0, 360.0);
        p.text_r(309.0, 405.0, "Customize keys to prevent or force downloading", true);
        if p.button(320.0, 395.0, 73.0, 20.0, "Keys...", true) {
            d.sub = Some(Sub::Keys);
        }
        p.text_r(309.0, 443.0, "Customize menu items in context menu of browsers", true);
        if p.button(320.0, 433.0, 73.0, 20.0, "Edit...", true) {
            d.sub = Some(Sub::Menu);
        }
        p.text_r(309.0, 474.0, "Customize download panels in browsers", true);
        if p.button(320.0, 464.0, 73.0, 20.0, "Edit...", true) {
            d.sub = Some(Sub::Panels);
        }
    }
}

fn opt_types(p: &mut Pen, d: &mut OptD) {
    p.title("Downloaded file types");
    p.text(22.0, 124.0, "Automatically start downloading the following file types:", true);
    p.area(22.0, 136.0, 381.0, 58.0, &mut d.o.auto_exts);
    if p.button(317.0, 202.0, 73.0, 20.0, "Default", true) {
        d.o.auto_exts = Options::default().auto_exts;
    }
    p.text(22.0, 243.0, "Don't start downloading automatically from the following sites:", true);
    p.area(22.0, 255.0, 381.0, 48.0, &mut d.o.skip_sites);
    p.text(22.0, 315.0, "(separate names by spaces)", true);
    if p.button(317.0, 311.0, 73.0, 20.0, "Default", true) {
        d.o.skip_sites = Options::default().skip_sites;
    }
    p.text(22.0, 349.0, "Don't start downloading automatically from the following addresses:", true);
    if p.button(23.0, 360.0, 135.0, 21.0, "Edit list ...", true) {
        d.sub = Some(Sub::Addrs);
    }
}

fn opt_save(p: &mut Pen, d: &mut OptD) {
    p.title("Categories, file types, folders");
    p.group(22.0, 122.0, 381.0, 199.0, "Save To...");
    p.text(31.0, 149.0, "Category", true);
    let names: Vec<String> = d.o.categories.iter().map(|c| c.name.clone()).collect();
    d.cat = d.cat.min(names.len().saturating_sub(1));
    let mut cur = names.get(d.cat).cloned().unwrap_or_default();
    if p.combo(31.0, 162.0, 211.0, &mut cur, &names, true) {
        d.cat = names.iter().position(|n| *n == cur).unwrap_or(0);
    }
    if p.button(320.0, 131.0, 73.0, 21.0, "New", true) {
        d.sub = Some(Sub::Cat(None, String::new(), String::new(), String::new()));
    }
    if p.button(320.0, 163.0, 73.0, 21.0, "Edit...", cur != "General") {
        let c = &d.o.categories[d.cat];
        d.sub = Some(Sub::Cat(Some(d.cat), c.name.clone(), c.exts.clone(), c.sites.clone()));
    }
    p.text(31.0, 202.0, &format!("Automatically put in \"{cur}\" category the following file types:"), true);
    let c = &mut d.o.categories[d.cat];
    let mut t = if c.name == "General" { "The file types that are not listed in any other category".to_string() } else { c.exts.clone() };
    p.edit(31.0, 211.0, 362.0, 22.0, &mut t, false, false);
    p.text(31.0, 252.0, &format!("Default download directory for \"{cur}\" category"), true);
    let mut s = c.dir.to_string_lossy().to_string();
    p.edit(31.0, 266.0, 281.0, 22.0, &mut s, true, false);
    c.dir = s.into();
    if p.button(320.0, 266.0, 73.0, 21.0, "Browse", true) {
        if let Some(f) = rfd::FileDialog::new().set_directory(&c.dir).pick_folder() {
            c.dir = f;
        }
    }
    p.check(31.0, 304.0, &mut c.remember, &format!("Change folder for \"{cur}\" category on last selected"), true);
    p.check(33.0, 339.0, &mut d.o.server_time, "Set file creation date as provided by the server", true);
    p.group(22.0, 361.0, 381.0, 117.0, "Temporary directory");
    let mut s = d.o.temp.to_string_lossy().to_string();
    p.edit(31.0, 375.0, 281.0, 22.0, &mut s, true, false);
    d.o.temp = s.into();
    if p.button(318.0, 376.0, 73.0, 20.0, "Browse", true) {
        if let Some(f) = rfd::FileDialog::new().set_directory(&d.o.temp).pick_folder() {
            d.o.temp = f;
        }
    }
    for (k, t) in ["File parts are kept here while downloading.", "Using a different drive from the Save To folders can put files together", "faster. Finish unfinished downloads before changing it."].iter().enumerate() {
        p.text(31.0, 411.0 + k as f32 * 15.0, t, true);
    }
}

fn opt_downloads(p: &mut Pen, d: &mut OptD) {
    p.title("Default download settings");
    for (y, t, s) in [(126.0, "Customize \"Download progress\" dialog", 0), (158.0, "Customize Start download dialog", 1), (460.0, "Virus checking settings", 2)] {
        p.text_r(309.0, y, t, true);
        if p.button(320.0, y - 11.0, 73.0, 21.0, "Edit...", true) {
            d.sub = Some([Sub::Progress, Sub::Start, Sub::Virus].into_iter().nth(s).unwrap());
        }
    }
    p.check(25.0, 190.0, &mut d.o.show_complete, "Show download complete dialog", true);
    p.text(31.0, 223.0, "Note: These settings don't relate to queue processing", true);
    p.hline(22.0, 238.0, 380.0);
    p.check(25.0, 258.0, &mut d.o.queue_panel, "Show queue selection panel on closing batch download dialogs", true);
    p.check(25.0, 283.0, &mut d.o.ignore_modified, "Ignore file modification time changes when resuming a download", true);
    p.hline(22.0, 307.0, 380.0);
    p.text(22.0, 324.0, "If a duplicate download link is added:", true);
    let all: Vec<String> = ["Show a dialog and ask what to do.", "Add it again with a numbered file name.", "Resume it, or show the finished download."].iter().map(|s| s.to_string()).collect();
    let mut v = all[(d.o.dup_link as usize).min(2)].clone();
    if p.combo(22.0, 335.0, 380.0, &mut v, &all, true) {
        d.o.dup_link = all.iter().position(|a| *a == v).unwrap_or(0) as u8;
    }
    p.hline(22.0, 367.0, 380.0);
    p.text(22.0, 385.0, "User-Agent for manually added downloads:", true);
    p.edit(22.0, 398.0, 380.0, 22.0, &mut d.o.user_agent, true, false);
    p.hline(22.0, 435.0, 380.0);
}

fn opt_conn(p: &mut Pen, d: &mut OptD) {
    p.title("Connections and Limits");
    p.group(22.0, 128.0, 381.0, 196.0, "Max. connections number");
    p.text_r(260.0, 149.0, "Default max. conn. number", true);
    let all: Vec<String> = [1, 2, 4, 8, 16, 24, 32].iter().map(|n: &i32| n.to_string()).collect();
    let mut v = d.o.max_conn.to_string();
    if p.combo(269.0, 138.0, 101.0, &mut v, &all, true) {
        d.o.max_conn = v.parse().unwrap_or(8);
    }
    p.hline(31.0, 167.0, 362.0);
    p.text(33.0, 179.0, "Exceptions:", true);
    let rows: Vec<Vec<String>> = d.o.conn_exceptions.lines().map(|l| l.split_whitespace().take(2).map(String::from).collect()).collect();
    let dbl = p.table(31.0, 188.0, 281.0, 122.0, &[("Server", 212.0), ("Number", 50.0)], &rows, &mut d.row);
    let sel = d.row.filter(|k| *k < rows.len());
    if p.button(320.0, 199.0, 73.0, 21.0, "New", true) {
        d.sub = Some(Sub::Conn(None, String::new(), 1));
    }
    if p.button(320.0, 228.0, 73.0, 21.0, "Delete", sel.is_some()) {
        let keep: Vec<&str> = d.o.conn_exceptions.lines().enumerate().filter(|(k, _)| Some(*k) != sel).map(|x| x.1).collect();
        d.o.conn_exceptions = keep.join("\n");
        d.row = None;
    }
    if p.button(320.0, 258.0, 73.0, 21.0, "Edit", sel.is_some()) || (dbl && sel.is_some()) {
        let r = &rows[sel.unwrap()];
        d.sub = Some(Sub::Conn(sel, r.first().cloned().unwrap_or_default(), r.get(1).and_then(|n| n.parse().ok()).unwrap_or(1)));
    }
    p.group(22.0, 342.0, 381.0, 81.0, "                             ");
    p.check(38.0, 342.0, &mut d.o.quota_on, "Download limits", true);
    let on = d.o.quota_on;
    p.text_r(171.0, 368.0, "Download no more than", on);
    p.num(179.0, 357.0, 36.0, &mut d.o.quota_mb, 10_000_000, on);
    p.text(222.0, 368.0, "MBytes", on);
    p.text_r(171.0, 387.0, "every", on);
    p.num(179.0, 378.0, 36.0, &mut d.o.quota_hours, 720, on);
    p.text(225.0, 387.0, "hours", on);
    p.check(38.0, 409.0, &mut d.o.quota_warn, "Show warning before stopping downloads", on);
    p.text(25.0, 446.0, "Wait for an answer", true);
    p.num(135.0, 436.0, 36.0, &mut d.o.timeout, 600, true);
    p.text(177.0, 446.0, "seconds, tries in a row", true);
    p.num(310.0, 436.0, 36.0, &mut d.o.retries, 1000, true);
}

fn opt_proxy(p: &mut Pen, d: &mut OptD) {
    p.title("Proxy / socks configuration");
    if p.button(308.0, 87.0, 93.0, 21.0, "Get System", true) {
        if let Some((h, port)) = platform::system_proxy() {
            d.o.proxy = ProxyMode::Manual;
            d.o.proxy_host = h;
            d.o.proxy_port = port;
        } else {
            d.o.proxy = ProxyMode::System;
        }
    }
    p.check(31.0, 132.0, &mut d.o.proxy_retry, "", true);
    p.text(47.0, 126.0, "If a download taken from the browser fails to connect,", true);
    p.text(47.0, 139.0, "try it once more with the system's proxy", true);
    p.hline(22.0, 155.0, 378.0);
    let o = &mut d.o;
    p.radio(22.0, 170.0, &mut o.proxy, ProxyMode::None, "No proxy/socks");
    p.hline(22.0, 185.0, 378.0);
    p.radio(22.0, 200.0, &mut o.proxy, ProxyMode::System, "Use system settings");
    p.hline(22.0, 213.0, 378.0);
    p.radio(22.0, 227.0, &mut o.proxy, ProxyMode::Script, "Use automatic configuration script");
    let s = o.proxy == ProxyMode::Script;
    p.text(33.0, 250.0, "Address", s);
    p.edit(91.0, 240.0, 305.0, 22.0, &mut o.proxy_script, s, false);
    p.hline(22.0, 268.0, 378.0);
    p.radio(22.0, 283.0, &mut o.proxy, ProxyMode::Manual, "Manual proxy/socks configuration");
    let m = o.proxy == ProxyMode::Manual;
    for (x, t) in [(31.0, "Proxy server address"), (172.0, "Port"), (230.0, "UserName"), (313.0, "Password")] {
        p.text(x, 300.0, t, m);
    }
    p.edit(31.0, 312.0, 137.0, 23.0, &mut o.proxy_host, m, false);
    p.num(172.0, 314.0, 52.0, &mut o.proxy_port, 65535, m);
    p.edit(230.0, 312.0, 78.0, 23.0, &mut o.proxy_user, m, false);
    p.edit(313.0, 312.0, 83.0, 23.0, &mut o.proxy_pass.0, m, true);
    p.text(31.0, 347.0, "Use this proxy for the following protocols:", m);
    p.check(31.0, 366.0, &mut o.proxy_http, "http", m);
    p.check(97.0, 366.0, &mut o.proxy_https, "https", m);
    // the program connects to FTP servers directly
    p.check(175.0, 366.0, &mut false, "ftp", false);
    if p.button(236.0, 365.0, 159.0, 21.0, "Advanced / Socks...", m) {
        d.sub = Some(Sub::Socks);
    }
    p.hline(22.0, 465.0, 378.0);
    p.check(28.0, 478.0, &mut d.o.ftp_pasv, "Use FTP in PASV mode", true);
}

fn opt_logins(p: &mut Pen, d: &mut OptD) {
    p.title("User names and passwords for servers/sites");
    let rows: Vec<Vec<String>> = d.o.logins.iter().map(|l| vec![l.site.clone(), l.user.clone(), "****".into()]).collect();
    let dbl = p.table(22.0, 119.0, 383.0, 280.0, &[("Site/path", 241.0), ("User", 70.0), ("Passw...", 55.0)], &rows, &mut d.row);
    let sel = d.row.filter(|k| *k < rows.len());
    if p.button(32.0, 407.0, 73.0, 21.0, "New", true) {
        d.sub = Some(Sub::Login(None, Login::default()));
    }
    if p.button(126.0, 407.0, 73.0, 21.0, "Edit", sel.is_some()) || (dbl && sel.is_some()) {
        d.sub = Some(Sub::Login(sel, d.o.logins[sel.unwrap()].clone()));
    }
    if p.button(221.0, 407.0, 73.0, 21.0, "Remove", sel.is_some()) {
        d.o.logins.remove(sel.unwrap());
        d.row = None;
    }
}

fn opt_dial(p: &mut Pen, d: &mut OptD) {
    p.title("Dial up / VPN settings");
    let o = &mut d.o;
    p.check(23.0, 130.0, &mut o.dial_on, "Use Windows Dial Up / VPN Networking", true);
    let on = o.dial_on;
    p.group(22.0, 152.0, 381.0, 172.0, "Connection options");
    p.text_r(122.0, 181.0, "Connection:", on);
    let all = platform::dial_entries();
    p.combo(131.0, 170.0, 234.0, &mut o.dial_entry, &all, on);
    p.text_r(122.0, 217.0, "User name:", on);
    p.edit(131.0, 206.0, 176.0, 23.0, &mut o.dial_user, on, false);
    p.text_r(122.0, 252.0, "Password:", on);
    p.edit(131.0, 240.0, 176.0, 23.0, &mut o.dial_pass.0, on, true);
    p.check(131.0, 281.0, &mut o.dial_save, "Save password", on);
    if p.button(314.0, 293.0, 73.0, 20.0, "Connect", on && !o.dial_entry.is_empty()) {
        let o = o.clone();
        std::thread::spawn(move || platform::dial(&o.dial_entry, &o.dial_user, &o.dial_pass.0, 1, 0));
    }
    p.group(22.0, 337.0, 381.0, 79.0, "Redial options");
    p.text_r(228.0, 360.0, "Redial attempts (zero if endlessly):", on);
    p.num(238.0, 350.0, 42.0, &mut o.redial, 1000, on);
    p.text(287.0, 360.0, "times", on);
    p.text_r(228.0, 392.0, "Time between redial attempts:", on);
    p.num(238.0, 382.0, 42.0, &mut o.redial_wait, 3600, on);
    p.text(287.0, 392.0, "seconds", on);
}

fn opt_sounds(p: &mut Pen, d: &mut OptD) {
    p.title("Sound settings");
    p.group(26.0, 128.0, 384.0, 299.0, "Select sounds for events");
    let o = &mut d.o;
    let ev = [
        (&mut o.sound_done_on, &mut o.sound_done, "Download complete"),
        (&mut o.sound_fail_on, &mut o.sound_fail, "Download failed"),
        (&mut o.sound_start_on, &mut o.sound_start, "Queue processing started"),
        (&mut o.sound_queue_on, &mut o.sound_queue, "Queue processing stopped/finished"),
    ];
    let rows: Vec<Vec<String>> = ev.iter().map(|e| vec![format!("      {}", e.2), e.1.clone()]).collect();
    p.table(34.0, 138.0, 367.0, 250.0, &[("Event", 192.0), ("Sound file", 400.0)], &rows, &mut d.row);
    let sel = d.row.filter(|k| *k < 4);
    let browse = p.button(107.0, 397.0, 73.0, 21.0, "Browse...", sel.is_some());
    let play = p.button(242.0, 397.0, 73.0, 21.0, "Play", sel.is_some());
    for (k, (on, file, _)) in ev.into_iter().enumerate() {
        p.cell(40.0, 164.0 + 17.0 * k as f32, 16.0, 17.0, true, |ui| ui.checkbox(on, ""));
        if sel == Some(k) {
            if browse {
                if let Some(f) = rfd::FileDialog::new().add_filter("Sounds", &["wav"]).pick_file() {
                    *file = f.to_string_lossy().to_string();
                    *on = true;
                }
            }
            if play {
                let f = file.clone();
                std::thread::spawn(move || platform::sound(&f));
            }
        }
    }
}

impl App {
    pub(super) fn scheduler(&mut self, ui: &mut Ui, d: &mut SchedD) -> bool {
        let mut keep = true;
        let mut p = Pen::new(ui, vec2(653.0, 461.0));
        p.text(18.0, 52.0, "Queues", true);
        let r = p.rect(12.0, 70.0, 173.0, 379.0);
        p.ui.painter().rect(r, 6.0, p.ui.visuals().extreme_bg_color, p.ui.visuals().widgets.noninteractive.bg_stroke, StrokeKind::Inside);
        let n = d.qs.len();
        d.sel = d.sel.min(n); // n = Download limits
        for k in 0..=n {
            let r = p.rect(16.0, 74.0 + 25.0 * k as f32, 165.0, 24.0);
            let resp = p.ui.interact(r, Id::new(("schedq", k)), Sense::click());
            let name = if k == n { "Download limits" } else { d.qs[k].name.as_str() };
            let v = p.ui.visuals();
            if d.sel == k || resp.hovered() {
                p.ui.painter().rect_filled(r, 4.0, if d.sel == k { v.selection.bg_fill } else { v.widgets.hovered.weak_bg_fill });
            }
            p.ui.painter().text(r.left_center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.0), p.ink(true));
            let ic = Rect::from_center_size(r.left_center() + vec2(14.0, 0.0), vec2(16.0, 16.0));
            crate::chrome::glyph(p.ui.painter(), ic, if k == n { "Limits" } else if d.qs[k].sync { "Sync" } else { "Queue" }, p.ink(true));
            if resp.clicked() {
                d.sel = k;
                d.row = None;
            }
        }
        if p.button(22.0, 458.0, 73.0, 21.0, "New queue", true) {
            d.newq = Some(format!("Queue # {}", n + 1));
        }
        if p.button(103.0, 458.0, 73.0, 21.0, "Delete", d.sel > 1 && d.sel < n) {
            d.removed.push(d.qs.remove(d.sel).name);
            d.sel = 0;
        }
        let sep = p.rect(198.0, 37.0, 1.0, 445.0);
        p.ui.painter().vline(sep.left(), sep.y_range(), p.ui.visuals().widgets.noninteractive.bg_stroke);
        let limits = d.sel >= d.qs.len();
        let title = if limits { "Download limits".to_string() } else { d.qs[d.sel].name.clone() };
        let tp = p.o + vec2(638.0, 58.0);
        p.ui.painter().text(tp, Align2::RIGHT_CENTER, &title, FontId::new(13.0, FontFamily::Name("bold".into())), p.ink(true));
        p.hline(216.0, 70.0, 424.0);
        if limits {
            let mut o = self.opts.clone();
            p.check(240.0, 100.0, &mut o.quota_on, "Use download limits", true);
            let on = o.quota_on;
            p.text(240.0, 132.0, "Download no more than", on);
            p.num(375.0, 122.0, 50.0, &mut o.quota_mb, 10_000_000, on);
            p.text(432.0, 132.0, "MBytes every", on);
            p.num(510.0, 122.0, 40.0, &mut o.quota_hours, 720, on);
            p.text(556.0, 132.0, "hours", on);
            p.check(240.0, 160.0, &mut o.quota_warn, "Show warning before stopping downloads", on);
            let a = &self.opts;
            if (o.quota_on, o.quota_mb, o.quota_hours, o.quota_warn) != (a.quota_on, a.quota_mb, a.quota_hours, a.quota_warn) {
                self.set_opts(o);
            }
        } else {
            for (k, t, x, w) in [(0, "Schedule", 216.0, 70.0), (1, "Files in the queue", 288.0, 120.0)] {
                let r = p.rect(x, 47.0, w, 22.0);
                if crate::chrome::tab(p.ui, Id::new(("schedtab", k)), r, t, d.tab == k) {
                    d.tab = k;
                }
            }
            if d.tab == 0 {
                let q = &mut d.qs[d.sel];
                p.cell(228.0, 80.0, 400.0, 360.0, true, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(395.0);
                        schedule_page(ui, q);
                    });
                });
            } else {
                p.text(243.0, 91.0, "Download", true);
                p.num(298.0, 80.0, 38.0, &mut d.qs[d.sel].max_active, 32, true);
                p.text(343.0, 91.0, "files at the same time", true);
                let files: Vec<Item> = self.e.state().items.iter().filter(|i| i.queue.as_ref() == Some(&title)).cloned().collect();
                let rows: Vec<Vec<String>> = files
                    .iter()
                    .map(|f| {
                        let sp = self.e.job(f.id).map(|j| j.speed.load(Ordering::Relaxed)).unwrap_or(0);
                        let st = match f.status {
                            Status::Complete => "Complete".into(),
                            Status::Error => "Error".into(),
                            _ => f.percent().map(|x| format!("{:.1}%", x * 100.0)).unwrap_or_default(),
                        };
                        let left = f.size.filter(|_| sp > 0).map(|s| fmt_time(s.saturating_sub(f.done) / sp)).unwrap_or_default();
                        vec![f.name.clone(), f.size.map(fmt_size).unwrap_or_default(), st, left]
                    })
                    .collect();
                p.table(230.0, 108.0, 396.0, 294.0, &[("File Name", 192.0), ("Size", 67.0), ("Status", 52.0), ("Time left", 67.0)], &rows, &mut d.row);
                let sel = d.row.filter(|k| *k < files.len());
                if p.button(233.0, 413.0, 21.0, 21.0, "\u{2193}", sel.is_some_and(|k| k + 1 < files.len())) {
                    let k = sel.unwrap();
                    move_in_queue(&mut self.e.state(), files[k].id, false);
                    d.row = Some(k + 1);
                }
                if p.button(263.0, 413.0, 21.0, 21.0, "\u{2191}", sel.is_some_and(|k| k > 0)) {
                    let k = sel.unwrap();
                    move_in_queue(&mut self.e.state(), files[k].id, true);
                    d.row = Some(k - 1);
                }
                if p.button(290.0, 413.0, 21.0, 21.0, "\u{00D7}", sel.is_some()) {
                    if let Some(i) = self.e.state().item(files[sel.unwrap()].id) {
                        i.queue = None;
                    }
                    d.row = None;
                }
            }
        }
        let running = self.e.state().queues.iter().any(|q| q.name == title && q.running);
        if p.button(217.0, 458.0, 73.0, 21.0, "Start now", !limits && !running) {
            self.apply_queues(d);
            self.e.start_queue(&title);
        }
        if p.button(298.0, 458.0, 73.0, 21.0, "Stop", running) {
            self.e.stop_queue(&title);
        }
        if p.button(391.0, 458.0, 73.0, 21.0, "Help", true) {
            self.open(Kind::Note(SCHED_HELP.into()));
        }
        if p.button(485.0, 458.0, 73.0, 21.0, "Apply", !limits) {
            self.apply_queues(d);
        }
        if p.button(566.0, 458.0, 73.0, 21.0, "Close", true) {
            keep = false;
        }
        let ctx = p.ui.ctx().clone();
        if let Some(name) = &mut d.newq {
            let mut done = None;
            Modal::new(Id::new("newq")).show(&ctx, |ui| {
                ui.set_width(265.0);
                ui.strong("Enter queue name");
                ui.label("Enter a name for the new queue that will be displayed in the list of queues");
                ui.add(TextEdit::singleline(name).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    ui.add_space(45.0);
                    let ok = !name.trim().is_empty() && !d.qs.iter().any(|q| q.name == *name);
                    if ui.add_enabled(ok, Button::new("OK").min_size(vec2(73.0, 20.0))).clicked() {
                        done = Some(true);
                    }
                    if ui.add(Button::new("Cancel").min_size(vec2(73.0, 20.0))).clicked() {
                        done = Some(false);
                    }
                });
            });
            if let Some(add) = done {
                let name = d.newq.take().unwrap();
                if add {
                    d.qs.push(Queue { name, ..Default::default() });
                    d.sel = d.qs.len() - 1;
                }
            }
        }
        keep
    }
    fn apply_queues(&mut self, d: &mut SchedD) {
        for r in &d.removed {
            self.e.stop_queue(r);
        }
        let mut s = self.e.state();
        for q in &mut d.qs {
            if let Some(o) = s.queues.iter().find(|o| o.name == q.name) {
                q.running = o.running;
                q.last_run = o.last_run;
            }
        }
        s.queues = d.qs.clone();
        for i in &mut s.items {
            if i.queue.as_ref().map(|q| d.removed.contains(q)).unwrap_or(false) {
                i.queue = None;
            }
        }
        d.removed.clear();
        drop(s);
        self.e.save();
    }
}
pub const SCHED_HELP: &str = "Put downloads in a queue, then set when the queue starts and stops. A synchronization queue checks its files again and downloads those that changed. Press Apply to keep changes.";

fn schedule_page(ui: &mut Ui, q: &mut Queue) {
    ui.horizontal(|ui| {
        ui.radio_value(&mut q.sync, false, "One-time downloading");
        ui.radio_value(&mut q.sync, true, "Periodic synchronization");
    });
    ui.checkbox(&mut q.sched, "Use the schedule below");
    ui.add_enabled_ui(q.sched, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut q.start_on, "Start download at");
            super::more::time_field(ui, "t1", &mut q.start);
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut q.daily, true, "Daily");
            ui.radio_value(&mut q.daily, false, "Once at (year-month-day)");
            ui.add_enabled(!q.daily, TextEdit::singleline(&mut q.once).desired_width(90.0));
        });
        ui.add_enabled_ui(q.daily, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, n) in ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"].iter().enumerate() {
                    ui.checkbox(&mut q.days[k], *n);
                }
            });
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut q.repeat_on, "Start again every");
            ui.add(DragValue::new(&mut q.repeat_hours).range(1..=168));
            ui.label("hours");
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut q.stop_on, "Stop download at");
            super::more::time_field(ui, "t2", &mut q.stop);
        });
    });
    ui.horizontal(|ui| {
        ui.label("Number of retries for each file if it fails");
        ui.add(DragValue::new(&mut q.retries).range(0..=1000));
    });
    ui.separator();
    ui.label("When done");
    file_field(ui, "Open this file", &mut q.open_file);
    ui.checkbox(&mut q.hangup, "Hang up the modem or VPN");
    ui.checkbox(&mut q.exit, "Exit the program");
    ui.checkbox(&mut q.shutdown, "Turn off the computer");
}
