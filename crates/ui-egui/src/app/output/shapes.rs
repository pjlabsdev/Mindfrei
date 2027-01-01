//! Gezeichnete egui-Formen als SVG: so kommen Gantt, Gliederung und Kanban genau so in Export und
//! Druck, wie ihre Ansichten sie zeichnen, ohne eine zweite Zeichenroutine.

use super::draw::{esc, rgba, svg_family};
use super::*;
use egui::epaint::{ColorMode, Mesh, TextShape};
use egui::Shape;

/// Schriftname und Schnitt für SVG zu einer egui-Schriftfamilie.
fn font_of(f: &FontFamily) -> (&'static str, u32) {
    if let FontFamily::Name(n) = f {
        if &**n == "bold" {
            return (crate::fonts::DEFAULT, 600);
        }
        let (name, weight) = n.strip_suffix(" bold").map_or((&**n, 400), |b| (b, 600));
        if let Some(name) = crate::fonts::resolve(name) {
            return (name, weight);
        }
    }
    (crate::fonts::DEFAULT, 400)
}

fn points(pts: &[Pos2]) -> String {
    pts.iter().map(|p| format!("{:.2},{:.2}", p.x, p.y)).collect::<Vec<_>>().join(" ")
}

fn fill_of(c: Color32) -> String {
    if c == Color32::TRANSPARENT { "none".into() } else { rgba(c) }
}

fn stroke_of(s: &Stroke) -> String {
    if s.is_empty() { String::new() } else { format!(" stroke=\"{}\" stroke-width=\"{:.2}\"", rgba(s.color), s.width) }
}

/// Eine Form (auch verschachtelt) an `out` anhängen, jede mit ihrer sichtbaren Fläche.
pub(super) fn push(shape: &Shape, out: &mut Vec<(Rect, String)>) {
    let svg = match shape {
        Shape::Vec(v) => {
            for s in v {
                push(s, out);
            }
            return;
        }
        Shape::Circle(c) => format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"{}/>\n", c.center.x, c.center.y, c.radius, fill_of(c.fill), stroke_of(&c.stroke)),
        Shape::Ellipse(c) => format!("<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\"{}/>\n", c.center.x, c.center.y, c.radius.x, c.radius.y, fill_of(c.fill), stroke_of(&c.stroke)),
        Shape::LineSegment { points: [a, b], stroke } => format!("<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\"{}/>\n", a.x, a.y, b.x, b.y, stroke_of(stroke)),
        Shape::Path(p) => {
            let color = match &p.stroke.color {
                ColorMode::Solid(c) => *c,
                ColorMode::UV(f) => f(shape.visual_bounding_rect(), p.points.first().copied().unwrap_or_default()),
            };
            let tag = if p.closed { "polygon" } else { "polyline" };
            format!("<{tag} points=\"{}\" fill=\"{}\"{} stroke-linejoin=\"round\"/>\n", points(&p.points), fill_of(p.fill), stroke_of(&Stroke::new(p.stroke.width, color)))
        }
        Shape::Rect(r) => {
            // Rand innen oder außen: das Rechteck um die halbe Strichbreite verschieben
            let w = if r.stroke.is_empty() { 0.0 } else { r.stroke.width };
            let q = match r.stroke_kind {
                StrokeKind::Inside => r.rect.shrink(w / 2.0),
                StrokeKind::Middle => r.rect,
                StrokeKind::Outside => r.rect.expand(w / 2.0),
            };
            let radius = r.corner_radius.average().min(q.width() / 2.0).min(q.height() / 2.0).max(0.0);
            format!(
                "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{radius:.2}\" fill=\"{}\"{}/>\n",
                q.min.x,
                q.min.y,
                q.width().max(0.0),
                q.height().max(0.0),
                fill_of(r.fill),
                stroke_of(&r.stroke)
            )
        }
        // je Zeile, damit ein Seitenwechsel im Text jede Zeile nur auf ihr Blatt bringt
        Shape::Text(t) if t.angle == 0.0 => {
            out.extend(text(t).into_iter().filter(|(r, _)| r.is_finite()));
            return;
        }
        Shape::Text(t) => {
            let rows: String = text(t).into_iter().map(|(_, s)| s).collect();
            if rows.is_empty() { rows } else { format!("<g transform=\"rotate({:.2} {:.2} {:.2})\">{rows}</g>\n", t.angle.to_degrees(), t.pos.x, t.pos.y) }
        }
        Shape::Mesh(m) => mesh(m),
        Shape::QuadraticBezier(b) => {
            let [a, c, d] = b.points;
            let color = solid(&b.stroke.color);
            format!("<path d=\"M{:.2} {:.2} Q{:.2} {:.2} {:.2} {:.2}{}\" fill=\"{}\"{}/>\n", a.x, a.y, c.x, c.y, d.x, d.y, if b.closed { " Z" } else { "" }, fill_of(b.fill), stroke_of(&Stroke::new(b.stroke.width, color)))
        }
        Shape::CubicBezier(b) => {
            let [a, c, d, e] = b.points;
            let color = solid(&b.stroke.color);
            format!("<path d=\"M{:.2} {:.2} C{:.2} {:.2} {:.2} {:.2} {:.2} {:.2}{}\" fill=\"{}\"{}/>\n", a.x, a.y, c.x, c.y, d.x, d.y, e.x, e.y, if b.closed { " Z" } else { "" }, fill_of(b.fill), stroke_of(&Stroke::new(b.stroke.width, color)))
        }
        _ => return,
    };
    let rect = shape.visual_bounding_rect();
    if !svg.is_empty() && rect.is_finite() {
        out.push((rect, svg));
    }
}

fn solid(c: &ColorMode) -> Color32 {
    match c {
        ColorMode::Solid(c) => *c,
        ColorMode::UV(_) => Color32::GRAY,
    }
}

/// Einfarbige Flächen (Symbole); Texturen gibt es in diesen Ansichten nicht.
fn mesh(m: &Mesh) -> String {
    if m.texture_id != egui::TextureId::default() {
        return String::new();
    }
    let mut s = String::new();
    for t in m.indices.as_chunks::<3>().0 {
        let v = t.map(|i| m.vertices.get(i as usize));
        if let [Some(a), Some(b), Some(c)] = v {
            s.push_str(&format!("<polygon points=\"{}\" fill=\"{}\"/>\n", points(&[a.pos, b.pos, c.pos]), rgba(a.color)));
        }
    }
    s
}

/// Gesetzter Text: je Zeile ihre Fläche und je Abschnitt ein Element an der Grundlinie.
fn text(t: &TextShape) -> Vec<(Rect, String)> {
    let job = &t.galley.job;
    let mut rows = Vec::new();
    // die Zeichen der Zeilen folgen dem Text des Auftrags, nur „…“ beim Kürzen kommt dazu
    let mut rest = job.text.char_indices().peekable();
    let mut section = 0usize;
    for row in &t.galley.rows {
        let mut s = String::new();
        let mut run: Option<(usize, Pos2, String)> = None;
        for g in &row.glyphs {
            if let Some(&(at, c)) = rest.peek() {
                if c == g.chr {
                    section = job.sections.iter().position(|x| x.byte_range.contains(&at.into())).unwrap_or(section);
                    rest.next();
                }
            }
            match &mut run {
                Some((i, _, text)) if *i == section => text.push(g.chr),
                _ => {
                    flush(t, run.take(), &mut s);
                    run = Some((section, t.pos + row.pos.to_vec2() + g.pos.to_vec2(), g.chr.to_string()));
                }
            }
        }
        flush(t, run.take(), &mut s);
        if row.ends_with_newline {
            rest.next();
        }
        if !s.is_empty() {
            // etwas niedriger: benachbarte Zeilen berühren sich sonst
            rows.push((row.rect().translate(t.pos.to_vec2()).shrink2(vec2(0.0, 0.5)), s));
        }
    }
    rows
}

fn flush(t: &TextShape, run: Option<(usize, Pos2, String)>, out: &mut String) {
    let Some((section, p, text)) = run else { return };
    let Some(f) = t.galley.job.sections.get(section).map(|x| &x.format) else { return };
    if text.trim().is_empty() {
        return;
    }
    let color = t.override_text_color.unwrap_or(if f.color == Color32::PLACEHOLDER { t.fallback_color } else { f.color }).gamma_multiply(t.opacity_factor);
    let (name, weight) = font_of(&f.font_id.family);
    let mut deco = Vec::new();
    if !f.underline.is_empty() || !t.underline.is_empty() {
        deco.push("underline");
    }
    if !f.strikethrough.is_empty() {
        deco.push("line-through");
    }
    let deco = if deco.is_empty() { String::new() } else { format!(" text-decoration=\"{}\"", deco.join(" ")) };
    out.push_str(&format!(
        "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{weight}\"{}{} fill=\"{}\"{deco} xml:space=\"preserve\">{}</text>\n",
        p.x,
        p.y,
        svg_family(name),
        f.font_id.size,
        // ohne kursiven Schnitt schräg gestellt wie in der Mindmap (`text_italic`)
        if f.italics { format!(" transform=\"matrix(1 0 -0.25 1 {:.2} 0)\"", 0.25 * p.y) } else { String::new() },
        if f.extra_letter_spacing == 0.0 { String::new() } else { format!(" letter-spacing=\"{:.2}\"", f.extra_letter_spacing) },
        rgba(color),
        esc(&text)
    ));
}
