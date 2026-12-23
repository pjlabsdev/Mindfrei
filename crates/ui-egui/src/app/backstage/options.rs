//! Seite Optionen.

use crate::app::syslook::SysUi as _;
use super::*;

/// Kategorien der Einstellungen (wie Datei › Optionen in Word, Excel, GridCraft und WordCraft).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum OptCat {
    #[default]
    General,
    Language,
    Fonts,
    Editing,
    Gantt,
    Saving,
    Updates,
    QuickAccess,
    Shortcuts,
    Advanced,
}

impl OptCat {
    pub(crate) const ALL: [OptCat; 10] = [OptCat::General, OptCat::Language, OptCat::Fonts, OptCat::Editing, OptCat::Gantt, OptCat::Saving, OptCat::Updates, OptCat::QuickAccess, OptCat::Shortcuts, OptCat::Advanced];
    pub(super) fn label(self) -> &'static str {
        match self {
            OptCat::General => "Allgemein",
            OptCat::Language => "Sprache",
            OptCat::Fonts => "Schriften und Text",
            OptCat::Editing => "Bearbeiten und Auswahl",
            OptCat::Gantt => "Gantt",
            OptCat::Saving => "Speichern und Wiederherstellung",
            OptCat::Updates => "Updates",
            OptCat::QuickAccess => "Symbolleiste für den Schnellzugriff",
            OptCat::Shortcuts => "Tastenkürzel",
            OptCat::Advanced => "Erweitert",
        }
    }
}

/// Einstellungen: links die Kategorien, rechts die Seite. Alles wirkt sofort und bleibt gespeichert.
pub(super) fn options_page(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(210.0, 400.0), egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            grey_choice(ui, k);
            ui.spacing_mut().button_padding = vec2(10.0, 7.0);
            for c in OptCat::ALL {
                let on = app.opt_cat == c;
                if ui.selectable_label(on, RichText::new(crate::i18n::tr(c.label())).size(13.5)).clicked() {
                    app.opt_cat = c;
                }
            }
        });
        ui.separator();
        ui.vertical(|ui| {
            // zwei Listen nebeneinander brauchen mehr Platz als Text
            ui.set_max_width(match app.opt_cat {
                OptCat::QuickAccess => 720.0,
                OptCat::Shortcuts => 640.0,
                _ => CONTENT_W - 240.0,
            });
            match app.opt_cat {
                OptCat::General => opt_general(app, ui, k),
                OptCat::Language => opt_language(app, ui, k),
                OptCat::Fonts => opt_fonts(app, ui, k),
                OptCat::Editing => opt_editing(app, ui, k),
                OptCat::Gantt => super::options_gantt::opt_gantt(app, ui, k),
                OptCat::Saving => opt_saving(app, ui, k),
                OptCat::Updates => opt_updates(app, ui, k),
                OptCat::QuickAccess => {
                    section(ui, k, "Symbolleiste für den Schnellzugriff");
                    app.quick_options(ui);
                }
                OptCat::Shortcuts => opt_shortcuts(ui, k),
                OptCat::Advanced => opt_advanced(app, ui, k),
            }
        });
    });
}

pub(super) fn hint(ui: &mut Ui, k: &Tok, t: &str) {
    // in normaler Größe und umbrochen, wie die Erklärungen in den Word-Optionen
    ui.scope(|ui| {
        ui.set_max_width(520.0);
        ui.add(egui::Label::new(RichText::new(crate::i18n::tr(t)).size(12.0).color(k.dim)).wrap());
    });
}

/// Wie [`hint`], mit Tastenkürzeln in der Schreibweise des Systems.
pub(super) fn hint_keys(ui: &mut Ui, k: &Tok, t: &str) {
    ui.scope(|ui| {
        ui.set_max_width(520.0);
        ui.add(egui::Label::new(RichText::new(super::super::keys(t)).size(12.0).color(k.dim)).wrap());
    });
}

pub(super) fn opt_general(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Allgemein");
    egui::Grid::new("opt_general").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Name für Kommentare:"));
        ui.add(egui::TextEdit::singleline(&mut app.author).desired_width(220.0));
        ui.end_row();
        ui.label(crate::i18n::tr("Darstellung:"));
        ui.horizontal(|ui| {
            for (m, l) in [(UiMode::System, "Wie das System"), (UiMode::Light, "Hell"), (UiMode::Dark, "Dunkel")] {
                if ui.sys_radio(app.ui_mode == m, crate::i18n::tr(l)).clicked() {
                    app.ui_mode = m;
                }
            }
        });
        ui.end_row();
        ui.label(crate::i18n::tr("Akzentfarbe:"));
        accent_choice(app, ui);
        ui.end_row();
        ui.label("");
        hint(ui, k, "Schaltflächen, Auswahl, Register und Fortschrittsbalken. „Wie das System“ übernimmt die Farbe aus den Einstellungen des Betriebssystems.");
        ui.end_row();
        ui.label(crate::i18n::tr("Arbeitsfläche:"));
        ui.horizontal(|ui| {
            for (m, l) in [(CanvasMode::Light, "Hell"), (CanvasMode::Dark, "Dunkel"), (CanvasMode::FollowUi, "Wie die Oberfläche")] {
                if ui.sys_radio(app.canvas_mode == m, crate::i18n::tr(l)).clicked() {
                    app.canvas_mode = m;
                }
            }
        });
        ui.end_row();
        ui.label("");
        hint(ui, k, "Hell zeigt die Map wie gedruckt, auch bei dunkler Oberfläche.");
        ui.end_row();
        ui.label(crate::i18n::tr("Zoom beim Öffnen:"));
        ui.horizontal(|ui| {
            if ui.sys_radio(app.fit_on_open, crate::i18n::tr("An Fenster anpassen")).clicked() {
                app.fit_on_open = true;
            }
            if ui.sys_radio(!app.fit_on_open, "100 %").clicked() {
                app.fit_on_open = false;
            }
        });
        ui.end_row();
        ui.label(crate::i18n::tr("Animationen:"));
        ui.sys_checkbox(&mut app.animations, crate::i18n::tr("Animationen beim Klicken (wie in Office)"));
        ui.end_row();
    });
    ui.add_space(14.0);
    super::options_behaviour::opt_start(app, ui, k);
    ui.add_space(14.0);
    super::options_behaviour::opt_recent(app, ui, k);
    ui.add_space(14.0);
    super::options_behaviour::opt_tips(app, ui, k);
    ui.add_space(14.0);
    section(ui, k, "Ansicht");
    ui.sys_checkbox(&mut app.minimap, crate::i18n::tr("Übersichtskarte unten rechts zeigen"));
    ui.sys_checkbox(&mut app.mini_toolbar, crate::i18n::tr("Kleine Formatleiste über dem ausgewählten Punkt zeigen"));
    ui.sys_checkbox(&mut app.show_panel, crate::i18n::tr("Seitenleiste mit Text, Notiz, Aufgabe …"));
}

pub(super) fn opt_language(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Sprache der Oberfläche");
    let system = crate::i18n::languages().iter().find(|l| l.code == crate::i18n::system_code()).map(|l| l.name).unwrap_or("English");
    let mut choice: Option<Option<String>> = None;
    if ui.sys_radio(app.language.is_none(), format!("{} ({system})", crate::i18n::tr("Wie das System"))).clicked() {
        choice = Some(None);
    }
    ui.add_space(4.0);
    for l in crate::i18n::languages() {
        if ui.sys_radio(app.language.as_deref() == Some(l.code), l.name).clicked() {
            choice = Some(Some(l.code.to_string()));
        }
    }
    if let Some(c) = choice {
        app.language = c;
        crate::i18n::set(app.language.as_deref());
    }
    hint(ui, k, "Wird sofort übernommen.");
    ui.add_space(8.0);
}

pub(super) fn opt_fonts(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Oberfläche");
    egui::Grid::new("opt_ui_font").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Schrift der Oberfläche"));
        ui.vertical(|ui| {
            let office = Mindfrei::system_ui_font_available().map_or_else(|| crate::i18n::tr("auf diesem System nicht vorhanden").to_string(), |n| crate::i18n::tr_dyn(n).to_string());
            if ui.sys_radio(app.ui_font.is_none(), crate::i18n::trf("Wie Office ({})", &[&office])).clicked() {
                app.set_ui_font(None);
            }
            ui.horizontal(|ui| {
                let own = app.ui_font.clone();
                if ui.sys_radio(own.is_some(), crate::i18n::tr("Mitgelieferte Schrift:")).clicked() && own.is_none() {
                    app.set_ui_font(Some(crate::fonts::DEFAULT.to_string()));
                }
                let cur = own.unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
                if let Some(Some(c)) = super::super::ribbon::font_picker(ui, "opt_ui_font_pick", &cur, false, false, false) {
                    app.set_ui_font(Some(c));
                }
            });
        });
        ui.end_row();
        ui.label("");
        hint(ui, k, "Menüband, Menüs und Dialoge; die Map behält ihre eigene Schrift. Wird sofort übernommen.");
        ui.end_row();
    });
    ui.add_space(14.0);
    section(ui, k, "Neue Maps");
    egui::Grid::new("opt_fonts").num_columns(2).spacing(vec2(18.0, 10.0)).show(ui, |ui| {
        ui.label(crate::i18n::tr("Standardschrift neuer Maps"));
        let cur = app.default_font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
        if let Some(c) = super::super::ribbon::font_picker(ui, "opt_default_font", &cur, false, false, true) {
            app.default_font = c.filter(|c| c != crate::fonts::DEFAULT);
        }
        ui.end_row();
    });
    ui.add_space(14.0);
    section(ui, k, "Schriften und Text");
    let mut group = "";
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        for (name, g, _, _) in crate::fonts::FONTS {
            if *g != group {
                group = g;
                ui.add_space(6.0);
                ui.label(RichText::new(crate::i18n::tr(g)).small().color(k.dim));
            }
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(170.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(170.0);
                    ui.label(*name);
                });
                ui.label(RichText::new(crate::i18n::tr("Schriftbeispiel: Die Mindmap ordnet Gedanken.")).size(16.0).family(egui::FontFamily::Name((*name).into())));
            });
        }
    });
}

pub(super) fn opt_editing(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Bearbeiten und Auswahl");
    ui.sys_checkbox(&mut app.marquee_select, crate::i18n::tr("Ziehen im Leeren wählt Punkte mit einem Rahmen aus (sonst: Fläche verschieben)"));
    hint(ui, k, "Fläche verschieben: rechte oder mittlere Maustaste, Leertaste + Ziehen oder Scrollen");
    ui.add_space(6.0);
    ui.sys_checkbox(&mut app.free_move, crate::i18n::tr("Ziehen verschiebt Punkte frei (sonst: Umschalt + Ziehen); Alt beim Loslassen hängt um"));
    ui.add_space(14.0);
    super::options_behaviour::opt_editing_behaviour(app, ui, k);
    ui.add_space(4.0);
    section(ui, k, "Rechtschreibung");
    ui.sys_checkbox(&mut app.spell_check, crate::i18n::tr("Falsch geschriebene Wörter beim Schreiben rot unterstreichen"));
    let dicts = mindfrei_core::spell::available();
    crate::app::syslook::field_row(ui, |ui| {
        ui.label(crate::i18n::tr("Wörterbuch:"));
        let auto = crate::i18n::trf("Automatisch ({})", &[&app.spell_lang()]);
        let shown = app.spell_lang.clone().unwrap_or_else(|| auto.clone());
        crate::app::syslook::combo("spell_lang").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut app.spell_lang, None, auto);
            for d in &dicts {
                ui.selectable_value(&mut app.spell_lang, Some(d.lang.clone()), &d.lang);
            }
        });
    });
    if dicts.is_empty() {
        hint(ui, k, "Kein Wörterbuch gefunden. Mindfrei nutzt Hunspell-Wörterbücher des Systems (Linux: Paket hunspell-de-de) oder von LibreOffice; eigener Ordner über MINDFREI_DICT_PATH.");
    } else {
        hint(ui, k, "Mindfrei nutzt Hunspell-Wörterbücher des Systems oder von LibreOffice. Eigene Wörter (Hinzufügen) gelten für alle Dateien.");
    }
}

pub(super) fn opt_saving(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Speichern und Wiederherstellung");
    ui.sys_checkbox(&mut app.autosave, crate::i18n::tr("AutoSpeichern: Änderungen sofort in die geöffnete Datei schreiben"));
    ui.add_space(6.0);
    crate::app::syslook::field_row(ui, |ui| {
        ui.label(crate::i18n::tr("Absturzsicherung alle"));
        crate::app::syslook::spin(ui, &mut app.backup_secs, 15..=900, 15.0, 70.0, |d| d);
        ui.label(crate::i18n::tr("Sekunden"));
    });
    hint(ui, k, "Ungespeicherte Änderungen werden in diesem Abstand zur Wiederherstellung nach einem Absturz gesichert.");
}

pub(super) fn opt_updates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    section(ui, k, "Updates");
    ui.sys_checkbox(&mut app.auto_update, crate::i18n::tr("Beim Start nach Updates suchen (einmal täglich)"));
    #[cfg(not(target_arch = "wasm32"))]
    if ui.button(crate::i18n::tr("Jetzt nach Updates suchen")).clicked() {
        app.run("help.update");
    }
    ui.label(RichText::new(format!("{}: {}", crate::i18n::tr("Installierte Version"), env!("CARGO_PKG_VERSION"))).small().color(k.dim));
}

pub(super) fn opt_shortcuts(ui: &mut Ui, k: &Tok) {
    section(ui, k, "Tastenkürzel");
    egui::Grid::new("opt_keys").striped(true).num_columns(2).spacing(vec2(24.0, 6.0)).show(ui, |ui| {
        for (key, what) in super::super::SHORTCUTS {
            ui.label(RichText::new(super::super::keys(key)).strong());
            ui.label(super::super::settings::shortcut_text(what));
            ui.end_row();
        }
    });
}

/// Einstellung für MCP-Programme. `mindfrei-cli` liegt neben dem Programm (auf dem Mac im
/// App-Paket) und meist nicht im Suchpfad, daher mit vollem Pfad, wenn es dort zu finden ist.
fn mcp_snippet(exe: Option<&std::path::Path>, appimage: Option<&std::path::Path>) -> String {
    let (command, args) = match appimage {
        // die Programme darin haben bei jedem Start einen anderen Pfad
        Some(file) => (file.display().to_string(), vec!["cli", "mcp"]),
        None => {
            let cli = exe
                .and_then(std::path::Path::parent)
                .map(|d| d.join(format!("mindfrei-cli{}", std::env::consts::EXE_SUFFIX)))
                .filter(|p| p.is_file())
                .map_or_else(|| "mindfrei-cli".to_string(), |p| p.display().to_string());
            (cli, vec!["mcp"])
        }
    };
    let args: String = args.iter().map(|a| format!("\"{a}\", ")).collect();
    format!(r#"{{ "mcpServers": {{ "mindfrei": {{ "command": {}, "args": [{args}"/pfad/zur/map.mm"] }} }} }}"#, serde_json::Value::from(command))
}

/// Die AppImage-Datei, falls Mindfrei als solche läuft.
fn this_appimage() -> Option<std::path::PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(crate::update::Install::AppImage(file)) = crate::update::this_install() {
        return Some(file);
    }
    None
}

#[cfg(test)]
#[test]
fn mcp_snippet_names_the_bundled_cli() {
    let dir = std::env::temp_dir().join(format!("mindfrei-mcp \"x\" {}", std::process::id()).replace('"', if cfg!(windows) { "_" } else { "\"" }));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("mindfrei");
    let command = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap()["mcpServers"]["mindfrei"]["command"].as_str().unwrap().to_string();
    assert_eq!(command(&mcp_snippet(Some(&exe), None)), "mindfrei-cli");
    let cli = dir.join(format!("mindfrei-cli{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&cli, "").unwrap();
    assert_eq!(command(&mcp_snippet(Some(&exe), None)), cli.display().to_string());
    std::fs::remove_dir_all(dir).unwrap();
    let v: serde_json::Value = serde_json::from_str(&mcp_snippet(Some(&exe), Some(std::path::Path::new("/home/a/M.AppImage")))).unwrap();
    assert_eq!(v["mcpServers"]["mindfrei"], serde_json::json!({"command": "/home/a/M.AppImage", "args": ["cli", "mcp", "/pfad/zur/map.mm"]}));
}

pub(super) fn opt_advanced(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    super::options_behaviour::opt_advanced_behaviour(app, ui, k);
    section(ui, k, "Optionen für Agenten (MCP)");
    hint(ui, k, "Zeigt die Einstellung für MCP-fähige Agenten:");
    let snippet = mcp_snippet(std::env::current_exe().ok().as_deref(), this_appimage().as_deref());
    let mut s = snippet.clone();
    ui.add(egui::TextEdit::multiline(&mut s).code_editor().desired_rows(2).desired_width(f32::INFINITY));
    if ui.button(crate::i18n::tr("Kopieren")).clicked() {
        ui.ctx().copy_text(snippet);
    }
    ui.add_space(18.0);
    #[cfg(not(target_arch = "wasm32"))]
    {
        section(ui, k, "Einstellungen übertragen");
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr("Einstellungen exportieren …")).clicked() {
                app.export_settings();
            }
            if ui.button(crate::i18n::tr("Einstellungen importieren …")).clicked() {
                app.pick_settings();
            }
        });
        hint(ui, k, "Sichert alle Einstellungen in einer Datei, auch eigene Tastenkürzel, Designs, Farben, Wörter und Normblatt-Vorlagen. Zuletzt verwendete Dateien sind nicht enthalten.");
        if !app.settings_note.is_empty() {
            ui.label(crate::i18n::tr_dyn(&app.settings_note));
        }
        ui.add_space(18.0);
    }
    section(ui, k, "Einstellungen zurücksetzen");
    if ui.button(crate::i18n::tr("Alle Einstellungen auf Standard")).clicked() {
        app.reset_settings();
    }
}

/// Akzentfarbe: wie das System, Türkis von Mindfrei oder eigene Farbe (Auswahl wie in den
/// Systemeinstellungen plus Farbwähler).
fn accent_choice(app: &mut Mindfrei, ui: &mut Ui) {
    use crate::app::accent;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if ui.sys_radio(app.ui_accent.is_none(), crate::i18n::tr("Wie das System")).clicked() {
                app.ui_accent = None;
            }
            if ui.sys_radio(app.ui_accent.as_deref() == Some(accent::MINDFREI), crate::i18n::tr("Türkis (Mindfrei)")).clicked() {
                app.ui_accent = Some(accent::MINDFREI.into());
            }
        });
        ui.horizontal(|ui| {
            let cur = app.ui_accent.as_deref().and_then(accent::parse_hex);
            for (name, v) in accent::SWATCHES {
                let c = egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
                let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::click());
                let p = ui.painter();
                p.circle_filled(rect.center(), 8.0, c);
                if cur == Some(c) {
                    p.circle_stroke(rect.center(), 9.5, egui::Stroke::new(1.5, ui.visuals().text_color()));
                    p.circle_filled(rect.center(), 2.5, egui::Color32::WHITE);
                }
                if resp.tip_icon(crate::i18n::tr(name)).clicked() {
                    app.ui_accent = Some(accent::hex(c));
                }
            }
            ui.add_space(6.0);
            let c = cur.unwrap_or_else(accent::system);
            let own = cur.is_some_and(|c| !accent::SWATCHES.iter().any(|(_, v)| accent::hex(c) == format!("#{v:06X}")));
            if ui.sys_radio(own, crate::i18n::tr("Eigene:")).clicked() && !own {
                app.ui_accent = Some(accent::hex(c));
            }
            let hex = accent::hex(c);
            let w = crate::app::colors_ui::wheel(ui, own.then_some(c));
            crate::app::syslook::popup(&w).show(|ui| app.color_menu(ui, crate::app::colors_ui::ColorTarget::Accent, Some(&hex), Default::default()));
        });
    });
}
