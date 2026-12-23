//! Symbolleiste für den Schnellzugriff wie in Word: frei gewählte Befehle in der Titelleiste oder
//! unter dem Menüband, das Menü „⋯“ mit den üblichen Befehlen, „Weitere Befehle …“ und das
//! Kontextmenü des Menübands („Zu Symbolleiste für den Schnellzugriff hinzufügen“).

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod bar;
mod buttons;
mod catalog;
mod glyphs;
mod layouts;
mod look;
mod marks;
mod menus;
mod dialog;
mod menu;
mod symbols;
#[cfg(test)]
mod pictures;
#[cfg(test)]
mod tests;
pub use bar::*;
pub use buttons::*;
pub use catalog::*;
pub use symbols::*;
pub use glyphs::Glyph;
pub use look::*;
pub use marks::*;
pub use menus::*;
pub use dialog::*;
pub use menu::*;

/// Trennzeichen in der Liste der Befehle
pub const SEP: &str = "-";

/// Was in der Symbolleiste steht und wo sie liegt (in den Einstellungen gespeichert).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickAccess {
    /// Befehle der Reihe nach, [`SEP`] = Trennzeichen
    pub items: Vec<String>,
    /// unter statt über dem Menüband
    pub below: bool,
    /// Befehlsbezeichnungen zeigen (nur unter dem Menüband, wie in Word)
    pub labels: bool,
    pub hidden: bool,
}

impl Default for QuickAccess {
    fn default() -> Self {
        let items = ["file.autosave", "file.backstage", "file.save", "edit.undo", "edit.redo"];
        QuickAccess { items: items.map(String::from).to_vec(), below: false, labels: true, hidden: false }
    }
}

/// Inhalt einer Anpassungsdatei (Importieren/Exportieren): Symbolleiste und eigene Tastenkürzel.
#[derive(Serialize, Deserialize)]
struct Customization {
    /// Kennung der Dateiart, damit fremde JSON-Dateien nicht still die Symbolleiste leeren
    mindfrei_customization: u32,
    quick: QuickAccess,
    #[serde(default)]
    keys: Vec<(String, String)>,
}

impl QuickAccess {
    pub fn has(&self, id: &str) -> bool {
        self.items.iter().any(|i| i == id)
    }

    /// Befehl anhängen oder herausnehmen (Häkchen im Menü „⋯“).
    pub fn toggle(&mut self, id: &str) {
        if self.has(id) {
            self.items.retain(|i| i != id);
        } else {
            self.items.push(id.to_string());
        }
    }

    /// Nur bekannte Befehle, jeder einmal (Datei von Hand geändert oder aus neuerer Version).
    fn cleaned(mut self) -> Self {
        let mut seen = std::collections::HashSet::new();
        self.items.retain(|i| i == SEP || label_of(i).is_some() && seen.insert(i.clone()));
        self
    }
}

/// Kennzahl der Anpassungsdatei; andere Fassungen werden beim Import abgelehnt.
const CUSTOMIZATION: u32 = 1;

pub fn export_text(q: &QuickAccess, keys: &[(String, String)]) -> String {
    serde_json::to_string_pretty(&Customization { mindfrei_customization: CUSTOMIZATION, quick: q.clone(), keys: keys.to_vec() }).unwrap_or_default()
}

/// Symbolleiste und Tastenkürzel aus einer Anpassungsdatei; `None`, wenn es keine ist.
pub fn import_text(text: &str) -> Option<(QuickAccess, Vec<(String, String)>)> {
    let c: Customization = serde_json::from_str(text).ok()?;
    if c.mindfrei_customization != CUSTOMIZATION {
        return None;
    }
    let keys = c.keys.into_iter().filter(|(k, id)| tools::parse_combo(k).is_some() && crate::app::chrome::label_of(id).is_some()).collect();
    Some((c.quick.cleaned(), keys))
}

impl Mindfrei {
    /// Befehle der Symbolleiste; `true`, wenn `id` hierher gehört.
    pub(super) fn run_quick(&mut self, id: &str) -> bool {
        match id {
            "quick.customize" => {
                self.commit_edit();
                self.quick_dlg = Some(Editor::new(&self.quick));
            }
            "quick.below" => self.quick.below = !self.quick.below,
            "quick.toggle" => self.quick.hidden = !self.quick.hidden,
            _ => return false,
        }
        true
    }

    /// Ist der Befehl eingerastet (z. B. Fett am ausgewählten Punkt)?
    pub(super) fn command_on(&self, id: &str) -> bool {
        let n = &self.s.map.nodes[self.s.sel];
        let st = &self.s.map.style;
        match id {
            "file.autosave" => self.autosave,
            "node.bold" => n.bold,
            "node.italic" => n.italic,
            "node.underline" => n.underline,
            "node.strike" => n.strike,
            "node.lock" => n.locked(),
            "node.boundary" => n.boundary.is_some(),
            "node.summary" => n.summary.is_some(),
            "node.callout" => n.callout.is_some(),
            "node.shadow" => n.prop(crate::model::P_SHADOW) == Some("true"),
            "align.left" | "align.center" | "align.right" => n.align.as_deref() == id.strip_prefix("align."),
            "arrow.start" => self.link_from.is_some(),
            "format.painter" | "format.painterMulti" => self.painter_from.is_some(),
            "style.grid" => st.grid,
            "style.numbering" => st.numbering,
            "layout.freeMove" => self.free_move,
            "spell.toggle" => self.spell_check,
            "view.panel" => self.show_panel,
            "view.minimap" => self.minimap,
            "dev.mode" => self.beh.dev.on,
            "view.slides" => self.slides.open,
            "view.focus" => self.view_root.is_some(),
            "view.darkMode" => self.ui_dark(),
            "view.map" => self.view == View::Map,
            "view.outline" => self.view == View::Outline,
            "view.gantt" => self.view == View::Gantt,
            "view.brainstorm" => self.view == View::Brainstorm,
            "view.kanban" => self.view == View::Kanban,
            _ => self.option_on(id),
        }
    }

    /// Kann der Befehl gerade etwas tun?
    pub(super) fn command_enabled(&self, id: &str) -> bool {
        match id {
            "view.selection" => self.view == View::Map,
            id if super::zoom::ZOOM.contains(&id) => self.view_zoom().is_some(),
            "arrow.front" | "arrow.back" => self.picked_arrow().is_some_and(|i| mindfrei_core::look::ArrowLook::of(&self.s.map.arrows[i]).back != (id == "arrow.back")),
            "arrow.resetBend" => self.picked_arrow().is_some_and(|i| self.s.map.arrows[i].bend.is_some()),
            _ if id.starts_with("arrow.") && id != "arrow.start" => self.picked_arrow().is_some(),
            "edit.undo" => !self.s.undo.is_empty(),
            "edit.redo" => !self.s.redo.is_empty(),
            "edit.cut" | "edit.duplicate" | "node.delete" | "node.before" | "node.parent" => self.s.sel != self.s.map.root,
            "file.recent" => self.beh.recent_on,
            "format.paste" => self.format_clip.is_some(),
            _ if id.starts_with("menu.") => self.menu_enabled(id),
            _ => true,
        }
    }
}
