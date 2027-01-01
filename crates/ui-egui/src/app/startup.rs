//! Start der App, Farbwelt der Oberfläche und Fenstertitel.

use super::*;

impl Mindfrei {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = extras::data_dir() {
            let _ = crate::more::VERSIONS_BASE.set(dir.join("Versionen"));
            mindfrei_core::spell::set_personal_path(dir.join("Wörterbuch.txt"));
            mindfrei_core::sheet::set_library_dir(dir.join("Normblätter"));
            if std::env::var_os("MINDFREI_FARBEN").is_none() {
                mindfrei_core::colors::set_file(dir.join("Farben.json"));
            }
            if std::env::var_os("MINDFREI_MAKROS").is_none() {
                mindfrei_core::macros::set_file(dir.join("Makros.json"));
            }
            if std::env::var_os("MINDFREI_RASTER").is_none() {
                mindfrei_core::grid::standard::set_file(dir.join("Raster.txt"));
            }
            if std::env::var_os("MINDFREI_STANDARD").is_none() {
                mindfrei_core::standard::set_file(dir.join("Standard.json"));
            }
            if std::env::var_os("MINDFREI_DESIGNS").is_none() {
                mindfrei_core::designs::set_dir(dir.join("Designs"));
            }
            if std::env::var_os("MINDFREI_DESIGNGRUPPEN").is_none() {
                mindfrei_core::design_groups::set_file(dir.join("Designgruppen.json"));
            }
            if std::env::var_os("MINDFREI_AUTOKORREKTUR").is_none() {
                mindfrei_core::autocorrect::own::set_file(dir.join("AutoKorrektur.json"));
            }
        }
        #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
        let mut settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            page_tools::sync_default_grid(&mut settings.behaviour.grid);
            settings.designs = Self::move_designs(std::mem::take(&mut settings.designs));
        }
        let start = settings.behaviour.start;
        let last_file = settings.last_file.clone().filter(|_| start == behaviour::StartWith::LastFile);
        clicks::install(&cc.egui_ctx);
        spoken::install(&cc.egui_ctx);
        in_turn::install(&cc.egui_ctx);
        mindfrei_core::spell::warm_up();
        mindfrei_core::fonts::warm_up();
        notch::install(&cc.egui_ctx);
        scrolling::install(&cc.egui_ctx);
        #[cfg(target_os = "linux")]
        drops::wayland::listen(cc);
        #[cfg(target_os = "linux")]
        feel::first(&cc.egui_ctx);
        let mut app = Self::with_settings(&cc.egui_ctx, settings);
        // schon das Öffnen der ersten Datei gehört ins Protokoll
        app.sync_devlog();
        #[cfg(not(target_arch = "wasm32"))]
        {
            app.crash_report = extras::take_crash_report();
            app.tell_settings(settings_file::take_found());
        }
        #[cfg(not(target_arch = "wasm32"))]
        let arg = {
            let files = one_program::start_files();
            open_files::more_from_start(files.get(1..).unwrap_or_default());
            files.first().map(|p| p.to_string_lossy().into_owned())
        };
        #[cfg(target_arch = "wasm32")]
        let arg = None;
        app.auto_opened = arg.is_none();
        // verschoben oder gelöscht: ohne Fehlermeldung zur Startseite, dort stehen die übrigen Dateien
        let (last_file, gone) = still_there(last_file);
        match arg.or(last_file) {
            Some(p) => app.load(PathBuf::from(p)),
            None if gone || start == behaviour::StartWith::StartPage => app.backstage = Some(backstage::Page::Home),
            None if start == behaviour::StartWith::Blank => app.request(Pending::Template(0)),
            None => {}
        }
        app.check_recovery();
        app
    }

    /// Aufbau ohne Fenster: auch für Tests mit einem eigenen `egui::Context`.
    pub(super) fn with_settings(egui_ctx: &egui::Context, settings: Settings) -> Self {
        install_fonts(egui_ctx, settings.ui_font.as_deref());
        Self::build(egui_ctx, settings)
    }

    /// Wie [`Self::with_settings`], wenn der Kontext die Schriften schon hat (weiteres Fenster).
    pub(super) fn build(egui_ctx: &egui::Context, mut settings: Settings) -> Self {
        settings.behaviour = settings.behaviour.checked();
        #[cfg(not(target_arch = "wasm32"))]
        register_renderer();
        // auch im Browser, wo es den Export über den Kern nicht gibt
        #[cfg(target_arch = "wasm32")]
        engine::set_measurer(page_tools::measure_headless);
        // Tests lesen und schreiben nie die eigenen Farben und Makros des angemeldeten Benutzers
        #[cfg(test)]
        {
            let own = |name: &str| std::env::temp_dir().join(format!("mindfrei-test-{name}-{}.json", std::process::id()));
            mindfrei_core::colors::set_file(own("farben"));
            mindfrei_core::macros::set_file(own("makros"));
            mindfrei_core::grid::standard::set_file(own("raster"));
            mindfrei_core::standard::set_file(own("standard"));
            mindfrei_core::designs::set_dir(own("designs").with_extension(""));
            mindfrei_core::design_groups::keep_to_this_thread();
            mindfrei_core::autocorrect::own::set_file(own("autokorrektur"));
        }
        // früher nur Deutsch (Standard) oder Englisch: Englisch bleibt, sonst gilt die Systemsprache
        let language = settings.ui_language.clone().or_else(|| matches!(settings.language, Some(LegacyLanguage::En)).then(|| "en".to_string()));
        // vor der Willkommens-Map, damit sie schon in der richtigen Sprache entsteht
        crate::i18n::set(language.as_deref());
        let themes = theme::themes();
        settings.behaviour.apply();
        ribbon::set_recent_fonts(settings.recent_fonts.clone());
        recent_icons::set(&settings.recent_icons);
        let mut app = Self {
            s: Session::new(welcome::welcome_map()),
            beh: settings.behaviour.clone(),
            dev: Default::default(),
            quick: settings.quick.clone(),
            quick_dlg: None,
            quick_page: Default::default(),
            details: None,
            paste_ask: None,
            last_copy: String::new(),
            clip: Default::default(),
            glimpse: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            settings_import: None,
            settings_note: String::new(),
            images: draw::ImageCache { ctx: Some(egui_ctx.clone()), ..Default::default() },
            multi: Default::default(),
            tools: Default::default(),
            macros: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            printing: print_ui::PrintUi::new(settings.printer.clone(), settings.print_sides, settings.print_paper.as_deref(), settings.print_fit),
            content: Default::default(),
            custom_keys: settings.custom_keys.clone(),
            key_rec: Default::default(),
            old_designs: settings.designs.clone(),
            design_name: String::new(),
            painter_from: None,
            painter_sticky: false,
            format_clip: None,
            link_pick: None,
            zen: false,
            minimap: settings.minimap,
            canvas_rect: None,
            last_backup: 0.0,
            backup_written: false,
            recovery: None,
            author: settings.author.clone().unwrap_or_else(|| std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default()),
            ctx_world: (0.0, 0.0),
            menu_key: false,
            menu_at: None,
            ctx_on_node: false,
            ctx_on_arrow: false,
            keytips: Default::default(),
            pending_copy: None,
            edit: None,
            born: None,
            label_edit: None,
            pan: Vec2::ZERO,
            #[cfg(not(target_arch = "wasm32"))]
            twin: None,
            zoom: 1.0,
            fit_next: true,
            fit_grow: false,
            fit_sheet: false,
            whole_zoom: 1.0,
            center_on: None,
            view_root: None,
            ctx: Some(egui_ctx.clone()),
            sel_arrow: None,
            link_from: None,
            view: View::Map,
            present: None,
            ink: Default::default(),
            replace: None,
            focus_task: false,
            date_typing: None,
            shared_draft: None,
            replace_case: false,
            replace_word: false,
            replace_pattern: false,
            auto_new: Default::default(),
            auto_fix: Default::default(),
            dropped: Default::default(),
            said: None,
            last_find: String::new(),
            extended: Vec::new(),
            replace_notes: false,
            every_page: true,
            replace_find_only: false,
            focus_tags: false,
            focus_relation: false,
            click_free: false,
            present_fit: false,
            present_traverse: false,
            present_t0: 0.0,
            theme: settings.theme.min(themes.len() - 1),
            themes,
            search: String::new(),
            hits: Vec::new(),
            review: Default::default(),
            reading: None,
            hit_pos: 0,
            focus_search: false,
            drag_node: None,
            marquee: None,
            drag_group: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            updates: Default::default(),
            auto_update: settings.auto_update,
            last_update_check: settings.last_update_check,
            update_checked: false,
            recovery_file: None,
            autosave_pause_until: 0.0,
            disk_conflict: false,
            disk_gone: false,
            disk_merge: false,
            watch: Default::default(),
            conflict_copies: Vec::new(),
            fresh: Default::default(),
            news: Default::default(),
            last_heartbeat: -100.0,
            drag_moving: false,
            drag_map: None,
            drag_snap_rest: Vec2::ZERO,
            drag_bend: None,
            drag_part: None,
            drag_part_pos: None,
            drag_mid: 0.0,
            tpl_cat: 0,
            tpl_shots: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            recent_shots: Default::default(),
            free_move: settings.free_move,
            spell_check: settings.spell_check,
            spell_lang: settings.spell_lang.clone(),
            spell: Default::default(),
            edit_menu: Default::default(),
            outline_narrow: settings.outline_narrow,
            gantt: GanttShow { today: settings.gantt_today, year: settings.gantt_year, weeks: settings.gantt_weeks, week_label: settings.gantt_week_label, critical: settings.gantt_critical, baseline: settings.gantt_baseline, overdue: settings.gantt_overdue, summary: settings.gantt_summary, day_w: settings.gantt_day_w },
            gantt_drag: None,
            gantt_links: Default::default(),
            last_view: (View::Map, 0),
            gantt_view: Default::default(),
            crash_report: None,
            img_crop: None,
            img_live: None,
            mini_toolbar: settings.mini_toolbar,
            mini_hidden_for: None,
            mini_drag: None,
            deselected: None,
            opt_cat: Default::default(),
            opt_find: Default::default(),
            document: 0,
            glide: Default::default(),
            flow: Default::default(),
            ring: Default::default(),
            outline_slots: Default::default(),
            outline_drag: None,
            page_drag: None,
            open_fit: true,
            applied_anim: None,
            language,
            fit_on_open: settings.fit_on_open,
            animations: settings.animations,
            marquee_select: settings.marquee_select,
            backup_secs: settings.backup_secs.clamp(15, 900),
            default_font: settings.default_font.clone(),
            ui_font: settings.ui_font.clone(),
            ui_accent: settings.ui_accent.clone(),
            applied_accent: None,
            menu_cmds: Vec::new(),
            fonts_ctx: egui_ctx.clone(),
            drag_pos: None,
            show_panel: settings.show_panel,
            pane_auto: Default::default(),
            pane_page: settings.pane_page,
            status: "Willkommen bei Mindfrei".into(),
            notice: None,
            recent_times: settings.recent_times,
            favorites: settings.favorites,
            show_favorites: false,
            recent_find: String::new(),
            recent: settings.recent.into_iter().take(settings.behaviour.recent_max).collect(),
            pending: Pending::None,
            confirm: false,
            dialog_error: None,
            allow_close: false,
            window: 0,
            leaving: Leaving::No,
            discarded: false,
            auto_opened: false,
            wants_window: false,
            outside: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            mail: Default::default(),
            panel_snapshot: false,
            pull_from: None,
            last_layout: None,
            ribbon_tab: 0,
            core_tab: 0,
            ribbon_collapsed: settings.ribbon_collapsed,
            tb_tools: false,
            tb_from: None,
            page_tools: false,
            grid_tools: false,
            tb_sel: None,
            tb_edit: None,
            band_draft: None,
            sheet_dlg: None,
            color_dlg: None,
            own_colors: Default::default(),
            recent_colors: settings.recent_colors.clone(),
            tb_cells: Vec::new(),
            focus_note: false,
            focus_link: false,
            show_help: false,
            manual: Default::default(),
            show_about: false,
            missing: None,
            clearing: false,
            synonyms: Default::default(),
            personal_dlg: None,
            data: Default::default(),
            places: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            shooting: None,
            pasted: None,
            paste_menu_due: false,
            drag_moved: Vec2::ZERO,
            #[cfg(not(target_arch = "wasm32"))]
            dragged_out: None,
            dropper: None,
            sweep: None,
            words_seen: None,
            returning: returning::Returning::with(settings.file_views),
            risky: None,
            page_scroll: 0.0,
            field_text: None,
            edit_sel: None,
            write_again: None,
            backstage: None,
            autosave: settings.autosave,
            palette: None,
            style_dirty: false,
            last_title: String::new(),
            last_light: settings.last_light,
            ui_mode: settings.ui_mode,
            canvas_mode: settings.canvas_mode,
            applied_dark: None,
            icon_dark: None,
            lines_memo: Vec::new(),
            around: Default::default(),
            widths: Default::default(),
            layout_cache: None,
            stills: Default::default(),
            routing: None,
            routing_wait: measure::ROUTING_WAIT,
            sizes: Default::default(),
            formula_edit: None,
            windows_for: (0, 0),
            tbl: Default::default(),
            slides: Default::default(),
            page_rename: None,
            board: Default::default(),
            obj_focus: false,
            export_choice: Default::default(),
            export_preview: Default::default(),
            exported: None,
            save_page: Default::default(),
            paper: None,
            export_cat: Default::default(),
            export_image: "png",
            export_doc: "docx",
            export_folded: false,
            password_dlg: None,
        };
        // beim Start noch keine Formatleiste: erst ein Klick auf einen Punkt zeigt sie
        app.mini_hidden_for = Some(app.s.sel);
        crate::i18n::set(app.language.as_deref());
        app.apply_style(egui_ctx);
        app
    }

    /// Farbthema der Map: das Design der Datei, sonst passend zur Arbeitsfläche (hell/dunkel).
    pub(super) fn theme(&self) -> &Theme {
        self.theme_of(&self.s.map)
    }

    /// Farbthema einer beliebigen Seite.
    pub(super) fn theme_of(&self, map: &crate::model::Map) -> &Theme {
        if let Some(n) = &map.style.theme {
            if let Some(t) = self.themes.iter().find(|t| t.name == *n) {
                return t;
            }
        }
        self.auto_theme()
    }

    /// Farbthema ohne Vorgabe der Datei, passend zur Arbeitsfläche.
    fn auto_theme(&self) -> &Theme {
        let dark = self.canvas_dark();
        let t = &self.themes[self.theme.min(self.themes.len() - 1)];
        if t.dark == dark {
            t
        } else {
            self.themes.iter().find(|t| t.dark == dark).unwrap_or(t)
        }
    }

    /// Astfarben zur Auswahl (höchstens acht, ohne doppelte): die Akzente des Farbschemas, sonst die
    /// Astfarben des Farbthemas. Designs ohne Regenbogen haben davon nur ein oder zwei.
    pub(super) fn branch_choices(&self) -> Vec<Color32> {
        use mindfrei_core::edraw;
        let st = &self.s.map.style;
        let pal = st.palette.and_then(edraw::palette).or_else(|| st.design.and_then(edraw::design).and_then(|d| edraw::palette(d.palette)));
        let all: Vec<Color32> = match pal {
            Some(p) => p.acc.iter().map(|&c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)).collect(),
            None => self.theme().branches.clone(),
        };
        let mut out: Vec<Color32> = Vec::new();
        for c in all {
            if !out.contains(&c) && out.len() < 8 {
                out.push(c);
            }
        }
        out
    }

    /// Farbthema einer Gestaltung, unabhängig von Hell und Dunkel: Designvorlage im (gewählten) Farbschema, sonst das Farbthema,
    /// bei gewähltem Farbschema mit dessen Astfarben.
    pub(crate) fn style_theme(&self, st: &crate::model::MapStyle) -> Theme {
        use mindfrei_core::edraw;
        if let Some((d, pal)) = edraw::mode::of_style(st) {
            return d.theme(pal);
        }
        let named = st.theme.as_ref().and_then(|n| self.themes.iter().find(|t| t.name == *n));
        let mut t = match named {
            Some(t) => t.clone(),
            None => self.auto_theme().clone(),
        };
        if let Some(pal) = st.palette.and_then(edraw::palette) {
            t.branches = pal.acc.iter().map(|&c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)).collect();
        }
        t
    }

    /// Thema für die Zeichenfläche, mit eigener Hintergrundfarbe der Map.
    pub(super) fn view_theme(&self) -> Theme {
        let mut t = self.style_theme(&self.s.map.style);
        if let Some(bg) = self.s.map.style.background.as_deref().and_then(parse_hex) {
            t.background = bg;
            readable_on(&mut t, bg);
            t.dots = draw::mix(bg, t.text, 0.09);
        }
        t
    }

    /// Papier der Arbeitsfläche, „Wie die Oberfläche“ schon aufgelöst.
    pub(super) fn paper_mode(&self) -> CanvasMode {
        match self.canvas_mode {
            CanvasMode::FollowUi if self.ui_dark() => CanvasMode::Dark,
            CanvasMode::FollowUi => CanvasMode::Light,
            m => m,
        }
    }

    /// Bestimmt das Papier (hell/dunkel) das Aussehen der Map? Nur ohne Designvorlage und Farbthema:
    /// Die sehen immer so aus wie gedruckt.
    pub(super) fn paper_counts(&self) -> bool {
        let st = &self.s.map.style;
        mindfrei_core::edraw::mode::of_style(st).is_none() && !self.themes.iter().any(|t| st.theme.as_deref() == Some(t.name))
    }

    /// Ob die Arbeitsfläche dunkel ist; eigene Einstellung, nur bei „Wie die Oberfläche“ gekoppelt.
    pub(super) fn canvas_dark(&self) -> bool {
        match self.canvas_mode {
            CanvasMode::Light => false,
            CanvasMode::Dark => true,
            CanvasMode::FollowUi => self.ui_dark(),
        }
    }

    pub(crate) fn ui_dark(&self) -> bool {
        match self.ui_mode {
            UiMode::Light => false,
            UiMode::Dark => true,
            UiMode::System => self.ctx.as_ref().is_some_and(crate::app_icon::system_dark),
        }
    }

    pub(super) fn current_design(&self) -> Option<String> {
        self.s.map.style.design.and_then(mindfrei_core::edraw::design).map(|d| d.name.to_string())
    }

    pub(super) fn apply_style(&self, ctx: &egui::Context) {
        // Farben der Oberfläche wie in GridCraft (theme.rs, MIT/Apache-2.0)
        let k = ribbon::Tok::of(self.theme());
        let mut v = if k.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = k.window;
        v.window_fill = k.menu_bg;
        v.window_stroke = Stroke::new(1.0, k.border);
        v.extreme_bg_color = k.input_bg;
        v.faint_bg_color = k.window;
        v.override_text_color = Some(k.text);
        v.selection.bg_fill = k.accent_soft;
        v.selection.stroke = Stroke::new(1.0, k.accent);
        v.hyperlink_color = k.link();
        v.weak_text_color = Some(k.dim);
        // Fehler und Hinweise wie in Office: auf hellem wie dunklem Grund gut lesbar
        (v.error_fg_color, v.warn_fg_color) = if k.dark {
            (Color32::from_rgb(0xFF, 0x99, 0xA4), Color32::from_rgb(0xFC, 0xE1, 0x00))
        } else {
            (Color32::from_rgb(0xC4, 0x2B, 0x1C), Color32::from_rgb(0x9D, 0x5D, 0x00))
        };
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, k.separator);
        v.widgets.inactive.weak_bg_fill = k.card;
        v.widgets.inactive.bg_fill = k.separator;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, k.input_border);
        v.widgets.hovered.weak_bg_fill = k.hover;
        v.widgets.hovered.bg_fill = k.hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, k.input_border);
        v.widgets.active.weak_bg_fill = k.pressed;
        v.widgets.active.bg_fill = k.pressed;
        v.widgets.open.weak_bg_fill = k.pressed;
        // Rundungen nach System (Felder, Menüs, Hinweise)
        let look = super::syslook::Look::system();
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(look.field_radius());
        }
        v.menu_corner_radius = CornerRadius::same(look.menu_radius());
        v.window_corner_radius = CornerRadius::same(look.dialog_radius());
        ctx.set_visuals(v);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
            s.spacing.menu_margin = egui::Margin::same(6);
            // Hinweise und Überschriften in Listen: 9 pt (Vorgabe) ist kaum lesbar
            s.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.5));
        });
    }

    pub(super) fn title_text(&self) -> String {
        self.s.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| mindfrei_core::model::composed(&n.to_string_lossy()).into_owned())
            .unwrap_or_else(|| format!("{}.mm", sanitize(&self.s.map.nodes[self.s.map.root].text)))
    }
}

/// Die zuletzt geöffnete Datei, falls es sie noch gibt, und ob sie fehlt.
fn still_there(last: Option<String>) -> (Option<String>, bool) {
    match last {
        Some(p) if cfg!(target_arch = "wasm32") || std::path::Path::new(&p).exists() => (Some(p), false),
        Some(_) => (None, true),
        None => (None, false),
    }
}

#[cfg(test)]
mod tests {
    use super::still_there;

    #[test]
    fn a_last_file_that_is_gone_leads_to_the_start_page() {
        let here = env!("CARGO_MANIFEST_DIR").to_string();
        assert_eq!(still_there(Some(here.clone())), (Some(here), false));
        assert_eq!(still_there(Some("/gibt/es/nicht.mm".into())), (None, true));
        assert_eq!(still_there(None), (None, false));
    }
}
