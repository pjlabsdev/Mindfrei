//! Engine: Sitzung, Befehls-Registry, Verlauf und Zwischenablage.
//!
//! Aufbau nach GridCraft (`crates/engine`, MIT/Apache-2.0): Jede Aktion ist ein benannter Befehl
//! (`node.addChild`, `format.bold`, `file.save` …) mit JSON-Parametern. Oberfläche,
//! Kommandozeile und MCP-Server rufen dieselben Befehle über [`Session::execute`] auf, sodass
//! alles, was ein Knopf im Menüband kann, auch per Skript oder KI-Agent geht.

use crate::model::{Arrow, Direction, LayoutKind, LineStyle, Map, NodeId, Shape, Side, TAGS, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};
use crate::{export, mm};
use serde::Serialize;
use serde_json::{json, Value as Json};
use std::path::PathBuf;

pub mod guard;
mod session;
mod reasons;
mod history;
mod clip;
mod clipboard;
mod lists;
pub(crate) use lists::{add_look, Look};
mod helpers;
pub use clip::*;
pub use clipboard::*;
pub use lists::cells::{html_table, is_table, pasted_table};
pub use lists::is_list;
pub use helpers::*;
pub use history::{History, Picked};
pub(crate) use session::{fingerprint, node_at, same_file};
/// Ergebnis eines Befehls auf einer Kopie der Map, siehe [`Session::trial`].
pub fn trial(map: &Map, sel: NodeId, ids: &[NodeId], id: &str, params: &Json) -> Option<Map> {
    Session::trial(map, sel, ids, id, params)
}
pub use session::{CHANGED_ON_DISK, GONE_FROM_DISK};

/// Rückgängig-Schritte, wenn nichts anderes eingestellt ist.
pub const MAX_UNDO: usize = 200;

static UNDO_LIMIT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(MAX_UNDO);

/// Wie viele Schritte Rückgängig zurückreicht (10–1000; Einstellung der Oberfläche).
pub fn set_undo_limit(n: usize) {
    UNDO_LIMIT.store(n.clamp(10, 1000), std::sync::atomic::Ordering::Relaxed);
}

pub fn undo_limit() -> usize {
    UNDO_LIMIT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Zeichnet Bild-, SVG- und PDF-Exporte: `(Sitzung, Format, Auswahl)` → Dateiinhalte (PDF: eins für
/// alle Seiten; Bilder und SVG: eins je Seite). Der Kern hat keinen Zeichenkern; die Oberfläche
/// meldet ihren mit [`set_renderer`] an (App und `mindfrei-cli` tun das beim Start).
pub type Renderer = fn(&Session, &str, &crate::export::Selection) -> Result<Vec<Vec<u8>>>;

static RENDERER: std::sync::OnceLock<Renderer> = std::sync::OnceLock::new();

pub fn set_renderer(r: Renderer) {
    let _ = RENDERER.set(r);
}

pub fn renderer() -> Option<Renderer> {
    RENDERER.get().copied()
}

/// Misst die Lage aller sichtbaren Punkte (Eltern vor Kindern). Der Kern kennt keine Schriftmaße;
/// die Oberfläche meldet ihre Messung wie den Zeichenkern an.
pub type Measurer = fn(&Session) -> Vec<crate::grid::Spot>;

static MEASURER: std::sync::OnceLock<Measurer> = std::sync::OnceLock::new();

pub fn set_measurer(m: Measurer) {
    let _ = MEASURER.set(m);
}

pub fn measurer() -> Option<Measurer> {
    MEASURER.get().copied()
}

pub type Result<T> = std::result::Result<T, String>;
pub type Run = fn(&mut Session, &Json) -> Result<Json>;
pub type Enabled = fn(&Session, NodeId) -> Result<()>;

/// Ein registrierter Befehl.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// Platz im Menüband, z. B. `["Start", "Punkte"]`; leer = nicht im Menü.
    pub menu: &'static [&'static str],
    /// Portable Schreibweise: `Cmd` ist ⌘ auf macOS und Strg sonst.
    pub shortcut: Option<&'static str>,
    pub params: &'static str,
    pub enabled: Enabled,
    pub run: Run,
    /// Ändert die Map und kommt in den Verlauf.
    pub undoable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct CommandInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub menu: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<&'static str>,
    pub params: &'static str,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

/// Wünsche an die Oberfläche, die die Engine selbst nicht erfüllen kann (Dateidialoge).
#[derive(Clone, Debug, PartialEq)]
pub enum UiRequest {
    Dialog(&'static str),
    Edit(NodeId),
}

/// Die geöffnete Mindmap mit allem, was dazugehört.
#[derive(Clone)]
pub struct Session {
    pub map: Map,
    pub path: Option<PathBuf>,
    /// Ordner einer eingelesenen fremden Datei, solange die Mindmap noch keine eigene hat
    pub(crate) came_from: Option<PathBuf>,
    /// Ordner, neben denen die Datei vor „Speichern unter“ lag: ältere Stände meinen Bilder und Links dort
    pub(crate) homes: Vec<PathBuf>,
    pub dirty: bool,
    /// Die Datei enthält genau den Stand, den `line` als gespeichert kennt, geschützt mit diesem
    /// Kennwort; `None`: Es gibt keine solche Datei.
    pub(crate) on_disk: Option<Option<String>>,
    /// war die Map vor dem jüngsten Verlaufsschritt schon ungespeichert geändert?
    pub dirty_before: bool,
    pub sel: NodeId,
    pub undo: History,
    pub redo: History,
    /// Ausgeschnittene oder kopierte Teilbäume oder ein einzelner Inhalt.
    pub clipboard: Option<Clipboard>,
    pub ui_requests: Vec<UiRequest>,
    /// Teil eines größeren Schritts (`execute_many`, gezogener Regler): nicht einzeln in den Verlauf
    pub quiet: bool,
    /// Mehrere Befehle gelten als einer: Scheitert einer, stellt der Aufrufer die Map wieder her. Dann
    /// braucht nicht jeder seine eigene Kopie davon (bei 2000 Punkten kostet das Sekunden).
    pub(crate) bundled: bool,
    /// Kennwort, mit dem die Datei verschlüsselt gespeichert wird (`None` = ungeschützt)
    pub password: Option<String>,
    /// Die Datei hat ein Kennwort zum Ändern, das niemand eingegeben hat: Unter ihrem Namen lässt sie
    /// sich nicht speichern (siehe [`crate::props`]).
    pub read_only: bool,
    /// Kennwort zum Ändern, das eine Kopie nicht übernommen hat: Rückgängig bringt es nicht zurück
    pub(crate) shed_guard: Option<String>,
    /// Ein Befehl hat ein neues Dokument begonnen: die alte Map kommt nicht in den Verlauf.
    pub new_document: bool,
    /// Der letzte Befehl sollte etwas ändern und hat es nicht getan: seine Kennung und sein Punkt
    unchanged: Option<(&'static str, NodeId)>,
    /// Datei und Prüfsumme ihres Inhalts, wie sie zuletzt gelesen oder geschrieben wurde: schützt
    /// Änderungen anderer Programme beim Speichern.
    pub disk: Option<(PathBuf, u64)>,
    /// aus welchen Fassungen die Datei entstand und welche davon bekannt sind
    pub(crate) line: crate::merge::Line,
    /// laufende Aufnahme eines Makros
    pub recorder: Option<crate::macros::Recorder>,
    /// letzter Schritt an einem Thema, für `edit.repeat`
    pub(crate) last: Option<crate::macros::Last>,
    /// ein Schritt läuft gerade: was er selbst aufruft, gehört zu ihm
    pub(crate) noting: bool,
    /// Name an den Änderungen der Nachverfolgung (leer = „Mindfrei“)
    pub author: String,
    /// Stand nach dem letzten aufgezeichneten Schritt, solange Änderungen nachverfolgt werden
    pub(crate) tracked: Option<Map>,
    /// in diesem Schritt wurde das Nachverfolgen ein- oder ausgeschaltet
    pub(crate) switched: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Map::new("Zentrales Thema"))
    }
}

// ---------- Registry ----------

macro_rules! cmd {
    ($id:literal, $label:literal, [$($m:literal),*], $sc:expr, $params:literal, $en:expr, $run:expr) => {
        CommandSpec { id: $id, label: $label, menu: &[$($m),*], shortcut: $sc, params: $params, enabled: $en, run: $run, undoable: true }
    };
    (query $id:literal, $label:literal, [$($m:literal),*], $sc:expr, $params:literal, $en:expr, $run:expr) => {
        CommandSpec { id: $id, label: $label, menu: &[$($m),*], shortcut: $sc, params: $params, enabled: $en, run: $run, undoable: false }
    };
}
pub(crate) use cmd;

mod cmd_nodes;
mod last_edits;
mod cmd_file;
mod cmd_objects;
mod cmd_ideas;
mod cmd_arrange;
mod cmd_inspect;
mod exporting;
pub use exporting::{export_parts, with_pictures, write_parts};
pub(crate) use exporting::{is_text, norm_format};

pub fn command_specs() -> &'static [CommandSpec] {
    static SPECS: std::sync::OnceLock<Vec<CommandSpec>> = std::sync::OnceLock::new();
    SPECS.get_or_init(|| {
        cmd_nodes::specs()
            .into_iter()
            .chain(clipboard::specs())
            .chain(cmd_file::specs())
            .chain(cmd_objects::specs())
            .chain(cmd_ideas::specs())
            .chain(cmd_arrange::specs())
            .chain(cmd_inspect::specs())
            .chain(crate::more::specs())
            .chain(crate::look::specs())
            .chain(crate::topic_styles::specs())
            .chain(crate::effects::specs())
            .chain(crate::textfmt::specs())
            .chain(crate::content::specs())
            .chain(crate::table::specs())
            .chain(crate::slides::specs())
            .chain(crate::spell::specs())
            .chain(crate::review::specs())
            .chain(crate::speech::specs())
            .chain(crate::comments::specs())
            .chain(crate::track::specs())
            .chain(crate::merge::specs())
            .chain(crate::sheet::specs())
            .chain(crate::grid::specs())
            .chain(crate::standard::specs())
            .chain(crate::designs::specs())
            .chain(crate::design_groups::specs())
            .chain(crate::autocorrect::own::specs())
            .chain(crate::charcode::specs())
            .chain(crate::compare::specs())
            .chain(crate::personal::specs())
            .chain(crate::access::specs())
            .chain(crate::filter::specs())
            .chain(crate::rules::specs())
            .chain(crate::rollup::specs())
            .chain(crate::views::specs())
            .chain(crate::props::specs())
            .chain(crate::templates::own::specs())
            .chain(crate::series::specs())
            .chain(crate::duplicates::specs())
            .chain(crate::sources::specs())
            .chain(crate::colors::specs())
            .chain(crate::imaging::specs())
            .chain(crate::plan::specs())
            .chain(crate::macros::specs())
            .collect()
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod history_tests;

#[cfg(test)]
mod replace_tests;

#[cfg(test)]
mod path_param_tests;

#[cfg(test)]
mod depth_tests;

#[cfg(test)]
mod many_tests;
#[cfg(test)]
mod order_tests;

#[cfg(test)]
mod validation_tests;

#[cfg(test)]
mod insert_tests;

#[cfg(test)]
mod object_tests;

#[cfg(test)]
mod audit_tests;

#[cfg(test)]
mod inspect_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod disk_tests;

#[cfg(test)]
mod behaviour_tests;

#[cfg(test)]
mod clipboard_tests;

#[cfg(test)]
mod center_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod bugreport_tests;
