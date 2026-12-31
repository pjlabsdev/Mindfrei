//! Zeichnen der Arbeitsfläche und Mausbedienung.

use super::*;

mod scrollbars;

/// Höchster Zoom, wenn „Einpassen“ ausdrücklich verlangt wird.
const FIT_MAX: f32 = 1.4;

impl Mindfrei {
    pub(super) fn canvas(&mut self, ui: &mut egui::Ui) {
        // Vorschau aus dem Raster „Tabelle“: nur für dieses Bild in der Map
        let real = self.show_glimpse(ui.ctx());
        let preview = self.show_preview();
        self.canvas_now(ui);
        self.glide_end();
        self.hide_preview(preview);
        self.hide_glimpse(real);
    }

    fn canvas_now(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tb_editor(&ctx);
        let t = self.view_theme();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);

        // Esc beendet das Ziehen, während die Taste noch gedrückt ist
        if resp.drag_stopped() && ui.input(|i| i.pointer.any_down()) {
            self.abort_drag();
        }
        self.sanitize_ids();
        // ausgewählte Punkte und eine ausgewählte Beziehung schließen sich aus: „Löschen“ meint sonst sie
        if !self.multi.is_empty() {
            (self.sel_arrow, self.deselected) = (None, None);
        }
        {
            let base = self.s.folder();
            if *self.images.base.borrow() != base {
                *self.images.base.borrow_mut() = base;
                self.images.entries.borrow_mut().clear();
                self.images.derived.borrow_mut().clear();
                self.sizes.get_mut().clear();
            }
        }
        // Bearbeitung oder Auswahl außerhalb des Fokus: Fokus beenden, damit nichts unsichtbar bleibt
        if let Some(r) = self.view_root {
            let target = self.edit.as_ref().map(|e| e.id).unwrap_or(self.s.sel);
            if target != r && !self.s.map.is_ancestor(r, target) {
                self.view_root = None;
                self.fit_next = true;
            }
        } else {
            self.returning.before_focus = None;
        }
        let root = self.view_root.unwrap_or(self.s.map.root);
        let (mut lines, mut layout) = self.cached_layout(&painter, root);
        // bearbeiteter Punkt nicht sichtbar (eingeklappt o. Ä.): sichtbar machen statt blind zu tippen
        if let Some(id) = self.edit.as_ref().map(|e| e.id) {
            if layout.get(id).is_none() {
                self.reveal(id);
                (lines, layout) = self.cached_layout(&painter, root);
                if layout.get(id).is_none() {
                    self.commit_edit();
                }
            }
        }

        // Blatt im gewählten Papierformat (nicht im Fokus auf einen Teilbaum)
        let sheet = self.sheet_for(&painter, &lines, &layout);
        // festgehaltene Lage still in die Map schreiben (kein eigener Rückgängig-Schritt)
        if let Some(sh) = sheet.as_ref().filter(|s| s.new_pin) {
            self.s.map.style.page = Some(sh.setup.encode());
        }
        // Blatt ein- oder ausgeschaltet (Papier, Schriftkopf, Maßstab …): ganze Seite zeigen; eine
        // Vorschau aus einem Menü lässt die Ansicht, wie sie ist
        if !self.glimpse.on {
            let key = egui::Id::unique("pj_sheet_shown");
            // fixiertes Blatt: neue Blätter am Rand (Zweig hinausgezogen) springen die Ansicht nicht um
            let on = sheet.as_ref().map(|s| {
                let (c, r) = if s.setup.pins() { (0, 0) } else { (s.sheets.cols, s.sheets.rows) };
                (c, r, (s.sheets.scale * 1000.0) as i32, (s.sheets.page.0 * 10.0) as i32)
            });
            let before: Option<Option<(u32, u32, i32, i32)>> = ui.ctx().data(|d| d.get_temp(key));
            if before.is_some_and(|b| b != on) {
                self.fit_next = true;
                self.fit_sheet |= on.is_some() && !self.open_fit;
            }
            ui.ctx().data_mut(|d| d.insert_temp(key, on));
        }

        // Blatt bzw. Map, im Fokus nur der Teilbaum
        let content = sheet.as_ref().map_or_else(|| {
            let b = layout.bounds;
            Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h))
        }, |s| s.block);
        self.whole_zoom = zoom::whole(content, area);

        self.hold_map(area, &layout);
        // Ansicht anpassen
        if self.fit_next {
            // beim Öffnen steht die Map sofort richtig, sonst fährt die Ansicht hin
            if !self.open_fit {
                self.glide.want();
            }
            // ausdrücklich verlangt: wirklich alles zeigen, auch Bögen neben den Punkten und noch so große Maps
            let asked = std::mem::take(&mut self.fit_grow);
            let mut b = content;
            if asked && sheet.is_none() {
                let e = self.drawn_extent(&painter, &lines, &layout);
                if e.is_positive() {
                    b = b.union(e);
                }
            }
            let fit = zoom::whole(b, area);
            // von selbst nie über 100 %: 22 pt sollen so groß erscheinen wie in Word; nur der Befehl
            // „Einpassen“ vergrößert kleine Maps
            let max = if asked { FIT_MAX } else { 1.0 };
            let whole = (std::mem::take(&mut self.fit_sheet) && sheet.is_some()) || asked;
            let opened = std::mem::take(&mut self.open_fit);
            if opened && self.restore_view(content, area) {
                // die Datei steht wieder so da wie beim letzten Mal
            } else if opened && !self.fit_on_open {
                // Einstellung „Zoom beim Öffnen: 100 %“
                self.zoom = 1.0;
                let (cx, cy) = layout.get(root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.pan = -vec2(cx, cy);
            } else if fit >= 0.35 || whole {
                self.zoom = fit.min(max);
                self.pan = -b.center().to_vec2() * self.zoom;
            } else {
                // Große Map: lesbar bleiben und das zentrale Thema zeigen
                self.zoom = 0.75;
                let (cx, cy) = layout.get(root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.pan = -vec2(cx, cy) * self.zoom;
            }
            self.fit_next = false;
        }
        if let Some(id) = self.center_on.take() {
            if let Some(p) = layout.get(id) {
                let (cx, cy) = p.rect.center();
                let screen = area.center() + vec2(cx, cy) * self.zoom + self.pan;
                if !area.shrink(60.0).contains(screen) {
                    self.glide.want();
                    self.pan = -vec2(cx, cy) * self.zoom;
                }
            }
        }

        // beim Tippen wächst der Punkt: Ansicht so weit nachziehen, dass er ganz sichtbar bleibt
        if let Some(p) = self.edit.as_ref().and_then(|e| layout.get(e.id)) {
            let r = &p.rect;
            let min = area.center() + self.pan + vec2(r.x, r.y) * self.zoom;
            let max = min + vec2(r.w.max(140.0), r.h) * self.zoom;
            let inner = area.shrink(24.0);
            let mut d = Vec2::ZERO;
            if max.x - min.x <= inner.width() {
                d.x = (inner.left() - min.x).max(0.0) + (inner.right() - max.x).min(0.0);
            }
            if max.y - min.y <= inner.height() {
                d.y = (inner.top() - min.y).max(0.0) + (inner.bottom() - max.y).min(0.0);
            }
            self.pan += d;
            // beim Tippen schiebt sich die Ansicht unmerklich nach, zu einem fernen Punkt fährt sie
            if d.length() > 40.0 {
                self.glide.want();
            }
        }
        self.glide_begin(&ctx);

        // Zoom und Pan per Eingabe
        // auch über Tabellen, die eigene Klickflächen haben
        let beside = zoom::pinch_beside(&ctx, area);
        if resp.contains_pointer() || beside.is_some() {
            let (zoom_delta, scroll, hover) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, beside.or(i.multi_touch().map(|t| t.center_pos)).or(i.pointer.hover_pos())));
            if zoom_delta != 1.0 {
                let range = self.zoom_range();
                let new = notch::zoomed(ui.ctx(), self.zoom).unwrap_or(self.zoom * zoom_delta).clamp(*range.start(), *range.end());
                if let Some(h) = hover {
                    let world = (h - area.center() - self.pan) / self.zoom;
                    self.pan = h - area.center() - world * new;
                }
                self.zoom = new;
            } else if beside.is_none() {
                self.pan_dragging(scroll);
            }
        }
        self.scroll_at_edge(&ctx, area);
        #[cfg(not(target_arch = "wasm32"))]
        self.drag_outside(&ctx);

        // mit weniger Markierungen fehlt Gelöschtes, im Original steht alles wie zuvor
        let seen = self.seen_map();
        let markup = self.review.markup;
        // Punkte unterwegs an ihren neuen Platz: gezeichnet und angeklickt wird, was zu sehen ist
        let resting = layout.clone();
        let flow = self.flow(&ctx, &resting);
        if let Some(f) = &flow {
            layout = f.layout.clone();
        }
        let z = self.zoom;
        let origin = self.stills.settle(&painter, area.center() + self.pan, z);
        let to_world = |p: Pos2| {
            let v = (p - origin) / z;
            (v.x, v.y)
        };
        let srect = |r: &layout::Rect| Rect::from_min_size(origin + vec2(r.x, r.y) * z, vec2(r.w, r.h) * z);

        let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
        let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
        // Papier `on`: Hintergrund der Map, darüber das Raster. Rahmen, Schriftkopf und Map folgen später.
        let ground = |on: Rect, paper: bool| {
            let seen = on.intersect(area);
            if !seen.is_positive() {
                return;
            }
            // Bild, Verlauf und Motiv spannen sich über die Fläche, Raster und Muster hängen an der Map
            let style = &self.s.map.style;
            let roam = style.gradient.is_none() && style.texture.as_deref() != Some("design") && self.s.map.nodes[self.s.map.root].prop(crate::model::P_BG_IMAGE).is_none();
            // das Blatt wandert mit der Map: seine Lage zu ihr zählt, bis auf Rundung
            let rel = |p: Pos2| (((p - origin) * 64.0).round() / 64.0).to_pos2();
            let at = if paper { Rect::from_min_max(rel(on.min), rel(on.max)) } else { on };
            let key = Some(self.ground_key((area, at), &t, ctx.pixels_per_point()));
            self.stills.paint(&painter.with_clip_rect(seen), still::Part::Ground, key, (origin, z), roam, &|painter, clip| {
                let (on, seen) = if paper { (on, clip.intersect(on)) } else { (on.union(clip), clip) };
                let painter = painter.with_clip_rect(seen);
                let none = Default::default();
                let scene = draw::Scene {
                    map: &self.s.map,
                    layout: &layout,
                    theme: &t,
                    lines: &lines_fn,
                    text_w: &tw,
                    z,
                    origin,
                    selected: None,
                    multi: &none,
                    images: &self.images,
                    clip: Some(area),
                    hits: &none,
                    sel_arrow: None,
                    hover: None,
                    ui: false,
                    show: Default::default(),
                };
                scene.ground(&mut draw::EguiImagePen { painter: &painter, images: &self.images }, on, seen);
                if style.grid {
                    // auch Punkte, die nur halb hereinragen
                    draw::paint_grid(&painter, seen.expand(2.0), origin, z, &style.grid_setup, &t, self.stills.on);
                }
            });
        };

        // Blätter: Tisch außen, Papier mit Schatten, Seitenumbrüche und Rand gestrichelt, Kopfzeilen
        let mut tb_cells: Vec<(Rect, usize)> = Vec::new();
        let (tb_tools, tb_sel) = (self.tb_tools, self.tb_sel);
        let sheet_screen = sheet.as_ref().map(|sh| {
            let to_s = |r: Rect| Rect::from_min_max(origin + r.min.to_vec2() * z, origin + r.max.to_vec2() * z);
            let (paper, inner) = (to_s(sh.block), to_s(sh.inner));
            // Tisch um das Blatt gehört zur Oberfläche: hell/dunkel wie das Programm, nicht wie das Papier
            let desk = if self.ui_dark() { Color32::from_gray(0x1c) } else { Color32::from_gray(0xc8) };
            painter.rect_filled(area, 0.0, desk);
            painter.rect_filled(paper.translate(vec2(2.0, 4.0)), 2.0, Color32::from_black_alpha(if self.ui_dark() { 110 } else { 45 }));
            painter.rect_filled(paper, 2.0, t.background);
            ground(paper, true);
            painter.rect_stroke(paper, 2.0, Stroke::new(1.0, t.dots), StrokeKind::Outside);
            let sc = sh.sheets.scale;
            let (pw, ph) = (sh.sheets.page.0 / sc * z, sh.sheets.page.1 / sc * z);
            let brk = Stroke::new(1.2, t.text.gamma_multiply(0.35));
            let guides = sh.setup.guides;
            // nur die Blätter im Fenster und nur, solange man darin etwas erkennt: Liegt ein Thema weit
            // weg, reicht die Map über Tausende
            let side = pw.min(ph);
            let seen = |start: f32, len: f32, from: f32, to: f32, n: u32| {
                let at = |v: f32| ((v - start) / len).clamp(0.0, n as f32);
                at(from).floor() as u32..at(to).ceil() as u32
            };
            let cols = seen(paper.left(), pw, area.left(), area.right(), sh.sheets.cols);
            let rows = seen(paper.top(), ph, area.top(), area.bottom(), sh.sheets.rows);
            for c in cols.clone().filter(|&c| guides.breaks && side >= 12.0 && c > 0) {
                let x = paper.left() + c as f32 * pw;
                draw::dash_line(&painter, &[pos2(x, paper.top()), pos2(x, paper.bottom())], brk, 8.0, 5.0);
            }
            for r in rows.clone().filter(|&r| guides.breaks && side >= 12.0 && r > 0) {
                let y = paper.top() + r as f32 * ph;
                draw::dash_line(&painter, &[pos2(paper.left(), y), pos2(paper.right(), y)], brk, 8.0, 5.0);
            }
            let dash = Stroke::new(1.0, t.dots.gamma_multiply(0.9));
            for seg in [[inner.left_top(), inner.right_top()], [inner.right_top(), inner.right_bottom()], [inner.right_bottom(), inner.left_bottom()], [inner.left_bottom(), inner.left_top()]] {
                if guides.margin {
                    draw::dash_line(&painter, &seg, dash, 5.0, 4.0);
                }
            }
            let k = z / sc;
            if side >= 24.0 && (sh.setup.has_header() || sh.setup.has_footer() || sh.setup.title_block.visible() || sh.setup.frame.on()) {
                for r in rows {
                    for c in cols.clone() {
                        let n = r * sh.sheets.cols + c + 1;
                        let vars = self.page_vars(&sh.setup, &sh.sheets, n);
                        let top = paper.left_top() + vec2(c as f32 * pw, r as f32 * ph);
                        draw::paint_frame(&painter, &sh.setup, sh.sheets.page, top, k, t.text);
                        if draw::HEADER_PT * k >= 4.0 {
                            let font = FontId::new(draw::HEADER_PT * k, draw::family(false));
                            for (text, x, y, anchor) in draw::head_foot(&sh.setup, sh.sheets.page, &vars) {
                                let al = match anchor {
                                    "start" => Align2::LEFT_BOTTOM,
                                    "middle" => Align2::CENTER_BOTTOM,
                                    _ => Align2::RIGHT_BOTTOM,
                                };
                                painter.text(top + vec2(x, y + draw::HEADER_PT * 0.22) * k, al, text, font.clone(), t.text.gamma_multiply(0.7));
                            }
                        }
                        if sh.setup.title_block.on_page(n, sh.sheets.count()) {
                            draw::paint_title_block(&painter, &sh.setup, sh.sheets.page, top, k, &vars, t.background, t.text);
                            let ((bx, by, bw, bh), cells) = sh.setup.title_cells(sh.sheets.page);
                            let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(top + vec2(x, y) * k, vec2(w, h) * k);
                            if tb_tools {
                                // Kontext-Register offen: Kasten und gewähltes Feld hervorheben
                                let acc = ribbon::Tok::of(&t).accent;
                                painter.rect_stroke(at(bx, by, bw, bh).expand(3.0), 3.0, Stroke::new(1.5, acc), StrokeKind::Outside);
                                if let Some(c) = cells.iter().find(|c| Some(c.field) == tb_sel) {
                                    let r = at(c.x, c.y, c.w, c.h);
                                    painter.rect_filled(r, 0.0, acc.gamma_multiply(0.12));
                                    painter.rect_stroke(r, 0.0, Stroke::new(1.5, acc), StrokeKind::Inside);
                                }
                            }
                            tb_cells.extend(cells.iter().map(|c| (at(c.x, c.y, c.w, c.h), c.field)));
                        }
                    }
                }
            }
            let ps = sh.sheets.page;
            let name = crate::i18n::tr_dyn(&sh.setup.short_label_for(ps));
            let pages = if sh.sheets.count() > 1 { crate::i18n::trf(" · {} × {} = {} Seiten", &[&sh.sheets.cols, &sh.sheets.rows, &sh.sheets.count()]) } else { String::new() };
            let ratio = crate::page::scale_ratio(sc);
            let scale = if sh.setup.fit_one { crate::i18n::trf("auf ein Blatt verkleinert ({})", &[&ratio]) } else if sh.setup.fit_width { crate::i18n::trf("auf Seitenbreite ({})", &[&ratio]) } else { crate::i18n::trf("Maßstab {}", &[&ratio]) };
            let label = format!("{name} · {:.0} × {:.0} mm{pages} · {scale}", ps.0 / crate::page::MM_TO_PT, ps.1 / crate::page::MM_TO_PT);
            if guides.info {
                painter.text(pos2(paper.center().x, paper.bottom() + 8.0), Align2::CENTER_TOP, label, FontId::proportional(11.5), if self.ui_dark() { Color32::from_gray(0xa8) } else { Color32::from_gray(0x50) });
            }
            paper
        });

        // unbegrenzte Arbeitsfläche; auf einem Blatt liegt beides schon unter Rahmen und Schriftkopf
        if sheet_screen.is_none() {
            ground(area, false);
        }
        self.tb_cells = tb_cells;
        self.canvas_rect = Some(area);

        // Kommentare rechts mit ihren Punkten verbinden
        let wires = self.comment_wires(area, t.dark, |id| layout.get(id).map(|p| srect(&p.rect)));
        review_ui::links::paint_lines(&painter, area, &wires);

        // Map zeichnen
        let hits: std::collections::HashSet<NodeId> = self.hits.iter().copied().collect();
        let ring = self.ring_flow(&ctx, &layout, origin, z);
        let dim = self.faded();
        let scene = draw::Scene {
            map: seen.as_deref().unwrap_or(&self.s.map),
            layout: &layout,
            theme: &t,
            lines: &lines_fn,
            text_w: &tw,
            z,
            // beim Ziehen der ganzen Map wandert nur die Zeichnung, Blatt und Raster bleiben
            origin: origin + self.drag_map.unwrap_or_default() * z,
            selected: (!self.no_topic()).then_some(self.s.sel),
            multi: &self.multi,
            images: &self.images,
            clip: Some(area),
            hits: &hits,
            sel_arrow: self.sel_arrow,
            hover: resp.hover_pos(),
            ui: true,
            show: draw::Show { part: if flow.is_some() { draw::Part::Without(&self.flow.fresh) } else { draw::Part::All }, no_ring: ring.as_ref().map(|_| self.s.sel), no_ground: true, markup: self.s.map.has_changes().then_some(markup), dim: dim.as_deref() },
        };
        // was sich seit dem letzten Bild nicht geändert hat, kommt fertig (unterwegs ändert sich alles)
        let key = (flow.is_none() && ring.is_none()).then(|| self.still_key(&layout, &lines, (area, area), &t, resp.hover_pos(), origin));
        mindfrei_core::watch::step("Zeichnen", || {
            self.stills.paint(&painter, still::Part::Map, key, (scene.origin, z), true, &|painter, clip| {
                draw::Scene { clip: Some(clip), ..scene }.draw(&mut draw::EguiImagePen { painter, images: &self.images });
            });
        });
        if let Some(f) = &flow {
            self.draw_coming_and_going(&scene, &painter, f);
        }
        if let Some((r, rad)) = ring {
            draw::Pen::rect(&mut draw::EguiPen { painter: &painter }, r, rad, Color32::TRANSPARENT, Some((2.0, t.select)));
        }
        review_ui::links::paint_ends(&painter, &wires);
        self.fresh.paint(&painter, |id| layout.get(id).map(|p| srect(&p.rect)));
        self.paint_people(&painter, |id| layout.get(id).map(|p| srect(&p.rect)));
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        let arrow_under = pointer.and_then(|p| scene.hit_arrow(p));
        // Ziehpunkte der ausgewählten Linie (Ast oder Beziehung)
        let mut handles: Vec<(draw::BendTarget, bend_drag::Grip, Pos2)> = Vec::new();
        // der Biegepunkt in der Mitte zuerst: liegen alle Griffe aufeinander, gewinnt er
        if let (Some((tg, _)), Some(g)) = (scene.handle_curve(), scene.middle_grip()) {
            handles.push((tg, bend_drag::Grip::Middle(g.t, to_world(g.on_line)), g.at));
        }
        if let Some((tg, c)) = scene.end_grips() {
            handles.extend([(tg, bend_drag::Grip::End(0), c[1]), (tg, bend_drag::Grip::End(1), c[2])]);
        }
        let handle_under = |pos: Pos2| -> Option<(draw::BendTarget, bend_drag::Grip)> {
            handles.iter().filter(|h| h.2.distance(pos) <= 8.0).min_by(|a, b| a.2.distance(pos).total_cmp(&b.2.distance(pos))).map(|h| (h.0, h.1))
        };
        // ausgewählte Beziehung im Vordergrund: liegt sie über einem Punkt, meint ein Rechtsklick sie
        let front_arrow = |pos: Pos2| self.sel_arrow.filter(|&i| self.s.map.arrows.get(i).is_some_and(|a| !mindfrei_core::look::ArrowLook::of(a).back) && scene.over_arrow(i, pos));
        let arrow_menu = if resp.secondary_clicked() { pointer.and_then(front_arrow) } else { None };
        // Griffe der ausgewählten Beziehung (Anfang, Ende, Beschriftung, Mittelstück)
        let parts = scene.arrow_parts();
        let sel_pts = scene.sel_arrow_points();
        let part_under = |pos: Pos2| -> Option<draw::ArrowPart> {
            parts.iter().map(|&(k, p)| (k, p.distance(pos))).filter(|&(k, d)| d <= if k == draw::ArrowPart::Label { 16.0 } else { 8.0 }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
        };
        let press_part = if resp.drag_started() { ui.input(|i| i.pointer.press_origin()).and_then(part_under) } else { None };
        let over_part = pointer.and_then(part_under);
        let over_handle = if over_part.is_some() { None } else { pointer.and_then(handle_under) };
        // Ziehen beginnt erst nach ein paar Pixeln: dort prüfen, wo die Taste gedrückt wurde
        let press_handle = if press_part.is_some() { None } else if resp.drag_started() { ui.input(|i| i.pointer.press_origin()).and_then(handle_under) } else { over_handle };
        if over_handle.is_some() || over_part.is_some() || self.drag_bend.is_some() || self.drag_part.is_some() {
            ui.ctx().set_cursor_icon(if self.drag_bend.is_some() || self.drag_part.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        if let (Some(pos), Some(i)) = (pointer, self.sel_arrow) {
            let hit = |q: Pos2| -> Option<NodeId> {
                let (x, y) = to_world(q);
                layout.hit(x, y)
            };
            self.part_drag(&resp, i, press_part, pos, sel_pts.as_deref(), z, &hit);
        }
        // Vorschau beim Umhängen: gestrichelte Linie vom festen Ende zum Zeiger
        if let (Some((_, part @ (draw::ArrowPart::From | draw::ArrowPart::To), _, _)), Some(q), Some(p)) = (self.drag_part.as_ref(), self.drag_part_pos, sel_pts.as_ref()) {
            let fixed = if *part == draw::ArrowPart::From { p.last() } else { p.first() };
            if let Some(&f) = fixed {
                let col = t.select;
                draw::dash_line(&painter, &[f, q], egui::Stroke::new(1.5, col), 6.0, 4.0);
                painter.circle_stroke(q, 6.0, egui::Stroke::new(1.8, col));
            }
        }
        if let Some(pos) = pointer {
            if self.drag_part.is_none() {
                let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                self.bend_drag(&resp, &layout, press_handle, to_world(press), to_world(pos));
            }
        }

        self.table_layer(ui, &painter, area, &t);

        // Hinweise oben: Fokus, Beziehung ziehen
        let banner = if self.painter_from.is_some() {
            Some(crate::i18n::tr(if self.painter_sticky { "Format übertragen: Zielpunkte anklicken – Esc beendet" } else { "Format übertragen: Zielpunkt anklicken – Esc bricht ab" }).to_string())
        } else if let Some(src) = self.link_pick.and_then(|(page, id)| self.s.map.page(page)?.nodes.get(id)) {
            Some(crate::i18n::trf("Link von „{}“: Zielpunkt anklicken – Esc bricht ab", &[&src.text.lines().next().unwrap_or("")]))
        } else if let Some(from) = self.link_from {
            Some(crate::i18n::trf("Beziehung von „{}“: Zielpunkt anklicken – Esc bricht ab", &[&self.s.map.nodes[from].text.lines().next().unwrap_or("")]))
        } else if let Some(t) = self.table_tool_banner() {
            Some(t.to_string())
        } else {
            self.view_root.map(|r| crate::i18n::trf("Fokus: „{}“ – Esc oder Ansicht › Fokus beendet", &[&self.s.map.nodes[r].text.lines().next().unwrap_or("")]))
        };
        if let Some(b) = banner {
            let k = ribbon::Tok::of(&t);
            let g = painter.layout_no_wrap(b, FontId::proportional(13.0), k.on_accent);
            // schiebt sich von oben herein
            let down = dialog::entering(&ctx, egui::Id::unique("pj_banner"), motion::SHORT);
            let r = Rect::from_center_size(pos2(area.center().x, area.top() - 14.0 + 36.0 * down), g.size() + vec2(28.0, 12.0));
            painter.rect_filled(r, CornerRadius::same(14), k.accent);
            painter.galley(r.min + vec2(14.0, 6.0), g, k.on_accent);
        }

        // Interaktion
        let style = self.s.map.style.clone();
        let handle = self.table_handle();
        let on_handle = |pos: Pos2| handle.filter(|h| h.1.contains(pos)).map(|h| h.0);
        let hit_node = |pos: Pos2| -> Option<NodeId> {
            let (x, y) = to_world(pos);
            layout.hit(x, y).or_else(|| on_handle(pos))
        };
        let tb_hit = |pos: Pos2| -> Option<usize> { if hit_node(pos).is_some() { None } else { self.tb_cells.iter().find(|(r, _)| r.contains(pos)).map(|c| c.1) } };
        let tb_click = if resp.clicked() || resp.double_clicked() { pointer.and_then(tb_hit) } else { None };
        if resp.clicked() && tb_click.is_none() && self.tb_tools && self.link_from.is_none() {
            // woanders hingeklickt: Schriftkopf-Werkzeuge schließen (wie Bildtools in Office)
            self.close_title_block();
        }
        if resp.clicked() && self.page_tools && pointer.is_some_and(|p| hit_node(p).is_some() || arrow_under.is_some()) {
            // Punkt oder Beziehung angeklickt: Papier-Werkzeuge schließen; aufs Papier klicken lässt sie offen
            self.close_page_tools();
        }
        if let Some(f) = tb_click {
            if resp.double_clicked() {
                self.open_title_block(Some(f));
            } else if resp.clicked() {
                self.commit_edit();
                self.commit_tb_edit();
                self.open_title_block(None);
                self.tb_sel = Some(f);
                self.show_pane_soon(&ctx);
            }
        }
        let fold_hit = |pos: Pos2| -> Option<NodeId> {
            layout.placed.iter().find_map(|p| {
                let n = &self.s.map.nodes[p.id];
                if n.children.is_empty() || p.id == layout.root {
                    return None;
                }
                let c = draw::fold_button_pos(p, srect(&p.rect), &style);
                (c.distance(pos) <= 10.0 * z.sqrt().max(1.0)).then_some(p.id)
            })
        };

        // Zusammenfassung oder Callout unter dem Zeiger: ein Klick öffnet das Textfeld
        let label_under = pointer.filter(|&p| hit_node(p).is_none() && over_handle.is_none()).and_then(|p| {
            let (x, y) = to_world(p);
            label_edit::label_at(&self.s.map, &layout, x, y)
        });
        if label_under.is_some() && self.drag_node.is_none() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        // Link-Zeichen unter dem Zeiger, wenn ein einfacher Klick es öffnen soll
        let link_opens = self.beh.link_mark_opens;
        let link_hit = |pos: Pos2| -> Option<NodeId> { draw::icon_hit(pos).filter(|(_, n)| link_opens && n == draw::LINK_MARK).map(|(i, _)| i) };
        let comment_hit = |pos: Pos2| -> Option<NodeId> { draw::icon_hit(pos).filter(|(_, n)| n == draw::COMMENT_MARK).map(|(i, _)| i) };
        let change_hit = |pos: Pos2| -> Option<NodeId> { draw::icon_hit(pos).filter(|(_, n)| n == draw::CHANGE_MARK).map(|(i, _)| i) };
        if self.edit.is_none() && resp.hover_pos().is_some_and(|p| link_hit(p).or_else(|| comment_hit(p)).or_else(|| change_hit(p)).is_some()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // fürs Protokoll: was ein Druck hier träfe
        if crate::devlog::on() {
            self.dev.under = pointer.and_then(|p| {
                let (what, n) = if over_part.is_some() || over_handle.is_some() {
                    ("Ziehpunkt einer Linie", 0)
                } else if let Some(id) = fold_hit(p) {
                    ("Klappzeichen an Punkt {}", id)
                } else if let Some((id, _)) = draw::icon_hit(p) {
                    ("Symbol an Punkt {}", id)
                } else if let Some(id) = hit_node(p) {
                    ("Punkt {}", id)
                } else if let Some((_, field)) = self.tb_cells.iter().find(|c| c.0.contains(p)) {
                    ("Feld {} im Schriftkopf", *field)
                } else if let Some((id, _)) = label_under {
                    ("Beschriftung an Punkt {}", id)
                } else {
                    ("Beziehung {}", arrow_under?)
                };
                Some(crate::i18n::trf(what, &[&n]))
            });
        }

        // Ein Doppelklick gilt nur dann der leeren Fläche, wenn schon sein erster Klick dorthin ging: Das
        // Klappzeichen etwa rückt nach dem ersten Klick weg
        let on_fold = pointer.and_then(fold_hit).is_some();
        if resp.clicked() && !resp.double_clicked() {
            let free = |p: Pos2| hit_node(p).is_none() && !on_fold && change_hit(p).is_none();
            self.click_free = tb_click.is_none() && over_handle.is_none() && self.link_from.is_none() && label_under.is_none() && arrow_under.is_none() && pointer.is_some_and(free);
        }
        if tb_click.is_none() && resp.clicked() && over_handle.is_none() {
            if let Some(pos) = pointer {
                if let Some(from) = self.link_from.take() {
                    if let Some(to) = hit_node(pos).filter(|&to| to != from) {
                        if let Some(i) = self.exec("arrow.add", json!({"from": from, "to": to})).and_then(|v| v["index"].as_u64()) {
                            self.pick_arrow(i as usize);
                            self.show_pane_soon(&ctx);
                        }
                    }
                } else if let Some(id) = fold_hit(pos) {
                    self.commit_edit();
                    self.toggle_fold(id);
                } else if let Some((id, icon)) = draw::icon_hit(pos).filter(|(_, n)| n.starts_with("todo-")) {
                    // Aufgabe abhaken bzw. wieder öffnen
                    self.commit_edit();
                    let next = if icon == "todo-done" { "todo-open" } else { "todo-done" };
                    self.exec("node.icon", json!({"id": id, "icon": next}));
                } else if change_hit(pos).is_some() && hit_node(pos).is_none() {
                    self.change_mark();
                } else if let Some(id) = hit_node(pos) {
                    let (cmd, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
                    if self.edit.as_ref().map(|e| e.id) != Some(id) {
                        self.commit_edit();
                    }
                    self.sel_arrow = None;
                    self.mini_hidden_for = None;
                    if !(cmd || shift) {
                        self.deselected = None;
                    }
                    if self.pick_click(id) {
                    } else if on_handle(pos) == Some(id) {
                        self.select_table(id);
                        self.show_pane_soon(&ctx);
                    } else if !cmd && !shift && comment_hit(pos) == Some(id) {
                        self.s.sel = id;
                        self.multi.clear();
                        self.comment_mark(id);
                    } else if link_hit(pos) == Some(id) && resp.double_clicked() {
                        // zweiter Klick eines Doppelklicks: der Link ist schon offen
                    } else if alt || link_hit(pos) == Some(id) {
                        self.s.sel = id;
                        let c = ui.ctx().clone();
                        self.follow_link(&c, id);
                    } else {
                        self.select_click(id, cmd, shift);
                        self.show_pane_soon(&ctx);
                    }
                } else if let Some((id, kind)) = label_under {
                    self.start_label_edit(id, kind);
                    self.show_pane_soon(&ctx);
                } else if let Some(i) = arrow_under {
                    self.pick_arrow(i);
                    self.show_pane_soon(&ctx);
                } else {
                    self.deselect();
                    self.painter_from = None;
                }
            }
        }
        if resp.secondary_clicked() {
            self.menu_at = None;
            if let Some(pos) = pointer {
                self.ctx_world = to_world(pos);
                let node = hit_node(pos).filter(|_| arrow_menu.is_none());
                let arrow = arrow_menu.or(arrow_under).filter(|_| node.is_none());
                self.ctx_on_arrow = arrow.is_some();
                if let Some(i) = arrow {
                    self.pick_arrow(i);
                }
                match node {
                    Some(id) => {
                        if id != self.s.sel && !self.multi.contains(&id) {
                            self.multi.clear();
                            self.s.sel = id;
                        }
                        self.deselected = None;
                        self.sel_arrow = None;
                        self.ctx_on_node = true;
                    }
                    None => self.ctx_on_node = false,
                }
            }
        }
        let mut menu = egui::Popup::context_menu(&resp);
        if std::mem::take(&mut self.menu_key) {
            let topic = layout.get(self.s.sel).map(|p| srect(&p.rect));
            let line = self.picked_arrow().and_then(|i| self.line_middle(i)).map(|m| origin + m.to_vec2() * z);
            let at = self.menu_target(topic.filter(|r| area.intersects(*r)), line, area);
            // „Freies Thema hier“ und „Wegpunkt hier hinzufügen“ meinen die Stelle, an der das Menü steht
            self.ctx_world = to_world(at);
            self.menu_at = Some(at);
            menu = menu.open_memory(Some(egui::SetOpenCommand::Bool(true)));
            edit_menu::ignore_resting_pointer(&resp.ctx);
        }
        if let Some(at) = self.menu_at {
            menu = menu.at_position(at);
        }
        menu.show(|ui| {
            crate::app::syslook::menu_style(ui);
            if self.ctx_on_node {
                self.context_menu_node(ui);
            } else if self.ctx_on_arrow {
                self.context_menu_arrow(ui);
            } else {
                let w = self.ctx_world;
                self.context_menu_canvas(ui, w);
            }
        });
        if resp.double_clicked() && over_handle.is_some() {
            // Doppelklick auf einen Ziehpunkt: Linie wieder automatisch führen
            match over_handle.map(|h| h.0) {
                Some(draw::BendTarget::Node(id)) => {
                    self.exec("node.bend", json!({"id": id, "bend": null}));
                }
                Some(draw::BendTarget::Arrow(i)) => {
                    self.exec("arrow.set", json!({"index": i, "bend": null}));
                }
                None => {}
            }
        } else if resp.double_clicked() && tb_click.is_none() {
            if pointer.and_then(link_hit).is_some() {
                // Doppelklick auf das Link-Zeichen öffnet nur den Link
            } else if pointer.and_then(comment_hit).is_some() {
                // ebenso die Sprechblase: die Kommentare sind seit dem ersten Klick offen
            } else if let Some(id) = pointer.and_then(hit_node) {
                if pointer.and_then(draw::icon_hit).is_some_and(|(i, n)| i == id && n == draw::IMAGE_MARK) {
                    // Doppelklick auf das Bild öffnet wie in Office seine Werkzeuge, auf den Text das Bearbeiten
                    self.commit_edit();
                    self.s.sel = id;
                    self.open_picture_tab();
                } else {
                    // wie in Word ist das Wort unter dem Zeiger danach ausgewählt
                    let word = pointer.and_then(|p| self.word_under(ui, &layout, id, p));
                    self.start_edit(id, false, None);
                    self.edit_sel = word.filter(|_| self.edit.is_some());
                }
            } else if label_under.is_some() {
                // das Textfeld ist seit dem ersten Klick offen
            } else if !on_fold && arrow_under.is_some_and(|i| self.picked_arrow() == Some(i)) {
                // wie bei einer Form in Word: ihre Einstellungen, die Schreibmarke steht in der Beschriftung
                self.run("arrow.format");
            } else if let Some(pos) = pointer.filter(|_| self.click_free) {
                // Doppelklick ins Leere: freies Thema, Einpassen oder nichts (Datei › Optionen)
                let (x, y) = to_world(pos);
                let rp = layout.anchor;
                self.empty_double_click((x - rp.0, y - rp.1));
            }
        }
        // Linke Maustaste im Leeren: Auswahlrahmen; rechte/mittlere Taste oder Leertaste: Fläche verschieben
        let (primary, space) = ui.input(|i| (i.pointer.button_down(egui::PointerButton::Primary), i.key_down(Key::Space)));
        let drag_origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        // mit dem Finger schieben: Nur ein schon ausgewählter Punkt geht mit, wie auf dem Tablet üblich
        let finger = self.beh.finger_pans && ui.input(|i| i.any_touches());
        let space = space || finger && !drag_origin.and_then(hit_node).is_some_and(|id| !self.no_topic() && self.targets().contains(&id));
        if resp.drag_started() && primary && !space && self.link_from.is_none() {
            self.begin_sweep(drag_origin);
        }
        self.sweep_boxes(ui.ctx());
        if self.sweep.is_none() && self.marquee_select && resp.drag_started() && self.drag_bend.is_none() && self.drag_part.is_none() && primary && !space && drag_origin.and_then(hit_node).is_none() && self.link_from.is_none() {
            self.marquee = drag_origin;
        }
        if resp.drag_started() && self.sweep.is_none() && self.marquee.is_none() && self.drag_bend.is_none() && self.drag_part.is_none() {
            if let Some(id) = drag_origin.and_then(hit_node).filter(|_| primary && !space) {
                // gehört die Mitte zu einer Auswahl, geht sie auch dann mit, wenn sie sonst die Fläche zieht
                let among = !self.multi.is_empty() && self.targets().contains(&id);
                let center = id == root && id == self.s.map.root && (among || self.beh.root_drag != behaviour::RootDrag::Canvas);
                if (id != root || center) && self.s.map.nodes[id].locked() {
                    // gesperrt: auswählbar, aber nicht verschiebbar
                    self.commit_edit();
                    self.grab(id);
                    self.refuse(Some("Verschieben"), gates::LOCKED);
                } else if id != root {
                    self.commit_edit();
                    self.grab(id);
                    (self.drag_snap_rest, self.drag_moved) = (Vec2::ZERO, Vec2::ZERO);
                    self.drag_moving = self.free_move || ui.input(|i| i.modifiers.shift);
                    self.start_group(&layout, id);
                } else if center {
                    self.commit_edit();
                    // ohne freie Lage wie bei jedem Punkt: fest, nur Umschalt + Ziehen verschiebt
                    let shift = ui.input(|i| i.modifiers.shift);
                    let moving = self.free_move || shift;
                    let swap = self.free_move && shift;
                    let alone = layout.kind.center_moves_alone() && ((self.beh.root_drag != behaviour::RootDrag::Map) != swap);
                    self.grab(id);
                    (self.drag_snap_rest, self.drag_moved) = (Vec2::ZERO, Vec2::ZERO);
                    self.drag_moving = moving;
                    self.start_group(&layout, id);
                    self.drag_map = (moving && !alone).then_some(Vec2::ZERO);
                    if !moving {
                        self.refuse(Some("Verschieben"), "Freie Lage ist aus: Umschalt + Ziehen verschiebt das zentrale Thema");
                    }
                }
            }
        }
        if resp.dragged() {
            if let Some(d) = self.drag_map.as_mut() {
                *d += resp.drag_delta() / z;
                self.drag_pos = pointer;
            } else if let Some(id) = self.drag_node.filter(|&id| id != self.s.map.root || self.drag_moving) {
                self.drag_pos = pointer;
                let keys = ui.input(|i| i.modifiers);
                let copies = self.drag_copies(keys);
                if copies {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                }
                // Auf dem Mac kopiert die Wahltaste im Leeren und hängt über einem anderen Punkt um
                let onto = keys.alt && (!copies || pointer.and_then(hit_node).is_some_and(|tg| !self.in_drag(tg)));
                // Beim Umhängen darf der Zeiger auf das Ziel, der Ast bleibt an seiner Position.
                if (self.s.map.nodes[id].free.is_some() || self.drag_moving) && (id == root || !onto) {
                    let d = resp.drag_delta() / z + self.drag_snap_rest;
                    // Umschalt hält die Linie; ohne freie Lage ist die Taste schon zum Verschieben da
                    let total = self.drag_moved + d;
                    let straight = (keys.shift && self.free_move).then(|| drags::straight(total));
                    let d = straight.map_or(d, |s| s - self.drag_moved);
                    let fixed: Vec<layout::Rect> = self
                        .tb_cells
                        .iter()
                        .map(|(r, _)| {
                            let (x, y) = to_world(r.min);
                            layout::Rect { x, y, w: r.width() / z, h: r.height() / z }
                        })
                        .collect();
                    // am Raster ausrichten (Strg bzw. ⌘ setzt es aus), sonst Hilfslinien an Nachbarn
                    let on_grid = self.s.map.style.grid_setup.snap && !ui.input(|i| i.modifiers.command);
                    let hint = if on_grid { None } else { layout::drag_delta(&self.s.map, &layout, &self.dragged(), (d.x, d.y), fixed.iter().copied(), 4.0 / f64::from(z)) };
                    let (dx, dy) = if on_grid {
                        self.grid_drag(&layout, id, d, &fixed)
                    } else {
                        let (dx, dy) = hint.map_or((0.0, 0.0), |h| (h.zug.versatz.0 as f32, h.zug.versatz.1 as f32));
                        // Was der Punkt hinter dem Zeiger zurückbleibt (eingerastet oder vor einem anderen
                        // Punkt), zählt im nächsten Bild mit: So holt er ihn ein, sobald dort Platz ist.
                        self.drag_snap_rest = if hint.is_some() { d - vec2(dx, dy) } else { Vec2::ZERO };
                        (dx, dy)
                    };
                    if let Some(h) = hint {
                        let [r, g, blue] = mindfrei_core::bewegung::HILFSFARBE;
                        let [dash, gap] = mindfrei_core::bewegung::STRICHMUSTER;
                        let guide = |a: Pos2, b: Pos2| {
                            let line = Stroke::new(1.0, Color32::from_rgb(r, g, blue));
                            painter.add(egui::Shape::dashed_line(&[a, b], line, dash as f32, gap as f32));
                        };
                        if let Some(v) = h.senkrecht {
                            let x = origin.x + v.pos as f32 * z;
                            let y0 = (origin.y + v.von as f32 * z).max(area.top());
                            let y1 = (origin.y + v.bis as f32 * z).min(area.bottom());
                            if y0 < y1 {
                                guide(pos2(x, y0), pos2(x, y1));
                            }
                        }
                        if let Some(v) = h.waagerecht {
                            let y = origin.y + v.pos as f32 * z;
                            let x0 = (origin.x + v.von as f32 * z).max(area.left());
                            let x1 = (origin.x + v.bis as f32 * z).min(area.right());
                            if x0 < x1 {
                                guide(pos2(x0, y), pos2(x1, y));
                            }
                        }
                    }
                    let (dx, dy) = straight.map_or((dx, dy), |s| if s.y == 0.0 { (dx, d.y) } else { (d.x, dy) });
                    if (dx, dy) != (0.0, 0.0) {
                        self.shift_dragged((dx, dy));
                        self.drag_moved += vec2(dx, dy);
                    }
                    if straight.is_some() {
                        // ohne Umschalt liegt der Punkt wieder am Zeiger
                        self.drag_snap_rest = total - self.drag_moved;
                    }
                }
            } else if self.sweep.is_none() && self.drag_node.is_none() && self.marquee.is_none() && self.drag_bend.is_none() && self.drag_part.is_none() {
                // zwei Finger: Die Mitte zwischen ihnen führt, nicht der erste
                self.pan += ui.input(|i| i.multi_touch()).map_or(resp.drag_delta(), |t| t.translation_delta);
            }
        }
        if let Some(start) = self.marquee {
            let now = pointer.unwrap_or(start);
            let sel_rect = Rect::from_two_pos(start, now);
            painter.rect_filled(sel_rect, 2.0, t.select.gamma_multiply(0.10));
            painter.rect_stroke(sel_rect, 2.0, Stroke::new(1.2, t.select), StrokeKind::Inside);
            let hits: Vec<NodeId> = layout.placed.iter().filter(|p| sel_rect.intersects(srect(&p.rect))).map(|p| p.id).collect();
            for &h in &hits {
                if let Some(p) = layout.get(h) {
                    painter.rect_stroke(srect(&p.rect).expand(3.0), 6.0, Stroke::new(1.5, t.select.gamma_multiply(0.7)), StrokeKind::Outside);
                }
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                // ohne ausgewählten Punkt gibt es nichts, wozu der Rahmen etwas hinzufügt
                let add = !self.no_topic() && ui.input(|i| i.modifiers.shift || i.modifiers.command);
                if !add {
                    self.multi.clear();
                }
                if let Some((&first, rest)) = hits.split_first() {
                    self.commit_edit();
                    self.sel_arrow = None;
                    self.deselected = None;
                    if add {
                        self.multi.insert(self.s.sel);
                    }
                    self.s.sel = first;
                    self.multi.extend(rest.iter().copied());
                    self.multi.remove(&first);
                    self.say_selected();
                } else if !add {
                    // leerer Rahmen wie ein Klick ins Leere
                    self.deselect();
                }
                self.marquee = None;
            }
        }
        if resp.drag_stopped() {
            if let Some(d) = self.drag_map.take() {
                self.drag_node = None;
                self.drag_pos = None;
                self.drag_moving = false;
                if self.exec("map.move", json!({"dx": d.x, "dy": d.y})).is_some() {
                    self.status = "Map verschoben – „Lage zurücksetzen“ holt sie zurück".into();
                }
            }
        }
        if let (Some(id), Some(pos), None) = (self.drag_node, self.drag_pos, self.drag_map) {
            let floating = self.s.map.nodes[id].free.is_some() || self.drag_moving;
            // das zentrale Thema lässt sich nicht umhängen
            let alt = id != self.s.map.root && ui.input(|i| i.modifiers.alt);
            let target = hit_node(pos).filter(|&tg| !self.in_drag(tg));
            let copies = self.drag_copies(ui.input(|i| i.modifiers));
            // ohne freie Lage hängt schon das einfache Ziehen um, dort kopiert die Wahltaste
            let alt = alt && (!copies || floating && target.is_some());
            if !floating || alt {
                if let Some(tid) = target {
                    if let Some(tp) = layout.get(tid) {
                        painter.rect_stroke(srect(&tp.rect).expand(6.0), CornerRadius::same(10), Stroke::new(2.5, t.select), StrokeKind::Outside);
                    }
                }
                let first = self.s.map.nodes[id].text.lines().next().unwrap_or("");
                let more = self.drag_group.len().saturating_sub(1);
                let label = if more > 0 { format!("{first} +{more}") } else { first.to_string() };
                painter.text(pos + vec2(14.0, 10.0), Align2::LEFT_TOP, label, FontId::new(13.0, family(true)), t.select);
            }
            if resp.drag_stopped() && self.s.map.nodes[id].locked() {
                // während des Ziehens gesperrt: Anfangslage zurück, nichts in den Verlauf
                self.group_back();
                self.drag_snap_rest = Vec2::ZERO;
                self.drag_node = None;
                self.drag_pos = None;
                self.drag_moving = false;
            } else if resp.drag_stopped() {
                if floating && alt {
                    self.group_back();
                }
                let lead = layout.get(id).map(|p| srect(&p.rect));
                if copies && !alt && (floating || target.is_some()) {
                    if !self.drop_copies(&painter, id, target.filter(|_| !floating)) {
                        self.stuck(lead, pos, true);
                    }
                } else if floating && !alt {
                    if !self.drop_moved() {
                        self.stuck(lead, pos, true);
                    }
                } else if let Some(tid) = target {
                    self.drop_onto(tid, floating);
                } else if self.sides_possible(id) {
                    let (wx, _) = to_world(pos);
                    if !self.drop_side(if wx < layout.anchor.0 { Side::Left } else { Side::Right }) && !floating {
                        self.stuck(lead, pos, false);
                    }
                } else if !floating && ui.input(|i| i.modifiers.shift) {
                    // Umschalt beim Loslassen im Leeren: wird zum freien Thema
                    self.drop_loose(&layout, id, to_world(pos));
                } else if !floating {
                    self.stuck(lead, pos, false);
                }
                self.drag_node = None;
                self.drag_pos = None;
                self.drag_moving = false;
            }
        }
        if !resp.dragged() && !resp.drag_stopped() && self.drag_pos.is_none() {
            self.drag_node = None;
            self.drag_group.clear();
            self.drag_map = None;
        }
        let dialog_open = self.password_dlg.is_some() || self.confirm || self.recovery.is_some() || self.replace.is_some() || self.show_help || self.show_about || self.missing.is_some() || self.clearing || self.risky.is_some() || self.palette.is_some() || self.formula_edit.is_some() || self.tbl.dlg.is_some() || self.tools.open() || self.content.dialog_open() || self.spell.dialog_open() || self.synonyms.dialog_open() || self.personal_dlg.is_some() || self.data.dialog_open() || self.review.dialog_open() || self.img_crop.is_some() || self.crash_report.is_some() || self.sheet_dlg.is_some() || self.color_dlg.is_some() || self.quick_dlg.is_some() || self.details.is_some();
        if self.mini_hidden_for.is_some_and(|h| h != self.s.sel) {
            self.mini_hidden_for = None;
        }
        self.review.balloon = self.review.balloon.filter(|&b| b == self.s.sel && self.deselected.is_none() && self.multi.is_empty() && self.edit.is_none() && self.drag_node.is_none());
        if let Some(r) = self.review.balloon.filter(|_| !dialog_open).and_then(|b| layout.get(b)).map(|p| srect(&p.rect)) {
            self.comment_balloon(ui.ctx(), r, area);
        }
        if self.mini_toolbar && self.review.balloon.is_none() && self.mini_hidden_for.is_none() && !dialog_open && self.edit.is_none() && self.label_edit.is_none() && self.tbl.cur.is_none() && self.tbl.preview.is_none() && self.drag_node.is_none() && self.link_from.is_none() && self.multi.is_empty() {
            if let Some(p) = layout.get(self.s.sel) {
                let r = srect(&p.rect);
                // an ihrem festen Platz hängt sie nicht davon ab, ob der Punkt ganz zu sehen ist
                if self.beh.mini.place.is_some() || area.contains_rect(r.expand(2.0)) {
                    self.mini_bar(ui.ctx(), r, area);
                }
            }
        }
        if !dialog_open && self.edit.is_none() && self.drag_node.is_none() {
            if let Some(p) = layout.get(self.s.sel) {
                self.paste_button(ui.ctx(), srect(&p.rect), area);
            }
        }
        if self.link_from.is_some() {
            if let (Some(from), Some(h)) = (self.link_from.and_then(|f| layout.get(f)), resp.hover_pos()) {
                draw::dash_line(&painter, &[srect(&from.rect).center(), h], Stroke::new(1.6, t.select), 6.0, 4.0);
            }
        }

        // die Karten rechts kommen im nächsten Bild nach
        let over = resp.hover_pos().and_then(hit_node).filter(|_| self.drag_node.is_none());
        if std::mem::replace(&mut self.review.over, over) != over && self.review.comments {
            ui.ctx().request_repaint();
        }
        // Hover-Hinweis für Notizen, Links und Aufgaben
        if self.drag_node.is_none() {
            if let Some(id) = resp.hover_pos().and_then(hit_node).filter(|&id| self.review.balloon != Some(id)) {
                let n = &self.s.map.nodes[id];
                // aufgelöste Threads sind erledigt und stehen nur noch im Kommentarbereich
                let threads: Vec<_> = self.s.map.threads(id).into_iter().filter(|t| !t.resolved()).collect();
                let comments: Vec<_> = threads.iter().flat_map(|t| &t.entries).collect();
                let changed = self.change_tip(id);
                if !n.note.is_empty() || n.link.is_some() || !comments.is_empty() || !changed.is_empty() {
                    let mut tip = changed;
                    if !n.note.is_empty() {
                        if !tip.is_empty() {
                            tip.push_str("\n\n");
                        }
                        tip.push_str(&n.note);
                    }
                    for c in &comments {
                        if !tip.is_empty() {
                            tip.push_str(if c.reply { "\n" } else { "\n\n" });
                        }
                        let mark = if c.reply { "    ↳" } else { "💬" };
                        tip.push_str(&format!("{mark} {} ({}): {}", c.author, crate::i18n::date(&c.date), c.text));
                    }
                    if let Some(l) = &n.link {
                        if !tip.is_empty() {
                            tip.push_str("\n\n");
                        }
                        let how = if self.beh.link_mark_opens { "(Klick auf das Link-Zeichen oder Alt-Klick öffnet den Link)" } else { "(Alt-Klick öffnet den Link)" };
                        tip.push_str(&format!("{}\n{}", link_back::shown(&self.s.map, l), crate::i18n::tr(how)));
                    }
                    resp.clone().on_hover_text_at_pointer(tip);
                }
            }
        }

        // Textfeld beim Bearbeiten
        let edit_bg = if t.dark { Color32::from_gray(30) } else { Color32::WHITE };
        // Schriftfarbe passend zum Feld, nicht zur Oberfläche (dunkle UI auf hellem Papier)
        let edit_fg = if t.dark { Color32::from_gray(235) } else { Color32::from_gray(20) };
        let mut finish: Option<bool> = None;
        let mut then_child = false;
        let menu_open = self.edit_menu.is_open();
        let mut field = None;
        let live = if self.edit.is_some() { self.spell_live() } else { None };
        if let Some(e) = &mut self.edit {
            if let Some(p) = layout.get(e.id) {
                let r = srect(&p.rect).expand(3.0);
                let r = Rect::from_min_size(r.min, vec2(r.width().max(140.0 * z), r.height()));
                let enter = !menu_open && ui.input_mut(|i| {
                    let mut hit = false;
                    i.events.retain(|ev| match ev {
                        egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift => {
                            hit = true;
                            false
                        }
                        _ => true,
                    });
                    hit
                });
                let tab = !menu_open && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
                let esc = !menu_open && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                let (fs, k) = fonts_rt::raster_size(ui.ctx(), draw::node_font(&self.s.map, e.id, p.depth) * z);
                let font = draw::with_node_font(&self.s.map, e.id, || FontId::new(fs, family(draw::is_bold(&self.s.map, e.id, p.depth))));
                let lettering = draw::node_lettering(&self.s.map, e.id, p.depth);
                // falsch geschriebene Wörter rot unterstreichen
                let plain = egui::TextFormat { font_id: font.clone(), color: edit_fg, extra_letter_spacing: lettering.spacing * fs, ..Default::default() };
                let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                    let job = match &live {
                        Some((lang, ignore)) => spell_ui::underline_format(buf.as_str(), plain.clone(), lang, ignore, wrap / k),
                        None => {
                            let mut job = egui::text::LayoutJob::single_section(buf.as_str().to_string(), plain.clone());
                            job.wrap.max_width = wrap / k;
                            job
                        }
                    };
                    let job = draw::with_caps(ui.ctx(), job, lettering.caps);
                    fonts_rt::scaled_galley(ui.fonts_mut(|f| f.layout_job(job)), k)
                };
                // der Text bleibt beim Öffnen stehen, wo er im Punkt steht; der Rahmen nimmt 1,5 ein
                let line = fs * k * 1.3;
                let start = draw::text_place(e.id).map_or(pos2(r.left() + 12.0 * z, r.center().y - line / 2.0), |t| t.min) - r.min - vec2(1.5, 1.5);
                let side = |v: f32, max: f32| v.clamp(2.0, (max / 2.0).clamp(2.0, 120.0)) as i8;
                let margin = egui::Margin { left: side(start.x, r.width()), top: side(start.y, 240.0), right: 2, bottom: 2 };
                let out = ui.put(
                    r,
                    egui::TextEdit::multiline(&mut e.text)
                        .id(writing::topic_field())
                        .font(font)
                        .text_color(edit_fg)
                        .layouter(&mut layouter)
                        .desired_width(r.width())
                        // sonst deckt das Feld bei kurzem Text die Punkte darunter zu
                        .desired_rows(1)
                        .frame(egui::Frame::new().fill(edit_bg).inner_margin(margin).stroke(Stroke::new(1.5, t.select)).corner_radius(CornerRadius::same(6))),
                )
                .accessible_name(crate::i18n::tr("Text"));
                if e.focus {
                    out.request_focus();
                    // egui merkt sich die Schreibmarke des Felds; sie stünde noch dort, wo sie im
                    // zuvor bearbeiteten Punkt war, und „Neu“ käme als „euN“ an
                    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), out.id).unwrap_or_default();
                    let end = e.text.chars().count();
                    let sel = self.edit_sel.take().unwrap_or(end..end);
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(sel.start), egui::text::CCursor::new(sel.end))));
                    state.store(ui.ctx(), out.id);
                    e.focus = false;
                }
                shortcuts::pick_sentence(ui, &out, &e.text);
                if enter || tab {
                    finish = Some(true);
                    then_child = tab;
                }
                if esc {
                    finish = Some(false);
                }
                field = Some(out);
            }
        }
        if let Some(out) = field {
            // auch wer woanders hinklickt, ist fertig; das Menü im Feld gehört aber dazu
            if !self.edit_menu(&out) && out.lost_focus() && finish.is_none() {
                finish = Some(true);
            }
        }
        self.finish_edit(finish, then_child);
        self.label_editor(ui, &layout, z, &srect, &t);
        self.scrollbars(ui, area, content);
        if self.minimap {
            let t2 = t.clone();
            self.minimap(ui, area, &layout, &t2);
        }
        self.last_layout = Some(resting);
        // inzwischen kann ein eben angelegter Punkt wieder weg sein; die Pfeiltasten suchen in dieser Anordnung
        self.sanitize_ids();
    }
}
