//! Ein Bild der App: Fenster, Leisten, Dialoge, Einstellungen sichern.

use super::*;

/// So breit lässt sich ein Seitenbereich höchstens ziehen: die Hälfte des Platzes, damit die
/// Arbeitsfläche sichtbar bleibt, auch wenn das Fenster danach kleiner wird.
pub(super) fn pane_max(root: &egui::Ui, usual: f32) -> f32 {
    (root.available_width() / 2.0).max(usual)
}

/// Schmaler passen die Zeilen des Eigenschaftsfensters nicht mehr nebeneinander.
const INSPECTOR_MIN: f32 = 300.0;

impl Mindfrei {
    /// Fenster und Rückfragen über der Arbeitsfläche (auch im Zen-Modus).
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        self.replace_window(ctx);
        self.formula_window(ctx);
        self.table_dialogs(ctx);
        self.recovery_dialog(ctx);
        self.password_dialog(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.auto_update_tick(ctx);
            self.update_window(ctx);
        }
        self.confirm_dialog(ctx);
        self.disk_conflict_dialog(ctx);
        self.conflict_copy_dialog(ctx);
        self.paste_ask_dialog(ctx);
        self.quick_window(ctx);
        self.details_window(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.settings_import_dialog(ctx);
        self.help_windows(ctx);
        self.tools_window(ctx);
        self.macro_window(ctx);
        self.content_windows(ctx);
        self.spell_window(ctx);
        self.synonyms_window(ctx);
        self.personal_window(ctx);
        self.data_windows(ctx);
        self.count_window(ctx);
        self.sheet_window(ctx);
        self.crop_window(ctx);
        self.follow_dropper();
        #[cfg(not(target_arch = "wasm32"))]
        self.follow_screenshot(ctx);
        self.color_window(ctx);
        self.crash_window(ctx);
        self.poll_reminders(ctx);
        self.log_window(ctx);
        chrome::palette(self, ctx);
    }
}

/// Nur im Browser: Dort gibt es kein weiteres Fenster, sonst verteilt `windows::Windows`.
#[cfg(target_arch = "wasm32")]
impl eframe::App for Mindfrei {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.watched_frame(root);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.menubar_input(ctx, raw);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.keep_view();
        eframe::set_value(storage, eframe::APP_KEY, &self.current_settings());
    }
}

impl Mindfrei {
    /// Ein ganzes Bild der App (ohne eframe, damit es auch in Tests läuft).
    pub(crate) fn frame_ui(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        still::begin(&ctx);
        clicks::tick(&ctx);
        let held = exact::settle(&ctx);
        let before = self.writing_in_map();
        self.note_picked();
        let area = self.frame_body(root);
        self.auto_correct(&ctx);
        self.remember_field(&ctx);
        self.note_view();
        #[cfg(not(target_arch = "wasm32"))]
        self.take_outside();
        self.watch_tick(&ctx);
        // zuletzt: Der Hinweis liegt über allem und kennt jeden Klick dieses Bildes
        self.notice_ui(&ctx, area);
        self.spoken_ui(&ctx);
        focus_shown::ring(&ctx, &ribbon::Tok::of(self.theme()));
        self.stills.check(&ctx);
        let coming = self.edit.as_ref().is_some_and(|e| e.focus) || self.label_edit.as_ref().is_some_and(|e| e.focus);
        in_turn::between_fields(&ctx, coming || before && !self.writing_in_map());
        exact::restore(&ctx, held);
    }

    /// Ist gerade ein Punkt, eine Beschriftung oder eine Tabellenzelle zum Schreiben offen?
    pub(super) fn writing_in_map(&self) -> bool {
        self.edit.is_some() || self.label_edit.is_some() || self.tbl.cur.as_ref().is_some_and(|c| c.edit.is_some())
    }

    /// Das Fenster soll zu. Laufende Eingaben zählen mit: erst übernehmen, dann nach Änderungen fragen.
    fn closing(&mut self, ctx: &egui::Context) -> Leaving {
        self.keep_view();
        if self.allow_close {
            return Leaving::Goes;
        }
        let settled = self.commit_document_edits();
        if settled {
            self.post_drafts();
            // ein weiteres Fenster zeigt dieselbe Mindmap und behält die Änderungen
            #[cfg(not(target_arch = "wasm32"))]
            let kept = windows::has_more(self.twin);
            #[cfg(target_arch = "wasm32")]
            let kept = false;
            if !self.s.dirty || kept {
                return Leaving::Goes;
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if settled {
            if self.present.take().is_some() {
                // Präsentation beenden: Vollbild nur behalten, wenn der Zen-Modus es will
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            }
            self.request(Pending::Close);
        }
        Leaving::Stays
    }

    /// Alles außer dem Hinweis. Ergebnis: die Fläche, an deren oberem Rand er erscheint.
    fn frame_body(&mut self, root: &mut egui::Ui) -> Rect {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        self.apply_behaviour();
        self.sync_fonts(ctx);
        self.flush_left_date(ctx);
        self.flush_closed_band(ctx);
        self.leave_fields(ctx);
        self.pause_writing(ctx);
        self.menubar_run(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.take_opened_files(ctx);
        #[cfg(target_os = "macos")]
        mindfrei_core::watch::step("Abfragen beim System", || chrome::lights::center(ctx));
        #[cfg(not(target_arch = "wasm32"))]
        self.print_tick();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.leaving = self.closing(ctx);
        }
        // Auf dem Mac steht der Titel nur in Listen unter dem Namen des Programms (Menü Fenster, Dock)
        let title = if cfg!(target_os = "macos") {
            self.window_title()
        } else {
            format!("{}{} – Mindfrei", if self.s.dirty { "● " } else { "" }, self.window_title())
        };
        if self.last_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        let dark = self.ui_dark();
        ribbon::set_ui_dark(dark);
        icons::set_modes(dark, self.canvas_dark());
        #[cfg(not(target_arch = "wasm32"))]
        render::PAPER.set(Some(self.paper_mode()));
        #[cfg(not(target_arch = "wasm32"))]
        mindfrei_core::office::set_language(&self.spell_lang());
        // Akzentfarbe: bei Änderung der Einstellung und wenn das Fenster wieder nach vorne kommt
        // (die Farbe im System kann sich inzwischen geändert haben)
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        let regain = matches!(&self.applied_accent, Some((_, false))) && focused;
        // antwortet das System nicht, soll das Protokoll zeigen, woran es lag
        mindfrei_core::watch::step("Abfragen beim System", || {
            if regain || self.applied_accent.as_ref().map(|a| &a.0) != Some(&self.ui_accent) {
                accent::set_base(accent::resolve(self.ui_accent.as_deref()));
                self.style_dirty = true;
            }
            if regain || self.applied_accent.is_none() {
                feel::refresh(ctx);
            }
        });
        self.applied_accent = Some((self.ui_accent.clone(), focused));
        syslook::set_tips(ctx, self.beh.tip_buttons, self.beh.tip_icons, self.beh.tip_delay);
        // wer im System Bewegungen reduziert, sieht auch hier keine
        let feel = feel::now();
        let moving = self.animations && !feel.calm;
        motion::set(moving);
        if self.applied_anim != Some(moving) {
            let t = if moving { 0.12 } else { 0.0 };
            ctx.all_styles_mut(|s| s.animation_time = t);
            self.applied_anim = Some(moving);
        }
        if self.style_dirty || self.applied_dark != Some(dark) {
            self.apply_style(ctx);
            self.applied_dark = Some(dark);
            self.applied_anim = None;
            self.style_dirty = false;
        }
        feel::apply(ctx, feel);
        // Das Programm-Icon folgt nur dem System (hell/dunkel), nie der Einstellung der Oberfläche.
        // Ab dem zweiten Bild, damit eframe sein Start-Icon schon gesetzt hat.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let sys_dark = crate::app_icon::system_dark(ctx);
            if self.icon_dark != Some(sys_dark) && ctx.cumulative_frame_nr() > 1 && crate::app_icon::set(ctx, sys_dark) {
                self.icon_dark = Some(sys_dark);
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Q)) {
            self.run("help.palette");
            self.keytips.clear();
            // das „q“, das manche Systeme zusätzlich als Text senden, nicht in die Map tippen
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
        }
        if self.palette.is_none() && self.present.is_none() {
            keytips::KeyTips::process(self, ctx);
        } else {
            self.keytips.clear();
        }
        self.pull_back(ctx);
        // Esc schließt zuerst die Hilfe, wenn ihr Suchfeld den Fokus hat oder die Maus über ihr liegt
        if self.manual.open && self.manual.on_top && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.manual.open = false;
        }
        self.follow_speech(ctx);
        self.speech_esc(ctx);
        // auch im Dateibereich: „Pfad kopieren“ wirkt sofort
        if let Some(t) = self.pending_copy.take() {
            ctx.copy_text(t);
        }
        if !self.keytips.active() && self.palette.is_none() && self.present.is_none() && self.backstage.is_none() {
            self.shortcuts(ctx);
        } else if self.backstage.is_some() && self.palette.is_none() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            // F1 auch im Dateibereich

            self.run("help.manual");
        }
        self.spare_text(ctx);

        self.settle_view();
        self.track_tick();
        let k = ribbon::Tok::of(self.theme());
        let bg = self.view_theme().background;
        if self.present.is_some() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg)).show(root, |ui| self.presentation(ui));
            return ctx.content_rect();
        }
        self.handle_drops(ctx);
        self.backup_tick(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11)) {
            self.run("view.zen");
        }
        // der Dateibereich hat im Vollbild keinen Platz und würde unsichtbar die Tasten sperren
        if self.zen && self.backstage.is_some() {
            self.run("view.zen");
        }
        if self.zen {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(bg)).show(root, |ui| match self.view {
                View::Map => self.canvas(ui),
                View::Outline => self.outline_view(ui),
                View::Gantt => self.gantt_view(ui),
                View::Brainstorm => self.brainstorm_view(ui),
                View::Kanban => self.kanban_view(ui),
            });
            // Rückfragen und Fenster auch hier zeigen, sonst blockieren sie unsichtbar die Tasten
            self.dialogs(ctx);
            self.resume_writing(ctx);
            dialog::leaving(ctx);
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && self.edit.is_none() {
                self.run("view.zen");
            }
            return ctx.content_rect();
        }
        let before = self.s.revision();
        chrome::title_bar(self, root);
        // wer die Map aus der Symbolleiste ändert, bekommt sie auch zu sehen
        if self.s.revision() != before {
            self.backstage = None;
        }
        if self.backstage.is_some() {
            let area = root.available_rect_before_wrap();
            // Kennwort-Fenster zuerst: es nimmt Esc, bevor die Backstage-Ansicht schließt
            self.password_dialog(ctx);
            self.recent_windows(ctx);
            self.color_window(ctx);
            // „Felder …“ und „Vorlagen verwalten“ unter „Seite einrichten“
            self.sheet_window(ctx);
            #[cfg(not(target_arch = "wasm32"))]
            self.settings_import_dialog(ctx);
            self.log_window(ctx);
            self.manual_pane(root);
            backstage::show(self, root);
            self.confirm_dialog(ctx);
            self.disk_conflict_dialog(ctx);
            // „Nach Updates suchen“ in den Optionen öffnet sein Fenster auch hier
            #[cfg(not(target_arch = "wasm32"))]
            self.update_window(ctx);
            dialog::leaving(ctx);
            // die Map erscheint nach „Zurück“ weich
            motion::since(ctx, egui::Id::unique("pj_view"), &(self.view, self.document, true), motion::SHORT);
            chrome::window_frame(self, ctx);
            return area;
        }
        // Auswahl und Vorschau gelten nur, solange Exportieren oder Drucken offen ist
        self.export_choice = Default::default();
        self.export_folded = false;
        self.export_preview = Default::default();
        // vor dem Menüband, damit das Register des neuen Ziels gleich da ist
        self.title_block_tick();
        ribbon::show(self, root);
        quick::below_bar(self, root);
        objects::bars_end(root);
        chrome::status_bar(self, root);
        // Hilfebereich ganz rechts, wie in Word
        self.manual_pane(root);
        self.pane_tick(ctx);
        // Bereiche am Rand schieben sich herein und hinaus
        side::Side::right("inspector", 320.0)
            .range(INSPECTOR_MIN, pane_max(root, 320.0))
            .padding(egui::Margin { left: 14, right: 3, top: 14, bottom: 14 })
            .show(root, self.show_panel, &k, |ui| self.inspector(ui));
        side::Side::left("slides", 290.0).range(220.0, pane_max(root, 300.0)).show(root, self.slides.open, &k, |ui| self.slide_panel(ui, &k));
        self.comments_panel(root);
        self.review_panel(root);
        self.changes_panel(root);
        let area = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg))
            .show(root, |ui| {
                self.dev.center = Some(ui.max_rect());
                motion::appear(ui, egui::Id::unique("pj_view"), &(self.view, self.document, false), motion::SHORT);
                match self.view {
                    View::Map => self.canvas(ui),
                    View::Outline => self.outline_view(ui),
                    View::Gantt => self.gantt_view(ui),
                    View::Brainstorm => self.brainstorm_view(ui),
                    View::Kanban => self.kanban_view(ui),
                }
            })
            .response
            .rect;
        self.dialogs(ctx);
        self.resume_writing(ctx);
        dialog::leaving(ctx);
        chrome::window_frame(self, ctx);
        // AutoSave: speichert, sobald eine Änderung abgeschlossen ist
        let now = ctx.input(|i| i.time);
        // nicht während einer Rückfrage und nie über das Original einer wiederhergestellten,
        // noch nicht ausdrücklich gespeicherten Map
        if self.autosave && self.s.dirty && !self.s.read_only && self.s.path.is_some() && self.at_rest()
            && now >= self.autosave_pause_until && !mindfrei_core::watch::task("AutoSpeichern", || self.save_auto(), |_| None) {
            crate::devlog::background(crate::i18n::tr("AutoSpeichern: nicht gespeichert, nächster Versuch in 30 s"));
            // Schreibfehler: nicht in jedem Bild erneut versuchen
            self.autosave_pause_until = now + 30.0;
        }
        area
    }

    /// Keine Rückfrage, keine angefangene Eingabe und kein Ziehen: Speichern und Übernehmen stören nicht.
    pub(super) fn at_rest(&self) -> bool {
        !self.confirm && !self.disk_conflict && !self.allow_close && self.recovery.is_none() && self.recovery_file.is_none()
            && self.edit.is_none() && !self.writing_cell() && self.board.edit.is_none() && self.board.new_col.is_none()
            && self.page_rename.is_none() && self.tb_edit.is_none() && self.band_draft.is_none() && !self.panel_snapshot && self.drag_node.is_none()
    }

    /// Alle Einstellungen, wie sie gerade gelten: zum Speichern und für den Export.
    pub(super) fn current_settings(&self) -> Settings {
        Settings {
            theme: self.theme,
            layout: None,
            recent: self.recent.clone(),
            recent_times: self.recent_times.clone(),
            favorites: self.favorites.clone(),
            file_views: self.returning.views.clone(),
            last_file: self.s.path.as_ref().map(|p| p.to_string_lossy().to_string()),
            ribbon_collapsed: self.ribbon_collapsed,
            autosave: self.autosave,
            last_light: self.last_light,
            ui_mode: self.ui_mode,
            canvas_mode: self.canvas_mode,
            minimap: self.minimap,
            author: Some(self.author.clone()),
            auto_update: self.auto_update,
            mini_toolbar: self.mini_toolbar,
            language: None,
            ui_language: self.language.clone(),
            fit_on_open: self.fit_on_open,
            animations: self.animations,
            marquee_select: self.marquee_select,
            backup_secs: self.backup_secs,
            default_font: self.default_font.clone(),
            ui_font: self.ui_font.clone(),
            ui_accent: self.ui_accent.clone(),
            last_update_check: self.last_update_check,
            free_move: self.free_move,
            #[cfg(not(target_arch = "wasm32"))]
            printer: self.printing.printer.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            print_sides: self.printing.sides,
            #[cfg(not(target_arch = "wasm32"))]
            print_paper: self.printing.paper.map(str::to_string),
            #[cfg(not(target_arch = "wasm32"))]
            print_fit: self.printing.fit,
            custom_keys: self.custom_keys.clone(),
            outline_narrow: self.outline_narrow,
            gantt_today: self.gantt.today,
            gantt_year: self.gantt.year,
            gantt_weeks: self.gantt.weeks,
            gantt_week_label: self.gantt.week_label,
            gantt_critical: self.gantt.critical,
            gantt_baseline: self.gantt.baseline,
            gantt_overdue: self.gantt.overdue,
            gantt_summary: self.gantt.summary,
            gantt_day_w: self.gantt.day_w,
            spell_check: self.spell_check,
            spell_lang: self.spell_lang.clone(),
            designs: self.old_designs.clone(),
            recent_colors: self.recent_colors.clone(),
            recent_fonts: ribbon::recent_fonts(),
            recent_icons: recent_icons::names(),
            show_panel: self.show_panel,
            pane_page: self.pane_page,
            behaviour: self.beh.clone(),
            quick: self.quick.clone(),
        }
    }
}
