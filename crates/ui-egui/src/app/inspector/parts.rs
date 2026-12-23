//! Bausteine der Seitenleiste: Kopf, aufklappbare Abschnitte und Zeilen mit fester Beschriftungsspalte.

use super::*;
use crate::app::ribbon::Tok;
use egui::{Align2, Rangef, RichText, Role, Ui, WidgetInfo};

/// Platz rechts neben dem Inhalt, in dem der Rollbalken liegt
const EDGE: f32 = 11.0;
/// Höhe eines Feldes und damit einer Zeile
const ROW: f32 = 26.0;
/// Breite der Beschriftungen links von den Feldern
const LABEL: f32 = 96.0;
/// Höhe der Überschrift eines Abschnitts
const HEAD: f32 = 34.0;

/// Fester Kopf mit Titel und Schließen-Knopf, darunter `more`; `true` beim Klick auf Schließen.
pub(super) fn pane_head(ui: &mut Ui, title: &str, more: impl FnOnce(&mut Ui)) -> bool {
    let k = Tok::palette(ui.visuals().dark_mode);
    let margin = egui::Margin { right: EDGE as i8, ..Default::default() };
    egui::Frame::new()
        .inner_margin(margin)
        .show(ui, |ui| {
            let closed = ui
                .horizontal(|ui| {
                    ui.label(RichText::new(title).font(FontId::new(16.0, draw::ui_bold())));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ribbon::small(ui, &k, Icon::Close, "", "Eigenschaften schließen", false, true).clicked()
                    })
                    .inner
                })
                .inner;
            more(ui);
            ui.add_space(4.0);
            closed
        })
        .inner
}

/// Rollbarer Inhalt unter dem Kopf; der Rollbalken liegt im Rand, nicht über den Knöpfen am rechten Ende.
pub(super) fn scroll(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let edge = egui::Margin { right: EDGE as i8, ..Default::default() };
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(edge).show(ui, add);
}

/// Einzeiliger Text, der bei Platzmangel mit „…“ endet.
fn line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ui.painter().layout_job(job)
}

/// Getöntes Feld mit Farbstreifen, Text und einer Zeile darunter.
pub(super) fn card(ui: &mut Ui, k: &Tok, color: Color32, title: &str, sub: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let (a, b) = (
        line(ui, title, FontId::new(13.0, draw::ui_bold()), k.text, r.width() - 26.0),
        line(ui, sub, FontId::proportional(12.0), k.dim, r.width() - 26.0),
    );
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{title}, {sub}")));
    let p = ui.painter();
    p.rect_filled(r, 6.0, k.window);
    p.rect_filled(Rect::from_min_size(r.min + vec2(8.0, 9.0), vec2(4.0, 28.0)), 2.0, color);
    p.galley(r.min + vec2(20.0, 6.0), a, k.text);
    p.galley(r.min + vec2(20.0, 25.0), b, k.dim);
}

/// Wie ein Abschnitt erscheint, solange ihn niemand von Hand auf- oder zugeklappt hat.
#[derive(Default)]
pub(super) struct Sec {
    pub open: bool,
    /// jetzt aufklappen, weil ein Befehl ein Feld darin ansteuert
    pub reveal: bool,
    /// Kurzfassung des Inhalts, rechts neben der Überschrift, solange zugeklappt
    pub hint: String,
}

impl Sec {
    pub fn open() -> Self {
        Sec { open: true, ..Default::default() }
    }

    /// Offen, wenn der Punkt dazu etwas enthält
    pub fn filled(open: bool) -> Self {
        Sec { open, ..Default::default() }
    }
}

fn key(title: &str) -> egui::Id {
    egui::Id::unique(("pj_section", title))
}

/// Abschnitt mit anklickbarer Überschrift über die ganze Breite. Auf- und Zuklappen von Hand gilt
/// für alle Punkte und bleibt gespeichert.
pub(super) fn section(ui: &mut Ui, title: &str, sec: Sec, add: impl FnOnce(&mut Ui)) {
    let k = Tok::palette(ui.visuals().dark_mode);
    let key = key(title);
    let mut open = ui.data_mut(|d| d.get_persisted::<bool>(key)).unwrap_or(sec.open);
    if sec.reveal && !open {
        open = true;
        ui.data_mut(|d| d.insert_persisted(key, true));
    }
    let name = crate::i18n::tr(title);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD), Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_persisted(key, open));
    }
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, open, name));
    let p = ui.painter();
    p.hline(r.x_range(), r.top(), Stroke::new(1.0, k.separator));
    let hot = r.shrink2(vec2(0.0, 4.0));
    p.rect_filled(hot, 4.0, ribbon::button_fill(ui, &resp, &k, false, true));
    // Winkel: nach rechts zu, nach unten offen
    let c = pos2(r.left() + 8.0, r.center().y);
    let v = if open { [vec2(-3.5, -1.75), vec2(0.0, 1.75), vec2(3.5, -1.75)] } else { [vec2(-1.75, -3.5), vec2(1.75, 0.0), vec2(-1.75, 3.5)] };
    p.line(v.map(|d| c + d).to_vec(), Stroke::new(1.2, k.dim));
    let g = line(ui, name, FontId::new(13.0, draw::ui_bold()), k.text, r.width() - 28.0);
    let left = r.left() + 20.0 + g.size().x + 12.0;
    p.galley(pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, k.text);
    if !open && !sec.hint.is_empty() {
        let g = line(ui, &sec.hint, FontId::proportional(12.0), k.dim, r.right() - 6.0 - left);
        p.galley(Align2::RIGHT_CENTER.anchor_size(pos2(r.right() - 6.0, r.center().y), g.size()).min, g, k.dim);
    }
    if open {
        add(ui);
        ui.add_space(8.0);
    }
}

/// `n` Farbfelder nebeneinander, bei vielen Farben enger, damit sie in eine Zeile passen.
pub(super) fn colors(ui: &mut Ui, n: usize, add: impl FnOnce(&mut Ui)) {
    let gap = (ui.available_width() - 20.0 * n as f32) / n.saturating_sub(1).max(1) as f32;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2((gap - 0.1).clamp(3.0, 8.0), 6.0);
        add(ui);
    });
    ui.add_space(4.0);
}

/// Kleine graue Beschriftung über einem Feld.
pub(super) fn caption(ui: &mut Ui, text: &str) {
    let k = Tok::palette(ui.visuals().dark_mode);
    ui.label(RichText::new(crate::i18n::tr(text)).size(12.0).color(k.dim));
}

/// Zeile mit Beschriftung links; die Felder beginnen in allen Abschnitten an derselben Kante.
pub(super) fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let k = Tok::palette(ui.visuals().dark_mode);
    crate::app::syslook::field_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, _) = ui.allocate_exact_size(vec2(LABEL, ROW), Sense::hover());
        let g = line(ui, label, FontId::proportional(13.0), k.dim, r.width());
        ui.painter().with_clip_rect(ui.clip_rect().intersect(Rect::from_x_y_ranges(r.x_range(), Rangef::EVERYTHING))).galley(
            pos2(r.left(), r.center().y - g.size().y / 2.0),
            g,
            k.dim,
        );
        add(ui)
    })
    .inner
}

/// Anklickbare Zeile über die ganze Breite: Name und grau daneben der Inhalt; die gewählte ist getönt.
pub(super) fn pick_row(ui: &mut Ui, k: &Tok, on: bool, name: &str, value: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("{name} {value}")));
    let fill = if on { k.accent_soft } else { ribbon::button_fill(ui, &resp, k, false, true) };
    let (a, b) = (line(ui, name, FontId::proportional(13.0), k.text, LABEL - 8.0), line(ui, value, FontId::proportional(13.0), k.dim, r.width() - LABEL - 16.0));
    let p = ui.painter();
    p.rect_filled(r, 4.0, fill);
    p.galley(pos2(r.left() + 8.0, r.center().y - a.size().y / 2.0), a, k.text);
    p.galley(pos2(r.left() + LABEL + 8.0, r.center().y - b.size().y / 2.0), b, k.dim);
    resp.clicked()
}

/// Zahlenfeld mit Pfeilen. Beim Ziehen mit der Maus gilt der Wert erst beim Loslassen, damit nur
/// ein Rückgängig-Schritt entsteht; liefert den neuen Wert.
pub(super) fn number(ui: &mut Ui, id: &str, now: f32, range: std::ops::RangeInclusive<f32>, step: f64, unit: &str) -> Option<f32> {
    let key = ui.scope_id().with(id);
    let mut v = ui.data(|d| d.get_temp::<f32>(key)).unwrap_or(now);
    let r = crate::app::syslook::spin(ui, &mut v, range, step, 78.0, |d| d.max_decimals(1).suffix(unit));
    if r.dragged() {
        ui.data_mut(|d| d.insert_temp(key, v));
        return None;
    }
    ui.data_mut(|d| d.remove_temp::<f32>(key));
    ((r.drag_stopped() || r.changed()) && (v - now).abs() > 0.01).then_some(v)
}

/// Für Tests: alle Abschnitte aufklappen, damit jeder Text zu sehen ist.
#[cfg(test)]
pub(in crate::app) fn open_all(ctx: &egui::Context) {
    for t in ["Beziehung", "Inhalt", "Format", "Aufgabe", "Tags", "Symbole", "Zusammenfassung", "Umrandung", "Beziehungen", "Freies Thema", "Bild", "Callout", "Kommentare"] {
        ctx.data_mut(|d| d.insert_persisted(key(t), true));
    }
}
