//! Fassungen derselben Mindmap zusammenführen: wenn jemand die Datei inzwischen geändert hat, und auf
//! Wunsch mit einer Konfliktkopie.

use super::*;

mod watch;
pub(super) use watch::{Fresh, Watch};

impl Mindfrei {
    /// Übernimmt, was inzwischen in der Datei steht, und speichert das Ergebnis.
    pub(super) fn merge_and_save(&mut self) -> bool {
        // die fremde Fassung bleibt auch für sich im Versionsverlauf
        #[cfg(not(target_arch = "wasm32"))]
        if let (Some(path), None, Some(dir)) = (self.s.path.clone(), &self.s.password, extras::data_dir()) {
            let _ = crate::more::VERSIONS_BASE.set(dir.join("Versionen"));
            if let Err(e) = crate::more::backup(&path, 50) {
                self.failed(&format!("Zusammenführen fehlgeschlagen: {e}"));
                return false;
            }
        }
        let Some(told) = self.merge_versions(json!({})) else { return false };
        // hat inzwischen wieder jemand gespeichert, fragt Mindfrei erneut
        let saved = self.save(false);
        if saved {
            self.status = told;
        }
        saved
    }

    /// „Andere Fassung zusammenführen …“: die Datei dazu wählen.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn pick_version_to_merge(&mut self) {
        if !self.commit_document_edits() {
            return;
        }
        let picked = native::FileDlg::new().add_filter(crate::i18n::tr("Mindmap (Freeplane/FreeMind)"), &["mm"]).set_directory(self.save_dir()).pick_file();
        if let Some(p) = picked {
            if let Some(told) = self.merge_versions(json!({"path": p.to_string_lossy()})) {
                self.status = told;
            }
        }
    }

    /// Führt zusammen und sagt, was dabei herauskam.
    fn merge_versions(&mut self, params: serde_json::Value) -> Option<String> {
        self.s.author = self.comment_author();
        let r = self.exec("file.mergeVersions", params)?;
        self.merged();
        Some(told(&r))
    }

    /// Nach dem Zusammenführen: Beziehungen der anderen Fassung können vor der ausgewählten stehen.
    fn merged(&mut self) {
        self.sel_arrow = None;
        self.multi.retain(|&i| self.s.map.nodes.get(i).is_some_and(|n| n.alive));
    }

    /// Eine Konfliktkopie liegt neben der Mindmap: anbieten, sie zu übernehmen.
    pub(super) fn conflict_copy_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        const KEEP: &str = "Kopie behalten";
        let Some(copy) = self.conflict_copies.first().cloned().filter(|_| !self.confirm && !self.disk_conflict && self.recovery.is_none() && self.password_dlg.is_none()) else { return };
        let file = copy.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (what, why) = (
            crate::i18n::trf("Zu „{}“ gibt es eine zweite Fassung: „{}“.", &[&self.title_text(), &file]),
            crate::i18n::tr("Meist entsteht sie, wenn zwei Personen gleichzeitig speichern. Beim Zusammenführen kommen ihre Änderungen in diese Mindmap, und die Kopie wandert in den Versionsverlauf."),
        );
        let r = Dialog::new("Mindfrei").id("konfliktkopie").width(420.0).button("Zusammenführen", Role::Default).button(KEEP, Role::Cancel).show(ctx, |ui| {
            ui.label(crate::app::dialog::lead(ui, what));
            ui.add_space(2.0);
            dialog::hint(ui, why);
        });
        if r.is("Zusammenführen") {
            self.conflict_copies.remove(0);
            self.merge_copy(&copy);
        } else if r.cancel || r.is(KEEP) {
            self.conflict_copies.remove(0);
        }
    }

    /// Übernimmt eine Konfliktkopie, speichert und räumt sie weg. Geht etwas schief, bleibt sie liegen.
    fn merge_copy(&mut self, copy: &std::path::Path) {
        if !self.commit_document_edits() {
            return;
        }
        let Some(told) = self.merge_versions(json!({"path": copy.to_string_lossy()})) else { return };
        if !self.save(false) {
            return;
        }
        self.status = told;
        #[cfg(not(target_arch = "wasm32"))]
        if let Err(e) = self.s.put_away(copy) {
            self.failed(&format!("Zusammengeführt, aber die Kopie liegt noch im Ordner: {e}"));
        }
    }
}

/// Das Ergebnis in einem Satz je Sache.
fn told(r: &serde_json::Value) -> String {
    use crate::i18n::{tr, trf};
    let n = |k: &str| r[k].as_u64().unwrap_or(0);
    if ["changed", "added", "removed", "conflicts", "kept", "unmoved"].iter().all(|k| n(k) == 0) {
        return tr("Zusammengeführt: Die andere Fassung enthielt nichts Neues").into();
    }
    let mut out = vec![trf("Zusammengeführt: {} geändert, {} neu, {} entfernt", &[&n("changed"), &n("added"), &n("removed")])];
    if n("conflicts") > 0 {
        out.push(trf("Von beiden geändert: {}, die andere Fassung steht unter „Überprüfen“", &[&n("conflicts")]));
    }
    if n("kept") > 0 {
        out.push(trf("Trotz Löschens behalten, weil daran gearbeitet wurde: {}", &[&n("kept")]));
    }
    if n("unmoved") > 0 {
        out.push(trf("Nicht verschoben, weil beide gegensätzlich verschoben haben: {}", &[&n("unmoved")]));
    }
    out.join(". ")
}

#[cfg(test)]
mod tests;
