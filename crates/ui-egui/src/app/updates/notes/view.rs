//! Zeichnet Release Notes so, wie GitHub sie zeigt: Überschriften mit Linie darunter, Punkte, Links.

use crate::app::focus_shown::Follow as _;
use super::inline::{spans, Span};
use super::{parse, Block, Mark};
use crate::app::ribbon::Tok;
use egui::{pos2, vec2, Color32, FontFamily, FontId, Margin, Rect, RichText, Sense, Stroke, Ui};

const SIZE: f32 = 13.5;
/// Breite vor dem Text eines Listenpunkts
const INDENT: f32 = 20.0;

/// Fläche mit den Release Notes, die sich rollen lässt.
pub(in crate::app::updates) fn show(ui: &mut Ui, src: &str) {
    let k = Tok::palette(crate::app::ribbon::ui_dark());
    // so viel vom Text zeigen, wie neben Kopf und Schaltflächen ins Fenster passt
    let room = (ui.ctx().content_rect().height() - 360.0).clamp(120.0, 400.0);
    ui.add_space(4.0);
    egui::Frame::new().fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(6).inner_margin(Margin { left: 16, right: 4, top: 4, bottom: 4 }).show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).follow(ui, |ui| {
            // rechts Platz für die Bildlaufleiste
            egui::Frame::new().inner_margin(Margin { left: 0, right: 14, top: 8, bottom: 10 }).show(ui, |ui| text(ui, &k, src));
        });
    });
    ui.add_space(4.0);
}

fn text(ui: &mut Ui, k: &Tok, src: &str) {
    // die Abstände stehen zwischen den Blöcken, nicht zwischen den Zeilen
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let mut last: Option<Block> = None;
    for b in parse(src) {
        if let Some(l) = &last {
            ui.add_space(gap(l, &b));
        }
        block(ui, k, &b);
        last = Some(b);
    }
}

fn gap(above: &Block, b: &Block) -> f32 {
    match (above, b) {
        (_, Block::Heading(1 | 2, _)) => 18.0,
        (_, Block::Heading(..)) => 14.0,
        (Block::Heading(1 | 2, _), _) => 9.0,
        (Block::Heading(..), _) => 6.0,
        (Block::Item(_), Block::Item(_)) => 4.0,
        _ => 10.0,
    }
}

fn block(ui: &mut Ui, k: &Tok, b: &Block) {
    match b {
        Block::Heading(level, t) => {
            let size = [21.0, 18.0, 15.5, 14.0][(*level).clamp(1, 4) - 1];
            lines(ui, k, t, size, true, k.text);
            if *level <= 2 {
                ui.add_space(5.0);
                rule(ui, k);
            }
        }
        Block::Para(t) => lines(ui, k, t, SIZE, false, k.text),
        Block::Item(i) => {
            ui.horizontal_top(|ui| {
                ui.add_space(INDENT * i.level as f32);
                let row = ui.fonts_mut(|f| f.row_height(&FontId::proportional(SIZE)));
                let (r, _) = ui.allocate_exact_size(vec2(INDENT, row), Sense::hover());
                mark(ui, k, i.mark, i.level, r);
                ui.vertical(|ui| lines(ui, k, &i.text, SIZE, false, k.text));
            });
        }
        Block::Quote(t) => {
            let r = ui.horizontal_top(|ui| {
                ui.add_space(14.0);
                ui.vertical(|ui| lines(ui, k, t, SIZE, false, k.dim));
            });
            let r = r.response.rect;
            ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0, k.separator);
        }
        Block::Code(t) => {
            egui::Frame::new().fill(code_fill(k)).corner_radius(6).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t).font(FontId::monospace(SIZE - 1.0)).color(k.text));
            });
        }
        Block::Rule => rule(ui, k),
    }
}

fn rule(ui: &mut Ui, k: &Tok) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, k.separator));
}

fn mark(ui: &Ui, k: &Tok, mark: Mark, level: usize, r: Rect) {
    let p = ui.painter();
    let c = pos2(r.left() + 9.0, r.center().y + 1.0);
    let square = |half: f32| Rect::from_center_size(c, vec2(2.0 * half, 2.0 * half));
    match mark {
        Mark::Dot if level == 0 => {
            p.circle_filled(c, 2.4, k.text);
        }
        Mark::Dot if level == 1 => {
            p.circle_stroke(c, 2.2, Stroke::new(1.0, k.text));
        }
        Mark::Dot => {
            p.rect_filled(square(2.0), 0, k.text);
        }
        Mark::Number(n) => {
            p.text(r.right_center() - vec2(5.0, 0.0), egui::Align2::RIGHT_CENTER, format!("{n}."), FontId::proportional(SIZE), k.text);
        }
        Mark::Task(done) => {
            p.rect_stroke(square(5.0), 2, Stroke::new(1.0, k.dim), egui::StrokeKind::Inside);
            if done {
                p.add(egui::Shape::line(vec![c + vec2(-2.6, 0.2), c + vec2(-0.8, 2.2), c + vec2(2.8, -2.2)], Stroke::new(1.4, k.accent)));
            }
        }
    }
}

fn code_fill(k: &Tok) -> Color32 {
    if k.dark { Color32::from_gray(70) } else { Color32::from_gray(234) }
}

/// Text mit Auszeichnungen und Links, in der verfügbaren Breite umbrochen.
fn lines(ui: &mut Ui, k: &Tok, src: &str, size: f32, bold: bool, color: Color32) {
    for line in split(spans(src)) {
        ui.horizontal_wrapped(|ui| {
            for word in groups(line) {
                // „(#12)“ bleibt zusammen, auch wenn nur die Nummer ein Link ist
                if word.len() > 1 {
                    let wide: f32 = word.iter().map(|s| ui.painter().layout_no_wrap(s.text.clone(), font(s, size, bold), color).size().x).sum();
                    if wide > ui.available_size_before_wrap().x {
                        ui.end_row();
                    }
                }
                for s in &word {
                    piece(ui, k, s, size, bold, color);
                }
            }
        });
    }
}

fn font(s: &Span, size: f32, bold: bool) -> FontId {
    match (s.code, bold || s.bold) {
        (true, _) => FontId::monospace(size - 1.0),
        (_, true) => FontId::new(size, FontFamily::Name("bold".into())),
        _ => FontId::proportional(size),
    }
}

fn piece(ui: &mut Ui, k: &Tok, s: &Span, size: f32, bold: bool, color: Color32) {
    let color = if s.link.is_some() { ui.visuals().hyperlink_color } else { color };
    let mut t = RichText::new(&s.text).font(font(s, size, bold)).color(color);
    if s.italic {
        t = t.italics();
    }
    if s.strike {
        t = t.strikethrough();
    }
    if s.code {
        t = t.background_color(code_fill(k));
    }
    match &s.link {
        Some(url) => ui.hyperlink_to(t, url),
        None => ui.label(t),
    };
}

/// Teilt die Stücke an den Zeilenumbrüchen.
fn split(all: Vec<Span>) -> Vec<Vec<Span>> {
    let mut out = vec![Vec::new()];
    for s in all {
        for (i, part) in s.text.split('\n').enumerate() {
            if i > 0 {
                out.push(Vec::new());
            }
            if let Some(line) = out.last_mut().filter(|_| !part.is_empty()) {
                line.push(Span { text: part.into(), ..s.clone() });
            }
        }
    }
    out
}

/// Fasst zusammen, was ohne Leerzeichen aneinanderstößt; gewöhnlicher Text bleibt in einem Stück.
pub(super) fn groups(line: Vec<Span>) -> Vec<Vec<Span>> {
    let mut out: Vec<Vec<Span>> = Vec::new();
    let mut word: Vec<Span> = Vec::new();
    for s in line {
        let part = |t: &str| Span { text: t.into(), ..s.clone() };
        // ein Link bleibt ganz
        let space = if s.link.is_some() { None } else { s.text.find(' ').zip(s.text.rfind(' ')) };
        let Some((first, last)) = space else {
            word.push(s);
            continue;
        };
        let (mut first, tail) = (first, &s.text[last + 1..]);
        if word.is_empty() {
            first = 0;
        } else if first > 0 {
            word.push(part(&s.text[..first]));
        }
        if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        out.push(vec![part(&s.text[first..=last])]);
        if !tail.is_empty() {
            word.push(part(tail));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    // ein einzelnes letztes Wort gehört wieder zum Text davor
    let mut joined: Vec<Vec<Span>> = Vec::new();
    for g in out {
        match (joined.last_mut().map(Vec::as_mut_slice), g.as_slice()) {
            (Some([a]), [b]) if a.link.is_none() && *a == (Span { text: a.text.clone(), ..b.clone() }) => a.text.push_str(&b.text),
            _ => joined.push(g),
        }
    }
    joined
}
