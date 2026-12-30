//! Prüft die Übersetzung: zeichnet alle Register, Seiten, Ansichten und Fenster auf Englisch und
//! meldet jeden sichtbaren Text, der noch Deutsch ist.

use super::*;

mod core_texts;
mod exports;

/// Häufige deutsche Wörter, die in englischen (und spanischen, portugiesischen, französischen)
/// Oberflächentexten nicht vorkommen.
const GERMAN_WORDS: &[&str] = &[
    "der", "die", "das", "und", "nicht", "mit", "für", "ein", "eine", "einen", "auf", "ist", "zu", "von", "oder", "als", "im", "beim", "nach", "wie", "alle", "kein",
    "keine", "Punkt", "Punkte", "Unterpunkte", "Seite", "Datei", "Speichern", "speichern", "Neue", "Neu", "Einfügen", "Ansicht", "Hilfe", "Gestalten", "Bearbeiten",
    "Schrift", "Linie", "Farbe", "Thema", "Zeile", "Spalte", "Ebene", "Bild", "Aufgabe", "Notiz", "bis", "Alle", "Keine", "Kein", "Öffnen", "Drucken", "Einstellungen",
    "Rückgängig", "Wiederholen", "Ausschneiden", "Kopieren", "Löschen", "Suchen", "Ersetzen", "Zentrales", "Hauptthema", "Unterthema", "Gliederung", "Anordnung",
    "Markierung", "Symbole", "Beziehung", "Zusammenfassung", "Umrandung", "Hell", "Dunkel", "Standard", "Ende", "Fortschritt", "Verantwortlich", "Woche", "Tag",
    "Januar", "Februar", "März", "Mai", "Juni", "Juli", "Oktober", "Dezember", "Schließen", "Abbrechen", "Übernehmen", "Fett", "Kursiv", "Größe", "Rand", "Abstand",
    "Ideen", "Karte", "Spalten", "Zeilen", "Tabelle", "Formel", "Vorlage", "Vorlagen", "Leere", "Zuletzt", "verwendet", "Ordner", "Version", "jetzt", "suchen",
    "Willkommen", "Guten", "Morgen", "Abend", "Tag", "Exportieren", "Importieren", "Papier", "Papierformat", "Hoch", "Quer", "Breite", "Höhe", "Ränder", "Wasserzeichen",
];

pub(super) fn texts_of(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
        egui::Shape::Vec(v) => v.iter().for_each(|s| texts_of(s, out)),
        _ => {}
    }
}

fn german(t: &str, en: &std::collections::HashSet<&str>) -> bool {
    let t = t.trim();
    if t.is_empty() || en.contains(t) {
        return false;
    }
    if t.chars().any(|c| "äöüÄÖÜß".contains(c)) {
        return true;
    }
    t.split(|c: char| !c.is_alphanumeric()).any(|w| GERMAN_WORDS.contains(&w))
}

struct Check {
    ctx: egui::Context,
    app: Mindfrei,
    /// sichtbarer Text → wo er zu sehen war
    seen: std::collections::BTreeMap<String, String>,
}

impl Check {
    fn new(lang: &str) -> Self {
        crate::i18n::set(Some(lang));
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings { mini_toolbar: false, auto_update: false, ..Settings::default() });
        app.language = Some(lang.into());
        crate::i18n::set(Some(lang));
        let mut m = Map::new("Plan");
        let a = m.add_child(m.root, "Alpha");
        let b = m.add_child(m.root, "Beta");
        let c = m.add_child(a, "Gamma");
        m.nodes[a].note = "note".into();
        m.nodes[a].link = Some("https://example.com".into());
        m.nodes[b].set_attr(crate::model::TASK_START, Some("2026-03-01"));
        m.nodes[b].set_attr(crate::model::TASK_END, Some("2026-07-20"));
        m.nodes[c].set_attr(crate::model::TASK_START, Some("2026-05-01"));
        m.nodes[c].set_attr(crate::model::TASK_END, Some("2026-12-20"));
        app.s = Session::new(m);
        app.s.sel = a;
        app.show_panel = true;
        super::inspector::open_all(&ctx);
        app.slides.open = true;
        Check { ctx, app, seen: Default::default() }
    }

    fn frames(&mut self, what: &str) {
        for _ in 0..3 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1800.0, 1100.0))), ..Default::default() };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
            out.textures_delta.clear();
            self.collect(what, &out.shapes);
        }
    }

    /// Alle gezeichneten Texte merken, mit der Fläche, auf der sie zuerst standen.
    fn collect(&mut self, what: &str, shapes: &[egui::epaint::ClippedShape]) {
        let mut texts = Vec::new();
        for s in shapes {
            texts_of(&s.shape, &mut texts);
        }
        for t in texts {
            for line in t.lines() {
                self.seen.entry(line.trim().to_string()).or_insert_with(|| what.to_string());
            }
        }
    }

    /// Bilder zeichnen, ohne die Texte zu sammeln (Inhalte, die anders geprüft werden).
    fn quiet_frames(&mut self) {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1800.0, 1100.0))), ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    }

    /// Menü „Makros“, als Fläche statt als Aufklappmenü gezeichnet: ohne und mit Aufnahme.
    fn macro_menu(&mut self) {
        for _ in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1200.0))), ..Default::default() };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(raw, |ui| app.macro_menu(ui, &ribbon::Tok::palette(false), false));
            out.textures_delta.clear();
            self.collect("Makromenü", &out.shapes);
            self.app.s.recorder = None;
        }
    }

    /// Menü „Tabelle“, Rechtsklickmenü und Rahmenmenü, als Fläche statt als Aufklappmenü gezeichnet.
    fn table_menus(&mut self) {
        for i in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1200.0))), ..Default::default() };
            let app = &mut self.app;
            let mut out = self.ctx.run_ui(raw, |ui| if i == 0 { super::table_ui::table_menu(app, ui) } else { app.table_context_items(ui) });
            out.textures_delta.clear();
            self.app.tbl.preview = None;
            self.collect("Tabellenmenü", &out.shapes);
        }
    }

    /// Geht alle Register, Ansichten, Fenster und Seiten der Datei-Ansicht durch.
    fn walk(lang: &str) -> std::collections::BTreeMap<String, String> {
        let mut c = Check::new(lang);
        // leerer Ordner, sonst stünden auf „Speichern unter“ die Dateien des Rechners
        let folder = std::env::temp_dir().join(format!("mindfrei-i18n-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        c.app.beh.save_dir = Some(folder.clone());
        for tab in 0..ribbon::TABS.len() {
            c.app.ribbon_tab = tab;
            c.frames(&format!("Register {}", ribbon::TABS[tab]));
        }
        for kind in [notice::Kind::Blocked, notice::Kind::Same, notice::Kind::Partly, notice::Kind::Failed] {
            for what in [Some("Fett"), None] {
                c.app.tell(kind, what, gates::NO_FORMAT);
                c.frames(&format!("Hinweis {kind:?}"));
            }
        }
        c.app.notice = None;
        c.app.ribbon_tab = ribbon::PT_TAB;
        c.frames("Register Format");
        let sel = c.app.s.sel;
        let old = c.app.s.map.nodes[sel].image.replace(super::headless::sample_picture().into());
        // Beziehung vom ausgewählten Punkt zum zentralen Thema
        c.app.s.map.arrows.push(crate::model::Arrow { from: sel, to: c.app.s.map.root, label: String::new(), color: None, bend: None, look: None });
        c.app.sel_arrow = Some(c.app.s.map.arrows.len() - 1);
        c.app.ribbon_tab = ribbon::LN_TAB;
        c.frames("Register Linienformat");
        c.app.s.map.arrows.pop();
        c.app.sel_arrow = None;
        c.app.ribbon_tab = ribbon::IM_TAB;
        c.frames("Register Bildformat");
        c.app.run("image.cropEdit");
        c.frames("Bild zuschneiden");
        c.app.img_crop = None;
        c.app.s.map.nodes[sel].image = old;
        for paper in ["none", "A4", "custom"] {
            c.app.exec("style.paper", serde_json::json!({"paper": paper}));
            c.app.open_page_tools();
            c.frames("Register Papierformat");
        }
        c.app.open_grid_tools();
        c.frames("Register Raster");
        c.app.close_grid_tools();
        let view = std::mem::replace(&mut c.app.view, View::Gantt);
        c.app.ribbon_tab = ribbon::GA_TAB;
        c.frames("Register Gantt");
        c.app.view = view;
        c.app.exec("style.paper", serde_json::json!({"paper": "none"}));
        // Kontext-Register „Schriftkopf“ mit Feld in Bearbeitung
        c.app.exec("style.paper", serde_json::json!({"titleBlock": {"on": true}}));
        c.app.open_title_block(None);
        c.frames("Register Schriftkopf");
        c.app.tb_sel = Some(1);
        c.frames("Eigenschaften des Schriftkopfs");
        c.app.start_tb_edit(1);
        c.frames("Schriftkopf bearbeiten");
        c.app.close_title_block();
        // Normblätter: Verwaltung und Speichern
        c.app.exec("sheet.apply", serde_json::json!({"id": "iso7200"}));
        c.app.open_sheet_manager(Some("iso7200".into()));
        c.frames("Normblatt-Vorlagen");
        for sub in [super::sheet_ui::Sub::Delete, super::sheet_ui::Sub::Rename("x".into())] {
            if let Some(super::sheet_ui::SheetDlg::Manage(m)) = &mut c.app.sheet_dlg {
                m.sub = Some(sub);
            }
            c.frames("Rückfrage der Vorlagen");
        }
        c.app.open_fields_dialog();
        c.frames("Felder des Schriftkopfs");
        c.app.open_sheet_save();
        c.frames("Als Vorlage speichern");
        c.app.sheet_dlg = None;
        c.app.ribbon_tab = 0;
        for v in [View::Outline, View::Gantt, View::Brainstorm, View::Kanban, View::Map] {
            c.app.view = v;
            c.frames("Ansicht");
        }
        let id = c.app.s.sel;
        c.app.exec("node.fill", json!({"id": id, "gradient": "vertical"}));
        c.app.exec("node.border", json!({"id": id, "color": "#1e6fd9"}));
        c.app.exec("node.shadow", json!({"id": id, "distance": 17}));
        c.app.exec("node.glow", json!({"id": id, "size": 7}));
        c.app.exec("node.clipart", json!({"id": id, "name": "star"}));
        for page in super::inspector::Page::ALL {
            c.app.open_format_pane(page);
            c.frames("Formatbereich");
        }
        c.app.exec("node.fill", json!({"id": id, "gradient": null, "pattern": "dots"}));
        c.app.open_format_pane(super::inspector::Page::Fill);
        c.frames("Formatbereich");
        for id in ["dialog.font", "dialog.paragraph", "dialog.mapLook", "dialog.zoom", "dialog.gantt", "dialog.ganttBars", "dialog.fillEffects", "dialog.watermark"] {
            c.app.run(id);
            c.frames(id);
        }
        c.app.details = None;
        for source in super::quick::Source::all() {
            c.app.run("quick.customize");
            if let Some(e) = &mut c.app.quick_dlg {
                e.source = source;
            }
            c.frames("Weitere Befehle");
        }
        c.app.quick_dlg = None;
        c.app.quick.below = true;
        c.frames("Schnellzugriff unter dem Menüband");
        c.app.quick.below = false;
        // Fenster „Farben“, leer und mit einer gewählten eigenen Farbe
        c.app.recent_colors = vec!["#123456".into()];
        c.app.open_colors(super::colors_ui::ColorTarget::Accent, Some("#336699"));
        c.frames("Fenster Farben");
        c.app.color_dlg = None;
        c.app.show_help = true;
        c.frames("Tastenkürzel");
        c.app.show_help = false;
        c.app.show_about = true;
        c.frames("Über");
        c.app.show_about = false;
        c.app.missing = Some("Plan.mm".into());
        c.frames("Datei nicht gefunden");
        c.app.missing = None;
        c.app.clearing = true;
        c.frames("Liste leeren");
        c.app.clearing = false;
        // Bedienungshilfe: Fenster, Inhaltsverzeichnis und Suche geprüft; der Hilfetext selbst kommt
        // aus assets/help/<code>.md (vollständig laut Test every_language_has_the_whole_manual)
        c.app.run("help.manual");
        c.app.manual.go("tasten", None);
        c.frames("Bedienungshilfe (Artikel)");
        c.app.manual.go("bearbeiten", None);
        c.frames("Bedienungshilfe (Artikel)");
        c.app.manual.home();
        c.frames("Bedienungshilfe (Startseite)");
        c.app.manual.query = "0000".into();
        c.frames("Bedienungshilfe (Suche)");
        c.app.manual.query.clear();
        c.quiet_frames();
        c.app.manual.open = false;
        c.app.palette = Some(String::new());
        c.frames("Befehlssuche");
        c.app.palette = None;
        c.app.replace = Some((String::new(), String::new()));
        c.frames("Suchen und Ersetzen");
        c.app.replace = None;
        let sel = c.app.s.sel;
        c.app.formula_edit = Some((sel, "x^2".into()));
        c.frames("Formel");
        c.app.formula_edit = None;
        // Tabelle: Register, Menüs und Fenster
        c.app.exec("table.create", serde_json::json!({"rows": 3, "cols": 3}));
        let table = c.app.s.map.nodes.iter().position(|n| n.table.is_some()).unwrap();
        c.app.enter_cell(table, (0, 0), super::table_ui::Caret::End);
        c.quiet_frames();
        for (tab, name) in [(ribbon::TD_TAB, "Register Tabellenentwurf"), (ribbon::TL_TAB, "Register Tabellenlayout")] {
            c.app.ribbon_tab = tab;
            c.frames(name);
        }
        c.app.ribbon_tab = 0;
        c.table_menus();
        for d in super::table_ui::TableDlg::samples() {
            c.app.tbl.dlg = Some(d);
            c.frames("Tabellenfenster");
        }
        for page in 0..4 {
            c.app.open_table_props(page);
            c.frames("Tabelleneigenschaften");
        }
        c.app.tbl.dlg = None;
        c.app.leave_table();
        c.app.exec("node.table", serde_json::json!({"id": table, "remove": true}));
        c.app.s.sel = sel;
        c.app.s.dirty = true;
        c.app.confirm = true;
        c.app.pending = Pending::Close;
        c.frames("Rückfrage");
        c.app.confirm = false;
        c.app.pending = Pending::None;
        c.app.recent = vec!["/Users/Beta/Plan.mm".into()];
        c.app.recent_times.insert(c.app.recent[0].clone(), chrono::Utc::now().timestamp());
        for p in [backstage::Page::Home, backstage::Page::New, backstage::Page::Open, backstage::Page::Info, backstage::Page::SaveAs, backstage::Page::Export, backstage::Page::Print] {
            c.app.backstage = Some(p);
            c.frames("Datei");
        }
        c.app.printing = super::print_ui::PrintUi::sample();
        c.frames("Drucker");
        // Auswahl für Export und Druck: jede Ansicht, einzelne Seiten, falsches Datum
        c.app.exec("page.add", serde_json::json!({"title": "Beta"}));
        c.app.exec("page.switch", serde_json::json!({"index": 0}));
        for p in [backstage::Page::Export, backstage::Page::Print] {
            c.app.backstage = Some(p);
            for (v, ..) in crate::export::View::ALL {
                c.app.export_choice.view = Some(v);
                c.app.export_choice.pages = super::output::PagePick::Some(vec![0]);
                c.frames("Auswahl für den Export");
            }
        }
        for cat in [backstage::ExportCat::Image, backstage::ExportCat::FileType] {
            c.app.backstage = Some(backstage::Page::Export);
            c.app.export_cat = cat;
            c.frames("Bild und Dateityp exportieren");
        }
        c.app.export_cat = backstage::ExportCat::Pdf;
        c.app.export_choice.view = Some(crate::export::View::Gantt);
        c.app.export_choice.from = "x".into();
        c.frames("Falscher Zeitraum");
        c.app.export_choice.from = "2030-01-01".into();
        c.frames("Leerer Zeitraum");
        c.app.export_choice = Default::default();
        for cat in backstage::OptCat::ALL {
            c.app.backstage = Some(backstage::Page::Options);
            c.app.opt_cat = cat;
            c.frames("Einstellungen");
        }
        c.app.backstage = None;
        c.app.run("file.exportBatch");
        c.frames("Stapelexport");
        c.app.tools = Default::default();
        for dlg in super::macros_ui::MacroUi::samples() {
            c.app.macros = dlg;
            c.app.s.recorder = Some(mindfrei_core::macros::Recorder::new(&c.app.s));
            c.frames("Makros");
        }
        c.macro_menu();
        let _ = std::fs::remove_dir(&folder);
        crate::i18n::set(Some("de"));
        c.seen
    }
}

/// macOS-Tastenkürzel wie „⌘Z / ⇧⌘Z“ oder „⇧⌘S / F12“.
fn mac_keys(t: &str) -> bool {
    let function_key = |k: &str| k.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
    t.contains(['⌘', '⇧', '⌥', '⌃']) && t.split(" / ").map(|k| k.trim_start_matches(['⌘', '⇧', '⌥', '⌃'])).all(|k| k.chars().count() <= 2 || function_key(k))
}

#[test]
fn mac_shortcuts_need_no_translation() {
    assert!(mac_keys("⌘Z / ⇧⌘Z") && mac_keys("⇧⌘S / F12") && mac_keys("F6 / ⇧F6"));
    assert!(!mac_keys("⌘Bild auf / ⌘Bild ab") && !mac_keys("F12"));
}

/// Texte, die in jeder Sprache gleich bleiben dürfen, ohne im Katalog zu stehen.
fn neutral(t: &str) -> bool {
    // Buildnummer und Commit
    if t.contains(mindfrei_core::build::NUMBER) {
        return true;
    }
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    let en_values = crate::i18n::languages().iter().find(|l| l.code == "en").map(crate::i18n::Lang::values).cloned().unwrap_or_default();
    // Zeile eines mehrzeiligen, übersetzten Textes (Umbruch im Menüband).
    let piece = |p: &str| {
        !p.contains(' ')
            && p.chars().count() >= 4
            && en_values.iter().flat_map(|v| v.split(['\n', ' '])).any(|w| match p.strip_suffix('-') {
                Some(head) => w.starts_with(head),
                None => w.len() > p.len() && w.ends_with(p),
            })
    };
    // Monatsname und Jahr in der Zeitleiste.
    let month_year = t.rsplit_once(' ').is_some_and(|(m, y)| y.chars().all(|c| c.is_ascii_digit()) && en_values.contains(m));
    // Tastenkürzel wie „Ctrl+Shift+S“ oder „Alt+Q“.
    let keys = t.contains('+') && t.split('+').all(|p| p.chars().count() <= 1 || en_values.contains(p) || ["Alt", "Ctrl", "Cmd", "Shift", "Tab", "Enter", "Esc", "F1", "F2", "F3", "F5", "F6", "F9", "F11"].contains(&p) || p.chars().all(|c| !c.is_lowercase()));
    letters < 2
        || ["Plan", "Plan.mm", "Alpha", "Alpha  →  Plan", "Beta", "Gamma", "note", "https://example.com", "Mindfrei", "x^2", "mm", "cm", "pt", "min", "in"].contains(&t)
        || crate::fonts::FONTS.iter().any(|f| t.contains(f.0))
        || t.starts_with("Mindfrei ")
        || t.contains("github.com/")
        // Zellformeln und Einheiten sind in jeder Sprache gleich
        || t.starts_with('=') || t == "px" || t == "AaBb"
        || t.trim_start().starts_with('{') || t.trim_start().starts_with('"')
        || t.contains(" × ") && t.ends_with(" mm")
        || t.strip_suffix(" mm").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        || crate::i18n::languages().iter().any(|l| l.name == t)
        || mac_keys(t)
        // Autorname aus dem Benutzernamen des Systems (auf CI z. B. „runner“)
        || ["USER", "USERNAME"].iter().any(|v| std::env::var(v).is_ok_and(|u| u == t))
        || piece(t)
        // Bezeichnungen im Schriftkopf stehen in Großbuchstaben
        || t.chars().any(char::is_alphabetic) && !t.chars().any(char::is_lowercase) && en_values.iter().any(|v| v.to_uppercase() == t)
        || month_year
        // Dateitypen mit Endung und ihre Kacheln wie „PNG“
        || t.strip_suffix(')').and_then(|t| t.rsplit_once(" (.")).is_some_and(|(n, _)| en_values.contains(n) || ["JSON", "EPS", "Evernote", "PostScript", "KityMinder"].contains(&n))
        || t.len() <= 5 && t.chars().all(|c| c.is_ascii_uppercase())
        // Endungen in den Symbolen der Exportbefehle
        || ["html", "jpg", "md", "mmap", "pdf", "png", "pptx", "xlsx"].contains(&t)
        || t == "https://…"
        // Ordner und Cloud-Dienste dieses Rechners
        || std::path::Path::new(t).is_absolute()
        || super::places::places().iter().any(|p| p.icon == super::icons::Icon::Cloud && p.label == t)
        || keys
}

#[test]
fn everything_visible_is_translated() {
    let de = Check::walk("de");
    let en = Check::walk("en");
    let en_values = crate::i18n::languages().iter().find(|l| l.code == "en").map(crate::i18n::Lang::values).cloned().unwrap_or_default();
    let list: Vec<String> = en
        .iter()
        .filter(|(t, _)| !t.is_empty() && !en_values.contains(t.as_str()) && !neutral(t) && (de.contains_key(*t) || german(t, &en_values)))
        .map(|(t, w)| format!("{w}: {t:?}"))
        .collect();
    assert!(list.is_empty(), "{} unübersetzte Texte in der englischen Oberfläche:\n{}", list.len(), list.join("\n"));
}

/// Befehlsnamen und Menügruppen erscheinen in Menüband, Befehlssuche und Tipps.
#[test]
fn commands_are_translated() {
    let en = crate::i18n::languages().iter().find(|l| l.code == "en").expect("en");
    let mut missing = std::collections::BTreeSet::new();
    for c in engine::command_specs() {
        if !en.has(c.label) {
            missing.insert(c.label.to_string());
        }
        for m in c.menu.iter() {
            if !en.has(m) {
                missing.insert(m.to_string());
            }
        }
    }
    assert!(missing.is_empty(), "{} Befehlstexte fehlen in en.tsv:\n{}", missing.len(), missing.into_iter().collect::<Vec<_>>().join("\n"));
}

/// Jeder Name im Schnellzugriff und in der Befehlssuche hat eine Übersetzung in jeder Sprache.
#[test]
fn quick_access_names_are_translated() {
    let labels: Vec<&str> = crate::app::chrome::COMMANDS.iter().map(|c| c.0).chain(crate::app::quick::MENUS.iter().map(|m| m.0)).collect();
    let mut missing = std::collections::BTreeSet::new();
    for l in crate::i18n::languages().iter().filter(|l| l.code != "de") {
        missing.extend(labels.iter().filter(|x| !x.starts_with("Papierformat: ") && !l.covers(x)).map(|x| format!("{}: {x}", l.code)));
    }
    assert!(missing.is_empty(), "{} Namen ohne Übersetzung:\n{}", missing.len(), missing.into_iter().collect::<Vec<_>>().join("\n"));
}

/// Vorlagen unter „Neu“ öffnen sich in der Sprache der Oberfläche: Namen, Punkte, Notizen, Tabellen.
#[test]
fn templates_are_translated() {
    use crate::templates::{template, texts, CATEGORIES, TEMPLATES};
    let mut all: std::collections::BTreeSet<String> = TEMPLATES.iter().flat_map(|t| [t.name, t.desc]).chain(CATEGORIES).map(String::from).collect();
    all.extend((0..TEMPLATES.len()).flat_map(|i| texts(&template(i))));
    // Zahlen, Jahre und Beträge sind in jeder Sprache gleich
    all.retain(|t| t.chars().any(char::is_alphabetic));
    let langs = crate::i18n::languages().iter().filter(|l| l.code != "de");
    let missing: Vec<String> = langs.flat_map(|l| all.iter().filter(|t| !l.has(t)).map(|t| format!("{}: {t}", l.code))).collect();
    assert!(missing.is_empty(), "{} Texte der Vorlagen ohne Übersetzung:\n{}", missing.len(), missing.join("\n"));
}
