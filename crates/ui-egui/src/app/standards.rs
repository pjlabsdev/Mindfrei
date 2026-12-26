//! Eigener Standard für neue Mindmaps: Design der Map und Format neuer Punkte. Gespeichert wird er
//! im Kern ([`mindfrei_core::standard`]), damit er auch für Kommandozeile und MCP gilt.

use super::*;
use crate::i18n::tr;
use mindfrei_core::standard;

impl Mindfrei {
    /// Bekommen neue Maps schon das Design dieser Map?
    pub(super) fn design_is_default(&self) -> bool {
        standard::load().design == standard::design_of(&self.s.map)
    }

    /// Schrift, mit der eine neue Map beginnt: die eigene, sonst die des Standarddesigns
    pub(super) fn new_map_font(&self) -> Option<String> {
        self.default_font.clone().or_else(|| standard::load().design.and_then(|d| crate::model::MapStyle::decode(&d).font))
    }

    /// Befehle der Oberfläche zum eigenen Standard; `true`, wenn `id` dazugehört.
    pub(super) fn run_standard(&mut self, id: &str) -> bool {
        self.commit_edit();
        match id {
            "style.default" => {
                if self.exec("style.setDefault", json!({})).is_some() {
                    // eine früher gewählte Standardschrift soll das neue Design nicht überdecken
                    self.default_font = self.s.map.style.font.clone();
                    self.status = tr("Neue Maps bekommen dieses Design").into();
                }
            }
            "style.defaultReset" => {
                if self.exec("style.setDefault", json!({"reset": true})).is_some() {
                    self.status = tr("Neue Maps bekommen wieder das Design ab Werk").into();
                }
            }
            "format.default" => {
                if self.exec("format.setDefault", json!({"id": self.s.sel})).is_some() {
                    self.status = tr("Neue Punkte bekommen dieses Format").into();
                }
            }
            "format.defaultReset" => {
                if self.exec("format.setDefault", json!({"reset": true})).is_some() {
                    self.status = tr("Neue Punkte bekommen wieder das Format des Designs").into();
                }
            }
            _ => return false,
        }
        true
    }
}
