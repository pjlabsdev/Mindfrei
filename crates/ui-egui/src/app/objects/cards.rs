//! Karten der Brainstorming- und Kanban-Ansicht.

use super::*;

impl Mindfrei {
    /// Eine Karte zeichnen; gibt ihr Rechteck zurück.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn card(&mut self, ui: &mut Ui, k: &Tok, t: &Theme, id: NodeId, col: Color32, w: f32, sticky: bool, act: &mut Vec<(&'static str, serde_json::Value)>, select: &mut Option<NodeId>) -> Rect {
        let n = self.s.map.nodes[id].clone();
        let inner = w - 20.0;
        let editing = self.board.edit.as_ref().is_some_and(|e| e.0 == id);
        let g = ui.painter().layout(if n.text.is_empty() { " ".into() } else { n.text.clone() }, FontId::proportional(14.0), k.text, inner);
        let progress = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
        let owner = n.attr(crate::model::TASK_OWNER).map(str::to_string).filter(|s| !s.is_empty());
        let end = n.attr(crate::model::TASK_END).map(str::to_string).filter(|s| !s.is_empty());
        let tags = n.tags();
        let icons = draw::icons_of(&self.s.map, id);
        let mut h = g.size().y + 18.0;
        let meta = !sticky && (owner.is_some() || end.is_some() || !n.children.is_empty() || !n.note.is_empty() || n.formula.is_some() || n.table.is_some() || n.image.is_some());
        if !icons.is_empty() {
            h += 20.0;
        }
        if meta {
            h += 18.0;
        }
        if !tags.is_empty() && !sticky {
            h += 20.0;
        }
        if progress.is_some() && !sticky {
            h += 10.0;
        }
        if editing {
            h = h.max(64.0);
        }
        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let p = ui.painter();
        let sel = self.s.sel == id && self.paper.is_none();
        let dragging = self.board.drag == Some(id);
        let fill = if sticky {
            // Haftnotiz in der Farbe der Gruppe, aufgehellt
            let a = if k.dark { 0.30 } else { 0.22 };
            let base = if k.dark { Color32::from_gray(40) } else { Color32::WHITE };
            lerp_color(base, col, a)
        } else if k.dark {
            Color32::from_gray(48)
        } else {
            Color32::WHITE
        };
        if !dragging {
            p.rect_filled(r.translate(vec2(0.0, 1.5)), 8.0, Color32::from_black_alpha(if k.dark { 60 } else { 18 }));
        }
        p.rect_filled(r, 8.0, if dragging { fill.gamma_multiply(0.4) } else { fill });
        p.rect_stroke(r, 8.0, Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { k.accent } else { k.border }), egui::StrokeKind::Inside);
        if !sticky {
            p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 6.0), vec2(3.0, r.height() - 12.0)), 1.5, col);
        }
        let mut y = r.top() + 9.0;
        if !icons.is_empty() {
            let mut x = r.left() + 18.0;
            for ic in &icons {
                draw::paint_icon(&mut draw::EguiPen { painter: p }, ic, pos2(x, y + 8.0), 15.0);
                x += 19.0;
            }
            y += 20.0;
        }
        let text_rect = Rect::from_min_size(pos2(r.left() + 10.0, y), vec2(inner, g.size().y.max(20.0)));
        if !editing {
            p.galley(text_rect.min, g, k.text);
        }
        y += text_rect.height() + 4.0;
        if !tags.is_empty() && !sticky {
            let mut x = r.left() + 10.0;
            for tag in &tags {
                let tg = p.layout_no_wrap(tag.clone(), FontId::proportional(11.5), k.text);
                let tr = Rect::from_min_size(pos2(x, y), tg.size() + vec2(10.0, 4.0));
                if tr.right() > r.right() - 8.0 {
                    break;
                }
                p.rect_filled(tr, 8.0, k.accent_soft);
                p.galley(tr.min + vec2(5.0, 2.0), tg, k.text);
                x = tr.right() + 4.0;
            }
            y += 20.0;
        }
        if meta {
            let mut parts = Vec::new();
            if let Some(o) = &owner {
                parts.push(o.clone());
            }
            if let Some(e) = &end {
                parts.push(crate::i18n::trf("bis {}", &[e]));
            }
            if !n.children.is_empty() {
                parts.push(crate::i18n::trf("{} Unterpunkte", &[&n.children.len()]));
            }
            if !n.note.is_empty() {
                parts.push(crate::i18n::tr("Notiz").to_string());
            }
            if n.formula.is_some() {
                parts.push(crate::i18n::tr("Formel").to_string());
            }
            if n.table.is_some() {
                parts.push(crate::i18n::tr("Tabelle").to_string());
            }
            if n.image.is_some() {
                parts.push(crate::i18n::tr("Bild").to_string());
            }
            p.text(pos2(r.left() + 10.0, y + 7.0), Align2::LEFT_CENTER, parts.join(" · "), FontId::proportional(11.5), k.dim);
            y += 18.0;
        }
        if let (Some(pr), false) = (progress, sticky) {
            let bar = Rect::from_min_size(pos2(r.left() + 10.0, y + 2.0), vec2(inner, 4.0));
            p.rect_filled(bar, 2.0, k.hover);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(inner * (pr / 100.0).clamp(0.0, 1.0), 4.0)), 2.0, if pr >= 100.0 { Color32::from_rgb(60, 170, 90) } else { k.accent });
        }
        let _ = t;
        if editing {
            self.card_editor(ui, Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 6.0), vec2(w - 12.0, r.height() - 12.0)), act);
        } else {
            if resp.drag_started() && self.board.edit.is_none() {
                self.board.drag = Some(id);
            }
            if resp.double_clicked() {
                self.board.edit = Some((id, n.text.clone(), true));
            } else if resp.clicked() {
                *select = Some(id);
            }
            resp.context_menu(|ui| {
                crate::app::syslook::menu_style(ui);
                if ui.button(crate::i18n::tr("Bearbeiten")).clicked() {
                    self.board.edit = Some((id, n.text.clone(), true));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Auf der Map zeigen")).clicked() {
                    *select = Some(id);
                    self.view = View::Map;
                    self.center_on = Some(id);
                    ui.close();
                }
                ui.separator();
                if ui.button(crate::i18n::tr("Löschen")).clicked() {
                    act.push(("node.delete", json!({"id": id})));
                    ui.close();
                }
            });
        }
        r
    }

    /// Textfeld über einer Karte oder einem Spaltenkopf.
    pub(super) fn card_editor(&mut self, ui: &mut Ui, r: Rect, act: &mut Vec<(&'static str, serde_json::Value)>) {
        let Some((id, text, focus)) = &mut self.board.edit else { return };
        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let out = ui.put(r, egui::TextEdit::multiline(text).desired_width(r.width()).font(FontId::proportional(14.0)));
        if *focus {
            out.request_focus();
            *focus = false;
        }
        if esc {
            self.board.edit = None;
        } else if enter || out.lost_focus() {
            let t = text.trim().to_string();
            let id = *id;
            if !t.is_empty() && t != self.s.map.nodes[id].text {
                act.push(("node.edit", json!({"id": id, "newText": t})));
            }
            self.board.edit = None;
        }
    }
}

pub(super) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Karte passt zum Filter: Text, Notiz, Tags oder Attribute enthalten den Suchtext (klein geschrieben).
pub(super) fn card_matches(n: &crate::model::Node, filter: &str) -> bool {
    n.text.to_lowercase().contains(filter)
        || n.note.to_lowercase().contains(filter)
        || n.attributes.iter().any(|(k, v)| k.to_lowercase().contains(filter) || v.to_lowercase().contains(filter))
}
