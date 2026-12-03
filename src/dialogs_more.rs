//! Batch, properties, options, scheduler, grabber and drop target windows.
use super::*;
use crate::model::Options;
use crate::ui::move_in_queue;
use std::path::Path;

impl App {
    pub(super) fn add_box(&mut self, ui: &mut Ui, url: &mut String, auth: &mut bool, user: &mut String, pass: &mut String) -> bool {
        let mut keep = true;
        let mut go = false;
        let w = ui.available_width() - 84.0;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.horizontal(|ui| {
                    ui.label("Address");
                    let old = self.opts.history.clone();
                    go = address(ui, url, &old);
                });
                auth_box(ui, auth, user, pass);
            });
            ui.vertical(|ui| {
                let ok = is_link(url);
                if ui.add_enabled_ui(ok, |ui| ui.add_sized([73.0, 19.0], Button::new("OK"))).inner.clicked() || (go && ok) {
                    let u = url.trim().to_string();
                    self.opts.history.retain(|h| h != &u);
                    self.opts.history.insert(0, u.clone());
                    self.opts.history.truncate(15);
                    self.save_opts();
                    if *auth {
                        self.begin_info(Incoming { url: u, ..Default::default() }, user, pass);
                    } else {
                        self.begin_add(u, None);
                    }
                    keep = false;
                }
                if ui.add_sized([73.0, 19.0], Button::new("Cancel")).clicked() {
                    keep = false;
                }
            });
        });
        keep
    }

    pub(super) fn batch(&mut self, ui: &mut Ui, d: &mut BatchD) -> bool {
        ui.label("Add a group of numbered files, such as img001.jpg to img100.jpg, to the download queue. Put an asterisk where the name changes.\nFor example:   http://www.example.com/pictures/img*.jpg");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Address");
            let old: Vec<String> = self.opts.history.iter().filter(|h| h.contains('*')).cloned().collect();
            address(ui, &mut d.url, &old);
        });
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label("Replace asterisk to");
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.letters, false, "Numbers");
                ui.add_space(30.0);
                ui.radio_value(&mut d.letters, true, "Letters");
            });
            ui.horizontal(|ui| {
                ui.label("From:");
                ui.add(TextEdit::singleline(&mut d.from).desired_width(50.0));
                ui.add_space(30.0);
                ui.label("To:");
                ui.add(TextEdit::singleline(&mut d.to).desired_width(50.0));
                ui.add_space(40.0);
                ui.add_enabled_ui(!d.letters, |ui| {
                    ui.label("Wildcard size");
                    ui.add(DragValue::new(&mut d.width).range(1..=8));
                });
            });
        });
        auth_box(ui, &mut d.auth, &mut d.user, &mut d.pass);
        ui.add_space(6.0);
        let v = grabber::expand(&d.url, d.letters, &d.from, &d.to, d.width);
        let ok = d.url.contains('*') && v.first().map(|u| is_link(u)).unwrap_or(false);
        let pick = |x: Option<&String>| x.filter(|_| ok).cloned().unwrap_or_default();
        for (t, x) in [("First file:", pick(v.first())), ("Second file:", pick(v.get(1))), ("Last file:", pick(v.last()))] {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(85.0, 18.0), Sense::hover());
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, t, FontId::proportional(12.0), ui.visuals().text_color());
                ui.add_enabled(false, TextEdit::singleline(&mut x.clone()).desired_width(f32::INFINITY));
            });
        }
        ui.add_space(6.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 190.0).max(0.0));
            if ui.add_enabled(ok, Button::new("OK").min_size(vec2(73.0, 20.0))).clicked() {
                let mut k = Kind::links(v);
                if let Kind::Links(l) = &mut k {
                    if d.auth {
                        l.user = d.user.clone();
                        l.pass = d.pass.clone();
                    }
                }
                self.open(k);
                keep = false;
            }
            if ui.button("Cancel").clicked() {
                keep = false;
            }
        });
        keep
    }

    pub(super) fn links(&mut self, ui: &mut Ui, d: &mut LinksD) -> bool {
        if d.rows.is_empty() {
            ui.label("No addresses were found.");
            return !ui.button("OK").clicked();
        }
        let mut cats = vec!["Automatic".to_string()];
        cats.extend(self.cat_names());
        combo(ui, "lc", "Category", &mut d.cat, &cats);
        let mut qs = vec![NO_QUEUE.to_string()];
        qs.extend(self.queue_names());
        if d.queue.is_empty() {
            d.queue = qs[1].clone();
        }
        combo(ui, "lq", "Add to queue", &mut d.queue, &qs);
        ui.horizontal(|ui| {
            if ui.button("Check all").clicked() {
                d.rows.iter_mut().for_each(|r| r.1 = true);
            }
            if ui.button("Uncheck all").clicked() {
                d.rows.iter_mut().for_each(|r| r.1 = false);
            }
            ui.label("Only file types");
            if ui.add(TextEdit::singleline(&mut d.ext).hint_text("zip pdf").desired_width(120.0)).changed() {
                let e = d.ext.clone();
                d.rows.iter_mut().for_each(|r| r.1 = e.trim().is_empty() || ext_in(&name_from_url(&r.0), &e));
            }
        });
        ScrollArea::vertical().id_salt("links").max_height(250.0).auto_shrink([false, true]).show_rows(ui, 18.0, d.rows.len(), |ui, rg| {
            for r in &mut d.rows[rg] {
                ui.checkbox(&mut r.1, r.0.as_str());
            }
        });
        let n = d.rows.iter().filter(|r| r.1).count();
        ui.checkbox(&mut d.start, "Start downloading now");
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add_enabled(n > 0, Button::new(format!("Add {n} downloads"))).clicked() {
                let q = none_or(&d.queue);
                for (u, _) in d.rows.iter().filter(|r| r.1) {
                    let mut i = Item { url: u.clone(), queue: q.clone(), user: d.user.clone(), pass: Secret(d.pass.clone()), ..Default::default() };
                    if d.cat != "Automatic" {
                        i.category = d.cat.clone();
                        i.dir = self.opts.dir_for(&d.cat);
                    }
                    let id = self.e.add(i);
                    if q.is_none() && d.start {
                        self.e.start(id);
                    }
                }
                if let (Some(q), true) = (q, d.start) {
                    self.e.start_queue(&q);
                }
                keep = false;
            }
            if ui.button("Cancel").clicked() {
                keep = false;
            }
        });
        keep
    }

    pub(super) fn props(&mut self, ui: &mut Ui, i: &mut Item) -> bool {
        let Some(cur) = self.e.state().get(i.id).cloned() else { return false };
        ui.heading(&cur.name);
        let status = match cur.status {
            Status::Complete => "Complete".to_string(),
            Status::Error => cur.error.clone(),
            Status::Running => "Downloading".into(),
            Status::Paused => format!("Paused  {}", cur.percent().map(|p| format!("{:.2}%", p * 100.0)).unwrap_or_default()),
        };
        egui::Grid::new("pr").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
            for (a, b) in [
                ("Category", cur.category.clone()),
                ("Status", status),
                ("Size", cur.size.map(|s| format!("{} ({s} bytes)", fmt_size(s))).unwrap_or("Unknown".into())),
                ("Added", fmt_date(cur.added)),
                ("Last try", fmt_date(cur.last_try)),
                ("Queue", cur.queue.clone().unwrap_or_default()),
            ] {
                ui.label(a);
                ui.label(b);
                ui.end_row();
            }
        });
        let idle = cur.status != Status::Running;
        ui.add_enabled_ui(idle, |ui| {
            field(ui, "Address", &mut i.url);
            field(ui, "Web page", &mut i.referer);
            field(ui, "Description", &mut i.desc);
            field(ui, "Login", &mut i.user);
            secret(ui, "Password", &mut i.pass.0);
            let mut q = i.queue.clone().unwrap_or(NO_QUEUE.into());
            let mut qs = vec![NO_QUEUE.to_string()];
            qs.extend(self.queue_names());
            if combo(ui, "pq", "Queue", &mut q, &qs) {
                i.queue = none_or(&q);
            }
        });
        ui.weak("If a link expired, paste the new address here: the download continues where it stopped.");
        let mut keep = true;
        ui.horizontal(|ui| {
            if ui.add_enabled(idle && is_link(&i.url), Button::new("OK")).clicked() {
                if let Some(x) = self.e.state().item(i.id) {
                    if x.url != i.url {
                        // a fresh link may carry different markers
                        x.etag.clear();
                        x.modified.clear();
                    }
                    x.url = i.url.trim().into();
                    x.referer = i.referer.clone();
                    x.desc = i.desc.clone();
                    x.user = i.user.clone();
                    x.pass = i.pass.clone();
                    x.queue = i.queue.clone();
                }
                self.e.save();
                keep = false;
            }
            if ui.button("Open folder").clicked() {
                platform::open(&cur.dir);
            }
            if ui.button("Cancel").clicked() {
                keep = false;
            }
        });
        keep
    }

    pub(super) fn options(&mut self, ui: &mut Ui, d: &mut OptD) -> bool {
        two_rows(ui, &mut d.tab);
        ui.add_space(8.0);
        let o = &mut d.o;
        match d.tab {
            0 => {
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 165.0).max(0.0));
                    ui.label("Browser/System Integration");
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut o.browser_capture, "Browser integration is enabled");
                    if ui.button("Set up...").clicked() {
                        self.open(Kind::Addon);
                    }
                });
                ui.checkbox(&mut o.run_at_startup, "Launch Parallel Download Manager on startup");
                ui.checkbox(&mut o.clipboard, "Automatically start downloading of URLs placed to clipboard");
                ui.checkbox(&mut o.close_to_tray, "Keep running beside the clock when the window is closed");
                ui.add_space(6.0);
                ui.label("Capture downloads from the following browsers:");
                Frame::group(ui.style()).fill(ui.visuals().extreme_bg_color).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for b in &mut o.browsers {
                        ui.checkbox(&mut b.1, b.0.as_str());
                    }
                });
                let all: Vec<String> = ["Alt", "Ctrl", "Shift", "None"].iter().map(|s| s.to_string()).collect();
                ui.label("Keys to hold while clicking a link");
                combo(ui, "pk", "Prevent download", &mut o.prevent_key, &all);
                combo(ui, "fk", "Force download", &mut o.force_key, &all);
                ui.checkbox(&mut o.link_menu, "Show items in the browser's right-click menu");
                ui.checkbox(&mut o.panels, "Show download panels over videos");
                field(ui, "Browser identity", &mut o.user_agent);
            }
            1 => {
                ui.label("Automatically start downloading these file types");
                ui.add(TextEdit::multiline(&mut o.auto_exts).desired_rows(6).desired_width(f32::INFINITY));
                ui.label("Don't start downloading automatically from these sites");
                ui.add(TextEdit::multiline(&mut o.skip_sites).desired_rows(4).desired_width(f32::INFINITY));
                if ui.button("Default").clicked() {
                    o.auto_exts = Options::default().auto_exts;
                }
            }
            2 => {
                let names: Vec<String> = o.categories.iter().map(|c| c.name.clone()).collect();
                let mut cur = names.get(d.cat).cloned().unwrap_or_default();
                if combo(ui, "oc", "Category", &mut cur, &names) {
                    d.cat = names.iter().position(|n| *n == cur).unwrap_or(0);
                }
                let mut gone = false;
                if let Some(c) = o.categories.get_mut(d.cat) {
                    field(ui, "File types", &mut c.exts);
                    field(ui, "Only from sites", &mut c.sites);
                    path_field(ui, "Folder", &mut c.dir);
                    gone = c.name != "General" && ui.button("Delete this category").clicked();
                }
                if gone {
                    o.categories.remove(d.cat);
                    d.cat = 0;
                }
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut d.newcat).hint_text("New category").desired_width(160.0));
                    let ok = !d.newcat.trim().is_empty() && !names.contains(&d.newcat);
                    if ui.add_enabled(ok, Button::new("Add category")).clicked() {
                        let n = std::mem::take(&mut d.newcat);
                        let dir = downloads_dir().join(clean_name(&n));
                        o.categories.insert(0, Category { name: n, exts: String::new(), sites: String::new(), dir });
                        d.cat = 0;
                    }
                });
                ui.separator();
                path_field(ui, "Temporary folder", &mut o.temp);
                ui.weak("Finish or remove unfinished downloads before changing the temporary folder.");
                ui.checkbox(&mut o.server_time, "Set the file's date as given by the server");
                ui.horizontal(|ui| {
                    ui.label("If the file already exists:");
                    ui.radio_value(&mut o.duplicate, 0, "Add a number");
                    ui.radio_value(&mut o.duplicate, 1, "Overwrite");
                });
            }
            3 => {
                ui.checkbox(&mut o.show_info, "Show the start window before downloading");
                ui.checkbox(&mut o.show_progress, "Show the progress window");
                ui.checkbox(&mut o.progress_minimized, "Open the progress window in the background");
                ui.checkbox(&mut o.show_complete, "Show the download complete window");
                ui.separator();
                ui.label("Virus checking");
                file_field(ui, "Scanner program", &mut o.virus_exe);
                field(ui, "Parameters", &mut o.virus_args);
                field(ui, "File types", &mut o.virus_exts);
            }
            4 => {
                ui.horizontal(|ui| {
                    ui.label("Default maximum connections per download");
                    ComboBox::from_id_salt("mc").selected_text(o.max_conn.to_string()).width(60.0).show_ui(ui, |ui| {
                        for n in [1, 2, 4, 8, 16, 24, 32] {
                            ui.selectable_value(&mut o.max_conn, n, n.to_string());
                        }
                    });
                });
                ui.label("Exceptions, one per line: site and number of connections");
                ui.add(TextEdit::multiline(&mut o.conn_exceptions).hint_text("example.com 2").desired_rows(4).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut o.quota_on, "Download no more than");
                    ui.add(DragValue::new(&mut o.quota_mb).range(1..=10_000_000));
                    ui.label("MB every");
                    ui.add(DragValue::new(&mut o.quota_hours).range(1..=720));
                    ui.label("hours");
                });
                ui.horizontal(|ui| {
                    ui.label("Wait for an answer");
                    ui.add(DragValue::new(&mut o.timeout).range(5..=600));
                    ui.label("seconds, tries in a row");
                    ui.add(DragValue::new(&mut o.retries).range(0..=1000));
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut o.speed_on, "Limit total speed to");
                    ui.add(DragValue::new(&mut o.speed_kb).range(1..=10_000_000));
                    ui.label("KB/sec");
                });
            }
            5 => {
                ui.radio_value(&mut o.proxy, ProxyMode::None, "No proxy");
                ui.radio_value(&mut o.proxy, ProxyMode::System, "Use system settings");
                ui.radio_value(&mut o.proxy, ProxyMode::Manual, "Set up a proxy or socks by hand");
                ui.add_enabled_ui(o.proxy == ProxyMode::Manual, |ui| {
                    let all: Vec<String> = ["http", "https", "socks4", "socks5", "socks5h"].iter().map(|s| s.to_string()).collect();
                    combo(ui, "pt", "Type", &mut o.proxy_type, &all);
                    field(ui, "Address", &mut o.proxy_host);
                    ui.horizontal(|ui| {
                        ui.add_sized([110.0, 20.0], Label::new("Port"));
                        ui.add(DragValue::new(&mut o.proxy_port));
                    });
                    field(ui, "User name", &mut o.proxy_user);
                    secret(ui, "Password", &mut o.proxy_pass.0);
                    field(ui, "Not for sites", &mut o.proxy_skip);
                });
            }
            6 => {
                let mut del = None;
                for (k, l) in o.logins.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}   -   {}", l.site, l.user));
                        if ui.small_button("Remove").clicked() {
                            del = Some(k);
                        }
                    });
                }
                if let Some(k) = del {
                    o.logins.remove(k);
                }
                ui.separator();
                field(ui, "Site", &mut d.login.site);
                field(ui, "User name", &mut d.login.user);
                secret(ui, "Password", &mut d.login.pass.0);
                if ui.add_enabled(!d.login.site.trim().is_empty(), Button::new("Add")).clicked() {
                    o.logins.push(std::mem::take(&mut d.login));
                }
                ui.weak("Passwords are kept encrypted for your Windows account.");
            }
            7 => {
                ui.label("Connect with this Windows dial-up or VPN entry before a queue starts (leave empty for none)");
                field(ui, "Entry name", &mut o.dial_entry);
                field(ui, "User name", &mut o.dial_user);
                secret(ui, "Password", &mut o.dial_pass.0);
                if ui.button("Connect now").clicked() {
                    let (a, b, c) = (o.dial_entry.clone(), o.dial_user.clone(), o.dial_pass.0.clone());
                    std::thread::spawn(move || platform::dial(&a, &b, &c));
                }
            }
            _ => {
                for (on, f, t) in [
                    (&mut o.sound_done_on, &mut o.sound_done, "Download complete"),
                    (&mut o.sound_fail_on, &mut o.sound_fail, "Download failed"),
                    (&mut o.sound_queue_on, &mut o.sound_queue, "Queue finished"),
                ] {
                    ui.horizontal(|ui| {
                        ui.checkbox(on, t);
                        if ui.small_button("Play").clicked() {
                            let f = f.clone();
                            std::thread::spawn(move || platform::sound(&f));
                        }
                    });
                    file_field(ui, "Sound (.wav)", f);
                }
                ui.weak("Without a file the Windows sound is played.");
            }
        }
        ui.add_space(8.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 250.0).max(0.0));
            if ui.add(Button::new("OK").min_size(vec2(73.0, 20.0))).clicked() {
                let mut o = d.o.clone();
                // things changed outside this window meanwhile
                o.dark = self.opts.dark;
                o.font = self.opts.font;
                o.cols = self.opts.cols;
                o.history = self.opts.history.clone();
                o.drop_target = self.opts.drop_target;
                o.big_toolbar = self.opts.big_toolbar;
                o.show_categories = self.opts.show_categories;
                self.set_opts(o);
                keep = false;
            }
            if ui.add(Button::new("Cancel").min_size(vec2(73.0, 20.0))).clicked() {
                keep = false;
            }
            if ui.add(Button::new("Help").min_size(vec2(73.0, 20.0))).clicked() {
                self.open(Kind::Note("Changes apply when you press OK. Point at a toolbar button in the main window to see what it does.".into()));
            }
        });
        keep
    }

    pub(super) fn scheduler(&mut self, ui: &mut Ui, d: &mut SchedD) -> bool {
        let mut keep = true;
        d.sel = d.sel.min(d.qs.len() - 1);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(180.0);
                ui.label("Queues");
                for k in 0..d.qs.len() {
                    ui.selectable_value(&mut d.sel, k, d.qs[k].name.clone());
                }
                ui.separator();
                ui.add(TextEdit::singleline(&mut d.newq).hint_text("New queue name").desired_width(170.0));
                ui.horizontal(|ui| {
                    let ok = !d.newq.trim().is_empty() && !d.qs.iter().any(|q| q.name == d.newq);
                    if ui.add_enabled(ok, Button::new("New queue")).clicked() {
                        d.qs.push(Queue { name: std::mem::take(&mut d.newq), ..Default::default() });
                        d.sel = d.qs.len() - 1;
                    }
                    if ui.add_enabled(d.sel > 1, Button::new("Delete")).clicked() {
                        d.removed.push(d.qs.remove(d.sel).name);
                        d.sel = 0;
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                let q = &mut d.qs[d.sel];
                ui.heading(&q.name);
                tabs(ui, &mut d.tab, &["Schedule", "Files in the queue"]);
                if d.tab == 0 {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut q.sync, false, "One-time downloading");
                        ui.radio_value(&mut q.sync, true, "Periodic synchronization");
                    });
                    ui.checkbox(&mut q.sched, "Use the schedule below");
                    ui.add_enabled_ui(q.sched, |ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut q.start_on, "Start download at");
                            time_field(ui, "t1", &mut q.start);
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
                            time_field(ui, "t2", &mut q.stop);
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
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Download");
                        ui.add(DragValue::new(&mut q.max_active).range(1..=32));
                        ui.label("files at the same time");
                    });
                    let name = q.name.clone();
                    let files: Vec<Item> = self.e.state().items.iter().filter(|i| i.queue.as_ref() == Some(&name)).cloned().collect();
                    if files.is_empty() {
                        ui.weak("No files in this queue.");
                    }
                    for f in files {
                        ui.horizontal(|ui| {
                            if ui.small_button("▲").clicked() {
                                move_in_queue(&mut self.e.state(), f.id, true);
                            }
                            if ui.small_button("▼").clicked() {
                                move_in_queue(&mut self.e.state(), f.id, false);
                            }
                            if ui.small_button("×").on_hover_text("Take out of the queue").clicked() {
                                if let Some(i) = self.e.state().item(f.id) {
                                    i.queue = None;
                                }
                            }
                            ui.label(format!("{}   {}", f.name, f.size.map(fmt_size).unwrap_or_default()));
                        });
                    }
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            let name = d.qs[d.sel].name.clone();
            if ui.button("Start now").clicked() {
                self.apply_queues(d);
                self.e.start_queue(&name);
            }
            if ui.button("Stop").clicked() {
                self.e.stop_queue(&name);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    keep = false;
                }
                if ui.button("Apply").clicked() {
                    self.apply_queues(d);
                }
            });
        });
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

    pub(super) fn grab(&mut self, ui: &mut Ui, d: &mut GrabD) -> bool {
        let mut keep = true;
        menu::bar(ui, |ui| {
            ui.menu_button("Project", |ui| {
                if ui.button("New").clicked() {
                    ui.close_menu();
                    if let Some(c) = &d.crawl {
                        c.stop.store(true, Ordering::SeqCst);
                    }
                    let n = self.e.state().grabs.len() + 1;
                    *d = GrabD { p: GrabProject { name: format!("project_{n}"), ..Default::default() }, at: None, step: 0, crawl: None, queue: String::new(), auth: false, adv: false };
                }
                if ui.button("Save").clicked() {
                    ui.close_menu();
                    self.save_grab(d);
                }
            });
            ui.menu_button("Options", |ui| {
                for (k, t) in ["Start page", "Where to save", "What to look for"].iter().enumerate() {
                    if ui.button(*t).clicked() {
                        ui.close_menu();
                        d.step = k;
                    }
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("How it works").clicked() {
                    ui.close_menu();
                    self.open(Kind::Note("The grabber reads the start page and the pages it links to, lists matching files, and downloads the ones you check.".into()));
                }
            });
        });
        ui.separator();
        let p = &mut d.p;
        match d.step {
            0 => {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(128.0, 260.0), Sense::hover());
                    side_art(ui.painter(), r);
                    ui.vertical(|ui| {
                        ui.label("Grabber Project Name");
                        ui.add(TextEdit::singleline(&mut p.name).desired_width(240.0));
                        ui.label("Start page/address");
                        ui.add(TextEdit::singleline(&mut p.start).desired_width(f32::INFINITY));
                        ui.label("Project template");
                        let list = [
                            ("All pictures from a site", "jpg jpeg png gif webp bmp"),
                            ("All videos from a site", "mp4 webm mkv avi mov flv"),
                            ("All music from a site", "mp3 m4a ogg wav flac"),
                            ("All documents from a site", "pdf doc docx xls xlsx ppt pptx epub"),
                            ("All archives from a site", "zip rar 7z gz tar"),
                        ];
                        let cur = list.iter().find(|x| x.1 == p.exts).map(|x| x.0).unwrap_or("Custom settings");
                        ComboBox::from_id_salt("tpl").selected_text(cur).width(ui.available_width()).show_ui(ui, |ui| {
                            for (n, e) in list {
                                ui.selectable_value(&mut p.exts, e.to_string(), n);
                            }
                        });
                        ui.label("A template fills in the next steps for you. Everything can still be changed by hand.");
                        ui.separator();
                        ui.checkbox(&mut d.auth, "Use authorization");
                        ui.add_enabled_ui(d.auth || !p.user.is_empty(), |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Login");
                                ui.add(TextEdit::singleline(&mut p.user).desired_width(110.0));
                                ui.label("Password");
                                ui.add(TextEdit::singleline(&mut p.pass.0).password(true).desired_width(110.0));
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Sign-in by hand and logout pages");
                            if ui.button(if d.adv { "<< Advanced" } else { "Advanced >>" }).clicked() {
                                d.adv = !d.adv;
                            }
                        });
                        if d.adv {
                            secret(ui, "Sign-in cookies", &mut p.cookies.0);
                            field(ui, "Logout pages", &mut p.logout);
                        }
                    });
                });
            }
            1 => {
                path_field(ui, "Save in", &mut p.dir);
                ui.checkbox(&mut p.by_category, "Use the category folders instead");
            }
            2 => {
                ui.horizontal(|ui| {
                    ui.label("Explore links this many levels deep");
                    ui.add(DragValue::new(&mut p.depth).range(0..=10));
                });
                ui.checkbox(&mut p.external, "Also explore other sites");
                ui.horizontal(|ui| {
                    ui.label("Most pages to read");
                    ui.add(DragValue::new(&mut p.max_pages).range(1..=5000));
                });
                field(ui, "File types", &mut p.exts);
                field(ui, "Only containing", &mut p.include_path);
                field(ui, "Never containing", &mut p.exclude);
            }
            _ => {
                if let Some(c) = &d.crawl {
                    for n in c.found.lock().unwrap().drain(..) {
                        if !p.found.iter().any(|x| x.url == n.url) {
                            p.found.push(n);
                        }
                    }
                    ui.label(format!("{} pages read, {} files found", c.pages.load(Ordering::Relaxed), p.found.len()));
                    let now = c.now.lock().unwrap().clone();
                    ui.add(Label::new(now).truncate());
                }
                let running = d.crawl.as_ref().map(|c| !c.done.load(Ordering::SeqCst)).unwrap_or(false);
                ui.horizontal(|ui| {
                    if running {
                        if ui.button("Stop exploring").clicked() {
                            d.crawl.as_ref().unwrap().stop.store(true, Ordering::SeqCst);
                        }
                    } else if ui.button("Start exploring").clicked() {
                        p.found.clear();
                        d.crawl = Some(grabber::crawl(&self.e, p.clone()));
                    }
                    if ui.button("Check all").clicked() {
                        p.found.iter_mut().for_each(|f| f.pick = true);
                    }
                    if ui.button("Uncheck all").clicked() {
                        p.found.iter_mut().for_each(|f| f.pick = false);
                    }
                });
                ScrollArea::vertical().id_salt("gf").max_height(220.0).auto_shrink([false, true]).show_rows(ui, 18.0, p.found.len(), |ui, r| {
                    for f in &mut p.found[r] {
                        ui.checkbox(&mut f.pick, f.url.as_str()).on_hover_text(format!("Found on {}", f.page));
                    }
                });
                let mut qs = vec![NO_QUEUE.to_string()];
                qs.extend(self.queue_names());
                if d.queue.is_empty() {
                    d.queue = qs[1].clone();
                }
                combo(ui, "gq", "Add to queue", &mut d.queue, &qs);
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 390.0).max(0.0));
            if ui.add_enabled(d.step > 0, Button::new("< Back")).clicked() {
                d.step -= 1;
            }
            let ok = is_link(&d.p.start) && d.p.start.trim().starts_with("http");
            if d.step < 3 {
                if ui.add_enabled(ok, Button::new("Next >")).clicked() {
                    d.step += 1;
                    if d.step == 3 && d.crawl.is_none() && d.p.found.is_empty() {
                        d.crawl = Some(grabber::crawl(&self.e, d.p.clone()));
                    }
                }
            } else {
                let n = d.p.found.iter().filter(|f| f.pick).count();
                if ui.add_enabled(n > 0, Button::new(format!("Download {n} files"))).clicked() {
                    let q = none_or(&d.queue);
                    for f in d.p.found.iter().filter(|f| f.pick) {
                        let mut i = Item { url: f.url.clone(), referer: f.page.clone(), queue: q.clone(), ..Default::default() };
                        if host_of(&f.url) == host_of(&d.p.start) {
                            i.user = d.p.user.clone();
                            i.pass = d.p.pass.clone();
                        }
                        if !d.p.by_category {
                            i.name = name_from_url(&f.url);
                            i.category = self.opts.category_for(&i.name, &i.url);
                            i.dir = d.p.dir.clone();
                        }
                        let id = self.e.add(i);
                        if q.is_none() {
                            self.e.start(id);
                        }
                    }
                    if let Some(q) = q {
                        self.e.start_queue(&q);
                    }
                    self.save_grab(d);
                    keep = false;
                }
            }
            if ui.add_enabled(ok, Button::new("Save project")).clicked() {
                self.save_grab(d);
            }
            if ui.button("Close").clicked() {
                keep = false;
            }
        });
        keep
    }
    fn save_grab(&mut self, d: &mut GrabD) {
        let mut s = self.e.state();
        match d.at {
            Some(k) if k < s.grabs.len() => s.grabs[k] = d.p.clone(),
            _ => {
                s.grabs.push(d.p.clone());
                d.at = Some(s.grabs.len() - 1);
            }
        }
        drop(s);
        self.e.save();
    }

    /// The small always-on-top square that accepts links.
    pub fn drop_window(&mut self, ctx: &Context) {
        let b = ViewportBuilder::default()
            .with_title("Drop target")
            .with_inner_size([64.0, 64.0])
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_active(false);
        let mut add = false;
        let mut links = vec![];
        ctx.show_viewport_immediate(ViewportId::from_hash_of("drop"), b, |ctx, _| {
            CentralPanel::default().show(ctx, |ui| {
                let r = ui.max_rect();
                let resp = ui.interact(r, Id::new("dropr"), Sense::click_and_drag());
                let c = r.center();
                ui.painter().circle_filled(c, 22.0, Color32::from_rgb(20, 130, 160));
                for x in [-9.0, 0.0, 9.0] {
                    ui.painter().line_segment([c + vec2(x, -11.0), c + vec2(x, 7.0)], Stroke::new(4.0_f32, Color32::WHITE));
                }
                if resp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if resp.double_clicked() {
                    add = true;
                }
                resp.on_hover_text("Drop a link file here, or double-click to add an address");
            });
            for f in ctx.input(|i| i.raw.dropped_files.clone()) {
                if let Some(p) = f.path {
                    let t = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b[..b.len().min(1 << 20)]).to_string()).unwrap_or_default();
                    links.extend(grabber::find_links(&t));
                }
            }
        });
        if add {
            self.act(crate::ui::Act::Add);
        }
        match links.len() {
            0 => {}
            1 => self.begin_add(links.remove(0), None),
            _ => self.open(Kind::links(links)),
        }
    }
}

/// An address box with a list of earlier addresses. True when Enter was pressed.
fn address(ui: &mut Ui, url: &mut String, old: &[String]) -> bool {
    let r = ui.add(TextEdit::singleline(url).desired_width(ui.available_width() - 34.0));
    ui.menu_button("\u{25BC}", |ui| {
        if old.is_empty() {
            ui.weak("No earlier addresses");
        }
        for o in old {
            if ui.button(o).clicked() {
                *url = o.clone();
                ui.close_menu();
            }
        }
    });
    r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}
fn auth_box(ui: &mut Ui, auth: &mut bool, user: &mut String, pass: &mut String) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.checkbox(auth, "Use authorization");
        ui.add_enabled_ui(*auth, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(50.0);
                ui.label("Login");
                ui.add(TextEdit::singleline(user).desired_width(105.0));
                ui.add_space(30.0);
                ui.label("Password");
                ui.add(TextEdit::singleline(pass).password(true).desired_width(105.0));
            });
        });
    });
}
/// The options window's two rows of tabs.
fn two_rows(ui: &mut Ui, tab: &mut usize) {
    let w = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.0;
    for row in [&[(5, "Proxy / Socks"), (6, "Sites Logins"), (7, "Dial Up / VPN"), (8, "Sounds")][..], &[(0, "General"), (1, "File types"), (2, "Save to"), (3, "Downloads"), (4, "Connection")][..]] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (k, t) in row {
                let (r, resp) = ui.allocate_exact_size(vec2(w / row.len() as f32, 19.0), Sense::click());
                let on = *tab == *k;
                let fill = if on { ui.visuals().extreme_bg_color } else if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().panel_fill };
                ui.painter().rect(r, 2.0, fill, ui.visuals().widgets.noninteractive.bg_stroke, StrokeKind::Inside);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, *t, FontId::proportional(12.0), ui.visuals().text_color());
                if resp.clicked() {
                    *tab = *k;
                }
            }
        });
    }
    ui.spacing_mut().item_spacing.y = 4.0;
}
/// Original abstract side picture: a globe of lines with drifting sheets.
fn side_art(p: &Painter, r: Rect) {
    let p = p.with_clip_rect(r);
    for y in 0..r.height() as i32 {
        let t = y as f32 / r.height();
        let c = Color32::from_rgb((20.0 + 60.0 * t) as u8, (30.0 + 80.0 * t) as u8, (110.0 + 90.0 * t) as u8);
        p.hline(r.x_range(), r.top() + y as f32 + 0.5, Stroke::new(1.0_f32, c));
    }
    let c = r.min + vec2(90.0, 80.0);
    let l = Stroke::new(1.0_f32, Color32::from_white_alpha(150));
    p.circle_filled(c, 58.0, Color32::from_white_alpha(60));
    for k in 1..5 {
        p.add(Shape::ellipse_stroke(c, vec2(58.0 * (k as f32 / 4.0), 58.0), l));
        p.add(Shape::ellipse_stroke(c, vec2(58.0, 58.0 * (k as f32 / 4.0)), l));
    }
    for k in 0..9usize {
        let t = k as f32 * 0.6;
        let q = r.min + vec2(20.0 + t * 18.0, 165.0 + (t * 1.7).sin() * 30.0 + k as f32 * 4.0);
        p.rect_filled(Rect::from_center_size(q, vec2(15.0, 18.0)), 2.0, [Color32::from_rgb(250, 215, 110), Color32::WHITE, Color32::from_rgb(120, 200, 230)][k % 3]);
    }
}
impl App {
    pub(super) fn grab_title(&self, k: &Kind) -> String {
        let s = if let Kind::Grab(g) = k { g.step } else { 0 };
        format!("Site Grabber. Step {} --- {}", s + 1, ["Set start page", "Set where to save", "Set what to look for", "Files found"][s])
    }
}

fn time_field(ui: &mut Ui, id: &str, s: &mut String) {
    let (mut h, mut m) = s.split_once(':').map(|(a, b)| (a.parse().unwrap_or(0u32), b.parse().unwrap_or(0u32))).unwrap_or((0, 0));
    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            let a = ui.add(DragValue::new(&mut h).range(0..=23).custom_formatter(|n, _| format!("{n:02}"))).changed();
            ui.label(":");
            let b = ui.add(DragValue::new(&mut m).range(0..=59).custom_formatter(|n, _| format!("{n:02}"))).changed();
            if a || b {
                *s = format!("{h:02}:{m:02}");
            }
        });
    });
}

pub(super) fn write_addon(d: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(d)?;
    for (n, t) in [
        ("manifest.json", include_str!("../browser-addon/manifest.json")),
        ("background.js", include_str!("../browser-addon/background.js")),
        ("content.js", include_str!("../browser-addon/content.js")),
        ("popup.html", include_str!("../browser-addon/popup.html")),
        ("popup.js", include_str!("../browser-addon/popup.js")),
    ] {
        std::fs::write(d.join(n), t)?;
    }
    Ok(())
}
