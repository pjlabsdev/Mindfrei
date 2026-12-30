//! Gespeicherte Einstellungen und Tastenkürzel-Übersicht.

use super::*;

/// Alle Tastenkürzel nach Themen (Hilfe-Fenster, Bedienungshilfe und Einstellungen).
pub(crate) const SHORTCUT_GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Punkte anlegen und bearbeiten",
        &[
            ("Tab", "Unterpunkt anlegen"),
            ("Enter", "Nachbarpunkt anlegen"),
            ("Umschalt+Enter", "Nachbarpunkt davor anlegen"),
            ("⌘Enter", "Elternthema einfügen"),
            ("⌘⌥Enter", "Mehrere Themen"),
            ("F2, Doppelklick, lostippen", "Text bearbeiten"),
            ("Umschalt+Enter beim Bearbeiten", "neue Zeile im Text"),
            ("⌘-Klick beim Bearbeiten", "Satz auswählen"),
            #[cfg(not(target_os = "macos"))]
            ("⌥X", "Zeichencode in Zeichen umwandeln (20AC wird €)"),
            #[cfg(target_os = "macos")]
            ("⌃X", "Zeichencode in Zeichen umwandeln (20AC wird €)"),
            #[cfg(target_os = "macos")]
            ("⇧⌘− beim Bearbeiten", "Geschützter Bindestrich"),
            #[cfg(not(target_os = "macos"))]
            ("⇧⌘Leertaste / ⇧⌘− beim Bearbeiten", "Geschütztes Leerzeichen / geschützter Bindestrich"),
            ("Esc", "Bearbeiten beenden"),
            ("⇧⌘D", "Duplizieren"),
            ("Entf", "Punkt löschen"),
        ],
    ),
    (
        "Punkte ordnen und verschieben",
        &[
            ("⌘→", "eine Ebene tiefer"),
            ("Umschalt+Tab / ⌘←", "eine Ebene höher"),
            #[cfg(not(target_os = "macos"))]
            ("⌘M / ⇧⌘M", "eine Ebene tiefer / höher"),
            ("⌘↑ / ⌘↓", "Punkt verschieben"),
            #[cfg(not(target_os = "macos"))]
            ("⌥⇧Pfeiltasten", "Ebene und Reihenfolge ändern"),
            #[cfg(target_os = "macos")]
            ("⌃⇧Pfeiltasten", "Ebene und Reihenfolge ändern"),
            ("⇧⌘Pos1 / ⇧⌘Ende", "An den Anfang / an das Ende"),
            ("⌘⌥Pfeiltasten", "Punkt frei verschieben"),
            ("Punkt ziehen", "umhängen oder Seite wechseln"),
            #[cfg(not(target_os = "macos"))]
            ("Strg + Punkt ziehen", "Punkt kopieren"),
            #[cfg(target_os = "macos")]
            ("⌥ + Punkt ziehen", "Punkt kopieren"),
            ("Umschalt + Punkt ziehen", "Punkt frei verschieben"),
        ],
    ),
    (
        "Auswählen und navigieren",
        &[
            ("Pfeiltasten", "navigieren"),
            ("⇧Pfeiltasten", "Auswahl erweitern"),
            ("Pos1", "zum zentralen Thema"),
            ("⌘Pos1 / ⌘Ende", "Zum Anfang / Ende der Map"),
            ("⌘⌥Z", "Zur letzten Bearbeitung"),
            ("Leertaste", "ein- und ausklappen"),
            #[cfg(not(target_os = "macos"))]
            ("Umschalt+F10", "Kontextmenü öffnen"),
            ("⌘-Klick / Umschalt-Klick", "Mehrfachauswahl"),
            ("Ziehen im Leeren", "Auswahlrahmen"),
            ("⌘A", "Alles auswählen"),
            ("⇧⌘A", "Gleiche Ebene auswählen"),
            ("⌘⌥A", "Nächste Ebene auswählen"),
            ("⌥A", "Gleichen Typ auswählen"),
        ],
    ),
    (
        "Kopieren und Einfügen",
        &[
            ("⌘C / ⌘X / ⌘V", "Kopieren / Ausschneiden / Einfügen"),
            ("⇧⌥⌘V", "Nur Text einfügen"),
            #[cfg(target_os = "macos")]
            ("⌃⌘V", "Inhalte einfügen"),
            #[cfg(not(target_os = "macos"))]
            ("⌘Einfg / ⇧Einfg / ⇧Entf", "Kopieren / Einfügen / Ausschneiden"),
            ("⇧⌘C / ⇧⌘V", "Format kopieren / einfügen"),
        ],
    ),
    (
        "Text formatieren",
        &[
            ("⌘B / ⌘I / ⌘U", "Fett / Kursiv / Unterstrichen"),
            ("⇧⌘W", "Nur Wörter unterstreichen"),
            ("⌘D / ⇧⌘F", "Fenster „Schriftart“"),
            ("⇧⌘> / ⇧⌘<", "Schrift größer / kleiner"),
            ("⌘9 / ⌘8, ⌘] / ⌘[", "Schrift um 1 pt größer / kleiner"),
            ("⌘L / ⌘E / ⌘R", "Linksbündig / Zentriert / Rechtsbündig"),
            ("⇧F3", "Groß-/Kleinschreibung ändern"),
            ("⌘1 / ⌘5 / ⌘2", "Zeilenabstand 1 / 1,5 / 2"),
            ("⌘⌥1 / ⌘⌥2 / ⇧⌘N", "Formatvorlage Titel / Überschrift / Standard"),
            ("⇧⌘+ / ⇧⌘−", "Hochgestellt / Tiefgestellt"),
            ("⌃Leertaste", "Alle Formatierungen löschen"),
        ],
    ),
    (
        "Links, Kommentare, Suchen",
        &[
            ("⌘K", "Link einfügen"),
            ("Alt-Klick", "Link öffnen"),
            ("⌘⌥M", "Kommentar"),
            ("⇧⌘E", "Änderungen nachverfolgen"),
            ("⌘F", "Suchen"),
            #[cfg(not(target_os = "macos"))]
            ("⌘H", "Ersetzen"),
            #[cfg(target_os = "macos")]
            ("⌃H", "Ersetzen"),
            ("⇧F4", "Weitersuchen"),
            ("F7", "Rechtschreibung prüfen"),
            ("⇧F7", "Synonyme"),
            ("⇧⌘G", "Wörter zählen"),
            ("⌃⌥Leertaste", "Laut vorlesen"),
        ],
    ),
    (
        "Ansicht",
        &[
            ("⌘0", "Zoom 100 %"),
            ("⌘⌥0", "Einpassen"),
            ("⌘+ / ⌘−", "Vergrößern / Verkleinern"),
            ("⌘ + Mausrad", "Zoomen"),
            ("Bild auf / Bild ab", "Einen Bildschirm weiter"),
            ("⌘Bild auf / ⌘Bild ab", "Vorige / nächste Seite"),
            ("F6 / ⇧F6", "Nächster / voriger Bereich"),
            #[cfg(not(target_os = "macos"))]
            ("⌘⌥P / ⌘⌥O", "Mindmap / Gliederung"),
            ("Rechte Maustaste / Leertaste + Ziehen", "Ansicht verschieben"),
            #[cfg(not(target_os = "macos"))]
            ("⌥⇧1 … ⌥⇧9", "Ebenen zeigen"),
            #[cfg(target_os = "macos")]
            ("⌃⇧1 … ⌃⇧9", "Ebenen zeigen"),
            #[cfg(not(target_os = "macos"))]
            ("⌥⇧A", "Alles ein- und ausklappen"),
            #[cfg(target_os = "macos")]
            ("⌃⇧A", "Alles ein- und ausklappen"),
            ("⌘⌥F", "Fokus auf Teilbaum"),
            ("F5", "Präsentation"),
            ("⇧F5", "Präsentation ab aktueller Folie"),
            ("F11", "Zen-Modus"),
            ("⌘F1", "Menüband ein- und ausblenden"),
        ],
    ),
    (
        "Datei und Programm",
        &[
            ("⌘N / ⌘O / ⌘S", "Neu / Öffnen / Speichern"),
            ("⇧⌘S / F12", "Speichern unter"),
            ("⌘P / ⌘F2", "Drucken"),
            ("⌘F12 / ⇧F12 / ⇧⌘F12", "Öffnen / Speichern / Drucken"),
            ("⌘Z / ⇧⌘Z", "Rückgängig / Wiederholen"),
            ("F4 / ⌘Y", "Letzten Schritt wiederholen"),
            ("⌘F6 / ⇧⌘F6", "Nächstes / voriges Fenster"),
            ("⌥F8", "Makros anzeigen …"),
            #[cfg(not(target_os = "macos"))]
            ("⌘W", "Fenster schließen"),
            ("F1", "Bedienungshilfe"),
            ("Alt, F10", "KeyTips"),
            ("Alt+Q", "Befehlssuche"),
        ],
    ),
];

/// Alle Tastenkürzel hintereinander.
pub(crate) fn shortcuts() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    SHORTCUT_GROUPS.iter().flat_map(|g| g.1)
}

/// Wirkung eines Tastenkürzels für die Übersichten, immer mit großem Anfangsbuchstaben.
pub(crate) fn shortcut_text(what: &str) -> String {
    let t = crate::i18n::tr(what);
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Ersetzt ⌘/⇧ in Beschriftungen durch Text, den jede Schrift darstellen kann.
pub(super) fn keys(s: &str) -> String {
    keys_plain(crate::i18n::tr(s))
}

/// Wie [`keys`], für schon übersetzten Text (z. B. aus der Bedienungshilfe).
pub(super) fn keys_plain(s: &str) -> String {
    if cfg!(target_os = "macos") {
        // Word auf dem Mac: Menüband ⌥⌘R, Kommentar ⌥⌘A; die nächste Ebene weicht auf ⌃⌘A aus
        return s.replace("⌘F1", "⌥⌘R").replace("⌘H", "⌃H").replace("⌃Home", "⌘Home").replace("⌘⌥A", "⌃⌘A").replace("⌘⌥M", "⌥⌘A");
    }
    let cmd = crate::i18n::tr(CMD);
    let shift = format!("{}+", crate::i18n::tr("Umschalt"));
    // Word unter Windows: Format mit Strg+Alt+C und V, „Nur Text“ mit Strg+Umschalt+V
    let s = s.replace("⇧⌘C", "⌘⌥C").replace("⇧⌘V", "⌘⌥V").replace("⇧⌥⌘V", "⇧⌘V");
    s.replace("⇧⌘", &format!("{cmd}{shift}"))
        .replace("⌘⌥", &format!("{cmd}Alt+"))
        .replace("⌘ +", &format!("{} +", cmd.trim_end_matches('+')))
        // „⌘-Klick“ heißt „Strg+Klick“, „⌘-“ allein ist die Minustaste
        .replace("⌘-)", &format!("{cmd}−)"))
        .replace("⌘-", cmd)
        .replace('⌘', cmd)
        .replace('⇧', &shift)
        .replace('⌥', "Alt+")
        .replace('⌃', cmd)
        .replace('↑', crate::i18n::tr("Pfeil hoch"))
        .replace('↓', crate::i18n::tr("Pfeil runter"))
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) theme: usize,
    pub(super) layout: Option<LayoutKind>,
    pub(super) recent: Vec<String>,
    pub(super) recent_times: std::collections::BTreeMap<String, i64>,
    pub(super) favorites: Vec<String>,
    /// Zoom, Ausschnitt und Punkt je Datei
    pub(super) file_views: returning::FileViews,
    pub(super) last_file: Option<String>,
    #[serde(default)]
    pub(super) ribbon_collapsed: bool,
    #[serde(default)]
    pub(super) autosave: bool,
    #[serde(default)]
    pub(super) last_light: usize,
    #[serde(default)]
    pub(super) ui_mode: UiMode,
    #[serde(default)]
    pub(super) canvas_mode: CanvasMode,
    #[serde(default)]
    pub(super) minimap: bool,
    #[serde(default)]
    pub(super) author: Option<String>,
    #[serde(default = "yes")]
    pub(super) auto_update: bool,
    #[serde(default = "yes")]
    pub(super) mini_toolbar: bool,
    /// alte Einstellung (nur Deutsch/Englisch), wird beim Laden übernommen
    #[serde(default, skip_serializing)]
    pub(super) language: Option<LegacyLanguage>,
    /// Sprachcode der Oberfläche; `None` = wie das System
    #[serde(default)]
    pub(super) ui_language: Option<String>,
    #[serde(default = "yes")]
    pub(super) fit_on_open: bool,
    #[serde(default = "yes")]
    pub(super) animations: bool,
    #[serde(default = "yes")]
    pub(super) marquee_select: bool,
    #[serde(default = "sixty")]
    pub(super) backup_secs: u32,
    #[serde(default)]
    pub(super) default_font: Option<String>,
    /// Schrift der Oberfläche: `None` = wie Office (Systemschrift), sonst eine mitgelieferte Schrift
    #[serde(default)]
    pub(super) ui_font: Option<String>,
    /// Akzentfarbe der Oberfläche: `None` = wie das System, `"mindfrei"` = Türkis, sonst `#RRGGBB`
    #[serde(default)]
    pub(super) ui_accent: Option<String>,
    #[serde(default)]
    pub(super) last_update_check: u64,
    /// Ziehen verschiebt Punkte frei (Grundeinstellung: an)
    #[serde(default = "yes")]
    pub(super) free_move: bool,
    /// zuletzt gewählter Drucker (Name im System), beidseitiger Druck und Papier im Drucker
    #[cfg(not(target_arch = "wasm32"))]
    #[serde(default)]
    pub(super) printer: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    #[serde(default)]
    pub(super) print_sides: crate::printer::Sides,
    #[cfg(not(target_arch = "wasm32"))]
    #[serde(default)]
    pub(super) print_paper: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    #[serde(default)]
    pub(super) print_fit: crate::printer::Fit,
    /// eigene Tastenkürzel: (Tasten wie „Cmd+Shift+K“, Befehl)
    #[serde(default)]
    pub(super) custom_keys: Vec<(String, String)>,
    /// eigene Designs bis 0.7.2: (Name, Gestaltung wie in der Datei). Jetzt sind es Dateien; hier stehen
    /// sie nur noch in einer gesicherten Einstellungsdatei.
    #[serde(default)]
    pub(super) designs: Vec<(String, String)>,
    /// zuletzt im Fenster „Farben“ gewählte Farben (`#rrggbb`)
    #[serde(default)]
    pub(super) recent_colors: Vec<String>,
    /// zuletzt gewählte Schriften, neueste zuerst
    #[serde(default)]
    pub(super) recent_fonts: Vec<String>,
    /// zuletzt gesetzte Symbole, neueste zuerst
    #[serde(default)]
    pub(super) recent_icons: Vec<String>,
    /// falsch geschriebene Wörter beim Schreiben unterstreichen
    #[serde(default = "yes")]
    pub(super) spell_check: bool,
    /// Sprache der Rechtschreibprüfung (z. B. de_AT); `None` = wie System/Oberfläche
    #[serde(default)]
    pub(super) spell_lang: Option<String>,
    /// Gliederung als schmales Blatt statt über die ganze Breite
    #[serde(default)]
    pub(super) outline_narrow: bool,
    /// Gantt: senkrechte Linie für heute
    #[serde(default = "yes")]
    pub(super) gantt_today: bool,
    /// Gantt: Zeile mit dem Jahr über den Monaten
    #[serde(default = "yes")]
    pub(super) gantt_year: bool,
    /// Gantt: Zeile mit den Kalenderwochen (ISO 8601)
    #[serde(default = "yes")]
    pub(super) gantt_weeks: bool,
    /// Gantt: „KW“ vor der Wochenzahl
    #[serde(default = "yes")]
    pub(super) gantt_week_label: bool,
    /// Seitenleiste mit Text, Notiz, Aufgabe …
    #[serde(default = "yes")]
    pub(super) show_panel: bool,
    /// zuletzt offene Seite des Formatbereichs
    #[serde(default)]
    pub(super) pane_page: inspector::Page,
    /// Gantt: kritischen Pfad hervorheben
    #[serde(default)]
    pub(super) gantt_critical: bool,
    /// Gantt: ursprünglichen Plan zeigen
    #[serde(default = "yes")]
    pub(super) gantt_baseline: bool,
    /// Gantt: überfällige Aufgaben rot zeigen
    #[serde(default = "yes")]
    pub(super) gantt_overdue: bool,
    /// Gantt: Balken über zusammengehörigen Aufgaben
    #[serde(default)]
    pub(super) gantt_summary: views::SummaryBars,
    /// Gantt: Breite eines Tages; 0 = ganzer Plan
    #[serde(default)]
    pub(super) gantt_day_w: f32,
    /// Doppelklick, Einfügen, Start, Bilder, Links, zuletzt verwendet, Rückgängig
    #[serde(default)]
    pub(super) behaviour: Behaviour,
    /// Symbolleiste für den Schnellzugriff: Befehle, Lage, Beschriftung
    #[serde(default)]
    pub(super) quick: quick::QuickAccess,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum LegacyLanguage {
    De,
    En,
}

pub(super) fn yes() -> bool {
    true
}

pub(super) fn sixty() -> u32 {
    60
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: 0,
            layout: None,
            recent: Vec::new(),
            recent_times: Default::default(),
            file_views: Default::default(),
            favorites: Vec::new(),
            last_file: None,
            ribbon_collapsed: false,
            autosave: false,
            last_light: 0,
            ui_mode: UiMode::default(),
            canvas_mode: CanvasMode::default(),
            minimap: false,
            author: None,
            auto_update: true,
            mini_toolbar: true,
            language: None,
            ui_language: None,
            fit_on_open: true,
            animations: true,
            marquee_select: true,
            backup_secs: 60,
            default_font: None,
            ui_font: None,
            ui_accent: None,
            last_update_check: 0,
            free_move: true,
            #[cfg(not(target_arch = "wasm32"))]
            printer: None,
            #[cfg(not(target_arch = "wasm32"))]
            print_sides: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            print_paper: None,
            #[cfg(not(target_arch = "wasm32"))]
            print_fit: Default::default(),
            custom_keys: Vec::new(),
            designs: Vec::new(),
            recent_colors: Vec::new(),
            recent_fonts: Vec::new(),
            recent_icons: Vec::new(),
            spell_check: true,
            spell_lang: None,
            outline_narrow: false,
            gantt_today: true,
            gantt_year: true,
            gantt_weeks: true,
            gantt_week_label: true,
            show_panel: true,
            pane_page: Default::default(),
            gantt_critical: false,
            gantt_baseline: true,
            gantt_overdue: true,
            gantt_summary: Default::default(),
            gantt_day_w: 0.0,
            behaviour: Behaviour::default(),
            quick: Default::default(),
        }
    }
}

impl Mindfrei {
    /// Alle Einstellungen auf Standard (Datei und zuletzt verwendet bleiben).
    pub(crate) fn reset_settings(&mut self) {
        let d = Settings::default();
        self.autosave = d.autosave;
        self.ui_mode = d.ui_mode;
        self.canvas_mode = d.canvas_mode;
        self.minimap = d.minimap;
        self.auto_update = d.auto_update;
        self.mini_toolbar = d.mini_toolbar;
        self.language = d.ui_language;
        crate::i18n::set(self.language.as_deref());
        self.fit_on_open = d.fit_on_open;
        self.animations = d.animations;
        self.marquee_select = d.marquee_select;
        self.backup_secs = d.backup_secs;
        self.default_font = None;
        self.set_ui_font(None);
        self.ui_accent = None;
        self.free_move = d.free_move;
        self.spell_check = d.spell_check;
        self.spell_lang = d.spell_lang;
        self.gantt = GanttShow { today: d.gantt_today, year: d.gantt_year, weeks: d.gantt_weeks, week_label: d.gantt_week_label, critical: d.gantt_critical, baseline: d.gantt_baseline, overdue: d.gantt_overdue, summary: d.gantt_summary, day_w: d.gantt_day_w };
        self.show_panel = d.show_panel;
        if let Err(e) = mindfrei_core::design_groups::store(&Default::default()) {
            self.failed(&e);
        }
        self.beh = d.behaviour;
        self.quick = d.quick;
        self.status = crate::i18n::tr("Einstellungen zurückgesetzt").into();
    }
}
