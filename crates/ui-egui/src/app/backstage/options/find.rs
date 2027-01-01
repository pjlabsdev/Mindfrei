//! Suchfeld der Einstellungen. Gesucht wird in den Beschriftungen, Abschnitten und Erklärungen aller
//! Seiten und in verwandten Wörtern. Das Verzeichnis entsteht aus den Seiten selbst: Sie laufen beim
//! Beginn einer Suche einmal unsichtbar durch, und die Bausteine melden ihre Zeilen. So fehlt nie eine.

use super::*;
use crate::i18n::{tr, trf};
use mindfrei_core::matching::{ranges, Matching};

/// So lange leuchtet die gefundene Zeile (Sekunden).
const GLOW: f64 = 2.2;
/// So viele Treffer stehen höchstens da.
const MOST: usize = 30;

/// Eine Einstellung, wie sie auf ihrer Seite steht; die Texte auf Deutsch, also als Schlüssel.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct Entry {
    cat: OptCat,
    band: String,
    /// leer = der Abschnitt selbst
    label: String,
    about: String,
}

/// Was die Bausteine gerade zusätzlich tun.
#[derive(Clone, Default)]
enum Mode {
    #[default]
    Off,
    /// Zeilen melden
    Collect(OptCat, String, Vec<Entry>),
    /// zu dieser Zeile rollen und sie hervorheben, seit wann
    Show(String, String, Option<f64>, String),
}

/// Suche in `Mindfrei`: Eingabe und Verzeichnis.
#[derive(Default)]
pub(in crate::app) struct Find {
    pub(in crate::app) query: String,
    list: Vec<Entry>,
}

fn id() -> egui::Id {
    egui::Id::unique("pj_opt_find")
}

fn field() -> egui::Id {
    egui::Id::unique("pj_opt_find_field")
}

/// Läuft gerade der unsichtbare Durchgang? Dann lassen die Seiten Teures ohne Einstellungen weg.
pub(super) fn collecting(ui: &Ui) -> bool {
    ui.data(|d| matches!(d.get_temp(id()), Some(Mode::Collect(..))))
}

/// Ein Abschnitt beginnt.
pub(super) fn at_band(ui: &mut Ui, title: &str, rect: Rect) {
    let new = ui.data_mut(|d| match d.get_temp_mut_or_default::<Mode>(id()) {
        Mode::Off => false,
        Mode::Collect(cat, band, list) => {
            *band = title.to_string();
            list.push(Entry { cat: *cat, band: title.to_string(), label: String::new(), about: String::new() });
            false
        }
        Mode::Show(_, _, _, band) => {
            *band = title.to_string();
            true
        }
    });
    if new {
        glow(ui, "", rect);
    }
}

/// Eine Zeile oder ein Kästchen mit dieser Beschriftung.
pub(in crate::app::backstage) fn at_row(ui: &mut Ui, label: &str, about: Option<&str>, rect: Rect) {
    if label.is_empty() {
        return;
    }
    let shown = ui.data_mut(|d| match d.get_temp_mut_or_default::<Mode>(id()) {
        Mode::Off => false,
        Mode::Collect(cat, band, list) => {
            list.push(Entry { cat: *cat, band: band.clone(), label: label.to_string(), about: about.unwrap_or_default().to_string() });
            false
        }
        Mode::Show(..) => true,
    });
    if shown {
        glow(ui, label, rect);
    }
}

fn glow(ui: &mut Ui, label: &str, rect: Rect) {
    let now = ui.input(|i| i.time);
    let (since, first) = {
        let Some(Mode::Show(want, in_band, since, band)) = ui.data(|d| d.get_temp(id())) else { return };
        if want != label || in_band != band {
            return;
        }
        ui.data_mut(|d| d.insert_temp(id(), Mode::Show(want, in_band, Some(since.unwrap_or(now)), band)));
        (since.unwrap_or(now), since.is_none())
    };
    if first {
        ui.scroll_to_rect(rect.expand(40.0), Some(egui::Align::Center));
    }
    let left = 1.0 - (now - since) / GLOW;
    if left <= 0.0 {
        ui.data_mut(|d| d.insert_temp(id(), Mode::Off));
        return;
    }
    let c = ui.visuals().selection.bg_fill;
    ui.painter().rect_stroke(rect.expand2(vec2(6.0, 3.0)), 4.0, Stroke::new(2.0, c.gamma_multiply((left * 3.0).min(1.0) as f32)), egui::StrokeKind::Outside);
    ui.ctx().request_repaint();
}

/// Alle Seiten einmal unsichtbar durchgehen.
fn collect(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> Vec<Entry> {
    let mut all = Vec::new();
    for cat in OptCat::ALL {
        ui.data_mut(|d| d.insert_temp(id(), Mode::Collect(cat, String::new(), std::mem::take(&mut all))));
        // weit außerhalb, damit Maus und Vorleseprogramm nichts davon merken
        let far = Rect::from_min_size(pos2(-20_000.0, -20_000.0), vec2(700.0, 4000.0));
        let mut hidden = ui.new_child(egui::UiBuilder::new().id_salt(("opt_collect", cat.label())).max_rect(far).invisible());
        hidden.set_clip_rect(Rect::NOTHING);
        page(app, &mut hidden, k, cat);
        if let Some(Mode::Collect(_, _, list)) = ui.data_mut(|d| d.remove_temp(id())) {
            all = list;
        }
    }
    all
}

/// Wörter, unter denen man eine Einstellung auch sucht.
fn also(e: &Entry) -> &'static str {
    match if e.label.is_empty() { e.band.as_str() } else { e.label.as_str() } {
        "Name für Kommentare:" => "Benutzername, Autor, Verfasser",
        "Darstellung:" => "Dunkelmodus, Nachtmodus, Farbschema",
        "Akzentfarbe:" => "Farbschema, Hervorhebung",
        "Mindfrei öffnet:" => "Startbildschirm, letzte Sitzung",
        "Animationen beim Klicken zeigen" => "Bewegung, Effekte, Übergänge",
        "Infotext über Schaltflächen mit Beschriftung zeigen" | "Infotext über Symbolen ohne Beschriftung zeigen" => "QuickInfo, Sprechblase, Hilfe",
        "Seitenleiste mit Text, Notiz und Aufgabe zeigen" => "Eigenschaften, Aufgabenbereich, Inspektor",
        "Übersichtskarte unten rechts zeigen" => "Navigator, Minimap",
        "Scrollgeschwindigkeit der Maus:" | "Scrollgeschwindigkeit des Trackpads:" => "Mausrad, rollen, blättern",
        "Falsch geschriebene Wörter rot unterstreichen" => "Tippfehler, Wellenlinie",
        "Schrift der Oberfläche:" | "Standardschrift neuer Maps:" => "Schriftart, Font",
        "AutoSpeichern einschalten" => "automatisch sichern",
        "Sicherung anlegen alle:" => "Backup, AutoWiederherstellen, Kopie",
        "Anzeigesprache:" => "Übersetzung, Language",
        "Beim Starten von Mindfrei" | "Während der Arbeit:" => "Aktualisierung, neue Version",
        "Alle Einstellungen auf Standard" => "Werkseinstellungen, Reset",
        _ => "",
    }
}

/// Treffer, die besten zuerst: Beschriftung, Abschnitt und Seite, verwandte Wörter, Erklärung.
fn hits<'a>(list: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<(usize, &Entry)> = list
        .iter()
        .filter_map(|e| {
            let texts = [tr(&e.label), tr(&e.band), tr(e.cat.label()), tr(also(e)), tr(&e.about)];
            // jedes Wort muss vorkommen; es zählt das Wort mit der schwächsten Stelle
            let rank = |w: &&str| texts.iter().position(|t| !ranges(t, w, Matching::default()).is_empty());
            words.iter().map(rank).collect::<Option<Vec<_>>>().and_then(|r| r.into_iter().max()).map(|r| (r, e))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.truncate(MOST);
    found.into_iter().map(|f| f.1).collect()
}

/// Das Suchfeld; `true`, solange Treffer statt einer Seite zu sehen sind.
pub(super) fn search_field(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, width: f32) -> bool {
    let before = app.opt_find.query.trim().is_empty();
    let edit = egui::TextEdit::singleline(&mut app.opt_find.query).id(field()).hint_text(tr("Einstellung suchen …")).desired_width(width).margin(vec2(8.0, 5.0));
    let r = ui.add(edit);
    if r.lost_focus() && !app.opt_find.query.is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        // Esc leert zuerst die Suche, die Seite schließt erst beim nächsten Mal
        app.opt_find.query.clear();
    }
    let empty = app.opt_find.query.trim().is_empty();
    if !empty && (before || app.opt_find.list.is_empty()) {
        app.opt_find.list = collect(app, ui, k);
    }
    if !empty && r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        let first = hits(&app.opt_find.list, &app.opt_find.query).first().map(|e| (*e).clone());
        if let Some(e) = first {
            go(app, ui, e);
        }
    }
    !app.opt_find.query.trim().is_empty()
}

/// Öffnet die Seite und zeigt die Zeile.
fn go(app: &mut Mindfrei, ui: &Ui, e: Entry) {
    app.opt_cat = e.cat;
    app.opt_find.query.clear();
    ui.data_mut(|d| d.insert_temp(id(), Mode::Show(e.label, e.band, None, String::new())));
    ui.ctx().request_repaint();
}

/// Die Treffer anstelle der Seite.
pub(super) fn results(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    ui.set_max_width(640.0_f32.min(ui.available_width()));
    ui.spacing_mut().item_spacing.y = 2.0;
    let list = hits(&app.opt_find.list, &app.opt_find.query);
    if list.is_empty() {
        ui.label(RichText::new(trf("Keine Einstellung zu „{}“ gefunden.", &[&app.opt_find.query.trim()])).color(k.dim));
        return;
    }
    let mut to = None;
    for e in list {
        let (name, place) = match e.label.as_str() {
            "" => (tr(&e.band), tr(e.cat.label()).to_string()),
            l => (tr(l), format!("{} › {}", tr(e.cat.label()), tr(&e.band))),
        };
        let name = name.trim_end_matches([':', '：']).trim_end();
        let w = ui.available_width();
        let text = |t: &str, size, color| ui.painter().layout(t.to_string(), FontId::proportional(size), color, w - 52.0);
        let (a, b) = (text(name, 14.0, k.text), text(&place, 12.0, k.dim));
        let (r, resp) = ui.allocate_exact_size(vec2(w, a.size().y + b.size().y + 14.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name}, {place}")));
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(r, 4.0, k.hover);
        }
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(20.0, 20.0)), e.cat.icon(), k.text, k.accent);
        let top = pos2(r.left() + 42.0, r.top() + 6.0);
        let below = top + vec2(0.0, a.size().y + 2.0);
        ui.painter().galley(top, a, k.text);
        ui.painter().galley(below, b, k.dim);
        if resp.clicked() {
            to = Some(e.clone());
        }
    }
    if let Some(e) = to {
        go(app, ui, e);
    }
}

#[cfg(test)]
mod tests;
