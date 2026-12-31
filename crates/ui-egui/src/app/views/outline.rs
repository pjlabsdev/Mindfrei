//! Gliederungsansicht.

use super::*;
use egui::emath::GuiRounding as _;

impl Mindfrei {
    // ---------- Gliederung ----------

    /// Thema für Ansichten, die auf der Fläche der Bedienoberfläche liegen (Gliederung, Gantt):
    /// Schrift, Links und Astfarben passend zur hellen oder dunklen Oberfläche, nicht zum Papier.
    pub(super) fn ui_theme(&self) -> (Theme, Tok) {
        let mut t = self.theme().clone();
        let k = Tok::of(&t);
        t.background = k.card;
        readable_on(&mut t, k.card);
        t.text = k.text;
        t.muted = k.dim;
        t.root_fill = legible(t.root_fill, k.card);
        for b in &mut t.branches {
            *b = legible(*b, k.card);
        }
        (t, k)
    }

    pub(in crate::app) fn outline_view(&mut self, ui: &mut Ui) {
        let (t, k) = self.ui_theme();
        let rows = self.visible_order();
        let (derived, markup) = (self.seen_map(), self.review.markup);
        let mut finish: Option<bool> = None;
        let mut then_child = false;
        let narrow = self.outline_narrow;
        let mut toggle = false;
        self.check_rows();
        let mut shown: Vec<outline_drag::Row> = Vec::new();
        // schmal: Blatt Papier in der Mitte auf grauem Grund; breit: über die ganze Fläche
        egui::Frame::NONE.fill(if narrow { k.window } else { k.card }).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let full = ui.max_rect();
            let seg = Rect::from_min_size(pos2(full.right() - 170.0, full.top() + 8.0), vec2(150.0, 24.0));
            egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
                self.take_page_scroll(ui);
                let avail = ui.available_width();
                let w = if narrow { avail.min(780.0) } else { avail };
                let paper = ui.painter().add(egui::Shape::Noop);
                let top = ui.cursor().top();
                ui.horizontal_top(|ui| {
                ui.add_space((avail - w) / 2.0);
                ui.vertical(|ui| {
                ui.set_width(w);
                ui.add_space(if narrow || self.paper.is_none() { 40.0 } else { 18.0 });
                let origin = ui.cursor().min;
                self.outline_slots.begin(ui.ctx(), (narrow, w as i32, self.document), if self.paper.is_some() { usize::MAX } else { rows.len() }, false);
                // außerhalb des Fensters reicht der Platz; Papier und Vorleseprogramme brauchen jede Zeile
                let every_row = self.paper.is_some() || spoken::listening(ui.ctx());
                let (wide, gap) = (ui.available_width(), ui.spacing().item_spacing.y);
                let mut skipped = 0.0;
                // wie auf der Arbeitsfläche tritt zurück, was nicht zum Filter passt
                let dim = self.faded();
                for &id in &rows {
                    let d = self.depth_rel(id);
                    let map = derived.as_deref().unwrap_or(&self.s.map);
                    let n = &map.nodes[id];
                    let detail = n.has_task() || !n.tags().is_empty();
                    let selected = self.s.sel == id || self.multi.contains(&id);
                    let fs = match d {
                        0 => 20.0,
                        1 => 16.0,
                        _ => 14.0,
                    };
                    // langer Text bricht um wie in Word; die weiteren Zeilen machen die Zeile höher
                    let bold = draw::is_bold(map, id, d);
                    let color = if d == 1 { legible(draw::branch_color(map, &t, id), k.card) } else { t.text };
                    let number = map.style.numbering.then(|| map.number(id)).flatten().map(|num| ui.painter().layout_no_wrap(num, FontId::new(fs * 0.9, family(false)), k.dim));
                    let icons = draw::icons_of(map, id);
                    let before = 36.0 + d as f32 * 26.0 + number.as_ref().map_or(0.0, |g| g.size().x + 8.0) + icons.len() as f32 * 21.0;
                    let room = (wide - before - 40.0).max(120.0);
                    let marked = draw::marked_job(map, id, markup, FontId::new(fs, family(bold)), color, k.card);
                    let long = match &marked {
                        Some(job) => Some(ui.painter().layout_job(egui::text::LayoutJob { wrap: egui::text::TextWrapping::wrap_at_width(room), ..job.clone() })).filter(|g| g.rows.len() > 1),
                        None => long_text(ui, map, id, (d, fs, color), room),
                    };
                    let more = long.as_ref().map_or(0.0, |g| g.size().y - g.rows.first().map_or(0.0, |r| r.height()));
                    let h = (fs * 1.55 + more + if detail { 16.0 } else { 0.0 }).round_ui();
                    let editing = self.edit.as_ref().is_some_and(|e| e.id == id);
                    let at = pos2(origin.x, ui.cursor().top() + skipped);
                    // auf- und zuklappen, umhängen: die Zeile gleitet an ihren Platz
                    let seen = self.outline_slots.place(ui.ctx(), id, (at - origin).to_pos2());
                    let away = !ui.is_rect_visible(Rect::from_min_size(at + seen.shift, vec2(wide, h)));
                    if away && !editing && !every_row && !self.must_draw(id) {
                        skipped += h + gap;
                        continue;
                    }
                    if skipped > 0.0 {
                        ui.allocate_space(vec2(wide, skipped - gap));
                        skipped = 0.0;
                    }
                    // mit dem Finger rollt Ziehen die Liste
                    let touch = ui.input(|i| i.any_touches());
                    let sense = if editing || touch || self.paper.is_some() { Sense::click() } else { Sense::click_and_drag() };
                    // die Kennung hängt am Punkt: Beim Rollen fallen Zeilen davor weg, und mit einer
                    // fortlaufenden verlöre die Zeile ihr offenes Menü oder einen begonnenen Klick
                    let row = ui.allocate_space(vec2(wide, h)).1;
                    let resp = ui.interact(row, ui.scope_id().with(("zeile", id)), sense);
                    shown.push((id, row));
                    if self.center_on == Some(id) {
                        ui.scroll_to_rect(row, None);
                        self.center_on = None;
                    }
                    let row = row.translate(seen.shift);
                    if away && !editing && self.paper.is_none() && !self.must_draw(id) {
                        continue;
                    }
                    let map = derived.as_deref().unwrap_or(&self.s.map);
                    let n = &map.nodes[id];
                    let parent = !n.children.is_empty();
                    let mut painter = ui.painter().clone();
                    painter.multiply_opacity(seen.alpha * if self.row_carried(id) { 0.45 } else { 1.0 } * dim.as_ref().and_then(|d| d.get(&id)).copied().unwrap_or(1.0));
                    let p = &painter;
                    if let Some(pv) = &mut self.paper {
                        pv.breaks.push(row.top());
                    }
                    if selected && self.paper.is_none() {
                        p.rect_filled(row.shrink2(vec2(12.0, 0.0)), 5.0, k.accent_soft);
                    } else if resp.hovered() {
                        p.rect_filled(row.shrink2(vec2(12.0, 0.0)), 5.0, k.hover);
                    }
                    let x0 = row.left() + 36.0 + d as f32 * 26.0;
                    let cy = row.top() + fs * 0.78;
                    let col = legible(draw::branch_color(map, &t, id), k.card);
                    if let Some(c) = draw::bar_color(map, id, markup, k.dim) {
                        p.vline(row.left() + 17.0, row.y_range(), Stroke::new(2.5, c));
                    }
                    // Aufklapp-Dreieck
                    let tri = Rect::from_center_size(pos2(x0 - 14.0, cy), vec2(16.0, 16.0));
                    let on_tri = parent && resp.interact_pointer_pos().is_some_and(|q| tri.expand(4.0).contains(q));
                    let resp = resp.means(|| crate::i18n::trf(if on_tri { "Klappzeichen an Punkt {}" } else { "Punkt {}" }, &[&id]));
                    if parent && d > 0 {
                        let pts = if n.folded {
                            vec![pos2(tri.left() + 5.0, tri.top() + 3.0), pos2(tri.right() - 4.0, tri.center().y), pos2(tri.left() + 5.0, tri.bottom() - 3.0)]
                        } else {
                            vec![pos2(tri.left() + 3.0, tri.top() + 5.0), pos2(tri.right() - 3.0, tri.top() + 5.0), pos2(tri.center().x, tri.bottom() - 4.0)]
                        };
                        p.add(egui::Shape::convex_polygon(pts, k.dim, Stroke::NONE));
                    } else if d > 0 {
                        p.circle_filled(pos2(tri.center().x, cy), 3.0, col);
                    }
                    let mut x = x0;
                    // rechte Kante des Gezeichneten, für das Papier
                    let mut end = x0;
                    if let Some(g) = number {
                        let w = g.size().x;
                        p.galley(pos2(x, cy - g.size().y / 2.0), g, k.dim);
                        x += w + 8.0;
                    }
                    for ic in icons {
                        draw::paint_icon(&mut draw::EguiPen { painter: p }, &ic, pos2(x + 8.0, cy), 14.0);
                        x += 21.0;
                    }
                    if editing {
                        let r = Rect::from_min_max(pos2(x - 4.0, row.top() + 1.0), pos2(row.right() - 40.0, row.top() + fs * 1.5));
                        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                        let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
                        let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                        let paused = self.writing_paused();
                        if let Some(e) = &mut self.edit {
                            let out = ui.put(r, egui::TextEdit::singleline(&mut e.text).font(FontId::new(fs, family(bold))).desired_width(r.width()));
                            if e.focus {
                                out.request_focus();
                                writing::put_caret(ui.ctx(), out.id, self.edit_sel.take(), &e.text);
                                e.focus = false;
                            } else if out.lost_focus() && !paused && !enter && !tab && !esc {
                                finish = Some(true);
                            }
                        }
                        if enter || tab {
                            finish = Some(true);
                            then_child = tab;
                        }
                        if esc {
                            finish = Some(false);
                        }
                    } else {
                        // im Änderungsmodus gehören die Linien den Änderungen
                        let plain = marked.is_none();
                        let g = long.or_else(|| marked.map(|j| p.layout_job(j))).unwrap_or_else(|| p.layout_job(topic_job(ui.ctx(), map, id, d, fs, color)));
                        let w = g.size().x;
                        // Notiz, Tabelle, Bild und Link stehen hinter dem letzten Wort
                        let (first, last) = (g.rows.first().map_or(0.0, |r| r.height()), g.rows.last().map_or(w, |r| r.rect().right()));
                        let at = pos2(x, cy - first / 2.0);
                        if plain {
                            text_lines(p, n, &g, at, fs, color);
                        }
                        p.galley(at, g, color);
                        let cy = cy + more;
                        let mut mx = x + last + 10.0;
                        end = x + w;
                        let kinds = super::objects::carried(n);
                        if !kinds.is_empty() {
                            let r = p.text(pos2(mx, cy), Align2::LEFT_CENTER, kinds.join(" · "), FontId::proportional(11.0), k.dim);
                            mx = r.right() + 12.0;
                            end = end.max(r.right());
                        }
                        if let Some(l) = &n.link {
                            let lr = p.text(pos2(mx, cy), Align2::LEFT_CENTER, link_back::shown(&self.s.map, l), FontId::proportional(11.0), t.link);
                            end = end.max(lr.right());
                            let lr = lr.intersect(row);
                            // Klick auf die Adresse öffnet den Link
                            if resp.hover_pos().is_some_and(|q| lr.contains(q)) {
                                p.hline(lr.x_range(), lr.bottom(), Stroke::new(1.0, t.link));
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if resp.clicked() && resp.interact_pointer_pos().is_some_and(|q| lr.contains(q)) {
                                let ctx = ui.ctx().clone();
                                self.pick_topic(id);
                                // zweiter Klick eines Doppelklicks: der Link ist schon offen
                                if !resp.double_clicked() {
                                    self.follow_link(&ctx, id);
                                }
                                continue;
                            }
                        }
                    }
                    if detail {
                        let map = derived.as_deref().unwrap_or(&self.s.map);
                        let mut parts = map.nodes[id].tags().into_iter().map(|tg| format!("#{tg}")).collect::<Vec<_>>();
                        if let Some(tl) = draw::info_line(map, id) {
                            parts.push(tl);
                        }
                        end = end.max(p.text(pos2(x, row.top() + fs * 1.45 + more), Align2::LEFT_TOP, parts.join("   "), FontId::proportional(11.5), k.dim).right());
                    }
                    if let Some(pv) = &mut self.paper {
                        let r = Rect::from_min_max(pos2(row.left() + 14.0, row.top()), pos2(end + 6.0, row.bottom()));
                        pv.area = Some(pv.area.map_or(r, |a| a.union(r)));
                        pv.spots.push((id, r));
                    }
                    if resp.secondary_clicked() && !editing {
                        self.commit_written();
                        self.select_for_menu(id);
                    }
                    self.menu_of_topic(&resp, id, |app, ui| app.context_menu_node(ui));
                    if resp.clicked() {
                        if on_tri {
                            self.toggle_fold(id);
                            continue;
                        }
                        if !editing {
                            self.commit_written();
                            self.select_row(id, &rows, ui.input(|i| i.modifiers));
                            self.show_pane_soon(ui.ctx());
                        }
                    }
                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        self.grab_rows(id);
                    }
                    if resp.double_clicked() {
                        self.start_edit(id, false, None);
                    }
                }
                if skipped > 0.0 {
                    ui.allocate_space(vec2(wide, skipped - gap));
                }
                self.move_rows(ui, &k, &shown);
                ui.add_space(40.0);
                });
                });
                if narrow {
                    let left = ui.min_rect().left() + (avail - w) / 2.0;
                    let r = Rect::from_min_max(pos2(left, top + 16.0), pos2(left + w, ui.min_rect().bottom()));
                    let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 12, spread: 0, color: Color32::from_black_alpha(40) }.as_shape(r, 4.0);
                    ui.painter().set(paper, egui::Shape::Vec(vec![shadow.into(), egui::Shape::rect_filled(r, 4.0, k.card)]));
                }
            });
            if self.paper.is_some() {
                return;
            }
            // Umschalter schmal/breit oben rechts
            let p = ui.painter_at(full);
            p.rect_filled(seg, 6.0, k.card);
            p.rect_stroke(seg, 6.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            for (i, (label, on)) in [(crate::i18n::tr("Schmal"), narrow), (crate::i18n::tr("Breit"), !narrow)].into_iter().enumerate() {
                let r = Rect::from_min_size(seg.min + vec2(i as f32 * seg.width() / 2.0, 0.0), vec2(seg.width() / 2.0, seg.height())).shrink(2.0);
                let resp = ui.interact(r, egui::Id::unique("outline_width").with(i), Sense::click());
                if on {
                    p.rect_filled(r, 5.0, k.accent_soft);
                } else if resp.hovered() {
                    p.rect_filled(r, 5.0, k.hover);
                }
                p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), if on { k.text } else { k.dim });
                if resp.clicked() && !on {
                    toggle = true;
                }
            }
        });
        if toggle {
            self.run(if narrow { "view.outlineWide" } else { "view.outlineNarrow" });
        }
        self.finish_edit(finish, then_child);
    }
}

/// Der Text eines Punkts in einer Zeile: fett, kursiv, Zeichenabstand und Großbuchstaben wie am Punkt.
/// Schriftart, Größe und Farbe bleiben die der Gliederung.
fn topic_job(ctx: &egui::Context, map: &Map, id: NodeId, depth: usize, size: f32, color: Color32) -> egui::text::LayoutJob {
    let look = draw::node_lettering(map, id, depth);
    let n = &map.nodes[id];
    let format = egui::TextFormat { font_id: FontId::new(size, family(draw::is_bold(map, id, depth))), color, italics: n.italic, extra_letter_spacing: look.spacing * size, ..Default::default() };
    draw::with_caps(ctx, egui::text::LayoutJob::single_section(n.text.replace('\n', " "), format), look.caps)
}

/// Unterstreichung und Durchstreichung des Punkts, Zeile für Zeile.
fn text_lines(p: &egui::Painter, n: &mindfrei_core::model::Node, g: &egui::Galley, at: Pos2, size: f32, color: Color32) {
    use mindfrei_core::look::{strike, underline, Underline};
    let (under, through) = (underline(n), strike(n));
    if under.is_none() && through.is_none() {
        return;
    }
    let pen = &mut draw::EguiPen { painter: p };
    for row in &g.rows {
        let r = row.rect().translate(at.to_vec2());
        // ohne das Leerzeichen, an dem die Zeile umbricht
        let spots: Vec<_> = row.glyphs.iter().map(|c| (c.chr.is_whitespace(), r.left() + c.pos.x, r.left() + c.pos.x + c.advance_width)).collect();
        let Some(last) = spots.iter().rposition(|s| !s.0) else { continue };
        let (whole, top) = ((spots[0].1, spots[last].2), r.bottom() - size * 1.2);
        if let Some(u) = under {
            let words = spots.split(|s| s.0).filter_map(|w| Some((w.first()?.1, w.last()?.2)));
            let spans: Vec<_> = if u == Underline::Words { words.collect() } else { vec![whole] };
            for x in spans {
                draw::paint_underline(pen, u, x, top + size * 1.12, size, color);
            }
        }
        if let Some(s) = through {
            draw::paint_strike(pen, s, whole, top, size, color);
        }
    }
}

/// Umbrochener Text, wenn er nicht in eine Zeile passt. Kurze Texte messen sich nicht erst: Die
/// Höhe jeder Zeile wird in jedem Bild gebraucht, auch außerhalb des Fensters.
fn long_text(ui: &Ui, map: &Map, id: NodeId, (depth, size, color): (usize, f32, Color32), room: f32) -> Option<std::sync::Arc<egui::Galley>> {
    let n = &map.nodes[id];
    if n.text.chars().count() as f32 * (size * 1.1 + mindfrei_core::look::letter_spacing(n).max(0.0) * 2.0) < room {
        return None;
    }
    let job = topic_job(ui.ctx(), map, id, depth, size, color);
    let g = ui.painter().layout_job(egui::text::LayoutJob { wrap: egui::text::TextWrapping::wrap_at_width(room), ..job });
    (g.rows.len() > 1).then_some(g)
}
