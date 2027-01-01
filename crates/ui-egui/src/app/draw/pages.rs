//! Textumbruch, SVG-Seiten, Kopfzeile und Schriftkopf.

use super::*;

pub fn fold_button_pos(p: &Placed, r: Rect, style: &crate::model::MapStyle) -> Pos2 {
    let y = if style.underlined(p.depth) { r.bottom() } else { r.center().y };
    match p.dir {
        Dir::Right | Dir::Free | Dir::Spine => pos2(r.right() + 9.0, y),
        Dir::Left => pos2(r.left() - 9.0, y),
        Dir::Down | Dir::List => pos2(r.center().x, r.bottom() + 9.0),
        Dir::Up | Dir::ListUp => pos2(r.center().x, r.top() - 9.0),
    }
}

/// Zerlegt ein Stück ohne Leerzeichen, das weit über die Zeile hinausgeht, etwa eine lange Adresse oder einen
/// japanischen Satz. Lange Wörter bleiben ganz, der Punkt wird dafür etwas breiter.
fn cut_long(line: String, max: f32, width: &dyn Fn(&str) -> f32, out: &mut Vec<String>) {
    if line.contains(' ') || line.chars().nth(40).is_none() || width(&line) <= 2.0 * max {
        return out.push(line);
    }
    let sticks = |c: char| matches!(c, '\u{300}'..='\u{36F}' | '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}');
    let mut buf = [0u8; 4];
    // Anfang der Zeile, beste Stelle zum Trennen und Breiten bis hier und bis dorthin
    let (mut start, mut good, mut w, mut good_w, mut last) = (0, 0, 0.0, 0.0, ' ');
    for (i, c) in line.char_indices() {
        let cw = width(c.encode_utf8(&mut buf));
        if w + cw > max && i > start && !sticks(c) && last != '\u{200D}' {
            let (at, at_w) = if good_w > 0.6 * max { (good, good_w) } else { (i, w) };
            out.push(line[start..at].to_string());
            (start, w, good_w) = (at, w - at_w, 0.0);
        }
        w += cw;
        last = c;
        if matches!(c, '/' | '?' | '&' | '=' | '-' | '_' | '.' | ',' | ';' | ':' | '、' | '。') {
            (good, good_w) = (i + c.len_utf8(), w);
        }
    }
    out.push(line[start..].to_string());
}

/// Bricht Text an Wortgrenzen um. Harte Zeilenumbrüche bleiben erhalten.
pub fn wrap_text(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        // passt der ganze Absatz, gilt das auch für jeden Anfang davon: eine Messung statt einer je Wort
        // (führende Leerzeichen fallen beim Umbruch weg, daher dort wortweise)
        if !para.contains(' ') || (!para.starts_with(' ') && width(para) <= max) {
            cut_long(para.to_string(), max, width, &mut out);
            continue;
        }
        // Breite eines Zeilenanfangs aus Wortbreiten schätzen (die werden über alle Punkte
        // wiederverwendet); genau gemessen wird nur, wenn die Schätzung nahe an der Grenze liegt.
        // So fällt jede Entscheidung wie bei genauer Messung jedes Anfangs.
        // mit Zeichenabstand kommt er vor und hinter dem Leerzeichen dazu
        let space = if current_spacing() == 0.0 { width(" ") } else { width("n n") - 2.0 * width("n") };
        let mut line = String::new();
        let mut est = 0.0f32;
        let mut words = 0usize;
        for word in para.split(' ') {
            if line.is_empty() {
                line = word.to_string();
                est = width(word);
                words = 1;
                continue;
            }
            let guess = est + space + width(word);
            let margin = 2.0 + 0.5 * words as f32;
            let cand = format!("{line} {word}");
            let (wide, w) = if (guess - max).abs() <= margin {
                let w = width(&cand);
                (w > max, w)
            } else {
                (guess > max, guess)
            };
            if wide {
                cut_long(std::mem::replace(&mut line, word.to_string()), max, width, &mut out);
                est = width(word);
                words = 1;
            } else {
                line = cand;
                est = w;
                words += 1;
            }
        }
        cut_long(line, max, width, &mut out);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Ganze Map als SVG-Dokument in natürlicher Größe.
/// `transparent`: Hintergrund der Map auf „Keine Farbe“ – das Bild bekommt keine Hintergrundfläche.
pub fn svg_document(build: &dyn Fn((f32, f32), Pos2, f32) -> String, layout: &Layout, theme: &Theme, transparent: bool) -> String {
    let b = layout.bounds;
    let m = 40.0;
    let (w, h) = (b.w + 2.0 * m, b.h + 2.0 * m);
    let origin = pos2(-b.x + m, -b.y + m);
    let body = build((w, h), origin, 1.0);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"0 0 {w:.0} {h:.0}\">\n{}{body}</svg>\n",
        if transparent { String::new() } else { format!("<rect width=\"100%\" height=\"100%\" fill=\"{}\"/>\n", rgba(theme.background)) }
    )
}

/// Schriftgröße der Kopfzeile in pt
pub const HEADER_PT: f32 = 9.0;

/// Grundlinie der Kopfzeile in pt ab Blattoberkante: mitten im oberen Rand.
/// Mit Rahmen steht die Kopfzeile innen an der oberen Rahmenlinie.
pub fn header_baseline(page: &crate::page::PageSetup) -> f32 {
    let top = page.frame.insets()[1];
    top + (page.margins()[1] * crate::page::MM_TO_PT * 0.5 + HEADER_PT * 0.35).max(HEADER_PT + 2.0)
}

/// Grundlinie der Fußzeile in pt ab Blattoberkante: mitten im unteren Rand, mit Rahmen innen an
/// der unteren Rahmenlinie und dort über dem Schriftkopf.
pub fn footer_baseline(page: &crate::page::PageSetup, sheet: (f32, f32)) -> f32 {
    if page.footer_above_title() {
        return page.title_cells(sheet).0 .1 - 5.0;
    }
    let bottom = page.frame.insets()[3];
    sheet.1 - bottom - (page.margins()[3] * crate::page::MM_TO_PT * 0.5 - HEADER_PT * 0.35).max(4.0)
}

/// Kopf- und Fußzeile eines Blatts: Text, x, Grundlinie (pt), Ausrichtung und Schriftgröße, ohne leere Teile.
/// Was nicht aufs Blatt passt, wird kleiner und dann mit „…“ gekürzt.
pub fn head_foot(page: &crate::page::PageSetup, sheet: (f32, f32), vars: &crate::page::PageVars) -> Vec<(String, f32, f32, &'static str, f32)> {
    let slots = header_slots(page, sheet.0);
    let (top, bottom) = (header_baseline(page), footer_baseline(page, sheet));
    let room = slots[2].0 - slots[0].0;
    let line = |y: f32, text: [String; 3]| {
        let used = text.each_ref().map(|t| !t.trim().is_empty());
        // allein hat ein Teil die ganze Zeile; die Mitte lässt beiden Seiten gleich viel
        let width = match used {
            [_, true, _] if used[0] || used[2] => room / 3.0 - 4.0,
            [true, false, true] => room / 2.0 - 4.0,
            _ => room,
        };
        text.into_iter().zip(slots).filter(|(t, _)| !t.trim().is_empty()).map(move |(t, (x, a))| {
            let (t, size) = fit_text(&t, HEADER_PT, width, false);
            (t, x, y, a, size)
        })
    };
    let head = line(top, std::array::from_fn(|i| page.header_text(i, vars)));
    head.chain(line(bottom, std::array::from_fn(|i| page.footer_text(i, vars)))).collect()
}

/// x-Position (pt) und Ausrichtung von links, Mitte, rechts.
pub fn header_slots(page: &crate::page::PageSetup, pw: f32) -> [(f32, &'static str); 3] {
    let [ml, _, mr, _] = page.margins().map(|m| (m * crate::page::MM_TO_PT).max(12.0));
    let [l, _, r, _] = page.frame.insets();
    [(l + ml, "start"), ((pw + l - r) / 2.0, "middle"), (pw - r - mr, "end")]
}

/// Text so setzen, dass er in `width` (pt) passt: erst kleiner (bis 70 %), dann mit „…“ gekürzt.
/// Breite geschätzt, damit Bildschirm und PDF gleich kürzen.
pub fn fit_text(text: &str, size: f32, width: f32, bold: bool) -> (String, f32) {
    let per = if bold { 0.58 } else { 0.53 };
    let est = |t: &str, sz: f32| t.chars().count() as f32 * sz * per;
    let w = est(text, size);
    if w <= width {
        return (text.to_string(), size);
    }
    let small = (size * width / w).max(size * 0.7);
    // Rundung: der genau passend verkleinerte Text darf nicht doch gekürzt werden
    if est(text, small) <= width + 0.01 {
        return (text.to_string(), small);
    }
    let keep = ((width / (small * per)) as usize).saturating_sub(1);
    (text.chars().take(keep).collect::<String>().trim_end().to_string() + "…", small)
}

/// Bezeichnung, Inhalt und Lage eines Felds des Schriftkopfs, in pt relativ zum Blatt.
pub struct TbText {
    pub label: (String, f32, Pos2),
    /// Inhalt, bei einem hohen Titelfeld auch auf zwei Zeilen
    pub value: Vec<(String, f32, Pos2)>,
    pub bold: bool,
}

/// Zeilenabstand eines zweizeiligen Titels (Vielfaches der Schriftgröße)
const TITLE_LEADING: f32 = 1.12;

/// Titel in ein Feld setzen: in einer Zeile, bei genug Höhe in zwei, sonst kleiner oder gekürzt.
fn title_lines(text: &str, size: f32, width: f32, room: f32) -> Vec<(String, f32)> {
    let one = fit_text(text, size, width, true);
    if one.1 >= size && !one.0.ends_with('…') || size * (0.72 + TITLE_LEADING) > room {
        return vec![one];
    }
    // an dem Leerzeichen teilen, das die beiden Zeilen am ehesten gleich lang macht
    let n = text.chars().count();
    let Some(at) = text.char_indices().enumerate().filter(|(_, (_, c))| *c == ' ').min_by_key(|(i, _)| (2 * i).abs_diff(n)).map(|(_, (b, _))| b) else { return vec![one] };
    let (a, b) = (fit_text(text[..at].trim(), size, width, true), fit_text(text[at..].trim(), size, width, true));
    let s = a.1.min(b.1);
    vec![(a.0, s), (b.0, s)]
}

/// Strichstärken des Schriftkopfs in pt (Rand, Trennlinien): der Rand wie der Zeichnungsrahmen.
fn title_block_strokes(page: &crate::page::PageSetup) -> (f32, f32) {
    use crate::page::{FrameKind, MM_TO_PT};
    let outer = match page.frame.kind {
        FrameKind::Norm => 0.7,
        FrameKind::Simple => 0.5,
        FrameKind::None => 0.35,
    };
    (outer * MM_TO_PT, 0.18 * MM_TO_PT)
}

/// Rahmen, Trennlinien (je Start, Ende in pt relativ zum Blatt) und Texte des Schriftkopfs.
pub fn title_block_parts(page: &crate::page::PageSetup, sheet: (f32, f32), vars: &crate::page::PageVars) -> (Rect, Vec<[Pos2; 2]>, Vec<TbText>) {
    let tb = &page.title_block;
    let ((x, y, w, h), cells) = page.title_cells(sheet);
    let outer = Rect::from_min_size(pos2(x, y), vec2(w, h));
    let mut lines = Vec::new();
    let mut texts = Vec::new();
    let (label_pt, value_pt, title_pt) = tb.fonts();
    let (pad, over, under) = tb.padding();
    let row = tb.row_pt(false);
    for c in &cells {
        if c.y > y + 0.1 {
            lines.push([pos2(c.x, c.y), pos2(c.x + c.w, c.y)]);
        }
        if c.x > x + 0.1 {
            lines.push([pos2(c.x, c.y), pos2(c.x, c.y + c.h)]);
        }
        let Some((label, value)) = tb.fields.get(c.field) else { continue };
        let inner = c.w - 2.0 * pad;
        let (l, ls) = fit_text(&crate::i18n::tr_dyn(label), label_pt, inner, false);
        let base = c.y + over + ls;
        let text = vars.fill(value);
        let value = if c.big {
            // Titel mittig zwischen Bezeichnung und unterem Rand
            let room = (c.y + c.h - base - pad * 0.4).max(0.0);
            let parts = title_lines(&text, title_pt, inner, room);
            let n = parts.len() as f32;
            let size = parts.first().map_or(title_pt, |p| p.1);
            let block = size * (0.72 + (n - 1.0) * TITLE_LEADING);
            let first = base + (room - block) / 2.0 + size * 0.72;
            parts.into_iter().enumerate().map(|(i, (t, sz))| (t, sz, pos2(c.x + pad, first + i as f32 * size * TITLE_LEADING))).collect()
        } else {
            // gleiche Grundlinie wie die einzeiligen Felder daneben; neben einem Titel in derselben
            // Zeile (etwas höher als sonst) unten
            let low = if c.h < 1.9 * row { c.h } else { row };
            let (v, vs) = fit_text(&text, value_pt, inner, false);
            vec![(v, vs, pos2(c.x + pad, c.y + low - under))]
        };
        texts.push(TbText { label: (l, ls, pos2(c.x + pad, base)), value, bold: c.big });
    }
    (outer, lines, texts)
}

/// Schriftkopf auf dem Bildschirm: Blatt links oben bei `top`, `k` Bildpunkte je pt.
#[allow(clippy::too_many_arguments)]
pub fn paint_title_block(painter: &egui::Painter, page: &crate::page::PageSetup, sheet: (f32, f32), top: Pos2, k: f32, vars: &crate::page::PageVars, paper: Color32, ink: Color32) {
    let (outer, lines, texts) = title_block_parts(page, sheet, vars);
    let at = |p: Pos2| top + p.to_vec2() * k;
    let r = Rect::from_min_max(at(outer.min), at(outer.max));
    painter.rect_filled(r, 0.0, paper);
    let (edge, line) = title_block_strokes(page);
    let thin = egui::Stroke::new((line * k).max(0.6), ink.gamma_multiply(0.7));
    for [a, b] in lines {
        painter.line_segment([at(a), at(b)], thin);
    }
    painter.rect_stroke(r, 0.0, egui::Stroke::new((edge * k).max(1.0), ink.gamma_multiply(0.9)), egui::StrokeKind::Middle);
    if page.title_block.fonts().0 * k < 3.0 {
        return;
    }
    for t in texts {
        painter.text(at(t.label.2) + vec2(0.0, t.label.1 * k * 0.22), Align2::LEFT_BOTTOM, &t.label.0, egui::FontId::new(t.label.1 * k, family(false)), ink.gamma_multiply(0.65));
        for (text, size, p) in &t.value {
            painter.text(at(*p) + vec2(0.0, size * k * 0.22), Align2::LEFT_BOTTOM, text, egui::FontId::new(size * k, family(t.bold)), ink);
        }
    }
}

/// Schriftkopf als SVG, Blatt links oben bei `(x0, y0)` pt.
#[allow(clippy::too_many_arguments)]
pub(super) fn svg_title_block(out: &mut String, page: &crate::page::PageSetup, sheet: (f32, f32), x0: f32, y0: f32, vars: &crate::page::PageVars, paper: &str, ink: Color32, font: &str) {
    let (outer, lines, texts) = title_block_parts(page, sheet, vars);
    let o = outer.translate(vec2(x0, y0));
    out.push_str(&format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{paper}\"/>\n", o.min.x, o.min.y, o.width(), o.height()));
    let (edge, line) = title_block_strokes(page);
    let thin = rgba(ink.gamma_multiply(0.7));
    for [a, b] in lines {
        out.push_str(&format!("<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{thin}\" stroke-width=\"{line:.2}\"/>\n", a.x + x0, a.y + y0, b.x + x0, b.y + y0));
    }
    out.push_str(&format!("<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{edge:.2}\"/>\n", o.min.x, o.min.y, o.width(), o.height(), rgba(ink.gamma_multiply(0.9))));
    let dim = rgba(ink.gamma_multiply(0.65));
    for t in texts {
        out.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{font}\" font-size=\"{:.2}\" fill=\"{dim}\">{}</text>\n",
            t.label.2.x + x0,
            t.label.2.y + y0,
            t.label.1,
            esc(&t.label.0)
        ));
        for (text, size, p) in &t.value {
            out.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{font}\" font-size=\"{size:.2}\" font-weight=\"{}\" fill=\"{}\">{}</text>\n",
                p.x + x0,
                p.y + y0,
                if t.bold { "bold" } else { "normal" },
                rgba(ink),
                esc(text)
            ));
        }
    }
}

/// Rahmen auf dem Bildschirm: Blatt links oben bei `top`, `k` Bildpunkte je pt.
pub fn paint_frame(painter: &egui::Painter, page: &crate::page::PageSetup, sheet: (f32, f32), top: Pos2, k: f32, ink: Color32) {
    if !page.frame.on() {
        return;
    }
    let parts = page.frame.parts(sheet);
    let at = |p: (f32, f32)| top + vec2(p.0, p.1) * k;
    for l in &parts.lines {
        let w = (l.width_mm * crate::page::MM_TO_PT * k).max(if l.width_mm >= 0.5 { 1.2 } else { 0.6 });
        painter.line_segment([at(l.a), at(l.b)], egui::Stroke::new(w, ink.gamma_multiply(if l.width_mm >= 0.5 { 0.9 } else { 0.6 })));
    }
    let size = crate::page::FRAME_LABEL_PT * k;
    if size >= 4.0 {
        for (p, t) in &parts.labels {
            painter.text(at(*p), Align2::CENTER_CENTER, t, egui::FontId::new(size, family(false)), ink.gamma_multiply(0.75));
        }
    }
}

/// Rahmen als SVG, Blatt links oben bei `(x0, y0)` pt.
pub(super) fn svg_frame(out: &mut String, page: &crate::page::PageSetup, sheet: (f32, f32), x0: f32, y0: f32, ink: Color32, font: &str) {
    if !page.frame.on() {
        return;
    }
    let parts = page.frame.parts(sheet);
    for l in &parts.lines {
        out.push_str(&format!(
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"square\"/>\n",
            l.a.0 + x0,
            l.a.1 + y0,
            l.b.0 + x0,
            l.b.1 + y0,
            rgba(ink.gamma_multiply(if l.width_mm >= 0.5 { 0.9 } else { 0.6 })),
            l.width_mm * crate::page::MM_TO_PT
        ));
    }
    let col = rgba(ink.gamma_multiply(0.75));
    for (p, t) in &parts.labels {
        out.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{font}\" font-size=\"{:.2}\" fill=\"{col}\" text-anchor=\"middle\">{}</text>\n",
            p.0 + x0,
            p.1 + y0 + crate::page::FRAME_LABEL_PT * 0.35,
            crate::page::FRAME_LABEL_PT,
            esc(t)
        ));
    }
}

/// Map auf ihre Blätter gesetzt (Maße in Punkt), für PDF und Druck: ein SVG über alle Blätter,
/// das `render_pdf_pages` in Seiten schneidet. `vars(n)` liefert die Platzhalter für Blatt `n`.
#[allow(clippy::too_many_arguments)]
pub fn svg_page(build: &dyn Fn((f32, f32), Pos2, f32) -> String, theme: &Theme, page: &crate::page::PageSetup, sheets: &crate::page::Sheets, transparent: bool, vars: &dyn Fn(u32) -> crate::page::PageVars) -> String {
    let z = sheets.scale;
    let (pw, ph) = (sheets.cols as f32 * sheets.page.0, sheets.rows as f32 * sheets.page.1);
    let origin = pos2(-sheets.origin.0 * z, -sheets.origin.1 * z);
    let mut body = build((pw, ph), origin, z);
    let bg = if page.background && transparent { "none".into() } else if page.background { rgba(theme.background) } else { "#ffffff".into() };
    if page.has_header() || page.has_footer() || page.title_block.visible() || page.frame.on() {
        let font = &svg_family(current_font().unwrap_or(crate::fonts::DEFAULT));
        let ink = if page.background { theme.text } else { Color32::from_gray(40) };
        let col = rgba(if page.background { theme.text.gamma_multiply(0.7) } else { Color32::from_gray(90) });
        let paper = if page.background && !transparent { rgba(theme.background) } else { "#ffffff".into() };
        for r in 0..sheets.rows {
            for c in 0..sheets.cols {
                let (x0, y0) = (c as f32 * sheets.page.0, r as f32 * sheets.page.1);
                let n = r * sheets.cols + c + 1;
                let v = vars(n);
                svg_frame(&mut body, page, sheets.page, x0, y0, ink, font);
                for (text, x, y, anchor, size) in head_foot(page, sheets.page, &v) {
                    body.push_str(&format!(
                        "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{font}\" font-size=\"{size:.1}\" fill=\"{col}\" text-anchor=\"{anchor}\">{}</text>\n",
                        x0 + x,
                        y0 + y,
                        esc(&text)
                    ));
                }
                if page.title_block.on_page(n, sheets.count()) {
                    svg_title_block(&mut body, page, sheets.page, x0, y0, &v, &paper, ink, font);
                }
            }
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{pw:.2}\" height=\"{ph:.2}\" viewBox=\"0 0 {pw:.2} {ph:.2}\">\n<rect width=\"100%\" height=\"100%\" fill=\"{bg}\"/>\n{body}</svg>\n"
    )
}

#[cfg(test)]
mod title_tests {
    use super::*;

    #[test]
    fn long_titles_use_two_lines_when_there_is_room() {
        let long = "Inbetriebnahme der Förderanlage in Halle 3";
        assert_eq!(title_lines("Kurz", 12.0, 200.0, 40.0), vec![("Kurz".to_string(), 12.0)]);
        let two = title_lines(long, 12.0, 200.0, 40.0);
        assert_eq!(two.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join(" "), long);
        assert!(two.len() == 2 && two[0].1 == two[1].1);
        // eine Zeile, wenn die Höhe nicht reicht oder es kein Leerzeichen gibt
        assert_eq!(title_lines(long, 12.0, 200.0, 15.0).len(), 1);
        assert_eq!(title_lines(&"x".repeat(80), 12.0, 200.0, 40.0).len(), 1);
    }

    /// Ein Text, der verkleinert genau passt, wird nicht zusätzlich gekürzt.
    #[test]
    fn shrunk_text_is_not_cut() {
        for w in 60..100 {
            let (t, s) = fit_text("Muster Maschinenbau GmbH", 7.65, w as f32, false);
            assert!(s >= 7.65 * 0.7 - 0.001 && (t.ends_with('…') == (w as f32 + 0.01 < 24.0 * 7.65 * 0.7 * 0.53)), "{w}: {t}");
        }
    }
}
