//! Präsentation mit Stift, Uhr und Lesbarkeit der Farben.

use super::*;

impl Mindfrei {
    // ---------- Präsentation ----------

    /// Werkzeugleiste und Zeichnen auf der Folie. Gibt `true` zurück, wenn ein Werkzeug den Klick
    /// verbraucht hat (dann blättert der Klick nicht weiter).
    pub(super) fn ink(&mut self, ui: &Ui, painter: &egui::Painter, resp: &egui::Response, slide: usize) -> bool {
        let ctx = ui.ctx().clone();
        let k = Tok::of(self.theme());
        // Tasten: L Laser, P Stift, M Marker, R Radierer, C Folie leeren, 0 ohne Werkzeug
        ctx.input_mut(|i| {
            for (key, tool) in [(Key::L, InkTool::Laser), (Key::P, InkTool::Pen), (Key::M, InkTool::Marker), (Key::R, InkTool::Eraser), (Key::Num0, InkTool::None)] {
                if i.consume_key(Modifiers::NONE, key) {
                    self.ink.tool = if self.ink.tool == tool { InkTool::None } else { tool };
                }
            }
            if i.consume_key(Modifiers::NONE, Key::C) {
                self.ink.strokes.remove(&slide);
            }
        });
        // Werkzeugleiste oben in der Mitte
        let tools = [(InkTool::None, "Zeiger", "0"), (InkTool::Laser, "Laserpointer", "L"), (InkTool::Pen, "Stift", "P"), (InkTool::Marker, "Marker", "M"), (InkTool::Eraser, "Radierer", "R")];
        let bw = 92.0;
        let bar = Rect::from_center_size(pos2(resp.rect.center().x, resp.rect.top() + 26.0), vec2(bw * (tools.len() as f32 + 1.0) + 12.0, 34.0));
        let over_bar = ctx.pointer_hover_pos().is_some_and(|p| bar.contains(p));
        let show_bar = over_bar || ctx.pointer_hover_pos().is_some_and(|p| p.y < resp.rect.top() + 70.0) || self.ink.tool != InkTool::None;
        let mut used = false;
        if show_bar {
            painter.rect_filled(bar, 8.0, k.card.gamma_multiply(0.95));
            painter.rect_stroke(bar, 8.0, Stroke::new(1.0, k.border), egui::StrokeKind::Inside);
            for (i, (tool, label, key)) in tools.iter().enumerate() {
                let r = Rect::from_min_size(pos2(bar.left() + 6.0 + i as f32 * bw, bar.top() + 4.0), vec2(bw - 4.0, 26.0));
                let on = self.ink.tool == *tool;
                let hit = ui.interact(r, ui.scope_id().with(("ink", i)), Sense::click());
                hit.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, crate::i18n::tr(label)));
                if on || hit.hovered() {
                    painter.rect_filled(r, 5.0, if on { k.accent_soft } else { k.hover });
                }
                painter.text(r.center(), Align2::CENTER_CENTER, format!("{} ({key})", crate::i18n::tr(label)), FontId::proportional(12.0), k.text);
                if hit.clicked() {
                    self.ink.tool = *tool;
                    used = true;
                }
            }
            let r = Rect::from_min_size(pos2(bar.left() + 6.0 + tools.len() as f32 * bw, bar.top() + 4.0), vec2(bw - 4.0, 26.0));
            let hit = ui.interact(r, ui.scope_id().with("ink-clear"), Sense::click());
            hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr("Leeren")));
            if hit.hovered() {
                painter.rect_filled(r, 5.0, k.hover);
            }
            painter.text(r.center(), Align2::CENTER_CENTER, format!("{} (C)", crate::i18n::tr("Leeren")), FontId::proportional(12.0), k.text);
            if hit.clicked() {
                self.ink.strokes.remove(&slide);
                used = true;
            }
        }
        let pointer = ctx.pointer_hover_pos().filter(|p| resp.rect.contains(*p) && !over_bar);
        let down = ctx.input(|i| i.pointer.primary_down());
        let now = ctx.input(|i| i.time);
        match self.ink.tool {
            InkTool::None => {}
            InkTool::Laser => {
                ctx.set_cursor_icon(egui::CursorIcon::None);
                if let Some(p) = pointer {
                    self.ink.trail.push((p, now));
                }
                self.ink.trail.retain(|(_, t)| now - *t < 0.35);
                for w in self.ink.trail.windows(2) {
                    let a = 1.0 - ((now - w[1].1) / 0.35) as f32;
                    painter.line_segment([w[0].0, w[1].0], Stroke::new(5.0 * a, Color32::from_rgba_unmultiplied(230, 30, 30, (160.0 * a) as u8)));
                }
                if let Some(p) = pointer {
                    painter.circle_filled(p, 9.0, Color32::from_rgba_unmultiplied(255, 40, 40, 70));
                    painter.circle_filled(p, 5.0, Color32::from_rgb(235, 25, 25));
                }
                ctx.request_repaint();
                used = true;
            }
            InkTool::Pen | InkTool::Marker => {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                if let (true, Some(p)) = (down, pointer) {
                    if self.ink.current.last().is_none_or(|q| q.distance(p) > 1.0) {
                        self.ink.current.push(p);
                    }
                } else if !self.ink.current.is_empty() {
                    let pts = std::mem::take(&mut self.ink.current);
                    let (col, w) = if self.ink.tool == InkTool::Pen { (Color32::from_rgb(200, 30, 40), 3.0) } else { (Color32::from_rgba_unmultiplied(255, 210, 0, 110), 18.0) };
                    self.ink.strokes.entry(slide).or_default().push(Stroke2 { pts, col, w });
                }
                used = true;
            }
            InkTool::Eraser => {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                if let (true, Some(p)) = (down, pointer) {
                    if let Some(v) = self.ink.strokes.get_mut(&slide) {
                        v.retain(|s| !s.pts.iter().any(|q| q.distance(p) < 14.0));
                    }
                }
                if let Some(p) = pointer {
                    painter.circle_stroke(p, 14.0, Stroke::new(1.5, k.dim));
                }
                used = true;
            }
        }
        // gespeicherte Striche dieser Folie und der Strich, der gerade entsteht
        let current = (self.ink.tool == InkTool::Pen).then_some((Color32::from_rgb(200, 30, 40), 3.0)).or((self.ink.tool == InkTool::Marker).then_some((Color32::from_rgba_unmultiplied(255, 210, 0, 110), 18.0)));
        for s in self.ink.strokes.get(&slide).into_iter().flatten() {
            painter.add(egui::Shape::line(s.pts.clone(), Stroke::new(s.w, s.col)));
        }
        if let (Some((col, w)), true) = (current, self.ink.current.len() > 1) {
            painter.add(egui::Shape::line(self.ink.current.clone(), Stroke::new(w, col)));
        }
        used
    }

    /// Zeitnehmer unten links: Dauer seit Beginn der Präsentation.
    pub(super) fn present_clock(&self, painter: &egui::Painter, area: Rect, k: &Tok) {
        let now = painter.ctx().input(|i| i.time);
        let secs = (now - self.present_t0).max(0.0) as u64;
        let text = if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{:02}:{:02}", secs / 60, secs % 60) };
        painter.text(area.left_bottom() + vec2(24.0, -20.0), Align2::LEFT_BOTTOM, format!("⏱ {text}"), FontId::proportional(13.0), k.dim);
        painter.ctx().request_repaint_after(std::time::Duration::from_millis(500));
    }

    /// Präsentation „Ast für Ast“: die ganze Map bleibt an ihrem Platz, jeder Schritt zeigt den nächsten Punkt.
    pub(super) fn presentation_traverse(&mut self, ui: &mut Ui) {
        let Some(mut step) = self.present else { return };
        let ctx = ui.ctx().clone();
        let root = self.view_root.unwrap_or(self.s.map.root);
        let order = mindfrei_core::slides::traverse(&self.s.map, root);
        let (next, prev, esc, all) = ctx.input_mut(|i| {
            let n = i.consume_key(Modifiers::NONE, Key::ArrowRight) || i.consume_key(Modifiers::NONE, Key::Space) || i.consume_key(Modifiers::NONE, Key::PageDown) || i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::ArrowDown);
            let p = i.consume_key(Modifiers::NONE, Key::ArrowLeft) || i.consume_key(Modifiers::NONE, Key::PageUp) || i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::NONE, Key::Backspace);
            let e = i.consume_key(Modifiers::NONE, Key::Escape);
            let a = i.consume_key(Modifiers::NONE, Key::End);
            (n, p, e, a)
        });
        let t = self.view_theme();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);
        let inking = self.ink.tool != InkTool::None;
        if next || (resp.clicked() && !inking) {
            step += 1;
        }
        if prev || (resp.secondary_clicked() && !inking) {
            step = step.saturating_sub(1);
        }
        if all {
            step = order.len().saturating_sub(1);
        }
        if esc && inking {
            self.ink.tool = InkTool::None;
        } else if esc || step >= order.len() {
            self.present = None;
            self.present_traverse = false;
            self.ink = Ink::default();
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            return;
        }
        self.present = Some(step);
        let shown: std::collections::HashSet<NodeId> = order[..=step].iter().copied().collect();
        let cur = order[step];
        let (lines, full) = self.cached_layout(&painter, root);
        let layout = full.only(&self.s.map, &|id| shown.contains(&id));
        // ganze Map einpassen, damit nichts springt
        let b = full.bounds;
        let z = ((area.width() - 160.0) / b.w.max(1.0)).min((area.height() - 160.0) / b.h.max(1.0)).clamp(0.2, 2.2);
        let origin = area.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * z;
        let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
        let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
        let hits = std::collections::HashSet::new();
        // der neue Punkt blendet ein, alles andere steht schon
        let just = std::collections::HashSet::from([cur]);
        let shown = motion::since(&ctx, egui::Id::unique("pj_present_step"), &step, motion::LONG);
        let scene = Scene {
            map: &self.s.map,
            layout: &layout,
            theme: &t,
            lines: &lines_fn,
            text_w: &tw,
            z,
            origin,
            selected: None,
            multi: &hits,
            images: &self.images,
            clip: None,
            hits: &hits,
            sel_arrow: None,
            hover: None,
            ui: false,
            show: draw::Show { part: draw::Part::Without(&just), ..Default::default() },
        };
        scene.draw(&mut draw::EguiImagePen { painter: &painter, images: &self.images });
        let mut soft = painter.clone();
        soft.multiply_opacity(shown);
        Scene { show: draw::Show { part: draw::Part::Just(&just), ..Default::default() }, ..scene }.draw(&mut draw::EguiImagePen { painter: &soft, images: &self.images });
        let k = Tok::of(&t);
        // der eben gezeigte Punkt ist hervorgehoben
        if let Some(p) = layout.get(cur) {
            let r = Rect::from_min_size(origin + vec2(p.rect.x, p.rect.y) * z, vec2(p.rect.w, p.rect.h) * z).expand(5.0);
            painter.rect_stroke(r, 8.0, Stroke::new(2.5, k.accent), egui::StrokeKind::Outside);
        }
        painter.text(
            area.right_bottom() - vec2(24.0, 20.0),
            Align2::RIGHT_BOTTOM,
            crate::i18n::trf("{} / {}   ·   Pfeiltasten blättern, Ende zeigt alles, Esc beendet", &[&(step + 1), &order.len()]),
            FontId::proportional(13.0),
            k.dim,
        );
        let w = area.width() * (step + 1) as f32 / order.len() as f32;
        painter.rect_filled(Rect::from_min_size(area.left_bottom() - vec2(0.0, 4.0), vec2(w, 4.0)), 0.0, k.accent);
        self.present_clock(&painter, area, &k);
        self.ink(ui, &painter, &resp, step);
    }

    /// Klappt den Ast einer Folie bis zu ihrer Tiefe auf; gibt den vorigen Zustand zurück.
    pub(in crate::app) fn unfold_slide(&mut self, root: NodeId, levels: Option<u32>) -> Vec<(NodeId, bool)> {
        let mut v = Vec::new();
        let mut st = vec![(root, 0u32)];
        while let Some((n, d)) = st.pop() {
            v.push((n, self.s.map.nodes[n].folded));
            self.s.map.nodes[n].folded = levels.is_some_and(|l| d >= l) && !self.s.map.nodes[n].children.is_empty();
            if levels.is_none_or(|l| d < l) {
                st.extend(self.s.map.nodes[n].children.iter().map(|&c| (c, d + 1)));
            }
        }
        v
    }

    pub(in crate::app) fn presentation(&mut self, ui: &mut Ui) {
        if self.present_traverse {
            return self.presentation_traverse(ui);
        }
        let Some(mut slide) = self.present else { return };
        let ctx = ui.ctx().clone();
        let slides = mindfrei_core::slides::shown(&self.s.map);
        let own = !mindfrei_core::slides::slides(&self.s.map).is_empty();
        let (next, prev, esc) = ctx.input_mut(|i| {
            let n = i.consume_key(Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(Modifiers::NONE, Key::Space)
                || i.consume_key(Modifiers::NONE, Key::PageDown)
                || i.consume_key(Modifiers::NONE, Key::Enter)
                || i.consume_key(Modifiers::NONE, Key::ArrowDown);
            let p = i.consume_key(Modifiers::NONE, Key::ArrowLeft) || i.consume_key(Modifiers::NONE, Key::PageUp) || i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::NONE, Key::Backspace);
            let e = i.consume_key(Modifiers::NONE, Key::Escape);
            (n, p, e)
        });
        let t = self.view_theme();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);
        // Zeichnen erst nach der Folie (darüber); ein Werkzeug verbraucht Klicks
        let inking = self.ink.tool != InkTool::None;
        if next || (resp.clicked() && !inking) {
            slide += 1;
        }
        if prev || (resp.secondary_clicked() && !inking) {
            slide = slide.saturating_sub(1);
        }
        if esc && inking {
            // Esc legt zuerst das Werkzeug weg
            self.ink.tool = InkTool::None;
        } else if esc || slide >= slides.len() {
            self.present = None;
            self.ink = Ink::default();
            // aus dem Zen-Modus gestartet: dort bleibt das Vollbild
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            return;
        }
        self.present = Some(slide);
        let root = slides[slide].node;
        let levels = slides[slide].levels;
        // auf der Folie ausgeklappt zeigen (bis zur Tiefe der Folie); die automatische
        // Übersicht zeigt die Map, wie sie ist
        let saved_view = self.view_root;
        self.view_root = Some(root);
        let saved_fold: Vec<(NodeId, bool)> = if slide > 0 || own {
            self.unfold_slide(root, levels)
        } else {
            Vec::new()
        };
        let (lines, layout) = self.cached_layout(&painter, root);
        let b = layout.bounds;
        let z = ((area.width() - 160.0) / b.w.max(1.0)).min((area.height() - 160.0) / b.h.max(1.0)).clamp(0.2, 2.2);
        let origin = area.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * z;
        let lines_fn = |id: NodeId| lines.get(&id).cloned().unwrap_or_default();
        let tw = |s: &str, size: f32, bold: bool| fonts_rt::text_width(&painter, s, size, bold);
        let hits = std::collections::HashSet::new();
        // Übergang „Einblenden“: die Folie erscheint weich und wächst das letzte Stück
        let shown = motion::since(&ctx, egui::Id::unique("pj_present_slide"), &slide, motion::LONG);
        let (z, origin) = (z * (0.97 + 0.03 * shown), area.center() - (area.center() - origin) * (0.97 + 0.03 * shown));
        let mut soft = painter.clone();
        soft.multiply_opacity(shown);
        Scene {
            map: &self.s.map,
            layout: &layout,
            theme: &t,
            lines: &lines_fn,
            text_w: &tw,
            z,
            origin,
            selected: None,
            multi: &hits,
            images: &self.images,
            clip: None,
            hits: &hits,
            sel_arrow: None,
            hover: None,
            ui: false,
            show: Default::default(),
        }
        .draw(&mut draw::EguiImagePen { painter: &soft, images: &self.images });
        for (n, f) in saved_fold {
            self.s.map.nodes[n].folded = f;
        }
        self.view_root = saved_view;
        let k = Tok::of(&t);
        // eigener Folientitel oben, wenn er vom Text des Themas abweicht
        let head = &slides[slide].title;
        if own && head.trim() != self.s.map.nodes[root].text.split_whitespace().collect::<Vec<_>>().join(" ") {
            painter.text(area.center_top() + vec2(0.0, 44.0), Align2::CENTER_CENTER, head, FontId::proportional(30.0), k.text);
        }
        painter.text(
            area.right_bottom() - vec2(24.0, 20.0),
            Align2::RIGHT_BOTTOM,
            crate::i18n::trf("{} / {}   ·   Pfeiltasten blättern, Esc beendet", &[&(slide + 1), &slides.len()]),
            FontId::proportional(13.0),
            k.dim,
        );
        // Fortschrittsbalken
        let w = area.width() * (slide + 1) as f32 / slides.len() as f32;
        painter.rect_filled(Rect::from_min_size(area.left_bottom() - vec2(0.0, 4.0), vec2(w, 4.0)), 0.0, k.accent);
        self.present_clock(&painter, area, &k);
        self.ink(ui, &painter, &resp, slide);
    }
}

/// Werkzeug zum Zeigen und Zeichnen in der Präsentation
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum InkTool {
    #[default]
    None,
    Laser,
    Pen,
    Marker,
    Eraser,
}

/// Ein gezeichneter Strich auf einer Folie
#[derive(Clone)]
pub struct Stroke2 {
    pub(super) pts: Vec<Pos2>,
    pub(super) col: Color32,
    pub(super) w: f32,
}

/// Zeichnungen der laufenden Präsentation (nur für diese Vorführung, nicht in der Datei)
#[derive(Default)]
pub struct Ink {
    pub(in crate::app) tool: InkTool,
    pub(super) strokes: std::collections::HashMap<usize, Vec<Stroke2>>,
    pub(super) current: Vec<Pos2>,
    pub(super) trail: Vec<(Pos2, f64)>,
}

/// Tag-Nummer → (Jahr, Monat, Tag)
/// Relative Helligkeit nach WCAG (0 = schwarz, 1 = weiß).
pub(super) fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// Kontrastverhältnis zweier Farben nach WCAG (1 bis 21).
pub(in crate::app) fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Farbe so weit aufhellen bzw. abdunkeln, dass sie sich vom Hintergrund abhebt (Kontrast ≥ 4,5),
/// der Farbton bleibt erkennbar.
pub(in crate::app) fn legible(c: Color32, bg: Color32) -> Color32 {
    let target = if luminance(bg) < 0.18 { Color32::WHITE } else { Color32::BLACK };
    let mut f = 0.0;
    let mut out = c;
    while contrast(out, bg) < 4.5 && f < 1.0 {
        f += 0.05;
        out = draw::mix(c, target, f);
    }
    out
}
