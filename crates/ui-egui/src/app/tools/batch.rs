//! Fenster „Stapelexport“: Format und Inhalt wählen, dann Dateien und Zielordner.

use super::*;
use crate::app::backstage::{with_ext, FILE_TYPES, IMAGE_TYPES};
use crate::export::View as Shown;

pub(super) struct Batch {
    format: &'static str,
    view: Shown,
    current_only: bool,
}

impl Default for Batch {
    fn default() -> Self {
        Batch { format: "pdf", view: Shown::Map, current_only: false }
    }
}

impl Batch {
    fn drawn(&self) -> bool {
        crate::export::RENDERED.contains(&self.format)
    }

    /// Zeigt das Fenster; gibt (offen, „Dateien wählen“ geklickt) zurück.
    pub(super) fn show(&mut self, ctx: &egui::Context) -> (bool, bool) {
        use crate::app::dialog::{Dialog, Role};
        use crate::i18n::tr;
        let r = Dialog::new(tr("Stapelexport")).width(400.0).button("Dateien wählen …", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            ui.label(tr("Exportiert mehrere Mindmap-Dateien nacheinander in einen Ordner."));
            ui.add_space(8.0);
            egui::Grid::new("pj_batch").num_columns(2).spacing(vec2(12.0, 9.0)).show(ui, |ui| {
                let all = || std::iter::once(("pdf", "PDF-Dokument")).chain(IMAGE_TYPES.iter().map(|t| (t.0, t.1))).chain(FILE_TYPES.iter().flat_map(|g| g.1).map(|t| (t.0, t.1)));
                ui.label(tr("Format:"));
                let now = all().find(|t| t.0 == self.format).map_or(String::new(), |t| with_ext(t.0, t.1));
                crate::app::syslook::combo("pj_batch_fmt").width(240.0).selected_text(now).show_ui(ui, |ui| {
                    for (ext, name) in all() {
                        ui.selectable_value(&mut self.format, ext, with_ext(ext, name));
                    }
                });
                ui.end_row();
                ui.label(tr("Inhalt:"));
                ui.gated(gate(self.drawn(), "Dieses Dateiformat enthält immer alle Punkte"), "Inhalt", |ui| {
                    let shown = if self.drawn() { self.view } else { Shown::Map };
                    crate::app::syslook::combo("pj_batch_view").width(240.0).selected_text(tr(if self.drawn() { shown.name() } else { "Alle Punkte" })).show_ui(ui, |ui| {
                        for (v, _, name) in Shown::ALL {
                            ui.selectable_value(&mut self.view, v, tr(name));
                        }
                    });
                });
                ui.end_row();
                ui.label(tr("Seiten:"));
                ui.horizontal(|ui| {
                    ui.sys_radio_value(&mut self.current_only, false, tr("Alle"));
                    ui.sys_radio_value(&mut self.current_only, true, tr("Nur die zuletzt gezeigte"));
                });
                ui.end_row();
            });
        });
        (!r.cancel, r.is("Dateien wählen …"))
    }
}

impl Mindfrei {
    pub(super) fn run_batch(&mut self, b: &Batch) {
        use crate::i18n::tr;
        let Some(files) = native::FileDlg::new().add_filter(tr("Alle Mindmaps"), crate::import::IMPORT_EXT).pick_files() else { return };
        let Some(dir) = native::FileDlg::new().set_title(tr("Zielordner für den Stapelexport")).pick_folder() else { return };
        let files: Vec<String> = files.iter().map(|f| f.to_string_lossy().to_string()).collect();
        let view = Shown::ALL.iter().find(|v| v.0 == b.view && b.drawn()).map_or("map", |v| v.1);
        let pages = if b.current_only { "current" } else { "all" };
        match self.s.execute("file.exportBatch", json!({"files": files, "format": b.format, "dir": dir.to_string_lossy(), "view": view, "pages": pages})) {
            Ok(v) => {
                let failed = v["failed"].as_array().cloned().unwrap_or_default();
                let done = crate::i18n::trf("{} exportiert, {} fehlgeschlagen", &[&v["exported"].as_u64().unwrap_or(0).to_string(), &failed.len().to_string()]);
                let first = failed.first().map(|f| (std::path::Path::new(f["file"].as_str().unwrap_or_default()).file_name().unwrap_or_default().to_string_lossy().into_owned(), f["error"].as_str().unwrap_or_default().to_string()));
                match first {
                    Some((name, e)) => self.failed(&format!("{done}. {name}: {}", crate::i18n::tr_dyn(&e))),
                    None => self.status = done,
                }
            }
            Err(e) => self.failed(&e),
        }
    }
}
