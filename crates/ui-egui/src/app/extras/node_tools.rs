//! Minileiste über dem gewählten Punkt.

use super::*;

impl Mindfrei {
    /// Kleine Formatleiste über dem ausgewählten Punkt (Muster: Minileiste aus WordCraft).
    pub(in crate::app) fn mini_bar(&mut self, ctx: &egui::Context, node: Rect, area: Rect) {
        let k = super::super::ribbon::Tok::of(self.theme());
        let id = self.s.sel;
        let n = self.s.map.nodes[id].clone();
        let depth = self.s.map.depth(id);
        let w = 334.0;
        let mut pos = pos2(node.center().x - w / 2.0, node.top() - 38.0);
        if pos.y < area.top() + 4.0 {
            pos.y = node.bottom() + 8.0;
        }
        pos.x = pos.x.clamp(area.left() + 4.0, (area.right() - w - 4.0).max(area.left() + 4.0));
        let mut run: Option<&'static str> = None;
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
                        let b = |ui: &mut Ui, icon: Icon, tip: &str, on: bool, enabled: bool| super::super::ribbon::small(ui, &k, icon, "", tip, on, enabled);
                        if b(ui, Icon::Child, "Unterpunkt (Tab)", false, true).clicked() {
                            run = Some("node.child");
                        }
                        if b(ui, Icon::Sibling, "Nachbarpunkt (Enter)", false, depth >= 1).clicked() {
                            run = Some("node.sibling");
                        }
                        ui.separator();
                        if b(ui, Icon::Bold, "Fett", self.s.map.is_bold(id, depth), true).clicked() {
                            run = Some("node.bold");
                        }
                        if b(ui, Icon::Italic, "Kursiv", n.italic, true).clicked() {
                            run = Some("node.italic");
                        }
                        if b(ui, Icon::Underline, "Unterstrichen", n.underline, true).clicked() {
                            run = Some("node.underline");
                        }
                        if b(ui, Icon::FontBigger, "Schrift größer", false, true).clicked() {
                            run = Some("font.bigger");
                        }
                        if b(ui, Icon::FontSmaller, "Schrift kleiner", false, true).clicked() {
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
                        if b(ui, Icon::Note, "Notiz", !n.note.is_empty(), true).clicked() {
                            run = Some("node.note");
                        }
                        if b(ui, Icon::Link, "Link", n.link.is_some(), true).clicked() {
                            run = Some("node.link");
                        }
                    });
                });
        });
        if let Some(c) = marker {
            let now = self.s.map.nodes[id].background.as_deref() == c;
            self.exec_sel("format.marker", serde_json::json!({"color": if now { None } else { c }}));
        }
        if let Some(r) = run {
            self.run(r);
        }
    }
}
