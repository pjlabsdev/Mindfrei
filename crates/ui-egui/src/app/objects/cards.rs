//! Karten der Brainstorming- und Kanban-Ansicht.

use super::*;

impl Mindfrei {
    /// Eine Karte zeichnen; gibt ihr Rechteck zurück.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn card(&mut self, ui: &mut Ui, k: &Tok, t: &Theme, id: NodeId, col: Color32, w: f32, sticky: bool, act: &mut Vec<(&'static str, serde_json::Value)>, select: &mut Option<NodeId>) -> Rect {
        let n = self.result_map().as_deref().unwrap_or(&self.s.map).nodes[id].clone();
        let inner = w - 20.0;
        let editing = self.board.edit.as_ref().is_some_and(|e| e.0 == id);
        let g = ui.painter().layout(if n.text.is_empty() { " ".into() } else { n.text.clone() }, FontId::proportional(14.0), k.text, inner);
        let progress = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f32>().ok());
        let owner = n.attr(crate::model::TASK_OWNER).map(str::to_string).filter(|s| !s.is_empty());
        let end = n.attr(crate::model::TASK_END).map(str::to_string).filter(|s| !s.is_empty());
        let tags = n.tags();
        let icons = draw::icons_of(&self.s.map, id);
        let mut h = g.size().y + 18.0;
        let meta = !sticky && (owner.is_some() || end.is_some() || !n.children.is_empty() || !carried(&n).is_empty());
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
        // Kennung am Punkt statt an der Reihenfolge: beim Ziehen rücken die Karten nach
        let (_, r) = ui.allocate_space(vec2(w, h));
        let resp = ui.interact(r, egui::Id::unique(("pj_card", id)), Sense::click_and_drag()).means(|| crate::i18n::trf("Punkt {}", &[&id]));
        let home = r;
        let mut painter = ui.painter().clone();
        let p = &mut painter;
        let sel = (self.s.sel == id || self.multi.contains(&id)) && self.paper.is_none();
        let dragging = self.board.drag.is_some_and(|d| d.id == id);
        // abgelegt, sortiert, nachgerückt: die Karte gleitet an ihren Platz
        let at = (r.min - self.board.origin).to_pos2();
        let r = if dragging {
            self.board.slots.carry(id, at);
            r
        } else {
            let seen = self.board.slots.place(ui.ctx(), id, at);
            p.multiply_opacity(seen.alpha);
            r.translate(seen.shift)
        };
        let p = &*p;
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
        if dragging {
            // angehoben: weiter Schatten unter der mitgeführten Karte
            p.add(egui::epaint::Shadow { offset: [0, 5], blur: 16, spread: 0, color: Color32::from_black_alpha(if k.dark { 140 } else { 60 }) }.as_shape(r, 8.0));
        } else {
            p.rect_filled(r.translate(vec2(0.0, 1.5)), 8.0, Color32::from_black_alpha(if k.dark { 60 } else { 18 }));
        }
        p.rect_filled(r, 8.0, fill);
        let strong = sel && !dragging;
        p.rect_stroke(r, 8.0, Stroke::new(if strong { 2.0 } else { 1.0 }, if strong { k.accent } else { k.border }), egui::StrokeKind::Inside);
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
            for (i, tag) in tags.iter().enumerate() {
                let tg = p.layout_no_wrap(tag.clone(), FontId::proportional(11.5), k.text);
                let tr = Rect::from_min_size(pos2(x, y), tg.size() + vec2(10.0, 4.0));
                // Platz für „+3“ hinter dem letzten, der noch passt
                let more = if i + 1 < tags.len() { 26.0 } else { 0.0 };
                if tr.right() + more > r.right() - 8.0 {
                    one_line(p, if i == 0 { tags.join(", ") } else { format!("+{}", tags.len() - i) }, FontId::proportional(11.5), k.dim, pos2(x, y + 9.0), r.right() - 8.0 - x);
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
                parts.push(crate::i18n::trf("bis {}", &[&draw::short_date(e)]));
            }
            match n.children.len() {
                0 => {}
                1 => parts.push(crate::i18n::tr("1 Unterpunkt").to_string()),
                m => parts.push(crate::i18n::trf("{} Unterpunkte", &[&m])),
            }
            parts.extend(carried(&n));
            one_line(p, parts.join(" · "), FontId::proportional(11.5), k.dim, pos2(r.left() + 10.0, y + 7.0), inner);
            y += 18.0;
        }
        if let (Some(pr), false) = (progress, sticky) {
            let bar = Rect::from_min_size(pos2(r.left() + 10.0, y + 2.0), vec2(inner, 4.0));
            p.rect_filled(bar, 2.0, k.hover);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(inner * (pr / 100.0).clamp(0.0, 1.0), 4.0)), 2.0, if pr >= 100.0 { Color32::from_rgb(60, 170, 90) } else { k.accent });
        }
        let _ = t;
        if let Some(pv) = &mut self.paper {
            pv.spots.push((id, r));
        }
        if self.center_on == Some(id) && self.paper.is_none() {
            ui.scroll_to_rect(home.expand(12.0), None);
            self.center_on = None;
        }
        self.hold_card(ui, id, home);
        if editing {
            self.card_editor(ui, Rect::from_min_size(pos2(r.left() + 6.0, r.top() + 6.0), vec2(w - 12.0, r.height() - 12.0)), act);
        } else {
            if resp.drag_started_by(egui::PointerButton::Primary) && self.board.edit.is_none() {
                if let Some(at) = ui.input(|i| i.pointer.press_origin()) {
                    self.board.carried = self.carried_with(id);
                    self.board.drag = Some(CardDrag { id, grab: at - home.min, since: ui.input(|i| i.time), height: home.height(), to: self.card_home(id) });
                    // eine von mehreren markierten Karten nimmt die übrigen mit
                    if self.board.carried.len() < 2 {
                        *select = Some(id);
                    }
                }
            }
            if resp.double_clicked() {
                self.board.edit = Some((id, n.text.clone(), true));
            } else if resp.clicked() {
                *select = Some(id);
            }
            if resp.secondary_clicked() {
                self.select_for_menu(id);
            }
            self.menu_of_topic(&resp, id, |app, ui| {
                use crate::app::syslook::icon_item;
                app.context_run(ui, icons::Icon::Cut, "Ausschneiden", "edit.cut");
                app.context_run(ui, icons::Icon::Copy, "Kopieren", "edit.copy");
                app.context_run(ui, icons::Icon::Paste, "Einfügen", "edit.paste");
                ui.separator();
                if icon_item(ui, icons::Icon::Edit, "Bearbeiten", true).clicked() {
                    app.board.edit = Some((id, n.text.clone(), true));
                    ui.close();
                }
                if icon_item(ui, icons::Icon::LayoutMind, "Auf der Map zeigen", true).clicked() {
                    app.show_on_map(id);
                    ui.close();
                }
                ui.separator();
                app.delete_entry(ui);
            });
            // Dateien landen auf der Karte, wo man sie sieht, auch solange sie noch gleitet
            if let Some(spot) = self.dropped.spots.last_mut() {
                spot.1 = spot.1.translate(r.min - home.min);
            }
        }
        home
    }

    /// Karte passt zum Filter der Kanban-Ansicht (ohne Filter jede).
    fn card_shown(&self, id: NodeId) -> bool {
        let filter = self.board.filter.trim().to_lowercase();
        self.view == View::Brainstorm || filter.is_empty() || card_matches(&self.s.map.nodes[id], &filter)
    }

    /// Platz, an dem die Karte gerade liegt.
    pub(super) fn card_home(&self, id: NodeId) -> Option<CardSlot> {
        let col = self.s.map.nodes[id].parent?;
        let next = self.s.map.nodes[col].children.iter().copied().skip_while(|&c| c != id).skip(1).find(|&c| self.card_shown(c) && !self.board.carried.contains(&c));
        Some((col, next))
    }

    /// Schlichte Fläche an der Zielstelle; sie öffnet und schließt sich weich, die Nachbarn gleiten
    /// auseinander. Gibt den Platz zurück, den sie gerade einnimmt.
    pub(super) fn card_gap(ui: &mut Ui, k: &Tok, drag: CardDrag, slot: CardSlot, open: bool, w: f32) -> f32 {
        let space = ui.spacing().item_spacing.y;
        let full = if open { drag.height + space } else { 0.0 };
        let h = crate::app::motion::value(ui.ctx(), egui::Id::unique(("pj_card_gap", drag.since.to_bits(), slot)), full, 0.12);
        if h < 0.5 {
            return 0.0;
        }
        let at = ui.cursor().min;
        ui.add_space(h);
        if h > space {
            let tone = if k.dark { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(14) };
            ui.painter().rect_filled(Rect::from_min_size(at, vec2(w, h - space)), 8.0, tone);
        }
        h
    }

    /// Mitgeführte Karte unter dem Zeiger, über allem anderen.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn card_lifted(&mut self, ui: &mut Ui, k: &Tok, t: &Theme, drag: CardDrag, at: Pos2, w: f32, sticky: bool) {
        let Some(col) = self.s.map.nodes[drag.id].parent else { return };
        let col = draw::branch_color(&self.s.map, t, col);
        let rect = Rect::from_min_size(at - drag.grab, vec2(w, drag.height));
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("board_drag"));
        let mut top = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(rect));
        top.set_clip_rect(ui.ctx().content_rect());
        let r = self.card(&mut top, k, t, drag.id, col, w, sticky, &mut Vec::new(), &mut None);
        let n = self.board.carried.len();
        if n > 1 {
            // Zahl der Karten, die mitkommen; auch sie gleiten von hier an ihren Platz
            let home = (r.min - self.board.origin).to_pos2();
            for &id in self.board.carried.iter().filter(|&&c| c != drag.id) {
                self.board.slots.carry(id, home);
            }
            let c = r.right_top() + vec2(-4.0, 4.0);
            top.painter().circle_filled(c, 11.0, k.accent);
            top.painter().text(c, Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.0), Color32::WHITE);
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    /// Karten, die mit `id` gezogen werden: alle markierten, die zu sehen sind, oder nur sie.
    fn carried_with(&self, id: NodeId) -> Vec<NodeId> {
        let marked = self.targets();
        if marked.len() < 2 || !marked.contains(&id) {
            return vec![id];
        }
        self.columns().into_iter().flat_map(|c| self.cards_shown(c)).filter(|c| marked.contains(c)).collect()
    }

    /// Gezogene Karten ablegen: nur wenn sie wirklich an einen anderen Platz kommen. Ein Schritt je
    /// Karte, zusammen ein Schritt im Verlauf.
    pub(super) fn card_drop(&mut self, drag: CardDrag) -> Vec<serde_json::Value> {
        let carried = std::mem::take(&mut self.board.carried);
        let Some((col, before)) = drag.to else { return Vec::new() };
        let old = &self.s.map.nodes[col].children;
        let mut now = old.clone();
        let mut last: Option<NodeId> = None;
        let mut steps = Vec::new();
        for &id in &carried {
            // Platz in der Zielspalte: ohne die Karte selbst zählen
            now.retain(|&c| c != id);
            let at = |x: NodeId| now.iter().position(|&c| c == x);
            let index = match last {
                Some(l) => at(l).map(|i| i + 1),
                None => before.and_then(at),
            }
            .unwrap_or(now.len());
            now.insert(index, id);
            last = Some(id);
            steps.push(json!({"id": id, "column": col, "index": index}));
        }
        if now == *old { Vec::new() } else { steps }
    }

    /// Rechtsklick auf den Kopf einer Spalte.
    pub(super) fn column_menu(&mut self, ui: &mut Ui, col: NodeId, brainstorm: bool, act: &mut Vec<(&'static str, serde_json::Value)>) {
        use crate::app::{icons::Icon, syslook::icon_item};
        // wie an einer Karte zuerst die Zwischenablage
        self.context_run(ui, Icon::Cut, "Ausschneiden", "edit.cut");
        self.context_run(ui, Icon::Copy, "Kopieren", "edit.copy");
        self.context_run(ui, Icon::Paste, "Einfügen", "edit.paste");
        ui.separator();
        if icon_item(ui, Icon::Edit, "Umbenennen", true).clicked() {
            self.board.edit = Some((col, self.s.map.nodes[col].text.clone(), true));
            ui.close();
        }
        if icon_item(ui, Icon::Plus, if brainstorm { "Neue Idee" } else { "Neue Karte" }, true).clicked() {
            act.push(("@new-card", json!({"id": col})));
            ui.close();
        }
        for (icon, label, id) in [(Icon::Outdent, "Nach links", "node.up"), (Icon::Indent, "Nach rechts", "node.down")] {
            let at = self.s.map.nodes[self.s.map.root].children.iter().position(|&c| c == col).unwrap_or(0);
            let last = self.s.map.nodes[self.s.map.root].children.len().saturating_sub(1);
            let open = if id == "node.up" { gate(at > 0, "Die Spalte steht schon ganz links") } else { gate(at < last, "Die Spalte steht schon ganz rechts") };
            if icon_item(ui, icon, label, open).clicked() {
                act.push((id, json!({"id": col})));
                ui.close();
            }
        }
        if icon_item(ui, Icon::LayoutMind, "Auf der Map zeigen", true).clicked() {
            self.show_on_map(col);
            ui.close();
        }
        ui.separator();
        self.delete_entry(ui);
    }

    /// Textfeld über einer Karte oder einem Spaltenkopf.
    pub(super) fn card_editor(&mut self, ui: &mut Ui, r: Rect, act: &mut Vec<(&'static str, serde_json::Value)>) {
        let Some((id, text, focus)) = &mut self.board.edit else { return };
        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let out = ui.put(r, egui::TextEdit::multiline(text).id(card_field()).desired_rows(1).min_size(r.size()).desired_width(r.width()).font(FontId::proportional(14.0)));
        if std::mem::take(focus) {
            out.request_focus();
            // die Karte ist jetzt so hoch wie das Feld: noch einmal ganz ins Bild rollen
            self.center_on = Some(*id);
        }
        if esc || enter || out.lost_focus() {
            // erst nach dem Zeichnen: die Tafel zählt in diesem Bild noch die Karten von vorher
            act.push((if esc { "@cancel" } else { "@keep" }, Json::Null));
        }
    }
}

/// Einzeiliger Text ab `at` (linke Mitte), bei wenig Platz mit … gekürzt.
pub(super) fn one_line(p: &egui::Painter, text: String, font: FontId, color: Color32, at: Pos2, width: f32) {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let g = p.layout_job(job);
    p.galley(at - vec2(0.0, g.size().y / 2.0), g, color);
}

/// Zeiger nahe am Rand der Tafel: beim Ziehen langsam mitrollen.
pub(in crate::app) fn scroll_at_edge(ui: &Ui, area: Rect, p: Pos2) {
    let step = |v: f32, lo: f32, hi: f32| ((lo + 32.0 - v).max(0.0) - (v - hi + 32.0).max(0.0)).clamp(-32.0, 32.0) * 0.3;
    let d = vec2(step(p.x, area.left(), area.right()), step(p.y, area.top(), area.bottom()));
    if d != egui::Vec2::ZERO {
        ui.scroll_with_delta_animation(d, egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

pub(super) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Was ein Punkt außer seinem Text trägt, für Ansichten, die es nur beim Namen nennen.
pub(in crate::app) fn carried(n: &crate::model::Node) -> Vec<String> {
    [(!n.note.is_empty(), "Notiz"), (n.formula.is_some(), "Formel"), (n.table.is_some(), "Tabelle"), (n.image.is_some(), "Bild"), (n.callout.is_some(), "Callout"), (n.summary.is_some(), "Zusammenfassung")]
        .into_iter()
        .filter(|c| c.0)
        .map(|c| crate::i18n::tr(c.1).to_string())
        .collect()
}

/// Karte passt zum Filter: Text, Tabelle, Callout, Notiz, Tags oder Attribute enthalten den Suchtext.
pub(in crate::app) fn card_matches(n: &crate::model::Node, filter: &str) -> bool {
    use mindfrei_core::matching::contains;
    n.texts().any(|t| contains(t, filter)) || n.attributes.iter().any(|(k, v)| contains(k, filter) || contains(v, filter))
}
