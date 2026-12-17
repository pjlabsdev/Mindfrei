//! Die Mindfrei-Oberfläche.

use crate::layout::{self, Layout, LayoutKind};
use crate::route;
use crate::model::{Map, NodeId, Side};
use crate::theme::{self, parse_hex, to_hex, Theme};
use crate::engine::{self, Session};
use crate::export;
use serde_json::json;
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Modifiers, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

mod backstage;
mod chrome;
mod dialog;
mod extras;
pub mod draw;
pub use extras::migrate_from_pjmind;
#[cfg(not(target_arch = "wasm32"))]
pub use extras::install_crash_log;
pub use draw::{branch_color, family, font_size, wrap_text};
mod icons;
#[cfg(test)]
mod i18n_check;
mod keytips;
mod objects;
mod protect;
mod ribbon;
mod tools;
mod look_ui;
mod content_ui;
mod spell_ui;
mod image_ui;
mod slides_ui;
mod views;
#[cfg(not(target_arch = "wasm32"))]
mod updates;
use ribbon::MARKERS;


#[cfg(target_os = "macos")]
const CMD: &str = "Cmd+";
#[cfg(not(target_os = "macos"))]
const CMD: &str = "Strg+";

/// Ersetzt ⌘/⇧ in Beschriftungen durch Text, den jede Schrift darstellen kann.
/// Alle Tastenkürzel (Hilfe-Fenster und Einstellungen).
pub(crate) const SHORTCUTS: &[(&str, &str)] = &[
    ("Tab", "Unterpunkt anlegen"),
    ("Enter", "Nachbarpunkt anlegen"),
    ("Umschalt+Enter", "Nachbarpunkt davor anlegen"),
    ("⌘Enter", "Elternthema einfügen"),
    ("⌘→", "eine Ebene tiefer"),
    ("Umschalt+Tab / ⌘←", "eine Ebene höher"),
    ("Pos1", "zum zentralen Thema"),
    ("F2, Doppelklick, lostippen", "Text bearbeiten"),
    ("Umschalt+Enter beim Bearbeiten", "neue Zeile im Text"),
    ("Esc", "Bearbeiten abbrechen"),
    ("Leertaste", "ein- und ausklappen"),
    ("Pfeiltasten", "navigieren"),
    ("⌘↑ / ⌘↓", "Punkt verschieben"),
    ("⌘⌥Pfeiltasten", "Punkt frei verschieben"),
    ("Entf", "Punkt löschen"),
    ("⌘Z / ⇧⌘Z", "Rückgängig / Wiederholen"),
    ("⌘N / ⌘O / ⌘S", "Neu / Öffnen / Speichern"),
    ("⌘B / ⌘I / ⌘U", "Fett / Kursiv / Unterstrichen"),
    ("⇧⌘> / ⇧⌘<", "Schrift größer / kleiner"),
    ("⌘] / ⌘[", "Schrift um 1 pt größer / kleiner"),
    ("⌘L / ⌘E / ⌘R", "Linksbündig / Zentriert / Rechtsbündig"),
    ("⌃Leertaste", "Zeichenformat löschen"),
    ("⇧⌘C / ⇧⌘V", "Format kopieren / einfügen"),
    ("⌘K", "Link einfügen"),
    ("⌘⌥M", "Kommentar"),
    ("⌘P", "Drucken"),
    ("⌘F1", "Menüband ein- und ausblenden"),
    ("⌘F", "Suchen"),
    ("⌘H", "Ersetzen"),
    ("⇧⌘F", "Fokus auf Teilbaum"),
    ("F5", "Präsentation"),
    ("⇧F5", "Präsentation ab aktueller Folie"),
    ("F11", "Zen-Modus"),
    ("⌘D", "Duplizieren"),
    ("⌘A", "Alles auswählen"),
    ("⇧⌘A", "Gleiche Ebene auswählen"),
    ("⌘⌥A", "Nächste Ebene auswählen"),
    ("⌥A", "Gleichen Typ auswählen"),
    ("⇧⌘Pos1 / ⇧⌘Ende", "An den Anfang / an das Ende"),
    ("⌘M", "Mehrere Themen"),
    ("⌘⌥V", "Inhalte einfügen"),
    ("⌘Einfg", "In Unterthema kopieren"),
    ("⌘0", "Einpassen"),
    ("⌘ + Mausrad", "Zoomen"),
    ("Ziehen im Leeren", "Auswahlrahmen"),
    ("Rechte Maustaste / Leertaste + Ziehen", "Ansicht verschieben"),
    ("Punkt ziehen", "umhängen oder Seite wechseln"),
    ("Umschalt + Punkt ziehen", "Punkt frei verschieben"),
    ("⌘-Klick / Umschalt-Klick", "Mehrfachauswahl"),
    ("Alt-Klick", "Link öffnen"),
    ("Alt, F10", "KeyTips"),
    ("Alt+Q", "Befehlssuche"),
];

fn keys(s: &str) -> String {
    let s = crate::i18n::tr(s);
    if cfg!(target_os = "macos") {
        // Word auf dem Mac: Menüband ⌥⌘R, Kommentar ⌥⌘A
        return s.replace("⌘F1", "⌥⌘R").replace("⌘⌥M", "⌥⌘A");
    }
    let cmd = crate::i18n::tr(CMD);
    let shift = format!("{}+", crate::i18n::tr("Umschalt"));
    s.replace("⇧⌘", &format!("{cmd}{shift}"))
        .replace("⌘⌥", &format!("{cmd}Alt+"))
        .replace("⌘ +", &format!("{} +", cmd.trim_end_matches('+')))
        .replace("⌘-", cmd)
        .replace('⌘', cmd)
        .replace('⌥', "Alt+")
        .replace('⌃', cmd)
        .replace('↑', crate::i18n::tr("Pfeil hoch"))
        .replace('↓', crate::i18n::tr("Pfeil runter"))
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    theme: usize,
    layout: Option<LayoutKind>,
    recent: Vec<String>,
    last_file: Option<String>,
    #[serde(default)]
    ribbon_collapsed: bool,
    #[serde(default)]
    autosave: bool,
    #[serde(default)]
    last_light: usize,
    #[serde(default)]
    ui_mode: UiMode,
    #[serde(default)]
    canvas_mode: CanvasMode,
    #[serde(default)]
    minimap: bool,
    #[serde(default)]
    author: Option<String>,
    #[serde(default = "yes")]
    auto_update: bool,
    #[serde(default = "yes")]
    mini_toolbar: bool,
    /// alte Einstellung (nur Deutsch/Englisch), wird beim Laden übernommen
    #[serde(default, skip_serializing)]
    language: Option<LegacyLanguage>,
    /// Sprachcode der Oberfläche; `None` = wie das System
    #[serde(default)]
    ui_language: Option<String>,
    #[serde(default = "yes")]
    fit_on_open: bool,
    #[serde(default = "yes")]
    animations: bool,
    #[serde(default = "yes")]
    marquee_select: bool,
    #[serde(default = "sixty")]
    backup_secs: u32,
    #[serde(default)]
    default_font: Option<String>,
    /// Schrift der Oberfläche: `None` = wie Office (Systemschrift), sonst eine mitgelieferte Schrift
    #[serde(default)]
    ui_font: Option<String>,
    #[serde(default)]
    last_update_check: u64,
    /// Ziehen verschiebt Punkte frei (Grundeinstellung: an)
    #[serde(default = "yes")]
    free_move: bool,
    /// eigene Tastenkürzel: (Tasten wie „Cmd+Shift+K“, Befehl)
    #[serde(default)]
    custom_keys: Vec<(String, String)>,
    /// eigene Designs: (Name, Gestaltung wie in der Datei)
    #[serde(default)]
    designs: Vec<(String, String)>,
    /// falsch geschriebene Wörter beim Schreiben unterstreichen
    #[serde(default = "yes")]
    spell_check: bool,
    /// Sprache der Rechtschreibprüfung (z. B. de_AT); `None` = wie System/Oberfläche
    #[serde(default)]
    spell_lang: Option<String>,
    /// Gliederung als schmales Blatt statt über die ganze Breite
    #[serde(default)]
    outline_narrow: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum LegacyLanguage {
    De,
    En,
}

fn yes() -> bool {
    true
}
fn sixty() -> u32 {
    60
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: 0,
            layout: None,
            recent: Vec::new(),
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
            last_update_check: 0,
            free_move: true,
            custom_keys: Vec::new(),
            designs: Vec::new(),
            spell_check: true,
            spell_lang: None,
            outline_narrow: false,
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
        self.free_move = d.free_move;
        self.spell_check = d.spell_check;
        self.spell_lang = d.spell_lang;
        self.status = crate::i18n::tr("Einstellungen zurückgesetzt").into();
    }
}

struct Edit {
    id: NodeId,
    text: String,
    focus: bool,
    created: bool,
}

/// Antwort auf eine Rückfrage (Speichern/Wiederherstellen, Nicht speichern/Verwerfen, Abbrechen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Decision {
    Accept,
    Discard,
    Cancel,
}

#[derive(PartialEq, Debug)]
enum Pending {
    None,
    Open,
    OpenPath(String),
    Close,
    Template(usize),
    Import,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Ein Feld des Schriftkopfs in Bearbeitung (Bezeichnung so, wie sie angezeigt wird).
struct TbEdit {
    field: usize,
    label: String,
    value: String,
    focus: bool,
}

/// Blätter um die Map, wenn ein Papierformat für die Arbeitsfläche gewählt ist (Weltkoordinaten).
struct Sheet {
    setup: crate::page::PageSetup,
    sheets: crate::page::Sheets,
    /// alle Blätter zusammen
    block: Rect,
    /// innerhalb des äußeren Rands
    inner: Rect,
}

/// Hell/Dunkel der Arbeitsfläche (Papier), unabhängig von der Oberfläche: so lässt sich
/// die Druckansicht prüfen, während Menüband und Fenster dunkel bleiben.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CanvasMode {
    #[default]
    Light,
    Dark,
    FollowUi,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Map,
    Outline,
    Gantt,
    Brainstorm,
    Kanban,
}

pub struct Mindfrei {
    s: Session,
    last_copy: String,
    images: draw::ImageCache,
    painter_from: Option<NodeId>,
    painter_sticky: bool,
    /// „Format kopieren“ (⇧⌘C): Quelle für „Format einfügen“ (⇧⌘V)
    format_clip: Option<NodeId>,
    link_pick: Option<NodeId>,
    zen: bool,
    minimap: bool,
    canvas_rect: Option<Rect>,
    last_backup: f64,
    backup_written: bool,
    recovery: Option<String>,
    comment_draft: String,
    focus_comment: bool,
    author: String,
    ctx_world: (f32, f32),
    ctx_on_node: bool,
    multi: std::collections::HashSet<NodeId>,
    tools: tools::Tools,
    content: content_ui::Content,
    keytips: keytips::KeyTips,
    pending_copy: Option<String>,
    edit: Option<Edit>,
    pan: Vec2,
    zoom: f32,
    fit_next: bool,
    center_on: Option<NodeId>,
    view_root: Option<NodeId>,
    ctx: Option<egui::Context>,
    sel_arrow: Option<usize>,
    link_from: Option<NodeId>,
    drag_free_start: Option<(f32, f32)>,
    view: View,
    present: Option<usize>,
    /// Zeichenwerkzeuge der Präsentation (Laserpointer, Stift, Marker, Radierer)
    ink: views::Ink,
    replace: Option<(String, String)>,
    focus_task: bool,
    replace_case: bool,
    replace_notes: bool,
    focus_tags: bool,
    present_fit: bool,
    /// Präsentation „Ast für Ast“ statt Folien
    present_traverse: bool,
    /// Beginn der Präsentation (egui-Zeit) für den Zeitnehmer
    present_t0: f64,
    themes: Vec<Theme>,
    theme: usize,
    search: String,
    hits: Vec<NodeId>,
    hit_pos: usize,
    focus_search: bool,
    drag_node: Option<NodeId>,
    /// Startpunkt des Auswahlrahmens (Bildschirm)
    marquee: Option<Pos2>,
    drag_offset_start: Option<(f32, f32)>,
    #[cfg(not(target_arch = "wasm32"))]
    updates: updates::Updates,
    auto_update: bool,
    last_update_check: u64,
    update_checked: bool,
    recovery_file: Option<std::path::PathBuf>,
    autosave_pause_until: f64,
    last_heartbeat: f64,
    drag_moving: bool,
    drag_snap_rest: Vec2,
    /// gezogener Ziehpunkt einer Linie: Ziel, welcher der beiden, gespeicherte Form vorher
    drag_bend: Option<(draw::BendTarget, usize, Option<route::Bend>)>,
    /// Griff einer Beziehung wird gezogen: Beziehung, Griff, Aussehen vorher, Zeiger
    drag_part: Option<(usize, draw::ArrowPart, Option<String>, Pos2)>,
    /// Zeiger beim Umhängen einer Beziehung (für die Vorschau)
    drag_part_pos: Option<Pos2>,
    /// gewählte Kategorie der Vorlagengalerie (0 = alle)
    pub(crate) tpl_cat: usize,
    /// Ziehen verschiebt Punkte frei statt sie umzuhängen
    free_move: bool,
    /// Rechtschreibung beim Schreiben unterstreichen
    pub(crate) spell_check: bool,
    /// Sprache der Rechtschreibprüfung; `None` = automatisch
    pub(crate) spell_lang: Option<String>,
    /// Fenster „Rechtschreibung“
    spell: spell_ui::Spell,
    /// Gliederung schmal (Blatt) statt breit
    outline_narrow: bool,
    /// Bericht vom letzten Absturz (Datei, Text), bis der Hinweis bestätigt ist
    crash_report: Option<(PathBuf, String)>,
    /// Fenster „Bild zuschneiden“: Punkt und Ränder (links, oben, rechts, unten als Anteile)
    img_crop: Option<(NodeId, [f32; 4])>,
    /// kleine Formatleiste über dem ausgewählten Punkt (wie in Word und EdrawMind)
    mini_toolbar: bool,
    /// Formatleiste für diesen Punkt ausgeblendet (Klick ins Leere oder Esc), bis wieder ein Punkt gewählt wird
    mini_hidden_for: Option<NodeId>,
    /// Klick ins Leere: nichts ist ausgewählt, solange die Auswahl auf diesem Punkt steht
    deselected: Option<NodeId>,
    opt_cat: backstage::OptCat,
    open_fit: bool,
    applied_anim: Option<bool>,
    /// Sprachcode der Oberfläche; `None` = wie das System
    pub(crate) language: Option<String>,
    fit_on_open: bool,
    animations: bool,
    marquee_select: bool,
    backup_secs: u32,
    default_font: Option<String>,
    /// Schrift der Oberfläche (siehe Settings::ui_font)
    pub(crate) ui_font: Option<String>,
    /// zum Neuladen der Schriften, wenn sich die Oberflächenschrift ändert
    fonts_ctx: egui::Context,
    drag_pos: Option<Pos2>,
    show_panel: bool,
    status: String,
    recent: Vec<String>,
    pending: Pending,
    confirm: bool,
    /// Fehler, der in der offenen Rückfrage angezeigt wird (z. B. Speichern fehlgeschlagen)
    dialog_error: Option<String>,
    allow_close: bool,
    panel_snapshot: bool,
    last_layout: Option<Rc<Layout>>,
    ribbon_tab: usize,
    ribbon_collapsed: bool,
    /// Kontext-Register „Schriftkopf“ sichtbar (wie Kopf- und Fußzeilentools in Office)
    tb_tools: bool,
    /// gewähltes Feld des Schriftkopfs
    tb_sel: Option<usize>,
    /// Feld des Schriftkopfs, das gerade auf dem Blatt bearbeitet wird
    tb_edit: Option<TbEdit>,
    /// Felder des Schriftkopfs auf dem Bildschirm (letztes Bild): Rechteck, Feldnummer
    tb_cells: Vec<(Rect, usize)>,
    focus_note: bool,
    focus_link: bool,
    show_help: bool,
    show_about: bool,
    /// eigene Tastenkürzel und das Feld, in dem gerade eins aufgenommen wird
    custom_keys: Vec<(String, String)>,
    key_rec: tools::KeyRec,
    /// eigene Designs und der Name für das nächste
    pub(crate) designs: Vec<(String, String)>,
    pub(crate) design_name: String,
    backstage: Option<backstage::Page>,
    autosave: bool,
    palette: Option<String>,
    style_dirty: bool,
    last_title: String,
    last_light: usize,
    ui_mode: UiMode,
    canvas_mode: CanvasMode,
    applied_dark: Option<bool>,
    /// Programm-Icon zuletzt für diese Oberfläche gesetzt (hell/dunkel)
    icon_dark: Option<bool>,
    /// Umbrochene Zeilen je Punkt mit allem, wovon sie abhängen (Index = Punkt-Kennung)
    lines_memo: Vec<Option<LineMemo>>,
    /// Bildpunktdichte, für die `lines_memo` gilt
    lines_ppp: f32,
    /// gemessene Textbreiten der Map-Schriften
    widths: draw::WidthCache,
    /// Anordnung des letzten Bilds: bleibt gültig, solange sich Map, Ansicht und Schrift nicht ändern
    layout_cache: Option<LayoutCache>,
    /// gemessene Größe je Punkt (Tiefe, Zeilen, Größe); gilt, solange die Map gleich bleibt
    /// (beim Tippen ändern sich nur die Zeilen des bearbeiteten Punkts)
    sizes: std::cell::RefCell<Vec<Option<SizeMemo>>>,
    formula_edit: Option<(NodeId, String)>,
    table_edit: Option<objects::TableEdit>,
    /// Folienleiste (Folienmodus)
    slides: slides_ui::SlidePanel,
    page_rename: Option<(usize, String)>,
    board: objects::Board,
    obj_focus: bool,
    /// Exportieren: alle Seiten statt nur der aktuellen
    export_all_pages: bool,
    /// Exportieren: gewählter Bereich und Dateityp (wie in Word)
    export_cat: backstage::ExportCat,
    export_image: &'static str,
    export_doc: &'static str,
    /// Kennwort abfragen oder setzen
    password_dlg: Option<protect::PasswordDlg>,
}

impl Mindfrei {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = extras::data_dir() {
            let _ = crate::more::VERSIONS_BASE.set(dir.join("Versionen"));
            mindfrei_core::spell::set_personal_path(dir.join("Wörterbuch.txt"));
        }
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        let last_file = settings.last_file.clone();
        let mut app = Self::with_settings(&cc.egui_ctx, settings);
        #[cfg(not(target_arch = "wasm32"))]
        {
            app.crash_report = extras::take_crash_report();
        }
        let arg = std::env::args().nth(1).filter(|a| {
            let ext = std::path::Path::new(a).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            crate::import::IMPORT_EXT.contains(&ext.as_str())
        });
        if let Some(p) = arg.or(last_file) {
            app.load(PathBuf::from(p));
        }
        app.check_recovery();
        app
    }

    /// Aufbau ohne Fenster: auch für Tests mit einem eigenen `egui::Context`.
    fn with_settings(egui_ctx: &egui::Context, settings: Settings) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        register_renderer();
        install_fonts(egui_ctx, settings.ui_font.as_deref());
        // früher nur Deutsch (Standard) oder Englisch: Englisch bleibt, sonst gilt die Systemsprache
        let language = settings.ui_language.clone().or_else(|| matches!(settings.language, Some(LegacyLanguage::En)).then(|| "en".to_string()));
        // vor der Willkommens-Map, damit sie schon in der richtigen Sprache entsteht
        crate::i18n::set(language.as_deref());
        let themes = theme::themes();
        let mut app = Self {
            s: Session::new(welcome_map()),
            last_copy: String::new(),
            images: draw::ImageCache { ctx: Some(egui_ctx.clone()), ..Default::default() },
            multi: Default::default(),
            tools: Default::default(),
            content: Default::default(),
            custom_keys: settings.custom_keys.clone(),
            key_rec: Default::default(),
            designs: settings.designs.clone(),
            design_name: String::new(),
            painter_from: None,
            painter_sticky: false,
            format_clip: None,
            link_pick: None,
            zen: false,
            minimap: settings.minimap,
            canvas_rect: None,
            last_backup: 0.0,
            backup_written: false,
            recovery: None,
            comment_draft: String::new(),
            focus_comment: false,
            author: settings.author.clone().unwrap_or_else(|| std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default()),
            ctx_world: (0.0, 0.0),
            ctx_on_node: false,
            keytips: Default::default(),
            pending_copy: None,
            edit: None,
            pan: Vec2::ZERO,
            zoom: 1.0,
            fit_next: true,
            center_on: None,
            view_root: None,
            ctx: Some(egui_ctx.clone()),
            sel_arrow: None,
            link_from: None,
            drag_free_start: None,
            view: View::Map,
            present: None,
            ink: Default::default(),
            replace: None,
            focus_task: false,
            replace_case: false,
            replace_notes: false,
            focus_tags: false,
            present_fit: false,
            present_traverse: false,
            present_t0: 0.0,
            theme: settings.theme.min(themes.len() - 1),
            themes,
            search: String::new(),
            hits: Vec::new(),
            hit_pos: 0,
            focus_search: false,
            drag_node: None,
            marquee: None,
            drag_offset_start: None,
            #[cfg(not(target_arch = "wasm32"))]
            updates: Default::default(),
            auto_update: settings.auto_update,
            last_update_check: settings.last_update_check,
            update_checked: false,
            recovery_file: None,
            autosave_pause_until: 0.0,
            last_heartbeat: -100.0,
            drag_moving: false,
            drag_snap_rest: Vec2::ZERO,
            drag_bend: None,
            drag_part: None,
            drag_part_pos: None,
            tpl_cat: 0,
            free_move: settings.free_move,
            spell_check: settings.spell_check,
            spell_lang: settings.spell_lang.clone(),
            spell: Default::default(),
            outline_narrow: settings.outline_narrow,
            crash_report: None,
            img_crop: None,
            mini_toolbar: settings.mini_toolbar,
            mini_hidden_for: None,
            deselected: None,
            opt_cat: Default::default(),
            open_fit: true,
            applied_anim: None,
            language,
            fit_on_open: settings.fit_on_open,
            animations: settings.animations,
            marquee_select: settings.marquee_select,
            backup_secs: settings.backup_secs.clamp(15, 900),
            default_font: settings.default_font.clone(),
            ui_font: settings.ui_font.clone(),
            fonts_ctx: egui_ctx.clone(),
            drag_pos: None,
            show_panel: true,
            status: "Willkommen bei Mindfrei".into(),
            recent: settings.recent,
            pending: Pending::None,
            confirm: false,
            dialog_error: None,
            allow_close: false,
            panel_snapshot: false,
            last_layout: None,
            ribbon_tab: 0,
            ribbon_collapsed: settings.ribbon_collapsed,
            tb_tools: false,
            tb_sel: None,
            tb_edit: None,
            tb_cells: Vec::new(),
            focus_note: false,
            focus_link: false,
            show_help: false,
            show_about: false,
            backstage: None,
            autosave: settings.autosave,
            palette: None,
            style_dirty: false,
            last_title: String::new(),
            last_light: settings.last_light,
            ui_mode: settings.ui_mode,
            canvas_mode: settings.canvas_mode,
            applied_dark: None,
            icon_dark: None,
            lines_memo: Vec::new(),
            lines_ppp: 0.0,
            widths: Default::default(),
            layout_cache: None,
            sizes: Default::default(),
            formula_edit: None,
            table_edit: None,
            slides: Default::default(),
            page_rename: None,
            board: Default::default(),
            obj_focus: false,
            export_all_pages: false,
            export_cat: Default::default(),
            export_image: "png",
            export_doc: "docx",
            password_dlg: None,
        };
        // beim Start noch keine Formatleiste: erst ein Klick auf einen Punkt zeigt sie
        app.mini_hidden_for = Some(app.s.sel);
        crate::i18n::set(app.language.as_deref());
        app.apply_style(egui_ctx);
        app
    }

    /// Farbthema der Map: das Design der Datei, sonst passend zur Arbeitsfläche (hell/dunkel).
    fn theme(&self) -> &Theme {
        if let Some(n) = &self.s.map.style.theme {
            if let Some(t) = self.themes.iter().find(|t| t.name == *n) {
                return t;
            }
        }
        let dark = self.canvas_dark();
        let t = &self.themes[self.theme.min(self.themes.len() - 1)];
        if t.dark == dark {
            t
        } else {
            self.themes.iter().find(|t| t.dark == dark).unwrap_or(t)
        }
    }

    /// Farbthema einer Gestaltung: Designvorlage im (gewählten) Farbschema, sonst das Farbthema,
    /// bei gewähltem Farbschema mit dessen Astfarben.
    pub(crate) fn style_theme(&self, st: &crate::model::MapStyle) -> Theme {
        use mindfrei_core::edraw;
        if let Some(d) = st.design.and_then(edraw::design) {
            if let Some(pal) = st.palette.and_then(edraw::palette).or_else(|| edraw::palette(d.palette)) {
                return d.theme(pal);
            }
        }
        let mut t = st.theme.as_ref().and_then(|n| self.themes.iter().find(|t| t.name == *n)).cloned().unwrap_or_else(|| self.theme().clone());
        if let Some(pal) = st.palette.and_then(edraw::palette) {
            t.branches = pal.acc.iter().map(|&c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)).collect();
        }
        t
    }

    /// Thema für die Zeichenfläche, mit eigener Hintergrundfarbe der Map.
    fn view_theme(&self) -> Theme {
        let mut t = self.style_theme(&self.s.map.style);
        if let Some(bg) = self.s.map.style.background.as_deref().and_then(parse_hex) {
            t.background = bg;
            readable_on(&mut t, bg);
            t.dots = draw::mix(bg, t.text, 0.09);
        }
        t
    }

    /// Ob die Arbeitsfläche dunkel ist; eigene Einstellung, nur bei „Wie die Oberfläche“ gekoppelt.
    fn canvas_dark(&self) -> bool {
        match self.canvas_mode {
            CanvasMode::Light => false,
            CanvasMode::Dark => true,
            CanvasMode::FollowUi => self.ui_dark(),
        }
    }

    fn ui_dark(&self) -> bool {
        match self.ui_mode {
            UiMode::Light => false,
            UiMode::Dark => true,
            UiMode::System => self.ctx.as_ref().and_then(|c| c.system_theme()).is_some_and(|t| t == egui::Theme::Dark),
        }
    }

    fn current_design(&self) -> Option<String> {
        self.s.map.style.design.and_then(mindfrei_core::edraw::design).map(|d| d.name.to_string())
    }

    fn apply_style(&self, ctx: &egui::Context) {
        // Farben der Oberfläche wie in GridCraft (theme.rs, MIT/Apache-2.0)
        let k = ribbon::Tok::of(self.theme());
        let mut v = if k.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = k.window;
        v.window_fill = k.menu_bg;
        v.window_stroke = Stroke::new(1.0, k.border);
        v.extreme_bg_color = k.input_bg;
        v.faint_bg_color = k.window;
        v.override_text_color = Some(k.text);
        v.selection.bg_fill = k.accent_soft;
        v.selection.stroke = Stroke::new(1.0, k.accent);
        v.hyperlink_color = k.accent;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, k.separator);
        v.widgets.inactive.weak_bg_fill = k.card;
        v.widgets.inactive.bg_fill = k.separator;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, k.input_border);
        v.widgets.hovered.weak_bg_fill = k.hover;
        v.widgets.hovered.bg_fill = k.hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, k.input_border);
        v.widgets.active.weak_bg_fill = k.pressed;
        v.widgets.active.bg_fill = k.pressed;
        v.widgets.open.weak_bg_fill = k.pressed;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(3);
        }
        v.menu_corner_radius = CornerRadius::same(6);
        v.window_corner_radius = CornerRadius::same(8);
        ctx.set_visuals(v);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
            s.spacing.menu_margin = egui::Margin::same(6);
        });
    }

    fn title_text(&self) -> String {
        self.s.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("{}.mm", sanitize(&self.s.map.nodes[self.s.map.root].text)))
    }

    /// Führt einen Befehl über seinen Namen aus (Befehlssuche, Menüs).
    fn run(&mut self, id: &str) {
        match id {
            "node.child" => self.add_child(),
            "node.sibling" => self.add_sibling(),
            "node.main" => {
                self.commit_edit();
                self.s.sel = self.s.map.root;
                self.add_child();
            }
            "node.edit" => self.start_edit(self.s.sel, false, None),
            "node.delete" => self.delete_selected(),
            "node.up" | "node.down" => {
                self.exec(if id == "node.up" { "node.moveUp" } else { "node.moveDown" }, json!({}));
            }
            "node.indent" | "node.outdent" => {
                self.commit_edit();
                self.exec(id, json!({}));
                self.center_on = Some(self.s.sel);
            }
            "node.home" => {
                // zurück zum zentralen Thema (im Fokus: zum Fokuspunkt)
                self.commit_edit();
                self.multi.clear();
                self.sel_arrow = None;
                self.s.sel = self.view_root.unwrap_or(self.s.map.root);
                self.center_on = Some(self.s.sel);
            }
            "node.fold" => self.toggle_fold(self.s.sel),
            "node.bold" if self.multi.is_empty() && self.s.map.depth(self.s.sel) < 2 => {
                // wie „format.bold“ und die Schaltfläche: zentrales Thema und Hauptthemen sind immer fett
                self.status = "Zentrales Thema und Hauptthemen sind immer fett".into();
            }
            "node.bold" => {
                // gemischte Auswahl: alle fett, sonst alle umschalten (wie Word)
                let all_bold = std::iter::once(self.s.sel).chain(self.multi.iter().copied()).all(|i| self.s.map.nodes[i].bold);
                self.exec_sel("node.font", json!({"bold": !all_bold}));
            }
            "edit.copy" | "edit.cut" | "edit.duplicate" | "edit.paste" => {
                self.commit_edit();
                if id == "edit.paste" {
                    self.paste_text(None);
                } else if let Some(v) = self.exec(id, json!({})) {
                    if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                        self.last_copy = t.to_string();
                        self.pending_copy = Some(t.to_string());
                    }
                }
            }
            "node.note" => {
                self.show_panel = true;
                self.focus_note = true;
            }
            "node.link" => {
                self.show_panel = true;
                self.focus_link = true;
            }
            "node.floating" => {
                self.commit_edit();
                if let Some(v) = self.exec("node.addFloating", json!({})) {
                    let id = v["id"].as_u64().unwrap_or(0) as usize;
                    self.view = View::Map;
                    self.start_edit(id, true, None);
                }
            }
            "node.attach" => {
                self.exec("node.attach", json!({}));
            }
            "node.detach" => {
                self.exec("node.float", json!({"x": 280.0, "y": -240.0}));
            }
            "arrow.start" => {
                self.commit_edit();
                self.view = View::Map;
                self.link_from = if self.link_from.is_some() { None } else { Some(self.s.sel) };
            }
            "node.boundary" | "node.summary" => {
                self.commit_edit();
                self.exec(id, json!({}));
            }
            "node.linkPick" => {
                self.view = View::Map;
                self.link_pick = if self.link_pick.is_some() { None } else { Some(self.s.sel) };
            }
            "node.imagePick" => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"]).pick_file() {
                    self.exec_sel("node.image", json!({"file": p.to_string_lossy()}));
                }
            }
            "node.commentEdit" => {
                self.show_panel = true;
                self.focus_comment = true;
            }
            "node.callout" => self.exec_sel("node.callout", json!({})),
            "node.italic" => {
                let v = !self.s.map.nodes[self.s.sel].italic;
                self.exec_sel("node.font", json!({"italic": v}));
            }
            "font.bigger" | "font.smaller" => {
                // wie „Schrift vergrößern/verkleinern“ in Office, aber je Punkt: Verhältnisse bleiben
                let delta = if id == "font.bigger" { 1 } else { -1 };
                self.exec_sel("node.fontStep", json!({"delta": delta}));
            }
            "font.biggerPt" | "font.smallerPt" => {
                // um einen Punkt wie Strg+] / Strg+[
                let delta = if id == "font.biggerPt" { 1 } else { -1 };
                self.exec_sel("node.fontStep", json!({"delta": delta, "points": true}));
            }
            "align.left" | "align.center" | "align.right" => {
                // wie in Word: noch einmal drücken stellt die übliche Ausrichtung wieder her
                let want = &id["align.".len()..];
                let v = if self.s.map.nodes[self.s.sel].align.as_deref() == Some(want) { serde_json::Value::Null } else { json!(want) };
                self.exec_sel("node.font", json!({"align": v}));
            }
            "format.clearChar" => self.exec_sel("format.clear", json!({})),
            "format.copy" => {
                self.format_clip = Some(self.s.sel);
                self.status = "Format kopiert – Format einfügen (⇧⌘V) überträgt es auf die Auswahl".into();
            }
            "format.paste" => match self.format_clip {
                Some(from) => {
                    self.commit_edit();
                    for id in self.targets() {
                        self.apply_format(from, id);
                    }
                }
                None => self.status = "Zuerst ein Format kopieren (⇧⌘C)".into(),
            },
            "font.allBigger" | "font.allSmaller" => {
                let delta = if id == "font.allBigger" { 1 } else { -1 };
                self.commit_edit();
                self.exec("node.fontStep", json!({"all": true, "delta": delta}));
            }
            "format.painter" => {
                self.painter_from = if self.painter_from.is_some() { None } else { Some(self.s.sel) };
                self.painter_sticky = false;
                self.view = View::Map;
            }
            "format.painterMulti" => {
                self.painter_from = Some(self.s.sel);
                self.painter_sticky = true;
                self.view = View::Map;
            }
            "view.minimap" => self.minimap = !self.minimap,
            "view.zen" => {
                self.zen = !self.zen;
                if let Some(c) = &self.ctx {
                    c.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
                }
            }
            "view.selection" => {
                if let (Some(l), Some(area)) = (&self.last_layout, self.canvas_rect) {
                    let mut b: Option<layout::Rect> = None;
                    for t in self.targets() {
                        if let Some(r) = l.subtree_bounds(&self.s.map, t) {
                            b = Some(b.map_or(r, |x| layout::union(x, r)));
                        }
                    }
                    if let Some(b) = b {
                        self.zoom = ((area.width() - 120.0) / b.w.max(1.0)).min((area.height() - 120.0) / b.h.max(1.0)).clamp(0.3, 2.0);
                        self.pan = -vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * self.zoom;
                    }
                }
            }
            "style.grid" => {
                let v = !self.s.map.style.grid;
                self.exec("style.set", json!({"grid": v}));
            }
            "node.taskEdit" => {
                self.show_panel = true;
                self.focus_task = true;
            }
            "node.tagsEdit" => {
                self.show_panel = true;
                self.focus_tags = true;
            }
            "view.outlineNarrow" | "view.outlineWide" => {
                self.outline_narrow = id == "view.outlineNarrow";
                self.run("view.outline");
            }
            "view.present" | "view.presentFrom" | "view.presentTraverse" => {
                self.commit_edit();
                self.present_traverse = id == "view.presentTraverse";
                self.present_t0 = self.ctx.as_ref().map_or(0.0, |c| c.input(|i| i.time));
                let start = if id == "view.presentTraverse" {
                    0
                } else if id == "view.presentFrom" {
                    let list = mindfrei_core::slides::shown(&self.s.map);
                    mindfrei_core::slides::slide_of(&self.s.map, &list, self.s.sel).unwrap_or(0)
                } else {
                    0
                };
                self.present = Some(start);
                self.present_fit = true;
                if let Some(c) = &self.ctx {
                    c.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                }
            }
            "view.focus" => {
                self.view_root = if self.view_root.is_some() || self.s.sel == self.s.map.root { None } else { Some(self.s.sel) };
                self.view = View::Map;
                self.fit_next = true;
            }
            "find.replace" => {
                if self.replace.is_none() {
                    self.replace = Some((self.search.clone(), String::new()));
                } else {
                    self.replace = None;
                }
            }
            "file.import" => self.request(Pending::Import),
            "edit.undo" => self.undo(),
            "edit.redo" => self.redo(),
            "layout.mindmap" | "layout.logic" | "layout.org" => {
                let k = match id {
                    "layout.mindmap" => LayoutKind::Mindmap,
                    "layout.logic" => LayoutKind::Logic,
                    _ => LayoutKind::OrgChart,
                };
                self.set_layout(k);
            }
            "layout.freeMove" => {
                self.free_move = !self.free_move;
                self.status = if self.free_move { "Freie Lage: Punkte per Ziehen frei verschieben".into() } else { "Ziehen hängt Punkte um".into() };
            }
            "view.darkMode" => {
                self.ui_mode = if self.ui_dark() { UiMode::Light } else { UiMode::Dark };
                self.style_dirty = true;
            }
            "view.uiLight" => self.ui_mode = UiMode::Light,
            "view.uiDark" => self.ui_mode = UiMode::Dark,
            "view.uiSystem" => self.ui_mode = UiMode::System,
            "view.paperToggle" => self.canvas_mode = if self.canvas_dark() { CanvasMode::Light } else { CanvasMode::Dark },
            "view.paperLight" => self.canvas_mode = CanvasMode::Light,
            "view.paperDark" => self.canvas_mode = CanvasMode::Dark,
            "view.paperUi" => self.canvas_mode = CanvasMode::FollowUi,
            "view.fit" => self.fit_next = true,
            "view.zoomIn" => self.zoom = (self.zoom * 1.2).min(4.0),
            "view.zoomOut" => self.zoom = (self.zoom / 1.2).max(0.15),
            "view.zoom100" => {
                self.zoom = 1.0;
                self.center_on = Some(self.s.sel);
            }
            "view.collapseAll" => self.set_fold_all(true),
            "view.expandAll" => self.set_fold_all(false),
            "view.panel" => self.show_panel = !self.show_panel,
            "view.ribbon" => self.ribbon_collapsed = !self.ribbon_collapsed,
            "find" => self.focus_search = true,
            "find.next" => self.next_hit(),
            "file.new" => self.request(Pending::Template(0)),
            "file.open" => self.request(Pending::Open),
            "file.save" => {
                self.save(false);
            }
            "file.saveAs" => {
                self.save(true);
            }
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.md" => self.export("md"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.opml" => self.export("opml"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.svg" => self.export("svg"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.png" => self.export("png"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.pdf" => self.export("pdf"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.export.html" => self.export("html"),
            #[cfg(not(target_arch = "wasm32"))]
            "file.print" => self.print(),
            #[cfg(not(target_arch = "wasm32"))]
            other if other.starts_with("file.export.") => {
                let k = other.trim_start_matches("file.export.").to_string();
                self.export(&k);
            }
            "layout.right" => self.set_layout(LayoutKind::Logic),
            "layout.left" => self.set_layout(LayoutKind::Left),
            "layout.tree" => self.set_layout(LayoutKind::Tree),
            "layout.timeline" => self.set_layout(LayoutKind::Timeline),
            "layout.fishbone" => self.set_layout(LayoutKind::Fishbone),
            "view.outline" => self.view = View::Outline,
            "view.map" => self.view = View::Map,
            "view.gantt" => self.view = View::Gantt,
            "view.brainstorm" => {
                self.commit_edit();
                self.view = View::Brainstorm;
                self.board.focus_idea = true;
            }
            "view.kanban" => {
                self.commit_edit();
                self.view = View::Kanban;
            }
            "node.formulaEdit" => {
                self.commit_edit();
                self.open_formula();
            }
            "node.tableEdit" => {
                self.commit_edit();
                self.open_table();
            }
            "file.embedImages" => {
                if let Some(v) = self.exec("file.embedImages", json!({})) {
                    self.status = format!("{} Bilder eingebettet", v.get("embedded").and_then(|x| x.as_u64()).unwrap_or(0));
                }
            }
            "page.add" | "page.next" | "page.prev" | "page.delete" => {
                let p = match id {
                    "page.next" => ("page.switch", json!({"delta": 1})),
                    "page.prev" => ("page.switch", json!({"delta": -1})),
                    other => (other, json!({})),
                };
                self.run_page(p.0, p.1);
            }
            "style.numbering" => {
                let v = !self.s.map.style.numbering;
                self.exec("style.set", json!({"numbering": v}));
            }
            "file.autosave" => self.autosave = !self.autosave,
            "file.backstage" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Home);
            }
            "file.options" => {
                self.commit_edit();
                self.backstage = Some(backstage::Page::Options);
            }
            "help.keys" => self.show_help = true,
            "node.before" | "node.parent" => {
                self.commit_edit();
                let cmd = if id == "node.before" { "node.addBefore" } else { "node.addParent" };
                if let Some(v) = self.exec(cmd, json!({})) {
                    let nid = v["id"].as_u64().unwrap_or(0) as usize;
                    self.start_edit(nid, true, None);
                }
            }
            "edit.selectAll" => {
                // alle sichtbaren Punkte (im Fokus nur den Teilbaum)
                let root = self.view_root.unwrap_or(self.s.map.root);
                let mut stack = vec![root];
                self.multi.clear();
                while let Some(id) = stack.pop() {
                    if id != self.s.sel {
                        self.multi.insert(id);
                    }
                    if !self.s.map.nodes[id].folded || id == root {
                        stack.extend(self.s.map.nodes[id].children.iter().copied());
                    }
                }
                self.status = format!("{} {}", self.multi.len() + 1, crate::i18n::tr("Punkte ausgewählt"));
            }
            "help.about" => self.show_about = true,
            #[cfg(not(target_arch = "wasm32"))]
            "help.update" => {
                if let Some(c) = self.ctx.clone() {
                    self.updates.check(&c, false);
                }
            }
            other if self.run_slides(other) => {}
            other if self.run_tool(other) => {}
            other if self.run_content(other) => {}
            other if self.run_spell(other) => {}
            other if self.run_image(other) => {}
            other => {
                if let Some(i) = other.strip_prefix("theme.").and_then(|n| n.parse::<usize>().ok()) {
                    if let Some(t) = self.themes.get(i) {
                        let n = t.name;
                        self.exec("style.set", json!({"theme": n}));
                    }
                }
                if let Some(d) = other.strip_prefix("design.") {
                    self.exec("style.design", json!({"name": d}));
                }
                if let Some(d) = other.strip_prefix("direction.") {
                    if self.exec("layout.direction", json!({"dir": d})).is_some() {
                        self.fit_next = true;
                    }
                }
                if other == "view.titleBlock" {
                    self.open_title_block(None);
                } else if let Some(v) = other.strip_prefix("paper.tb.") {
                    if self.exec("style.paper", json!({"titleBlock": {"preset": v}})).is_some() {
                        self.open_title_block(None);
                    }
                } else if let Some(v) = other.strip_prefix("paper.") {
                    let p = match v {
                        "headerDefault" => json!({"header": ["{titel}", "{datum}", "Seite {seite} von {seiten}"]}),
                        "headerNone" => json!({"header": ["", "", ""]}),
                        "auto" | "portrait" | "landscape" => json!({"orientation": v}),
                        paper => json!({"paper": paper}),
                    };
                    if self.exec("style.paper", p).is_some() {
                        self.fit_next = true;
                    }
                }
                if let Some(v) = other.strip_prefix("style.spacing.").and_then(|v| v.parse::<f32>().ok()) {
                    self.exec("style.set", json!({"spacing": v}));
                    self.fit_next = true;
                }
            }
        }
    }

    // ---------- Dateien ----------

    fn load(&mut self, path: PathBuf) {
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
            match self.s.execute("file.import", json!({"path": path.to_string_lossy()})) {
                Ok(_) => {
                    self.clear_saved_backups();
                    self.after_document_change();
                    self.status = format!("Importiert: {} – beim Speichern als .mm", path.display());
                }
                Err(e) => self.status = e,
            }
            return;
        }
        match Session::open(&path) {
            Ok(sess) => self.opened(sess, &path),
            // geschützte Datei: nach dem Kennwort fragen
            Err(e) if e == crate::crypt::NEEDS_PASSWORD => self.password_dlg = Some(protect::PasswordDlg::new(protect::PwKind::Open(path))),
            Err(e) => self.status = format!("Konnte die Datei nicht öffnen: {e}"),
        }
    }

    fn opened(&mut self, sess: Session, path: &std::path::Path) {
        self.s = sess;
        self.clear_saved_backups();
        self.after_document_change();
        self.status = format!("Geöffnet: {} ({} Punkte)", path.display(), self.s.map.count());
        self.remember(path);
    }

    fn after_document_change(&mut self) {
        self.fit_next = true;
        self.open_fit = true;
        self.edit = None;
        self.view_root = None;
        self.multi.clear();
        self.link_from = None;
        self.sel_arrow = None;
        self.painter_from = None;
        self.format_clip = None;
        self.link_pick = None;
        self.present = None;
        self.drag_node = None;
        self.drag_pos = None;
        self.drag_bend = None;
        self.drag_part = None;
        self.last_layout = None;
        self.center_on = None;
        // Fenster, die sich auf Punkte der alten Map beziehen, schließen
        self.formula_edit = None;
        self.table_edit = None;
        self.replace = None;
        self.page_rename = None;
        self.tb_edit = None;
        self.comment_draft.clear();
        self.board = Default::default();
        if self.view == View::Gantt {
            self.view = View::Map;
        }
        self.run_search();
    }

    /// Alle gemerkten Punkt-Kennungen prüfen (nach Rückgängig, Befehlen, Laden).
    pub(crate) fn sanitize_ids(&mut self) {
        let m = &self.s.map;
        let ok = |id: NodeId| id < m.nodes.len() && m.nodes[id].alive;
        let fix = |o: &mut Option<NodeId>| {
            if o.is_some_and(|id| !ok(id)) {
                *o = None;
            }
        };
        fix(&mut self.view_root);
        fix(&mut self.link_from);
        fix(&mut self.painter_from);
        fix(&mut self.format_clip);
        fix(&mut self.link_pick);
        fix(&mut self.center_on);
        if self.drag_node.is_some_and(|id| !ok(id)) {
            self.drag_node = None;
            self.drag_pos = None;
        }
        self.multi.retain(|&id| ok(id));
        self.hits.retain(|&id| ok(id));
        if self.edit.as_ref().is_some_and(|e| !ok(e.id)) {
            self.edit = None;
        }
        if self.sel_arrow.is_some_and(|i| i >= m.arrows.len()) {
            self.sel_arrow = None;
        }
        if self.last_layout.as_ref().is_some_and(|l| l.placed.iter().any(|p| !ok(p.id))) {
            self.last_layout = None;
        }
    }

    fn remember(&mut self, path: &std::path::Path) {
        let s = path.to_string_lossy().to_string();
        self.recent.retain(|r| r != &s);
        self.recent.insert(0, s);
        self.recent.truncate(8);
    }

    /// Führt einen Engine-Befehl aus und zeigt Fehler in der Statusleiste.
    fn exec(&mut self, id: &str, params: serde_json::Value) -> Option<serde_json::Value> {
        let undo_before = self.s.undo.len();
        let page_before = (self.s.map.page_index, self.s.map.page_count());
        match self.s.execute(id, params) {
            Ok(v) => {
                // Pfeil-Indizes verschieben sich, wenn Punkte oder Pfeile wegfallen
                if !id.starts_with("arrow.") && !id.starts_with("inspect.") && self.s.undo.len() != undo_before {
                    self.sel_arrow = None;
                }
                // ein Befehl hat die Map geändert: den betroffenen Punkt wieder als ausgewählt zeigen
                if self.s.undo.len() != undo_before {
                    self.deselected = None;
                }
                // Rückgängig über einen Seitenwechsel: Auswahl und Fenster gehören zur alten Seite
                if matches!(id, "edit.undo" | "edit.redo") && page_before != (self.s.map.page_index, self.s.map.page_count()) {
                    self.s.sel = self.s.map.root;
                    let view = self.view;
                    self.after_document_change();
                    self.view = view;
                }
                self.sanitize_ids();
                self.handle_requests();
                self.run_search();
                Some(v)
            }
            Err(e) => {
                self.status = e;
                None
            }
        }
    }

    fn handle_requests(&mut self) {
        for r in std::mem::take(&mut self.s.ui_requests) {
            match r {
                engine::UiRequest::Dialog("open") => self.do_pending(Pending::Open),
                engine::UiRequest::Dialog("password") => self.password_dlg = Some(protect::PasswordDlg::new(protect::PwKind::Set)),
                engine::UiRequest::Dialog(_) => {
                    self.save(true);
                }
                engine::UiRequest::Edit(id) => self.start_edit(id, false, None),
            }
        }
    }

    /// Offene Eingaben (Punkttext, Schriftkopf, Kanban-Karte, Seitenname) gehören zu dem
    /// Dokument, das gleich gespeichert, geschlossen oder ersetzt wird.
    fn commit_document_edits(&mut self) -> bool {
        if self.formula_edit.is_some() || self.table_edit.is_some() {
            let msg = crate::i18n::tr("Bitte zuerst die Bearbeitung übernehmen oder abbrechen.").to_string();
            self.status = msg.clone();
            if self.confirm {
                self.dialog_error = Some(msg);
            }
            return false;
        }
        self.commit_edit();
        self.commit_tb_edit();
        if let Some((id, text, _)) = self.board.edit.take() {
            let text = text.trim();
            if self.s.map.nodes.get(id).is_some_and(|n| n.alive) && !text.is_empty() && self.s.map.nodes[id].text != text {
                self.exec("node.edit", json!({"id": id, "newText": text}));
            }
        }
        if let Some(name) = self.board.new_col.take() {
            if !name.trim().is_empty() {
                self.exec("node.addMain", json!({"text": name.trim()}));
            }
        }
        if let Some((index, title)) = self.page_rename.take() {
            let title = title.trim();
            if !title.is_empty() && self.s.map.page_titles().get(index).is_some_and(|old| old != title) && self.exec("page.rename", json!({"index": index, "title": title})).is_none() {
                return false;
            }
        }
        true
    }

    fn save(&mut self, as_new: bool) -> bool {
        if !self.commit_document_edits() {
            return false;
        }
        let path = if as_new || self.s.path.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut d = rfd::FileDialog::new().add_filter(crate::i18n::tr("Mindmap (Freeplane/FreeMind)"), &["mm"]);
                d = d.set_file_name(format!("{}.mm", sanitize(&self.s.map.nodes[self.s.map.root].text)));
                d.save_file()
            }
            #[cfg(target_arch = "wasm32")]
            {
                None
            }
        } else {
            self.s.path.clone()
        };
        let Some(mut path) = path else { return false };
        if path.extension().is_none() {
            path.set_extension("mm");
        }
        match self.s.save_to(path.clone()) {
            Ok(()) => {
                self.clear_saved_backups();
                self.status = format!("Gespeichert: {}", path.display());
                self.remember(&path);
                // Versionsverlauf: jede gespeicherte Fassung (ohne Kennwortschutz) im Datenordner
                #[cfg(not(target_arch = "wasm32"))]
                if self.s.password.is_none() {
                    if let Some(dir) = extras::data_dir() {
                        let _ = crate::more::VERSIONS_BASE.set(dir.join("Versionen"));
                        let _ = crate::more::backup(&path, 50);
                    }
                }
                true
            }
            Err(e) => {
                self.status = format!("Speichern fehlgeschlagen: {e}");
                if self.confirm {
                    self.dialog_error = Some(self.status.clone());
                }
                false
            }
        }
    }

    /// Inhalt einer Exportdatei erzeugen (ohne Dialog), nur aktuelle Seite.
    #[cfg(not(target_arch = "wasm32"))]
    fn export_bytes(&mut self, kind: &str) -> Result<Vec<u8>, String> {
        self.export_pages(kind, export::Scope::Current)?.into_iter().next().ok_or_else(|| "nichts zu exportieren".to_string())
    }

    /// Inhalt der Exportdateien: PDF und Dokumente eine Datei, Bilder und SVG eine je Seite.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn export_pages(&mut self, kind: &str, scope: export::Scope) -> Result<Vec<Vec<u8>>, String> {
        let kind = if kind == "jpeg" { "jpg" } else { kind };
        if !export::RENDERED.contains(&kind) {
            let pngs = if kind == "pptx" { Some(self.export_pages("png", scope)?) } else { None };
            return Ok(vec![export::document(&self.s.map, kind, scope, pngs.as_deref())?]);
        }
        // jede Seite kurz zur aktuellen machen und mit demselben Zeichenkern wie der Bildschirm setzen
        let all = scope == export::Scope::All && self.s.map.page_count() > 1;
        let n = if all { self.s.map.page_count() } else { 1 };
        let back = self.s.map.page_index.min(self.s.map.pages.len());
        let mut svgs: Vec<(String, Option<crate::page::Sheets>)> = Vec::new();
        let mut err = None;
        for j in 0..n {
            if all {
                if let Err(e) = self.s.map.switch_page(j) {
                    err = Some(e);
                    break;
                }
            }
            let r = if kind == "pdf" { self.svg_paged().map(|(s, sh)| (s, Some(sh))) } else { self.svg_string(false).map(|s| (s, None)) };
            match r {
                Some(v) => svgs.push(v),
                None => {
                    err = Some("keine Ansicht".to_string());
                    break;
                }
            }
        }
        if all {
            let _ = self.s.map.switch_page(back);
        }
        if let Some(e) = err {
            return Err(e);
        }
        match kind {
            "pdf" => {
                let parts: Vec<(String, crate::page::Sheets)> = svgs.into_iter().filter_map(|(s, sh)| sh.map(|sh| (s, sh))).collect();
                Ok(vec![render_pdf_multi(&parts)?])
            }
            "svg" => Ok(svgs.into_iter().map(|(s, _)| s.into_bytes()).collect()),
            _ => svgs
                .iter()
                .map(|(s, _)| {
                    let png = render_png(s)?;
                    match kind {
                        "png" => Ok(png),
                        "eps" | "ps" => postscript(&png, kind == "eps"),
                        _ => convert_image(&png, kind),
                    }
                })
                .collect(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn export(&mut self, kind: &str) {
        self.commit_edit();
        let base = sanitize(&self.s.map.nodes[self.s.map.root].text);
        let scope = if self.export_all_pages { export::Scope::All } else { export::Scope::Current };
        let parts = match self.export_pages(kind, scope) {
            Ok(b) => b,
            Err(e) => {
                self.status = format!("Export fehlgeschlagen: {e}");
                return;
            }
        };
        if let Some(p) = rfd::FileDialog::new().add_filter(kind.to_uppercase(), &[kind]).set_file_name(format!("{base}.{kind}")).save_file() {
            let total = parts.len();
            for (i, content) in parts.iter().enumerate() {
                let target = export::numbered_path(&p, i, total);
                if let Err(e) = std::fs::write(&target, content) {
                    self.status = format!("Export fehlgeschlagen: {e}");
                    return;
                }
            }
            self.status = if total > 1 { format!("Exportiert: {} Dateien ({})", total, p.display()) } else { format!("Exportiert: {}", p.display()) };
        }
    }

    /// Drucken: PDF mit der Seiteneinrichtung erzeugen und im Standardprogramm öffnen.
    #[cfg(not(target_arch = "wasm32"))]
    fn print(&mut self) {
        self.commit_edit();
        match self.export_bytes("pdf") {
            Ok(pdf) => {
                let path = std::env::temp_dir().join(format!("{}-Druck.pdf", sanitize(&self.s.map.nodes[self.s.map.root].text)));
                if let Err(e) = std::fs::write(&path, pdf) {
                    self.status = format!("Drucken fehlgeschlagen: {e}");
                    return;
                }
                open_with_system(&path);
                self.status = "Druckvorschau geöffnet – dort drucken".into();
            }
            Err(e) => self.status = format!("Drucken fehlgeschlagen: {e}"),
        }
    }

    /// Werte der Platzhalter (Kopfzeile, Schriftkopf) für Blatt `n` von allen `sheets`.
    fn page_vars(&self, page: &crate::page::PageSetup, sheets: &crate::page::Sheets, n: u32) -> crate::page::PageVars {
        let title = self.s.map.nodes[self.s.map.root].text.lines().next().unwrap_or_default().to_string();
        let file = self.s.path.as_ref().and_then(|p| p.file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let format = if page.canvas {
            crate::i18n::tr_dyn(&page.short_label_for(sheets.page))
        } else {
            format!("{:.0} × {:.0} mm", sheets.page.0 / crate::page::MM_TO_PT, sheets.page.1 / crate::page::MM_TO_PT)
        };
        crate::page::PageVars { title, file, date: crate::engine::today_string(), page: n, pages: sheets.count(), scale: format!("{:.0} %", sheets.scale * 100.0), format }
    }

    /// Blätter des gewählten Papierformats um die Map, in Weltkoordinaten – so, wie Drucken und
    /// PDF die Map setzen. `None`, wenn die Arbeitsfläche unbegrenzt ist.
    fn sheet_for(&self, painter: &egui::Painter, lines: &Lines, layout: &Layout) -> Option<Sheet> {
        let setup = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode)?;
        if !setup.canvas || self.view_root.is_some() {
            return None;
        }
        let theme = self.view_theme();
        let empty = Vec::new();
        let lines_fn = |id: NodeId| lines.get(&id).map(|l| (**l).clone()).unwrap_or_else(|| empty.clone());
        let tw = |s: &str, size: f32, bold: bool| painter.layout_no_wrap(s.to_string(), FontId::new(size, family(bold)), Color32::WHITE).size().x;
        let none = std::collections::HashSet::new();
        let probe = draw::Scene {
            map: &self.s.map,
            layout,
            theme: &theme,
            lines: &lines_fn,
            text_w: &tw,
            z: 1.0,
            origin: Pos2::ZERO,
            selected: None,
            multi: &none,
            images: &self.images,
            clip: None,
            hits: &none,
            sel_arrow: None,
            hover: None,
            ui: false,
        };
        let e = probe.extent();
        let b = layout.bounds;
        let content = if e.is_positive() { e } else { Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h)) };
        let sheets = setup.sheets((content.min.x, content.min.y, content.width(), content.height()));
        let (ww, wh) = sheets.world_size();
        let block = Rect::from_min_size(pos2(sheets.origin.0, sheets.origin.1), vec2(ww, wh));
        let inner = block.shrink(setup.margin_mm * crate::page::MM_TO_PT / sheets.scale);
        Some(Sheet { setup, sheets, block, inner })
    }

    /// Ganze Map als SVG – mit demselben Zeichenkern wie der Bildschirm.
    fn svg_string(&mut self, paged: bool) -> Option<String> {
        self.svg_build(paged).map(|r| r.0)
    }

    /// Map auf ihren Blättern als SVG, mit der Seitenaufteilung für das PDF.
    fn svg_paged(&mut self) -> Option<(String, crate::page::Sheets)> {
        self.svg_build(true).and_then(|(s, sh)| sh.map(|sh| (s, sh)))
    }

    fn svg_build(&mut self, paged: bool) -> Option<(String, Option<crate::page::Sheets>)> {
        let ctx = self.ctx.clone()?;
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let saved = self.view_root.take();
        let lines = self.compute_lines(&painter);
        let layout = self.make_layout(&painter, &lines, self.s.map.root);
        self.view_root = saved;
        let theme = self.view_theme();
        let empty = Vec::new();
        let lines_fn = |id: NodeId| lines.get(&id).map(|l| (**l).clone()).unwrap_or_else(|| empty.clone());
        let tw = |s: &str, size: f32, bold: bool| painter.layout_no_wrap(s.to_string(), FontId::new(size, family(bold)), Color32::WHITE).size().x;
        let hits = std::collections::HashSet::new();
        let empty_set = std::collections::HashSet::new();
        let map = &self.s.map;
        let build = |origin: Pos2, z: f32| {
            let scene = draw::Scene {
                map,
                layout: &layout,
                theme: &theme,
                lines: &lines_fn,
                text_w: &tw,
                z,
                origin,
                selected: None,
                multi: &empty_set,
                images: &self.images,
                clip: None,
                hits: &hits,
                sel_arrow: None,
                hover: None,
                ui: false,
            };
            let mut pen = draw::SvgPen { out: String::new(), images: &self.images };
            scene.draw(&mut pen);
            pen.out
        };
        // Rahmen aus allem, was gezeichnet wird – Beziehungsbögen und Sprechblasen ragen über die Punkte hinaus
        let mut framed = layout.clone();
        {
            let probe = draw::Scene {
                map,
                layout: &layout,
                theme: &theme,
                lines: &lines_fn,
                text_w: &tw,
                z: 1.0,
                origin: Pos2::ZERO,
                selected: None,
                multi: &empty_set,
                images: &self.images,
                clip: None,
                hits: &hits,
                sel_arrow: None,
                hover: None,
                ui: false,
            };
            let e = probe.extent();
            if e.is_positive() {
                framed.bounds = crate::layout::Rect { x: e.min.x, y: e.min.y, w: e.width(), h: e.height() };
            }
        }
        let no_bg = crate::theme::is_no_color(self.s.map.style.background.as_deref());
        if paged {
            let page = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
            let b = framed.bounds;
            let sheets = page.sheets((b.x, b.y, b.w, b.h));
            let vars = |n: u32| self.page_vars(&page, &sheets, n);
            Some((draw::svg_page(&build, &theme, &page, &sheets, no_bg, &vars), Some(sheets)))
        } else {
            Some((draw::svg_document(&build, &framed, &theme, no_bg), None))
        }
    }

    // ---------- Bearbeiten ----------

    fn undo(&mut self) {
        self.commit_edit();
        self.sel_arrow = None;
        if self.exec("edit.undo", json!({})).is_some() {
            self.status = "Rückgängig".into();
        }
    }

    fn redo(&mut self) {
        self.commit_edit();
        self.sel_arrow = None;
        if self.exec("edit.redo", json!({})).is_some() {
            self.status = "Wiederholt".into();
        }
    }


    /// Nach einem Klick ins Leere ist nichts ausgewählt (bis wieder ein Punkt gewählt wird).
    fn nothing_selected(&self) -> bool {
        self.deselected == Some(self.s.sel) && self.multi.is_empty() && self.sel_arrow.is_none() && self.edit.is_none()
    }

    fn start_edit(&mut self, id: NodeId, created: bool, initial: Option<String>) {
        self.deselected = None;
        self.commit_edit();
        let text = initial.unwrap_or_else(|| self.s.map.nodes[id].text.clone());
        self.s.sel = id;
        self.edit = Some(Edit { id, text, focus: true, created });
        self.center_on = Some(id);
    }

    /// Schriftkopf einschalten und sein Kontext-Register zeigen; `field` gleich bearbeiten.
    fn open_title_block(&mut self, field: Option<usize>) {
        let ps = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        if !ps.title_block.visible() {
            self.exec("style.paper", json!({"titleBlock": {"on": true}}));
        }
        self.tb_tools = true;
        self.ribbon_tab = ribbon::TB_TAB;
        self.ribbon_collapsed = false;
        if let Some(f) = field {
            self.start_tb_edit(f);
        }
    }

    /// Kontext-Register schließen, offene Bearbeitung übernehmen.
    fn close_title_block(&mut self) {
        self.commit_tb_edit();
        self.tb_tools = false;
        self.tb_sel = None;
        if self.ribbon_tab == ribbon::TB_TAB {
            self.ribbon_tab = 2;
        }
    }

    fn start_tb_edit(&mut self, field: usize) {
        self.commit_tb_edit();
        let ps = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        if let Some((l, v)) = ps.title_block.fields.get(field) {
            self.commit_edit();
            self.tb_sel = Some(field);
            self.tb_edit = Some(TbEdit { field, label: crate::i18n::tr_dyn(l).to_string(), value: v.clone(), focus: true });
        }
    }

    /// Bearbeitetes Feld übernehmen (ein Rückgängig-Schritt).
    fn commit_tb_edit(&mut self) {
        let Some(e) = self.tb_edit.take() else { return };
        let ps = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        let Some((ol, ov)) = ps.title_block.fields.get(e.field) else { return };
        // unveränderte Bezeichnung behält ihren deutschen Schlüssel (wird übersetzt gezeichnet)
        let label = if crate::i18n::tr_dyn(ol) == e.label.as_str() { ol.clone() } else { e.label.trim().to_string() };
        if label != *ol || e.value != *ov {
            self.exec("style.paper", json!({"titleBlock": {"set": {"index": e.field, "label": label, "value": e.value}}}));
        }
    }

    fn commit_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            let new = e.text.trim_end().to_string();
            if new != self.s.map.nodes[e.id].text {
                if !e.created {
                    self.s.checkpoint("Text ändern");
                }
                self.s.map.nodes[e.id].text = new;
                self.s.dirty = true;
                self.run_search();
            }
        }
    }

    fn cancel_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            let n = &self.s.map.nodes[e.id];
            if e.created && n.text.is_empty() {
                // eben angelegt und nichts eingegeben: den Schritt „Anlegen“ ganz zurücknehmen
                let was_new = self.s.undo.last().is_some_and(|(_, m)| m.nodes.len() <= e.id || !m.nodes[e.id].alive);
                // zurück zum Punkt, von dem aus angelegt wurde: eingerahmter Unterpunkt, sonst Elternpunkt
                let back_to = n.children.first().copied().or(n.parent).unwrap_or(self.s.map.root);
                if was_new {
                    if let Some((_, m)) = self.s.undo.pop() {
                        self.s.map = m;
                        self.s.sel = back_to;
                    }
                } else if n.children.is_empty() {
                    if let Some(next) = self.s.map.remove(e.id) {
                        self.s.sel = next;
                    }
                }
                self.s.fix_selection();
                self.sanitize_ids();
            }
        }
    }

    fn add_child(&mut self) {
        self.commit_edit();
        if let Some(v) = self.exec("node.addChild", json!({})) {
            let id = v["id"].as_u64().unwrap_or(0) as usize;
            self.start_edit(id, true, None);
        }
    }

    fn add_sibling(&mut self) {
        self.commit_edit();
        if let Some(v) = self.exec("node.addSibling", json!({})) {
            let id = v["id"].as_u64().unwrap_or(0) as usize;
            self.start_edit(id, true, None);
        }
    }

    fn clipboard(&mut self, id: &str, ctx: &egui::Context) {
        self.commit_edit();
        if let Some(v) = self.exec(id, json!({})) {
            if let Some(t) = v.get("text").and_then(|t| t.as_str()) {
                self.last_copy = t.to_string();
                ctx.copy_text(t.to_string());
                self.status = if id == "edit.cut" { "Ausgeschnitten".into() } else { "Kopiert".into() };
            }
        }
    }

    /// Einfügen: eigene Zwischenablage, wenn der Text von uns stammt (behält Notizen und Farben),
    /// sonst Text als Gliederung.
    fn paste_text(&mut self, text: Option<String>) {
        self.commit_edit();
        let params = match text {
            Some(t) if t != self.last_copy || self.s.clipboard.is_none() => json!({"text": t}),
            _ => json!({}),
        };
        if let Some(v) = self.exec("edit.paste", params) {
            self.status = format!("{} eingefügt", v["inserted"]);
        }
    }

    fn delete_selected(&mut self) {
        self.commit_edit();
        if self.multi.is_empty() {
            self.exec("node.delete", json!({}));
        } else {
            self.exec_sel("node.delete", json!({}));
        }
    }

    fn toggle_fold(&mut self, id: NodeId) {
        if self.s.map.nodes[id].children.is_empty() || id == self.s.map.root {
            return;
        }
        self.s.sel = id;
        self.exec("node.toggleFold", json!({"id": id}));
    }

    fn set_fold_all(&mut self, folded: bool) {
        self.commit_edit();
        self.exec(if folded { "view.collapseAll" } else { "view.expandAll" }, json!({}));
        self.fit_next = true;
    }

    fn reveal(&mut self, id: NodeId) {
        let mut p = self.s.map.nodes[id].parent;
        while let Some(x) = p {
            self.s.map.nodes[x].folded = false;
            p = self.s.map.nodes[x].parent;
        }
    }

    fn run_search(&mut self) {
        self.hits = self.s.map.find(&self.search);
        self.hit_pos = 0;
    }

    fn next_hit(&mut self) {
        if self.hits.is_empty() {
            return;
        }
        let id = self.hits[self.hit_pos % self.hits.len()];
        self.hit_pos = (self.hit_pos + 1) % self.hits.len();
        self.reveal(id);
        self.s.sel = id;
        self.center_on = Some(id);
    }

    /// Pfeiltasten: in der Map räumlich zum nächsten Punkt in dieser Richtung, in der Gliederung zeilenweise.
    fn navigate(&mut self, key: Key) {
        if self.nothing_selected() {
            // erster Pfeil nach einem Klick ins Leere zeigt wieder das zentrale Thema
            self.deselected = None;
            return;
        }
        if self.view != View::Map {
            let order = self.visible_order();
            let Some(pos) = order.iter().position(|&i| i == self.s.sel) else { return };
            let t = match key {
                Key::ArrowUp => pos.checked_sub(1).map(|p| order[p]),
                Key::ArrowDown => order.get(pos + 1).copied(),
                Key::ArrowLeft => self.s.map.nodes[self.s.sel].parent,
                Key::ArrowRight => self.s.map.nodes[self.s.sel].children.first().copied().filter(|_| !self.s.map.nodes[self.s.sel].folded),
                _ => None,
            };
            if let Some(t) = t {
                self.s.sel = t;
            }
            return;
        }
        let Some(layout) = &self.last_layout else { return };
        let Some(cur) = layout.get(self.s.sel) else { return };
        let (cx, cy) = cur.rect.center();
        let (dx, dy) = match key {
            Key::ArrowRight => (1.0, 0.0),
            Key::ArrowLeft => (-1.0, 0.0),
            Key::ArrowDown => (0.0, 1.0),
            _ => (0.0, -1.0),
        };
        let mut best: Option<(f32, NodeId)> = None;
        for p in &layout.placed {
            if p.id == self.s.sel {
                continue;
            }
            let (px, py) = p.rect.center();
            let (vx, vy) = (px - cx, py - cy);
            let along = vx * dx + vy * dy;
            if along <= 4.0 {
                continue;
            }
            let across = (vx * dy - vy * dx).abs();
            let score = along + across * 2.5;
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, p.id));
            }
        }
        if let Some((_, t)) = best {
            self.s.sel = t;
            self.center_on = Some(t);
        }
    }

    /// Sichtbare Punkte in Lesereihenfolge (für Gliederung und Tastatur).
    fn visible_order(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![self.view_root.unwrap_or(self.s.map.root)];
        while let Some(n) = stack.pop() {
            out.push(n);
            if !self.s.map.nodes[n].folded {
                for &c in self.s.map.nodes[n].children.iter().rev() {
                    stack.push(c);
                }
            }
        }
        out
    }

    fn request(&mut self, p: Pending) {
        // eine offene Rückfrage nicht durch eine zweite ersetzen
        if self.confirm || self.recovery.is_some() {
            return;
        }
        if !self.commit_document_edits() {
            return;
        }
        if self.s.dirty {
            self.pending = p;
            self.dialog_error = None;
            self.palette = None;
            self.keytips.clear();
            self.confirm = true;
        } else {
            self.do_pending(p);
        }
    }

    fn do_pending(&mut self, p: Pending) {
        match p {
            Pending::Open => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter(crate::i18n::tr("Alle Mindmaps"), crate::import::IMPORT_EXT)
                    .add_filter("Mindfrei / Freeplane (.mm)", &["mm"])
                    .add_filter("EdrawMind (.emmx)", &["emmx"])
                    .add_filter("XMind (.xmind)", &["xmind"])
                    .add_filter("MindManager (.mmap)", &["mmap"])
                    .pick_file()
                {
                    self.load(p);
                }
            }
            Pending::OpenPath(p) => self.load(PathBuf::from(p)),
            Pending::Import => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter(crate::i18n::tr("Mindmaps und Gliederungen"), crate::import::IMPORT_EXT)
                    .pick_file()
                {
                    match self.s.execute("file.import", json!({"path": p.to_string_lossy()})) {
                        Ok(_) => {
                            self.clear_saved_backups();
                            self.after_document_change();
                            self.status = format!("Importiert: {} ({} Punkte)", p.display(), self.s.map.count());
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
            Pending::Template(i) => {
                if let Err(e) = self.s.execute("file.new", json!({"template": i})) {
                    self.status = e;
                    return;
                }
                self.clear_saved_backups();
                // Texte der Vorlage in der Sprache der Oberfläche
                for n in self.s.map.nodes.iter_mut() {
                    let t = crate::i18n::tr(&n.text);
                    if t != n.text {
                        n.text = t.to_string();
                    }
                }
                if let Some(f) = self.default_font.clone() {
                    self.s.map.style.font = Some(f);
                    self.s.dirty = false;
                }
                self.after_document_change();
                self.status = "Neue Mindmap".into();
            }
            Pending::Close => {
                self.clear_saved_backups();
                self.allow_close = true;
            }
            Pending::None => {}
        }
    }

    // ---------- Tastatur ----------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        let consume = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        let text_focus = ctx.memory(|m| m.focused().is_some());
        // Rückfragen, Hilfe und „Ersetzen“ offen: die Map dahinter nicht verändern
        let modal = self.password_dlg.is_some() || self.confirm || self.show_help || self.show_about || self.replace.is_some() || self.recovery.is_some() || self.formula_edit.is_some() || self.table_edit.is_some() || self.tb_edit.is_some() || self.tools.open() || self.content.dialog_open() || self.spell.dialog_open() || self.img_crop.is_some() || self.crash_report.is_some();

        // Speichern geht immer
        if consume(shift_cmd, Key::S) {
            self.save(true);
        }
        if consume(cmd, Key::S) {
            self.save(false);
        }
        if let Some(t) = self.pending_copy.take() {
            ctx.copy_text(t);
        }
        if modal {
            return;
        }
        // in einem Textfeld gehört Rückgängig dem Feld, nicht der Map
        if self.edit.is_none() && !text_focus {
            if consume(shift_cmd, Key::Z) {
                self.redo();
            }
            if consume(cmd, Key::Z) {
                self.undo();
            }
            if consume(cmd, Key::Y) {
                self.redo();
            }
        }
        if self.edit.is_none() && !text_focus && !self.key_rec.recording {
            // eigene Tastenkürzel gehen den eingebauten vor
            for (combo, id) in self.custom_keys.clone() {
                if let Some((m, k)) = tools::parse_combo(&combo) {
                    if ctx.input_mut(|i| i.modifiers.matches_exact(m) && i.consume_key(m, k)) {
                        self.run(&id);
                    }
                }
            }
        }
        if self.edit.is_none() && !text_focus {
            // Auswählen und Ordnen wie in anderen Mindmap-Programmen (genauere Tasten zuerst)
            let cmd_alt = Modifiers::COMMAND | Modifiers::ALT;
            let keys: [(Modifiers, Key, &str); 8] = [
                (cmd_alt, Key::A, "select.nextLevel"),
                (shift_cmd, Key::A, "select.sameLevel"),
                (Modifiers::ALT, Key::A, "select.sameType"),
                (shift_cmd, Key::Home, "node.moveTop"),
                (shift_cmd, Key::End, "node.moveBottom"),
                (cmd_alt, Key::V, "edit.pasteSpecial"),
                (cmd, Key::M, "edit.addMultiple"),
                (cmd, Key::Insert, "node.copyInto"),
            ];
            for (m, k, id) in keys {
                if ctx.input_mut(|i| i.modifiers.matches_exact(m) && i.consume_key(m, k)) {
                    self.run(id);
                }
            }
        }
        if consume(cmd, Key::O) {
            self.request(Pending::Open);
        }
        if consume(cmd, Key::P) {
            self.run("file.print");
        }
        if consume(Modifiers::NONE, Key::F12) {
            self.save(true);
        }
        // Menüband ein-/ausblenden wie in Word: Strg+F1, auf dem Mac ⌥⌘R
        if consume(cmd, Key::F1) || (cfg!(target_os = "macos") && consume(cmd | Modifiers::ALT, Key::R)) {
            self.run("view.ribbon");
        }
        if consume(cmd, Key::N) {
            // wie „Datei › Neu“: leere Vorlage mit der eingestellten Standardschrift
            self.request(Pending::Template(0));
        }
        if consume(cmd | Modifiers::SHIFT, Key::F) {
            self.run("view.focus");
        }
        if consume(cmd, Key::F) {
            self.focus_search = true;
        }
        if consume(cmd, Key::H) {
            self.run("find.replace");
        }
        if consume(Modifiers::SHIFT, Key::F5) {
            self.run("view.presentFrom");
        }
        if consume(Modifiers::NONE, Key::F7) {
            self.run("spell.dialog");
        }
        if consume(Modifiers::NONE, Key::F5) {
            self.run("view.present");
        }
        if consume(cmd, Key::Num0) {
            self.fit_next = true;
        }
        if consume(cmd, Key::Equals) || consume(cmd, Key::Plus) {
            self.zoom = (self.zoom * 1.2).min(4.0);
        }
        if consume(cmd, Key::Minus) {
            self.zoom = (self.zoom / 1.2).max(0.15);
        }

        if self.edit.is_some() || text_focus {
            return;
        }
        // nur Ansichten mit Texteditor dürfen Bearbeiten auslösen
        let can_edit = matches!(self.view, View::Map | View::Outline);
        // Tasten ohne jede Zusatztaste (Umschalt+Tab ist kein Tab)
        let plain = |k: Key| ctx.input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, k));
        // Zwischenablage: egui liefert Kopieren/Ausschneiden/Einfügen als eigene Ereignisse
        let clip = ctx.input_mut(|i| {
            let mut out = None;
            i.events.retain(|e| match e {
                egui::Event::Copy => {
                    out = Some(("edit.copy", None));
                    false
                }
                egui::Event::Cut => {
                    out = Some(("edit.cut", None));
                    false
                }
                egui::Event::Paste(t) => {
                    out = Some(("edit.paste", Some(t.clone())));
                    false
                }
                _ => true,
            });
            out
        });
        match clip {
            Some(("edit.paste", t)) => self.paste_text(t),
            Some((id, _)) => self.clipboard(id, ctx),
            None => {}
        }
        if consume(cmd, Key::PageDown) {
            self.run("page.next");
        }
        if consume(cmd, Key::PageUp) {
            self.run("page.prev");
        }
        if consume(cmd, Key::D) {
            self.exec("edit.duplicate", json!({}));
        }
        if consume(cmd, Key::B) {
            self.run("node.bold");
        }
        if consume(cmd, Key::A) {
            self.run("edit.selectAll");
        }
        if consume(cmd, Key::I) {
            self.run("node.italic");
        }
        if consume(cmd, Key::U) {
            let u = self.s.map.nodes[self.s.sel].underline;
            self.exec_sel("node.font", json!({"underline": !u}));
        }
        // Tastenkürzel wie in Word
        if consume(shift_cmd, Key::C) {
            self.run("format.copy");
        }
        if consume(shift_cmd, Key::V) {
            self.run("format.paste");
        }
        if consume(shift_cmd, Key::Period) {
            self.run("font.bigger");
        }
        if consume(shift_cmd, Key::Comma) {
            self.run("font.smaller");
        }
        if consume(cmd, Key::CloseBracket) {
            self.run("font.biggerPt");
        }
        if consume(cmd, Key::OpenBracket) {
            self.run("font.smallerPt");
        }
        if consume(cmd, Key::L) {
            self.run("align.left");
        }
        if consume(cmd, Key::E) {
            self.run("align.center");
        }
        if consume(cmd, Key::R) {
            self.run("align.right");
        }
        if consume(Modifiers::CTRL, Key::Space) {
            self.run("format.clearChar");
        }
        if consume(cmd, Key::K) {
            self.run("node.link");
        }
        if consume(cmd | Modifiers::ALT, Key::M) || (cfg!(target_os = "macos") && consume(cmd | Modifiers::ALT, Key::A)) {
            self.run("node.commentEdit");
        }
        // Strg+Alt+Pfeil: gewählten Punkt frei verschieben (10 px) – vor Strg+Pfeil prüfen,
        // denn egui übersieht beim Vergleich zusätzliche Alt-Tasten
        for (k, dx, dy) in [(Key::ArrowUp, 0.0, -10.0), (Key::ArrowDown, 0.0, 10.0), (Key::ArrowLeft, -10.0, 0.0), (Key::ArrowRight, 10.0, 0.0)] {
            if ctx.input(|i| i.modifiers.alt) && consume(Modifiers::COMMAND | Modifiers::ALT, k) && self.s.sel != self.s.map.root {
                self.exec("node.move", json!({"dx": dx, "dy": dy}));
            }
        }
        if consume(cmd, Key::ArrowUp) {
            self.exec("node.moveUp", json!({}));
        }
        // Gliedern wie in einer Textgliederung: eine Ebene tiefer / höher
        if consume(cmd, Key::ArrowRight) {
            self.run("node.indent");
        }
        if consume(cmd, Key::ArrowLeft) || consume(Modifiers::SHIFT, Key::Tab) {
            // Umschalt+Tab würde sonst zugleich den Tastaturfokus auf ein Feld setzen
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
            self.run("node.outdent");
        }
        if plain(Key::Home) {
            self.run("node.home");
        }
        if consume(cmd, Key::ArrowDown) {
            self.exec("node.moveDown", json!({}));
        }
        for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
            if plain(k) {
                self.navigate(k);
            }
        }
        if !can_edit {
            // Gantt/Präsentation: keine Bearbeitung per Tastatur
        } else if self.nothing_selected() && !ctx.input(|i| i.key_pressed(Key::Escape)) {
            // nichts ausgewählt: Tab, Enter, Entf und Lostippen treffen keinen unsichtbaren Punkt
        } else if plain(Key::Tab) || plain(Key::Insert) {
            self.add_child();
        } else if plain(Key::Enter) {
            self.add_sibling();
        } else if consume(Modifiers::SHIFT, Key::Enter) {
            self.run("node.before");
        } else if consume(cmd, Key::Enter) {
            self.run("node.parent");
        } else if plain(Key::F2) {
            self.start_edit(self.s.sel, false, None);
        } else if plain(Key::Delete) || plain(Key::Backspace) {
            if let Some(i) = self.sel_arrow.take() {
                self.exec("arrow.remove", json!({"index": i}));
            } else {
                self.delete_selected();
            }
        } else if plain(Key::Space) {
            self.toggle_fold(self.s.sel);
        } else if plain(Key::Escape) {
            if self.tb_tools {
                self.close_title_block();
            } else if self.zen {
                self.run("view.zen");
            } else if self.link_from.take().is_some() || self.painter_from.take().is_some() || self.link_pick.take().is_some() {
            } else if !self.multi.is_empty() {
                self.multi.clear();
            } else if self.sel_arrow.take().is_some() {
            } else if self.view_root.take().is_some() {
                self.fit_next = true;
            } else {
                self.mini_hidden_for = Some(self.s.sel);
                self.search.clear();
                self.run_search();
            }
        } else {
            // Direkt lostippen ersetzt den Text des gewählten Knotens
            let typed = ctx.input_mut(|i| {
                let mut t = None;
                i.events.retain(|e| match e {
                    egui::Event::Text(s) if t.is_none() && !s.trim().is_empty() && (cfg!(target_os = "macos") || !(i.modifiers.alt && !i.modifiers.ctrl)) => {
                        t = Some(s.clone());
                        false
                    }
                    _ => true,
                });
                t
            });
            if let Some(t) = typed {
                // Verlaufsschritt entsteht erst beim Übernehmen, Esc verwirft ohne Spuren
                self.start_edit(self.s.sel, false, Some(t));
            }
        }
    }

    // ---------- Oberfläche ----------

    /// Verlaufsschritt erst bei der ersten echten Änderung, nicht schon beim Hineinklicken.
    fn panel_snap(&mut self, resp: &egui::Response) {
        if resp.changed() {
            if !self.panel_snapshot {
                self.s.checkpoint("Eigenschaften");
                self.panel_snapshot = true;
            }
            self.s.dirty = true;
        }
        if resp.lost_focus() || resp.drag_stopped() || (!resp.has_focus() && !resp.dragged() && resp.changed()) {
            self.panel_snapshot = false;
        }
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let id = self.s.sel;
        let depth = self.s.map.depth(id);
        ui.add_space(6.0);
        ui.heading(crate::i18n::tr("Eigenschaften"));
        ui.add_space(4.0);


        ui.label(crate::i18n::tr("Text"));
        let mut text = self.s.map.nodes[id].text.clone();
        let r = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY));
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].text = text;
            self.run_search();
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Notiz"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Aufzählungsformate wie in Word: Punkt, Zahl, römisch, Buchstaben, Klammern
                ui.menu_button(egui::RichText::new(crate::i18n::tr("Aufzählung ▾")).small(), |ui| {
                    for (style, label) in [
                        ("bullet", "• Punkt"),
                        ("dash", "– Strich"),
                        ("check", "☐ Kästchen"),
                        ("number", "1. 2. 3."),
                        ("paren", "1) 2) 3)"),
                        ("parens", "(1) (2) (3)"),
                        ("roman", "I. II. III."),
                        ("romanLower", "i. ii. iii."),
                        ("letter", "A. B. C."),
                        ("letterLower", "a) b) c)"),
                        ("none", "Ohne Aufzählung"),
                    ] {
                        if ui.button(crate::i18n::tr(label)).clicked() {
                            self.exec_sel("note.list", json!({"style": style}));
                            ui.close();
                        }
                    }
                });
            });
        });
        let mut note = self.s.map.nodes[id].note.clone();
        let r = ui.add(
            egui::TextEdit::multiline(&mut note)
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .hint_text(crate::i18n::tr("Details, Quellen, Gedanken …")),
        );
        if self.focus_note {
            r.request_focus();
            self.focus_note = false;
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].note = note;
        }

        ui.add_space(4.0);
        ui.label(crate::i18n::tr("Link"));
        let mut link = self.s.map.nodes[id].link.clone().unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut link).hint_text(crate::i18n::tr("https://…")).desired_width(f32::INFINITY));
        if self.focus_link {
            r.request_focus();
            self.focus_link = false;
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].link = if link.trim().is_empty() { None } else { Some(link) };
        }
        if let Some(l) = self.s.map.nodes[id].link.clone() {
            ui.hyperlink_to(crate::i18n::tr("Link öffnen ↗"), l);
        }

        ui.add_space(8.0);
        ui.separator();
        ui.label(crate::i18n::tr(if depth >= 2 { "Markierung" } else { "Füllung" }));
        ui.horizontal_wrapped(|ui| {
            for (name, col) in MARKERS {
                let current = self.s.map.nodes[id].background.as_deref() == col;
                if swatch_value(ui, col, current, name).clicked() {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[id].background = col.map(String::from);
                }
            }
        });
        if depth >= 2 {
            let mut bold = self.s.map.nodes[id].bold;
            if ui.checkbox(&mut bold, crate::i18n::tr("Fett")).changed() {
                self.s.checkpoint("Änderung");
                self.s.map.nodes[id].bold = bold;
            }
        }
        if depth >= 1 {
            let branch = self.s.map.branch_of(id).unwrap_or(id);
            ui.label(crate::i18n::tr("Astfarbe"));
            ui.horizontal_wrapped(|ui| {
                let palette = self.theme().branches.clone();
                if swatch(ui, Color32::TRANSPARENT, self.s.map.nodes[branch].color.is_none(), "automatisch").clicked() {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[branch].color = None;
                }
                if swatch_none(ui, theme::is_no_color(self.s.map.nodes[branch].color.as_deref())).clicked() {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[branch].color = Some(theme::NO_COLOR.into());
                }
                for c in palette {
                    let hex = to_hex(c);
                    let current = self.s.map.nodes[branch].color.as_deref().map(|s| s.eq_ignore_ascii_case(&hex)).unwrap_or(false);
                    if swatch(ui, c, current, &hex).clicked() {
                        self.s.checkpoint("Änderung");
                        self.s.map.nodes[branch].color = Some(hex);
                    }
                }
            });
        }
        if depth == 1 && self.s.map.style.layout.two_sided() {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Seite"));
                let side = self.s.map.nodes[id].side;
                if ui.selectable_label(side == Side::Left, crate::i18n::tr("links")).clicked() && side != Side::Left {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[id].side = Side::Left;
                }
                if ui.selectable_label(side == Side::Right, crate::i18n::tr("rechts")).clicked() && side != Side::Right {
                    self.s.checkpoint("Änderung");
                    self.s.map.nodes[id].side = Side::Right;
                }
            });
        }
        self.inspector_extras(ui, id);
        self.inspector_more(ui, id);
        self.inspector_content(ui, id);
        ui.add_space(8.0);
        ui.separator();
        ui.small(crate::i18n::trf("Ebene {} · {} Unterpunkte · {} Punkte gesamt", &[&depth, &self.s.map.nodes[id].children.len(), &self.s.map.count()]));
    }

    /// Aufgabe, Tags, Symbole, Zusammenfassung, Umrandung, Beziehungen.
    fn inspector_extras(&mut self, ui: &mut egui::Ui, id: NodeId) {
        let k = ribbon::Tok::of(self.theme());
        let head = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new(crate::i18n::tr(t)).strong());
        };

        // Beziehung (ausgewählter Pfeil)
        if let Some(i) = self.sel_arrow.filter(|&i| i < self.s.map.arrows.len()) {
            head(ui, "Beziehung");
            let a = self.s.map.arrows[i].clone();
            ui.small(format!(
                "{}  →  {}",
                self.s.map.nodes[a.from].text.lines().next().unwrap_or(""),
                self.s.map.nodes[a.to].text.lines().next().unwrap_or("")
            ));
            let mut label = a.label.clone();
            let r = ui.add(egui::TextEdit::singleline(&mut label).hint_text(crate::i18n::tr("Beschriftung")).desired_width(f32::INFINITY));
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.arrows[i].label = label;
                self.s.dirty = true;
            }
            self.arrow_look_ui(ui, i);
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Umkehren")).clicked() {
                    self.s.checkpoint("Beziehung umkehren");
                    let ar = &mut self.s.map.arrows[i];
                    std::mem::swap(&mut ar.from, &mut ar.to);
                }
                if ui.button(crate::i18n::tr("Löschen")).clicked() {
                    self.exec("arrow.remove", json!({"index": i}));
                    self.sel_arrow = None;
                }
            });
        }

        // Aufgabe
        head(ui, "Aufgabe");
        let open_task = std::mem::take(&mut self.focus_task);
        let n = self.s.map.nodes[id].clone();
        egui::Grid::new("task").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            for (label, attr, hint) in [
                ("Start", crate::model::TASK_START, "JJJJ-MM-TT"),
                ("Ende", crate::model::TASK_END, "JJJJ-MM-TT"),
                ("Verantwortlich", crate::model::TASK_OWNER, "Name"),
            ] {
                ui.label(crate::i18n::trc("Aufgabe", label));
                let mut v = n.attr(attr).unwrap_or("").to_string();
                let r = ui.add(egui::TextEdit::singleline(&mut v).hint_text(crate::i18n::tr(hint)).desired_width(150.0));
                if open_task && attr == crate::model::TASK_START {
                    r.request_focus();
                }
                self.panel_snap(&r);
                let is_date = attr == crate::model::TASK_START || attr == crate::model::TASK_END;
                if r.changed() && !is_date {
                    self.s.map.nodes[id].set_attr(attr, Some(&v));
                    if v.is_empty() {
                        self.s.map.nodes[id].set_attr(attr, None);
                    }
                    self.s.dirty = true;
                }
                // Datum erst beim Verlassen prüfen und übernehmen (TT.MM.JJJJ oder JJJJ-MM-TT)
                if is_date {
                    let key = ui.make_persistent_id(("pj_task_date", attr));
                    if r.changed() {
                        ui.data_mut(|d| d.insert_temp(key, v.clone()));
                    }
                    if r.lost_focus() {
                        if let Some(t) = ui.data_mut(|d| d.remove_temp::<String>(key)) {
                            let k = if attr == crate::model::TASK_START { "start" } else { "end" };
                            if self.exec("node.task", json!({"id": id, k: t})).is_none() {
                                self.status = format!("{}: {t}", crate::i18n::tr("Kein gültiges Datum"));
                            }
                        }
                    }
                }
                ui.end_row();
            }
            ui.label(crate::i18n::tr("Fortschritt"));
            let mut p: f32 = n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse().ok()).unwrap_or(0.0);
            let had = n.attr(crate::model::TASK_PROGRESS).is_some();
            let r = ui.add(egui::Slider::new(&mut p, 0.0..=100.0).step_by(5.0).fixed_decimals(0).suffix(" %"));
            if r.drag_started() || (r.changed() && !r.dragged()) {
                self.s.checkpoint("Fortschritt");
            }
            if r.changed() || (r.clicked() && !had) {
                self.s.map.nodes[id].set_attr(crate::model::TASK_PROGRESS, Some(&format!("{p:.0}")));
                self.s.dirty = true;
            }
            ui.end_row();
        });
        if n.has_task() && ui.small_button(crate::i18n::tr("Aufgabe entfernen")).clicked() {
            self.exec("node.task", json!({"start": null, "end": null, "owner": null, "progress": null}));
        }

        // Tags
        head(ui, "Tags");
        let mut tags = n.attr(crate::model::TAGS).unwrap_or("").to_string();
        let r = ui.add(egui::TextEdit::singleline(&mut tags).hint_text(crate::i18n::tr("mit Komma trennen")).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.focus_tags) {
            r.request_focus();
        }
        self.panel_snap(&r);
        if r.changed() {
            self.s.map.nodes[id].set_attr(crate::model::TAGS, Some(&tags));
            self.s.dirty = true;
        }

        // Symbole
        if !n.icons.is_empty() {
            head(ui, "Symbole");
            ui.horizontal_wrapped(|ui| {
                for ic in n.icons.clone() {
                    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 4.0, k.hover);
                    }
                    draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, &ic, r.center(), 17.0);
                    if resp.on_hover_text(format!("{} – Klick entfernt", ribbon::icon_label(&ic))).clicked() {
                        self.exec("node.icon", json!({"id": id, "icon": ic}));
                    }
                }
            });
        }

        // Zusammenfassung
        if let Some(sm) = n.summary.clone() {
            head(ui, "Zusammenfassung");
            let mut t = sm;
            let r = ui.add(egui::TextEdit::multiline(&mut t).desired_rows(1).desired_width(f32::INFINITY));
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.nodes[id].summary = Some(t);
                self.s.dirty = true;
            }
        }

        // Umrandung
        if n.boundary.is_some() {
            head(ui, "Umrandung");
            ui.horizontal_wrapped(|ui| {
                for c in ["#9ad7d3", "#f6c3c3", "#fbe29a", "#bfe3c8", "#c6d9f5", "#dccbf3"] {
                    let col = parse_hex(c).unwrap_or(Color32::GRAY);
                    if swatch(ui, col, n.boundary.as_deref() == Some(c), c).clicked() {
                        self.exec("node.boundary", json!({"id": id, "color": c}));
                    }
                }
                if ui.small_button(crate::i18n::tr("Entfernen")).clicked() {
                    self.exec("node.boundary", json!({"id": id, "color": null}));
                }
            });
        }

        // Beziehungen dieses Punkts
        let rel: Vec<usize> = (0..self.s.map.arrows.len()).filter(|&i| self.s.map.arrows[i].from == id || self.s.map.arrows[i].to == id).collect();
        if !rel.is_empty() {
            head(ui, "Beziehungen");
            for i in rel {
                let a = &self.s.map.arrows[i];
                let other = if a.from == id { a.to } else { a.from };
                let arrow = if a.from == id { "→" } else { "←" };
                let label = if a.label.is_empty() { String::new() } else { format!(" ({})", a.label) };
                let txt = format!("{arrow} {}{label}", self.s.map.nodes[other].text.lines().next().unwrap_or(""));
                if ui.selectable_label(self.sel_arrow == Some(i), txt).clicked() {
                    self.sel_arrow = Some(i);
                }
            }
        }

        // Freies Thema
        if n.free.is_some() {
            head(ui, "Freies Thema");
            if ui.button(crate::i18n::tr("An das zentrale Thema anhängen")).clicked() {
                self.exec("node.attach", json!({"id": id}));
            }
        }
    }

    fn set_layout(&mut self, kind: LayoutKind) {
        if self.s.map.style.layout != kind {
            self.exec("style.set", json!({"layout": kind.id()}));
            self.fit_next = true;
        }
    }

    fn depth_rel(&self, id: NodeId) -> usize {
        let base = self.view_root.map(|r| self.s.map.depth(r)).unwrap_or(0);
        self.s.map.depth(id).saturating_sub(base)
    }

    /// Umbrochene Zeilen jedes sichtbaren Punkts (zwischengespeichert).
    fn compute_lines(&mut self, painter: &egui::Painter) -> Lines {
        let ppp = painter.ctx().pixels_per_point();
        if ppp != self.lines_ppp {
            self.lines_ppp = ppp;
            self.lines_memo.clear();
        }
        let map = &self.s.map;
        if self.lines_memo.len() < map.nodes.len() {
            self.lines_memo.resize_with(map.nodes.len(), || None);
        }
        let mut out = std::collections::HashMap::with_capacity(map.nodes.len());
        let root = self.view_root.unwrap_or(map.root);
        // Tiefe beim Absteigen mitzählen statt für jeden Punkt die Elternkette abzulaufen
        let mut stack = vec![(root, self.depth_rel(root))];
        while let Some((id, d)) = stack.pop() {
            let bold = draw::is_bold(map, id, d);
            let fs = draw::node_font(map, id, d);
            let wrap = draw::wrap_width(map, id, d);
            // beim Bearbeiten wächst der Punkt mit dem getippten Text mit
            let raw = match &self.edit {
                Some(e) if e.id == id => e.text.as_str(),
                _ => map.nodes[id].text.as_str(),
            };
            // Nummerierung setzt etwas vor den Text; sonst ohne Kopie vergleichen
            let numbered = if map.style.numbering { map.number(id).map(|n| format!("{n}  {raw}")) } else { None };
            let text = numbered.as_deref().unwrap_or(raw);
            let font = draw::node_font_family(map, id);
            let memo = &mut self.lines_memo[id];
            let fresh = memo.as_ref().is_some_and(|m| m.text == text && m.font == font && m.size == fs.to_bits() && m.bold == bold && m.wrap == wrap.to_bits());
            if !fresh {
                let widths = &self.widths;
                let width = |s: &str| widths.width_in(painter, font, s, fs, bold);
                let lines = draw::wrap_text(text, wrap, &width);
                *memo = Some(LineMemo { text: text.to_string(), font, size: fs.to_bits(), bold, wrap: wrap.to_bits(), lines: Rc::new(lines) });
            }
            if let Some(m) = memo {
                out.insert(id, m.lines.clone());
            }
            if !map.nodes[id].folded {
                stack.extend(map.nodes[id].children.iter().map(|&c| (c, d + 1)));
            }
        }
        out
    }

    /// Zeilen und Anordnung der Ansicht, aus dem Zwischenspeicher, solange sich nichts geändert hat.
    /// Verschieben, Zoomen und Zeigen kosten so kein neues Anordnen der ganzen Map.
    fn cached_layout(&mut self, painter: &egui::Painter, root: NodeId) -> (Rc<Lines>, Rc<Layout>) {
        let ppp = painter.ctx().pixels_per_point();
        let now = painter.ctx().input(|i| i.time);
        let images = self.images.entries.borrow().len();
        // Map unverändert (z. B. beim Tippen ändert sich nur der Bearbeitungstext): Kopie behalten
        let mut same_map = false;
        if let Some(c) = &mut self.layout_cache {
            let m = &self.s.map;
            // Biegungen vorab übernehmen: so reicht ein Vergleich, um „gleich“ und „nur Linien
            // gebogen“ zu unterscheiden
            let mut bent = false;
            if c.map.nodes.len() == m.nodes.len() && c.map.arrows.len() == m.arrows.len() {
                for (old, new) in c.map.nodes.iter_mut().zip(&m.nodes) {
                    if old.bend != new.bend {
                        old.bend = new.bend;
                        bent = true;
                    }
                }
                for (old, new) in c.map.arrows.iter_mut().zip(&m.arrows) {
                    if old.bend != new.bend {
                        old.bend = new.bend;
                        bent = true;
                    }
                }
            }
            let equal = c.map.root == m.root && c.map.style == m.style && c.map.nodes == m.nodes && c.map.arrows == m.arrows;
            same_map = equal && !bent;
            let editing = self.edit.as_ref().map(|e| (e.id, e.text.as_str()));
            if c.root == root
                && c.view_root == self.view_root
                && c.edit.as_ref().map(|(i, t)| (*i, t.as_str())) == editing
                && c.ppp == ppp
                && c.images == images
                && c.map.root == m.root
                && c.map.style == m.style
            {
                if same_map {
                    // vorläufig geführte Linien (schnelle Folge von Änderungen): genau führen, sobald Ruhe ist
                    if c.layout.provisional {
                        let quiet = now - c.changed_at;
                        if quiet >= QUIET_ROUTING {
                            layout::reroute(Rc::make_mut(&mut c.layout), m);
                        } else {
                            painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(QUIET_ROUTING - quiet));
                        }
                    }
                    return (c.lines.clone(), c.layout.clone());
                }
                // nur Linien gebogen (Ziehpunkt ziehen): Anordnung behalten, nur Linien neu führen
                {
                    if equal {
                        // ohne Kopie, wenn das letzte Bild seine Anordnung schon losgelassen hat
                        let layout = Rc::make_mut(&mut c.layout);
                        let was = route::set_quick(true);
                        layout::reroute(layout, m);
                        route::set_quick(was);
                        c.changed_at = now;
                        if layout.provisional {
                            painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(QUIET_ROUTING));
                        }
                        return (c.lines.clone(), c.layout.clone());
                    }
                }
            }
        }
        let reuse_sizes = same_map && self.layout_cache.as_ref().is_some_and(|c| c.ppp == ppp && c.images == images && c.root == root && c.view_root == self.view_root);
        if !reuse_sizes {
            self.sizes.get_mut().clear();
        }
        let kept = if same_map { self.layout_cache.take().map(|c| c.map) } else { None };
        let lines = Rc::new(self.compute_lines(painter));
        // Änderungen gehen sofort auf den Bildschirm; Umwege der Linien folgen, sobald Ruhe ist
        let was = route::set_quick(true);
        let layout = Rc::new(self.make_layout(painter, &lines, root));
        route::set_quick(was);
        if layout.provisional {
            painter.ctx().request_repaint_after(std::time::Duration::from_secs_f64(QUIET_ROUTING));
        }
        // Bilder werden beim ersten Messen geladen; danach zählt der geladene Stand
        let images = self.images.entries.borrow().len();
        let m = &self.s.map;
        let map = kept.unwrap_or_else(|| Map { nodes: m.nodes.clone(), root: m.root, arrows: m.arrows.clone(), style: m.style.clone(), page_title: String::new(), pages: Vec::new(), page_index: 0 });
        let edit = self.edit.as_ref().map(|e| (e.id, e.text.clone()));
        self.layout_cache = Some(LayoutCache { map, edit, root, view_root: self.view_root, ppp, images, lines: lines.clone(), layout: layout.clone(), changed_at: now });
        (lines, layout)
    }

    /// Layout der aktuellen Ansicht (ganze Map oder Fokus).
    fn make_layout(&self, painter: &egui::Painter, lines: &Lines, root: NodeId) -> Layout {
        let map = &self.s.map;
        let tw = |s: &str, size: f32, bold: bool| self.widths.width(painter, s, size, bold);
        let empty = Vec::new();
        let measure = |id: NodeId, d: usize| {
            let Some(l) = lines.get(&id) else { return draw::measure(map, id, d, &empty, &tw, &self.images) };
            if let Some(Some((md, ml, size))) = self.sizes.borrow().get(id) {
                if *md == d && Rc::ptr_eq(ml, l) {
                    return *size;
                }
            }
            let size = draw::measure(map, id, d, l, &tw, &self.images);
            let mut sizes = self.sizes.borrow_mut();
            if sizes.len() <= id {
                sizes.resize(id + 1, None);
            }
            sizes[id] = Some((d, l.clone(), size));
            size
        };
        let callout_w = |s: &str| tw(s, 12.5, false);
        layout::compute_measured(map, root, map.style.layout, &measure, &callout_w)
    }

    /// Griff einer ausgewählten Beziehung ziehen: Beschriftung entlang der Linie, Mittelstück
    /// einer gewinkelten Linie seitlich, Anfang oder Ende auf einen anderen Punkt (umhängen).
    #[allow(clippy::too_many_arguments)]
    fn part_drag(&mut self, resp: &egui::Response, i: usize, press: Option<draw::ArrowPart>, pos: Pos2, pts: Option<&[Pos2]>, z: f32, hit: &dyn Fn(Pos2) -> Option<NodeId>) {
        let primary = resp.ctx.input(|inp| inp.pointer.button_down(egui::PointerButton::Primary) || inp.pointer.button_released(egui::PointerButton::Primary));
        if resp.drag_started() && primary && self.link_from.is_none() {
            if let (Some(part), Some(look)) = (press, self.s.map.arrows.get(i).map(|a| a.look.clone())) {
                self.commit_edit();
                self.drag_part = Some((i, part, look, pos));
            }
        }
        let Some((i, part, old, start)) = self.drag_part.clone() else { return };
        if i >= self.s.map.arrows.len() {
            self.drag_part = None;
            return;
        }
        if resp.dragged() {
            let mut lk = mindfrei_core::look::ArrowLook::decode(old.as_deref().unwrap_or(""));
            match part {
                draw::ArrowPart::Label => {
                    if let Some(p) = pts {
                        lk.label_at = draw::polyline_fraction(p, pos).clamp(0.02, 0.98);
                    }
                }
                draw::ArrowPart::Mid => lk.mid += (pos.x - start.x) / z.max(0.01),
                draw::ArrowPart::From | draw::ArrowPart::To => {}
            }
            if matches!(part, draw::ArrowPart::Label | draw::ArrowPart::Mid) {
                self.s.map.arrows[i].look = Some(lk.encode());
            }
            self.drag_part_pos = Some(pos);
        }
        if resp.drag_stopped() || !resp.ctx.input(|inp| inp.pointer.any_down()) {
            self.drag_part = None;
            self.drag_part_pos = None;
            let now = std::mem::replace(&mut self.s.map.arrows[i].look, old.clone());
            match part {
                draw::ArrowPart::Label | draw::ArrowPart::Mid => {
                    if now != old {
                        let lk = mindfrei_core::look::ArrowLook::decode(now.as_deref().unwrap_or(""));
                        self.exec("arrow.style", json!({"index": i, "labelAt": lk.label_at, "mid": lk.mid}));
                    }
                }
                draw::ArrowPart::From | draw::ArrowPart::To => {
                    let key = if part == draw::ArrowPart::From { "from" } else { "to" };
                    let a = &self.s.map.arrows[i];
                    match hit(pos) {
                        Some(id) if id != a.from && id != a.to => {
                            self.exec("arrow.set", json!({"index": i, key: id}));
                            self.status = crate::i18n::tr("Beziehung umgehängt").into();
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Ziehpunkt einer Linie ziehen: Form live zeigen, beim Loslassen als ein Schritt
    /// über `node.bend` bzw. `arrow.set` speichern.
    fn bend_drag(&mut self, resp: &egui::Response, layout: &Layout, over: Option<(draw::BendTarget, usize)>, world: (f32, f32)) {
        let primary = resp.ctx.input(|i| i.pointer.button_down(egui::PointerButton::Primary) || i.pointer.button_released(egui::PointerButton::Primary));
        if resp.drag_started() && primary && self.link_from.is_none() {
            if let Some((tg, k)) = over {
                let start = match tg {
                    draw::BendTarget::Node(id) => self.s.map.nodes.get(id).map(|n| n.bend),
                    draw::BendTarget::Arrow(i) => self.s.map.arrows.get(i).map(|a| a.bend),
                };
                if let Some(start) = start {
                    self.commit_edit();
                    self.drag_bend = Some((tg, k, start));
                }
            }
        }
        let Some((tg, k, start)) = self.drag_bend else { return };
        if resp.dragged() {
            // aktuelle Form (auch die automatische) als Ausgang nehmen und einen Ziehpunkt versetzen
            match tg {
                draw::BendTarget::Node(id) => {
                    if let Some(c) = layout.curve(id) {
                        let mut b = route::bend_of(&c);
                        let end = if k == 0 { c[0] } else { c[3] };
                        b[k] = (world.0 - end.0, world.1 - end.1);
                        self.s.map.nodes[id].bend = Some(b);
                    }
                }
                draw::BendTarget::Arrow(i) => {
                    if let Some(c) = route::arrow_curve(layout, &self.s.map, i) {
                        if let Some(mut b) = route::arrow_bend_of(layout, &self.s.map, i, &c) {
                            let a = &self.s.map.arrows[i];
                            let anchor = layout.get(if k == 0 { a.from } else { a.to }).map(|p| p.rect.center());
                            if let Some(m) = anchor {
                                b[k] = (world.0 - m.0, world.1 - m.1);
                                self.s.map.arrows[i].bend = Some(b);
                            }
                        }
                    }
                }
            }
        }
        if resp.drag_stopped() || !resp.ctx.input(|i| i.pointer.any_down()) {
            self.drag_bend = None;
            let now = match tg {
                draw::BendTarget::Node(id) => self.s.map.nodes.get_mut(id).map(|n| std::mem::replace(&mut n.bend, start)),
                draw::BendTarget::Arrow(i) => self.s.map.arrows.get_mut(i).map(|a| std::mem::replace(&mut a.bend, start)),
            };
            if let Some(now) = now.filter(|&n| n != start) {
                let v = now.map(|b| json!([[b[0].0, b[0].1], [b[1].0, b[1].1]])).unwrap_or(serde_json::Value::Null);
                match tg {
                    draw::BendTarget::Node(id) => self.exec("node.bend", json!({"id": id, "bend": v})),
                    draw::BendTarget::Arrow(i) => self.exec("arrow.set", json!({"index": i, "bend": v})),
                };
                self.status = "Linie gebogen – Doppelklick auf einen Ziehpunkt führt sie wieder automatisch".into();
            }
        }
    }

    /// Feld des Schriftkopfs direkt auf dem Blatt bearbeiten: kleines Fenster über dem Feld,
    /// Enter übernimmt, Tab springt zum nächsten Feld, Esc bricht ab.
    fn tb_editor(&mut self, ctx: &egui::Context) {
        let Some(field) = self.tb_edit.as_ref().map(|e| e.field) else { return };
        let Some(cell) = self.tb_cells.iter().find(|c| c.1 == field).map(|c| c.0) else {
            // Feld nicht mehr sichtbar (Blatt aus, Feld gelöscht): übernehmen
            self.commit_tb_edit();
            return;
        };
        let k = ribbon::Tok::of(&self.view_theme());
        let w = cell.width().max(300.0);
        let (mut done, mut cancel, mut next) = (false, false, None);
        let area = egui::Area::new(egui::Id::unique("pj_tb_editor")).order(egui::Order::Foreground).fixed_pos(cell.left_top() - vec2(4.0, 4.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).stroke(Stroke::new(1.5, k.accent)).inner_margin(6.0).show(ui, |ui| {
                ui.set_width(w);
                let Some(e) = self.tb_edit.as_mut() else { return };
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
                let l = ui.add(egui::TextEdit::singleline(&mut e.label).font(FontId::new(11.0, draw::family(false))).text_color(k.dim).hint_text(crate::i18n::tr("Bezeichnung")).desired_width(w));
                let mut out = egui::TextEdit::singleline(&mut e.value).font(FontId::new(if field == 0 { 17.0 } else { 14.0 }, draw::family(false))).hint_text(crate::i18n::tr("Inhalt, z. B. {datum}")).desired_width(w).show(ui);
                if e.focus {
                    // ganzen Inhalt markieren: Tippen ersetzt ihn, wie beim Springen mit Tab üblich
                    out.response.request_focus();
                    let n = e.value.chars().count();
                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                    out.state.store(ui.ctx(), out.response.id);
                    e.focus = false;
                }
                let v = out.response;
                ui.label(egui::RichText::new(crate::i18n::tr("Enter übernimmt · Tab nächstes Feld · Esc bricht ab")).size(10.5).color(k.dim));
                let (enter, tab, shift, esc) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Tab), i.modifiers.shift, i.key_pressed(Key::Escape)));
                if (l.lost_focus() || v.lost_focus()) && enter {
                    done = true;
                }
                if tab && !shift && v.lost_focus() {
                    next = Some(false);
                } else if tab && shift && l.lost_focus() {
                    next = Some(true);
                }
                if esc {
                    cancel = true;
                }
            });
        });
        // Klick außerhalb übernimmt
        let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
        if cancel {
            self.tb_edit = None;
        } else if let Some(back) = next {
            self.commit_tb_edit();
            let n = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default().title_block.fields.len();
            if n > 0 {
                self.start_tb_edit(if back { (field + n - 1) % n } else { (field + 1) % n });
            }
        } else if done || outside {
            self.commit_tb_edit();
        }
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tb_editor(&ctx);
        let t = self.view_theme();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);

        self.sanitize_ids();
        {
            let base = self.s.path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf());
            if *self.images.base.borrow() != base {
                *self.images.base.borrow_mut() = base;
                self.images.entries.borrow_mut().clear();
            }
        }
        // Bearbeitung oder Auswahl außerhalb des Fokus: Fokus beenden, damit nichts unsichtbar bleibt
        if let Some(r) = self.view_root {
            let target = self.edit.as_ref().map(|e| e.id).unwrap_or(self.s.sel);
            if target != r && !self.s.map.is_ancestor(r, target) {
                self.view_root = None;
                self.fit_next = true;
            }
        }
        let root = self.view_root.unwrap_or(self.s.map.root);
        let (mut lines, mut layout) = self.cached_layout(&painter, root);
        // bearbeiteter Punkt nicht sichtbar (eingeklappt o. Ä.): sichtbar machen statt blind zu tippen
        if let Some(id) = self.edit.as_ref().map(|e| e.id) {
            if layout.get(id).is_none() {
                self.reveal(id);
                (lines, layout) = self.cached_layout(&painter, root);
                if layout.get(id).is_none() {
                    self.commit_edit();
                }
            }
        }

        // Blatt im gewählten Papierformat (nicht im Fokus auf einen Teilbaum)
        let sheet = self.sheet_for(&painter, &lines, &layout);
        // Blatt ein- oder ausgeschaltet (Papier, Schriftkopf, Maßstab …): ganze Seite zeigen
        {
            let key = egui::Id::unique("pj_sheet_shown");
            let on = sheet.as_ref().map(|s| (s.sheets.cols, s.sheets.rows, (s.sheets.scale * 1000.0) as i32, (s.sheets.page.0 * 10.0) as i32));
            let before: Option<Option<(u32, u32, i32, i32)>> = ui.ctx().data(|d| d.get_temp(key));
            if before.is_some_and(|b| b != on) {
                self.fit_next = true;
            }
            ui.ctx().data_mut(|d| d.insert_temp(key, on));
        }

        // Ansicht anpassen
        if self.fit_next {
            let b = sheet.as_ref().map_or(layout.bounds, |s| layout::Rect { x: s.block.min.x, y: s.block.min.y, w: s.block.width(), h: s.block.height() });
            let zx = (area.width() - 80.0) / b.w.max(1.0);
            let zy = (area.height() - 80.0) / b.h.max(1.0);
            let fit = zx.min(zy);
            if std::mem::take(&mut self.open_fit) && !self.fit_on_open {
                // Einstellung „Zoom beim Öffnen: 100 %“
                self.zoom = 1.0;
                let (cx, cy) = layout.get(root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.pan = -vec2(cx, cy);
            } else if fit >= 0.35 {
                self.zoom = fit.min(1.4);
                self.pan = -vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * self.zoom;
            } else {
                // Große Map: lesbar bleiben und das zentrale Thema zeigen
                self.zoom = 0.75;
                let (cx, cy) = layout.get(root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.pan = -vec2(cx, cy) * self.zoom;
            }
            self.fit_next = false;
        }
        if let Some(id) = self.center_on.take() {
            if let Some(p) = layout.get(id) {
                let (cx, cy) = p.rect.center();
                let screen = area.center() + vec2(cx, cy) * self.zoom + self.pan;
                if !area.shrink(60.0).contains(screen) {
                    self.pan = -vec2(cx, cy) * self.zoom;
                }
            }
        }

        // beim Tippen wächst der Punkt: Ansicht so weit nachziehen, dass er ganz sichtbar bleibt
        if let Some(p) = self.edit.as_ref().and_then(|e| layout.get(e.id)) {
            let r = &p.rect;
            let min = area.center() + self.pan + vec2(r.x, r.y) * self.zoom;
            let max = min + vec2(r.w.max(140.0), r.h) * self.zoom;
            let inner = area.shrink(24.0);
            let mut d = Vec2::ZERO;
            if max.x - min.x <= inner.width() {
                d.x = (inner.left() - min.x).max(0.0) + (inner.right() - max.x).min(0.0);
            }
            if max.y - min.y <= inner.height() {
                d.y = (inner.top() - min.y).max(0.0) + (inner.bottom() - max.y).min(0.0);
            }
            self.pan += d;
        }

        // Zoom und Pan per Eingabe
        if resp.hovered() {
            let (zoom_delta, scroll, hover) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if zoom_delta != 1.0 {
                let new = (self.zoom * zoom_delta).clamp(0.15, 4.0);
                if let Some(h) = hover {
                    let world = (h - area.center() - self.pan) / self.zoom;
                    self.pan = h - area.center() - world * new;
                }
                self.zoom = new;
            } else {
                self.pan += scroll;
            }
        }

        let z = self.zoom;
        let origin = area.center() + self.pan;
        let to_world = |p: Pos2| {
            let v = (p - origin) / z;
            (v.x, v.y)
        };
        let srect = |r: &layout::Rect| Rect::from_min_size(origin + vec2(r.x, r.y) * z, vec2(r.w, r.h) * z);

        // Blätter: Tisch außen, Papier mit Schatten, Seitenumbrüche und Rand gestrichelt, Kopfzeilen
        let mut tb_cells: Vec<(Rect, usize)> = Vec::new();
        let (tb_tools, tb_sel) = (self.tb_tools, self.tb_sel);
        let sheet_screen = sheet.as_ref().map(|sh| {
            let to_s = |r: Rect| Rect::from_min_max(origin + r.min.to_vec2() * z, origin + r.max.to_vec2() * z);
            let (paper, inner) = (to_s(sh.block), to_s(sh.inner));
            let lum = 0.299 * t.background.r() as f32 + 0.587 * t.background.g() as f32 + 0.114 * t.background.b() as f32;
            let desk = if lum > 128.0 { draw::mix(t.background, Color32::from_gray(120), 0.22) } else { draw::mix(t.background, Color32::BLACK, 0.45) };
            painter.rect_filled(area, 0.0, desk);
            painter.rect_filled(paper.translate(vec2(2.0, 4.0)), 2.0, Color32::from_black_alpha(if lum > 128.0 { 45 } else { 110 }));
            painter.rect_filled(paper, 2.0, t.background);
            painter.rect_stroke(paper, 2.0, Stroke::new(1.0, t.dots), StrokeKind::Outside);
            let sc = sh.sheets.scale;
            let (pw, ph) = (sh.sheets.page.0 / sc * z, sh.sheets.page.1 / sc * z);
            let brk = Stroke::new(1.2, t.text.gamma_multiply(0.35));
            for c in 1..sh.sheets.cols {
                let x = paper.left() + c as f32 * pw;
                painter.add(egui::Shape::dashed_line(&[pos2(x, paper.top()), pos2(x, paper.bottom())], brk, 8.0, 5.0));
            }
            for r in 1..sh.sheets.rows {
                let y = paper.top() + r as f32 * ph;
                painter.add(egui::Shape::dashed_line(&[pos2(paper.left(), y), pos2(paper.right(), y)], brk, 8.0, 5.0));
            }
            let dash = Stroke::new(1.0, t.dots.gamma_multiply(0.9));
            for seg in [[inner.left_top(), inner.right_top()], [inner.right_top(), inner.right_bottom()], [inner.right_bottom(), inner.left_bottom()], [inner.left_bottom(), inner.left_top()]] {
                painter.add(egui::Shape::dashed_line(&seg, dash, 5.0, 4.0));
            }
            let k = z / sc;
            if sh.setup.has_header() || sh.setup.title_block.visible() {
                for r in 0..sh.sheets.rows {
                    for c in 0..sh.sheets.cols {
                        let n = r * sh.sheets.cols + c + 1;
                        let vars = self.page_vars(&sh.setup, &sh.sheets, n);
                        let top = paper.left_top() + vec2(c as f32 * pw, r as f32 * ph);
                        if sh.setup.has_header() && draw::HEADER_PT * k >= 4.0 {
                            let font = FontId::new(draw::HEADER_PT * k, draw::family(false));
                            for (i, (x, anchor)) in draw::header_slots(&sh.setup, sh.sheets.page.0).into_iter().enumerate() {
                                let al = match anchor {
                                    "start" => Align2::LEFT_BOTTOM,
                                    "middle" => Align2::CENTER_BOTTOM,
                                    _ => Align2::RIGHT_BOTTOM,
                                };
                                let pos = top + vec2(x, draw::header_baseline(&sh.setup) + draw::HEADER_PT * 0.22) * k;
                                painter.text(pos, al, sh.setup.header_text(i, &vars), font.clone(), t.text.gamma_multiply(0.7));
                            }
                        }
                        if sh.setup.title_block.on_page(n, sh.sheets.count()) {
                            draw::paint_title_block(&painter, &sh.setup, sh.sheets.page, top, k, &vars, t.background, t.text);
                            let ((bx, by, bw, bh), cells) = sh.setup.title_block.cells(sh.sheets.page, sh.setup.margin_mm * crate::page::MM_TO_PT);
                            let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(top + vec2(x, y) * k, vec2(w, h) * k);
                            if tb_tools {
                                // Kontext-Register offen: Kasten und gewähltes Feld hervorheben
                                let acc = ribbon::Tok::of(&t).accent;
                                painter.rect_stroke(at(bx, by, bw, bh).expand(3.0), 3.0, Stroke::new(1.5, acc), StrokeKind::Outside);
                                if let Some(c) = cells.iter().find(|c| Some(c.field) == tb_sel) {
                                    let r = at(c.x, c.y, c.w, c.h);
                                    painter.rect_filled(r, 0.0, acc.gamma_multiply(0.12));
                                    painter.rect_stroke(r, 0.0, Stroke::new(1.5, acc), StrokeKind::Inside);
                                }
                            }
                            tb_cells.extend(cells.iter().map(|c| (at(c.x, c.y, c.w, c.h), c.field)));
                        }
                    }
                }
            }
            let ps = sh.sheets.page;
            let name = crate::i18n::tr_dyn(&sh.setup.short_label_for(ps));
            let pages = if sh.sheets.count() > 1 { crate::i18n::trf(" · {} × {} = {} Seiten", &[&sh.sheets.cols, &sh.sheets.rows, &sh.sheets.count()]) } else { String::new() };
            let pct = format!("{:.0}", sc * 100.0);
            let scale = if sh.setup.fit_one { crate::i18n::trf("auf ein Blatt verkleinert ({} %)", &[&pct]) } else { crate::i18n::trf("Maßstab {} %", &[&pct]) };
            let label = format!("{name} · {:.0} × {:.0} mm{pages} · {scale}", ps.0 / crate::page::MM_TO_PT, ps.1 / crate::page::MM_TO_PT);
            painter.text(pos2(paper.center().x, paper.bottom() + 8.0), Align2::CENTER_TOP, label, FontId::proportional(11.5), t.text.gamma_multiply(0.6));
            paper
        });

        self.tb_cells = tb_cells;
        // Punktraster
        let step = 28.0 * z;
        self.canvas_rect = Some(area);
        if step > 8.0 && self.s.map.style.grid {
            let painter = sheet_screen.map_or_else(|| painter.clone(), |r| painter.with_clip_rect(r.intersect(area)));
            let start = pos2(area.left() + (origin.x - area.left()).rem_euclid(step), area.top() + (origin.y - area.top()).rem_euclid(step));
            let mut y = start.y;
            while y < area.bottom() {
                let mut x = start.x;
                while x < area.right() {
                    // nicht in den Schriftkopf
                    if !self.tb_cells.iter().any(|(r, _)| r.expand(1.5).contains(pos2(x, y))) {
                        painter.circle_filled(pos2(x, y), 1.0, t.dots);
                    }
                    x += step;
                }
                y += step;
            }
        }

        // Map zeichnen
        let hits: std::collections::HashSet<NodeId> = self.hits.iter().copied().collect();
        let empty = Vec::new();
        let lines_fn = |id: NodeId| lines.get(&id).map(|l| (**l).clone()).unwrap_or_else(|| empty.clone());
        let tw = |s: &str, size: f32, bold: bool| painter.layout_no_wrap(s.to_string(), FontId::new(size, family(bold)), Color32::WHITE).size().x;
        let scene = draw::Scene {
            map: &self.s.map,
            layout: &layout,
            theme: &t,
            lines: &lines_fn,
            text_w: &tw,
            z,
            origin,
            selected: (!self.nothing_selected()).then_some(self.s.sel),
            multi: &self.multi,
            images: &self.images,
            clip: Some(area),
            hits: &hits,
            sel_arrow: self.sel_arrow,
            hover: resp.hover_pos(),
            ui: true,
        };
        scene.draw(&mut draw::EguiImagePen { painter: &painter, images: &self.images });
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        let arrow_under = pointer.and_then(|p| scene.hit_arrow(p));
        // Ziehpunkte der ausgewählten Linie (Ast oder Beziehung)
        let handles = scene.handle_curve();
        let handle_under = |pos: Pos2| -> Option<(draw::BendTarget, usize)> {
            let (tg, c) = handles?;
            [1usize, 2].into_iter().filter(|&k| c[k].distance(pos) <= 8.0).min_by(|&a, &b| c[a].distance(pos).total_cmp(&c[b].distance(pos))).map(|k| (tg, k - 1))
        };
        // Griffe der ausgewählten Beziehung (Anfang, Ende, Beschriftung, Mittelstück)
        let parts = scene.arrow_parts();
        let sel_pts = scene.sel_arrow_points();
        let part_under = |pos: Pos2| -> Option<draw::ArrowPart> {
            parts.iter().map(|&(k, p)| (k, p.distance(pos))).filter(|&(k, d)| d <= if k == draw::ArrowPart::Label { 16.0 } else { 8.0 }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
        };
        let press_part = if resp.drag_started() { ui.input(|i| i.pointer.press_origin()).and_then(part_under) } else { None };
        let over_part = pointer.and_then(part_under);
        let over_handle = if over_part.is_some() { None } else { pointer.and_then(handle_under) };
        // Ziehen beginnt erst nach ein paar Pixeln: dort prüfen, wo die Taste gedrückt wurde
        let press_handle = if press_part.is_some() { None } else if resp.drag_started() { ui.input(|i| i.pointer.press_origin()).and_then(handle_under) } else { over_handle };
        if over_handle.is_some() || over_part.is_some() || self.drag_bend.is_some() || self.drag_part.is_some() {
            ui.ctx().set_cursor_icon(if self.drag_bend.is_some() || self.drag_part.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        if let (Some(pos), Some(i)) = (pointer, self.sel_arrow) {
            let hit = |q: Pos2| -> Option<NodeId> {
                let (x, y) = to_world(q);
                layout.hit(x, y)
            };
            self.part_drag(&resp, i, press_part, pos, sel_pts.as_deref(), z, &hit);
        }
        // Vorschau beim Umhängen: gestrichelte Linie vom festen Ende zum Zeiger
        if let (Some((_, part @ (draw::ArrowPart::From | draw::ArrowPart::To), _, _)), Some(q), Some(p)) = (self.drag_part.as_ref(), self.drag_part_pos, sel_pts.as_ref()) {
            let fixed = if *part == draw::ArrowPart::From { p.last() } else { p.first() };
            if let Some(&f) = fixed {
                let col = t.select;
                painter.add(egui::Shape::dashed_line(&[f, q], egui::Stroke::new(1.5, col), 6.0, 4.0));
                painter.circle_stroke(q, 6.0, egui::Stroke::new(1.8, col));
            }
        }
        if let Some(pos) = pointer {
            if self.drag_part.is_none() {
                self.bend_drag(&resp, &layout, press_handle, to_world(pos));
            }
        }

        // Hinweise oben: Fokus, Beziehung ziehen
        let banner = if self.painter_from.is_some() {
            Some(crate::i18n::tr(if self.painter_sticky { "Format übertragen: Zielpunkte anklicken – Esc beendet" } else { "Format übertragen: Zielpunkt anklicken – Esc bricht ab" }).to_string())
        } else if let Some(src) = self.link_pick {
            Some(crate::i18n::trf("Link von „{}“: Zielpunkt anklicken – Esc bricht ab", &[&self.s.map.nodes[src].text.lines().next().unwrap_or("")]))
        } else if let Some(from) = self.link_from {
            Some(crate::i18n::trf("Beziehung von „{}“: Zielpunkt anklicken – Esc bricht ab", &[&self.s.map.nodes[from].text.lines().next().unwrap_or("")]))
        } else {
            self.view_root.map(|r| crate::i18n::trf("Fokus: „{}“ – Esc oder Ansicht › Fokus beendet", &[&self.s.map.nodes[r].text.lines().next().unwrap_or("")]))
        };
        if let Some(b) = banner {
            let k = ribbon::Tok::of(&t);
            let g = painter.layout_no_wrap(b, FontId::proportional(13.0), k.on_accent);
            let r = Rect::from_center_size(pos2(area.center().x, area.top() + 22.0), g.size() + vec2(28.0, 12.0));
            painter.rect_filled(r, CornerRadius::same(14), k.accent);
            painter.galley(r.min + vec2(14.0, 6.0), g, k.on_accent);
        }

        // Interaktion
        let shape = self.s.map.style.shape;
        let hit_node = |pos: Pos2| -> Option<NodeId> {
            let (x, y) = to_world(pos);
            layout.hit(x, y)
        };
        let tb_hit = |pos: Pos2| -> Option<usize> { if hit_node(pos).is_some() { None } else { self.tb_cells.iter().find(|(r, _)| r.contains(pos)).map(|c| c.1) } };
        let tb_click = if resp.clicked() || resp.double_clicked() { pointer.and_then(tb_hit) } else { None };
        if resp.clicked() && tb_click.is_none() && self.tb_tools && self.link_from.is_none() {
            // woanders hingeklickt: Schriftkopf-Werkzeuge schließen (wie Bildtools in Office)
            self.close_title_block();
        }
        if let Some(f) = tb_click {
            if resp.double_clicked() {
                self.open_title_block(Some(f));
            } else if resp.clicked() {
                self.commit_edit();
                self.commit_tb_edit();
                self.open_title_block(None);
                self.tb_sel = Some(f);
            }
        }
        let fold_hit = |pos: Pos2| -> Option<NodeId> {
            layout.placed.iter().find_map(|p| {
                let n = &self.s.map.nodes[p.id];
                if n.children.is_empty() || p.id == layout.root {
                    return None;
                }
                let c = draw::fold_button_pos(p, srect(&p.rect), shape);
                (c.distance(pos) <= 10.0 * z.sqrt().max(1.0)).then_some(p.id)
            })
        };

        if tb_click.is_none() && resp.clicked() && over_handle.is_none() {
            if let Some(pos) = pointer {
                if let Some(from) = self.link_from.take() {
                    if let Some(to) = hit_node(pos).filter(|&to| to != from) {
                        if let Some(v) = self.exec("arrow.add", json!({"from": from, "to": to})) {
                            self.sel_arrow = v["index"].as_u64().map(|i| i as usize);
                            self.show_panel = true;
                        }
                    }
                } else if let Some(id) = fold_hit(pos) {
                    self.commit_edit();
                    self.toggle_fold(id);
                } else if let Some((id, icon)) = draw::icon_hit(pos).filter(|(_, n)| n.starts_with("todo-")) {
                    // Aufgabe abhaken bzw. wieder öffnen
                    self.commit_edit();
                    let next = if icon == "todo-done" { "todo-open" } else { "todo-done" };
                    self.exec("node.icon", json!({"id": id, "icon": next}));
                } else if let Some(id) = hit_node(pos) {
                    let (cmd, shift, alt) = ui.input(|i| (i.modifiers.command, i.modifiers.shift, i.modifiers.alt));
                    if self.edit.as_ref().map(|e| e.id) != Some(id) {
                        self.commit_edit();
                    }
                    self.sel_arrow = None;
                    self.mini_hidden_for = None;
                    self.deselected = None;
                    if self.pick_click(id) {
                    } else if alt {
                        self.s.sel = id;
                        let c = ui.ctx().clone();
                        self.follow_link(&c, id);
                    } else {
                        self.select_click(id, cmd, shift);
                    }
                } else if let Some(i) = arrow_under {
                    self.commit_edit();
                    self.sel_arrow = Some(i);
                    self.show_panel = true;
                } else {
                    self.commit_edit();
                    self.sel_arrow = None;
                    self.multi.clear();
                    self.painter_from = None;
                    // Klick ins Leere hebt die Auswahl auf; Befehle aus dem Menüband gelten dann dem zentralen Thema
                    self.s.sel = self.s.map.root;
                    self.deselected = Some(self.s.sel);
                    self.mini_hidden_for = Some(self.s.sel);
                }
            }
        }
        if resp.secondary_clicked() {
            if let Some(pos) = pointer {
                self.ctx_world = to_world(pos);
                match hit_node(pos) {
                    Some(id) => {
                        if id != self.s.sel && !self.multi.contains(&id) {
                            self.multi.clear();
                            self.s.sel = id;
                        }
                        self.deselected = None;
                        self.ctx_on_node = true;
                    }
                    None => self.ctx_on_node = false,
                }
            }
        }
        resp.context_menu(|ui| {
            if self.ctx_on_node {
                self.context_menu_node(ui);
            } else {
                let w = self.ctx_world;
                self.context_menu_canvas(ui, w);
            }
        });
        if resp.double_clicked() && over_handle.is_some() {
            // Doppelklick auf einen Ziehpunkt: Linie wieder automatisch führen
            match over_handle.map(|h| h.0) {
                Some(draw::BendTarget::Node(id)) => {
                    self.exec("node.bend", json!({"id": id, "bend": null}));
                }
                Some(draw::BendTarget::Arrow(i)) => {
                    self.exec("arrow.set", json!({"index": i, "bend": null}));
                }
                None => {}
            }
        } else if resp.double_clicked() && tb_click.is_none() {
            if let Some(id) = pointer.and_then(hit_node) {
                self.start_edit(id, false, None);
            } else if let Some(pos) = pointer {
                // Doppelklick ins Leere: freies Thema an dieser Stelle (wie in EdrawMind)
                let (x, y) = to_world(pos);
                let rp = layout.get(self.s.map.root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.commit_edit();
                if let Some(v) = self.exec("node.addFloating", json!({"x": x - rp.0, "y": y - rp.1})) {
                    let id = v["id"].as_u64().unwrap_or(0) as usize;
                    self.start_edit(id, true, None);
                }
            }
        }
        // Linke Maustaste im Leeren: Auswahlrahmen; rechte/mittlere Taste oder Leertaste: Fläche verschieben
        let (primary, space) = ui.input(|i| (i.pointer.button_down(egui::PointerButton::Primary), i.key_down(Key::Space)));
        let drag_origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        if self.marquee_select && resp.drag_started() && self.drag_bend.is_none() && self.drag_part.is_none() && primary && !space && drag_origin.and_then(hit_node).is_none() && self.link_from.is_none() {
            self.marquee = drag_origin;
        }
        if resp.drag_started() && self.marquee.is_none() && self.drag_bend.is_none() && self.drag_part.is_none() {
            if let Some(id) = drag_origin.and_then(hit_node).filter(|_| primary && !space) {
                if id != root {
                    self.commit_edit();
                    self.drag_node = Some(id);
                    self.s.sel = id;
                    self.drag_free_start = self.s.map.nodes[id].free;
                    self.drag_offset_start = self.s.map.nodes[id].offset;
                    self.drag_snap_rest = Vec2::ZERO;
                    self.drag_moving = self.free_move || ui.input(|i| i.modifiers.shift);
                }
            }
        }
        if resp.dragged() {
            if let Some(id) = self.drag_node {
                self.drag_pos = pointer;
                // Beim Umhängen darf der Zeiger auf das Ziel, der Ast bleibt an seiner Position.
                if (self.s.map.nodes[id].free.is_some() || self.drag_moving) && !ui.input(|i| i.modifiers.alt) {
                    let d = resp.drag_delta() / z + self.drag_snap_rest;
                    let fixed = self.tb_cells.iter().map(|(r, _)| {
                        let (x, y) = to_world(r.min);
                        layout::Rect { x, y, w: r.width() / z, h: r.height() / z }
                    });
                    let hint = layout::drag_delta(&self.s.map, &layout, id, (d.x, d.y), fixed, 4.0 / f64::from(z));
                    let (dx, dy) = hint.map_or((0.0, 0.0), |h| (h.zug.versatz.0 as f32, h.zug.versatz.1 as f32));
                    self.drag_snap_rest = Vec2::ZERO;
                    if let Some(h) = hint {
                        // Nur den Einrastversatz mitnehmen. Blockierte Bewegung nie nachholen.
                        let [r, g, blue] = mindfrei_core::bewegung::HILFSFARBE;
                        let [dash, gap] = mindfrei_core::bewegung::STRICHMUSTER;
                        let guide = |a: Pos2, b: Pos2| {
                            let line = Stroke::new(1.0, Color32::from_rgb(r, g, blue));
                            painter.add(egui::Shape::dashed_line(&[a, b], line, dash as f32, gap as f32));
                        };
                        if let Some(v) = h.senkrecht {
                            self.drag_snap_rest.x = d.x - dx;
                            let x = origin.x + v.pos as f32 * z;
                            let y0 = (origin.y + v.von as f32 * z).max(area.top());
                            let y1 = (origin.y + v.bis as f32 * z).min(area.bottom());
                            if y0 < y1 {
                                guide(pos2(x, y0), pos2(x, y1));
                            }
                        }
                        if let Some(v) = h.waagerecht {
                            self.drag_snap_rest.y = d.y - dy;
                            let y = origin.y + v.pos as f32 * z;
                            let x0 = (origin.x + v.von as f32 * z).max(area.left());
                            let x1 = (origin.x + v.bis as f32 * z).min(area.right());
                            if x0 < x1 {
                                guide(pos2(x0, y), pos2(x1, y));
                            }
                        }
                    }
                    if (dx, dy) != (0.0, 0.0) {
                        let n = &mut self.s.map.nodes[id];
                        if let Some((x, y)) = n.free {
                            n.free = Some((x + dx, y + dy));
                        } else {
                            let (x, y) = n.offset.unwrap_or_default();
                            n.offset = Some((x + dx, y + dy));
                        }
                    }
                }
            } else if self.marquee.is_none() && self.drag_bend.is_none() && self.drag_part.is_none() {
                self.pan += resp.drag_delta();
            }
        }
        if let Some(start) = self.marquee {
            let now = pointer.unwrap_or(start);
            let sel_rect = Rect::from_two_pos(start, now);
            painter.rect_filled(sel_rect, 2.0, t.select.gamma_multiply(0.10));
            painter.rect_stroke(sel_rect, 2.0, Stroke::new(1.2, t.select), StrokeKind::Inside);
            let hits: Vec<NodeId> = layout.placed.iter().filter(|p| sel_rect.intersects(srect(&p.rect))).map(|p| p.id).collect();
            for &h in &hits {
                if let Some(p) = layout.get(h) {
                    painter.rect_stroke(srect(&p.rect).expand(3.0), 6.0, Stroke::new(1.5, t.select.gamma_multiply(0.7)), StrokeKind::Outside);
                }
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
                if !add {
                    self.multi.clear();
                }
                if let Some((&first, rest)) = hits.split_first() {
                    if add {
                        self.multi.insert(self.s.sel);
                    }
                    self.s.sel = first;
                    self.multi.extend(rest.iter().copied());
                    self.multi.remove(&first);
                    self.status = format!("{} Punkte ausgewählt", self.multi.len() + 1);
                }
                self.marquee = None;
            }
        }
        if let (Some(id), Some(pos)) = (self.drag_node, self.drag_pos) {
            let floating = self.s.map.nodes[id].free.is_some() || self.drag_moving;
            let alt = ui.input(|i| i.modifiers.alt);
            let target = hit_node(pos).filter(|&tg| tg != id && !self.s.map.is_ancestor(id, tg));
            if !floating || alt {
                if let Some(tid) = target {
                    if let Some(tp) = layout.get(tid) {
                        painter.rect_stroke(srect(&tp.rect).expand(6.0), CornerRadius::same(10), Stroke::new(2.5, t.select), StrokeKind::Outside);
                    }
                }
                painter.text(pos + vec2(14.0, 10.0), Align2::LEFT_TOP, self.s.map.nodes[id].text.lines().next().unwrap_or(""), FontId::new(13.0, family(true)), t.select);
            }
            if resp.drag_stopped() {
                if floating && alt {
                    self.s.map.nodes[id].free = self.drag_free_start;
                    self.s.map.nodes[id].offset = self.drag_offset_start;
                }
                if floating && !alt {
                    // Verschiebung als Schritt im Verlauf festhalten
                    let now = (self.s.map.nodes[id].free, self.s.map.nodes[id].offset);
                    if now != (self.drag_free_start, self.drag_offset_start) {
                        self.s.map.nodes[id].free = self.drag_free_start;
                        self.s.map.nodes[id].offset = self.drag_offset_start;
                        self.s.checkpoint("Frei verschieben");
                        self.s.map.nodes[id].free = now.0;
                        self.s.map.nodes[id].offset = now.1;
                        self.status = "Frei verschoben – „Lage zurücksetzen“ holt ihn zurück".into();
                    }
                } else if let Some(tid) = target {
                    if self.s.map.nodes[id].parent != Some(tid) || floating {
                        self.exec("node.reparent", json!({"id": id, "parent": tid}));
                        self.status = "Punkt umgehängt".into();
                    }
                } else if self.s.map.nodes[id].parent == Some(self.s.map.root) && self.s.map.style.layout.two_sided() {
                    let (wx, _) = to_world(pos);
                    let side = if wx < 0.0 { Side::Left } else { Side::Right };
                    if self.s.map.nodes[id].side != side {
                        self.s.checkpoint("Seite wechseln");
                        self.s.map.nodes[id].side = side;
                    }
                } else if !floating && ui.input(|i| i.modifiers.shift) {
                    // Umschalt beim Loslassen im Leeren: wird zum freien Thema
                    let (x, y) = to_world(pos);
                    let rp = layout.get(self.s.map.root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                    self.exec("node.float", json!({"id": id, "x": x - rp.0, "y": y - rp.1}));
                }
                self.drag_node = None;
                self.drag_pos = None;
                self.drag_moving = false;
            }
        }
        if !resp.dragged() && !resp.drag_stopped() && self.drag_pos.is_none() {
            self.drag_node = None;
        }
        let dialog_open = self.password_dlg.is_some() || self.confirm || self.recovery.is_some() || self.replace.is_some() || self.show_help || self.show_about || self.palette.is_some() || self.formula_edit.is_some() || self.table_edit.is_some() || self.tools.open() || self.content.dialog_open() || self.spell.dialog_open() || self.img_crop.is_some() || self.crash_report.is_some();
        if self.mini_hidden_for.is_some_and(|h| h != self.s.sel) {
            self.mini_hidden_for = None;
        }
        if self.mini_toolbar && self.mini_hidden_for.is_none() && !dialog_open && self.edit.is_none() && self.drag_node.is_none() && self.link_from.is_none() && self.multi.is_empty() {
            if let Some(p) = layout.get(self.s.sel) {
                let r = srect(&p.rect);
                if area.contains_rect(r.expand(2.0)) {
                    self.mini_bar(ui.ctx(), r, area);
                }
            }
        }
        if self.link_from.is_some() {
            if let (Some(from), Some(h)) = (self.link_from.and_then(|f| layout.get(f)), resp.hover_pos()) {
                painter.add(egui::Shape::dashed_line(&[srect(&from.rect).center(), h], Stroke::new(1.6, t.select), 6.0, 4.0));
            }
        }

        // Hover-Hinweis für Notizen, Links und Aufgaben
        if self.drag_node.is_none() {
            if let Some(id) = resp.hover_pos().and_then(hit_node) {
                let n = &self.s.map.nodes[id];
                let comments = n.comments();
                if !n.note.is_empty() || n.link.is_some() || !comments.is_empty() {
                    let mut tip = n.note.clone();
                    for (a, d, t) in &comments {
                        if !tip.is_empty() {
                            tip.push_str("\n\n");
                        }
                        tip.push_str(&format!("💬 {a} ({d}): {t}"));
                    }
                    if let Some(l) = &n.link {
                        if !tip.is_empty() {
                            tip.push_str("\n\n");
                        }
                        tip.push_str(&format!("{l}\n{}", crate::i18n::tr("(Alt-Klick öffnet den Link)")));
                    }
                    resp.clone().on_hover_text_at_pointer(tip);
                }
            }
        }

        // Textfeld beim Bearbeiten
        let edit_bg = if t.dark { Color32::from_gray(30) } else { Color32::WHITE };
        // Schriftfarbe passend zum Feld, nicht zur Oberfläche (dunkle UI auf hellem Papier)
        let edit_fg = if t.dark { Color32::from_gray(235) } else { Color32::from_gray(20) };
        let mut finish: Option<bool> = None;
        let mut then_child = false;
        let live = if self.edit.is_some() { self.spell_live() } else { None };
        if let Some(e) = &mut self.edit {
            if let Some(p) = layout.get(e.id) {
                let r = srect(&p.rect).expand(3.0);
                let r = Rect::from_min_size(r.min, vec2(r.width().max(140.0 * z), r.height()));
                let enter = ui.input_mut(|i| {
                    let mut hit = false;
                    i.events.retain(|ev| match ev {
                        egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift => {
                            hit = true;
                            false
                        }
                        _ => true,
                    });
                    hit
                });
                let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
                let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                let font = draw::with_node_font(&self.s.map, e.id, || FontId::new(draw::node_font(&self.s.map, e.id, p.depth) * z, family(draw::is_bold(&self.s.map, e.id, p.depth))));
                // falsch geschriebene Wörter rot unterstreichen
                let lay_font = font.clone();
                let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap: f32| {
                    let job = match &live {
                        Some((lang, ignore)) => spell_ui::underline_job(buf.as_str(), lay_font.clone(), edit_fg, lang, ignore, wrap),
                        None => egui::text::LayoutJob::simple(buf.as_str().to_string(), lay_font.clone(), edit_fg, wrap),
                    };
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let out = ui.put(
                    r,
                    egui::TextEdit::multiline(&mut e.text)
                        .font(font)
                        .text_color(edit_fg)
                        .layouter(&mut layouter)
                        .desired_width(r.width())
                        .frame(egui::Frame::new().fill(edit_bg).inner_margin(egui::Margin::same(2)).stroke(Stroke::new(1.5, t.select)).corner_radius(CornerRadius::same(6)))
                        .margin(vec2(4.0, 2.0)),
                );
                if e.focus {
                    out.request_focus();
                    e.focus = false;
                } else if out.lost_focus() && !enter && !tab && !esc {
                    finish = Some(true);
                }
                if enter {
                    finish = Some(true);
                }
                if tab {
                    finish = Some(true);
                    then_child = true;
                }
                if esc {
                    finish = Some(false);
                }
            }
        }
        self.finish_edit(finish, then_child);
        if self.minimap {
            let t2 = t.clone();
            self.minimap(ui, area, &layout, &t2);
        }
        self.last_layout = Some(layout);
    }

    fn finish_edit(&mut self, finish: Option<bool>, then_child: bool) {
        match finish {
            Some(true) => {
                let id = self.edit.as_ref().map(|e| e.id);
                let created = self.edit.as_ref().map(|e| e.created).unwrap_or(false);
                let empty = self.edit.as_ref().map(|e| e.text.trim().is_empty()).unwrap_or(false);
                if created && empty {
                    self.cancel_edit();
                } else {
                    self.commit_edit();
                    if then_child {
                        if let Some(id) = id {
                            self.s.sel = id;
                            self.add_child();
                        }
                    }
                }
            }
            Some(false) => self.cancel_edit(),
            None => {}
        }
    }

    fn help_windows(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        if self.show_help {
            // Eingabetaste gehört der Aufnahme eigener Tastenkürzel
            let r = Dialog::new(crate::i18n::tr("Tastenkürzel")).width(460.0).no_enter().button("Schließen", Role::Cancel).show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(ctx.content_rect().height() * 0.6).show(ui, |ui| {
                    egui::Grid::new("keys").num_columns(2).spacing(vec2(24.0, 6.0)).striped(true).show(ui, |ui| {
                        for (k, what) in SHORTCUTS {
                            ui.label(egui::RichText::new(keys(k)).strong());
                            ui.label(crate::i18n::tr(what));
                            ui.end_row();
                        }
                    });
                    ui.separator();
                    self.custom_keys_ui(ui);
                });
            });
            if r.cancel && !self.key_rec.recording {
                self.show_help = false;
            }
        }
        if self.show_about {
            let r = Dialog::new(crate::i18n::tr("Über Mindfrei")).width(380.0).button("OK", Role::Default).show(ctx, |ui| {
                ui.label(egui::RichText::new(format!("Mindfrei {}", env!("CARGO_PKG_VERSION"))).size(18.0).strong());
                ui.label(crate::i18n::tr("Nativer Mindmap-Editor in Rust."));
                ui.add_space(6.0);
                ui.label(crate::i18n::tr("Code: MIT oder Apache-2.0"));
                ui.label(crate::i18n::tr("Menüband nach dem Vorbild von GridCraft (MIT/Apache-2.0)"));
                ui.label(crate::i18n::trf("Schriften: {} (SIL Open Font License)", &[&crate::fonts::FONTS.iter().map(|f| f.0).collect::<Vec<_>>().join(", ")]));
                if let Some(name) = Self::system_ui_font() {
                    ui.label(crate::i18n::trf("Oberfläche: {} (Systemschrift, nicht mitgeliefert)", &[&crate::i18n::tr_dyn(name)]));
                }
                ui.hyperlink_to(crate::i18n::tr("github.com/pjlabsdev/PJmind"), "https://github.com/pjlabsdev/PJmind");
            });
            if r.cancel || r.pressed.is_some() {
                self.show_about = false;
            }
        }
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        if !self.confirm {
            return;
        }
        let name = self.title_text();
        // wie in Word: Speichern (Standard), Nicht speichern, Abbrechen
        let error = self.dialog_error.clone();
        let r = Dialog::new("Mindfrei")
            .id("ungespeichert")
            .width(380.0)
            .button("Speichern", Role::Default)
            .button("Nicht speichern", Role::Plain)
            .button("Abbrechen", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(crate::i18n::trf("Möchten Sie die Änderungen an „{}“ speichern?", &[&name])).strong());
                ui.add_space(2.0);
                dialog::hint(ui, crate::i18n::tr("Wenn Sie nicht speichern, gehen Ihre Änderungen verloren."));
                if let Some(e) = &error {
                    ui.add_space(4.0);
                    let red = if ui.visuals().dark_mode { Color32::from_rgb(255, 153, 153) } else { Color32::from_rgb(164, 38, 44) };
                    ui.add(egui::Label::new(egui::RichText::new(e).color(red)).wrap());
                }
            });
        let choice = if r.cancel {
            Some(Decision::Cancel)
        } else if r.is("Speichern") {
            Some(Decision::Accept)
        } else if r.is("Nicht speichern") {
            Some(Decision::Discard)
        } else {
            None
        };
        if let Some(c) = choice {
            self.resolve_confirmation(c);
            if self.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Antwort auf „Änderungen speichern?“. Scheitert das Speichern, bleibt die Rückfrage
    /// mit der Fehlermeldung offen; die Sitzung bleibt in jedem Fall erhalten.
    fn resolve_confirmation(&mut self, choice: Decision) {
        if !self.confirm || (choice == Decision::Accept && !self.save(false)) {
            return;
        }
        self.confirm = false;
        self.dialog_error = None;
        let pending = std::mem::replace(&mut self.pending, Pending::None);
        match choice {
            Decision::Cancel => {}
            Decision::Discard if pending == Pending::Close => {
                self.s.dirty = false;
                self.do_pending(pending);
            }
            // Bei Abbruch oder Lesefehler im folgenden Dateidialog bleibt die bisherige
            // Sitzung samt Änderungsstatus erhalten.
            _ => self.do_pending(pending),
        }
    }
}

fn swatch(ui: &mut egui::Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    if c == Color32::TRANSPARENT {
        // automatisch: Farbe aus dem Design
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
        p.text(rect.center(), egui::Align2::CENTER_CENTER, "A", egui::FontId::proportional(10.0), ui.visuals().weak_text_color());
    } else {
        p.circle_filled(rect.center(), 8.0, c);
    }
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    resp.on_hover_text(crate::i18n::tr(tip))
}

/// Feld „Keine Farbe“: weißer Kreis mit roter Diagonale.
fn swatch_none(ui: &mut egui::Ui, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center(), 8.0, Color32::WHITE);
    p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
    let d = vec2(5.6, 5.6);
    p.line_segment([rect.center() + vec2(-d.x, d.y), rect.center() + vec2(d.x, -d.y)], Stroke::new(1.6, Color32::from_rgb(0xd1, 0x34, 0x38)));
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    resp.on_hover_text(crate::i18n::tr("Keine Farbe"))
}

/// Farbfeld zu einem gespeicherten Wert: `None` automatisch, „none“ keine Farbe, sonst die Farbe.
fn swatch_value(ui: &mut egui::Ui, value: Option<&str>, selected: bool, tip: &str) -> egui::Response {
    if theme::is_no_color(value) {
        return swatch_none(ui, selected);
    }
    let c = value.and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
    swatch(ui, c, selected, tip)
}

fn sanitize(s: &str) -> String {
    let s: String = s
        .lines()
        .next()
        .unwrap_or("Mindmap")
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { ' ' })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Mindmap".into()
    } else {
        s.chars().take(60).collect()
    }
}

const FONT_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/FiraSans-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../../assets/fonts/FiraSans-SemiBold.ttf");
/// Rückfall für Zeichen, die den auf Latein reduzierten Schriften fehlen: Formelzeichen, Pfeile,
/// Tastensymbole (⌘ ⌥), geometrische Formen, Griechisch, Kyrillisch.
const FONT_SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans.ttf");

#[cfg(not(target_arch = "wasm32"))]
fn svg_options() -> resvg::usvg::Options<'static> {
    let mut opt = resvg::usvg::Options::default();
    let db = opt.fontdb_mut();
    for (_, _, r, b) in crate::fonts::FONTS {
        db.load_font_data(r.to_vec());
        db.load_font_data(b.to_vec());
    }
    db.load_font_data(FONT_SYMBOLS.to_vec());
    // Emoji und Zeichen außerhalb des Katalogs aus dem System
    db.load_system_fonts();
    db.set_sans_serif_family("Fira Sans");
    opt
}

#[cfg(not(target_arch = "wasm32"))]
fn open_with_system(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

/// PNG (doppelte Auflösung) als PostScript bzw. Encapsulated PostScript mit eingebettetem Bild.
#[cfg(not(target_arch = "wasm32"))]
pub fn postscript(png: &[u8], eps: bool) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_rgba8();
    let (w, h) = img.dimensions();
    // 2 Pixel je Punkt wie beim PNG-Export
    let (pw, ph) = ((w as f32 / 2.0).ceil() as u32, (h as f32 / 2.0).ceil() as u32);
    let mut s = String::with_capacity((w * h * 6 + 2000) as usize);
    if eps {
        s.push_str("%!PS-Adobe-3.0 EPSF-3.0\n");
    } else {
        s.push_str("%!PS-Adobe-3.0\n");
    }
    s.push_str(&format!("%%BoundingBox: 0 0 {pw} {ph}\n%%Creator: Mindfrei\n%%Pages: 1\n%%EndComments\n"));
    if !eps {
        s.push_str(&format!("%%Page: 1 1\n<< /PageSize [{pw} {ph}] >> setpagedevice\n"));
    }
    s.push_str(&format!("gsave\n{pw} {ph} scale\n/line {} string def\n{w} {h} 8 [{w} 0 0 -{h} 0 {h}]\n{{currentfile line readhexstring pop}} false 3 colorimage\n", w * 3));
    let hex = b"0123456789abcdef";
    for (i, px) in img.pixels().enumerate() {
        let a = px[3] as u16;
        for c in 0..3 {
            let v = ((px[c] as u16 * a + 255 * (255 - a)) / 255) as u8;
            s.push(hex[(v >> 4) as usize] as char);
            s.push(hex[(v & 15) as usize] as char);
        }
        if (i + 1) % 13 == 0 {
            s.push('\n');
        }
    }
    s.push_str("\ngrestore\nshowpage\n%%EOF\n");
    Ok(s.into_bytes())
}

/// PNG in JPG, BMP, TIFF oder WebP umwandeln.
#[cfg(not(target_arch = "wasm32"))]
pub fn convert_image(png: &[u8], kind: &str) -> Result<Vec<u8>, String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let fmt = match kind {
        "jpg" => image::ImageFormat::Jpeg,
        "bmp" => image::ImageFormat::Bmp,
        "tiff" => image::ImageFormat::Tiff,
        "gif" => image::ImageFormat::Gif,
        _ => image::ImageFormat::WebP,
    };
    let img = if kind == "jpg" || kind == "gif" {
        // JPEG kennt keine Transparenz: durchsichtige Stellen (Hintergrund „Keine Farbe“) auf Weiß legen
        let mut rgba = img.to_rgba8();
        for px in rgba.pixels_mut() {
            let a = px[3] as u16;
            for i in 0..3 {
                px[i] = ((px[i] as u16 * a + 255 * (255 - a)) / 255) as u8;
            }
            px[3] = 255;
        }
        image::DynamicImage::ImageRgb8(image::DynamicImage::ImageRgba8(rgba).to_rgb8())
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, fmt).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// PNG in doppelter Auflösung (scharf auf Retina-Bildschirmen und im Druck).
#[cfg(not(target_arch = "wasm32"))]
/// Eigene Hintergrundfarbe der Map: Schrift, Hinweise und Links passend hell oder dunkel machen,
/// sonst stünde z. B. die helle Schrift eines dunklen Themas auf hellem Papier.
fn readable_on(t: &mut Theme, bg: Color32) {
    let lum = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let light_bg = lum(bg) > 140.0;
    if light_bg == !t.dark {
        return;
    }
    if light_bg {
        t.text = Color32::from_rgb(0x24, 0x24, 0x24);
        t.link = Color32::from_rgb(0x1f, 0x5f, 0xbf);
    } else {
        t.text = Color32::from_rgb(0xf2, 0xf2, 0xf2);
        t.link = Color32::from_rgb(0x8a, 0xb8, 0xff);
    }
    t.muted = draw::mix(bg, t.text, 0.6);
    t.dark = !light_bg;
}

pub fn render_png(svg: &str) -> Result<Vec<u8>, String> {
    let tree = resvg::usvg::Tree::from_str(svg, &svg_options()).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = (2.0f32).min(16000.0 / size.width().max(size.height()));
    let mut pm = resvg::tiny_skia::Pixmap::new((size.width() * scale) as u32, (size.height() * scale) as u32).ok_or("Bild zu groß")?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    pm.encode_png().map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
/// Meldet den Zeichenkern beim Kern an: `file.export` kann dann auch Bilder, SVG und PDF
/// (Kommandozeile, MCP, Befehlssuche).
#[cfg(not(target_arch = "wasm32"))]
pub fn register_renderer() {
    engine::set_renderer(render_headless);
}

/// Zeichnet eine Sitzung ohne Fenster – mit demselben Zeichenkern und denselben Schriften wie die App.
#[cfg(not(target_arch = "wasm32"))]
fn render_headless(s: &Session, kind: &str, scope: export::Scope) -> Result<Vec<Vec<u8>>, String> {
    let lang = crate::i18n::current().code;
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
    out.textures_delta.clear();
    app.s = s.clone();
    let r = app.export_pages(kind, scope);
    // die Hilfs-App stellt die Sprache auf die des Systems – die gewählte wiederherstellen
    crate::i18n::set(Some(lang));
    r
}

/// PDF mit einer Seite je Blatt: das SVG über alle Blätter wird einmal eingebettet und auf jeder
/// Seite passend verschoben gezeigt.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_pages(svg: &str, sheets: &crate::page::Sheets) -> Result<Vec<u8>, String> {
    render_pdf_multi(&[(svg.to_string(), *sheets)])
}

/// Ein PDF aus mehreren Mindmap-Seiten, jede auf ihren Blättern.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_multi(parts: &[(String, crate::page::Sheets)]) -> Result<Vec<u8>, String> {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect as PRect, Ref};
    match parts {
        [] => return Err("nichts zu exportieren".into()),
        [(svg, sheets)] if sheets.count() <= 1 => return render_pdf(svg),
        _ => {}
    }
    let mut alloc = Ref::new(1);
    let catalog = alloc.bump();
    let tree_id = alloc.bump();
    /// (Seite, Inhalt, Name des SVG, Transformation, Seitengröße)
    type PdfPage = (Ref, Ref, String, [f32; 6], (f32, f32));
    let mut pages: Vec<PdfPage> = Vec::new();
    let mut chunks = Vec::new();
    let mut names: Vec<(String, Ref)> = Vec::new();
    for (k, (svg, sheets)) in parts.iter().enumerate() {
        let tree = svg2pdf::usvg::Tree::from_str(svg, &svg_options()).map_err(|e| e.to_string())?;
        let size = tree.size();
        let (chunk, svg_ref) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default()).map_err(|e| format!("{e:?}"))?;
        let mut map = std::collections::HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
        let svg_id = *map.get(&svg_ref).ok_or("SVG fehlt im PDF")?;
        let name = format!("S{}", k + 1);
        names.push((name.clone(), svg_id));
        chunks.push(chunk);
        if sheets.count() <= 1 {
            let (w, h) = (size.width(), size.height());
            pages.push((alloc.bump(), alloc.bump(), name, [w, 0.0, 0.0, h, 0.0, 0.0], (w, h)));
            continue;
        }
        let (pw, ph) = sheets.page;
        let (w, h) = (sheets.cols as f32 * pw, sheets.rows as f32 * ph);
        for r in 0..sheets.rows {
            for c in 0..sheets.cols {
                // PDF zählt von unten: Zeile 0 ist die oberste
                let dy = -((sheets.rows - 1 - r) as f32) * ph;
                pages.push((alloc.bump(), alloc.bump(), name.clone(), [w, 0.0, 0.0, h, -(c as f32) * pw, dy], (pw, ph)));
            }
        }
    }
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree_id);
    pdf.pages(tree_id).kids(pages.iter().map(|p| p.0)).count(pages.len() as i32);
    for (page_id, content_id, name, tf, (pw, ph)) in &pages {
        let svg_id = names.iter().find(|(n, _)| n == name).map(|x| x.1).ok_or("SVG fehlt im PDF")?;
        let mut page = pdf.page(*page_id);
        page.media_box(PRect::new(0.0, 0.0, *pw, *ph));
        page.parent(tree_id);
        page.contents(*content_id);
        page.resources().x_objects().pair(Name(name.as_bytes()), svg_id);
        page.finish();
        let mut content = Content::new();
        content.transform(*tf).x_object(Name(name.as_bytes()));
        pdf.stream(*content_id, &content.finish());
    }
    for chunk in &chunks {
        pdf.extend(chunk);
    }
    Ok(pdf.finish())
}

pub fn render_pdf(svg: &str) -> Result<Vec<u8>, String> {
    let tree = svg2pdf::usvg::Tree::from_str(svg, &svg_options()).map_err(|e| e.to_string())?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions::default()).map_err(|e| format!("{e:?}"))
}

thread_local! {
    /// Name der Systemschrift der Oberfläche, falls geladen
    static UI_FONT: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

impl Mindfrei {
    /// Oberflächenschrift wechseln: `None` = wie Office, sonst eine mitgelieferte Schrift. Gilt sofort.
    pub(crate) fn set_ui_font(&mut self, font: Option<String>) {
        let font = font.and_then(|f| crate::fonts::canonical(&f).map(String::from));
        if font != self.ui_font {
            self.ui_font = font;
            install_fonts(&self.fonts_ctx, self.ui_font.as_deref());
            self.widths.clear();
            self.lines_memo.clear();
            self.sizes.get_mut().clear();
        }
    }

    /// Name der Systemschrift, falls die Oberfläche sie nutzt.
    pub(crate) fn system_ui_font() -> Option<&'static str> {
        UI_FONT.with(|c| c.get())
    }

    /// Name der Systemschrift, falls es sie auf diesem Rechner gibt (auch wenn gerade eine andere gewählt ist).
    pub(crate) fn system_ui_font_available() -> Option<&'static str> {
        #[cfg(not(target_arch = "wasm32"))]
        return crate::ui_font::system_name();
        #[cfg(target_arch = "wasm32")]
        None
    }
}

/// Lädt alle Schriften. `ui`: Oberflächenschrift (`None` = Systemschrift wie Office, sonst mitgelieferte Schrift).
fn install_fonts(ctx: &egui::Context, ui: Option<&str>) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "fira".into(),
        Arc::new(egui::FontData::from_static(FONT_REGULAR)),
    );
    fonts.font_data.insert(
        "fira-semibold".into(),
        Arc::new(egui::FontData::from_static(FONT_BOLD)),
    );
    fonts.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_static(FONT_SYMBOLS)));
    // Fira zuerst, dann Formel- und Sonderzeichen, dann egui (Ubuntu, Emoji)
    if let Some(p) = fonts.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "fira".into());
        p.insert(1, "symbols".into());
    }
    if let Some(p) = fonts.families.get_mut(&FontFamily::Monospace) {
        p.push("symbols".into());
    }
    let mut bold = vec!["fira-semibold".to_string()];
    if let Some(p) = fonts.families.get(&FontFamily::Proportional) {
        bold.extend(p.iter().filter(|f| f.as_str() != "fira").cloned());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), bold.clone());
    // alle mitgelieferten Schriften: je Familie normal und fett, Rückfall auf Fira/Emoji
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, _, regular, boldf) in crate::fonts::FONTS.iter().skip(1) {
        let r = format!("pj:{name}");
        let b = format!("pj:{name}:bold");
        fonts.font_data.insert(r.clone(), Arc::new(egui::FontData::from_static(regular)));
        fonts.font_data.insert(b.clone(), Arc::new(egui::FontData::from_static(boldf)));
        let mut fam = vec![r];
        fam.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(crate::fonts::family_name(name, false).into()), fam);
        let mut famb = vec![b];
        famb.extend(bold.iter().cloned());
        fonts.families.insert(FontFamily::Name(crate::fonts::family_name(name, true).into()), famb);
    }
    // Fira selbst als benannte Familie: Standardschrift der Map (und Vorschau in Auswahllisten)
    fonts.families.insert(FontFamily::Name(crate::fonts::family_name("Fira Sans", false).into()), fallback);
    fonts.families.insert(FontFamily::Name(crate::fonts::family_name("Fira Sans", true).into()), bold);
    UI_FONT.with(|c| c.set(None));
    // Oberfläche: gewählte mitgelieferte Schrift …
    if let Some(name) = ui.and_then(crate::fonts::canonical).filter(|n| *n != crate::fonts::DEFAULT) {
        for (fam, data) in [(FontFamily::Proportional, format!("pj:{name}")), (FontFamily::Name("bold".into()), format!("pj:{name}:bold"))] {
            if let Some(list) = fonts.families.get_mut(&fam) {
                list.insert(0, data);
            }
        }
    }
    // … oder wie Office: Systemschrift (Segoe UI bzw. San Francisco), sonst Fira
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(f) = ui.is_none().then(crate::ui_font::system).flatten() {
        fonts.font_data.insert("ui-system".into(), Arc::new(f.regular));
        fonts.font_data.insert("ui-system-bold".into(), Arc::new(f.bold));
        for (fam, name) in [(FontFamily::Proportional, "ui-system"), (FontFamily::Name("bold".into()), "ui-system-bold")] {
            if let Some(list) = fonts.families.get_mut(&fam) {
                list.insert(0, name.into());
            }
        }
        UI_FONT.with(|c| c.set(Some(f.name)));
    }
    ctx.set_fonts(fonts);
}

fn welcome_map() -> Map {
    let mut m = Map::new("Mindfrei");
    let a = m.add_child(m.root, crate::i18n::tr("Loslegen"));
    for t in [
        crate::i18n::tr("Tab – Unterpunkt anlegen"),
        crate::i18n::tr("Enter – Nachbarpunkt anlegen"),
        crate::i18n::tr("Lostippen, F2 oder Doppelklick – Text ändern"),
        crate::i18n::tr("Leertaste – ein- und ausklappen"),
        crate::i18n::tr("Entf – Punkt löschen"),
    ] {
        m.add_child(a, t);
    }
    let b = m.add_child(m.root, crate::i18n::tr("Dateien"));
    for t in [
        crate::i18n::tr(".mm-Format, kompatibel mit Freeplane und FreeMind"),
        crate::i18n::tr("Export als Markdown, OPML und SVG"),
        &keys("⌘S speichern, ⌘O öffnen"),
    ] {
        m.add_child(b, t);
    }
    let c = m.add_child(m.root, crate::i18n::tr("Ansicht"));
    for t in [
        crate::i18n::tr("Mindmap, logisches Diagramm, Organigramm"),
        crate::i18n::tr("Themen: Papier, Nacht, Klar"),
        &keys("⌘ + Mausrad zoomen, Fläche ziehen verschiebt"),
    ] {
        m.add_child(c, t);
    }
    let d = m.add_child(m.root, crate::i18n::tr("Gestalten"));
    let h = m.add_child(d, crate::i18n::tr("Markierungen in Farbe"));
    m.nodes[h].background = Some("#f7dcdc".into());
    let n = m.add_child(d, crate::i18n::tr("Notizen an jedem Punkt"));
    m.nodes[n].note = crate::i18n::tr("Notizen erscheinen beim Darüberfahren und im Eigenschaften-Feld.").into();
    let l = m.add_child(d, &keys("Links mit ⌘-Klick öffnen"));
    m.nodes[l].link = Some("https://github.com/pjlabsdev/PJmind".into());
    m.add_child(d, crate::i18n::tr("Punkte per Ziehen umhängen"));
    m
}

impl Mindfrei {
    /// Fenster und Rückfragen über der Arbeitsfläche (auch im Zen-Modus).
    fn dialogs(&mut self, ctx: &egui::Context) {
        self.replace_window(ctx);
        self.formula_window(ctx);
        self.table_window(ctx);
        self.recovery_dialog(ctx);
        self.password_dialog(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.auto_update_tick(ctx);
            self.update_window(ctx);
        }
        self.confirm_dialog(ctx);
        self.help_windows(ctx);
        self.tools_window(ctx);
        self.content_windows(ctx);
        self.spell_window(ctx);
        self.crop_window(ctx);
        self.crash_window(ctx);
        self.poll_reminders(ctx);
        chrome::palette(self, ctx);
    }
}

impl eframe::App for Mindfrei {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame_ui(root);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_settings(storage);
    }
}

impl Mindfrei {
    /// Ein ganzes Bild der App (ohne eframe, damit es auch in Tests läuft).
    pub(crate) fn frame_ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            // laufende Eingaben zählen mit: erst übernehmen, dann nach Änderungen fragen
            if !self.commit_document_edits() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            } else if self.s.dirty {
                if self.present.take().is_some() {
                    // Präsentation beenden: Vollbild nur behalten, wenn der Zen-Modus es will
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.request(Pending::Close);
            }
        }
        let title = format!("{}{} – Mindfrei", if self.s.dirty { "● " } else { "" }, self.title_text());
        if self.last_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        let dark = self.ui_dark();
        ribbon::UI_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
        if self.applied_anim != Some(self.animations) {
            let t = if self.animations { 0.083 } else { 0.0 };
            ctx.all_styles_mut(|s| s.animation_time = t);
            self.applied_anim = Some(self.animations);
        }
        if self.style_dirty || self.applied_dark != Some(dark) {
            self.apply_style(ctx);
            self.applied_dark = Some(dark);
            self.applied_anim = None;
            self.style_dirty = false;
        }
        // Das Programm-Icon folgt nur dem System (hell/dunkel), nie der Einstellung der Oberfläche.
        // Ab dem zweiten Bild, damit eframe sein Start-Icon schon gesetzt hat.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let sys_dark = crate::app_icon::system_dark(ctx);
            if self.icon_dark != Some(sys_dark) && ctx.cumulative_frame_nr() > 1 {
                crate::app_icon::set(ctx, sys_dark);
                self.icon_dark = Some(sys_dark);
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Q)) {
            self.palette = Some(String::new());
            self.keytips.clear();
            // das „q“, das manche Systeme zusätzlich als Text senden, nicht in die Map tippen
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
        }
        if self.palette.is_none() && self.present.is_none() {
            keytips::KeyTips::process(self, ctx);
        } else {
            self.keytips.clear();
        }
        if !self.keytips.active() && self.palette.is_none() && self.present.is_none() && self.backstage.is_none() {
            self.shortcuts(ctx);
        }

        let k = ribbon::Tok::of(self.theme());
        let bg = self.theme().background;
        if self.present.is_some() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg)).show(root, |ui| self.presentation(ui));
            return;
        }
        self.handle_drops(ctx);
        self.backup_tick(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11)) {
            self.run("view.zen");
        }
        if self.zen {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg)).show(root, |ui| match self.view {
                View::Map => self.canvas(ui),
                View::Outline => self.outline_view(ui),
                View::Gantt => self.gantt_view(ui),
                View::Brainstorm => self.brainstorm_view(ui),
                View::Kanban => self.kanban_view(ui),
            });
            // Rückfragen und Fenster auch hier zeigen, sonst blockieren sie unsichtbar die Tasten
            self.dialogs(ctx);
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && self.edit.is_none() {
                self.run("view.zen");
            }
            return;
        }
        chrome::title_bar(self, root);
        if self.backstage.is_some() {
            // Kennwort-Fenster zuerst: es nimmt Esc, bevor die Backstage-Ansicht schließt
            self.password_dialog(ctx);
            backstage::show(self, root);
            self.confirm_dialog(ctx);
            // „Nach Updates suchen“ in den Optionen öffnet sein Fenster auch hier
            #[cfg(not(target_arch = "wasm32"))]
            self.update_window(ctx);
            chrome::window_frame(self, ctx);
            return;
        }
        ribbon::show(self, root);
        chrome::status_bar(self, root);
        if self.show_panel {
            egui::Panel::right("inspector")
                .default_size(280.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(k.window).inner_margin(egui::Margin { left: 6, right: 8, top: 0, bottom: 4 }))
                .show(root, |ui| {
                    egui::Frame::new()
                        .fill(k.card)
                        .stroke(Stroke::new(1.0, k.border))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                        });
                });
        }
        if self.slides.open {
            egui::Panel::left("slides")
                .default_size(250.0)
                .show_separator_line(false)
                .frame(egui::Frame::new().fill(k.window).inner_margin(egui::Margin { left: 8, right: 6, top: 0, bottom: 4 }))
                .show(root, |ui| {
                    egui::Frame::new()
                        .fill(k.card)
                        .stroke(Stroke::new(1.0, k.border))
                        .corner_radius(10)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_min_height(ui.available_height());
                            self.slide_panel(ui, &k);
                        });
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg))
            .show(root, |ui| match self.view {
                View::Map => self.canvas(ui),
                View::Outline => self.outline_view(ui),
                View::Gantt => self.gantt_view(ui),
                View::Brainstorm => self.brainstorm_view(ui),
                View::Kanban => self.kanban_view(ui),
            });
        self.dialogs(ctx);
        chrome::window_frame(self, ctx);
        // AutoSave: speichert, sobald eine Änderung abgeschlossen ist
        let now = ctx.input(|i| i.time);
        // nicht während einer Rückfrage und nie über das Original einer wiederhergestellten,
        // noch nicht ausdrücklich gespeicherten Map
        if self.autosave && !self.confirm && !self.allow_close && self.recovery.is_none() && self.recovery_file.is_none()
            && self.s.dirty && self.s.path.is_some() && self.edit.is_none() && self.board.edit.is_none() && self.board.new_col.is_none()
            && self.page_rename.is_none() && self.tb_edit.is_none() && !self.panel_snapshot && self.drag_node.is_none()
            && now >= self.autosave_pause_until && !self.save(false) {
            // Schreibfehler: nicht in jedem Bild erneut versuchen
            self.autosave_pause_until = now + 30.0;
        }
    }

    fn save_settings(&mut self, storage: &mut dyn eframe::Storage) {
        let s = Settings {
            theme: self.theme,
            layout: None,
            recent: self.recent.clone(),
            last_file: self.s.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            ribbon_collapsed: self.ribbon_collapsed,
            autosave: self.autosave,
            last_light: self.last_light,
            ui_mode: self.ui_mode,
            canvas_mode: self.canvas_mode,
            minimap: self.minimap,
            author: Some(self.author.clone()),
            auto_update: self.auto_update,
            mini_toolbar: self.mini_toolbar,
            language: None,
            ui_language: self.language.clone(),
            fit_on_open: self.fit_on_open,
            animations: self.animations,
            marquee_select: self.marquee_select,
            backup_secs: self.backup_secs,
            default_font: self.default_font.clone(),
            ui_font: self.ui_font.clone(),
            last_update_check: self.last_update_check,
            free_move: self.free_move,
            custom_keys: self.custom_keys.clone(),
            outline_narrow: self.outline_narrow,
            spell_check: self.spell_check,
            spell_lang: self.spell_lang.clone(),
            designs: self.designs.clone(),
        };
        eframe::set_value(storage, eframe::APP_KEY, &s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_on_words() {
        let w = |s: &str| s.chars().count() as f32 * 10.0;
        let l = draw::wrap_text("eins zwei drei vier", 95.0, &w);
        assert_eq!(l, vec!["eins zwei", "drei vier"]);
        let l = draw::wrap_text("a\nb", 1000.0, &w);
        assert_eq!(l, vec!["a", "b"]);
    }

    /// Der schnelle Umbruch (Wortbreiten schätzen, nur nahe der Grenze genau messen) bricht mit
    /// der echten Schrift genau wie das Messen jedes Zeilenanfangs.
    #[test]
    fn fast_wrap_matches_exact_wrap() {
        fn exact(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
            let mut out = Vec::new();
            for para in text.split('\n') {
                let mut line = String::new();
                for word in para.split(' ') {
                    let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                    if !line.is_empty() && width(&cand) > max {
                        out.push(std::mem::take(&mut line));
                        line = word.to_string();
                    } else {
                        line = cand;
                    }
                }
                out.push(line);
            }
            out
        }
        let app = super::headless::app(Map::new("x"));
        let ctx = app.ctx.clone().expect("ctx");
        let words = ["Blatt", "mit", "längerem", "Text,", "der", "umbricht", "WWW", "iii", "Äpfel", "Übergröße", "AV", "To", "fi", "", "Kostenvoranschlag", "a", "Rückmeldung", "einholen", "1.2.3", "–", "Ziele"];
        let mut n = 0;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter();
            for seed in 0..300u32 {
                let k = 3 + (seed as usize * 7) % 9;
                let text: Vec<&str> = (0..k).map(|i| words[(seed as usize * 13 + i * 5 + i * i) % words.len()]).collect();
                let text = text.join(" ");
                let (size, bold) = ([11.0, 13.0, 15.0, 18.0][seed as usize % 4], seed % 3 == 0);
                let w = |s: &str| app.widths.width_in(painter, None, s, size, bold);
                for max in [60.0, 95.0, 120.0, 160.0, 200.0, 240.0] {
                    assert_eq!(draw::wrap_text(&text, max, &w), exact(&text, max, &w), "{text:?} bei {max}");
                    n += 1;
                }
            }
        });
        out.textures_delta.clear();
        assert_eq!(n, 1800);
    }

    /// Sichtprüfung: `MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_layouts`
    #[test]
    fn render_layouts() {
        let theme = crate::theme::themes().into_iter().next().expect("Thema");
        for kind in crate::model::LayoutKind::ALL {
            let mut m = crate::model::Map::new("Projekt");
            for (i, t) in ["Planung", "Umsetzung", "Prüfung", "Abschluss", "Risiken", "Team"].iter().enumerate() {
                let b = m.add_child(m.root, t);
                m.nodes[b].side = if i % 2 == 0 { crate::model::Side::Right } else { crate::model::Side::Left };
                for j in 0..(1 + i % 3) {
                    let c = m.add_child(b, &format!("{t} {}", j + 1));
                    if j == 0 && i % 2 == 0 {
                        m.add_child(c, "Detail");
                    }
                }
            }
            m.style.layout = kind;
            let svg = draw::standalone_svg(&m, &theme, &draw::NoImages);
            assert!(svg.starts_with("<svg"));
            if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
                let png = render_png(&svg).expect("PNG");
                std::fs::write(format!("{dir}/{}.png", kind.id()), png).expect("schreiben");
            }
        }
    }

    /// Formeln, Tabellen, Cliparts und eingebettete Bilder in Bildschirm- und SVG-Ausgabe
    #[test]
    fn render_content() {
        let theme = crate::theme::themes().into_iter().next().expect("Thema");
        let mut s = crate::engine::Session::new(crate::model::Map::new("Inhalte"));
        let r = s.map.root;
        let a = s.map.add_child(r, "Formel");
        s.execute("node.formula", serde_json::json!({"id": a, "tex": "\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}"})).expect("Formel");
        let b = s.map.add_child(r, "Tabelle");
        s.execute("node.table", serde_json::json!({"id": b, "csv": "Monat;Umsatz;Ziel\nJänner;12.400;12.000\nFebruar;9.800;12.000"})).expect("Tabelle");
        let c = s.map.add_child(r, "Cliparts");
        for (i, (name, _)) in crate::media::CLIPARTS.iter().enumerate() {
            let k = s.map.add_child(c, name);
            s.execute("node.clipart", serde_json::json!({"id": k, "name": name})).expect("Clipart");
            if i > 40 {
                break;
            }
        }
        let img = image::RgbImage::from_fn(64, 40, |x, y| image::Rgb([(x * 4) as u8, (y * 6) as u8, 160]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
        let d = s.map.add_child(r, "Bild");
        s.map.nodes[d].image = Some(crate::media::embed_bytes(&buf.into_inner()).expect("einbetten"));
        let f = s.map.add_child(r, "");
        s.execute("node.formula", serde_json::json!({"id": f, "tex": "\\sqrt{a^2+b^2}"})).expect("Formel");
        s.map.style.layout = crate::model::LayoutKind::Logic;
        let images = draw::ImageCache::default();
        let svg = draw::standalone_svg(&s.map, &theme, &images);
        assert!(svg.contains("data:image/png;base64,"), "eingebettetes Bild im SVG");
        assert!(svg.contains("Jänner") && svg.contains("∑"));
        if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
            std::fs::write(format!("{dir}/inhalte.png"), render_png(&svg).expect("PNG")).expect("schreiben");
        }
    }

    /// Designvorlagen wie EdrawMind: jedes Design zeichnet Mitte, Hauptäste und Unterpunkte in
    /// seinen Farben. Sichtprüfung: `MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_designs`
    #[test]
    fn render_designs() {
        for d in mindfrei_core::edraw::designs() {
            let mut s = crate::engine::Session::new(crate::model::Map::new("Hauptidee"));
            let r = s.map.root;
            for (i, t) in ["Planung", "Umsetzung", "Prüfung", "Abschluss"].iter().enumerate() {
                let b = s.map.add_child(r, t);
                s.map.nodes[b].side = if i < 2 { crate::model::Side::Right } else { crate::model::Side::Left };
                for j in 0..2 {
                    let c = s.map.add_child(b, &format!("Punkt {}", j + 1));
                    if i == 0 && j == 0 {
                        s.map.add_child(c, "Detail");
                    }
                }
            }
            s.execute("style.design", serde_json::json!({"name": d.name})).expect("Design");
            assert_eq!(s.map.style.design, Some(d.id));
            let (dd, pal) = draw::design_of(&s.map).expect("Design der Map");
            let theme = dd.theme(pal);
            let svg = draw::standalone_svg(&s.map, &theme, &draw::NoImages);
            // Hintergrund des Designs
            assert!(svg.contains(&crate::theme::to_hex(theme.background)), "{}: Hintergrund", d.name);
            if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
                let png = render_png(&svg).expect("PNG");
                std::fs::write(format!("{dir}/design-{:03}-{}.png", d.id, d.name.replace(' ', "_")), png).expect("schreiben");
            }
        }
    }

    /// Vergleich mit den Vorschaubildern von EdrawMind: `MINDFREI_THUMB_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_thumbs`
    #[test]
    fn render_thumbs() {
        let Ok(dir) = std::env::var("MINDFREI_THUMB_DIR") else { return };
        for d in mindfrei_core::edraw::designs() {
            let mut s = crate::engine::Session::new(crate::model::Map::new("Hauptthema"));
            let r = s.map.root;
            let a = s.map.add_child(r, "Thema");
            for _ in 0..2 {
                s.map.add_child(a, "Unterthema");
            }
            s.map.nodes[a].summary = Some("Zusammenf.".into());
            let m = s.map.add_child(r, "Thema");
            s.map.nodes[m].callout = Some("Callout".into());
            let c = s.map.add_child(r, "Thema");
            s.map.nodes[c].boundary = Some(String::new());
            for _ in 0..2 {
                s.map.add_child(c, "Unterthema");
            }
            s.execute("style.design", serde_json::json!({"name": d.name})).expect("Design");
            s.map.style.layout = crate::model::LayoutKind::Logic;
            let (dd, pal) = draw::design_of(&s.map).expect("Design der Map");
            let theme = dd.theme(pal);
            let svg = draw::standalone_svg(&s.map, &theme, &draw::NoImages);
            std::fs::write(format!("{dir}/{}.png", d.id), render_png(&svg).expect("PNG")).expect("schreiben");
        }
    }

    /// Sichtprüfung einer Datei: `MINDFREI_RENDER_FILE=x.emmx MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_file`
    #[test]
    fn render_file() {
        let (Ok(file), Ok(dir)) = (std::env::var("MINDFREI_RENDER_FILE"), std::env::var("MINDFREI_RENDER_DIR")) else { return };
        let theme = crate::theme::themes().into_iter().next().expect("Thema");
        let s = crate::engine::Session::open(&file).expect("öffnen");
        let images = draw::ImageCache::default();
        let mut m = s.map.clone();
        for p in 0..m.page_count() {
            m.switch_page(p).expect("Seite");
            let svg = draw::standalone_svg(&m, &theme, &images);
            std::fs::write(format!("{dir}/datei-{p}.png"), render_png(&svg).expect("PNG")).expect("schreiben");
        }
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("NISG 2026 / Lactosan"), "NISG 2026 Lactosan");
        assert_eq!(sanitize(""), "Mindmap");
    }
    #[test]
    fn canvas_mode_separate_from_ui() {
        // ältere Einstellungen ohne Feld: Arbeitsfläche hell, Oberfläche unverändert
        let s: Settings = serde_json::from_str(r#"{"ui_mode":"Dark"}"#).unwrap_or_default();
        assert!(s.ui_mode == UiMode::Dark && s.canvas_mode == CanvasMode::Light);
        let j = serde_json::to_string(&Settings { canvas_mode: CanvasMode::FollowUi, ..Settings::default() }).unwrap_or_default();
        let back: Settings = serde_json::from_str(&j).unwrap_or_default();
        assert!(back.canvas_mode == CanvasMode::FollowUi);
    }
}

/// Prüfungen, die die Oberfläche ohne Fenster brauchen: Export, Layout mit gemessenen Texten.
/// Zeilen je Punkt, geteilt mit dem Zwischenspeicher des Umbruchs (keine Kopie je Bild).
type Lines = std::collections::HashMap<NodeId, Rc<Vec<String>>>;

/// Umbruch eines Punkts und wovon er abhängt.
struct LineMemo {
    text: String,
    font: Option<&'static str>,
    size: u32,
    bold: bool,
    wrap: u32,
    lines: Rc<Vec<String>>,
}
use std::rc::Rc;

/// Zwischengespeicherte Anordnung mit dem Stand, aus dem sie entstand.
struct LayoutCache {
    map: Map,
    edit: Option<(NodeId, String)>,
    root: NodeId,
    view_root: Option<NodeId>,
    ppp: f32,
    images: usize,
    lines: Rc<Lines>,
    layout: Rc<Layout>,
    /// Zeit der letzten Änderung (egui-Zeit in Sekunden)
    changed_at: f64,
}

/// Gemessene Größe eines Punkts: Tiefe und Zeilen, für die sie gilt, und die Größe.
type SizeMemo = (usize, Rc<Vec<String>>, (f32, f32));

/// So lange Ruhe (Sekunden), bevor vorläufig geführte Linien genau geführt werden.
const QUIET_ROUTING: f64 = 0.25;

#[cfg(test)]
mod headless {
    use super::*;

    pub(super) fn app(map: Map) -> Mindfrei {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        app.s = Session::new(map);
        app
    }

    #[test]
    fn failed_open_after_discard_keeps_unsaved_changes() {
        let mut app = app(Map::new("Vorher"));
        let root = app.s.map.root;
        app.start_edit(root, false, Some("Noch nicht gespeichert".into()));
        let missing = std::env::temp_dir().join(format!("mindfrei-missing-{}.mm", std::process::id()));
        app.request(Pending::OpenPath(missing.to_string_lossy().into_owned()));
        assert!(app.confirm);
        app.resolve_confirmation(Decision::Discard);
        assert!(app.s.dirty && !app.confirm && !app.allow_close);
        assert_eq!(app.s.map.nodes[root].text, "Noch nicht gespeichert");
        // eine zweite Rückfrage ersetzt die offene nicht
        app.request(Pending::Close);
        app.request(Pending::Template(0));
        assert!(app.confirm && app.pending == Pending::Close);
        app.resolve_confirmation(Decision::Cancel);
        assert!(app.s.dirty && !app.allow_close && app.pending == Pending::None);
    }

    #[test]
    fn failed_save_keeps_dialog_until_retry_and_saves_current_edits() {
        let dir = std::env::temp_dir().join(format!("mindfrei-retry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("neu").join("Plan.mm");
        let mut map = Map::new("Plan");
        let col = map.add_child(map.root, "Planung");
        let card = map.add_child(col, "Alt");
        let mut app = app(map);
        app.s.path = Some(path.clone());
        app.board.edit = Some((card, "Neue Karte".into(), false));
        app.page_rename = Some((0, "Zeitplan".into()));
        app.request(Pending::Close);
        app.resolve_confirmation(Decision::Accept);
        assert!(app.confirm && app.pending == Pending::Close && app.dialog_error.is_some());
        assert!(!app.allow_close && app.s.dirty && !path.exists());
        std::fs::create_dir(dir.join("neu")).unwrap();
        app.resolve_confirmation(Decision::Accept);
        assert!(app.allow_close && !app.s.dirty && !app.confirm && app.dialog_error.is_none());
        let saved = Session::open(&path).unwrap();
        assert!(saved.map.nodes.iter().any(|n| n.alive && n.text == "Neue Karte"));
        assert_eq!(saved.map.title_of_page(), "Zeitplan");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restart_commits_live_edits_and_preserves_recovered_original() {
        let dir = std::env::temp_dir().join(format!("mindfrei-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let orig = dir.join("Original.mm");
        let backup = dir.join("Sicherung.mm");
        let mut a = app(Map::new("Alt"));
        a.s.save_to(orig.clone()).unwrap();
        a.start_edit(a.s.map.root, false, Some("Neu".into()));
        assert!(!a.s.dirty);
        assert!(a.keep_changes_for_restart());
        assert_eq!(Session::open(&orig).unwrap().map.nodes[0].text, "Neu");
        // wiederhergestellt, aber noch nicht gespeichert: das Original bleibt unberührt
        a.recovery_file = Some(backup.clone());
        std::fs::write(backup.with_extension("txt"), orig.to_string_lossy().as_bytes()).unwrap();
        a.page_rename = Some((0, "Wiederhergestellt".into()));
        assert!(a.keep_changes_for_restart());
        assert!(a.s.dirty);
        assert_eq!(Session::open(&orig).unwrap().map.title_of_page(), "Seite 1");
        assert_eq!(Session::open(&backup).unwrap().map.title_of_page(), "Wiederhergestellt");
        assert_eq!(std::fs::read_to_string(backup.with_extension("txt")).unwrap(), orig.to_string_lossy());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recovery_preserves_backup_until_successful_save() {
        let dir = std::env::temp_dir().join(format!("mindfrei-recovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let mm = dir.join("Sicherung.mm");
        let orig = dir.join("Original.mm");
        let meta = mm.with_extension("txt");
        std::fs::write(&mm, "<defekt>").unwrap();
        std::fs::write(&meta, orig.to_string_lossy().as_bytes()).unwrap();
        let mut app = app(Map::new("Unverändert"));
        app.recovery = Some(orig.to_string_lossy().into_owned());
        app.recovery_file = Some(mm.clone());
        // unlesbare Sicherung: Fehler zeigen, nichts löschen
        app.resolve_recovery(Decision::Accept);
        assert!(app.recovery.is_some() && app.dialog_error.is_some());
        assert_eq!(app.s.map.nodes[app.s.map.root].text, "Unverändert");
        assert!(mm.exists() && meta.exists());
        app.resolve_recovery(Decision::Cancel);
        assert!(mm.exists() && meta.exists());
        app.recovery = Some(orig.to_string_lossy().into_owned());
        app.recovery_file = Some(mm.clone());
        Session::new(Map::new("Gerettet")).save_to(mm.clone()).unwrap();
        app.resolve_recovery(Decision::Accept);
        assert!(app.s.dirty && app.recovery.is_none() && app.recovery_file.is_some());
        assert!(mm.exists() && meta.exists() && !orig.exists());
        assert!(app.save(false));
        assert!(!mm.exists() && !meta.exists() && app.recovery_file.is_none());
        let saved = Session::open(orig).unwrap();
        assert_eq!(saved.map.nodes[saved.map.root].text, "Gerettet");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fast_drag_stops_before_root_and_undo_restores_position() {
        let mut map = Map::new("Mitte");
        let id = map.add_child(map.root, "Start");
        map.nodes[id].free = Some((-260.0, 0.0));
        let mut a = app(map);
        a.fit_next = false;
        a.zoom = 1.25;
        a.pan = Vec2::ZERO;
        let ctx = a.ctx.clone().unwrap();
        let frame = |a: &mut Mindfrei, events| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
            ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
        };
        frame(&mut a, vec![]);
        let layout = a.last_layout.as_ref().unwrap();
        let original = layout.get(id).unwrap().rect;
        let (x, y) = original.center();
        let start = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
        let end = start + vec2(650.0, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(&mut a, vec![egui::Event::PointerMoved(start), button(start, true)]);
        frame(&mut a, vec![egui::Event::PointerMoved(end)]);
        frame(&mut a, vec![button(end, false)]);
        frame(&mut a, vec![]);
        let result = a.last_layout.as_ref().unwrap();
        let moved = result.get(id).unwrap().rect;
        assert!(moved.x > original.x);
        assert!((result.get(a.s.map.root).unwrap().rect.x - moved.right() - 6.0).abs() < 0.01);
        assert_eq!(a.s.undo.len(), 1);
        a.undo();
        assert_eq!(a.s.map.nodes[id].free, Some((-260.0, 0.0)));
    }

    /// Alle Koordinaten der SVG-Elemente (ohne den Hintergrund) und die Größe des Dokuments.
    pub(super) fn coords(svg: &str) -> ((f32, f32), Vec<(f32, f32)>) {
        let num = |s: &str| s.trim().parse::<f32>().unwrap_or(f32::NAN);
        let attr = |tag: &str, k: &str| -> Option<f32> {
            let i = tag.find(&format!(" {k}=\""))? + k.len() + 3;
            let j = tag[i..].find('"')? + i;
            Some(num(&tag[i..j]))
        };
        let head = svg.lines().next().unwrap_or_default();
        let size = (attr(head, "width").unwrap_or(0.0), attr(head, "height").unwrap_or(0.0));
        let mut pts = Vec::new();
        for tag in svg.lines().skip(2) {
            if tag.starts_with("<rect") {
                let (x, y, w, h) = (attr(tag, "x"), attr(tag, "y"), attr(tag, "width"), attr(tag, "height"));
                if let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) {
                    pts.push((x, y));
                    pts.push((x + w, y + h));
                }
            } else if tag.starts_with("<circle") {
                if let (Some(x), Some(y), Some(r)) = (attr(tag, "cx"), attr(tag, "cy"), attr(tag, "r")) {
                    pts.push((x - r, y - r));
                    pts.push((x + r, y + r));
                }
            } else if tag.starts_with("<text") {
                if let (Some(x), Some(y)) = (attr(tag, "x"), attr(tag, "y")) {
                    pts.push((x, y));
                }
            } else if let Some(i) = tag.find(" points=\"").map(|i| i + 9).or_else(|| tag.find(" d=\"").map(|i| i + 4)) {
                let j = tag[i..].find('"').map(|j| j + i).unwrap_or(i);
                let ns: Vec<f32> = tag[i..j]
                    .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                    .filter(|s| !s.is_empty())
                    .map(num)
                    .collect();
                // bei Kurven liegen die Stützpunkte außerhalb – nur Anfangs- und Endpunkt zählen sicher
                if tag.starts_with("<path") && ns.len() == 8 {
                    let [x0, y0, x1, y1, x2, y2, x3, y3] = [ns[0], ns[1], ns[2], ns[3], ns[4], ns[5], ns[6], ns[7]];
                    for k in 0..=20 {
                        let t = k as f32 / 20.0;
                        let u = 1.0 - t;
                        let b = |a: f32, b: f32, c: f32, d: f32| a * u * u * u + 3.0 * b * u * u * t + 3.0 * c * u * t * t + d * t * t * t;
                        pts.push((b(x0, x1, x2, x3), b(y0, y1, y2, y3)));
                    }
                } else {
                    for c in ns.chunks(2) {
                        if let [x, y] = c {
                            pts.push((*x, *y));
                        }
                    }
                }
            }
        }
        (size, pts)
    }

    fn sample_map(layout: LayoutKind) -> Map {
        let mut m = Map::new("Mitte");
        let r = m.root;
        let a = m.add_child(r, "Rechts oben");
        let a1 = m.add_child(a, "Rechts unten tief");
        let b = m.add_child(r, "Links");
        m.nodes[b].side = Side::Left;
        let b1 = m.add_child(b, "Links tief");
        let c = m.add_child(r, "Dritter Ast");
        let c1 = m.add_child(c, "Ganz unten");
        m.nodes[a].boundary = Some("#3366ff".into());
        m.nodes[c].summary = Some("Zusammenfassung".into());
        m.nodes[b].summary = Some("Summe links".into());
        m.nodes[b1].callout = Some("Sprechblase links".into());
        m.nodes[a1].callout = Some("Sprechblase rechts".into());
        m.nodes[c1].callout = Some("Unten".into());
        m.nodes[c].callout = Some("Am Hauptast".into());
        m.nodes[r].callout = Some("An der Mitte\nzweizeilig".into());
        m.arrows.push(crate::model::Arrow { from: a1, to: b1, label: "Beziehung mit langer Beschriftung".into(), color: None, bend: None, look: None });
        m.arrows.push(crate::model::Arrow { from: b1, to: c1, label: String::new(), color: None, bend: None, look: None });
        m.arrows.push(crate::model::Arrow { from: a1, to: c1, label: "kurz".into(), color: None, bend: None, look: None });
        m.style.layout = layout;
        m
    }

    /// Punkte, Sprechblasen und Beschriftungen der Zusammenfassungen dürfen sich nicht überdecken.
    #[test]
    fn callouts_and_summaries_do_not_overlap() {
        for layout in LayoutKind::ALL {
            let mut app = app(sample_map(layout));
            let ctx = app.ctx.clone().expect("ctx");
            let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
            let lines = app.compute_lines(&painter);
            let l = app.make_layout(&painter, &lines, app.s.map.root);
            let mut boxes: Vec<(String, layout::Rect)> = Vec::new();
            for p in &l.placed {
                boxes.push((format!("Punkt {}", app.s.map.nodes[p.id].text), p.rect));
                if let Some(c) = p.callout {
                    boxes.push((format!("Sprechblase an {}", app.s.map.nodes[p.id].text), c));
                }
            }
            for sb in &l.summaries {
                boxes.push((format!("Zusammenfassung an {}", app.s.map.nodes[sb.id].text), sb.label));
            }
            for (i, (na, a)) in boxes.iter().enumerate() {
                for (nb, b) in &boxes[i + 1..] {
                    let hit = a.x < b.right() - 0.5 && b.x < a.right() - 0.5 && a.y < b.bottom() - 0.5 && b.y < a.bottom() - 0.5;
                    assert!(!hit, "{layout:?}: {na} überdeckt {nb}");
                }
            }
        }
    }

    /// 3000 Ebenen: Anordnen, Zeichnen und Export laufen auf dem kleinen Test-Stapel (2 MB) ohne Absturz.
    #[test]
    fn three_thousand_levels() {
        let mut m = Map::new("Mitte");
        let mut id = m.root;
        for i in 0..3000 {
            id = m.add_child(id, &format!("Ebene {i}"));
        }
        m.nodes[id].callout = Some("ganz unten".into());
        if let Some(&c) = m.nodes[m.root].children.first() {
            m.nodes[c].summary = Some("Summe".into());
        }
        let mut app = app(m);
        app.s.map.check_depth().expect("3000 Ebenen erlaubt");
        for layout in [LayoutKind::Mindmap, LayoutKind::OrgChart, LayoutKind::Fishbone] {
            app.s.map.style.layout = layout;
            let svg = app.svg_string(false).expect("svg");
            assert!(svg.matches("<text").count() >= 3000, "{layout:?}");
        }
        let png = render_png(&app.svg_string(false).expect("svg")).expect("png");
        assert!(png.starts_with(b"\x89PNG"));
        // Speichern und wieder öffnen
        let text = crate::mm::write(&app.s.map);
        let back = crate::mm::parse(&text).expect("mm");
        assert_eq!(back.max_depth(), 3000);
        assert!(crate::office::docx(&back).is_ok() && crate::office::xmind(&back).is_ok());
    }

    /// „Keine Farbe“: Themen ohne Füllung, Bild-Export ohne Hintergrundfläche.
    #[test]
    fn no_color_fills_and_background() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "Ast");
        let a1 = m.add_child(a, "Blatt");
        let mut app = app(m);
        let normal = app.svg_string(false).expect("svg");
        assert!(normal.lines().nth(1).is_some_and(|l| l.starts_with("<rect width=\"100%\"")));
        app.s.map.style.background = Some("none".into());
        app.s.map.style.shape = crate::model::Shape::Rounded;
        for id in [app.s.map.root, a, a1] {
            app.s.map.nodes[id].background = Some("none".into());
        }
        let svg = app.svg_string(false).expect("svg");
        assert!(!svg.contains("<rect width=\"100%\""), "kein Hintergrund");
        // jedes Thema nur als Umriss: keine gefüllten Rechtecke mehr
        let filled = svg.lines().filter(|l| l.starts_with("<rect") && !l.contains("fill=\"none\"")).count();
        assert_eq!(filled, 0, "{svg}");
        let png = render_png(&svg).expect("png");
        let img = image::load_from_memory(&png).expect("png lesbar").to_rgba8();
        assert_eq!(img.get_pixel(0, 0)[3], 0, "Ecke durchsichtig");
        let jpg = convert_image(&png, "jpg").expect("jpg");
        let img = image::load_from_memory(&jpg).expect("jpg lesbar").to_rgb8();
        assert!(img.get_pixel(0, 0)[0] > 240, "JPEG auf Weiß");
        // Ast ohne Farbe: Hauptthema ohne Füllung, neutrale Linie
        app.s.map.nodes[a].background = None;
        app.s.map.nodes[a].color = Some("none".into());
        let t = app.view_theme();
        assert_eq!(draw::branch_color(&app.s.map, &t, a1), draw::mix(t.muted, t.text, 0.3));
        assert!(draw::branch_uncolored(&app.s.map, a1));
    }

    /// Menüband bei gegebener Fensterbreite zeichnen (zwei Bilder: messen, dann aufteilen).
    fn ribbon_at(app: &mut Mindfrei, ctx: &egui::Context, width: f32) {
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| ribbon::show(app, ui));
            out.textures_delta.clear();
        }
    }

    /// Gewähltes Papierformat: Blatt auf der Arbeitsfläche umschließt die Map im selben
    /// Seitenverhältnis wie die PDF-Seite; „Unbegrenzt“ zeigt kein Blatt.
    #[test]
    fn paper_sheet_matches_print() {
        let mut app = app(sample_map(LayoutKind::Mindmap));
        let ctx = app.ctx.clone().unwrap();
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let lines = app.compute_lines(&painter);
        let layout = app.make_layout(&painter, &lines, app.s.map.root);
        assert!(app.sheet_for(&painter, &lines, &layout).is_none());
        app.run("paper.A4");
        app.run("paper.portrait");
        let sh = app.sheet_for(&painter, &lines, &layout).expect("Blatt");
        let b = layout.bounds;
        let map = Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h));
        assert!(sh.inner.expand(0.5).contains_rect(map), "Map ragt über den Rand: {map:?} in {:?}", sh.inner);
        // Originalgröße: ein A4-Blatt ist 595 Punkte der Arbeitsfläche breit
        assert_eq!(sh.sheets.scale, 1.0);
        let a4w = 210.0 * crate::page::MM_TO_PT;
        assert!((sh.block.width() - sh.sheets.cols as f32 * a4w).abs() < 0.5);
        let (svg, sheets) = app.svg_paged().unwrap();
        assert_eq!(sheets, sh.sheets);
        let ((pw, ph), _) = coords(&svg);
        assert!((pw - sh.block.width()).abs() < 0.5 && (ph - sh.block.height()).abs() < 0.5, "SVG {pw}×{ph}, Blätter {:?}", sh.block);
        // PDF hat eine Seite je Blatt
        let pdf = render_pdf_pages(&svg, &sheets).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains(&format!("/Count {}", sheets.count())));
        // Maßstab 400 %: dieselbe Map braucht mehrere Seiten, das PDF auch
        app.exec("style.paper", json!({"scale": 400}));
        let (svg4, sheets4) = app.svg_paged().unwrap();
        assert!(sheets4.count() > 1);
        let pdf4 = render_pdf_pages(&svg4, &sheets4).unwrap();
        assert!(String::from_utf8_lossy(&pdf4).contains(&format!("/Count {}", sheets4.count())));
        // Maßstab 50 %: Blatt deckt doppelt so viel Arbeitsfläche
        app.exec("style.paper", json!({"scale": 50}));
        let half = app.sheet_for(&painter, &lines, &layout).unwrap();
        assert!((half.block.width() / half.sheets.cols as f32 - 2.0 * a4w).abs() < 1.0);
        // Kopfzeile landet im PDF-SVG
        app.exec("style.paper", json!({"header": ["{titel}", "", "Seite {seite} von {seiten}"]}));
        let (svg, sheets) = app.svg_paged().unwrap();
        assert!(svg.contains(&format!("Seite 1 von {}", sheets.count())));
        // Schriftkopf: im PDF-SVG mit eingesetzten Platzhaltern, die Map rückt von ihm weg
        app.exec("style.paper", json!({"scale": 100, "titleBlock": {"on": true}}));
        let sh = app.sheet_for(&painter, &lines, &layout).unwrap();
        let (svg, sheets) = app.svg_paged().unwrap();
        assert!(svg.contains("ERSTELLT VON") && svg.contains("A4 hoch") && svg.contains(&format!("1 / {}", sheets.count())));
        if sheets.count() == 1 {
            let ((x, y, w, h), _) = sh.setup.title_block.cells(sh.sheets.page, sh.setup.margin_mm * crate::page::MM_TO_PT);
            let z = sh.sheets.scale;
            let tb = Rect::from_min_size(pos2(sh.sheets.origin.0 + x / z, sh.sheets.origin.1 + y / z), vec2(w, h) / z);
            assert!(!tb.intersects(map), "Schriftkopf {tb:?} über der Map {map:?}");
        }
        app.run("paper.none");
        assert!(app.sheet_for(&painter, &lines, &layout).is_none());
    }

    /// Schriftkopf: Vorlage wählen öffnet das Kontext-Register, ein Feld wird direkt bearbeitet.
    #[test]
    fn title_block_tools_edit_field() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.s = Session::new(Map::new("Mitte"));
        app.run("paper.tb.compact");
        assert!(app.tb_tools && app.ribbon_tab == ribbon::TB_TAB);
        app.start_tb_edit(1);
        app.tb_edit.as_mut().unwrap().value = "pj".into();
        app.commit_tb_edit();
        let tb = crate::page::PageSetup::decode(app.s.map.style.page.as_deref().unwrap()).title_block;
        assert_eq!(tb.fields[1], ("Erstellt von".into(), "pj".into()));
        app.close_title_block();
        assert!(!app.tb_tools && app.ribbon_tab == 2);
    }

    /// Kein Register scrollt quer; jedes passt bei der Standardgröße des Fensters ganz hinein,
    /// bei schmalen Fenstern kommen die übrigen Gruppen hinter „Weitere“.
    /// Oberflächenschrift lässt sich umschalten; die Map bleibt bei ihrer Schrift.
    #[test]
    fn ui_font_switch() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.s = Session::new(Map::new("Mitte"));
        let first = |ctx: &egui::Context| ctx.fonts_mut(|f| f.definitions().families[&FontFamily::Proportional][0].clone());
        app.set_ui_font(Some("lato".into()));
        assert_eq!(app.ui_font.as_deref(), Some("Lato"));
        ribbon_at(&mut app, &ctx, 1360.0);
        assert_eq!(first(&ctx), "pj:Lato");
        // Map-Text weiter in Fira Sans
        assert_eq!(draw::family(false), FontFamily::Name(crate::fonts::family_name(crate::fonts::DEFAULT, false).into()));
        app.set_ui_font(Some("keine Schrift".into()));
        assert_eq!(app.ui_font, None);
        app.set_ui_font(Some("Fira Sans".into()));
        ribbon_at(&mut app, &ctx, 1360.0);
        assert_eq!(first(&ctx), "fira");
    }

    #[test]
    fn ribbon_fits_without_scrolling() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.s = Session::new(Map::new("Mitte"));
        // auch das Kontext-Register „Schriftkopf“
        app.tb_tools = true;
        let name = |tab: usize| ribbon::TABS.get(tab).copied().unwrap_or("Schriftkopf");
        for tab in 0..=ribbon::TB_TAB {
            app.ribbon_tab = tab;
            ribbon::take_too_tall();
            ribbon_at(&mut app, &ctx, 4000.0);
            // kein Inhalt ragt in die Gruppennamen darunter
            let tall = ribbon::take_too_tall();
            assert!(tall.is_empty(), "Register {}: Gruppen zu hoch: {tall:?}", name(tab));
            let w = ribbon::group_widths(&ctx, tab);
            let total: f32 = w.iter().sum();
            eprintln!("Register {}: {:.0} px, Gruppen {:?}", name(tab), total, w.iter().map(|x| x.round() as i32).collect::<Vec<_>>());
            // Standardfenster 1360 px: Rand des Menübands abgezogen, mit Luft für breitere Schriften
            assert!(total <= 1360.0 - 36.0 - 60.0, "Register {} zu breit: {total:.0} px", name(tab));
            assert_eq!(ribbon::overflow_cut(&w, 1360.0 - 36.0), w.len());
            // schmalstes Fenster: vordere Gruppen in der Zeile, der Rest hinter „Weitere“
            let cut = ribbon::overflow_cut(&w, 760.0 - 36.0);
            // passt alles, braucht es kein „Weitere“ (und keinen Platz dafür)
            let all_fit = cut == w.len() && total <= 760.0 - 36.0;
            assert!(all_fit || cut >= 1 && w[..cut].iter().sum::<f32>() <= 760.0 - 36.0 - ribbon::MORE_W || cut == 1);
            ribbon_at(&mut app, &ctx, 760.0);
        }
    }

    /// Dunkles Farbthema auf eigenem hellem Hintergrund (und umgekehrt): Schrift bleibt lesbar.
    #[test]
    fn text_readable_on_custom_background() {
        let lum = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        for (theme, bg) in [(Some("Nacht"), "#fafafa"), (None, "#1e1e24")] {
            let mut m = sample_map(LayoutKind::Mindmap);
            m.style.theme = theme.map(String::from);
            m.style.background = Some(bg.into());
            let app = app(m);
            let t = app.view_theme();
            let contrast = (lum(t.text) - lum(t.background)).abs();
            assert!(contrast > 120.0, "{theme:?} auf {bg}: Schrift {:?}", t.text);
            assert!((lum(t.muted) - lum(t.background)).abs() > 60.0);
        }
    }

    #[test]
    fn export_all_pages_and_engine_renderer() {
        let mut m = Map::new("Erste");
        m.add_child(m.root, "A");
        let mut app = headless::app(m);
        app.s.execute("page.add", json!({"title": "Zweite"})).unwrap();
        app.s.execute("node.addChild", json!({"text": "B"})).unwrap();
        let before = app.s.map.clone();
        let pngs = app.export_pages("png", export::Scope::All).unwrap();
        assert_eq!(pngs.len(), 2);
        assert_eq!(app.s.map, before, "Export darf die Seiten nicht umstellen");
        let pdf = app.export_pages("pdf", export::Scope::All).unwrap();
        assert_eq!(pdf.len(), 1);
        let count = |b: &[u8]| String::from_utf8_lossy(b).matches("/Type /Page\n").count() + String::from_utf8_lossy(b).matches("/Type /Page ").count() + String::from_utf8_lossy(b).matches("/Type /Page/").count();
        assert!(count(&pdf[0]) >= 2 || String::from_utf8_lossy(&pdf[0]).contains("/Count 2"), "zwei PDF-Seiten");
        assert_eq!(app.export_pages("svg", export::Scope::Current).unwrap().len(), 1);
        // derselbe Zeichenkern über den Engine-Befehl (Kommandozeile, MCP)
        register_renderer();
        let dir = std::env::temp_dir().join(format!("mindfrei-render-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("karte.png");
        let r = app.s.execute("file.export", json!({"format": "png", "pages": "all", "path": f.to_string_lossy()})).unwrap();
        assert_eq!(r["paths"].as_array().map(|a| a.len()), Some(2));
        assert!(std::fs::read(dir.join("karte-2.png")).unwrap().starts_with(b"\x89PNG"));
        let svg = app.s.execute("file.export", json!({"format": "svg"})).unwrap();
        assert!(svg["content"].as_str().unwrap().starts_with("<svg"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_keeps_relationship_arcs_inside() {
        for layout in LayoutKind::ALL {
            let mut app = app(sample_map(layout));
            // Bild/SVG und Seite für PDF und Druck
            for paged in [false, true] {
                let svg = app.svg_string(paged).expect("svg");
                if std::env::var("DUMP").is_ok() && !paged {
                    std::fs::write(format!("/tmp/dump_{layout:?}.png"), render_png(&svg).unwrap_or_default()).ok();
                }
                let ((w, h), pts) = coords(&svg);
                assert!(w > 0.0 && h > 0.0);
                for (x, y) in pts {
                    assert!(x >= -0.5 && y >= -0.5 && x <= w + 0.5 && y <= h + 0.5, "{layout:?} (Seite: {paged}): Punkt {x},{y} außerhalb {w}×{h}");
                }
            }
        }
    }

    /// Jedes Zeichen aus den Texten von Oberfläche und Kern (Symbole, Pfeile, Emoji, Marker)
    /// muss eine Glyphe haben, sonst zeichnet egui ein leeres Kästchen.
    #[test]
    fn every_symbol_has_a_glyph() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut chars = std::collections::BTreeSet::new();
        let mut stack = vec![root.join("ui-egui/src"), root.join("core/src")];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    for line in std::fs::read_to_string(&p).unwrap_or_default().lines() {
                        let code = line.trim_start();
                        if code.starts_with("//") {
                            continue;
                        }
                        // nur Zeichen in Zeichenketten und Zeichenliteralen
                        let mut inside = false;
                        for c in code.chars() {
                            match c {
                                '"' | '\'' => inside = !inside,
                                c if inside && !c.is_ascii() && !c.is_control() && c != '\u{fe0f}' && c != '\u{200d}' => {
                                    chars.insert(c);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        assert!(chars.len() > 20, "zu wenige Zeichen gefunden: {chars:?}");
        // was man oft selbst eintippt
        chars.extend("✓✔✗✘★☆→←↑↓↔⇒⚠❤♥☺😀😊👍👎🎉📌📎🔥💡✅❌⭐©®™§°±×÷½¼∞≈≠≤≥√∑∏∫€£¥•…–—„“”‚‘’«»αβγδπΩµ".chars());
        // Chinesisch, Japanisch und Koreanisch kommen aus den Systemschriften (eframe `system_fonts`)
        let cjk = |c: char| matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF);
        chars.retain(|&c| !cjk(c));
        let ctx = egui::Context::default();
        install_fonts(&ctx, None);
        let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
        out.textures_delta.clear();
        let mut missing = Vec::new();
        for fam in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            let id = egui::FontId::new(14.0, fam.clone());
            for &c in &chars {
                if !ctx.fonts_mut(|f| f.has_glyph(&id, c)) {
                    missing.push(format!("{c} U+{:04X} ({fam:?})", c as u32));
                }
            }
        }
        assert!(missing.is_empty(), "{} Zeichen ohne Glyphe:\n{}", missing.len(), missing.join("\n"));
    }
}

#[cfg(test)]
mod perf {
    use super::headless::app;
    use super::*;

    fn frame(app: &mut Mindfrei) {
        let ctx = app.ctx.clone().expect("ctx");
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.canvas(ui));
        out.textures_delta.clear();
    }

    /// Der Zwischenspeicher der Anordnung folgt jeder Änderung, auch direkten Änderungen
    /// ohne Befehl (Eigenschaften-Feld), und dem gerade getippten Text.
    #[test]
    fn layout_cache_follows_changes() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let a1 = m.add_child(a, "A1");
        let mut app = app(m);
        frame(&mut app);
        assert!(app.last_layout.as_ref().and_then(|l| l.get(a1)).is_some());
        // direkt einklappen: A1 verschwindet aus der Anordnung
        app.s.map.nodes[a].folded = true;
        frame(&mut app);
        assert!(app.last_layout.as_ref().and_then(|l| l.get(a1)).is_none());
        app.s.map.nodes[a].folded = false;
        frame(&mut app);
        let before = app.last_layout.as_ref().and_then(|l| l.get(a1)).map(|p| p.rect.w).expect("A1 sichtbar");
        // beim Tippen wächst der Punkt mit
        app.start_edit(a1, false, None);
        if let Some(e) = app.edit.as_mut() {
            e.text = "A1 mit deutlich längerem Text".into();
        }
        frame(&mut app);
        let during = app.last_layout.as_ref().and_then(|l| l.get(a1)).map(|p| p.rect.w).expect("A1 sichtbar");
        assert!(during > before + 40.0, "Punkt wächst beim Tippen: {before} → {during}");
        // Esc: wieder die alte Größe
        app.cancel_edit();
        frame(&mut app);
        let after = app.last_layout.as_ref().and_then(|l| l.get(a1)).map(|p| p.rect.w).expect("A1 sichtbar");
        assert_eq!(after, before);
    }

    fn click(app: &mut Mindfrei, pos: Pos2) {
        let ctx = app.ctx.clone().expect("ctx");
        let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0)));
        let btn = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for events in [vec![egui::Event::PointerMoved(pos)], vec![btn(true)], vec![btn(false)], vec![]] {
            let raw = egui::RawInput { screen_rect: screen, events, ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| app.canvas(ui));
            out.textures_delta.clear();
        }
    }

    /// Klick ins Leere: nichts mehr ausgewählt, Tab legt keinen Punkt an; Klick auf einen Punkt wählt ihn wieder.
    #[test]
    fn click_into_empty_space_clears_selection() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let mut app = app(m);
        app.s.sel = a;
        frame(&mut app);
        frame(&mut app);
        assert!(!app.nothing_selected());
        click(&mut app, pos2(1190.0, 790.0));
        assert!(app.nothing_selected(), "nach dem Klick ins Leere ist nichts ausgewählt");
        let n = app.s.map.nodes.len();
        let ctx = app.ctx.clone().expect("ctx");
        ctx.input_mut(|i| i.events.push(egui::Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }));
        app.shortcuts(&ctx);
        assert_eq!(app.s.map.nodes.len(), n, "Tab ohne Auswahl legt nichts an");
        // Klick auf A wählt A wieder
        let r = app.last_layout.as_ref().and_then(|l| l.get(a)).map(|p| p.rect.center()).expect("A sichtbar");
        let area = app.canvas_rect.expect("Fläche");
        let at = area.center() + app.pan + vec2(r.0, r.1) * app.zoom;
        click(&mut app, at);
        assert_eq!(app.s.sel, a);
        assert!(!app.nothing_selected());
    }

    /// Zeit pro Bild bei einer großen Map (5 520 Punkte). Messung, kein Prüfstein:
    /// `cargo test --release -p mindfrei-ui-egui perf -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn large_map_frame_times() {
        let mut m = Map::new("Mitte");
        let r = m.root;
        for i in 0..20 {
            let a = m.add_child(r, &format!("Hauptast {i} mit etwas Text"));
            for j in 0..25 {
                let b = m.add_child(a, &format!("Unterpunkt {i}.{j} der Map"));
                for k in 0..10 {
                    m.add_child(b, &format!("Blatt {i}.{j}.{k} mit längerem Text, der umbricht"));
                }
            }
        }
        // Beziehungen quer über die Map
        let firsts: Vec<NodeId> = m.nodes[r].children.iter().map(|&a| m.nodes[a].children[0]).collect();
        for w in firsts.windows(2) {
            m.arrows.push(crate::model::Arrow { from: w[0], to: w[1], label: String::new(), color: None, bend: None, look: None });
        }
        let mut app = app(m);
        let ctx = app.ctx.clone().expect("ctx");
        // Uhr der Oberfläche: 60 Bilder je Sekunde, `settle` lässt Ruhe eintreten
        let clock = std::cell::Cell::new(0.0f64);
        let raw = || {
            clock.set(clock.get() + 1.0 / 60.0);
            egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), time: Some(clock.get()), ..Default::default() }
        };
        // eigene, nicht eingebettete Funktion je Schritt, damit callgrind sie trennen kann
        // (`PERF_PHASE=Tippen valgrind --tool=callgrind --collect-atstart=no --toggle-collect=*perf_phase* …`)
        #[inline(never)]
        fn perf_phase(ctx: &egui::Context, raw: egui::RawInput, app: &mut Mindfrei) -> egui::FullOutput {
            ctx.run_ui(raw, |ui| app.canvas(ui))
        }
        let only = std::env::var("PERF_PHASE").ok();
        let frame = |app: &mut Mindfrei, label: &str| {
            let t = std::time::Instant::now();
            let mut out = if only.as_deref().is_none_or(|p| label.starts_with(p)) {
                perf_phase(&ctx, raw(), app)
            } else {
                ctx.run_ui(raw(), |ui| app.canvas(ui))
            };
            out.textures_delta.clear();
            let t1 = t.elapsed();
            ctx.tessellate(out.shapes, 1.0);
            eprintln!("{label}: Aufbau {t1:?}, Zerlegen {:?}", t.elapsed() - t1);
        };
        // nach einer Folge von Änderungen: kurz Ruhe, dann führt ein Bild die Linien genau
        let settle = |app: &mut Mindfrei| {
            clock.set(clock.get() + 0.3);
            frame(app, "Ruhe: Linien genau führen");
        };
        for _ in 0..3 {
            frame(&mut app, "Einlaufen");
        }
        settle(&mut app);
        for _ in 0..4 {
            app.pan += vec2(7.0, 3.0);
            frame(&mut app, "Verschieben (100 %)");
        }
        app.zoom = 0.3;
        for _ in 0..4 {
            app.pan += vec2(7.0, 3.0);
            frame(&mut app, "Verschieben (30 %)");
        }
        app.zoom = 1.0;
        // Linie biegen wie beim Ziehen eines Ziehpunkts: jede Bewegung ändert nur die Biegung
        let leaf = app.s.map.nodes[app.s.map.nodes[app.s.map.nodes[app.s.map.root].children[2]].children[4]].children[3];
        for k in 0..6 {
            app.s.map.nodes[leaf].bend = Some([(20.0 + 4.0 * k as f32, -30.0), (-20.0, 10.0 + 3.0 * k as f32)]);
            frame(&mut app, "Ast biegen");
        }
        settle(&mut app);
        let n = app.s.map.arrows.len();
        for k in 0..6 {
            app.s.map.arrows[n / 2].bend = Some([(60.0 + 5.0 * k as f32, -80.0), (-40.0, 30.0 + 4.0 * k as f32)]);
            frame(&mut app, "Beziehung biegen");
        }
        settle(&mut app);
        let id = app.s.map.nodes[app.s.map.root].children[3];
        app.start_edit(id, false, None);
        for c in "abcd".chars() {
            if let Some(e) = app.edit.as_mut() {
                e.text.push(c);
            }
            frame(&mut app, "Tippen");
        }
        settle(&mut app);
    }
}

#[cfg(test)]
/// Jeder Befehl der Befehlssuche auf einer vollen Map, auch zweimal und rückgängig, in allen Ansichten:
/// nichts darf abstürzen.
mod smoke {
    use super::headless::app;
    use super::*;

    fn full(app: &mut Mindfrei, w: f32) {
        let ctx = app.ctx.clone().expect("ctx");
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    }

    fn sample() -> Map {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "Ast A mit etwas längerem Text");
        let b = m.add_child(m.root, "Ast B");
        let a1 = m.add_child(a, "A1");
        let a2 = m.add_child(a, "A2");
        let b1 = m.add_child(b, "B1");
        m.add_child(b1, "B1a");
        m.nodes[a1].callout = Some("Sprechblase".into());
        m.nodes[a].summary = Some("Zusammenfassung".into());
        m.nodes[b].boundary = Some("#d8e7f8".into());
        m.nodes[a2].bend = Some([(30.0, -40.0), (-20.0, 10.0)]);
        m.nodes[b1].set_attr("Start", Some("2026-01-05"));
        m.nodes[b1].set_attr("Ende", Some("2026-02-05"));
        m.nodes[a2].icons.push("full-1".into());
        m.arrows.push(crate::model::Arrow { from: a1, to: b1, label: "hängt ab".into(), color: None, bend: None, look: None });
        m.arrows.push(crate::model::Arrow { from: b1, to: a1, label: String::new(), color: None, bend: Some([(10.0, 80.0), (-60.0, 5.0)]), look: None });
        m
    }

    /// Word-Befehle: Format kopieren/einfügen, Ausrichtung umschalten, Schrift um 1 pt.
    #[test]
    fn word_style_commands() {
        let mut app = app(sample());
        full(&mut app, 1360.0);
        let (a1, b1) = (3, 5);
        app.s.sel = a1;
        app.exec_sel("node.font", json!({"bold": true, "color": "#112233"}));
        app.run("format.copy");
        app.s.sel = b1;
        app.run("format.paste");
        assert!(app.s.map.nodes[b1].bold);
        assert_eq!(app.s.map.nodes[b1].text_color.as_deref(), Some("#112233"));
        app.run("align.center");
        assert_eq!(app.s.map.nodes[b1].align.as_deref(), Some("center"));
        app.run("align.center");
        assert_eq!(app.s.map.nodes[b1].align, None, "zweimal: wieder automatisch");
        let pt = |app: &Mindfrei| crate::model::base_font_size(app.s.map.depth(b1)) * app.s.map.nodes[b1].font_scale.unwrap_or(1.0);
        let before = pt(&app);
        app.run("font.biggerPt");
        assert!((pt(&app) - before - 1.0).abs() < 0.01);
        app.run("format.clearChar");
        assert!(!app.s.map.nodes[b1].bold);
        full(&mut app, 1360.0);
    }

    #[test]
    fn every_command_every_view() {
        let skip = ["file.open", "file.save", "file.saveAs", "file.import", "file.print", "help.update", "node.imagePick", "node.attach", "file.embedImages", "file.merge", "file.mergePages", "file.importFolder", "style.bgImage"];
        let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !skip.contains(id) && !id.starts_with("file.export")).collect();
        let mut failed = Vec::new();
        for (k, id) in ids.iter().enumerate() {
            let mut app = app(sample());
            full(&mut app, 1360.0);
            // Auswahl wechselt: mal zentrales Thema, mal tiefer Punkt
            app.s.sel = [app.s.map.root, 1, 3, 5][k % 4];
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                app.run(id);
                for _ in 0..3 { full(&mut app, 1360.0); }
                full(&mut app, 760.0);
                app.run(id);
                full(&mut app, 1360.0);
                app.run("edit.undo");
                full(&mut app, 1360.0);
                let views: &[&str] = if k % 5 == 0 { &["view.outline", "view.gantt", "view.brainstorm", "view.kanban", "view.map"] } else { &[] };
                for v in views {
                    app.run(v);
                    full(&mut app, 1360.0);
                }
            }));
            if r.is_err() {
                failed.push(*id);
            }
        }
        assert!(failed.is_empty(), "Absturz bei: {failed:?}");
    }
}
