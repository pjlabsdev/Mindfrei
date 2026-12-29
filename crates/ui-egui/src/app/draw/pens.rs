//! Stifte für Bildschirm, Bild und SVG.

use super::*;

pub(super) fn bezier_points(p: [Pos2; 4], n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let v = p[0].to_vec2() * (u * u * u) + p[1].to_vec2() * (3.0 * u * u * t) + p[2].to_vec2() * (3.0 * u * t * t) + p[3].to_vec2() * (t * t * t);
            v.to_pos2()
        })
        .collect()
}

impl Pen for EguiPen<'_> {
    fn canvas(&self) -> Option<Rect> {
        Some(self.painter.clip_rect()).filter(|r| r.is_finite())
    }
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        if dashed {
            let pts = bezier_points(p, 32);
            self.polyline(&pts, w, c, true);
        } else {
            self.painter.add(egui::epaint::CubicBezierShape::from_points_stroke(p, false, Color32::TRANSPARENT, egui::Stroke::new(w, c)));
        }
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        if dashed {
            dash_line(self.painter, pts, egui::Stroke::new(w, c), 6.0 * w.max(1.0), 4.0 * w.max(1.0));
        } else {
            self.painter.add(egui::Shape::line(pts.to_vec(), egui::Stroke::new(w, c)));
        }
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let cr = egui::CornerRadius::same(radius.clamp(0.0, 255.0) as u8);
        if fill != Color32::TRANSPARENT {
            self.painter.rect_filled(r, cr, fill);
        }
        if let Some((w, c)) = stroke {
            self.painter.rect_stroke(r, cr, egui::Stroke::new(w, c), egui::StrokeKind::Inside);
        }
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        if fill != Color32::TRANSPARENT {
            self.painter.circle_filled(c, r, fill);
        }
        if let Some((w, col)) = stroke {
            self.painter.circle_stroke(c, r, egui::Stroke::new(w, col));
        }
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        self.painter.add(egui::Shape::convex_polygon(pts.to_vec(), fill, egui::Stroke::NONE));
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        let mut mesh = egui::Mesh::default();
        for p in pts {
            mesh.colored_vertex(*p, fill);
        }
        for [a, b, c] in triangulate(pts) {
            mesh.add_triangle(a as u32, b as u32, c as u32);
        }
        self.painter.add(egui::Shape::mesh(mesh));
        // das Netz hat harte Treppenkanten: Rand einen Bildpunkt breit in derselben Farbe glätten
        // (halb durchsichtige Flächen nicht, dort wäre der Rand doppelt gedeckt)
        if fill.is_opaque() {
            let hair = 1.0 / self.painter.ctx().pixels_per_point();
            self.painter.add(egui::Shape::closed_line(pts.to_vec(), egui::Stroke::new(hair, fill)));
        }
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        crate::app::fonts_rt::paint_text(self.painter, p, anchor, s, size, bold, false, c);
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        crate::app::fonts_rt::paint_text(self.painter, p, anchor, s, size, bold, true, c);
    }
    fn text_turned(&mut self, center: Pos2, s: &str, size: f32, (bold, italic): (bool, bool), c: Color32, deg: f32) {
        // sehr große Schrift (Wasserzeichen) kleiner setzen und vergrößern, sonst sprengt sie die Schrifttextur
        let grow = (size / GLYPH_MAX).max(1.0);
        let mut job = egui::text::LayoutJob::default();
        job.append(s, 0.0, egui::TextFormat { font_id: egui::FontId::new(size / grow, family(bold)), color: c, italics: italic, ..Default::default() });
        let g = self.painter.layout_job(job);
        let a = deg.to_radians();
        let corner = egui::emath::Rot2::from_angle(a) * (g.size() / -2.0);
        let mut shape = egui::Shape::from(egui::epaint::TextShape::new(corner.to_pos2(), g, c).with_angle(a));
        shape.transform(egui::emath::TSTransform::new(center.to_vec2(), grow));
        self.painter.add(shape);
    }
}

/// Größte Schrift, die als Buchstaben in die Textur kommt (Punkte am Bildschirm)
const GLYPH_MAX: f32 = 160.0;

/// Unter dieser Schriftgröße (Punkte am Bildschirm) ist Text nicht mehr lesbar.
pub const TEXT_BAR_BELOW: f32 = 4.0;

/// Stark verkleinerte Map: unlesbaren Text als schmalen Balken andeuten statt Buchstaben zu setzen.
/// Spart bei großen Maps den Großteil der Zeichenzeit und sieht gleich aus.
pub(super) fn text_bar(painter: &egui::Painter, p: Pos2, anchor: Align2, s: &str, size: f32, c: Color32) -> bool {
    if size >= TEXT_BAR_BELOW || s.contains('\n') {
        return false;
    }
    let n = s.chars().count();
    if n == 0 {
        return true;
    }
    let r = anchor.anchor_size(p, vec2(n as f32 * size * 0.52, size * 1.2));
    let bar = Rect::from_center_size(r.center(), vec2(r.width(), size * 0.55));
    painter.rect_filled(bar, size * 0.2, c.gamma_multiply(0.55));
    true
}

/// Wie EguiPen, kann aber Bilder zeichnen.
impl Pen for EguiImagePen<'_> {
    fn canvas(&self) -> Option<Rect> {
        EguiPen { painter: self.painter }.canvas()
    }
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        EguiPen { painter: self.painter }.bezier(p, w, c, dashed)
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        EguiPen { painter: self.painter }.polyline(pts, w, c, dashed)
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        EguiPen { painter: self.painter }.rect(r, radius, fill, stroke)
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        EguiPen { painter: self.painter }.circle(c, r, fill, stroke)
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        EguiPen { painter: self.painter }.polygon(pts, fill)
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        EguiPen { painter: self.painter }.fill_shape(pts, fill)
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        if !text_bar(self.painter, p, anchor, s, size, c) {
            crate::app::fonts_rt::paint_text(self.painter, p, anchor, s, size, bold, false, c);
        }
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        if !text_bar(self.painter, p, anchor, s, size, c) {
            crate::app::fonts_rt::paint_text(self.painter, p, anchor, s, size, bold, true, c);
        }
    }
    fn text_turned(&mut self, center: Pos2, s: &str, size: f32, style: (bool, bool), c: Color32, deg: f32) {
        if size >= TEXT_BAR_BELOW {
            EguiPen { painter: self.painter }.text_turned(center, s, size, style, c, deg)
        }
    }
    fn image(&mut self, r: Rect, key: &str) {
        if let Some(t) = self.images.texture(key) {
            self.painter.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            self.painter.rect_stroke(r, 3.0, egui::Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Inside);
        }
    }
}

pub(super) fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Schreibt SVG-Elemente.
pub struct SvgPen<'a> {
    pub out: String,
    pub images: &'a dyn Images,
    /// Größe des Bilds bzw. aller Blätter, links oben bei null
    pub size: Option<(f32, f32)>,
}

impl Scene<'_> {
    /// Ganze Zeichnung für ein Bild oder Blätter der Größe `size`: Hintergrund, Raster in den Farben
    /// von `paper`, dann die Map.
    pub fn svg(&self, pen: &mut SvgPen, size: (f32, f32), paper: &Theme) {
        let all = Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1));
        self.ground(pen, all, all);
        pen.out.push_str(&svg_grid(self.map, size, self.origin, self.z, paper));
        Scene { show: Show { no_ground: true, ..self.show }, ..*self }.draw(pen);
    }
}

pub(super) fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

pub(in crate::app) fn rgba(c: Color32) -> String {
    let a = c.a() as f32 / 255.0;
    let (r, g, b) = if c.a() > 0 && c.a() < 255 {
        // egui speichert vormultipliziert
        ((c.r() as f32 / a) as u8, (c.g() as f32 / a) as u8, (c.b() as f32 / a) as u8)
    } else {
        (c.r(), c.g(), c.b())
    };
    if c.a() == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("rgba({r},{g},{b},{a:.3})")
    }
}

/// Schriftname für `font-family`; mit Ziffern oder Sonderzeichen braucht er Anführungszeichen.
pub(in crate::app) fn svg_family(name: &str) -> String {
    if name.split(' ').all(|w| !w.is_empty() && w.chars().all(char::is_alphabetic)) { esc(name) } else { format!("&apos;{}&apos;", esc(&name.replace('\'', ""))) }
}

pub(in crate::app) fn esc(s: &str) -> String {
    crate::mm::escape(s)
}

/// Lesbare Schriftfarbe auf einer Füllung (dunkel auf hell, weiß auf dunkel).
pub fn on(fill: Color32) -> Color32 {
    let l = 0.299 * fill.r() as f32 + 0.587 * fill.g() as f32 + 0.114 * fill.b() as f32;
    if l > 160.0 { Color32::from_rgb(0x24, 0x24, 0x24) } else { Color32::WHITE }
}

impl Pen for SvgPen<'_> {
    fn canvas(&self) -> Option<Rect> {
        self.size.map(|(w, h)| Rect::from_min_size(Pos2::ZERO, vec2(w, h)))
    }
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        let dash = if dashed { format!(" stroke-dasharray=\"{} {}\"", 6.0 * w, 4.0 * w) } else { String::new() };
        self.out.push_str(&format!(
            "<path d=\"M{:.1} {:.1} C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{w:.2}\" stroke-linecap=\"round\"{dash}/>\n",
            p[0].x, p[0].y, p[1].x, p[1].y, p[2].x, p[2].y, p[3].x, p[3].y, rgba(c)
        ));
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        let dash = if dashed { format!(" stroke-dasharray=\"{} {}\"", 6.0 * w, 4.0 * w) } else { String::new() };
        let d: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        self.out.push_str(&format!(
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{w:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{dash}/>\n",
            d.join(" "),
            rgba(c)
        ));
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let f = if fill == Color32::TRANSPARENT { "none".into() } else { rgba(fill) };
        let st = stroke.map(|(w, c)| format!(" stroke=\"{}\" stroke-width=\"{w:.2}\"", rgba(c))).unwrap_or_default();
        self.out.push_str(&format!(
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{radius:.1}\" fill=\"{f}\"{st}/>\n",
            r.min.x,
            r.min.y,
            r.width(),
            r.height()
        ));
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let f = if fill == Color32::TRANSPARENT { "none".into() } else { rgba(fill) };
        let st = stroke.map(|(w, col)| format!(" stroke=\"{}\" stroke-width=\"{w:.2}\"", rgba(col))).unwrap_or_default();
        self.out.push_str(&format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{r:.1}\" fill=\"{f}\"{st}/>\n", c.x, c.y));
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        let d: Vec<String> = pts.iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        self.out.push_str(&format!("<polygon points=\"{}\" fill=\"{}\"/>\n", d.join(" "), rgba(fill)));
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let ta = match anchor.x() {
            egui::Align::Min => "start",
            egui::Align::Center => "middle",
            egui::Align::Max => "end",
        };
        // Grundlinie aus der oberen Kante bzw. Mitte ableiten
        let y = match anchor.y() {
            egui::Align::Min => p.y + size * 0.93,
            egui::Align::Center => p.y + size * 0.36,
            egui::Align::Max => p.y - size * 0.22,
        };
        let font = current_font().unwrap_or(crate::fonts::DEFAULT);
        // Schrift ohne fetten Schnitt: Umriss in Schriftfarbe wie am Bildschirm
        let outline = if crate::app::fonts_rt::faux_bold(font, bold) { format!(" stroke=\"{}\" stroke-width=\"{:.2}\"", rgba(c), size * 0.035) } else { String::new() };
        let spacing = if current_spacing() == 0.0 { String::new() } else { format!(" letter-spacing=\"{:.2}\"", current_spacing() * size) };
        let shown = match current_lettering().caps {
            None => esc(s),
            Some(caps) => {
                let small = |t: &str| format!("<tspan font-size=\"{:.2}\">{}</tspan>", size * mindfrei_core::look::Caps::SMALL, esc(t));
                caps.pieces(s).iter().map(|(t, is_small)| if *is_small { small(t) } else { esc(t) }).collect()
            }
        };
        self.out.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{y:.1}\" font-family=\"{}\" font-size=\"{size:.1}\" font-weight=\"{}\" fill=\"{}\"{outline}{spacing} text-anchor=\"{ta}\">{}</text>\n",
            p.x,
            svg_family(font),
            if bold { 600 } else { 400 },
            rgba(c),
            shown
        ));
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let before = self.out.len();
        self.text(p, anchor, s, size, bold, c);
        // Die Schriften haben keinen eigenen kursiven Schnitt: um die Grundlinie schräg stellen wie am
        // Bildschirm. `font-style` allein bliebe in PDF und Bildern ohne Wirkung.
        let tail = self.out.split_off(before);
        let y = tail.split(" y=\"").nth(1).and_then(|t| t.split('"').next()).and_then(|t| t.parse::<f32>().ok()).unwrap_or(p.y);
        let tail = tail.replacen("<text ", &format!("<text transform=\"matrix(1 0 -0.25 1 {:.2} 0)\" ", 0.25 * y), 1);
        self.out.push_str(&tail);
    }
    fn text_turned(&mut self, center: Pos2, s: &str, size: f32, (bold, italic): (bool, bool), c: Color32, deg: f32) {
        self.out.push_str(&format!("<g transform=\"rotate({deg} {:.1} {:.1})\">", center.x, center.y));
        if italic {
            self.text_italic(center, Align2::CENTER_CENTER, s, size, bold, c);
        } else {
            self.text(center, Align2::CENTER_CENTER, s, size, bold, c);
        }
        self.out.push_str("</g>\n");
    }
    fn image(&mut self, r: Rect, key: &str) {
        if let Some((bytes, mime)) = self.images.bytes(key) {
            self.out.push_str(&format!(
                "<image x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" href=\"data:{mime};base64,{}\"/>\n",
                r.min.x,
                r.min.y,
                r.width(),
                r.height(),
                base64(&bytes)
            ));
        }
    }
    fn alt_begin(&mut self, alt: &str) {
        self.out.push_str(&format!("<g role=\"img\" aria-label=\"{0}\"><title>{0}</title>\n", esc(alt)));
    }
    fn alt_end(&mut self) {
        self.out.push_str("</g>\n");
    }
    fn raw(&mut self, svg: &str) {
        self.out.push_str(svg);
    }
}

/// Gestrichelte Linie mit den Strichen, die in den Ausschnitt von `painter` fallen.
pub fn dash_line(painter: &egui::Painter, pts: &[Pos2], stroke: egui::Stroke, dash: f32, gap: f32) {
    painter.extend(visible_dashes(pts, stroke, dash, gap, painter.clip_rect().expand(stroke.width)));
}

/// Gestrichelte Linie wie `Shape::dashed_line`, aber nur mit den Strichen im sichtbaren Bereich:
/// lange Beziehungen bestehen sonst aus Tausenden Strichen neben dem Fenster.
fn visible_dashes(pts: &[Pos2], stroke: egui::Stroke, dash: f32, gap: f32, clip: Rect) -> Vec<egui::Shape> {
    let mut out = Vec::new();
    let period = dash + gap;
    // Stelle im Strichmuster am Anfang der Teilstrecke
    let mut phase = 0.0;
    for w in pts.windows(2) {
        let (a, v) = (w[0], w[1] - w[0]);
        let len = v.length();
        if len <= 0.0 || !len.is_finite() {
            continue;
        }
        if let Some((from, to)) = inside(a, v, clip) {
            let (from, to) = (from * len, to * len);
            // erster Strich, der bei `from` noch läuft oder danach beginnt
            let mut start = ((from + phase) / period).floor() * period - phase;
            while start < to {
                let (s, e) = (start.max(0.0), (start + dash).min(len));
                if e > s && e >= from {
                    out.push(egui::Shape::line_segment([a + v * (s / len), a + v * (e / len)], stroke));
                }
                start += period;
            }
        }
        phase = (phase + len) % period;
    }
    out
}

/// Anteil (0 bis 1) der Strecke `a` + `v` innerhalb von `r`.
fn inside(a: Pos2, v: egui::Vec2, r: Rect) -> Option<(f32, f32)> {
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for (p, d, lo, hi) in [(a.x, v.x, r.left(), r.right()), (a.y, v.y, r.top(), r.bottom())] {
        if d == 0.0 {
            if p < lo || p > hi {
                return None;
            }
            continue;
        }
        let (t1, t2) = ((lo - p) / d, (hi - p) / d);
        from = from.max(t1.min(t2));
        to = to.min(t1.max(t2));
    }
    (from <= to).then_some((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ends(v: &[egui::Shape]) -> Vec<[Pos2; 2]> {
        v.iter().filter_map(|s| if let egui::Shape::LineSegment { points, .. } = s { Some(*points) } else { None }).collect()
    }

    /// Sichtbare Striche liegen genau dort, wo sie ohne Abschneiden lägen; der Rest entfällt.
    #[test]
    fn dashes_only_where_visible() {
        let pts = [pos2(-9000.0, 10.0), pos2(40.0, 30.0), pos2(43.0, 90.0), pos2(300.0, 95.0), pos2(300.0, 9000.0)];
        let stroke = egui::Stroke::new(1.0, Color32::BLACK);
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 200.0));
        let all = ends(&visible_dashes(&pts, stroke, 6.0, 4.0, Rect::EVERYTHING));
        let seen = ends(&visible_dashes(&pts, stroke, 6.0, 4.0, clip));
        let near = |a: &[Pos2; 2], b: &[Pos2; 2]| a[0].distance(b[0]) < 0.1 && a[1].distance(b[1]) < 0.1;
        assert!(seen.len() < 60 && all.len() > 1700, "{} von {}", seen.len(), all.len());
        for s in &seen {
            assert!(all.iter().any(|a| near(a, s)), "Strich an anderer Stelle: {s:?}");
        }
        for a in all.iter().filter(|a| clip.contains(a[0]) || clip.contains(a[1])) {
            assert!(seen.iter().any(|s| near(a, s)), "sichtbarer Strich fehlt: {a:?}");
        }
    }
}
