//! Rückfragen vor Aktionen und Tastenkürzel.

use super::*;

mod basic;
mod title_block;
pub(super) mod word;
mod writing;
pub(super) use writing::pick_sentence;

/// Tasten, bei denen eine zusätzliche Zusatztaste ein anderes Kürzel ergibt.
fn strict(k: Key) -> bool {
    (Key::A..=Key::Z).contains(&k) || matches!(k, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::Enter)
}

/// Das getippte Zeichen, mit dem man ohne Eingabefeld gleich losschreibt.
fn typed(ctx: &egui::Context) -> Option<String> {
    ctx.input_mut(|i| {
        let mut t = None;
        i.events.retain(|e| match e {
            egui::Event::Text(s) if t.is_none() && !s.trim().is_empty() && (cfg!(target_os = "macos") || !(i.modifiers.alt && !i.modifiers.ctrl)) => {
                t = Some(s.clone());
                false
            }
            _ => true,
        });
        t
    })
}

impl Mindfrei {
    pub(super) fn request(&mut self, p: Pending) {
        // eine offene Rückfrage nicht durch eine zweite ersetzen
        if self.confirm || self.recovery.is_some() {
            return;
        }
        // was ein eigenes Fenster bekommt, ersetzt hier nichts
        #[cfg(not(target_arch = "wasm32"))]
        if self.elsewhere(&p) {
            return;
        }
        self.replace_with(p);
    }

    /// Wie `request`, aber immer in diesem Fenster.
    pub(super) fn replace_with(&mut self, p: Pending) {
        if self.confirm || self.recovery.is_some() || !self.commit_document_edits() {
            return;
        }
        self.post_drafts();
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

    /// Fragt nach der Datei zum Öffnen oder Importieren.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn pick_map(import: bool) -> Option<PathBuf> {
        let d = native::FileDlg::new();
        if import {
            return d.add_filter(crate::i18n::tr("Mindmaps und Gliederungen"), crate::import::IMPORT_EXT).pick_file();
        }
        d.add_filter(crate::i18n::tr("Alle Mindmaps"), crate::import::IMPORT_EXT)
            .add_filter("Mindfrei / Freeplane (.mm)", &["mm"])
            .add_filter("EdrawMind (.emmx)", &["emmx"])
            .add_filter("XMind (.xmind)", &["xmind"])
            .add_filter("MindManager (.mmap)", &["mmap"])
            .pick_file()
    }

    pub(super) fn do_pending(&mut self, p: Pending) {
        match p {
            Pending::Open => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = Self::pick_map(false) {
                    self.load(p);
                }
            }
            Pending::OpenPath(p) => self.load(PathBuf::from(p)),
            Pending::Import => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = Self::pick_map(true) {
                    // eine Mindmap wird geöffnet, samt Frage nach dem Kennwort
                    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
                        return self.load(p);
                    }
                    match self.s.execute("file.import", json!({"path": p.to_string_lossy()})) {
                        Ok(_) => {
                            self.clear_saved_backups();
                            self.after_document_change();
                            self.remember(&p);
                            self.status = match self.s.map.count() {
                                1 => format!("Importiert: {} (1 Punkt)", p.display()),
                                n => format!("Importiert: {} ({} Punkte)", p.display(), n),
                            };
                        }
                        Err(e) => self.failed(&e),
                    }
                }
            }
            Pending::Own(name) => {
                if let Err(e) = self.s.execute("file.new", json!({"own": name})) {
                    return self.failed(&e);
                }
                self.clear_saved_backups();
                self.after_document_change();
                self.status = crate::i18n::trf("Neue Mindmap: {}", &[&name]);
            }
            Pending::Template(i) => {
                if let Err(e) = self.s.execute("file.new", json!({"template": i})) {
                    return self.failed(&e);
                }
                self.clear_saved_backups();
                // Texte der Vorlage in der Sprache der Oberfläche
                crate::templates::localize(&mut self.s.map, |s| crate::i18n::tr(s).to_string());
                if let Some(f) = self.default_font.clone() {
                    self.s.map.style.font = Some(f);
                    self.s.dirty = false;
                }
                #[cfg(target_arch = "wasm32")]
                self.apply_default_grid();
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

    /// Steht gerade das Fenster der Suche nach Updates vor dem Beenden?
    fn asks_before_quitting(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        let asks = self.updates.show && self.updates.leaving();
        #[cfg(target_arch = "wasm32")]
        let asks = false;
        asks
    }

    /// Ein Dialog oder eine Rückfrage ist offen: die Map dahinter nicht verändern.
    pub(super) fn modal_open(&self) -> bool {
        self.password_dlg.is_some() || self.confirm || self.show_help || self.show_about || self.missing.is_some() || self.clearing || self.risky.is_some() || self.replace.is_some() || self.recovery.is_some() || self.formula_edit.is_some() || self.tbl.dlg.is_some() || self.tb_edit.is_some() || self.tools.open() || self.content.dialog_open() || self.spell.dialog_open() || self.synonyms.dialog_open() || self.personal_dlg.is_some() || self.data.dialog_open() || self.review.dialog_open() || self.img_crop.is_some() || self.crash_report.is_some() || self.sheet_dlg.is_some() || self.color_dlg.is_some() || self.quick_dlg.is_some() || self.macros.is_open() || self.details.is_some() || self.settings_import_open() || self.asks_before_quitting()
    }

    /// Wie [`Self::modal_open`], dazu alles, was sonst als Fenster davor steht: die Suche nach Updates,
    /// eine auf der Platte geänderte Datei, die Frage beim Einfügen.
    pub(super) fn window_in_front(&self, ctx: &egui::Context) -> bool {
        self.modal_open() || ctx.memory(|m| m.top_modal_layer().is_some())
    }

    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        // Bei Buchstaben, Pfeilen und Eingabe zählen die Zusatztasten genau: Strg+Umschalt+P ist nicht
        // Strg+P. Bei Zeichen wie „+“ gehört Umschalt auf manchen Tastaturen dazu.
        let consume = |m: Modifiers, k: Key| ctx.input_mut(|i| if strict(k) { exact::take(i, m, k) } else { i.consume_key(m, k) });

        let text_focus = ctx.memory(|m| m.focused().is_some());
        // im Datei-Bereich begonnene Aufnahme eines Tastenkürzels endet mit dessen Verlassen
        self.key_rec.recording &= self.show_help;
        // Rückfragen, Hilfe und „Ersetzen“ offen: die Map dahinter nicht verändern
        let modal = self.window_in_front(ctx);
        // Esc bricht zuerst das Ziehen eines Seitenreiters ab
        if self.page_drag.is_some() && consume(Modifiers::NONE, Key::Escape) {
            self.page_drag = None;
        }

        // Speichern geht immer
        if consume(shift_cmd, Key::S) {
            self.save(true);
        }
        if consume(cmd, Key::S) {
            // wie in Word: Speichern unterbricht das Schreiben nicht
            self.hold_writing(ctx);
            self.save(false);
        }
        self.poll_paste(ctx);
        self.field_keys(ctx);
        self.on_card(|app| app.text_keys(ctx));
        if modal {
            return;
        }
        self.table_keys(ctx);
        self.on_card(|app| app.writing_keys(ctx));
        if !text_focus {
            self.title_block_keys(ctx);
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
                // wie in Word: gibt es nichts wiederherzustellen, noch einmal der letzte Schritt
                if self.s.redo.is_empty() && self.s.repeats() {
                    self.run("edit.repeat");
                } else {
                    self.redo();
                }
            }
        }
        if self.edit.is_none() && !text_focus && !self.key_rec.recording {
            // eigene Tastenkürzel gehen den eingebauten vor
            for (combo, id) in self.custom_keys.clone() {
                if let Some((m, k)) = tools::parse_combo(&combo) {
                    if ctx.input_mut(|i| exact::take(i, m, k)) {
                        self.run(&id);
                    }
                }
            }
        }
        if self.edit.is_none() && !text_focus {
            // Auswählen und Ordnen wie in anderen Mindmap-Programmen (genauere Tasten zuerst)
            let cmd_alt = Modifiers::COMMAND | Modifiers::ALT;
            let ctrl_m = if cfg!(target_os = "macos") { "window.minimize" } else { "node.indent" };
            // ⌥⌘A ist auf dem Mac wie in Word der Kommentar
            let next_level = if cfg!(target_os = "macos") { cmd | Modifiers::CTRL } else { cmd_alt };
            let keys: [(Modifiers, Key, &str); 12] = [
                // wie „Zurück“ in Word
                (cmd_alt, Key::Z, returning::LAST_EDIT),
                (Modifiers::ALT, Key::ArrowLeft, link_back::ID),
                (next_level, Key::A, "select.nextLevel"),
                (shift_cmd, Key::A, "select.sameLevel"),
                (Modifiers::ALT, Key::A, "select.sameType"),
                (shift_cmd, Key::Home, "node.moveTop"),
                (shift_cmd, Key::End, "node.moveBottom"),
                (cmd_alt, Key::Enter, "edit.addMultiple"),
                (shift_cmd, Key::E, "track.set"),
                // wie in Word: Einzug (Windows, Linux) bzw. Fenster ablegen (Mac)
                (shift_cmd, Key::D, "edit.duplicate"),
                (cmd, Key::M, ctrl_m),
                (shift_cmd, Key::M, "node.outdent"),
            ];
            for (m, k, id) in keys {
                if ctx.input_mut(|i| exact::take(i, m, k)) {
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
        self.word_file_keys(ctx);
        if consume(Modifiers::NONE, Key::F12) {
            self.save(true);
        }
        // Menüband ein-/ausblenden wie in Word: Strg+F1, auf dem Mac ⌥⌘R
        if consume(cmd, Key::F1) || (cfg!(target_os = "macos") && consume(cmd | Modifiers::ALT, Key::R)) {
            self.run("view.ribbon");
        }
        // Bedienungshilfe an der Stelle, an der man gerade ist
        if consume(Modifiers::NONE, Key::F1) {
            self.run("help.manual");
        }
        // Strg+Umschalt+N ist die Formatvorlage „Standard“
        if !ctx.input(|i| i.modifiers.shift) && consume(cmd, Key::N) {
            // wie „Datei › Neu“: leere Vorlage mit der eingestellten Standardschrift
            self.request(Pending::Template(0));
        }
        if consume(cmd | Modifiers::ALT, Key::F) {
            self.run("view.focus");
        }
        // „Schriftart“ wie in Word, auch wenn gerade ein Feld den Tastaturfokus hat
        for (m, k) in [(cmd, Key::D), (shift_cmd, Key::F), (shift_cmd, Key::P)] {
            if ctx.input_mut(|i| exact::take(i, m, k)) {
                // beim Schreiben gilt das Fenster dem Punkt, sein Text ist dann übernommen
                self.commit_edit();
                self.run("dialog.font");
            }
        }
        if consume(cmd, Key::F) {
            self.run("find");
        }
        if consume(cmd, Key::H) {
            self.run("find.replace");
        }
        if consume(Modifiers::SHIFT, Key::F5) {
            self.run("view.presentFrom");
        }
        // wie in Word, auch auf dem Mac mit Ctrl
        if consume(Modifiers::CTRL | Modifiers::ALT, Key::Space) {
            self.hold_writing(ctx);
            self.run("speech.toggle");
        }
        if consume(Modifiers::SHIFT, Key::F7) {
            self.run(synonyms_ui::ID);
        }
        if consume(Modifiers::NONE, Key::F7) {
            self.run("spell.dialog");
        }
        if consume(Modifiers::NONE, Key::F5) {
            self.run("view.present");
        }
        self.window_keys(ctx);
        if consume(cmd, Key::Equals) || consume(cmd, Key::Plus) {
            self.run("view.zoomIn");
        }
        if consume(cmd, Key::Minus) {
            self.run("view.zoomOut");
        }

        // in einer Tabelle gehören die übrigen Tasten den Zellen, nicht dem Punkt
        if self.edit.is_some() || text_focus || self.cell_cursor().is_some() {
            return;
        }
        if self.menu_keys(ctx) {
            return;
        }
        self.slide_keys(ctx);
        self.comment_keys(ctx);
        self.basic_keys(ctx);
        self.word_topic_keys(ctx);
        // nur Ansichten mit Texteditor dürfen Bearbeiten auslösen
        let can_edit = matches!(self.view, View::Map | View::Outline);
        // Tasten ohne jede Zusatztaste (Umschalt+Tab ist kein Tab)
        let plain = |k: Key| ctx.input_mut(|i| exact::take(i, Modifiers::NONE, k));
        // Zwischenablage: egui liefert Kopieren/Ausschneiden/Einfügen als eigene Ereignisse
        self.clipboard_events(ctx);
        if consume(cmd, Key::PageDown) {
            self.run("page.next");
        }
        if consume(cmd, Key::PageUp) {
            self.run("page.prev");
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
        if consume(shift_cmd, Key::W) {
            self.run(group::WORDS_ONLY);
        }
        if consume(cmd, Key::U) {
            self.run("node.underline");
        }
        // Tastenkürzel wie in Word
        if consume(shift_cmd, Key::C) {
            self.run("format.copy");
        }
        if cfg!(target_os = "macos") && consume(shift_cmd, Key::V) {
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
        if super::writing::comment_key(ctx) {
            self.run("node.commentEdit");
        }
        // Strg+Alt+Pfeil: gewählten Punkt frei verschieben (10 px) – vor Strg+Pfeil prüfen,
        // denn egui übersieht beim Vergleich zusätzliche Alt-Tasten
        for (k, dx, dy) in [(Key::ArrowUp, 0.0, -10.0), (Key::ArrowDown, 0.0, 10.0), (Key::ArrowLeft, -10.0, 0.0), (Key::ArrowRight, 10.0, 0.0)] {
            if ctx.input(|i| i.modifiers.alt) && consume(Modifiers::COMMAND | Modifiers::ALT, k) {
                self.nudge(dx, dy);
            }
        }
        if consume(cmd, Key::ArrowUp) {
            self.run("node.up");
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
            self.go_to_edge(false);
        }
        if consume(cmd, Key::ArrowDown) {
            self.run("node.down");
        }
        for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
            if plain(k) {
                self.navigate(k);
            }
        }
        if !can_edit {
            self.view_keys(ctx);
        } else if self.no_topic() && !ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.keys_without_topic(ctx);
        } else if plain(Key::Tab) || plain(Key::Insert) {
            self.add_child();
        } else if plain(Key::Enter) {
            self.add_sibling();
        } else if consume(Modifiers::SHIFT, Key::Enter) {
            self.run("node.before");
        } else if consume(cmd, Key::Enter) {
            self.run("node.parent");
        } else if plain(Key::F2) {
            self.run("node.edit");
        } else if plain(Key::Delete) || plain(Key::Backspace) {
            self.run("node.delete");
        } else if plain(Key::Space) {
            self.run("node.fold");
        } else if plain(Key::Escape) {
            if self.dragging() {
                // bricht nur das Ziehen ab (auf der Map siehe `abort_drag`), die Auswahl bleibt
                self.outline_drag = None;
            } else if egui::Popup::is_any_open(ctx) {
                // Esc schließt erst das offene Menü, nicht gleich das Register dahinter. Die Taste ist
                // hier schon verbraucht, das Menü sieht sie nicht mehr: also selbst schließen.
                egui::Popup::close_all(ctx);
            } else if self.tb_tools {
                self.close_title_block();
            } else if self.page_tools {
                self.close_page_tools();
            } else if self.grid_tab_shown() {
                self.close_grid_tools();
            } else if self.zen {
                self.run("view.zen");
            } else if self.link_from.take().is_some() || self.painter_from.take().is_some() || self.link_pick.take().is_some() {
            } else if !self.multi.is_empty() {
                self.multi.clear();
            } else if self.sel_arrow.take().is_some() {
            } else if self.view_root.is_some() {
                self.end_focus();
            } else {
                self.mini_hidden_for = Some(self.s.sel);
                self.end_search();
            }
        } else {
            // Direkt lostippen ersetzt den Text des gewählten Knotens
            if let Some(t) = typed(ctx) {
                // Verlaufsschritt entsteht erst beim Übernehmen, Esc verwirft ohne Spuren
                self.start_edit(self.s.sel, false, Some(t));
            }
        }
    }

    // ---------- Oberfläche ----------

    /// Verlaufsschritt erst bei der ersten echten Änderung, nicht schon beim Hineinklicken.
    pub(super) fn panel_snap(&mut self, resp: &egui::Response) {
        self.panel_snap_as(resp, resp.changed(), "Eigenschaften");
    }

    /// Wie [`Self::panel_snap`], mit eigenem Namen des Schritts; `changed`: das Feld ändert gleich die Map.
    pub(super) fn panel_snap_as(&mut self, resp: &egui::Response, changed: bool, label: &str) {
        if changed {
            if !self.panel_snapshot {
                self.s.checkpoint(label);
                self.panel_snapshot = true;
            }
            self.s.dirty = true;
        }
        if resp.lost_focus() || resp.drag_stopped() || (!resp.has_focus() && !resp.dragged() && changed) {
            self.panel_snapshot = false;
        }
    }
}
