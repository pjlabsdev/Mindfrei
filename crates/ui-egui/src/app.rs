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
use views::GanttShow;

mod auto_fix;
mod waypoints;
mod backstage;
mod chrome;
mod clicks;
mod data_ui;
mod link_back;
mod paste_button;
#[cfg(not(target_arch = "wasm32"))]
mod screenshot;
mod scrolling;
mod date_field;
mod date_picker;
mod devmode;
mod dialog;
mod extras;
pub mod draw;
#[cfg(not(target_arch = "wasm32"))]
pub use extras::install_crash_log;
pub use draw::{branch_color, family, font_size, wrap_text};
mod icons;
#[cfg(test)]
mod i18n_check;
mod keytips;
mod manual;
mod objects;
mod protect;
mod quick;
mod details;
mod ribbon;
mod tools;
mod macros_ui;
#[cfg(not(target_arch = "wasm32"))]
mod print_ui;
mod table_ui;
mod look_ui;
mod content_ui;
mod colors_ui;
mod spell_ui;
mod review_ui;
mod speech_ui;
mod shared_look;
mod side;
mod sheet_insert;
mod sheet_ui;
mod page_tools;
mod pane_auto;
mod image_ui;
mod slides_ui;
mod views;
#[cfg(not(target_arch = "wasm32"))]
mod updates;
mod undo_view;
mod progress;
mod accent;
mod syslook;
use focus_shown::Follow as _;
use syslook::{gate, Gate, Gated as _, Tips as _};
mod notify;
mod notice;
mod spoken;
mod menubar;
use ribbon::MARKERS;

mod settings;
mod band_draft;
mod behaviour;
mod clipboard_ui;
#[cfg(not(target_arch = "wasm32"))]
mod settings_io;
use behaviour::Behaviour;
mod standards;
mod startup;
mod commands;
mod commands_view;
mod gates;
mod group;
mod files;
mod places;
#[cfg(test)]
mod saving_tests;
mod recent;
mod risky;
mod returning;
mod recent_icons;
mod statusline;
mod sweep;
mod eyedropper;
mod personal_ui;
mod synonyms_ui;
#[cfg(not(target_arch = "wasm32"))]
mod pdf_tags;
#[cfg(not(target_arch = "wasm32"))]
mod drag_out;
mod output;
mod own_designs;
mod edit_menu;
mod key_menu;
mod editing;
mod exact;
mod feel;
mod glimpse;
mod in_turn;
mod notch;
mod shortcuts;
mod inspector;
mod measure;
mod bend_drag;
mod drag_group;
mod drags;
mod drops;
mod canvas;
mod still;
mod confirm;
mod merging;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod mail;
#[cfg(not(target_arch = "wasm32"))]
mod outside;
#[cfg(not(target_arch = "wasm32"))]
mod one_program;
#[cfg(not(target_arch = "wasm32"))]
mod open_files;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod settings_file;
#[cfg(not(target_arch = "wasm32"))]
mod windows;
#[cfg(not(target_arch = "wasm32"))]
pub use one_program::handed_over;
#[cfg(not(target_arch = "wasm32"))]
pub use open_files::listen_for_files;
#[cfg(not(target_arch = "wasm32"))]
pub use windows::{window, Windows};
mod render;
mod welcome;
mod writing;
mod focus_shown;
mod fonts_rt;
mod label_edit;
mod frame;
mod view_keys;
mod zoom;
mod motion;
pub(crate) use settings::*;
use inspector::*;
use measure::*;
pub use render::*;

#[cfg(target_os = "macos")]
const CMD: &str = "Cmd+";
#[cfg(not(target_os = "macos"))]
const CMD: &str = "Strg+";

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
    /// die fremde Fassung mit der eigenen zusammenführen (nur beim Konflikt mit der Datei)
    Merge,
}

#[derive(PartialEq, Debug)]
enum Pending {
    None,
    Open,
    OpenPath(String),
    Close,
    Template(usize),
    /// eigene Vorlage mit diesem Namen
    Own(String),
    Import,
}

/// Antwort eines Fensters auf den Wunsch, es zu schließen.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Leaving {
    #[default]
    No,
    /// fragt nach oder hat eine Eingabe offen
    Stays,
    Goes,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UiMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Hell oder dunkel, wie es das System unter Linux nennt; `None` = anderswo oder unbekannt.
pub(crate) fn system_says_dark() -> Option<bool> {
    feel::now().dark
}

/// Ein Feld des Schriftkopfs in Bearbeitung (Bezeichnung so, wie sie angezeigt wird).
struct TbEdit {
    field: usize,
    label: String,
    value: String,
    focus: bool,
    /// begann mit einem getippten Zeichen: Die Schreibmarke steht dahinter
    typed: bool,
}

/// Blätter um die Map, wenn ein Papierformat für die Arbeitsfläche gewählt ist (Weltkoordinaten).
struct Sheet {
    setup: crate::page::PageSetup,
    sheets: crate::page::Sheets,
    /// alle Blätter zusammen
    block: Rect,
    /// innerhalb des äußeren Rands
    inner: Rect,
    /// Lage des fixierten Blatts eben erst festgehalten: in die Map übernehmen
    new_pin: bool,
}

/// Hell/Dunkel der Arbeitsfläche (Papier), unabhängig von der Oberfläche: so lässt sich
/// die Druckansicht prüfen, während Menüband und Fenster dunkel bleiben. Gilt für Mindmaps ohne
/// Designvorlage; eine Vorlage sieht immer gleich aus.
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
    /// einstellbares Verhalten (Datei › Optionen)
    beh: Behaviour,
    /// Beobachtung für das Protokoll des Entwicklermodus
    dev: devmode::DevMode,
    /// Symbolleiste für den Schnellzugriff und ihr Fenster „Weitere Befehle“
    quick: quick::QuickAccess,
    quick_dlg: Option<quick::Editor>,
    /// dieselbe Auswahl auf der Seite Datei › Einstellungen
    quick_page: quick::Editor,
    /// Detail-Dialog einer Menübandgruppe (kleiner Pfeil rechts unten)
    details: Option<details::Details>,
    /// Drucker und laufender Druckauftrag
    #[cfg(not(target_arch = "wasm32"))]
    printing: print_ui::PrintUi,
    /// Fenster und Liste der Makros
    macros: macros_ui::MacroUi,
    /// mehrzeiliger fremder Text wartet auf die Rückfrage „Text einfügen“
    paste_ask: Option<String>,
    last_copy: String,
    /// Austausch mit der Zwischenablage des Systems
    clip: clipboard_ui::ClipState,
    glimpse: glimpse::Glimpse,
    /// gelesene Einstellungsdatei, wartet auf Bestätigung
    #[cfg(not(target_arch = "wasm32"))]
    settings_import: Option<settings_io::Incoming>,
    /// Ergebnis des letzten Exports oder Imports der Einstellungen, für die Einstellungsseite
    settings_note: String,
    images: draw::ImageCache,
    painter_from: Option<extras::selection::FormatOf>,
    painter_sticky: bool,
    /// „Format kopieren“ (⇧⌘C): Quelle für „Format einfügen“ (⇧⌘V)
    format_clip: Option<extras::selection::FormatOf>,
    /// Seite und Punkt, dessen Link gerade ein Ziel sucht; bleibt beim Blättern
    link_pick: Option<(usize, NodeId)>,
    zen: bool,
    minimap: bool,
    canvas_rect: Option<Rect>,
    /// „Bild auf/ab“: So weit rollt die gezeigte Ansicht im nächsten Bild.
    page_scroll: f32,
    last_backup: f64,
    backup_written: bool,
    recovery: Option<String>,
    author: String,
    ctx_world: (f32, f32),
    /// Rechtsklick-Menü mit der Tastatur öffnen (Menütaste, Umschalt+F10)
    menu_key: bool,
    /// Ecke dieses Menüs; `None`, wenn es mit der Maus geöffnet ist
    menu_at: Option<Pos2>,
    ctx_on_node: bool,
    /// Rechtsklick traf eine Beziehung (sie ist dann ausgewählt)
    ctx_on_arrow: bool,
    multi: std::collections::HashSet<NodeId>,
    tools: tools::Tools,
    content: content_ui::Content,
    keytips: keytips::KeyTips,
    pending_copy: Option<String>,
    edit: Option<Edit>,
    /// Eben angelegter Punkt und der, von dem aus er entstand: Wer nichts schreibt, landet wieder dort.
    born: Option<(NodeId, NodeId)>,
    /// Zusammenfassung oder Callout, dessen Text gerade in der Map bearbeitet wird
    label_edit: Option<label_edit::LabelEdit>,
    pan: Vec2,
    zoom: f32,
    /// weitere Fenster zeigen dieselbe Mindmap
    #[cfg(not(target_arch = "wasm32"))]
    twin: Option<windows::Twin>,
    fit_next: bool,
    /// das Einpassen wurde ausdrücklich verlangt und darf kleine Maps über 100 % vergrößern
    fit_grow: bool,
    /// beim nächsten Einpassen das ganze Blatt zeigen, auch wenn es dafür sehr klein wird
    fit_sheet: bool,
    /// Zoom, bei dem die ganze Map (oder das Blatt) ins Fenster passt, aus dem letzten Bild
    whole_zoom: f32,
    center_on: Option<NodeId>,
    view_root: Option<NodeId>,
    ctx: Option<egui::Context>,
    sel_arrow: Option<usize>,
    auto_fix: auto_fix::AutoFix,
    dropped: drops::Dropped,
    /// zuletzt geändertes Format, für Vorleseprogramme
    said: Option<(NodeId, String)>,
    link_from: Option<NodeId>,
    /// Umschalt+Pfeil: die Punkte, über die die Auswahl vom Ausgangspunkt aus gewachsen ist
    extended: Vec<NodeId>,
    view: View,
    present: Option<usize>,
    /// Zeichenwerkzeuge der Präsentation (Laserpointer, Stift, Marker, Radierer)
    ink: views::Ink,
    replace: Option<(String, String)>,
    focus_task: bool,
    date_typing: Option<date_field::DateTyping>,
    /// Eingabe für mehrere ausgewählte Punkte, noch nicht übernommen
    shared_draft: Option<inspector::SharedDraft>,
    replace_case: bool,
    replace_word: bool,
    replace_pattern: bool,
    /// noch nicht hinzugefügter Eintrag der AutoKorrektur: Kürzel, Text, Ausnahme
    auto_new: [String; 3],
    /// zuletzt gesuchter Text, für Umschalt+F4
    last_find: String,
    replace_notes: bool,
    /// Suchen, Ersetzen, Wörter zählen und Rechtschreibung gelten für alle Seiten der Datei
    every_page: bool,
    /// Fenster „Suchen und Ersetzen“: Registerkarte „Suchen“
    replace_find_only: bool,
    focus_tags: bool,
    /// Beschriftung der ausgewählten Beziehung in der Seitenleiste ansteuern
    focus_relation: bool,
    /// der letzte einfache Klick auf die Map ging ins Leere
    click_free: bool,
    present_fit: bool,
    /// Präsentation „Ast für Ast“ statt Folien
    present_traverse: bool,
    /// Beginn der Präsentation (egui-Zeit) für den Zeitnehmer
    present_t0: f64,
    themes: Vec<Theme>,
    theme: usize,
    search: String,
    hits: Vec<NodeId>,
    /// Suchergebnisse, Kommentare und Wörter zählen
    review: review_ui::Review,
    /// laufendes Vorlesen
    reading: Option<speech_ui::Reading>,
    hit_pos: usize,
    focus_search: bool,
    drag_node: Option<NodeId>,
    /// Startpunkt des Auswahlrahmens (Bildschirm)
    marquee: Option<Pos2>,
    /// Punkte, die beim Ziehen mitgehen, mit ihrer Lage davor
    drag_group: Vec<drag_group::Start>,
    #[cfg(not(target_arch = "wasm32"))]
    updates: updates::Updates,
    auto_update: bool,
    last_update_check: u64,
    update_checked: bool,
    recovery_file: Option<std::path::PathBuf>,
    autosave_pause_until: f64,
    /// Speichern ist gescheitert, weil ein anderes Programm die Datei geändert hat: Rückfrage offen
    disk_conflict: bool,
    /// … und zwar, weil sie nicht mehr an ihrem Ort liegt
    disk_gone: bool,
    /// … oder die fremde Fassung lässt sich mit der eigenen zusammenführen
    disk_merge: bool,
    /// sieht nach, was andere in dieselbe Datei speichern
    watch: merging::Watch,
    /// Konfliktkopien neben der Datei, nach denen noch zu fragen ist
    conflict_copies: Vec<std::path::PathBuf>,
    /// gerade von anderen geänderte Punkte
    fresh: merging::Fresh,
    /// was andere geändert haben
    news: merging::News,
    last_heartbeat: f64,
    drag_moving: bool,
    /// Ganze Map wird gezogen: bisheriger Versatz in Weltkoordinaten
    drag_map: Option<Vec2>,
    drag_snap_rest: Vec2,
    /// gezogener Ziehpunkt einer Linie
    drag_bend: Option<bend_drag::BendDrag>,
    /// Griff einer Beziehung wird gezogen: Beziehung, Griff, Aussehen vorher, Zeiger
    drag_part: Option<(usize, draw::ArrowPart, Option<String>, Pos2)>,
    /// Zeiger beim Umhängen einer Beziehung (für die Vorschau)
    drag_part_pos: Option<Pos2>,
    /// Versatz des Mittelstücks einer gewinkelten Beziehung beim Anfassen.
    drag_mid: f32,
    /// gewählte Kategorie der Vorlagengalerie (0 = alle)
    pub(crate) tpl_cat: usize,
    /// angeordnete Vorschaubilder der Vorlagen je Sprache und Nummer
    pub(crate) tpl_shots: std::collections::HashMap<(&'static str, usize), std::sync::Arc<ribbon::Shot>>,
    /// angeordnete Vorschaubilder der zuletzt geöffneten Mindmaps
    #[cfg(not(target_arch = "wasm32"))]
    recent_shots: recent::previews::Shots,
    /// Ziehen verschiebt Punkte frei statt sie umzuhängen
    free_move: bool,
    /// Rechtschreibung beim Schreiben unterstreichen
    pub(crate) spell_check: bool,
    /// Sprache der Rechtschreibprüfung; `None` = automatisch
    pub(crate) spell_lang: Option<String>,
    /// Fenster „Rechtschreibung“
    spell: spell_ui::Spell,
    edit_menu: edit_menu::EditMenu,
    /// Gliederung schmal (Blatt) statt breit
    outline_narrow: bool,
    /// Gantt: was die Zeitachse zeigt (Ansicht › Zeitachse)
    gantt: GanttShow,
    /// Gantt: Zeitbalken, der gerade gezogen wird
    gantt_drag: Option<views::GanttDrag>,
    /// Gantt: Abhängigkeiten anlegen und auswählen
    gantt_links: views::GanttLinks,
    /// Gantt: zugeklappte Punkte, Rollen, gezeigte Skala
    /// Ansicht des letzten Bildes und was ausgewählt war, als die Mindmap zuletzt zu sehen war
    last_view: (View, NodeId),
    gantt_view: views::GanttView,
    /// Bericht vom letzten Absturz (Datei, Text), bis der Hinweis bestätigt ist
    crash_report: Option<(PathBuf, String)>,
    /// Fenster „Bild zuschneiden“: Punkt und Ränder (links, oben, rechts, unten als Anteile)
    img_crop: Option<(NodeId, [f32; 4])>,
    /// letzte Änderung mit einem Regler am Bild (Befehl, Zeit): eine Ziehbewegung = ein Schritt im Verlauf
    img_live: Option<(String, f64)>,
    /// kleine Formatleiste über dem ausgewählten Punkt (wie in Word und EdrawMind)
    mini_toolbar: bool,
    /// kleine Formatleiste wird gerade verschoben
    mini_drag: Option<extras::MiniDrag>,
    /// Formatleiste für diesen Punkt ausgeblendet (Klick ins Leere oder Esc), bis wieder ein Punkt gewählt wird
    mini_hidden_for: Option<NodeId>,
    /// Klick ins Leere: nichts ist ausgewählt, solange die Auswahl auf diesem Punkt steht
    deselected: Option<NodeId>,
    opt_cat: backstage::OptCat,
    /// Suche in den Einstellungen
    opt_find: backstage::OptFind,
    /// zählt jede geöffnete Map und gewechselte Seite
    document: u32,
    /// Ausschnitt und Punkte der Map unterwegs an ihren neuen Platz
    glide: motion::glide::Glide,
    flow: motion::flow::Flow,
    ring: motion::flow::RingFlow,
    outline_slots: motion::slots::Slots,
    /// Zeilen der Gliederung, die gerade gezogen werden
    outline_drag: Option<views::outline_drag::RowDrag>,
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
    /// Akzentfarbe der Oberfläche (siehe Settings::ui_accent)
    pub(crate) ui_accent: Option<String>,
    /// zuletzt angewandte Akzentfarbe und ob das Fenster vorne war (neu lesen beim Zurückkommen)
    applied_accent: Option<(Option<String>, bool)>,
    /// Befehle aus der Menüleiste (macOS), im nächsten Bild ausgeführt
    menu_cmds: Vec<&'static str>,
    /// zum Neuladen der Schriften, wenn sich die Oberflächenschrift ändert
    fonts_ctx: egui::Context,
    drag_pos: Option<Pos2>,
    show_panel: bool,
    pane_auto: pane_auto::PaneAuto,
    pane_page: inspector::Page,
    status: String,
    /// Hinweis, warum etwas gerade nicht geht
    notice: Option<notice::Notice>,
    recent: Vec<String>,
    /// wann die Dateien in `recent` zuletzt geöffnet wurden (Sekunden seit 1970)
    recent_times: std::collections::BTreeMap<String, i64>,
    /// mit dem Stern gemerkte Dateien, neueste zuerst
    favorites: Vec<String>,
    /// auf den Seiten Start und Öffnen den Reiter „Favoriten“ zeigen
    show_favorites: bool,
    /// Suchfeld über den zuletzt geöffneten Mindmaps
    recent_find: String,
    pending: Pending,
    confirm: bool,
    /// Fehler, der in der offenen Rückfrage angezeigt wird (z. B. Speichern fehlgeschlagen)
    dialog_error: Option<String>,
    allow_close: bool,
    /// Nummer des Fensters; das erste hat 0
    window: u64,
    /// Antwort auf den Wunsch, das Fenster zu schließen, in diesem Bild
    leaving: Leaving,
    /// „Nicht speichern“ beim Schließen gewählt: Bleibt das Fenster doch offen, gelten die Änderungen wieder
    discarded: bool,
    /// beim Start von selbst geöffnet, nicht von jemandem ausgesucht
    auto_opened: bool,
    /// ohne Fenster gewählt (Menüleiste des Mac): dafür braucht es wieder eines
    wants_window: bool,
    /// Meldung eines gescheiterten fremden Programms, die das nächste Bild abholt
    outside: std::sync::Arc<std::sync::Mutex<Option<String>>>,
    /// Protokolle auf dem Weg ins E-Mail-Programm
    #[cfg(not(target_arch = "wasm32"))]
    mail: mail::Mail,
    panel_snapshot: bool,
    /// Stand beim Anfassen eines Reglers: Verlauf und ob schon etwas ungespeichert war
    pull_from: Option<(u64, bool)>,
    last_layout: Option<Rc<Layout>>,
    ribbon_tab: usize,
    /// das zuletzt offene Register, das immer da ist: Verschwindet ein Kontext-Register, geht es dort weiter
    core_tab: usize,
    ribbon_collapsed: bool,
    /// Kontext-Register „Schriftkopf“ sichtbar (wie Kopf- und Fußzeilentools in Office)
    tb_tools: bool,
    /// worauf die Auswahl stand, solange die Schriftkopf-Werkzeuge offen sind (siehe `title_block_tick`)
    tb_from: Option<editing::TbFrom>,
    /// Kontext-Register „Papierformat“ sichtbar
    page_tools: bool,
    /// Kontext-Register „Raster“ offen
    grid_tools: bool,
    /// gewähltes Feld des Schriftkopfs
    tb_sel: Option<usize>,
    /// Feld des Schriftkopfs, das gerade auf dem Blatt bearbeitet wird
    tb_edit: Option<TbEdit>,
    band_draft: Option<band_draft::BandDraft>,
    /// Dialog der Normblatt-Vorlagen
    sheet_dlg: Option<sheet_ui::SheetDlg>,
    /// Fenster „Farben“, eigene Farbvorlagen und zuletzt verwendete Farben
    color_dlg: Option<colors_ui::ColorDlg>,
    own_colors: colors_ui::OwnColors,
    recent_colors: Vec<String>,
    /// Felder des Schriftkopfs auf dem Bildschirm (letztes Bild): Rechteck, Feldnummer
    tb_cells: Vec<(Rect, usize)>,
    focus_note: bool,
    focus_link: bool,
    show_help: bool,
    /// Bedienungshilfe (F1)
    manual: manual::Manual,
    show_about: bool,
    /// Datei aus einer Liste, die es nicht mehr gibt: das Fenster dazu ist offen
    missing: Option<String>,
    /// „Liste leeren“ fragt gerade nach
    clearing: bool,
    synonyms: synonyms_ui::Synonyms,
    personal_dlg: Option<personal_ui::PersonalDlg>,
    /// Register Daten: Filter, Regeln, Summen, Ansichten, Quellen und ihre Fenster
    data: data_ui::Data,
    places: link_back::Places,
    #[cfg(not(target_arch = "wasm32"))]
    shooting: Option<screenshot::Shooting>,
    /// letztes Einfügen, für den Knopf danach
    pasted: Option<paste_button::Done>,
    /// das Menü dieses Knopfs soll aufgehen
    paste_menu_due: bool,
    /// seit Beginn des Ziehens zurückgelegt, für „gerade ziehen“
    drag_moved: Vec2,
    /// zuletzt aus dem Fenster gezogenes Bild
    #[cfg(not(target_arch = "wasm32"))]
    dragged_out: Option<PathBuf>,
    /// Pipette, auf deren Farbe gewartet wird
    dropper: Option<eyedropper::Dropper>,
    /// Kästchen, die gerade mit gedrückter Maustaste überstrichen werden
    sweep: Option<sweep::Sweep>,
    /// Wörter der Map und der Stand, zu dem sie gehören
    words_seen: Option<statusline::Seen>,
    /// Ansicht je Datei und letzte Bearbeitung
    returning: returning::Returning,
    /// Link auf ein Programm: das Fenster dazu ist offen
    risky: Option<risky::RiskyLink>,
    /// beim Beginn des Schreibens auswählen (Doppelklick auf ein Wort)
    edit_sel: Option<std::ops::Range<usize>>,
    /// Hier geht das Schreiben nach einem Klick ins Menüband weiter
    write_again: Option<writing::again::Again>,
    /// Feld, in dem geschrieben wird, und sein Text im letzten Bild
    field_text: Option<(egui::Id, String)>,
    /// eigene Tastenkürzel und das Feld, in dem gerade eins aufgenommen wird
    custom_keys: Vec<(String, String)>,
    key_rec: tools::KeyRec,
    /// eigene Designs aus alten Einstellungen, die sich nicht als Datei ablegen ließen
    old_designs: Vec<(String, String)>,
    /// Name für das nächste eigene Design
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
    /// Umgebung, für die `lines_memo` und `sizes` gelten, und wie oft sie sich schon geändert hat
    around: (measure::Around, u32),
    /// gemessene Textbreiten der Map-Schriften
    widths: draw::WidthCache,
    /// Anordnung des letzten Bilds: bleibt gültig, solange sich Map, Ansicht und Schrift nicht ändern
    layout_cache: Option<LayoutCache>,
    /// fertige Zeichnung der Arbeitsfläche aus dem letzten Bild
    stills: still::Stills,
    /// genaue Linienführung, die im Hintergrund läuft
    routing: Option<measure::Routing>,
    /// so lange wartet ein Bild darauf
    routing_wait: std::time::Duration,
    /// gemessene Größe je Punkt (Tiefe, Zeilen, Größe); gilt, solange die Map gleich bleibt
    /// (beim Tippen ändern sich nur die Zeilen des bearbeiteten Punkts)
    sizes: std::cell::RefCell<Vec<Option<SizeMemo>>>,
    formula_edit: Option<(NodeId, String)>,
    /// Mindmap und Seite, zu denen die offenen Fenster für einzelne Punkte gehören
    windows_for: (u32, usize),
    /// Tabellenbearbeitung auf der Arbeitsfläche
    tbl: table_ui::TableUi,
    /// Folienleiste (Folienmodus)
    slides: slides_ui::SlidePanel,
    /// Seite, deren Reiter gerade gezogen wird
    page_drag: Option<usize>,
    page_rename: Option<(usize, String)>,
    board: objects::Board,
    obj_focus: bool,
    /// Exportieren und Drucken: was in die Datei bzw. aufs Papier kommt
    export_choice: output::ExportChoice,
    /// Vorschau auf den Seiten Exportieren und Drucken
    export_preview: backstage::Preview,
    /// gesetzt, solange eine Ansicht für Export oder Druck gezeichnet wird
    paper: Option<output::PaperView>,
    /// Exportieren: gewählter Bereich und Dateityp (wie in Word)
    export_cat: backstage::ExportCat,
    export_image: &'static str,
    export_doc: &'static str,
    /// Dateityp gewählt: die übrigen sind eingeklappt
    export_folded: bool,
    /// zuletzt exportierte Datei, solange die Seite Exportieren offen ist
    exported: Option<PathBuf>,
    /// Seite Speichern unter: Ordner, Dateiname, Dateityp
    save_page: backstage::SavePage,
    /// Kennwort abfragen oder setzen
    password_dlg: Option<protect::PasswordDlg>,
}


#[cfg(test)]
mod tests;

use std::rc::Rc;

#[cfg(test)]
mod headless;
#[cfg(test)]
mod picture_tests;

#[cfg(test)]
mod bugreport_tests;
#[cfg(test)]
mod export_tests;
#[cfg(test)]
mod sheet_export_tests;
#[cfg(test)]
mod behaviour_tests;
#[cfg(test)]
mod clipboard_tests;
#[cfg(test)]
mod settings_io_tests;
#[cfg(test)]
mod arrange_tests;
#[cfg(test)]
mod sheet_pin_tests;
#[cfg(test)]
mod page_tools_tests;
#[cfg(test)]
mod pending_input_tests;
#[cfg(test)]
mod task_date_tests;
#[cfg(test)]
mod date_picker_tests;
#[cfg(test)]
mod ribbon_click_tests;
#[cfg(test)]
mod insert_menu_tests;
#[cfg(test)]
mod switch_tests;

#[cfg(test)]
mod perf;

#[cfg(test)]
/// Jeder Befehl der Befehlssuche auf einer vollen Map, auch zweimal und rückgängig, in allen Ansichten:
/// nichts darf abstürzen.
mod smoke;

#[cfg(test)]
mod buttons;
#[cfg(test)]
mod effect_tests;
#[cfg(test)]
mod dialog_tests;
#[cfg(test)]
mod view_tests;
#[cfg(test)]
mod reopen_tests;
#[cfg(test)]
mod gesture_tests;
#[cfg(test)]
mod mouse_tests;
#[cfg(test)]
mod line_tests;
#[cfg(test)]
mod still_tests;
#[cfg(test)]
mod shots;
#[cfg(test)]
mod access;
#[cfg(test)]
mod surfaces;
#[cfg(test)]
mod effects;
#[cfg(test)]
mod narrow;
#[cfg(test)]
mod monkey;
