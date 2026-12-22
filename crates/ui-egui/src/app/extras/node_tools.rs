//! Weitere Eigenschaften und Minileiste über dem gewählten Punkt.

use super::*;
use crate::app::icons::Icon;
use crate::app::syslook::{pane_button, pane_button_if, pane_toggle, pane_toggle_icon};

/// Vorschläge für die Schriftfarbe
const TEXT_COLORS: [&str; 8] = ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2", "#ffffff"];

impl Mindfrei {
    /// Schrift, Bild, Callout, Kommentare, interner Link – in der Seitenleiste.
    pub(in crate::app) fn inspector_more(&mut self, ui: &mut Ui, id: NodeId) {
        let head = |ui: &mut Ui, t: &str| {
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new(crate::i18n::tr(t)).strong());
        };
        let n = self.s.map.nodes[id].clone();

        head(ui, "Schrift");
        ui.horizontal(|ui| {
            // Größe in Punkt; ändert sich nur durch Eingabe (kein Einrasten beim bloßen Anzeigen)
            let depth = self.s.map.depth(id);
            let pt0 = crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0);
            let mut pt = (pt0 * 2.0).round() / 2.0;
            let r = ui.add(egui::DragValue::new(&mut pt).range(crate::model::FONT_PT_MIN..=crate::model::FONT_PT_MAX).speed(0.5).max_decimals(1).suffix(" pt"));
            if (r.drag_stopped() || (r.changed() && !r.dragged())) && (pt - pt0).abs() > 0.01 {
                self.exec_sel("node.font", json!({"size": pt}));
            }
            for (icon, tip, cmd, on) in [
                (Icon::Bold, "Fett", "node.bold", self.s.map.is_bold(id, depth)),
                (Icon::Italic, "Kursiv", "node.italic", n.italic),
                (Icon::Underline, "Unterstrichen", "node.underline", n.underline),
            ] {
                if pane_toggle_icon(ui, on, icon).tip_icon(crate::i18n::tr(tip)).clicked() {
                    self.run(cmd);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for c in TEXT_COLORS {
                let col = parse_hex(c).unwrap_or(Color32::GRAY);
                if swatch(ui, col, n.text_color.as_deref() == Some(c), c).clicked() {
                    self.exec_sel("node.font", json!({"color": c}));
                }
            }
            self.color_wheel(ui, colors_ui::ColorTarget::Sel("node.font", "color"), n.text_color.as_deref(), &TEXT_COLORS, colors_ui::MenuOpts { auto: Some("Automatisch"), none: false });
            if pane_button(ui, Icon::ClearFormat, crate::i18n::tr("Standard")).tip(crate::i18n::tr("Größe, Farbe, kursiv und unterstrichen wieder wie im Design")).clicked() {
                self.exec_sel("node.font", json!({"color": null, "scale": null, "italic": false, "underline": false}));
            }
        });

        head(ui, "Bild");
        ui.horizontal(|ui| {
            if let Some(img) = &n.image {
                ui.small(std::path::Path::new(img).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
                if pane_button(ui, Icon::Delete, crate::i18n::tr("Entfernen")).tip(crate::i18n::tr("Bild vom Punkt entfernen")).clicked() {
                    self.exec("node.image", json!({"id": id, "file": null}));
                }
            }
            if pane_button(ui, Icon::Image, crate::i18n::tr("Bild wählen …")).tip(crate::i18n::tr("Bilddatei auswählen und in den Punkt einfügen")).clicked() {
                self.run("node.imagePick");
            }
        });
        ui.small(crate::i18n::tr("Tipp: Bilddatei einfach auf einen Punkt ziehen."));

        head(ui, "Callout");
        let mut co = n.callout.clone().unwrap_or_default();
        let r = ui.add(egui::TextEdit::multiline(&mut co).desired_rows(1).hint_text(crate::i18n::tr("Sprechblase am Punkt")).desired_width(f32::INFINITY));
        if r.gained_focus() {
            self.s.checkpoint("Callout");
        }
        if r.changed() {
            self.s.map.nodes[id].callout = if co.trim().is_empty() { None } else { Some(co) };
            self.s.dirty = true;
        }
        if n.callout.is_some() {
            self.label_format_row(ui, mindfrei_core::textfmt::callout(&n), json!({"part": "callout", "id": id}));
        }

        head(ui, "Kommentare");
        for (i, (a, d, t)) in n.comments().into_iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{a} · {d}")).small().strong());
                if pane_button(ui, Icon::Close, "").tip_icon(crate::i18n::tr("Kommentar löschen")).clicked() {
                    self.exec("node.commentRemove", json!({"id": id, "index": i}));
                }
            });
            ui.label(t);
        }
        let r = ui.add(egui::TextEdit::multiline(&mut self.comment_draft).desired_rows(1).hint_text(crate::i18n::tr("Kommentar schreiben …")).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.focus_comment) {
            r.request_focus();
        }
        ui.horizontal(|ui| {
            ui.small(crate::i18n::tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut self.author).desired_width(90.0));
            if pane_button_if(ui, !self.comment_draft.trim().is_empty(), Icon::Comment, crate::i18n::tr("Hinzufügen")).tip(crate::i18n::tr("Kommentar mit Name und Datum an den Punkt hängen")).clicked() {
                let text = std::mem::take(&mut self.comment_draft);
                let author = if self.author.trim().is_empty() { crate::i18n::tr("Ich").to_string() } else { self.author.clone() };
                self.exec("node.comment", json!({"id": id, "text": text, "author": author}));
            }
        });

        head(ui, "Link zu Punkt");
        ui.horizontal(|ui| {
            if {
                let picking = self.link_pick.is_some();
                pane_toggle(ui, picking, crate::i18n::tr(if picking { "Ziel anklicken …" } else { "Ziel in der Map wählen" })).tip(crate::i18n::tr("Danach den Punkt anklicken, zu dem der Link führen soll"))
            }
            .clicked() {
                self.run("node.linkPick");
            }
            if let Some(l) = n.link.as_deref().filter(|l| l.starts_with('#')) {
                let name = self.s.map.nodes.iter().find(|x| x.alive && x.uid == l[1..]).map(|x| x.text.lines().next().unwrap_or("").to_string());
                ui.small(format!("→ {}", name.unwrap_or_else(|| crate::i18n::tr("(fehlt)").into())));
            }
        });
    }
}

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
