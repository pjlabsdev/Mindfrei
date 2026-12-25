use super::content::{codes, parse, search, source, Block};
use super::*;
use crate::app::{Map, Mindfrei, Session, Settings, View};

#[test]
fn reads_chapters_sections_lists_and_tips() {
    let c = parse("<!-- Kommentar -->\n# Erstes {#eins}\nText\nweiter.\n\n## Teil\n- Punkt\n  fortgesetzt\n  - tiefer\n1. Schritt\n> Tipp\n\n{{tastenkuerzel}}\n# Zweites {#zwei}\n");
    assert_eq!(c.len(), 2);
    assert_eq!((c[0].id.as_str(), c[0].title.as_str()), ("eins", "Erstes"));
    assert_eq!(
        c[0].blocks,
        vec![
            Block::Para("Text weiter.".into()),
            Block::Section("Teil".into()),
            Block::Bullet(0, "Punkt fortgesetzt".into()),
            Block::Bullet(1, "tiefer".into()),
            Block::Step(1, "Schritt".into()),
            Block::Tip("Tipp".into()),
            Block::Shortcuts,
        ]
    );
}

/// Jede Sprache hat dieselben Kapitel und Abschnitte wie die deutsche Hilfe.
#[test]
fn every_language_has_the_whole_manual() {
    let shape = |code: &str| -> Vec<(String, usize, usize)> {
        parse(source(code))
            .iter()
            .map(|c| {
                let sections = c.blocks.iter().filter(|b| matches!(b, Block::Section(_))).count();
                let blocks = c.blocks.iter().filter(|b| !matches!(b, Block::Sub(_))).count();
                (c.id.clone(), sections, blocks)
            })
            .collect()
    };
    let de = shape("de");
    assert!(de.len() >= 15, "zu wenige Kapitel: {}", de.len());
    for code in codes() {
        assert_eq!(shape(code), de, "Hilfe „{code}“ weicht im Aufbau von de.md ab (Kapitel, Abschnitte, Absätze)");
        if code != "de" {
            assert_ne!(source(code), source("de"), "Hilfe „{code}“ ist noch nicht übersetzt");
        }
    }
    // jede Sprache der Oberfläche hat eine Hilfe
    for l in crate::i18n::languages() {
        assert!(codes().any(|c| c == l.code), "keine Hilfe für {}", l.code);
    }
}

#[test]
fn f1_opens_an_existing_chapter_everywhere() {
    let ids: Vec<String> = parse(source("de")).into_iter().map(|c| c.id).collect();
    for tab in 0..10 {
        for view in [View::Map, View::Outline, View::Gantt, View::Brainstorm, View::Kanban] {
            for backstage in [false, true] {
                let id = chapter_for(tab, view, backstage);
                assert!(ids.iter().any(|i| i == id), "Kapitel {id} fehlt");
            }
        }
    }
}

#[test]
fn search_finds_sections_by_all_words() {
    let list = parse(source("de"));
    let hits = search(&list, "kennwort verschlüsselt");
    assert!(hits.iter().any(|h| h.section.as_deref() == Some("Kennwort")), "{:?}", hits.iter().map(|h| &h.title).collect::<Vec<_>>());
    assert!(search(&list, "gibtesnichtxyz").is_empty());
    assert!(search(&list, "  ").is_empty());
    // Treffer im Titel stehen vorn
    let hits = search(&list, "Gantt");
    assert!(hits[0].title.contains("Gantt"));
}

#[test]
fn window_shows_chapters_search_and_jumps() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.s = Session::new(Map::new("Plan"));
    let frame = |app: &mut Mindfrei| {
        for _ in 0..2 {
            let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
            out.textures_delta.clear();
        }
    };
    app.ribbon_tab = crate::app::ribbon::PT_TAB;
    app.run("help.manual");
    assert!(app.manual.open);
    assert_eq!(app.manual.chapter, "format");
    frame(&mut app);
    for c in chapters() {
        app.manual.go(&c.id.clone(), None);
        frame(&mut app);
    }
    app.manual.query = "Tabelle Zeile".into();
    frame(&mut app);
    app.manual.query.clear();
    app.manual.go("dateien", Some("Kennwort".into()));
    frame(&mut app);
    assert!(app.manual.scroll_to.is_none());
    app.view = View::Gantt;
    app.run("help.manual");
    assert_eq!(app.manual.chapter, "ansichten");
}


#[test]
fn f1_in_file_area_and_escape_closes_the_manual_first() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.s = Session::new(Map::new("Plan"));
    let key = |k: egui::Key| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let frame = |app: &mut Mindfrei, events: Vec<egui::Event>| {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
    };
    app.backstage = Some(crate::app::backstage::Page::Home);
    frame(&mut app, vec![]);
    frame(&mut app, vec![key(egui::Key::F1)]);
    assert!(app.manual.open);
    assert_eq!(app.manual.chapter, "dateien");
    frame(&mut app, vec![]);
    frame(&mut app, vec![key(egui::Key::Escape)]);
    assert!(!app.manual.open);
    assert!(app.backstage.is_some(), "Esc schließt nur die Hilfe");
}

#[test]
fn search_finds_entries_of_the_shortcut_table() {
    let list = super::content::parse(super::content::source("de"));
    let hits = search(&list, "Gleiche Ebene auswählen");
    assert!(hits.iter().any(|h| list[h.chapter].id == "tasten"));
}
