//! Look of the main window: theme, toolbar, category tree, icons.
use crate::dialogs::*;
use crate::model::GrabProject;
use crate::ui::{Act, App, View};
use eframe::egui::*;
use std::path::PathBuf;
use std::sync::Arc;

pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    let dir = PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    let l = f.families.entry(FontFamily::Proportional).or_default();
    let mut at = 0;
    for n in ["tahoma.ttf", "segoeui.ttf", "mmrtext.ttf", "seguisym.ttf", "leelawui.ttf", "malgun.ttf", "msyh.ttc"] {
        if let Ok(b) = std::fs::read(dir.join(n)) {
            f.font_data.insert(n.into(), Arc::new(FontData::from_owned(b)));
            l.insert(at, n.into());
            at += 1;
        }
    }
    ctx.set_fonts(f);
}

/// `follow` = use Windows' dark colours when Windows is dark.
pub fn theme(ctx: &Context, follow: bool, size: f32) {
    let g = Color32::from_gray;
    let mut v = Visuals::light();
    v.panel_fill = g(240);
    v.window_fill = g(249);
    v.extreme_bg_color = Color32::WHITE;
    v.faint_bg_color = Color32::WHITE;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, g(10));
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, g(214));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, g(10));
    v.widgets.inactive.weak_bg_fill = g(253);
    v.widgets.inactive.bg_fill = g(253);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, g(190));
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(224, 238, 249);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 120, 212));
    let mut d = Visuals::dark();
    d.faint_bg_color = d.extreme_bg_color;
    for x in [&mut v, &mut d] {
        x.selection.bg_fill = Color32::from_rgb(0, 120, 215);
        x.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        for w in [&mut x.widgets.inactive, &mut x.widgets.hovered, &mut x.widgets.active, &mut x.widgets.open] {
            w.corner_radius = CornerRadius::same(3);
            w.expansion = 0.0;
        }
        x.window_corner_radius = CornerRadius::same(7);
    }
    ctx.set_visuals_of(Theme::Light, v);
    ctx.set_visuals_of(Theme::Dark, d);
    ctx.set_theme(if follow { ThemePreference::System } else { ThemePreference::Light });
    ctx.all_styles_mut(|s| {
        for (t, n) in [(TextStyle::Body, size), (TextStyle::Button, size), (TextStyle::Small, size - 1.0), (TextStyle::Heading, size + 2.0)] {
            s.text_styles.insert(t, FontId::proportional(n));
        }
        s.spacing.item_spacing = vec2(6.0, 4.0);
        s.spacing.button_padding = vec2(8.0, 2.0);
        s.interaction.selectable_labels = false;
    });
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Outline icons, each shaded from one colour to another. All drawn here.
pub fn paint_icon(p: &Painter, c: Pos2, k: f32, a: Act, on: bool) {
    let rgb = Color32::from_rgb;
    let (c1, c2) = if !on {
        (Color32::from_gray(178), Color32::from_gray(178))
    } else {
        match a {
            Act::Add => (rgb(70, 170, 110), rgb(100, 150, 190)),
            Act::Delete => (rgb(225, 80, 90), rgb(235, 140, 70)),
            Act::DeleteDone => (rgb(100, 100, 200), rgb(220, 70, 130)),
            Act::Options => (rgb(140, 90, 190), rgb(70, 110, 200)),
            Act::Scheduler => (rgb(215, 100, 130), rgb(120, 100, 190)),
            Act::StartQ => (rgb(90, 130, 210), rgb(80, 170, 130)),
            Act::StopQ => (rgb(110, 110, 210), rgb(215, 90, 120)),
            Act::Resume => (rgb(60, 160, 110), rgb(70, 130, 200)),
            Act::Stop | Act::StopAll => (rgb(220, 80, 80), rgb(150, 90, 190)),
            _ => (rgb(90, 120, 210), rgb(160, 100, 200)),
        }
    };
    let pen = |v: &[(f32, f32)], close: bool| {
        let mut v = v.to_vec();
        if close {
            v.push(v[0]);
        }
        for w in v.windows(2) {
            for n in 0..4 {
                let at = |t: f32| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
                let (s, e) = (at(n as f32 / 4.0), at((n + 1) as f32 / 4.0));
                let t = (s.0 + s.1 + 34.0) / 68.0;
                p.line_segment([c + vec2(s.0, s.1) * k, c + vec2(e.0, e.1) * k], Stroke::new((1.8 * k).max(1.1), mix(c1, c2, t)));
            }
        }
    };
    let ring = |x: f32, y: f32, r: f32| {
        let v: Vec<(f32, f32)> = (0..32).map(|n| n as f32 * std::f32::consts::TAU / 32.0).map(|t| (x + t.cos() * r, y + t.sin() * r)).collect();
        pen(&v, true);
    };
    let boxy = |x: f32, y: f32, x2: f32, y2: f32| pen(&[(x, y), (x2, y), (x2, y2), (x, y2)], true);
    let bin = || {
        boxy(-16.0, -12.0, 16.0, -8.0);
        pen(&[(-13.0, -8.0), (-11.0, 17.0), (11.0, 17.0), (13.0, -8.0)], false);
        pen(&[(-5.0, -12.0), (-5.0, -16.0), (5.0, -16.0), (5.0, -12.0)], false);
    };
    match a {
        Act::Add => pen(&[(-5.0, -16.0), (5.0, -16.0), (5.0, -5.0), (16.0, -5.0), (16.0, 5.0), (5.0, 5.0), (5.0, 16.0), (-5.0, 16.0), (-5.0, 5.0), (-16.0, 5.0), (-16.0, -5.0), (-5.0, -5.0)], true),
        Act::Resume => {
            ring(0.0, 0.0, 16.5);
            pen(&[(0.0, -9.0), (0.0, 9.0)], false);
            pen(&[(-6.0, 3.0), (0.0, 9.0), (6.0, 3.0)], false);
        }
        Act::Stop => {
            ring(0.0, 0.0, 16.5);
            boxy(-6.0, -6.0, 6.0, 6.0);
        }
        Act::StopAll => pen(
            &[(-9.0, 16.0), (-15.0, 3.0), (-12.0, 1.0), (-8.0, 6.0), (-8.0, -11.0), (-5.0, -13.0), (-3.0, -11.0), (-3.0, -2.0), (-3.0, -14.0), (0.0, -17.0), (2.0, -14.0), (2.0, -2.0), (2.0, -13.0), (5.0, -15.0), (7.0, -12.0), (7.0, -1.0), (7.0, -9.0), (10.0, -10.0), (12.0, -8.0), (12.0, 8.0), (8.0, 16.0)],
            true,
        ),
        Act::Delete => {
            bin();
            pen(&[(-4.0, -2.0), (-3.5, 11.0)], false);
            pen(&[(4.0, -2.0), (3.5, 11.0)], false);
        }
        Act::DeleteDone => {
            bin();
            pen(&[(-5.0, 4.0), (-1.0, 8.0), (6.0, -1.0)], false);
        }
        Act::Options => {
            let v: Vec<(f32, f32)> = (0..32)
                .map(|n| {
                    let r = if n % 4 < 2 { 16.5 } else { 12.5 };
                    let t = n as f32 * std::f32::consts::TAU / 32.0;
                    (t.cos() * r, t.sin() * r)
                })
                .collect();
            pen(&v, true);
            ring(0.0, 0.0, 6.0);
        }
        Act::Scheduler => {
            ring(0.0, 1.0, 14.0);
            pen(&[(0.0, -7.0), (0.0, 1.0), (7.0, 4.0)], false);
            pen(&[(-16.0, -9.0), (-9.0, -15.0)], false);
            pen(&[(16.0, -9.0), (9.0, -15.0)], false);
            pen(&[(-9.0, 12.0), (-12.0, 17.0)], false);
            pen(&[(9.0, 12.0), (12.0, 17.0)], false);
        }
        Act::StartQ | Act::StopQ => {
            pen(&[(-12.0, 13.0), (-16.0, 13.0), (-16.0, -16.0), (11.0, -16.0), (11.0, -12.0)], false);
            boxy(-11.0, -11.0, 16.0, 16.0);
            if a == Act::StartQ {
                pen(&[(3.0, -4.0), (3.0, 10.0)], false);
                pen(&[(-2.0, 5.0), (3.0, 10.0), (8.0, 5.0)], false);
            } else {
                boxy(-3.0, -3.0, 8.0, 8.0);
            }
        }
        Act::Grabber => {
            ring(0.0, 0.0, 16.0);
            pen(&[(-16.0, 0.0), (16.0, 0.0)], false);
            pen(&[(0.0, -16.0), (0.0, 16.0)], false);
        }
        Act::Tell => {
            boxy(-16.0, -3.0, -9.0, 16.0);
            pen(&[(-9.0, -2.0), (-3.0, -8.0), (-2.0, -16.0), (3.0, -15.0), (5.0, -11.0), (3.0, -4.0), (14.0, -4.0), (16.0, -1.0), (12.0, 14.0), (9.0, 16.0), (-4.0, 16.0), (-9.0, 13.0)], false);
        }
    }
}

fn folder(p: &Painter, r: Rect) {
    let c = r.center();
    let edge = Stroke::new(1.0_f32, Color32::from_rgb(176, 130, 40));
    p.rect(Rect::from_min_max(c + vec2(-7.0, -6.0), c + vec2(0.0, -1.0)), 1.0, Color32::from_rgb(248, 215, 120), edge, StrokeKind::Inside);
    p.rect(Rect::from_min_max(c + vec2(-7.0, -4.0), c + vec2(7.0, 6.0)), 1.0, Color32::from_rgb(252, 226, 140), edge, StrokeKind::Inside);
}
pub fn cat_icon(p: &Painter, r: Rect, cat: &str) {
    let c = r.center();
    let rgb = Color32::from_rgb;
    let edge = Stroke::new(1.0_f32, Color32::from_gray(120));
    let sheet = Rect::from_center_size(c, vec2(11.0, 14.0));
    match cat {
        "Music" => {
            let b = rgb(50, 110, 190);
            p.circle_filled(c + vec2(-4.0, 4.0), 2.6, b);
            p.circle_filled(c + vec2(4.0, 2.5), 2.6, b);
            p.line_segment([c + vec2(-2.0, 4.0), c + vec2(-2.0, -5.0)], Stroke::new(1.4_f32, b));
            p.line_segment([c + vec2(6.0, 2.0), c + vec2(6.0, -6.5)], Stroke::new(1.4_f32, b));
            p.line_segment([c + vec2(-2.0, -5.0), c + vec2(6.0, -6.5)], Stroke::new(2.4_f32, b));
        }
        "Programs" => {
            let w = Rect::from_center_size(c, vec2(14.0, 11.0));
            p.rect(w, 1.0, Color32::WHITE, Stroke::new(1.0_f32, rgb(60, 90, 140)), StrokeKind::Inside);
            p.rect_filled(Rect::from_min_size(w.min, vec2(14.0, 3.0)), 1.0, rgb(40, 100, 180));
            p.rect_filled(Rect::from_min_size(w.min + vec2(2.0, 5.0), vec2(5.0, 4.0)), 0.0, rgb(70, 150, 220));
        }
        "Video" => {
            let w = Rect::from_center_size(c, vec2(13.0, 13.0));
            p.rect_filled(w, 1.0, Color32::from_gray(60));
            p.rect_filled(w.shrink2(vec2(3.0, 1.5)), 0.0, rgb(90, 170, 210));
            for n in 0..4 {
                for x in [1.5, 11.5] {
                    p.circle_filled(w.min + vec2(x, 2.0 + n as f32 * 3.0), 0.8, Color32::WHITE);
                }
            }
        }
        "Compressed" => {
            p.rect(sheet, 1.0, rgb(250, 222, 130), Stroke::new(1.0_f32, rgb(176, 130, 40)), StrokeKind::Inside);
            for n in 0..5 {
                p.rect_filled(Rect::from_min_size(c + vec2(if n % 2 == 0 { -1.5 } else { 0.0 }, -6.0 + n as f32 * 2.2), vec2(2.0, 1.3)), 0.0, Color32::from_gray(80));
            }
        }
        _ => {
            p.rect(sheet, 1.0, Color32::WHITE, edge, StrokeKind::Inside);
            if cat == "Documents" {
                for n in 0..4 {
                    p.hline((c.x - 3.0)..=(c.x + 3.0), c.y - 4.0 + n as f32 * 2.6, Stroke::new(1.0_f32, Color32::from_gray(150)));
                }
            }
        }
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
        ScrollArea::horizontal().id_salt("tb").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                for (a, t, full, on) in [
                    (Act::Add, "Add URL", "Add URL", true),
                    (Act::Resume, "Resume", "Resume", can_go),
                    (Act::Stop, "Stop", "Stop", can_stop),
                    (Act::StopAll, "Stop All", "Stop All", any_run),
                    (Act::Delete, "Delete", "Delete", !self.sel.is_empty()),
                    (Act::DeleteDone, "Delete Co...", "Delete Completed", true),
                    (Act::Options, "Options", "Options", true),
                    (Act::Scheduler, "Scheduler", "Scheduler", true),
                    (Act::StartQ, "Start Qu...", "Start Queue", true),
                    (Act::StopQ, "Stop Qu...", "Stop Queue", true),
                    (Act::Tell, "Tell a Friend", "Tell a Friend", true),
                ] {
                    let w = if a == Act::Tell { 82.0 } else { 66.0 };
                    let size = if big { vec2(w, 69.0) } else { vec2(34.0, 32.0) };
                    let (r, resp) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
                    if on && resp.hovered() {
                        let h = ui.visuals().widgets.hovered;
                        ui.painter().rect(r.shrink(2.0), 4.0, h.weak_bg_fill, h.bg_stroke, StrokeKind::Inside);
                    }
                    let c = if big { pos2(r.center().x, r.top() + 25.0) } else { r.center() };
                    paint_icon(ui.painter(), c, if big { 1.0 } else { 0.62 }, a, on);
                    if big {
                        let col = if on { ui.visuals().text_color() } else { Color32::from_gray(160) };
                        ui.painter().text(pos2(r.center().x, r.top() + 54.0), Align2::CENTER_CENTER, t, FontId::proportional(12.0), col);
                    }
                    if resp.on_hover_text(full).clicked() && on {
                        doit = Some(a);
                    }
                    if matches!(a, Act::StartQ | Act::StopQ) {
                        // arrow: pick which queue
                        let (ar, resp) = ui.allocate_exact_size(vec2(16.0, size.y), Sense::click());
                        let m = pos2(ar.center().x, c.y + 7.0);
                        ui.painter().add(Shape::convex_polygon(vec![m + vec2(-4.0, -2.0), m + vec2(4.0, -2.0), m + vec2(0.0, 2.0)], ui.visuals().text_color(), Stroke::NONE));
                        let id = ui.make_persistent_id(("qmenu", full));
                        if resp.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(id));
                        }
                        popup_below_widget(ui, id, &resp, PopupCloseBehavior::CloseOnClick, |ui| {
                            ui.set_min_width(170.0);
                            let qs: Vec<String> = self.e.state().queues.iter().map(|q| q.name.clone()).collect();
                            for q in qs {
                                if ui.button(&q).clicked() {
                                    if a == Act::StartQ { self.e.start_queue(&q) } else { self.e.stop_queue(&q) }
                                }
                            }
                        });
                    }
                }
            });
        });
        if let Some(a) = doit {
            self.act(a);
        }
    }

    pub fn tree(&mut self, ui: &mut Ui) {
        ui.set_min_size(ui.available_size());
        let full = ui.max_rect();
        let line = Stroke::new(1.0_f32, Color32::from_gray(200));
        ui.painter().rect_stroke(full, 0.0, line, StrokeKind::Inside);
        let head = Rect::from_min_size(full.min, vec2(full.width(), 18.0));
        let ink = ui.visuals().text_color();
        ui.painter().text(head.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, "Categories", FontId::proportional(12.0), ink);
        let x = ui.interact(Rect::from_center_size(head.right_center() - vec2(9.0, 0.0), vec2(16.0, 16.0)), Id::new("hidecats"), Sense::click()).on_hover_text("Hide categories");
        for s in [-1.0, 1.0] {
            let c = x.rect.center();
            ui.painter().line_segment([c + vec2(-3.5, -3.5 * s), c + vec2(3.5, 3.5 * s)], Stroke::new(1.8_f32, ink));
        }
        if x.clicked() {
            self.opts.show_categories = false;
            self.save_opts();
        }
        let body = Rect::from_min_max(full.min + vec2(1.0, 18.0), full.max - vec2(1.0, 1.0));
        ui.painter().rect_filled(body, 0.0, ui.visuals().extreme_bg_color);
        let cats: Vec<String> = self.opts.categories.iter().map(|c| c.name.clone()).filter(|c| c != "General").collect();
        let qs: Vec<(String, bool)> = self.e.state().queues.iter().map(|q| (q.name.clone(), q.running)).collect();
        let grabs: Vec<GrabProject> = self.e.state().grabs.clone();
        let mut ui = ui.new_child(UiBuilder::new().max_rect(body));
        ScrollArea::both().id_salt("tree").auto_shrink(false).show(&mut ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            type Mk = fn(String) -> View;
            for (n, root, t, mk) in [
                (0u8, View::All, "All Downloads", View::Cat as Mk),
                (1, View::Unfinished, "Unfinished", View::UnfinishedCat as Mk),
                (2, View::Finished, "Finished", View::FinishedCat as Mk),
            ] {
                self.node(ui, n, root, t, true);
                if self.expanded.contains(&n) {
                    for c in &cats {
                        self.leaf(ui, mk(c.clone()), c, c);
                    }
                }
            }
            self.node(ui, 3, View::Grabs, "Grabber projects", !grabs.is_empty());
            if self.expanded.contains(&3) {
                for (k, g) in grabs.iter().enumerate() {
                    let r = self.row(ui, 42.0, &g.name, "Documents", false);
                    if r.double_clicked() {
                        self.open(Kind::grab(g.clone(), Some(k)));
                    }
                    r.context_menu(|ui| {
                        if ui.button("Open").clicked() {
                            ui.close_menu();
                            self.open(Kind::grab(g.clone(), Some(k)));
                        }
                        if ui.button("Delete").clicked() {
                            ui.close_menu();
                            self.e.state().grabs.remove(k);
                            self.dialogs.retain(|d| !matches!(d.kind, Kind::Grab(_)));
                        }
                    });
                }
            }
            self.node(ui, 4, View::AllQueues, "Queues", true);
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
        let font = FontId::proportional(12.0);
        let g = ui.painter().layout_no_wrap(t.to_string(), font, ui.visuals().text_color());
        let (r, resp) = ui.allocate_exact_size(vec2((x + 18.0 + g.size().x).max(ui.available_width()), 16.0), Sense::click());
        let ic = Rect::from_min_size(r.min + vec2(x, 0.0), vec2(16.0, 16.0));
        if matches!(icon, "root" | "Queue") { folder(ui.painter(), ic) } else { cat_icon(ui.painter(), ic, icon) }
        let at = pos2(ic.right() + 4.0, r.center().y - g.size().y / 2.0);
        if sel || resp.hovered() {
            ui.painter().rect_filled(Rect::from_min_size(at, g.size()).expand2(vec2(2.0, 1.0)), 0.0, ui.visuals().panel_fill);
        }
        ui.painter().galley(at, g, ui.visuals().text_color());
        resp
    }
    fn leaf(&mut self, ui: &mut Ui, v: View, t: &str, icon: &str) -> Response {
        let r = self.row(ui, 42.0, t, icon, self.view == v);
        let y = r.rect.center().y;
        ui.painter().add(Shape::dotted_line(&[pos2(r.rect.left() + 31.0, y), pos2(r.rect.left() + 41.0, y)], Color32::GRAY, 2.0, 0.5));
        ui.painter().add(Shape::dotted_line(&[pos2(r.rect.left() + 31.0, r.rect.top()), pos2(r.rect.left() + 31.0, y)], Color32::GRAY, 2.0, 0.5));
        if r.clicked() {
            self.view = v;
            self.sel.clear();
        }
        r
    }
    fn node(&mut self, ui: &mut Ui, n: u8, v: View, t: &str, kids: bool) {
        let r = self.row(ui, 22.0, t, "root", self.view == v);
        let b = Rect::from_center_size(pos2(r.rect.left() + 12.0, r.rect.center().y), vec2(9.0, 9.0));
        let gray = Stroke::new(1.0_f32, Color32::from_gray(140));
        if kids {
            ui.painter().rect_stroke(b, 0.0, gray, StrokeKind::Inside);
            let ink = Stroke::new(1.0_f32, ui.visuals().text_color());
            ui.painter().hline((b.left() + 2.0)..=(b.right() - 2.0), b.center().y, ink);
            if !self.expanded.contains(&n) {
                ui.painter().vline(b.center().x, (b.top() + 2.0)..=(b.bottom() - 2.0), ink);
            }
        }
        let on_box = r.interact_pointer_pos().map(|p| b.expand(3.0).contains(p)).unwrap_or(false);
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
