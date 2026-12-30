//! Einstellungen gelten für das Programm, nicht für ein Fenster: Was eines ändert, übernehmen die anderen.

use super::*;

impl Desk {
    /// Nach dem Bild von `id`: geänderte Einstellungen an die anderen Fenster geben.
    pub(super) fn share(&mut self, ctx: &egui::Context, id: ViewportId) {
        if self.slots.len() < 2 {
            return;
        }
        let Some(s) = self.at(id) else { return };
        let Some(app) = &s.app else { return };
        let now = app.shared_settings();
        if s.shared == now {
            return;
        }
        let new = app.current_settings();
        s.shared = now;
        let text = serde_json::to_string(&new).unwrap_or_default();
        for s in self.slots.iter_mut().filter(|s| s.id != id) {
            let (Some(app), Ok(new)) = (&mut s.app, serde_json::from_str(&text)) else { continue };
            app.take_shared(new);
            s.shared = app.shared_settings();
            if known(s.id) {
                ctx.request_repaint_of(s.id);
            }
        }
    }
}

impl Mindfrei {
    /// Die gemeinsamen Einstellungen zum Vergleichen. Welche Leisten offen sind, entscheidet wie in Word
    /// jedes Fenster für sich.
    pub(super) fn shared_settings(&self) -> String {
        let own = Settings::default();
        let s = Settings { last_file: own.last_file, ribbon_collapsed: own.ribbon_collapsed, show_panel: own.show_panel, pane_page: own.pane_page, ..self.current_settings() };
        serde_json::to_string(&s).unwrap_or_default()
    }

    /// Gegenstück zu `current_settings`. Ohne `..`: Eine neue Einstellung meldet hier der Compiler.
    pub(super) fn take_shared(&mut self, s: Settings) {
        let Settings {
            theme, layout: _, recent, recent_times, favorites, file_views, last_file: _, ribbon_collapsed: _, autosave, last_light, ui_mode, canvas_mode, minimap, author, auto_update, mini_toolbar, language: _,
            ui_language, fit_on_open, animations, marquee_select, backup_secs, default_font, ui_font, ui_accent, last_update_check, free_move, printer, print_sides, print_paper, print_fit, custom_keys,
            designs, recent_colors, recent_fonts, recent_icons, spell_check, spell_lang, outline_narrow, gantt_today, gantt_year, gantt_weeks, gantt_week_label, show_panel: _, pane_page: _, gantt_critical, gantt_baseline,
            gantt_overdue, gantt_summary, gantt_day_w, behaviour, quick,
        } = s;
        (self.theme, self.last_light, self.ui_mode, self.canvas_mode) = (theme, last_light, ui_mode, canvas_mode);
        (self.recent, self.recent_times, self.favorites, self.returning.views) = (recent, recent_times, favorites, file_views);
        (self.autosave, self.minimap, self.auto_update, self.mini_toolbar) = (autosave, minimap, auto_update, mini_toolbar);
        self.author = author.unwrap_or_default();
        (self.language, self.fit_on_open, self.animations, self.marquee_select, self.backup_secs) = (ui_language, fit_on_open, animations, marquee_select, backup_secs);
        (self.default_font, self.ui_accent, self.last_update_check, self.free_move) = (default_font, ui_accent, last_update_check, free_move);
        if self.ui_font != ui_font {
            // die Schrift selbst hat das andere Fenster schon geladen
            self.ui_font = ui_font;
            self.forget_text_sizes();
        }
        self.printing.choose(printer, print_sides, print_paper.as_deref(), print_fit);
        ribbon::set_recent_fonts(recent_fonts);
        recent_icons::set(&recent_icons);
        (self.custom_keys, self.old_designs, self.recent_colors, self.quick) = (custom_keys, designs, recent_colors, quick);
        (self.spell_check, self.spell_lang, self.outline_narrow) = (spell_check, spell_lang, outline_narrow);
        self.gantt = GanttShow {
            today: gantt_today, year: gantt_year, weeks: gantt_weeks, week_label: gantt_week_label, critical: gantt_critical, baseline: gantt_baseline, overdue: gantt_overdue, summary: gantt_summary,
            day_w: gantt_day_w,
        };
        // das Protokoll ist für alle Fenster dasselbe, das andere hat es schon umgestellt
        self.dev.join(&behaviour.dev);
        self.beh = behaviour;
        self.style_dirty = true;
    }
}
