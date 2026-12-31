//! Zuletzt geöffnete Mindmaps: Schalter, Öffnen, Zeitpunkte und Aufklappliste.

use super::super::headless::app;
use super::*;

#[test]
fn recent_list_can_be_switched_off() {
    let mut a = app(Map::new("Mitte"));
    a.remember(std::path::Path::new("/tmp/a.mm"));
    assert_eq!(a.recent_files().len(), 1);
    a.beh.recent_on = false;
    a.remember(std::path::Path::new("/tmp/b.mm"));
    assert!(a.recent_files().is_empty() && !a.command_enabled("file.recent"));
    a.open_recent(0);
    assert!(a.s.path.is_none());
    // wieder an: die alte Liste ist noch da, die Datei von vorhin nicht
    a.beh.recent_on = true;
    assert_eq!(a.recent_files().len(), 1);
    assert!(a.recent[0].ends_with("a.mm"));
    // früher bedeutete 0 Einträge „aus“
    let old: behaviour::Behaviour = serde_json::from_str(r#"{"recent_max": 0}"#).unwrap();
    let old = old.checked();
    assert_eq!((old.recent_on, old.recent_max), (false, 8));
}

#[test]
fn recent_entries_open_and_imports_count() {
    let dir = std::env::temp_dir().join(format!("mindfrei-recent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mm, md) = (dir.join("Plan.mm"), dir.join("Notizen.md"));
    Session::new(Map::new("Plan")).save_to(mm.clone()).unwrap();
    std::fs::write(&md, "# Notizen\n\n- Eins\n").unwrap();
    let mut a = app(Map::new("Mitte"));
    a.load(mm.clone());
    a.load(md);
    assert_eq!(labels(a.recent_files()), ["Notizen.md", "Plan.mm"]);
    a.s.dirty = false;
    a.open_recent(1);
    assert_eq!(a.s.path.as_deref(), Some(mm.as_path()));
    assert!(a.recent[0].ends_with("Plan.mm"), "geöffnet steht oben");
    // gleiche Namen: der Ordner unterscheidet sie
    let l = labels(&["/x/Plan.mm".into(), "/y/Plan.mm".into(), "/y/Ziel.mm".into()]);
    assert!(l[0].starts_with("Plan.mm – ") && l[0] != l[1] && l[2] == "Ziel.mm");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recent_files_show_when_they_were_opened() {
    let mut a = app(Map::new("Mitte"));
    a.beh.recent_max = 1;
    a.remember(std::path::Path::new("/tmp/a.mm"));
    a.remember(std::path::Path::new("/tmp/b.mm"));
    assert_eq!(a.recent_times.keys().collect::<Vec<_>>(), a.recent.iter().collect::<Vec<_>>(), "nur Zeiten der gezeigten Dateien");
    use chrono::TimeZone as _;
    let t = chrono::Local.with_ymd_and_hms(2026, 12, 22, 9, 5, 0).unwrap();
    let on = |d: i64| opened_at(t.timestamp(), t.naive_local() + chrono::Duration::days(d));
    assert_eq!((on(0), on(1), on(6)), ("Heute, 09:05".into(), "Gestern, 09:05".into(), "22.12.2026".into()));
    a.clear_recent();
    assert!(a.recent.is_empty() && a.recent_times.is_empty());
}

/// Wie in Word: „Liste leeren“ fragt nach, auch im Datei-Bereich; Esc behält Liste und Bereich.
#[test]
fn clearing_the_list_asks_first() {
    let mut p = surfaces::start(|_| {});
    p.app.recent = vec!["/x/Plan.mm".into()];
    p.app.backstage = Some(backstage::Page::Open);
    p.frames(vec![], 4);
    for (answer, left) in [("Abbrechen", 1), ("Esc", 1), ("Liste leeren", 0)] {
        p.app.ask_clear_recent();
        p.frames(vec![], 4);
        assert!(p.shows("Möchten Sie alle Einträge aus der Liste entfernen?") && p.app.recent.len() == 1);
        if answer == "Esc" {
            p.frames(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
        } else {
            let at = p.frames(vec![], 1).1.iter().rev().find(|t| t.1 == answer).unwrap().0.center();
            p.click(at);
        }
        assert_eq!((p.app.recent.len(), p.app.clearing, p.app.backstage), (left, false, Some(backstage::Page::Open)), "{answer}");
    }
    p.app.ask_clear_recent();
    assert!(!p.app.clearing, "nichts zu leeren");
}

#[test]
fn the_list_is_grouped_by_day() {
    use chrono::TimeZone as _;
    // Donnerstag
    let now = chrono::Local.with_ymd_and_hms(2026, 12, 24, 9, 0, 0).unwrap();
    let on = |days: i64| day_group(Some((now - chrono::Duration::days(days)).timestamp()), now.naive_local());
    assert_eq!([0, 1, 2, 3, 4, 40].map(on), ["Heute", "Gestern", "Diese Woche", "Diese Woche", "Älter", "Älter"]);
    assert_eq!((on(-1), day_group(None, now.naive_local())), ("Heute", "Älter"));
    // am Montag ist der Sonntag gestern, der Samstag schon vorige Woche
    let monday = chrono::Local.with_ymd_and_hms(2026, 12, 21, 9, 0, 0).unwrap();
    let on = |days: i64| day_group(Some((monday - chrono::Duration::days(days)).timestamp()), monday.naive_local());
    assert_eq!([1, 2].map(on), ["Gestern", "Älter"]);
}

/// Tippen im Suchfeld lässt nur passende Dateien stehen; Esc leert erst das Feld.
#[test]
fn the_list_can_be_searched() {
    let files = || vec!["/x/Büro/Plan.mm".to_string(), "/x/Urlaub.mm".to_string()];
    assert_eq!(matching(files(), "  "), files());
    assert_eq!(matching(files(), "plan BÜRO"), files()[..1]);
    assert!(matching(files(), "plan urlaub").is_empty());
    // „ü“ als „u“ mit zwei Punkten, so schreibt es der Mac manchmal in Dateinamen
    let mac = vec!["/tmp/Bu\u{308}ro/U\u{308}bersicht.mm".to_string()];
    assert_eq!(matching(mac.clone(), "büro übersicht"), mac);
    assert_eq!(labels(&mac), ["Übersicht.mm"]);

    let mut p = surfaces::start(|p| {
        for f in ["Bericht.mm", "Urlaub.mm"] {
            p.app.remember(&std::env::temp_dir().join("Suche").join(f));
        }
        p.app.backstage = Some(backstage::Page::Open);
        p.frames(vec![], 4);
    });
    assert!(p.shows("Heute") && p.shows("Bericht.mm") && p.shows("Urlaub.mm"));
    p.press("Mindmaps suchen");
    p.frames(vec![egui::Event::Text("urlaub".into())], 3);
    assert!(p.shows("Urlaub.mm") && !p.shows("Bericht.mm") && !p.shows("Heute"));
    p.frames(vec![egui::Event::Text("xyz".into())], 3);
    assert!(p.shows("Keine Mindmap in der Liste passt dazu."));
    let esc = || egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    p.frames(vec![esc()], 3);
    assert!(p.app.recent_find.is_empty() && p.shows("Bericht.mm") && p.app.backstage.is_some());
    for _ in 0..2 {
        p.frames(vec![esc()], 3);
    }
    assert!(p.app.backstage.is_none());
}

#[test]
fn favorites_stay_when_the_list_goes() {
    let mut a = app(Map::new("Mitte"));
    a.beh.recent_max = 1;
    a.remember(std::path::Path::new("/tmp/a.mm"));
    let fav = a.recent[0].clone();
    a.toggle_favorite(&fav);
    // rutscht aus der Liste, bleibt aber Favorit und behält den Zeitpunkt
    a.remember(std::path::Path::new("/tmp/b.mm"));
    assert!(!a.recent.contains(&fav) && a.is_favorite(&fav) && a.recent_times.contains_key(&fav));
    a.clear_recent();
    assert_eq!(a.recent_times.keys().collect::<Vec<_>>(), [&fav]);
    // andere Rechner bekommen die Liste nicht mit den Einstellungen
    assert!(!a.settings_json().to_string().contains("a.mm"));
    a.toggle_favorite(&fav);
    assert!(a.favorites.is_empty() && a.recent_times.is_empty());
}

#[test]
fn the_toolbar_button_drops_the_list_down() {
    let ctx = egui::Context::default();
    let mut a = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ..Settings::default() });
    a.quick.items = vec!["file.recent".into()];
    a.recent = vec!["/tmp/Einmalig.mm".into()];
    fn texts(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let mut frame = |events: Vec<egui::Event>| {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| a.frame_ui(ui));
        out.textures_delta.clear();
        let mut t = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut t));
        t
    };
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(vec![]);
    // die Schaltfläche steht links in der Titelleiste, am Mac neben den Fensterknöpfen
    let shown = (0..40).any(|i| {
        let at = pos2(8.0 + 8.0 * i as f32, 19.0);
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![press(at, true)]);
        frame(vec![press(at, false)]);
        (0..3).any(|_| frame(vec![]).iter().any(|t| t == "Einmalig.mm"))
    });
    assert!(shown, "Liste klappt auf");
}

#[test]
fn a_missing_file_can_leave_the_list() {
    let mut p = super::super::surfaces::start(|p| {
        p.app.recent = vec!["/gibt/es/nicht.mm".into(), "/tmp/b.mm".into()];
        p.app.favorites = vec!["/gibt/es/nicht.mm".into()];
        p.app.open_recent(0);
        p.frames(vec![], 4);
    });
    assert!(p.app.missing.is_some() && !p.app.confirm);
    // OK lässt den Eintrag stehen
    p.press("OK");
    assert!(p.app.missing.is_none() && p.app.recent.len() == 2);
    p.app.open_recent(0);
    p.frames(vec![], 4);
    p.press("Aus Liste entfernen");
    assert!(p.app.missing.is_none() && p.app.recent.len() == 1 && p.app.favorites.is_empty());
}

#[test]
fn a_click_on_a_missing_file_asks_inside_the_file_area() {
    let mut p = super::super::surfaces::start(|p| {
        p.app.recent = vec!["/gibt/es/nicht.mm".into(), "/tmp/b.mm".into()];
        p.app.backstage = Some(backstage::Page::Open);
        p.frames(vec![], 4);
    });
    p.press("nicht.mm");
    assert!(p.shows("Datei nicht gefunden"));
    // Esc schließt nur das Fenster, nicht den Dateibereich
    p.frames(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
    assert!(p.app.missing.is_none() && p.app.backstage.is_some());
}

#[test]
fn the_list_shows_a_picture_of_each_file() {
    let mut p = super::super::surfaces::start(|p| {
        p.app.recent = super::super::surfaces::recent_examples();
        p.app.backstage = Some(backstage::Page::Open);
        p.frames(vec![], 6);
    });
    let there = p.app.recent.iter().filter(|f| std::path::Path::new(f).exists()).count();
    assert!(there >= 3 && p.app.recent_shots.len() == there, "{} von {there}", p.app.recent_shots.len());
    p.app.beh.recent_previews = false;
    p.app.recent_shots.clear();
    p.frames(vec![], 2);
    assert!(p.app.recent_shots.is_empty(), "ausgeschaltet");
}
