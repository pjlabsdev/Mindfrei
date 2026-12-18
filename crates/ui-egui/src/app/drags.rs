//! Ziehen von Pfeilteilen und Biegepunkten, Schriftkopf-Editor.

use super::*;

impl Mindfrei {
    /// Griff einer ausgewählten Beziehung ziehen: Beschriftung entlang der Linie, Mittelstück
    /// einer gewinkelten Linie seitlich, Anfang oder Ende auf einen anderen Punkt (umhängen).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn part_drag(&mut self, resp: &egui::Response, i: usize, press: Option<draw::ArrowPart>, pos: Pos2, pts: Option<&[Pos2]>, z: f32, hit: &dyn Fn(Pos2) -> Option<NodeId>) {
        let primary = resp.ctx.input(|inp| inp.pointer.button_down(egui::PointerButton::Primary) || inp.pointer.button_released(egui::PointerButton::Primary));
        if resp.drag_started() && primary && self.link_from.is_none() {
            if let (Some(part), Some(look)) = (press, self.s.map.arrows.get(i).map(|a| a.look.clone())) {
                self.commit_edit();
                self.drag_part = Some((i, part, look, pos));
            }
        }
        let Some((i, part, old, start)) = self.drag_part.clone() else { return };
        if i >= self.s.map.arrows.len() {
            self.drag_part = None;
            return;
        }
        if resp.dragged() {
            let mut lk = mindfrei_core::look::ArrowLook::decode(old.as_deref().unwrap_or(""));
            match part {
                draw::ArrowPart::Label => {
                    if let Some(p) = pts {
                        lk.label_at = draw::polyline_fraction(p, pos).clamp(0.02, 0.98);
                    }
                }
                draw::ArrowPart::Mid => lk.mid += (pos.x - start.x) / z.max(0.01),
                draw::ArrowPart::From | draw::ArrowPart::To => {}
            }
            if matches!(part, draw::ArrowPart::Label | draw::ArrowPart::Mid) {
                self.s.map.arrows[i].look = Some(lk.encode());
            }
            self.drag_part_pos = Some(pos);
        }
        if resp.drag_stopped() || !resp.ctx.input(|inp| inp.pointer.any_down()) {
            self.drag_part = None;
            self.drag_part_pos = None;
            let now = std::mem::replace(&mut self.s.map.arrows[i].look, old.clone());
            match part {
                draw::ArrowPart::Label | draw::ArrowPart::Mid => {
                    if now != old {
                        let lk = mindfrei_core::look::ArrowLook::decode(now.as_deref().unwrap_or(""));
                        self.exec("arrow.style", json!({"index": i, "labelAt": lk.label_at, "mid": lk.mid}));
                    }
                }
                draw::ArrowPart::From | draw::ArrowPart::To => {
                    let key = if part == draw::ArrowPart::From { "from" } else { "to" };
                    let a = &self.s.map.arrows[i];
                    match hit(pos) {
                        Some(id) if id != a.from && id != a.to => {
                            self.exec("arrow.set", json!({"index": i, key: id}));
                            self.status = crate::i18n::tr("Beziehung umgehängt").into();
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Ziehpunkt einer Linie ziehen: Form live zeigen, beim Loslassen als ein Schritt
    /// über `node.bend` bzw. `arrow.set` speichern.
    pub(super) fn bend_drag(&mut self, resp: &egui::Response, layout: &Layout, over: Option<(draw::BendTarget, usize)>, world: (f32, f32)) {
        let primary = resp.ctx.input(|i| i.pointer.button_down(egui::PointerButton::Primary) || i.pointer.button_released(egui::PointerButton::Primary));
        if resp.drag_started() && primary && self.link_from.is_none() {
            if let Some((tg, k)) = over {
                let start = match tg {
                    draw::BendTarget::Node(id) => self.s.map.nodes.get(id).map(|n| n.bend),
                    draw::BendTarget::Arrow(i) => self.s.map.arrows.get(i).map(|a| a.bend),
                };
                if let Some(start) = start {
                    self.commit_edit();
                    self.drag_bend = Some((tg, k, start));
                }
            }
        }
        let Some((tg, k, start)) = self.drag_bend else { return };
        if resp.dragged() {
            // aktuelle Form (auch die automatische) als Ausgang nehmen und einen Ziehpunkt versetzen
            match tg {
                draw::BendTarget::Node(id) => {
                    if let Some(c) = layout.curve(id) {
                        let mut b = route::bend_of(&c);
                        let end = if k == 0 { c[0] } else { c[3] };
                        b[k] = (world.0 - end.0, world.1 - end.1);
                        self.s.map.nodes[id].bend = Some(b);
                    }
                }
                draw::BendTarget::Arrow(i) => {
                    if let Some(c) = route::arrow_curve(layout, &self.s.map, i) {
                        if let Some(mut b) = route::arrow_bend_of(layout, &self.s.map, i, &c) {
                            let a = &self.s.map.arrows[i];
                            let anchor = layout.get(if k == 0 { a.from } else { a.to }).map(|p| p.rect.center());
                            if let Some(m) = anchor {
                                b[k] = (world.0 - m.0, world.1 - m.1);
                                self.s.map.arrows[i].bend = Some(b);
                            }
                        }
                    }
                }
            }
        }
        if resp.drag_stopped() || !resp.ctx.input(|i| i.pointer.any_down()) {
            self.drag_bend = None;
            let now = match tg {
                draw::BendTarget::Node(id) => self.s.map.nodes.get_mut(id).map(|n| std::mem::replace(&mut n.bend, start)),
                draw::BendTarget::Arrow(i) => self.s.map.arrows.get_mut(i).map(|a| std::mem::replace(&mut a.bend, start)),
            };
            if let Some(now) = now.filter(|&n| n != start) {
                let v = now.map(|b| json!([[b[0].0, b[0].1], [b[1].0, b[1].1]])).unwrap_or(serde_json::Value::Null);
                match tg {
                    draw::BendTarget::Node(id) => self.exec("node.bend", json!({"id": id, "bend": v})),
                    draw::BendTarget::Arrow(i) => self.exec("arrow.set", json!({"index": i, "bend": v})),
                };
                self.status = "Linie gebogen – Doppelklick auf einen Ziehpunkt führt sie wieder automatisch".into();
            }
        }
    }

    /// Feld des Schriftkopfs direkt auf dem Blatt bearbeiten: kleines Fenster über dem Feld,
    /// Enter übernimmt, Tab springt zum nächsten Feld, Esc bricht ab.
    pub(super) fn tb_editor(&mut self, ctx: &egui::Context) {
        let Some(field) = self.tb_edit.as_ref().map(|e| e.field) else { return };
        let Some(cell) = self.tb_cells.iter().find(|c| c.1 == field).map(|c| c.0) else {
            // Feld nicht mehr sichtbar (Blatt aus, Feld gelöscht): übernehmen
            self.commit_tb_edit();
            return;
        };
        let k = ribbon::Tok::of(&self.view_theme());
        let w = cell.width().max(300.0);
        let (mut done, mut cancel, mut next) = (false, false, None);
        let area = egui::Area::new(egui::Id::unique("pj_tb_editor")).order(egui::Order::Foreground).fixed_pos(cell.left_top() - vec2(4.0, 4.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).stroke(Stroke::new(1.5, k.accent)).inner_margin(6.0).show(ui, |ui| {
                ui.set_width(w);
                let Some(e) = self.tb_edit.as_mut() else { return };
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
                let l = ui.add(egui::TextEdit::singleline(&mut e.label).font(FontId::new(11.0, draw::family(false))).text_color(k.dim).hint_text(crate::i18n::tr("Bezeichnung")).desired_width(w));
                let mut out = egui::TextEdit::singleline(&mut e.value).font(FontId::new(if field == 0 { 17.0 } else { 14.0 }, draw::family(false))).hint_text(crate::i18n::tr("Inhalt, z. B. {datum}")).desired_width(w).show(ui);
                if e.focus {
                    // ganzen Inhalt markieren: Tippen ersetzt ihn, wie beim Springen mit Tab üblich
                    out.response.request_focus();
                    let n = e.value.chars().count();
                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                    out.state.store(ui.ctx(), out.response.id);
                    e.focus = false;
                }
                let v = out.response;
                ui.label(egui::RichText::new(crate::i18n::tr("Enter übernimmt · Tab nächstes Feld · Esc bricht ab")).size(10.5).color(k.dim));
                let (enter, tab, shift, esc) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Tab), i.modifiers.shift, i.key_pressed(Key::Escape)));
                if (l.lost_focus() || v.lost_focus()) && enter {
                    done = true;
                }
                if tab && !shift && v.lost_focus() {
                    next = Some(false);
                } else if tab && shift && l.lost_focus() {
                    next = Some(true);
                }
                if esc {
                    cancel = true;
                }
            });
        });
        // Klick außerhalb übernimmt
        let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
        if cancel {
            self.tb_edit = None;
        } else if let Some(back) = next {
            self.commit_tb_edit();
            let n = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default().title_block.fields.len();
            if n > 0 {
                self.start_tb_edit(if back { (field + n - 1) % n } else { (field + 1) % n });
            }
        } else if done || outside {
            self.commit_tb_edit();
        }
    }
}
