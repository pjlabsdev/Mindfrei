//! Bausteine der Seitenleiste: Kopf, aufklappbare Abschnitte und Zeilen mit fester Beschriftungsspalte.

use super::*;
use crate::app::ribbon::Tok;
use crate::app::views::{contrast, legible};
use egui::{Align2, Rangef, RichText, Role, Ui, WidgetInfo};

/// Platz rechts neben dem Inhalt, in dem der Rollbalken liegt
const EDGE: f32 = 11.0;
/// Höhe eines Feldes und damit einer Zeile
const ROW: f32 = 26.0;
/// Breite der Beschriftungen links von den Feldern
pub(super) const LABEL: f32 = 96.0;
/// Höhe der Überschrift eines Abschnitts
const HEAD: f32 = 34.0;

/// Fester Kopf mit Titel und Schließen-Knopf, darunter `more`; `true` beim Klick auf Schließen.
pub(super) fn pane_head(ui: &mut Ui, title: &str, more: impl FnOnce(&mut Ui)) -> bool {
    let margin = egui::Margin { right: EDGE as i8, ..Default::default() };
    egui::Frame::new()
        .inner_margin(margin)
        .show(ui, |ui| {
            let closed = crate::app::syslook::pane_title(ui, title, None, "Eigenschaften schließen", |_, _| {});
            more(ui);
            ui.add_space(4.0);
            closed
        })
        .inner
}

/// Rollbarer Inhalt unter dem Kopf; der Rollbalken liegt im Rand, nicht über den Knöpfen am rechten Ende.
pub(super) fn scroll(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let edge = egui::Margin { right: EDGE as i8, ..Default::default() };
    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(edge).follow(ui, add);
}

/// Feld, in das ein Befehl führt: `focus` setzt die Schreibmarke hinein und rollt es ins Bild, `below`
/// ist der Platz darunter, der mit zu sehen sein soll. Leiste und Abschnitt gleiten erst auf, deshalb
/// rollt der Bereich mit, bis beide offen sind.
pub(in crate::app) fn land(ui: &Ui, r: &egui::Response, focus: bool, below: f32) {
    let key = egui::Id::unique("pj_land");
    let now = ui.input(|i| i.time);
    if focus {
        r.request_focus();
        ui.data_mut(|d| d.insert_temp(key, (r.id, now + f64::from(motion::LONG) + 0.1)));
    }
    let Some((id, until)) = ui.data(|d| d.get_temp::<(egui::Id, f64)>(key)) else { return };
    if id != r.id {
        return;
    }
    if now > until {
        ui.data_mut(|d| d.remove::<(egui::Id, f64)>(key));
        return;
    }
    let mut area = r.rect.expand2(vec2(0.0, 8.0));
    area.max.y += below;
    ui.scroll_to_rect_animation(area, None, egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

/// Einzeiliger Text, der bei Platzmangel mit „…“ endet.
pub(in crate::app) fn line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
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
    // eine dunkle Farbe wäre im dunklen Modus nicht zu sehen, eine helle im hellen
    let color = if contrast(color, k.window) < 1.8 { legible(color, k.window) } else { color };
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
    // wer darin schreibt, behält den Abschnitt offen, auch wenn das Feld gerade leer ist
    let within = key.with("pj_within");
    let writing = || {
        let id = ui.memory(|m| m.focused())?;
        let field = ui.ctx().viewport(|v| v.prev_pass.widgets.get(id).filter(|w| w.layer_id == ui.layer_id()).map(|w| w.rect))?;
        ui.data(|d| d.get_temp::<egui::Rect>(within)).filter(|r| r.contains(field.center()))
    };
    let mut open = ui.data_mut(|d| d.get_persisted::<bool>(key)).unwrap_or_else(|| sec.open || writing().is_some());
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
    resp.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, true, open, name));
    let p = ui.painter();
    p.hline(r.x_range(), r.top(), Stroke::new(1.0, k.separator));
    let hot = r.shrink2(vec2(0.0, 4.0));
    p.rect_filled(hot, 4.0, ribbon::button_fill(ui, &resp, &k, false, true));
    // Winkel: nach rechts zu, nach unten offen
    let c = pos2(r.left() + 8.0, r.center().y);
    let turn = egui::emath::Rot2::from_angle(-std::f32::consts::FRAC_PI_2 * (1.0 - motion::flag(ui.ctx(), key.with("pj_turn"), open, motion::SHORT)));
    let v = [vec2(-3.5, -1.75), vec2(0.0, 1.75), vec2(3.5, -1.75)].map(|d| turn * d);
    p.line(v.map(|d| c + d).to_vec(), Stroke::new(1.2, k.dim));
    let g = line(ui, name, FontId::new(13.0, draw::ui_bold()), k.text, r.width() - 28.0);
    let left = r.left() + 20.0 + g.size().x + 12.0;
    p.galley(pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, k.text);
    if !open && !sec.hint.is_empty() {
        let g = line(ui, &sec.hint, FontId::proportional(12.0), k.dim, r.right() - 6.0 - left);
        p.galley(Align2::RIGHT_CENTER.anchor_size(pos2(r.right() - 6.0, r.center().y), g.size()).min, g, k.dim);
    }
    // der Inhalt klappt auf und zu, was darunter steht, rückt mit
    let mut body = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), key.with("pj_body"), open);
    body.set_open(open);
    let shown = body.show_body_unindented(ui, |ui| {
        // eigene Kennungen: „Strichart“ gibt es in mehreren Abschnitten
        ui.push_id(title, add);
        ui.add_space(8.0);
    });
    ui.data_mut(|d| match shown {
        Some(r) => _ = d.insert_temp(within, r.response.rect),
        None => d.remove::<egui::Rect>(within),
    });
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

/// Mitte der leeren Seitenleiste: Symbol, was fehlt, und was man tun kann (deutsche Schlüssel).
pub(super) fn empty(ui: &mut Ui, title: &str, text: &str) {
    let k = Tok::palette(ui.visuals().dark_mode);
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::Selection, k.dim, k.accent);
        ui.add_space(8.0);
        ui.label(RichText::new(crate::i18n::tr(title)).font(FontId::new(14.0, draw::ui_bold())).color(k.text));
        ui.add_space(4.0);
        ui.set_max_width(230.0);
        ui.label(RichText::new(crate::i18n::tr(text)).size(12.5).color(k.dim));
    });
}

/// Kleine graue Beschriftung über einem Feld.
pub(super) fn caption(ui: &mut Ui, text: &str) {
    note(ui, crate::i18n::tr(text));
}

/// Kleiner grauer Text, schon übersetzt.
pub(super) fn note(ui: &mut Ui, text: &str) {
    let k = Tok::palette(ui.visuals().dark_mode);
    ui.label(RichText::new(text).size(12.0).color(k.dim));
}

/// Zeile mit Beschriftung links; die Felder beginnen in allen Abschnitten an derselben Kante.
pub(super) fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let k = Tok::palette(ui.visuals().dark_mode);
    crate::app::syslook::field_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let (r, resp) = ui.allocate_exact_size(vec2(LABEL, ROW), Sense::hover());
        // gezeichneter Text: So finden ihn Vorleseprogramme und die Namen der Felder daneben
        resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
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
    let b = line(ui, value, FontId::proportional(13.0), k.dim, r.width() - LABEL - 16.0);
    // ein langer Name nutzt den Platz, den der Inhalt frei lässt
    let room = if value.is_empty() { r.width() - 16.0 } else { r.width() - b.size().x - 28.0 };
    let a = line(ui, name, FontId::proportional(13.0), k.text, room.max(LABEL - 8.0));
    let x = r.left() + (LABEL + 8.0).max(a.size().x + 20.0);
    let p = ui.painter();
    p.rect_filled(r, 4.0, fill);
    p.galley(pos2(r.left() + 8.0, r.center().y - a.size().y / 2.0), a, k.text);
    p.galley(pos2(x, r.center().y - b.size().y / 2.0), b, k.dim);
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
    ((r.drag_stopped() || r.changed()) && (now.is_nan() || (v - now).abs() > 0.01)).then_some(v)
}

/// Für Tests: alle Abschnitte aufklappen, damit jeder Text zu sehen ist.
#[cfg(test)]
pub(in crate::app) fn open_all(ctx: &egui::Context) {
    for t in ["Beziehung", "Füllung", "Linie", "Astlinie", "Schatten", "Leuchten", "Größe", "Eigenschaften", "Bildkorrekturen", "Schrift", "Textfüllung", "Textfeld", "Text und Notiz", "Aufgabe", "Tags", "Symbole", "Zusammenfassung", "Umrandung", "Beziehungen", "Freies Thema", "Bild", "Callout", "Kommentare"] {
        ctx.data_mut(|d| d.insert_persisted(key(t), true));
    }
}

/// Regler für den Fortschritt samt Zahl, so breit wie die Felder. Das zweite Ergebnis: Er wurde gesetzt;
/// ein Klick bei 0 zählt auch dann, wenn vorher keiner da war (`had`).
pub(super) fn progress_slider(ui: &mut Ui, p: &mut f32, had: bool) -> (egui::Response, bool) {
    let slider = crate::app::syslook::Slider::new(p, 0.0..=100.0).step_by(5.0).fixed_decimals(0).suffix(" %");
    let track = (ui.available_width() - slider.value_width(ui) - ui.spacing().item_spacing.x).max(40.0);
    ui.spacing_mut().slider_width = track;
    // nebeneinander auch dort, wo sonst alles untereinander steht
    let r = ui.horizontal(|ui| ui.add(slider)).inner;
    let on_track = r.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| p.x <= r.rect.left() + track);
    let set = r.changed() || (on_track && !had);
    (r, set)
}
