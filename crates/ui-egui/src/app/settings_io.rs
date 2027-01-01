//! Einstellungen als Datei sichern und übernehmen.
//!
//! Der Export schreibt [`Settings`] vollständig: Was dort steht, kommt ohne weiteres Zutun mit.
//! Beim Übernehmen entsteht die App mit den neuen Einstellungen neu ([`Mindfrei::with_settings`],
//! derselbe Weg wie beim Start) und bekommt das offene Dokument zurück. Neue Einstellungen
//! brauchen deshalb hier keine eigene Zeile.

use super::*;
use crate::app::syslook::SysUi as _;
use mindfrei_core::design_groups;
use mindfrei_core::designs::{self, OwnDesign};
use mindfrei_core::{colors, sheet};
use serde_json::Value;

const FORMAT: &str = "mindfrei-settings";
/// Endung der Einstellungsdatei und der Anpassungsdatei für den Schnellzugriff (Inhalt: JSON).
/// Welche der beiden es ist, entscheidet beim Import der Inhalt.
pub(super) const EXT: &str = "mfs";
/// Endung bis 0.6.1; solche Dateien lassen sich weiter importieren.
pub(super) const OLD_EXT: &str = "json";
/// Felder, die nur diesen Rechner betreffen.
const LOCAL: [&str; 8] = ["recent", "recent_times", "favorites", "file_views", "last_file", "last_update_check", "layout", "language"];
const MAX_FILE: u64 = 16 * 1024 * 1024;

/// Inhalt einer gelesenen Einstellungsdatei, vor der Bestätigung.
pub(super) struct Incoming {
    name: String,
    settings: serde_json::Map<String, Value>,
    words: Vec<String>,
    autocorrect: mindfrei_core::autocorrect::own::Own,
    sheets: Vec<sheet::SheetTemplate>,
    default_sheet: Option<String>,
    colors: Vec<colors::SavedColor>,
    standard: Option<mindfrei_core::standard::Standard>,
    designs: Vec<OwnDesign>,
    design_groups: Option<design_groups::Choice>,
    take: [bool; 4],
}

/// Übernimmt `new` in `cur`, Feld für Feld. Passt ein Wert nicht (andere Version, von Hand
/// geändert), bleibt der bisherige; die übersprungenen Namen kommen zurück.
pub(super) fn merge(cur: &Settings, new: &serde_json::Map<String, Value>) -> (Settings, Vec<String>) {
    fn walk(base: &mut Value, at: &mut Vec<String>, new: &serde_json::Map<String, Value>, skipped: &mut Vec<String>) {
        for (k, v) in new {
            if at.is_empty() && LOCAL.contains(&k.as_str()) {
                continue;
            }
            at.push(k.clone());
            let path = format!("/{}", at.join("/"));
            let known = base.pointer(&path).cloned();
            match (known, v) {
                // unbekanntes Feld einer neueren Version
                (None, _) => skipped.push(at.join(".")),
                (Some(Value::Object(_)), Value::Object(o)) => walk(base, at, o, skipped),
                (Some(old), v) => {
                    if let Some(slot) = base.pointer_mut(&path) {
                        *slot = v.clone();
                    }
                    if serde_json::from_value::<Settings>(base.clone()).is_err() {
                        if let Some(slot) = base.pointer_mut(&path) {
                            *slot = old;
                        }
                        skipped.push(at.join("."));
                    }
                }
            }
            at.pop();
        }
    }
    let mut base = serde_json::to_value(cur).unwrap_or_default();
    let mut skipped = Vec::new();
    walk(&mut base, &mut Vec::new(), new, &mut skipped);
    (serde_json::from_value(base).unwrap_or_default(), skipped)
}

/// Ist `text` eine Einstellungsdatei?
pub(super) fn is_settings(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|v| v["format"] == FORMAT)
}

/// Liest eine Einstellungsdatei.
pub(super) fn read(path: &std::path::Path) -> Result<Incoming, String> {
    let size = std::fs::metadata(path).map_err(|e| mindfrei_core::disk::failed(path, &e))?.len();
    if size > MAX_FILE {
        return Err("Die Datei ist zu groß für eine Einstellungsdatei".into());
    }
    let text = mindfrei_core::disk::read_text(path).map_err(|e| mindfrei_core::disk::failed(path, &e))?;
    let wrong = || "Das ist keine Einstellungsdatei von Mindfrei".to_string();
    if quick::import_text(&text).is_some() {
        return Err("Diese Datei enthält nur Symbolleiste und Tastenkürzel. Importieren Sie sie unter Datei › Einstellungen › Symbolleiste für den Schnellzugriff.".into());
    }
    let v: Value = serde_json::from_str(&text).map_err(|_| wrong())?;
    if v["format"] != FORMAT {
        return Err(wrong());
    }
    let mut settings = v["settings"].as_object().cloned().ok_or_else(wrong)?;
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let mut designs: Vec<_> = list("ownDesigns").iter().filter_map(|d| OwnDesign::from_json(d).ok()).collect();
    // Dateien bis 0.7.2 haben sie nur in den Einstellungen
    let old: Vec<(String, String)> = settings.remove("designs").and_then(|d| serde_json::from_value(d).ok()).unwrap_or_default();
    if v["ownDesigns"].is_null() {
        designs.extend(old.iter().map(|(n, st)| OwnDesign::new(n, &crate::model::MapStyle::decode(st), None)));
    }
    Ok(Incoming {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        settings,
        words: list("words").iter().filter_map(|w| w.as_str().map(String::from)).collect(),
        autocorrect: serde_json::from_value(v["autocorrect"].clone()).unwrap_or_default(),
        sheets: list("sheetTemplates").iter().filter_map(|t| sheet::SheetTemplate::from_json(t).ok()).collect(),
        default_sheet: v["defaultSheet"].as_str().map(String::from),
        colors: list("colors").into_iter().filter_map(|c| serde_json::from_value(c).ok()).collect(),
        standard: serde_json::from_value(v["mapDefault"].clone()).ok(),
        designs,
        design_groups: serde_json::from_value(v["designGroups"].clone()).ok(),
        take: [true; 4],
    })
}

impl Mindfrei {
    pub(super) fn settings_import_open(&self) -> bool {
        self.settings_import.is_some()
    }

    fn note(&mut self, t: String) {
        self.settings_note = t.clone();
        self.status = t;
    }

    fn note_failed(&mut self, t: String) {
        self.settings_note = crate::i18n::tr_dyn(&t).to_string();
        self.failed(&t);
    }

    /// Alle Einstellungen als JSON, ohne das, was nur diesen Rechner betrifft.
    pub(super) fn settings_json(&self) -> Value {
        let mut s = serde_json::to_value(self.current_settings()).unwrap_or_default();
        let own_designs = designs::list();
        if let Some(o) = s.as_object_mut() {
            o.retain(|k, _| !LOCAL.contains(&k.as_str()));
            // an derselben Stelle wie früher, damit ältere Fassungen sie auch lesen
            o.insert("designs".into(), json!(own_designs.iter().map(|d| (&d.name, d.style.encode())).collect::<Vec<_>>()));
        }
        let dir = sheet::library_dir();
        let own = dir.as_deref().map(sheet::user_templates).unwrap_or_default();
        let default = dir.as_deref().and_then(|d| sheet::default_template(d).and_then(|id| sheet::find_template(Some(d), &id))).map(|t| t.name);
        json!({
            "format": FORMAT,
            "version": 1,
            "app": env!("CARGO_PKG_VERSION"),
            "build": mindfrei_core::build::number(),
            "settings": s,
            "words": mindfrei_core::spell::personal_words(),
            "autocorrect": *mindfrei_core::autocorrect::own::load(),
            "sheetTemplates": own.iter().map(|t| t.to_json()).collect::<Vec<_>>(),
            "defaultSheet": default,
            "ownDesigns": own_designs.iter().map(|d| d.to_json()).collect::<Vec<_>>(),
            "designGroups": design_groups::load(),
            "mapDefault": mindfrei_core::standard::load(),
            "colors": colors::file().and_then(|f| colors::load(&f).ok()).unwrap_or_default(),
        })
    }

    /// Einstellungen in eine Datei schreiben.
    pub(crate) fn export_settings(&mut self) {
        let name = format!("{}.{EXT}", crate::i18n::tr("Mindfrei-Einstellungen"));
        let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Einstellungsdatei"), &[EXT]).set_file_name(name).save_file() else { return };
        let text = serde_json::to_string_pretty(&self.settings_json()).unwrap_or_default() + "\n";
        match std::fs::write(&p, text) {
            Ok(()) => self.note(crate::i18n::trf("Einstellungen exportiert: {}", &[&p.display()])),
            Err(e) => self.note_failed(mindfrei_core::disk::failed(&p, &e)),
        }
    }

    /// Einstellungsdatei wählen; übernommen wird sie erst nach der Rückfrage.
    pub(crate) fn pick_settings(&mut self) {
        let Some(p) = native::FileDlg::new().add_filter(crate::i18n::tr("Einstellungsdatei"), &[EXT, OLD_EXT]).pick_file() else { return };
        match read(&p) {
            Ok(i) => self.settings_import = Some(i),
            Err(e) => self.note_failed(e),
        }
    }

    pub(super) fn settings_import_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        let Some(mut inc) = self.settings_import.take() else { return };
        let any = inc.take[0] || (inc.take[1] && !inc.words.is_empty()) || (inc.take[2] && !inc.sheets.is_empty()) || (inc.take[3] && !inc.colors.is_empty());
        let r = Dialog::new(crate::i18n::tr("Einstellungen importieren"))
            .width(420.0)
            .button_if("Übernehmen", Role::Default, gate(any, "Zuerst ankreuzen, was übernommen werden soll"))
            .button("Abbrechen", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(crate::i18n::trf("Was soll aus „{}“ übernommen werden?", &[&inc.name]));
                ui.add_space(6.0);
                ui.sys_checkbox(&mut inc.take[0], crate::i18n::tr("Einstellungen, Tastenkürzel und eigene Designs"));
                if !inc.words.is_empty() {
                    ui.sys_checkbox(&mut inc.take[1], crate::i18n::trf("Eigene Wörter ({})", &[&inc.words.len()]));
                }
                if !inc.sheets.is_empty() {
                    ui.sys_checkbox(&mut inc.take[2], crate::i18n::trf("Eigene Normblatt-Vorlagen ({})", &[&inc.sheets.len()]));
                }
                if !inc.colors.is_empty() {
                    ui.sys_checkbox(&mut inc.take[3], crate::i18n::trf("Eigene Farben ({})", &[&inc.colors.len()]));
                }
                ui.add_space(4.0);
                dialog::hint(ui, crate::i18n::tr("Die jetzigen Einstellungen werden ersetzt. Eigene Wörter kommen hinzu, gleichnamige Farben und Vorlagen werden ersetzt. Die geöffnete Map bleibt unverändert."));
            });
        if r.is("Übernehmen") {
            self.take_settings(ctx, inc);
        } else if !r.cancel {
            self.settings_import = Some(inc);
        }
    }

    pub(super) fn take_settings(&mut self, ctx: &egui::Context, inc: Incoming) {
        let mut errors = Vec::new();
        if inc.take[1] {
            errors.extend(inc.words.iter().filter_map(|w| mindfrei_core::spell::learn(w).err()));
        }
        if let Some(dir) = sheet::library_dir().filter(|_| inc.take[2] && !inc.sheets.is_empty()) {
            errors.extend(inc.sheets.iter().filter_map(|t| sheet::save_template(&dir, t, true).err()));
            if let Some(t) = inc.default_sheet.as_deref().and_then(|n| sheet::find_template(Some(&dir), n)) {
                errors.extend(sheet::set_default_template(&dir, Some(&t.id)).err());
            }
        }
        if let Some(file) = colors::file().filter(|_| inc.take[3]) {
            // dieselbe Meldung (z. B. Liste voll) nur einmal
            for e in inc.colors.iter().filter_map(|c| colors::save(&file, &c.name, &c.color, true).err()) {
                if !errors.contains(&e) {
                    errors.push(e);
                }
            }
        }
        if inc.take[0] && inc.autocorrect != Default::default() {
            let more = inc.autocorrect.clone();
            errors.extend(mindfrei_core::autocorrect::own::change(|o| { o.join(more); Ok(()) }).err());
        }
        if inc.take[0] {
            let (s, skipped) = merge(&self.current_settings(), &inc.settings);
            if let Some(dir) = designs::dir() {
                errors.extend(inc.designs.iter().filter_map(|d| designs::save(&dir, d, true).err()));
            }
            // das Raster für neue Maps liegt beim Kern, damit es auch für MCP gilt
            if s.behaviour.grid != self.beh.grid {
                if let Some(f) = mindfrei_core::grid::standard::file() {
                    errors.extend(mindfrei_core::grid::standard::store(&f, s.behaviour.grid.as_deref()).err());
                }
            }
            if let Some(c) = &inc.design_groups {
                errors.extend(design_groups::store(c).err());
            }
            if let Some(d) = &inc.standard {
                errors.extend(mindfrei_core::standard::store(d).err());
            }
            self.adopt_settings(ctx, s);
            if !skipped.is_empty() {
                errors.push(crate::i18n::trf("nicht übernommen: {}", &[&skipped.join(", ")]));
            }
        }
        let done = crate::i18n::tr("Einstellungen importiert");
        self.note(if errors.is_empty() { done.to_string() } else { format!("{done} ({})", errors.join("; ")) });
    }

    /// Wechselt auf `s`, als wäre Mindfrei damit gestartet; Dokument, Ansicht und offene Seite bleiben.
    pub(super) fn adopt_settings(&mut self, ctx: &egui::Context, s: Settings) {
        self.commit_document_edits();
        let mut new = Mindfrei::with_settings(ctx, s);
        let old = self;
        macro_rules! keep {
            ($($f:ident),* $(,)?) => { $(std::mem::swap(&mut new.$f, &mut old.$f);)* };
        }
        keep!(
            s, images, last_copy, clip, multi, format_clip, zen, view, view_root, pan, zoom, slides, board, manual,
            canvas_rect, last_backup, backup_written, recovery, recovery_file, crash_report, updates, update_checked, autosave_pause_until, disk_conflict, disk_gone, disk_merge, watch, conflict_copies, news,
            last_heartbeat, last_title, icon_dark, menu_cmds, ribbon_tab, tb_tools, page_tools, grid_tools, tb_sel, backstage, opt_cat, opt_find, search, hits, hit_pos, every_page, review,
            export_choice, export_preview, paper, export_cat, export_image, export_doc, export_folded, exported, save_page, deselected, mini_hidden_for,
        );
        new.fit_next = false;
        new.open_fit = false;
        new.style_dirty = true;
        *old = new;
    }
}
