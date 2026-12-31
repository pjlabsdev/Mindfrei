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

/// Wie kopierte Zellen aus einer Tabellenkalkulation eingefügt werden.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum PasteCells {
    /// neuer Punkt mit Tabelle
    #[default]
    Table,
    /// jede Zeile ein Punkt
    Outline,
    /// jedes Mal fragen
    Ask,
}

/// Was „Kopieren“ (⌘C) von einem Thema nimmt.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum CopyWhat {
    /// Thema mit allen Unterpunkten (wie bisher)
    #[default]
    Branch,
    /// nur das Thema selbst
    Topic,
    /// nur die Texte
    Text,
}

impl CopyWhat {
    pub(super) fn id(self) -> &'static str {
        match self {
            CopyWhat::Branch => "all",
            CopyWhat::Topic => "topic",
            CopyWhat::Text => "text",
        }
    }
}

/// Wie „Einfügen“ (⌘V) eigene Themen einsetzt.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum PasteOwn {
    /// Inhalte und Aussehen behalten (wie bisher)
    #[default]
    All,
    /// Inhalte behalten, Aussehen vom Ziel
    Target,
    /// nur die Texte
    Text,
}

impl PasteOwn {
    pub(super) fn id(self) -> &'static str {
        match self {
            PasteOwn::All => "all",
            PasteOwn::Target => "target",
            PasteOwn::Text => "text",
        }
    }
}

/// Wohin ein Bild aus der Zwischenablage kommt.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum PasteImage {
    /// in das gewählte Thema; hat es schon ein Bild, in einen neuen Unterpunkt
    #[default]
    Topic,
    /// immer in einen neuen Unterpunkt
    Child,
}

/// Was das Ziehen am zentralen Thema bewegt; Umschalt tauscht Thema und ganze Map.
/// Ohne freie Lage bleibt es fest, dann bewegt erst Umschalt + Ziehen.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum RootDrag {
    /// nur das zentrale Thema; Äste und Arbeitsfläche bleiben liegen
    #[default]
    Topic,
    /// die ganze Map; Blatt und Raster bleiben liegen
    Map,
    /// die Arbeitsfläche (wie früher)
    Canvas,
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

/// Wie oft Mindfrei beim Starten, Schließen und Beenden höchstens nach Updates sucht.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum Often {
    #[default]
    Always,
    Day,
    Week,
    Month,
}

impl Often {
    /// Mindestabstand in Sekunden. Vier Stunden weniger als die volle Zeit: Wer jeden Morgen startet,
    /// soll auch dann suchen, wenn es heute etwas früher ist.
    pub(super) fn secs(self) -> u64 {
        const HOUR: u64 = 3600;
        match self {
            Often::Always => 0,
            Often::Day => 20 * HOUR,
            Often::Week => (7 * 24 - 4) * HOUR,
            Often::Month => (30 * 24 - 4) * HOUR,
        }
    }
}

/// In welchem Abstand Mindfrei während der Arbeit nach Updates sucht.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(super) enum During {
    #[default]
    Never,
    Hour,
    FourHours,
    Day,
}

impl During {
    pub(super) fn secs(self) -> Option<u64> {
        match self {
            During::Never => None,
            During::Hour => Some(3600),
            During::FourHours => Some(4 * 3600),
            During::Day => Some(24 * 3600),
        }
    }
}

/// Wann Mindfrei von selbst nach Updates sucht (beim Starten: `Settings::auto_update`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct UpdateLook {
    /// wenn ein Fenster schließt
    pub(super) on_close: bool,
    /// bevor das Programm endet
    pub(super) on_quit: bool,
    pub(super) often: Often,
    pub(super) during: During,
}

/// Kleine Formatleiste: eingeklappt und wo sie steht.
#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct MiniBar {
    /// nur ein Kreis, ein Klick darauf klappt die Leiste auf
    pub(super) folded: bool,
    /// fester Platz, von der linken oberen Ecke der Arbeitsfläche aus; None = am ausgewählten Punkt
    pub(super) place: Option<(f32, f32)>,
}

/// Länge der Liste der zuletzt geöffneten Mindmaps ohne eigene Einstellung
const RECENT_DEFAULT: usize = 8;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Behaviour {
    pub(super) empty_dblclick: EmptyDoubleClick,
    pub(super) paste_text: PasteText,
    pub(super) paste_cells: PasteCells,
    /// eingefügte Webadressen und E-Mail-Adressen werden Links
    pub(super) paste_links: bool,
    /// Text aus anderen Programmen behält Fett, Farbe, Schrift und Größe
    pub(super) paste_format: bool,
    pub(super) copy_what: CopyWhat,
    pub(super) paste_own: PasteOwn,
    pub(super) paste_image: PasteImage,
    pub(super) root_drag: RootDrag,
    pub(super) start: StartWith,
    /// größte Kantenlänge eingefügter Bilder in Pixeln; 0 = nicht verkleinern
    pub(super) image_edge: u32,
    /// einfacher Klick auf das Link-Zeichen öffnet den Link (Alt-Klick geht immer). Hieß früher
    /// `link_click` und war aus; der neue Name schaltet es auch bei gespeicherten Einstellungen ein.
    pub(super) link_mark_opens: bool,
    /// zuletzt geöffnete Mindmaps merken und zeigen
    pub(super) recent_on: bool,
    /// Einträge unter „Zuletzt verwendet“ (1–50)
    pub(super) recent_max: usize,
    /// kleine Vorschau der Mindmap neben jedem Eintrag
    pub(super) recent_previews: bool,
    /// Dateien öffnen sich mit dem Zoom und Ausschnitt vom letzten Mal
    pub(super) keep_view: bool,
    /// Tempo beim Vorlesen, von -10 bis 10
    pub(super) speech_rate: i32,
    /// was die Statusleiste zeigt
    pub(super) status: statusline::Shown,
    /// Schritte für Rückgängig (10–1000)
    pub(super) undo_max: usize,
    /// Raster neuer Maps („sichtbar|Einstellungen“); None = ab Werk. Es gilt die Datei des Kerns
    /// (`grid::standard`), das hier ist die Kopie für Anzeige und Einstellungsdatei
    pub(super) grid: Option<String>,
    /// Infotext über Schaltflächen mit Beschriftung
    pub(super) tip_buttons: bool,
    /// Infotext über Symbolen ohne Beschriftung
    pub(super) tip_icons: bool,
    /// Sekunden, die die Maus bis zum Infotext ruhen muss (0–3)
    pub(super) tip_delay: f32,
    /// Hinweis einblenden, wenn eine Funktion gerade nicht geht
    pub(super) hints: bool,
    /// Sekunden, die er stehen bleibt; 0 = bis zum Schließen
    pub(super) hint_secs: u32,
    /// Klick auf einen Punkt, eine Beziehung oder den Schriftkopf blendet die Seitenleiste ein
    pub(super) pane_on_click: bool,
    /// Seitenleiste schließen, sobald nichts mehr ausgewählt ist
    pub(super) pane_auto_hide: bool,
    /// kleine Formatleiste (ob es sie gibt, steht in `Settings::mini_toolbar`)
    pub(super) mini: MiniBar,
    /// beim Schreiben „(c)“ durch ©, „-->“ durch → ersetzen
    pub(super) auto_symbols: bool,
    /// beim Schreiben zwei Großbuchstaben am Wortanfang korrigieren
    pub(super) auto_capitals: bool,
    /// beim Schreiben gerade Anführungszeichen durch die der Sprache ersetzen
    pub(super) auto_quotes: bool,
    /// Schrift, Farbe und Design beim Darüberfahren schon an der Map zeigen
    pub(super) live_preview: bool,
    /// fehlt beim Einfügen das Leerzeichen nach dem Satzende, eins ergänzen
    pub(super) paste_spacing: bool,
    /// nach dem Einfügen den Knopf mit den Einfügeoptionen zeigen
    pub(super) paste_button: bool,
    /// Scrollgeschwindigkeit in Prozent
    pub(super) scroll_wheel: u16,
    pub(super) scroll_pad: u16,
    /// auf dem Touchscreen schiebt ein Finger die Arbeitsfläche, statt auszuwählen
    pub(super) finger_pans: bool,
    /// ein PDF nach dem Erstellen gleich öffnen
    pub(super) open_pdf: bool,
    /// neue und geöffnete Mindmaps bekommen ein eigenes Fenster, statt die offene zu ersetzen
    pub(super) own_window: bool,
    /// Ordner, in dem neue Mindmaps gespeichert werden; `None` = Dokumente
    pub(super) save_dir: Option<PathBuf>,
    /// wann Mindfrei von selbst nach Updates sucht
    pub(super) updates: UpdateLook,
    /// Entwicklermodus mit Protokoll
    pub(super) dev: devmode::DevOptions,
}

impl Default for Behaviour {
    fn default() -> Self {
        Behaviour {
            empty_dblclick: EmptyDoubleClick::default(),
            paste_text: PasteText::default(),
            paste_cells: PasteCells::default(),
            paste_links: true,
            paste_format: true,
            copy_what: CopyWhat::default(),
            paste_own: PasteOwn::default(),
            paste_image: PasteImage::default(),
            root_drag: RootDrag::default(),
            start: StartWith::default(),
            image_edge: crate::media::MAX_EMBED_EDGE,
            link_mark_opens: true,
            recent_on: true,
            recent_max: RECENT_DEFAULT,
            recent_previews: true,
            keep_view: true,
            speech_rate: 0,
            status: Default::default(),
            undo_max: engine::MAX_UNDO,
            grid: None,
            tip_buttons: true,
            tip_icons: true,
            tip_delay: 0.6,
            hints: true,
            hint_secs: notice::SECS,
            pane_on_click: true,
            pane_auto_hide: true,
            mini: MiniBar::default(),
            auto_symbols: true,
            auto_capitals: true,
            auto_quotes: true,
            live_preview: true,
            paste_spacing: true,
            paste_button: true,
            scroll_wheel: 100,
            scroll_pad: 100,
            finger_pans: true,
            open_pdf: true,
            own_window: true,
            save_dir: None,
            updates: UpdateLook::default(),
            dev: Default::default(),
        }
    }
}

impl Behaviour {
    /// Zahlen in ihre Grenzen bringen (von Hand geänderte oder fremde Einstellungsdatei).
    pub(super) fn checked(mut self) -> Self {
        for v in [&mut self.scroll_wheel, &mut self.scroll_pad] {
            *v = (*v).clamp(*scrolling::RANGE.start(), *scrolling::RANGE.end());
        }
        if self.image_edge > 0 {
            self.image_edge = self.image_edge.clamp(200, 8000);
        }
        // früher hieß 0 Einträge „aus“
        if self.recent_max == 0 {
            self.recent_on = false;
            self.recent_max = RECENT_DEFAULT;
        }
        self.recent_max = self.recent_max.min(50);
        self.undo_max = self.undo_max.clamp(10, 1000);
        self.mini.place = self.mini.place.filter(|p| p.0.is_finite() && p.1.is_finite());
        self.speech_rate = self.speech_rate.clamp(-10, 10);
        self.tip_delay = self.tip_delay.clamp(0.0, 3.0);
        if !notice::TIMES.iter().any(|t| t.0 == self.hint_secs) {
            self.hint_secs = notice::SECS;
        }
        self
    }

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
        if let Some(ctx) = &self.ctx {
            scrolling::set(ctx, self.beh.scroll_wheel, self.beh.scroll_pad);
        }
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
                (self.fit_next, self.fit_grow) = (true, true);
            }
            EmptyDoubleClick::Nothing => {}
        }
    }

    /// Fremden Text einfügen, `how` wie bei `edit.paste` (outline, one, table).
    pub(super) fn paste_foreign(&mut self, t: String, how: &str, links: bool) {
        // größer als eine Tabelle sein darf: dann lieber als Gliederung als gar nicht
        let fits = how != "table" || mindfrei_core::engine::pasted_table(&t, self.clip.html.as_deref(), false).is_ok();
        // „Nur Text“ ist eine Gliederung ohne Links
        let plain = how == "plain";
        let how = if fits && !plain { how } else { "outline" };
        let html = self.clip.html.take();
        let what = paste_button::What::Text(t.clone(), html.clone());
        let into = self.s.sel;
        let mut p = json!({"text": t, "as": how, "links": links});
        if let Some(html) = html.filter(|_| how != "one") {
            p["html"] = html.into();
            p["format"] = self.beh.paste_format.into();
        }
        if let Some(v) = self.insert_into_view("edit.paste", p) {
            self.status = match (how, fits) {
                ("table", _) => crate::i18n::tr("Tabelle eingefügt").into(),
                (_, true) => format!("{} eingefügt", v["inserted"]),
                (_, false) => crate::i18n::tr("Zu viele Zellen für eine Tabelle, als Gliederung eingefügt").into(),
            };
            self.note_paste(what, if plain { "plain" } else { how }, into);
            self.center_on = Some(self.s.sel);
        }
    }

    /// Rückfrage „Text einfügen“: als Gliederung oder als ein Punkt, kopierte Zellen auch als Tabelle.
    pub(super) fn paste_ask_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        let Some(t) = self.paste_ask.clone() else { return };
        let cells = self.pasted_cells(&t);
        let lines = t.lines().filter(|l| !l.trim().is_empty()).count();
        let mut d = Dialog::new(crate::i18n::tr("Text einfügen")).id("text_einfuegen").width(400.0);
        if cells {
            d = d.button("Als Tabelle", Role::Default);
        }
        let r = d
            .button("Als Gliederung", if cells { Role::Plain } else { Role::Default })
            .button("Als ein Punkt", Role::Plain)
            .button("Abbrechen", Role::Cancel)
            .show(ctx, |ui| {
                if cells {
                    ui.label(dialog::lead(ui, crate::i18n::tr("Die Zwischenablage enthält Zellen einer Tabelle. Wie sollen sie eingefügt werden?")));
                } else {
                    ui.label(dialog::lead(ui, crate::i18n::trf("Der Text hat {} Zeilen. Wie soll er eingefügt werden?", &[&lines.to_string()])));
                }
                ui.add_space(2.0);
                dialog::hint(ui, crate::i18n::tr("Als Gliederung wird jede Zeile ein Punkt, eingerückte Zeilen werden Unterpunkte."));
            });
        let how = [("Als Tabelle", "table"), ("Als Gliederung", "outline"), ("Als ein Punkt", "one")].into_iter().find(|b| r.is(b.0));
        if r.cancel || how.is_some() {
            self.paste_ask = None;
        }
        if let Some((_, how)) = how {
            self.paste_foreign(t, how, self.beh.paste_links);
        }
    }
}
