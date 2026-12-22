//! Einstellbares Verhalten (Datei › Optionen): Doppelklick ins Leere, Einfügen von Text, Start,
//! eingefügte Bilder, Links, zuletzt verwendete Dateien und Rückgängig.

use super::*;

/// Was ein Doppelklick auf eine leere Stelle der Arbeitsfläche tut.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum EmptyDoubleClick {
    /// freies Thema an dieser Stelle (wie bisher)
    #[default]
    Topic,
    /// ganze Map einpassen
    Fit,
    Nothing,
}

/// Wie Text aus anderen Programmen mit mehreren Zeilen eingefügt wird.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum PasteText {
    /// jede Zeile ein Punkt, Einrückung = Ebene (wie bisher)
    #[default]
    Outline,
    /// ganzer Text als ein Punkt
    One,
    /// jedes Mal fragen
    Ask,
}

/// Was beim Start von Mindfrei erscheint, wenn keine Datei übergeben wurde.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum StartWith {
    /// zuletzt geöffnete Datei (wie bisher)
    #[default]
    LastFile,
    /// Seite Start mit den zuletzt verwendeten Dateien (wie Word)
    StartPage,
    /// neue, leere Mindmap
    Blank,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Behaviour {
    pub(super) empty_dblclick: EmptyDoubleClick,
    pub(super) paste_text: PasteText,
    pub(super) start: StartWith,
    /// größte Kantenlänge eingefügter Bilder in Pixeln; 0 = nicht verkleinern
    pub(super) image_edge: u32,
    /// einfacher Klick auf das Link-Zeichen öffnet den Link (Alt-Klick geht immer). Hieß früher
    /// `link_click` und war aus; der neue Name schaltet es auch bei gespeicherten Einstellungen ein.
    pub(super) link_mark_opens: bool,
    /// Einträge unter „Zuletzt verwendet“ (0–50)
    pub(super) recent_max: usize,
    /// Schritte für Rückgängig (10–1000)
    pub(super) undo_max: usize,
    /// Infotext über Schaltflächen mit Beschriftung
    pub(super) tip_buttons: bool,
    /// Infotext über Symbolen ohne Beschriftung
    pub(super) tip_icons: bool,
    /// Sekunden, die die Maus bis zum Infotext ruhen muss (0–3)
    pub(super) tip_delay: f32,
}

impl Default for Behaviour {
    fn default() -> Self {
        Behaviour {
            empty_dblclick: EmptyDoubleClick::default(),
            paste_text: PasteText::default(),
            start: StartWith::default(),
            image_edge: crate::media::MAX_EMBED_EDGE,
            link_mark_opens: true,
            recent_max: 8,
            undo_max: engine::MAX_UNDO,
            tip_buttons: true,
            tip_icons: true,
            tip_delay: 0.6,
        }
    }
}

impl Behaviour {
    /// Grenzen an den Kern weitergeben (Bilder, Rückgängig); billig, läuft in jedem Bild.
    pub(super) fn apply(&self) {
        engine::set_undo_limit(self.undo_max);
        crate::media::set_embed_edge(self.image_edge);
    }
}

/// Mehr als eine nicht leere Zeile: dann gibt es zwischen Gliederung und einem Punkt etwas zu wählen.
pub(super) fn several_lines(t: &str) -> bool {
    t.lines().filter(|l| !l.trim().is_empty()).count() > 1
}

impl Mindfrei {
    /// Einstellungen anwenden, die außerhalb der Oberfläche wirken; in jedem Bild aufgerufen.
    pub(super) fn apply_behaviour(&mut self) {
        self.beh.apply();
        self.s.trim_undo();
        self.recent.truncate(self.beh.recent_max);
    }

    /// Doppelklick ins Leere an der Weltposition `(x, y)` relativ zum zentralen Thema.
    pub(super) fn empty_double_click(&mut self, rel: (f32, f32)) {
        match self.beh.empty_dblclick {
            EmptyDoubleClick::Topic => {
                self.commit_edit();
                if let Some(v) = self.exec("node.addFloating", json!({"x": rel.0, "y": rel.1})) {
                    let id = v["id"].as_u64().unwrap_or(0) as usize;
                    self.start_edit(id, true, None);
                }
            }
            EmptyDoubleClick::Fit => {
                self.commit_edit();
                self.fit_next = true;
            }
            EmptyDoubleClick::Nothing => {}
        }
    }

    /// Fremden Text mit der gewählten Art einfügen.
    pub(super) fn paste_foreign(&mut self, t: String, one: bool) {
        let params = if one { json!({"text": t, "as": "one"}) } else { json!({"text": t}) };
        if let Some(v) = self.exec("edit.paste", params) {
            self.status = format!("{} eingefügt", v["inserted"]);
        }
    }

    /// Rückfrage „Text einfügen“: als Gliederung oder als ein Punkt.
    pub(super) fn paste_ask_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        let Some(t) = self.paste_ask.clone() else { return };
        let lines = t.lines().filter(|l| !l.trim().is_empty()).count();
        let r = Dialog::new(crate::i18n::tr("Text einfügen"))
            .id("text_einfuegen")
            .width(400.0)
            .button("Als Gliederung", Role::Default)
            .button("Als ein Punkt", Role::Plain)
            .button("Abbrechen", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(crate::i18n::trf("Der Text hat {} Zeilen. Wie soll er eingefügt werden?", &[&lines.to_string()]));
                ui.add_space(2.0);
                dialog::hint(ui, crate::i18n::tr("Als Gliederung wird jede Zeile ein Punkt, eingerückte Zeilen werden Unterpunkte."));
            });
        if r.cancel {
            self.paste_ask = None;
        } else if r.is("Als Gliederung") || r.is("Als ein Punkt") {
            self.paste_ask = None;
            self.paste_foreign(t, r.is("Als ein Punkt"));
        }
    }
}
