//! Farbauswahl für alle Stellen, an denen eine Farbe gewählt wird: ein Farbmenü wie in Word
//! (Designfarben, Standardfarben, zuletzt verwendet, eigene Farben) und das Fenster „Farben“
//! mit Farbfeld, HSB-, RGB- und Hex-Werten, in dem sich eigene Farben benannt speichern lassen.
//! Aufteilung des Fensters nach dem Vorbild von PhotoCraft (MIT OR Apache-2.0), eigener Code.

use super::*;
use crate::i18n::{tr, tr_dyn, trf};
use egui::{RichText, Ui};
use mindfrei_core::colors::{self, SavedColor};
use serde_json::Value as Json;

mod menu;
mod picker;
#[cfg(test)]
mod tests;

pub(super) use menu::{wheel, MenuOpts};
pub(super) use picker::ColorDlg;

/// Anzahl der zuletzt verwendeten Farben
const RECENT_MAX: usize = 10;

/// Wohin eine gewählte Farbe geht.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ColorTarget {
    /// Befehl für alle ausgewählten Punkte: Befehl, Name des Farbparameters
    Sel(&'static str, &'static str),
    /// Befehl mit festen Parametern: Befehl, Name des Farbparameters, übrige Parameter
    Exec(&'static str, &'static str, Json),
    /// Schattierung der markierten Zellen einer Tabelle
    Cells,
    /// Stiftfarbe für Rahmenlinien in Tabellen
    Pen,
    /// Entwurf im Fenster hinter einem kleinen Pfeil des Menübands
    Details,
    /// Farbe einer Regel (siehe data_ui), nach dem Feld
    Rule(&'static str),
    /// Akzentfarbe der Oberfläche
    Accent,
}

/// Auswahl im Farbmenü.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pick {
    /// `#rrggbb`
    Color(String),
    /// Farbe aus dem Design
    Auto,
    /// „Keine Farbe“
    NoColor,
    /// Fenster „Farben“ öffnen
    More,
    /// eine Farbe vom Bildschirm
    Dropper,
}

/// Eigene Farben im Speicher, höchstens eine Sekunde alt (auch CLI und MCP ändern die Datei).
#[derive(Default)]
pub(super) struct OwnColors {
    list: Vec<SavedColor>,
    read_at: Option<f64>,
}

fn same_color(a: Option<&str>, hex: &str) -> bool {
    a.is_some_and(|a| a.eq_ignore_ascii_case(hex))
}

impl Mindfrei {
    pub(super) fn own_colors(&mut self, ctx: &egui::Context) -> Vec<SavedColor> {
        let now = ctx.input(|i| i.time);
        if self.own_colors.read_at.is_none_or(|t| (now - t).abs() > 1.0) {
            // unlesbare Datei: Menü ohne eigene Farben; das Speichern meldet den Fehler
            self.own_colors = OwnColors { list: colors::file().and_then(|f| colors::load(&f).ok()).unwrap_or_default(), read_at: Some(now) };
        }
        self.own_colors.list.clone()
    }

    /// Befehl `color.*` ausführen; danach gilt die Liste als veraltet.
    fn color_cmd(&mut self, id: &str, params: Json) -> Result<Json, String> {
        self.own_colors.read_at = None;
        self.s.execute(id, params)
    }

    /// Öffnet das Fenster „Farben“, beginnend bei der jetzigen Farbe.
    pub(super) fn open_colors(&mut self, target: ColorTarget, current: Option<&str>) {
        self.commit_edit();
        self.color_dlg = Some(ColorDlg::new(target, current.and_then(parse_hex)));
    }

    /// Farbmenü zeichnen und die Wahl gleich anwenden.
    pub(super) fn color_menu(&mut self, ui: &mut Ui, target: ColorTarget, current: Option<&str>, opts: MenuOpts) {
        if let Some(p) = self.color_grid(ui, current, opts) {
            self.apply_pick(target, current, p);
            ui.close();
        } else if let Some(p) = menu::color_over() {
            self.offer_color(target, p);
        }
    }

    /// Farbe unter dem Zeiger schon an der Map zeigen.
    fn offer_color(&mut self, target: ColorTarget, p: Pick) {
        let color = match &p {
            Pick::Color(c) => Some(c.as_str()),
            Pick::NoColor => Some(theme::NO_COLOR),
            Pick::Auto => None,
            Pick::More | Pick::Dropper => return,
        };
        match target {
            ColorTarget::Sel(cmd, key) => self.offer_sel(cmd, json!({ key: color })),
            ColorTarget::Exec(cmd, key, mut params) => {
                params[key] = json!(color);
                self.offer_map(cmd, params);
            }
            // Zellen, Stift, Entwürfe in Fenstern und die Akzentfarbe zeigen sich nicht an der Map
            ColorTarget::Cells | ColorTarget::Pen | ColorTarget::Details | ColorTarget::Rule(_) | ColorTarget::Accent => {}
        }
    }

    pub(super) fn apply_pick(&mut self, target: ColorTarget, current: Option<&str>, p: Pick) {
        match p {
            Pick::More => self.open_colors(target, current),
            Pick::Dropper => self.pick_from_screen(target, false),
            Pick::Color(c) => self.apply_color(target, Some(&c)),
            Pick::NoColor => self.apply_color(target, Some(theme::NO_COLOR)),
            Pick::Auto => self.apply_color(target, None),
        }
    }

    pub(super) fn apply_color(&mut self, target: ColorTarget, color: Option<&str>) {
        match target {
            ColorTarget::Sel(cmd, key) => self.exec_sel(cmd, json!({ key: color })),
            ColorTarget::Exec(cmd, key, mut params) => {
                params[key] = json!(color);
                self.exec(cmd, params);
            }
            // `None` = wie die Formatvorlage
            ColorTarget::Cells => {
                self.tbl.shade = color.map(str::to_string);
                self.exec_cells("table.fill", json!({ "color": color }));
            }
            ColorTarget::Pen => self.tbl.line.color = color.filter(|c| !theme::is_no_color(Some(c))).unwrap_or("#000000").into(),
            ColorTarget::Details => self.set_details_color(color),
            ColorTarget::Rule(what) => self.data.rule_color = Some((what, color.map(str::to_string))),
            ColorTarget::Accent => self.ui_accent = color.map(str::to_string),
        }
    }

    pub(super) fn remember_color(&mut self, hex: &str) {
        self.recent_colors.retain(|c| !c.eq_ignore_ascii_case(hex));
        self.recent_colors.insert(0, hex.to_string());
        self.recent_colors.truncate(RECENT_MAX);
    }
}
