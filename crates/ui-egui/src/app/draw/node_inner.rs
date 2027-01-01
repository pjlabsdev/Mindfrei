//! Inhalt eines Punkts: Text, Symbole, Bilder, Tabellen.

use super::*;
use super::node_effects::{Body, Veil};

/// Auswahlrahmen um einen Punkt: Rechteck und Rundung.
pub fn ring(p: &Placed, r: Rect) -> (Rect, f32) {
    (r.expand(5.0), if p.depth == 0 { super::node_shape::capsule_radius(r, 0, r.height() / p.rect.h.max(1.0)) + 4.0 } else { 10.0 })
}

impl Scene<'_> {
    pub(super) fn node_inner(&self, pen: &mut dyn Pen, p: &Placed) {
        let map = self.map;
        let t = self.theme;
        let z = self.z;
        let n = &map.nodes[p.id];
        let r = self.r(&p.rect);
        let col = branch_color(map, t, p.id);
        let d = p.depth;
        let bold = is_bold(map, p.id, d);
        let fs = node_font(map, p.id, d);
        let free = p.dir == Dir::Free;

        if self.hits.contains(&p.id) {
            pen.rect(r.expand(4.0 * z), 8.0 * z, t.search.gamma_multiply(0.7), None);
        }
        // „Keine Farbe“: keine Füllung, nur der Umriss bleibt sichtbar
        let no_fill = crate::theme::is_no_color(n.background.as_deref());
        let (corner, outline) = self.node_outline(p, r);
        let body = Body { rect: r, corner, outline };
        let unfilled = self.own_fill(p).is_none() && self.unfilled(p);
        body.effects(pen, n, z, t, col, map.style.hand_drawn);
        if (no_fill || unfilled) && !map.style.hand_drawn {
            body.clear(pen, n, t.background);
        }
        let veil = Veil::of(n);
        let (text_col, base) = veil.paint(pen, t.background, |pen| self.node_shape(pen, p, r));
        // im handgezeichneten Stil ist die Füllung schraffiert und deckt nicht
        body.pattern(pen, n, z, text_col, base.filter(|_| !map.style.hand_drawn));
        if !map.style.hand_drawn {
            veil.outline(pen, n, |pen| self.node_shape(pen, p, r));
        }
        body.border(pen, n, z, col);
        // Mindmap ohne Vorlage: Auf hellem wie dunklem Papier darf die eigene Schriftfarbe nicht
        // verschwinden. Mit Vorlage ist das Papier immer gleich, da gilt die gewählte Farbe.
        let on_paper = unfilled && map.style.design.is_none() && map.style.theme.is_none();
        let text_col = n.text_color.as_deref().and_then(parse_hex).map_or(text_col, |c| {
            if on_paper && mindfrei_core::edraw::mode::contrast(c, t.background) < 2.0 { text_col } else { c }
        });
        if !n.text.trim().is_empty() {
            super::saw(Seen { id: p.id, text: text_col, ground: base.unwrap_or(t.background), pt: fs, bold });
        }
        let marks = self.marks(p.id);
        if let Some(m) = &marks {
            self.change_bar(pen, m, p, r);
        }
        let hand = super::changes::Hand { size: fs, bold, italic: n.italic, color: text_col, ground: base.unwrap_or(t.background) };
        // Formen mit Rand um den Text (Raute, Ellipse …): Inhalt im inneren Rechteck
        let outer = r;
        let framed = frame_shape(map, p.id, d);
        let r = shape_inner(framed, r);
        // Inhalt: Bild, Symbole, Text, Marker
        let pad = node_pad(map, p.id, d) * z;
        let mut img_h = 0.0;
        let mut r = r;
        let mut side_img = false;
        if let (Some(key), Some((iw, ih))) = (n.image.as_deref(), image_box(map, p.id, self.images)) {
            let size = vec2(iw, ih) * z;
            let ir = match mindfrei_core::imaging::position(n) {
                "left" => Rect::from_min_size(pos2(r.left() + pad.x, r.center().y - size.y / 2.0), size),
                "right" => Rect::from_min_size(pos2(r.right() - pad.x - size.x, r.center().y - size.y / 2.0), size),
                "bottom" => Rect::from_center_size(pos2(r.center().x, r.bottom() - pad.y - size.y / 2.0), size),
                _ => Rect::from_center_size(pos2(r.center().x, r.top() + pad.y + size.y / 2.0), size),
            };
            let alt = mindfrei_core::imaging::alt(n);
            #[cfg(not(target_arch = "wasm32"))]
            let mut paused = None;
            if !alt.is_empty() {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let (mark, n) = crate::app::pdf_tags::figure(alt);
                    pen.raw(&mark);
                    paused = n;
                }
                pen.alt_begin(alt);
            }
            if let Some(name) = key.strip_prefix("clip:") {
                clipart(pen, ir, name, col, t.dark);
            } else {
                node_image(pen, ir, key, n, z);
            }
            if !alt.is_empty() {
                pen.alt_end();
                #[cfg(not(target_arch = "wasm32"))]
                pen.raw(&crate::app::pdf_tags::resume(paused));
            }
            if self.ui {
                ICON_HITS.with(|h| h.borrow_mut().push((ir, p.id, IMAGE_MARK.to_string())));
            }
            // Text und Symbole kommen in den Rest des Punkts
            match mindfrei_core::imaging::position(n) {
                "left" => {
                    r.min.x += size.x + 8.0 * z;
                    side_img = true;
                }
                "right" => {
                    r.max.x -= size.x + 8.0 * z;
                    side_img = true;
                }
                "bottom" => r.max.y -= size.y + 6.0 * z,
                _ => img_h = (ih + 6.0) * z,
            }
        }
        let no_text = n.text.trim().is_empty() && (n.formula.is_some() || n.table.is_some() || n.image.is_some());
        let lines = if no_text { Default::default() } else { (self.lines)(p.id) };
        let lh = fs * 1.3 * z * mindfrei_core::look::line_spacing(n);
        let icons = icons_of(map, p.id);
        let icons_w = icons_width(icons.len()) * z;
        let lettering = node_lettering(map, p.id, d);
        let spaced = Spaced::new(lettering);
        let tw = lines.iter().map(|l| (self.text_w)(l, fs, bold)).fold(0.0f32, f32::max) * z;
        drop(spaced);
        let markers = markers_w(n) * z;
        let cw = icons_w + tw + markers;
        let centered = d <= 1 || free || matches!(p.dir, Dir::Down | Dir::Up | Dir::Spine);
        let x0 = if centered {
            r.center().x - cw / 2.0
        } else if p.dir == Dir::Left {
            r.right() - pad.x - cw
        } else {
            r.left() + pad.x
        };
        // neben einem Bild steht der Text senkrecht in der Mitte
        // in Formen wie dem Kreis steht reiner Text senkrecht in der Mitte
        let only_text = framed.is_some() && img_h == 0.0 && n.formula.is_none() && n.table.is_none() && n.tags().is_empty() && info_line(map, p.id).is_none();
        let top = if side_img || only_text { (r.center().y - lines.len().max(1) as f32 * lh / 2.0).max(r.top() + pad.y) } else { r.top() + pad.y + img_h };
        for (i, ic) in icons.iter().enumerate() {
            let at = pos2(x0 + (i as f32 + 0.5) * ICON * z - 0.5 * z, top + lh / 2.0);
            paint_icon(pen, ic, at, 15.0 * z);
            if self.ui {
                ICON_HITS.with(|h| h.borrow_mut().push((Rect::from_center_size(at, vec2(15.0, 15.0) * z), p.id, ic.clone())));
            }
        }
        let tx = x0 + icons_w;
        let mut y = top;
        let line_kind = mindfrei_core::look::underline(n);
        let spaced = Spaced::new(lettering);
        let align = match n.align.as_deref() {
            Some("left") => 0,
            Some("center") => 1,
            Some("right") => 2,
            _ if centered => 1,
            _ => 0,
        };
        for (i, l) in lines.iter().enumerate() {
            let lw = (self.text_w)(l, fs, bold) * z;
            let lx = match align {
                1 => tx + (tw - lw) / 2.0,
                2 => tx + tw - lw,
                _ => tx,
            };
            if self.ui {
                super::text_hits::add(Rect::from_min_size(pos2(lx, y), vec2(lw, lh)), p.id, &lines, i);
            }
            let (pos, anchor) = match align {
                // Programme zählen den Abstand hinter dem letzten Zeichen verschieden und messen Kapitälchen selbst: von links setzen
                _ if lettering != Lettering::default() => (pos2(lx, y), Align2::LEFT_TOP),
                1 => (pos2(tx + tw / 2.0, y), Align2::CENTER_TOP),
                2 => (pos2(tx + tw, y), Align2::RIGHT_TOP),
                _ => (pos2(tx, y), Align2::LEFT_TOP),
            };
            if let Some(m) = &marks {
                self.marked_line(pen, m, &lines, i, pos2(lx, y), &hand);
            } else if n.italic {
                pen.text_italic(pos, anchor, l, fs * z, bold, text_col);
            } else {
                pen.text(pos, anchor, l, fs * z, bold, text_col);
            }
            if let Some(u) = line_kind {
                let uy = y + fs * z * 1.12;
                let spans = if u == mindfrei_core::look::Underline::Words { word_spans(l, &|s| (self.text_w)(s, fs, bold) * z) } else { vec![(0.0, lw)] };
                for (a, b) in spans {
                    paint_underline(pen, u, (lx + a, lx + b), uy, fs * z, text_col);
                }
            }
            if let Some(s) = mindfrei_core::look::strike(n) {
                paint_strike(pen, s, (lx, lx + lw), y, fs * z, text_col);
            }
            y += lh;
        }
        drop(spaced);
        // Formel unter dem Text
        if let Some(fb) = formula_box(map, p.id, d, self.text_w) {
            let fx = if centered { r.center().x - fb.w * z / 2.0 } else if p.dir == Dir::Left { r.right() - pad.x - fb.w * z } else { r.left() + pad.x };
            let base = y + (fb.asc + 3.0) * z;
            paint_formula(pen, &fb, fx, base, z, text_col);
            y += (fb.asc + fb.desc + 6.0) * z;
        }
        // Tabelle unter Text und Formel
        if let Some(g) = TableGrid::of(map, p.id, self.text_w) {
            use mindfrei_core::table::HAlign;
            let (w, h) = g.size();
            let auto = if centered { HAlign::Center } else if p.dir == Dir::Left { HAlign::Right } else { HAlign::Left };
            let tx0 = match g.fmt.align.unwrap_or(auto) {
                HAlign::Center => r.center().x - w * z / 2.0,
                HAlign::Right => r.right() - pad.x - w * z,
                HAlign::Left => r.left() + pad.x,
            };
            let ink = TableInk {
                text: text_col,
                grid: if d <= 1 || free { text_col.gamma_multiply(0.6) } else { col },
                ground: if d <= 1 || free { Color32::from_white_alpha(40) } else { t.background },
            };
            let o = pos2(tx0, y + 3.0 * z);
            paint_table(pen, &g, o, z, &ink, p.id, self.text_w);
            if super::watching() {
                g.saw_cells(p.id, &ink, base.unwrap_or(t.background));
            }
            if self.ui {
                TABLE_HITS.with(|x| x.borrow_mut().push(TableHit { id: p.id, origin: o, z, grid: g, text: ink.text, ground: ink.ground }));
            }
            y += (h + 6.0) * z;
        }
        let mut mx = tx + tw + 10.0 * z;
        let mark_col = if d <= 1 || free { text_col.gamma_multiply(0.85) } else { col };
        let my = top + lh / 2.0;
        if !n.note.is_empty() {
            for k in 0..3 {
                let yy = my - 3.0 * z + k as f32 * 3.0 * z;
                pen.polyline(&[pos2(mx - 4.0 * z, yy), pos2(mx + 4.0 * z, yy)], 1.2 * z.sqrt(), mark_col, false);
            }
            mx += 14.0 * z;
        }
        if n.link.is_some() {
            if self.ui {
                // etwas größer als das Zeichen, damit es leicht zu treffen ist
                ICON_HITS.with(|h| h.borrow_mut().push((Rect::from_center_size(pos2(mx + 2.0 * z, my), vec2(LINK_W, 20.0) * z), p.id, LINK_MARK.to_string())));
            }
            let link_col = if d <= 1 || free { text_col } else { t.link };
            for line in link_glyph(pos2(mx + 2.0 * z, my), 15.0 * z) {
                pen.polyline(&line, 1.5 * z, link_col, false);
            }
            mx += LINK_W * z;
        }
        if n.has_comments() {
            let b = Rect::from_center_size(pos2(mx, my - 1.0 * z), vec2(11.0, 8.0) * z);
            if self.ui {
                ICON_HITS.with(|h| h.borrow_mut().push((Rect::from_center_size(pos2(mx, my), vec2(15.0, 18.0) * z), p.id, COMMENT_MARK.to_string())));
            }
            if map.threads(p.id).iter().all(|t| t.resolved()) {
                // alles aufgelöst: nur noch der Umriss mit einem Haken
                pen.rect(b, 2.5 * z, Color32::TRANSPARENT, Some((1.0 * z.sqrt(), mark_col)));
                pen.polyline(&[b.center() + vec2(-2.5, 0.0) * z, b.center() + vec2(-0.8, 1.7) * z, b.center() + vec2(2.6, -1.8) * z], 1.0 * z.sqrt(), mark_col, false);
            } else {
                pen.rect(b, 2.5 * z, mark_col, None);
                pen.polygon(&[b.left_bottom() + vec2(2.0 * z, -0.5), b.left_bottom() + vec2(6.0 * z, -0.5), b.left_bottom() + vec2(2.5 * z, 3.5 * z)], mark_col);
            }
            mx += 15.0 * z;
        }
        if n.prop(crate::model::P_ATTACH).is_some() {
            // Büroklammer
            let k = z;
            pen.polyline(&[pos2(mx - 2.0 * k, my + 4.0 * k), pos2(mx - 2.0 * k, my - 3.0 * k), pos2(mx, my - 5.0 * k), pos2(mx + 2.0 * k, my - 3.0 * k), pos2(mx + 2.0 * k, my + 3.0 * k), pos2(mx + 0.5 * k, my + 4.5 * k), pos2(mx - 0.5 * k, my + 3.0 * k), pos2(mx - 0.5 * k, my - 2.0 * k)], 1.1 * z.sqrt(), mark_col, false);
            mx += 13.0 * z;
        }
        if n.locked() {
            // Schloss
            let b = Rect::from_center_size(pos2(mx, my + 1.5 * z), vec2(8.0, 6.0) * z);
            pen.rect(b, 1.0 * z, mark_col, None);
            pen.polyline(&[b.left_top() + vec2(1.5 * z, 0.0), pos2(b.left() + 1.5 * z, b.top() - 2.5 * z), pos2(b.center().x, b.top() - 4.0 * z), pos2(b.right() - 1.5 * z, b.top() - 2.5 * z), b.right_top() - vec2(1.5 * z, 0.0)], 1.2 * z.sqrt(), mark_col, false);
            mx += 13.0 * z;
        }
        if n.prop(crate::model::P_REMIND).is_some() {
            // Glocke
            let k = z;
            let bell = [pos2(mx - 4.0 * k, my + 3.0 * k), pos2(mx - 3.0 * k, my + 1.5 * k), pos2(mx - 3.0 * k, my - 1.5 * k), pos2(mx - 1.5 * k, my - 3.5 * k), pos2(mx, my - 4.0 * k), pos2(mx + 1.5 * k, my - 3.5 * k), pos2(mx + 3.0 * k, my - 1.5 * k), pos2(mx + 3.0 * k, my + 1.5 * k), pos2(mx + 4.0 * k, my + 3.0 * k)];
            pen.polygon(&bell, mark_col);
            pen.circle(pos2(mx, my + 4.2 * k), 1.2 * k, mark_col, None);
        }

        // darunter Tags und Aufgabe
        for (i, row) in rows_under(map, p.id, d, self.text_w).into_iter().enumerate() {
            let w2 = row_width(&row) * z;
            let mut x = if centered {
                r.center().x - w2 / 2.0
            } else if p.dir == Dir::Left {
                r.right() - pad.x - w2
            } else {
                r.left() + pad.x
            };
            let y2 = y + (2.0 + i as f32 * ROW2) * z;
            let sub = if d <= 1 || free { text_col.gamma_multiply(0.9) } else { t.muted };
            for it in row {
                match &it {
                    Under::Tag(tg, w) => {
                        let pr = Rect::from_min_size(pos2(x, y2), vec2((w - 4.0) * z, 15.0 * z));
                        let fill = if d <= 1 || free { Color32::from_white_alpha(70) } else { mix(t.background, col, 0.22) };
                        pen.rect(pr, 7.5 * z, fill, None);
                        pen.text(pr.center(), Align2::CENTER_CENTER, tg, 11.0 * z, false, if d <= 1 || free { text_col } else { t.text });
                    }
                    Under::Info(tl, _) => pen.text(pos2(x, y2 + 1.0 * z), Align2::LEFT_TOP, tl, 11.5 * z, false, sub),
                }
                x += it.width() * z;
            }
        }

        if !self.ui {
            return;
        }
        // Einklapp-Knopf
        if !n.children.is_empty() && p.id != self.layout.root {
            let c = fold_button_pos(p, r, &map.style);
            if n.folded {
                pen.circle(c, 9.0 * z.sqrt(), col, None);
                pen.text(c, Align2::CENTER_CENTER, &n.children.len().to_string(), 10.0 * z.sqrt(), true, Color32::WHITE);
            } else if self.hover.is_some_and(|h| r.expand(14.0).contains(h)) {
                pen.circle(c, 7.0 * z.sqrt(), t.background, Some((1.3, col)));
                pen.polyline(&[c - vec2(3.5, 0.0) * z.sqrt(), c + vec2(3.5, 0.0) * z.sqrt()], 1.3, col, false);
            }
        }
        if (self.selected == Some(p.id) && self.show.no_ring != Some(p.id)) || self.multi.contains(&p.id) {
            pen.fade(1.0);
            let (r, rad) = ring(p, outer);
            pen.rect(r, rad, Color32::TRANSPARENT, Some((2.0, t.select)));
        }
    }
}
