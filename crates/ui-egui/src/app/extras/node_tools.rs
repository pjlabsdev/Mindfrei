//! Minileiste über dem gewählten Punkt.

use super::*;

impl Mindfrei {
    /// Kleine Formatleiste über dem ausgewählten Punkt (Muster: Minileiste aus WordCraft).
    pub(in crate::app) fn mini_bar(&mut self, ctx: &egui::Context, node: Rect, area: Rect) {
        let k = super::super::ribbon::Tok::of(self.theme());
        let id = self.s.sel;
        let n = self.s.map.nodes[id].clone();
        let depth = self.s.map.depth(id);
        let w = 410.0;
        let mut pos = pos2(node.center().x - w / 2.0, node.top() - 42.0);
        if pos.y < area.top() + 4.0 {
            pos.y = node.bottom() + 8.0;
        }
        pos.x = pos.x.clamp(area.left() + 4.0, (area.right() - w - 4.0).max(area.left() + 4.0));
        let mut run: Option<&'static str> = None;
        let mut size: Option<f32> = None;
        let mut marker: Option<Option<&'static str>> = None;
        // Middle: Kontextmenüs und Popups (Foreground) liegen darüber, wie in Office
        egui::Area::new(egui::Id::unique("pj_minibar")).order(egui::Order::Middle).fixed_pos(pos).interactable(true).show(ctx, |ui| {
            egui::Frame::NONE
                .fill(k.menu_bg)
                .stroke(Stroke::new(1.0, k.border))
                .corner_radius(6.0)
                .shadow(egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(40) })
                .inner_margin(egui::Margin::symmetric(4, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        use super::super::icons::Icon;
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
                        let pt = crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0);
                        size = super::super::syslook::size_box(ui, id, pt, super::super::syslook::Take::Leave);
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
}
