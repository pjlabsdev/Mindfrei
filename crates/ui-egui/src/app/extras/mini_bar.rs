//! Kleine Formatleiste über dem gewählten Punkt: verschiebbar und auf einen Kreis einklappbar.

use super::*;
use crate::app::icons::Icon;
use crate::app::syslook::{icon_item, Tips as _};

/// Abstand zum Rand der Arbeitsfläche
const EDGE: f32 = 4.0;
/// Durchmesser des Kreises
const DOT: f32 = 32.0;
/// Größe der Leiste, bevor sie einmal gezeichnet ist
const BAR: Vec2 = vec2(450.0, 34.0);

/// Leiste oder Kreis am Mauszeiger
pub(in crate::app) struct MiniDrag {
    /// vom Zeiger bis zur linken oberen Ecke
    grab: Vec2,
    /// Platz vor dem Ziehen, für Esc
    before: Option<(f32, f32)>,
}

/// Linke obere Ecke: am festen Platz, sonst über dem Punkt (ohne Platz dort: darunter); immer ganz
/// in der Arbeitsfläche und auf ganzen Punkten.
fn corner(place: Option<(f32, f32)>, size: Vec2, node: Rect, area: Rect) -> Pos2 {
    let at = match place {
        Some((x, y)) => area.min + vec2(x, y),
        None => {
            let above = node.top() - size.y - 8.0;
            pos2(node.center().x - size.x / 2.0, if above < area.top() + EDGE { node.bottom() + 8.0 } else { above })
        }
    };
    let room = area.shrink(EDGE);
    pos2(at.x.min(room.right() - size.x).max(room.left()), at.y.min(room.bottom() - size.y).max(room.top())).round()
}

/// Griff am linken Rand: zwei Reihen Punkte, wie bei verschiebbaren Symbolleisten üblich.
fn grip(ui: &mut Ui, color: Color32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(14.0, 26.0), Sense::click_and_drag());
    for x in [-2.0, 2.0] {
        for y in [-6.0, -2.0, 2.0, 6.0] {
            ui.painter().circle_filled(r.center() + vec2(x, y), 1.0, color);
        }
    }
    resp
}

impl Mindfrei {
    /// Kleine Formatleiste über dem ausgewählten Punkt oder an ihrem festen Platz.
    pub(in crate::app) fn mini_bar(&mut self, ctx: &egui::Context, node: Rect, area: Rect) {
        let k = super::super::ribbon::Tok::of(self.theme());
        let folded = self.beh.mini.folded;
        let area_id = egui::Id::unique(if folded { "pj_minibar_dot" } else { "pj_minibar" });
        let size = if folded { Vec2::splat(DOT) } else { ctx.memory(|m| m.area_rect(area_id)).map_or(BAR, |r| r.size()) };
        let pos = corner(self.beh.mini.place, size, node, area);
        let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(40) };
        // Middle: Kontextmenüs und Popups (Foreground) liegen darüber, wie in Office
        let layer = egui::Area::new(area_id).order(egui::Order::Middle).fixed_pos(pos).interactable(true);
        if folded {
            layer.show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let p = ui.painter();
                p.add(shadow.as_shape(r, (DOT / 2.0) as u8));
                p.circle(r.center(), DOT / 2.0 - 0.5, if resp.hovered() { k.hover } else { k.menu_bg }, Stroke::new(1.0, k.border));
                super::super::icons::paint(p, Rect::from_center_size(r.center(), Vec2::splat(20.0)), Icon::MiniBar, k.text, k.accent);
                self.mini_move(&resp, pos, area);
                self.mini_menu(&resp);
                if resp.tip_icon(crate::i18n::tr("Formatleiste ausklappen (Ziehen verschiebt sie)")).clicked() {
                    self.run("view.miniBarFold");
                }
            });
            return;
        }
        let id = self.s.sel;
        let n = self.s.map.nodes[id].clone();
        let mut run: Option<&'static str> = None;
        let mut size: Option<f32> = None;
        let mut marker: Option<Option<&'static str>> = None;
        layer.show(ctx, |ui| {
            egui::Frame::NONE
                .fill(k.menu_bg)
                .stroke(Stroke::new(1.0, k.border))
                .corner_radius(6.0)
                .shadow(shadow)
                .inner_margin(egui::Margin::symmetric(4, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let g = grip(ui, k.dim).on_hover_cursor(egui::CursorIcon::Grab);
                        self.mini_move(&g, pos, area);
                        self.mini_menu(&g);
                        if g.tip_icon(crate::i18n::tr("Formatleiste verschieben (Doppelklick: zurück an den Punkt)")).double_clicked() {
                            self.beh.mini.place = None;
                        }
                        let b = |ui: &mut Ui, icon: Icon, tip: &str, on: bool| super::super::ribbon::small(ui, &k, icon, "", tip, on, true);
                        if b(ui, Icon::Child, "Unterpunkt (Tab)", false).clicked() {
                            run = Some("node.child");
                        }
                        if super::super::ribbon::small(ui, &k, Icon::Sibling, "", "Nachbarpunkt (Enter)", false, self.gate("node.sibling")).clicked() {
                            run = Some("node.sibling");
                        }
                        ui.separator();
                        if b(ui, Icon::Bold, "Fett", self.is_on("node.bold")).clicked() {
                            run = Some("node.bold");
                        }
                        if b(ui, Icon::Italic, "Kursiv", self.is_on("node.italic")).clicked() {
                            run = Some("node.italic");
                        }
                        if b(ui, Icon::Underline, "Unterstrichen", self.is_on("node.underline")).clicked() {
                            run = Some("node.underline");
                        }
                        let pt = self.shown_size();
                        size = super::super::syslook::size_box(ui, id, pt, super::super::syslook::Take::Leave);
                        if let Some(v) = super::super::syslook::size_over() {
                            self.offer_sel("node.font", serde_json::json!({"size": v}));
                        }
                        if b(ui, Icon::FontBigger, "Schrift größer", false).clicked() {
                            run = Some("font.bigger");
                        }
                        if b(ui, Icon::FontSmaller, "Schrift kleiner", false).clicked() {
                            run = Some("font.smaller");
                        }
                        ui.separator();
                        for (name, c) in super::super::ribbon::MARKERS.iter().skip(1).take(3) {
                            let col = c.and_then(crate::theme::parse_hex).unwrap_or(Color32::GRAY);
                            if super::super::swatch(ui, col, n.background.as_deref() == *c, name).clicked() {
                                marker = Some(*c);
                            }
                        }
                        let quick: Vec<&str> = super::super::ribbon::MARKERS.iter().filter_map(|m| m.1).collect();
                        self.color_wheel_window(ui, colors_ui::ColorTarget::Sel("format.marker", "color"), n.background.as_deref(), &quick);
                        ui.separator();
                        if b(ui, Icon::Note, "Notiz", !n.note.is_empty()).clicked() {
                            run = Some("node.note");
                        }
                        if b(ui, Icon::Link, "Link", n.link.is_some()).clicked() {
                            run = Some("node.link");
                        }
                        ui.separator();
                        if b(ui, Icon::MiniBarFold, "Auf einen Kreis einklappen", false).clicked() {
                            run = Some("view.miniBarFold");
                        }
                    });
                });
        });
        if let Some(c) = marker {
            let now = self.s.map.nodes[id].background.as_deref() == c;
            self.exec_sel("format.marker", serde_json::json!({"color": if now { None } else { c }}));
        }
        if let Some(pt) = size {
            self.exec_sel("node.font", serde_json::json!({"size": pt}));
        }
        if let Some(r) = run {
            self.run(r);
        }
    }

    /// Leiste oder Kreis am Griff `resp` verschieben; `pos` ist die Ecke in diesem Bild.
    fn mini_move(&mut self, resp: &egui::Response, pos: Pos2, area: Rect) {
        let primary = egui::PointerButton::Primary;
        if resp.drag_started_by(primary) {
            if let Some(from) = resp.ctx.input(|i| i.pointer.press_origin()) {
                self.mini_drag = Some(MiniDrag { grab: pos - from, before: self.beh.mini.place });
            }
        }
        if let (Some(d), Some(at)) = (self.mini_drag.as_ref().filter(|_| resp.dragged_by(primary)), resp.interact_pointer_pos()) {
            // gemerkt wird, wo sie wirklich steht: sonst klebt sie nach dem Rand am Zeiger vorbei
            let to = corner(Some((at + d.grab - area.min).into()), resp.ctx.memory(|m| m.area_rect(resp.layer_id.id)).map_or(Vec2::ZERO, |r| r.size()), Rect::NOTHING, area);
            self.beh.mini.place = Some((to - area.min).into());
            resp.ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            resp.ctx.request_repaint();
        }
        if !resp.dragged_by(primary) {
            // Esc beendet das Ziehen, während die Taste noch gedrückt ist
            if let Some(d) = self.mini_drag.take().filter(|_| resp.ctx.input(|i| i.pointer.any_down())) {
                self.beh.mini.place = d.before;
            }
        }
    }

    /// Rechtsklick auf Griff oder Kreis.
    fn mini_menu(&mut self, resp: &egui::Response) {
        resp.context_menu(|ui| {
            crate::app::syslook::menu_style(ui);
            let fold = if self.beh.mini.folded { "Ausklappen" } else { "Auf einen Kreis einklappen" };
            for (icon, label, id) in [(Icon::MiniBarFold, fold, "view.miniBarFold"), (Icon::ResetPos, "Zurück an den Punkt", "view.miniBarHome"), (Icon::Close, "Formatleiste ausschalten", "view.miniBar")] {
                if icon_item(ui, icon, label, self.gate(id)).clicked() {
                    self.run(id);
                    ui.close();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::headless::app;

    fn frame(app: &mut Mindfrei, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
        let ctx = app.ctx.clone().unwrap();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 1000.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
        out.shapes
    }

    /// Mitte des Textes `t` unterhalb des Menübands.
    fn at(app: &mut Mindfrei, t: &str) -> Option<Pos2> {
        frame(app, vec![]).iter().find_map(|c| match &c.shape {
            egui::Shape::Text(x) if x.galley.text() == t && x.pos.y > 200.0 => Some(x.pos + x.galley.size() / 2.0),
            _ => None,
        })
    }

    fn click(app: &mut Mindfrei, pos: Pos2) {
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for ev in [vec![egui::Event::PointerMoved(pos)], vec![button(true)], vec![button(false)], vec![]] {
            frame(app, ev);
        }
    }

    #[test]
    fn mini_bar_sets_the_font_size() {
        let mut map = Map::new("Mitte");
        let a = map.add_child(map.root, "A");
        let mut app = app(map);
        app.show_panel = false;
        app.s.sel = a;
        frame(&mut app, vec![]);
        let size = |app: &Mindfrei| 16.0 * app.s.map.nodes[a].font_scale.unwrap_or(1.0);
        let field = at(&mut app, "16").expect("Größe in der Minileiste");
        click(&mut app, field + vec2(24.0, 0.0));
        let entry = at(&mut app, "28").expect("Liste der Größen offen");
        click(&mut app, entry);
        assert_eq!(size(&app), 28.0);
        // eintippen: die Tasten gehen ins Feld, nicht in die Map
        let (count, field) = (app.s.map.nodes.len(), at(&mut app, "28").expect("neue Größe"));
        click(&mut app, field);
        frame(&mut app, vec![egui::Event::Text("30".into())]);
        let key = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        frame(&mut app, vec![key(true)]);
        frame(&mut app, vec![key(false)]);
        assert_eq!((size(&app), app.s.sel, app.s.map.nodes.len()), (30.0, a, count));
        assert_eq!(app.s.map.nodes[a].text, "A");
    }

    fn bar(app: &Mindfrei) -> Option<Rect> {
        let ctx = app.ctx.clone().unwrap();
        ctx.memory(|m| {
            let id = egui::Id::unique(if app.beh.mini.folded { "pj_minibar_dot" } else { "pj_minibar" });
            m.areas().visible_last_frame(&egui::LayerId::new(egui::Order::Middle, id)).then(|| m.area_rect(id)).flatten()
        })
    }

    fn drag(app: &mut Mindfrei, from: Pos2, to: Pos2, release: bool) {
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(app, vec![egui::Event::PointerMoved(from)]);
        frame(app, vec![button(from, true)]);
        for i in 1..=4 {
            frame(app, vec![egui::Event::PointerMoved(from.lerp(to, i as f32 / 4.0))]);
        }
        if release {
            frame(app, vec![button(to, false)]);
        }
        frame(app, vec![]);
    }

    fn with_topics() -> (Mindfrei, NodeId, NodeId) {
        let mut map = Map::new("Mitte");
        let (a, b) = (map.add_child(map.root, "A"), map.add_child(map.root, "B"));
        let mut app = app(map);
        app.show_panel = false;
        app.beh.pane_on_click = false;
        app.s.sel = a;
        for _ in 0..3 {
            frame(&mut app, vec![]);
        }
        (app, a, b)
    }

    #[test]
    fn the_bar_moves_stays_and_goes_home() {
        let (mut app, a, b) = with_topics();
        let start = bar(&app).unwrap();
        let grip = start.left_center() + vec2(11.0, 0.0);
        let by = vec2(-180.0, 90.0);
        drag(&mut app, grip, grip + by, true);
        let moved = bar(&app).unwrap();
        assert!((moved.min - start.min - by).length() < 1.5, "{start:?} → {moved:?}");
        assert_eq!((app.s.sel, app.mini_drag.is_none()), (a, true));
        // fester Platz: folgt der Auswahl nicht mehr
        app.s.sel = b;
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        assert!((bar(&app).unwrap().min - moved.min).length() < 1.0);
        // über den Rand hinaus bleibt sie ganz zu sehen
        let grip = moved.left_center() + vec2(11.0, 0.0);
        drag(&mut app, grip, pos2(3000.0, 3000.0), true);
        let (r, area) = (bar(&app).unwrap(), app.canvas_rect.unwrap());
        assert!(area.contains_rect(r), "{r:?} ragt aus {area:?}");
        app.run("view.miniBarHome");
        app.s.sel = a;
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        assert!((bar(&app).unwrap().min - start.min).length() < 1.5);
    }

    #[test]
    fn escape_puts_the_bar_back() {
        let (mut app, a, _) = with_topics();
        let start = bar(&app).unwrap();
        let grip = start.left_center() + vec2(11.0, 0.0);
        drag(&mut app, grip, grip + vec2(0.0, 120.0), false);
        assert!(app.beh.mini.place.is_some());
        frame(&mut app, vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        frame(&mut app, vec![egui::Event::PointerMoved(grip + vec2(0.0, 150.0))]);
        assert_eq!((app.beh.mini.place, app.s.sel), (None, a));
    }

    #[test]
    fn a_circle_folds_moves_and_unfolds() {
        let (mut app, _, _) = with_topics();
        app.run("view.miniBarFold");
        frame(&mut app, vec![]);
        frame(&mut app, vec![]);
        let dot = bar(&app).unwrap();
        assert_eq!(dot.size(), Vec2::splat(DOT));
        // Ziehen verschiebt nur, ein Klick klappt auf
        drag(&mut app, dot.center(), dot.center() + vec2(60.0, 100.0), true);
        let moved = bar(&app).unwrap();
        assert!(app.beh.mini.folded && (moved.min - dot.min - vec2(60.0, 100.0)).length() < 1.5, "{dot:?} → {moved:?}");
        click(&mut app, moved.center());
        assert!(!app.beh.mini.folded);
        // Einstellungen merken Platz und Form
        let kept: Settings = serde_json::from_value(serde_json::to_value(app.current_settings()).unwrap()).unwrap();
        assert!(kept.behaviour.mini == app.beh.mini && kept.behaviour.mini.place.is_some());
        // ausgeblendet ist beides weg, die Leiste und der Kreis
        app.run("view.miniBar");
        for folded in [false, true] {
            app.beh.mini.folded = folded;
            frame(&mut app, vec![]);
            frame(&mut app, vec![]);
            assert!(bar(&app).is_none() && !app.mini_toolbar);
        }
    }
}
