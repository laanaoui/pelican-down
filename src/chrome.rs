//! Look of the main window: theme, toolbar, category tree, icons.
use crate::dialogs::*;
use crate::ui::{Act, App, View};
use eframe::egui::*;
use std::path::PathBuf;
use std::sync::Arc;

/// Segoe UI first; the bigger fonts for other scripts follow a moment later, so
/// the window opens at once. A check picture waits for all of them.
pub fn fonts(ctx: &Context, wait: bool) {
    const OWN: [&str; 2] = ["segoeui.ttf", "seguisym.ttf"];
    const ALL: [&str; 6] = ["segoeui.ttf", "mmrtext.ttf", "seguisym.ttf", "leelawui.ttf", "malgun.ttf", "msyh.ttc"];
    if wait {
        return ctx.set_fonts(load(&ALL));
    }
    ctx.set_fonts(load(&OWN));
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        ctx.set_fonts(load(&ALL));
        ctx.request_repaint();
    });
}
fn load(names: &[&str]) -> FontDefinitions {
    let mut f = FontDefinitions::default();
    let dir = PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    let l = f.families.entry(FontFamily::Proportional).or_default();
    let mut at = 0;
    for n in names {
        if let Ok(b) = std::fs::read(dir.join(n)) {
            f.font_data.insert(n.to_string(), Arc::new(FontData::from_owned(b)));
            l.insert(at, n.to_string());
            at += 1;
        }
    }
    let mut bold = f.families[&FontFamily::Proportional].clone();
    if let Ok(b) = std::fs::read(dir.join("seguisb.ttf")) {
        f.font_data.insert("bold".into(), Arc::new(FontData::from_owned(b)));
        bold.insert(0, "bold".into());
    }
    f.families.insert(FontFamily::Name("bold".into()), bold);
    f
}

pub const ACCENT: Color32 = Color32::from_rgb(13, 116, 144);

/// `follow` = use Windows' dark colours when Windows is dark.
pub fn theme(ctx: &Context, follow: bool, size: f32) {
    let rgb = Color32::from_rgb;
    let mut v = Visuals::light();
    let mut d = Visuals::dark();
    // one small palette: surface, raised, line, ink, quiet ink, selected, hover
    for (x, p) in [
        (&mut v, [rgb(250, 250, 251), rgb(255, 255, 255), rgb(226, 229, 233), rgb(28, 33, 40), rgb(205, 210, 216), rgb(219, 238, 243), rgb(238, 241, 244)]),
        (&mut d, [rgb(27, 30, 34), rgb(34, 38, 43), rgb(58, 64, 71), rgb(230, 233, 237), rgb(80, 87, 95), rgb(24, 70, 84), rgb(48, 53, 60)]),
    ] {
        let [surface, raised, line, ink, quiet, sel, hover] = p;
        x.panel_fill = surface;
        x.window_fill = surface;
        x.extreme_bg_color = raised;
        x.faint_bg_color = raised;
        x.window_stroke = Stroke::new(1.0_f32, line);
        x.window_corner_radius = CornerRadius::same(10);
        x.menu_corner_radius = CornerRadius::same(8);
        x.selection.bg_fill = sel;
        x.selection.stroke = Stroke::new(1.0_f32, ink);
        x.hyperlink_color = ACCENT;
        let w = &mut x.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0_f32, ink);
        w.noninteractive.bg_stroke = Stroke::new(1.0_f32, line);
        // quiet text and switched-off fields are mixed towards this
        w.noninteractive.weak_bg_fill = quiet;
        w.inactive.fg_stroke = Stroke::new(1.0_f32, ink);
        w.inactive.weak_bg_fill = raised;
        w.inactive.bg_fill = raised;
        w.inactive.bg_stroke = Stroke::new(1.0_f32, line.lerp_to_gamma(ink, 0.18));
        w.hovered.weak_bg_fill = hover;
        w.hovered.bg_fill = hover;
        w.hovered.fg_stroke = Stroke::new(1.0_f32, ink);
        w.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        w.active.weak_bg_fill = sel;
        w.active.bg_fill = sel;
        w.active.fg_stroke = Stroke::new(1.0_f32, ink);
        w.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        w.open.weak_bg_fill = hover;
        w.open.fg_stroke = Stroke::new(1.0_f32, ink);
        for w in [&mut x.widgets.inactive, &mut x.widgets.hovered, &mut x.widgets.active, &mut x.widgets.open] {
            w.corner_radius = CornerRadius::same(5);
            w.expansion = 0.0;
        }
        x.popup_shadow = Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(38) };
        x.window_shadow = x.popup_shadow;
    }
    ctx.set_visuals_of(Theme::Light, v);
    ctx.set_visuals_of(Theme::Dark, d);
    ctx.set_theme(if follow { ThemePreference::System } else { ThemePreference::Light });
    ctx.all_styles_mut(|s| {
        for (t, n) in [(TextStyle::Body, size), (TextStyle::Button, size), (TextStyle::Small, size - 1.0), (TextStyle::Heading, size + 3.0)] {
            s.text_styles.insert(t, FontId::proportional(n));
        }
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(10.0, 3.0);
        s.spacing.menu_margin = Margin::same(5);
        s.interaction.selectable_labels = false;
        s.animation_time = 0.08;
    });
}

/// A flat tab: the open one is underlined.
pub fn tab(ui: &mut Ui, id: Id, r: Rect, t: &str, on: bool) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    resp.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, on, t));
    let v = ui.visuals();
    if resp.hovered() && !on {
        ui.painter().rect_filled(r.shrink(1.0), 4.0, v.widgets.hovered.weak_bg_fill);
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r.shrink(1.0), 4.0, Stroke::new(1.5_f32, ACCENT), StrokeKind::Inside);
    }
    let font = if on { FontId::new(12.0, FontFamily::Name("bold".into())) } else { FontId::proportional(12.0) };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, t, font, v.text_color());
    if on {
        ui.painter().hline(r.shrink2(vec2(8.0, 0.0)).x_range(), r.bottom(), Stroke::new(2.0_f32, ACCENT));
    }
    resp.clicked()
}

/// Simple line icons on a 24-unit grid, one weight, one colour. All drawn here.
pub fn paint_icon(p: &Painter, c: Pos2, k: f32, a: Act, on: bool, ink: Color32, off: Color32) {
    let col = if !on { off } else { ink };
    let st = Stroke::new(1.5 * k.max(0.8), col);
    let at = |x: f32, y: f32| c + vec2(x, y) * k;
    let pen = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|q| at(q.0, q.1)).collect(), st));
    };
    let shut = |v: &[(f32, f32)]| {
        p.add(Shape::closed_line(v.iter().map(|q| at(q.0, q.1)).collect(), st));
    };
    let boxy = |x: f32, y: f32, x2: f32, y2: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(at(x, y), at(x2, y2)), r * k, st, StrokeKind::Middle);
    };
    match a {
        Act::Add => {
            p.rect_filled(Rect::from_min_max(at(-11.0, -11.0), at(11.0, 11.0)), 7.0 * k, ACCENT);
            let w = Stroke::new(2.0 * k, Color32::WHITE);
            p.line_segment([at(-5.0, 0.0), at(5.0, 0.0)], w);
            p.line_segment([at(0.0, -5.0), at(0.0, 5.0)], w);
        }
        Act::Resume => shut(&[(-6.0, -9.0), (9.0, 0.0), (-6.0, 9.0)]),
        Act::Stop => {
            boxy(-7.0, -8.0, -2.0, 8.0, 1.5);
            boxy(2.0, -8.0, 7.0, 8.0, 1.5);
        }
        Act::StopAll => {
            boxy(-4.0, -8.0, 0.0, 8.0, 1.5);
            boxy(4.0, -8.0, 8.0, 8.0, 1.5);
            pen(&[(-9.0, -8.0), (-9.0, 8.0)]);
        }
        Act::Delete => {
            boxy(-9.0, -9.0, 9.0, 9.0, 4.0);
            pen(&[(-4.0, -4.0), (4.0, 4.0)]);
            pen(&[(4.0, -4.0), (-4.0, 4.0)]);
        }
        Act::DeleteDone => {
            pen(&[(-10.0, -5.0), (-7.0, -2.0), (-2.0, -8.0)]);
            pen(&[(-10.0, 5.0), (-7.0, 8.0), (-2.0, 2.0)]);
            pen(&[(3.0, -8.0), (10.0, -1.0)]);
            pen(&[(10.0, -8.0), (3.0, -1.0)]);
            pen(&[(3.0, 6.0), (10.0, 6.0)]);
        }
        Act::Options => {
            for (y, x) in [(-7.0, 3.0), (0.0, -4.0), (7.0, 5.0)] {
                pen(&[(-10.0, y), (x - 2.5, y)]);
                pen(&[(x + 2.5, y), (10.0, y)]);
                p.circle_stroke(at(x, y), 2.5 * k, st);
            }
        }
        Act::Scheduler => {
            boxy(-9.0, -8.0, 9.0, 9.0, 3.0);
            pen(&[(-9.0, -3.0), (9.0, -3.0)]);
            pen(&[(-4.5, -10.5), (-4.5, -6.0)]);
            pen(&[(4.5, -10.5), (4.5, -6.0)]);
            pen(&[(-3.5, 3.0), (-0.5, 5.5), (4.0, 0.5)]);
        }
        Act::StartQ | Act::StopQ => {
            pen(&[(-10.0, -7.0), (9.0, -7.0)]);
            pen(&[(-10.0, 0.0), (-1.0, 0.0)]);
            pen(&[(-10.0, 7.0), (-1.0, 7.0)]);
            if a == Act::StartQ {
                shut(&[(4.0, -1.5), (11.0, 3.5), (4.0, 8.5)]);
            } else {
                boxy(4.0, 0.0, 10.5, 7.0, 1.5);
            }
        }
        Act::Grabber | Act::Tell => {
            pen(&[(-10.0, -4.0), (-10.0, -9.0), (-5.0, -9.0)]);
            pen(&[(5.0, -9.0), (10.0, -9.0), (10.0, -4.0)]);
            pen(&[(10.0, 4.0), (10.0, 9.0), (5.0, 9.0)]);
            pen(&[(-5.0, 9.0), (-10.0, 9.0), (-10.0, 4.0)]);
            pen(&[(0.0, -5.0), (0.0, 4.0)]);
            pen(&[(-4.0, 0.5), (0.0, 4.5), (4.0, 0.5)]);
        }
    }
}

/// Small list and side-panel icons, in the same line style.
pub fn glyph(p: &Painter, r: Rect, name: &str, ink: Color32) {
    let c = r.center();
    let st = Stroke::new(1.2_f32, ink);
    let at = |x: f32, y: f32| c + vec2(x, y);
    let pen = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|q| at(q.0, q.1)).collect(), st));
    };
    let boxy = |x: f32, y: f32, x2: f32, y2: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(at(x, y), at(x2, y2)), r, st, StrokeKind::Middle);
    };
    match name {
        "Compressed" => {
            boxy(-6.0, -2.0, 6.0, 6.0, 1.5);
            boxy(-7.0, -6.0, 7.0, -2.0, 1.5);
            pen(&[(-2.0, 1.5), (2.0, 1.5)]);
        }
        "Documents" => {
            boxy(-5.0, -6.5, 5.0, 6.5, 1.5);
            for y in [-2.5, 0.5, 3.5] {
                pen(&[(-2.5, y), (2.5, y)]);
            }
        }
        "Music" => {
            for (x, h) in [(-5.0, 2.5), (-1.7, 6.0), (1.7, 3.5), (5.0, 5.0)] {
                pen(&[(x, -h), (x, h)]);
            }
        }
        "Programs" => {
            for (x, y) in [(-6.0, -6.0), (1.0, -6.0), (-6.0, 1.0), (1.0, 1.0)] {
                boxy(x, y, x + 5.0, y + 5.0, 1.5);
            }
        }
        "Video" => {
            boxy(-7.0, -5.0, 7.0, 5.0, 2.0);
            p.add(Shape::convex_polygon(vec![at(-1.8, -2.6), at(2.8, 0.0), at(-1.8, 2.6)], ink, Stroke::NONE));
        }
        "All" => {
            pen(&[(0.0, -6.5), (0.0, 2.0)]);
            pen(&[(-3.0, -1.0), (0.0, 2.0), (3.0, -1.0)]);
            pen(&[(-6.0, 2.0), (-6.0, 6.0), (6.0, 6.0), (6.0, 2.0)]);
        }
        "Unfinished" => {
            p.circle_stroke(c, 6.0, st);
            pen(&[(0.0, -3.5), (0.0, 0.0), (2.8, 1.5)]);
        }
        "Finished" => {
            p.circle_stroke(c, 6.0, st);
            pen(&[(-2.8, 0.2), (-0.8, 2.2), (3.0, -2.2)]);
        }
        "Grabs" => {
            p.circle_stroke(c, 6.0, st);
            p.add(Shape::ellipse_stroke(c, vec2(2.6, 6.0), st));
            pen(&[(-6.0, 0.0), (6.0, 0.0)]);
        }
        "Queue" => {
            for y in [-4.0, 0.0, 4.0] {
                pen(&[(-5.5, y), (5.5, y)]);
            }
        }
        "Sync" => {
            let arc = |a: f32| (0..14).map(|n| a + n as f32 * 0.19).map(|t| at(t.cos() * 5.5, t.sin() * 5.5)).collect::<Vec<_>>();
            p.add(Shape::line(arc(0.4), st));
            p.add(Shape::line(arc(0.4 + std::f32::consts::PI), st));
            pen(&[(-5.5, 5.0), (-4.8, 2.0), (-2.0, 3.0)]);
            pen(&[(5.5, -5.0), (4.8, -2.0), (2.0, -3.0)]);
        }
        "Limits" => {
            p.circle_stroke(c, 6.0, st);
            pen(&[(-4.2, 4.2), (4.2, -4.2)]);
        }
        _ => boxy(-5.0, -6.5, 5.0, 6.5, 1.5),
    }
}

impl App {
    pub fn toolbar(&mut self, ui: &mut Ui) {
        let big = self.opts.big_toolbar;
        let any_run = !self.e.jobs.lock().unwrap().is_empty();
        let (mut can_go, mut can_stop) = (false, false);
        {
            let s = self.e.state();
            for id in &self.sel {
                if let Some(i) = s.get(*id) {
                    let run = i.status == crate::model::Status::Running;
                    can_stop |= run;
                    can_go |= !run && i.status != crate::model::Status::Complete;
                }
            }
        }
        let mut doit = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ScrollArea::horizontal().id_salt("tb").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.add_space(6.0);
                    for (a, t, full, on) in [
                        (Act::Add, "Add URL", "Add a new download", true),
                        (Act::Resume, "Resume", "Resume the selected downloads", can_go),
                        (Act::Stop, "Stop", "Stop the selected downloads", can_stop),
                        (Act::StopAll, "Stop All", "Stop every download", any_run),
                        (Act::Delete, "Delete", "Delete the selected downloads", !self.sel.is_empty()),
                        (Act::DeleteDone, "Delete Done", "Delete all completed downloads", true),
                        (Act::Options, "Options", "Options", true),
                        (Act::Scheduler, "Scheduler", "Scheduler", true),
                        (Act::StartQ, "Start Queue", "Start queue", true),
                        (Act::StopQ, "Stop Queue", "Stop queue", true),
                        (Act::Grabber, "Grabber", "Collect files from a web site", true),
                    ] {
                        if matches!(a, Act::Resume | Act::Delete | Act::Options | Act::StartQ | Act::Grabber) {
                            let (r, _) = ui.allocate_exact_size(vec2(7.0, if big { 52.0 } else { 34.0 }), Sense::hover());
                            ui.painter().vline(r.center().x, r.shrink2(vec2(0.0, 12.0)).y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
                        }
                        let w = match a { Act::Stop => 46.0, Act::DeleteDone | Act::StopQ | Act::StartQ => 70.0, Act::Scheduler => 66.0, _ => 56.0 };
                        let size = if big { vec2(w, 52.0) } else { vec2(34.0, 34.0) };
                        let (r, resp) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
                        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, on, full));
                        if on && (resp.hovered() || resp.has_focus()) {
                            ui.painter().rect_filled(r.shrink(2.0), 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
                        }
                        let c = if big { pos2(r.center().x, r.top() + 20.0) } else { r.center() };
                        let off = ui.visuals().weak_text_color().gamma_multiply(0.85);
                        let ink = ui.visuals().text_color();
                        paint_icon(ui.painter(), c, if big { 0.92 } else { 0.85 }, a, on, ink, off);
                        if big {
                            ui.painter().text(pos2(r.center().x, r.top() + 42.0), Align2::CENTER_CENTER, t, FontId::proportional(11.5), if on { ink } else { off });
                        }
                        if resp.on_hover_text(full).clicked() && on {
                            doit = Some(a);
                        }
                        if matches!(a, Act::StartQ | Act::StopQ) {
                            // arrow: pick which queue
                            let (ar, resp) = ui.allocate_exact_size(vec2(16.0, size.y), Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(ar.shrink2(vec2(0.0, 2.0)), 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
                            }
                            let m = pos2(ar.center().x, c.y);
                            ui.painter().add(Shape::line(vec![m + vec2(-3.5, -1.5), m + vec2(0.0, 2.0), m + vec2(3.5, -1.5)], Stroke::new(1.4_f32, ink)));
                            let id = ui.make_persistent_id(("qmenu", full));
                            if resp.clicked() {
                                ui.memory_mut(|m| m.toggle_popup(id));
                            }
                            popup_below_widget(ui, id, &resp, PopupCloseBehavior::CloseOnClick, |ui| {
                                ui.set_min_width(190.0);
                                let qs: Vec<(String, bool)> = self.e.state().queues.iter().map(|q| (q.name.clone(), q.running)).collect();
                                for (q, run) in qs {
                                    let start = a == Act::StartQ;
                                    let t = format!("{} {q}", if start { "Start" } else { "Stop" });
                                    if ui.add_enabled(start != run, Button::new(t).frame(false)).clicked() {
                                        if start { self.e.start_queue(&q) } else { self.e.stop_queue(&q) }
                                    }
                                }
                            });
                        }
                    }
                });
            });
        });
        if let Some(a) = doit {
            self.act(a);
        }
    }

    pub fn tree(&mut self, ui: &mut Ui) {
        ui.set_min_size(ui.available_size());
        let cats: Vec<String> = self.opts.categories.iter().map(|c| c.name.clone()).filter(|c| c != "General").collect();
        let qs: Vec<(String, bool)> = self.e.state().queues.iter().map(|q| (q.name.clone(), q.running)).collect();
        let grabs: Vec<String> = self.e.state().grabs.iter().map(|g| g.name.clone()).collect();
        ScrollArea::vertical().id_salt("tree").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
            type Mk = fn(String) -> View;
            for (n, root, t, icon, mk) in [
                (0u8, View::All, "All Downloads", "All", View::Cat as Mk),
                (1, View::Unfinished, "Unfinished", "Unfinished", View::UnfinishedCat as Mk),
                (2, View::Finished, "Finished", "Finished", View::FinishedCat as Mk),
            ] {
                self.node(ui, n, root, t, icon, true);
                if self.expanded.contains(&n) {
                    for c in &cats {
                        self.leaf(ui, mk(c.clone()), c, c);
                    }
                }
            }
            self.node(ui, 3, View::Grabs, "Grabber projects", "Grabs", !grabs.is_empty());
            if self.expanded.contains(&3) {
                for (k, g) in grabs.iter().enumerate() {
                    let r = self.row(ui, 34.0, g, "Documents", false);
                    if r.double_clicked() {
                        self.open_grab(k);
                    }
                    r.context_menu(|ui| {
                        if ui.button("Open").clicked() {
                            ui.close_menu();
                            self.open_grab(k);
                        }
                        if ui.button("Delete").clicked() {
                            ui.close_menu();
                            self.e.state().grabs.remove(k);
                            self.dialogs.retain(|d| !matches!(d.kind, Kind::Grab(_)));
                        }
                    });
                }
            }
            self.node(ui, 4, View::AllQueues, "Queues", "Queue", true);
            if self.expanded.contains(&4) {
                for (q, run) in &qs {
                    let label = if *run { format!("{q} (on)") } else { q.clone() };
                    let r = self.leaf(ui, View::Queue(q.clone()), &label, "Queue");
                    r.context_menu(|ui| {
                        for (t, k) in [("Start now", 0), ("Stop", 1), ("Edit queue", 2)] {
                            if ui.button(t).clicked() {
                                ui.close_menu();
                                match k {
                                    0 => self.e.start_queue(q),
                                    1 => self.e.stop_queue(q),
                                    _ => self.act(Act::Scheduler),
                                }
                            }
                        }
                    });
                }
            }
        });
    }
    fn row(&self, ui: &mut Ui, x: f32, t: &str, icon: &str, sel: bool) -> Response {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, sel, t));
        let v = ui.visuals();
        if sel || resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(r, 5.0, if sel { v.selection.bg_fill } else { v.widgets.hovered.weak_bg_fill });
        }
        glyph(ui.painter(), Rect::from_center_size(pos2(r.left() + x + 8.0, r.center().y), vec2(16.0, 16.0)), icon, v.text_color());
        let mut lj = text::LayoutJob::simple_singleline(t.into(), FontId::proportional(12.5), v.text_color());
        lj.wrap = text::TextWrapping::truncate_at_width((r.width() - x - 28.0).max(10.0));
        let g = ui.fonts(|f| f.layout_job(lj));
        ui.painter().galley(pos2(r.left() + x + 24.0, r.center().y - g.size().y / 2.0), g, v.text_color());
        resp
    }
    fn leaf(&mut self, ui: &mut Ui, v: View, t: &str, icon: &str) -> Response {
        let r = self.row(ui, 34.0, t, icon, self.view == v);
        if r.clicked() {
            self.view = v;
            self.sel.clear();
        }
        r
    }
    fn node(&mut self, ui: &mut Ui, n: u8, v: View, t: &str, icon: &str, kids: bool) {
        let r = self.row(ui, 16.0, t, icon, self.view == v);
        let b = pos2(r.rect.left() + 8.0, r.rect.center().y);
        if kids {
            let st = Stroke::new(1.3_f32, ui.visuals().weak_text_color());
            let v = if self.expanded.contains(&n) { [vec2(-3.0, -1.5), vec2(0.0, 1.5), vec2(3.0, -1.5)] } else { [vec2(-1.5, -3.0), vec2(1.5, 0.0), vec2(-1.5, 3.0)] };
            ui.painter().add(Shape::line(v.iter().map(|q| b + *q).collect(), st));
        }
        let on_box = r.interact_pointer_pos().map(|p| p.x < b.x + 8.0).unwrap_or(false);
        if kids && ((r.clicked() && on_box) || r.double_clicked()) {
            if !self.expanded.remove(&n) {
                self.expanded.insert(n);
            }
        } else if r.clicked() {
            self.view = v;
            self.sel.clear();
        }
    }
}