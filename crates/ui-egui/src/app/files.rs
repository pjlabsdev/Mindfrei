//! Öffnen, Speichern und Anfragen von außen.

use super::*;

impl Mindfrei {
    // ---------- Dateien ----------

    pub(super) fn load(&mut self, path: PathBuf) {
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
            match self.s.execute("file.import", json!({"path": path.to_string_lossy()})) {
                Ok(_) => {
                    self.clear_saved_backups();
                    self.after_document_change();
                    self.remember(&path);
                    self.status = format!("Importiert: {} – beim Speichern als .mm", path.display());
                }
                Err(e) => self.failed(&e),
            }
            return;
        }
        match Session::open(&path) {
            Ok(sess) => self.opened(sess, &path),
            // geschützte Datei: nach dem Kennwort fragen
            Err(e) if e == crate::crypt::NEEDS_PASSWORD => self.password_dlg = Some(protect::PasswordDlg::new(protect::PwKind::Open(path))),
            Err(e) => self.failed(&format!("Konnte die Datei nicht öffnen: {e}")),
        }
    }

    pub(super) fn opened(&mut self, mut sess: Session, path: &std::path::Path) {
        self.carry_recording(&mut sess);
        self.s = sess;
        self.clear_saved_backups();
        self.after_document_change();
        self.status = match self.s.map.count() {
            1 => format!("Geöffnet: {} (1 Punkt)", path.display()),
            n => format!("Geöffnet: {} ({} Punkte)", path.display(), n),
        };
        self.remember(path);
        if self.s.read_only {
            self.tell(notice::Kind::Partly, None, "Die Datei ist schreibgeschützt geöffnet. Zum Speichern unter ihrem Namen braucht es das Kennwort zum Ändern.");
        }
    }

    /// Eine andere Seite derselben Mindmap ist offen, oder es gibt eine mehr oder weniger. Mehrere
    /// Fenster dieser Mindmap bleiben zusammen.
    pub(super) fn after_page_change(&mut self) {
        let before = self.document;
        self.after_document_change();
        self.stay_together(before);
    }

    pub(super) fn after_document_change(&mut self) {
        self.disk_conflict = false;
        self.conflict_copies.clear();
        // erst jetzt weicht der Bereich „Datei“: Nach „Abbrechen“ im Dateifenster bleibt er wie in Word offen
        self.backstage = None;
        self.fresh = Default::default();
        self.news = Default::default();
        self.autosave_pause_until = 0.0;
        self.fit_next = true;
        self.open_fit = true;
        self.fit_grow = false;
        self.fit_sheet = false;
        self.edit = None;
        self.label_edit = None;
        self.view_root = None;
        self.multi.clear();
        self.link_from = None;
        self.sel_arrow = None;
        self.painter_from = None;
        self.format_clip = None;
        self.link_pick = None;
        self.present = None;
        self.drag_node = None;
        self.drag_group.clear();
        self.drag_pos = None;
        self.drag_bend = None;
        self.drag_part = None;
        self.last_layout = None;
        self.document = self.document.wrapping_add(1);
        self.glide.reset();
        self.flow.reset();
        self.ring = Default::default();
        self.center_on = None;
        self.sweep = None;
        self.prepare_view();
        // Fenster, die sich auf Punkte der alten Map beziehen, schließen
        self.formula_edit = None;
        self.tbl.cur = None;
        self.tbl.drag = None;
        self.tbl.dlg = None;
        self.tbl.preview = None;
        self.color_dlg = None;
        self.details = None;
        self.replace = None;
        self.page_rename = None;
        self.tb_edit = None;
        self.band_draft = None;
        self.review.forget();
        self.data.forget();
        self.gantt_view.closed.clear();
        self.board = Default::default();
        if self.view == View::Gantt {
            self.view = View::Map;
        }
        self.run_search();
    }

    /// Eine andere Seite ist offen, geblättert etwa im zweiten Fenster oder per MCP: Fenster für
    /// Punkte der bisherigen träfen dort andere Punkte mit derselben Kennung.
    fn close_topic_windows(&mut self) {
        let now = (self.document, self.s.map.page_index);
        if std::mem::replace(&mut self.windows_for, now) == now {
            return;
        }
        (self.formula_edit, self.details, self.img_crop, self.color_dlg) = (None, None, None, None);
        (self.tbl.cur, self.tbl.drag, self.tbl.dlg, self.tbl.preview) = (None, None, None, None);
        self.data.leave_page();
        self.synonyms.forget();
    }

    /// Alle gemerkten Punkt-Kennungen prüfen (nach Rückgängig, Befehlen, Laden).
    pub(crate) fn sanitize_ids(&mut self) {
        self.close_topic_windows();
        let m = &self.s.map;
        let ok = |id: NodeId| id < m.nodes.len() && m.nodes[id].alive;
        let fix = |o: &mut Option<NodeId>| {
            if o.is_some_and(|id| !ok(id)) {
                *o = None;
            }
        };
        fix(&mut self.view_root);
        fix(&mut self.link_from);
        fix(&mut self.center_on);
        let there = |page: usize, id: NodeId| m.page(page).and_then(|p| p.nodes.get(id)).is_some_and(|n| n.alive);
        self.link_pick = self.link_pick.filter(|&(page, id)| there(page, id));
        self.painter_from = self.painter_from.filter(|f| there(f.page, f.id));
        self.format_clip = self.format_clip.filter(|f| there(f.page, f.id));
        if self.drag_node.is_some_and(|id| !ok(id)) || self.drag_group.iter().any(|d| !ok(d.id)) {
            self.drag_group.clear();
            self.drag_node = None;
            self.drag_pos = None;
        }
        self.data.forget_topics(ok);
        self.multi.retain(|&id| ok(id));
        self.hits.retain(|&id| ok(id));
        let here = m.page_index;
        self.review.found.retain(|h| h.page != here || ok(h.id));
        self.review.stops.retain(|&(page, id)| page != here || ok(id));
        if self.edit.as_ref().is_some_and(|e| !ok(e.id)) {
            self.edit = None;
            self.label_edit = None;
        }
        if self.sel_arrow.is_some_and(|i| i >= m.arrows.len()) {
            self.sel_arrow = None;
        }
        if self.last_layout.as_ref().is_some_and(|l| l.placed.iter().any(|p| !ok(p.id))) {
            self.last_layout = None;
        }
    }

    /// Führt einen Engine-Befehl aus; geht er nicht, sagt ein Hinweis, warum.
    pub(super) fn exec(&mut self, id: &str, params: serde_json::Value) -> Option<serde_json::Value> {
        // jeder andere Befehl beendet das Zusammenfassen der Reglerschritte
        self.img_live = None;
        // Text einer Tabellenzelle, in der gerade geschrieben wird, gehört vorher in den Verlauf
        self.flush_cell();
        self.flush_date();
        let out = self.exec_now(id, params);
        self.sync_cell();
        out
    }

    /// Wie `exec`; bleibt dabei alles, wie es ist, sagt ein Hinweis, warum. `name`: Befehl, der in
    /// den Hinweis soll.
    pub(super) fn exec_or(&mut self, name: &str, id: &str, params: serde_json::Value, why: &str) {
        let before = self.s.revision();
        if self.exec(id, params).is_some() && self.s.revision() == before {
            self.no_change(gates::name_of(name), why);
        }
    }

    fn exec_now(&mut self, id: &str, params: serde_json::Value) -> Option<serde_json::Value> {
        // betroffener Punkt für die Meldung über nachgerückte Aufgaben
        let node = params.get("id").and_then(serde_json::Value::as_u64).map_or(self.s.sel, |i| i as usize);
        let before = self.s.revision();
        let page_before = (self.s.map.page_index, self.s.map.page_count());
        if id.starts_with("page.") {
            self.note_page();
        }
        let (sel, empty) = (self.s.sel, self.nothing_selected());
        let own = self.names_selected(&params);
        let format = spoken::Format::of(self);
        let ends = |app: &Self| app.sel_arrow.and_then(|i| app.s.map.arrows.get(i)).map(|a| (a.from, a.to, app.s.map.arrows.len()));
        let arrow = ends(self);
        match self.s.execute(id, params) {
            Ok(v) => {
                self.say_format(&format);
                // ein anderer Punkt ist ausgewählt (etwa ein neuer): alles Übrige ist es nicht mehr
                if self.s.sel != sel {
                    self.multi.clear();
                    self.sel_arrow = None;
                }
                if matches!(id, "node.task" | "task.link") {
                    let own = v.get("to").and_then(serde_json::Value::as_u64).unwrap_or(node as u64);
                    let n = v["moved"].as_array().map_or(0, |a| a.iter().filter(|m| m.as_u64() != Some(own)).count());
                    if n > 0 {
                        self.status = format!("Verknüpfte Aufgaben nachgerückt: {n}");
                    }
                }
                // Pfeil-Indizes verschieben sich, wenn Punkte oder Pfeile wegfallen
                if !id.starts_with("arrow.") && ends(self) != arrow {
                    self.sel_arrow = None;
                }
                // der Befehl galt dem ausgewählten Punkt oder hat einen anderen gewählt: zeigen, welcher
                // es ist. Befehle für die ganze Map lassen eine leere Auswahl leer.
                if self.s.sel != sel || own && self.s.revision() != before {
                    self.deselected = None;
                }
                // gemerkte Punkte gehören zur Seite von vorher, hier trüge ein anderer dieselbe Nummer
                if page_before != (self.s.map.page_index, self.s.map.page_count()) {
                    self.view_root = None;
                    self.multi.clear();
                    (self.sel_arrow, self.center_on, self.mini_hidden_for) = (None, None, None);
                    // eine leere Auswahl bleibt leer
                    self.deselected = empty.then_some(self.s.sel);
                    (self.review.balloon, self.review.comment, self.review.change) = (None, None, None);
                    if self.link_from.take().is_some() {
                        self.tell(notice::Kind::Blocked, gates::name_of("arrow.start"), "Eine Beziehung verbindet nur Punkte derselben Seite. Auf eine andere Seite führt „Link zu Punkt“.");
                    }
                    self.gantt_view.closed.clear();
                }
                // Link und kopiertes Format reichen auf andere Seiten; ändern sich die Seiten, stimmt die gemerkte nicht mehr
                if !matches!(id, "page.switch" | "page.rename") && (id.starts_with("page.") || page_before != (self.s.map.page_index, self.s.map.page_count())) {
                    (self.link_pick, self.painter_from, self.format_clip) = (None, None, None);
                }
                // Rückgängig über einen Seitenwechsel: Auswahl und Fenster gehören zur alten Seite
                if matches!(id, "edit.undo" | "edit.redo") && page_before != (self.s.map.page_index, self.s.map.page_count()) {
                    self.s.sel = self.s.map.root;
                    let view = self.view;
                    self.after_page_change();
                    self.view = view;
                }
                self.sanitize_ids();
                self.handle_requests();
                self.run_search();
                Some(v)
            }
            Err(e) => {
                self.failed(&e);
                None
            }
        }
    }

    /// Meint der Befehl ausdrücklich den ausgewählten Punkt?
    pub(super) fn names_selected(&self, params: &serde_json::Value) -> bool {
        let sel = Some(self.s.sel as u64);
        params["id"].as_u64() == sel || params["ids"].as_array().is_some_and(|a| a.iter().any(|v| v.as_u64() == sel))
    }

    pub(super) fn handle_requests(&mut self) {
        for r in std::mem::take(&mut self.s.ui_requests) {
            match r {
                engine::UiRequest::Dialog("open") => self.request(Pending::Open),
                engine::UiRequest::Dialog("password") => self.password_dlg = Some(protect::PasswordDlg::new(protect::PwKind::Set)),
                engine::UiRequest::Dialog(d) => {
                    if !self.open_data_dialog(d) {
                        self.save(true);
                    }
                }
                engine::UiRequest::Edit(id) => self.start_edit(id, false, None),
            }
        }
    }

    /// Ist ein Fenster offen, dessen Eingaben erst „OK“ übernimmt?
    pub(super) fn window_edits(&self) -> bool {
        self.formula_edit.is_some() || self.tbl.dlg.is_some() || matches!(&self.sheet_dlg, Some(sheet_ui::SheetDlg::Fields(f)) if f.changed())
    }

    /// Speichern, Öffnen oder Schließen ging nicht: In einer offenen Rückfrage steht der Grund dort,
    /// sonst als Hinweis.
    #[track_caller]
    fn not_saved(&mut self, why: String) {
        if self.confirm {
            self.dialog_error = Some(crate::i18n::tr_dyn(&why).to_string());
            self.status = why;
        } else {
            self.failed(&why);
        }
    }

    /// Offene Eingaben (Punkttext, Schriftkopf, Kopfzeile, Kanban-Karte, Seitenname) gehören zu dem
    /// Dokument, das gleich gespeichert, geschlossen oder ersetzt wird.
    pub(super) fn commit_document_edits(&mut self) -> bool {
        if self.window_edits() {
            const WHY: &str = "Bitte zuerst die Bearbeitung übernehmen oder abbrechen.";
            if self.confirm {
                self.not_saved(WHY.into());
            } else {
                self.refuse(None, WHY);
            }
            return false;
        }
        self.commit_edit();
        self.flush_date();
        self.commit_tb_edit();
        self.commit_band();
        self.finish_card(true);
        self.commit_new_col();
        self.commit_page_rename()
    }

    pub(super) fn save(&mut self, as_new: bool) -> bool {
        self.save_with(as_new, 0)
    }

    /// AutoSpeichern: höchstens alle zehn Minuten eine Fassung im Versionsverlauf, sonst
    /// verdrängen wenige Minuten Arbeit alle älteren Fassungen.
    pub(super) fn save_auto(&mut self) -> bool {
        if self.window_edits() {
            return false;
        }
        let (told, notice) = (self.status.clone(), self.notice.clone());
        let saved = self.save_with(false, 600);
        if !saved && self.status == told {
            // derselbe Fehler wie beim letzten Versuch: nicht alle halbe Minute neu einblenden
            self.notice = notice;
        }
        saved
    }

    fn save_with(&mut self, as_new: bool, version_every: u64) -> bool {
        if !self.commit_document_edits() {
            return false;
        }
        if self.s.read_only && !as_new && self.s.path.is_some() {
            // AutoSpeichern bleibt still: gefragt wird, wenn jemand ausdrücklich speichert
            if version_every == 0 {
                self.confirm = false;
                self.open_data_dialog("unlock");
            }
            return false;
        }
        let path = if as_new || self.s.path.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                native::FileDlg::new()
                    .add_filter(crate::i18n::tr("Mindmap (Freeplane/FreeMind)"), &["mm"])
                    .set_directory(self.save_dir())
                    .set_file_name(format!("{}.mm", self.doc_name()))
                    .save_file()
            }
            #[cfg(target_arch = "wasm32")]
            {
                None
            }
        } else {
            self.s.path.clone()
        };
        let Some(path) = path else { return false };
        // „Speichern unter“: das Dateifenster des Systems hat das Ersetzen schon bestätigt
        self.save_file(path, as_new, version_every)
    }

    /// Schreibt die Map nach `path`; `replace` ersetzt auch eine Datei, die inzwischen ein anderes
    /// Programm geändert hat.
    pub(super) fn save_file(&mut self, mut path: PathBuf, replace: bool, version_every: u64) -> bool {
        if path.extension().is_none() {
            path.set_extension("mm");
        }
        // wie in Word: Zwei Fenster mit verschiedenem Inhalt schrieben sonst abwechselnd in dieselbe Datei
        #[cfg(not(target_arch = "wasm32"))]
        if windows::taken_elsewhere(self, &path) {
            self.not_saved("Diese Datei ist in einem anderen Fenster offen. Bitte einen anderen Namen wählen oder sie dort zuerst schließen.".into());
            return false;
        }
        // steht als Verfasser der Fassung in der Datei
        self.s.author = self.comment_author();
        let saved = if replace { self.s.save_over(path.clone()) } else { self.s.save_to(path.clone()) };
        match saved {
            Ok(()) => {
                self.disk_conflict = false;
                self.autosave_pause_until = 0.0;
                self.clear_saved_backups();
                self.status = format!("Gespeichert: {}", path.display());
                self.remember(&path);
                // Versionsverlauf: jede gespeicherte Fassung (ohne Kennwortschutz) im Datenordner
                #[cfg(not(target_arch = "wasm32"))]
                if self.s.password.is_none() {
                    if let Some(dir) = extras::data_dir() {
                        let _ = crate::more::VERSIONS_BASE.set(dir.join("Versionen"));
                        if !crate::more::version_within(&path, version_every) {
                            if let Err(e) = crate::more::backup(&path, 50) {
                                self.failed(&format!("Die Datei ist gespeichert, im Versionsverlauf fehlt diese Fassung aber: {e}"));
                            }
                        }
                    }
                }
                true
            }
            Err(e) if e == crate::engine::GONE_FROM_DISK => {
                (self.disk_conflict, self.disk_gone, self.disk_merge) = (true, true, false);
                self.status = crate::i18n::tr("Nicht gespeichert: Die Datei liegt nicht mehr an ihrem Ort").into();
                false
            }
            // AutoSpeichern fragt nicht: Die fremde Fassung kommt gleich von selbst herein
            Err(e) if e == crate::engine::CHANGED_ON_DISK && version_every > 0 && self.s.can_take_over() => false,
            Err(e) if e == crate::engine::CHANGED_ON_DISK => {
                (self.disk_conflict, self.disk_gone, self.disk_merge) = (true, false, self.s.mergeable().is_ok());
                self.status = crate::i18n::tr("Nicht gespeichert: Die Datei wurde von einem anderen Programm geändert").into();
                false
            }
            Err(e) => {
                self.not_saved(format!("Speichern fehlgeschlagen: {e}"));
                false
            }
        }
    }
}
