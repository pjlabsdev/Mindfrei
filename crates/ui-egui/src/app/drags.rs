//! Ziehen von Pfeilteilen, Schriftkopf-Editor.

use super::*;

/// Genau waagrecht oder senkrecht: der längere Teil des Wegs.
pub(super) fn straight(way: Vec2) -> Vec2 {
    if way.x.abs() >= way.y.abs() { vec2(way.x, 0.0) } else { vec2(0.0, way.y) }
}

impl Mindfrei {
    /// Fläche verschieben. Was gerade gezogen wird, bleibt dabei am Zeiger, der Auswahlrahmen beginnt
    /// weiter an derselben Stelle der Map.
    pub(super) fn pan_dragging(&mut self, by: Vec2) {
        self.pan += by;
        if let Some(d) = self.drag_map.as_mut() {
            *d -= by / self.zoom;
        } else if self.drag_node.is_some() && self.drag_moving {
            self.drag_snap_rest -= by / self.zoom;
        }
        if let Some(start) = self.marquee.as_mut() {
            *start += by;
        }
    }

    /// Wie in Word: Beim Ziehen eines Punkts oder des Auswahlrahmens über den Rand läuft die Fläche mit,
    /// je weiter hinaus, desto schneller.
    pub(super) fn scroll_at_edge(&mut self, ctx: &egui::Context, area: Rect) {
        const EDGE: f32 = 12.0;
        if self.drag_node.is_none() && self.marquee.is_none() {
            return;
        }
        let Some(at) = ctx.input(|i| i.pointer.latest_pos().filter(|_| i.pointer.primary_down())) else { return };
        let inner = area.shrink(EDGE);
        // im winzigen Fenster bleibt innen nichts übrig
        if !inner.is_positive() {
            return;
        }
        let out = at - inner.clamp(at);
        if out == Vec2::ZERO {
            return;
        }
        let speed = (out * 8.0).clamp(Vec2::splat(-900.0), Vec2::splat(900.0));
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        self.pan_dragging(-speed * dt);
        ctx.request_repaint();
    }

    /// Wird auf der Map gerade etwas gezogen (Punkt, Linie, Auswahlrahmen)?
    pub(super) fn dragging(&self) -> bool {
        self.drag_node.is_some() || self.drag_map.is_some() || self.drag_bend.is_some() || self.drag_part.is_some() || self.marquee.is_some() || self.mini_drag.is_some() || self.outline_drag.is_some() || self.page_drag.is_some()
    }

    /// Ziehen mit Esc abgebrochen, wie in Office: Alles liegt wieder, wo es war, ohne Schritt im Verlauf.
    pub(super) fn abort_drag(&mut self) {
        if self.drag_node.take().is_some() {
            self.group_back();
        }
        self.drag_group.clear();
        (self.drag_map, self.drag_pos, self.drag_moving, self.drag_snap_rest) = (None, None, false, Vec2::ZERO);
        self.marquee = None;
        self.outline_drag = None;
        self.page_drag = None;
        if let Some(d) = self.drag_bend.take() {
            self.bend_back(d);
        }
        if let Some((i, _, look, _)) = self.drag_part.take() {
            if let Some(a) = self.s.map.arrows.get_mut(i) {
                a.look = look;
            }
        }
        self.drag_part_pos = None;
    }

    /// Dasselbe für Regler und Zahlenfelder, die beim Ziehen gleich wirken: Esc holt den Wert von vorher zurück.
    pub(super) fn pull_back(&mut self, ctx: &egui::Context) {
        // verschwindet die kleine Formatleiste beim Ziehen, weil man tippt, sieht sie das Loslassen nie
        if self.mini_drag.is_some() && !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            self.mini_drag = None;
        }
        if ctx.dragged_id().is_some() {
            self.pull_from.get_or_insert((self.s.revision().0, self.s.dirty));
            return;
        }
        let Some((steps, dirty)) = self.pull_from.take() else { return };
        if self.dragging() || !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return;
        }
        let pulled = self.drop_pulled();
        let made = self.s.revision().0.saturating_sub(steps);
        if made > 0 || pulled {
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        }
        if made > 0 && self.s.execute("edit.undo", serde_json::json!({ "steps": made })).is_ok() {
            self.s.redo.clear();
            self.s.dirty = dirty;
            self.panel_snapshot = false;
            self.img_live = None;
        }
    }

    /// Griff einer ausgewählten Beziehung ziehen: Beschriftung entlang der Linie, Mittelstück
    /// einer gewinkelten Linie seitlich, Anfang oder Ende auf einen anderen Punkt (umhängen).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn part_drag(&mut self, resp: &egui::Response, i: usize, press: Option<draw::ArrowPart>, pos: Pos2, pts: Option<&[Pos2]>, z: f32, hit: &dyn Fn(Pos2) -> Option<NodeId>) {
        let primary = resp.ctx.input(|inp| inp.pointer.button_down(egui::PointerButton::Primary) || inp.pointer.button_released(egui::PointerButton::Primary));
        if resp.drag_started() && primary && self.link_from.is_none() {
            if let (Some(part), Some(look)) = (press, self.s.map.arrows.get(i).map(|a| a.look.clone())) {
                self.commit_edit();
                let path = self.last_layout.as_ref().and_then(|l| mindfrei_core::route::arrow_path(l, i));
                let corners: Vec<Pos2> = path.map(|p| p.first().map(|c| c[0]).into_iter().chain(p.iter().map(|c| c[3])).map(|(x, y)| egui::pos2(x, y)).collect()).unwrap_or_default();
                self.drag_mid = draw::elbow_offset(&corners).unwrap_or(0.0);
                // Wegpunkte folgen vom ersten Bildpunkt an, nicht erst ab der Schwelle zum Ziehen
                let from = resp.ctx.input(|inp| inp.pointer.press_origin()).filter(|_| matches!(part, draw::ArrowPart::Via(_))).unwrap_or(pos);
                self.drag_part = Some((i, part, look, from));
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
                // ausgehend von der Lage, die das Mittelstück beim Anfassen hatte
                draw::ArrowPart::Mid => lk.mid = self.drag_mid + (pos.x - start.x) / z.max(0.01),
                draw::ArrowPart::Via(k) => {
                    let by = (pos - start) / z.max(0.01);
                    let moved = lk.via.points().iter().enumerate().map(|(n, p)| if n == usize::from(k) { (p.0 + by.x, p.1 + by.y) } else { *p });
                    lk.via = mindfrei_core::look::Via::new(moved);
                }
                draw::ArrowPart::From | draw::ArrowPart::To => {}
            }
            if matches!(part, draw::ArrowPart::Label | draw::ArrowPart::Mid | draw::ArrowPart::Via(_)) {
                self.s.map.arrows[i].look = Some(lk.encode());
            }
            self.drag_part_pos = Some(pos);
        }
        if resp.drag_stopped() || !resp.ctx.input(|inp| inp.pointer.any_down()) {
            self.drag_part = None;
            self.drag_part_pos = None;
            let now = std::mem::replace(&mut self.s.map.arrows[i].look, old.clone());
            match part {
                draw::ArrowPart::Via(_) => {
                    if now != old {
                        let lk = mindfrei_core::look::ArrowLook::decode(now.as_deref().unwrap_or(""));
                        let via: Vec<[f32; 2]> = lk.via.points().iter().map(|p| [p.0, p.1]).collect();
                        self.exec("arrow.style", json!({"index": i, "via": via}));
                    }
                }
                draw::ArrowPart::Label | draw::ArrowPart::Mid => {
                    if now != old {
                        let lk = mindfrei_core::look::ArrowLook::decode(now.as_deref().unwrap_or(""));
                        self.exec("arrow.style", json!({"index": i, "labelAt": lk.label_at, "mid": lk.mid}));
                    }
                }
                draw::ArrowPart::From | draw::ArrowPart::To => {
                    let key = if part == draw::ArrowPart::From { "from" } else { "to" };
                    let a = &self.s.map.arrows[i];
                    let shown = self.last_layout.as_ref().and_then(|l| mindfrei_core::route::arrow_ends(l, &self.s.map, a));
                    match hit(pos) {
                        // auf dem Oberthema losgelassen, an dem die Linie schon hängt: nichts umhängen
                        Some(id) if id != a.from && id != a.to && shown.is_none_or(|(f, t)| id != f && id != t) => {
                            self.exec("arrow.set", json!({"index": i, key: id}));
                            self.status = crate::i18n::tr("Beziehung umgehängt").into();
                        }
                        _ => {}
                    }
                }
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
                    let from = if e.typed { n } else { 0 };
                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(n))));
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
