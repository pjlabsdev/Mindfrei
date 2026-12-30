//! Bausteine im Stil der Office-Dialoge und -Menüs (Word, Excel): Abschnittsband einer
//! Galerie, Menüzeile mit Häkchen und Symbol, flache Werkzeugschaltfläche, Navigationsleiste,
//! Vorlagen-Kachel mit Blattvorschau, Kopfzeile einer Tabelle.

use super::super::ribbon::Tok;
use super::super::icons::{self, Icon};
use super::super::motion;
use super::super::syslook::{button_name, explain, Gate};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

/// Was links in einer Menüzeile steht.
#[derive(Clone, Copy)]
pub enum Lead {
    None,
    Icon(Icon),
    /// Anteil an der Breite (Zwölftel) als kleiner Balken
    Span(u8),
    /// Art des Zeichnungsrahmens als kleines Blatt
    Frame(crate::page::FrameKind),
}

/// Graues Band über einem Abschnitt (wie „Integriert“ / „Benutzerdefiniert“ in Word).
pub fn band(ui: &mut Ui, k: &Tok, text: &str) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
    let fill = if k.dark { Color32::from_gray(58) } else { Color32::from_gray(238) };
    ui.painter().rect_filled(r, 0.0, fill);
    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), k.text);
}

/// Wie [`band`], mit Winkel und Anzahl: Ein Klick klappt den Abschnitt darunter auf oder zu.
pub fn fold_band(ui: &mut Ui, k: &Tok, text: &str, count: usize, open: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, true, open, text));
    let fill = if k.dark { Color32::from_gray(58) } else { Color32::from_gray(238) };
    let p = ui.painter();
    p.rect_filled(r, 0.0, if resp.hovered() || resp.has_focus() { k.hover } else { fill });
    // zugeklappt zeigt der Winkel nach rechts, aufgeklappt nach unten
    let turn = egui::emath::Rot2::from_angle((motion::flag(ui.ctx(), resp.id.with("pj_open"), open, motion::QUICK) - 1.0) * std::f32::consts::FRAC_PI_2);
    let c = pos2(r.left() + 13.0, r.center().y);
    p.add(Shape::line([vec2(-3.5, -1.75), vec2(0.0, 1.75), vec2(3.5, -1.75)].map(|v| c + turn * v).to_vec(), Stroke::new(1.2, k.dim)));
    let name = p.text(pos2(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), k.text);
    p.text(pos2(name.right() + 8.0, r.center().y), Align2::LEFT_CENTER, count.to_string(), FontId::proportional(12.0), k.dim);
    resp
}

/// Menüzeile: links Häkchen oder Symbol, dann Text, rechts optional ein grauer Zusatz. So breit wie
/// das Menü und nie schmaler als der längste Eintrag: Übersetzungen und die Schrift vom Mac sind breiter.
pub fn menu_row(ui: &mut Ui, k: &Tok, lead: Lead, text: &str, extra: &str, checked: bool, gate: impl Into<Gate>) -> Response {
    let gate = gate.into();
    let enabled = gate.open();
    let fg = if enabled { k.text } else { k.disabled };
    let (label, more) = (one_line(ui, text, 13.0, fg), one_line(ui, extra, 12.0, k.dim));
    let need = 36.0 + label.size().x + 12.0 + if extra.is_empty() { 0.0 } else { more.size().x + 10.0 };
    // gemerkt: So werden auch die kürzeren Einträge darüber so breit
    let id = ui.scope_id().with("pj_menu_row");
    let longest = ui.data_mut(|d| {
        let w = d.get_temp_mut_or_default::<f32>(id);
        *w = w.max(need);
        *w
    });
    let w = ui.available_width().max(200.0).max(longest);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if checked {
        p.rect_filled(r, 3.0, k.accent_soft);
    } else if enabled && resp.hovered() {
        p.rect_filled(r, 3.0, k.hover);
    }
    let lead_rect = Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(20.0, 20.0));
    match lead {
        Lead::None => {
            if checked {
                check_mark(p, lead_rect.center(), k.accent);
            }
        }
        Lead::Icon(i) => icons::paint(p, lead_rect, i, fg, k.accent),
        Lead::Span(s) => {
            let bar = Rect::from_center_size(lead_rect.center(), vec2(18.0, 8.0));
            p.rect_stroke(bar, 1.0, Stroke::new(1.0, k.dim), StrokeKind::Inside);
            let fill = Rect::from_min_size(bar.min, vec2(bar.width() * s.min(12) as f32 / 12.0, bar.height()));
            p.rect_filled(fill, 1.0, if checked { k.accent } else { k.dim });
        }
        Lead::Frame(kind) => frame_glyph(p, lead_rect, kind, if checked { k.accent } else { fg }),
    }
    p.galley(Align2::LEFT_CENTER.anchor_size(pos2(r.left() + 36.0, r.center().y), label.size()).min, label, fg);
    if !extra.is_empty() {
        p.galley(Align2::RIGHT_CENTER.anchor_size(pos2(r.right() - 10.0, r.center().y), more.size()).min, more, k.dim);
    }
    if enabled { resp } else { explain(resp, &gate, button_name(text, ""), "", false) }
}

/// Eine Zeile Text; was sehr lang ist (ein eigener Name), endet mit „…“.
fn one_line(ui: &Ui, text: &str, size: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), FontId::proportional(size), color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(420.0);
    ui.painter().layout_job(job)
}

/// Kleines Blatt mit der Art des Rahmens: ohne, einfache Linie, Normrahmen mit Feldern.
fn frame_glyph(p: &egui::Painter, r: Rect, kind: crate::page::FrameKind, c: Color32) {
    use crate::page::FrameKind;
    let sheet = Rect::from_center_size(r.center(), vec2(18.0, 13.0));
    p.rect_stroke(sheet, 1.0, Stroke::new(1.0, c.gamma_multiply(0.6)), StrokeKind::Inside);
    match kind {
        FrameKind::None => {}
        FrameKind::Simple => {
            p.rect_stroke(sheet.shrink(2.5), 0.0, Stroke::new(1.4, c), StrokeKind::Inside);
        }
        FrameKind::Norm => {
            let inner = Rect::from_min_max(sheet.min + vec2(4.0, 2.5), sheet.max - vec2(2.5, 2.5));
            p.rect_stroke(inner, 0.0, Stroke::new(1.4, c), StrokeKind::Inside);
            let cx = inner.center().x;
            p.line_segment([pos2(cx, sheet.top()), pos2(cx, inner.top())], Stroke::new(1.0, c));
            p.line_segment([pos2(cx, inner.bottom()), pos2(cx, sheet.bottom())], Stroke::new(1.0, c));
        }
    }
}

/// Häkchen wie in Office-Menüs.
pub fn check_mark(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let s = Stroke::new(1.8, color);
    p.line_segment([c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5)], s);
    p.line_segment([c + vec2(-1.5, 3.5), c + vec2(5.0, -4.0)], s);
}

/// Flache Schaltfläche mit Symbol und Text (Werkzeugleiste oben in Office-Dialogen); `tip`: Infotext.
pub fn tool_button(ui: &mut Ui, k: &Tok, icon: Icon, text: &str, tip: &str, gate: impl Into<Gate>) -> Response {
    let gate = gate.into();
    let enabled = gate.open();
    let font = FontId::proportional(13.0);
    let tw = ui.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font.clone(), k.text).size().x);
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 36.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    if enabled && resp.is_pointer_button_down_on() {
        p.rect_filled(r, 4.0, k.pressed);
    } else if enabled && resp.hovered() {
        p.rect_filled(r, 4.0, k.hover);
    }
    let fg = if enabled { k.text } else { k.disabled };
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 15.0, r.center().y), vec2(20.0, 20.0)), icon, fg, if enabled { k.accent } else { k.disabled });
    p.text(pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, text, font, fg);
    explain(resp, &gate, button_name(text, tip), tip, false)
}

/// Senkrechte Trennlinie zwischen Gruppen der Werkzeugleiste.
pub fn tool_separator(ui: &mut Ui, k: &Tok) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 28.0), Sense::hover());
    ui.painter().line_segment([pos2(r.center().x, r.top() + 5.0), pos2(r.center().x, r.bottom() - 5.0)], Stroke::new(1.0, k.separator));
}

/// Eintrag der Navigationsleiste links (gewählt: Akzentbalken und helle Fläche).
pub fn nav_item(ui: &mut Ui, k: &Tok, icon: Icon, text: &str, count: usize, selected: bool) -> Response {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let p = ui.painter();
    if selected {
        p.rect_filled(r, 4.0, k.accent_soft);
        p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 7.0), vec2(3.0, r.height() - 14.0)), 1.5, k.accent);
    } else if resp.hovered() {
        p.rect_filled(r, 4.0, k.hover);
    }
    icons::paint(p, Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(20.0, 20.0)), icon, k.text, k.accent);
    let font = FontId::proportional(13.0);
    p.text(pos2(r.left() + 36.0, r.center().y), Align2::LEFT_CENTER, text, font.clone(), k.text);
    p.text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, count.to_string(), FontId::proportional(12.0), k.dim);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, text));
    resp
}

/// Kachel einer Vorlage: Blattvorschau, darunter der Name; Abzeichen (Standard für neue Maps, in dieser Map verwendet).
pub fn sheet_tile(ui: &mut Ui, k: &Tok, size: Vec2, name: &str, selected: bool, (is_default, in_use): (bool, bool), paint: impl FnOnce(&egui::Painter, Rect)) -> Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, ui.is_enabled(), selected, name));
    let p = ui.painter();
    if selected {
        p.rect_filled(r, 4.0, k.accent_soft);
        p.rect_stroke(r, 4.0, Stroke::new(2.0, k.accent), StrokeKind::Inside);
    } else if resp.hovered() {
        p.rect_filled(r, 4.0, k.hover);
        p.rect_stroke(r, 4.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
    }
    let thumb = Rect::from_min_max(r.min + vec2(6.0, 6.0), pos2(r.right() - 6.0, r.bottom() - 26.0));
    paint(p, thumb);
    // Name in einer Zeile, zu lange mit „…“ gekürzt (wie in Office-Galerien)
    let mut job = egui::text::LayoutJob::single_section(name.to_string(), egui::TextFormat::simple(FontId::proportional(12.0), k.text));
    job.wrap = egui::text::TextWrapping { max_width: r.width() - 8.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let at = pos2(r.center().x - galley.size().x / 2.0, r.bottom() - 23.0);
    ui.painter().galley(at, galley, k.text);
    let mut x = thumb.right() - 2.0;
    if is_default {
        badge(ui.painter(), pos2(x, thumb.top() + 2.0), "★", k.accent, k.on_accent);
        x -= 20.0;
    }
    if in_use {
        badge(ui.painter(), pos2(x, thumb.top() + 2.0), "✓", Color32::from_rgb(0x10, 0x7C, 0x10), Color32::WHITE);
    }
    resp
}

fn badge(p: &egui::Painter, right_top: egui::Pos2, s: &str, bg: Color32, fg: Color32) {
    let r = Rect::from_min_size(right_top - vec2(18.0, 0.0), vec2(18.0, 18.0));
    p.circle_filled(r.center(), 9.0, bg);
    p.text(r.center(), Align2::CENTER_CENTER, s, FontId::proportional(11.0), fg);
}

/// Kopfzeile einer Tabelle mit festen Spaltenbreiten.
pub fn table_header(ui: &mut Ui, k: &Tok, cols: &[(&str, f32)]) {
    let w: f32 = cols.iter().map(|c| c.1).sum();
    let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 0.0, if k.dark { Color32::from_gray(58) } else { Color32::from_gray(242) });
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, k.border));
    let mut x = r.left();
    for (i, (t, cw)) in cols.iter().enumerate() {
        if i > 0 {
            p.line_segment([pos2(x, r.top() + 5.0), pos2(x, r.bottom() - 5.0)], Stroke::new(1.0, k.separator));
        }
        p.text(pos2(x + 8.0, r.center().y), Align2::LEFT_CENTER, *t, FontId::proportional(12.0), k.dim);
        x += cw;
    }
}

/// Platz für einen Hintergrund, der erst nach dem Inhalt feststeht (Zeilen einer Tabelle).
pub fn reserve(ui: &Ui) -> egui::layers::ShapeIdx {
    ui.painter().add(Shape::Noop)
}

/// Warnsymbol einer Office-Rückfrage (gelbes Dreieck mit Ausrufezeichen).
pub fn warning_icon(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(36.0, 34.0), Sense::hover());
    let c = r.center();
    let pts = vec![pos2(c.x, r.top() + 2.0), pos2(r.right() - 2.0, r.bottom() - 2.0), pos2(r.left() + 2.0, r.bottom() - 2.0)];
    ui.painter().add(Shape::convex_polygon(pts, Color32::from_rgb(0xF2, 0xC8, 0x11), Stroke::new(1.0, Color32::from_rgb(0xC9, 0xA0, 0x00))));
    ui.painter().text(c + vec2(0.0, 4.0), Align2::CENTER_CENTER, "!", FontId::proportional(18.0), Color32::from_gray(30));
}
