//! Zustand der App vor und nach einem Klick. Der Unterschied ist das, was er ausgelöst hat.

use super::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

thread_local! {
    /// Titel der Fenster, die gerade zu sehen sind, und das Bild, in dem sie sich meldeten
    static WINDOWS: RefCell<(u64, BTreeMap<String, egui::Id>)> = const { RefCell::new((0, BTreeMap::new())) };
}

/// Ein Dialog meldet, dass er in diesem Bild zu sehen ist.
pub(in crate::app) fn window_shown(ctx: &egui::Context, id: egui::Id, title: &str) {
    if !devlog::on() {
        return;
    }
    let frame = ctx.cumulative_frame_nr();
    WINDOWS.with_borrow_mut(|w| {
        if w.0 != frame {
            *w = (frame, BTreeMap::new());
        }
        w.1.insert(title.to_string(), id);
    });
}

/// Titel des Fensters mit dieser Ebene; `None` bei Menüs.
pub(super) fn window_title(ctx: &egui::Context, layer: egui::LayerId) -> Option<String> {
    let frame = ctx.cumulative_frame_nr();
    WINDOWS.with_borrow(|w| (frame.saturating_sub(w.0) <= 1).then(|| w.1.iter().find(|(_, id)| **id == layer.id).map(|(t, _)| t.clone())).flatten())
}

pub(super) fn view_name(v: View) -> &'static str {
    match v {
        View::Map => "Mindmap",
        View::Outline => "Gliederung",
        View::Gantt => "Gantt",
        View::Brainstorm => "Brainstorming",
        View::Kanban => "Kanban",
    }
}

/// Einstellungen, die sich von selbst ändern oder unten eigens stehen
const SKIP: &[&str] = &["recent", "recent_times", "last_file", "last_update_check", "recent_colors"];

pub(super) struct State {
    /// Name (deutsch) und Wert
    values: Vec<(&'static str, String)>,
    settings: BTreeMap<String, String>,
    windows: BTreeSet<String>,
}

fn yes_no(b: bool) -> String {
    tr(if b { "ja" } else { "nein" }).into()
}

/// Einstellungen als flache Liste `gantt.today = true`.
fn flatten(at: &str, v: &serde_json::Value, out: &mut BTreeMap<String, String>) {
    match v {
        serde_json::Value::Object(o) => {
            for (k, x) in o {
                if at.is_empty() && SKIP.contains(&k.as_str()) {
                    continue;
                }
                flatten(&if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, x, out);
            }
        }
        other => {
            let s = other.to_string();
            out.insert(at.to_string(), if s.chars().count() > 60 { devlog::hidden(&s) } else { s });
        }
    }
}

impl State {
    pub(super) fn of(app: &Mindfrei, ctx: &egui::Context) -> State {
        let content = app.beh.dev.content;
        let typed = |s: &str| if s.is_empty() || content { s.to_string() } else { devlog::hidden(s) };
        let selection = match (app.sel_arrow, app.deselected == Some(app.s.sel)) {
            (Some(i), _) => trf("Beziehung {}", &[&i]),
            (None, true) => tr("nichts").into(),
            (None, false) if app.multi.is_empty() => trf("Punkt {}", &[&app.s.sel]),
            _ => trf("{} Punkte", &[&(app.multi.len() + 1)]),
        };
        let mut values = vec![
            ("Ansicht", tr(view_name(app.view)).to_string()),
            ("Dateibereich", app.backstage.map_or_else(|| tr("geschlossen").into(), |p| tr(p.label()).into())),
            ("Seite der Einstellungen", tr(app.opt_cat.label()).into()),
            ("Register", tr(ribbon::tab_label(app.ribbon_tab)).to_string()),
            ("Auswahl", selection),
            ("Schritte für Rückgängig", app.s.undo.len().to_string()),
            ("Schritte für Wiederholen", app.s.redo.len().to_string()),
            ("Ungespeicherte Änderungen", yes_no(app.s.dirty)),
            ("Datei", app.s.path.as_ref().map_or_else(|| "–".into(), |p| p.display().to_string())),
            ("Seite", (app.s.map.page_index + 1).to_string()),
            ("Zoom", format!("{:.0} %", app.zoom * 100.0)),
            ("Ausschnitt", format!("{:.0}/{:.0}", app.pan.x, app.pan.y)),
            ("Fokus auf Teilbaum", app.view_root.map_or_else(|| tr("nein").into(), |i| i.to_string())),
            ("Zen-Modus", yes_no(app.zen)),
            ("Präsentation", app.present.map_or_else(|| tr("nein").into(), |i| (i + 1).to_string())),
            ("Folienleiste", yes_no(app.slides.open)),
            ("Bedienungshilfe", yes_no(app.manual.open)),
            ("Befehlssuche", yes_no(app.palette.is_some())),
            ("Format übertragen", yes_no(app.painter_from.is_some())),
            ("Beziehung zeichnen", yes_no(app.link_from.is_some())),
            ("Text wird bearbeitet", yes_no(app.edit.is_some() || app.label_edit.is_some() || app.tb_edit.is_some())),
            ("Eingabefeld aktiv", yes_no(ctx.text_edit_focused())),
            ("Menü offen", yes_no(app.dev.menu)),
            ("Suche", typed(&app.search)),
            ("Export", format!("{} {}", app.export_image, app.export_doc)),
            ("Makro-Aufnahme", yes_no(app.s.recorder.is_some())),
        ];
        // Werte in Einstellungen, die Texte sind, gehören dem Benutzer
        values.push(("Autor", typed(&app.author)));
        let mut settings = BTreeMap::new();
        flatten("", &serde_json::to_value(app.current_settings()).unwrap_or_default(), &mut settings);
        settings.remove("author");
        let windows = WINDOWS.with_borrow(|w| if ctx.cumulative_frame_nr().saturating_sub(w.0) <= 1 { w.1.keys().cloned().collect() } else { BTreeSet::new() });
        State { values, settings, windows }
    }

    /// Alles, was danach anders ist.
    pub(super) fn changes(&self, after: &State) -> Vec<String> {
        let mut out = Vec::new();
        for (name, now) in &after.values {
            if let Some((_, was)) = self.values.iter().find(|v| v.0 == *name).filter(|v| v.1 != *now) {
                out.push(format!("{}: {was} → {now}", tr(name)));
            }
        }
        for w in after.windows.difference(&self.windows) {
            out.push(trf("Fenster geöffnet: {}", &[w]));
        }
        for w in self.windows.difference(&after.windows) {
            out.push(trf("Fenster geschlossen: {}", &[w]));
        }
        for (k, now) in &after.settings {
            let was = self.settings.get(k).map_or("–", String::as_str);
            if was != now {
                out.push(format!("{} {k}: {was} → {now}", tr("Einstellung")));
            }
        }
        for k in self.settings.keys().filter(|k| !after.settings.contains_key(*k)) {
            out.push(format!("{} {k}: –", tr("Einstellung")));
        }
        out
    }
}
