//! Inhalt eines Punkts: Text, Symbole, Bilder, Tabellen.

use super::*;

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
        let shape = map.style.shape;
        let free = p.dir == Dir::Free;

        if self.hits.contains(&p.id) {
            pen.rect(r.expand(4.0 * z), 8.0 * z, t.search.gamma_multiply(0.7), None);
        }
        // „Keine Farbe“: keine Füllung, nur der Umriss bleibt sichtbar
        let no_fill = crate::theme::is_no_color(n.background.as_deref());
        let bg = if no_fill { None } else { n.background.as_deref().and_then(parse_hex) };
        let plain_text = if n.link.is_some() { t.link } else { t.text };
        let own_shape = node_shape(self.map, n);
        let outline = own_shape.and_then(|k| shape_outline(k, r));
        let corner = if d == 0 { (r.height() / 2.0).min(120.0) } else if own_shape == Some("sticky") { 2.0 * z } else { 8.0 * z };
        if n.prop(crate::model::P_SHADOW) == Some("true") {
            let sh = Color32::from_black_alpha(if t.dark { 90 } else { 45 });
            let off = vec2(3.0, 4.0) * z;
            match (&outline, own_shape) {
                (Some(pts), Some(k)) if convex(k) => pen.polygon(&pts.iter().map(|q| *q + off).collect::<Vec<_>>(), sh),
                (Some(_), _) => pen.rect(r.translate(off).shrink(4.0 * z), r.height() / 2.0, sh, None),
                _ => pen.rect(r.translate(off), corner, sh, None),
            }
        }
        let own = own_shape.filter(|_| d > 0 || outline.is_some()).map(|k| {
            // eigene Form: Füllung wie Hauptthemen (bzw. Hintergrundfarbe), Rand in Astfarbe
            let fill = if no_fill { Color32::TRANSPARENT } else { bg.unwrap_or(if d <= 1 || free { col } else { mix(t.background, col, if t.dark { 0.22 } else { 0.12 }) }) };
            let lw = 1.6 * z.sqrt();
            match (&outline, k) {
                (Some(pts), k) => {
                    if convex(k) {
                        pen.polygon(pts, fill);
                    } else if fill.a() > 0 {
                        pen.fill_shape(pts, fill);
                    }
                    let mut ring = pts.clone();
                    ring.push(pts[0]);
                    pen.polyline(&ring, lw, col, false);
                    if k == "cylinder" {
                        pen.polyline(&cylinder_rim(r), lw, col, false);
                    }
                }
                (None, "underline") => pen.polyline(&[r.left_bottom(), r.right_bottom()], 2.0 * z.sqrt(), col, false),
                (None, "plain") => {}
                (None, "capsule") => pen.rect(r, r.height() / 2.0, fill, Some((lw, col))),
                (None, "rect") => pen.rect(r, 1.5 * z, fill, Some((lw, col))),
                (None, "sticky") => {
                    pen.rect(r, 2.0 * z, fill, None);
                    let f = 14.0 * z;
                    pen.polygon(&[r.right_bottom() - vec2(f, 0.0), r.right_bottom() - vec2(0.0, f), r.right_bottom() - vec2(f, f)], mix(fill, Color32::BLACK, 0.18));
                }
                _ => pen.rect(r, 7.0 * z, fill, Some((lw, col))),
            }
            if fill.a() == 0 { plain_text } else { on(fill) }
        });
        let text_col = if let Some(c) = own {
            c
        } else if let Some(c) = self.design_node(pen, p, r, bg, no_fill) {
            c
        } else if d == 0 {
            let radius = (r.height() / 2.0).min(120.0);
            if no_fill {
                pen.rect(r, radius, Color32::TRANSPARENT, Some((2.0 * z.sqrt(), t.root_fill)));
                plain_text
            } else {
                let fill = bg.unwrap_or(t.root_fill);
                pen.rect(r, radius, fill, None);
                if bg.is_some() { on(fill) } else { t.root_text }
            }
        } else if d == 1 || free {
            if no_fill || (bg.is_none() && branch_uncolored(map, p.id)) {
                pen.rect(r, 9.0 * z, Color32::TRANSPARENT, Some((1.6 * z.sqrt(), col)));
                plain_text
            } else {
                let fill = bg.unwrap_or(col);
                pen.rect(r, 9.0 * z, fill, None);
                if bg.is_none() {
                    pen.polyline(&[r.left_bottom() + vec2(6.0 * z, 1.5 * z), r.right_bottom() + vec2(-6.0 * z, 1.5 * z)], 2.0 * z, col.gamma_multiply(0.45), false);
                }
                on(fill)
            }
        } else {
            let tint = mix(t.background, col, if t.dark { 0.22 } else { 0.12 });
            let fill = if no_fill { Color32::TRANSPARENT } else { bg.unwrap_or(tint) };
            let lw = (if d == 2 { 2.0 } else { 1.4 }) * z.sqrt();
            match shape {
                Shape::Underline => {
                    if let Some(b) = bg {
                        pen.rect(r, 4.0 * z, b, None);
                    }
                    pen.polyline(&[r.left_bottom(), r.right_bottom()], (if d == 2 { 2.2 } else { 1.4 }) * z.sqrt(), col, false);
                }
                Shape::Rounded => pen.rect(r, 7.0 * z, fill, Some((lw, col))),
                Shape::Rect => pen.rect(r, 1.5 * z, fill, Some((lw, col))),
                Shape::Capsule => pen.rect(r, r.height() / 2.0, fill, Some((lw, col))),
                Shape::Plain => {
                    if let Some(b) = bg {
                        pen.rect(r, 4.0 * z, b, None);
                    }
                }
            }
            if let Some(b) = bg {
                on(b)
            } else {
                plain_text
            }
        };

        // Verlauf und Muster über der Füllung
        let fillp = crate::more::kv(n.prop(crate::model::P_FILL));
        if !fillp.is_empty() {
            let inner = r.shrink(corner.min(r.height() / 2.0) * 0.35);
            let to = crate::more::kv_get(&fillp, "to").and_then(parse_hex).unwrap_or(Color32::WHITE);
            match crate::more::kv_get(&fillp, "gradient") {
                Some("vertical") | Some("horizontal") => {
                    let vert = crate::more::kv_get(&fillp, "gradient") == Some("vertical");
                    let steps = 16;
                    for k in 0..steps {
                        let f0 = k as f32 / steps as f32;
                        let f1 = (k + 1) as f32 / steps as f32;
                        let band = if vert {
                            Rect::from_min_max(pos2(inner.left(), inner.top() + inner.height() * f0), pos2(inner.right(), inner.top() + inner.height() * f1 + 0.5))
                        } else {
                            Rect::from_min_max(pos2(inner.left() + inner.width() * f0, inner.top()), pos2(inner.left() + inner.width() * f1 + 0.5, inner.bottom()))
                        };
                        pen.rect(band, 0.0, to.gamma_multiply(f0 * 0.9), None);
                    }
                }
                Some("radial") => {
                    for k in 0..10 {
                        let f = 1.0 - k as f32 / 10.0;
                        let rr = Rect::from_center_size(inner.center(), inner.size() * f);
                        pen.rect(rr, rr.height() / 2.0, to.gamma_multiply(0.09), None);
                    }
                }
                _ => {}
            }
            let pc = text_col.gamma_multiply(0.22);
            let lw = 0.8 * z.sqrt();
            let step = 7.0 * z;
            match crate::more::kv_get(&fillp, "pattern") {
                Some("stripes") => {
                    let mut x = inner.left() - inner.height();
                    while x < inner.right() {
                        let (x0, x1) = (x.max(inner.left()), (x + inner.height()).min(inner.right()));
                        pen.polyline(&[pos2(x0, inner.bottom() - (x0 - x)), pos2(x1, inner.bottom() - (x1 - x))], lw, pc, false);
                        x += step;
                    }
                }
                Some("grid") | Some("cross") => {
                    let mut x = inner.left() + step;
                    while x < inner.right() {
                        pen.polyline(&[pos2(x, inner.top()), pos2(x, inner.bottom())], lw, pc, false);
                        x += step;
                    }
                    let mut y = inner.top() + step;
                    while y < inner.bottom() {
                        pen.polyline(&[pos2(inner.left(), y), pos2(inner.right(), y)], lw, pc, false);
                        y += step;
                    }
                }
                Some("dots") => {
                    let mut y = inner.top() + step / 2.0;
                    while y < inner.bottom() {
                        let mut x = inner.left() + step / 2.0;
                        while x < inner.right() {
                            pen.circle(pos2(x, y), 0.9 * z.sqrt(), pc, None);
                            x += step;
                        }
                        y += step;
                    }
                }
                _ => {}
            }
        }
        // eigener Rahmen
        let border = crate::more::kv(n.prop(crate::model::P_BORDER));
        if !border.is_empty() {
            let bc = crate::more::kv_get(&border, "color").and_then(parse_hex).unwrap_or(col);
            let bw = crate::more::kv_get(&border, "width").and_then(|w| w.parse::<f32>().ok()).unwrap_or(1.6) * z.sqrt();
            if bw > 0.0 {
                let ring: Vec<Pos2> = match &outline {
                    Some(pts) => pts.iter().copied().chain(pts.first().copied()).collect(),
                    None => vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()],
                };
                if dashed_prop(&border) || outline.is_some() {
                    pen.polyline(&ring, bw, bc, dashed_prop(&border));
                } else {
                    pen.rect(r, corner, Color32::TRANSPARENT, Some((bw, bc)));
                }
            }
        }
        let text_col = n.text_color.as_deref().and_then(parse_hex).unwrap_or(text_col);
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
            if !alt.is_empty() {
                pen.alt_begin(alt);
            }
            if let Some(name) = key.strip_prefix("clip:") {
                clipart(pen, ir, name, col, t.dark);
            } else {
                node_image(pen, ir, key, n, z);
            }
            if !alt.is_empty() {
                pen.alt_end();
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
        let lines = if no_text { Vec::new() } else { (self.lines)(p.id) };
        let lh = fs * 1.3 * z * mindfrei_core::look::line_spacing(n);
        let icons = icons_of(map, p.id);
        let icons_w = icons.len() as f32 * ICON * z;
        let tw = lines.iter().map(|l| (self.text_w)(l, fs, bold)).fold(0.0f32, f32::max) * z;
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
        let only_text = framed.is_some() && img_h == 0.0 && n.formula.is_none() && n.table.is_none() && n.tags().is_empty() && task_line(map, p.id).is_none();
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
        let align = match n.align.as_deref() {
            Some("left") => 0,
            Some("center") => 1,
            Some("right") => 2,
            _ if centered => 1,
            _ => 0,
        };
        for l in &lines {
            let lw = (self.text_w)(l, fs, bold) * z;
            let lx = match align {
                1 => tx + (tw - lw) / 2.0,
                2 => tx + tw - lw,
                _ => tx,
            };
            let (pos, anchor) = match align {
                1 => (pos2(tx + tw / 2.0, y), Align2::CENTER_TOP),
                2 => (pos2(tx + tw, y), Align2::RIGHT_TOP),
                _ => (pos2(tx, y), Align2::LEFT_TOP),
            };
            if n.italic {
                pen.text_italic(pos, anchor, l, fs * z, bold, text_col);
            } else {
                pen.text(pos, anchor, l, fs * z, bold, text_col);
            }
            let th = (fs * z / 14.0).max(0.8);
            if n.underline {
                let uy = y + fs * z * 1.12;
                pen.polyline(&[pos2(lx, uy), pos2(lx + lw, uy)], th, text_col, false);
            }
            if n.strike {
                let sy = y + fs * z * 0.62;
                pen.polyline(&[pos2(lx, sy), pos2(lx + lw, sy)], th, text_col, false);
            }
            y += lh;
        }
        // Formel unter dem Text
        if let Some(fb) = formula_box(map, p.id, d, self.text_w) {
            let fx = if centered { r.center().x - fb.w * z / 2.0 } else if p.dir == Dir::Left { r.right() - pad.x - fb.w * z } else { r.left() + pad.x };
            let base = y + (fb.asc + 3.0) * z;
            paint_formula(pen, &fb, fx, base, z, text_col);
            y += (fb.asc + fb.desc + 6.0) * z;
        }
        // Tabelle unter Text und Formel
        if let (Some(tbl), Some((cw, w, h))) = (n.table.as_ref(), table_box(map, p.id, self.text_w)) {
            let tx0 = if centered { r.center().x - w * z / 2.0 } else if p.dir == Dir::Left { r.right() - pad.x - w * z } else { r.left() + pad.x };
            let tr = Rect::from_min_size(pos2(tx0, y + 3.0 * z), vec2(w, h) * z);
            let grid = if d <= 1 || free { text_col.gamma_multiply(0.6) } else { col };
            let cell_bg = if d <= 1 || free { Color32::from_white_alpha(40) } else { t.background };
            let fmt = mindfrei_core::table::fmt_of(n);
            pen.rect(tr, 3.0 * z, cell_bg, Some((1.0 * z.sqrt(), grid)));
            pen.rect(Rect::from_min_size(tr.min, vec2(w, TABLE_ROW) * z), 3.0 * z, grid.gamma_multiply(0.25), None);
            let xs: Vec<f32> = std::iter::once(0.0).chain(cw.iter().scan(0.0, |a, x| {
                *a += x;
                Some(*a)
            })).collect();
            let cols = cw.len();
            for (ri, row) in tbl.iter().enumerate() {
                for (c, cell) in row.iter().enumerate().take(cols) {
                    let Some((rs, cs)) = fmt.span(ri, c) else { continue };
                    let (rs, cs) = (rs.min(tbl.len() - ri), cs.min(cols - c));
                    let cr = Rect::from_min_max(
                        pos2(tr.left() + xs[c] * z, tr.top() + ri as f32 * TABLE_ROW * z),
                        pos2(tr.left() + xs[c + cs] * z, tr.top() + (ri + rs) as f32 * TABLE_ROW * z),
                    );
                    if let Some(f) = fmt.fill(ri, c).and_then(parse_hex) {
                        pen.rect(cr.shrink(0.5), 0.0, f, None);
                    }
                    // Linie links und oben, außer am Rand der Tabelle
                    if c > 0 {
                        pen.polyline(&[cr.left_top(), cr.left_bottom()], 0.8 * z.sqrt(), grid, false);
                    }
                    if ri > 0 {
                        pen.polyline(&[cr.left_top(), cr.right_top()], 0.8 * z.sqrt(), grid, false);
                    }
                    if !cell.is_empty() {
                        let fill = fmt.fill(ri, c).and_then(parse_hex);
                        let tc = fill.map_or(text_col, |f| if f.r() as u32 * 299 + f.g() as u32 * 587 + f.b() as u32 * 114 > 140_000 { Color32::from_gray(25) } else { Color32::WHITE });
                        let (pos, al) = if cs > 1 || rs > 1 { (cr.center(), Align2::CENTER_CENTER) } else { (pos2(cr.left() + 7.0 * z, cr.center().y), Align2::LEFT_CENTER) };
                        pen.text(pos, al, cell, TABLE_FS * z, ri == 0, tc);
                    }
                }
            }
            y += (h + 6.0) * z;
        }
        let mut mx = tx + tw + 7.0 * z;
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
        let nc = n.comments().len();
        if nc > 0 {
            let b = Rect::from_center_size(pos2(mx, my - 1.0 * z), vec2(11.0, 8.0) * z);
            pen.rect(b, 2.5 * z, mark_col, None);
            pen.polygon(&[b.left_bottom() + vec2(2.0 * z, -0.5), b.left_bottom() + vec2(6.0 * z, -0.5), b.left_bottom() + vec2(2.5 * z, 3.5 * z)], mark_col);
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

        // Zweite Zeile: Tags und Aufgabe
        let tags = n.tags();
        let task = task_line(map, p.id);
        if !tags.is_empty() || task.is_some() {
            let w2 = row2_width(map, p.id, self.text_w) * z;
            let mut x = if centered {
                r.center().x - w2 / 2.0
            } else if p.dir == Dir::Left {
                r.right() - pad.x - w2
            } else {
                r.left() + pad.x
            };
            let y2 = y + 2.0 * z;
            let sub = if d <= 1 || free { text_col.gamma_multiply(0.9) } else { t.muted };
            for tg in tags {
                let w = ((self.text_w)(&tg, 11.0, false) + 10.0) * z;
                let pr = Rect::from_min_size(pos2(x, y2), vec2(w, 15.0 * z));
                let fill = if d <= 1 || free { Color32::from_white_alpha(70) } else { mix(t.background, col, 0.22) };
                pen.rect(pr, 7.5 * z, fill, None);
                pen.text(pr.center(), Align2::CENTER_CENTER, &tg, 11.0 * z, false, if d <= 1 || free { text_col } else { t.text });
                x += w + 4.0 * z;
            }
            if let Some(tl) = task {
                pen.text(pos2(x, y2 + 1.0 * z), Align2::LEFT_TOP, &tl, 11.5 * z, false, sub);
            }
        }

        if !self.ui {
            return;
        }
        // Einklapp-Knopf
        if !n.children.is_empty() && p.id != self.layout.root {
            let c = fold_button_pos(p, r, shape);
            if n.folded {
                pen.circle(c, 9.0 * z.sqrt(), col, None);
                pen.text(c, Align2::CENTER_CENTER, &n.children.len().to_string(), 10.0 * z.sqrt(), true, Color32::WHITE);
            } else if self.hover.is_some_and(|h| r.expand(14.0).contains(h)) {
                pen.circle(c, 7.0 * z.sqrt(), t.background, Some((1.3, col)));
                pen.polyline(&[c - vec2(3.5, 0.0) * z.sqrt(), c + vec2(3.5, 0.0) * z.sqrt()], 1.3, col, false);
            }
        }
        let r = outer;
        if self.selected == Some(p.id) || self.multi.contains(&p.id) {
            let rad = if d == 0 { (r.height() / 2.0 + 4.0).min(120.0) } else { 10.0 };
            pen.rect(r.expand(5.0), rad, Color32::TRANSPARENT, Some((2.0, t.select)));
        }
    }
}
